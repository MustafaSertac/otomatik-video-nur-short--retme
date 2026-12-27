//! Depodaki seed verisi: kayıt listesi, kitap sayfaları ve kitap seslerinin cümleleri.
//!
//! Sohbet metni burada bulunmaz; kaynağından iner. Kayıtlar numarayla değil depo yoluyla eşlenir.
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

use flate2::read::GzDecoder;
use flate2::{Compression, GzBuilder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::archive::{self, Recording};
use super::hub::{self, Origin};
use super::transcripts::Line;
use super::{books, jobs};
use crate::error::{Error, Result};
use crate::{cache, config, db, invalid, media};

const FILES: [&str; 3] = ["kayitlar", "sayfalar", "cumleler"];
pub fn folder() -> PathBuf { config::ROOT.join("seed") }
fn file(name: &str) -> PathBuf { folder().join(format!("{name}.jsonl.gz")) }

#[derive(Serialize, Deserialize)]
struct Entry { key: String, title: String, duration: f64, signature: String, source: String, book: Option<String>, speaker: String, credit: String, origin: Origin }
#[derive(Serialize, Deserialize)]
struct Page { book: String, name: String, page: i32, text: String }
/// (başlangıç, bitiş, metin, sayfa, önünde eksik cümle var mı)
#[derive(Serialize, Deserialize)]
struct Told { key: String, lines: Vec<(f64, f64, String, Option<i32>, i32)> }

/// Aynı veri her zaman aynı dosyayı üretir: zaman damgası yazılmaz.
fn write<T: Serialize>(name: &str, rows: &[T]) -> Result<()> {
    std::fs::create_dir_all(folder())?;
    let mut out = GzBuilder::new().mtime(0).write(std::fs::File::create(file(name))?, Compression::best());
    for row in rows {
        serde_json::to_writer(&mut out, row)?;
        out.write_all(b"\n")?;
    }
    out.finish()?;
    Ok(())
}

fn read<T: DeserializeOwned>(name: &str) -> Result<Vec<T>> {
    BufReader::new(GzDecoder::new(std::fs::File::open(file(name))?)).lines().map(|l| Ok(serde_json::from_str(&l?)?)).collect()
}

/// Veritabanındaki dizinden seed dosyalarını üretir.
pub fn export() -> Result<Value> {
    let (books, talks) = (hub::book_origins()?, hub::talk_origins()?);
    let mut conn = db::conn()?;
    let prefix = media::reference("");
    let mut entries = Vec::new();
    for r in conn.query("SELECT path,title,duration,signature,source,book_uid,speaker,credit FROM recordings WHERE source IN ('sohbet','kitap') ORDER BY path COLLATE \"C\"", &[])? {
        let key = r.get::<_, String>(0).trim_start_matches(&prefix).to_string();
        let origin = books.get(&key).or_else(|| talks.get(&key)).cloned().ok_or_else(|| invalid!("{key}: kaynakta bulunamadı."))?;
        entries.push(Entry { key, title: r.get(1), duration: r.get(2), signature: r.get(3), source: r.get(4), book: r.get(5), speaker: r.get(6), credit: r.get(7), origin });
    }
    let mut told: Vec<Told> = Vec::new();
    for r in conn.query("SELECT r.path,s.start,s.\"end\",s.text,s.page,s.gap FROM segments s JOIN recordings r ON r.id=s.recording_id WHERE r.source='kitap' ORDER BY r.path COLLATE \"C\",s.id", &[])? {
        let key = r.get::<_, String>(0).trim_start_matches(&prefix).to_string();
        if told.last().is_none_or(|t| t.key != key) { told.push(Told { key, lines: Vec::new() }); }
        told.last_mut().unwrap().lines.push((r.get(1), r.get(2), r.get(3), r.get(4), r.get(5)));
    }
    let pages: Vec<Page> = conn.query("SELECT p.book_uid,b.name,p.page,p.text FROM pages p JOIN books b ON b.uid=p.book_uid ORDER BY p.book_uid COLLATE \"C\",p.page", &[])?
        .iter().map(|r| Page { book: r.get(0), name: r.get(1), page: r.get(2), text: r.get(3) }).collect();
    write("kayitlar", &entries)?;
    write("cumleler", &told)?;
    write("sayfalar", &pages)?;
    Ok(json!({"recordings": entries.len(), "pages": pages.len(), "sentences": told.iter().map(|t| t.lines.len()).sum::<usize>()}))
}

fn digest() -> Result<Option<String>> {
    let mut sum = Sha256::new();
    for name in FILES {
        match std::fs::read(file(name)) {
            Ok(body) => sum.update(body),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(Some(hex::encode(sum.finalize())))
}

/// Eksik kayıtları ekler; var olan veriyi ezmez. Seed değişmediyse hemen döner.
pub fn load() -> Result<usize> {
    let Some(digest) = digest()? else { return Ok(0) };
    if db::one("SELECT value FROM meta WHERE key='seed'", &[])?.is_some_and(|m| m["value"] == digest) { return Ok(0); }
    let entries: Vec<Entry> = read("kayitlar")?;
    let known: HashSet<String> = db::conn()?.query("SELECT path FROM recordings", &[])?.iter().map(|r| r.get(0)).collect();
    if db::one("SELECT 1 AS n FROM pages LIMIT 1", &[])?.is_none() {
        let pages: Vec<Page> = read("sayfalar")?;
        let mut names: Vec<(String, String)> = pages.iter().map(|p| (p.book.clone(), p.name.clone())).collect();
        names.dedup();
        let pages: Vec<_> = pages.into_iter().map(|p| (p.book, p.page, p.text)).collect();
        db::write(|tx| books::store_pages(tx, &names, &pages))?;
    }
    let fresh = entries.iter().any(|e| e.source == "kitap" && !known.contains(&media::reference(&e.key)));
    let mut told: std::collections::HashMap<String, Vec<Line>> = if fresh {
        read::<Told>("cumleler")?.into_iter().map(|t| (t.key, t.lines.into_iter()
            .map(|(start, end, text, page, gap)| Line { start, end, text, page, gap, words: vec![] }).collect())).collect()
    } else { Default::default() };
    let mut added = 0;
    for chunk in entries.chunks(200) {
        db::write(|tx| {
            for e in chunk {
                let (path, origin) = (media::reference(&e.key), serde_json::to_string(&e.origin)?);
                if !known.contains(&path) {
                    let r = Recording { title: e.title.clone(), path: path.clone(), duration: e.duration, signature: e.signature.clone(), source: e.source.clone(),
                                        book: e.book.clone(), speaker: e.speaker.clone(), credit: e.credit.clone(), ready: 0 };
                    archive::store(tx, &r, &told.remove(&e.key).unwrap_or_default())?;
                    added += 1;
                }
                tx.execute("UPDATE recordings SET origin=$1 WHERE path=$2", &[&origin, &path])?;
            }
            Ok(())
        })?;
    }
    db::execute("INSERT INTO meta VALUES('seed',$1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", &[&digest])?;
    db::conn()?.batch_execute("ANALYZE recordings; ANALYZE segments; ANALYZE pages")?;
    cache::invalidate();
    Ok(added)
}

/// Açılışta çalışır: seed'i yükler, sohbet metni eksikse indirmeyi başlatır.
pub fn prepare() -> Result<()> {
    load()?;
    if db::one("SELECT 1 AS n FROM recordings WHERE source='sohbet' AND segment_count=0 LIMIT 1", &[])?.is_some() {
        jobs::add("sohbet-metni", json!({}), None)?;
    }
    Ok(())
}

/// Seed dosyalarında bulunmaması gereken bir şey var mı? (testler kullanır)
pub fn audit() -> Result<()> {
    for told in read::<Told>("cumleler")? {
        if !told.key.starts_with("kitap/") { return Err(Error::Invalid(format!("{}: sohbet metni seed'de olamaz.", told.key))); }
    }
    for e in read::<Entry>("kayitlar")? {
        if e.key.contains(':') || e.key.contains('\\') { return Err(Error::Invalid(format!("{}: yerel yol seed'de olamaz.", e.key))); }
    }
    Ok(())
}
