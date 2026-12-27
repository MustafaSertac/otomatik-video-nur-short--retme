//! Altyazı bölme yerlerini sesteki duraklamalara oturtur.
use std::sync::LazyLock;

use regex::Regex;

use crate::error::Result;
use crate::{args, ffmpeg, text::round3};

/// Kesitteki sessizlikler (başlangıç, bitiş), kesitin başına göre saniye.
pub fn silences(source: &str, start: f64, length: f64) -> Result<Vec<(f64, f64)>> {
    static EDGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"silence_(start|end): (-?[\d.]+)").unwrap());
    // Ses düzeyi kayıttan kayda değişir: önce eşitle, sonra sessizliği ara.
    let log = ffmpeg::log(args!["-ss", start, "-t", length, "-i", source, "-af", "highpass=f=120,dynaudnorm=f=300:g=15,silencedetect=n=-27dB:d=0.16", "-f", "null", "-"])?;
    let (mut out, mut open) = (Vec::new(), None);
    for m in EDGE.captures_iter(&log) {
        let at: f64 = m[2].parse().unwrap_or(0.0);
        if &m[1] == "start" { open = Some(at.max(0.0)); } else if let Some(from) = open.take() { out.push((from, at.min(length))); }
    }
    if let Some(from) = open { out.push((from, length)); }
    Ok(out)
}

/// Harf oranını konuşma süresine çevirir: sessizlikler konuşmaya sayılmaz.
pub fn spoken(part: f64, from: f64, to: f64, quiet: &[(f64, f64)]) -> f64 {
    let inside: Vec<(f64, f64)> = quiet.iter().map(|q| (q.0.max(from), q.1.min(to))).filter(|q| q.1 > q.0).collect();
    let mut left = part * (to - from - inside.iter().map(|q| q.1 - q.0).sum::<f64>());
    let mut at = from;
    for (a, b) in inside {
        if left <= a - at { return at + left; }
        left -= a - at;
        at = b;
    }
    (at + left).min(to)
}

/// Tahmini sınırları sıra bozulmadan duraklamalara eşler. (zaman, güvenilir mi) döndürür.
///
/// `reach`: tahminin en çok ne kadar kayabileceği (sn).
pub fn snap(wanted: &[f64], quiet: &[(f64, f64)], reach: f64) -> Vec<(f64, bool)> {
    let (n, m) = (wanted.len(), quiet.len());
    const ALONE: f64 = 1.0;
    let price = |i: usize, j: usize| {
        let (a, b) = quiet[j];
        let far = if wanted[i] < a { a - wanted[i] } else { (wanted[i] - b).max(0.0) };
        if far > reach { f64::INFINITY } else { far / reach - (b - a).min(0.8) * 0.9 }
    };
    // best[i][j]: ilk i sınır, ilk j duraklama
    let mut best = vec![vec![0.0f64; m + 1]; n + 1];
    for i in 1..=n {
        best[i][0] = best[i - 1][0] + ALONE;
        for j in 1..=m { best[i][j] = best[i][j - 1].min(best[i - 1][j] + ALONE).min(best[i - 1][j - 1] + price(i - 1, j - 1)); }
    }
    let (mut i, mut j, mut out) = (n, m, vec![(0.0, false); n]);
    while i > 0 {
        if j > 0 && best[i][j] == best[i][j - 1] { j -= 1; }
        else if j > 0 && best[i][j] == best[i - 1][j - 1] + price(i - 1, j - 1) {
            let (a, b) = quiet[j - 1];
            out[i - 1] = (round3((b - 0.12).max((a + b) / 2.0)), true); // Yazı sözden bir an önce görünür.
            i -= 1;
            j -= 1;
        } else { out[i - 1] = (round3(wanted[i - 1]), false); i -= 1; }
    }
    // Duraklamaya oturmayan sınır komşusunu geçmesin.
    for k in 1..n { if out[k].0 < out[k - 1].0 + 0.3 { out[k] = (round3(out[k - 1].0 + 0.3), false); } }
    out
}
