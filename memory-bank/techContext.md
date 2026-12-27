# Teknik bağlam

- Python 3.10+; paketleme, altyazı ve testler yalnız standart kütüphaneyi kullanır.
- Animasyon için ayrıca Pillow, DejaVu Sans ve FFmpeg gerekir.
- Stüdyo: Rust (axum), PostgreSQL 19.0, Redis 8.12.2 (önbellek), MinIO, `imageio-ffmpeg` paketinden alınan FFmpeg; Next.js 16, React 19, TypeScript, Node.js 20.9+. Görüntü ve videolar `work/studio/` içinde.
- Servis sürümleri `docker-compose.yml` içinde imaj özetiyle sabittir; `latest` kullanılmaz. Bağlantı noktaları: PostgreSQL 5434, Redis 6390, MinIO 9100 ve 9101. 5432, 5433 ve 9000 kullanıcının başka projelerinde.
- PostgreSQL verisi Docker biriminde tutulur; Windows klasörüne bağlamak yavaş ve bozulmaya açıktır. MinIO verisi `MINIO_DATA_DIR` klasöründe.
- Animasyon stilleri: Lemo-Opuscar `439b98a`, `STYLE_LIBRARY_DIR` klasöründe ayrı kopya. `~/lemo-opuscar` başka bir becerinindir, dokunulmaz.
- Windows'ta Rust için Visual Studio C++ araçları gerekir.
- Hedef: OpenBot 0.88.0 aktarım biçimi (`openbot-instance-transfer`, sürüm 1).
- Metin dosyaları UTF-8 ve LF (`.gitattributes`). `dist/`, `work/` ve `.env*` git dışıdır.

## Komutlar

Depo kökünde çalıştırın. Windows'ta `python3` yerine `py -3` kullanılabilir.

```sh
python3 -m unittest discover -s tests -v
python3 tools/package.py            # standart ZIP'i üret
python3 tools/package.py --check    # ZIP'i kaynaklarla karşılaştır
python3 tools/package.py --profile video --output dist/video-ekibi-codex.zip
python3 tools/package.py --profile senaryo --output dist/video-ekibi-antigravity.zip
python3 tools/subtitles.py examples/shotlist.json work/tohum.srt
python3 tools/animate.py            # assets/ içindeki animasyonu yeniler
docker compose up -d --wait         # PostgreSQL, Redis ve MinIO (başlatıcı bunu kendisi yapar)
cargo run --release                 # Stüdyoyu kurar ve açar; Windows'ta baslat.cmd (--no-browser, --api)
cargo run --release -- seed-yaz     # seed/ dosyalarını veritabanından üretir
cargo test                          # saf, studyo, akis, araclar, redissiz; önce cargo build --examples (servisler açık olmalı)
cargo clippy --all-targets
npm --prefix frontend run typecheck
```

## Bilinen tuzaklar

- Çalışan `video-ekibi.exe` üzerine derlenemez. Deneme sunucusunu başka adla kopyalayıp çalıştırın.
- `--api` dahil başlatıcı `docker compose up` çalıştırır. Başka parolayla açılan deneme sunucusu gerçek servisleri yeniden kurabilir; denemede başlatıcıyı kullanmayın.
- Çalışma kopyasında (worktree) `.env` ve FFmpeg yoktur; testler için `POSTGRES_*`, `REDIS_*` ve `VIDEO_FFMPEG` ortam değişkenlerini verin.
- Mağaza sürümü Python, `AppData/Local` içindeki Playwright tarayıcısını göremez; çizim araçlarını Node veya stüdyo üzerinden çalıştırın.
- Git Bash `/core/` gibi desenleri Windows yoluna çevirir; `MSYS_NO_PATHCONV=1` kullanın.
- Paketteki FFmpeg 9.0.2, NVENC için NVIDIA sürücüsü 610+ ister; eskiyse `libx264` kullanılır.
- Gizli tarayıcı bölmesi ekranı saniyede bir yeniler; önizleme sayacı testte geride görünebilir.

- `tools/animate.py`, `player.html` dosyasını kodlama belirtmeden okuyup yazar; UTF-8 varsayılanı olmayan Windows Python'da Türkçe karakterler bozulabilir. `python -X utf8` ile çalıştırın.
- `animate.py --preview` çıktıyı sabit `/tmp/ob-detail.png` yoluna yazar; Windows'ta bu klasör olmayabilir.
- README'deki indirme bağlantıları GitHub v1.0.0 sürümüne, oynatıcı bağlantısı `hamidiye.site` adresine gider. Depodaki değişiklikler bunlara kendiliğinden yansımaz.
