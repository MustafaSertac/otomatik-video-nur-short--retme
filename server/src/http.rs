//! Yerel stüdyo API'si. Yalnız bu bilgisayardan erişilmek üzere tasarlandı.
use std::path::PathBuf;

use axum::extract::multipart::Multipart;
use axum::extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Request};
use axum::http::{StatusCode, header, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::error::{Error, Result};
use crate::modules::archive::{self, Scope};
use crate::modules::{ai, animate, blender, books, cli, flows, hub, jobs, projects, render, seed, settings, share, stock, styles, tools};
use crate::{config, db, ffmpeg, invalid, media, missing};

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let status = match self {
            Error::Missing(_) => StatusCode::NOT_FOUND,
            Error::Invalid(_) | Error::Cancelled => StatusCode::BAD_REQUEST,
            Error::Conflict(_) => StatusCode::CONFLICT,
            Error::Internal(_) => { eprintln!("Hata: {self}"); StatusCode::INTERNAL_SERVER_ERROR }
        };
        (status, Json(json!({"detail": self.to_string()}))).into_response()
    }
}

/// JSON gövdesi; hatayı panelin gösterebileceği biçimde verir.
pub struct Body<T>(pub T);
impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = Error;
    async fn from_request(request: Request, state: &S) -> Result<Self> {
        let Json(value): Json<Value> = Json::from_request(request, state).await.map_err(|e| invalid!("İstek okunamadı: {e}"))?;
        serde_json::from_value(value).map(Body).map_err(|e| invalid!("Gönderilen bilgi geçersiz: {e}"))
    }
}

pub struct Params<T>(pub T);
impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for Params<T> {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        axum::extract::Query::from_request_parts(parts, state).await.map(|q: axum::extract::Query<T>| Params(q.0)).map_err(|e| invalid!("Adres geçersiz: {e}"))
    }
}

