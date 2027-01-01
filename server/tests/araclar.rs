//! Üretim araçlarının uçtan uca testi: beş servisin biçimini konuşan yerel sunucuyla. Gerçek servise istek gitmez.
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{Path as Part, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{get, post}};
use base64::Engine;
use serde_json::{Value, json};
use studio::modules::{ai, flows, jobs};
use studio::{db, http};

mod ortak;
#[path = "ortak/sahte.rs"]
#[allow(clippy::duplicate_mod)]
mod sahte;
use ortak::*;

const KEY: &str = "arac-gizli-anahtar-987";

/// Gelen ücretli istekler ve sıradaki isteğin davranışı.
#[derive(Clone, Default)]
struct Fake { calls: Arc<Mutex<Vec<(String, Value)>>>, mode: Arc<Mutex<String>>, address: Arc<Mutex<String>>, busy: Arc<Mutex<[usize; 2]>>, image: Bytes, video: Bytes, sound: Bytes }
impl Fake {
    fn paid(&self) -> Vec<(String, Value)> { self.calls.lock().unwrap().clone() }
    fn next(&self, mode: &str) { *self.mode.lock().unwrap() = mode.into(); }
    /// Aynı anda süren isteklerin en yüksek sayısını tutar.
    async fn hold(&self) {
        { let mut b = self.busy.lock().unwrap(); b[0] += 1; b[1] = b[1].max(b[0]); }
        tokio::time::sleep(Duration::from_millis(250)).await;
        self.busy.lock().unwrap()[0] -= 1;
    }
    fn peak(&self) -> usize { std::mem::take(&mut self.busy.lock().unwrap()[1]) }
    fn log(&self, name: &str, body: &Value) -> usize { let mut c = self.calls.lock().unwrap(); c.push((name.into(), body.clone())); c.len() }
    fn at(&self, path: &str) -> String { format!("{}{path}", self.address.lock().unwrap()) }
}
fn b64(b: &Bytes) -> String { base64::engine::general_purpose::STANDARD.encode(b) }
fn keyed(h: &HeaderMap, name: &str, start: &str) { assert_eq!(h.get(name).map(|v| v.to_str().unwrap()), Some(format!("{start}{KEY}").as_str()), "{name}"); }

