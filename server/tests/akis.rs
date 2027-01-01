//! Akışların uçtan uca testi: sahte CLI ve sahte HTTP servisiyle, geçici veritabanı ve geçici .env üzerinde.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router, routing::{get, post}};
use serde_json::{Value, json};
use studio::modules::{ai, animate, stock, styles, flows, jobs};
use studio::{db, http};

mod ortak;
#[path = "ortak/sahte.rs"]
mod sahte;
use ortak::*;

const KEY: &str = "sk-gizli-anahtar-123456";

struct Flow<'a> { api: &'a Api, order: PathBuf }
impl Flow<'_> {
    fn next(&self, modes: &[&str]) { std::fs::write(&self.order, modes.join("\n")).unwrap(); }
    fn start(&self, topics: &str, config: Value) -> Vec<i64> {
        let (s, r) = self.api.call("POST", "/api/runs", Some(json!({"flow_id": 2, "topics": topics, "config": config})));
        assert_eq!(s, 201, "{r}");
        r.as_array().unwrap().iter().map(|r| r["id"].as_i64().unwrap()).collect()
    }
    fn view(&self, id: i64) -> Value { self.api.get(&format!("/api/runs/{id}")) }
    /// Üretim durana kadar bekler.
    fn wait(&self, id: i64) -> Value {
        let end = Instant::now() + Duration::from_secs(90);
        loop {
            let r = self.view(id);
            if r["status"] != "suruyor" { return r; }
            assert!(Instant::now() < end, "Üretim bitmedi: {r}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    fn act(&self, r: &Value, path: &str, choice: Value) -> Value {
        let (s, v) = self.api.call("POST", &format!("/api/runs/{}{path}", r["id"]), Some(json!({"version": r["version"], "choice": choice, "note": "daha sade"})));
        assert_eq!(s, 200, "{v}");
        self.wait(r["id"].as_i64().unwrap())
    }
    /// Üretimi ve projesini siler; aynı kesit yeniden seçilebilsin.
    fn clear(&self, r: &Value) {
        if let Some(p) = r["project_id"].as_i64() { db::execute("DELETE FROM projects WHERE id=$1", &[&p]).unwrap(); }
        db::execute("DELETE FROM runs WHERE id=$1", &[&r["id"].as_i64()]).unwrap();
    }
}
fn step<'a>(r: &'a Value, name: &str) -> &'a Value { r["steps"].as_array().unwrap().iter().find(|s| s["step"] == name).unwrap_or(&Value::Null) }
fn config(gates: &[&str], stop: &str) -> Value {
    let steps: serde_json::Map<_, _> = gates.iter().map(|g| (g.to_string(), json!({"gate": true}))).collect();
    json!({"steps": steps, "target": 15, "stop_after": stop, "visual": {"kind": "sade"}})
}