/// Veritabanı ve dosya işlerini web iş parçacıklarını bekletmeden çalıştırır.
pub async fn run<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await.map_err(|_| Error::Internal("Beklenmeyen bir hata oluştu.".into()))?
}
pub async fn reply<T: Serialize + Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<Json<T>> {
    run(work).await.map(Json)
}
async fn with<T: Serialize + Send + 'static>(status: StatusCode, work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<(StatusCode, Json<T>)> {
    Ok((status, reply(work).await?))
}
pub async fn accepted(work: impl FnOnce() -> Result<Value> + Send + 'static) -> Result<(StatusCode, Json<Value>)> { with(StatusCode::ACCEPTED, work).await }
pub async fn empty(work: impl FnOnce() -> Result<()> + Send + 'static) -> Result<StatusCode> { run(work).await.map(|_| StatusCode::NO_CONTENT) }

fn local(host: &str) -> bool { matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1") }

fn allowed(headers: &header::HeaderMap) -> bool {
    let value = |name| headers.get(name).map(|v: &header::HeaderValue| v.to_str().unwrap_or("?"));
    let name = |address: &str| url::Url::parse(address).ok().and_then(|u| u.host_str().map(local)).unwrap_or(false);
    value(header::HOST).is_some_and(|h| name(&format!("http://{h}"))) && value(header::ORIGIN).is_none_or(name)
}

/// Başka bir web sitesinin tarayıcı üzerinden bu API'yi kullanmasını engeller.
async fn local_only(request: Request, next: Next) -> Response {
    if !allowed(request.headers()) { return (StatusCode::FORBIDDEN, Json(json!({"detail": "Yalnız bu bilgisayardan erişilebilir."}))).into_response(); }
    next.run(request).await
}

async fn send(path: PathBuf, download: bool, request: Request) -> Result<Response> {
    if !path.is_file() { return Err(missing!("Dosya diskte bulunamadı.")); }
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let mut response = ServeFile::new(path).oneshot(request).await.unwrap().into_response();
    if download {
        response.headers_mut().insert(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"").parse().map_err(|_| invalid!("Dosya adı geçersiz."))?);
    }
    Ok(response)
}

#[derive(Deserialize)]
struct Find { #[serde(default)] q: String, limit: Option<i64>, offset: Option<i64>, recording_id: Option<i64>, source: Option<String>, book: Option<String> }
impl Find {
    fn page(&self) -> Result<(i64, i64)> {
        if self.q.chars().count() > 300 { return Err(invalid!("Arama en çok 300 harf olabilir.")); }
        Ok((self.limit.unwrap_or(30).clamp(1, 100), self.offset.unwrap_or(0).clamp(0, 10_000)))
    }
}

async fn status() -> Result<Json<Value>> {
    reply(|| {
        let mut row = db::one("SELECT count(*) recordings, coalesce(sum(duration),0) seconds, coalesce(sum(segment_count),0) segments, coalesce(sum(ready),0) ready FROM recordings", &[])?.unwrap();
        row["encoder"] = json!(render::encoder()?);
        row["providers"] = json!(stock::providers());
        row["data"] = json!(config::DATA.to_string_lossy());
        Ok(row)
    }).await
}

async fn find(Params(p): Params<Find>) -> Result<Json<Value>> {
    reply(move || { let (limit, offset) = p.page()?; archive::search(&p.q, limit, offset, &Scope { recording_id: p.recording_id, source: p.source, book: p.book }) }).await
}
async fn find_pages(Params(p): Params<Find>) -> Result<Json<Value>> {
    reply(move || { let (limit, offset) = p.page()?; books::search(&p.q, limit, offset, p.book.as_deref()) }).await
}

#[derive(Deserialize)]
struct Folder { folder: String }
async fn import(Body(b): Body<Folder>) -> Result<(StatusCode, Json<Value>)> {
    accepted(move || jobs::add("import", json!({"folder": b.folder.trim().trim_matches('"')}), None)).await
}

async fn recordings(Params(p): Params<Find>) -> Result<Json<Vec<Value>>> {
    reply(move || db::list("SELECT id,title,duration,segment_count,has_words FROM recordings ORDER BY title COLLATE \"tr-x-icu\" LIMIT $1 OFFSET $2",
                           &[&p.limit.unwrap_or(50).clamp(1, 200), &p.offset.unwrap_or(0).max(0)])).await
}

#[derive(Deserialize)]
struct Span { start: Option<f64>, end: Option<f64> }
async fn segments(Path(id): Path<i64>, Params(p): Params<Span>) -> Result<Json<Vec<Value>>> {
    reply(move || db::list("SELECT id,start,\"end\",text FROM segments WHERE recording_id=$1 AND \"end\">=$2 AND start<=$3 ORDER BY start LIMIT 1000",
                           &[&id, &p.start.unwrap_or(0.0), &p.end.unwrap_or(600.0)])).await
}

async fn audio(Path(id): Path<i64>, request: Request) -> Result<Response> {
    let path: String = run(move || Ok(db::conn()?.query_opt("SELECT path FROM recordings WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Kayıt bulunamadı."))?.get(0))).await?;
    if media::is_object(&path) { return Ok(Redirect::temporary(&media::source(&path)?).into_response()); }
    send(path.into(), false, request).await
}

/// Hangi seslerin ineceği veya silineceği.
#[derive(Deserialize)]
struct Pick { source: Option<String>, book: Option<String>, id: Option<i64> }
async fn audio_get(Body(p): Body<Pick>) -> Result<(StatusCode, Json<Value>)> {
    accepted(move || match p.id {
        Some(id) => jobs::add("ses", json!({"id": id}), None),
        None => jobs::add("ses-toplu", json!({"source": p.source, "book": p.book}), None),
    }).await
}
async fn audio_forget(Body(p): Body<Pick>) -> Result<Json<Value>> {
    reply(move || hub::forget(p.source.as_deref(), p.book.as_deref(), p.id)).await
}

#[derive(Deserialize)]
struct NewProject { #[serde(default)] title: String, recording_id: i64, start: f64, end: f64 }
#[derive(Deserialize)]
struct SaveProject { version: i32, title: String, start: f64, end: f64, plan: projects::Plan }

fn project(id: i64) -> Result<Value> {
    let mut data = serde_json::to_value(projects::get(id)?)?;
    let last = db::one("SELECT id FROM jobs WHERE project_id=$1 AND kind='render' ORDER BY id DESC LIMIT 1", &[&id])?;
    data["job"] = last.and_then(|r| r["id"].as_i64()).map(jobs::get).transpose()?.unwrap_or(Value::Null);
    data["film"] = projects::films(id)?.into_iter().next().unwrap_or(Value::Null);
    Ok(data)
}

fn attach(name: &str, kind: &str, body: String) -> Response {
    ([(header::CONTENT_TYPE, kind.to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))], body).into_response()
}

#[derive(Deserialize)]
struct Stock { provider: String, #[serde(default)] q: String, page: Option<u32> }
#[derive(Deserialize, Serialize)]
struct Clip { provider: String, provider_id: String }
#[derive(Deserialize)]
struct FolderName { name: String }
#[derive(Deserialize)]
struct Arrange { ids: Vec<i64>, folder_id: Option<i64> }

async fn upload(mut form: Multipart) -> Result<(StatusCode, Json<Value>)> {
    let bad = |_| invalid!("Dosya okunamadı.");
    let (mut file, mut fields) = (None, std::collections::HashMap::<String, String>::new());
    while let Some(mut part) = form.next_field().await.map_err(bad)? {
        let key = part.name().unwrap_or("").to_string();
        if key == "file" {
            let name = part.file_name().unwrap_or("").to_string();
            let received = tempfile::NamedTempFile::new_in(config::temp())?;
            let mut out = received.as_file();
            while let Some(chunk) = part.chunk().await.map_err(bad)? { std::io::Write::write_all(&mut out, &chunk)?; }
            file = Some((name, received.into_temp_path()));
        } else {
            fields.insert(key, part.text().await.map_err(bad)?);
        }
    }
    let (name, received) = file.ok_or_else(|| invalid!("Dosya seçin."))?;
    with(StatusCode::CREATED, move || {
        let value = |k: &str| fields.get(k).map(String::as_str).unwrap_or("");
        let folder = Some(value("folder_id")).filter(|f| !f.is_empty()).map(|f| f.parse().map_err(|_| invalid!("Klasör geçersiz."))).transpose()?;
        Ok(serde_json::to_value(stock::upload(&name, &received, value("source"), value("license"), value("page_url"), folder)?)?)
    }).await
}

#[derive(Deserialize)]
struct Output { download: Option<String> }
/// Adı yalnız klasörde gerçekten bulunan dosyalarla eşleştirir; başka klasöre çıkılamaz.
fn known(name: &str) -> Result<PathBuf> {
    Ok(std::fs::read_dir(config::outputs())?.flatten().find(|e| e.file_name().to_string_lossy() == name).ok_or_else(|| missing!("Çıktı bulunamadı."))?.path())
}
async fn output(Path(name): Path<String>, Params(p): Params<Output>, request: Request) -> Result<Response> {
    send(known(&name)?, p.download.is_some_and(|d| d == "true"), request).await
}

#[derive(Deserialize)]
struct FlowBody { name: String, config: flows::Config }
#[derive(Deserialize)]
struct Start { flow_id: i64, topics: String, config: Option<flows::Config> }
#[derive(Deserialize)]
struct Decide { version: i32, #[serde(default)] choice: Value, #[serde(default)] note: String }
#[derive(Deserialize)]
struct Allow { auto: bool }
#[derive(Deserialize)]
struct Films { films: usize }
#[derive(Deserialize)]
struct Key { name: String, value: String }

fn settings_view() -> Result<Value> {
    Ok(json!({"access": ai::access()?, "connections": ai::connections()?, "presets": ai::presets(), "stock": stock::providers(), "auto_download": stock::allowed()?, "films": jobs::films()?, "encoding": render::encoding()?, "tools": tools::view()?}))
}

fn flow_routes() -> Router {
    Router::new()
        .route("/api/flows", get(async || reply(flows::flows).await).post(async |Body(b): Body<FlowBody>| with(StatusCode::CREATED, move || flows::save_flow(0, &b.name, &b.config)).await))
        .route("/api/flows/{id}", get(async |Path(id): Path<i64>| reply(move || flows::flow(id)).await)
            .put(async |Path(id): Path<i64>, Body(b): Body<FlowBody>| reply(move || flows::save_flow(id, &b.name, &b.config)).await)
            .delete(async |Path(id): Path<i64>| empty(move || flows::remove_flow(id)).await))
        .route("/api/runs", get(async || reply(flows::listing).await).post(async |Body(b): Body<Start>| with(StatusCode::CREATED, move || flows::start(b.flow_id, &b.topics, b.config)).await))
        .route("/api/runs/{id}", get(async |Path(id): Path<i64>| reply(move || flows::view(id)).await).delete(async |Path(id): Path<i64>| empty(move || flows::remove(id)).await))
        .route("/api/runs/{id}/cancel", post(async |Path(id): Path<i64>| reply(move || flows::cancel(id)).await))
        .route("/api/runs/{id}/resume", post(async |Path(id): Path<i64>, Body(d): Body<Decide>| reply(move || flows::resume(id, d.version)).await))
        .route("/api/runs/{id}/steps/{step}/approve", post(async |Path((id, step)): Path<(i64, String)>, Body(d): Body<Decide>| reply(move || flows::approve(id, &step, d.version, &d.choice)).await))
        .route("/api/runs/{id}/steps/{step}/redo", post(async |Path((id, step)): Path<(i64, String)>, Body(d): Body<Decide>| reply(move || flows::redo(id, &step, d.version, &d.note, &d.choice)).await))
        .route("/api/projects/{id}/share", get(async |Path(id): Path<i64>| reply(move || share::preview(id)).await).post(async |Path(id): Path<i64>| reply(move || share::write(id)).await))
        .route("/api/shared", get(async || reply(share::listing).await))
        .route("/api/shared/{name}", post(async |Path(name): Path<String>| with(StatusCode::CREATED, move || share::load(&name)).await))
        .route("/api/styles", get(async || reply(styles::listing).await))
        .route("/api/styles/install", post(async || with(StatusCode::ACCEPTED, || jobs::add("stil-kurulum", json!({}), None)).await))
        .route("/api/styles/{slug}/poster", get(async |Path(slug): Path<String>, request: Request| send(run(move || styles::poster(&slug)).await?, false, request).await))
        .route("/api/runs/{id}/frames", get(async |Path(id): Path<i64>, request: Request| send(crate::modules::animate::folder(id).join("kareler.png"), false, request).await))
        .route("/api/runs/{id}/frames3d", get(async |Path(id): Path<i64>, request: Request| send(blender::frames(id), false, request).await))
        .route("/api/blender", get(async || reply(blender::view).await).delete(async || reply(|| { blender::uninstall()?; blender::view() }).await))
        .route("/api/blender/install", post(async || accepted(|| jobs::add("blender-kurulum", json!({}), None)).await))
        .route("/api/blender/{slug}/clip", get(async |Path(slug): Path<String>, request: Request| send(run(move || blender::clip(&slug)).await?, false, request).await))
        .route("/api/settings", get(async || reply(settings_view).await).put(async |Body(a): Body<ai::Access>| reply(move || { ai::set_access(&a)?; settings_view() }).await))
        .route("/api/settings/films", post(async |Body(f): Body<Films>| reply(move || { jobs::set_films(f.films)?; settings_view() }).await))
        .route("/api/settings/downloads", post(async |Body(a): Body<Allow>| reply(move || { stock::allow(a.auto)?; settings_view() }).await))
        .route("/api/settings/encoding", post(async |Body(a): Body<Allow>| reply(move || { render::allow_card(a.auto)?; settings_view() }).await))
        .route("/api/settings/tools", post(async |Body(c): Body<tools::Choice>| reply(move || { tools::choose(&c)?; settings_view() }).await))
        .route("/api/settings/voices", get(async || reply(tools::voices).await))
        .route("/api/projects/{id}/voice", delete(async |Path(id): Path<i64>| reply(move || { projects::drop_voice(&projects::get(id)?)?; project(id) }).await))
        .route("/api/settings/key", post(async |Body(k): Body<Key>| reply(move || { settings::set_key(&k.name, &k.value)?; settings_view() }).await))
        .route("/api/cli", get(async || reply(|| Ok(cli::list())).await))
        .route("/api/cli/{program}", post(async |Path(p): Path<String>| reply(move || { cli::choose(&p)?; settings_view() }).await))
        .route("/api/cli/{program}/{what}", post(async |Path((p, what)): Path<(String, String)>| empty(move || cli::open(&p, &what)).await))
        .route("/api/connections", post(async |Body(c): Body<ai::Connection>| with(StatusCode::CREATED, move || ai::save(&ai::Connection { id: 0, ..c })).await))
        .route("/api/connections/{id}", axum::routing::put(async |Path(id): Path<i64>, Body(c): Body<ai::Connection>| reply(move || ai::save(&ai::Connection { id, ..c })).await)
            .delete(async |Path(id): Path<i64>| empty(move || ai::remove(id)).await))
        .route("/api/connections/{id}/test", post(async |Path(id): Path<i64>| reply(move || ai::test(id)).await))
        .route("/api/connections/{id}/models", get(async |Path(id): Path<i64>| reply(move || ai::models(id)).await))
}

pub fn router() -> Router {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/import", post(import))
        .route("/api/search", get(find))
        .route("/api/books", get(async || reply(books::listing).await))
        .route("/api/books/{uid}/pages/{number}", get(async |Path((uid, number)): Path<(String, i32)>| reply(move || books::page(&uid, number)).await))
        .route("/api/pages", get(find_pages))
        .route("/api/suggest/{id}", get(async |Path(id): Path<i64>| reply(move || archive::suggest(id, 36.0)).await))
        .route("/api/recordings", get(recordings))
        .route("/api/recordings/{id}/segments", get(segments))
        .route("/api/recordings/{id}/audio", get(audio))
        .route("/api/audio", get(async || reply(hub::summary).await).post(audio_get).delete(audio_forget))
        .route("/api/projects", get(async || reply(projects::listing).await).post(async |Body(b): Body<NewProject>|
            with(StatusCode::CREATED, move || projects::create(&b.title, b.recording_id, b.start, b.end)).await))
        .route("/api/projects/{id}", get(async |Path(id): Path<i64>| reply(move || project(id)).await)
            .put(async |Path(id): Path<i64>, Body(b): Body<SaveProject>| reply(move || { projects::save(id, b.version, &b.title, b.start, b.end, b.plan)?; project(id) }).await)
            .delete(async |Path(id): Path<i64>| empty(move || projects::remove(id)).await))
        .route("/api/projects/{id}/render", post(async |Path(id): Path<i64>| accepted(move || {
            jobs::add("render", json!({"project": id, "version": projects::get(id)?.version}), Some(id)) }).await))
        .route("/api/projects/{id}/shotlist", get(async |Path(id): Path<i64>| run(move || Ok(attach("shotlist.json", "application/json", projects::shotlist(&projects::get(id)?).to_string()))).await))
        .route("/api/projects/{id}/srt", get(async |Path(id): Path<i64>| run(move || Ok(attach("altyazi.srt", "text/plain; charset=utf-8", projects::srt(&projects::get(id)?)?))).await))
        .route("/api/stock", get(async |Params(p): Params<Stock>| reply(move || stock::search(&p.provider, &p.q, p.page.unwrap_or(1).clamp(1, 20))).await)
            .post(async |Body(c): Body<Clip>| accepted(move || jobs::add("download", json!(c), None)).await))
        .route("/api/assets", get(async || reply(stock::assets).await).post(upload).layer(DefaultBodyLimit::max(1 << 30)))
        .route("/api/assets/{id}", delete(async |Path(id): Path<i64>| empty(move || stock::remove(id)).await)
            .put(async |Path(id): Path<i64>, Body(e): Body<stock::Edit>| reply(move || stock::edit(id, &e)).await))
        .route("/api/assets/folder", post(async |Body(a): Body<Arrange>| empty(move || stock::arrange(&a.ids, a.folder_id)).await))
        .route("/api/folders", get(async || reply(stock::folders).await).post(async |Body(f): Body<FolderName>| with(StatusCode::CREATED, move || stock::save_folder(None, &f.name)).await))
        .route("/api/folders/{id}", delete(async |Path(id): Path<i64>| empty(move || stock::remove_folder(id)).await)
            .put(async |Path(id): Path<i64>, Body(f): Body<FolderName>| reply(move || stock::save_folder(Some(id), &f.name)).await))
        .route("/api/assets/{id}/file", get(async |Path(id): Path<i64>, request: Request| {
            send(run(move || Ok(config::assets().join(stock::asset(id)?.file))).await?, false, request).await }))
        .route("/api/assets/{id}/thumb", get(async |Path(id): Path<i64>, request: Request| send(run(move || stock::thumb_of(id)).await?, false, request).await))
        .route("/api/jobs/{id}", get(async |Path(id): Path<i64>| reply(move || jobs::get(id)).await))
        .route("/api/jobs/{id}/cancel", post(async |Path(id): Path<i64>| reply(move || jobs::cancel(id)).await))
        .route("/api/outputs/{name}", get(output))
        .route("/api/outputs/{name}/thumb", get(async |Path(name): Path<String>, request: Request| send(run(move || render::thumb(&known(&name)?)).await?, false, request).await))
        .merge(flow_routes())
        .fallback(async || missing!("Adres bulunamadı."))
        .layer(axum::middleware::from_fn(local_only))
}

fn number(v: &Value) -> Result<i64> { v.as_i64().ok_or_else(|| invalid!("İş bilgisi eksik.")) }

/// İş türlerini kaydeder.
pub fn handlers() {
    jobs::handler("import", "genel", |j| archive::import_folder(j.payload["folder"].as_str().unwrap_or(""), j));
    jobs::handler("download", "genel", |j| {
        Ok(json!({"asset_id": stock::download(j.payload["provider"].as_str().unwrap_or(""), j.payload["provider_id"].as_str().unwrap_or(""), j)?})) });
    jobs::handler("render", "video", |j| render::render(number(&j.payload["project"])?, number(&j.payload["version"])? as i32, j));
    jobs::handler("ses", "ses", |j| hub::download(&[number(&j.payload["id"])?], j));
    jobs::handler("ses-toplu", "toplu", |j| hub::download(&hub::pending(j.payload["source"].as_str(), j.payload["book"].as_str())?, j));
    jobs::handler("sohbet-metni", "genel", hub::index_talks);
    jobs::handler("stil-kurulum", "genel", styles::install);
    jobs::handler("parca-ayirma", "cizim", |j| Ok(json!({"split": animate::split(j.payload["style"].as_str().unwrap_or(""), j)?})));
    jobs::handler("blender-kurulum", "genel", blender::install);
    jobs::handler("akis", "zeka", flows::work);
    jobs::handler("akis-goruntu", "cizim", flows::work);
    jobs::handler("akis-arac", "arac", flows::work);
    jobs::handler("akis-video", "video", flows::work);
}

/// Veritabanını hazırlar, işçileri ve web sunucusunu başlatır.
pub fn start() -> Result<Vec<std::thread::JoinHandle<()>>> {
    db::init()?;
    ai::init()?;
    flows::init()?;
    handlers();
    // Kart açılışta arkada denenir; açılışı bekletmez, ayarlar ekranı ve ilk üretim hazır sonucu bulur.
    std::thread::spawn(ffmpeg::card);
    let threads = jobs::start()?;
    flows::recover()?;
    for style in animate::unsplit() { jobs::add("parca-ayirma", json!({"style": style}), None)?; }
    seed::prepare()?;
    Ok(threads)
}
