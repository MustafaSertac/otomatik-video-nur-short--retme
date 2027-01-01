//! FFmpeg çağrıları.
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use regex::Regex;

use crate::error::{Error, Result};

/// Windows'ta konsol penceresi açılmadan çalışan komut.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    command
}

/// Sıra: .env (VIDEO_FFMPEG), stüdyonun indirdiği kopya, sistemdeki FFmpeg.
pub static EXE: LazyLock<PathBuf> = LazyLock::new(|| {
    let chosen = crate::config::key("VIDEO_FFMPEG");
    if !chosen.is_empty() { return chosen.into(); }
    let own = own_copy();
    if own.is_file() { own } else { "ffmpeg".into() }
});

pub fn own_copy() -> PathBuf {
    crate::config::DATA.join("araclar").join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" })
}

#[derive(Debug, Default, Clone)]
pub struct Info {
    pub duration: Option<f64>,
    pub audio: bool,
    pub width: Option<i32>,
    pub height: Option<i32>,
}

pub fn probe(path: impl AsRef<std::ffi::OsStr>) -> Result<Info> {
    static DURATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Duration: (\d+):(\d+):(\d+(?:\.\d+)?)").unwrap());
    static VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Stream #.*Video:.*?[ ,](\d{2,5})x(\d{2,5})").unwrap());
    static AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Stream #.*Audio:").unwrap());
    let out = command(&*EXE).args(["-hide_banner", "-nostdin", "-i"]).arg(path).stdin(Stdio::null()).output()
        .map_err(|e| Error::Internal(format!("FFmpeg çalıştırılamadı: {e}")))?;
    let text = String::from_utf8_lossy(&out.stderr);
    let size = VIDEO.captures(&text);
    let side = |n: usize| size.as_ref().and_then(|c| c[n].parse().ok());
    Ok(Info {
        duration: DURATION.captures(&text).map(|c| {
            let part = |n: usize| c[n].parse::<f64>().unwrap_or(0.0);
            part(1) * 3600.0 + part(2) * 60.0 + part(3)
        }),
        audio: AUDIO.is_match(&text), width: side(1), height: side(2),
    })
}

/// Farklı türdeki değerleri komut satırı parçalarına çevirir.
#[macro_export]
macro_rules! args {
    ($($x:expr),* $(,)?) => { vec![$($crate::ffmpeg::Arg::arg(&$x)),*] };
}
pub trait Arg { fn arg(&self) -> OsString; }
macro_rules! arg_text { ($($t:ty),*) => {$(impl Arg for $t { fn arg(&self) -> OsString { self.to_string().into() } })*}; }
arg_text!(str, String, f64, i32, i64, u32, u64, usize);
impl Arg for Path { fn arg(&self) -> OsString { self.into() } }
impl Arg for PathBuf { fn arg(&self) -> OsString { self.into() } }
impl<T: Arg + ?Sized> Arg for &T { fn arg(&self) -> OsString { (**self).arg() } }

#[derive(Default)]
pub struct Run<'a> {
    pub cwd: Option<&'a Path>,
    pub total: Option<f64>,
    pub progress: Option<&'a dyn Fn(f64)>,
    pub cancelled: Option<&'a dyn Fn() -> bool>,
}

