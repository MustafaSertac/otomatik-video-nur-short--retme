//! Anahtarlar yalnız .env dosyasında durur; hiçbir yanıtta, günlükte veya veritabanında yer almaz.
use std::io::Write;
use std::sync::Mutex;

use crate::error::Result;
use crate::{config, invalid};

static LOCK: Mutex<()> = Mutex::new(());

/// Panelden yalnız bu anahtarlar değiştirilebilir.
fn allowed(name: &str) -> bool {
    matches!(name, "PEXELS_API_KEY" | "PIXABAY_API_KEY" | "WIKIMEDIA_CONTACT") || super::tools::TOOLS.iter().any(|t| t.env == name) || name.strip_prefix("AI_KEY_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Bir satırı değiştirir, diğerlerini olduğu gibi bırakır. Boş değer anahtarı siler.
pub fn replace(text: &str, name: &str, value: &str) -> String {
    let start = format!("{name}=");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match lines.iter().position(|l| l.trim_start().starts_with(&start)) {
        Some(at) if value.is_empty() && name.starts_with("AI_KEY_") => { lines.remove(at); }
        Some(at) => lines[at] = start + value,
        None if !value.is_empty() => lines.push(start + value),
        None => {}
    }
    lines.join("\n") + "\n"
}

pub fn set_key(name: &str, value: &str) -> Result<()> {
    let value = value.trim();
    if !allowed(name) { return Err(invalid!("Bu ayar panelden değiştirilemez.")); }
    if value.len() > 400 || !value.bytes().all(|b| b.is_ascii_graphic() && !b"\"'#\\".contains(&b)) { return Err(invalid!("Anahtar boşluk veya özel karakter içeremez.")); }
    let mail = value.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'));
    if name == "WIKIMEDIA_CONTACT" && !value.is_empty() && ((!mail && !value.starts_with("https://")) || value.contains(['(', ')'])) { return Err(invalid!("Bir e-posta adresi veya https ile başlayan bir web adresi yazın.")); }
    let _one = LOCK.lock().unwrap();
    let path = config::env_path();
    let text = std::fs::read_to_string(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(String::new()) } else { Err(e) })?;
    let mut part = tempfile::Builder::new().prefix(".env.").tempfile_in(path.parent().unwrap_or(&config::ROOT))?;
    part.write_all(replace(&text, name, value).as_bytes())?;
    part.persist(path).map_err(|e| e.error)?;
    config::reload();
    Ok(())
}
