//! Projeyi depoya kaydetme ve depodaki projeyi geri kurma.
//! Depo herkese açıktır: sohbet sözü yazılmaz, yerine kelime sırası ve metin özeti yazılır.
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::projects::{self, Fit, Kind, Plan, Scene};
use super::seed;
use crate::error::Result;
use crate::{db, invalid, media, missing};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shared { format: u32, title: String, recording: String, start: f64, end: f64, captions: bool, dim: f64, digest: String, scenes: Vec<Shot> }

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    start: f64, end: f64,
    #[serde(skip_serializing_if = "Option::is_none")] text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] words: Option<[usize; 2]>,
    visual: String, estimated: bool, kind: Kind, source_ref: String, verified: bool, fit: Fit, asset_start: f64,
    #[serde(skip_serializing_if = "Option::is_none")] asset: Option<[String; 2]>,
}

fn folder() -> PathBuf { seed::folder().join("projeler") }

/// Aralıktaki özgün sözün kelimeleri.
fn words(recording: i64, start: f64, end: f64) -> Result<Vec<String>> {
    Ok(db::conn()?.query("SELECT text FROM segments WHERE recording_id=$1 AND \"end\">$2 AND start<$3 ORDER BY start,id", &[&recording, &start, &end])?
        .iter().flat_map(|r| r.get::<_, &str>(0).split_whitespace().map(str::to_string).collect::<Vec<_>>()).collect())
}
fn digest(words: &[String]) -> String { hex::encode(Sha256::digest(words.join(" "))) }

fn build(id: i64) -> Result<(String, Shared, Vec<String>)> {
    let p = projects::get(id)?;
    if p.plan.voice.is_some() { return Err(invalid!("Yapay sesle okunan proje depoya kaydedilemez; ses dosyası diğer bilgisayarda bulunmaz. Önce düzenleyicide özgün sese dönün.")); }
    let r = db::conn()?.query_one("SELECT path,source,origin IS NOT NULL FROM recordings WHERE id=$1", &[&p.recording_id])?;
    let (path, source, public): (String, String, bool) = (r.get(0), r.get(1), r.get(2));
    // Yerel dosya yolu herkese açık depoya yazılmaz.
    let key = path.strip_prefix(&media::reference("")).map(str::to_string);
    let Some(key) = key.filter(|_| public) else { return Err(invalid!("Kendi ses dosyanızdan yapılan proje depoya kaydedilemez; ses diğer bilgisayarda bulunmaz.")); };
    let (all, talk, mut notes) = (words(p.recording_id, p.start, p.end)?, source != "kitap", Vec::new());
    let (mut scenes, mut at) = (Vec::new(), 0);
    for s in &p.plan.scenes {
        let mine: Vec<&str> = s.text.split_whitespace().collect();
        let spot = (at..=all.len().saturating_sub(mine.len())).find(|i| all[*i..i + mine.len()].iter().map(String::as_str).eq(mine.iter().copied()));
        if talk && spot.is_none() { return Err(invalid!("{}. sahnenin altyazısı özgün sözden farklı. Sohbet metni depoya yazılamadığı için bu proje kaydedilemez.", s.id)); }
        if let Some(i) = spot { at = i + mine.len(); }
        let asset = match s.asset_id {
            Some(a) => { let a = super::stock::asset(a)?;
                if ["upload", "animasyon", "blender"].contains(&a.provider.as_str()) || super::tools::made(&a.provider) { let n = format!("“{}” dosyası depoya konmaz; diğer bilgisayarda eksik görünür.", a.title); if !notes.contains(&n) { notes.push(n); } None } else { Some([a.provider, a.provider_id]) } }
            None => None,
        };
        scenes.push(Shot { start: s.start_sec, end: s.end_sec, text: (!talk).then(|| s.text.clone()), words: if talk { spot.map(|i| [i, i + mine.len()]) } else { None }, visual: s.visual.clone(), estimated: s.estimated,
            kind: s.kind, source_ref: s.source_ref.clone(), verified: s.verified, fit: s.fit, asset_start: s.asset_start, asset });
    }
    if talk { notes.push("Sohbet sözü yazılmaz. Başlık ve sahne fikirleri yazılır; içlerinde özel bilgi olmadığını kontrol edin.".into()); }
    let shared = Shared { format: 1, title: p.title.clone(), recording: key, start: p.start, end: p.end, captions: p.plan.captions, dim: p.plan.dim, digest: digest(&all), scenes };
    // Ad proje numarasına değil içeriğe bağlıdır: numaralar bilgisayara göre değişir.
    let name = format!("{}-{}.json", crate::text::slug(&p.title), &digest(&[shared.recording.clone(), format!("{:.3}", p.start)])[..6]);
    Ok((name, shared, notes))
}

