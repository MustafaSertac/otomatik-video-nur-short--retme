//! Animasyon filmi: yapay zekâ yalnız sahne kodunu yazar; çizen, denetleyen ve kaydeden bu modüldür.
//! Film kodu yalnız yerel dosyaları görebilen bir sayfada çalışır (kits/sayfa.html).
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::ai::{self, Ask, Prompt, Used};
use super::flows::{Outcome, Run};
use super::jobs::Job;
use super::projects::{self, Fit, Project};
use super::stock::{self, Asset};
use super::styles::{self, OWN};
use crate::error::{Error, Result};
use crate::text::{fold, head, is_word};
use crate::{config, db, ffmpeg, invalid};

const PAGE: &str = include_str!("../../kits/sayfa.html");
const KIT: &str = include_str!("../../kits/cop-adam/kit.js");
const MOTION: &str = include_str!("../../kits/hareket.js");
const CHECK: &str = include_str!("../../kits/denetle.mjs");
const SPLIT: &str = include_str!("../../kits/parcala.mjs");
const ROUNDS: usize = 4;
/// Filmler aynı anda kodlanır ama tek tek çizilir: çizim bütün işlemciyi kullanır, kare süresi de ancak böyle doğru ölçülür.
static DRAW: Mutex<()> = Mutex::new(());
pub fn drawing(job: &Job, at: f64) -> Result<MutexGuard<'static, ()>> { job.turn(&DRAW, &|| job.update(at, "Çizim sırası bekleniyor")) }

pub fn folder(run: i64) -> PathBuf { config::DATA.join("filmler").join(run.to_string()) }

/// Üç uygun stil önerir.
fn suggest(run: &Run, p: &Project, job: &Job, used: &mut Vec<Used>) -> Result<Vec<Value>> {
    let list: Vec<&styles::Style> = styles::STYLES.iter().filter(|s| s.durum == "hazir" && (s.slug == OWN || styles::installed())).collect();
    let mut data = format!("Başlık: {}\nSahneler:\n", p.title);
    for s in &p.plan.scenes { data += &format!("- {} | {}\n", s.text, s.visual); }
    data += "\nStiller:\n";
    for s in &list { data += &format!("{} = {}: {}{}\n", s.slug, s.ad, s.ozet, if s.onerilen { " (sakin anlatıma uygun)" } else { "" }); }
    let schema = json!({"type": "object", "additionalProperties": false, "required": ["oneriler"], "properties": {"oneriler": {"type": "array", "items":
        {"type": "object", "additionalProperties": false, "required": ["stil", "neden"], "properties": {"stil": {"type": "string"}, "neden": {"type": "string"}}}}}});
    let prompt = Prompt { system: include_str!("../../prompts/genel.md").into(), user: format!("{}\n\n<veri>\n{data}\n</veri>", include_str!("../../prompts/stil.md")), schema, ..Default::default() };
    ai::ask(&asked(run, job), &prompt, used, |v| {
        let mut out: Vec<Value> = Vec::new();
        for o in v["oneriler"].as_array().into_iter().flatten() {
            let slug = o["stil"].as_str().unwrap_or("");
            let Some(s) = list.iter().find(|s| s.slug == slug) else { return Err(invalid!("“{slug}” listede yok.")); };
            if !out.iter().any(|x| x["slug"] == slug) { out.push(json!({"slug": slug, "ad": s.ad, "ozet": s.ozet, "neden": head(o["neden"].as_str().unwrap_or(""), 300)})); }
        }
        if out.is_empty() { return Err(invalid!("En az bir stil seçin.")); }
        out.truncate(3);
        Ok(out)
    })
}

fn asked<'a>(run: &'a Run, job: &'a Job) -> Ask<'a> {
    Ask { step: "goruntu", run: Some(run.id), access: Some(&run.config.access), connection: run.config.step("goruntu").connection, job }
}

fn scenes(p: &Project) -> String {
    p.plan.scenes.iter().map(|s| format!("{}. {:.2}-{:.2} sn ({:.1} sn) SÖZ: {} | FİKİR: {}\n", s.id, s.start_sec, s.end_sec, s.end_sec - s.start_sec, s.text, s.visual)).collect()
}

