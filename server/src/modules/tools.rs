//! Üretim araçları: yapay seslendirme, görsel ve video. Hepsi ücretli dış servistir;
//! ne üretileceği önce kullanıcıya gösterilir, izin verilmeden hiçbir istek gönderilmez.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

use super::ai::Used;
use super::jobs::Job;
use super::projects::Scene;
use super::stock::{self, Asset};
use crate::error::{Error, Result};
use crate::text::{collapse, head, round3};
use crate::{config, db, invalid};

pub const KINDS: [(&str, &str); 3] = [("ses", "Seslendirme"), ("gorsel", "Görsel"), ("video", "Video")];
const MAX_BYTES: u64 = 300 << 20;

/// `models`: ses, görsel, video için ilk model; boşsa araç o işi yapmaz. `length`: üretilebilen video süresi (sn).
/// Uç noktalar ve modeller sağlayıcıların belgelerinden alındı (2026-12-27). Fiyat yazılmaz, sayfasına bağlantı verilir.
pub struct Tool { pub id: &'static str, pub name: &'static str, pub env: &'static str, host: &'static str, models: [&'static str; 3], pub length: (i64, i64), keys: &'static str, price: &'static str, terms: &'static str }

pub const TOOLS: [Tool; 5] = [
    Tool { id: "elevenlabs", name: "ElevenLabs", env: "TOOL_KEY_ELEVENLABS", host: "https://api.elevenlabs.io", models: ["eleven_v4", "", ""], length: (0, 0),
        keys: "https://elevenlabs.io/app/developers/api-keys", price: "https://elevenlabs.io/pricing/api", terms: "https://elevenlabs.io/terms-of-use" },
    Tool { id: "openai", name: "OpenAI", env: "TOOL_KEY_OPENAI", host: "https://api.openai.com", models: ["", "gpt-image-2.6-sunburst", ""], length: (0, 0),
        keys: "https://platform.openai.com/api-keys", price: "https://openai.com/api/pricing/", terms: "https://openai.com/policies/" },
    Tool { id: "google", name: "Google Gemini", env: "TOOL_KEY_GOOGLE", host: "https://generativelanguage.googleapis.com", models: ["", "gemini-nano-banana-3", "gemini-omni-1.2-flash"], length: (3, 15),
        keys: "https://aistudio.google.com/apikey", price: "https://ai.google.dev/gemini-api/docs/pricing", terms: "https://ai.google.dev/gemini-api/terms" },
    Tool { id: "flux", name: "FLUX", env: "TOOL_KEY_FLUX", host: "https://api.bfl.ai", models: ["", "flux-3.1-image", "flux-3.1-video"], length: (5, 20),
        keys: "https://dashboard.bfl.ai", price: "https://docs.bfl.ai/quick_start/pricing", terms: "https://bfl.ai/legal/flux-api-service-terms" },
    Tool { id: "runway", name: "Runway", env: "TOOL_KEY_RUNWAY", host: "https://api.dev.runwayml.com", models: ["", "", "gen4.5"], length: (2, 10),
        keys: "https://dev.runwayml.com", price: "https://docs.dev.runwayml.com/guides/pricing/", terms: "https://runwayml.com/terms-of-use" },
];

fn place(kind: &str) -> Result<usize> { KINDS.iter().position(|k| k.0 == kind).ok_or_else(|| invalid!("Araç türü bilinmiyor.")) }
pub fn tool(id: &str) -> Result<&'static Tool> { TOOLS.iter().find(|t| t.id == id).ok_or_else(|| invalid!("Araç bulunamadı.")) }
/// Medya yapay zekâ ile mi üretildi?
pub fn made(provider: &str) -> bool { TOOLS.iter().any(|t| t.id == provider) }

// ---- Seçimler ----

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pick {
    pub tool: String,
    /// Boşsa aracın ilk modeli kullanılır.
    pub model: String,
    pub voice: String,
    pub voice_name: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice { pub ses: Pick, pub gorsel: Pick, pub video: Pick }

fn choice() -> Result<Choice> {
    Ok(match db::one("SELECT value FROM meta WHERE key='araclar'", &[])? { Some(r) => serde_json::from_str(r["value"].as_str().unwrap_or("{}"))?, None => Choice::default() })
}

pub fn choose(c: &Choice) -> Result<()> {
    let plain = |t: &str, max: usize| t.len() <= max && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && !t.starts_with('.');
    for (n, p) in [&c.ses, &c.gorsel, &c.video].into_iter().enumerate() {
        if !p.tool.is_empty() && tool(&p.tool)?.models[n].is_empty() { return Err(invalid!("{} bu iş için kullanılamaz.", tool(&p.tool)?.name)); }
        // İkisi de istek adresine yazılır.
        if !plain(&p.model, 80) || !plain(&p.voice, 80) { return Err(invalid!("Model veya ses adı geçersiz.")); }
        if p.voice_name.chars().count() > 200 { return Err(invalid!("Ses adı çok uzun.")); }
    }
    db::execute("INSERT INTO meta VALUES('araclar',$1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", &[&serde_json::to_string(c)?]).map(|_| ())
}

/// Seçili araç; model adı doldurulmuş olarak.
fn picked(kind: &str) -> Result<(&'static Tool, Pick)> {
    let (n, c) = (place(kind)?, choice()?);
    let mut pick = [c.ses, c.gorsel, c.video][n].clone();
    let tool = if pick.tool.is_empty() { TOOLS.iter().find(|t| !t.models[n].is_empty()).unwrap() } else { tool(&pick.tool)? };
    if pick.model.is_empty() { pick.model = tool.models[n].into(); }
    Ok((tool, pick))
}

/// Araç kullanıma hazır mı? Değilse ne yapılacağını söyler.
pub fn ready(kind: &str) -> Result<(&'static Tool, Pick)> {
    let (tool, pick) = picked(kind)?;
    let name = KINDS[place(kind)?].1;
    if config::key(tool.env).is_empty() { return Err(invalid!("{name} için Ayarlar sayfasındaki Üretim araçları bölümünde {} anahtarınızı girin.", tool.name)); }
    if kind == "ses" && pick.voice.is_empty() { return Err(invalid!("Seslendirme için Ayarlar sayfasındaki Üretim araçları bölümünde bir ses seçin.")); }
    Ok((tool, pick))
}

pub fn view() -> Result<Vec<Value>> {
    KINDS.iter().enumerate().map(|(n, (kind, name))| {
        let (tool, pick) = picked(kind)?;
        Ok(json!({"kind": kind, "name": name, "tool": tool.id, "tool_name": tool.name, "model": pick.model, "voice": pick.voice, "voice_name": pick.voice_name, "ready": ready(kind).is_ok(),
            "options": TOOLS.iter().filter(|t| !t.models[n].is_empty()).map(|t| json!({"id": t.id, "name": t.name, "env": t.env, "has_key": !config::key(t.env).is_empty(), "model": t.models[n], "keys": t.keys, "price": t.price})).collect::<Vec<_>>()}))
    }).collect()
}

/// İzin ekranında gösterilecek ve üretimde aynen kullanılacak bilgiler.
/// `token` aynı üretimin sürdürülmesinde değişmez; ücreti ödenmiş dosya yeniden üretilmez.
pub fn offer(kind: &str) -> Result<Value> {
    let (tool, pick) = ready(kind)?;
    Ok(json!({"ask_paid": true, "kind": kind, "tool": tool.id, "tool_name": tool.name, "model": pick.model, "voice": pick.voice, "voice_name": pick.voice_name, "price": tool.price, "token": uuid::Uuid::new_v4().simple().to_string()}))
}

// ---- İstekler ----

/// `Refused`: servis yalnız bu tarifi geri çevirdi, diğerleri sürebilir. `Stop`: sürdürmenin anlamı yok.
#[derive(Debug)]
pub enum Trouble { Refused(String), Stop(Error) }
impl From<Error> for Trouble { fn from(e: Error) -> Self { Trouble::Stop(e) } }
impl From<Trouble> for Error { fn from(t: Trouble) -> Self { match t { Trouble::Refused(t) => Error::Invalid(t), Trouble::Stop(e) => e } } }
type Answer<T> = std::result::Result<T, Trouble>;

fn here(url: &Url) -> bool { matches!(url.host_str(), Some("127.0.0.1" | "localhost")) }
/// Testler servis yerine yerel bir sunucu kullanır. Yerel olmayan adres yok sayılır; anahtar başka yere gitmez.
fn trial() -> Option<String> { Some(config::get("TOOL_TEST_ADDRESS", "")).filter(|a| Url::parse(a).is_ok_and(|u| here(&u))) }
impl Tool {
    fn base(&self) -> String { trial().map_or_else(|| self.host.to_string(), |a| format!("{a}/{}", self.id)) }
    fn header(&self) -> (&'static str, String) {
        let key = config::key(self.env);
        match self.id { "elevenlabs" => ("xi-api-key", key), "google" => ("x-goog-api-key", key), "flux" => ("x-key", key), _ => ("Authorization", format!("Bearer {key}")) }
    }
}

fn agent(seconds: u64) -> ureq::Agent {
    // Yönlendirme kapalı: anahtar başka bir adrese taşınmaz.
    ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).user_agent("media-tools/1.0").timeout_global(Some(Duration::from_secs(seconds))).build().into()
}

/// Servisin açıklamasını bulur; anahtar geçiyorsa gizler.
fn said(tool: &Tool, body: &Value) -> String {
    let found = [&body["error"]["message"], &body["detail"]["message"], &body["error"], &body["detail"], &body["message"], &body["detail"][0]["msg"]].into_iter().find_map(|v| v.as_str()).unwrap_or("");
    let key = config::key(tool.env);
    head(&if key.is_empty() { found.to_string() } else { found.replace(&key, "***") }, 250)
}

/// `address` tam adrestir; anahtar yalnız aracın kendi adresine gönderilir.
fn call(tool: &Tool, address: &str, body: Option<&Value>, job: Option<&Job>) -> Answer<Value> {
    let (url, home) = (Url::parse(address).map_err(|_| invalid!("Servis adresi geçersiz."))?, Url::parse(&tool.base()).unwrap());
    // FLUX işi bölgesel bir alt adreste izletir.
    let family = tool.id == "flux" && url.host_str().is_some_and(|h| h.ends_with(".bfl.ai"));
    if url.scheme() != home.scheme() || !(url.host_str() == home.host_str() || family) { return Err(invalid!("{} beklenmeyen bir adres bildirdi.", tool.name).into()); }
    let (name, key) = tool.header();
    let mut tries = 0;
    loop {
        let agent = agent(if body.is_some() { 900 } else { 60 });
        let reply = match body {
            Some(b) => { let mut r = agent.post(address).header(name, &key); for (k, v) in tool.extra() { r = r.header(*k, *v); } r.send_json(b) }
            None => { let mut r = agent.get(address).header(name, &key); for (k, v) in tool.extra() { r = r.header(*k, *v); } r.call() }
        };
        let mut reply = reply.map_err(Error::from)?;
        let status = reply.status().as_u16();
        let data: Value = reply.body_mut().with_config().limit(MAX_BYTES).read_json().unwrap_or_default();
        if (200..300).contains(&status) { return Ok(data); }
        let said = said(tool, &data);
        // Sıra dolduysa istek işlenmemiştir; kısa süre beklenip yinelenir.
        if status == 429 && tries < 2 && let Some(job) = job { tries += 1; wait(job, 10)?; continue; }
        let tail = if said.is_empty() { String::new() } else { format!(" Servisin yanıtı: {said}") };
        return Err(match status {
            400 | 422 => Trouble::Refused(format!("{} isteği geri çevirdi.{tail}", tool.name)),
            401 | 403 => invalid!("{} anahtarı veya hesabı kabul etmedi.{tail}", tool.name).into(),
            402 => invalid!("{} hesabınızda yeterli bakiye yok.{tail}", tool.name).into(),
            429 => invalid!("{} kullanım sınırınız doldu.{tail}", tool.name).into(),
            _ => invalid!("{} şu an yanıt vermiyor (HTTP {status}). Sürdür düğmesiyle yeniden deneyin.{tail}", tool.name).into(),
        });
    }
}
impl Tool {
    fn extra(&self) -> &'static [(&'static str, &'static str)] {
        match self.id { "runway" => &[("X-Runway-Version", "2024-11-06")], "google" => &[("Api-Revision", "2026-05-20")], _ => &[] }
    }
}

