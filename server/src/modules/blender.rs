//! 3B sahneler. Hazır klipler depoyla gelir ve kurulum istemez; isteğe bağlı Blender aynı sahneleri
//! videoya özel süre ve renkle yeniden çizer. Yapay zekâ Blender kodu yazmaz, yalnız listeden sahne ve renk seçer.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::ai::Used;
use super::flows::{Outcome, Run};
use super::jobs::Job;
use super::projects;
use super::steps;
use super::stock::{self, Asset};
use crate::error::{Error, Result};
use crate::{args, config, db, ffmpeg, invalid};

/// Uzun süre desteklenen sürüm. Özet, blender.org'un yayımladığı blender-5.2.6.sha256 dosyasındandır.
pub const VERSION: &str = "5.2.6";
const URL: &str = "https://download.blender.org/release/Blender5.2/blender-5.2.6-windows-x64.zip";
const DIGEST: &str = "005457c5228eb777adadc3587a8d8eef864cac730b92001f6cffd1918c1f033e";
const BYTES: u64 = 405_737_032;
/// İndirme ve açılmış klasör birlikte.
const ROOM: u64 = 3 << 30;
/// `Visual.style` bu değerdeyse hazır klip yerine kurulu Blender çizer.
pub const OWN: &str = "ozel";
const SCRIPT: &str = include_str!("../../kits/blender/sahneler.py");

static CHANGE: Mutex<()> = Mutex::new(());

fn folder() -> PathBuf { config::DATA.join("araclar").join("blender") }
fn mark() -> PathBuf { folder().join(".studyo-kurulum") }
fn own() -> bool { std::fs::read_to_string(mark()).is_ok_and(|t| t.trim() == VERSION) }

/// Sıra: .env (BLENDER_EXE), stüdyonun kurduğu kopya. Bilgisayardaki başka Blender'a kendiliğinden dokunulmaz.
pub fn exe() -> Option<PathBuf> {
    let chosen = PathBuf::from(config::key("BLENDER_EXE"));
    if chosen.is_file() { return Some(chosen); }
    let path = folder().join(if cfg!(windows) { "blender.exe" } else { "blender" });
    (own() && path.is_file()).then_some(path)
}
pub fn ready() -> Result<PathBuf> { exe().ok_or_else(|| invalid!("Blender kurulu değil. Ayarlar sayfasından kurun veya hazır klipleri kullanın.")) }

// ---- Sahneler ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene3d { pub slug: String, pub ad: String, pub ozet: String, pub uygun: String, pub renk: String }
pub static SCENES: LazyLock<Vec<Scene3d>> = LazyLock::new(|| serde_json::from_str(include_str!("../../kits/blender/sahneler.json")).expect("sahneler.json"));
pub const COLORS: [&str; 4] = ["safak", "gunduz", "aksam", "gece"];
/// Hazır kliplerin süresi; çekimler bundan uzun seçilemez.
pub const CLIP: f64 = 12.0;

pub fn find(slug: &str) -> Result<&'static Scene3d> { SCENES.iter().find(|s| s.slug == slug).ok_or_else(|| invalid!("Bilinmeyen 3B sahne: {slug}")) }
pub fn clip(slug: &str) -> Result<PathBuf> {
    let path = config::ROOT.join("server/kits/blender/klipler").join(format!("{}.mp4", find(slug)?.slug));
    if path.is_file() { Ok(path) } else { Err(crate::missing!("Hazır klip bulunamadı: {slug}")) }
}

// ---- Bu bilgisayara uygunluk ----

fn gpu() -> &'static str {
    static NAME: LazyLock<String> = LazyLock::new(|| {
        if !cfg!(windows) { return String::new(); }
        let out = ffmpeg::command("powershell").args(["-NoProfile", "-NonInteractive", "-Command", "(Get-CimInstance Win32_VideoController).Name -join '; '"]).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    });
    &NAME
}

/// 45 saniyelik videonun tahmini çizim süresi (dakika).
pub fn minutes(frame: f64) -> f64 { frame * 45.0 * config::FPS as f64 / 60.0 }

