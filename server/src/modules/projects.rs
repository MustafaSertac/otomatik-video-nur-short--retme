//! Video projeleri: sahne planı, altyazı bölme, dışa aktarma.
use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::transcripts::Word;
use crate::error::{Error, Result};
use crate::text::{collapse, head, round3};
use crate::{db, invalid, missing};

pub const MAX_CLIP: f64 = 180.0;
pub const LINE: usize = 72;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Speech, Quote }

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit { #[default] Cover, Contain }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
    #[serde(default)]
    pub visual: String,
    #[serde(default)]
    pub estimated: bool,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub source_ref: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub asset_id: Option<i64>,
    #[serde(default)]
    pub asset_start: f64,
    #[serde(default)]
    pub fit: Fit,
}

/// Yapay seslendirme. Varsa kayıttaki ses yerine bu çalınır, süre ve sahne zamanları buna göredir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub asset_id: i64,
    pub duration: f64,
    pub name: String,
    /// Sahnelerin kayıttaki başlangıcı ve tahmini olup olmadığı; özgün sese dönülünce kullanılır.
    pub origin: Vec<(f64, bool)>,
}

fn yes() -> bool { true }
fn dim() -> f64 { 0.25 }
fn quiet() -> f64 { -24.0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub scenes: Vec<Scene>,
    #[serde(default = "yes")]
    pub captions: bool,
    #[serde(default = "dim")]
    pub dim: f64,
    #[serde(default)]
    pub ambience_id: Option<i64>,
    #[serde(default = "quiet")]
    pub ambience_db: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

impl Plan {
    pub fn new(scenes: Vec<Scene>) -> Self { Plan { scenes, captions: true, dim: dim(), ambience_id: None, ambience_db: quiet(), voice: None } }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub title: String,
    pub recording_id: i64,
    pub start: f64,
    pub end: f64,
    pub plan: Plan,
    pub version: i32,
    pub created: String,
    pub updated: String,
    pub recording_title: String,
    #[serde(skip_serializing, default)]
    pub recording_path: String,
    pub recording_credit: String,
    pub recording_duration: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub draft: bool,
    pub gaps: i64,
}

pub fn millis(value: f64) -> Result<i64> {
    if !(0.0..360_000.0).contains(&value) { return Err(invalid!("Süre saniye olarak 0 ile 360000 arasında olmalı.")); }
    Ok((value * 1000.0).round_ties_even() as i64)
}

fn stamp(ms: i64) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Sahne zamanlarını denetler ve her sahne için bir SRT kaydı üretir.
pub fn render_srt(scenes: &[Scene], duration: f64) -> Result<String> {
    if scenes.is_empty() { return Err(invalid!("En az bir sahne olmalı.")); }
    let (mut last, mut blocks) = (0, Vec::new());
    for (i, s) in scenes.iter().enumerate() {
        let n = i + 1;
        if s.id != n { return Err(invalid!("Sahne numarası {n} olmalı.")); }
        let (start, end) = (millis(s.start_sec)?, millis(s.end_sec)?);
        if start != last || end <= start { return Err(invalid!("Sahne {n} için boşluk, çakışma veya geçersiz süre var.")); }
        let text = collapse(&s.text);
        if text.is_empty() || text.contains("-->") { return Err(invalid!("Sahne {n} için altyazı metnini kontrol edin.")); }
        blocks.push(format!("{n}\n{} --> {}\n{text}\n", stamp(start), stamp(end)));
        last = end;
    }
    if last != millis(duration)? { return Err(invalid!("Son sahne hedef sürede bitmiyor.")); }
    Ok(blocks.join("\n"))
}

/// Planı düzeltir ve kurallara uymuyorsa geri çevirir.
pub fn check(mut plan: Plan, duration: f64) -> Result<Plan> {
    if plan.scenes.len() > 120 { return Err(invalid!("En çok 120 sahne olabilir.")); }
    if !(0.0..=0.8).contains(&plan.dim) || !(-50.0..=0.0).contains(&plan.ambience_db) { return Err(invalid!("Karartma veya ses düzeyi sınır dışında.")); }
    for s in &mut plan.scenes {
        s.text = collapse(&s.text);
        if s.text.is_empty() || s.text.contains("-->") { return Err(invalid!("Altyazı boş olamaz.")); }
        if s.text.chars().count() > 400 || s.visual.chars().count() > 400 || s.source_ref.chars().count() > 300 {
            return Err(invalid!("Sahne {}: metin çok uzun.", s.id));
        }
        if s.asset_start < 0.0 || !s.asset_start.is_finite() { return Err(invalid!("Klip başlangıcı sıfırdan küçük olamaz.")); }
        if s.kind == Kind::Speech { s.verified = false; }
        if s.verified && s.source_ref.trim().is_empty() { return Err(invalid!("Sahne {}: doğrulanan alıntı için eser ve sayfa yazın.", s.id)); }
    }
    render_srt(&plan.scenes, duration)?;
    Ok(plan)
}

/// Metni anlam sınırlarına öncelik vererek altyazı boyunda parçalara böler.
pub fn split_text(text: &str, limit: usize) -> Vec<String> {
    let all: Vec<&str> = text.split_whitespace().collect();
    let (mut words, mut parts) = (all.as_slice(), Vec::new());
    while !words.is_empty() {
        let (mut size, mut best, mut score) = (0, 1, -1i64);
        for (i, word) in words.iter().enumerate() {
            size += word.chars().count() + usize::from(i > 0);
            if size > limit && i > 0 { break; }
            let bonus = if word.ends_with(['.', '!', '?', '…']) { 40 } else if word.ends_with([',', ';', ':']) { 22 } else { 0 };
            if size as i64 + bonus >= score { (best, score) = (i + 1, size as i64 + bonus); }
        }
        if words.iter().map(|w| w.chars().count()).sum::<usize>() + words.len() - 1 <= limit {
            best = words.len();
        } else if words.len() - best == 1 && best > 2 {
            best -= 1; // Son satırda tek kelime bırakma.
        }
        parts.push(words[..best].join(" "));
        words = &words[best..];
    }
    parts
}

pub fn autoplan(recording: i64, start: f64, end: f64) -> Result<Plan> {
    let rows = db::conn()?.query("SELECT start,\"end\",text,words FROM segments WHERE recording_id=$1 AND \"end\">$2 AND start<$3 ORDER BY start,id", &[&recording, &start, &end])?;
    let mut pieces: Vec<(f64, String, bool)> = Vec::new();
    for row in &rows {
        let (from, to, text): (f64, f64, &str) = (row.get(0), row.get(1), row.get(2));
        let mut words: Vec<Word> = row.get::<_, Option<&str>>(3).map(serde_json::from_str).transpose()?.unwrap_or_default();
        let mut tokens: Vec<&str> = text.split_whitespace().collect();
        let aligned = words.len() == tokens.len();
        if aligned {
            let kept: Vec<usize> = (0..words.len()).filter(|&i| words[i].0 >= start - 0.05 && words[i].1 <= end + 0.05).collect();
            if kept.is_empty() { continue; }
            tokens = kept.iter().map(|&i| tokens[i]).collect();
            words = kept.iter().map(|&i| words[i].clone()).collect();
        } else if to.min(end) - from.max(start) < (to - from) * 0.5 {
            continue; // Kelime zamanı yokken yarım satırın metni tahmin edilmez.
        }
        let letters = |s: &str| s.split_whitespace().map(|w| w.chars().count()).sum::<usize>();
        let total = tokens.iter().map(|t| t.chars().count()).sum::<usize>();
        let (mut at, mut used) = (0, 0);
        for part in split_text(&tokens.join(" "), LINE) {
            let begin = if aligned { words[at].0 } else { from + (to - from) * used as f64 / total as f64 };
            at += part.split_whitespace().count();
            let estimated = !aligned && used > 0;
            used += letters(&part);
            pieces.push((begin, part, estimated));
        }
    }
    if pieces.is_empty() { return Err(invalid!("Bu aralıkta tam bir konuşma satırı yok. Aralığı genişletin.")); }
    let duration = round3(end - start);
    let mut marks = vec![0.0];
    for (begin, _, _) in &pieces[1..] {
        marks.push(round3((begin - start).max(marks.last().unwrap() + 0.2).min(duration)));
    }
    let mut scenes: Vec<Scene> = Vec::new();
    for (i, (_, text, estimated)) in pieces.into_iter().enumerate() {
        let stop = marks.get(i + 1).copied().unwrap_or(duration);
        if stop - marks[i] < 0.05 && let Some(last) = scenes.last_mut() {
            last.text = format!("{} {text}", last.text);
            continue;
        }
        scenes.push(Scene { id: scenes.len() + 1, start_sec: marks[i], end_sec: stop, text, estimated, ..Default::default() });
    }
    scenes.last_mut().unwrap().end_sec = duration;
    check(Plan::new(scenes), duration)
}

pub fn range(recording: i64, start: f64, end: f64) -> Result<(f64, f64)> {
    let row = db::conn()?.query_opt("SELECT duration FROM recordings WHERE id=$1", &[&recording])?.ok_or_else(|| missing!("Kayıt bulunamadı."))?;
    let (start, end) = (millis(start)? as f64 / 1000.0, (millis(end)? as f64 / 1000.0).min(round3(row.get(0))));
    if !(1.0..=MAX_CLIP).contains(&(end - start)) { return Err(invalid!("Kesit 1 ile {MAX_CLIP} saniye arasında olmalı.")); }
    Ok((start, end))
}

pub fn create(title: &str, recording: i64, start: f64, end: f64) -> Result<Project> {
    let (start, end) = range(recording, start, end)?;
    let plan = autoplan(recording, start, end)?;
    insert(title, recording, start, end, &plan)
}

pub fn insert(title: &str, recording: i64, start: f64, end: f64, plan: &Plan) -> Result<Project> {
    let mut title = head(&collapse(title), 160);
    if title.is_empty() { title = plan.scenes[0].text.split_whitespace().take(7).collect::<Vec<_>>().join(" "); }
    let id = db::conn()?.query_one("INSERT INTO projects(title,recording_id,start,\"end\",plan) VALUES($1,$2,$3,$4,$5) RETURNING id",
        &[&title, &recording, &start, &end, &serde_json::to_string(plan)?])?.get(0);
    get(id)
}

pub fn get(id: i64) -> Result<Project> {
    let mut row = db::one("SELECT p.*, r.title AS recording_title, r.path AS recording_path, r.credit AS recording_credit, r.duration AS recording_duration,
        (SELECT count(*) FROM segments s WHERE s.recording_id=p.recording_id AND s.gap=1 AND s.start>p.start+.05 AND s.start<p.\"end\") AS gaps
        FROM projects p JOIN recordings r ON r.id=p.recording_id WHERE p.id=$1", &[&id])?.ok_or_else(|| missing!("Proje bulunamadı."))?;
    row["plan"] = serde_json::from_str(row["plan"].as_str().unwrap_or("null"))?;
    let mut project: Project = serde_json::from_value(row)?;
    project.duration = project.plan.voice.as_ref().map_or(round3(project.end - project.start), |v| v.duration);
    project.draft = is_draft(&project.plan);
    Ok(project)
}

pub fn is_draft(plan: &Plan) -> bool { plan.scenes.iter().any(|s| s.kind == Kind::Quote && !s.verified) }

/// Projenin videoları, yeniden eskiye: elle veya akışla üretilmiş olabilir. Revize edilince eskisi de kalır.
const FILMS: &str = "SELECT f.result FROM (SELECT result,created AS at FROM jobs WHERE project_id=p.id AND kind IN ('render','akis-video') AND status='done' AND result LIKE '%\"file\"%'
    UNION ALL SELECT s.output,s.updated FROM run_steps s JOIN runs r ON r.id=s.run_id WHERE r.project_id=p.id AND s.step='uretim' AND s.status='bitti') f
    ORDER BY f.at DESC";

fn with_film(mut row: Value) -> Value {
    row["film"] = row["film"].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
    row
}

pub fn films(id: i64) -> Result<Vec<Value>> {
    let mut seen = BTreeSet::new();
    Ok(db::list(&format!("SELECT x.result AS film FROM projects p, LATERAL ({FILMS}) x WHERE p.id=$1"), &[&id])?.into_iter().map(|r| with_film(r)["film"].take())
        .filter(|f| f["file"].as_str().is_some_and(|n| seen.insert(n.to_string()) && crate::config::outputs().join(n).is_file())).collect())
}

pub fn listing() -> Result<Vec<Value>> {
    Ok(db::list(&format!("SELECT p.id,p.title,p.version,p.updated,p.\"end\"-p.start AS duration,r.title AS recording_title,({FILMS} LIMIT 1) AS film,
          (SELECT r.id FROM runs r WHERE r.project_id=p.id ORDER BY r.id DESC LIMIT 1) AS run_id
        FROM projects p JOIN recordings r ON r.id=p.recording_id ORDER BY p.updated DESC, p.id DESC LIMIT 200"), &[])?.into_iter().map(with_film).collect())
}

/// Sahnelere yeni başlangıç zamanları verir.
fn retime(scenes: &mut [Scene], starts: &[(f64, bool)], duration: f64) {
    for i in 0..scenes.len() {
        (scenes[i].start_sec, scenes[i].estimated) = starts[i];
        scenes[i].end_sec = starts.get(i + 1).map_or(duration, |s| s.0);
    }
}

/// Projeyi yapay sesle eşler. `starts`: sahne başlangıçları ve tahmini olup olmadığı.
pub fn set_voice(p: &Project, asset_id: i64, name: &str, duration: f64, starts: &[(f64, bool)]) -> Result<()> {
    if starts.len() != p.plan.scenes.len() { return Err(invalid!("Sahneler seslendirmeden sonra değişti. Seslendirme adımını yeniden yapın.")); }
    let mut plan = p.plan.clone();
    let origin = match plan.voice.take() { Some(v) if v.origin.len() == starts.len() => v.origin, _ => plan.scenes.iter().map(|s| (s.start_sec, s.estimated)).collect() };
    retime(&mut plan.scenes, starts, duration);
    plan.voice = Some(Voice { asset_id, duration, name: name.into(), origin });
    write(p, &check(plan, duration)?)
}

/// Yapay sesi kaldırır; sahneler kayıttaki zamanlarına döner. Sahne sayısı değiştiyse sesten yeniden kurulur.
pub fn drop_voice(p: &Project) -> Result<()> {
    let mut plan = p.plan.clone();
    let Some(voice) = plan.voice.take() else { return Ok(()) };
    let length = round3(p.end - p.start);
    if voice.origin.len() == plan.scenes.len() { retime(&mut plan.scenes, &voice.origin, length); } else { plan.scenes = autoplan(p.recording_id, p.start, p.end)?.scenes; }
    write(p, &check(plan, length)?)
}

fn write(p: &Project, plan: &Plan) -> Result<()> {
    if db::execute("UPDATE projects SET plan=$1,version=version+1,updated=CURRENT_TIMESTAMP WHERE id=$2 AND version=$3", &[&serde_json::to_string(plan)?, &p.id, &p.version])? == 0 { return Err(Error::Conflict("Proje bu arada değişti. Yeniden deneyin.".into())); }
    Ok(())
}

/// Planı kaydeder. Aralık değişirse sahneler yeni sesten kurulur.
pub fn save(id: i64, version: i32, title: &str, start: f64, end: f64, plan: Plan) -> Result<Project> {
    let old = get(id)?;
    let (start, end) = range(old.recording_id, start, end)?;
    let plan = if (start, end) != (old.start, old.end) {
        Plan { scenes: autoplan(old.recording_id, start, end)?.scenes, voice: None, ..plan }
    } else {
        // Yapay ses buradan değiştirilemez; set_voice ve drop_voice kullanılır.
        check(Plan { voice: old.plan.voice.clone(), ..plan }, old.duration)?
    };
    let wanted: BTreeSet<i64> = plan.scenes.iter().filter_map(|s| s.asset_id).chain(plan.ambience_id).collect();
    let known: HashMap<i64, String> = db::conn()?.query("SELECT id,kind FROM assets WHERE id=ANY($1)", &[&wanted.iter().copied().collect::<Vec<_>>()])?
        .iter().map(|r| (r.get(0), r.get(1))).collect();
    if known.len() != wanted.len() { return Err(invalid!("Seçilen görüntü veya ses kitaplıkta yok.")); }
    if plan.scenes.iter().filter_map(|s| s.asset_id).any(|a| known[&a] == "audio") || plan.ambience_id.is_some_and(|a| known[&a] != "audio") {
        return Err(invalid!("Sahneye görüntü, ortam sesine ses dosyası seçin."));
    }
    let title = Some(head(&collapse(title), 160)).filter(|t| !t.is_empty()).unwrap_or(old.title);
    let changed = db::execute("UPDATE projects SET title=$1,start=$2,\"end\"=$3,plan=$4,version=version+1,updated=CURRENT_TIMESTAMP WHERE id=$5 AND version=$6",
        &[&title, &start, &end, &serde_json::to_string(&plan)?, &id, &version])?;
    if changed == 0 { return Err(Error::Conflict("Proje başka bir sekmede değişti. Sayfayı yenileyin.".into())); }
    get(id)
}

pub fn remove(id: i64) -> Result<()> {
    get(id)?;
    if db::one("SELECT 1 AS n FROM jobs WHERE project_id=$1 AND status IN ('queued','running') LIMIT 1", &[&id])?.is_some() {
        return Err(invalid!("Önce süren video üretimini iptal edin."));
    }
    db::execute("DELETE FROM projects WHERE id=$1", &[&id])?;
    Ok(())
}

pub fn srt(p: &Project) -> Result<String> { render_srt(&p.plan.scenes, p.duration) }

pub fn shotlist(p: &Project) -> Value {
    json!({"project_id": format!("proje-{}", p.id), "version": p.version, "duration_sec": p.duration,
           "source": {"title": p.recording_title, "start_sec": p.start, "end_sec": p.end}, "scenes": p.plan.scenes})
}

pub fn credits(p: &Project) -> Result<String> {
    let mut lines = vec![p.title.clone()];
    if let Some(v) = &p.plan.voice { lines.push(format!("Ses: yapay zekâ seslendirmesi ({})", v.name)); }
    lines.push(format!("{}: {}", if p.plan.voice.is_some() { "Sözün kaynağı" } else { "Ses" }, p.recording_title));
    if !p.recording_credit.is_empty() { lines.push(p.recording_credit.clone()); }
    lines.push(String::new());
    let mut sources: Vec<&str> = Vec::new();
    for s in p.plan.scenes.iter().filter(|s| s.kind == Kind::Quote && s.verified) {
        if !sources.contains(&s.source_ref.as_str()) { sources.push(&s.source_ref); }
    }
    if !sources.is_empty() {
        lines.push("Kaynaklar".into());
        lines.extend(sources.iter().map(|s| s.to_string()));
        lines.push(String::new());
    }
    let mut ids: Vec<i64> = Vec::new();
    for id in p.plan.scenes.iter().filter_map(|s| s.asset_id).chain(p.plan.ambience_id).chain(p.plan.voice.as_ref().map(|v| v.asset_id)) {
        if !ids.contains(&id) { ids.push(id); }
    }
    if !ids.is_empty() { lines.push("Görüntü ve ses".into()); }
    for id in ids {
        let a = super::stock::asset(id)?;
        lines.push([&a.credit, &a.title, &a.license, &a.page_url].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" | "));
    }
    Ok(lines.join("\n").trim().to_string() + "\n")
}
