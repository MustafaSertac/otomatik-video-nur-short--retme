//! Servis gerektirmeyen testler.
use studio::modules::projects::{self, Fit, Kind, Plan, Scene, split_text};
use studio::modules::transcripts::parse;
use studio::modules::{blender, cli, hub, render, seed, stock};
use studio::{launcher, text};

const LONG: &str = "Allah'ın rahmeti yağmur gibi toprağa indi, tohum sabırla bekledi ve sonunda ışığa doğru yavaşça uzandı.";
fn scene(id: usize, start: f64, end: f64) -> Scene { Scene { id, start_sec: start, end_sec: end, text: "x".into(), ..Default::default() } }

#[test]
fn fold_keeps_length() {
    let t = "IĞDIR İstanbul ŞÇÖÜ âlîmû ﷺ “Kur’ân” 😀";
    assert_eq!(text::fold(t).chars().count(), t.chars().count());
    assert!(text::fold(t).starts_with("igdir istanbul scou alimu"));
}

#[test]
fn formats() {
    let tmp = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("a.srt", "1\r\n00:00:01,500 --> 00:00:03,000\r\nMerhaba <i>dünya</i>\r\n"),
        ("b.vtt", "WEBVTT\n\n00:01.500 --> 00:03.000 align:start\nMerhaba dünya\n"),
        ("c.json", r#"{"segments":[{"start_ms":1500,"end_ms":3000,"metin":"Merhaba dünya"}]}"#),
        ("d.csv", "baslangic;bitis;metin\n1,5;3;Merhaba dünya\n"),
        ("e.jsonl", "{\"start\":1.5,\"end\":3,\"text\":\"Merhaba dünya\"}\n"),
    ] {
        let path = tmp.path().join(name);
        std::fs::write(&path, body).unwrap();
        let rows = parse(&path).unwrap();
        assert_eq!((rows.len(), rows[0].start, rows[0].end, rows[0].text.as_str()), (1, 1.5, 3.0, "Merhaba dünya"), "{name}");
    }
    for body in ["{}", r#"[{"text":"x"}]"#, r#"[{"start":"nan","end":2,"text":"x"}]"#] {
        let path = tmp.path().join("x.json");
        std::fs::write(&path, body).unwrap();
        assert!(parse(&path).is_err(), "{body}");
    }
}

#[test]
fn arabic_marks_are_ignored() {
    let t = "De ki: بِسْمِ اللّٰهِ";
    assert!(text::tokenize(t).contains(&"بسم".to_string()));
    let [a, b] = text::highlight(t, &text::terms("بسم"))[0];
    assert_eq!(text::tokenize(&t.chars().skip(a).take(b - a).collect::<String>()), ["بسم"]);
}

#[test]
fn query_cannot_break_out() {
    let safe = regex::Regex::new(r"^[a-z0-9'*:A&|()<># -]+$").unwrap();
    for t in ["a' | 'b", "\\ & !( :*", "\"", "x:*A <-> 'y"] {
        let wanted = text::terms(t);
        if !wanted.is_empty() { let q = text::tsquery(&wanted, Some("b'; drop"), true); assert!(safe.is_match(&q), "{q}"); }
    }
}

#[test]
fn split() {
    let parts = split_text(LONG, projects::LINE);
    assert_eq!(parts.join(" "), LONG);
    assert!(parts.iter().all(|p| p.chars().count() <= projects::LINE));
    assert_eq!(split_text(&"a".repeat(100), projects::LINE), ["a".repeat(100)]);
}

#[test]
fn plan_rules() {
    let quote = Scene { kind: Kind::Quote, verified: true, ..scene(1, 0.0, 1.0) };
    assert!(projects::check(Plan::new(vec![quote.clone()]), 1.0).is_err());
    assert!(projects::check(Plan::new(vec![Scene { source_ref: "Eser, s. 1".into(), ..quote }]), 1.0).is_ok());
    assert!(projects::check(Plan::new(vec![scene(1, 0.0, 1.0), scene(2, 1.5, 2.0)]), 2.0).is_err());
    assert!(projects::check(Plan::new(vec![scene(1, 0.0, 1.0)]), 2.0).is_err());
    assert!(projects::check(Plan::new(vec![scene(1, 0.0, f64::NAN)]), 2.0).is_err());
}

#[test]
fn download_hosts() {
    for url in ["http://videos.pexels.com/a", "https://evilpexels.com/a", "https://127.0.0.1/a", "https://pexels.com@evil.com/a"] {
        assert!(stock::guard(url).is_err(), "{url}");
    }
    assert!(stock::guard("https://videos.pexels.com/a").is_ok());
}

