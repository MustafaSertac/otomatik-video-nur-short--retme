//! Sahne planından altyazılı 1080×1920 MP4 üretir.
use std::ffi::OsString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::jobs::Job;
use super::projects::{self, Fit, Kind, Project, Scene};
use super::stock;
use crate::args;
use crate::config::{self, FPS, HEIGHT, WIDTH};
use crate::error::{Error, Result};
use crate::ffmpeg::{self, Run};
use crate::{db, invalid, media};

fn header() -> String {
    let (font, quote) = (config::get("VIDEO_FONT", "Segoe UI"), config::get("VIDEO_QUOTE_FONT", "Georgia"));
    format!("[Script Info]
ScriptType: v4.00+
PlayResX: {WIDTH}
PlayResY: {HEIGHT}
WrapStyle: 0
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Speech,{font},76,&H00FFFFFF,&H00201A12,&H80000000,-1,0,1,4,2,2,96,96,470,1
Style: Quote,{quote},74,&H00D8F1FB,&H00201A12,&H80000000,0,0,1,4,2,5,110,110,0,1
Style: SpeechDark,{font},76,&H00201A12,&H00F4F8FA,&H80FFFFFF,-1,0,1,3,0,2,96,96,470,1
Style: QuoteDark,{quote},74,&H00201A12,&H00F4F8FA,&H80FFFFFF,0,0,1,3,0,5,110,110,0,1
Style: Draft,{font},34,&H40FFFFFF,&H60201A12,&H80000000,-1,0,1,2,0,8,60,60,120,1

[Events]
Format: Layer, Start, End, Style, Text
")
}

fn stamp(sec: f64) -> String {
    let cs = (sec * 100.0).round_ties_even() as i64;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100)
}

fn escape(text: &str) -> String {
    text.replace('\\', "⧵").replace('{', "(").replace('}', ")").replace('\n', " ")
}

/// `light(saniye, alıntı mı)`: yazının arkası açık renkliyse koyu yazı kullanılır.
pub fn subtitles(p: &Project, light: impl Fn(f64, bool) -> bool) -> String {
    let mut out = header();
    for s in &p.plan.scenes {
        let quote = s.kind == Kind::Quote;
        if !(p.plan.captions || quote) { continue; }
        let mut text = escape(&s.text);
        if quote && s.verified { text += &format!(r"\N{{\fs38\alpha&H30&}}{}", escape(&s.source_ref)); }
        out += &format!("Dialogue: 0,{},{},{},{{\\fad(140,90)}}{text}\n", stamp(s.start_sec), stamp(s.end_sec), match (quote, light(s.start_sec, quote)) { (true, false) => "Quote", (true, true) => "QuoteDark", (false, false) => "Speech", (false, true) => "SpeechDark" });
    }
    if projects::is_draft(&p.plan) {
        out += &format!("Dialogue: 1,{},{},Draft,TASLAK · doğrulanmamış alıntı\n", stamp(0.0), stamp(p.duration));
    }
    out
}

