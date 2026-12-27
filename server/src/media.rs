//! Ses dosyalarına erişim: diskteki yol veya yerel MinIO nesnesi (s3://kova/anahtar).
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};

use crate::error::Result;
use crate::{config, invalid, missing};

static HTTP: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder()
    .timeout_connect(Some(Duration::from_secs(5))).http_status_as_error(true).build().into());
const MINUTE: Duration = Duration::from_secs(60);

fn open(bucket: &str) -> Result<(Bucket, Credentials)> {
    let (access, secret) = (config::key("MINIO_ACCESS_KEY"), config::key("MINIO_SECRET_KEY"));
    if access.is_empty() || secret.is_empty() {
        return Err(invalid!(".env dosyasına MINIO_ACCESS_KEY ve MINIO_SECRET_KEY ekleyin."));
    }
    let endpoint = format!("http://{}", config::minio_endpoint()).parse().map_err(|_| invalid!("MINIO_ENDPOINT geçersiz."))?;
    let bucket = Bucket::new(endpoint, UrlStyle::Path, bucket.to_string(), "us-east-1").map_err(|e| invalid!("Ses deposu adresi geçersiz: {e}"))?;
    Ok((bucket, Credentials::new(access, secret)))
}

pub fn is_object(path: &str) -> bool { path.starts_with("s3://") }
pub fn reference(key: &str) -> String { format!("s3://{}/{key}", config::bucket()) }
fn split(path: &str) -> Result<(&str, &str)> {
    path.strip_prefix("s3://").and_then(|p| p.split_once('/')).ok_or_else(|| missing!("Ses adresi geçersiz."))
}

/// FFmpeg'in ve tarayıcının açabileceği adresi veya dosya yolunu döndürür.
pub fn source(path: &str) -> Result<String> {
    if is_object(path) {
        let (name, key) = split(path)?;
        let (bucket, login) = open(name)?;
        return Ok(bucket.get_object(Some(&login), key).sign(Duration::from_secs(12 * 3600)).to_string());
    }
    if !Path::new(path).is_file() {
        return Err(missing!("Dosya diskte bulunamadı. Taşındıysa klasörü yeniden içe aktarın."));
    }
    Ok(path.to_string())
}

pub fn ensure_bucket() -> Result<()> {
    let (bucket, login) = open(&config::bucket())?;
    match HTTP.head(bucket.head_bucket(Some(&login)).sign(MINUTE).as_str()).call() {
        Ok(_) => Ok(()),
        Err(ureq::Error::StatusCode(404)) => { HTTP.put(bucket.create_bucket(&login).sign(MINUTE).as_str()).send_empty()?; Ok(()) }
        Err(e) => Err(e.into()),
    }
}

pub fn put(path: &str, body: impl Read + Send + 'static, size: u64, content_type: &str) -> Result<()> {
    let (name, key) = split(path)?;
    let (bucket, login) = open(name)?;
    HTTP.put(bucket.put_object(Some(&login), key).sign(Duration::from_secs(6 * 3600)).as_str())
        .header("Content-Length", size.to_string()).header("Content-Type", content_type)
        .send(ureq::SendBody::from_owned_reader(body))?;
    Ok(())
}

/// Nesnenin boyutu; yoksa None.
pub fn size(path: &str) -> Result<Option<u64>> {
    let (name, key) = split(path)?;
    let (bucket, login) = open(name)?;
    match HTTP.head(bucket.head_object(Some(&login), key).sign(MINUTE).as_str()).call() {
        Ok(reply) => Ok(reply.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok())),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn delete(path: &str) -> Result<()> {
    let (name, key) = split(path)?;
    let (bucket, login) = open(name)?;
    HTTP.delete(bucket.delete_object(Some(&login), key).sign(MINUTE).as_str()).call()?;
    Ok(())
}