fn write_page(dir: &Path, p: &Project, own: bool) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("index.html"), PAGE)?;
    std::fs::write(dir.join("hareket.js"), MOTION)?;
    if own { std::fs::write(dir.join("kit.js"), KIT)?; }
    let list: Vec<Value> = p.plan.scenes.iter().map(|s| json!({"id": s.id, "bas": s.start_sec, "son": s.end_sec, "soz": s.text})).collect();
    std::fs::write(dir.join("veri.js"), format!("window.FILM = {};\n", json!({"sure": p.duration, "sahneler": list})))?;
    Ok(())
}

const HOW: &str = "Kodu baştan yazma, yalnız değişen yerleri duzeltmeler listesinde ver: eski, kodun tamamında bir kez geçen parçanın aynısı (boşluklarıyla, mümkün olduğunca kısa); yeni, yerine gelecek metin. Düzeltmeler sırayla uygulanır.";

/// Film kodu: `parts` stilin yeniden kullanılan çizimleri (parcalar.js), `film` bu filmin sahneleri (film.js).
/// Çöp Adam'da ve parçaları ayrılmamış eski filmlerde `parts` boştur.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Code { pub parts: String, pub film: String }

impl Code {
    fn read(dir: &Path) -> Option<Code> {
        Some(Code { film: std::fs::read_to_string(dir.join("film.js")).ok()?, parts: std::fs::read_to_string(dir.join("parcalar.js")).unwrap_or_default() })
    }
    fn write(&self, dir: &Path) -> Result<()> {
        let parts = dir.join("parcalar.js");
        if !self.parts.is_empty() { std::fs::write(parts, &self.parts)?; } else if parts.is_file() { std::fs::remove_file(parts)?; }
        Ok(std::fs::write(dir.join("film.js"), &self.film)?)
    }
    fn show(&self) -> String {
        let parts = if self.parts.is_empty() { String::new() } else { format!("Şu anki parcalar.js:\n```js\n{}\n```\n", self.parts) };
        format!("{parts}Şu anki film.js:\n```js\n{}\n```\n", self.film)
    }
    pub fn lint(&self) -> Vec<String> {
        let mut out = lint(&self.film);
        if !self.parts.is_empty() {
            out.extend(lint(&self.parts));
            if self.parts.split(|c: char| !is_word(c)).any(|w| w == "FILM") { out.push("parcalar.js bu filme bağlı olmasın: FILM'i yalnız film.js kullanır, gereken değerleri işlevlere parametre ver".into()); }
            if !self.film.contains("./parcalar.js") { out.push("film.js çizim parçalarını './parcalar.js' dosyasından import etmeli".into()); }
        }
        out
    }
}

/// Düzeltmeleri uygular; eski metin iki dosyada toplam bir kez geçmelidir.
pub fn patch(code: &Code, list: &Value) -> Result<Code> {
    let (mut code, mut bad) = (code.clone(), Vec::new());
    for d in list.as_array().into_iter().flatten() {
        let (old, new) = (d["eski"].as_str().unwrap_or(""), d["yeni"].as_str().unwrap_or(""));
        let count = |text: &str| if old.is_empty() { 0 } else { text.matches(old).count() };
        match (count(&code.parts), count(&code.film)) { (1, 0) => code.parts = code.parts.replacen(old, new, 1), (0, 1) => code.film = code.film.replacen(old, new, 1), (a, b) => bad.push(format!("“{}” kodda {} kez geçiyor", head(old, 80), a + b)) }
    }
    if !bad.is_empty() { return Err(invalid!("{}. Her eski parça tam bir kez geçmeli.", bad.join("; "))); }
    Ok(code)
}

