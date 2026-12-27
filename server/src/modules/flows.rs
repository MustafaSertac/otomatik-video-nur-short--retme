//! Akış motoru: konudan videoya adımlar, onay durakları, yeniden yapma ve sürdürme.
use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ai::Used;
use super::jobs::{self, Job};
use super::steps;
use crate::error::{Error, Result};
use crate::text::{collapse, head};
use crate::{db, invalid, missing};

/// Adımlar sabit sıradadır; doğrulama adımları atlanamaz. “ses” yalnız yapay ses seçiliyse çalışır.
pub const STEPS: [&str; 9] = ["konu", "kesit", "kaynak", "senaryo", "kontrol", "ses", "goruntu", "uretim", "teslim"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Step {
    /// Adım bitince onay beklenir.
    pub gate: bool,
    pub note: String,
    pub connection: Option<i64>,
}

/// kind: sor, sade, stok, karisik, kitaplik, animasyon, blender, gorsel, video (son ikisi ücretli araçla üretilir)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Visual {
    pub kind: String,
    /// Animasyon stili; boşsa yapay zekâ üç stil önerir. blender türünde boş: hazır klipler, "ozel": kurulu Blender.
    pub style: String,
    /// Sırayla kullanılacak kısa liste.
    pub list: Vec<String>,
}
impl Default for Visual { fn default() -> Self { Visual { kind: "sade".into(), style: String::new(), list: vec![] } } }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub steps: BTreeMap<String, Step>,
    pub visual: Visual,
    /// Boşsa Ayarlar'daki genel yöntem kullanılır.
    pub access: String,
    /// sohbet, kitap veya boş (hepsi)
    pub source: String,
    /// Boşsa kayıttaki özgün ses, "yapay" ise Ayarlar'da seçilen ses.
    pub voice: String,
    pub target: f64,
    /// Doluysa akış bu adımdan sonra biter.
    pub stop_after: String,
}
impl Default for Config {
    fn default() -> Self { Config { steps: Default::default(), visual: Default::default(), access: String::new(), source: String::new(), voice: String::new(), target: 45.0, stop_after: String::new() } }
}

impl Config {
    pub fn step(&self, name: &str) -> Step { self.steps.get(name).cloned().unwrap_or_default() }
    pub fn check(&self) -> Result<()> {
        if self.steps.keys().any(|k| !STEPS.contains(&k.as_str())) || !(self.stop_after.is_empty() || self.stop_after != "ses" && STEPS.contains(&self.stop_after.as_str())) { return Err(invalid!("Akışta bilinmeyen bir adım var.")); }
        if self.steps.values().any(|s| s.note.chars().count() > 2000) { return Err(invalid!("Ek talimat en çok 2000 harf olabilir.")); }
        if !["", "cli", "api", "coklu", "yerel"].contains(&self.access.as_str()) { return Err(invalid!("Erişim yöntemi geçersiz.")); }
        if !["", "sohbet", "kitap"].contains(&self.source.as_str()) { return Err(invalid!("Kaynak seçimi geçersiz.")); }
        if !["", "yapay"].contains(&self.voice.as_str()) { return Err(invalid!("Ses seçimi geçersiz.")); }
        if !["sor", "sade", "stok", "karisik", "kitaplik", "animasyon", "blender", "gorsel", "video"].contains(&self.visual.kind.as_str()) { return Err(invalid!("Görüntü tercihi geçersiz.")); }
        if !(15.0..=120.0).contains(&self.target) { return Err(invalid!("Hedef süre 15 ile 120 saniye arasında olmalı.")); }
        if self.visual.kind == "blender" { return if ["", super::blender::OWN].contains(&self.visual.style.as_str()) { Ok(()) } else { Err(invalid!("3B sahne seçimi geçersiz.")) }; }
        for style in self.visual.list.iter().chain(Some(&self.visual.style).filter(|s| !s.is_empty())) { super::styles::known(style)?; }
        Ok(())
    }
}

