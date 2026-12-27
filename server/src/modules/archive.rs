//! Ses arşivi: dökümleri dizine ekler ve arar.
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use postgres::Transaction;
use serde_json::{Value, json};

use super::jobs::Job;
use super::transcripts::{Line, Word, parse};
use crate::error::Result;
use crate::text::{self, Term, round3, tokenize, vector};
use crate::{cache, db, ffmpeg, invalid, missing};

const AUDIO: [&str; 12] = ["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac", "wma", "mp4", "mkv", "webm", "mov"];
const SIDECARS: [&str; 6] = ["json", "jsonl", "srt", "vtt", "csv", "tsv"];
const CANDIDATES: usize = 5000; // Çok sık geçen kelimede yalnız ilk eşleşmeler puanlanır, süre sabit kalır.

#[derive(Debug, Clone, Default)]
pub struct Recording {
    pub title: String,
    pub path: String,
    pub duration: f64,
    pub signature: String,
    pub source: String,
    pub book: Option<String>,
    pub speaker: String,
    pub credit: String,
    pub ready: i32,
}

/// Bir kaydı ve satırlarını yazar. Aynı yol varsa içeriğini yeniler, kimliğini korur.
pub fn store(tx: &mut Transaction, r: &Recording, rows: &[Line]) -> Result<i64> {
    let words = i32::from(rows.iter().all(|l| !l.words.is_empty()));
    let id: i64 = tx.query_one("INSERT INTO recordings(path,title,duration,signature,segment_count,has_words,source,book_uid,speaker,credit,ready)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) ON CONFLICT(path) DO UPDATE SET title=excluded.title, duration=excluded.duration,
        signature=excluded.signature, segment_count=excluded.segment_count, has_words=excluded.has_words, source=excluded.source,
        book_uid=excluded.book_uid, speaker=excluded.speaker, credit=excluded.credit, ready=excluded.ready RETURNING id",
        &[&r.path, &r.title, &r.duration, &r.signature, &(rows.len() as i32), &words, &r.source, &r.book, &r.speaker, &r.credit, &r.ready])?.get(0);
    tx.execute("DELETE FROM segments WHERE recording_id=$1", &[&id])?;
    let first: i64 = tx.query_one("SELECT coalesce(max(id),0)+1 FROM segments", &[])?.get(0);
    let mut tokens: Vec<Vec<String>> = rows.iter().map(|l| tokenize(&l.text)).collect();
    tokens.push(Vec::new());
    let tags: Vec<String> = std::iter::once(format!("k{}", r.source)).chain(r.book.iter().map(|b| format!("b{b}"))).collect();
    let mut out = tx.copy_in("COPY segments(id,recording_id,start,\"end\",text,words,page,gap,tsv) FROM STDIN")?;
    let mut line = String::new();
    for (i, l) in rows.iter().enumerate() {
        line.clear();
        line.push_str(&format!("{}\t{id}\t{}\t{}\t", first + i as i64, l.start, l.end));
        db::field(&mut line, Some(&l.text));
        line.push('\t');
        let words = (!l.words.is_empty()).then(|| serde_json::to_string(&l.words)).transpose()?;
        db::field(&mut line, words.as_deref());
        line.push_str(&format!("\t{}\t{}\t", l.page.map_or("\\N".into(), |p| p.to_string()), l.gap));
        db::field(&mut line, Some(&vector(&tokens[i], &tokens[i + 1], &tags)));
        line.push('\n');
        out.write_all(line.as_bytes())?;
    }
    out.finish()?;
    Ok(id)
}

type Pair = (PathBuf, PathBuf);

/// Klasördeki ses dosyalarını dökümleriyle eşleştirir.
fn scan(folder: &Path, pairs: &mut Vec<Pair>, missing: &mut Vec<PathBuf>) -> Result<()> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?.flatten().map(|e| e.path()).collect();
    files.sort();
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let names: HashMap<String, PathBuf> = files.iter().filter(|p| p.is_file()).map(|p| (name(p), p.clone())).collect();
    for path in &files {
        if path.is_dir() {
            if !name(path).starts_with('.') { scan(path, pairs, missing)?; }
        } else if AUDIO.contains(&path.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str()) {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
            match SIDECARS.iter().find_map(|ext| names.get(&format!("{stem}.{ext}")).or_else(|| names.get(&format!("{}.{ext}", name(path))))) {
                Some(side) => pairs.push((path.clone(), side.clone())),
                None => missing.push(path.clone()),
            }
        }
    }
    Ok(())
}