fn wait(job: &Job, seconds: u64) -> Result<()> {
    if trial().is_some() { std::thread::sleep(Duration::from_millis(20)); return job.check(); }
    for _ in 0..seconds * 4 { job.check()?; std::thread::sleep(Duration::from_millis(250)); }
    Ok(())
}

/// Servis işi bitirene kadar sorar. `look`: bittiyse sonuç, sürüyorsa None.
fn poll<T>(tool: &Tool, address: &str, job: &Job, look: impl Fn(&Value) -> Answer<Option<T>>) -> Answer<T> {
    let began = Instant::now();
    loop {
        if let Some(done) = look(&call(tool, address, None, Some(job))?)? { return Ok(done); }
        if began.elapsed() > Duration::from_secs(1200) { return Err(invalid!("{} 20 dakikada bitiremedi.", tool.name).into()); }
        wait(job, 3)?;
    }
}

/// Üretilen dosyayı alır. Anahtar yalnız `key` doğruysa ve yalnız ilk adrese gönderilir.
fn fetch(tool: &Tool, address: &str, key: bool, job: &Job) -> Result<Vec<u8>> {
    let mut url = Url::parse(address).map_err(|_| invalid!("Dosya adresi geçersiz."))?;
    let first = url.clone();
    for _ in 0..5 {
        if url.scheme() != "https" && !(trial().is_some() && here(&url)) { return Err(invalid!("Dosya adresi güvenli değil.")); }
        let mut request = agent(600).get(url.as_str());
        if key && url == first { let (name, value) = tool.header(); request = request.header(name, value); }
        let mut reply = request.call()?;
        if reply.status().is_redirection() {
            let next = reply.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| invalid!("Yönlendirme adresi yok."))?;
            url = url.join(next).map_err(|_| invalid!("Yönlendirme adresi geçersiz."))?;
            continue;
        }
        if reply.status() != 200 { return Err(invalid!("Üretilen dosya alınamadı (HTTP {}).", reply.status().as_u16())); }
        job.check()?;
        let mut bytes = Vec::new();
        reply.body_mut().as_reader().take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|_| invalid!("Üretilen dosya yarıda kesildi."))?;
        if bytes.len() as u64 > MAX_BYTES { return Err(invalid!("Üretilen dosya 300 MB sınırını aşıyor.")); }
        return Ok(bytes);
    }
    Err(invalid!("Dosya adresi çok kez yönlendirildi."))
}