/// Ollama, OpenAI uyumlu ve Claude protokollerini konuşan sunucu.
fn server(rt: &tokio::runtime::Runtime) -> String {
    let claude = async |h: HeaderMap, Json(b): Json<Value>| -> Response {
        assert_eq!(h["authorization"], format!("Bearer {KEY}"));
        let user = b["messages"][0]["content"].to_string();
        let user = serde_json::from_str::<Value>(&user).ok().and_then(|v| v[0]["text"].as_str().map(str::to_string)).unwrap_or(user);
        let text = sahte::answer(&user, &b["output_config"]["format"]["schema"], "").to_string();
        let events = [
            json!({"type": "message_start", "message": {"id": "msg_1", "type": "message", "role": "assistant", "model": b["model"], "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 1000, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn", "stop_sequence": null}, "usage": {"output_tokens": 500}}),
            json!({"type": "message_stop"}),
        ];
        let body: String = events.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect();
        ([("content-type", "text/event-stream")], body).into_response()
    };
    let openai = async |h: HeaderMap, Json(b): Json<Value>| -> Response {
        if b["model"] == "kizgin" { return (axum::http::StatusCode::BAD_REQUEST, Json(json!({"error": {"message": format!("bad {:?}", h.get("authorization"))}}))).into_response(); }
        let text = sahte::answer(b["messages"][1]["content"].as_str().unwrap(), &b["response_format"]["json_schema"]["schema"], "").to_string();
        Json(json!({"model": "acik-model", "choices": [{"finish_reason": "stop", "message": {"content": text}}], "usage": {"prompt_tokens": 10, "completion_tokens": 5}})).into_response()
    };
    let app = Router::new()
        .route("/api/chat", post(async |Json(b): Json<Value>| Json(json!({"message": {"content": sahte::answer(b["messages"][1]["content"].as_str().unwrap(), &b["format"], "").to_string()}, "prompt_eval_count": 7, "eval_count": 3}))))
        .route("/api/tags", get(async || Json(json!({"models": [{"name": "kucuk:4b"}]}))))
        .route("/v1/chat/completions", post(openai))
        .route("/v1/messages", post(claude));
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    rt.spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

#[test]
fn flows_end_to_end() {
    local_ffmpeg();
    let home = tempfile::tempdir().unwrap();
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // Ayrı kök: anahtar ve seed yazan testler gerçek .env ve depoya dokunmaz.
    std::fs::write(home.path().join(".env"), std::fs::read_to_string(real.join(".env")).unwrap_or_default().lines().filter(|l| l.starts_with("POSTGRES_") || l.starts_with("REDIS")).collect::<Vec<_>>().join("\n")).unwrap();
    let order = home.path().join("komut.txt");
    let fake = real.join("target/debug/examples").join(if cfg!(windows) { "sahte_claude.exe" } else { "sahte_claude" });
    assert!(fake.is_file(), "Önce cargo build --examples çalıştırın.");
    unsafe {
        std::env::set_var("STUDIO_ROOT", home.path());
        for name in ["CLAUDE_CLI", "CODEX_CLI", "OPENCODE_CLI"] { std::env::set_var(name, &fake); }
        std::env::set_var("CODEX_API_KEY", "cli-bunu-gormemeli");
        std::env::set_var("SAHTE_KOMUT", &order);
        std::env::set_var("ANTHROPIC_API_KEY", "cli-bunu-gormemeli");
    }
    let scratch = Scratch::new();
    let api = Api { rt: tokio::runtime::Runtime::new().unwrap(), folder: scratch.folder.path().join("Dersler") };
    std::fs::create_dir(&api.folder).unwrap();
    make(&["-f", "lavfi", "-i", "sine=f=220:d=20"], &api.folder.join("tohum dersi.mp3"));
    api.write(&[]);
    db::init().unwrap();
    ai::init().unwrap();
    flows::init().unwrap();
    http::handlers();
    jobs::handler("deneme-film", "cizim", pretend);
    let threads = jobs::start().unwrap();
    assert_eq!(api.job("/api/import", json!({"folder": api.folder.to_string_lossy()}), 60)["result"]["added"], 1);
    let address = server(&api.rt);
    let f = Flow { api: &api, order };

    #[allow(clippy::type_complexity)]
    let parts: [(&str, fn(&Flow, &str)); 13] = [("yarı otomatik", gated), ("stil değiştirme", restyle), ("eş zamanlı filmler", together), ("3B sahneler", solid), ("indirme izni", permission), ("uydurma kesit", invented), ("sınır ve sürdürme", limit), ("iptal", cancelled), ("ikinci göz", second_eye),
        ("kapanış", restart), ("yöntemler", methods), ("anahtar", secrets), ("liste ve depo", sharing)];
    for (name, part) in parts {
        let began = Instant::now();
        f.next(&[]);
        part(&f, &address);
        println!("{name}: {:.1} sn", began.elapsed().as_secs_f64());
    }
    jobs::stop(threads);
}

/// Duraklarda onay (sade zeminde görüntü durağı atlanır); söz değişmez, eski sayfadan gelen onay reddedilir.
fn gated(f: &Flow, _: &str) {
    let id = f.start("Tohum ve sabır", config(&["kesit", "senaryo", "goruntu", "teslim"], ""))[0];
    let r = f.wait(id);
    assert_eq!((r["status"].as_str(), r["step"].as_str()), (Some("onay"), Some("kesit")), "{r}");
    assert_eq!(f.api.get("/api/runs")["waiting"], 1);
    let (old, r) = (r.clone(), f.act(&r, "/steps/kesit/approve", json!({"choice": 0})));
    assert_eq!(r["step"], "senaryo", "{r}");
    assert_eq!(f.api.call("POST", &format!("/api/runs/{id}/steps/kesit/approve"), Some(json!({"version": old["version"], "choice": {}}))).0, 409);
    let r = f.act(&r, "/steps/kesit/redo", json!({}));
    assert_eq!((r["step"].as_str(), step(&r, "kesit")["attempt"].as_i64(), step(&r, "senaryo")), (Some("kesit"), Some(2), &Value::Null), "sonraki adım geçersiz olmalı: {r}");
    let r = f.act(&r, "/steps/kesit/approve", json!({"choice": 0}));
    let r = f.act(&r, "/steps/senaryo/approve", json!({"title": "Yeni başlık", "ideas": {"1": "Pencere önünde biri"}}));
    assert_eq!((r["step"].as_str(), &step(&r, "kontrol")["output"]["ok"]), (Some("teslim"), &json!(true)), "{r}");
    assert_eq!((r["status"].as_str(), step(&r, "goruntu")["status"].as_str()), (Some("onay"), Some("bitti")), "sade zemin onay istememeli: {r}");
    let p = f.api.get(&format!("/api/projects/{}", r["project_id"]));
    assert_eq!((&p["title"], &p["plan"]["scenes"][0]["visual"]), (&json!("Yeni başlık"), &json!("Pencere önünde biri")));
    let said = p["plan"]["scenes"].as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap()).collect::<Vec<_>>().join(" ");
    assert_eq!(said, LINES.map(|l| l.2).join(" "), "altyazı özgün sözle aynı olmalı");
    assert!((step(&r, "teslim")["output"]["duration"].as_f64().unwrap() - 19.35).abs() < 0.2, "{r}");
    let r = f.act(&r, "/steps/teslim/approve", json!({}));
    assert_eq!(r["status"], "bitti");
    // Biten video yeniden üretilir; önceki sürüm kaybolmaz.
    let first = step(&r, "teslim")["output"]["file"].clone();
    let (code, bad) = f.api.call("POST", &format!("/api/runs/{id}/steps/goruntu/redo"), Some(json!({"version": r["version"], "choice": {"visual": {"kind": "olmayan"}}})));
    assert!(code.is_client_error(), "{bad}");
    let r = f.act(&r, "/steps/goruntu/redo", json!({"visual": {"kind": "sade"}, "fresh": true}));
    assert_eq!((r["status"].as_str(), r["step"].as_str()), (Some("onay"), Some("teslim")), "{r}");
    let names: Vec<&Value> = r["films"].as_array().unwrap().iter().map(|x| &x["file"]).collect();
    assert_eq!(names.len(), 2, "{r}");
    assert_eq!((names[0], names[1]), (&step(&r, "teslim")["output"]["file"], &first));
    assert_eq!(f.api.get("/api/projects").as_array().unwrap().iter().find(|x| x["id"] == r["project_id"]).map(|x| (&x["film"]["file"], &x["run_id"])), Some((names[0], &json!(id))));
    let r = f.act(&r, "/steps/teslim/approve", json!({}));
    // Projesi silinmiş video yenilenirken senaryodan başlar.
    db::execute("DELETE FROM projects WHERE id=$1", &[&r["project_id"].as_i64()]).unwrap();
    let r = f.act(&f.view(id), "/steps/goruntu/redo", json!({}));
    assert_eq!((r["status"].as_str(), r["step"].as_str()), (Some("onay"), Some("senaryo")), "{r}");
    let r = f.act(&r, "/steps/senaryo/approve", json!({}));
    let r = f.act(&r, "/steps/teslim/approve", json!({}));
    // Kullanılmış yer yeniden önerilmez; tam otomatik akış da durur.
    let again = f.wait(f.start("Tohum ve sabır", config(&[], "senaryo"))[0]);
    assert_eq!(again["status"], "onay", "{again}");
    assert!(again["message"].as_str().unwrap().contains("yeni bir yer"));
    f.clear(&again);
    f.clear(&r);
}

