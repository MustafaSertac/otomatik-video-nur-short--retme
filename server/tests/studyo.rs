//! Uçtan uca test: kendi geçici veritabanını kurar ve siler, gerçek veriye dokunmaz.
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::Request;
use serde_json::{Value, json};
use studio::modules::archive::{self, Recording};
use studio::modules::jobs::{self, Job};
use studio::modules::transcripts::Line;
use studio::modules::{books, projects, render, stock};
use studio::{cache, config, db, ffmpeg, http, media};

mod ortak;
use ortak::*;

fn line(start: f64, end: f64, text: &str) -> Line { Line { start, end, text: text.into(), ..Default::default() } }
fn add(title: &str, path: &str, duration: f64, rows: &[Line]) -> i64 {
    let r = Recording { title: title.into(), path: path.into(), duration, signature: "x".into(), source: "klasor".into(), book: None, speaker: String::new(), credit: String::new(), ready: 1 };
    db::write(|tx| archive::store(tx, &r, rows)).unwrap()
}
fn drop_recording(id: i64) { db::execute("DELETE FROM recordings WHERE id=$1", &[&id]).unwrap(); cache::invalidate(); }

#[test]
fn studio_end_to_end() {
    local_ffmpeg();
    let scratch = Scratch::new();
    let root = scratch.folder.path();
    let api = Api { rt: tokio::runtime::Runtime::new().unwrap(), folder: root.join("Dersler ı ş") };
    std::fs::create_dir(&api.folder).unwrap();
    make(&["-f", "lavfi", "-i", "sine=f=220:d=20"], &api.folder.join("tohum dersi.mp3"));
    make(&["-f", "lavfi", "-i", "sine=f=220:d=2"], &api.folder.join("dokumsuz.wav"));
    make(&["-f", "lavfi", "-i", "sine=f=220:d=2"], &api.folder.join("bozuk.wav"));
    std::fs::write(api.folder.join("bozuk.json"), "{").unwrap();
    api.write(&[]);
    db::init().unwrap();
    http::handlers();
    let threads = jobs::start().unwrap();

    #[allow(clippy::type_complexity)]
    let parts: [(&str, fn(&Api, &Path)); 14] = [("içe aktarma", import), ("arama", search), ("öneri", suggest), ("sürüm çakışması", conflict), ("stok indirme", stock_download), ("klasörler", folders),
        ("kitaplar", book_pages), ("önbellek", cached), ("taze durum", fresh_ready), ("yabancı adres", foreign), ("dışa aktarma", exports), ("kelime aralığı", words),
        ("sesler", audio_state), ("üretim", rendering)];
    for (name, part) in parts {
        let began = Instant::now();
        part(&api, root);
        println!("{name}: {:.1} sn", began.elapsed().as_secs_f64());
    }
    jobs::stop(threads);
}

fn import(api: &Api, _: &Path) {
    let folder = json!({"folder": api.folder.to_string_lossy()});
    let r = api.job("/api/import", folder.clone(), 60);
    assert_eq!((&r["result"]["added"], &r["result"]["error_count"], &r["result"]["missing_count"]), (&json!(1), &json!(1), &json!(1)), "{r}");
    let before = api.get("/api/recordings")[0]["id"].clone();
    let r = api.job("/api/import", folder.clone(), 60);
    assert_eq!((&r["result"]["added"], &r["result"]["unchanged"]), (&json!(0), &json!(1)), "{r}");
    api.write(&[(19.0, 19.5, "Zeyilname")]);
    api.job("/api/import", folder, 60);
    assert_eq!(api.get("/api/recordings")[0]["id"], before);
    assert_eq!((api.find("zeyilname").len(), api.find("saksıya").len()), (1, 1));
}

