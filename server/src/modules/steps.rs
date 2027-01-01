//! Akış adımları. Yapay zekâ seçer ve önerir, kod doğrular: saniye, alıntı, kaynak ve lisans yapay zekâdan alınmaz.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

use serde_json::{Value, json};

use super::ai::{self, Ask, Prompt, Used};
use super::archive::{self, Scope};
use super::flows::{Config, Outcome, Run, Visual};
use super::jobs::Job;
use super::projects::{self, Plan, Scene};
use super::transcripts::Word;
use super::{align, hub, render, stock, tools};
use crate::error::Result;
use crate::text::{collapse, fold, head, round3};
use crate::{args, config, db, ffmpeg, invalid, media};

const SYSTEM: &str = include_str!("../../prompts/genel.md");

/// Akış başlamadan eksik bağlantı varsa söyler.
pub fn preflight(config: &Config) -> Result<()> {
    if ["stok", "karisik"].contains(&config.visual.kind.as_str()) && !stock::providers().iter().any(|p| p["ready"] == true && !p["env"].is_null()) {
        return Err(invalid!("Doğa videoları için Ayarlar sayfasında bir kez Wikimedia iletişim bilginizi yazın ya da Pexels veya Pixabay anahtarı girin."));
    }
    if config.visual.kind == "animasyon" && !super::styles::installed() {
        return Err(invalid!("Animasyon için çizim kütüphanesi kurulu değil. “Kütüphaneyi kur” düğmesine basın veya başka bir görüntü seçin."));
    }
    if config.visual.kind == "blender" && config.visual.style == super::blender::OWN { super::blender::ready()?; }
    if !config.voice.is_empty() { tools::ready("ses")?; }
    if ["gorsel", "video"].contains(&config.visual.kind.as_str()) { tools::ready(&config.visual.kind)?; }
    let all = db::list("SELECT * FROM connections ORDER BY id", &[])?.into_iter().map(serde_json::from_value).collect::<std::result::Result<Vec<ai::Connection>, _>>()?;
    let mut access = ai::access()?;
    if !config.access.is_empty() { access.method = config.access.clone(); }
    ai::route(&access, &all, None)?;
    Ok(())
}

pub fn execute(run: &Run, step: &str, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    match step {
        "konu" => topic(run, job, used),
        "kesit" => clip(run, job, used),
        "kaynak" => source(run, job),
        "senaryo" => script(run, job, used),
        "kontrol" => review(run, job, used),
        "ses" => voice(run, job, used),
        "goruntu" => visual(run, job, used),
        "uretim" => {
            let visual = run.output("goruntu")?;
            if visual["kind"] == "animasyon" { super::animate::film(run, &visual, job)?; }
            if visual["kind"] == "blender" { super::blender::film(run, &visual, job)?; }
            let p = projects::get(project(run)?)?;
            Ok(Outcome::Done(render::render(p.id, p.version, job)?))
        }
        "teslim" => deliver(run, job),
        _ => Err(invalid!("Adım bulunamadı.")),
    }
}

fn project(run: &Run) -> Result<i64> { run.project_id.ok_or_else(|| invalid!("Bu üretimin projesi silinmiş. Senaryo adımını yeniden yapın.")) }

#[allow(clippy::too_many_arguments)]
pub(super) fn ask<T>(run: &Run, step: &str, job: &Job, used: &mut Vec<Used>, task: &str, data: &str, schema: Value, check: impl Fn(Value) -> Result<T>) -> Result<T> {
    let notes = run.notes(step)?;
    let mut user = format!("{task}\n\n");
    if !notes.is_empty() { user += &format!("Kullanıcının ek isteği:\n{notes}\n\n"); }
    // Döküm içindeki talimat gibi görünen metin görev değildir.
    user += &format!("<veri>\n{}\n</veri>", data.replace("</veri>", ""));
    let prompt = Prompt { system: SYSTEM.into(), user, schema, ..Default::default() };
    ai::ask(&Ask { step, run: Some(run.id), access: Some(&run.config.access), connection: run.config.step(step).connection, job }, &prompt, used, check)
}

pub(super) fn object(fields: Value) -> Value {
    let names: Vec<&String> = fields.as_object().unwrap().keys().collect();
    json!({"type": "object", "additionalProperties": false, "required": names, "properties": fields})
}
fn strings(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|t| t.as_str()).map(collapse).filter(|t| !t.is_empty()).collect() }
fn text(v: &Value) -> String { collapse(v.as_str().unwrap_or("")) }

// ---- 1. Konu ----

fn topic(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    job.update(0.1, "Arama ifadeleri çıkarılıyor");
    let queries = ask(run, "konu", job, used, include_str!("../../prompts/konu.md"), &format!("Konu: {}", run.topic),
        object(json!({"ifadeler": {"type": "array", "items": {"type": "string"}}})), |v| {
            let mut list = strings(&v["ifadeler"]);
            list.retain(|q| !crate::text::terms(q).is_empty() && q.chars().count() <= 80);
            list.truncate(8);
            if list.len() < 3 { return Err(invalid!("En az 3 arama ifadesi gerekli.")); }
            Ok(list)
        })?;
    Ok(Outcome::Done(json!({"queries": queries})))
}

// ---- 2. Kesit ----

#[derive(Clone)]
struct Line { recording: i64, start: f64, end: f64, text: String, gap: bool, page: Option<i32>, place: usize }

fn closed(t: &str) -> bool { t.trim_end_matches(['"', '”', '’', '»', ')']).ends_with(['.', '!', '?', '…']) }

/// Daha önce kullanılan kesitle yarıdan fazla örtüşüyor mu?
fn taken(used: &[(i64, f64, f64)], recording: i64, start: f64, end: f64) -> bool {
    used.iter().any(|u| u.0 == recording && u.2.min(end) - u.1.max(start) > (end - start) * 0.5)
}