#[test]
fn shots_merge_and_count() {
    let with = |s: Scene| Scene { asset_id: Some(1), fit: Fit::Cover, ..s };
    let out = render::shots(&[with(scene(1, 0.0, 1.01)), with(scene(2, 1.01, 2.02)), scene(3, 2.02, 3.0)]);
    assert_eq!((out.len(), out.iter().map(|s| s.frames).sum::<i64>()), (2, 90));
}

#[test]
fn sentences_from_words() {
    let w = |a, b, t: &str| (a, b, t.to_string());
    let rows = hub::sentences(&[w(0.0, 0.4, " Prof."), w(0.4, 0.8, " Dr."), w(0.8, 1.2, " Ahmet"), w(1.2, 1.6, " Bey'"), w(1.6, 1.8, "in"), w(1.8, 2.4, " dersi."),
        w(2.5, 3.0, " İkinci"), w(3.0, 3.4, " söz"), w(3.4, 3.8, " burada"), w(5.4, 6.0, " duraklamadan"), w(6.0, 6.5, " sonra")]);
    assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Prof. Dr. Ahmet Bey'in dersi.", "İkinci söz burada", "duraklamadan sonra"]);
    assert!(rows.iter().all(|r| r.words.len() == r.text.split(' ').count()));
    let long = hub::sentences(&(0..70).map(|i| (i as f64, i as f64 + 0.5, format!(" k{i}"))).collect::<Vec<_>>());
    assert!(long.iter().all(|r| r.end - r.start <= 15.0));
    assert_eq!(long.iter().map(|r| r.words.len()).sum::<usize>(), 70);
}

#[test]
fn layout_marks_missing_sentences() {
    let s = Some;
    let out = hub::layout(&[(0, 2.0, s(1.0), s(3.0)), (1, 1.0, s(3.5), s(4.5)), (4, 1.0, s(9.0), s(10.0)), (5, 1.0, s(30.0), s(31.0))]);
    assert_eq!(out, [(0.0, false), (2.5, false), (5.5, true), (7.7, false)]);
}

#[test]
fn env_is_filled_once_and_other_lines_stay() {
    let first = launcher::fill_env("# not\nPEXELS_API_KEY=abc\nPOSTGRES_PASSWORD=\nREDIS_PASSWORD=var", || "gizli".into());
    assert_eq!(first, "# not\nPEXELS_API_KEY=abc\nPOSTGRES_PASSWORD=gizli\nREDIS_PASSWORD=var\nMINIO_ACCESS_KEY=video-ekibi\nMINIO_SECRET_KEY=gizli\n");
    assert_eq!(launcher::fill_env(&first, || "baska".into()), first);
}

#[test]
fn cli_commands_run_inside_the_container() {
    use studio::modules::cli::shown;
    assert_eq!(shown("curl -fsSL https://a.b/c.sh | bash", true), "docker compose exec studyo sh -c \"curl -fsSL https://a.b/c.sh | bash\"");
    assert_eq!(shown("claude auth login", false), "claude auth login");
}

#[test]
fn card_drawing_is_detected() {
    use studio::modules::animate::needs_card;
    for code in ["import * as THREE from 'three';", "import { X } from \"three/addons/x.js\"", "c.getContext('webgl2')", "new THREE.WebGLRenderer()"] { assert!(needs_card(code), "{code}"); }
    assert!(!needs_card("const x = c.getContext('2d'); // three yerine düz çizim"));
}

#[test]
fn local_ai_is_reached_from_the_container() {
    use studio::modules::ai::reach;
    assert_eq!(reach("http://127.0.0.1:11434/api/chat", "host.docker.internal"), "http://host.docker.internal:11434/api/chat");
    assert_eq!(reach("http://localhost:1234/v1/chat/completions", "host.docker.internal"), "http://host.docker.internal:1234/v1/chat/completions");
    assert_eq!(reach("https://api.openai.com/v1", "host.docker.internal"), "https://api.openai.com/v1");
    assert_eq!(reach("http://127.0.0.1:11434/api/chat", ""), "http://127.0.0.1:11434/api/chat");
}

#[test]
fn seed_has_no_talk_text_or_local_paths() {
    if seed::folder().join("kayitlar.jsonl.gz").is_file() { seed::audit().unwrap(); }
}

