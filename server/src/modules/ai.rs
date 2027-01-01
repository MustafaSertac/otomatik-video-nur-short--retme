//! Yapay zekâya erişim. Akış motoru yalnız `ask` işlevini bilir; CLI mi API mi olduğunu bilmez.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::jobs::Job;
use super::settings;
use crate::error::{Error, Result};
use crate::{config, db, ffmpeg, invalid, missing};

/// Adımların sırası ve panelde görünen adı `flows` içindedir; burada yalnız erişim vardır.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub method: String,
    pub protocol: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub model: String,
    pub limit_usd: Option<f64>,
    pub limit_tokens: Option<i64>,
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
}

/// Genel erişim yöntemi: cli, api, coklu, yerel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Access {
    pub method: String,
    #[serde(default)]
    pub single: Option<i64>,
    #[serde(default)]
    pub order: Vec<i64>,
    #[serde(default)]
    pub paid_fallback: bool,
}

pub const DEFAULT_CLAUDE: &str = "claude-opus-5-6";
/// Hazır adresler yalnız kolaylık içindir; model adı bağlantının kendi listesinden seçilir.
pub fn presets() -> Value {
    json!([
        {"name": "Claude API", "protocol": "anthropic", "address": "https://api.anthropic.com", "model": DEFAULT_CLAUDE},
        {"name": "OpenAI", "protocol": "openai", "address": "https://api.openai.com/v1"},
        {"name": "Gemini", "protocol": "openai", "address": "https://generativelanguage.googleapis.com/v1beta/openai"},
        {"name": "OpenRouter", "protocol": "openai", "address": "https://openrouter.ai/api/v1"},
        {"name": "Özel adres", "protocol": "openai", "address": ""}
    ])
}

/// Claude modellerinin 1 milyon belirteç fiyatı (giriş, çıkış; ABD doları, 2026-12).
const PRICES: [(&str, f64, f64); 6] = [("claude-fable-5-2", 8.0, 40.0), ("claude-opus-5-6", 4.0, 20.0), ("claude-opus-5-5", 4.0, 20.0),
    ("claude-sonnet-5-6", 2.0, 10.0), ("claude-sonnet-5-5", 2.0, 10.0), ("claude-haiku-5-5", 0.5, 2.5)];

impl Connection {
    fn key_name(&self) -> String { format!("AI_KEY_{}", self.id) }
    fn price(&self) -> Option<(f64, f64)> {
        self.price_in.zip(self.price_out).or_else(|| PRICES.iter().find(|p| self.protocol == "anthropic" && self.model.starts_with(p.0)).map(|p| (p.1, p.2)))
    }
    fn cost(&self, input: i64, output: i64) -> Option<f64> { self.price().map(|(i, o)| (input as f64 * i + output as f64 * o) / 1e6) }
}

fn local_host(address: &str) -> bool {
    url::Url::parse(address).ok().and_then(|u| u.host_str().map(|h| matches!(h, "localhost" | "127.0.0.1" | "[::1]"))).unwrap_or(false)
}

/// Konteynerin içinden 127.0.0.1 konteynerin kendisidir; yerel yapay zekâ ise bilgisayarda çalışır.
/// Kayıtlı adres değişmez, yalnız istek `host` adresine gider.
pub fn reach(address: &str, host: &str) -> String {
    if host.is_empty() || !local_host(address) { return address.to_string(); }
    let Ok(mut url) = url::Url::parse(address) else { return address.to_string() };
    if url.set_host(Some(host)).is_err() { return address.to_string(); }
    url.to_string()
}

