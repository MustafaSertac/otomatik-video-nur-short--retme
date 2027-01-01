//! Stok kaynakları ve medya kitaplığı. Her dosya lisans kaydıyla birlikte saklanır.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use super::jobs::Job;
use super::projects::Plan;
use crate::error::{Error, Result};
use crate::ffmpeg::{self, Run};
use crate::text::head;
use crate::{args, config, db, invalid, missing};

const CACHE: f64 = 24.0 * 3600.0;
const MAX_BYTES: u64 = 600 * 1024 * 1024;
const HOSTS: [&str; 5] = ["upload.wikimedia.org", "pexels.com", "pixabay.com", "images-assets.nasa.gov", "images.metmuseum.org"];

/// Wikimedia kuralı: otomatik istek, çalıştırana ulaşılabilecek bir e-posta veya web adresi taşır.
/// Kullanıcı kendisi yazar; yazmadıkça Wikimedia'ya istek gitmez.
const CONTACT: &str = "WIKIMEDIA_CONTACT";

pub struct Provider { pub id: &'static str, pub name: &'static str, pub env: Option<&'static str>, license: &'static str, license_url: &'static str, home: &'static str }

pub const PROVIDERS: [Provider; 5] = [
    Provider { id: "commons", name: "Wikimedia · doğa", env: Some(CONTACT), license: "Dosya sayfasındaki lisans", license_url: "https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia", home: "https://commons.wikimedia.org" },
    Provider { id: "pexels", name: "Pexels", env: Some("PEXELS_API_KEY"), license: "Pexels Lisansı", license_url: "https://www.pexels.com/license/", home: "https://www.pexels.com" },
    Provider { id: "pixabay", name: "Pixabay", env: Some("PIXABAY_API_KEY"), license: "Pixabay İçerik Lisansı", license_url: "https://pixabay.com/service/license-summary/", home: "https://pixabay.com" },
    Provider { id: "nasa", name: "NASA", env: None, license: "NASA medya kuralları (üçüncü taraf notunu kontrol edin)", license_url: "https://www.nasa.gov/nasa-brand-center/images-and-media/", home: "https://images.nasa.gov" },
    Provider { id: "met", name: "The Met · İslam sanatı", env: None, license: "Open Access (kamu malı)", license_url: "https://www.metmuseum.org/policies/image-resources", home: "https://www.metmuseum.org" },
];

/// Kullanıcı akışların sormadan indirmesine izin verdi mi? İzin verilmedikçe hayır.
pub fn allowed() -> Result<bool> { Ok(db::one("SELECT value FROM meta WHERE key='indirme'", &[])?.is_some_and(|r| r["value"] == "otomatik")) }
pub fn allow(auto: bool) -> Result<()> {
    db::execute("INSERT INTO meta VALUES('indirme',$1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", &[&if auto { "otomatik" } else { "sor" }]).map(|_| ())
}

pub fn providers() -> Vec<Value> {
    PROVIDERS.iter().map(|p| json!({"id": p.id, "name": p.name, "ready": p.env.is_none_or(|e| !config::key(e).is_empty()), "env": p.env, "home": p.home})).collect()
}

fn provider(id: &str) -> Result<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id).ok_or_else(|| missing!("Kaynak bulunamadı."))
}

/// Kişisel bilgi veya proje adı taşımaz. İletişim bilgisi yalnız Wikimedia adreslerine eklenir.
const AGENT: &str = "media-search/1.0";
static API: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent(AGENT).build().into());
static FILES: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).user_agent(AGENT)
    .timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(30))).build().into());

fn agent(address: &str) -> String {
    let host = Url::parse(address).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let contact = config::key(CONTACT);
    if (host == "commons.wikimedia.org" || host == "upload.wikimedia.org") && !contact.is_empty() { format!("media-search-bot/1.0 ({contact}) ureq/3") } else { AGENT.into() }
}

/// İndirme yalnız izin verilen kaynaklardan ve https ile yapılır.
pub fn guard(address: &str) -> Result<Url> {
    let url = Url::parse(address).map_err(|_| invalid!("İndirme adresi geçersiz."))?;
    let host = url.host_str().unwrap_or("");
    if url.scheme() != "https" || !HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) {
        return Err(invalid!("İndirme adresi izin verilen kaynaklarda değil."));
    }
    Ok(url)
}