fn search(api: &Api, _: &Path) {
    assert_eq!(api.find("TOPRAĞA TOHUM")[0]["start"], 0.0);
    assert!(api.find("allah rahmet")[0]["text"].as_str().unwrap().contains("rahmeti"));
    let hit = &api.find("kucuk yaprak")[0];
    let text: Vec<char> = hit["text"].as_str().unwrap().chars().collect();
    let marks: Vec<String> = hit["marks"].as_array().unwrap().iter().map(|m| text[m[0].as_u64().unwrap() as usize..m[1].as_u64().unwrap() as usize].iter().collect()).collect();
    assert_eq!(marks, ["küçük", "yaprak"]);
    assert_eq!(api.find("saksıya yaprak")[0]["start"], 4.0);
    assert!(!api.find("\"aynı saksıya\"").is_empty() && api.find("\"saksıya aynı\"").is_empty());
    for odd in ["", "\"", "a\"b*", "NOT AND (", "\"';--", "-", &"x".repeat(300)] { api.find(odd); }
}

fn suggest(api: &Api, _: &Path) {
    let s = api.get(&format!("/api/suggest/{}", api.find("saksıya")[0]["id"]));
    let length = s["end"].as_f64().unwrap() - s["start"].as_f64().unwrap();
    assert!(length > 0.0 && length <= 40.0);
    let texts = ["Önceki bitti.", "Uzun cümle başlar", "ve sürer", "aranan burada", "hâlâ sürüyor", "ve biter.", "Yeni cümle.", "Yarım kalan"];
    let rows: Vec<Line> = texts.iter().enumerate().map(|(i, t)| line(i as f64 * 10.0, i as f64 * 10.0 + 10.0, t)).collect();
    let id = add("uzun", "uzun.flac", 80.0, &rows);
    let hit: i64 = db::conn().unwrap().query_one("SELECT id FROM segments WHERE recording_id=$1 AND text='aranan burada'", &[&id]).unwrap().get(0);
    let found = archive::suggest(hit, 36.0).unwrap();
    assert_eq!((&found["start"], &found["end"]), (&json!(10.0), &json!(60.0)));
    drop_recording(id);
}

fn conflict(api: &Api, _: &Path) {
    let p = api.project(0.0, 19.0);
    assert_eq!(api.save(&p, Some("Bir")).0, 200);
    assert_eq!(api.save(&p, Some("İki")).0, 409);
}

fn stock_download(_: &Api, root: &Path) {
    let clip = root.join("stok.mp4");
    make(&["-f", "lavfi", "-i", "testsrc2=s=360x640:d=1:r=25", "-pix_fmt", "yuv420p"], &clip);
    let bytes = std::fs::read(clip).unwrap();
    for (id, link) in [("7", "https://videos.pexels.com/7.mp4"), ("8", "https://videos.pexels.com/kacis"), ("9", "https://videos.pexels.com/yarim")] {
        let item = json!({"provider_id": id, "kind": "video", "title": "yağmur", "author": "Deneme", "page_url": "https://www.pexels.com/video/7/", "credit": "Deneme / Pexels", "download": link});
        db::execute("INSERT INTO stock_items VALUES('pexels',$1,$2,0)", &[&id, &item.to_string()]).unwrap();
    }
    let open = move |url: &str| {
        let reply = ureq::http::Response::builder();
        let body = |b: Vec<u8>| ureq::Body::builder().data(b);
        Ok(if url.ends_with("kacis") { reply.status(302).header("location", "https://example.com/a.mp4").body(body(vec![])) }
           else if url.ends_with("yarim") { reply.header("content-length", bytes.len().to_string()).body(body(bytes[..500].to_vec())) }
           else { reply.body(body(bytes.clone())) }.unwrap())
    };
    let count = || std::fs::read_dir(config::assets()).unwrap().count();
    let saved = stock::asset(stock::download_with(&open, "pexels", "7", &Job::detached()).unwrap()).unwrap();
    assert_eq!((saved.license.as_str(), saved.width, saved.credit.as_str()), ("Pexels Lisansı", Some(360), "Deneme / Pexels"));
    let before = count();
    for id in ["8", "9"] { assert!(stock::download_with(&open, "pexels", id, &Job::detached()).is_err()); }
    assert_eq!(count(), before);
}