/// Bağlantı alanlarını denetler. Panelden komut yazılamaz, uzak adres https olmalıdır.
pub fn validate(c: &Connection) -> Result<()> {
    if c.name.trim().is_empty() || c.name.chars().count() > 80 || c.model.chars().count() > 200 { return Err(invalid!("Bağlantıya kısa bir ad verin.")); }
    if [c.limit_usd, c.price_in, c.price_out].iter().flatten().any(|v| !v.is_finite() || *v < 0.0) || c.limit_tokens.is_some_and(|t| t < 0) { return Err(invalid!("Sınır ve fiyat sıfırdan küçük olamaz.")); }
    match (c.method.as_str(), c.protocol.as_str()) {
        ("cli", "claude-cli") => if c.address.is_empty() { Ok(()) } else { Err(invalid!("CLI bağlantısına adres yazılamaz.")) },
        ("api", "anthropic" | "openai") => {
            let url = url::Url::parse(&c.address).map_err(|_| invalid!("Adres geçersiz."))?;
            if url.scheme() != "https" || !url.username().is_empty() || url.query().is_some() { return Err(invalid!("API adresi https ile başlamalı ve anahtar içermemeli.")); }
            Ok(())
        }
        ("yerel", "ollama" | "openai") => if local_host(&c.address) { Ok(()) } else { Err(invalid!("Yerel bağlantı bu bilgisayardaki bir adres olmalı.")) },
        _ => Err(invalid!("Bağlantı türü desteklenmiyor.")),
    }
}

pub fn init() -> Result<()> {
    if db::one("SELECT 1 AS n FROM connections LIMIT 1", &[])?.is_none() {
        db::execute("INSERT INTO connections(name,method,protocol,address) VALUES('Claude CLI','cli','claude-cli',''),('Ollama','yerel','ollama','http://127.0.0.1:11434')", &[])?;
    }
    Ok(())
}

pub fn connection(id: i64) -> Result<Connection> {
    Ok(serde_json::from_value(db::one("SELECT * FROM connections WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Bağlantı bulunamadı."))?)?)
}

