//! Hugging Face'teki Risale-i Nur ses arşivi: sohbet metnini dizine ekler, sesleri gerektikçe indirir.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use bytes::Bytes;
use parquet::file::metadata::{ParquetMetaData, ParquetMetaDataReader};
use parquet::file::properties::ReaderProperties;
use parquet::file::reader::{ChunkReader, FileReader, Length, RowGroupReader, SerializedFileReader};
use parquet::file::serialized_reader::SerializedRowGroupReader;
use parquet::record::{Field, Row};
use parquet::schema::types::Type;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::archive::{self, Recording};
use super::jobs::Job;
use super::transcripts::{Line, Word};
use crate::error::{Error, Result};
use crate::ffmpeg::{self, Run};
use crate::text::{fold, round3};
use crate::{args, cache, config, db, invalid, media, missing};

pub struct Repo(pub &'static str, pub &'static str);
const HOST: &str = "https://huggingface.co";
// Sürümler sabittir: arşiv sonradan değişse de dizin ile ses birbirini tutar.
pub const TALKS: Repo = Repo("risaleinur/risale-i-nur-sohbet", "bc48a46e2517ce14db3c687aeb28c6ffaaa35a3b");
pub const CORPUS: Repo = Repo("risaleinur/risale-nur-audio", "6f5104b83e32ff7953804c6142609f02e5d9a7b6");
pub const CLIPS: Repo = Repo("risaleinur/risalei-nur-text-audio", "4fdd896679054339a1ef8342a88b598e9e8b4508");
const RATE: f64 = 16000.0;
const MISSING: f64 = 2.0; // Arşivde bulunmayan cümlenin yerine konan sessizlik (sn)

static HTTP: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20)))
    .timeout_recv_response(Some(Duration::from_secs(60))).max_idle_connections_per_host(8).user_agent("video-ekibi").build().into());

/// Sesin nereden indirileceği.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Origin {
    Talk { file: String, sha256: String },
    /// groups: (paket sırası, satır grubu); lines: (cümle sırası, kaynaktaki başlangıç, bitiş)
    Book { id: String, groups: Vec<(usize, usize)>, lines: Vec<(i64, Option<f64>, Option<f64>)> },
}

/// Ağ ve depo hatalarında bekleyip yeniden dener.
pub fn retry<T>(job: Option<&Job>, mut work: impl FnMut() -> Result<T>) -> Result<T> {
    let mut n = 0;
    loop {
        if let Some(job) = job { job.check()?; }
        match work() {
            Ok(value) => return Ok(value),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) if n == 4 => return Err(invalid!("{e} İnternet bağlantınızı kontrol edip yeniden deneyin.")),
            Err(e) => {
                let wait = 2u64 << n;
                if let Some(job) = job { job.update(0.0, &format!("{e} {wait} sn sonra yeniden denenecek")); }
                for _ in 0..wait * 4 {
                    if let Some(job) = job { job.check()?; }
                    std::thread::sleep(Duration::from_millis(250));
                }
                n += 1;
            }
        }
    }
}

fn url(repo: &Repo, path: &str) -> String { format!("{HOST}/datasets/{}/resolve/{}/{path}", repo.0, repo.1) }

/// Klasördeki parquet dosyaları: (yol, özet)
pub fn files(repo: &Repo, folder: &str) -> Result<Vec<(String, Option<String>)>> {
    let list: Vec<Value> = HTTP.get(format!("{HOST}/api/datasets/{}/tree/{}/{folder}", repo.0, repo.1)).query("recursive", "true").query("limit", "1000")
        .call()?.body_mut().with_config().limit(30 << 20).read_json()?;
    Ok(list.iter().filter_map(|f| Some((f["path"].as_str().filter(|p| p.ends_with(".parquet"))?.to_string(), f["lfs"]["oid"].as_str().map(str::to_string)))).collect())
}