#[test]
fn animation_guards() {
    use studio::modules::animate::{Code, foreign, lint, patch};
    assert!(lint("window.render = t => ctx.moveTo(Math.sin(t), 0)").is_empty());
    for bad in ["Math.random()", "fetch('x')", "location = 'x'", "import x from 'https://a.b/c.js'", "eval('1')", "new WebSocket('x')"] { assert!(!lint(bad).is_empty(), "{bad}"); }
    let said = "Bir avuç toprağa bir tohum bıraktım.";
    assert!(foreign(&["tohum".into(), "Toprak".into()], said).is_empty());
    assert_eq!(foreign(&["Buraya abone ol".into()], said).len(), 1);
    let fix = serde_json::json!([{"eski": "r = 2", "yeni": "r = 3"}]);
    let code = |parts: &str, film: &str| Code { parts: parts.into(), film: film.into() };
    assert_eq!(patch(&code("", "let r = 2;"), &fix).unwrap(), code("", "let r = 3;"));
    assert_eq!(patch(&code("let r = 2;", "bos"), &fix).unwrap(), code("let r = 3;", "bos"));
    for (parts, film) in [("", "r = 2; r = 2"), ("r = 2", "r = 2"), ("", "bos")] { assert!(patch(&code(parts, film), &fix).is_err()); }
    // Hazır parçalar filme bağlı olamaz; film onları kullanmak zorundadır.
    let film = "import { zemin } from './parcalar.js'; window.DUR = FILM.sure;";
    assert!(code("export const zemin = 1;", film).lint().is_empty() && code("", "window.DUR = FILM.sure;").lint().is_empty());
    assert_eq!(code("export const son = window.FILM.sure;", film).lint().len(), 1);
    assert_eq!(code("export const zemin = 1;", "window.DUR = 1;").lint().len(), 1);
    assert!(!code("export const x = Math.random();", film).lint().is_empty());
}

#[test]
fn printed_page_and_captions() {
    use studio::modules::steps::{Token, scenes, unmatched};
    let page = "Ey insan! Sab-\nır et, çünkü her şe¬yin bir hikmeti var.";
    assert!(unmatched(&["Sabır et, çünkü her şeyin bir hikmeti var.".into()], page).is_empty());
    assert_eq!(unmatched(&["Sabırsız ol.".into()], page).len(), 1);
    let words: Vec<Token> = "bir iki üç dört".split(' ').enumerate().map(|(i, w)| Token { text: w.into(), at: i as f64, exact: false }).collect();
    let list = scenes(&words, &[2], &[], 4.0, &[(1.8, 2.1)]);
    assert_eq!((list.len(), list[0].text.as_str(), list[1].text.as_str(), list[1].end_sec), (2, "bir iki", "üç dört", 4.0));
    assert!((list[1].start_sec - 2.0).abs() < 0.3 && !list[1].estimated);
}

#[test]
fn env_keeps_other_lines() {
    use studio::modules::settings::replace;
    let text = "# not\nPOSTGRES_PASSWORD=a\nPEXELS_API_KEY=eski\n";
    assert_eq!(replace(text, "PEXELS_API_KEY", "yeni"), "# not\nPOSTGRES_PASSWORD=a\nPEXELS_API_KEY=yeni\n");
    assert_eq!(replace("A=1\nAI_KEY_3=x\n", "AI_KEY_3", ""), "A=1\n");
}

#[test]
fn nature_videos_are_free_to_use() {
    assert_eq!(stock::nature("ocean waves sunset"), ["oceans", "sunsets"]);
    assert_eq!(stock::nature("Butterflies"), ["butterflies"]);
    assert_eq!(stock::nature("yağmur"), ["rain"]);
    assert!(stock::nature("office desk").is_empty());
    let page = |id: i64, license: &str, seconds: f64, side: i64| serde_json::json!({"pageid": id, "title": "File:Orman, sabah.webm", "videoinfo": [{"width": 1920, "height": side, "duration": seconds,
        "url": "https://upload.wikimedia.org/a.webm?utm=1", "descriptionurl": "https://commons.wikimedia.org/wiki/File:a.webm", "user": "u",
        "derivatives": [{"type": "video/webm; codecs=\"vp9, opus\"", "width": 1920, "height": 1080, "src": "https://upload.wikimedia.org/a.1080p.webm"}, {"type": "application/x-mpegurl", "width": 1920, "height": 1080, "src": "https://x/a.m3u8"}],
        "extmetadata": {"LicenseShortName": {"value": license}, "Artist": {"value": "<a href='#'>Ali &amp; Veli</a>"}}}]});
    let pages: serde_json::Map<_, _> = [page(1, "CC BY 4.0", 20.0, 1080), page(2, "CC BY-SA 4.0", 20.0, 1080), page(3, "CC0", 2.0, 1080), page(4, "Public domain", 20.0, 480), page(5, "Public domain", 20.0, 2160), page(6, "CC BY-NC 4.0", 20.0, 1080)]
        .into_iter().map(|p| (p["pageid"].to_string(), p)).collect();
    let found = stock::commons_items(&serde_json::json!({"query": {"pages": pages}}));
    assert_eq!(found.iter().map(|i| i.provider_id.as_str()).collect::<Vec<_>>(), ["1", "5"]);
    assert_eq!((found[0].credit.as_str(), found[0].download.as_deref()), ("Ali & Veli / Wikimedia Commons / CC BY 4.0", Some("https://upload.wikimedia.org/a.1080p.webm")));
    assert!(stock::guard("https://upload.wikimedia.org/a.webm").is_ok() && stock::guard("https://wikimedia.org.example.com/a.webm").is_err());
}

