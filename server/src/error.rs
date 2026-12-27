//! Tek hata türü. İletiler kullanıcıya gösterildiği için Türkçedir.
use std::fmt;

#[derive(Debug, Clone)]
pub enum Error {
    Missing(String),
    Invalid(String),
    Conflict(String),
    Cancelled,
    Internal(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Missing(t) | Error::Invalid(t) | Error::Conflict(t) | Error::Internal(t) => f.write_str(t),
            Error::Cancelled => f.write_str("İptal edildi"),
        }
    }
}

impl std::error::Error for Error {}

macro_rules! internal {
    ($($kind:ty => $label:literal),* $(,)?) => {$(
        impl From<$kind> for Error {
            fn from(e: $kind) -> Self { Error::Internal(format!(concat!($label, ": {}"), e)) }
        }
    )*};
}
internal! {
    r2d2::Error => "Veritabanına bağlanılamadı",
    std::io::Error => "Dosya işlemi başarısız",
    serde_json::Error => "Veri okunamadı",
    parquet::errors::ParquetError => "Arşiv dosyası okunamadı",
}

impl From<postgres::Error> for Error {
    fn from(e: postgres::Error) -> Self {
        let detail = e.as_db_error().map(|d| d.message().to_string()).unwrap_or_else(|| e.to_string());
        Error::Internal(format!("Veritabanı hatası: {detail}"))
    }
}

impl From<ureq::Error> for Error {
    /// Adres yazılmaz, çünkü adreste anahtar veya erişim imzası bulunabilir.
    fn from(e: ureq::Error) -> Self {
        Error::Invalid(match e {
            ureq::Error::StatusCode(code) => format!("Karşı taraf hata verdi (HTTP {code})."),
            ureq::Error::Timeout(_) => "Bağlantı zaman aşımına uğradı.".into(),
            ureq::Error::Io(e) => format!("Bağlantı kesildi ({}).", e.kind()),
            ureq::Error::HostNotFound => "Adres bulunamadı. İnternet bağlantınızı kontrol edin.".into(),
            _ => "Bağlantı kurulamadı.".into(),
        })
    }
}

#[macro_export]
macro_rules! invalid { ($($t:tt)*) => { $crate::error::Error::Invalid(format!($($t)*)) }; }
#[macro_export]
macro_rules! missing { ($($t:tt)*) => { $crate::error::Error::Missing(format!($($t)*)) }; }