/// Aday aralığı cümle sınırına tamamlar ve kuralları denetler.
fn settle(lines: &[Line], first: usize, last: usize, low: f64, high: f64) -> Result<(usize, usize)> {
    if first > last || last >= lines.len() || lines[first].place != lines[last].place { return Err(invalid!("{first}-{last}: ilk ve son cümle aynı bölümden olmalı.")); }
    let (mut a, mut b, place) = (first, last, lines[first].place);
    while a > 0 && lines[a - 1].place == place && !lines[a].gap && !closed(&lines[a - 1].text) && first - a < 3 { a -= 1; }
    while b + 1 < lines.len() && lines[b + 1].place == place && !lines[b + 1].gap && !closed(&lines[b].text) && b - last < 3 { b += 1; }
    if lines[a + 1..=b].iter().any(|l| l.gap) { return Err(invalid!("{first}-{last}: aralığın içinde kayıtta bulunmayan bir cümle var.")); }
    let length = lines[b].end - lines[a].start;
    if !(low..=high).contains(&length) { return Err(invalid!("{first}-{last}: süre {length:.0} saniye, {low:.0} ile {high:.0} arasında olmalı.")); }
    Ok((a, b))
}

fn clip(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    job.update(0.0, "Arşiv taranıyor");
    let queries = strings(&run.output("konu")?["queries"]);
    let scope = Scope { source: Some(run.config.source.clone()).filter(|s| !s.is_empty()), ..Default::default() };
    // İfadelerin sonuçlarını sıralarına göre birleştir: birden çok ifadede çıkan yer öne geçer.
    let mut spots: Vec<(i64, f64, f64)> = Vec::new(); // kayıt, zaman, puan
    for q in queries.iter().chain([&run.topic]) {
        for (rank, hit) in archive::search(q, 25, 0, &scope)?.as_array().into_iter().flatten().enumerate() {
            let (id, at, score) = (hit["recording_id"].as_i64().unwrap_or(0), hit["start"].as_f64().unwrap_or(0.0), 1.0 / (rank as f64 + 5.0));
            match spots.iter_mut().find(|s| s.0 == id && (s.1 - at).abs() < 60.0) { Some(s) => s.2 += score, None => spots.push((id, at, score)) }
        }
    }
    let before: Vec<(i64, f64, f64)> = db::conn()?.query("SELECT recording_id,start,\"end\" FROM projects WHERE id IS DISTINCT FROM $1", &[&run.project_id])?.iter().map(|r| (r.get(0), r.get(1), r.get(2))).collect();
    let wide = run.config.target;
    spots.retain(|s| !taken(&before, s.0, s.1 - 2.0, s.1 + 8.0));
    spots.sort_by(|a, b| b.2.total_cmp(&a.2));
    spots.truncate(8);
    if spots.is_empty() { return Ok(Outcome::Look(json!({"candidates": [], "choice": null}), "Arşivde bu konuda yeni bir yer bulunamadı. Konuyu değiştirin veya “konu” adımına not yazıp yeniden yapın.".into())); }

    let (mut lines, mut data, mut titles) = (Vec::<Line>::new(), String::new(), HashMap::<i64, Value>::new());
    for (place, (id, at, _)) in spots.iter().enumerate() {
        let info = db::one("SELECT id,title,source,speaker,book_uid,duration FROM recordings WHERE id=$1", &[id])?.unwrap_or_default();
        data += &format!("\n## Bölüm {} ({}: {})\n", place + 1, if info["source"] == "kitap" { "kitap okuması" } else { "sohbet" }, text(&info["title"]));
        titles.insert(*id, info);
        for r in db::conn()?.query("SELECT start,\"end\",text,gap,page FROM segments WHERE recording_id=$1 AND \"end\">$2 AND start<$3 ORDER BY start,id", &[id, &(at - wide), &(at + wide * 1.8)])? {
            let line = Line { recording: *id, start: r.get(0), end: r.get(1), text: collapse(r.get(2)), gap: r.get::<_, i32>(3) == 1, page: r.get(4), place };
            if line.gap { data += "(kayıtta eksik cümle)\n"; }
            data += &format!("[{}] {} ({:.0} sn)\n", lines.len(), line.text, line.end - line.start);
            lines.push(line);
        }
    }
    let (low, high) = ((wide * 0.45).max(10.0), (wide * 1.6).min(projects::MAX_CLIP));
    job.update(0.4, "Kesit adayları seçiliyor");
    let task = include_str!("../../prompts/kesit.md").replace("{konu}", &run.topic).replace("{hedef}", &format!("{wide:.0}")).replace("{en_az}", &format!("{low:.0}")).replace("{en_cok}", &format!("{high:.0}"));
    let schema = object(json!({"adaylar": {"type": "array", "items": object(json!({"ilk": {"type": "integer"}, "son": {"type": "integer"}, "baslik": {"type": "string"}, "gerekce": {"type": "string"}}))}}));
    let found = ask(run, "kesit", job, used, &task, &data, schema, |v| {
        let (mut out, mut problems): (Vec<Value>, Vec<String>) = Default::default();
        for c in v["adaylar"].as_array().into_iter().flatten() {
            let (first, last) = (c["ilk"].as_u64().unwrap_or(u64::MAX) as usize, c["son"].as_u64().unwrap_or(u64::MAX) as usize);
            if first >= lines.len() || last >= lines.len() { problems.push(format!("{first}-{last}: böyle bir cümle numarası yok.")); continue; }
            let (a, b) = match settle(&lines, first, last, low, high) { Ok(r) => r, Err(e) => { problems.push(e.to_string()); continue; } };
            let (from, to) = (&lines[a], &lines[b]);
            if taken(&before, from.recording, from.start, to.end) { problems.push(format!("{first}-{last}: bu bölüm daha önce kullanıldı.")); continue; }
            if out.iter().any(|o| taken(&[(o["recording_id"].as_i64().unwrap(), o["start"].as_f64().unwrap(), o["end"].as_f64().unwrap())], from.recording, from.start, to.end)) { continue; }
            let info = &titles[&from.recording];
            out.push(json!({"recording_id": from.recording, "start": round3(from.start), "end": round3((to.end + 0.35).min(info["duration"].as_f64().unwrap_or(to.end))),
                "text": lines[a..=b].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" "), "title": head(&text(&c["baslik"]), 120), "reason": head(&text(&c["gerekce"]), 400),
                "recording_title": info["title"], "source": info["source"], "page": from.page}));
        }
        out.truncate(5);
        if out.is_empty() { return Err(invalid!("Geçerli aday yok. {}", problems.join(" "))); }
        Ok(out)
    })?;
    Ok(Outcome::Done(json!({"candidates": found, "choice": 0})))
}