#[test]
fn walking_feet_stay_planted() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("server");
    let root = if root.is_dir() { root } else { env!("CARGO_MANIFEST_DIR").into() };
    let out = std::process::Command::new("node").arg(root.join("tests/hareket.mjs")).arg(root.join("kits/hareket.js")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn blender_advice() {
    let level = |gpu: &str, frame, free, installed| blender::advice(gpu, frame, free, installed).0;
    let room = 50 << 30;
    assert_eq!(level("NVIDIA GeForce GTX 1650; Intel(R) UHD Graphics", None, room, false), "onerilir");
    assert_eq!(level("Intel(R) UHD Graphics", None, room, false), "onerilmez");
    assert_eq!(level("", None, room, false), "olur");
    assert_eq!(level("NVIDIA GeForce RTX 4070", None, 1 << 30, false), "onerilmez", "disk dolu");
    // Ölçüm ekran kartı adından önce gelir.
    assert_eq!((level("NVIDIA", Some(5.0), room, true), level("Intel", Some(0.5), room, true), level("", Some(1.5), room, true)), ("onerilmez", "onerilir", "olur"));
}

#[test]
fn blender_shots() {
    use serde_json::{Value, json};
    let ends = [5.0, 9.0, 14.0, 20.0];
    let shot = |a: i32, b: i32, s: &str| json!({"ilk": a, "son": b, "sahne": s, "renk": "gece", "neden": "x"});
    let check = |list: Vec<Value>| blender::check(&json!({"cekimler": list}), &ends);
    let good = check(vec![shot(1, 2, "deniz"), shot(3, 3, "yok"), shot(4, 4, "deniz")]).unwrap();
    assert_eq!((good[0].seconds, good[1].scene.is_none(), blender::fit(&good).0), (9.0, true, "onerilir"));
    for bad in [vec![shot(1, 2, "deniz")], vec![shot(2, 4, "deniz")], vec![shot(1, 4, "deniz")], vec![shot(1, 2, "import os"), shot(3, 4, "yok")], vec![shot(1, 2, "deniz"), shot(3, 4, "deniz")]] {
        assert!(check(bad.clone()).is_err(), "{bad:?}");
    }
    assert_eq!(blender::fit(&check(vec![shot(1, 3, "yok"), shot(4, 4, "dunya")]).unwrap()).0, "onerilmez");
}

/// Arşivdeki yol kurulum klasörünün dışına çıkamaz; sürüm klasörü atlanır.
#[test]
fn blender_archive() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let pack = |name: &str| {
        let path = tmp.path().join("a.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        path
    };
    let (out, job) = (tmp.path().join("kur"), studio::modules::jobs::Job::detached());
    blender::unpack(&pack("blender-5/lib/a.txt"), &out, &job).unwrap();
    assert!(out.join("lib/a.txt").is_file());
    assert!(blender::unpack(&pack("../../kacak.txt"), &out, &job).is_err());
}

#[test]
fn old_driver_is_explained() {
    assert_eq!(studio::ffmpeg::needed_driver("Required: 13.1 Found: 11.1\nThe minimum required Nvidia driver for nvenc is 610.00 or newer"), Some("610.00"));
    assert_eq!(studio::ffmpeg::needed_driver("Cannot load nvcuda.dll"), None);
}

/// Eski film kodla ikiye ayrılır: çizimler taşınır, sahneler kalır, iki hâl aynı kareyi verir; bozulursa dosya çıkmaz.
#[test]
fn old_film_is_split() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let parser = root.join("../frontend/node_modules/typescript/lib/typescript.js");
    assert!(parser.is_file(), "Önce npm --prefix frontend ci çalıştırın.");
    let tmp = tempfile::tempdir().unwrap();
    let (lib, work) = (tmp.path().join("lib"), tmp.path().join("is"));
    for d in [&lib.join("core/render"), &work] { std::fs::create_dir_all(d).unwrap(); }
    std::fs::write(tmp.path().join("package.json"), r#"{"type":"module"}"#).unwrap();
    // Tarayıcı yerine filmi Node içinde çalıştıran sahte sayfa; kare, çizilen değerdir.
    std::fs::write(lib.join("core/render/page.mjs"), "import fs from 'fs'; import { pathToFileURL } from 'url';
export const closeServer = () => {};
export const openDemo = async d => { globalThis.window = globalThis; (0, eval)(fs.readFileSync(d + '/veri.js', 'utf8')); await import(pathToFileURL(d + '/film.js')); return { page: { evaluate: async (f, t) => f(t), screenshot: async () => Buffer.from(JSON.stringify(window.KARE)) }, browser: { close: async () => {} } }; };").unwrap();
    for f in ["index.html", "hareket.js"] { std::fs::write(work.join(f), "").unwrap(); }
    let run = |film: &str| {
        let source = tmp.path().join("eski.js");
        std::fs::write(&source, format!("{film}\nconst dolgu = `{}`;\n", "x".repeat(3200))).unwrap();
        let _ = std::fs::remove_file(work.join("parcalar.js"));
        let out = std::process::Command::new("node").arg(root.join("kits/parcala.mjs")).args([&lib, &parser, &source, &work]).output().unwrap();
        (out.status.success(), std::fs::read_to_string(work.join("parcalar.js")).unwrap_or_default(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    let (ok, parts, log) = run("const FILM = window.FILM, W = 10;\nlet T = 0, sayi = 1; // FILM zamanı\nfunction kutu(x) { return x * W + T + sayi; }\nfunction s1(t) { return kutu(t); }\nconst sahneler = [t => s1(t), t => kutu(1), t => kutu(t + FILM.sure)];\nwindow.DUR = FILM.sure;\nwindow.render = T0 => { T = T0; sayi += 2; sayi--; sayi = 3; window.KARE = sahneler[Math.floor(T0) % 3](T0); };\nwindow.render(0);");
    assert!(ok, "{log}");
    assert!(parts.contains("function kutu") && parts.contains("const W = 10") && parts.contains("ata_T"), "{parts}");
    assert!(!parts.contains("FILM") && !parts.contains("function s1") && !parts.contains("sahneler"), "{parts}");
    let film = std::fs::read_to_string(work.join("yeni0/film.js")).unwrap();
    assert!(film.contains("function s1") && film.contains("ata_T(T0)") && !film.contains("function kutu"), "{film}");
    // Kareler farklıysa (burada her açılışta değişen sayaç) parça dosyası çıkmaz.
    let (ok, parts, log) = run("globalThis.N = (globalThis.N || 0) + 1;\nwindow.render = t => { window.KARE = [t, globalThis.N]; };");
    assert!(!ok && parts.is_empty() && log.contains("aynı kareyi çizmedi"), "{log}");
}

#[test]
fn cli_replies() {
    let codex = cli::program("codex-cli").unwrap();
    assert!(codex.read_status(true, "Logged in using ChatGPT").0 && !codex.read_status(false, "Not logged in").0);
    let (ok, note) = codex.read_status(true, "API key configured - sk-***");
    assert!(!ok && note.contains("ücret"), "ücretli anahtar hazır sayılmamalı");
    let open = cli::program("opencode-cli").unwrap();
    assert!(open.read_status(true, "1 credentials").0 && open.read_status(true, "10 credentials").0 && !open.read_status(true, "0 credentials").0);
    // Geçici bağlantı uyarısı, iş bittiyse hata değildir.
    let text = "{\"type\":\"error\",\"message\":\"Reconnecting\"}\n{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"{\\\"ok\\\":true}\"}}\n{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":5,\"output_tokens\":2}}";
    let Ok(r) = cli::codex_answer(text, "", "m") else { panic!("yanıt okunmalı") };
    assert!(r.value["ok"] == true && r.input == 5 && r.output == 2);
    for (said, word) in [("Claude Code can't use your subscription, a payment is past due", "aboneliğiniz"), ("This API key has expired.", "süresi dolmuş")] {
        let e = studio::error::Error::from(cli::fail(open, said)).to_string();
        assert!(e.contains(word), "{e}");
    }
    let line = |small: &str, e: &str| format!("level=ERROR message=\"stream error\" small={small} error.error=\"{e}\"");
    assert!(cli::opencode_watch(&line("false", "Free usage limit reached")).is_some());
    assert!(cli::opencode_watch(&line("true", "Free usage limit reached")).is_none() && cli::opencode_watch(&line("false", "socket closed")).is_none());
}