/// FFmpeg'i çalıştırır, ilerlemeyi 0-1 arasında bildirir ve iptali dinler.
pub fn run(args: Vec<OsString>, with: Run) -> Result<()> {
    let mut command = command(&*EXE);
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-stats_period", "0.3", "-progress", "pipe:1"])
        .args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(cwd) = with.cwd { command.current_dir(cwd); }
    let mut child = command.spawn().map_err(|e| Error::Internal(format!("FFmpeg çalıştırılamadı: {e}")))?;
    let mut errors = child.stderr.take().unwrap();
    let log = std::thread::spawn(move || { let mut text = Vec::new(); let _ = errors.read_to_end(&mut text); text });
    for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(|l| l.ok()) {
        if with.cancelled.is_some_and(|f| f()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if let (Some(total), Some(report), Some(us)) = (with.total, with.progress, line.strip_prefix("out_time_us="))
            && let Ok(us) = us.trim().parse::<f64>() {
            report((us / 1e6 / total).clamp(0.0, 1.0));
        }
    }
    let status = child.wait()?;
    let log = String::from_utf8_lossy(&log.join().unwrap_or_default()).trim().to_string();
    if status.success() { return Ok(()); }
    let tail: String = log.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
    // Ses adresi geçici erişim imzası taşır, iletiye yazılmaz.
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://\S+").unwrap());
    Err(Error::Internal(format!("FFmpeg hata verdi: {}", ADDRESS.replace_all(&tail, "<ses adresi>"))))
}

/// Denenen ekran kartı kodlayıcıları, tercih sırasıyla.
const CARDS: [(&str, &str); 3] = [("h264_nvenc", "NVIDIA ekran kartı"), ("h264_qsv", "Intel ekran kartı"), ("h264_amf", "AMD ekran kartı")];
pub const CPU: &str = "libx264";

/// Bu bilgisayarda bulunan ekran kartı kodlayıcısı.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Card { pub encoder: Option<&'static str>, pub name: &'static str, pub note: String }

/// Hata yalnız eski sürücüdense gereken sürümü verir.
pub fn needed_driver(log: &str) -> Option<&str> {
    log.split("minimum required Nvidia driver for nvenc is ").nth(1)?.split(|c: char| !c.is_ascii_digit() && c != '.').next().filter(|v| !v.is_empty())
}

/// Her kodlayıcıyla birkaç kare dener; listede görünmesi çalıştığı anlamına gelmez. Sonuç saklanır, sürücü güncellenince stüdyo yeniden açılır.
pub fn card() -> &'static Card {
    static FOUND: LazyLock<Card> = LazyLock::new(|| {
        let mut note = String::new();
        for (encoder, name) in CARDS {
            let mut a = args!["-hide_banner", "-loglevel", "error", "-nostdin", "-f", "lavfi", "-i", "color=s=1080x1920:r=30:d=0.2"];
            a.extend(video_args(encoder, 20));
            a.extend(args!["-f", "null", "-"]);
            let Ok(out) = command(&*EXE).args(a).stdin(Stdio::null()).stdout(Stdio::null()).output() else { break };
            if out.status.success() { return Card { encoder: Some(encoder), name, note }; }
            if let Some(v) = needed_driver(&String::from_utf8_lossy(&out.stderr)) { note = format!("NVIDIA ekran kartınızı kullanmak için sürücüsünü {v} veya üstüne güncelleyip stüdyoyu yeniden açın."); }
        }
        Card { note, ..Default::default() }
    });
    &FOUND
}

pub fn video_args(encoder: &str, quality: u32) -> Vec<OsString> {
    match encoder {
        "h264_nvenc" => args!["-c:v", encoder, "-preset", "p5", "-rc", "vbr", "-cq", quality, "-b:v", "0", "-pix_fmt", "yuv420p"],
        "h264_qsv" => args!["-c:v", encoder, "-preset", "medium", "-global_quality", quality, "-pix_fmt", "nv12"],
        "h264_amf" => args!["-c:v", encoder, "-quality", "balanced", "-rc", "cqp", "-qp_i", quality, "-qp_p", quality, "-pix_fmt", "yuv420p"],
        _ => args!["-c:v", CPU, "-preset", "veryfast", "-crf", quality, "-pix_fmt", "yuv420p"],
    }
}

/// FFmpeg'i çalıştırıp günlüğünü verir; ölçüm süzgeçleri sonucu buraya yazar.
pub fn log(args: Vec<OsString>) -> Result<String> {
    let out = command(&*EXE).args(["-hide_banner", "-nostdin", "-nostats"]).args(args).stdin(Stdio::null()).stdout(Stdio::null()).output()?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    if !out.status.success() { return Err(Error::Internal("Ses çözümlenemedi.".into())); }
    Ok(text)
}

/// Bir programı süre sınırı ve iptal denetimiyle çalıştırır; standart çıktı satırları `line` işlevine gider.
/// Başarısızsa hata çıktısının sonunu döner. Alt süreçleriyle birlikte durdurur.
pub fn wait(command: &mut Command, seconds: u64, cancelled: &dyn Fn() -> bool, line: &dyn Fn(&str)) -> Result<String> {
    // Alt süreçler (Node'un açtığı tarayıcı) ayrı grupta olsun ki iptalde birlikte kapansın.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| Error::Invalid(format!("Program başlatılamadı: {e}")))?;
    let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (send, lines) = std::sync::mpsc::channel::<String>();
    let read = std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(std::result::Result::ok) { let _ = send.send(l); });
    let errors = std::thread::spawn(move || { let mut b = Vec::new(); let _ = BufReader::new(err).read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    let status = loop {
        for l in lines.try_iter() { line(&l); }
        if let Some(status) = child.try_wait()? { break status; }
        let stop = if cancelled() { Some(Error::Cancelled) } else if std::time::Instant::now() > end { Some(Error::Invalid("Süre sınırı aşıldı.".into())) } else { None };
        if let Some(stop) = stop {
            #[cfg(windows)]
            { let _ = self::command("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
            #[cfg(unix)]
            { let _ = self::command("kill").args(["-9", "--", &format!("-{}", child.id())]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
            let _ = child.kill();
            let _ = child.wait();
            return Err(stop);
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    };
    let _ = read.join();
    let text = errors.join().unwrap_or_default();
    if status.success() { return Ok(text); }
    let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    Err(Error::Invalid(crate::text::head(&tail[tail.len().saturating_sub(12)..].join("\n"), 1500)))
}
