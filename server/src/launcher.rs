//! Servisleri, paneli ve API'yi hazırlar; hepsini birlikte başlatır ve kapatır.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::config::{self, ROOT};
use crate::error::{Error, Result};
use crate::modules::{hub, jobs};
use crate::{ffmpeg, http, invalid};

/// Servislerin kendi parola dosyasından okuduğu ayarlar.
const SECRETS: [&str; 4] = ["POSTGRES_PASSWORD", "REDIS_PASSWORD", "MINIO_ACCESS_KEY", "MINIO_SECRET_KEY"];
const SKIP: [&str; 4] = ["node_modules", ".next", "next-env.d.ts", "tsconfig.tsbuildinfo"];
/// Sabit sürüm FFmpeg (imageio-ffmpeg paketi, BSD-2; içindeki FFmpeg GPL).
#[cfg(windows)]
const FFMPEG: (&str, &str) = ("https://files.pythonhosted.org/packages/d9/07/73b19acba7237928a8199c5526d9370b842bf51db457c4cbe835d7d2b9cd/imageio_ffmpeg-0.8.2-py3-none-win_amd64.whl", "c5d528e1daa9c17c71d7a600c31e1a0983ca739a20dd014159b2b7431b0b1ea7");

fn files(path: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_file() { out.push(path.into()); return Ok(()); }
    for entry in std::fs::read_dir(path)? { files(&entry?.path(), out)?; }
    Ok(())
}

/// Yalnız değişen parçayı yeniden kurmak için içerik özeti.
fn digest(paths: &[PathBuf]) -> Result<String> {
    let mut all = Vec::new();
    for path in paths { files(path, &mut all)?; }
    all.sort();
    let mut sum = Sha256::new();
    for file in all {
        sum.update(file.strip_prefix(&*ROOT).unwrap_or(&file).to_string_lossy().as_bytes());
        sum.update(std::fs::read(&file)?);
    }
    Ok(hex::encode(sum.finalize()))
}

fn step(mark: &Path, value: &str, label: &str, command: &mut Command) -> Result<()> {
    if std::fs::read_to_string(mark).is_ok_and(|t| t == value) { return Ok(()); }
    println!("{label}");
    if !command.status()?.success() { return Err(invalid!("{label}: tamamlanamadı. Yukarıdaki iletiyi kontrol edin.")); }
    Ok(std::fs::write(mark, value)?)
}

fn secret() -> String { hex::encode(rand::random::<[u8; 20]>()) }

/// İlk çalıştırmada .env dosyasını oluşturur ve boş parolaları doldurur; diğer satırlara dokunmaz.
pub fn fill_env(text: &str, secret: impl Fn() -> String) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for name in SECRETS {
        let value = if name == "MINIO_ACCESS_KEY" { "video-ekibi".into() } else { secret() };
        match lines.iter_mut().find(|l| l.starts_with(&format!("{name}="))) {
            Some(line) => if line.trim_end() == format!("{name}=") { *line = format!("{name}={value}"); },
            None => lines.push(format!("{name}={value}")),
        }
    }
    lines.join("\n") + "\n"
}

fn docker() -> bool { Command::new("docker").arg("info").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }

/// Kapalıysa Docker Desktop'ı açıp hazır olmasını bekler.
fn wake_docker() -> bool {
    let app = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join("Docker/Docker/Docker Desktop.exe");
    if !app.is_file() || Command::new(app).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_err() { return false; }
    println!("Docker Desktop açılıyor");
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(180) { std::thread::sleep(Duration::from_secs(3)); if docker() { return true; } }
    false
}

fn write_env() -> Result<()> {
    let env = config::env_path();
    let text = match std::fs::read_to_string(&env) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::read_to_string(ROOT.join(".env.example"))?,
        Err(e) => return Err(e.into()),
    };
    let full = fill_env(&text, secret);
    if !env.is_file() || full.lines().ne(text.lines()) {
        std::fs::write(&env, full)?;
        config::reload();
    }
    Ok(())
}

/// Docker kurulumu: .env dosyasını tamamlar, parolaları servislerin okuyacağı klasöre ayrı dosyalar olarak yazar.
pub fn write_secrets() -> Result<()> {
    let folder = PathBuf::from(std::env::var_os("STUDIO_SECRETS").ok_or_else(|| invalid!("STUDIO_SECRETS klasörü belirtilmeli."))?);
    write_env()?;
    for name in SECRETS { std::fs::write(folder.join(name), config::key(name))?; }
    Ok(())
}

fn services() -> Result<()> {
    write_env()?;
    if !docker() && !wake_docker() {
        return Err(invalid!("Docker çalışmıyor. Docker Desktop uygulamasını açın, hazır olunca yeniden deneyin."));
    }
    println!("Veritabanı ve ses deposu başlatılıyor");
    if !Command::new("docker").args(["compose", "up", "-d", "--wait", "--quiet-pull"]).current_dir(&*ROOT).status()?.success() {
        return Err(invalid!("Veritabanı veya ses deposu başlatılamadı. Yukarıdaki iletiyi kontrol edin."));
    }
    Ok(())
}