fn fetch(address: &str, params: &[(&str, String)], auth: Option<String>) -> Result<Value> {
    let mut request = API.get(address).header("User-Agent", agent(address));
    for (k, v) in params { request = request.query(k, v); }
    if let Some(key) = auth { request = request.header("Authorization", key); }
    let mut reply = request.call().map_err(|e| match e {
        ureq::Error::StatusCode(401 | 403) => invalid!("Kaynak isteği reddetti. API anahtarını kontrol edin."),
        ureq::Error::StatusCode(429) => invalid!("Kaynağın istek sınırı doldu. Biraz sonra yeniden deneyin."),
        e => Error::from(e),
    })?;
    Ok(reply.body_mut().with_config().limit(30 << 20).read_json()?)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub provider_id: String,
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    pub page_url: String,
    #[serde(default)]
    pub thumb: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub width: Option<i64>,
    #[serde(default)]
    pub height: Option<i64>,
    #[serde(default)]
    pub download: Option<String>,
    pub credit: String,
    /// Kaynağın genel lisansından farklıysa dosyanın kendi lisansı.
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub license_url: String,
}

fn text(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
fn items(v: &Value) -> &[Value] { v.as_array().map(Vec::as_slice).unwrap_or_default() }

/// Kısa kenarı 1080 olan en küçük dosyayı, yoksa en büyüğünü seçer.
fn best<'a>(files: impl Iterator<Item = &'a Value>, link: &str) -> Option<(i64, i64, String)> {
    let files: Vec<_> = files.filter_map(|f| Some((f["width"].as_i64()?, f["height"].as_i64()?, f[link].as_str()?.to_string()))).collect();
    files.iter().filter(|f| f.0.min(f.1) >= 1080).min_by_key(|f| f.0 * f.1).or_else(|| files.iter().max_by_key(|f| f.0 * f.1)).cloned()
}

fn pexels(query: &str, page: u32) -> Result<Vec<Item>> {
    let data = fetch("https://api.pexels.com/v1/videos/search", &[("query", query.into()), ("orientation", "portrait".into()), ("per_page", "24".into()),
        ("page", page.to_string()), ("locale", "tr-TR".into())], Some(config::key("PEXELS_API_KEY")))?;
    Ok(items(&data["videos"]).iter().filter_map(|v| {
        let (w, h, link) = best(items(&v["video_files"]).iter().filter(|f| f["file_type"] == "video/mp4"), "link")?;
        let (author, page) = (text(&v["user"]["name"]), text(&v["url"]));
        let title = Url::parse(&page).ok().and_then(|u| u.path().trim_matches('/').rsplit('/').next().map(|t| t.replace('-', " "))).unwrap_or_default();
        Some(Item { provider_id: v["id"].to_string(), kind: "video".into(), title, credit: format!("{author} / Pexels"), license: String::new(), license_url: String::new(), author, page_url: page,
                    thumb: v["image"].as_str().map(Into::into), duration: v["duration"].as_f64(), width: Some(w), height: Some(h), download: Some(link) })
    }).collect())
}

fn pixabay(query: &str, page: u32) -> Result<Vec<Item>> {
    let data = fetch("https://pixabay.com/api/videos/", &[("key", config::key("PIXABAY_API_KEY")), ("q", head(query, 100)), ("lang", "tr".into()),
        ("per_page", "24".into()), ("page", page.to_string()), ("safesearch", "true".into())], None)?;
    Ok(items(&data["hits"]).iter().filter_map(|v| {
        let (w, h, link) = best(v["videos"].as_object()?.values(), "url")?;
        let author = text(&v["user"]);
        Some(Item { provider_id: v["id"].to_string(), kind: "video".into(), title: text(&v["tags"]), credit: format!("{author} / Pixabay"), license: String::new(), license_url: String::new(), author,
                    page_url: text(&v["pageURL"]), thumb: v["videos"]["tiny"]["thumbnail"].as_str().map(Into::into), duration: v["duration"].as_f64(),
                    width: Some(w), height: Some(h), download: Some(link) })
    }).collect())
}