/// Blender bu bilgisayarda önerilir mi? Ölçüm varsa ona, yoksa ekran kartına bakar.
pub fn advice(gpu: &str, frame: Option<f64>, free: u64, installed: bool) -> (&'static str, String) {
    if let Some(frame) = frame {
        let time = minutes(frame).ceil().max(1.0);
        let level = if time <= 20.0 { "onerilir" } else if time <= 60.0 { "olur" } else { "onerilmez" };
        let end = match level { "onerilir" => "", "olur" => " Acele işlerde hazır klipleri kullanın.", _ => " Hazır klipleri kullanın." };
        return (level, format!("Bu bilgisayarda ölçüldü: 45 saniyelik videonun çizimi yaklaşık {time:.0} dakika.{end}"));
    }
    if !installed && free < ROOM { return ("onerilmez", format!("Diskte yer az: {:.1} GB boş, en az 3 GB gerekli.", free as f64 / 1e9)); }
    let name = gpu.to_lowercase();
    if ["nvidia", "geforce", "quadro", "radeon rx", "radeon pro", "arc(tm) a", "arc(tm) b"].iter().any(|k| name.contains(k)) {
        ("onerilir", format!("Ayrı ekran kartı bulundu ({gpu}). Kesin süre kurulumdan sonra ölçülür."))
    } else if gpu.is_empty() { ("olur", "Ekran kartı öğrenilemedi. Kesin süre kurulumdan sonra ölçülür.".into()) }
    else { ("onerilmez", format!("Ayrı ekran kartı bulunamadı ({gpu}). Çizim çok uzun sürebilir; hazır klipleri kullanın.")) }
}

fn measured() -> Option<f64> { std::fs::read_to_string(config::DATA.join("araclar/blender-olcum.txt")).ok()?.trim().parse().ok() }

pub fn view() -> Result<Value> {
    let free = fs4::available_space(config::DATA.ancestors().find(|p| p.is_dir()).unwrap_or(Path::new("."))).unwrap_or(0);
    let installed = exe().is_some();
    let (level, text) = advice(gpu(), measured().filter(|_| installed), free, installed);
    let scenes: Vec<Value> = SCENES.iter().map(|s| { let mut row = json!(s); row["clip"] = json!(clip(&s.slug).is_ok()); row }).collect();
    let job = db::one("SELECT id,kind,status,progress,message FROM jobs WHERE kind='blender-kurulum' AND status IN ('queued','running') LIMIT 1", &[])?;
    Ok(json!({"version": VERSION, "installed": installed, "own": own(), "installable": cfg!(windows), "folder": folder().to_string_lossy(), "download": BYTES,
              "advice": {"level": level, "text": text}, "scenes": scenes, "job": job}))
}

// ---- Kurulum ----

fn fetch(job: &Job, target: &Path) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder().https_only(true).user_agent("media-search/1.0")
        .timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(60))).build().into();
    let mut reply = agent.get(URL).call()?;
    let (mut body, mut out, mut sum, mut done, mut block) = (reply.body_mut().with_config().limit(BYTES + 1).reader(), std::fs::File::create(target)?, Sha256::new(), 0u64, vec![0; 1 << 18]);
    loop {
        job.check()?;
        let n = body.read(&mut block).map_err(|_| invalid!("İndirme yarıda kesildi."))?;
        if n == 0 { break; }
        sum.update(&block[..n]);
        out.write_all(&block[..n])?;
        done += n as u64;
        job.update(0.7 * done as f64 / BYTES as f64, &format!("Blender indiriliyor: {:.0} / {:.0} MB", done as f64 / 1e6, BYTES as f64 / 1e6));
    }
    if hex::encode(sum.finalize()) != DIGEST { return Err(invalid!("İnen Blender dosyasının özeti tutmuyor, dosya kullanılmadı.")); }
    Ok(())
}

/// Arşivi açar. En üstteki sürüm klasörü atlanır, klasör dışına çıkan yol kabul edilmez.
pub fn unpack(archive: &Path, target: &Path, job: &Job) -> Result<()> {
    let bad = |e: zip::result::ZipError| invalid!("Blender arşivi açılamadı: {e}");
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(archive)?)).map_err(bad)?;
    let total = zip.len();
    for i in 0..total {
        if i % 50 == 0 { job.check()?; job.update(0.7 + 0.2 * i as f64 / total as f64, "Blender açılıyor"); }
        let mut entry = zip.by_index(i).map_err(bad)?;
        let name = entry.enclosed_name().ok_or_else(|| invalid!("Arşivde geçersiz bir yol var."))?;
        let inner: PathBuf = name.components().skip(1).collect();
        if inner.as_os_str().is_empty() { continue; }
        let path = target.join(inner);
        if entry.is_dir() { std::fs::create_dir_all(path)?; continue; }
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::io::copy(&mut entry, &mut std::fs::File::create(path)?)?;
    }
    Ok(())
}