/// Koda bakarak görülen sorunlar.
pub fn lint(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (word, why) in [("Math.random", "Math.random her karede değişir; tohumlu rastgele sayı kullan"), ("Date.now", "gerçek saat kullanma, yalnız t kullan"), ("performance.now", "gerçek saat kullanma, yalnız t kullan"),
        ("requestAnimationFrame", "kareyi yalnız render(t) çizer"), ("setInterval", "zamanlayıcı kullanma"), ("fetch(", "dosya indirme"), ("XMLHttpRequest", "dosya indirme"), ("http://", "dış adres kullanma"), ("https://", "dış adres kullanma"),
        ("WebSocket", "bağlantı açma"), ("eval(", "eval kullanma"), ("window.open", "pencere açma"), ("location", "adres değiştirme")] {
        let hit = code.match_indices(word).any(|(i, _)| word != "location" || code[i + word.len()..].trim_start().starts_with(['=', '.']) && !code[..i].ends_with(|c: char| is_word(c) || c == '.'));
        if hit && !(word.starts_with("http") && code.matches(word).count() == code.matches("http://www.w3.org/").count()) { out.push(why.to_string()); }
    }
    if code.len() > 200_000 { out.push("kod çok uzun, 200 bin harfi geçmesin".into()); }
    out
}

/// Ekran kartıyla çizen kod: WebGL veya three.js.
pub fn needs_card(code: &str) -> bool { let low = code.to_lowercase(); ["webgl", "'three", "\"three"].iter().any(|w| low.contains(w)) }

/// Docker imajında tarayıcı ekran kartına ulaşamaz; WebGL'li bir kare işlemciyle saniyeler sürer.
fn no_card() -> bool { config::key("STUDIO_NO_GPU") == "1" }
const FLAT: &str = "# Bu bilgisayarda ekran kartı yok\nYukarıda izin verilse de WebGL ve three.js kullanma, adlarını kodda geçirme. Stilin görünüşünü yalnız Canvas 2D ve SVG ile kur; derinliği katman, ölçek ve gölgeyle ver. Her karede bütün tuvali getImageData ile işleme; ağır dokuları bir kez çizip sakla.";

/// Ekrandaki yazı yalnız videonun kendi kelimelerinden oluşabilir.
pub fn foreign(texts: &[String], material: &str) -> Vec<String> {
    let known: Vec<String> = fold(material).split(|c: char| !is_word(c)).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let near = |w: &str| w.chars().count() < 2 || known.iter().any(|k| k == w || (w.chars().count() >= 4 && k.chars().take(4).eq(w.chars().take(4)) && k.chars().count().abs_diff(w.chars().count()) <= 4));
    texts.iter().filter(|t| t.split_whitespace().count() > 4 || fold(t).split(|c: char| !is_word(c)).any(|w| !w.is_empty() && !near(w))).cloned().collect()
}

/// Hata film kodundan değil çizim araçlarından mı? Kod düzeltmek bunu gidermez.
pub fn setup_error(text: &str) -> bool {
    ["headless browser for playwright", "browserType.launch", "ERR_MODULE_NOT_FOUND", "Program başlatılamadı"].iter().any(|s| text.contains(s))
}

/// Parçaları henüz ayrılmamış eski filmi olan stiller.
pub fn unsplit() -> Vec<String> {
    styles::STYLES.iter().map(|s| s.slug.clone()).filter(|s| s != OWN && styles::old_kit(s).is_file() && !styles::kit(s).is_file() && !styles::old_kit(s).with_file_name("ayrilamadi.txt").is_file()).collect()
}

