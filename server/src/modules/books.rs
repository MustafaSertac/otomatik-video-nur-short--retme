//! Kitapların basılı sayfa metni ve sayfayı okuyan ses kayıtları.
use std::io::Write;

use postgres::Transaction;
use serde_json::{Value, json};

use super::archive::with_ready;
use crate::error::Result;
use crate::text::{self, Term, tokenize, vector};
use crate::{cache, db, missing};

/// Sayfa indeksini baştan yazar. pages: (kitap, sayfa, metin)
pub fn store_pages(tx: &mut Transaction, names: &[(String, String)], pages: &[(String, i32, String)]) -> Result<()> {
    tx.execute("DELETE FROM pages", &[])?;
    for (uid, name) in names {
        tx.execute("INSERT INTO books(uid,name) VALUES($1,$2) ON CONFLICT(uid) DO UPDATE SET name=excluded.name", &[uid, name])?;
    }
    let mut out = tx.copy_in("COPY pages(book_uid,page,text,tsv) FROM STDIN")?;
    for (book, page, body) in pages {
        let mut line = format!("{book}\t{page}\t");
        db::field(&mut line, Some(body));
        line.push('\t');
        db::field(&mut line, Some(&vector(&tokenize(body), &[], &[format!("b{book}")])));
        line.push('\n');
        out.write_all(line.as_bytes())?;
    }
    out.finish()?;
    Ok(())
}

pub fn listing() -> Result<Vec<Value>> {
    db::list("SELECT b.uid, b.name, p.pages, p.first_page, coalesce(r.recordings,0) recordings, coalesce(r.seconds,0) seconds, coalesce(r.ready,0) ready
        FROM books b JOIN (SELECT book_uid, count(*) pages, min(page) first_page FROM pages GROUP BY book_uid) p ON p.book_uid=b.uid
        LEFT JOIN (SELECT book_uid, count(*) recordings, sum(duration) seconds, sum(ready) ready FROM recordings WHERE source='kitap' GROUP BY book_uid) r
          ON r.book_uid=b.uid ORDER BY b.name COLLATE \"tr-x-icu\"", &[])
}

pub fn page(uid: &str, number: i32) -> Result<Value> {
    let mut data = (*cache::get(("sayfa", uid, number), || read_page(uid, number))?).clone();
    data["sentences"] = with_ready(&data["sentences"])?;
    Ok(data)
}

fn read_page(uid: &str, number: i32) -> Result<Value> {
    let mut row = db::one("SELECT p.page, p.text, b.uid, b.name,
        (SELECT max(page) FROM pages WHERE book_uid=p.book_uid AND page<p.page) previous,
        (SELECT min(page) FROM pages WHERE book_uid=p.book_uid AND page>p.page) following
        FROM pages p JOIN books b ON b.uid=p.book_uid WHERE p.book_uid=$1 AND p.page=$2", &[&uid, &number])?.ok_or_else(|| missing!("Sayfa bulunamadı."))?;
    row["sentences"] = json!(db::list("SELECT s.id, s.recording_id, r.title, r.speaker, r.ready, s.start, s.\"end\", s.text, s.gap
        FROM recordings r JOIN segments s ON s.recording_id=r.id
        WHERE r.book_uid=$1 AND r.source='kitap' AND s.page=$2 ORDER BY r.path, s.start", &[&uid, &number])?);
    Ok(row)
}

/// Sesi olsun olmasın bütün basılı sayfalarda arar. Kelimelerin hepsi aynı sayfada geçmelidir.
pub fn search(query: &str, limit: i64, offset: i64, book: Option<&str>) -> Result<Value> {
    let wanted = text::terms(query);
    if wanted.is_empty() { return Ok(json!([])); }
    Ok((*cache::get(("sayfalar", &wanted, limit, offset, book), || find(&wanted, limit, offset, book))?).clone())
}

fn find(wanted: &[Term], limit: i64, offset: i64, book: Option<&str>) -> Result<Value> {
    let tag = book.map(|b| format!("b{b}"));
    let rows = db::list("WITH query AS (SELECT $1::text::tsquery AS q)
        SELECT p.book_uid, b.name, p.page, p.text FROM query, pages p JOIN books b ON b.uid=p.book_uid WHERE p.tsv @@ q
        ORDER BY ts_rank(p.tsv, q, 1) DESC, p.book_uid, p.page LIMIT $2 OFFSET $3", &[&text::tsquery(wanted, tag.as_deref(), false), &limit, &offset])?;
    Ok(rows.into_iter().map(|mut row| {
        let body: Vec<char> = row["text"].as_str().unwrap_or("").chars().collect();
        let marks = text::highlight(row["text"].as_str().unwrap_or(""), wanted);
        let near = marks.first().map_or(0, |m| m[0]).saturating_sub(90);
        let left = body[..near].iter().rposition(|c| *c == ' ').map_or(0, |i| i + 1);
        let part = &body[left..body.len().min(left + 260)];
        row["marks"] = marks.iter().filter(|m| m[1] <= left + part.len()).map(|m| json!([m[0] - left, m[1] - left])).collect();
        row["text"] = json!(part.iter().collect::<String>());
        row
    }).collect())
}