/// Wikimedia Commons'taki doğa videosu kategorileri ve onları bulan kelimeler.
const NATURE: [(&str, &str); 30] = [
    ("waterfalls", "waterfall şelale"), ("rivers", "river stream creek nehir ırmak dere"), ("lakes", "lake pond göl"), ("water", "water drop su damla"),
    ("oceans", "ocean sea wave okyanus deniz dalga"), ("beaches", "beach shore coast sahil kıyı kumsal"), ("rain", "rain yağmur"), ("snow", "snow winter kar kış"),
    ("lightning", "lightning thunder storm şimşek fırtına"), ("clouds", "cloud sky bulut gök gökyüzü"), ("sunrises", "sunrise dawn morning şafak sabah"),
    ("sunsets", "sunset dusk evening günbatımı akşam"), ("the Sun", "sun güneş"), ("the Moon", "moon night ay gece"), ("galaxies", "galaxy universe space star galaksi uzay evren yıldız"),
    ("mountains", "mountain hill peak dağ tepe"), ("forests", "forest wood orman"), ("trees", "tree leaf autumn ağaç yaprak sonbahar"), ("plants", "plant flower seed spring bitki çiçek tohum bahar"),
    ("deserts", "desert sand dune çöl kum"), ("fire", "fire flame candle ateş alev mum"), ("butterflies", "butterfly kelebek"), ("bees", "bee honey arı bal"),
    ("fish", "fish balık"), ("horses", "horse atlar"), ("cats", "cat kedi"), ("mosques", "mosque cami"), ("bridges", "bridge köprü"), ("roads", "road path yol"),
    ("nature", "nature landscape field garden doğa manzara tarla bahçe"),
];

/// Aramadaki kelimelere uyan kategoriler; en çok ikisi.
pub fn nature(query: &str) -> Vec<&'static str> {
    let words: Vec<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    // İngilizce çoğul ekleri atılır: waves, bushes, butterflies.
    let same = |word: &str, key: &str| word == key || word.strip_suffix('s') == Some(key) || word.strip_suffix("es") == Some(key)
        || (word.strip_suffix("ies").zip(key.strip_suffix('y')).is_some_and(|(a, b)| a == b)) || (word == "leaves" && key == "leaf");
    let mut found = Vec::new();
    for word in &words { for (category, keys) in NATURE { if !found.contains(&category) && keys.split(' ').any(|k| same(word, k)) { found.push(category); } } }
    found.truncate(2);
    found
}

/// Yalnız videonun kendisine koşul koymayan lisanslar: kamu malı, CC0 ve CC BY. CC BY-SA türevi de aynı lisansa bağlar.
fn free(license: &str) -> bool {
    let l = license.to_lowercase();
    l.starts_with("public domain") || l.starts_with("cc0") || l.starts_with("pdm") || (l.starts_with("cc by ") && !l.contains("sa") && !l.contains("nc") && !l.contains("nd"))
}