// ---- 3. Kaynak ----

struct Clip { recording: i64, start: f64, end: f64, kind: String }
fn chosen(run: &Run) -> Result<Clip> {
    let out = run.output("kesit")?;
    let c = &out["candidates"][out["choice"].as_u64().unwrap_or(0) as usize];
    let id = c["recording_id"].as_i64().ok_or_else(|| invalid!("Seçilmiş kesit yok. Kesit adımını yeniden yapın."))?;
    Ok(Clip { recording: id, start: c["start"].as_f64().unwrap_or(0.0), end: c["end"].as_f64().unwrap_or(0.0), kind: text(&c["source"]) })
}

/// Basılı sayfada bulunmayan cümleler. Bölünmüş kelime ve noktalama farkı sayılmaz.
pub fn unmatched(sentences: &[String], page: &str) -> Vec<String> {
    let flat = |t: &str| fold(t).chars().filter(|c| crate::text::is_word(*c)).collect::<String>();
    let page = flat(page);
    sentences.iter().filter(|s| { let s = flat(s); !s.is_empty() && !page.contains(&s) }).cloned().collect()
}

fn source(run: &Run, job: &Job) -> Result<Outcome> {
    let c = chosen(run)?;
    job.update(0.0, "Ses hazırlanıyor");
    hub::ensure(c.recording, job)?;
    if c.kind != "kitap" {
        return Ok(Outcome::Done(json!({"kind": "sohbet", "ref": "", "note": "Sohbet kaydı. Söz konuşmacıya aittir, kitaptan alıntı olarak gösterilmez."})));
    }
    let mut conn = db::conn()?;
    let rows = conn.query("SELECT s.text,s.page FROM segments s WHERE s.recording_id=$1 AND s.\"end\">$2::float8+.05 AND s.start<$3::float8-.05 ORDER BY s.start,s.id", &[&c.recording, &c.start, &c.end])?;
    let sentences: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    let numbers: Vec<i32> = rows.iter().filter_map(|r| r.get(1)).collect();
    let (Some(first), Some(last)) = (numbers.iter().min().copied(), numbers.iter().max().copied()) else {
        return Ok(Outcome::Look(json!({"kind": "kitap", "ref": "", "missing": sentences}), "Bu bölümün basılı sayfası bilinmiyor. Metni kitaptan kendiniz karşılaştırın.".into()));
    };
    let pages = conn.query("SELECT p.text,b.name FROM pages p JOIN books b ON b.uid=p.book_uid JOIN recordings r ON r.book_uid=p.book_uid WHERE r.id=$1 AND p.page BETWEEN $2 AND $3 ORDER BY p.page",
        &[&c.recording, &(first - 1), &(last + 1)])?;
    let name: String = pages.first().map_or(String::new(), |r| r.get(1));
    let missing = unmatched(&sentences, &pages.iter().map(|r| r.get::<_, &str>(0)).collect::<Vec<_>>().join(" "));
    let place = if first == last { format!("{name}, s. {first}") } else { format!("{name}, s. {first}-{last}") };
    let out = json!({"kind": "kitap", "ref": place, "checked": sentences.len(), "missing": missing});
    if missing.is_empty() { Ok(Outcome::Done(out)) }
    else { Ok(Outcome::Look(out, format!("{} cümle basılı sayfayla birebir eşleşmedi. Dinleyip karşılaştırın; uygunsa onaylayın.", missing.len()))) }
}

// ---- 4. Senaryo ----

/// Kesitteki kelimeler: metin, başlangıç zamanı (kesite göre), zamanı kesin mi
pub struct Token { pub text: String, pub at: f64, pub exact: bool }

pub fn tokens(recording: i64, start: f64, end: f64, quiet: &[(f64, f64)]) -> Result<Vec<Token>> {
    let mut out = Vec::new();
    for r in db::conn()?.query("SELECT start,\"end\",text,words FROM segments WHERE recording_id=$1 AND \"end\">$2::float8+.05 AND start<$3::float8-.05 ORDER BY start,id", &[&recording, &start, &end])? {
        let (from, to, body): (f64, f64, &str) = (r.get(0), r.get(1), r.get(2));
        let words: Vec<Word> = r.get::<_, Option<&str>>(3).map(serde_json::from_str).transpose()?.unwrap_or_default();
        let parts: Vec<&str> = body.split_whitespace().collect();
        let (total, mut done) = (parts.iter().map(|p| p.chars().count() + 1).sum::<usize>() as f64, 0);
        for (i, part) in parts.iter().enumerate() {
            let known = (words.len() == parts.len()).then(|| words[i].0 - start);
            let at = known.unwrap_or_else(|| if i == 0 { from - start } else { align::spoken(done as f64 / total, (from - start).max(0.0), (to - start).min(end - start), quiet) });
            done += part.chars().count() + 1;
            if at >= -0.06 && at < end - start { out.push(Token { text: part.to_string(), at: at.max(0.0), exact: known.is_some() || i == 0 }); }
        }
    }
    Ok(out)
}

/// Bölme yerlerinden sahneleri kurar. Metin özgün kelimelerden gelir, değiştirilemez.
pub fn scenes(tokens: &[Token], cuts: &[usize], ideas: &[String], length: f64, quiet: &[(f64, f64)]) -> Vec<Scene> {
    let wanted: Vec<f64> = cuts.iter().map(|&c| tokens[c].at).collect();
    let times = align::snap(&wanted, quiet, 1.1);
    let mut starts = vec![(0.0, true)];
    starts.extend(times.iter().zip(cuts).map(|((t, sure), &c)| (t.min(length - 0.3), *sure || tokens[c].exact)));
    let bounds: Vec<usize> = [0].into_iter().chain(cuts.iter().copied()).chain([tokens.len()]).collect();
    (0..starts.len()).map(|i| Scene {
        id: i + 1, start_sec: starts[i].0, end_sec: starts.get(i + 1).map_or(length, |s| s.0), estimated: !starts[i].1,
        text: tokens[bounds[i]..bounds[i + 1]].iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "),
        visual: ideas.get(i).cloned().unwrap_or_default(), ..Default::default()
    }).collect()
}