/// Eski filmin çizimlerini yapay zekâ kullanmadan parcalar.js dosyasına ayırır. Araç iki hâlin aynı kareleri çizdiğini denetler;
/// olmazsa nedeni yazılır ve stilin sonraki filminde parçaları yapay zekâ ayırır.
pub fn split(slug: &str, job: &Job) -> Result<bool> {
    styles::find(slug)?;
    let (kit, old, parser) = (styles::kit(slug), styles::old_kit(slug), config::ROOT.join("frontend/node_modules/typescript/lib/typescript.js"));
    if !parser.is_file() || !styles::installed() { return Ok(false); }
    let _turn = drawing(job, 0.05)?;
    // Sıra beklerken başka bir film ayırmış olabilir.
    if !unsplit().iter().any(|s| s == slug) { return Ok(kit.is_file()); }
    job.update(0.05, "Önceki filmin çizimleri hazır parçalara ayrılıyor");
    let work = tempfile::Builder::new().prefix("parca-").tempdir_in(config::temp())?;
    let (dir, script) = (work.path(), config::DATA.join("araclar").join("parcala.mjs"));
    std::fs::create_dir_all(script.parent().unwrap())?;
    for (path, text) in [(script.clone(), SPLIT), (dir.join("index.html"), PAGE), (dir.join("hareket.js"), MOTION), (dir.join("package.json"), r#"{"type":"module"}"#)] { std::fs::write(path, text)?; }
    let done = ffmpeg::wait(styles::node().arg(&script).arg(styles::library()).arg(&parser).arg(&old).arg(dir).current_dir(styles::library()), 180, &|| job.cancelled(), &|_| {})
        .and_then(|_| Ok(std::fs::read_to_string(dir.join("parcalar.js"))?)).and_then(|parts| match lint(&parts) { l if l.is_empty() => Ok(parts), l => Err(invalid!("{}", l.join("; "))) });
    match done {
        Ok(parts) => { let part = kit.with_extension("yeni"); std::fs::write(&part, parts)?; std::fs::rename(part, kit)?; Ok(true) }
        Err(Error::Cancelled) => Err(Error::Cancelled),
        // Araç çalışmadıysa kod suçlanmaz, sonra yeniden denenir.
        Err(e) => { eprintln!("{slug} çizimleri ayrılamadı: {e}"); if !setup_error(&e.to_string()) { std::fs::write(old.with_file_name("ayrilamadi.txt"), e.to_string())?; } Ok(false) }
    }
}

struct Report { problems: Vec<String>, slowest: f64 }

/// Örnek kareleri çizer ve ölçer.
fn inspect(dir: &Path, p: &Project, material: &str, job: &Job, at: f64) -> Result<Report> {
    let _turn = drawing(job, at)?;
    job.update(at, "Deneme kareleri çiziliyor");
    let script = config::DATA.join("araclar").join("denetle.mjs");
    std::fs::create_dir_all(script.parent().unwrap())?;
    std::fs::write(&script, CHECK)?;
    let mut times: Vec<f64> = Vec::new();
    for s in &p.plan.scenes { let l = s.end_sec - s.start_sec; times.push(s.start_sec + l * 0.35); if l > 2.2 { times.push(s.start_sec + l * 0.85); } }
    let list = times.iter().map(|t| format!("{t:.2}")).collect::<Vec<_>>().join(",");
    for old in ["denetim.json", "hareket.png"] { let _ = std::fs::remove_file(dir.join(old)); }
    let mut command = styles::node();
    command.arg(&script).arg(styles::library()).arg(dir).arg(list);
    if let Err(e) = ffmpeg::wait(&mut command, 300, &|| job.cancelled(), &|_| {}) {
        if matches!(e, Error::Cancelled) { return Err(e); }
        // Yapay zekâya gönderilmez; yoksa bütün turlar boşa harcanır.
        if setup_error(&e.to_string()) { return Err(invalid!("Çizim aracı çalışmadı, sorun film kodunda değil: {e}")); }
        return Ok(Report { problems: vec![format!("Sayfa çalışmadı: {e}")], slowest: 0.0 });
    }
    let r: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("denetim.json"))?)?;
    let mut problems = Vec::new();
    if (r["dur"].as_f64().unwrap_or(0.0) - p.duration).abs() > 0.05 { problems.push(format!("window.DUR {} olmalı.", p.duration)); }
    if r["titreme"].as_f64().unwrap_or(0.0) > 1.0 { problems.push("render(t) aynı t için farklı kare çiziyor; her kare yalnız t'den hesaplanmalı.".into()); }
    let mut slowest = 0f64;
    for k in r["kareler"].as_array().into_iter().flatten() {
        let (t, n) = (k["t"].as_f64().unwrap_or(0.0), |f: &str| k[f].as_f64().unwrap_or(0.0));
        slowest = slowest.max(n("ms"));
        if n("sapma") < 2.5 || n("sahne") < 0.25 { problems.push(format!("{t:.1}. saniyede sahne boş görünüyor.")); }
        if n("bant") > 9.0 { problems.push(format!("{t:.1}. saniyede altyazı alanı (y 1130-1480) çok dolu, sade bırak.")); }
        let texts: Vec<String> = serde_json::from_value(k["yazi"].clone()).unwrap_or_default();
        let bad = foreign(&texts, material);
        if !bad.is_empty() { problems.push(format!("{t:.1}. saniyede izinsiz yazı: {}. Yalnız SÖZ, başlık veya kelime açıklamasındaki kelimeler, en çok 4 kelime yazılabilir.", bad.join(" / "))); }
    }
    problems.dedup();
    problems.truncate(10);
    Ok(Report { problems, slowest })
}