fn ready_ffmpeg() -> bool {
    let path = config::key("VIDEO_FFMPEG");
    let path = if !path.is_empty() { path.into() } else if ffmpeg::own_copy().is_file() { ffmpeg::own_copy() } else { PathBuf::from("ffmpeg") };
    ffmpeg::command(path).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn install_ffmpeg() -> Result<()> {
    println!("FFmpeg indiriliyor");
    let body = hub::retry(None, || {
        let body = ureq::get(FFMPEG.0).call()?.body_mut().with_config().limit(200 << 20).read_to_vec()?;
        if hex::encode(Sha256::digest(&body)) != FFMPEG.1 { return Err(invalid!("FFmpeg paketinin özeti tutmuyor.")); }
        Ok(body)
    })?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(body)).map_err(|e| Error::Internal(format!("FFmpeg paketi açılamadı: {e}")))?;
    let name = zip.file_names().flatten().find(|n| n.ends_with(".exe")).map(|n| n.to_string()).ok_or_else(|| invalid!("Pakette FFmpeg yok."))?;
    let target = ffmpeg::own_copy();
    std::fs::create_dir_all(target.parent().unwrap())?;
    let mut part = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
    std::io::copy(&mut zip.by_name(&name).map_err(|e| Error::Internal(e.to_string()))?, &mut part)?;
    part.persist(target).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(not(windows))]
fn install_ffmpeg() -> Result<()> { let _ = hub::free_space; Err(invalid!("FFmpeg bulunamadı. Sisteminizin paket yöneticisiyle kurun.")) }

fn start_panel(host: &str) -> Command {
    let front = ROOT.join("frontend");
    let mut start = Command::new("node");
    start.arg(front.join("node_modules/next/dist/bin/next")).args(["start", "-H", host, "-p", "3000"]).env("NEXT_TELEMETRY_DISABLED", "1").current_dir(front);
    start
}

/// Paneli gerektiğinde kurup derler ve başlatma komutunu verir.
fn panel() -> Result<Command> {
    let front = ROOT.join("frontend");
    if !Command::new("node").arg("--version").stdout(Stdio::null()).status().is_ok_and(|s| s.success()) {
        return Err(invalid!("Node.js 20.9 veya üstü gerekli: https://nodejs.org"));
    }
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    step(&front.join("node_modules/.kurulum"), &digest(&[front.join("package-lock.json")])?, "Panel paketleri kuruluyor",
         Command::new(npm).args(["ci", "--no-fund", "--no-audit"]).current_dir(&front))?;
    let sources: Vec<PathBuf> = std::fs::read_dir(&front)?.flatten().filter(|e| !SKIP.contains(&&*e.file_name().to_string_lossy())).map(|e| e.path()).collect();
    let next = front.join("node_modules/next/dist/bin/next");
    step(&front.join(".next/.kurulum"), &digest(&sources)?, "Panel derleniyor",
         Command::new("node").arg(&next).arg("build").env("NEXT_TELEMETRY_DISABLED", "1").current_dir(&front))?;
    Ok(start_panel("127.0.0.1"))
}

fn answers() -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 3000)), Duration::from_millis(500)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let mut head = [0; 12];
    s.write_all(b"GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nConnection: close\r\n\r\n").is_ok() && s.read_exact(&mut head).is_ok() && head.ends_with(b"200")
}

fn open_browser() {
    let address = "http://localhost:3000";
    let _ = if cfg!(windows) { ffmpeg::command("cmd").args(["/C", "start", "", address]).status() }
            else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(address).status() };
}

/// Hata olsa da panel sürecini açık bırakmaz.
struct Panel(Child);
impl Drop for Panel { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

/// `docker`: imajın içinde çalışır. Servisleri compose başlatmıştır, panel derlenmiştir; dışarıya hangi adresten
/// açılacağını compose dosyasındaki `ports` belirler.
pub fn run(browser: bool, api_only: bool, docker: bool) -> Result<()> {
    let browser = browser && !docker;
    let port: u16 = config::get("STUDIO_PORT", "8000").parse().map_err(|_| invalid!("STUDIO_PORT geçersiz."))?;
    let busy = |p: u16| invalid!("{p} numaralı bağlantı noktası kullanımda. Stüdyo zaten açık olabilir: http://localhost:3000");
    if !api_only && answers() {
        println!("Stüdyo zaten açık: http://localhost:3000");
        if browser { open_browser(); }
        return Ok(());
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|_| busy(port))?;
    listener.set_nonblocking(true)?;
    if !api_only && TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 3000)), Duration::from_millis(500)).is_ok() { return Err(busy(3000)); }
    if !docker { services()?; }
    config::prepare()?;
    if !ready_ffmpeg() { install_ffmpeg()?; }
    let panel = if api_only { None } else { Some(if docker { start_panel("0.0.0.0") } else { panel()? }) };
    let threads = http::start()?;
    let outcome = tokio::runtime::Runtime::new()?.block_on(async {
        let server = axum::serve(tokio::net::TcpListener::from_std(listener)?, http::router()).into_future();
        let window = async {
            let Some(mut command) = panel else {
                println!("API hazır: http://127.0.0.1:{port}");
                return std::future::pending().await;
            };
            let mut child = Panel(command.env("STUDIO_API", format!("http://127.0.0.1:{port}")).spawn()?);
            let began = Instant::now();
            while !tokio::task::spawn_blocking(answers).await.unwrap_or(false) {
                if child.0.try_wait()?.is_some() || began.elapsed() > Duration::from_secs(60) { return Err(invalid!("Panel başlatılamadı. Yukarıdaki iletiyi kontrol edin.")); }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            if docker { println!("Stüdyo hazır: http://localhost:{}", config::get("STUDYO_PORT", "3000")); } else { println!("\nStüdyo hazır: http://localhost:3000   Kapatmak için Ctrl+C"); }
            if browser { open_browser(); }
            while child.0.try_wait()?.is_none() { tokio::time::sleep(Duration::from_secs(1)).await; }
            Err(invalid!("Panel beklenmedik biçimde kapandı."))
        };
        tokio::select! {
            r = server => r.map_err(Error::from),
            r = window => r,
            _ = tokio::signal::ctrl_c() => { println!("Kapatılıyor"); Ok(()) }
        }
    });
    jobs::stop(threads);
    outcome
}