/// Bağlantılar, bu ayki kullanımlarıyla. Anahtarın değeri değil, yalnız varlığı bildirilir.
pub fn connections() -> Result<Vec<Value>> {
    db::list("SELECT c.*, coalesce(u.input,0) AS month_input, coalesce(u.output,0) AS month_output, coalesce(u.cost,0) AS month_cost FROM connections c LEFT JOIN
        (SELECT connection_id, sum(input)::bigint input, sum(output)::bigint output, sum(cost) AS cost FROM ai_usage WHERE created>=date_trunc('month',now()) GROUP BY 1) u ON u.connection_id=c.id ORDER BY c.id", &[])?
        .into_iter().map(|mut row| {
            let c: Connection = serde_json::from_value(row.clone())?;
            row["has_key"] = json!(!config::key(&c.key_name()).is_empty());
            row["priced"] = json!(c.price().is_some());
            row["program"] = json!(if c.protocol == "claude-cli" { claude().map(|p| p.to_string_lossy().into_owned()) } else { None });
            Ok(row)
        }).collect()
}

pub fn save(c: &Connection) -> Result<Value> {
    validate(c)?;
    let id: i64 = if c.id == 0 {
        db::conn()?.query_one("INSERT INTO connections(name,method,protocol,address,model,limit_usd,limit_tokens,price_in,price_out) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id",
            &[&c.name.trim(), &c.method, &c.protocol, &c.address.trim_end_matches('/'), &c.model.trim(), &c.limit_usd, &c.limit_tokens, &c.price_in, &c.price_out])?.get(0)
    } else {
        // Adres değişince eski anahtar başka bir sunucuya gitmesin.
        if connection(c.id)?.address != c.address.trim_end_matches('/') { settings::set_key(&c.key_name(), "")?; }
        db::execute("UPDATE connections SET name=$1,method=$2,protocol=$3,address=$4,model=$5,limit_usd=$6,limit_tokens=$7,price_in=$8,price_out=$9 WHERE id=$10",
            &[&c.name.trim(), &c.method, &c.protocol, &c.address.trim_end_matches('/'), &c.model.trim(), &c.limit_usd, &c.limit_tokens, &c.price_in, &c.price_out, &c.id])?;
        c.id
    };
    connections()?.into_iter().find(|r| r["id"] == id).ok_or_else(|| missing!("Bağlantı bulunamadı."))
}

pub fn remove(id: i64) -> Result<()> {
    let c = connection(id)?;
    settings::set_key(&c.key_name(), "")?;
    db::execute("DELETE FROM connections WHERE id=$1", &[&id])?;
    Ok(())
}

pub fn access() -> Result<Access> {
    match db::one("SELECT value FROM meta WHERE key='erisim'", &[])? {
        Some(row) => Ok(serde_json::from_str(row["value"].as_str().unwrap_or("{}"))?),
        None => Ok(Access { method: "cli".into(), single: None, order: vec![], paid_fallback: false }),
    }
}

pub fn set_access(a: &Access) -> Result<()> {
    if !["cli", "api", "coklu", "yerel"].contains(&a.method.as_str()) { return Err(invalid!("Erişim yöntemi geçersiz.")); }
    for id in a.order.iter().chain(&a.single) { connection(*id)?; }
    db::execute("INSERT INTO meta VALUES('erisim',$1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", &[&serde_json::to_string(a)?])?;
    Ok(())
}

/// Bir adım için denenecek bağlantılar, sırayla.
pub fn route(access: &Access, all: &[Connection], chosen: Option<i64>) -> Result<Vec<Connection>> {
    let first = |method: &str| all.iter().filter(|c| c.method == method).find(|c| access.single == Some(c.id)).or_else(|| all.iter().find(|c| c.method == method)).cloned();
    let found: Vec<Connection> = match access.method.as_str() {
        "coklu" => {
            let mut ids: Vec<i64> = chosen.into_iter().chain(access.order.iter().copied()).collect();
            let mut seen = std::collections::HashSet::new();
            ids.retain(|i| seen.insert(*i));
            let list: Vec<Connection> = ids.iter().filter_map(|i| all.iter().find(|c| c.id == *i).cloned()).collect();
            // Ücretli yedeğe geçmek ayrı izin ister.
            let paid = list.first().is_some_and(|c| c.method == "api") || access.paid_fallback;
            list.into_iter().enumerate().filter(|(i, c)| *i == 0 || paid || c.method != "api").map(|(_, c)| c).collect()
        }
        method => first(method).into_iter().collect(),
    };
    if found.is_empty() { return Err(invalid!("Yapay zekâ bağlantısı yok. Ayarlar sayfasından bir bağlantı seçin.")); }
    Ok(found)
}

/// Sağlayıcı hatası: yalnız sınır ve kesintide yedeğe geçilir.
#[derive(Debug)]
pub enum Fail { Limit(String), Down(String), Bad(String), Cancelled }
type Answer<T> = std::result::Result<T, Fail>;
impl From<Fail> for Error {
    fn from(f: Fail) -> Self { match f { Fail::Limit(t) | Fail::Down(t) | Fail::Bad(t) => Error::Invalid(t), Fail::Cancelled => Error::Cancelled } }
}

#[derive(Debug, Clone, Default)]
pub struct Prompt { pub system: String, pub user: String, pub schema: Value, pub images: Vec<PathBuf>, pub minutes: u64 }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Used { pub connection: String, pub model: String, pub input: i64, pub output: i64, pub cost: Option<f64>, pub seconds: f64 }

pub struct Raw { value: Value, model: String, input: i64, output: i64 }

pub struct Ask<'a> { pub step: &'a str, pub run: Option<i64>, pub access: Option<&'a str>, pub connection: Option<i64>, pub job: &'a Job }

/// Sorar, yanıtı `check` ile doğrular; yanıt bozuksa hatayı söyleyip bir kez daha dener.
pub fn ask<T>(ask: &Ask, prompt: &Prompt, used: &mut Vec<Used>, check: impl Fn(Value) -> Result<T>) -> Result<T> {
    let mut access = access()?;
    if let Some(method) = ask.access.filter(|m| !m.is_empty()) { access.method = method.into(); }
    let all: Vec<Connection> = db::list("SELECT * FROM connections ORDER BY id", &[])?.into_iter().map(serde_json::from_value).collect::<std::result::Result<_, _>>()?;
    let route = route(&access, &all, ask.connection)?;
    let mut last = Fail::Bad("Yanıt alınamadı.".into());
    for c in &route {
        match one(c, ask, prompt, used, &check) {
            Err(e @ (Fail::Limit(_) | Fail::Down(_))) => last = e,
            other => return other.map_err(Error::from),
        }
    }
    Err(last.into())
}

