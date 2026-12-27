//! Sahne zamanlarını denetler ve her sahne için bir SRT kaydı üretir.
use serde_json::Value;

use crate::Result;

fn millis(value: &Value) -> Result<u64> {
    match value.as_f64() {
        Some(n) if (0.0..360_000.0).contains(&n) => Ok((n * 1000.0).round_ties_even() as u64),
        _ => Err("Süre saniye olarak 0 ile 360000 arasında olmalı.".into()),
    }
}

fn stamp(ms: u64) -> String { format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000) }

pub fn render(plan: &Value) -> Result<String> {
    let scenes = plan["scenes"].as_array().filter(|s| !s.is_empty()).ok_or("scenes boş olmayan bir liste olmalı.")?;
    let (mut last, mut blocks) = (0, Vec::new());
    for (i, row) in scenes.iter().enumerate().map(|(i, r)| (i + 1, r)) {
        if row["id"].as_f64() != Some(i as f64) { return Err(format!("Sahne numarası {i} olmalı.").into()); }
        let (start, end) = (millis(&row["start_sec"])?, millis(&row["end_sec"])?);
        if start != last || end <= start { return Err(format!("Sahne {i} için boşluk, çakışma veya geçersiz süre var.").into()); }
        let line = row["text"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() || line.contains("-->") { return Err(format!("Sahne {i} için altyazı metnini kontrol edin.").into()); }
        blocks.push(format!("{i}\n{} --> {}\n{line}\n", stamp(start), stamp(end)));
        last = end;
    }
    if last != millis(&plan["duration_sec"])? { return Err("Son sahne hedef sürede bitmiyor.".into()); }
    Ok(blocks.join("\n"))
}