pub fn init() -> Result<()> {
    let gates = |names: &[&str]| names.iter().map(|n| (n.to_string(), Step { gate: true, ..Default::default() })).collect::<BTreeMap<_, _>>();
    let drawn = || Visual { kind: "animasyon".into(), style: super::styles::OWN.into(), ..Default::default() };
    let ready = [
        ("yari", "Yarı otomatik", Config { steps: gates(&["kesit", "senaryo", "goruntu", "teslim"]), visual: drawn(), ..Default::default() }),
        ("tam", "Tam otomatik", Config { visual: drawn(), ..Default::default() }),
        ("oneri", "Yalnız öneri", Config { steps: gates(&["kesit", "senaryo"]), stop_after: "senaryo".into(), ..Default::default() }),
    ];
    for (key, name, config) in ready {
        db::execute("INSERT INTO flows(name,builtin,config) VALUES($1,$2,$3) ON CONFLICT(builtin) DO NOTHING", &[&name, &key, &serde_json::to_string(&config)?])?;
    }
    Ok(())
}

/// Kapanan stüdyoda yarım kalan üretimleri sürdürülebilir duruma alır.
pub fn recover() -> Result<()> {
    db::execute("UPDATE runs SET status='durdu',message='Stüdyo kapandığı için durdu. Sürdür düğmesiyle devam eder.',version=version+1,updated=now()
        WHERE status='suruyor' AND NOT EXISTS (SELECT 1 FROM jobs j WHERE j.id=runs.job_id AND j.status='queued')", &[])?;
    Ok(())
}

fn unpack(mut row: Value, fields: &[&str]) -> Result<Value> {
    for f in fields { row[*f] = serde_json::from_str(row[*f].as_str().unwrap_or("null"))?; }
    Ok(row)
}

pub fn flows() -> Result<Vec<Value>> { db::list("SELECT id,name,builtin,config FROM flows ORDER BY id", &[])?.into_iter().map(|r| unpack(r, &["config"])).collect() }
pub fn flow(id: i64) -> Result<Value> { unpack(db::one("SELECT id,name,builtin,config FROM flows WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Akış bulunamadı."))?, &["config"]) }

/// id 0 ise yeni akış açar.
pub fn save_flow(id: i64, name: &str, config: &Config) -> Result<Value> {
    config.check()?;
    let name = head(&collapse(name), 80);
    if name.is_empty() { return Err(invalid!("Akışa bir ad verin.")); }
    let text = serde_json::to_string(config)?;
    if id == 0 { return flow(db::conn()?.query_one("INSERT INTO flows(name,config) VALUES($1,$2) RETURNING id", &[&name, &text])?.get(0)); }
    if db::execute("UPDATE flows SET name=$1,config=$2 WHERE id=$3", &[&name, &text, &id])? == 0 { return Err(missing!("Akış bulunamadı.")); }
    flow(id)
}
pub fn remove_flow(id: i64) -> Result<()> {
    if db::execute("DELETE FROM flows WHERE id=$1 AND builtin IS NULL", &[&id])? == 0 { return Err(invalid!("Hazır akış silinemez.")); }
    Ok(())
}

// ---- Üretimler ----

#[derive(Debug, Clone)]
pub struct Run { pub id: i64, pub topic: String, pub config: Config, pub status: String, pub step: String, pub version: i32, pub project_id: Option<i64>, pub job_id: Option<i64>, pub fixed: bool }

pub fn run(id: i64) -> Result<Run> {
    let r = db::conn()?.query_opt("SELECT id,topic,config,status,step,version,project_id,job_id,fixed FROM runs WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Üretim bulunamadı."))?;
    Ok(Run { id: r.get(0), topic: r.get(1), config: serde_json::from_str(r.get(2))?, status: r.get(3), step: r.get(4), version: r.get(5), project_id: r.get(6), job_id: r.get(7), fixed: r.get(8) })
}