fn plain(html: &str) -> String {
    let (mut out, mut tag) = (String::new(), false);
    for c in html.chars() { match c { '<' => tag = true, '>' => { tag = false; out.push(' '); } c if !tag => out.push(c), _ => {} } }
    for (a, b) in [("&amp;", "&"), ("&quot;", "\""), ("&#039;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " ")] { out = out.replace(a, b); }
    crate::text::collapse(&out)
}

/// Kaynağın yanıtındaki sayfaları kullanılabilir videolara çevirir.
pub fn commons_items(data: &Value) -> Vec<Item> {
    let clean = |address: &str| address.split('?').next().unwrap_or("").to_string();
    data["query"]["pages"].as_object().into_iter().flat_map(|p| p.values()).filter_map(|page| {
        let (v, title) = (&page["videoinfo"][0], page["title"].as_str()?);
        let meta = |name: &str| plain(v["extmetadata"][name]["value"].as_str().unwrap_or(""));
        let (license, length) = (meta("LicenseShortName"), v["duration"].as_f64()?);
        if !free(&license) || !meta("Restrictions").is_empty() || !(5.0..=600.0).contains(&length) || v["width"].as_i64()?.min(v["height"].as_i64()?) < 720 { return None; }
        let mut files: Vec<Value> = items(&v["derivatives"]).iter().filter(|d| d["type"].as_str().is_some_and(|t| t.starts_with("video/webm") || t.starts_with("video/mp4")))
            .map(|d| json!({"width": d["width"], "height": d["height"], "link": d["src"]})).collect();
        files.push(json!({"width": v["width"], "height": v["height"], "link": v["url"]}));
        let (w, h, link) = best(files.iter(), "link")?;
        let author = head(&Some(meta("Artist")).filter(|a| !a.is_empty()).unwrap_or_else(|| text(&v["user"])), 120);
        let name = title.split_once(':').map_or(title, |t| t.1);
        let name = name.rsplit_once('.').map_or(name, |t| t.0);
        Some(Item { provider_id: page["pageid"].to_string(), kind: "video".into(), title: head(&crate::text::collapse(&format!("{name}. {}", meta("ImageDescription"))), 200),
                    credit: format!("{author} / Wikimedia Commons / {license}"), author, page_url: clean(v["descriptionurl"].as_str()?), thumb: v["thumburl"].as_str().map(clean),
                    duration: Some(length), width: Some(w), height: Some(h), download: Some(clean(&link)), license_url: meta("LicenseUrl"), license })
    }).collect()
}

/// Kaynak sık isteği geri çevirdiği için istekler sıraya girer ve yoğunlukta beklenir.
fn commons_page(category: &str) -> Result<Vec<Item>> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let params = [("action", "query"), ("format", "json"), ("generator", "categorymembers"), ("gcmtype", "file"), ("gcmlimit", "50"), ("prop", "videoinfo"),
        ("viprop", "url|size|extmetadata|derivatives|user"), ("viurlwidth", "480"), ("viextmetadatafilter", "LicenseShortName|LicenseUrl|Artist|Restrictions|ImageDescription")];
    let mut params: Vec<(&str, String)> = params.iter().map(|(k, v)| (*k, v.to_string())).collect();
    params.push(("gcmtitle", format!("Category:Videos of {category}")));
    let mut wait = 5;
    loop {
        match fetch("https://commons.wikimedia.org/w/api.php", &params, None) {
            Ok(data) if data["error"].is_null() => { std::thread::sleep(Duration::from_secs(1)); return Ok(commons_items(&data)); }
            Err(e) if wait > 20 => return Err(e),
            Ok(_) if wait > 20 => return Err(invalid!("Wikimedia şu an yoğun. Biraz sonra yeniden deneyin.")),
            _ => { std::thread::sleep(Duration::from_secs(wait)); wait *= 2; }
        }
    }
}

fn commons(query: &str, page: u32) -> Result<Vec<Item>> {
    let mut found: Vec<Item> = Vec::new();
    for category in nature(query) {
        for item in stored(&format!("commons:kategori:{category}"), 7.0 * CACHE, || commons_page(category))? {
            if !found.iter().any(|f| f.provider_id == item.provider_id) { found.push(item); }
        }
    }
    // Aranan kelimeler başlıkta geçenler öne gelir; kalanlar aramaya göre karışır ki hep aynı klipler çıkmasın.
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    found.sort_by_cached_key(|i| {
        let title = i.title.to_lowercase();
        let hits = words.iter().filter(|w| title.contains(w.trim_end_matches('s'))).count();
        let mut mix = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&(query, &i.provider_id), &mut mix);
        (std::cmp::Reverse(hits), std::hash::Hasher::finish(&mix))
    });
    Ok(found.into_iter().skip((page.max(1) as usize - 1) * 24).take(24).collect())
}

fn quote(part: &str) -> String {
    let mut url = Url::parse("https://x/").unwrap();
    url.path_segments_mut().unwrap().push(part);
    url.path().trim_start_matches('/').to_string()
}

fn nasa(query: &str, page: u32) -> Result<Vec<Item>> {
    let data = fetch("https://images-api.nasa.gov/search", &[("q", query.into()), ("media_type", "video".into()), ("page_size", "24".into()), ("page", page.to_string())], None)?;
    Ok(items(&data["collection"]["items"]).iter().filter_map(|v| {
        let info = &v["data"][0];
        let id = info["nasa_id"].as_str()?;
        let thumb = items(&v["links"]).iter().find(|l| l["render"] == "image").and_then(|l| l["href"].as_str());
        let center = info["center"].as_str().unwrap_or("NASA");
        Some(Item { provider_id: id.into(), kind: "video".into(), title: text(&info["title"]), author: center.into(),
                    page_url: format!("https://images.nasa.gov/details/{}", quote(id)), thumb: thumb.map(|t| t.replace("http://", "https://").replace(' ', "%20")),
                    duration: None, width: None, height: None, download: None, credit: format!("NASA / {center}"), license: String::new(), license_url: String::new() })
    }).collect())
}