fn decode(data: &Value) -> Result<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(data.as_str().unwrap_or("")).ok().filter(|b| !b.is_empty()).ok_or_else(|| invalid!("Servis dosya göndermedi."))
}

fn ending(bytes: &[u8]) -> &'static str {
    match bytes { [0x89, b'P', b'N', b'G', ..] => "png", [0xff, 0xd8, ..] => "jpg", [b'R', b'I', b'F', b'F', ..] => "webp", [_, _, _, _, b'f', b't', b'y', b'p', ..] => "mp4", _ => "mp3" }
}

/// Dosyayı lisans kaydıyla kitaplığa ekler. `ident` aynıysa önceki dosya kullanılır.
fn keep(tool: &Tool, ident: &str, kind: &str, title: &str, bytes: &[u8]) -> Result<i64> {
    let path: PathBuf = config::assets().join(format!("{}.{}", uuid::Uuid::new_v4().simple(), ending(bytes)));
    std::fs::File::create(&path)?.write_all(bytes)?;
    stock::register(&path, &Asset { provider: tool.id.into(), provider_id: ident.into(), kind: kind.into(), title: title.into(), author: tool.name.into(), page_url: String::new(),
        license: format!("Yapay zekâ üretimi ({} koşulları)", tool.name), license_url: tool.terms.into(), credit: format!("Yapay zekâ ile üretildi: {}", tool.name), ..Default::default() })
}
fn known(tool: &Tool, ident: &str) -> Result<Option<i64>> {
    Ok(db::conn()?.query_opt("SELECT id FROM assets WHERE provider=$1 AND provider_id=$2", &[&tool.id, &ident])?.map(|r| r.get(0)))
}
fn ident(parts: &[&str]) -> String { hex::encode(Sha256::digest(parts.join("\n")))[..32].to_string() }
fn used(tool: &Tool, model: &str, cost: Option<f64>, began: Instant) -> Used { Used { connection: tool.name.into(), model: model.into(), cost, seconds: began.elapsed().as_secs_f64(), ..Default::default() } }