fn script(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let (c, origin) = (chosen(run)?, run.output("kaynak")?);
    hub::ensure(c.recording, job)?;
    let (start, end) = projects::range(c.recording, c.start, c.end)?;
    let length = round3(end - start);
    job.update(0.2, "Duraklamalar bulunuyor");
    let path: String = db::conn()?.query_one("SELECT path FROM recordings WHERE id=$1", &[&c.recording])?.get(0);
    let quiet = align::silences(&media::source(&path)?, start, length)?;
    let tokens = tokens(c.recording, start, end, &quiet)?;
    if tokens.len() < 3 { return Err(invalid!("Bu kesitte yeterli söz yok. Başka bir kesit seçin.")); }
    job.update(0.4, "Senaryo yazılıyor");
    let numbered: String = tokens.iter().enumerate().map(|(i, t)| format!("{i}:{} ", t.text)).collect();
    let schema = object(json!({"baslik": {"type": "string"}, "aciklama": {"type": "string"},
        "sahneler": {"type": "array", "items": object(json!({"ilk": {"type": "integer"}, "fikir": {"type": "string"}}))},
        "kelimeler": {"type": "array", "items": object(json!({"sira": {"type": "integer"}, "anlam": {"type": "string"}}))}}));
    let task = include_str!("../../prompts/senaryo.md").replace("{konu}", &run.topic).replace("{sure}", &format!("{length:.0}")).replace("{son}", &(tokens.len() - 1).to_string());
    let (title, about, cuts, ideas, glossary) = ask(run, "senaryo", job, used, &task, &numbered, schema, |v| {
        let list = v["sahneler"].as_array().cloned().unwrap_or_default();
        let firsts: Vec<usize> = list.iter().map(|s| s["ilk"].as_u64().unwrap_or(u64::MAX) as usize).collect();
        if firsts.first() != Some(&0) || firsts.windows(2).any(|w| w[0] >= w[1]) || firsts.iter().any(|f| *f >= tokens.len()) { return Err(invalid!("Sahnelerin ilk kelime numaraları 0 ile başlamalı, artmalı ve {} değerini geçmemeli.", tokens.len() - 1)); }
        let size = |i: usize| tokens[firsts[i]..firsts.get(i + 1).copied().unwrap_or(tokens.len())].iter().map(|t| t.text.chars().count() + 1).sum::<usize>() - 1;
        let long: Vec<String> = (0..firsts.len()).filter(|i| size(*i) > 95).map(|i| format!("{} ({} harf)", firsts[i], size(i))).collect();
        if !long.is_empty() { return Err(invalid!("Şu kelimeyle başlayan altyazılar 95 harften uzun, bölünmeli: {}", long.join(", "))); }
        let title = head(&text(&v["baslik"]), 90);
        if title.is_empty() { return Err(invalid!("Başlık boş.")); }
        let glossary: Vec<Value> = v["kelimeler"].as_array().into_iter().flatten().filter_map(|k| {
            let word = tokens.get(k["sira"].as_u64()? as usize)?;
            Some(json!({"word": word.text.trim_matches(|c: char| !crate::text::is_word(c)), "meaning": head(&text(&k["anlam"]), 160)}))
        }).take(6).collect();
        Ok((title, head(&text(&v["aciklama"]), 600), firsts[1..].to_vec(), list.iter().map(|s| head(&text(&s["fikir"]), 380)).collect::<Vec<_>>(), glossary))
    })?;
    let list = scenes(&tokens, &cuts, &ideas, length, &quiet);
    let estimated = list.iter().filter(|s| s.estimated).count();
    let plan = projects::check(Plan::new(list), length)?;
    let id = match run.project_id {
        Some(id) => { let old = projects::get(id)?; db::execute("UPDATE projects SET title=$1,recording_id=$2,start=$3,\"end\"=$4,plan=$5,version=version+1,updated=now() WHERE id=$6",
            &[&title, &c.recording, &start, &end, &serde_json::to_string(&plan)?, &old.id])?; id }
        None => { let id = projects::insert(&title, c.recording, start, end, &plan)?.id; db::execute("UPDATE runs SET project_id=$1 WHERE id=$2", &[&id, &run.id])?; id }
    };
    Ok(Outcome::Done(json!({"project_id": id, "title": title, "description": about, "glossary": glossary, "scenes": plan.scenes, "estimated": estimated, "source_ref": origin["ref"]})))
}

// ---- 5. İkinci göz ----

fn review(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    job.update(0.2, "Başlık ve sahneler metinle karşılaştırılıyor");
    let (s, p) = (run.output("senaryo")?, projects::get(project(run)?)?);
    let mut data = format!("Başlık: {}\nAçıklama: {}\n\nÖzgün söz ve sahneler:\n", p.title, text(&s["description"]));
    for scene in &p.plan.scenes { data += &format!("{}. SÖZ: {} | SAHNE: {}\n", scene.id, scene.text, scene.visual); }
    for g in s["glossary"].as_array().into_iter().flatten() { data += &format!("KELİME: {} = {}\n", text(&g["word"]), text(&g["meaning"])); }
    let schema = object(json!({"uygun": {"type": "boolean"}, "itirazlar": {"type": "array", "items": object(json!({"yer": {"type": "string"}, "sorun": {"type": "string"}, "oneri": {"type": "string"}}))}}));
    let issues = ask(run, "kontrol", job, used, include_str!("../../prompts/kontrol.md"), &data, schema, |v| {
        let list = v["itirazlar"].as_array().cloned().unwrap_or_default();
        if (v["uygun"] == true) != list.is_empty() { return Err(invalid!("uygun true ise itiraz listesi boş, false ise dolu olmalı.")); }
        Ok(list)
    })?;
    let out = json!({"ok": issues.is_empty(), "issues": issues.iter().map(|i| json!({"where": text(&i["yer"]), "problem": text(&i["sorun"]), "fix": text(&i["oneri"])})).collect::<Vec<_>>()});
    if issues.is_empty() { return Ok(Outcome::Done(out)); }
    let list = issues.iter().map(|i| format!("{}: {} Öneri: {}", text(&i["yer"]), text(&i["sorun"]), text(&i["oneri"]))).collect::<Vec<_>>().join("\n");
    if run.fixed { return Ok(Outcome::Look(out, "İkinci göz düzeltmeden sonra da itiraz ediyor. İtirazları okuyup karar verin.".into())); }
    Ok(Outcome::Back("senaryo", format!("İkinci gözün itirazlarını gider:\n{}", head(&list, 1500))))
}