pub fn make(run: &Run, project: i64, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let (began, p) = (Instant::now(), projects::get(project)?);
    let gate = run.config.step("goruntu").gate;
    let mut slug = run.config.visual.style.clone();
    if slug.is_empty() {
        job.update(0.05, "Uygun stiller seçiliyor");
        let list = suggest(run, &p, job, used)?;
        if gate { return Ok(Outcome::Look(json!({"kind": "animasyon", "suggest": list}), "Animasyon stilini seçin.".into())); }
        slug = list[0]["slug"].as_str().unwrap_or(OWN).into();
    }
    styles::known(&slug)?;
    styles::install(job)?;
    let (own, dir, style) = (slug == OWN, folder(run.id), styles::find(&slug)?);
    let extra = run.output("senaryo")?;
    let material = format!("{} {} {} {}", p.title, p.plan.scenes.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" "),
        extra["glossary"].as_array().into_iter().flatten().map(|g| format!("{} {}", g["word"].as_str().unwrap_or(""), g["meaning"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(" "), extra["source_ref"].as_str().unwrap_or(""));
    let notes = run.notes("goruntu")?;
    let print = hex::encode(Sha256::digest(format!("{slug}\n{}\n{notes}{}", scenes(&p), std::fs::read_to_string(dir.join("baski.txt")).unwrap_or_default())));
    let output = |rounds: i64| json!({"kind": "animasyon", "style": slug, "name": style.ad, "rounds": rounds, "print": print, "film": run.id});
    // Aynı sahneler ve notla biten kareler yeniden üretilmez.
    if let Ok(done) = std::fs::read_to_string(dir.join("tamam.json")).map_err(Error::from).and_then(|t| Ok(serde_json::from_str::<Value>(&t)?))
        && done["print"] == print && dir.join("kareler.png").is_file() { return Ok(Outcome::Done(done)); }
    let before = std::fs::read_to_string(dir.join("tamam.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let mut code = before.filter(|b| b["style"] == slug && !notes.is_empty()).and_then(|_| Code::read(&dir)).unwrap_or_default();
    let _ = std::fs::remove_file(dir.join("tamam.json"));
    write_page(&dir, &p, own)?;

    let mut system = format!("{}\n\n{}", include_str!("../../prompts/genel.md"), if own { include_str!("../../prompts/film-cop-adam.md").to_string() }
        else { format!("{}\n\n# Stil kural kitabı ({})\n\n{}", include_str!("../../prompts/film-stil.md"), style.asil, styles::guide(&slug)?) });
    if no_card() { system += &format!("\n\n{FLAT}"); }
    let mut base = format!("Başlık: {}\nSüre: {:.2} saniye\n<veri>\n{}</veri>\n", p.title, p.duration, scenes(&p));
    if !notes.is_empty() { base += &format!("\nKullanıcının isteği:\n{notes}\n"); }
    // Hazır parçalar varsa yapay zekâ onları yeniden yazmaz, yalnız sahneleri yazar.
    if !own && code.film.is_empty() && unsplit().contains(&slug) { split(&slug, job)?; }
    let kit = if own { String::new() } else { std::fs::read_to_string(styles::kit(&slug)).unwrap_or_default() };
    if !own && kit.is_empty() && code.film.is_empty() && let Ok(old) = std::fs::read_to_string(styles::old_kit(&slug)) { base += &format!("\nBu stildeki önceki filmin kodu. Zemin, ışık, yazı ve figür çizim işlevlerini parcalar.js dosyasına al, figürün hareketini İnsan hareketi kurallarına göre kur, sahneleri bu metin için yeni baştan kur:\n```js\n{}\n```\n", head(&old, 90_000)); }
    let film = json!({"type": "string", "description": "film.js dosyasının tamamı"});
    let split = !own && kit.is_empty();
    let schema = if split { json!({"type": "object", "additionalProperties": false, "required": ["parcalar", "kod"], "properties": {"parcalar": {"type": "string", "description": "parcalar.js dosyasının tamamı"}, "kod": film}}) }
        else { json!({"type": "object", "additionalProperties": false, "required": ["kod"], "properties": {"kod": film}}) };
    let fixes = json!({"type": "object", "additionalProperties": false, "required": ["duzeltmeler"], "properties": {"duzeltmeler": {"type": "array", "items":
        {"type": "object", "additionalProperties": false, "required": ["eski", "yeni"], "properties": {"eski": {"type": "string"}, "yeni": {"type": "string"}}}}}});
    // İlk yazımda bütün dosya, düzeltmede yalnız değişen parçalar istenir.
    let write = |user: String, old: &Code, used: &mut Vec<Used>| ai::ask(&asked(run, job), &Prompt { system: system.clone(), user, schema: if old.film.is_empty() { schema.clone() } else { fixes.clone() }, images: vec![], minutes: 25 }, used, |v| {
        if !old.film.is_empty() { return patch(old, &v["duzeltmeler"]); }
        let text = |name: &str| v[name].as_str().unwrap_or("").trim().to_string();
        let code = Code { parts: if split { text("parcalar") } else { kit.clone() }, film: text("kod") };
        if code.film.len() < 200 { return Err(invalid!("film.js boş veya eksik.")); }
        if split && code.parts.len() < 200 { return Err(invalid!("parcalar.js boş veya eksik.")); }
        Ok(code)
    });
    let (mut problems, mut reviewed, mut round) = (Vec::<String>::new(), false, 0);
    let mut good: Option<Code> = None;
    let slowest = loop {
        round += 1;
        let at = 0.1 + 0.18 * (round - 1) as f64;
        job.update(at, &if round == 1 { format!("{} sahneleri kodlanıyor (birkaç dakika sürer)", style.ad) } else { format!("Sahneler düzeltiliyor, {round}. tur") });
        let ask = if code.film.is_empty() {
                if own { format!("{base}\nfilm.js dosyasını yaz.") }
                else if split { format!("{base}\nBu stilin hazır parçaları yok: parcalar.js ve film.js dosyalarını yaz.") }
                else { format!("{base}\nBu stilin parcalar.js dosyası hazır:\n```js\n{kit}\n```\nYalnız film.js dosyasını yaz. Hazır çizimleri import et, yeniden yazma. Eksik olan eşya ve mekânları film.js içinde aynı üslupla çiz.") }
            }
            else if problems.is_empty() { format!("{base}\n{}Kullanıcının isteğine göre düzelt. {HOW}", code.show()) }
            else { format!("{base}\n{}Sorunlar:\n- {}\n\nSorunları gider. {HOW}", code.show(), problems.join("\n- ")) };
        code = write(ask, &code, used)?;
        problems = code.lint();
        if no_card() && (needs_card(&code.parts) || needs_card(&code.film)) { problems.push("WebGL veya three.js var; bu bilgisayarda ekran kartı yok, Canvas 2D veya SVG kullan.".into()); }
        let mut slow = 0.0;
        if problems.is_empty() {
            code.write(&dir)?;
            let report = inspect(&dir, &p, &material, job, at + 0.12)?;
            (problems, slow) = (report.problems, report.slowest);
        }
        if problems.is_empty() {
            good = Some(code.clone());
            if reviewed || round >= ROUNDS { break slow; }
            // Yapay zekâ bir kez kendi karelerine bakar.
            reviewed = true;
            job.update(at + 0.15, "Kareler gözden geçiriliyor");
            problems = look(run, &p, &dir, job, used)?;
            if problems.is_empty() { break slow; }
        } else if round >= ROUNDS {
            // Gözden geçirme düzeltmesi bozduysa çalışan son sürüme dön.
            let Some(last) = good.take() else { return Err(invalid!("Animasyon {ROUNDS} turda düzelmedi. Son sorun: {}. Not yazıp yeniden deneyin veya başka stil seçin.", problems[0])); };
            last.write(&dir)?;
            break inspect(&dir, &p, &material, job, at + 0.12)?.slowest;
        }
    };
    let mut out = output(round as i64);
    out["frame_ms"] = json!(slowest);
    out["seconds"] = json!(began.elapsed().as_secs_f64());
    std::fs::write(dir.join("tamam.json"), out.to_string())?;
    if !own && !gate && !styles::kit(&slug).is_file() && !styles::old_kit(&slug).is_file() { return Ok(Outcome::Look(out, format!("{} stilinde ilk film. Karelere bakıp onaylayın.", style.ad))); }
    Ok(Outcome::Done(out))
}

fn look(run: &Run, p: &Project, dir: &Path, job: &Job, used: &mut Vec<Used>) -> Result<Vec<String>> {
    let schema = json!({"type": "object", "additionalProperties": false, "required": ["sorunlar"], "properties": {"sorunlar": {"type": "array", "items": {"type": "string"}}}});
    let prompt = Prompt { system: include_str!("../../prompts/genel.md").into(), user: format!("{}\n\n<veri>\n{}</veri>", include_str!("../../prompts/film-bak.md"), scenes(p)), schema,
        images: ["kareler.png", "hareket.png"].iter().map(|n| dir.join(n)).filter(|f| f.is_file()).collect(), minutes: 10 };
    // Görüntüye bakamayan modelde bu adım atlanır, ölçümler yeterli sayılır.
    match ai::ask(&asked(run, job), &prompt, used, |v| Ok(v["sorunlar"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).map(|s| head(s, 400)).take(8).collect::<Vec<_>>())) {
        Err(e @ Error::Cancelled) => Err(e),
        Err(e) => { eprintln!("Kareler gözden geçirilemedi: {e}"); Ok(vec![]) }
        ok => ok,
    }
}

/// Çizimi eskisini düzelterek değil, baştan yaptırır.
pub fn fresh(id: i64) -> Result<()> {
    let dir = folder(id);
    if !dir.is_dir() { return Ok(()); }
    for name in ["tamam.json", "film.js", "parcalar.js"] { if dir.join(name).is_file() { std::fs::remove_file(dir.join(name))?; } }
    Ok(std::fs::write(dir.join("baski.txt"), uuid::Uuid::new_v4().to_string())?)
}

pub fn accept(run: &Run, output: Value, choice: &Value) -> Result<Option<Value>> {
    if output["suggest"].is_array() {
        let slug = choice["style"].as_str().ok_or_else(|| invalid!("Bir stil seçin."))?;
        styles::known(slug)?;
        let mut config = run.config.clone();
        config.visual.style = slug.into();
        db::execute("UPDATE runs SET config=$1 WHERE id=$2", &[&serde_json::to_string(&config)?, &run.id])?;
        return Ok(None);
    }
    Ok(Some(output))
}

/// Onaylanan filmin bütün karelerini çizer, kitaplığa ekler ve sahnelere bağlar.
pub fn film(run: &Run, visual: &Value, job: &Job) -> Result<()> {
    let (dir, slug) = (folder(run.id), visual["style"].as_str().unwrap_or(OWN));
    let p = projects::get(run.project_id.ok_or_else(|| invalid!("Proje bulunamadı."))?)?;
    let print = visual["print"].as_str().unwrap_or("");
    // Kareler çizildikten sonra sahne zamanı değiştiyse film sözle uyuşmaz.
    let data = std::fs::read_to_string(dir.join("veri.js")).unwrap_or_default();
    if !p.plan.scenes.iter().all(|s| data.contains(&format!("\"bas\":{}", json!(s.start_sec)))) { return Err(invalid!("Sahne zamanları karelerden sonra değişti. Görüntü adımını yeniden yapın.")); }
    if let Some(row) = db::conn()?.query_opt("SELECT id,file FROM assets WHERE provider='animasyon' AND provider_id=$1", &[&print])?
        && config::assets().join(row.get::<_, &str>(1)).is_file() { keep(&dir, slug)?; return attach(&p, row.get(0)); }
    styles::install(job)?;
    let began = Instant::now();
    let slow = visual["frame_ms"].as_f64().unwrap_or(100.0);
    // Ağır stillerde 15 kare; MP4 yine 30 karedir, her kare iki kez görünür.
    let (fps, workers) = (if slow * p.duration * 30.0 / 4.0 < 300_000.0 { 30 } else { 15 }, if slow > 400.0 { 2 } else { 4 });
    let total = (p.duration * fps as f64).round().max(1.0);
    let (target, name) = (dir.join("film.mp4"), format!("{}.mp4", uuid::Uuid::new_v4().simple()));
    let _ = std::fs::remove_file(&target);
    let mut path: Vec<PathBuf> = ffmpeg::EXE.parent().map(Path::to_path_buf).into_iter().collect();
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let mut command = styles::node();
    command.arg("core/render/video.mjs").arg(&dir).args(["--size", "1080x1920", "--fps", &fps.to_string(), "--workers", &workers.to_string(), "--out"]).arg(&target)
        .env("PATH", std::env::join_paths(path).map_err(|e| Error::Internal(e.to_string()))?).current_dir(styles::library());
    let done = Mutex::new([0f64; 8]);
    let turn = drawing(job, 0.0)?;
    ffmpeg::wait(&mut command, 3600, &|| job.cancelled(), &|l| {
        let mut parts = l.split_whitespace();
        if let (Some(w), Some(n)) = (parts.next().and_then(|w| w.strip_prefix('w')?.parse::<usize>().ok()), parts.next().and_then(|n| n.split('/').next()?.parse::<f64>().ok())) {
            let mut d = done.lock().unwrap();
            if w < 8 { d[w] = n; }
            let k = d.iter().sum::<f64>();
            job.update((k / total).min(0.99), &format!("Animasyon çiziliyor {k:.0} / {total:.0} kare"));
        }
    }).map_err(|e| match e { Error::Cancelled => e, e => invalid!("Animasyon çizilemedi: {e}") })?;
    drop(turn);
    let file = config::assets().join(name);
    std::fs::rename(&target, &file)?;
    let style = styles::find(slug)?;
    let id = stock::register(&file, &Asset { provider: "animasyon".into(), provider_id: print.into(), kind: "video".into(), title: format!("{} · {}", p.title, style.ad),
        license: "Özgün çalışma".into(), credit: format!("Animasyon: {}", style.ad), ..Default::default() })?;
    keep(&dir, slug)?;
    db::execute("INSERT INTO films(run_id,project_id,style,asset_id,rounds,seconds) VALUES($1,$2,$3,$4,$5,$6)", &[&run.id, &p.id, &slug, &id, &(visual["rounds"].as_i64().unwrap_or(0) as i32),
        &(visual["seconds"].as_f64().unwrap_or(0.0) + began.elapsed().as_secs_f64())])?;
    attach(&p, id)
}

/// Stilin ilk onaylı parçaları sonraki filmlere kalır; bir filme yapılan düzeltme seti değiştirmez.
fn keep(dir: &Path, slug: &str) -> Result<()> {
    let (kit, parts) = (styles::kit(slug), dir.join("parcalar.js"));
    if slug == OWN || kit.is_file() { return Ok(()); }
    std::fs::create_dir_all(kit.parent().unwrap())?;
    // Tek dosyalı eski film düzeltildiyse çizimleri sonra ayrılır.
    if !parts.is_file() { let old = styles::old_kit(slug); if !old.is_file() { std::fs::copy(dir.join("film.js"), old)?; } return Ok(()); }
    std::fs::copy(parts, &kit)?;
    Ok(())
}

/// Tek film bütün sahnelere bağlanır; komşu sahneler tek çekim sayılır, film baştan sona akar.
fn attach(p: &Project, asset: i64) -> Result<()> {
    if p.plan.scenes.iter().all(|s| s.asset_id == Some(asset)) { return Ok(()); }
    let mut plan = p.plan.clone();
    for s in &mut plan.scenes { (s.asset_id, s.asset_start, s.fit) = (Some(asset), 0.0, Fit::Cover); }
    plan.dim = 0.0;
    projects::save(p.id, p.version, &p.title, p.start, p.end, plan).map(|_| ())
}
