//! Abonelikle çalışan yapay zekâ programları: bulma, oturum denetimi, kurulum penceresi ve çağrı.
//! Komutların tamamı burada sabittir; panel yalnız hangisinin açılacağını seçer.
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::ai::{self, Access, Answer, BROKEN, Connection, Fail, Prompt, Raw};
use super::jobs::Job;
use crate::error::Result;
use crate::{config, db, ffmpeg, invalid, missing};

pub struct Program {
    pub protocol: &'static str,
    pub name: &'static str,
    exe: &'static str,
    /// `.env` içinden programın yerini gösteren ad.
    env: &'static str,
    about: &'static str,
    plan: &'static str,
    site: &'static str,
    install: &'static str,
    install_unix: &'static str,
    login: &'static [&'static str],
    /// Konteynerde tarayıcı yoktur; giriş kodla yapılır.
    login_docker: &'static str,
    status: &'static [&'static str],
    /// Bu değişkenler program aboneliği yerine ücretli API'ye geçebildiği için silinir.
    paid: &'static [&'static str],
}

pub const PROGRAMS: [Program; 3] = [
    Program { protocol: "claude-cli", name: "Claude CLI", exe: "claude", env: "CLAUDE_CLI", about: "Claude aboneliğinizi kullanır. Stüdyo en çok bununla denendi.", plan: "Claude Pro veya Max aboneliği",
        site: "https://claude.com/claude-code", install: "irm https://claude.ai/install.ps1 | iex", install_unix: "curl -fsSL https://claude.ai/install.sh | bash",
        login: &["auth", "login"], login_docker: "", status: &["auth", "status"], paid: &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDECODE"] },
    Program { protocol: "codex-cli", name: "ChatGPT (Codex CLI)", exe: "codex", env: "CODEX_CLI", about: "ChatGPT aboneliğinizi kullanır.", plan: "ChatGPT Plus, Pro, Business, Edu veya Enterprise aboneliği",
        site: "https://github.com/openai/codex", install: "irm https://chatgpt.com/codex/install.ps1 | iex", install_unix: "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
        login: &["login"], login_docker: " --device-auth", status: &["login", "status"], paid: &["CODEX_API_KEY", "OPENAI_API_KEY"] },
    Program { protocol: "opencode-cli", name: "OpenCode", exe: "opencode", env: "OPENCODE_CLI", about: "Tek hesapla farklı modeller. Modeli siz seçersiniz; bağladığınız hesap ücretliyse ücreti o hesaptan gider.", plan: "OpenCode hesabı veya OpenCode'a bağladığınız başka bir hesap",
        site: "https://opencode.ai/docs", install: "npm install -g opencode-ai", install_unix: "npm install -g opencode-ai",
        login: &["auth", "login"], login_docker: "", status: &["auth", "list"], paid: &[] },
];

pub fn program(protocol: &str) -> Option<&'static Program> { PROGRAMS.iter().find(|p| p.protocol == protocol) }

fn var(name: &str) -> PathBuf { std::env::var_os(name).map(PathBuf::from).unwrap_or_default() }

/// Kurulum PATH'i değiştirir ama açık stüdyo bunu görmez; kullanıcının güncel PATH değeri kayıttan okunur.
#[cfg(windows)]
fn fresh_path() -> Vec<PathBuf> {
    let Ok(out) = ffmpeg::command("reg").args(["query", r"HKCU\Environment", "/v", "Path"]).stdin(Stdio::null()).output() else { return vec![] };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let Some(line) = text.lines().find_map(|l| l.split_once("REG_EXPAND_SZ").or_else(|| l.split_once("REG_SZ")).map(|(_, v)| v.trim().to_string())) else { return vec![] };
    let mut line = line;
    for name in ["USERPROFILE", "LOCALAPPDATA", "APPDATA"] { line = line.replace(&format!("%{name}%"), &var(name).to_string_lossy()); }
    std::env::split_paths(&line).collect()
}
#[cfg(not(windows))]
fn fresh_path() -> Vec<PathBuf> { vec![] }

impl Program {
    /// Sıra: .env, PATH, bilinen klasörler, kurulumdan sonra değişen PATH.
    pub fn find(&self) -> Option<PathBuf> {
        let chosen = config::key(self.env);
        if !chosen.is_empty() { return Some(PathBuf::from(chosen)).filter(|p| p.is_file()); }
        let names: Vec<String> = if cfg!(windows) { vec![format!("{}.exe", self.exe), format!("{}.cmd", self.exe)] } else { vec![self.exe.into()] };
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        let inside = |folder: PathBuf| names.iter().map(|n| folder.join(n)).find(|p| p.is_file());
        let found = std::env::split_paths(&var("PATH")).chain([home.join(".local/bin"), home.join(".opencode/bin"), var("APPDATA").join("npm")])
            .filter(|p| p.is_absolute()).find_map(inside).or_else(|| fresh_path().into_iter().filter(|p| p.is_absolute()).find_map(inside))?;
        // npm'in .cmd sarmalayıcısı yerine asıl program.
        let real = found.parent().map(|p| p.join("node_modules/opencode-ai/bin/opencode.exe")).filter(|p| self.exe == "opencode" && p.is_file());
        Some(real.unwrap_or(found))
    }

    fn command(&self, exe: &Path) -> Command {
        let mut command = ffmpeg::command(exe);
        for name in self.paid { command.env_remove(name); }
        command
    }

    /// Oturum durumu: (açık mı, açıklama).
    fn signed(&self, exe: &Path) -> (bool, String) {
        let mut command = self.command(exe);
        command.args(self.status).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let Ok(mut child) = command.spawn() else { return (false, format!("{} çalıştırılamadı.", self.name)) };
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            match child.try_wait() { Ok(Some(_)) => break, Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)), _ => { stop(&mut child); return (false, format!("{} yanıt vermedi.", self.name)); } }
        }
        let Ok(out) = child.wait_with_output() else { return (false, String::new()) };
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        self.read_status(out.status.success(), &text)
    }

    pub fn read_status(&self, ok: bool, text: &str) -> (bool, String) {
        if self.protocol == "codex-cli" && text.to_lowercase().contains("api key") { return (false, "Codex API anahtarıyla bağlı; bu, kullandıkça ücret alır. ChatGPT hesabınızla oturum açın.".into()); }
        let ok = ok && !(self.protocol == "opencode-cli" && text.contains("0 credentials") && !text.contains("10 credentials"));
        (ok, String::new())
    }
}

