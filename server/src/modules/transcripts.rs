//! Zamanlı döküm dosyalarını okur: SRT, VTT, JSON, JSONL, CSV, TSV.
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use crate::error::Result;
use crate::invalid;
use crate::text::{collapse, round3};

const START: [&str; 7] = ["start", "start_sec", "begin", "from", "start_time", "baslangic", "başlangıç"];
const END: [&str; 7] = ["end", "end_sec", "stop", "to", "end_time", "bitis", "bitiş"];
const TEXT: [&str; 7] = ["text", "metin", "heard", "content", "word", "soz", "söz"];
const LISTS: [&str; 7] = ["segments", "cues", "items", "lines", "results", "transcript", "satirlar"];

/// Kelime: (başlangıç, bitiş, metin)
pub type Word = (f64, f64, String);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
    pub page: Option<i32>,
    pub gap: i32,
}

/// Saniye, '00:01:02,500' veya '1:02.5' biçimini saniyeye çevirir.
pub fn clock(value: &Value) -> Result<f64> {
    let number = match value {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => {
            let text = text.trim().replace(',', ".");
            let parts: Vec<&str> = text.split(':').collect();
            if parts.len() > 3 { return Err(invalid!("Zaman okunamadı: {text}")); }
            let mut total = 0.0;
            for part in parts {
                total = total * 60.0 + part.trim().parse::<f64>().map_err(|_| invalid!("Zaman okunamadı: {text}"))?;
            }
            total
        }
        _ => return Err(invalid!("Zaman değeri eksik.")),
    };
    if !number.is_finite() || number < 0.0 { return Err(invalid!("Geçersiz zaman: {value}")); }
    Ok(number)
}

fn filled<'a>(row: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    row.get(name).filter(|v| !v.is_null() && v.as_str() != Some(""))
}

fn pick(row: &Map<String, Value>, names: &[&str]) -> Result<f64> {
    for name in names {
        if let Some(v) = filled(row, name) { return clock(v); }
        if let Some(v) = filled(row, &format!("{name}_ms")) { return Ok(clock(v)? / 1000.0); }
    }
    Err(invalid!("Zaman alanı bulunamadı. Beklenen adlar: {}", names[..4].join(", ")))
}

fn text_of(row: &Map<String, Value>, names: &[&str]) -> Option<String> {
    names.iter().find_map(|n| filled(row, n)).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
}

fn line(row: &Value) -> Result<Line> {
    let row = row.as_object().ok_or_else(|| invalid!("Her satır alan adları olan bir kayıt olmalı."))?;
    let word = |w: &Value| -> Option<Word> {
        let w = w.as_object()?;
        Some((round3(pick(w, &START).ok()?), round3(pick(w, &END).ok()?), text_of(w, &["word", "text", "metin"])?.trim().to_string()))
    };
    // Eksik kelime zamanı varsa hiçbirine güvenilmez.
    let words = row.get("words").and_then(Value::as_array).and_then(|list| list.iter().map(word).collect()).unwrap_or_default();
    Ok(Line { start: pick(row, &START)?, end: pick(row, &END)?, text: text_of(row, &TEXT).unwrap_or_default(), words, ..Default::default() })
}

fn cues(text: &str) -> Result<Vec<Line>> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
    static BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
    let text = text.replace('\r', "");
    let mut out = Vec::new();
    for block in BLANK.split(&text) {
        let lines: Vec<&str> = block.trim().split('\n').collect();
        let Some(at) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let (left, right) = lines[at].split_once("-->").unwrap();
        let time = |t: &str| clock(&Value::String(t.to_string()));
        out.push(Line { start: time(left)?, end: time(right.split_whitespace().next().unwrap_or(""))?,
                        text: TAG.replace_all(&lines[at + 1..].join(" "), "").into_owned(), ..Default::default() });
    }
    Ok(out)
}

pub fn parse(path: &Path) -> Result<Vec<Line>> {
    let text = std::fs::read_to_string(path)?;
    let text = text.trim_start_matches('\u{feff}');
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let rows = match kind.as_str() {
        "srt" | "vtt" => cues(text)?,
        "csv" | "tsv" => {
            let delimiter = if kind == "tsv" { b'\t' } else if text.lines().next().unwrap_or("").contains(';') { b';' } else { b',' };
            let mut reader = csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).from_reader(text.as_bytes());
            let bad = |e: csv::Error| invalid!("Tablo okunamadı: {e}");
            let names: Vec<String> = reader.headers().map_err(bad)?.iter().map(|n| n.trim().to_lowercase()).collect();
            reader.records().map(|r| {
                let r = r.map_err(bad)?;
                line(&Value::Object(names.iter().cloned().zip(r.iter().map(|v| Value::String(v.into()))).collect()))
            }).collect::<Result<_>>()?
        }
        _ => {
            let bad = |e: serde_json::Error| invalid!("JSON okunamadı: {e}");
            let data: Value = if kind == "jsonl" {
                Value::Array(text.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).map_err(bad)).collect::<Result<_>>()?)
            } else {
                serde_json::from_str(text).map_err(bad)?
            };
            let list = data.as_array().or_else(|| LISTS.iter().find_map(|k| data.get(k)?.as_array()));
            list.ok_or_else(|| invalid!("JSON içinde segments listesi bulunamadı."))?.iter().map(line).collect::<Result<_>>()?
        }
    };
    let mut clean: Vec<Line> = rows.into_iter().filter_map(|l| {
        let text = collapse(&l.text);
        (!text.is_empty() && l.end > l.start).then(|| Line { start: round3(l.start), end: round3(l.end), text, ..l })
    }).collect();
    if clean.is_empty() { return Err(invalid!("Zamanlı satır bulunamadı.")); }
    clean.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(clean)
}