/// Revizede stil değişince çizim baştan başlar; aynı stilde yalnız düzeltilir. Çizim kütüphanesi sahtedir.
fn restyle(f: &Flow, _: &str) {
    let library = styles::library();
    let render = library.join("core/render");
    std::fs::create_dir_all(&render).unwrap();
    for slug in ["watercolor", "impasto"] {
        std::fs::create_dir_all(library.join("styles").join(slug)).unwrap();
        std::fs::write(library.join("styles").join(slug).join("STYLE.md"), "kural").unwrap();
    }
    std::fs::write(render.join("page.mjs"), r#"import fs from 'fs'; import path from 'path';
export const closeServer = () => {};
export const openDemo = async dir => {
  const sure = JSON.parse(fs.readFileSync(path.join(dir, 'veri.js'), 'utf8').replace(/^window.FILM = |;\s*$/g, '')).sure;
  const shot = async o => { if (o?.path) fs.writeFileSync(o.path, 'x'); return Buffer.from('x'); };
  const olcum = { ort: 50, sapma: 30, sahne: 5, bant: 1, g: [0] };
  const page = { evaluate: async (_, t) => t === undefined ? sure : [], screenshot: shot };
  const sade = { evaluate: async (_, a) => typeof a === 'string' ? olcum : undefined, locator: () => ({ screenshot: shot }) };
  return { page, browser: { newPage: async () => sade, close: async () => {} } };
};"#).unwrap();
    make(&["-f", "lavfi", "-i", "color=c=teal:s=270x480:r=30:d=20", "-pix_fmt", "yuv420p"], &library.join("film.mp4"));
    std::fs::write(render.join("video.mjs"), "import fs from 'fs'; fs.copyFileSync('film.mp4', process.argv[process.argv.indexOf('--out') + 1]);").unwrap();
    std::fs::write(library.join(".studyo-kurulum"), styles::COMMIT).unwrap();
    // Kütüphane kurulu ama tarayıcı yok: film kodlanmadan kurulur.
    let cli = library.join("node_modules/playwright-core");
    std::fs::create_dir_all(&cli).unwrap();
    std::fs::write(cli.join("cli.js"), "const fs = require('fs'), d = process.env.PLAYWRIGHT_BROWSERS_PATH + '/chromium_headless_shell-1'; fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(d + '/INSTALLATION_COMPLETE', '');").unwrap();

    // Stil boş: önerilenlerden ilki kendiliğinden seçilir. Yeni stilin ilk filmi onay ister.
    let mut wish = config(&[], "");
    wish["visual"] = json!({"kind": "animasyon", "style": ""});
    let r = f.wait(f.start("Tohum", wish)[0]);
    let id = r["id"].as_i64().unwrap();
    let state = |r: &Value| (r["status"].as_str().unwrap().to_string(), step(r, "goruntu")["output"]["style"].as_str().unwrap_or("").to_string());
    let code = || std::fs::read_to_string(animate::folder(id).join("film.js")).unwrap();
    assert_eq!(state(&r), ("onay".into(), "watercolor".into()), "{r}");
    assert!(!styles::kit("watercolor").is_file(), "onaysız film hazır parça bırakmamalı");
    let r = f.act(&r, "/steps/goruntu/approve", json!({}));
    assert_eq!(r["status"], "bitti", "{r}");
    let kit = || std::fs::read_to_string(styles::kit("watercolor")).unwrap();
    assert!(kit().starts_with("// yeni parça"));
    std::fs::write(styles::kit("watercolor"), kit().replace("// çizim", "// saklanan")).unwrap();
    // Stil seçilmeden revize: aynı stil, yalnız düzeltme.
    let r = f.act(&r, "/steps/goruntu/redo", json!({}));
    assert_eq!((state(&r), &r["config"]["visual"]["style"]), (("bitti".into(), "watercolor".into()), &json!("watercolor")), "{r}");
    assert!(code().starts_with("// düzeltildi"), "aynı stil baştan çizilmemeli");
    // Yeni stil: eski kod kullanılmaz.
    let r = f.act(&r, "/steps/goruntu/redo", json!({"visual": {"kind": "animasyon", "style": "impasto"}}));
    assert_eq!(state(&r), ("onay".into(), "impasto".into()), "{r}");
    assert!(code().starts_with("// baştan"), "yeni stil baştan çizilmeli");
    let r = f.act(&r, "/steps/goruntu/approve", json!({}));
    // Eski stile aynı notla dönüş de yeni film üretir; önceki sürümler kalır.
    let r = f.act(&r, "/steps/goruntu/redo", json!({"visual": {"kind": "animasyon", "style": "watercolor"}}));
    assert_eq!(state(&r), ("bitti".into(), "watercolor".into()), "{r}");
    assert!(code().starts_with("// baştan"));
    // Hazır parçalar yeniden yazdırılmaz, olduğu gibi kullanılır.
    assert_eq!(std::fs::read_to_string(animate::folder(id).join("parcalar.js")).unwrap(), kit());
    assert_eq!(r["films"].as_array().unwrap().len(), 4, "{r}");
    let films = db::one("SELECT count(DISTINCT asset_id)::int AS n FROM films WHERE run_id=$1", &[&id]).unwrap().unwrap();
    assert_eq!(films["n"], 4, "her sürüm kendi filmini kullanmalı");
    assert!(library.join(".tarayici/chromium_headless_shell-1/INSTALLATION_COMPLETE").is_file(), "eksik tarayıcı kurulmalı");
    f.clear(&r);
    // Parçaları ayrılmamış eski film: örnek verilir, yeni film parçaları ayırır ve onay istemez.
    std::fs::write(styles::old_kit("watercolor"), "// eski film").unwrap();
    std::fs::remove_file(styles::kit("watercolor")).unwrap();
    let mut wish = config(&[], "");
    wish["visual"] = json!({"kind": "animasyon", "style": "watercolor"});
    let r = f.wait(f.start("Tohum", wish)[0]);
    assert_eq!(r["status"], "bitti", "{r}");
    assert!(kit().contains("// çizim"));
    f.clear(&r);
    // Çizim aracı bozuksa yapay zekâya kod düzelttirilmez.
    std::fs::write(render.join("page.mjs"), "export const closeServer = () => {}; export const openDemo = async () => { console.error('the headless browser for playwright-core 1 is not installed.'); process.exit(1); };").unwrap();
    let mut wish = config(&[], "");
    wish["visual"] = json!({"kind": "animasyon", "style": "watercolor"});
    let r = f.wait(f.start("Tohum", wish)[0]);
    assert_eq!(r["status"], "durdu", "{r}");
    assert!(r["message"].as_str().unwrap().contains("sorun film kodunda değil"), "{r}");
    assert!(std::fs::read_to_string(animate::folder(r["id"].as_i64().unwrap()).join("film.js")).unwrap().starts_with("// baştan"), "kod düzelttirilmemeli");
    f.clear(&r);
    std::fs::remove_dir_all(&library).unwrap();
}

/// Hazır klipler Blender olmadan çalışır; uygun sahne azsa tam otomatik akış da durup sorar; Blender yokken özel çizim başlamaz.
fn solid(f: &Flow, _: &str) {
    let clips = studio::config::ROOT.join("server/kits/blender/klipler");
    std::fs::create_dir_all(&clips).unwrap();
    for (name, color) in [("tohum", "green"), ("yagmur", "blue"), ("deniz", "navy"), ("agac", "olive")] { make(&["-f", "lavfi", "-i", &format!("color=c={color}:s=270x480:r=30:d=12"), "-pix_fmt", "yuv420p"], &clips.join(format!("{name}.mp4"))); }
    let mut wish = config(&[], "");
    wish["visual"] = json!({"kind": "blender", "style": "ozel"});
    let (s, e) = f.api.call("POST", "/api/runs", Some(json!({"flow_id": 2, "topics": "Tohum", "config": wish})));
    assert!(s.is_client_error() && e["detail"].as_str().unwrap().contains("Blender kurulu değil"), "{e}");
    wish["visual"]["style"] = json!("olmayan");
    assert!(f.api.call("POST", "/api/runs", Some(json!({"flow_id": 2, "topics": "Tohum", "config": wish}))).0.is_client_error());
    wish["visual"]["style"] = json!("");
    let r = f.wait(f.start("Tohum", wish.clone())[0]);
    assert_eq!((r["status"].as_str(), &step(&r, "goruntu")["output"]["fit"]), (Some("bitti"), &json!("onerilir")), "{r}");
    let used = |r: &Value| f.api.get(&format!("/api/projects/{}", r["project_id"]))["plan"]["scenes"].as_array().unwrap().iter().map(|s| s["asset_id"].as_i64()).collect::<Vec<_>>();
    let scenes = used(&r);
    assert!(scenes.iter().all(Option::is_some) && scenes[0] != scenes[1] && scenes[0] == scenes[2], "aynı klip bir kez eklenmeli: {scenes:?}");
    f.clear(&r);
    f.next(&["", "", "", "", "uymaz"]);
    let r = f.wait(f.start("Tohum", wish)[0]);
    assert_eq!((r["status"].as_str(), r["step"].as_str(), &step(&r, "goruntu")["output"]["fit"]), (Some("onay"), Some("goruntu"), &json!("onerilmez")), "{r}");
    let r = f.act(&r, "/steps/goruntu/approve", json!({}));
    assert_eq!((r["status"].as_str(), used(&r)[0], used(&r).last().unwrap().is_some()), (Some("bitti"), None, true), "{r}");
    f.clear(&r);
    let view = f.api.get("/api/blender");
    assert_eq!((&view["installed"], view["scenes"].as_array().unwrap().len()), (&json!(false), 12));
    assert!(f.api.call("GET", "/api/blender/..%2f..%2fkomut/clip", None).0.is_client_error());
}

static CODING: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static DRAWING: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
/// Kodlama ve çizim yerine bekler; aynı anda kaç işin sürdüğünü ve en yüksek sayıyı tutar.
fn pretend(job: &jobs::Job) -> studio::error::Result<Value> {
    let hold = |c: &[AtomicUsize; 2], ms| { let n = c[0].fetch_add(1, SeqCst) + 1; c[1].fetch_max(n, SeqCst); std::thread::sleep(Duration::from_millis(ms)); c[0].fetch_sub(1, SeqCst); };
    hold(&CODING, 1500);
    let _turn = animate::drawing(job, 0.5)?;
    hold(&DRAWING, 150);
    Ok(Value::Null)
}

/// Seçilen sayıda film birlikte kodlanır, çizim hep tek tektir.
fn together(f: &Flow, _: &str) {
    assert_eq!(f.api.get("/api/settings")["films"], 2, "ilk değer 2 olmalı");
    for bad in [0, 5] { assert!(f.api.call("POST", "/api/settings/films", Some(json!({"films": bad}))).0.is_client_error()); }
    for want in [2usize, 1, 4] {
        assert_eq!(f.api.call("POST", "/api/settings/films", Some(json!({"films": want}))).1["films"], want);
        for c in [&CODING, &DRAWING] { c[1].store(0, SeqCst); }
        let ids: Vec<i64> = (0..if want == 1 { 2 } else { 5 }).map(|n| jobs::add("deneme-film", json!({"n": n, "want": want}), None).unwrap()["id"].as_i64().unwrap()).collect();
        let end = Instant::now() + Duration::from_secs(30);
        while !ids.iter().all(|i| jobs::get(*i).unwrap()["status"] == "done") { assert!(Instant::now() < end, "işler bitmedi"); std::thread::sleep(Duration::from_millis(50)); }
        assert_eq!((CODING[1].load(SeqCst), DRAWING[1].load(SeqCst)), (want, 1), "{want} film seçiliyken");
    }
    f.api.call("POST", "/api/settings/films", Some(json!({"films": 2})));
}

/// Doğa videoları izin verilmeden inmez; işareti kaldırılan inmez; izin kalıcı olunca sorulmaz.
fn permission(f: &Flow, _: &str) {
    let item = |id: &str| json!({"provider_id": id, "kind": "image", "title": format!("yağmur {id}"), "author": "Deneme", "page_url": "https://commons.wikimedia.org/x", "credit": format!("{id} / Wikimedia Commons / CC0"), "license": "CC0", "license_url": "", "download": "https://upload.wikimedia.org/yok.webm"});
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    // Aramalar önbellekten, dosyalar kitaplıktan gelir; test internete çıkmaz.
    for (key, value) in [("commons:kategori:rain", json!([item("a"), item("b")])), ("nasa:1:rain", json!([])), ("met:1:rain", json!([]))] {
        db::execute("INSERT INTO stock_cache VALUES($1,$2,$3)", &[&key, &value.to_string(), &now]).unwrap();
    }
    for id in ["a", "b"] {
        let path = studio::config::assets().join(format!("{id}.png"));
        make(&["-f", "lavfi", "-i", "color=c=teal:s=360x640", "-frames:v", "1"], &path);
        stock::register(&path, &stock::Asset { provider: "commons".into(), provider_id: id.into(), kind: "image".into(), credit: format!("{id} / Wikimedia Commons / CC0"), license: "CC0".into(), ..Default::default() }).unwrap();
    }
    let mut wish = config(&["goruntu"], "");
    wish["visual"]["kind"] = json!("stok");
    let key = |value: &str| f.api.call("POST", "/api/settings/key", Some(json!({"name": "WIKIMEDIA_CONTACT", "value": value}))).0;
    assert!(f.api.call("POST", "/api/runs", Some(json!({"flow_id": 2, "topics": "Tohum", "config": wish}))).0.is_client_error(), "iletişim bilgisi yokken başlamamalı");
    assert!(key("adres-degil").is_client_error());
    assert_eq!(key("deneme@example.org"), 200);
    let r = f.wait(f.start("Tohum", wish.clone())[0]);
    let o = &step(&r, "goruntu")["output"];
    assert_eq!((r["status"].as_str(), &o["ask_download"], o["picks"].as_array().map(Vec::len)), (Some("onay"), &json!(true), Some(2)), "{r}");
    assert_eq!((&o["picks"][0]["license"], &o["picks"][0]["query"], &o["picks"][0]["provider_name"]), (&json!("CC0"), &json!("rain"), &json!("Wikimedia · doğa")));
    let used = |r: &Value| f.api.get(&format!("/api/projects/{}", r["project_id"]))["plan"]["scenes"].as_array().unwrap().iter().map(|s| s["asset_id"].is_i64()).collect::<Vec<_>>();
    assert!(!used(&r).contains(&true), "izinsiz video yerleşmemeli");
    let r = f.act(&r, "/steps/goruntu/approve", json!({"skip": [1], "always": true}));
    assert_eq!(r["status"], "bitti", "{r}");
    let scenes = used(&r);
    assert!(!scenes[0] && scenes[1..].iter().all(|u| *u), "{scenes:?}");
    assert!(step(&r, "teslim")["output"]["description"].as_str().unwrap().contains("Wikimedia Commons / CC0"), "{r}");
    assert_eq!(f.api.get("/api/settings")["auto_download"], true);
    f.clear(&r);
    wish["steps"] = json!({});
    let r = f.wait(f.start("Tohum", wish)[0]);
    assert_eq!((r["status"].as_str(), used(&r).contains(&false)), (Some("bitti"), false), "{r}");
    f.clear(&r);
    assert_eq!(f.api.call("POST", "/api/settings/downloads", Some(json!({"auto": false}))).1["auto_download"], false);
}

fn invented(f: &Flow, _: &str) {
    f.next(&["", "uydurma"]);
    let r = f.wait(f.start("Tohum", config(&[], "kesit"))[0]);
    assert_eq!((r["status"].as_str(), step(&r, "kesit")["used"].as_array().unwrap().len()), (Some("bitti"), 2), "{r}");
    f.next(&["", "uydurma", "uydurma"]);
    let r = f.wait(f.start("Tohum", config(&[], "kesit"))[0]);
    assert_eq!(r["status"], "durdu", "{r}");
    let (s, e) = f.api.call("POST", "/api/runs", Some(json!({"flow_id": 2, "topics": "x", "config": {"visual": {"kind": "animasyon", "style": "olmayan-stil"}}})));
    assert!(s.is_client_error(), "{e}");
}

fn limit(f: &Flow, _: &str) {
    f.next(&["", "sinir"]);
    let r = f.wait(f.start("Tohum", config(&[], "senaryo"))[0]);
    assert_eq!((r["status"].as_str(), r["step"].as_str()), (Some("durdu"), Some("kesit")), "{r}");
    assert!(r["message"].as_str().unwrap().contains("sınırı"), "{r}");
    let r = f.act(&r, "/resume", json!({}));
    assert_eq!((r["status"].as_str(), step(&r, "konu")["attempt"].as_i64()), (Some("bitti"), Some(1)), "biten adım yinelenmemeli: {r}");
    f.clear(&r);
    f.next(&["bozuk", "bozuk"]);
    assert_eq!(f.wait(f.start("Tohum", config(&[], "konu"))[0])["status"], "durdu");
}

fn cancelled(f: &Flow, _: &str) {
    f.next(&["bekle"]);
    let id = f.start("Tohum", config(&[], "konu"))[0];
    std::thread::sleep(Duration::from_millis(500));
    let began = Instant::now();
    f.api.call("POST", &format!("/api/runs/{id}/cancel"), None);
    let r = f.wait(id);
    assert_eq!(r["status"], "iptal");
    while ["queued", "running"].contains(&f.view(id)["job"]["status"].as_str().unwrap()) { assert!(began.elapsed().as_secs() < 5, "program durmadı"); std::thread::sleep(Duration::from_millis(30)); }
    let r = f.act(&r, "/resume", json!({}));
    assert_eq!(r["status"], "bitti", "{r}");
}

fn second_eye(f: &Flow, _: &str) {
    f.next(&["", "", "", "itiraz"]);
    let r = f.wait(f.start("Tohum", config(&[], "kontrol"))[0]);
    assert_eq!((r["status"].as_str(), step(&r, "senaryo")["attempt"].as_i64()), (Some("bitti"), Some(2)), "{r}");
    f.clear(&r);
    f.next(&["", "", "", "itiraz", "", "itiraz"]);
    let r = f.wait(f.start("Tohum", config(&[], "kontrol"))[0]);
    assert_eq!(r["status"], "onay", "ikinci itirazda durmalı: {r}");
    f.clear(&r);
}

fn restart(f: &Flow, _: &str) {
    let r = f.wait(f.start("Tohum", config(&["kesit"], "senaryo"))[0]);
    let id = r["id"].as_i64().unwrap();
    db::execute("UPDATE runs SET status='suruyor' WHERE id=$1", &[&id]).unwrap();
    flows::recover().unwrap();
    let r = f.view(id);
    assert_eq!(r["status"], "durdu");
    assert_eq!(f.act(&r, "/resume", json!({}))["status"], "onay");
}

/// Dört yöntem de aynı biçimde sonuç verir; yedek ve sınır kuralları işler.
fn methods(f: &Flow, address: &str) {
    db::execute("UPDATE connections SET address=$1,model='kucuk:4b' WHERE protocol='ollama'", &[&address]).unwrap();
    // Panel uzak adreste https ister; sahte sunucu için kayıt doğrudan yazılır.
    db::execute("INSERT INTO connections(name,method,protocol,address,model) VALUES('Claude API','api','anthropic',$1,'claude-opus-5-6'),('Yerel açık','yerel','openai',$2,'acik-model')", &[&address, &format!("{address}/v1")]).unwrap();
    let id = |name: &str| db::one("SELECT id FROM connections WHERE name=$1", &[&name]).unwrap().unwrap()["id"].as_i64().unwrap();
    let (cli, ollama, claude, open) = (id("Claude CLI"), id("Ollama"), id("Claude API"), id("Yerel açık"));
    let bad = f.api.call("POST", "/api/connections", Some(json!({"name": "x", "method": "api", "protocol": "openai", "address": "http://ornek.com/v1"})));
    assert!(bad.0.is_client_error(), "http adres kabul edilmemeli");
    assert!(f.api.call("POST", "/api/connections", Some(json!({"name": "x", "method": "cli", "protocol": "calc.exe"}))).0.is_client_error());
    assert_eq!(f.api.call("POST", "/api/settings/key", Some(json!({"name": format!("AI_KEY_{claude}"), "value": KEY}))).0, 200);
    let set = |a: Value| { let (s, v) = f.api.call("PUT", "/api/settings", Some(a)); assert_eq!(s, 200, "{v}"); };
    let mut results = Vec::new();
    for (access, who) in [(json!({"method": "cli"}), "Claude CLI"), (json!({"method": "yerel", "single": ollama}), "Ollama"), (json!({"method": "yerel", "single": open}), "Yerel açık"), (json!({"method": "api"}), "Claude API")] {
        set(access);
        let r = f.wait(f.start("Tohum", config(&[], "kontrol"))[0]);
        assert_eq!((r["status"].as_str(), step(&r, "senaryo")["used"][0]["connection"].as_str()), (Some("bitti"), Some(who)), "{r}");
        results.push(json!([step(&r, "senaryo")["output"]["scenes"], step(&r, "kesit")["output"]["candidates"]]));
        f.clear(&r);
    }
    assert!(results.windows(2).all(|w| w[0] == w[1]), "yöntemler aynı sonucu vermeli");
    let spent = db::one("SELECT max(cost) AS c FROM ai_usage WHERE connection_id=$1", &[&claude]).unwrap().unwrap()["c"].as_f64().unwrap();
    assert!((spent - 0.014).abs() < 1e-9, "1000 giriş ve 500 çıkış 0,014 dolar etmeli: {spent}");

    // CLI programları: seçim, aynı sonuç, sınırda hemen durma.
    let found = f.api.get("/api/cli");
    assert!(found.as_array().unwrap().len() == 3 && found.as_array().unwrap().iter().all(|p| p["signed"] == true), "{found}");
    assert!(f.api.call("POST", "/api/cli/calc.exe", None).0.is_client_error());
    assert!(f.api.call("POST", "/api/cli/codex-cli/sil", None).0.is_client_error());
    for (program, who) in [("codex-cli", "ChatGPT (Codex CLI)"), ("opencode-cli", "OpenCode")] {
        let (s, v) = f.api.call("POST", &format!("/api/cli/{program}"), None);
        assert!(s == 200 && v["access"]["method"] == "cli", "{v}");
        let r = f.wait(f.start("Tohum", config(&[], "kontrol"))[0]);
        assert_eq!((r["status"].as_str(), step(&r, "senaryo")["used"][0]["connection"].as_str(), step(&r, "senaryo")["used"][0]["input"].as_i64()), (Some("bitti"), Some(who), Some(50)), "{r}");
        assert_eq!(json!([step(&r, "senaryo")["output"]["scenes"], step(&r, "kesit")["output"]["candidates"]]), results[0]);
        f.clear(&r);
        f.next(&["sinir"]);
        let (began, r) = (Instant::now(), f.wait(f.start("Tohum", config(&[], "konu"))[0]));
        assert!(r["status"] == "durdu" && r.to_string().contains("kullanım sınırı") && began.elapsed().as_secs() < 15, "{r}");
        f.clear(&r);
    }

    let first = |r: &Value| step(r, "konu")["used"][0]["connection"].clone();
    let many = |order: &[i64], paid: bool| set(json!({"method": "coklu", "order": order, "paid_fallback": paid}));
    let go = |modes: &[&str]| { f.next(modes); f.wait(f.start("Tohum", config(&[], "konu"))[0]) };
    many(&[cli, claude], false);
    assert_eq!(go(&["sinir"])["status"], "durdu", "izin yokken ücretli yedeğe geçmemeli");
    many(&[cli, claude], true);
    assert_eq!(first(&go(&["sinir"])), "Claude API");
    many(&[cli, ollama], false);
    assert_eq!(first(&go(&["sinir"])), "Ollama");
    db::execute("UPDATE connections SET limit_usd=0.001 WHERE id=$1", &[&claude]).unwrap();
    many(&[claude, ollama], false);
    assert_eq!(first(&go(&[])), "Ollama", "harcama sınırı çağrıdan önce denetlenmeli");
    // Ulaşılamayan sunucu yedeğe geçirir.
    db::execute("UPDATE connections SET address='http://127.0.0.1:9' WHERE id=$1", &[&open]).unwrap();
    many(&[open, ollama], false);
    assert_eq!(first(&go(&[])), "Ollama");
    // Adım başına bağlantı seçimi
    many(&[cli, ollama], false);
    let mut own = config(&[], "konu");
    own["steps"]["konu"] = json!({"connection": ollama});
    assert_eq!(first(&f.wait(f.start("Tohum", own)[0])), "Ollama");
    set(json!({"method": "cli"}));
}

/// Anahtar yanıtlarda, veritabanında ve hata iletisinde görünmez.
fn secrets(f: &Flow, address: &str) {
    let seen = |v: &Value| assert!(!v.to_string().contains(KEY), "anahtar sızdı: {v}");
    seen(&f.api.get("/api/settings"));
    seen(&f.api.get("/api/runs"));
    let env = std::path::PathBuf::from(std::env::var("STUDIO_ROOT").unwrap()).join(".env");
    assert!(std::fs::read_to_string(&env).unwrap().contains(KEY));
    assert!(f.api.call("POST", "/api/settings/key", Some(json!({"name": "POSTGRES_PASSWORD", "value": "x"}))).0.is_client_error());
    assert!(f.api.call("POST", "/api/settings/key", Some(json!({"name": "AI_KEY_1", "value": "a\nPOSTGRES_PASSWORD=x"}))).0.is_client_error());
    db::execute("INSERT INTO connections(name,method,protocol,address,model) VALUES('Kızgın','api','openai',$1,'kizgin')", &[&format!("{address}/v1")]).unwrap();
    let id = db::one("SELECT max(id) AS id FROM connections", &[]).unwrap().unwrap()["id"].as_i64().unwrap();
    f.api.call("POST", "/api/settings/key", Some(json!({"name": format!("AI_KEY_{id}"), "value": KEY})));
    let (s, e) = f.api.call("POST", &format!("/api/connections/{id}/test"), None);
    assert!(s.is_client_error() && e.to_string().contains("***"), "{e}");
    seen(&e);
    // Adres değişirse anahtar silinir, başka sunucuya gitmez.
    let (s, v) = f.api.call("PUT", &format!("/api/connections/{id}"), Some(json!({"name": "Kızgın", "method": "api", "protocol": "openai", "address": "https://baska.ornek/v1", "model": "m"})));
    assert_eq!((s.as_u16(), &v["has_key"]), (200, &json!(false)), "{v}");
}

/// Konu listesi ayıklanır; sohbet projesi sözü içermeden kaydolur ve aynen geri kurulur.
fn sharing(f: &Flow, _: &str) {
    let ids = f.start("Tohum\n\n tohum \nYaprak\nYağmur", config(&[], "konu"));
    assert_eq!(ids.len(), 3);
    for id in ids { assert_eq!(f.wait(id)["status"], "bitti"); }

    let r = f.wait(f.start("Tohum", config(&[], "senaryo"))[0]);
    let id = r["project_id"].as_i64().unwrap();
    let address = format!("/api/projects/{id}/share");
    assert!(f.api.call("GET", &address, None).0.is_client_error(), "kendi ses dosyası depoya yazılmamalı");
    let recording = db::one("SELECT recording_id FROM projects WHERE id=$1", &[&id]).unwrap().unwrap()["recording_id"].as_i64();
    db::execute("UPDATE recordings SET source='sohbet',origin='{}' WHERE id=$1", &[&recording]).unwrap();
    assert!(f.api.call("GET", &address, None).0.is_client_error(), "yerel yol depoya yazılmamalı");
    db::execute("UPDATE recordings SET path=$2 WHERE id=$1", &[&recording, &studio::media::reference("sohbet/deneme.mp3")]).unwrap();
    let content = f.api.get(&address)["content"].as_str().unwrap().to_string();
    for (_, _, said) in LINES { assert!(!content.contains(&said.chars().take(15).collect::<String>()), "sohbet sözü dosyada"); }
    let before = f.api.get(&format!("/api/projects/{id}"))["plan"]["scenes"].clone();
    let (s, v) = f.api.call("POST", &address, None);
    assert_eq!(s, 200, "{v}");
    f.clear(&r);
    let list = f.api.get("/api/shared");
    assert_eq!((list.as_array().unwrap().len(), &list[0]["project_id"]), (1, &Value::Null));
    let (s, v) = f.api.call("POST", &format!("/api/shared/{}", list[0]["file"].as_str().unwrap()), None);
    assert_eq!(s, 201, "{v}");
    assert_eq!(f.api.get(&format!("/api/projects/{}", v["id"]))["plan"]["scenes"], before, "proje aynen geri kurulmalı");
    // Sözü değiştirilmiş sohbet projesi yazılmaz.
    db::execute("UPDATE projects SET plan=replace(plan,'Bir avuç','İki avuç')", &[]).unwrap();
    assert!(f.api.call("GET", &format!("/api/projects/{}/share", v["id"]), None).0.is_client_error());
    assert!(f.api.call("POST", "/api/shared/..%2F.env", None).0.is_client_error());
}
