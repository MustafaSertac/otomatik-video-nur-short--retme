//! Stüdyo: `cargo run --release` hepsini kurar ve başlatır.
//!
//! --no-browser  tarayıcıyı açmaz
//! --api         yalnız API'yi başlatır (geliştirme için)
//! --docker      imajın içinde: servisler ayrı konteynerde, panel derlenmiş hazırdır
//! ayar-yaz      .env dosyasını ve servis parolalarını üretir (Docker kurulumunun ilk adımı)
//! seed-yaz      veritabanındaki dizinden seed/ dosyalarını üretir

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let outcome = if has("seed-yaz") {
        studio::modules::seed::export().map(|r| println!("Seed yazıldı: {r}"))
    } else if has("ayar-yaz") {
        studio::launcher::write_secrets()
    } else {
        studio::launcher::run(!has("--no-browser"), has("--api"), has("--docker"))
    };
    if let Err(e) = outcome {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
