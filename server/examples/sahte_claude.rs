//! Testlerde Claude CLI yerine çalışan program.
use std::io::Read;

#[path = "../tests/ortak/sahte.rs"]
mod sahte;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let mut user = String::new();
    std::io::stdin().read_to_string(&mut user).unwrap();
    let fail = |text: &str| println!("{}", serde_json::json!({"is_error": true, "result": text}));
    // Güvenlik: araçlar kapalı, ücretli anahtar yok, klasör boş olmalı.
    let empty = std::fs::read_dir(".").unwrap().next().is_none();
    if after("--tools").as_deref() != Some("") || std::env::var("ANTHROPIC_API_KEY").is_ok() || !empty { return fail("güvensiz çağrı"); }
    let mode = sahte::command(std::path::Path::new(&std::env::var("SAHTE_KOMUT").unwrap()));
    match mode.as_str() {
        "sinir" => return fail("You've hit your usage limit"),
        "bozuk" => return println!("{}", serde_json::json!({"is_error": false, "result": "merhaba"})),
        "bekle" => std::thread::sleep(std::time::Duration::from_secs(30)),
        _ => {}
    }
    let schema = serde_json::from_str(&after("--json-schema").unwrap()).unwrap();
    println!("{}", serde_json::json!({"is_error": false, "structured_output": sahte::answer(&user, &schema, &mode),
        "usage": {"input_tokens": 100, "output_tokens": 20}, "modelUsage": {"sahte-model": {"outputTokens": 20}}}));
}