// ---- Seslendirme ----

/// Okunacak metin: altyazıların kendisi. Köşeli ayraç serviste okuma komutu sayıldığı için değiştirilir.
pub fn script(scenes: &[Scene]) -> String { scenes.iter().map(|s| collapse(&s.text)).collect::<Vec<_>>().join(" ").replace('[', "(").replace(']', ")") }

/// Her sahnenin ilk harfinin okunduğu an. Servisin harf zamanları metinle örtüşmüyorsa None.
pub fn starts(scenes: &[Scene], alignment: &Value) -> Option<Vec<f64>> {
    let letters: Vec<&str> = alignment["characters"].as_array()?.iter().filter_map(Value::as_str).collect();
    let times: Vec<f64> = alignment["character_start_times_seconds"].as_array()?.iter().filter_map(Value::as_f64).collect();
    if letters.len() != times.len() || letters.concat() != script(scenes) { return None; }
    // Parça birden çok harf taşıyabilir; konum harf sayısıyla bulunur.
    let mut at = Vec::new();
    for (letter, time) in letters.iter().zip(&times) { at.extend(std::iter::repeat_n(*time, letter.chars().count())); }
    let mut place = 0;
    scenes.iter().map(|s| { let t = at.get(place).copied(); place += collapse(&s.text).chars().count() + 1; t }).collect()
}

