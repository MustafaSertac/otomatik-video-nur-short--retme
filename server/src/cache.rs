//! İki katmanlı önbellek: önce bu sürecin belleği (L1), sonra Redis (L2), en son veritabanı.
//!
//! Aynı anda gelen aynı istekler tek sorguda birleşir. Redis yoksa L1 ve veritabanıyla devam edilir.
//! Dizin değişince sürüm artar ve eski sonuçlar artık okunmaz.
use std::collections::HashMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use redis::{Commands, Connection, RedisResult};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

const LOCAL_TTL: Duration = Duration::from_secs(30);
const SHARED_TTL: u64 = 3600;
const LOCAL_SIZE: usize = 500;
const RETRY: Duration = Duration::from_secs(15); // Redis yanıt vermezse bu süre boyunca yeniden denenmez.
const TIMEOUT: Duration = Duration::from_millis(300);

type Key = (u64, String);

#[derive(Default)]
struct Flight(Mutex<Option<Result<Arc<Value>>>>, Condvar);

#[derive(Default)]
struct Local {
    generation: u64,
    items: HashMap<Key, (Instant, Arc<Value>)>,
    flying: HashMap<Key, Arc<Flight>>,
}

#[derive(Default)]
struct Shared {
    conn: Option<Connection>,
    down_until: Option<Instant>,
    stale: bool,
}

static LOCAL: LazyLock<Mutex<Local>> = LazyLock::new(Default::default);
static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(Default::default);

pub fn name(key: &str) -> String {
    format!("{}:{key}", crate::config::database_name())
}

pub fn connect() -> RedisResult<Connection> {
    let conn = redis::Client::open(crate::config::redis())?.get_connection_with_timeout(TIMEOUT)?;
    conn.set_read_timeout(Some(TIMEOUT))?;
    conn.set_write_timeout(Some(TIMEOUT))?;
    Ok(conn)
}

/// Redis işlemini dener; hata aramayı durdurmaz.
fn shared<T>(work: impl FnOnce(&mut Connection) -> RedisResult<T>) -> Option<T> {
    let mut state = SHARED.lock().unwrap();
    if state.down_until.is_some_and(|t| Instant::now() < t) {
        return None;
    }
    let attempt = || -> RedisResult<T> {
        if state.conn.is_none() {
            state.conn = Some(connect()?);
        }
        let stale = state.stale;
        let conn = state.conn.as_mut().unwrap();
        if stale { // Kesinti sırasında dizin değişti: önce eski sonuçları geçersiz kıl.
            conn.incr::<_, _, i64>(name("surum"), 1)?;
        }
        state.stale = false;
        work(state.conn.as_mut().unwrap())
    };
    match attempt() {
        Ok(value) => Some(value),
        Err(error) => {
            state.conn = None;
            state.down_until = Some(Instant::now() + RETRY);
            eprintln!("Redis yanıt vermiyor, önbelleksiz sürülüyor: {:?}", error.kind());
            None
        }
    }
}

fn load(key: &str, compute: impl FnOnce() -> Result<Value>) -> Result<Value> {
    let version = shared(|r| r.get::<_, Option<i64>>(name("surum"))).map(|v| v.unwrap_or(0));
    let place = version.map(|v| name(&format!("{v}:{key}")));
    if let Some(place) = &place
        && let Some(Some(body)) = shared(|r| r.get::<_, Option<Vec<u8>>>(place))
        && let Ok(value) = serde_json::from_slice(&body) {
        return Ok(value);
    }
    let value = compute()?;
    if let Some(place) = &place {
        let body = serde_json::to_vec(&value)?;
        shared(|r| r.set_ex::<_, _, ()>(place, body, SHARED_TTL));
    }
    Ok(value)
}

/// Lider sonuç yazmadan düşerse bekleyenleri serbest bırakır.
struct Lead<'a>(Key, Arc<Flight>, &'a Mutex<Local>);

impl Lead<'_> {
    fn finish(&self, result: Result<Arc<Value>>) {
        self.2.lock().unwrap().flying.remove(&self.0);
        self.1.0.lock().unwrap().get_or_insert(result);
        self.1.1.notify_all();
    }
}

impl Drop for Lead<'_> {
    fn drop(&mut self) {
        self.finish(Err(Error::Internal("Hesaplama yarıda kaldı.".into())));
    }
}

/// Sonucu önbellekten verir, yoksa hesaplar.
pub fn get(key: impl Serialize, compute: impl FnOnce() -> Result<Value>) -> Result<Arc<Value>> {
    let digest = hex::encode(Sha256::digest(serde_json::to_vec(&key)?));
    let (flight, lead) = {
        let mut local = LOCAL.lock().unwrap();
        let place = (local.generation, digest.clone());
        if let Some((until, value)) = local.items.get(&place) && *until > Instant::now() {
            return Ok(value.clone());
        }
        match local.flying.get(&place) {
            Some(flight) => (flight.clone(), None),
            None => {
                let flight = Arc::new(Flight::default());
                local.flying.insert(place.clone(), flight.clone());
                (flight.clone(), Some(Lead(place, flight, &LOCAL)))
            }
        }
    };
    let Some(lead) = lead else {
        let mut slot = flight.0.lock().unwrap();
        while slot.is_none() {
            slot = flight.1.wait(slot).unwrap();
        }
        return slot.clone().unwrap();
    };
    let result = load(&digest, compute).map(Arc::new);
    if let Ok(value) = &result {
        let mut local = LOCAL.lock().unwrap();
        if lead.0.0 == local.generation {
            if local.items.len() >= LOCAL_SIZE
                && let Some(old) = local.items.iter().min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()) {
                local.items.remove(&old);
            }
            local.items.insert(lead.0.clone(), (Instant::now() + LOCAL_TTL, value.clone()));
        }
    }
    lead.finish(result.clone());
    result
}

/// Dizin yazıldıktan (commit) sonra çağrılır.
pub fn invalidate() {
    {
        let mut local = LOCAL.lock().unwrap();
        local.generation += 1;
        local.items.clear();
    }
    if shared(|r| r.incr::<_, _, i64>(name("surum"), 1)).is_none() {
        SHARED.lock().unwrap().stale = true;
    }
}

/// Testler için: bellek katmanını boşaltır.
pub fn forget_local() {
    LOCAL.lock().unwrap().items.clear();
}

/// Testler için: Redis'i bekleme süresi dolmadan yeniden dener.
pub fn retry_now() {
    SHARED.lock().unwrap().down_until = None;
}