/// Depoya yazılacak, yani herkese açık olacak içerik.
pub fn preview(id: i64) -> Result<Value> {
    let (name, shared, notes) = build(id)?;
    Ok(json!({"file": format!("seed/projeler/{name}"), "exists": folder().join(&name).is_file(), "notes": notes, "content": serde_json::to_string_pretty(&shared)?}))
}

/// Dosyayı yazar; git işlemi yapmaz.
pub fn write(id: i64) -> Result<Value> {
    let (name, shared, _) = build(id)?;
    std::fs::create_dir_all(folder())?;
    std::fs::write(folder().join(&name), serde_json::to_string_pretty(&shared)? + "\n")?;
    Ok(json!({"file": format!("seed/projeler/{name}")}))
}

fn read(name: &str) -> Result<Shared> {
    if name.contains(['/', '\\', ':']) || !name.ends_with(".json") { return Err(invalid!("Dosya adı geçersiz.")); }
    let text = std::fs::read_to_string(folder().join(name)).map_err(|_| missing!("Depoda bu proje yok."))?;
    let shared: Shared = serde_json::from_str(&text).map_err(|e| invalid!("{name} okunamadı: {e}"))?;
    if shared.format != 1 { return Err(invalid!("{name} daha yeni bir sürümle kaydedilmiş.")); }
    Ok(shared)
}

/// Depodaki projeler; bu bilgisayarda bulunanlar işaretlenir.
pub fn listing() -> Result<Vec<Value>> {
    let mut names: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".json")).collect();
    names.sort();
    names.into_iter().map(|name| Ok(match read(&name) {
        Ok(s) => { let here = db::one("SELECT p.id FROM projects p JOIN recordings r ON r.id=p.recording_id WHERE r.path=$1 AND abs(p.start-$2)<0.01 AND abs(p.\"end\"-$3)<0.01 LIMIT 1", &[&media::reference(&s.recording), &s.start, &s.end])?;
            json!({"file": name, "title": s.title, "duration": s.end - s.start, "project_id": here.map(|r| r["id"].clone())}) }
        Err(e) => json!({"file": name, "error": e.to_string()}),
    })).collect()
}

pub fn load(name: &str) -> Result<Value> {
    let s = read(name)?;
    let recording: i64 = db::conn()?.query_opt("SELECT id FROM recordings WHERE path=$1", &[&media::reference(&s.recording)])?.ok_or_else(|| missing!("Projenin kaydı bu arşivde yok."))?.get(0);
    let all = words(recording, s.start, s.end)?;
    if all.is_empty() { return Err(invalid!("Bu kaydın metni henüz inmedi. Sohbet metni inince yeniden deneyin.")); }
    let same = digest(&all) == s.digest;
    let (mut scenes, mut lost) = (Vec::new(), 0);
    for (i, shot) in s.scenes.into_iter().enumerate() {
        let text = match (shot.text, shot.words) {
            (Some(t), _) => t,
            (None, Some([a, b])) if same && a < b && b <= all.len() => all[a..b].join(" "),
            _ => return Err(invalid!("Kaydın metni proje kaydedildiğinden beri değişmiş; altyazılar güvenle kurulamıyor.")),
        };
        let asset = match shot.asset { Some([p, k]) => { let r = db::conn()?.query_opt("SELECT id FROM assets WHERE provider=$1 AND provider_id=$2", &[&p, &k])?; lost += r.is_none() as i32; r.map(|r| r.get(0)) } None => None };
        scenes.push(Scene { id: i + 1, start_sec: shot.start, end_sec: shot.end, text, visual: shot.visual, estimated: shot.estimated, kind: shot.kind, source_ref: shot.source_ref, verified: shot.verified, asset_id: asset, asset_start: shot.asset_start, fit: shot.fit });
    }
    let plan = projects::check(Plan { captions: s.captions, dim: s.dim, ..Plan::new(scenes) }, crate::text::round3(s.end - s.start))?;
    let p = projects::insert(&s.title, recording, s.start, s.end, &plan)?;
    Ok(json!({"id": p.id, "missing_assets": lost, "changed": !same}))
}
