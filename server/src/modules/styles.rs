//! Animasyon stilleri: çöp adam seti ve Lemo-Opuscar kütüphanesindeki 99 stil.
//! Kütüphane sabit sürümle bu bilgisayara kurulur; stil metinleri depoya kopyalanmaz.
use std::path::PathBuf;
use std::process::Command;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::jobs::Job;
use crate::error::{Error, Result};
use crate::{config, db, ffmpeg, invalid, missing};

const REPO: &str = "https://github.com/lemomo-ai/lemo-opuscar.git";
pub const COMMIT: &str = "439b98af08b04400f8fd8a8dd19cd773c0c96532";
/// Kendi hızlı stilimiz.
pub const OWN: &str = "cop-adam";

/// durum: hazir, veri (gerçek görüntü veya veri ister), gorsel (görsel üreten servis ister)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style { pub slug: String, pub no: i32, pub ad: String, pub asil: String, pub kategori: String, pub ozet: String, pub durum: String, pub agir: bool, pub onerilen: bool }

pub static STYLES: LazyLock<Vec<Style>> = LazyLock::new(|| {
    let mut all: Vec<Style> = serde_json::from_str(include_str!("../../stiller.json")).expect("stiller.json");
    all.insert(0, Style { slug: OWN.into(), no: 0, ad: "Çöp Adam (hızlı)".into(), asil: "Video Ekibi".into(), kategori: "Hazır set".into(),
        ozet: "Koyu zeminde ışıklı çöp adamlar. Figür ve eşyalar hazır olduğu için en hızlı stil.".into(), durum: "hazir".into(), agir: false, onerilen: true });
    all
});

pub fn find(slug: &str) -> Result<&'static Style> { STYLES.iter().find(|s| s.slug == slug).ok_or_else(|| invalid!("Bilinmeyen animasyon stili: {slug}")) }
/// Seçilebilir bir stil mi?
pub fn known(slug: &str) -> Result<()> {
    if find(slug)?.durum == "gorsel" { return Err(invalid!("{} stili görsel üreten bir servis ister, henüz bağlı değil.", find(slug)?.ad)); }
    Ok(())
}

pub fn library() -> PathBuf {
    let path = PathBuf::from(config::get("STYLE_LIBRARY_DIR", "work/lemo-opuscar"));
    if path.is_absolute() { path } else { config::ROOT.join(path) }
}
pub fn installed() -> bool { std::fs::read_to_string(library().join(".studyo-kurulum")).is_ok_and(|t| t.trim() == COMMIT) }
/// Stilin ilk başarılı filmi; sonraki filmler çizim parçalarını buradan alır.
pub fn kit(slug: &str) -> PathBuf { config::DATA.join("setler").join(slug).join("film.js") }

pub fn listing() -> Result<Value> {
    let counts = db::list("SELECT style,count(*)::int AS films,avg(seconds) AS seconds FROM films GROUP BY style", &[])?;
    let rows: Vec<Value> = STYLES.iter().map(|s| {
        let mut row = serde_json::to_value(s).unwrap();
        let seen = counts.iter().find(|c| c["style"] == s.slug);
        row["films"] = seen.map_or(json!(0), |c| c["films"].clone());
        row["seconds"] = seen.map_or(Value::Null, |c| c["seconds"].clone());
        row["poster"] = json!(poster(&s.slug).is_ok());
        row
    }).collect();
    Ok(json!({"installed": installed(), "folder": library().to_string_lossy(), "styles": rows}))
}

pub fn poster(slug: &str) -> Result<PathBuf> {
    find(slug)?;
    let path = if slug == OWN { config::ROOT.join("server/kits/cop-adam/poster.jpg") } else { library().join("styles").join(slug).join("poster.jpg") };
    if path.is_file() { Ok(path) } else { Err(missing!("Örnek kare yok.")) }
}

/// Stilin kural kitabı.
pub fn guide(slug: &str) -> Result<String> {
    if !installed() { return Err(invalid!("Stil kütüphanesi kurulu değil. Stiller sayfasından kurun.")); }
    Ok(std::fs::read_to_string(library().join("styles").join(find(slug)?.slug.as_str()).join("STYLE.md"))?)
}

fn step(command: &mut Command, label: &str, job: &Job) -> Result<()> {
    job.check()?;
    ffmpeg::wait(command, 900, &|| job.cancelled(), &|_| {}).map_err(|e| match e { Error::Cancelled => e, e => invalid!("{label} tamamlanamadı: {e}") }).map(|_| ())
}

/// Kütüphaneyi sabit sürümle kurar (yaklaşık 150 MB) ve çizim tarayıcısını hazırlar.
pub fn install(job: &Job) -> Result<Value> {
    let (folder, mark) = (library(), library().join(".studyo-kurulum"));
    if installed() { return Ok(json!({"installed": true})); }
    let git = |args: &[&str]| { let mut c = ffmpeg::command("git"); c.args(args).env("MSYS_NO_PATHCONV", "1").env("GIT_TERMINAL_PROMPT", "0").current_dir(&folder); c };
    std::fs::create_dir_all(&folder)?;
    if !folder.join(".git").is_dir() {
        if std::fs::read_dir(&folder)?.next().is_some() { return Err(invalid!("{} klasörü boş değil. STYLE_LIBRARY_DIR için boş bir klasör seçin.", folder.display())); }
        step(&mut git(&["init", "-q"]), "Klasör hazırlığı", job)?;
        for (k, v) in [("remote.origin.url", REPO), ("remote.origin.promisor", "true"), ("remote.origin.partialclonefilter", "blob:none"), ("core.autocrlf", "false")] { step(&mut git(&["config", k, v]), "Ayar", job)?; }
    }
    job.update(0.1, "Stil kütüphanesi indiriliyor");
    step(&mut git(&["sparse-checkout", "set", "--no-cone", "/*", "!/styles/*/demo/", "!/styleboard/", "!/docs/"]), "Kapsam ayarı", job)?;
    step(&mut git(&["fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", COMMIT]), "İndirme", job)?;
    step(&mut git(&["checkout", "-q", "--detach", COMMIT]), "Açma", job)?;
    job.update(0.6, "Çizim paketleri kuruluyor");
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    step(ffmpeg::command(npm).args(["ci", "--silent", "--no-audit", "--no-fund"]).current_dir(&folder), "Paket kurulumu", job)?;
    job.update(0.8, "Çizim tarayıcısı hazırlanıyor");
    step(ffmpeg::command("node").args(["node_modules/playwright-core/cli.js", "install", "chromium-headless-shell"]).current_dir(&folder), "Tarayıcı kurulumu", job)?;
    std::fs::write(mark, COMMIT)?;
    Ok(json!({"installed": true}))
}