/// Kullanıcının kendi terminaline yazacağı komut. Program konteynerdeyse komut da orada çalışmalıdır.
pub fn shown(command: &str, docker: bool) -> String {
    if docker { format!("docker compose exec studyo sh -c \"{command}\"") } else { command.into() }
}

/// Üç programın durumu. Her biri ayrı süreçte sorulur, birlikte beklenir.
pub fn list() -> Vec<Value> {
    let docker = config::docker();
    std::thread::scope(|s| {
        let all: Vec<_> = PROGRAMS.iter().map(|p| s.spawn(move || {
            let exe = p.find();
            let (signed, note) = exe.as_ref().map_or((false, String::new()), |e| p.signed(e));
            json!({"protocol": p.protocol, "name": p.name, "about": p.about, "plan": p.plan, "site": p.site, "installed": exe.is_some(), "signed": signed, "note": note,
                "install": shown(if cfg!(windows) { p.install } else { p.install_unix }, docker), "login": shown(&format!("{} {}{}", p.exe, p.login.join(" "), if docker { p.login_docker } else { "" }), docker), "docker": docker, "window": cfg!(windows)})
        })).collect();
        all.into_iter().filter_map(|t| t.join().ok()).collect()
    })
}

/// Programı CLI yöntemi için seçer; bağlantısı silinmişse yeniden ekler.
pub fn choose(protocol: &str) -> Result<()> {
    let p = program(protocol).ok_or_else(|| missing!("Program bulunamadı."))?;
    let find = || db::one("SELECT id FROM connections WHERE protocol=$1 ORDER BY id LIMIT 1", &[&p.protocol]);
    if find()?.is_none() { db::execute("INSERT INTO connections(name,method,protocol,address) VALUES($1,'cli',$2,'')", &[&p.name, &p.protocol])?; }
    let id = find()?.and_then(|r| r["id"].as_i64());
    ai::set_access(&Access { method: "cli".into(), single: id, ..ai::access()? })
}