/// Sabit sürümü yalnız stüdyonun klasörüne kurar; Windows'a kayıt düşmez, yönetici izni istemez.
pub fn install(job: &Job) -> Result<Value> {
    let _one = CHANGE.lock().unwrap_or_else(|e| e.into_inner());
    if !own() {
        if !cfg!(windows) { return Err(invalid!("Otomatik kurulum yalnız Windows'ta var. Blender {VERSION} kurup .env dosyasına BLENDER_EXE yolunu yazın.")); }
        let tools = config::DATA.join("araclar");
        std::fs::create_dir_all(&tools)?;
        std::fs::create_dir_all(config::temp())?;
        let free = fs4::available_space(&tools).unwrap_or(u64::MAX);
        if free < ROOM { return Err(invalid!("Diskte yer yetmiyor: {:.1} GB boş, en az 3 GB gerekli.", free as f64 / 1e9)); }
        let work = tempfile::Builder::new().prefix("blender-").tempdir_in(config::temp())?;
        let archive = work.path().join("blender.zip");
        super::hub::retry(Some(job), || fetch(job, &archive))?;
        let fresh = tempfile::Builder::new().prefix("blender-yeni-").tempdir_in(&tools)?;
        unpack(&archive, fresh.path(), job)?;
        if folder().exists() { std::fs::remove_dir_all(folder())?; }
        std::fs::rename(fresh.path(), folder())?;
        std::fs::write(mark(), VERSION)?;
    }
    // Süre ölçülemezse kurulum yine geçerlidir; öneri ekran kartına göre kalır.
    job.update(0.92, "Bu bilgisayardaki çizim süresi ölçülüyor (bir iki dakika)");
    match measure(job) {
        Err(Error::Cancelled) => return Err(Error::Cancelled),
        Err(e) => return Err(invalid!("Blender kuruldu ama deneme çizimi yapamadı: {e} Hazır klipler çalışmaya devam eder.")),
        Ok(()) => {}
    }
    Ok(json!({"installed": true, "frame": measured()}))
}

/// Yalnız stüdyonun kurduğu kopyayı siler.
pub fn uninstall() -> Result<()> {
    let _one = CHANGE.try_lock().map_err(|_| invalid!("Blender şu anda kuruluyor."))?;
    if folder().is_dir() {
        // Kullanımdaki program taşınamaz; böylece yarısı silinmiş kurulum kalmaz.
        let old = folder().with_file_name(format!("blender-sil-{}", uuid::Uuid::new_v4().simple()));
        std::fs::rename(folder(), &old).map_err(|_| invalid!("Blender şu anda kullanılıyor. Çizim bitince yeniden deneyin."))?;
        std::fs::remove_dir_all(old)?;
    }
    let _ = std::fs::remove_file(config::DATA.join("araclar/blender-olcum.txt"));
    Ok(())
}

// ---- Çizim ----

/// Blender'ı bir iş listesiyle çalıştırır. `seen(iş, iş sayısı, kare, kare sayısı)`
fn draw(tasks: &[Value], folder: &Path, seconds: u64, job: &Job, seen: &dyn Fn(f64, f64, f64, f64)) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    let (script, list) = (folder.join("sahneler.py"), folder.join("isler.json"));
    std::fs::write(&script, SCRIPT)?;
    std::fs::write(&list, json!({"isler": tasks}).to_string())?;
    let mut command = ffmpeg::command(ready()?);
    command.args(["--background", "--factory-startup", "--offline-mode", "--python-exit-code", "3", "--python"]).arg(&script).arg("--").arg(&list);
    ffmpeg::wait(&mut command, seconds, &|| job.cancelled(), &|l| {
        if let Some(rest) = l.strip_prefix("KARE ") {
            let n: Vec<f64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if let [a, b, c, d] = n[..] { seen(a, b, c, d); }
        }
    }).map(|_| ()).map_err(|e| match e { Error::Cancelled => e, e => invalid!("Blender çizimi tamamlanamadı: {e}") })
}