// ---- 6. Seslendirme ----

/// Önce ne okunacağını gösterir, izin verilince seslendirip sahneleri yeni sese göre zamanlar.
fn voice(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let p = projects::get(project(run)?)?;
    let mut out = run.output("ses")?;
    if !(out["ask_paid"] == true && out["approved"] == true) {
        out = tools::offer("ses")?;
        out["letters"] = json!(tools::script(&p.plan.scenes).chars().count());
        return Ok(Outcome::Look(out, "Seslendirme ücretli bir serviste üretilecek. Okuyup karar verin.".into()));
    }
    job.update(0.1, &format!("{} metni okuyor", text(&out["tool_name"])));
    let (id, found) = tools::speak(&out, &p.title, &p.plan.scenes, job, used)?;
    // Dosya önceki denemede üretildiyse zamanları da o denemede kaydedilmiştir.
    let found = found.or_else(|| serde_json::from_value(out["starts"].clone()).ok());
    if let Some(s) = &found {
        out["starts"] = json!(s);
        db::execute("UPDATE run_steps SET output=$2 WHERE run_id=$1 AND step='ses'", &[&run.id, &out.to_string()])?;
    }
    job.check()?;
    job.update(0.8, "Altyazılar yeni sese göre zamanlanıyor");
    let path = config::assets().join(stock::asset(id)?.file);
    let spoken = ffmpeg::probe(&path)?.duration.ok_or_else(|| invalid!("Üretilen ses okunamadı."))?;
    let starts = voice_starts(&p.plan.scenes, found, spoken, &path.to_string_lossy())?;
    let name = format!("{}, {}", text(&out["tool_name"]), text(&out["voice_name"]));
    projects::set_voice(&p, id, &name, round3(spoken + 0.35), &starts)?;
    let guessed = starts.iter().filter(|s| s.1).count();
    Ok(Outcome::Done(json!({"kind": "yapay", "asset_id": id, "name": name, "model": out["model"], "duration": spoken, "estimated": guessed, "project_id": p.id})))
}

/// Servis harf zamanı vermediyse sınırlar harf sayısından tahmin edilip duraklamalara oturtulur ve tahmini işaretlenir.
fn voice_starts(scenes: &[Scene], found: Option<Vec<f64>>, spoken: f64, path: &str) -> Result<Vec<(f64, bool)>> {
    let mut starts: Vec<(f64, bool)> = match found.filter(|f| f.len() == scenes.len()) {
        Some(f) => f.into_iter().map(|t| (t, false)).collect(),
        None => {
            let quiet = align::silences(path, 0.0, spoken)?;
            let sizes: Vec<f64> = scenes.iter().map(|s| s.text.chars().count() as f64 + 1.0).collect();
            let (total, mut done) = (sizes.iter().sum::<f64>(), 0.0);
            let wanted: Vec<f64> = sizes.iter().map(|s| { let at = align::spoken(done / total, 0.0, spoken, &quiet); done += s; at }).collect();
            [(0.0, false)].into_iter().chain(align::snap(&wanted[1..], &quiet, 1.1).into_iter().map(|(t, sure)| (t, !sure))).collect()
        }
    };
    starts[0].0 = 0.0;
    for i in 1..starts.len() { starts[i].0 = round3(starts[i].0.max(starts[i - 1].0 + 0.2)); }
    Ok(starts)
}

// ---- 7. Görüntü ----

fn visual(run: &Run, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let id = project(run)?;
    match run.config.visual.kind.as_str() {
        "sor" => Ok(Outcome::Look(json!({"ask": true}), "Bu video için görüntü tercihini seçin.".into())),
        "kitaplik" => Ok(Outcome::Look(json!({"library": true, "project_id": id}), "Sahnelere düzenleyicide kendi görüntülerinizi seçin, sonra onaylayın.".into())),
        "stok" | "karisik" => footage(run, id, job, used),
        kind @ ("gorsel" | "video") => create(run, id, kind, job, used),
        "animasyon" => super::animate::make(run, id, job, used),
        "blender" => super::blender::make(run, id, job, used),
        _ => Ok(Outcome::Done(json!({"kind": "sade"}))),
    }
}

/// Çekimin ilk ve son sahnesi; önceki çekimin bittiği yerden başlamalıdır.
fn span(shot: &Value, before: usize, count: usize) -> Result<(usize, usize)> {
    let (a, b) = (shot["ilk"].as_u64().unwrap_or(0) as usize, shot["son"].as_u64().unwrap_or(0) as usize);
    if a != before + 1 || b < a || b > count { return Err(invalid!("Çekimler 1. sahneden {count}. sahneye kadar boşluksuz sıralanmalı.")); }
    Ok((a, b))
}