/// Metni seslendirir. (medya numarası, sahne başlangıçları veya None)
pub fn speak(offer: &Value, title: &str, scenes: &[Scene], job: &Job, log: &mut Vec<Used>) -> Result<(i64, Option<Vec<f64>>)> {
    let text = |k: &str| offer[k].as_str().unwrap_or("");
    let (tool, model, voice, script) = (tool(text("tool"))?, text("model"), text("voice"), script(scenes));
    let ident = ident(&["ses", text("token"), model, voice, &script]);
    if let Some(id) = known(tool, &ident)? { return Ok((id, None)); }
    let mut body = json!({"text": script, "model_id": model});
    // Eski çok dilli model dil kodunu kabul etmez, dili metinden anlar.
    if model != "eleven_multilingual_v2" { body["language_code"] = json!("tr"); }
    let began = Instant::now();
    let data = call(tool, &format!("{}/v1/text-to-speech/{voice}/with-timestamps?output_format=mp3_44100_128", tool.base()), Some(&body), Some(job)).map_err(Error::from)?;
    let id = keep(tool, &ident, "audio", &format!("Seslendirme: {title}"), &decode(&data["audio_base64"])?)?;
    log.push(used(tool, model, None, began));
    Ok((id, starts(scenes, &data["alignment"])))
}

/// Hesaptaki sesler; Türkçesi doğrulanmış olanlar önce.
pub fn voices() -> Result<Vec<Value>> {
    let tool = tool("elevenlabs")?;
    if config::key(tool.env).is_empty() { return Err(invalid!("Önce {} anahtarınızı girin.", tool.name)); }
    let (mut out, mut next) = (Vec::<Value>::new(), String::new());
    for _ in 0..3 {
        let mut url = Url::parse(&format!("{}/v2/voices?page_size=100", tool.base())).unwrap();
        if !next.is_empty() { url.query_pairs_mut().append_pair("next_page_token", &next); }
        let data = call(tool, url.as_str(), None, None).map_err(Error::from)?;
        for v in data["voices"].as_array().into_iter().flatten() {
            let Some(id) = v["voice_id"].as_str() else { continue };
            let turkish = v["verified_languages"].as_array().into_iter().flatten().any(|l| l["language"] == "tr") || v["labels"]["language"] == "tr";
            out.push(json!({"id": id, "name": head(v["name"].as_str().unwrap_or(id), 120), "about": head(v["description"].as_str().unwrap_or(""), 200), "turkish": turkish, "preview": v["preview_url"].as_str().filter(|u| u.starts_with("https://"))}));
        }
        next = data["next_page_token"].as_str().unwrap_or("").to_string();
        if data["has_more"] != true || next.is_empty() { break; }
    }
    out.sort_by_key(|v| v["turkish"] != true);
    Ok(out)
}

// ---- Görsel ve video ----