fn one<T>(c: &Connection, ask: &Ask, prompt: &Prompt, used: &mut Vec<Used>, check: &impl Fn(Value) -> Result<T>) -> Answer<T> {
    let mut prompt = prompt.clone();
    let mut problem = String::new();
    for _ in 0..2 {
        allowance(c, &prompt)?;
        let began = Instant::now();
        let raw = match send(c, &prompt, ask.job) {
            Err(Fail::Bad(e)) if e.starts_with(BROKEN) => { problem = e; continue; }
            other => other?,
        };
        let cost = c.cost(raw.input, raw.output);
        let _ = db::execute("INSERT INTO ai_usage(connection_id,run_id,step,model,input,output,cost) VALUES($1,$2,$3,$4,$5,$6,$7)", &[&c.id, &ask.run, &ask.step, &raw.model, &raw.input, &raw.output, &cost]);
        used.push(Used { connection: c.name.clone(), model: raw.model, input: raw.input, output: raw.output, cost, seconds: began.elapsed().as_secs_f64() });
        match check(raw.value) {
            Ok(value) => return Ok(value),
            Err(e) => {
                problem = e.to_string();
                prompt.user += &format!("\n\nÖnceki yanıtın kabul edilmedi: {problem}\nAynı görevi bu hatayı düzelterek yeniden yap.");
            }
        }
    }
    Err(Fail::Bad(format!("Yapay zekânın yanıtı iki denemede de kurallara uymadı: {problem}")))
}

/// Aylık sınırı çağrıdan önce denetler.
fn allowance(c: &Connection, prompt: &Prompt) -> Answer<()> {
    if c.limit_usd.is_none() && c.limit_tokens.is_none() { return Ok(()); }
    let row = db::one("SELECT coalesce(sum(input+output),0)::bigint AS tokens, coalesce(sum(cost),0) AS cost FROM ai_usage WHERE connection_id=$1 AND created>=date_trunc('month',now())", &[&c.id])
        .map_err(|e| Fail::Bad(e.to_string()))?.unwrap_or_default();
    let expected = (prompt.user.len() + prompt.system.len()) as i64 / 3 + 1500 * prompt.images.len() as i64;
    let tokens = row["tokens"].as_i64().unwrap_or(0) + expected + 2000;
    if c.limit_tokens.is_some_and(|l| tokens > l) { return Err(Fail::Limit(format!("{}: aylık belirteç sınırı doldu.", c.name))); }
    if let Some(limit) = c.limit_usd {
        let Some(next) = c.cost(expected, 2000) else { return Err(Fail::Bad(format!("{}: bu modelin fiyatı bilinmiyor. Dolar sınırı için fiyatını girin veya belirteç sınırı kullanın.", c.name))) };
        if row["cost"].as_f64().unwrap_or(0.0) + next > limit { return Err(Fail::Limit(format!("{}: aylık harcama sınırı doldu.", c.name))); }
    }
    Ok(())
}

const BROKEN: &str = "Yanıt okunamadı";
fn parse(text: &str) -> Answer<Value> {
    let text = text.trim();
    let body = text.find('{').zip(text.rfind('}')).filter(|(a, b)| a < b).map_or(text, |(a, b)| &text[a..=b]);
    serde_json::from_str(body).map_err(|_| Fail::Bad(format!("{BROKEN}: geçerli JSON değil.")))
}

fn send(c: &Connection, prompt: &Prompt, job: &Job) -> Answer<Raw> {
    if job.cancelled() { return Err(Fail::Cancelled); }
    let key = config::key(&c.key_name());
    if c.method == "api" && key.is_empty() { return Err(Fail::Bad(format!("{}: API anahtarı girilmemiş.", c.name))); }
    let out = match c.protocol.as_str() {
        "claude-cli" => cli(c, prompt, job),
        "anthropic" => anthropic(c, &key, prompt, job),
        "ollama" => ollama(c, prompt),
        _ => openai(c, &key, prompt),
    };
    // Karşı tarafın iletisinde anahtar geçerse gösterme.
    let hide = |t: String| if key.is_empty() { t } else { t.replace(&key, "***") };
    out.map_err(|f| match f { Fail::Limit(t) => Fail::Limit(hide(t)), Fail::Down(t) => Fail::Down(hide(t)), Fail::Bad(t) => Fail::Bad(hide(t)), Fail::Cancelled => Fail::Cancelled })
}