fn task(scene: &str, color: &str, seconds: f64, folder: &Path) -> Value {
    json!({"sahne": scene, "renk": color, "sure": seconds, "fps": config::FPS, "en": 720, "boy": 1280, "ornek": 12, "klasor": folder.to_string_lossy()})
}

fn measure(job: &Job) -> Result<()> {
    let work = tempfile::Builder::new().prefix("olcum-").tempdir_in(config::temp())?;
    let times = Mutex::new(Vec::<Instant>::new());
    draw(&[task("tohum", "gunduz", 0.5, &work.path().join("kare"))], work.path(), 900, job, &|_, _, _, _| times.lock().unwrap().push(Instant::now()))?;
    let times = times.into_inner().unwrap();
    // İlk karede gölgelendiriciler derlenir, ölçüme katılmaz.
    let (Some(first), Some(last)) = (times.get(1), times.last()) else { return Err(invalid!("Kare çizilmedi.")); };
    let frame = last.duration_since(*first).as_secs_f64() / (times.len() - 2).max(1) as f64;
    Ok(std::fs::write(config::DATA.join("araclar/blender-olcum.txt"), format!("{frame:.3}"))?)
}

// ---- Akış ----

/// Çekim: sahne aralığı, 3B sahne (yoksa sade zemin), renk ve gerekçe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot { pub first: usize, pub last: usize, pub scene: Option<String>, pub name: String, pub color: String, pub why: String, pub seconds: f64 }

/// Yapay zekânın çekim listesini denetler. `ends`: sahnelerin bitiş saniyeleri.
pub fn check(v: &Value, ends: &[f64]) -> Result<Vec<Shot>> {
    let mut out: Vec<Shot> = Vec::new();
    for s in v["cekimler"].as_array().into_iter().flatten() {
        let (a, b) = (s["ilk"].as_u64().unwrap_or(0) as usize, s["son"].as_u64().unwrap_or(0) as usize);
        if a != out.last().map_or(1, |l| l.last + 1) || b < a || b > ends.len() { return Err(invalid!("Çekimler 1. sahneden {}. sahneye kadar boşluksuz sıralanmalı.", ends.len())); }
        let seconds = ends[b - 1] - if a > 1 { ends[a - 2] } else { 0.0 };
        let (slug, color) = (s["sahne"].as_str().unwrap_or(""), s["renk"].as_str().unwrap_or(""));
        let scene = if slug == "yok" { None } else { Some(find(slug)?) };
        if scene.is_some() {
            if !COLORS.contains(&color) { return Err(invalid!("“{color}” rengi yok.")); }
            if b > a && seconds > CLIP { return Err(invalid!("{a}-{b} çekimi {seconds:.1} saniye, en çok {CLIP:.0} olabilir. Bölün.")); }
            if out.last().is_some_and(|l| l.scene.as_deref() == Some(slug)) { return Err(invalid!("{slug} arka arkaya iki çekimde kullanılmış.")); }
            if out.iter().filter(|l| l.scene.as_deref() == Some(slug)).count() >= 2 { return Err(invalid!("{slug} ikiden çok kullanılmış.")); }
        }
        out.push(Shot { first: a, last: b, scene: scene.map(|s| s.slug.clone()), name: scene.map_or("Sade zemin".into(), |s| s.ad.clone()), color: color.into(),
                        why: crate::text::head(s["neden"].as_str().unwrap_or(""), 300), seconds });
    }
    if out.last().map(|l| l.last) != Some(ends.len()) { return Err(invalid!("Çekimler son sahneye kadar gitmeli.")); }
    Ok(out)
}

/// Bu söz için 3B sahneler önerilir mi? Uygun sahne bulunan sürenin payına bakar.
pub fn fit(shots: &[Shot]) -> (&'static str, f64) {
    let total: f64 = shots.iter().map(|s| s.seconds).sum();
    let share = shots.iter().filter(|s| s.scene.is_some()).map(|s| s.seconds).sum::<f64>() / total.max(0.01);
    (if share >= 0.7 { "onerilir" } else if share >= 0.4 { "olur" } else { "onerilmez" }, share)
}