fn folders(api: &Api, root: &Path) {
    let image = root.join("indirilen.png");
    make(&["-f", "lavfi", "-i", "testsrc=s=90x160", "-frames:v", "1"], &image);
    let new = |name: &str| api.call("POST", "/api/folders", Some(json!({"name": name})));
    let (status, water) = new("  Su   ve yağmur ");
    assert_eq!((status.as_u16(), &water["name"]), (201, &json!("Su ve yağmur")));
    assert_eq!((new("su ve YAĞMUR").0, new(" ").0), (400.try_into().unwrap(), 400.try_into().unwrap()));
    let sky = new("Çöl").1;
    assert_eq!(api.get("/api/folders").as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Çöl", "Su ve yağmur"]);
    let rename = |name: &str| api.call("PUT", &format!("/api/folders/{}", sky["id"]), Some(json!({"name": name})));
    assert_eq!((rename("Su ve Yağmur").0.as_u16(), rename("çöl").1["name"].clone()), (400, json!("çöl")));
    // Klasöre yükleme; olmayan klasörde dosya da kalmaz.
    let files = || std::fs::read_dir(config::assets()).unwrap().count();
    let before = files();
    assert_eq!(api.upload_to(&image, "999999").0, 404);
    assert_eq!(files(), before);
    let (status, mine) = api.upload_to(&image, &water["id"].to_string());
    assert_eq!((status.as_u16(), &mine["folder_id"]), (201, &water["id"]));
    let all = api.get("/api/assets");
    let stock = all.as_array().unwrap().iter().find(|a| a["provider"] == "pexels").unwrap().clone();
    assert!(stock["folder_id"].is_null());
    let arrange = |to: Value| api.call("POST", "/api/assets/folder", Some(json!({"ids": [mine["id"], stock["id"]], "folder_id": to}))).0.as_u16();
    let place = |id: &Value| api.get("/api/assets").as_array().unwrap().iter().find(|a| a["id"] == *id).unwrap()["folder_id"].clone();
    assert_eq!((arrange(sky["id"].clone()), place(&mine["id"]), place(&stock["id"])), (204, sky["id"].clone(), sky["id"].clone()));
    assert_eq!((arrange(json!(999999)), arrange(Value::Null), place(&mine["id"])), (404, 204, Value::Null));
    // Stok dosyasının lisans kaydı elle değişmez, kullanıcının dosyasınınki değişir.
    let edit = |id: &Value, title: &str| api.call("PUT", &format!("/api/assets/{id}"), Some(json!({"title": title, "credit": "Ben", "license": "Bana ait", "page_url": ""})));
    let changed = edit(&stock["id"], "Yağan yağmur").1;
    assert_eq!((&changed["title"], &changed["license"], &changed["credit"]), (&json!("Yağan yağmur"), &stock["license"], &stock["credit"]));
    let changed = edit(&mine["id"], "Hat").1;
    assert_eq!((&changed["title"], &changed["license"], &changed["credit"]), (&json!("Hat"), &json!("Bana ait"), &json!("Ben")));
    assert_eq!(edit(&mine["id"], " ").0, 400);
    // Klasör silinince dosya kalır.
    assert_eq!(arrange(sky["id"].clone()), 204);
    for f in [&water, &sky] { assert_eq!(api.call("DELETE", &format!("/api/folders/{}", f["id"]), None).0, 204); }
    assert!(place(&mine["id"]).is_null() && api.get("/api/folders") == json!([]));
    assert_eq!(api.call("DELETE", &format!("/api/assets/{}", mine["id"]), None).0, 204);
}

fn book_pages(api: &Api, _: &Path) {
    let told = |start, end, text: &str, page, gap| Line { page: Some(page), gap, ..line(start, end, text) };
    let rows = [told(0.0, 4.0, "Güneş gibi parlak bir hakikat.", 12, 0), told(4.2, 8.0, "Zerreler de şahittir.", 12, 0), told(10.0, 14.0, "Eksik cümleden sonra gelen satır.", 13, 1)];
    let key = media::reference("kitap/a.flac");
    let r = Recording { title: "Sözler, Deneme".into(), path: key, duration: 14.0, signature: "x".into(), source: "kitap".into(), book: Some("sozler".into()),
                        speaker: "Okuyan".into(), credit: String::new(), ready: 1 };
    let id = db::write(|tx| {
        books::store_pages(tx, &[("sozler".into(), "Sözler".into())], &[("sozler".into(), 12, "Güneş gibi parlak bir hakikat. Zerreler de şahittir.".into()),
                                                                          ("sozler".into(), 14, "Sessiz sayfa: zerreler.".into())])?;
        archive::store(tx, &r, &rows)
    }).unwrap();
    cache::invalidate();
    let hits = api.get("/api/search?q=zerreler&book=sozler");
    assert_eq!((hits.as_array().unwrap().len(), &hits[0]["page"]), (1, &json!(12)));
    assert_eq!(api.get("/api/search?q=zerreler&source=sohbet"), json!([]));
    let hit = &api.get("/api/search?q=hakikat&source=kitap")[0];
    assert!(hit["at_estimated"] == true && (2.0..4.0).contains(&hit["at"].as_f64().unwrap()));
    let mut pages: Vec<i64> = api.get("/api/pages?q=zerre").as_array().unwrap().iter().map(|p| p["page"].as_i64().unwrap()).collect();
    pages.sort();
    assert_eq!(pages, [12, 14]);
    let page = api.get("/api/books/sozler/pages/12");
    assert_eq!((&page["following"], page["sentences"].as_array().unwrap().len()), (&json!(14), 2));
    assert_eq!(api.get("/api/books")[0]["recordings"], 1);
    assert_eq!(api.get(&format!("/api/suggest/{}", hit["id"]))["end"], 8.0); // Eksik cümlenin ötesine geçmez.
    let (status, headers, _) = api.send(Request::get(format!("/api/recordings/{id}/audio")).header("host", "localhost").body(Body::empty()).unwrap());
    let place = headers["location"].to_str().unwrap();
    assert!(status == 307 && place.starts_with("http://127.0.0.1:") && place.contains("X-Amz-Signature="));
    drop_recording(id);
}

fn cached(_: &Api, _: &Path) {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let compute = || { let n = CALLS.fetch_add(1, Ordering::SeqCst) + 1; std::thread::sleep(Duration::from_millis(100)); Ok(json!(n)) };
    let ask = || cache::get("deneme", compute).unwrap().as_i64().unwrap();
    // Aynı anda gelen sekiz istek tek hesap yapar.
    std::thread::scope(|s| { let all: Vec<_> = (0..8).map(|_| s.spawn(ask)).collect(); for t in all { assert_eq!(t.join().unwrap(), 1); } });
    cache::forget_local();
    assert_eq!(ask(), 1); // Redis'ten gelir.
    cache::invalidate();
    assert_eq!(ask(), 2);
    assert!(cache::get("hata", || Err(studio::missing!("yok"))).is_err());
    assert_eq!(*cache::get("hata", || Ok(json!(5))).unwrap(), json!(5)); // Hata saklanmaz ve isteği kilitlemez.
}

fn fresh_ready(api: &Api, _: &Path) {
    let hit = &api.find("tohum")[0];
    for value in [0, 1] {
        db::execute("UPDATE recordings SET ready=$1 WHERE id=$2", &[&value, &hit["recording_id"].as_i64().unwrap()]).unwrap();
        assert_eq!(api.find("tohum").iter().find(|h| h["id"] == hit["id"]).unwrap()["ready"], value);
    }
}

fn foreign(api: &Api, _: &Path) {
    for (host, origin) in [("localhost", Some("https://example.com")), ("example.com", None), ("localhost", Some("null"))] {
        let mut r = Request::get("/api/status").header("host", host);
        if let Some(o) = origin { r = r.header("origin", o); }
        assert_eq!(api.send(r.body(Body::empty()).unwrap()).0, 403);
    }
    let ok = Request::get("/api/status").header("host", "127.0.0.1:8000").header("origin", "http://localhost:3000").body(Body::empty()).unwrap();
    assert_eq!(api.send(ok).0, 200);
    assert_eq!(api.call("GET", "/api/outputs/..%2F..%2F.env", None).0, 404);
    let (status, body) = api.call("POST", "/api/projects", Some(json!({"start": "x"})));
    assert!(status.is_client_error() && body["detail"].is_string());
}

fn exports(api: &Api, _: &Path) {
    let p = api.project(0.0, 12.0);
    let (_, srt) = api.call("GET", &format!("/api/projects/{}/srt", p["id"]), None);
    assert!(srt.as_str().unwrap().contains("00:00:04,000 --> 00:00:08,500"));
    assert_eq!(api.get(&format!("/api/projects/{}/shotlist", p["id"]))["duration_sec"], 12.0);
}

fn words(_: &Api, _: &Path) {
    let words = "bir iki üç dört beş altı".split(' ').enumerate().map(|(i, w)| (i as f64, i as f64 + 0.8, w.to_string())).collect();
    let id = add("kelime", "k.wav", 6.0, &[Line { words, ..line(0.0, 6.0, "bir iki üç dört beş altı") }]);
    assert_eq!(projects::autoplan(id, 1.9, 5.0).unwrap().scenes[0].text, "üç dört beş");
    drop_recording(id);
}

fn audio_state(api: &Api, _: &Path) {
    let id = add("bilinmeyen", "s3://yok/sohbet/x.flac", 5.0, &[line(0.0, 5.0, "ses yok burada")]);
    db::execute("UPDATE recordings SET ready=0 WHERE id=$1", &[&id]).unwrap();
    let job = api.job("/api/audio", json!({"id": id}), 20);
    assert_eq!(job["status"], "failed");
    assert!(api.get("/api/audio")["free"].as_u64().unwrap() > 0);
    drop_recording(id);
}

fn rendering(api: &Api, root: &Path) {
    let (clip, image, rain) = (root.join("klip.mp4"), root.join("hat.png"), root.join("yağmur.wav"));
    make(&["-f", "lavfi", "-i", "testsrc2=s=640x360:d=2:r=25", "-pix_fmt", "yuv420p"], &clip);
    make(&["-f", "lavfi", "-i", "testsrc=s=900x500", "-frames:v", "1"], &image);
    make(&["-f", "lavfi", "-i", "anoisesrc=d=3:c=pink:a=0.2"], &rain);
    // Açık zeminde koyu, koyu zeminde açık altyazı.
    for (color, light) in [("0xf0ead8", true), ("0x102026", false)] {
        let plain = root.join("zemin.mp4");
        make(&["-f", "lavfi", "-i", &format!("color=c={color}:s=270x480:d=1"), "-pix_fmt", "yuv420p"], &plain);
        assert_eq!((render::light_band(&plain, false), render::light_band(&plain, true)), (light, light), "{color}");
        let text = render::subtitles(&projects::get(api.project(0.0, 12.0)["id"].as_i64().unwrap()).unwrap(), |_, _| light);
        assert_eq!(text.contains(",SpeechDark,{"), light);
        std::fs::remove_file(plain).unwrap();
    }
    let ids: Vec<Value> = [&clip, &image, &rain].iter().map(|p| { let (s, v) = api.upload(p); assert_eq!(s, 201, "{v}"); v["id"].clone() }).collect();
    let mut p = api.project(0.0, 12.0);
    p["plan"]["scenes"][0]["asset_id"] = ids[0].clone();
    p["plan"]["scenes"][1]["asset_id"] = ids[1].clone();
    p["plan"]["scenes"][1]["fit"] = json!("contain");
    p["plan"]["scenes"][2]["kind"] = json!("quote");
    p["plan"]["scenes"][2]["text"] = json!("Deneme {alıntı}");
    p["plan"]["ambience_id"] = ids[2].clone();
    let (status, mut p) = api.save(&p, None);
    assert_eq!(status, 200, "{p}");
    assert_eq!(p["draft"], true);
    // Kart ilk açılışta kendiliğinden seçilir; kapatılınca işlemciye dönülür ve seçim kalıcıdır.
    let encoding = |auto: bool| api.call("POST", "/api/settings/encoding", Some(json!({"auto": auto}))).1["encoding"].clone();
    let first = api.get("/api/settings")["encoding"].clone();
    assert_eq!(first["auto"], true, "{first}");
    assert_eq!(first["card"].is_null(), first["encoder"] == ffmpeg::CPU, "{first}");
    assert_eq!((&encoding(false)["encoder"], &api.get("/api/settings")["encoding"]["auto"]), (&json!(ffmpeg::CPU), &json!(false)));
    let plain = api.job(&format!("/api/projects/{}/render", p["id"]), json!({}), 120);
    assert_eq!((&plain["status"], &plain["result"]["encoder"]), (&json!("done"), &json!(ffmpeg::CPU)), "{plain}");
    assert_eq!(encoding(true), first);
    let job = api.job(&format!("/api/projects/{}/render", p["id"]), json!({}), 120);
    assert_eq!(job["status"], "done", "{job}");
    assert_eq!(job["result"]["encoder"], first["encoder"]);
    let file = job["result"]["file"].as_str().unwrap();
    assert!(file.contains("taslak"));
    let info = ffmpeg::probe(config::outputs().join(file)).unwrap();
    assert_eq!((info.width, info.height, info.audio), (Some(1080), Some(1920), true));
    assert!((info.duration.unwrap() - 12.0).abs() < 0.1);
    assert!(std::fs::read_to_string(config::outputs().join(job["result"]["credits"].as_str().unwrap())).unwrap().contains("CC0"));
    let part = api.send(Request::get(format!("/api/outputs/{file}")).header("host", "localhost").header("range", "bytes=0-9").body(Body::empty()).unwrap());
    assert_eq!((part.0.as_u16(), part.2.len()), (206, 10));
    let thumb = |name: &str| api.send(Request::get(format!("/api/outputs/{name}/thumb")).header("host", "localhost").body(Body::empty()).unwrap());
    let first = thumb(file);
    assert_eq!((first.0.as_u16(), first.1["content-type"].to_str().unwrap(), &first.2[..2]), (200, "image/jpeg", &[0xff, 0xd8][..]));
    let saved = config::outputs().join(file).with_extension("thumb.jpg");
    let info = ffmpeg::probe(&saved).unwrap();
    assert_eq!((info.width, info.height), (Some(270), Some(480)));
    let made = saved.metadata().unwrap().modified().unwrap();
    assert_eq!(thumb(file).2, first.2);
    assert_eq!(saved.metadata().unwrap().modified().unwrap(), made, "küçük resim yeniden çıkarıldı");
    assert_eq!((thumb("yok.mp4").0.as_u16(), thumb(job["result"]["srt"].as_str().unwrap()).0.as_u16()), (404, 400));
    assert_eq!(api.call("DELETE", &format!("/api/assets/{}", ids[0]), None).0, 400);
    p["plan"]["scenes"][2]["source_ref"] = json!("Örnek eser, s. 1");
    p["plan"]["scenes"][2]["verified"] = json!(true);
    assert_eq!(api.save(&p, None).1["draft"], false);
    assert_eq!(std::fs::read_dir(config::temp()).unwrap().count(), 0);
}

/// Gerçek kaynağa bağlanır, bu yüzden elle çalıştırılır: cargo test --test studyo -- --ignored --nocapture
#[test]
#[ignore = "internete bağlanır"]
fn live_nature_videos() {
    local_ffmpeg();
    let _scratch = Scratch::new();
    db::init().unwrap();
    for query in ["waterfall", "rain", "forest"] {
        let found = stock::search("commons", query, 1).unwrap();
        println!("{query}: {} video", found.len());
        for i in found.iter().take(4) { println!("  {} | {} sn | {}x{} | {}", i["title"], i["duration"], i["width"], i["height"], i["license"]); }
        assert!(!found.is_empty());
    }
    let mut found = stock::search("commons", "waterfall", 1).unwrap();
    found.sort_by_key(|i| i["duration"].as_f64().unwrap_or(0.0) as i64);
    let began = Instant::now();
    let a = stock::asset(stock::download("commons", found[0]["provider_id"].as_str().unwrap(), &Job::detached()).unwrap()).unwrap();
    println!("indi: {} | {:?}x{:?} {:?} sn | {} | {} | {:.1} sn", a.file, a.width, a.height, a.duration, a.credit, a.license_url, began.elapsed().as_secs_f64());
    std::fs::copy(config::assets().join(&a.file).with_extension("thumb.jpg"), std::env::temp_dir().join("doga-deneme.jpg")).unwrap();
}