fn signature((audio, side): &Pair) -> Result<String> {
    let stamp = |p: &Path| -> Result<(u64, u128)> {
        let meta = p.metadata()?;
        Ok((meta.len(), meta.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())))
    };
    let (a, s) = (stamp(audio)?, stamp(side)?);
    Ok(format!("{}:{}:{}:{}:{}", a.0, a.1, side.file_name().unwrap_or_default().to_string_lossy(), s.0, s.1))
}

fn read(pair: &Pair) -> Result<(Recording, Vec<Line>)> {
    let info = ffmpeg::probe(&pair.0)?;
    let duration = info.duration.filter(|d| info.audio && *d > 0.0).ok_or_else(|| invalid!("Ses akışı okunamadı."))?;
    let rows = parse(&pair.1)?;
    if rows.last().unwrap().start >= duration + 1.0 { return Err(invalid!("Döküm zamanları ses süresini aşıyor.")); }
    Ok((Recording { title: pair.0.file_stem().unwrap_or_default().to_string_lossy().into(), path: plain(&pair.0), duration,
                    signature: signature(pair)?, source: "dosya".into(), ready: 1, ..Default::default() }, rows))
}

/// Mutlak yol; Windows'un \\?\ öneki yazılmaz.
fn plain(path: &Path) -> String {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned();
    match full.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => full.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(full),
    }
}