async fn speech(State(f): State<Fake>, Part(voice): Part<String>, h: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    keyed(&h, "xi-api-key", "");
    f.log("ses", &b);
    let text = b["text"].as_str().unwrap();
    let letters: Vec<String> = text.chars().map(String::from).collect();
    let step = 16.0 / letters.len() as f64;
    let start: Vec<f64> = (0..letters.len()).map(|i| i as f64 * step).collect();
    let alignment = if voice == "zamansiz" { Value::Null } else { json!({"characters": letters, "character_start_times_seconds": start, "character_end_times_seconds": start}) };
    Json(json!({"audio_base64": b64(&f.sound), "alignment": alignment}))
}
async fn openai(State(f): State<Fake>, h: HeaderMap, Json(b): Json<Value>) -> Response {
    keyed(&h, "authorization", "Bearer ");
    let n = f.log("openai", &b);
    f.hold().await;
    let mode = f.mode.lock().unwrap().clone();
    if mode == "bakiye" && n % 2 == 0 { return (StatusCode::PAYMENT_REQUIRED, Json(json!({"error": {"message": format!("no credit for {KEY}")}}))).into_response(); }
    if mode == "red" && b["prompt"].as_str().unwrap().ends_with("shot 2") { return (StatusCode::BAD_REQUEST, Json(json!({"error": {"message": "blocked"}}))).into_response(); }
    Json(json!({"data": [{"b64_json": b64(&f.image)}]})).into_response()
}
async fn google(State(f): State<Fake>, h: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    keyed(&h, "x-goog-api-key", "");
    f.log("google", &b);
    let out = if b["response_format"]["type"] == "video" { json!({"type": "video", "uri": f.at("/google/v1beta/files/abc-1:download?alt=media")}) } else { json!({"type": "image", "data": b64(&f.image)}) };
    Json(json!({"status": "completed", "steps": [{"type": "user_input", "content": [{"type": "text", "text": "x"}]}, {"type": "model_output", "content": [out]}]}))
}
async fn google_file(State(f): State<Fake>, h: HeaderMap, uri: Uri) -> Response {
    keyed(&h, "x-goog-api-key", "");
    if uri.path().ends_with(":download") { f.video.into_response() } else { Json(json!({"state": "ACTIVE"})).into_response() }
}
async fn flux(State(f): State<Fake>, Part(model): Part<String>, h: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    keyed(&h, "x-key", "");
    f.log("flux", &b);
    let link = if model == "kotu" { "https://kotu.example/is".into() } else { f.at(if model.contains("video") { "/flux/is/video" } else { "/flux/is/gorsel" }) };
    Json(json!({"id": "1", "polling_url": link, "cost": 4}))
}
async fn flux_task(State(f): State<Fake>, Part(kind): Part<String>, h: HeaderMap) -> Json<Value> {
    keyed(&h, "x-key", "");
    Json(json!({"status": "Ready", "result": {"sample": f.at(&format!("/dosya/{kind}"))}}))
}
async fn runway(State(f): State<Fake>, h: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    keyed(&h, "authorization", "Bearer ");
    assert_eq!(h["x-runway-version"], "2024-11-06");
    f.log("runway", &b);
    f.hold().await;
    Json(json!({"id": "is-1"}))
}
/// Dosya sunucusuna anahtar gitmez.
async fn file(State(f): State<Fake>, Part(kind): Part<String>, h: HeaderMap) -> Bytes {
    assert!(!h.values().any(|v| v.to_str().is_ok_and(|v| v.contains(KEY))), "anahtar dosya sunucusuna gitti");
    if kind == "video" { f.video } else { f.image }
}