// ---- Claude CLI ----

/// Sıra: .env (CLAUDE_CLI), PATH, kullanıcı klasörü.
pub fn claude() -> Option<PathBuf> {
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    let chosen = config::key("CLAUDE_CLI");
    if !chosen.is_empty() { return Some(PathBuf::from(chosen)).filter(|p| p.is_file()); }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|p| p.join(name)).chain([home.join(".local/bin").join(name)]).find(|p| p.is_file())
}

fn cli(c: &Connection, prompt: &Prompt, job: &Job) -> Answer<Raw> {
    let program = claude().ok_or_else(|| Fail::Bad("Claude CLI bulunamadı. Kurup oturum açın veya Ayarlar'dan başka bir yöntem seçin.".into()))?;
    let io = |e: std::io::Error| Fail::Bad(format!("Claude CLI çalıştırılamadı: {e}"));
    // Boş klasör ve kapalı araçlar: dosya okuyamaz, komut çalıştıramaz, proje ayarlarını görmez.
    let folder = tempfile::Builder::new().prefix("cli-").tempdir().map_err(io)?;
    let mut command = ffmpeg::command(program);
    command.args(["-p", "--output-format", "json", "--strict-mcp-config", "--safe-mode", "--no-session-persistence", "--permission-mode", "dontAsk"]);
    if prompt.images.is_empty() { command.args(["--tools", ""]); } else { command.args(["--tools", "Read", "--allowedTools", "Read(./**)"]); }
    command.arg("--json-schema").arg(prompt.schema.to_string()).arg("--system-prompt").arg(&prompt.system);
    if !c.model.is_empty() { command.arg("--model").arg(&c.model); }
    let mut user = prompt.user.clone();
    for (i, image) in prompt.images.iter().enumerate() {
        let name = format!("kare-{}.png", i + 1);
        std::fs::copy(image, folder.path().join(&name)).map_err(io)?;
        user += &format!("\nGörüntü dosyası: {name} (Read ile bak)");
    }
    // Bu değişken varsa CLI abonelik yerine ücretli API'yi kullanır.
    let mut child = command.env_remove("ANTHROPIC_API_KEY").env_remove("ANTHROPIC_AUTH_TOKEN").env_remove("CLAUDECODE").current_dir(folder.path())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(io)?;
    let (mut input, mut out, mut err) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let write = std::thread::spawn(move || { let _ = input.write_all(user.as_bytes()); });
    let read = std::thread::spawn(move || { let mut t = Vec::new(); let _ = out.read_to_end(&mut t); t });
    let errors = std::thread::spawn(move || { let mut t = Vec::new(); let _ = err.read_to_end(&mut t); t });
    let end = Instant::now() + Duration::from_secs(60 * prompt.minutes.max(5));
    loop {
        if child.try_wait().map_err(io)?.is_some() { break; }
        let stop = if job.cancelled() { Some(Fail::Cancelled) } else if Instant::now() > end { Some(Fail::Down("Claude CLI zamanında yanıt vermedi.".into())) } else { None };
        if let Some(stop) = stop { let _ = child.kill(); let _ = child.wait(); return Err(stop); }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = write.join();
    let (text, problem) = (String::from_utf8_lossy(&read.join().unwrap_or_default()).into_owned(), String::from_utf8_lossy(&errors.join().unwrap_or_default()).into_owned());
    cli_answer(&text, &problem)
}

pub fn cli_answer(text: &str, problem: &str) -> Answer<Raw> {
    let Ok(reply) = serde_json::from_str::<Value>(text) else {
        return Err(cli_fail(if problem.trim().is_empty() { text } else { problem }));
    };
    if reply["is_error"] == true { return Err(cli_fail(reply["result"].as_str().unwrap_or("bilinmeyen hata"))); }
    if !reply["structured_output"].is_object() { return Err(Fail::Bad(format!("{BROKEN}: istenen biçimde değil."))); }
    let count = |n: &str| reply["usage"][n].as_i64().unwrap_or(0);
    // Birden çok model varsa asıl yanıtı en çok yazan verir.
    let model = reply["modelUsage"].as_object().and_then(|m| m.iter().max_by_key(|(_, v)| v["outputTokens"].as_i64()).map(|(k, _)| k.clone())).unwrap_or_default();
    Ok(Raw { value: reply["structured_output"].clone(), model, input: count("input_tokens") + count("cache_creation_input_tokens") + count("cache_read_input_tokens"), output: count("output_tokens") })
}

fn cli_fail(text: &str) -> Fail {
    let (low, short) = (text.to_lowercase(), crate::text::head(text.trim(), 300));
    if low.contains("limit") { Fail::Limit(format!("Claude kullanım sınırı: {short}")) }
    else if low.contains("login") || low.contains("authenticat") || low.contains("api key") { Fail::Bad("Claude CLI oturumu kapalı. Terminalde “claude” yazıp oturum açın.".into()) }
    else if low.contains("overloaded") || low.contains("connect") || low.contains("network") { Fail::Down(format!("Claude'a ulaşılamadı: {short}")) }
    else { Fail::Bad(format!("Claude CLI hata verdi: {short}")) }
}

// ---- Claude API (resmî SDK) ----

static RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap());

