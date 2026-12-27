//! Depo araçları. Kök klasörde çalıştırın:
//!
//! cargo run -p arac -- paket [--only video kesit ...] [--profile video] [--output yol.zip] [--check]
//! cargo run -p arac -- altyazi sahneler.json altyazi.srt
//! cargo run --release -p arac -- akis [--output klasör] [--preview]
use std::path::{Path, PathBuf};

use arac::{Result, animate, package, subtitles};
use sha2::{Digest, Sha256};

const USAGE: &str = "Kullanım:
  arac paket [--only AJAN ...] [--profile AJAN] [--output YOL.zip] [--check]
  arac altyazi SAHNELER.json ALTYAZI.srt
  arac akis [--output KLASÖR] [--preview]
Ajanlar: video kesit risale senaryo stok kurgu";

fn ends(path: &Path, kind: &str) -> bool { path.extension().is_some_and(|e| e.eq_ignore_ascii_case(kind)) }
/// Dosya henüz yoksa klasörüne bakılır.
fn same(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok().or_else(|| Some(std::path::absolute(p).ok()?.parent()?.canonicalize().ok()?.join(p.file_name()?)));
    real(a).is_some() && real(a) == real(b)
}
fn write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    Ok(std::fs::write(path, data)?)
}

fn paket(root: &Path, args: &[String]) -> Result<()> {
    let (mut only, mut profile, mut output, mut check) = (Vec::new(), None, None, false);
    let mut args = args.iter().map(String::as_str).peekable();
    while let Some(arg) = args.next() {
        match arg {
            "--only" => {
                while let Some(key) = args.next_if(|a| !a.starts_with("--")) { only.push(key); }
                if only.is_empty() { return Err("--only için en az bir ajan yazın.".into()); }
            }
            "--profile" => profile = Some(args.next().ok_or("--profile için ajan yazın.")?),
            "--output" => output = Some(PathBuf::from(args.next().ok_or("--output için yol yazın.")?)),
            "--check" => check = true,
            other => return Err(format!("Bilinmeyen seçenek: {other}\n{USAGE}").into()),
        }
    }
    if only.is_empty() { only = package::KEYS.to_vec(); }
    let (custom, standard) = (profile.is_some() || only != package::KEYS, root.join("video-ekibi.zip"));
    let dest = output.unwrap_or_else(|| if custom { root.join("dist/ekibim.zip") } else { standard.clone() });
    if !ends(&dest, "zip") || (custom && same(&dest, &standard)) { return Err("Özel paket için farklı bir .zip yolu kullanın.".into()); }
    let data = package::build(root, &only, profile)?;
    if !check { write(&dest, &data)?; }
    else if std::fs::read(&dest).ok().as_ref() != Some(&data) { return Err("ZIP yok veya kaynaklarla eşleşmiyor. Önce paketi üretin.".into()); }
    println!("{} ajan | {} | SHA-256 {}", only.len(), dest.display(), hex::encode(Sha256::digest(&data)));
    Ok(())
}

fn altyazi(args: &[String]) -> Result<()> {
    let [input, output] = args else { return Err(USAGE.into()) };
    let (input, output) = (Path::new(input), Path::new(output));
    if !ends(output, "srt") || same(input, output) { return Err("Çıktı için ayrı bir .srt dosyası seçin.".into()); }
    write(output, subtitles::render(&serde_json::from_str(&std::fs::read_to_string(input)?)?)?.as_bytes())?;
    println!("{}", output.display());
    Ok(())
}

fn akis(root: &Path, args: &[String]) -> Result<()> {
    let (mut output, mut small) = (None, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => output = Some(PathBuf::from(args.next().ok_or("--output için klasör yazın.")?)),
            "--preview" => small = true,
            other => return Err(format!("Bilinmeyen seçenek: {other}\n{USAGE}").into()),
        }
    }
    let out = if small { output.unwrap_or_else(|| root.join("work")).join("akis-onizleme.png") } else { output.unwrap_or_else(|| root.join("assets")) };
    if small { animate::preview(root, &out)?; } else { animate::render(root, &out)?; }
    println!("{}", out.display());
    Ok(())
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("depo kökü");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match args.first().map(String::as_str) {
        Some("paket") => paket(root, &args[1..]),
        Some("altyazi") => altyazi(&args[1..]),
        Some("akis") => akis(root, &args[1..]),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = outcome {
        eprintln!("{e}");
        std::process::exit(2);
    }
}