fn met(query: &str, page: u32) -> Result<Vec<Item>> {
    let api = "https://collectionapi.metmuseum.org/public/collection/";
    let found = fetch(&format!("{api}v1.1/search"), &[("departmentId", "14".into()), ("hasImages", "true".into()), ("isPublicDomain", "true".into()),
        ("q", query.into()), ("limit", "18".into()), ("offset", ((page - 1) * 18).to_string())], None)?;
    let ids: Vec<i64> = items(&found["objectIDs"]).iter().take(18).filter_map(Value::as_i64).collect();
    let read = |id: i64| -> Option<Item> {
        let v = fetch(&format!("{api}v1/objects/{id}"), &[], None).ok()?;
        let picture = v["primaryImage"].as_str().filter(|p| !p.is_empty() && v["isPublicDomain"] == true)?;
        let title = [text(&v["title"]), text(&v["objectDate"])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        let page = v["objectURL"].as_str().filter(|u| !u.is_empty()).map_or_else(|| format!("https://www.metmuseum.org/art/collection/search/{id}"), str::to_string);
        Some(Item { provider_id: id.to_string(), kind: "image".into(), title, author: text(&v["artistDisplayName"]), page_url: page,
                    thumb: v["primaryImageSmall"].as_str().map(Into::into), duration: None, width: None, height: None,
                    download: Some(picture.into()), credit: "The Metropolitan Museum of Art".into(), license: String::new(), license_url: String::new() })
    };
    Ok(std::thread::scope(|s| {
        let parts: Vec<_> = ids.chunks(3).map(|part| s.spawn(move || part.iter().map(|id| read(*id)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).flatten().collect()
    }))
}

/// Yanıtı veritabanında saklar; süresi dolmadıkça kaynağa yeniden gidilmez.
fn stored(key: &str, keep: f64, get: impl FnOnce() -> Result<Vec<Item>>) -> Result<Vec<Item>> {
    if let Some(row) = db::conn()?.query_opt("SELECT result FROM stock_cache WHERE key=$1 AND saved>$2", &[&key, &(now() - keep)])? { return Ok(serde_json::from_str(row.get(0))?); }
    let found = get()?;
    db::execute("INSERT INTO stock_cache VALUES($1,$2,$3) ON CONFLICT(key) DO UPDATE SET result=excluded.result,saved=excluded.saved", &[&key, &serde_json::to_string(&found)?, &now()])?;
    Ok(found)
}

fn now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64() }

pub fn search(id: &str, query: &str, page: u32) -> Result<Vec<Value>> {
    let source = provider(id)?;
    if let Some(env) = source.env && config::key(env).is_empty() {
        return Err(if env == CONTACT { invalid!("Wikimedia için Ayarlar sayfasında iletişim bilginizi yazın.") } else { invalid!("{} için Ayarlar sayfasında anahtar girin.", source.name) });
    }
    let query = crate::text::collapse(query);
    if query.is_empty() { return Ok(vec![]); }
    let (key, at) = (format!("{id}:{page}:{}", query.to_lowercase()), now());
    let hit = db::conn()?.query_opt("SELECT result FROM stock_cache WHERE key=$1 AND saved>$2", &[&key, &(at - CACHE)])?;
    let found: Vec<Item> = match hit {
        Some(row) => serde_json::from_str(row.get(0))?,
        None => {
            let found = match id { "pexels" => pexels(&query, page), "pixabay" => pixabay(&query, page), "nasa" => nasa(&query, page), "commons" => commons(&query, page), _ => met(&query, page) }?;
            db::write(|tx| {
                tx.execute("DELETE FROM stock_cache WHERE saved<$1", &[&(at - 7.0 * CACHE)])?;
                tx.execute("INSERT INTO stock_cache VALUES($1,$2,$3) ON CONFLICT(key) DO UPDATE SET result=excluded.result,saved=excluded.saved",
                           &[&key, &serde_json::to_string(&found)?, &at])?;
                for item in &found {
                    tx.execute("INSERT INTO stock_items VALUES($1,$2,$3,$4) ON CONFLICT(provider,provider_id) DO UPDATE SET item=excluded.item,seen=excluded.seen",
                               &[&id, &item.provider_id, &serde_json::to_string(item)?, &at])?;
                }
                Ok(())
            })?;
            found
        }
    };
    let owned: HashMap<String, i64> = db::conn()?.query("SELECT provider_id,id FROM assets WHERE provider=$1", &[&id])?.iter().map(|r| (r.get(0), r.get(1))).collect();
    found.into_iter().map(|item| {
        let mut row = serde_json::to_value(&item)?;
        let map = row.as_object_mut().unwrap();
        map.shift_remove("download");
        map.insert("provider".into(), json!(id));
        map.insert("provider_name".into(), json!(source.name));
        if item.license.is_empty() { map.insert("license".into(), json!(source.license)); map.insert("license_url".into(), json!(source.license_url)); }
        map.insert("asset_id".into(), json!(owned.get(&item.provider_id)));
        Ok(row)
    }).collect()
}

fn nasa_file(id: &str) -> Result<String> {
    let data = fetch(&format!("https://images-api.nasa.gov/asset/{}", quote(id)), &[], None)?;
    let links: Vec<String> = items(&data["collection"]["items"]).iter().map(|i| text(&i["href"]).replace("http://", "https://").replace(' ', "%20")).collect();
    ["~large.mp4", "~medium.mp4", "~mobile.mp4", "~small.mp4", "~orig.mp4"].iter().find_map(|end| links.iter().find(|l| l.ends_with(end)).cloned())
        .ok_or_else(|| invalid!("Bu NASA kaydında indirilebilir MP4 yok."))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Asset {
    #[serde(default)]
    pub id: i64,
    pub provider: String,
    pub provider_id: String,
    pub kind: String,
    pub title: String,
    pub author: String,
    pub page_url: String,
    pub license: String,
    pub license_url: String,
    pub credit: String,
    #[serde(default)]
    pub checked: String,
    #[serde(default)]
    pub file: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration: Option<f64>,
    #[serde(default)]
    pub folder_id: Option<i64>,
}

fn thumb(path: &Path) -> std::path::PathBuf { path.with_extension("thumb.jpg") }

/// Medyayı denetler, küçük resmini çıkarır ve kitaplığa ekler. Hata olursa dosyayı bırakmaz.
pub fn register(path: &Path, record: &Asset) -> Result<i64> {
    let work = || -> Result<i64> {
        let info = ffmpeg::probe(path)?;
        let kind = record.kind.as_str();
        if if kind == "audio" { !info.audio || info.duration.is_none() } else { info.width.is_none() } {
            return Err(invalid!("Dosya okunabilir bir medya değil."));
        }
        if kind != "audio" {
            let at = if kind == "video" { (info.duration.unwrap_or(0.0) / 3.0).min(1.0) } else { 0.0 };
            ffmpeg::run(args!["-ss", at, "-i", path, "-frames:v", 1, "-vf", "scale=480:480:force_original_aspect_ratio=decrease", thumb(path)], Run::default())?;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        Ok(db::conn()?.query_one("INSERT INTO assets(provider,provider_id,kind,title,author,page_url,license,license_url,credit,checked,file,width,height,duration,folder_id)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,CURRENT_DATE::text,$10,$11,$12,$13,$14) RETURNING id",
            &[&record.provider, &record.provider_id, &kind, &head(&record.title, 300), &head(&record.author, 200), &record.page_url, &record.license,
              &record.license_url, &head(&record.credit, 300), &file, &info.width, &info.height, &info.duration.filter(|_| kind != "image"), &record.folder_id])?.get(0))
    };
    work().inspect_err(|_| { let _ = std::fs::remove_file(path); let _ = std::fs::remove_file(thumb(path)); })
}

/// Dosyayı adım adım indirir; her yönlendirmede adres yeniden denetlenir.
fn save(open: &Open, address: &str, path: &Path, job: &Job) -> Result<()> {
    // Wikimedia'dan aynı anda tek dosya iner ve hız 25 Mbit sınırının altında tutulur.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let slow = address.starts_with("https://upload.wikimedia.org/");
    let _turn = slow.then(|| TURN.lock().unwrap_or_else(|e| e.into_inner()));
    let (mut url, mut tries) = (guard(address)?, 0u64);
    let mut reply = loop {
        let reply = open(url.as_str())?;
        // Kaynak yoğunsa söylediği kadar, en çok bir dakika beklenir.
        if [429, 503].contains(&reply.status().as_u16()) && tries < 4 {
            tries += 1;
            let wait = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok()).unwrap_or(0).max(5 * tries).min(60);
            job.update(0.0, "Kaynak yoğun, bekleniyor");
            for _ in 0..wait { job.check()?; std::thread::sleep(Duration::from_secs(1)); }
            continue;
        }
        if !reply.status().is_redirection() { break reply; }
        let next = reply.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| invalid!("Yönlendirme adresi yok."))?;
        url = guard(url.join(next).map_err(|_| invalid!("Yönlendirme adresi geçersiz."))?.as_str())?;
        job.check()?;
    };
    if slow && [403, 429].contains(&reply.status().as_u16()) { return Err(invalid!("Wikimedia indirmeyi geri çevirdi. Ayarlar sayfasındaki iletişim bilgisini kontrol edin veya biraz sonra yeniden deneyin.")); }
    if reply.status() != 200 { return Err(invalid!("Dosya indirilemedi (HTTP {}).", reply.status().as_u16())); }
    let total: u64 = reply.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(0);
    let (mut body, mut out, mut done, mut block) = (reply.body_mut().as_reader(), std::fs::File::create(path)?, 0u64, vec![0; 1 << 18]);
    let began = std::time::Instant::now();
    loop {
        job.check()?;
        let n = body.read(&mut block).map_err(|_| invalid!("İndirme tamamlanamadı."))?;
        if n == 0 { break; }
        done += n as u64;
        if done > MAX_BYTES || total > MAX_BYTES { return Err(invalid!("Dosya 600 MB sınırını aşıyor.")); }
        out.write_all(&block[..n])?;
        if slow { let ahead = done as f64 / 2.8e6 - began.elapsed().as_secs_f64(); if ahead > 0.0 { std::thread::sleep(Duration::from_secs_f64(ahead)); } }
        job.update(if total > 0 { done as f64 / total as f64 } else { 0.0 }, &format!("{:.1} MB indirildi", done as f64 / 1e6));
    }
    if total > 0 && done != total { return Err(invalid!("İndirme yarıda kesildi.")); }
    Ok(())
}

pub fn download(id: &str, provider_id: &str, job: &Job) -> Result<i64> {
    download_with(&|url| Ok(FILES.get(url).header("User-Agent", agent(url)).call()?), id, provider_id, job)
}

pub type Open = dyn Fn(&str) -> Result<ureq::http::Response<ureq::Body>>;
pub fn download_with(open: &Open, id: &str, provider_id: &str, job: &Job) -> Result<i64> {
    let source = provider(id)?;
    if let Some(row) = db::conn()?.query_opt("SELECT id FROM assets WHERE provider=$1 AND provider_id=$2", &[&id, &provider_id])? { return Ok(row.get(0)); }
    let row = db::conn()?.query_opt("SELECT item FROM stock_items WHERE provider=$1 AND provider_id=$2", &[&id, &provider_id])?
        .ok_or_else(|| missing!("Önce bu klibi arama sonuçlarından seçin."))?;
    let item: Item = serde_json::from_str(row.get(0))?;
    let address = match &item.download { Some(link) => link.clone(), None => nasa_file(provider_id)? };
    let path = config::assets().join(format!("{}.{}", uuid::Uuid::new_v4().simple(), if item.kind != "video" { "jpg" } else if address.ends_with(".webm") { "webm" } else { "mp4" }));
    save(open, &address, &path, job).inspect_err(|_| { let _ = std::fs::remove_file(&path); })?;
    register(&path, &Asset { provider: id.into(), provider_id: provider_id.into(), kind: item.kind, title: item.title, author: item.author, page_url: item.page_url,
                             license: if item.license.is_empty() { source.license.into() } else { item.license }, license_url: if item.license_url.is_empty() { source.license_url.into() } else { item.license_url }, credit: item.credit, ..Default::default() })
}

pub fn kind_of(name: &str) -> Option<&'static str> {
    match Path::new(name).extension()?.to_string_lossy().to_lowercase().as_str() {
        "mp4" | "mov" | "webm" | "mkv" => Some("video"),
        "jpg" | "jpeg" | "png" | "webp" => Some("image"),
        "mp3" | "wav" | "m4a" | "ogg" | "flac" => Some("audio"),
        _ => None,
    }
}

fn origin(source: &str, license: &str, page_url: &str) -> Result<()> {
    if source.trim().is_empty() || license.trim().is_empty() { return Err(invalid!("Kaynak ve lisans bilgisini yazın.")); }
    if !page_url.is_empty() && !page_url.starts_with("http://") && !page_url.starts_with("https://") { return Err(invalid!("Kaynak adresi http veya https ile başlamalı.")); }
    Ok(())
}

/// Geçici dosyayı kitaplığa taşır.
pub fn upload(name: &str, received: &Path, source: &str, license: &str, page_url: &str, folder_id: Option<i64>) -> Result<Asset> {
    let kind = kind_of(name).ok_or_else(|| invalid!("Desteklenen türler: MP4, MOV, WEBM, MKV, JPG, PNG, WEBP, MP3, WAV, M4A, OGG, FLAC."))?;
    origin(source, license, page_url)?;
    if let Some(id) = folder_id { folder(id)?; }
    let (file, ident) = (Path::new(name), uuid::Uuid::new_v4().simple().to_string());
    let path = config::assets().join(format!("{ident}.{}", file.extension().unwrap().to_string_lossy().to_lowercase()));
    std::fs::rename(received, &path)?;
    asset(register(&path, &Asset { provider: "upload".into(), provider_id: ident, kind: kind.into(), title: file.file_stem().unwrap_or_default().to_string_lossy().into(),
                                   page_url: page_url.into(), license: head(license.trim(), 200), credit: source.trim().into(), folder_id, ..Default::default() })?)
}

pub fn asset(id: i64) -> Result<Asset> {
    Ok(serde_json::from_value(db::one("SELECT * FROM assets WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Medya bulunamadı."))?)?)
}
pub fn thumb_of(id: i64) -> Result<std::path::PathBuf> { Ok(thumb(&config::assets().join(asset(id)?.file))) }
pub fn assets() -> Result<Vec<Value>> { db::list("SELECT * FROM assets ORDER BY id DESC", &[]) }