fn dir(run: i64) -> PathBuf { super::animate::folder(run).join("3b") }
pub fn frames(run: i64) -> PathBuf { dir(run).join("kareler.jpg") }

pub fn make(run: &Run, project: i64, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let (p, custom) = (projects::get(project)?, run.config.visual.style == OWN);
    if custom { ready()?; }
    job.update(0.1, "Söze uygun 3B sahneler seçiliyor");
    let mut data = String::from("3B sahneler:\n");
    for s in SCENES.iter() { data += &format!("{} = {}: {}. Uyduğu konular: {}\n", s.slug, s.ad, s.ozet, s.uygun); }
    data += "\nVideonun sahneleri:\n";
    for s in &p.plan.scenes { data += &format!("{}. ({:.1} sn) SÖZ: {} | FİKİR: {}\n", s.id, s.end_sec - s.start_sec, s.text, s.visual); }
    let ends: Vec<f64> = p.plan.scenes.iter().map(|s| s.end_sec).collect();
    let schema = steps::object(json!({"cekimler": {"type": "array", "items": steps::object(json!({"ilk": {"type": "integer"}, "son": {"type": "integer"}, "sahne": {"type": "string"}, "renk": {"type": "string"}, "neden": {"type": "string"}}))}}));
    let task_text = include_str!("../../prompts/sahne-3b.md").replace("{enuzun}", &format!("{CLIP:.0}"));
    let mut shots = steps::ask(run, "goruntu", job, used, &task_text, &data, schema, |v| check(&v, &ends))?;
    // Hazır klibin rengi sabittir.
    if !custom { for s in &mut shots { if let Some(slug) = &s.scene { clip(slug)?; s.color = find(slug)?.renk.clone(); } } }
    let picked: Vec<&Shot> = shots.iter().filter(|s| s.scene.is_some()).collect();
    if custom && !picked.is_empty() {
        let work = dir(run.id).join("deneme");
        let _ = std::fs::remove_dir_all(&work);
        let tasks: Vec<Value> = picked.iter().enumerate().map(|(i, s)| { let mut t = task(s.scene.as_deref().unwrap(), &s.color, s.seconds, &work.join(i.to_string())); t["kare"] = json!(0.7); t }).collect();
        draw(&tasks, &work, 1200, job, &|a, b, _, _| job.update(0.3 + 0.6 * a / b, &format!("Örnek kare çiziliyor {a:.0} / {b:.0}")))?;
        for i in 0..picked.len() { std::fs::rename(work.join(i.to_string()).join("kare.jpg"), work.join(format!("{i:03}.jpg")))?; }
        let (cols, n) = (picked.len().min(4), picked.len());
        ffmpeg::run(args!["-framerate", 1, "-i", work.join("%03d.jpg"), "-vf", format!("scale=360:640,tile={cols}x{}", n.div_ceil(cols)), "-frames:v", 1, "-q:v", 3, frames(run.id)], ffmpeg::Run::default())?;
    }
    let (level, share) = fit(&shots);
    let out = json!({"kind": "blender", "custom": custom, "shots": shots, "fit": level, "share": share, "project_id": project});
    if level == "onerilmez" { return Ok(Outcome::Look(out, format!("Bu söz için 3B sahneler önerilmez: videonun yalnız yüzde {:.0} kadarına uygun sahne var, kalanı sade zemin olur. Çöp Adam gibi başka bir görüntü daha uygun; yine de onaylayabilirsiniz.", share * 100.0))); }
    Ok(Outcome::Done(out))
}

fn record(file: &Path, id: &str, scene: &Scene3d) -> Result<i64> {
    stock::register(file, &Asset { provider: "blender".into(), provider_id: id.into(), kind: "video".into(), title: format!("3B · {}", scene.ad),
        license: "Özgün çalışma".into(), credit: format!("3B sahne: {} (Blender ile çizildi)", scene.ad), ..Default::default() })
}
fn known(id: &str) -> Result<Option<i64>> {
    let row = db::conn()?.query_opt("SELECT id,file FROM assets WHERE provider='blender' AND provider_id=$1 ORDER BY id DESC LIMIT 1", &[&id])?;
    Ok(row.filter(|r| config::assets().join(r.get::<_, &str>(1)).is_file()).map(|r| r.get(0)))
}
fn fresh() -> PathBuf { config::assets().join(format!("{}.mp4", uuid::Uuid::new_v4().simple())) }
fn print(parts: &str) -> String { hex::encode(Sha256::digest(parts))[..24].to_string() }