/// Dosyayı geçici klasöre indirir ve özetini denetler.
pub fn fetch(repo: &Repo, path: &str, sha: Option<&str>, job: Option<&Job>) -> Result<PathBuf> {
    let target = config::HUB_TEMP.join(repo.0.split('/').nth(1).unwrap()).join(path);
    if target.is_file() { return Ok(target); }
    std::fs::create_dir_all(target.parent().unwrap())?;
    retry(job, || {
        let mut part = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
        let mut body = HTTP.get(url(repo, path)).call()?.into_body().into_reader();
        let (mut digest, mut block) = (Sha256::new(), vec![0; 1 << 20]);
        loop {
            if let Some(job) = job { job.check()?; }
            let n = body.read(&mut block)?;
            if n == 0 { break; }
            digest.update(&block[..n]);
            part.write_all(&block[..n])?;
        }
        if sha.is_some_and(|s| s != hex::encode(digest.finalize())) { return Err(invalid!("{path}: dosya özeti tutmuyor.")); }
        part.persist(&target).map_err(|e| e.error)?;
        Ok(target.clone())
    })
}

/// Parquet satırlarından yalnız istenen sütunları okur.
fn columns(schema: &Type, names: &[&str]) -> Result<Type> {
    let fields = schema.get_fields().iter().filter(|f| names.contains(&f.name())).cloned().collect();
    Ok(Type::group_type_builder(schema.name()).with_fields(fields).build()?)
}

fn field<'a>(row: &'a Row, name: &str) -> &'a Field {
    row.get_column_iter().find(|(n, _)| *n == name).map_or(&Field::Null, |(_, f)| f)
}
fn text(f: &Field) -> String { if let Field::Str(s) = f { s.clone() } else { String::new() } }
fn float(f: &Field) -> Option<f64> {
    match f { Field::Double(v) => Some(*v), Field::Float(v) => Some(*v as f64), Field::Long(v) => Some(*v as f64), Field::Int(v) => Some(*v as f64), _ => None }
}

pub fn read_table(path: &Path, names: &[&str], mut each: impl FnMut(&Row) -> Result<()>) -> Result<()> {
    let reader = SerializedFileReader::new(std::fs::File::open(path)?)?;
    let wanted = columns(reader.metadata().file_metadata().schema(), names)?;
    for row in reader.get_row_iter(Some(wanted))? { each(&row?)?; }
    Ok(())
}

// ---- Sohbet metni ----

struct Token { start: f64, end: f64, text: String }

/// Kelime zamanlarından cümle kurar. words: (başlangıç, bitiş, ham metin)
pub fn sentences(words: &[Word]) -> Vec<Line> {
    static SHORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:prof|doç|dr|hz|sn|vb|vs|bkz|yy|no|cilt|s|c|\d+|[\p{L}\p{N}])\.$").unwrap());
    let mut tokens: Vec<Token> = Vec::new();
    for (start, end, raw) in words {
        let mut pieces = raw.split_whitespace().peekable();
        if pieces.peek().is_some() && !raw.starts_with(char::is_whitespace)
            && let Some(last) = tokens.last_mut().filter(|t| start - t.end < 0.3) {
            last.end = last.end.max(*end);
            last.text.push_str(pieces.next().unwrap());
        }
        // Bir kelime 2,5 saniyeyi aşıyorsa döküm sessizliği kelimeye saymıştır.
        let stop = end.max(start + 0.02).min(start + 2.5);
        tokens.extend(pieces.map(|p| Token { start: *start, end: stop, text: p.into() }));
    }
    let (mut rows, mut line): (Vec<Line>, Vec<&Token>) = (Vec::new(), Vec::new());
    let mut close = |items: &[&Token]| if !items.is_empty() {
        rows.push(Line { start: items[0].start, end: items.iter().map(|t| t.end).fold(f64::MIN, f64::max), text: items.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "),
                         words: items.iter().map(|t| (t.start, t.end, t.text.clone())).collect(), ..Default::default() });
    };
    for (i, token) in tokens.iter().enumerate() {
        line.push(token);
        let stop = token.text.ends_with(['.', '!', '?', '…']) && !SHORT.is_match(&token.text) && line.len() >= 3;
        let pause = tokens.get(i + 1).is_some_and(|next| next.start - token.end >= if line.len() >= 3 { 1.2 } else { 3.0 });
        if stop || pause {
            close(&line);
            line.clear();
        } else if line.len() >= 30 || token.end - line[0].start >= 14.0 {
            // Noktalama yoksa cümleyi en uzun duraklamadan böl.
            let mut at = line.len();
            if line.len() > 3 {
                at = line.len() / 2;
                for n in at + 1..line.len() {
                    if line[n].start - line[n - 1].end > line[at].start - line[at - 1].end { at = n; }
                }
            }
            close(&line[..at]);
            line.drain(..at);
        }
    }
    close(&line);
    rows
}