/// Kullanıcının değiştirebildiği bilgiler.
#[derive(Deserialize)]
pub struct Edit { pub title: String, pub credit: String, pub license: String, #[serde(default)] pub page_url: String }

/// Adı her dosyada değişir. Kaynak ve lisans yalnız kullanıcının eklediği dosyada düzeltilir; diğerlerinde kayıt kaynaktan gelir.
pub fn edit(id: i64, e: &Edit) -> Result<Asset> {
    let title = crate::text::collapse(&e.title);
    if title.is_empty() { return Err(invalid!("Dosyaya bir ad yazın.")); }
    if asset(id)?.provider == "upload" {
        origin(&e.credit, &e.license, &e.page_url)?;
        db::execute("UPDATE assets SET credit=$2,license=$3,page_url=$4 WHERE id=$1", &[&id, &head(e.credit.trim(), 300), &head(e.license.trim(), 200), &e.page_url])?;
    }
    db::execute("UPDATE assets SET title=$2 WHERE id=$1", &[&id, &head(&title, 300)])?;
    asset(id)
}

pub fn folders() -> Result<Vec<Value>> { db::list("SELECT id,name FROM folders ORDER BY name COLLATE \"tr-x-icu\"", &[]) }
fn folder(id: i64) -> Result<Value> { db::one("SELECT id,name FROM folders WHERE id=$1", &[&id])?.ok_or_else(|| missing!("Klasör bulunamadı. Sayfayı yenileyin.")) }

/// Yeni klasör açar (`id` yoksa) veya var olanın adını değiştirir. Büyük-küçük harf farkı aynı ad sayılır.
pub fn save_folder(id: Option<i64>, name: &str) -> Result<Value> {
    let name = head(&crate::text::collapse(name), 60);
    if name.is_empty() { return Err(invalid!("Klasöre bir ad yazın.")); }
    if let Some(id) = id { folder(id)?; }
    let saved: i64 = db::write(|tx| {
        let same = |r: &postgres::Row| r.get::<_, &str>(1).to_lowercase() == name.to_lowercase() && Some(r.get(0)) != id;
        if tx.query("SELECT id,name FROM folders", &[])?.iter().any(same) { return Err(invalid!("“{name}” adında bir klasör zaten var.")); }
        Ok(match id {
            Some(id) => { tx.execute("UPDATE folders SET name=$2 WHERE id=$1", &[&id, &name])?; id }
            None => tx.query_one("INSERT INTO folders(name) VALUES($1) RETURNING id", &[&name])?.get(0),
        })
    })?;
    folder(saved)
}

/// Klasörü kaldırır; içindeki dosyalar klasörsüz kalır.
pub fn remove_folder(id: i64) -> Result<()> { db::execute("DELETE FROM folders WHERE id=$1", &[&id]).map(|_| ()) }

/// Dosyaları klasöre koyar; klasör verilmezse klasörden çıkarır.
pub fn arrange(ids: &[i64], to: Option<i64>) -> Result<()> {
    if let Some(id) = to { folder(id)?; }
    db::execute("UPDATE assets SET folder_id=$2 WHERE id=ANY($1)", &[&ids, &to]).map(|_| ())
}

pub fn remove(id: i64) -> Result<()> {
    let item = asset(id)?;
    for row in db::conn()?.query("SELECT title,plan FROM projects", &[])? {
        let plan: Plan = serde_json::from_str(row.get(1))?;
        if plan.ambience_id == Some(id) || plan.voice.as_ref().is_some_and(|v| v.asset_id == id) || plan.scenes.iter().any(|s| s.asset_id == Some(id)) {
            return Err(invalid!("Bu medya “{}” projesinde kullanılıyor.", row.get::<_, &str>(0)));
        }
    }
    db::execute("DELETE FROM assets WHERE id=$1", &[&id])?;
    let path = config::assets().join(item.file);
    let _ = std::fs::remove_file(thumb(&path));
    let _ = std::fs::remove_file(path);
    Ok(())
}
