//! Sahte yapay zekâ: isteğin şemasına bakıp kurallara uyan yanıt üretir.
//! Komut dosyasındaki ilk satır yalnız bir sonraki çağrının davranışını değiştirir.
#![allow(dead_code)]
use std::path::Path;

use serde_json::{Value, json};

pub fn command(file: &Path) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
    let _ = std::fs::write(file, rest);
    first.trim().to_string()
}

pub fn answer(user: &str, schema: &Value, mode: &str) -> Value {
    let has = |k: &str| schema["properties"].get(k).is_some();
    let data = user.split("<veri>").nth(1).unwrap_or("");
    if has("ifadeler") { json!({"ifadeler": ["tohum sabah", "küçük yaprak", "toprak yağmur"]}) }
    else if has("adaylar") {
        let last = data.lines().filter(|l| l.starts_with('[')).count() as i64 - 1;
        let first = if mode == "uydurma" { 990 } else { 0 };
        json!({"adaylar": [{"ilk": first, "son": first + last.min(3), "baslik": "Tohumun sabrı", "gerekce": "Tek bir fikri anlatıyor."}]})
    } else if has("cekimler") {
        let n = user.matches("| FİKİR:").count();
        if user.contains("3B sahneler:") {
            // "uymaz" kipinde yalnız son sahneye uygun 3B sahne bulunur.
            return if mode == "uymaz" { json!({"cekimler": [{"ilk": 1, "son": n - 1, "sahne": "yok", "renk": "", "neden": "Olay anlatımı."}, {"ilk": n, "son": n, "sahne": "tohum", "renk": "gunduz", "neden": "Tohum."}]}) }
                else { json!({"cekimler": (1..=n).map(|i| json!({"ilk": i, "son": i, "sahne": (["tohum", "yagmur", "tohum", "yagmur", "deniz", "agac", "deniz", "agac"][i - 1]), "renk": "gunduz", "neden": "Toprak ve su."})).collect::<Vec<_>>()}) };
        }
        json!({"cekimler": [{"ilk": 1, "son": 1, "aramalar": ["rain"]}, {"ilk": 2, "son": n, "aramalar": ["rain"]}]})
    } else if has("uretimler") {
        let n = user.matches("| FİKİR:").count();
        json!({"uretimler": (0..n.div_ceil(2)).map(|i| json!({"ilk": i * 2 + 1, "son": (i * 2 + 2).min(n), "tarif": format!("Rain falling on calm soil at dawn, soft light, shot {}", i + 1)})).collect::<Vec<_>>()})
    } else if has("secimler") {
        json!({"secimler": [{"cekim": 1, "secim": 1}, {"cekim": 2, "secim": 2}]})
    } else if has("sahneler") {
        let count = data.split_whitespace().filter(|w| w.split_once(':').is_some_and(|(n, _)| n.parse::<usize>().is_ok())).count();
        let scenes: Vec<Value> = (0..count).step_by(6).map(|i| json!({"ilk": i, "fikir": "Toprağa bakan biri"})).collect();
        json!({"baslik": "Tohumun sabrı", "aciklama": "Küçük bir tohumun hikâyesi.", "sahneler": scenes, "kelimeler": [{"sira": 0, "anlam": "sayı"}]})
    } else if has("uygun") {
        if mode == "itiraz" { json!({"uygun": false, "itirazlar": [{"yer": "Başlık", "sorun": "Sözde yok.", "oneri": "Değiştir."}]}) } else { json!({"uygun": true, "itirazlar": []}) }
    } else if has("oneriler") { json!({"oneriler": [{"stil": "watercolor", "neden": "Sakin."}]}) }
    else if has("kod") {
        // Hazır parça verildiyse yalnız sahneler istenir.
        let mut out = json!({"kod": format!("// baştan\nimport {{ zemin }} from './parcalar.js';\n{}", "// sahne çizimi\n".repeat(20))});
        if has("parcalar") { out["parcalar"] = json!(format!("// yeni parça\nexport const zemin = 1;\n{}", "// çizim\n".repeat(30))); }
        else { assert!(user.contains("parcalar.js dosyası hazır") && user.contains("// yeni parça"), "hazır parçalar gönderilmeli"); }
        out
    }
    else if has("duzeltmeler") { json!({"duzeltmeler": [{"eski": "// baştan", "yeni": "// düzeltildi"}]}) }
    else { json!({"ok": true}) }
}