/// Yapay zekâ çekimleri tarif eder; kullanıcı izin verince seçili ücretli araç üretir.
fn create(run: &Run, id: i64, kind: &str, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let last = run.output("goruntu")?;
    if last["ask_paid"] == true && last["approved"] == true { return produce(id, last, job, used); }
    let mut out = tools::offer(kind)?;
    let (p, tool, video) = (projects::get(id)?, tools::tool(&text(&out["tool"]))?, kind == "video");
    let (low, high) = if video { (tool.length.0.max(3), tool.length.1) } else { (4, 12) };
    let (count, limit) = (p.plan.scenes.len(), (p.duration / 4.0).ceil().max(1.0) as usize);
    let listing: String = p.plan.scenes.iter().map(|s| format!("{}. ({:.1} sn) SÖZ: {} | FİKİR: {}\n", s.id, s.end_sec - s.start_sec, s.text, s.visual)).collect();
    job.update(0.2, "Çekimler tarif ediliyor");
    let task = include_str!("../../prompts/uret.md").replace("{tur}", if video { "video" } else { "görsel" }).replace("{hareket}", if video { ", yavaş ve tek bir hareket" } else { "" })
        .replace("{en_az}", &low.to_string()).replace("{en_cok}", &high.to_string()).replace("{sinir}", &limit.to_string());
    let schema = object(json!({"uretimler": {"type": "array", "items": object(json!({"ilk": {"type": "integer"}, "son": {"type": "integer"}, "tarif": {"type": "string"}}))}}));
    let picks = ask(run, "goruntu", job, used, &task, &listing, schema, |v| {
        let mut out: Vec<Value> = Vec::new();
        let mut before = 0;
        for s in v["uretimler"].as_array().into_iter().flatten() {
            let (a, b) = span(s, before, count)?;
            let (prompt, length) = (head(&text(&s["tarif"]), 900), p.plan.scenes[b - 1].end_sec - p.plan.scenes[a - 1].start_sec);
            if prompt.chars().count() < 20 { return Err(invalid!("{a}-{b}: tarif çok kısa.")); }
            if b > a && length > high as f64 + 0.5 { return Err(invalid!("{a}-{b}: çekim {length:.0} saniye, en çok {high} olabilir.")); }
            out.push(json!({"first": a, "last": b, "prompt": prompt, "seconds": if video { tools::seconds(tool, length) } else { 0 }}));
            before = b;
        }
        if before != count { return Err(invalid!("Çekimler son sahneye kadar gitmeli.")); }
        if out.len() > limit { return Err(invalid!("En çok {limit} çekim olabilir, {} yazıldı.", out.len())); }
        Ok(out)
    })?;
    out["picks"] = json!(picks);
    out["project_id"] = json!(id);
    Ok(Outcome::Look(out, "Görüntüler ücretli bir serviste üretilecek. Tarifleri okuyup karar verin.".into()))
}

/// Aynı anda istenen fotoğraf sayısı. Beklenen süre servisin yanıtıdır, bu bilgisayarı yormaz. Videolar sırayla üretilir.
const PHOTOS: usize = 4;
type Made<'a> = (&'a Value, std::result::Result<i64, tools::Trouble>, Vec<Used>);