pub fn import_folder(folder: &str, job: &Job) -> Result<Value> {
    let folder = Path::new(folder);
    if !folder.is_dir() { return Err(invalid!("Klasör bulunamadı.")); }
    job.update(0.0, "Klasör taranıyor");
    let (mut pairs, mut missing) = (Vec::new(), Vec::new());
    scan(folder, &mut pairs, &mut missing)?;
    let known: HashMap<String, String> = db::conn()?.query("SELECT path,signature FROM recordings", &[])?.iter().map(|r| (r.get(0), r.get(1))).collect();
    let todo: Vec<&Pair> = pairs.iter().filter(|p| known.get(&plain(&p.0)) != signature(p).ok().as_ref()).collect();
    let (mut errors, mut added, mut done) = (Vec::new(), 0, 0);
    for group in todo.chunks(32) {
        job.check()?;
        let ready: Vec<_> = std::thread::scope(|s| {
            let size = group.len().div_ceil(8);
            let parts: Vec<_> = group.chunks(size).map(|part| s.spawn(move || part.iter().map(|p| (*p, read(p))).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        db::write(|tx| {
            for (pair, outcome) in &ready {
                match outcome {
                    Ok((recording, rows)) => { store(tx, recording, rows)?; added += 1; }
                    // Tek bozuk dosya bütün aktarımı durdurmaz.
                    Err(e) => errors.push(format!("{}: {e}", pair.1.file_name().unwrap_or_default().to_string_lossy())),
                }
            }
            Ok(())
        })?;
        cache::invalidate();
        done += group.len();
        job.update(done as f64 / todo.len() as f64, &format!("{done} / {} kayıt", todo.len()));
    }
    if added > 0 { db::execute("ANALYZE recordings, segments", &[])?; }
    let names: Vec<_> = missing.iter().take(50).map(|p| p.file_name().unwrap_or_default().to_string_lossy()).collect();
    Ok(json!({"added": added, "unchanged": pairs.len() - todo.len(), "errors": errors[..errors.len().min(50)], "error_count": errors.len(),
              "missing": names, "missing_count": missing.len()}))
}

/// Metindeki konumun ses zamanını verir. Kelime zamanı yoksa harf oranıyla tahmin eder.
fn word_time(start: f64, end: f64, text: &str, words: &[Word], position: usize) -> (f64, bool) {
    let index = text::head(text, position).split_whitespace().count();
    if index < words.len() && words.len() == text.split_whitespace().count() { return (words[index].0, false); }
    (round3(start + (end - start) * position as f64 / text.chars().count().max(1) as f64), true)
}

/// Sesin inip inmediği sık değişir, bu yüzden önbellekten değil veritabanından okunur.
pub fn with_ready(rows: &Value) -> Result<Value> {
    let rows = rows.as_array().map(Vec::as_slice).unwrap_or_default();
    let ids: Vec<i64> = rows.iter().filter_map(|r| r["recording_id"].as_i64()).collect();
    if ids.is_empty() { return Ok(json!([])); }
    let ready: HashMap<i64, i32> = db::conn()?.query("SELECT id,ready FROM recordings WHERE id=ANY($1)", &[&ids])?.iter().map(|r| (r.get(0), r.get(1))).collect();
    Ok(rows.iter().filter_map(|r| {
        let mut row = r.clone();
        row["ready"] = json!(ready.get(&r["recording_id"].as_i64()?)?);
        Some(row)
    }).collect())
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Scope {
    pub recording_id: Option<i64>,
    pub source: Option<String>,
    pub book: Option<String>,
}

pub fn search(query: &str, limit: i64, offset: i64, scope: &Scope) -> Result<Value> {
    let wanted = text::terms(query);
    if wanted.is_empty() { return Ok(json!([])); }
    let key = ("ses", &wanted, limit, offset, scope);
    with_ready(&*cache::get(key, || find(&wanted, limit, offset, scope))?)
}

fn find(wanted: &[Term], limit: i64, offset: i64, scope: &Scope) -> Result<Value> {
    let tag = scope.book.as_ref().map(|b| format!("b{b}")).or_else(|| scope.source.as_ref().map(|s| format!("k{s}")));
    let sql = format!("WITH query AS (SELECT $1::text::tsquery AS q),
        candidates AS MATERIALIZED (
          SELECT id, tsv FROM segments, query WHERE tsv @@ q AND ($2::bigint IS NULL OR recording_id=$2) LIMIT {CANDIDATES}),
        hits AS (
          SELECT id, ts_rank('{{0,0,0.1,1}}', tsv, q, 1) AS score FROM candidates, query ORDER BY score DESC, id LIMIT $3 OFFSET $4)
        SELECT s.id, s.recording_id, r.title, r.source, r.speaker, r.ready, r.book_uid, s.page, s.start, s.\"end\", s.text, s.words,
               (SELECT n.text FROM segments n WHERE n.id=s.id+1 AND n.recording_id=s.recording_id) AS next
        FROM hits h JOIN segments s ON s.id=h.id JOIN recordings r ON r.id=s.recording_id ORDER BY h.score DESC, h.id");
    let mut found = db::list(&sql, &[&text::tsquery(wanted, tag.as_deref(), true), &scope.recording_id, &limit, &offset])?;
    for row in &mut found {
        let words: Vec<Word> = row["words"].as_str().map(serde_json::from_str).transpose()?.unwrap_or_default();
        let (start, end, body) = (row["start"].as_f64().unwrap_or(0.0), row["end"].as_f64().unwrap_or(0.0), row["text"].as_str().unwrap_or("").to_string());
        let marks = text::highlight(&body, wanted);
        let (at, estimated) = marks.first().map_or((start, false), |m| word_time(start, end, &body, &words, m[0]));
        let row = row.as_object_mut().unwrap();
        row.shift_remove("words");
        row.insert("marks".into(), json!(marks));
        row.insert("at".into(), json!(at));
        row.insert("at_estimated".into(), json!(estimated));
    }
    Ok(Value::Array(found))
}

fn closed(text: &str) -> bool {
    text.trim_end_matches(['"', '”', '’', '»', ')']).ends_with(['.', '!', '?', '…'])
}

/// Bulunan satırın çevresinden cümle sınırına uyan bir kesit önerir.
pub fn suggest(segment_id: i64, target: f64) -> Result<Value> {
    let mut conn = db::conn()?;
    let hit = conn.query_opt("SELECT recording_id,start,\"end\" FROM segments WHERE id=$1", &[&segment_id])?.ok_or_else(|| missing!("Satır bulunamadı."))?;
    let (recording, start, end): (i64, f64, f64) = (hit.get(0), hit.get(1), hit.get(2));
    let rows: Vec<(i64, f64, f64, String, i32)> = conn.query("SELECT id,start,\"end\",text,gap FROM segments WHERE recording_id=$1 AND start BETWEEN $2 AND $3 ORDER BY start,id",
        &[&recording, &(start - 45.0), &(start + target + 45.0)])?.iter().map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4))).collect();
    let at = rows.iter().position(|r| r.0 == segment_id).unwrap_or(0);
    let mut first = at;
    // Cümlenin başına dön. Önünde eksik bölüm olan satır, kesitin içinde kalmamalı.
    while first > 0 && rows[first].4 == 0 && !closed(&rows[first - 1].3) && end - rows[first - 1].1 <= target + 4.0 { first -= 1; }
    let (mut last, mut fallback) = (at, at);
    let mut best = closed(&rows[at].3).then_some(at);
    while last + 1 < rows.len() && rows[last + 1].4 == 0 && best.is_none_or(|b| rows[b].2 - rows[first].1 < target * 0.75) {
        let length = rows[last + 1].2 - rows[first].1;
        if length > target + if best.is_some() { 4.0 } else { 24.0 } { break; } // Cümle bitmediyse biraz daha uzayabilir.
        last += 1;
        if length <= target + 4.0 { fallback = last; }
        if closed(&rows[last].3) { best = Some(last); }
    }
    Ok(json!({"recording_id": recording, "start": rows[first].1, "end": rows[best.unwrap_or(fallback)].2}))
}