fn claude_client(c: &Connection, key: &str) -> Answer<anthropic::Client> {
    anthropic::Client::builder().api_key(key).base_url(&c.address).timeout(Duration::from_secs(600)).build().map_err(|e| Fail::Bad(format!("Claude API ayarı geçersiz: {e}")))
}

fn claude_fail(e: anthropic::Error) -> Fail {
    use anthropic::{ApiErrorKind as K, Error as C};
    let text = crate::text::head(&e.to_string(), 300);
    match e {
        C::Api(a) => match a.kind() {
            K::RateLimit => Fail::Limit(format!("Claude API sınırı: {text}")),
            K::Authentication | K::PermissionDenied => Fail::Bad("Claude API anahtarı kabul edilmedi.".into()),
            _ if a.status().is_server_error() => Fail::Down(format!("Claude API yanıt veremiyor: {text}")),
            _ if text.contains("credit balance") || text.contains("billing") => Fail::Limit("Claude API hesabında kredi yok.".into()),
            _ => Fail::Bad(format!("Claude API isteği geri çevirdi: {text}")),
        },
        C::Event(e) => if e.kind() == K::RateLimit { Fail::Limit(format!("Claude API sınırı: {text}")) } else { Fail::Down(format!("Claude API yanıtı yarıda kaldı: {text}")) },
        C::Timeout(_) | C::Connection(_) => Fail::Down("Claude API'ye ulaşılamadı.".into()),
        _ => Fail::Bad(format!("Claude API hatası: {text}")),
    }
}

fn anthropic(c: &Connection, key: &str, prompt: &Prompt, job: &Job) -> Answer<Raw> {
    use anthropic::types::beta::messages::*;
    let mut parts: Vec<BetaContentBlockParam> = Vec::new();
    for image in &prompt.images {
        let bytes = std::fs::read(image).map_err(|e| Fail::Bad(e.to_string()))?;
        parts.push(BetaImageBlockParam::from_bytes(bytes, BetaBase64ImageSourceMediaType::Png).into());
    }
    parts.push(BetaContentBlockParam::text(prompt.user.clone()));
    let model = if c.model.is_empty() { DEFAULT_CLAUDE } else { &c.model };
    let format = BetaJsonOutputFormat::new(anthropic::json_schema::transform(prompt.schema.clone()));
    let mut params = MessageCreateParams::new(model, [BetaMessageParam::user(parts)], if prompt.minutes > 5 { 64000 } else { 16000 })
        .system(prompt.system.clone()).output_config(BetaOutputConfig::new().format(format));
    if ["claude-opus-5", "claude-sonnet-5-5", "claude-sonnet-5-6", "claude-fable-5"].iter().any(|m| model.starts_with(m)) {
        params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
    }
    let client = claude_client(c, key)?;
    let message = RUNTIME.block_on(async {
        let call = async {
            let stream = client.beta().messages().create_stream(params).accumulate().await.map_err(anthropic::Error::from)?;
            stream.final_message().await.map_err(anthropic::Error::from)
        };
        tokio::pin!(call);
        loop {
            tokio::select! {
                r = &mut call => return r.map_err(claude_fail),
                _ = tokio::time::sleep(Duration::from_millis(250)) => if job.cancelled() { return Err(Fail::Cancelled); }
            }
        }
    })?;
    match &message.stop_reason {
        Some(BetaStopReason::Refusal) => return Err(Fail::Bad("Model bu isteği yanıtlamayı reddetti.".into())),
        Some(BetaStopReason::MaxTokens) => return Err(Fail::Bad("Yanıt uzunluk sınırına takıldı.".into())),
        Some(BetaStopReason::EndTurn) => {}
        other => return Err(Fail::Bad(format!("{BROKEN}: {other:?}"))),
    }
    let u = &message.usage;
    let input = u.input_tokens + u.cache_creation_input_tokens.unwrap_or(0) + u.cache_read_input_tokens.unwrap_or(0);
    Ok(Raw { value: parse(&message.text())?, model: message.model.to_string(), input, output: u.output_tokens })
}