/// Kurulum veya oturum açma komutunu kullanıcının göreceği ayrı bir pencerede çalıştırır.
pub fn open(protocol: &str, what: &str) -> Result<()> {
    let p = program(protocol).ok_or_else(|| missing!("Program bulunamadı."))?;
    let work = match what {
        "kur" => p.install.to_string(),
        "giris" => {
            let exe = p.find().ok_or_else(|| invalid!("{} kurulu değil. Önce kurun.", p.name))?;
            format!("& '{}' {}", exe.to_string_lossy().replace('\'', "''"), p.login.join(" "))
        }
        _ => return Err(invalid!("İşlem desteklenmiyor.")),
    };
    window(p, &work)
}

#[cfg(windows)]
fn window(p: &Program, work: &str) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("powershell.exe");
    for name in p.paid { command.env_remove(name); }
    command.args(["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-NoExit", "-Command", &format!("{work}; Write-Host ''; Write-Host 'Islem bitti. Bu pencereyi kapatip studyoya donebilirsiniz.'")])
        .current_dir(var("USERPROFILE")).creation_flags(0x10).spawn().map_err(|e| invalid!("Pencere açılamadı: {e}"))?;
    Ok(())
}
#[cfg(not(windows))]
fn window(_: &Program, _: &str) -> Result<()> { Err(invalid!("Pencere yalnız Windows'ta açılır. Komutu kopyalayıp terminalde çalıştırın.")) }

// ---- Çağrı ----

