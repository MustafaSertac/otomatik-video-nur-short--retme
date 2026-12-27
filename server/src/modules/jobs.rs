//! Arka plan işleri. Kuyruk veritabanındadır, yarım kalan işler açılışta işaretlenir.
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::error::{Error, Result};
use crate::{db, missing};

type Handler = fn(&Job) -> Result<Value>;

static HANDLERS: LazyLock<RwLock<HashMap<&'static str, (Handler, &'static str)>>> = LazyLock::new(Default::default);
static WAKE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());
static STOP: AtomicBool = AtomicBool::new(false);
static CANCEL: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Uzun işler birbirini bekletmesin diye her türün kendi sırası vardır.
pub const LANES: [(&str, usize); 7] = [("genel", 2), ("video", 1), ("ses", 2), ("toplu", 1), ("zeka", 2), ("cizim", 1), ("arac", 2)];

pub struct Job {
    pub id: i64,
    pub payload: Value,
    pub project_id: Option<i64>,
    last: Mutex<Option<Instant>>,
}

impl Job {
    /// Kuyruk dışında, doğrudan çağrılan işler için.
    pub fn detached() -> Self { Job { id: 0, payload: Value::Null, project_id: None, last: Mutex::new(None) } }

    pub fn cancelled(&self) -> bool {
        STOP.load(Ordering::Relaxed) || CANCEL.lock().unwrap().contains(&self.id)
    }

    pub fn check(&self) -> Result<()> {
        if self.cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }

    pub fn update(&self, progress: f64, message: &str) {
        let mut last = self.last.lock().unwrap();
        if last.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) || progress == 0.0 || progress == 1.0 {
            *last = Some(Instant::now());
            let _ = db::execute("UPDATE jobs SET progress=$1,message=$2 WHERE id=$3", &[&progress, &message, &self.id]);
        }
    }
}

pub fn handler(kind: &'static str, lane: &'static str, work: Handler) {
    HANDLERS.write().unwrap().insert(kind, (work, lane));
}

pub fn add(kind: &str, payload: Value, project_id: Option<i64>) -> Result<Value> {
    let body = payload.to_string();
    let id: i64 = db::write(|tx| {
        if let Some(same) = tx.query_opt("SELECT id FROM jobs WHERE kind=$1 AND payload=$2 AND status IN ('queued','running') LIMIT 1", &[&kind, &body])? {
            return Ok(same.get(0));
        }
        Ok(tx.query_one("INSERT INTO jobs(kind,payload,project_id,message) VALUES($1,$2,$3,'Sırada') RETURNING id", &[&kind, &body, &project_id])?.get(0))
    })?;
    WAKE.1.notify_all();
    get(id)
}

pub fn get(id: i64) -> Result<Value> {
    let mut row = db::one("SELECT id,kind,project_id,status,progress,message,result,created FROM jobs WHERE id=$1", &[&id])?
        .ok_or_else(|| missing!("İş bulunamadı."))?;
    if let Some(text) = row["result"].as_str() {
        row["result"] = serde_json::from_str(text)?;
    }
    Ok(row)
}

pub fn cancel(id: i64) -> Result<Value> {
    db::write(|tx| {
        let done = tx.execute("UPDATE jobs SET status='cancelled',message='İptal edildi' WHERE id=$1 AND status='queued'", &[&id])?;
        if done == 0 && tx.query_opt("SELECT 1 FROM jobs WHERE id=$1 AND status='running'", &[&id])?.is_some() {
            CANCEL.lock().unwrap().insert(id);
        }
        Ok(())
    })?;
    get(id)
}

fn claim(kinds: &[String]) -> Result<Option<(String, Job)>> {
    db::write(|tx| Ok(tx.query_opt("UPDATE jobs SET status='running',message='Başladı' WHERE id=(
        SELECT id FROM jobs WHERE status='queued' AND kind=ANY($1) ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED)
        RETURNING id,kind,payload,project_id", &[&kinds])?.map(|row| (row.get(1), Job {
            id: row.get(0), payload: serde_json::from_str(row.get(2)).unwrap_or_default(), project_id: row.get(3), last: Mutex::new(None) }))))
}

fn work(lane: &'static str) {
    let kinds: Vec<String> = HANDLERS.read().unwrap().iter().filter(|(_, v)| v.1 == lane).map(|(k, _)| k.to_string()).collect();
    while !STOP.load(Ordering::Relaxed) {
        let (kind, job) = match claim(&kinds) {
            Ok(Some(found)) => found,
            other => {
                if let Err(e) = other { eprintln!("Kuyruk okunamadı: {e}"); }
                let _ = WAKE.1.wait_timeout(WAKE.0.lock().unwrap(), Duration::from_secs(1));
                continue;
            }
        };
        let run = HANDLERS.read().unwrap()[kind.as_str()].0;
        let outcome = catch_unwind(AssertUnwindSafe(|| run(&job))).unwrap_or_else(|_| Err(Error::Internal("Beklenmeyen bir hata oluştu.".into())));
        let (result, status, message) = match outcome {
            Ok(value) => (Some(value.to_string()), "done", "Tamamlandı".to_string()),
            Err(Error::Cancelled) => (None, "cancelled", "İptal edildi".to_string()),
            Err(e) => {
                eprintln!("İş {} ({kind}) başarısız: {e}", job.id);
                (None, "failed", e.to_string().chars().take(800).collect())
            }
        };
        CANCEL.lock().unwrap().remove(&job.id);
        if let Err(e) = db::execute("UPDATE jobs SET status=$1,message=$2,result=$3,progress=CASE WHEN $1='done' THEN 1 ELSE progress END WHERE id=$4",
                                    &[&status, &message, &result, &job.id]) {
            eprintln!("İş {} sonucu yazılamadı: {e}", job.id);
        }
    }
}

pub fn start() -> Result<Vec<JoinHandle<()>>> {
    STOP.store(false, Ordering::Relaxed);
    db::execute("UPDATE jobs SET status='failed',message='Uygulama kapandığı için yarım kaldı. Yeniden başlatın.' WHERE status='running'", &[])?;
    Ok(LANES.iter().flat_map(|&(lane, count)| (0..count).map(move |_| std::thread::spawn(move || work(lane)))).collect())
}

pub fn stop(threads: Vec<JoinHandle<()>>) {
    STOP.store(true, Ordering::Relaxed);
    WAKE.1.notify_all();
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end && threads.iter().any(|t| !t.is_finished()) {
        std::thread::sleep(Duration::from_millis(50));
    }
}