// ---- OpenAI uyumlu servisler ve Ollama ----

fn agent(seconds: u64) -> ureq::Agent {
    // Yönlendirme kapalı: anahtar başka bir adrese taşınmaz.
    ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_global(Some(Duration::from_secs(seconds))).build().into()
}

fn post(address: &str, key: &str, body: &Value, minutes: u64) -> Answer<(u16, Value)> {
    let mut request = agent(60 * minutes.max(5)).post(reach(address, &config::key("STUDIO_HOST_ADDRESS")));
    if !key.is_empty() { request = request.header("Authorization", format!("Bearer {key}")); }
    let mut reply = request.send_json(body).map_err(|e| Fail::Down(Error::from(e).to_string()))?;
    let status = reply.status().as_u16();
    Ok((status, reply.body_mut().with_config().limit(30 << 20).read_json().unwrap_or_default()))
}

fn http_fail(name: &str, status: u16, body: &Value) -> Fail {
    let said = body["error"]["message"].as_str().or(body["error"].as_str()).or(body[0]["error"]["message"].as_str()).unwrap_or("");
    let text = format!("{name}: {} (HTTP {status})", if said.is_empty() { "istek geri çevrildi".into() } else { crate::text::head(said, 250) });
    match status { 401 | 403 => Fail::Bad(format!("{name}: anahtar kabul edilmedi.")), 402 | 429 => Fail::Limit(text), 408 | 500.. => Fail::Down(text), _ => Fail::Bad(text) }
}

fn base64(path: &PathBuf) -> Answer<String> {
    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.encode(std::fs::read(path).map_err(|e| Fail::Bad(e.to_string()))?))
}