impl Run {
    pub fn output(&self, step: &str) -> Result<Value> {
        let row = db::conn()?.query_opt("SELECT output FROM run_steps WHERE run_id=$1 AND step=$2", &[&self.id, &step])?;
        Ok(row.and_then(|r| r.get::<_, Option<String>>(0)).map(|t| serde_json::from_str(&t)).transpose()?.unwrap_or(Value::Null))
    }
    /// Akış ayarındaki ek talimat ile bu üretime yazılan not.
    pub fn notes(&self, step: &str) -> Result<String> {
        let own: String = db::conn()?.query_opt("SELECT note FROM run_steps WHERE run_id=$1 AND step=$2", &[&self.id, &step])?.map_or(String::new(), |r| r.get(0));
        Ok([self.config.step(step).note, own].into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n"))
    }
}

/// Konu listesinden üretim başlatır; satır başına bir konu.
pub fn start(flow_id: i64, topics: &str, change: Option<Config>) -> Result<Vec<Value>> {
    let flow = flow(flow_id)?;
    let config = match change { Some(c) => c, None => serde_json::from_value(flow["config"].clone())? };
    config.check()?;
    let mut list: Vec<String> = Vec::new();
    for topic in topics.lines().map(|t| head(&collapse(t), 300)).filter(|t| !t.is_empty()) {
        if !list.iter().any(|t| crate::text::fold(t) == crate::text::fold(&topic)) { list.push(topic); }
    }
    if list.is_empty() { return Err(invalid!("En az bir konu yazın.")); }
    if list.len() > 30 { return Err(invalid!("Bir seferde en çok 30 konu başlatılabilir.")); }
    steps::preflight(&config)?;
    let mut ids = Vec::new();
    for (n, topic) in list.iter().enumerate() {
        let mut own = config.clone();
        // Kısa liste varsa stiller konulara sırayla dağıtılır.
        if own.visual.kind == "animasyon" && own.visual.style.is_empty() && !own.visual.list.is_empty() { own.visual.style = own.visual.list[n % own.visual.list.len()].clone(); }
        let id: i64 = db::conn()?.query_one("INSERT INTO runs(flow_name,topic,config,status,step) VALUES($1,$2,$3,'suruyor','konu') RETURNING id",
            &[&flow["name"].as_str().unwrap_or(""), &topic, &serde_json::to_string(&own)?])?.get(0);
        enqueue(id, "konu", "")?;
        ids.push(id);
    }
    ids.into_iter().map(view).collect()
}

/// Adımı ve sonrakileri sıfırlayıp kuyruğa koyar.
fn enqueue(id: i64, step: &str, note: &str) -> Result<()> {
    let at = STEPS.iter().position(|s| *s == step).ok_or_else(|| invalid!("Adım bulunamadı."))?;
    let later: Vec<&str> = STEPS[at + 1..].to_vec();
    let attempt: i32 = db::write(|tx| {
        tx.execute("DELETE FROM run_steps WHERE run_id=$1 AND step=ANY($2)", &[&id, &later])?;
        Ok(tx.query_one("INSERT INTO run_steps(run_id,step,status,note) VALUES($1,$2,'suruyor',$3)
            ON CONFLICT(run_id,step) DO UPDATE SET status='suruyor',note=excluded.note,attention='',attempt=run_steps.attempt+1,updated=now() RETURNING attempt", &[&id, &step, &note])?.get(0))
    })?;
    let kind = match step { "uretim" => "akis-video", "goruntu" if { let v = run(id)?.config.visual; v.kind == "animasyon" || (v.kind == "blender" && v.style == super::blender::OWN) } => "akis-goruntu", "goruntu" if ["gorsel", "video"].contains(&run(id)?.config.visual.kind.as_str()) => "akis-arac", "ses" => "akis-arac", _ => "akis" };
    let version: i32 = db::conn()?.query_one("UPDATE runs SET status='suruyor',step=$2,message='',version=version+1,updated=now() WHERE id=$1 RETURNING version", &[&id, &step])?.get(0);
    let job = jobs::add(kind, json!({"run": id, "step": step, "attempt": attempt, "version": version}), if step == "uretim" { run(id)?.project_id } else { None })?;
    db::execute("UPDATE runs SET job_id=$1 WHERE id=$2 AND version=$3", &[&job["id"].as_i64(), &id, &version])?;
    Ok(())
}

/// Bir adımın sonucu.
pub enum Outcome {
    Done(Value),
    /// Kullanıcının bakması gerekir; tam otomatik modda da durulur.
    Look(Value, String),
    /// Önceki bir adım notla yeniden yapılır.
    Back(&'static str, String),
}

/// Kuyruktaki akış işini yürütür.
pub fn work(job: &Job) -> Result<Value> {
    let (id, step) = (job.payload["run"].as_i64().unwrap_or(0), job.payload["step"].as_str().unwrap_or("").to_string());
    let run = run(id)?;
    let current = |r: &Run| r.status == "suruyor" && r.step == step && job.payload["version"] == r.version;
    if !current(&run) { return Ok(Value::Null); }
    let (began, mut used) = (Instant::now(), Vec::<Used>::new());
    let result = steps::execute(&run, &step, job, &mut used);
    if !current(&self::run(id)?) { return Err(Error::Cancelled); }
    let record = |status: &str, output: Option<&Value>, attention: &str| -> Result<()> {
        db::execute("UPDATE run_steps SET status=$3,output=coalesce($4,output),attention=$5,used=$6,seconds=$7,updated=now() WHERE run_id=$1 AND step=$2",
            &[&id, &step, &status, &output.map(Value::to_string), &attention, &serde_json::to_string(&used)?, &began.elapsed().as_secs_f64()]).map(|_| ())
    };
    match result {
        Ok(Outcome::Done(value)) => {
            // Sade zeminde onaylanacak bir görüntü yoktur; indirilmeden önce onaylanan videolar da ikinci kez sorulmaz.
            if run.config.step(&step).gate && !(step == "goruntu" && (run.config.visual.kind == "sade" || value["approved"] == true)) { record("onay", Some(&value), "")?; state(id, "onay", "")?; }
            else { record("bitti", Some(&value), "")?; forward(id, &step)?; }
        }
        Ok(Outcome::Look(value, why)) => { record("onay", Some(&value), &why)?; state(id, "onay", &why)?; }
        Ok(Outcome::Back(to, note)) => {
            record("bitti", None, &note)?;
            db::execute("UPDATE runs SET fixed=true WHERE id=$1", &[&id])?;
            enqueue(id, to, &note)?;
        }
        Err(Error::Cancelled) => return Err(Error::Cancelled), // Kapanışta recover, iptalde cancel durumu yazar.
        Err(e) => { record("hata", None, &e.to_string())?; state(id, "durdu", &e.to_string())?; return Err(e); }
    }
    // Videonun kaydı işte de durur; adım yenilense bile önceki video bulunur.
    if step == "uretim" { return Ok(self::run(id)?.output("uretim").unwrap_or(Value::Null)); }
    Ok(json!({"run": id, "step": step}))
}

fn state(id: i64, status: &str, message: &str) -> Result<()> {
    db::execute("UPDATE runs SET status=$2,message=$3,version=version+1,updated=now() WHERE id=$1", &[&id, &status, &message]).map(|_| ())
}

fn forward(id: i64, step: &str) -> Result<()> {
    let run = run(id)?;
    let at = STEPS.iter().position(|s| *s == step).unwrap_or(0);
    if run.config.stop_after == step || at + 1 == STEPS.len() { return state(id, "bitti", ""); }
    let next = if STEPS[at + 1] == "ses" && run.config.voice.is_empty() { at + 2 } else { at + 1 };
    enqueue(id, STEPS[next], "")
}

fn guard(id: i64, version: i32) -> Result<Run> {
    let run = run(id)?;
    if run.version != version { return Err(Error::Conflict("Üretim bu arada ilerledi. Sayfa yenilendi, yeniden bakın.".into())); }
    Ok(run)
}

/// Bekleyen adımı onaylar. `choice` adıma göre kullanıcının seçimi veya düzeltmesidir.
pub fn approve(id: i64, step: &str, version: i32, choice: &Value) -> Result<Value> {
    let run = guard(id, version)?;
    if run.status != "onay" || run.step != step { return Err(Error::Conflict("Bu adım onay beklemiyor.".into())); }
    // Aynı anda gelen iki onaydan yalnız biri geçer.
    if db::execute("UPDATE runs SET version=version+1 WHERE id=$1 AND version=$2", &[&id, &version])? == 0 { return guard(id, version).map(|_| Value::Null); }
    match steps::accept(&run, step, run.output(step)?, choice)? {
        Some(output) => {
            db::execute("UPDATE run_steps SET status='bitti',output=$3,updated=now() WHERE run_id=$1 AND step=$2", &[&id, &step, &output.to_string()])?;
            forward(id, step)?;
        }
        None => enqueue(id, step, "")?, // Seçim adımın baştan çalışmasını gerektirir.
    }
    view(id)
}

/// Projesi silinen üretimin sahneleri de gitmiştir; sonraki adımlar yerine senaryodan başlanır.
fn begin<'a>(run: &Run, step: &'a str) -> &'a str {
    let at = |name: &str| STEPS.iter().position(|s| *s == name);
    if run.project_id.is_none() && at(step) > at("senaryo") { "senaryo" } else { step }
}

/// Bir adımı, istenirse notla, yeniden yapar. Sonraki adımlar geçersiz olur.
/// `choice.visual` görüntü tercihini değiştirir, `choice.fresh` çizimi eskisinden değil baştan başlatır.
/// Animasyon stili değişirse çizim her durumda baştan başlar.
pub fn redo(id: i64, step: &str, version: i32, note: &str, choice: &Value) -> Result<Value> {
    let run = guard(id, version)?;
    if run.status == "suruyor" { return Err(invalid!("Önce süren adımın bitmesini bekleyin veya iptal edin.")); }
    if db::one("SELECT 1 AS n FROM run_steps WHERE run_id=$1 AND step=$2", &[&id, &step])?.is_none() { return Err(invalid!("Bu adıma henüz gelinmedi.")); }
    if note.chars().count() > 2000 { return Err(invalid!("Not en çok 2000 harf olabilir.")); }
    let mut config = run.config.clone();
    // Önerilenlerden kendiliğinden seçilen stil ayarda boş durur; revize aynı stilde sürsün.
    if config.visual.kind == "animasyon" && config.visual.style.is_empty() { config.visual.style = run.output("goruntu")?["style"].as_str().unwrap_or("").into(); }
    let style = config.visual.style.clone();
    if !choice["visual"].is_null() { config.visual = serde_json::from_value(choice["visual"].clone())?; config.check()?; steps::preflight(&config)?; }
    // Yarım kalan izin yeni öneriyi engellemesin.
    if ["ses", "goruntu"].contains(&step) { db::execute("UPDATE run_steps SET output=NULL WHERE run_id=$1 AND step=$2", &[&id, &step])?; }
    if choice["fresh"] == true || (config.visual.kind == "animasyon" && config.visual.style != style) { super::animate::fresh(id)?; }
    db::execute("UPDATE runs SET fixed=false,config=$2 WHERE id=$1", &[&id, &serde_json::to_string(&config)?])?;
    enqueue(id, begin(&run, step), note.trim())?;
    view(id)
}

/// Duran üretimi kaldığı adımdan sürdürür; biten adımlar yeniden yapılmaz.
pub fn resume(id: i64, version: i32) -> Result<Value> {
    let run = guard(id, version)?;
    if !["durdu", "iptal"].contains(&run.status.as_str()) { return Err(invalid!("Bu üretim zaten sürüyor veya bitti.")); }
    let note: String = db::conn()?.query_opt("SELECT note FROM run_steps WHERE run_id=$1 AND step=$2", &[&id, &run.step])?.map_or(String::new(), |r| r.get(0));
    enqueue(id, begin(&run, &run.step), &note)?;
    view(id)
}

pub fn cancel(id: i64) -> Result<Value> {
    let run = run(id)?;
    if ["bitti", "iptal"].contains(&run.status.as_str()) { return view(id); }
    state(id, "iptal", "İptal edildi")?;
    db::execute("UPDATE run_steps SET status='iptal' WHERE run_id=$1 AND status='suruyor'", &[&id])?;
    if let Some(job) = run.job_id { jobs::cancel(job)?; }
    view(id)
}

pub fn remove(id: i64) -> Result<()> {
    cancel(id)?;
    db::execute("DELETE FROM runs WHERE id=$1", &[&id])?;
    Ok(())
}

pub fn view(id: i64) -> Result<Value> {
    let mut row = unpack(db::one("SELECT id,flow_name,topic,config,status,step,message,version,project_id,job_id,created,updated FROM runs WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Üretim bulunamadı."))?, &["config"])?;
    let done = db::list("SELECT step,status,attempt,note,output,attention,used,seconds,updated FROM run_steps WHERE run_id=$1", &[&id])?;
    row["steps"] = done.into_iter().map(|r| unpack(r, &["output", "used"])).collect::<Result<Vec<_>>>()?.into();
    row["films"] = row["project_id"].as_i64().map(super::projects::films).transpose()?.unwrap_or_default().into();
    row["job"] = row["job_id"].as_i64().map(jobs::get).transpose().unwrap_or_default().unwrap_or(Value::Null);
    Ok(row)
}

pub fn listing() -> Result<Value> {
    let rows = db::list("SELECT r.id,r.flow_name,r.topic,r.status,r.step,r.message,r.project_id,r.updated,p.title,j.progress,j.message AS job_message
        FROM runs r LEFT JOIN projects p ON p.id=r.project_id LEFT JOIN jobs j ON j.id=r.job_id AND r.status='suruyor' ORDER BY r.id DESC LIMIT 200", &[])?;
    Ok(json!({"waiting": rows.iter().filter(|r| r["status"] == "onay").count(), "runs": rows}))
}
