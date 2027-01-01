//! Uçtan uca testlerin ortak parçaları: geçici veritabanı ve HTTP istemcisi.
#![allow(dead_code)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::{Value, json};
use studio::{cache, config, ffmpeg, http};
use tower::ServiceExt;

pub const LINES: [(f64, f64, &str); 4] = [(0.0, 4.0, "Bir avuç toprağa bir tohum bıraktım."), (4.0, 8.5, "Her sabah aynı saksıya baktım."),
    (8.5, 12.0, "Bir sabah, iki küçük yaprak vardı."),
    (12.0, 19.0, "Allah'ın rahmeti yağmur gibi toprağa indi, tohum sabırla bekledi ve sonunda ışığa doğru yavaşça uzandı.")];

pub struct Scratch { pub name: String, pub folder: tempfile::TempDir }
impl Scratch {
    pub fn new() -> Self {
        let name = format!("video_ekibi_test_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
        let folder = tempfile::tempdir().unwrap();
        config::postgres(Some("postgres")).connect(postgres::NoTls).unwrap().batch_execute(&format!("CREATE DATABASE {name}")).unwrap();
        // Tek test iş parçacığı çalışırken ve ayarlar ilk kez okunmadan önce yapılır.
        unsafe {
            std::env::set_var("POSTGRES_DB", &name);
            std::env::set_var("VIDEO_DATA_DIR", folder.path().join("data"));
        }
        Scratch { name, folder }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Ok(mut r) = cache::connect() {
            let keys: Vec<String> = redis::cmd("KEYS").arg(format!("{}:*", self.name)).query(&mut r).unwrap_or_default();
            for key in keys { let _: Result<(), _> = redis::cmd("DEL").arg(key).query(&mut r); }
        }
        let _ = config::postgres(Some("postgres")).connect(postgres::NoTls).unwrap().batch_execute(&format!("DROP DATABASE {} WITH (FORCE)", self.name));
    }
}

pub struct Api { pub rt: tokio::runtime::Runtime, pub folder: PathBuf }
pub type Reply = (StatusCode, HeaderMap, Vec<u8>);
impl Api {
    pub fn send(&self, request: Request<Body>) -> Reply {
        self.rt.block_on(async {
            let r = http::router().oneshot(request).await.unwrap();
            let (status, headers) = (r.status(), r.headers().clone());
            (status, headers, axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec())
        })
    }
    pub fn call(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let request = Request::builder().method(method).uri(path).header("host", "localhost").header("content-type", "application/json");
        let (status, _, body) = self.send(request.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string()))).unwrap());
        (status, serde_json::from_slice(&body).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into())))
    }
    pub fn get(&self, path: &str) -> Value { let (s, v) = self.call("GET", path, None); assert_eq!(s, 200, "{path}: {v}"); v }
    pub fn find(&self, q: &str) -> Vec<Value> {
        let query: String = url::form_urlencoded::Serializer::new(String::new()).append_pair("q", q).finish();
        self.get(&format!("/api/search?{query}")).as_array().unwrap().clone()
    }
    pub fn job(&self, path: &str, body: Value, seconds: u64) -> Value {
        let (status, job) = self.call("POST", path, Some(body));
        assert_eq!(status, 202, "{job}");
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            let now = self.get(&format!("/api/jobs/{}", job["id"]));
            if !["queued", "running"].contains(&now["status"].as_str().unwrap()) { return now; }
            assert!(Instant::now() < end, "İş bitmedi: {now}");
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    pub fn write(&self, extra: &[(f64, f64, &str)]) {
        let rows: Vec<Value> = LINES.iter().chain(extra).map(|(a, b, t)| json!({"start": a, "end": b, "text": t})).collect();
        std::fs::write(self.folder.join("tohum dersi.json"), json!({"segments": rows}).to_string()).unwrap();
    }
    pub fn project(&self, start: f64, end: f64) -> Value {
        let id = &self.get("/api/recordings")[0]["id"];
        let (status, p) = self.call("POST", "/api/projects", Some(json!({"recording_id": id, "start": start, "end": end})));
        assert_eq!(status, 201, "{p}");
        p
    }
    pub fn save(&self, p: &Value, title: Option<&str>) -> (StatusCode, Value) {
        let mut body: Value = ["version", "title", "start", "end", "plan"].iter().map(|k| (k.to_string(), p[*k].clone())).collect::<serde_json::Map<_, _>>().into();
        if let Some(t) = title { body["title"] = json!(t); }
        self.call("PUT", &format!("/api/projects/{}", p["id"]), Some(body))
    }
    pub fn upload(&self, path: &Path) -> (StatusCode, Value) { self.upload_to(path, "") }
    pub fn upload_to(&self, path: &Path, folder: &str) -> (StatusCode, Value) {
        let mut body = Vec::new();
        for (k, v) in [("source", "Test"), ("license", "CC0"), ("folder_id", folder)] { write!(body, "--sinir\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").unwrap(); }
        write!(body, "--sinir\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\n\r\n", path.file_name().unwrap().to_string_lossy()).unwrap();
        body.extend(std::fs::read(path).unwrap());
        body.extend(b"\r\n--sinir--\r\n");
        let (status, _, reply) = self.send(Request::post("/api/assets").header("host", "localhost").header("content-type", "multipart/form-data; boundary=sinir").body(Body::from(body)).unwrap());
        (status, serde_json::from_slice(&reply).unwrap())
    }
}

pub fn make(args: &[&str], out: &Path) {
    assert!(ffmpeg::command(&*ffmpeg::EXE).args(["-loglevel", "error", "-y"]).args(args).arg(out).status().unwrap().success());
}

/// Testte indirilmiş FFmpeg varsa onu kullanır.
pub fn local_ffmpeg() {
    let copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../work/studio/araclar/ffmpeg.exe");
    if std::env::var("VIDEO_FFMPEG").is_err() && copy.is_file() { unsafe { std::env::set_var("VIDEO_FFMPEG", copy) } }
}
