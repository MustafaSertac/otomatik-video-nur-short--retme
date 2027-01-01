//! Ayarlar: depo kökündeki .env dosyası ve ortam değişkenleri. Ortam değişkeni önceliklidir.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, RwLock};

pub const WIDTH: u32 = 1080;
pub const HEIGHT: u32 = 1920;
pub const FPS: u32 = 30;

pub static ROOT: LazyLock<PathBuf> = LazyLock::new(|| {
    if let Ok(path) = std::env::var("STUDIO_ROOT") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
});

/// .env dosyasının yeri. Docker imajında kalıcı birimdedir (STUDIO_ENV).
pub fn env_path() -> PathBuf { std::env::var_os("STUDIO_ENV").map_or_else(|| ROOT.join(".env"), PathBuf::from) }

/// Stüdyo kendi Docker imajının içinde mi çalışıyor?
pub fn docker() -> bool { std::env::var_os("STUDIO_SECRETS").is_some() }

static FILE: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(|| RwLock::new(read_env()));

fn read_env() -> HashMap<String, String> {
    let text = std::fs::read_to_string(env_path()).unwrap_or_default();
    text.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let line = line.trim();
        if line.starts_with('#') { return None; }
        let (key, value) = line.split_once('=')?;
        Some((key.trim().to_string(), value.trim().trim_matches(['"', '\'']).to_string()))
    }).collect()
}

/// .env değişince yeniden okur; anahtarlar yeniden başlatmadan geçerli olur.
pub fn reload() {
    *FILE.write().unwrap() = read_env();
}

pub fn key(name: &str) -> String {
    std::env::var(name).ok().or_else(|| FILE.read().unwrap().get(name).cloned()).unwrap_or_default().trim().to_string()
}

pub fn get(name: &str, default: &str) -> String {
    let value = key(name);
    if value.is_empty() { default.to_string() } else { value }
}

fn port(name: &str, default: u16) -> u16 {
    get(name, "").parse().unwrap_or(default)
}

fn absolute(path: PathBuf) -> PathBuf {
    if path.is_absolute() { path } else { ROOT.join(path) }
}

pub static DATA: LazyLock<PathBuf> = LazyLock::new(|| absolute(get("VIDEO_DATA_DIR", "work/studio").into()));
pub fn assets() -> PathBuf { DATA.join("assets") }
pub fn outputs() -> PathBuf { DATA.join("outputs") }
pub fn temp() -> PathBuf { DATA.join("tmp") }
pub static MINIO_DIR: LazyLock<PathBuf> = LazyLock::new(|| absolute(get("MINIO_DATA_DIR", "work/minio").into()));
/// Ses indirirken kullanılan geçici alan, MinIO ile aynı diskte tutulur.
pub static HUB_TEMP: LazyLock<PathBuf> = LazyLock::new(|| MINIO_DIR.parent().unwrap().join("gecici"));

pub fn postgres(database: Option<&str>) -> postgres::Config {
    let mut config = postgres::Config::new();
    config.host(&get("POSTGRES_HOST", "127.0.0.1")).port(port("POSTGRES_PORT", 5434)).user(&get("POSTGRES_USER", "video_ekibi"))
        .password(key("POSTGRES_PASSWORD")).dbname(&database.map_or_else(database_name, str::to_string))
        .application_name("video-ekibi").connect_timeout(std::time::Duration::from_secs(10));
    config
}
pub fn database_name() -> String { get("POSTGRES_DB", "video_ekibi") }
pub fn redis() -> redis::ConnectionInfo {
    let url = format!("redis://:{}@{}:{}/", key("REDIS_PASSWORD"), get("REDIS_HOST", "127.0.0.1"), port("REDIS_PORT", 6390));
    redis::IntoConnectionInfo::into_connection_info(url).expect("Redis adresi geçersiz")
}
pub fn minio_endpoint() -> String { get("MINIO_ENDPOINT", "127.0.0.1:9100") }
pub fn bucket() -> String { get("MINIO_BUCKET", "risale-sesler") }

pub fn prepare() -> std::io::Result<()> {
    for folder in [assets(), outputs(), temp()] {
        std::fs::create_dir_all(folder)?;
    }
    Ok(())
}