/// Bir çekimi üretir ve kitaplığa ekler.
pub fn picture(offer: &Value, pick: &Value, job: &Job, log: &mut Vec<Used>) -> Answer<i64> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let (tool, model, video, prompt) = (tool(&text(&offer["tool"]))?, text(&offer["model"]), offer["kind"] == "video", text(&pick["prompt"]));
    let seconds = pick["seconds"].as_i64().unwrap_or(0);
    let ident = ident(&[&text(&offer["kind"]), &text(&offer["token"]), &model, &pick["first"].to_string(), &seconds.to_string(), &prompt]);
    if let Some(id) = known(tool, &ident)? { return Ok(id); }
    let (base, began) = (tool.base(), Instant::now());
    let send = |path: &str, body: Value| call(tool, &format!("{base}{path}"), Some(&body), Some(job));
    let (bytes, cost) = match (tool.id, video) {
        ("openai", _) => (decode(&send("/v1/images/generations", json!({"model": model, "prompt": prompt, "size": "1088x1920", "quality": "medium", "output_format": "jpeg"}))?["data"][0]["b64_json"])?, None),
        ("google", false) => {
            let data = send("/v1beta/interactions", json!({"model": model, "input": prompt, "store": false, "response_format": {"type": "image", "mime_type": "image/jpeg", "aspect_ratio": "9:16", "image_size": "2K"}}))?;
            (decode(&output(&data, "image", tool)?["data"])?, None)
        }
        ("google", true) => {
            // 4 MB'ı aşan video yanıtın içinde gelmez; dosya adresiyle istenir.
            let data = send("/v1beta/interactions", json!({"model": model, "input": prompt, "response_format": {"type": "video", "aspect_ratio": "9:16", "duration": format!("{seconds}s"), "delivery": "uri"}}))?;
            let uri = text(&output(&data, "video", tool)?["uri"]);
            let file = uri.split_once("/files/").map(|t| t.1.split([':', '?', '/']).next().unwrap_or("")).filter(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).ok_or_else(|| invalid!("Google üretilen videonun adresini bildirmedi."))?;
            let at = format!("{base}/v1beta/files/{file}");
            poll(tool, &at, job, |v| match v["state"].as_str() { Some("ACTIVE") => Ok(Some(())), Some("FAILED") => Err(Trouble::Refused("Google videoyu tamamlayamadı.".into())), _ => Ok(None) })?;
            (fetch(tool, &format!("{at}:download?alt=media"), true, job)?, None)
        }
        ("flux", _) => {
            let body = if video { json!({"prompt": prompt, "aspect_ratio": "9:16", "duration": seconds, "resolution": "hd"}) } else { json!({"prompt": prompt, "aspect_ratio": "9:16", "resolution": "2MP", "output_format": "jpeg"}) };
            let task = send(&format!("/v1/{model}"), body)?;
            let link = poll(tool, &text(&task["polling_url"]), job, |v| match v["status"].as_str().unwrap_or("") {
                "Ready" => Ok(Some(text(&v["result"]["sample"]))),
                s @ ("Request Moderated" | "Content Moderated" | "Error" | "Failed" | "Task not found") => Err(Trouble::Refused(format!("FLUX bu tarifi üretmedi ({s})."))),
                _ => Ok(None),
            })?;
            (fetch(tool, &link, false, job)?, task["cost"].as_f64().map(|c| c / 100.0)) // 1 kredi 0,01 dolardır.
        }
        ("runway", _) => {
            let task = send("/v1/text_to_video", json!({"model": model, "promptText": head(&prompt, 1000), "ratio": "720:1280", "duration": seconds}))?;
            let id = text(&task["id"]);
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return Err(invalid!("Runway iş numarası bildirmedi.").into()); }
            let link = poll(tool, &format!("{base}/v1/tasks/{id}"), job, |v| match v["status"].as_str().unwrap_or("") {
                "SUCCEEDED" => Ok(Some(text(&v["output"][0]))),
                "FAILED" | "CANCELLED" => Err(Trouble::Refused(format!("Runway bu tarifi üretmedi. {}", head(v["failure"].as_str().unwrap_or(""), 200)))),
                _ => Ok(None),
            })?;
            (fetch(tool, &link, false, job)?, None)
        }
        _ => return Err(invalid!("{} bu iş için kullanılamaz.", tool.name).into()),
    };
    let id = keep(tool, &ident, if video { "video" } else { "image" }, &prompt, &bytes)?;
    log.push(used(tool, &model, cost, began));
    Ok(id)
}

/// Google yanıtındaki son görsel veya video.
fn output<'a>(data: &'a Value, kind: &str, tool: &Tool) -> Answer<&'a Value> {
    data["steps"].as_array().into_iter().flatten().filter(|s| s["type"] == "model_output").flat_map(|s| s["content"].as_array().into_iter().flatten()).rfind(|c| c["type"] == kind)
        .ok_or_else(|| Trouble::Refused(format!("{} bu tarif için dosya üretmedi.", tool.name)))
}

/// Çekim süresini aracın üretebildiği tam saniyeye çevirir.
pub fn seconds(tool: &Tool, length: f64) -> i64 { (round3(length).ceil() as i64).clamp(tool.length.0, tool.length.1) }
