//! Türkçe ve Arapça metin işlemleri: sadeleştirme, kelimelere ayırma, vurgulama.
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// Harf veya rakam mı? Arapça harekeler gibi birleşen işaretler sayılmaz.
fn classify(ch: char) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}]$").unwrap());
    WORD.is_match(ch.encode_utf8(&mut [0; 4]))
}

fn simplify(ch: char) -> char {
    if matches!(ch, 'İ' | 'I' | 'ı') { return 'i'; }
    let base = ch.to_lowercase().collect::<String>().nfkd().next();
    match base {
        Some(b) if classify(b) => b,
        _ if !classify(ch) => ch,
        _ => ch.to_lowercase().next().unwrap_or(ch),
    }
}

/// Sık kullanılan karakterler için hazır tablo: (sadeleşmiş harf, harf veya rakam mı).
static TABLE: LazyLock<Vec<(char, bool)>> = LazyLock::new(|| (0..0x3000u32).map(|n| {
    let ch = char::from_u32(n).unwrap();
    (simplify(ch), classify(ch))
}).collect());

pub fn fold_char(ch: char) -> char { TABLE.get(ch as usize).map_or_else(|| simplify(ch), |t| t.0) }
pub fn is_word(ch: char) -> bool { TABLE.get(ch as usize).map_or_else(|| classify(ch), |t| t.1) }

/// Türkçe harfleri sadeleştirir. Harf sayısı korunur, böylece vurgu konumları kaymaz.
pub fn fold(text: &str) -> String { text.chars().map(fold_char).collect() }

fn is_mark(ch: char) -> bool {
    matches!(ch, '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6ed}')
}

/// Metni aranan kelimelere ayırır. Harekeler yok sayılır.
pub fn tokenize(text: &str) -> Vec<String> {
    let (mut out, mut word) = (Vec::new(), String::new());
    for ch in text.chars().map(fold_char).filter(|c| !is_mark(*c)) {
        if is_word(ch) { word.push(ch); } else if !word.is_empty() { out.push(std::mem::take(&mut word)); }
    }
    if !word.is_empty() { out.push(word); }
    out
}

pub fn collapse(text: &str) -> String { text.split_whitespace().collect::<Vec<_>>().join(" ") }
pub fn head(text: &str, count: usize) -> String { text.chars().take(count).collect() }

/// Saniyeyi milisaniyeye yuvarlar.
pub fn round3(value: f64) -> f64 { format!("{value:.3}").parse().unwrap_or(value) }

/// Aranan ifade: kelimeler ve ek alabilir mi (kelime başı araması).
pub type Term = (Vec<String>, bool);

/// Tırnak içi ifadeler aynen, diğer kelimeler ek alabilecek biçimde aranır.
pub fn terms(query: &str) -> Vec<Term> {
    static PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]+)"|(\S+)"#).unwrap());
    let mut found = Vec::new();
    for part in PART.captures_iter(query) {
        let tokens: Vec<String> = tokenize(part.get(1).or(part.get(2)).unwrap().as_str()).iter().map(|t| head(t, 200)).collect();
        if part.get(1).is_some() && !tokens.is_empty() {
            found.push((tokens, false));
        } else {
            found.extend(tokens.into_iter().map(|t| { let long = t.chars().count() >= 3; (vec![t], long) }));
        }
    }
    found.truncate(12);
    found
}

/// PostgreSQL tsvector değeri: satır A, sonraki satır B ağırlıklı; etiketler # ile başlar.
pub fn vector(body: &[String], following: &[String], tags: &[String]) -> String {
    let mut order: Vec<(String, Vec<String>)> = Vec::new();
    let mut places = std::collections::HashMap::new();
    for (i, token) in body.iter().chain(following).take(16000).enumerate() {
        let token = head(token, 200);
        let at = *places.entry(token.clone()).or_insert_with(|| { order.push((token, Vec::new())); order.len() - 1 });
        if order[at].1.len() < 200 {
            order[at].1.push(format!("{}{}", i + 1, if i < body.len() { 'A' } else { 'B' }));
        }
    }
    order.iter().map(|(t, p)| format!("'{t}':{}", p.join(","))).chain(tags.iter().map(|t| format!("'#{t}'"))).collect::<Vec<_>>().join(" ")
}

/// Kelimelerin hepsini ister. Cümle iki satıra bölünmüş olabilir: en az biri bu satırda olmalıdır.
pub fn tsquery(wanted: &[Term], tag: Option<&str>, spill: bool) -> String {
    let one = |(tokens, prefix): &Term, body: bool| {
        let flags = format!("{}{}", if *prefix { "*" } else { "" }, if body { "A" } else { "" });
        let first = format!("'{}'{}", tokens[0], if flags.is_empty() { String::new() } else { format!(":{flags}") });
        let parts: Vec<String> = std::iter::once(first).chain(tokens[1..].iter().map(|t| format!("'{t}'"))).collect();
        format!("({})", parts.join(" <-> "))
    };
    let mut parts: Vec<String> = Vec::new();
    if !(spill && wanted.len() == 1) {
        parts.extend(wanted.iter().map(|t| one(t, !spill)));
    }
    if spill {
        parts.push(format!("({})", wanted.iter().map(|t| one(t, true)).collect::<Vec<_>>().join(" | ")));
    }
    if let Some(tag) = tag {
        parts.push(format!("'#{}'", tag.chars().filter(|c| c.is_ascii_digit() || c.is_ascii_lowercase()).collect::<String>()));
    }
    parts.join(" & ")
}

fn match_at(text: &[char], mut at: usize, (tokens, prefix): &Term) -> Option<usize> {
    for (n, token) in tokens.iter().enumerate() {
        if n > 0 {
            let from = at;
            while at < text.len() && !is_word(text[at]) { at += 1; }
            if at == from { return None; }
        }
        for (k, want) in token.chars().enumerate() {
            while k > 0 && at < text.len() && is_mark(text[at]) { at += 1; }
            if text.get(at) != Some(&want) { return None; }
            at += 1;
        }
    }
    (*prefix || text.get(at).is_none_or(|c| !is_word(*c))).then_some(at)
}

/// Aranan kelimelerin metindeki yerleri (harf konumu, bitiş hariç).
pub fn highlight(text: &str, wanted: &[Term]) -> Vec<[usize; 2]> {
    let folded: Vec<char> = text.chars().map(fold_char).collect();
    let mut marks = Vec::new();
    for term in wanted {
        let mut at = 0;
        while at < folded.len() {
            match (at == 0 || !is_word(folded[at - 1])).then(|| match_at(&folded, at, term)).flatten() {
                Some(end) => { marks.push([at, end]); at = end.max(at + 1); }
                None => at += 1,
            }
        }
    }
    marks.sort();
    let mut merged: Vec<[usize; 2]> = Vec::new();
    for mark in marks {
        match merged.last_mut() {
            Some(last) if mark[0] <= last[1] => last[1] = last[1].max(mark[1]),
            _ => merged.push(mark),
        }
    }
    merged
}

pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in fold(text).chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() { out.push(ch); } else if !out.ends_with('-') { out.push('-'); }
    }
    let short = head(out.trim_matches('-'), 50);
    if short.is_empty() { "video".into() } else { short }
}
