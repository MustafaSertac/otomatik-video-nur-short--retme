//! Depo araçları: OpenBot paketi, SRT ve iş akışı animasyonu.
pub mod animate;
pub mod package;
pub mod subtitles;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