/// Sohbetlerin metnini kaynağından indirir ve aranabilir yapar. Metin depoda dağıtılmaz.
pub fn index_talks(job: &Job) -> Result<Value> {
    let mut waiting: HashMap<String, (Recording, String)> = db::conn()?.query("SELECT path,title,duration,signature,book_uid,speaker,credit,ready FROM recordings
        WHERE source='sohbet' AND segment_count=0", &[])?.iter().map(|r| {
        let path: String = r.get(0);
        let lesson = path.rsplit('/').next().unwrap().trim_end_matches(".flac").to_string();
        (lesson, (Recording { path: path.clone(), title: r.get(1), duration: r.get(2), signature: r.get(3), book: r.get(4), speaker: r.get(5), credit: r.get(6),
                              ready: r.get(7), source: "sohbet".into() }, path))
    }).collect();
    let total = waiting.len();
    if total == 0 { return Ok(json!({"added": 0})); }
    job.update(0.0, "Sohbet metni indiriliyor");
    let list = retry(Some(job), || files(&TALKS, "data/word-timestamps"))?;
    let mut added = 0;
    for (path, sha) in &list {
        let file = fetch(&TALKS, path, sha.as_deref(), Some(job))?;
        let (mut now, mut words): (String, Vec<Word>) = Default::default();
        let mut finish = |lesson: &str, words: &mut Vec<Word>| -> Result<()> {
            job.check()?;
            let Some((recording, _)) = waiting.remove(lesson) else { words.clear(); return Ok(()) };
            words.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            let rows = sentences(words);
            words.clear();
            if rows.is_empty() { return Ok(()); }
            db::write(|tx| {
                // Metin inerken ses de inmiş olabilir.
                let ready: i32 = tx.query_one("SELECT ready FROM recordings WHERE path=$1", &[&recording.path])?.get(0);
                archive::store(tx, &Recording { ready, ..recording }, &rows).map(|_| ())
            })?;
            added += 1;
            if added % 25 == 0 { job.update(added as f64 / total as f64, &format!("{added} / {total} sohbet aranabilir")); }
            if added % 200 == 0 { cache::invalidate(); }
            Ok(())
        };
        read_table(&file, &["lesson_id", "start_ms", "end_ms", "text"], |row| {
            let lesson = text(field(row, "lesson_id"));
            if lesson != now {
                if !words.is_empty() { finish(&now, &mut words)?; }
                now = lesson;
            }
            words.push((float(field(row, "start_ms")).unwrap_or(0.0) / 1000.0, float(field(row, "end_ms")).unwrap_or(0.0) / 1000.0, text(field(row, "text"))));
            Ok(())
        })?;
        if !words.is_empty() { finish(&now, &mut words)?; }
        std::fs::remove_file(file)?;
    }
    db::conn()?.batch_execute("ANALYZE segments")?;
    cache::invalidate();
    Ok(json!({"added": added}))
}

// ---- Sesler ----

fn origin(id: i64) -> Result<(String, i32, Origin)> {
    let row = db::conn()?.query_opt("SELECT path,ready,origin FROM recordings WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Kayıt bulunamadı."))?;
    let origin = row.get::<_, Option<&str>>(2).ok_or_else(|| invalid!("Bu kaydın indirme bilgisi yok."))?;
    Ok((row.get(0), row.get(1), serde_json::from_str(origin)?))
}

/// Kaydın sesi bu bilgisayarda yoksa indirir.
pub fn ensure(id: i64, job: &Job) -> Result<()> {
    let ready: i32 = db::conn()?.query_opt("SELECT ready FROM recordings WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Kayıt bulunamadı."))?.get(0);
    if ready == 0 { download(&[id], job)?; }
    Ok(())
}

pub fn free_space() -> u64 {
    let folder = config::MINIO_DIR.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf).unwrap_or_default();
    fs4::available_space(folder).unwrap_or(0)
}

/// Kayıtların kaplayacağı yaklaşık alan (ölçülen ortalama: sohbet 110, kitap 55 MB/saat).
const SIZE: &str = "coalesce(sum(duration/3600*CASE source WHEN 'kitap' THEN 55e6 ELSE 111e6 END),0)::float8";

