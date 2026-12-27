//! Paket, altyazı ve oynatıcı sayfası denetimleri. Ağ, veritabanı ve FFmpeg istemez.
use std::io::{Cursor, Read};
use std::path::Path;

use arac::{animate, package::{KEYS, MANIFEST, build}, subtitles::render};
use regex::Regex;
use serde_json::{Value, json};

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap() }
fn read(name: &str) -> String { std::fs::read_to_string(root().join(name)).unwrap() }
fn plan() -> Value { serde_json::from_str(&read("examples/shotlist.json")).unwrap() }

/// Okurken sağlama toplamı da denetlenir.
fn open(data: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    (0..zip.len()).map(|i| {
        let (mut file, mut text) = (zip.by_index(i).unwrap(), Vec::new());
        file.read_to_end(&mut text).unwrap();
        (file.name().unwrap().to_string(), text)
    }).collect()
}

#[test]
fn package_matches_sources() {
    let data = build(root(), &KEYS, None).unwrap();
    assert!(data == std::fs::read(root().join("video-ekibi.zip")).unwrap(), "ZIP eski; `cargo run -p arac -- paket` çalıştırın");
    let files = open(data);
    assert_eq!(files.len(), 7);
    for (name, text) in files { assert!(text == std::fs::read(root().join(&name)).unwrap(), "{name}"); }
}

#[test]
fn custom_package() {
    let files = open(build(root(), &["kesit", "senaryo"], Some("video")).unwrap());
    assert_eq!(files.len(), 3);
    let doc: Value = serde_json::from_slice(&files.iter().find(|f| f.0 == MANIFEST).unwrap().1).unwrap();
    let agents = doc["agents"].as_array().unwrap();
    assert_eq!(agents.iter().map(|a| a["key"].as_str().unwrap()).collect::<Vec<_>>(), ["kesit", "senaryo"]);
    assert!(agents.iter().all(|a| a["provider"] == "codex"));
}

#[test]
fn invalid_selection() {
    for keys in [&[][..], &["video", "video"], &["oops"]] { assert!(build(root(), keys, None).is_err()); }
    assert!(build(root(), &KEYS, Some("oops")).is_err());
}

/// Ayarlar sayfasındaki hazır seçimler listedeki adlardan oluşur; ilki örnek dosyayla aynıdır.
#[test]
fn settings_page() {
    let page = read("ayarlar.html");
    let catalog: Value = serde_json::from_str(&Regex::new(r#"(?s)id="catalog">(.*?)</script>"#).unwrap().captures(&page).unwrap()[1]).unwrap();
    let groups = catalog["groups"].as_array().unwrap();
    let presets = catalog["presets"].as_array().unwrap();
    assert_eq!(presets[0]["values"], serde_json::from_str::<Value>(&read("examples/uretim-ayarlari.json")).unwrap());
    for preset in presets {
        let values = preset["values"].as_object().unwrap();
        assert!(values.keys().eq(groups.iter().map(|g| g["key"].as_str().unwrap())), "{preset}");
        for (group, name) in groups.iter().zip(values.values()) { assert!(group["options"].as_array().unwrap().iter().any(|o| o["name"] == *name), "{name}"); }
    }
}

/// Becerideki ayar kuralları profil açıklamasında da aynen geçer.
#[test]
fn settings_rules() {
    let doc: Value = serde_json::from_str(&read(MANIFEST)).unwrap();
    let rule = Regex::new(r"[^.\n]*uretim-ayarlari\.json[^.\n]*\.").unwrap();
    for agent in doc["agents"].as_array().unwrap().iter().filter(|a| a["key"] != "risale") {
        let skill = read(&format!("{}/SKILL.md", agent["skills"][0].as_str().unwrap()));
        let rules: Vec<&str> = rule.find_iter(&skill).map(|m| m.as_str().trim()).collect();
        assert!(!rules.is_empty(), "{}", agent["key"]);
        for r in rules { assert!(agent["description"].as_str().unwrap().contains(r), "{}: {r}", agent["key"]); }
    }
}

#[test]
fn srt() { assert_eq!(render(&plan()).unwrap(), read("examples/tohum.srt")); }

#[test]
fn wrong_times() {
    for start in [json!(3.9), json!(4.1), json!(-1), Value::Null, json!(true)] {
        let mut p = plan();
        p["scenes"][1]["start_sec"] = start;
        assert!(render(&p).is_err());
    }
    let mut p = plan();
    p["duration_sec"] = json!(11);
    assert!(render(&p).is_err());
}

#[test]
fn player_is_current() { assert!(animate::page(root()).unwrap() == read("assets/akis.html"), "akis.html eski; `arac akis` çalıştırın"); }

#[test]
fn frames_are_drawn() {
    let (a, b) = (animate::frame(2, 0.1), animate::frame(2, 0.9));
    assert_eq!(a.len(), 1000 * 790 * 4);
    assert!(a != b && a == animate::frame(2, 0.1));
}