/// `.cmd` ile açılan programın alt süreçleri de kapanır.
fn stop(child: &mut Child) {
    #[cfg(windows)]
    let _ = ffmpeg::command("taskkill").args(["/PID", &child.id().to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Programı çalıştırır, metni girişten verir; (çıktı, hata çıktısı) döner. `watch` hata satırlarında erken durdurabilir.
fn run(name: &str, mut command: Command, folder: &Path, user: String, minutes: u64, job: &Job, watch: impl Fn(&str) -> Option<Fail> + Send + 'static) -> Answer<(String, String)> {
    let io = |e: std::io::Error| Fail::Bad(format!("{name} çalıştırılamadı: {e}"));
    let mut child = command.current_dir(folder).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(io)?;
    let (mut input, mut out, err) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let write = std::thread::spawn(move || { let _ = input.write_all(user.as_bytes()); });
    let read = std::thread::spawn(move || { let mut t = Vec::new(); let _ = out.read_to_end(&mut t); t });
    let early = Arc::new(Mutex::new(None));
    let seen = early.clone();
    let errors = std::thread::spawn(move || {
        let (mut err, mut line, mut all) = (BufReader::new(err), Vec::new(), String::new());
        while err.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&line);
            if let Some(f) = watch(&text) { *seen.lock().unwrap() = Some(f); }
            all += &text;
            line.clear();
        }
        all
    });
    let end = Instant::now() + Duration::from_secs(60 * minutes.max(5));
    loop {
        if child.try_wait().map_err(io)?.is_some() { break; }
        let why = if job.cancelled() { Some(Fail::Cancelled) } else if Instant::now() > end { Some(Fail::Down(format!("{name} zamanında yanıt vermedi."))) } else { early.lock().unwrap().take() };
        if let Some(why) = why { stop(&mut child); return Err(why); }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = write.join();
    Ok((String::from_utf8_lossy(&read.join().unwrap_or_default()).into_owned(), errors.join().unwrap_or_default()))
}

pub fn ask(c: &Connection, prompt: &Prompt, job: &Job) -> Answer<Raw> {
    let p = program(&c.protocol).ok_or_else(|| Fail::Bad("Bağlantı türü desteklenmiyor.".into()))?;
    let exe = p.find().ok_or_else(|| Fail::Bad(format!("{} bulunamadı. Ayarlar'da adım adım kurun veya başka bir yapay zekâ seçin.", p.name)))?;
    let io = |e: std::io::Error| Fail::Bad(format!("{} çalıştırılamadı: {e}", p.name));
    // Boş klasör ve kapalı araçlar: dosya okuyamaz, komut çalıştıramaz, proje ayarlarını görmez.
    let folder = tempfile::Builder::new().prefix("cli-").tempdir().map_err(io)?;
    let mut images = Vec::new();
    for (i, image) in prompt.images.iter().enumerate() {
        let name = format!("kare-{}.png", i + 1);
        std::fs::copy(image, folder.path().join(&name)).map_err(io)?;
        images.push(name);
    }
    let mut command = p.command(&exe);
    match p.protocol {
        "codex-cli" => codex(c, p, &exe, command, folder.path(), &images, prompt, job),
        "opencode-cli" => opencode(c, p, &exe, command, folder.path(), &images, prompt, job),
        _ => {
            command.args(["-p", "--output-format", "json", "--strict-mcp-config", "--safe-mode", "--no-session-persistence", "--permission-mode", "dontAsk"]);
            if images.is_empty() { command.args(["--tools", ""]); } else { command.args(["--tools", "Read", "--allowedTools", "Read(./**)"]); }
            command.arg("--json-schema").arg(prompt.schema.to_string()).arg("--system-prompt").arg(&prompt.system);
            if !c.model.is_empty() { command.arg("--model").arg(&c.model); }
            let mut user = prompt.user.clone();
            for name in &images { user += &format!("\nGörüntü dosyası: {name} (Read ile bak)"); }
            let (text, problem) = run(p.name, command, folder.path(), user, prompt.minutes, job, |_| None)?;
            claude_answer(&text, &problem)
        }
    }
}

/// Programın hata metnini türüne ayırır: sınır, oturum, kesinti veya başka.
pub fn fail(p: &Program, text: &str) -> Fail {
    let (low, short) = (text.to_lowercase(), crate::text::head(text.trim(), 300));
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if has(&["subscription", "billing", "payment"]) && !has(&["usage limit"]) { Fail::Limit(format!("{} aboneliğiniz şu anda kullanılamıyor: süresi bitmiş veya ödemesi gecikmiş olabilir. Hesabınızı yenileyin ya da Ayarlar'dan başka bir yapay zekâ seçin. Servisin yanıtı: {short}", p.name)) }
    else if has(&["key has expired", "expired api key"]) { Fail::Bad(format!("{} anahtarınızın süresi dolmuş. Servisin sitesinde yeni anahtar oluşturun, sonra Ayarlar'da “Hesabı değiştir” ile girin.", p.name)) }
    else if has(&["limit", "quota", "insufficient", "credit", "429"]) { Fail::Limit(format!("{} kullanım sınırı: {short}", p.name)) }
    else if has(&["login", "log in", "logged in", "authenticat", "unauthorized", "api key", "401"]) { Fail::Bad(format!("{} oturumu kapalı. Ayarlar'da “Oturum aç” düğmesine basın.", p.name)) }
    else if has(&["overloaded", "connect", "network", "timed out", "503", "502"]) { Fail::Down(format!("{} ulaşılamadı: {short}", p.name)) }
    else { Fail::Bad(format!("{} hata verdi: {short}", p.name)) }
}

fn claude_answer(text: &str, problem: &str) -> Answer<Raw> {
    let p = &PROGRAMS[0];
    let Ok(reply) = serde_json::from_str::<Value>(text) else { return Err(fail(p, if problem.trim().is_empty() { text } else { problem })); };
    if reply["is_error"] == true { return Err(fail(p, reply["result"].as_str().unwrap_or("bilinmeyen hata"))); }
    if !reply["structured_output"].is_object() { return Err(Fail::Bad(format!("{BROKEN}: istenen biçimde değil."))); }
    let count = |n: &str| reply["usage"][n].as_i64().unwrap_or(0);
    // Birden çok model varsa asıl yanıtı en çok yazan verir.
    let model = reply["modelUsage"].as_object().and_then(|m| m.iter().max_by_key(|(_, v)| v["outputTokens"].as_i64()).map(|(k, _)| k.clone())).unwrap_or_default();
    Ok(Raw { value: reply["structured_output"].clone(), model, input: count("input_tokens") + count("cache_creation_input_tokens") + count("cache_read_input_tokens"), output: count("output_tokens") })
}

/// Codex'te kapatılan araçlar. Dosya değiştirme aracı kapatılamaz; salt okunur kum havuzu engeller.
const CODEX_OFF: [&str; 10] = ["shell_tool", "unified_exec", "view_image", "apps", "plugins", "hooks", "multi_agent", "image_generation", "browser_use", "computer_use"];

#[allow(clippy::too_many_arguments)]
fn codex(c: &Connection, p: &Program, exe: &Path, mut command: Command, folder: &Path, images: &[String], prompt: &Prompt, job: &Job) -> Answer<Raw> {
    // API anahtarıyla bağlıysa kullanıcı istemeden ücret oluşmasın.
    let (signed, note) = p.signed(exe);
    if !signed { return Err(if note.is_empty() { fail(p, "not logged in") } else { Fail::Bad(note) }); }
    let schema = anthropic::json_schema::transform(prompt.schema.clone());
    let form = folder.join("bicim.json");
    std::fs::write(&form, schema.to_string()).map_err(|e| Fail::Bad(e.to_string()))?;
    command.args(["exec", "-", "--json", "--ephemeral", "--ignore-user-config", "--ignore-rules", "--skip-git-repo-check", "--sandbox", "read-only", "-c", "web_search=disabled"]);
    for name in CODEX_OFF { command.arg("-c").arg(format!("features.{name}=false")); }
    command.arg("--output-schema").arg(&form);
    if !c.model.is_empty() { command.arg("--model").arg(&c.model); }
    for name in images { command.arg(format!("--image={name}")); }
    let user = format!("{}\n\nHiçbir araç kullanma, yalnız yanıtı yaz.\n\n{}", prompt.system, prompt.user);
    let (text, problem) = run(p.name, command, folder, user, prompt.minutes, job, |_| None)?;
    codex_answer(&text, &problem, &c.model)
}

pub fn codex_answer(text: &str, problem: &str, model: &str) -> Answer<Raw> {
    let (mut said, mut wrong, mut input, mut output, mut done) = (String::new(), String::new(), 0, 0, false);
    for e in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        match e["type"].as_str().unwrap_or("") {
            "item.completed" if e["item"]["type"] == "agent_message" => said = e["item"]["text"].as_str().unwrap_or("").into(),
            "turn.completed" => { done = true; input += e["usage"]["input_tokens"].as_i64().unwrap_or(0); output += e["usage"]["output_tokens"].as_i64().unwrap_or(0); }
            "turn.failed" => wrong = e["error"]["message"].as_str().unwrap_or("bilinmeyen hata").into(),
            // Yeniden bağlanma uyarıları da bu adla gelir; yalnız iş bitmediyse hatadır.
            "error" if wrong.is_empty() => wrong = e["message"].as_str().unwrap_or("bilinmeyen hata").into(),
            _ => {}
        }
    }
    if !done { return Err(fail(&PROGRAMS[1], if !wrong.is_empty() { &wrong } else { problem })); }
    Ok(Raw { value: ai::parse(&said)?, model: model.into(), input, output })
}

/// OpenCode tek veritabanı kullanır; iki çağrı birlikte açılınca "database is locked" ile düşer.
static OPENCODE: Mutex<()> = Mutex::new(());

/// Sınır dolunca OpenCode hata vermeden sürekli yeniden dener; bunu yalnız günlüğü söyler.
pub fn opencode_watch(line: &str) -> Option<Fail> {
    if !line.contains("level=ERROR") || !line.contains("stream error") || line.contains("small=true") { return None; }
    let said = line.split_once("error.error=").map_or(line, |(_, t)| t).trim().trim_matches('"');
    Some(fail(&PROGRAMS[2], said)).filter(|f| matches!(f, Fail::Limit(_)) || said.contains("401") || said.to_lowercase().contains("api key"))
}

#[allow(clippy::too_many_arguments)]
fn opencode(c: &Connection, p: &Program, exe: &Path, mut command: Command, folder: &Path, images: &[String], prompt: &Prompt, job: &Job) -> Answer<Raw> {
    let _one = loop {
        match OPENCODE.try_lock() {
            Ok(g) => break g,
            Err(std::sync::TryLockError::Poisoned(g)) => break g.into_inner(),
            Err(_) if job.cancelled() => return Err(Fail::Cancelled),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let system = format!("{}\n\nYalnız şu JSON şemasına uyan tek bir JSON nesnesi yaz, başka hiçbir şey yazma:\n{}", prompt.system, prompt.schema);
    let none = json!({"*": "deny"});
    let settings = json!({"$schema": "https://opencode.ai/config.json", "share": "disabled", "autoupdate": false, "permission": none, "agent": {"studyo": {"mode": "primary", "prompt": system, "permission": none}}});
    std::fs::write(folder.join("opencode.json"), settings.to_string()).map_err(|e| Fail::Bad(e.to_string()))?;
    command.env("OPENCODE_CONFIG", folder.join("opencode.json")).env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
        .args(["run", "--pure", "--print-logs", "--log-level", "ERROR", "--format", "json", "--agent", "studyo", "--title", "Video Ekibi"]);
    if !c.model.is_empty() { command.arg("--model").arg(&c.model); }
    for name in images { command.arg(format!("--file={name}")); }
    let session = Arc::new(Mutex::new(None));
    let noted = session.clone();
    let result = run(p.name, command, folder, prompt.user.clone(), prompt.minutes, job, move |line| {
        if let Some((_, t)) = line.split_once("session.id=") { *noted.lock().unwrap() = t.split_whitespace().next().map(str::to_string); }
        opencode_watch(line)
    });
    // Ders metni OpenCode'un oturum geçmişinde kalmasın; çağrı yarıda kesilse de silinir.
    let told = result.as_ref().ok().and_then(|(t, _)| t.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find_map(|e| e["sessionID"].as_str().map(str::to_string)));
    if let Some(id) = told.or_else(|| session.lock().unwrap().take()).filter(|i| i.starts_with("ses_")) {
        let _ = p.command(exe).args(["session", "delete", &id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let (text, problem) = result?;
    opencode_answer(&text, &problem, &c.model)
}

pub fn opencode_answer(text: &str, problem: &str, model: &str) -> Answer<Raw> {
    let (mut said, mut input, mut output) = (String::new(), 0, 0);
    for e in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        match e["type"].as_str().unwrap_or("") {
            "text" => said += e["part"]["text"].as_str().unwrap_or(""),
            "step_finish" => {
                let t = &e["part"]["tokens"];
                let count = |v: &Value| v.as_i64().unwrap_or(0);
                input += count(&t["input"]) + count(&t["cache"]["read"]) + count(&t["cache"]["write"]);
                output += count(&t["output"]) + count(&t["reasoning"]);
            }
            "error" => return Err(fail(&PROGRAMS[2], e["error"]["data"]["message"].as_str().or(e["error"]["name"].as_str()).unwrap_or("bilinmeyen hata"))),
            _ => {}
        }
    }
    if said.is_empty() { return Err(fail(&PROGRAMS[2], if problem.trim().is_empty() { "boş yanıt" } else { problem })); }
    Ok(Raw { value: ai::parse(&said)?, model: model.into(), input, output })
}

/// Panelde önerilen modeller. Codex listesini vermez; boşsa programın varsayılanı kullanılır.
pub fn models(protocol: &str) -> Result<Vec<String>> {
    match protocol {
        "claude-cli" => Ok(vec!["opus".into(), "sonnet".into(), "haiku".into()]),
        "opencode-cli" => {
            let p = &PROGRAMS[2];
            let exe = p.find().ok_or_else(|| invalid!("{} kurulu değil.", p.name))?;
            let out = p.command(&exe).arg("models").stdin(Stdio::null()).output()?;
            Ok(String::from_utf8_lossy(&out.stdout).lines().map(str::trim).filter(|l| l.contains('/') && !l.contains(' ')).map(str::to_string).collect())
        }
        _ => Ok(vec![]),
    }
}