pub fn summary() -> Result<Value> {
    let rows = db::list(&format!("SELECT source, count(*) total, sum(ready) ready, sum(duration) seconds, count(*) FILTER (WHERE segment_count=0) untold,
        {SIZE} AS bytes, coalesce(sum(duration/3600*CASE source WHEN 'kitap' THEN 55e6 ELSE 111e6 END) FILTER (WHERE ready=0),0)::float8 AS missing_bytes
        FROM recordings WHERE origin IS NOT NULL GROUP BY source ORDER BY source"), &[])?;
    let jobs = db::list("SELECT id,kind,status,progress,message FROM jobs WHERE kind IN ('ses','ses-toplu','sohbet-metni') AND (status IN ('queued','running')
        OR id=(SELECT max(id) FROM jobs j WHERE j.kind=jobs.kind AND j.status='failed' AND NOT EXISTS (SELECT 1 FROM jobs k WHERE k.kind=j.kind AND k.id>j.id))) ORDER BY id", &[])?;
    Ok(json!({"groups": rows, "free": free_space(), "folder": config::MINIO_DIR.to_string_lossy(), "jobs": jobs}))
}

/// Seçilen kapsamda sesi inmemiş kayıtlar.
pub fn pending(source: Option<&str>, book: Option<&str>) -> Result<Vec<i64>> {
    Ok(db::conn()?.query("SELECT id FROM recordings WHERE ready=0 AND origin IS NOT NULL AND ($1::text IS NULL OR source=$1) AND ($2::text IS NULL OR (book_uid=$2 AND source='kitap'))
        ORDER BY source,path", &[&source, &book])?.iter().map(|r| r.get(0)).collect())
}

pub fn download(ids: &[i64], job: &Job) -> Result<Value> {
    let need: f64 = db::conn()?.query_one(&format!("SELECT {SIZE} FROM recordings WHERE id=ANY($1) AND ready=0"), &[&ids])?.get(0);
    let free = free_space() as f64;
    if need + 3e9 > free {
        return Err(invalid!("Diskte yer yetmiyor. Yaklaşık {:.0} GB gerekli, {:.0} GB boş.", (need + 3e9) / 1e9, free / 1e9));
    }
    media::ensure_bucket()?;
    std::fs::create_dir_all(&*config::HUB_TEMP)?;
    let (mut talks, mut books) = (Vec::new(), Vec::new());
    for id in ids {
        let (path, ready, origin) = origin(*id)?;
        if ready == 1 { continue; }
        match origin {
            Origin::Talk { file, sha256 } => talks.push((*id, path, file, sha256)),
            Origin::Book { id: name, groups, lines } => books.push(Book { id: *id, path, name, groups, lines, clips: Vec::new() }),
        }
    }
    let (count, share) = (talks.len() + books.len(), books.len() as f64 / (talks.len() + books.len()).max(1) as f64);
    book_audio(books, share, job)?;
    for (n, (id, path, file, sha)) in talks.iter().enumerate() {
        let base = share + (1.0 - share) * n as f64 / talks.len() as f64;
        let label = if talks.len() > 1 { format!("{} / {} sohbet", n + 1, talks.len()) } else { "Ses indiriliyor".into() };
        retry(Some(job), || talk_audio(path, file, sha, |part, mb| job.update(base + (1.0 - share) * part / talks.len() as f64, &format!("{label}, {mb:.0} MB")), &|| job.cancelled()))?;
        mark(*id)?;
    }
    Ok(json!({"downloaded": count}))
}

fn mark(id: i64) -> Result<()> { db::execute("UPDATE recordings SET ready=1 WHERE id=$1", &[&id]).map(|_| ()) }

/// Okunan baytları sayar, özetini çıkarır ve istenince durur.
struct Meter { body: Box<dyn Read + Send>, digest: Arc<Mutex<Sha256>>, count: Arc<AtomicU64>, stop: Arc<AtomicBool> }
impl Read for Meter {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) { return Err(std::io::Error::other("durduruldu")); }
        let n = self.body.read(buf)?;
        self.digest.lock().unwrap().update(&buf[..n]);
        self.count.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Sohbeti doğrudan ses deposuna aktarır; özeti tutmayan kayıt hazır sayılmaz.
fn talk_audio(path: &str, file: &str, sha: &str, progress: impl Fn(f64, f64), cancelled: &dyn Fn() -> bool) -> Result<()> {
    let reply = HTTP.get(url(&TALKS, file)).call()?;
    let size: u64 = reply.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).ok_or_else(|| invalid!("Dosya boyutu bilinmiyor."))?;
    let (digest, count, stop) = (Arc::new(Mutex::new(Sha256::new())), Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
    let meter = Meter { body: Box::new(reply.into_body().into_reader()), digest: digest.clone(), count: count.clone(), stop: stop.clone() };
    let target = path.to_string();
    let sending = std::thread::spawn(move || media::put(&target, meter, size, "audio/flac"));
    while !sending.is_finished() {
        if cancelled() { stop.store(true, Ordering::Relaxed); }
        let done = count.load(Ordering::Relaxed);
        progress(done as f64 / size as f64, done as f64 / 1e6);
        std::thread::sleep(Duration::from_millis(100));
    }
    let sent = sending.join().map_err(|_| Error::Internal("Aktarım yarıda kaldı.".into()))?;
    if cancelled() { return Err(Error::Cancelled); }
    sent?;
    if hex::encode(digest.lock().unwrap().clone().finalize()) != sha {
        media::delete(path)?;
        return Err(invalid!("İnen dosyanın özeti tutmuyor."));
    }
    Ok(())
}

/// Uzak parquet dosyasının yalnız gereken parçasını bellekte tutar.
struct Sparse { size: u64, start: u64, data: Bytes }
impl Length for Sparse { fn len(&self) -> u64 { self.size } }
impl ChunkReader for Sparse {
    type T = bytes::buf::Reader<Bytes>;
    fn get_read(&self, start: u64) -> parquet::errors::Result<Self::T> {
        let at = start.checked_sub(self.start).filter(|a| *a <= self.data.len() as u64).ok_or_else(|| parquet::errors::ParquetError::EOF("parça eksik".into()))?;
        Ok(bytes::Buf::reader(self.data.slice(at as usize..)))
    }
    fn get_bytes(&self, start: u64, length: usize) -> parquet::errors::Result<Bytes> {
        let at = start.checked_sub(self.start).filter(|a| *a + length as u64 <= self.data.len() as u64).ok_or_else(|| parquet::errors::ParquetError::EOF("parça eksik".into()))?;
        Ok(self.data.slice(at as usize..at as usize + length))
    }
}

fn span(address: &str, range: &str) -> Result<(Bytes, u64)> {
    let mut reply = HTTP.get(address).header("Range", format!("bytes={range}")).call()?;
    if reply.status() != 206 { return Err(invalid!("Kaynak parça parça indirmeye izin vermedi.")); }
    let size = reply.headers().get("content-range").and_then(|v| v.to_str().ok()?.rsplit('/').next()?.parse().ok()).ok_or_else(|| invalid!("Dosya boyutu bilinmiyor."))?;
    Ok((Bytes::from(reply.body_mut().with_config().limit(1 << 30).read_to_vec()?), size))
}

pub struct Remote { address: String, size: u64, meta: Arc<ParquetMetaData> }

impl Remote {
    pub fn open(repo: &Repo, path: &str) -> Result<Self> {
        let address = url(repo, path);
        let (mut tail, size) = span(&address, "-65536")?;
        let length = u32::from_le_bytes(tail[tail.len() - 8..tail.len() - 4].try_into().unwrap()) as usize + 8;
        if length > tail.len() { tail = span(&address, &format!("-{length}"))?.0; }
        let meta = ParquetMetaDataReader::decode_metadata(&tail[tail.len() - length..tail.len() - 8])?;
        Ok(Remote { address, size, meta: Arc::new(meta) })
    }
    pub fn groups(&self) -> usize { self.meta.num_row_groups() }

    /// Bir satır grubunun istenen sütunlarını indirip satır satır verir.
    pub fn read(&self, group: usize, names: &[&str], mut each: impl FnMut(&Row) -> Result<()>) -> Result<()> {
        let ranges: Vec<(u64, u64)> = self.meta.row_group(group).columns().iter()
            .filter(|c| names.contains(&c.column_path().parts()[0].as_str())).map(|c| c.byte_range()).collect();
        let (from, to) = (ranges.iter().map(|r| r.0).min().unwrap(), ranges.iter().map(|r| r.0 + r.1).max().unwrap());
        let (data, _) = span(&self.address, &format!("{from}-{}", to - 1))?;
        let source = Arc::new(Sparse { size: self.size, start: from, data });
        let reader = SerializedRowGroupReader::new(source, self.meta.row_group(group), self.meta.page_index_for_row_group(group), Arc::new(ReaderProperties::builder().build()))?;
        let wanted = columns(self.meta.file_metadata().schema(), names)?;
        for row in reader.get_row_iter(Some(wanted))? { each(&row?)?; }
        Ok(())
    }
}

/// Cümleleri kayıt sırasına dizer. rows: (sıra, süre, kaynak başlangıcı, kaynak bitişi)
///
/// Her cümle için (yeni başlangıç, önünde eksik cümle var mı) döndürür. Bilinen duraklamalar
/// korunur; arşivde olmayan cümlenin yeri belirgin bir sessizlikle işaretlenir.
pub fn layout(rows: &[(i64, f64, Option<f64>, Option<f64>)]) -> Vec<(f64, bool)> {
    let (mut out, mut at) = (Vec::<(f64, bool)>::new(), 0.0);
    let mut previous: Option<(i64, Option<f64>)> = None;
    for (index, length, start, end) in rows {
        let mut gap = previous.is_some_and(|p| *index != p.0 + 1);
        if gap {
            at += MISSING;
        } else if let Some((_, before)) = previous {
            at += if let (Some(s), Some(b)) = (start, before) { (s - b).clamp(0.0, 1.2) } else { 0.25 };
        } else if *index > 0 {
            gap = true; // Kaydın ilk cümlesi eksik.
        }
        let place = (at * RATE).round_ties_even() / RATE;
        out.push((place, gap));
        at = place + length;
        previous = Some((*index, *end));
    }
    out
}

struct Book { id: i64, path: String, name: String, groups: Vec<(usize, usize)>, lines: Vec<(i64, Option<f64>, Option<f64>)>, clips: Vec<(i64, u64, usize)> }

/// WAV içindeki 16 kHz, tek kanal, 16 bit ses verisi.
fn pcm(wav: &[u8]) -> Option<&[u8]> {
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" { return None; }
    let (mut at, mut known) = (12, false);
    loop {
        let size = u32::from_le_bytes(wav.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = &wav[at + 8..(at + 8 + size).min(wav.len())];
        match &wav[at..at + 4] {
            b"fmt " => known = body.get(2..8)? == [1, 0, 0x80, 0x3e, 0, 0] && body.get(14..16)? == [16, 0],
            b"data" => return known.then_some(&body[..body.len() & !1]),
            _ => {}
        }
        at += 8 + size + size % 2;
    }
}

fn book_audio(mut books: Vec<Book>, share: f64, job: &Job) -> Result<()> {
    if books.is_empty() { return Ok(()); }
    let work = tempfile::Builder::new().prefix("kitap-").tempdir_in(&*config::HUB_TEMP)?;
    let folder = work.path();
    let shards = retry(Some(job), || files(&CLIPS, "audio-text"))?;
    let mut needed: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (n, book) in books.iter().enumerate() {
        for group in &book.groups { needed.entry(*group).or_default().push(n); }
    }
    let mut left: Vec<usize> = books.iter().map(|b| b.groups.len()).collect();
    let names: HashMap<String, usize> = books.iter().enumerate().map(|(n, b)| (b.name.clone(), n)).collect();
    let order: Vec<(usize, usize)> = needed.keys().copied().collect();
    let mut open: HashMap<usize, Arc<Remote>> = HashMap::new();
    let total = order.len();
    type Clip = (usize, i64, Vec<u8>);
    for (step, chunk) in order.chunks(3).enumerate() {
        job.update(share * (step * 3) as f64 / total as f64, &format!("Kitap sesi parçası {} / {total}", step * 3 + 1));
        for (shard, _) in chunk {
            if !open.contains_key(shard) {
                let path = &shards.get(*shard).ok_or_else(|| invalid!("Kitap paketi bulunamadı."))?.0;
                open.insert(*shard, Arc::new(retry(Some(job), || Remote::open(&CLIPS, path))?));
            }
        }
        let loaded: Vec<Result<Vec<Clip>>> = std::thread::scope(|s| {
            let parts: Vec<_> = chunk.iter().map(|(shard, group)| {
                let (remote, names) = (open[shard].clone(), &names);
                s.spawn(move || retry(Some(job), || {
                    let mut clips = Vec::new();
                    remote.read(*group, &["audio", "source_audio_id", "record_id"], |row| {
                        let Some(book) = names.get(&text(field(row, "source_audio_id"))) else { return Ok(()) };
                        let record = text(field(row, "record_id"));
                        let index = record.rsplit('/').next().and_then(|n| n.parse().ok()).ok_or_else(|| invalid!("{record}: cümle sırası okunamadı."))?;
                        let Field::Group(audio) = field(row, "audio") else { return Err(invalid!("{record}: ses yok.")) };
                        let Field::Bytes(wav) = field(audio, "bytes") else { return Err(invalid!("{record}: ses yok.")) };
                        let data = pcm(wav.data()).ok_or_else(|| invalid!("{record}: beklenmeyen ses biçimi."))?;
                        clips.push((*book, index, data.to_vec()));
                        Ok(())
                    })?;
                    Ok(clips)
                }))
            }).collect();
            parts.into_iter().map(|p| p.join().unwrap_or_else(|_| Err(Error::Internal("Parça okunamadı.".into())))).collect()
        });
        for (group, clips) in chunk.iter().zip(loaded) {
            for (book, index, data) in clips? {
                let mut out = std::fs::File::options().create(true).append(true).open(folder.join(format!("{book}.pcm")))?;
                let at = out.seek(SeekFrom::End(0))?;
                out.write_all(&data)?;
                books[book].clips.push((index, at, data.len()));
            }
            for &book in &needed[group] {
                left[book] -= 1;
                if left[book] == 0 {
                    job.check()?;
                    assemble(&mut books[book], folder, &folder.join(format!("{book}.pcm")))?;
                }
            }
        }
        open.retain(|shard, _| order.iter().skip((step + 1) * 3).any(|(s, _)| s == shard));
    }
    Ok(())
}

/// Klipleri yerlerine dizip tek FLAC yapar ve ses deposuna koyar.
fn assemble(book: &mut Book, folder: &Path, raw: &Path) -> Result<()> {
    book.clips.sort();
    let same = book.clips.iter().map(|c| c.0).eq(book.lines.iter().map(|l| l.0));
    if !same { return Err(invalid!("{}: kaynaktaki cümleler kayıt listesiyle uyuşmuyor.", book.name)); }
    let rows: Vec<_> = book.clips.iter().zip(&book.lines).map(|(c, l)| (c.0, c.2 as f64 / 2.0 / RATE, l.1, l.2)).collect();
    let (joined, target) = (folder.join("birlesik.pcm"), folder.join("birlesik.flac"));
    {
        let mut source = std::fs::File::open(raw)?;
        let mut out = std::io::BufWriter::new(std::fs::File::create(&joined)?);
        let mut at = 0u64;
        for ((_, offset, size), (start, _)) in book.clips.iter().zip(layout(&rows)) {
            let frame = (start * RATE).round_ties_even() as u64;
            std::io::copy(&mut std::io::repeat(0).take((frame - at) * 2), &mut out)?;
            source.seek(SeekFrom::Start(*offset))?;
            std::io::copy(&mut (&mut source).take(*size as u64), &mut out)?;
            at = frame + *size as u64 / 2;
        }
        out.flush()?;
    }
    ffmpeg::run(args!["-f", "s16le", "-ar", 16000, "-ac", 1, "-i", joined, target], Run::default())?;
    let file = std::fs::File::open(&target)?;
    let size = file.metadata()?.len();
    media::put(&book.path, file, size, "audio/flac")?;
    for path in [raw, &joined, &target] { let _ = std::fs::remove_file(path); }
    mark(book.id)
}

/// Sesi bu bilgisayardan siler. Metin ve projeler kalır, ses yeniden indirilebilir.
pub fn forget(source: Option<&str>, book: Option<&str>, id: Option<i64>) -> Result<Value> {
    let rows = db::conn()?.query("SELECT id,path FROM recordings WHERE ready=1 AND origin IS NOT NULL AND ($1::text IS NULL OR source=$1)
        AND ($2::text IS NULL OR (book_uid=$2 AND source='kitap')) AND ($3::bigint IS NULL OR id=$3)", &[&source, &book, &id])?;
    for row in &rows {
        db::execute("UPDATE recordings SET ready=0 WHERE id=$1", &[&row.get::<_, i64>(0)])?;
        media::delete(row.get(1))?;
    }
    Ok(json!({"removed": rows.len()}))
}

// ---- Seed üretimi için kaynak bilgisi (bir kez, geliştirici çalıştırır) ----

/// Her kitap kaydının hangi paket parçalarında olduğunu ve cümlelerin kaynak zamanlarını toplar.
pub fn book_origins() -> Result<HashMap<String, Origin>> {
    let shards = files(&CLIPS, "audio-text")?;
    let next = AtomicU64::new(0);
    type Found = Mutex<HashMap<String, (HashSet<(usize, usize)>, Vec<i64>)>>;
    let found: Found = Default::default();
    std::thread::scope(|s| -> Result<()> {
        let threads: Vec<_> = (0..8).map(|_| s.spawn(|| -> Result<()> { loop {
            let n = next.fetch_add(1, Ordering::Relaxed) as usize;
            let Some((path, _)) = shards.get(n) else { return Ok(()) };
            let remote = retry(None, || Remote::open(&CLIPS, path))?;
            for group in 0..remote.groups() {
                let rows = retry(None, || {
                    let mut rows = Vec::new();
                    // Aradaki ses sütunu inmesin diye iki sütun ayrı okunur.
                    remote.read(group, &["source_audio_id"], |r| { rows.push((text(field(r, "source_audio_id")), 0)); Ok(()) })?;
                    let mut n = 0;
                    remote.read(group, &["record_id"], |r| {
                        rows[n].1 = text(field(r, "record_id")).rsplit('/').next().and_then(|v| v.parse().ok()).unwrap_or(-1);
                        n += 1;
                        Ok(())
                    })?;
                    Ok(rows)
                })?;
                let mut all = found.lock().unwrap();
                for (id, index) in rows {
                    let entry = all.entry(id).or_default();
                    entry.0.insert((n, group));
                    entry.1.push(index);
                }
            }
        } })).collect();
        for t in threads { t.join().unwrap()?; }
        Ok(())
    })?;
    let mut times: HashMap<(String, i64), (Option<f64>, Option<f64>)> = HashMap::new();
    read_table(&fetch(&CORPUS, "segments/segments.parquet", None, None)?, &["audio_file", "segment_index", "verified_start", "verified_end"], |r| {
        let name = text(field(r, "audio_file")).trim_start_matches("audio/").to_string();
        times.insert((name, float(field(r, "segment_index")).unwrap_or(-1.0) as i64), (float(field(r, "verified_start")), float(field(r, "verified_end"))));
        Ok(())
    })?;
    Ok(found.into_inner().unwrap().into_iter().map(|(id, (groups, mut lines))| {
        lines.sort();
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort();
        let lines = lines.into_iter().map(|n| { let t = times.get(&(id.clone(), n)).copied().unwrap_or_default(); (n, t.0.map(round6), t.1.map(round6)) }).collect();
        (format!("kitap/{}.flac", id.rsplit_once('.').map_or(id.as_str(), |p| p.0)), Origin::Book { id: id.clone(), groups, lines })
    }).collect())
}

fn round6(v: f64) -> f64 { (v * 1e6).round() / 1e6 }

/// Sohbet seslerinin dosya yolu ve özeti.
pub fn talk_origins() -> Result<HashMap<String, Origin>> {
    let mut out = HashMap::new();
    for (path, sha) in files(&TALKS, "data/quality-audio-index")? {
        read_table(&fetch(&TALKS, &path, sha.as_deref(), None)?, &["lesson_id", "quality_audio_sha256", "audio"], |r| {
            let Field::Group(audio) = field(r, "audio") else { return Err(invalid!("Ses yolu yok.")) };
            let file = text(field(audio, "path"));
            let file = format!("data/quality-audio-files/{}", file.split_once("/quality-audio-files/").map_or("", |p| p.1));
            out.insert(format!("sohbet/{}.flac", text(field(r, "lesson_id"))), Origin::Talk { file, sha256: text(field(r, "quality_audio_sha256")) });
            Ok(())
        })?;
    }
    Ok(out)
}

/// Sohbetin hangi kitabı işlediğini ada göre bulur.
pub fn book_of(names: &HashMap<String, String>, work: &str) -> Option<String> { names.get(&fold(work)).cloned() }
pub fn rounded(line: &Line) -> (f64, f64) { (round3(line.start), round3(line.end)) }