fn openai(c: &Connection, key: &str, prompt: &Prompt) -> Answer<Raw> {
    if c.model.is_empty() { return Err(Fail::Bad(format!("{}: model seçilmemiş.", c.name))); }
    let mut parts = vec![json!({"type": "text", "text": prompt.user})];
    for image in &prompt.images { parts.push(json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{}", base64(image)?)}})); }
    let user = if parts.len() == 1 { json!(prompt.user) } else { json!(parts) };
    let address = format!("{}/chat/completions", c.address);
    let schema = anthropic::json_schema::transform(prompt.schema.clone());
    let mut body = json!({"model": c.model, "messages": [{"role": "system", "content": prompt.system}, {"role": "user", "content": user}],
        "response_format": {"type": "json_schema", "json_schema": {"name": "yanit", "strict": true, "schema": schema}}});
    let (mut status, mut reply) = post(&address, key, &body, prompt.minutes)?;
    if status == 400 || status == 422 {
        // Şema desteklemeyen servisler için biçimi istemde anlat.
        body["response_format"] = json!({"type": "json_object"});
        body["messages"][0]["content"] = json!(format!("{}\n\nYalnız şu JSON şemasına uyan tek bir JSON nesnesi yaz:\n{schema}", prompt.system));
        (status, reply) = post(&address, key, &body, prompt.minutes)?;
    }
    if status != 200 { return Err(http_fail(&c.name, status, &reply)); }
    let choice = &reply["choices"][0];
    if choice["finish_reason"] == "length" { return Err(Fail::Bad(format!("{}: yanıt uzunluk sınırına takıldı.", c.name))); }
    let count = |n: &str| reply["usage"][n].as_i64().unwrap_or(0);
    Ok(Raw { value: parse(choice["message"]["content"].as_str().unwrap_or(""))?, model: reply["model"].as_str().unwrap_or(&c.model).into(), input: count("prompt_tokens"), output: count("completion_tokens") })
}

fn ollama(c: &Connection, prompt: &Prompt) -> Answer<Raw> {
    if c.model.is_empty() { return Err(Fail::Bad(format!("{}: model seçilmemiş.", c.name))); }
    let images = prompt.images.iter().map(base64).collect::<Answer<Vec<_>>>()?;
    // Varsayılan pencere uzun metni sessizce keser; gereken boyu açıkça iste.
    let room = ((prompt.user.len() + prompt.system.len()) / 2 + 4096).clamp(8192, 65536);
    let body = json!({"model": c.model, "stream": false, "format": prompt.schema, "options": {"num_ctx": room, "temperature": 0.3},
        "messages": [{"role": "system", "content": prompt.system}, {"role": "user", "content": prompt.user, "images": images}]});
    let (status, reply) = post(&format!("{}/api/chat", c.address), "", &body, prompt.minutes.max(15))?;
    if status != 200 { return Err(http_fail(&c.name, status, &reply)); }
    let count = |n: &str| reply[n].as_i64().unwrap_or(0);
    Ok(Raw { value: parse(reply["message"]["content"].as_str().unwrap_or(""))?, model: c.model.clone(), input: count("prompt_eval_count"), output: count("eval_count") })
}

/// Bağlantının sunduğu modeller.
pub fn models(id: i64) -> Result<Vec<String>> {
    let c = connection(id)?;
    let key = config::key(&c.key_name());
    if c.method == "api" && key.is_empty() { return Err(invalid!("{}: önce API anahtarını girin.", c.name)); }
    let mut names: Vec<String> = match c.protocol.as_str() {
        "claude-cli" => vec!["opus".into(), "sonnet".into(), "haiku".into()],
        "anthropic" => {
            let client = claude_client(&c, &key)?;
            let page = RUNTIME.block_on(async { client.models().list(anthropic::types::models::ModelListParams::new()).await.map_err(|e| claude_fail(e.into())) })?;
            page.data.iter().map(|m| m.id.to_string()).collect()
        }
        protocol => {
            let (path, list, name) = if protocol == "ollama" { ("/api/tags", "models", "name") } else { ("/models", "data", "id") };
            let mut request = agent(20).get(reach(&format!("{}{path}", c.address), &config::key("STUDIO_HOST_ADDRESS")));
            if !key.is_empty() { request = request.header("Authorization", format!("Bearer {key}")); }
            let mut reply = request.call()?;
            let (status, body) = (reply.status().as_u16(), reply.body_mut().read_json::<Value>().unwrap_or_default());
            if status != 200 { return Err(http_fail(&c.name, status, &body).into()); }
            body[list].as_array().into_iter().flatten().filter_map(|m| m[name].as_str().map(|n| n.trim_start_matches("models/").to_string())).collect()
        }
    };
    if c.protocol != "claude-cli" { names.sort(); }
    Ok(names)
}

/// Küçük gerçek bir soru sorarak bağlantıyı dener.
pub fn test(id: i64) -> Result<Value> {
    let c = connection(id)?;
    let prompt = Prompt { system: "Kısa yanıt ver.".into(), user: "Bağlantı denemesi. ok alanına true yaz.".into(), minutes: 1,
        schema: json!({"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"], "additionalProperties": false}), ..Default::default() };
    let (job, mut used) = (Job::detached(), Vec::new());
    one(&c, &Ask { step: "deneme", run: None, access: None, connection: None, job: &job }, &prompt, &mut used, &|v| v["ok"].as_bool().ok_or_else(|| invalid!("ok alanı yok."))).map_err(Error::from)?;
    Ok(json!(used.last()))
}