/// Onaylanan çekimleri kitaplığa ekler, gerekiyorsa çizer ve sahnelere bağlar.
pub fn film(run: &Run, visual: &Value, job: &Job) -> Result<()> {
    let p = projects::get(run.project_id.ok_or_else(|| invalid!("Proje bulunamadı."))?)?;
    let (shots, custom): (Vec<Shot>, bool) = (serde_json::from_value(visual["shots"].clone())?, visual["custom"] == true);
    if shots.last().map(|s| s.last) != Some(p.plan.scenes.len()) { return Err(invalid!("Sahneler 3B seçimden sonra değişti. Görüntü adımını yeniden yapın.")); }
    // Kimlik, klibin veya betiğin içeriğine bağlıdır: ikisi de yenilenince eski çizim kullanılmaz.
    let (mut ids, mut todo) = (vec![None; shots.len()], Vec::<(usize, String, u64)>::new());
    for (i, s) in shots.iter().enumerate() {
        let Some(slug) = &s.scene else { continue };
        let scene = find(slug)?;
        if !custom {
            let source = clip(slug)?;
            let id = format!("klip-{slug}-{}", source.metadata()?.len());
            ids[i] = Some(match known(&id)? { Some(a) => a, None => { let target = fresh(); std::fs::copy(source, &target)?; record(&target, &id, scene)? } });
            continue;
        }
        let seconds = p.plan.scenes[s.last - 1].end_sec - p.plan.scenes[s.first - 1].start_sec;
        // İki yedek kare: video tam sınırda başa sarmasın.
        let count = (seconds * config::FPS as f64).ceil() as u64 + 2;
        let id = print(&format!("{slug} {} {count} {SCRIPT}", s.color));
        match known(&id)? { Some(a) => ids[i] = Some(a), None => todo.push((i, id, count)) }
    }
    if !todo.is_empty() {
        let work = dir(run.id);
        let all: u64 = todo.iter().map(|t| t.2).sum();
        let tasks: Vec<Value> = todo.iter().map(|(i, id, count)| task(shots[*i].scene.as_deref().unwrap(), &shots[*i].color, *count as f64 / config::FPS as f64, &work.join(id))).collect();
        draw(&tasks, &work, 6 * 3600, job, &|a, _, c, _| {
            let done = todo.iter().take(a as usize - 1).map(|t| t.2).sum::<u64>() as f64 + c;
            job.update(0.95 * done / all as f64, &format!("3B sahneler çiziliyor {done:.0} / {all} kare"));
        })?;
        for (i, id, count) in &todo {
            let target = fresh();
            encode(&work.join(id), *count, &target, job)?;
            ids[*i] = Some(record(&target, id, find(shots[*i].scene.as_deref().unwrap())?)?);
            std::fs::remove_dir_all(work.join(id))?;
        }
    }
    let mut plan = p.plan.clone();
    for (s, id) in shots.iter().zip(&ids) { for x in &mut plan.scenes[s.first - 1..s.last] { (x.asset_id, x.asset_start, x.fit) = (*id, 0.0, projects::Fit::Cover); } }
    plan.dim = 0.0;
    let look = |x: &projects::Plan| x.scenes.iter().map(|s| (s.asset_id, s.asset_start.to_bits(), s.fit)).collect::<Vec<_>>();
    if look(&plan) == look(&p.plan) && plan.dim == p.plan.dim { return Ok(()); }
    projects::save(p.id, p.version, &p.title, p.start, p.end, plan).map(|_| ())
}

fn encode(folder: &Path, count: u64, target: &Path, job: &Job) -> Result<()> {
    let mut a = args!["-framerate", config::FPS, "-i", folder.join("%05d.jpg"), "-frames:v", count, "-vf",
        format!("scale={}:{}:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p", config::WIDTH, config::HEIGHT)];
    a.extend(ffmpeg::video_args(super::render::encoder()?, 17));
    a.extend(args!["-movflags", "+faststart", target]);
    ffmpeg::run(a, ffmpeg::Run { cancelled: Some(&|| job.cancelled()), ..Default::default() })
}
