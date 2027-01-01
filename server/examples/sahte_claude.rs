//! Testlerde Claude, Codex ve OpenCode yerine çalışan program.
use std::io::Read;

#[path = "../tests/ortak/sahte.rs"]
mod sahte;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let order = || sahte::command(std::path::Path::new(&std::env::var("SAHTE_KOMUT").unwrap()));
    match args.get(1).map(String::as_str) {
        Some("login") => return eprintln!("Logged in using ChatGPT"),
        Some("auth" | "session") => return println!("1 credentials"),
        Some("exec") => return codex(&args, &after("--output-schema").unwrap(), &order()),
        Some("run") => return opencode(&order()),
        _ => {}
    }
    let mut user = String::new();
    std::io::stdin().read_to_string(&mut user).unwrap();
    let fail = |text: &str| println!("{}", serde_json::json!({"is_error": true, "result": text}));
    // Güvenlik: araçlar kapalı, ücretli anahtar yok, klasör boş olmalı.
    let empty = std::fs::read_dir(".").unwrap().next().is_none();
    if after("--tools").as_deref() != Some("") || std::env::var("ANTHROPIC_API_KEY").is_ok() || !empty { return fail("güvensiz çağrı"); }
    let mode = order();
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

fn input() -> String { let mut t = String::new(); std::io::stdin().read_to_string(&mut t).unwrap(); t }

fn codex(args: &[String], schema: &str, mode: &str) {
    // Codex'te sistem istemi de aynı metinle gelir.
    let user = input().split_once("yalnız yanıtı yaz.\n\n").expect("sistem istemi ayrılmalı").1.to_string();
    println!("{}", serde_json::json!({"type": "thread.started", "thread_id": "t"}));
    let fail = |text: &str| println!("{}", serde_json::json!({"type": "turn.failed", "error": {"message": text}}));
    let has = |a: &str| args.iter().any(|x| x == a);
    if !has("read-only") || !has("--ignore-user-config") || !has("features.shell_tool=false") || !has("web_search=disabled") || std::env::var("CODEX_API_KEY").is_ok() { return fail("güvensiz çağrı"); }
    if mode == "sinir" { return fail("You've hit your usage limit."); }
    let schema = serde_json::from_str(&std::fs::read_to_string(schema).unwrap()).unwrap();
    println!("{}", serde_json::json!({"type": "item.completed", "item": {"id": "i", "type": "agent_message", "text": sahte::answer(&user, &schema, mode).to_string()}}));
    println!("{}", serde_json::json!({"type": "turn.completed", "usage": {"input_tokens": 50, "cached_input_tokens": 10, "output_tokens": 5}}));
}

fn opencode(mode: &str) {
    let user = input();
    let settings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("OPENCODE_CONFIG").unwrap()).unwrap()).unwrap();
    assert!(settings["permission"]["*"] == "deny" && settings["agent"]["studyo"]["permission"]["*"] == "deny", "araçlar kapalı olmalı");
    if mode == "sinir" {
        // Gerçek program sınırda hata vermez, sessizce bekler.
        eprintln!("timestamp=x level=ERROR message=\"stream error\" small=false error.error=\"AI_APICallError: Free usage limit reached.\"");
        return std::thread::sleep(std::time::Duration::from_secs(60));
    }
    let schema = serde_json::from_str(settings["agent"]["studyo"]["prompt"].as_str().unwrap().rsplit_once("yazma:\n").unwrap().1).unwrap();
    println!("{}", serde_json::json!({"type": "text", "sessionID": "ses_1", "part": {"text": format!("```json\n{}\n```", sahte::answer(&user, &schema, mode))}}));
    println!("{}", serde_json::json!({"type": "step_finish", "sessionID": "ses_1", "part": {"tokens": {"input": 40, "output": 4, "reasoning": 1, "cache": {"read": 10, "write": 0}}}}));
}
