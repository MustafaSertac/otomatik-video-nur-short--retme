//! OpenBot aktarım paketini yalnız izin verilen yedi kaynaktan üretir.
use std::path::Path;

use serde_json::Value;

use crate::Result;

pub const MANIFEST: &str = "openbot-transfer.json";
pub const KEYS: [&str; 6] = ["video", "kesit", "risale", "senaryo", "stok", "kurgu"];
const FIELDS: [&str; 15] = ["key", "name", "title", "description", "avatarSeed", "avatarHue", "avatar", "provider", "model", "reasoningEffort", "notifications", "skills", "files", "routines", "memories"];

/// Nesnenin alanları tam olarak bunlar mı?
fn exact(value: &Value, names: &[&str]) -> bool {

    value.as_object().is_some_and(|o| o.len() == names.len() && names.iter().all(|n| o.contains_key(*n)))
}
fn empty(value: &Value) -> bool { value.as_array().is_some_and(Vec::is_empty) }

/// `only` paketlenecek ajanlar, `profile` model ayarları kopyalanacak ajandır.
pub fn build(root: &Path, only: &[&str], profile: Option<&str>) -> Result<Vec<u8>> {
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(root.join(MANIFEST))?)?;
    let agents = doc["agents"].as_array().cloned().unwrap_or_default();
    if !agents.iter().map(|a| a["key"].as_str().unwrap_or("")).eq(KEYS) || doc["format"] != "openbot-instance-transfer" || doc["version"] != 1
        || !exact(&doc, &["format", "version", "source", "agents", "settings", "shared", "signedIn"])
        || !doc["settings"].is_null() || !doc["shared"].is_null() || !empty(&doc["signedIn"]) {
        return Err("Aktarım şeması veya profil listesi değişti.".into());
    }
    if only.is_empty() || only.iter().enumerate().any(|(i, k)| !KEYS.contains(k) || only[..i].contains(k)) { return Err("Benzersiz ve geçerli ajan adları seçin.".into()); }
    let template = match profile {
        Some(p) => Some(agents[KEYS.iter().position(|k| *k == p).ok_or("Bilinmeyen profil adı.")?].clone()),
        None => None,
    };
    let real = root.canonicalize()?;
    let (mut files, mut selected) = (Vec::new(), Vec::new());
    for mut agent in agents {
        let key = agent["key"].as_str().unwrap_or("").to_string();
        if !only.contains(&key.as_str()) { continue; }
        let slug = format!("video-ekibi-{key}");
        let path = format!("agents/{key}/skills/{slug}");
        let about = agent["description"].as_str().unwrap_or("").chars().count();
        if agent["skills"] != serde_json::json!([path]) || !empty(&agent["routines"]) || !empty(&agent["memories"]) || !agent["files"].is_null() || !agent["avatar"].is_null()
            || !(1..=2000).contains(&about) || !exact(&agent, &FIELDS) {
            return Err(format!("Geçersiz profil veya beklenmeyen veri: {key}").into());
        }
        if let Some(t) = &template { for field in ["provider", "model", "reasoningEffort"] { agent[field] = t[field].clone(); } }
        let name = format!("{path}/SKILL.md");
        // Bağlantı üzerinden başka bir dosya pakete giremez.
        if root.join(&name).canonicalize()? != name.split('/').fold(real.clone(), |p, part| p.join(part)) { return Err(name.into()); }
        let text = std::fs::read_to_string(root.join(&name))?.replace("\r\n", "\n");
        if !text.starts_with(&format!("---\nname: {slug}\ndescription: ")) || !text.contains("\n---\n# ") { return Err(format!("Beceri başlığı hatalı: {name}").into()); }
        files.push((name, text.into_bytes()));
        selected.push(agent);
    }
    doc["agents"] = selected.into();
    files.push((MANIFEST.into(), (serde_json::to_string_pretty(&doc)? + "\n").into_bytes()));
    files.sort();
    Ok(archive(&files))
}

/// Sıkıştırmasız ZIP. Tarih ve izinler sabittir; aynı kaynak her bilgisayarda aynı baytları verir.
fn archive(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut index) = (Vec::new(), Vec::new());
    let put = |to: &mut Vec<u8>, shorts: &[u16]| shorts.iter().for_each(|n| to.extend(n.to_le_bytes()));
    for (name, data) in files {
        let at = out.len() as u32;
        // Sürüm, bayraklar, yöntem, saat, tarih (1980-01-01)
        let mut head = Vec::new();
        put(&mut head, &[20, 0, 0, 0, 0x21]);
        for n in [crc32fast::hash(data), data.len() as u32, data.len() as u32] { head.extend(n.to_le_bytes()); }
        put(&mut head, &[name.len() as u16, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(data);
        index.extend(b"PK\x01\x02");
        put(&mut index, &[20 | 3 << 8]); // Unix
        index.extend(&head);
        put(&mut index, &[0, 0, 0]);
        index.extend((0o100644u32 << 16).to_le_bytes());
        index.extend(at.to_le_bytes());
        index.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&index);
    out.extend(b"PK\x05\x06");
    put(&mut out, &[0, 0, files.len() as u16, files.len() as u16]);
    out.extend((index.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    put(&mut out, &[0]);
    out
}