/// Kullanıcı ekran kartıyla kodlamayı kapattı mı? Kapatmadıkça çalışan kart kendiliğinden kullanılır.
pub fn card_allowed() -> Result<bool> { Ok(db::one("SELECT value FROM meta WHERE key='kodlayici'", &[])?.is_none_or(|r| r["value"] != "islemci")) }
pub fn allow_card(auto: bool) -> Result<()> {
    db::execute("INSERT INTO meta VALUES('kodlayici',$1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", &[&if auto { "otomatik" } else { "islemci" }]).map(|_| ())
}
/// Sıradaki üretimin kodlayıcısı. Bir üretim boyunca değişmesin diye başta bir kez sorulur.
pub fn encoder() -> Result<&'static str> { Ok(if card_allowed()? { ffmpeg::card().encoder.unwrap_or(ffmpeg::CPU) } else { ffmpeg::CPU }) }
pub fn encoding() -> Result<Value> {
    let card = ffmpeg::card();
    Ok(json!({"auto": card_allowed()?, "encoder": encoder()?, "card": card.encoder.map(|_| card.name), "note": card.note}))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shot { pub asset: Option<i64>, pub start: f64, pub fit: Fit, pub frames: i64 }

/// Aynı görüntüyü kullanan komşu sahneleri tek çekimde birleştirir, görüntü baştan başlamaz.
pub fn shots(scenes: &[Scene]) -> Vec<Shot> {
    let mut out: Vec<Shot> = Vec::new();
    let frame = |sec: f64| (sec * FPS as f64).round_ties_even() as i64;
    for s in scenes {
        let frames = frame(s.end_sec) - frame(s.start_sec);
        match out.last_mut() {
            Some(last) if (last.asset, last.start, last.fit) == (s.asset_id, s.asset_start, s.fit) => last.frames += frames,
            _ if frames > 0 => out.push(Shot { asset: s.asset_id, start: s.asset_start, fit: s.fit, frames }),
            _ => {}
        }
    }
    out
}

/// Çekimde yazının geleceği bandın ortalama parlaklığı açık mı? Ölçülemezse koyu zemin sayılır.
pub fn light_band(clip: &std::path::Path, quote: bool) -> bool {
    let band = if quote { "crop=iw:ih*0.3:0:ih*0.35" } else { "crop=iw:ih*0.2:0:ih*0.56" };
    let log = ffmpeg::log(args!["-loglevel", "info", "-skip_frame", "nokey", "-i", clip, "-vf", format!("{band},signalstats,metadata=print:key=lavfi.signalstats.YAVG"), "-an", "-f", "null", "-"]).unwrap_or_default();
    let all: Vec<f64> = log.lines().filter_map(|l| l.split("signalstats.YAVG=").nth(1)?.trim().parse().ok()).collect();
    !all.is_empty() && all.iter().sum::<f64>() / all.len() as f64 > 150.0
}

fn shot_args(shot: &Shot, index: usize, dim: f64) -> Result<Vec<OsString>> {
    let seconds = shot.frames as f64 / FPS as f64;
    let dark = if dim > 0.0 { format!(",drawbox=c=black@{dim}:t=fill") } else { String::new() };
    let Some(id) = shot.asset else {
        let (a, b) = [("0x0b2f2f", "0x1f5a50"), ("0x15233f", "0x2f4d74"), ("0x33241a", "0x6b4a2c")][index % 3];
        return Ok(args!["-f", "lavfi", "-i", format!("gradients=s={WIDTH}x{HEIGHT}:r={FPS}:c0={a}:c1={b}:x0=0:y0=0:x1={WIDTH}:y1={HEIGHT}:speed=0.008"),
                        "-vf", "noise=alls=3:allf=t,format=yuv420p"]);
    };
    let item = stock::asset(id)?;
    let path = config::assets().join(&item.file);
    if !path.is_file() { return Err(invalid!("Medya dosyası bulunamadı: {}", item.title)); }
    let frame = |w: u32, h: u32| match shot.fit {
        Fit::Contain => format!("split[a][b];[a]scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},gblur=sigma=14,eq=brightness=-0.18,scale={w}:{h}[bg];\
            [b]scale={}:{}:force_original_aspect_ratio=decrease[fg];[bg][fg]overlay=(W-w)/2:(H-h)*0.38", w / 4, h / 4, w / 4, h / 4, w * 9 / 10, h * 7 / 10),
        Fit::Cover => format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
    };
    if item.kind == "image" {
        let zoom = format!("zoompan=z='1+0.10*on/{0}':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d={0}:s={WIDTH}x{HEIGHT}:fps={FPS}", shot.frames);
        return Ok(args!["-i", path, "-vf", format!("{},{zoom}{dark},setsar=1,format=yuv420p", frame(WIDTH * 2, HEIGHT * 2))]);
    }
    let start = shot.start.min((item.duration.unwrap_or(0.0) - 0.5).max(0.0));
    Ok(args!["-stream_loop", "-1", "-ss", start, "-t", start + seconds + 1.0, "-i", path,
             "-vf", format!("fps={FPS},{}{dark},setsar=1,format=yuv420p", frame(WIDTH, HEIGHT))])
}

/// Videonun küçük resmi. İlk istekte çıkarılır ve videonun yanında saklanır; böylece eski videolarda da çalışır.
pub fn thumb(film: &std::path::Path) -> Result<std::path::PathBuf> {
    static ONE: Mutex<()> = Mutex::new(());
    if film.extension().is_none_or(|e| e != "mp4") { return Err(invalid!("Küçük resim yalnız videolar için çıkarılır.")); }
    let target = film.with_extension("thumb.jpg");
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if target.is_file() { return Ok(target); }
    // Açılışta sahne henüz çizilmemiş olabilir; 3. saniyede hem görüntü hem ilk söz görünür.
    let at = (ffmpeg::probe(film)?.duration.unwrap_or(0.0) / 2.0).min(3.0);
    let work = tempfile::Builder::new().prefix("kapak-").tempdir_in(config::temp())?;
    let made = work.path().join("kapak.jpg");
    ffmpeg::run(args!["-ss", at, "-i", film, "-frames:v", 1, "-vf", "scale=270:-2", "-q:v", 3, &made], Run::default())?;
    std::fs::rename(&made, &target)?;
    Ok(target)
}

pub fn render(project_id: i64, version: i32, job: &Job) -> Result<Value> {
    let project = projects::get(project_id)?;
    if project.version != version { return Err(invalid!("Proje, iş başlamadan değişti. Yeniden üretin.")); }
    if project.plan.voice.is_none() { super::hub::ensure(project.recording_id, job)?; }
    let work = tempfile::Builder::new().prefix("render-").tempdir_in(config::temp())?;
    let folder = work.path();
    let (plan, total) = (&project.plan, project.duration);
    let parts = shots(&plan.scenes);
    let encoder = encoder()?;
    let everything: i64 = parts.iter().map(|p| p.frames).sum();
    job.update(0.0, "Sahneler hazırlanıyor");

    let (next, done, count, failed) = (AtomicUsize::new(0), AtomicU64::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    let problem: Mutex<Option<Error>> = Mutex::new(None);
    let shoot = || while !failed.load(Ordering::Relaxed) {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(shot) = parts.get(i) else { break };
        let outcome = shot_args(shot, i, plan.dim).and_then(|mut a| {
            a.extend(args!["-an", "-frames:v", shot.frames, "-r", FPS]);
            a.extend(ffmpeg::video_args(encoder, 18));
            a.extend(args!["-video_track_timescale", 15360, format!("{i:03}.mp4")]);
            ffmpeg::run(a, Run { cwd: Some(folder), cancelled: Some(&|| failed.load(Ordering::Relaxed) || job.cancelled()), ..Default::default() })
        });
        match outcome {
            Ok(()) => {
                let frames = done.fetch_add(shot.frames as u64, Ordering::Relaxed) + shot.frames as u64;
                let n = count.fetch_add(1, Ordering::Relaxed) + 1;
                job.update(0.6 * frames as f64 / everything as f64, &format!("Sahne çekimi {n} / {}", parts.len()));
            }
            Err(e) => {
                failed.store(true, Ordering::Relaxed);
                let mut first = problem.lock().unwrap();
                if first.is_none() || matches!(*first, Some(Error::Cancelled)) { *first = Some(e); }
            }
        }
    };
    std::thread::scope(|s| for _ in 0..3 { s.spawn(shoot); });
    if let Some(e) = problem.into_inner().unwrap() { return Err(e); }

    std::fs::write(folder.join("list.txt"), (0..parts.len()).map(|i| format!("file '{i:03}.mp4'\n")).collect::<String>())?;
    let seen = std::cell::RefCell::new(std::collections::HashMap::new());
    std::fs::write(folder.join("text.ass"), subtitles(&project, |at, quote| {
        let mut end = 0;
        let i = parts.iter().position(|p| { end += p.frames; at * (FPS as f64) + 1.0 < end as f64 }).unwrap_or(parts.len() - 1);
        *seen.borrow_mut().entry((i, quote)).or_insert_with(|| light_band(&folder.join(format!("{i:03}.mp4")), quote))
    }))?;
    let fade = |cut: f64| (total - cut).max(0.0);
    let voice = format!("[1:a:0]aresample=48000,aformat=channel_layouts=stereo,afade=t=in:d=0.04,afade=t=out:st={}:d=0.25,apad,atrim=0:{total}", fade(0.25));
    let mut a = args!["-f", "concat", "-safe", 0, "-i", "list.txt"];
    match &plan.voice {
        Some(v) => a.extend(args!["-i", config::assets().join(stock::asset(v.asset_id)?.file)]),
        None => a.extend(args!["-ss", project.start, "-t", total, "-i", media::source(&project.recording_path)?]),
    }
    let audio = if let Some(id) = plan.ambience_id {
        a.extend(args!["-stream_loop", "-1", "-i", config::assets().join(stock::asset(id)?.file)]);
        format!("{voice},loudnorm=I=-15:TP=-2:LRA=11,aresample=48000[v];\
            [2:a:0]aresample=48000,aformat=channel_layouts=stereo,atrim=0:{total},loudnorm=I=-16:TP=-2,aresample=48000,\
            volume={}dB,afade=t=in:d=1,afade=t=out:st={}:d=1.2[m];\
            [v][m]amix=inputs=2:normalize=0:duration=first,alimiter=limit=0.84:level=0[a]", plan.ambience_db, fade(1.2))
    } else {
        format!("{voice},loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000[a]")
    };
    a.extend(args!["-filter_complex", format!("[0:v]ass=text.ass[o];{audio}"), "-map", "[o]", "-map", "[a]"]);
    a.extend(ffmpeg::video_args(encoder, 20));
    a.extend(args!["-r", FPS, "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
                   "-c:a", "aac", "-b:a", "192k", "-t", total, "-movflags", "+faststart", "film.mp4"]);
    ffmpeg::run(a, Run { cwd: Some(folder), total: Some(total), cancelled: Some(&|| job.cancelled()),
                         progress: Some(&|p| job.update(0.6 + 0.39 * p, "Altyazı ve ses birleştiriliyor")) })?;
    let film = folder.join("film.mp4");
    let info = ffmpeg::probe(&film)?;
    let length = info.duration.unwrap_or(0.0);
    if (info.width, info.height) != (Some(WIDTH as i32), Some(HEIGHT as i32)) || !info.audio || (length - total).abs() > 0.15 {
        return Err(Error::Internal("Üretilen dosya süre, boyut veya ses denetiminden geçmedi.".into()));
    }
    let name = format!("{}-v{version}-{}-{}", crate::text::slug(&project.title), if project.draft { "taslak" } else { "final" }, job.id);
    let out = config::outputs();
    std::fs::write(out.join(format!("{name}.srt")), projects::srt(&project)?)?;
    std::fs::write(out.join(format!("{name}.txt")), projects::credits(&project)?)?;
    let target = out.join(format!("{name}.mp4"));
    std::fs::rename(&film, &target)?;
    Ok(json!({"file": format!("{name}.mp4"), "srt": format!("{name}.srt"), "credits": format!("{name}.txt"), "draft": project.draft,
              "version": version, "duration": length, "bytes": target.metadata()?.len(), "encoder": encoder}))
}