fn server(rt: &tokio::runtime::Runtime, f: &Fake) -> String {
    let app = Router::new()
        .route("/elevenlabs/v1/text-to-speech/{voice}/with-timestamps", post(speech))
        .route("/elevenlabs/v2/voices", get(async || Json(json!({"has_more": false, "voices": [{"voice_id": "a1", "name": "Alice", "labels": {}}, {"voice_id": "t1", "name": "Tuna", "labels": {}, "verified_languages": [{"language": "tr"}], "preview_url": "https://ornek.org/t.mp3"}]}))))
        .route("/openai/v1/images/generations", post(openai))
        .route("/google/v1beta/interactions", post(google)).route("/google/v1beta/files/{id}", get(google_file))
        .route("/flux/v1/{model}", post(flux)).route("/flux/is/{kind}", get(flux_task))
        .route("/runway/v1/text_to_video", post(runway))
        .route("/runway/v1/tasks/{id}", get(async |State(f): State<Fake>| Json(json!({"status": "SUCCEEDED", "output": [f.at("/dosya/video")]}))))
        .route("/dosya/{kind}", get(file)).with_state(f.clone());
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    *f.address.lock().unwrap() = address.clone();
    rt.spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

struct Studio { api: Api }
impl Studio {
    fn post(&self, path: &str, body: Value) -> (StatusCode, Value) { self.api.call("POST", path, Some(body)) }
    fn tools(&self, body: Value) { let (s, v) = self.post("/api/settings/tools", body); assert_eq!(s, 200, "{v}"); }
    fn begin(&self, voice: &str, visual: &str, stop: &str) -> Value {
        let (s, r) = self.post("/api/runs", json!({"flow_id": 2, "topics": "Tohum", "config": {"voice": voice, "visual": {"kind": visual}, "target": 15, "stop_after": stop}}));
        assert_eq!(s, 201, "{r}");
        self.wait(r[0]["id"].as_i64().unwrap())
    }
    fn wait(&self, id: i64) -> Value {
        let end = Instant::now() + Duration::from_secs(90);
        loop {
            let r = self.api.get(&format!("/api/runs/{id}"));
            if r["status"] != "suruyor" { return r; }
            assert!(Instant::now() < end, "Üretim bitmedi: {r}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    fn act(&self, r: &Value, path: &str, choice: Value) -> Value {
        let (s, v) = self.post(&format!("/api/runs/{}{path}", r["id"]), json!({"version": r["version"], "choice": choice}));
        assert_eq!(s, 200, "{v}");
        self.wait(r["id"].as_i64().unwrap())
    }
    fn plan(&self, r: &Value) -> Value { self.api.get(&format!("/api/projects/{}", r["project_id"])) }
    fn clear(&self, r: &Value) {
        db::execute("DELETE FROM projects WHERE id=$1", &[&r["project_id"].as_i64()]).unwrap();
        db::execute("DELETE FROM runs WHERE id=$1", &[&r["id"].as_i64()]).unwrap();
    }
}
fn at<'a>(r: &'a Value, step: &str) -> &'a Value { r["steps"].as_array().unwrap().iter().find(|s| s["step"] == step).map_or(&Value::Null, |s| &s["output"]) }
fn place(r: &Value) -> (&str, &str) { (r["status"].as_str().unwrap(), r["step"].as_str().unwrap()) }
fn scenes(p: &Value) -> &Vec<Value> { p["plan"]["scenes"].as_array().unwrap() }

#[test]
fn paid_tools() {
    local_ffmpeg();
    let home = tempfile::tempdir().unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    std::fs::write(home.path().join(".env"), std::fs::read_to_string(real.join(".env")).unwrap_or_default().lines().filter(|l| l.starts_with("POSTGRES_") || l.starts_with("REDIS")).collect::<Vec<_>>().join("\n")).unwrap();
    let fake = real.join("target/debug/examples").join(if cfg!(windows) { "sahte_claude.exe" } else { "sahte_claude" });
    assert!(fake.is_file(), "Önce cargo build --examples çalıştırın.");
    let make_file = |args: &[&str], name: &str| { let path = home.path().join(name); make(args, &path); Bytes::from(std::fs::read(path).unwrap()) };
    let f = Fake { image: make_file(&["-f", "lavfi", "-i", "color=c=teal:s=272x480", "-frames:v", "1"], "g.jpg"),
        video: make_file(&["-f", "lavfi", "-i", "testsrc=s=272x480:d=3:r=24", "-pix_fmt", "yuv420p"], "v.mp4"),
        sound: make_file(&["-f", "lavfi", "-i", "sine=f=330:d=16"], "s.mp3"), ..Default::default() };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let address = server(&rt, &f);
    unsafe {
        std::env::set_var("STUDIO_ROOT", home.path());
        std::env::set_var("CLAUDE_CLI", &fake);
        std::env::set_var("SAHTE_KOMUT", home.path().join("komut.txt"));
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::set_var("TOOL_TEST_ADDRESS", &address);
    }
    let scratch = Scratch::new();
    let s = Studio { api: Api { rt, folder: scratch.folder.path().join("Dersler") } };
    std::fs::create_dir(&s.api.folder).unwrap();
    make(&["-f", "lavfi", "-i", "sine=f=220:d=20"], &s.api.folder.join("tohum dersi.mp3"));
    s.api.write(&[]);
    db::init().unwrap();
    ai::init().unwrap();
    flows::init().unwrap();
    http::handlers();
    let threads = jobs::start().unwrap();
    assert_eq!(s.api.job("/api/import", json!({"folder": s.api.folder.to_string_lossy()}), 60)["result"]["added"], 1);

    #[allow(clippy::type_complexity)]
    let parts: [(&str, fn(&Studio, &Fake)); 6] = [("ayarlar", settings), ("ses ve görsel", narrated), ("özgün ses", original), ("yarım kalan ödeme", unpaid), ("geri çevrilen tarif", refused), ("video servisleri", videos)];
    for (name, part) in parts {
        let began = Instant::now();
        f.next("");
        f.calls.lock().unwrap().clear();
        part(&s, &f);
        println!("{name}: {:.1} sn", began.elapsed().as_secs_f64());
    }
    jobs::stop(threads);
}

/// Araç seçilmeden akış başlamaz; anahtar hiçbir yanıtta görünmez.
fn settings(s: &Studio, f: &Fake) {
    let start = |voice: &str, kind: &str| s.post("/api/runs", json!({"flow_id": 2, "topics": "Tohum", "config": {"voice": voice, "visual": {"kind": kind}}}));
    for (voice, kind) in [("yapay", "sade"), ("", "gorsel"), ("", "video")] {
        let (code, e) = start(voice, kind);
        assert!(code.is_client_error() && e["detail"].as_str().unwrap().contains("Üretim araçları"), "{e}");
    }
    assert!(start("baska", "sade").0.is_client_error());
    assert!(s.api.call("GET", "/api/settings/voices", None).0.is_client_error());
    for name in ["ELEVENLABS", "OPENAI", "GOOGLE", "FLUX", "RUNWAY"] { assert_eq!(s.post("/api/settings/key", json!({"name": format!("TOOL_KEY_{name}"), "value": KEY})).0, 200); }
    assert!(s.post("/api/settings/key", json!({"name": "TOOL_KEY_BASKA", "value": KEY})).0.is_client_error());
    assert!(s.post("/api/settings/key", json!({"name": "TOOL_TEST_ADDRESS", "value": "http://127.0.0.1"})).0.is_client_error());
    let voices = s.api.get("/api/settings/voices");
    assert_eq!((voices[0]["name"].as_str(), voices[0]["turkish"].as_bool(), voices[1]["preview"].is_null()), (Some("Tuna"), Some(true), true), "{voices}");
    let (code, e) = start("yapay", "sade");
    assert!(code.is_client_error() && e["detail"].as_str().unwrap().contains("ses seçin"), "{e}");
    for bad in [json!({"ses": {"tool": "openai"}}), json!({"gorsel": {"tool": "runway"}}), json!({"video": {"tool": "yok"}}), json!({"ses": {"voice": "../../x"}}), json!({"gorsel": {"model": "a/b"}})] {
        assert!(s.post("/api/settings/tools", bad.clone()).0.is_client_error(), "{bad}");
    }
    s.tools(json!({"ses": {"voice": "t1", "voice_name": "Tuna"}}));
    let view = s.api.get("/api/settings");
    assert!(!view.to_string().contains(KEY), "anahtar sızdı");
    assert_eq!((view["tools"][0]["ready"].as_bool(), view["tools"][0]["voice_name"].as_str(), view["tools"][1]["tool"].as_str()), (Some(true), Some("Tuna"), Some("openai")), "{view}");
    assert!(f.paid().is_empty());
}

/// Tam otomatik akış da ücretli işten önce durur; altyazı sözle aynı kalır, zamanlar yeni sese geçer.
fn narrated(s: &Studio, f: &Fake) {
    let r = s.begin("yapay", "gorsel", "");
    let o = at(&r, "ses");
    assert_eq!((place(&r), &o["ask_paid"], o["voice_name"].as_str()), (("onay", "ses"), &json!(true), Some("Tuna")), "{r}");
    let before = s.plan(&r);
    assert_eq!(o["letters"], LINES.map(|l| l.2).join(" ").chars().count());
    assert!(f.paid().is_empty(), "izinsiz istek gitti");
    let r = s.act(&r, "/steps/ses/approve", json!({}));
    assert_eq!((place(&r), f.paid().len()), (("onay", "goruntu"), 1), "{r}");
    assert_eq!((&f.paid()[0].1["model_id"], &f.paid()[0].1["language_code"]), (&json!("eleven_v4"), &json!("tr")));
    let p = s.plan(&r);
    assert!((p["duration"].as_f64().unwrap() - 16.35).abs() < 0.2, "{p}");
    let said = |p: &Value| scenes(p).iter().map(|x| x["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(said(&p), said(&before), "altyazı değişmemeli");
    let letters = scenes(&p)[0]["text"].as_str().unwrap().chars().count() as f64 + 1.0;
    let whole = LINES.map(|l| l.2).join(" ").chars().count() as f64;
    assert!((scenes(&p)[1]["start_sec"].as_f64().unwrap() - letters / whole * 16.0).abs() < 0.01 && scenes(&p)[1]["estimated"] == false, "{p}");
    let count = at(&r, "goruntu")["picks"].as_array().unwrap().len();
    f.peak();
    let r = s.act(&r, "/steps/goruntu/approve", json!({"skip": [1]}));
    assert_eq!(f.peak(), (count - 1).min(4), "fotoğraflar eş zamanlı istenmeli");
    assert_eq!((r["status"].as_str(), f.paid().len()), (Some("bitti"), count), "{r}");
    let p = s.plan(&r);
    assert!(scenes(&p)[..2].iter().all(|x| x["asset_id"].is_null()) && scenes(&p)[2..].iter().all(|x| x["asset_id"].is_i64()), "{p}");
    let end = at(&r, "teslim");
    assert!((end["duration"].as_f64().unwrap() - 16.35).abs() < 0.3, "{end}");
    assert!(end["description"].as_str().unwrap().contains("Yapay zekâ ile üretildi: seslendirme (ElevenLabs, Tuna); görüntüler (OpenAI)"), "{end}");
    assert!(s.api.call("GET", &format!("/api/projects/{}/share", r["project_id"]), None).0.is_client_error());
    let voice = p["plan"]["voice"]["asset_id"].as_i64().unwrap();
    assert!(s.api.call("DELETE", &format!("/api/assets/{voice}"), None).0.is_client_error(), "kullanılan ses silinmemeli");
    // Düzenleyiciden kayıt sesi değiştiremez; özgün sese dönünce eski zamanlar geri gelir.
    let mut forged = p.clone();
    forged["plan"]["voice"]["duration"] = json!(99);
    let (code, kept) = s.api.save(&forged, None);
    assert_eq!((code.as_u16(), &kept["duration"]), (200, &p["duration"]), "{kept}");
    let (code, back) = s.api.call("DELETE", &format!("/api/projects/{}/voice", r["project_id"]), None);
    assert_eq!((code.as_u16(), &back["duration"], &back["plan"]["voice"]), (200, &before["duration"], &Value::Null));
    for (a, b) in scenes(&back).iter().zip(scenes(&before)) { assert_eq!((&a["start_sec"], &a["end_sec"], &a["estimated"]), (&b["start_sec"], &b["end_sec"], &b["estimated"])); }
    s.clear(&r);
}

/// Kullanıcı istemezse ücret ödenmeden özgün sesle sürer; servis zaman vermezse sınırlar tahmini işaretlenir.
fn original(s: &Studio, f: &Fake) {
    let r = s.begin("yapay", "sade", "goruntu");
    let r = s.act(&r, "/steps/ses/approve", json!({"original": true}));
    assert_eq!((r["status"].as_str(), at(&r, "ses")["kind"].as_str(), f.paid().len()), (Some("bitti"), Some("ozgun"), 0), "{r}");
    s.clear(&r);
    s.tools(json!({"ses": {"voice": "zamansiz", "voice_name": "Zamansız", "model": "eleven_multilingual_v2"}}));
    let r = s.begin("yapay", "sade", "goruntu");
    let r = s.act(&r, "/steps/ses/approve", json!({}));
    assert_eq!((r["status"].as_str(), at(&r, "ses")["estimated"].as_u64().is_some_and(|n| n > 0)), (Some("bitti"), true), "{r}");
    assert!(f.paid()[0].1["language_code"].is_null());
    s.clear(&r);
}

/// Bakiye bitince durur; sürdürünce ödenmiş görsel yeniden üretilmez. Hata iletisinde anahtar yoktur.
fn unpaid(s: &Studio, f: &Fake) {
    f.next("bakiye");
    let r = s.begin("", "gorsel", "goruntu");
    let count = at(&r, "goruntu")["picks"].as_array().unwrap().len();
    let r = s.act(&r, "/steps/goruntu/approve", json!({}));
    assert!(place(&r) == ("durdu", "goruntu") && r["message"].as_str().unwrap().contains("bakiye") && !r.to_string().contains(KEY), "{r}");
    // Yoldaki istekler beklenir ve ödenenler saklanır; sürdürünce yalnız eksikler istenir.
    let first = f.paid().len();
    let paid = first - first / 2;
    assert!(first >= 2 && first <= count, "{first}");
    f.next("");
    let r = s.act(&r, "/resume", json!({}));
    assert_eq!((r["status"].as_str(), f.paid().len()), (Some("bitti"), first + count - paid), "{r}");
    s.clear(&r);
}

fn refused(s: &Studio, f: &Fake) {
    f.next("red");
    let r = s.begin("", "gorsel", "goruntu");
    let r = s.act(&r, "/steps/goruntu/approve", json!({}));
    let o = at(&r, "goruntu");
    assert_eq!((place(&r), o["refused"].as_array().map(Vec::len)), (("onay", "goruntu"), Some(1)), "{r}");
    assert!(scenes(&s.plan(&r))[2]["asset_id"].is_null());
    let r = s.act(&r, "/steps/goruntu/approve", json!({}));
    assert_eq!(r["status"], "bitti", "{r}");
    s.clear(&r);
}

/// Üç video servisi ve FLUX, Google görselleri; süre servisin sınırına uyar, yabancı adrese anahtar gitmez.
fn videos(s: &Studio, f: &Fake) {
    for (kind, tool, low) in [("video", "google", 3), ("video", "flux", 5), ("video", "runway", 2), ("gorsel", "flux", 0), ("gorsel", "google", 0)] {
        f.calls.lock().unwrap().clear();
        f.peak();
        s.tools(json!({kind: {"tool": tool}}));
        let r = s.begin("", kind, "goruntu");
        assert_eq!((place(&r), at(&r, "goruntu")["tool"].as_str(), f.paid().len()), (("onay", "goruntu"), Some(tool), 0), "{r}");
        let r = s.act(&r, "/steps/goruntu/approve", json!({}));
        assert_eq!(r["status"], "bitti", "{tool}: {r}");
        assert!(scenes(&s.plan(&r)).iter().all(|x| x["asset_id"].is_i64()));
        let calls = f.paid();
        if tool == "runway" { assert_eq!(f.peak(), 1, "videolar sırayla üretilmeli"); }
        assert!(calls.iter().all(|c| c.0 == tool));
        if kind == "video" {
            let asked = calls.iter().map(|c| c.1["duration"].as_i64().or_else(|| c.1["response_format"]["duration"].as_str()?.trim_end_matches('s').parse().ok()).unwrap()).collect::<Vec<_>>();
            assert!(asked.iter().all(|d| *d >= low), "{tool}: {asked:?}");
        }
        s.clear(&r);
    }
    s.tools(json!({"gorsel": {"tool": "flux", "model": "kotu"}}));
    let r = s.begin("", "gorsel", "goruntu");
    let r = s.act(&r, "/steps/goruntu/approve", json!({}));
    assert!(r["status"] == "durdu" && r["message"].as_str().unwrap().contains("beklenmeyen bir adres"), "{r}");
    s.clear(&r);
}