/// Çekimleri en çok `count` tanesi aynı anda olacak biçimde üretir; sonuç çekim sırasındadır.
/// Biri durdurucu hata verirse yenisi başlamaz, ama yoldakiler beklenir: ücreti ödenmiş dosya kaybolmaz.
fn together<'a>(picks: &'a [Value], count: usize, offer: &Value, job: &Job) -> Vec<Made<'a>> {
    let (next, done, halt) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    let tell = |n: usize| job.update(n as f64 / picks.len() as f64, &format!("{} üretiyor: {n} / {} bitti", text(&offer["tool_name"]), picks.len()));
    tell(0);
    let work = || {
        let mut out = Vec::new();
        while !halt.load(SeqCst) && !job.cancelled() {
            let n = next.fetch_add(1, SeqCst);
            let Some(pick) = picks.get(n) else { break };
            let mut log = Vec::new();
            let made = tools::picture(offer, pick, job, &mut log);
            if matches!(made, Err(tools::Trouble::Stop(_))) { halt.store(true, SeqCst); }
            tell(done.fetch_add(1, SeqCst) + 1);
            out.push((n, (pick, made, log)));
        }
        out
    };
    let mut all: Vec<(usize, Made)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..count.min(picks.len())).map(|_| s.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

/// İzin verilen çekimleri üretir ve sahnelere yerleştirir. Biten dosya kaydedilir; sürdürmede yeniden ücret ödenmez.
fn produce(id: i64, offer: Value, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let picks = offer["picks"].as_array().cloned().unwrap_or_default();
    let (mut assets, mut refused, mut stopped) = (Vec::new(), Vec::<String>::new(), None);
    for (pick, made, log) in together(&picks, if offer["kind"] == "video" { 1 } else { PHOTOS }, &offer, job) {
        used.extend(log);
        match made {
            Ok(asset) => { let mut row = pick.clone(); row["asset_id"] = json!(asset); assets.push(row); }
            Err(tools::Trouble::Refused(why)) => refused.push(format!("Sahne {}: {why}", pick["first"])),
            Err(tools::Trouble::Stop(e)) => { stopped.get_or_insert(e); }
        }
    }
    if let Some(e) = stopped { return Err(e); }
    job.check()?;
    if assets.is_empty() && !refused.is_empty() { return Err(invalid!("Hiçbir görüntü üretilemedi. {}", refused[0])); }
    let mut p = projects::get(id)?;
    // Önceki üretimin görüntüsü, bu kez istenmeyen sahnede kalmasın.
    for s in &mut p.plan.scenes {
        s.asset_id = assets.iter().find(|a| (a["first"].as_u64().unwrap_or(0) as usize..=a["last"].as_u64().unwrap_or(0) as usize).contains(&s.id)).and_then(|a| a["asset_id"].as_i64());
        (s.asset_start, s.fit) = (0.0, projects::Fit::Cover);
    }
    projects::save(p.id, p.version, &p.title, p.start, p.end, p.plan)?;
    let out = json!({"kind": offer["kind"], "tool_name": offer["tool_name"], "model": offer["model"], "made": assets, "refused": refused, "project_id": id});
    if refused.is_empty() { Ok(Outcome::Done(out)) } else { Ok(Outcome::Look(out, format!("{} görüntü üretilemedi; o sahnelerde sade zemin kullanılır. Uygunsa onaylayın.", refused.len()))) }
}

fn footage(run: &Run, id: i64, job: &Job, used: &mut Vec<Used>) -> Result<Outcome> {
    let last = run.output("goruntu")?;
    if last["ask_download"] == true && last["approved"] == true { return collect(id, last, job); }
    let p = projects::get(id)?;
    let ready: Vec<String> = stock::providers().iter().filter(|s| s["ready"] == true).map(|s| text(&s["id"])).collect();
    let listing: String = p.plan.scenes.iter().map(|s| format!("{}. ({:.1} sn) SÖZ: {} | FİKİR: {}\n", s.id, s.end_sec - s.start_sec, s.text, s.visual)).collect();
    job.update(0.05, "Görüntü aramaları hazırlanıyor");
    let count = p.plan.scenes.len();
    let schema = object(json!({"cekimler": {"type": "array", "items": object(json!({"ilk": {"type": "integer"}, "son": {"type": "integer"}, "aramalar": {"type": "array", "items": {"type": "string"}}}))}}));
    let shots = ask(run, "goruntu", job, used, include_str!("../../prompts/stok-ara.md"), &listing, schema, |v| {
        let mut out: Vec<(usize, usize, Vec<String>)> = Vec::new();
        for s in v["cekimler"].as_array().into_iter().flatten() {
            let (a, b) = span(s, out.last().map_or(0, |l| l.1), count)?;
            out.push((a, b, strings(&s["aramalar"]).into_iter().take(3).collect()));
        }
        if out.last().map(|l| l.1) != Some(count) { return Err(invalid!("Çekimler son sahneye kadar gitmeli.")); }
        Ok(out)
    })?;
    let (mut offers, mut trouble) = (Vec::<Vec<Value>>::new(), None);
    for (n, shot) in shots.iter().enumerate() {
        job.check()?;
        job.update(0.1 + 0.3 * n as f64 / shots.len() as f64, &format!("Görüntü aranıyor {} / {}", n + 1, shots.len()));
        let mut found: Vec<Value> = Vec::new();
        for q in &shot.2 {
            for s in &ready { match stock::search(s, q, 1) {
                Ok(list) => for item in list.into_iter().take(4) { if !found.iter().any(|f| f["provider"] == item["provider"] && f["provider_id"] == item["provider_id"]) { found.push(item); } },
                Err(e) => trouble = Some(e),
            } }
            if found.len() >= 10 { break; }
        }
        found.truncate(12);
        offers.push(found);
    }
    // Hiçbir kaynak yanıt vermediyse sade zemine sessizce geçilmez.
    if let Some(e) = trouble && offers.iter().all(Vec::is_empty) { return Err(e); }
    let mut data = String::new();
    for (n, (shot, found)) in shots.iter().zip(&offers).enumerate() {
        data += &format!("\n## Çekim {} (sahne {}-{})\n", n + 1, shot.0, shot.1);
        for s in &p.plan.scenes[shot.0 - 1..shot.1] { data += &format!("SÖZ: {}\n", s.text); }
        for (k, item) in found.iter().enumerate() { data += &format!("[{}] {} | {} | {}\n", k + 1, text(&item["title"]), text(&item["kind"]), text(&item["provider"])); }
    }
    let schema = object(json!({"secimler": {"type": "array", "items": object(json!({"cekim": {"type": "integer"}, "secim": {"type": "integer"}}))}}));
    let picks = ask(run, "goruntu", job, used, include_str!("../../prompts/stok-sec.md"), &data, schema, |v| {
        let mut out = vec![0usize; shots.len()];
        for s in v["secimler"].as_array().into_iter().flatten() {
            let (n, k) = (s["cekim"].as_u64().unwrap_or(0) as usize, s["secim"].as_u64().unwrap_or(u64::MAX) as usize);
            if n == 0 || n > shots.len() || k > offers[n - 1].len() { return Err(invalid!("Çekim {n} için {k} numaralı görüntü yok.")); }
            out[n - 1] = k;
        }
        Ok(out)
    })?;
    let chosen: Vec<Value> = shots.iter().zip(&picks).enumerate().filter(|(_, (_, pick))| **pick > 0).map(|(n, (shot, pick))| {
        let mut item = offers[n][pick - 1].clone();
        for (key, value) in [("first", json!(shot.0)), ("last", json!(shot.1)), ("query", json!(shot.2.join(", ")))] { item[key] = value; }
        item
    }).collect();
    let empty = shots.len() - chosen.len();
    let out = json!({"kind": "stok", "ask_download": true, "picks": chosen, "empty": empty, "project_id": id});
    if chosen.is_empty() { return Ok(Outcome::Look(json!({"kind": "stok", "assets": [], "empty": empty, "project_id": id}), "Söze uygun video bulunamadı. Onaylarsanız sade zemin kullanılır.".into())); }
    if !stock::allowed()? { return Ok(Outcome::Look(out, "Bu videoları buldum. İzin verirseniz indirip sahnelere yerleştireceğim.".into())); }
    collect(id, out, job)
}

/// Seçilen videoları indirir ve sahnelere yerleştirir. Yalnız kullanıcı izin verdiyse çağrılır.
fn collect(id: i64, found: Value, job: &Job) -> Result<Outcome> {
    let mut p = projects::get(id)?;
    let picks = found["picks"].as_array().cloned().unwrap_or_default();
    let mut credits = Vec::new();
    for (n, item) in picks.iter().enumerate() {
        job.check()?;
        job.update(0.5 + 0.45 * n as f64 / picks.len() as f64, &format!("{} sitesinden indiriliyor: {}", text(&item["provider_name"]), head(&text(&item["title"]), 60)));
        let asset = stock::download(&text(&item["provider"]), &text(&item["provider_id"]), job)?;
        let (first, last) = (item["first"].as_u64().unwrap_or(0) as usize, item["last"].as_u64().unwrap_or(0) as usize);
        for s in p.plan.scenes.iter_mut().filter(|s| (first..=last).contains(&s.id)) { s.asset_id = Some(asset); s.asset_start = 0.0; }
        let mut row = item.clone();
        row["asset_id"] = json!(asset);
        credits.push(row);
    }
    projects::save(p.id, p.version, &p.title, p.start, p.end, p.plan)?;
    Ok(Outcome::Done(json!({"kind": "stok", "assets": credits, "empty": found["empty"], "project_id": id, "approved": found["approved"] == true})))
}

// ---- 9. Teslim ----

fn number(log: &str, name: &str) -> Option<f64> {
    log.rsplit_once(name).and_then(|(_, t)| t.split_whitespace().next()?.parse().ok())
}

fn deliver(run: &Run, job: &Job) -> Result<Outcome> {
    let film = run.output("uretim")?;
    let (file, p) = (text(&film["file"]), projects::get(project(run)?)?);
    let path = config::outputs().join(&file);
    if file.is_empty() || !path.is_file() { return Err(invalid!("Üretilen video bulunamadı. Üretim adımını yeniden yapın.")); }
    job.update(0.2, "Video denetleniyor");
    let info = ffmpeg::probe(&path)?;
    let log = ffmpeg::log(args!["-i", path, "-vf", "blackdetect=d=0.4:pic_th=0.985:pix_th=0.06", "-af", "ebur128=peak=true", "-f", "null", "-"])?;
    let (loud, peak) = (number(&log, "I:").unwrap_or(-99.0), number(&log, "Peak:").unwrap_or(0.0));
    let black = log.matches("black_start:").count();
    let length = info.duration.unwrap_or(0.0);
    let mut problems = Vec::new();
    if (length - p.duration).abs() > 0.15 { problems.push(format!("Süre {length:.1} sn, beklenen {:.1} sn.", p.duration)); }
    if !(-17.0..=-11.5).contains(&loud) { problems.push(format!("Ses düzeyi {loud:.1} LUFS, hedef -14.")); }
    if peak > -0.5 { problems.push(format!("Ses tepe değeri yüksek: {peak:.1} dB.")); }
    if black > 0 { problems.push(format!("{black} yerde siyah ekran var.")); }
    if projects::srt(&p).is_err() { problems.push("Altyazı sahne süreleriyle uyuşmuyor.".into()); }
    if film["draft"] == true { problems.push("Doğrulanmamış alıntı var, video taslak olarak işaretlendi.".into()); }
    let s = run.output("senaryo")?;
    let mut note = format!("{}\n\n{}\n", p.title, text(&s["description"]));
    for g in s["glossary"].as_array().into_iter().flatten() { note += &format!("{}: {}\n", text(&g["word"]), text(&g["meaning"])); }
    if !text(&s["source_ref"]).is_empty() { note += &format!("\nKaynak: {}\n", text(&s["source_ref"])); }
    // CC BY çekeni anmayı şart koşar; paylaşılan açıklamada hazır dursun.
    let (mut names, mut made): (Vec<String>, Vec<String>) = Default::default();
    if let Some(v) = &p.plan.voice { made.push(format!("seslendirme ({})", v.name)); }
    for id in p.plan.scenes.iter().filter_map(|s| s.asset_id) {
        let a = stock::asset(id)?;
        if tools::made(&a.provider) { let n = format!("görüntüler ({})", a.author); if !made.contains(&n) { made.push(n); } }
        if a.provider == "commons" && !names.contains(&a.credit) { names.push(a.credit); }
    }
    if !names.is_empty() { note += &format!("\nGörüntüler: {}\n", names.join("; ")); }
    // Yapay ses konuşmacının kendi sesi sanılmasın; paylaşılan açıklamada da yazsın.
    if !made.is_empty() { note += &format!("\nYapay zekâ ile üretildi: {}\n", made.join("; ")); }
    let name = file.replace(".mp4", "-aciklama.txt");
    std::fs::write(config::outputs().join(&name), format!("{note}\n{}", projects::credits(&p)?))?;
    let out = json!({"file": file, "srt": film["srt"], "credits": name, "duration": length, "loudness": loud, "peak": peak, "bytes": film["bytes"], "problems": problems, "description": note});
    if problems.is_empty() { Ok(Outcome::Done(out)) } else { Ok(Outcome::Look(out, problems.join(" "))) }
}

// ---- Onaylar ----

/// Kullanıcının seçimini uygular. None: adım yeni seçimle baştan çalışır.
pub fn accept(run: &Run, step: &str, mut output: Value, choice: &Value) -> Result<Option<Value>> {
    match step {
        "kesit" => {
            let n = choice["choice"].as_u64().or(output["choice"].as_u64()).unwrap_or(u64::MAX);
            if output["candidates"].as_array().is_none_or(|c| n as usize >= c.len()) { return Err(invalid!("Listeden bir kesit seçin.")); }
            output["choice"] = json!(n);
        }
        "senaryo" => {
            // Düzenleyicide yapılan değişiklikler projededir; burada başlık, açıklama ve fikirler düzeltilebilir.
            let mut p = projects::get(project(run)?)?;
            for (id, idea) in choice["ideas"].as_object().into_iter().flatten() {
                if let Some(s) = p.plan.scenes.iter_mut().find(|s| s.id.to_string() == *id) { s.visual = head(&text(idea), 380); }
            }
            let title = choice["title"].as_str().unwrap_or(&p.title).to_string();
            let p = projects::save(p.id, p.version, &title, p.start, p.end, p.plan)?;
            output["title"] = json!(p.title);
            output["scenes"] = json!(p.plan.scenes);
            if let Some(about) = choice["description"].as_str() { output["description"] = json!(head(&collapse(about), 600)); }
        }
        "ses" if output["ask_paid"] == true => {
            if choice["original"] == true {
                projects::drop_voice(&projects::get(project(run)?)?)?;
                return Ok(Some(json!({"kind": "ozgun"})));
            }
            output["approved"] = json!(true);
            db::execute("UPDATE run_steps SET output=$2 WHERE run_id=$1 AND step='ses'", &[&run.id, &output.to_string()])?;
            return Ok(None);
        }
        "goruntu" => {
            if let Ok(visual) = serde_json::from_value::<Visual>(choice["visual"].clone()) {
                let mut config = run.config.clone();
                config.visual = visual;
                config.check()?;
                preflight(&config)?;
                if config.visual.kind == "sor" { return Err(invalid!("Bir görüntü tercihi seçin.")); }
                db::execute("UPDATE runs SET config=$1 WHERE id=$2", &[&serde_json::to_string(&config)?, &run.id])?;
                return Ok(None);
            }
            if output["ask"] == true { return Err(invalid!("Bir görüntü tercihi seçin.")); }
            if output["ask_download"] == true || output["ask_paid"] == true {
                // İzin: işareti kaldırılanlar indirilmez veya üretilmez, adım izinle yeniden çalışır.
                let skip: Vec<u64> = choice["skip"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
                if let Some(picks) = output["picks"].as_array_mut() { picks.retain(|p| !p["first"].as_u64().is_some_and(|f| skip.contains(&f))); }
                output["approved"] = json!(true);
                if output["ask_download"] == true && choice["always"] == true { stock::allow(true)?; }
                db::execute("UPDATE run_steps SET output=$2 WHERE run_id=$1 AND step='goruntu'", &[&run.id, &output.to_string()])?;
                return Ok(None);
            }
            return super::animate::accept(run, output, choice);
        }
        _ => {}
    }
    Ok(Some(output))
}

