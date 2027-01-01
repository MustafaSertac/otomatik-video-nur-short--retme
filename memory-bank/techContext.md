# Teknik bağlam

- Depo araçları (`tools/`, Rust paketi `arac`): paketleme, altyazı, iş akışı animasyonu. Stüdyodan bağımsız derlenir. Python yalnız eski `backend/` ve `studio.py` içindir.
- Animasyon FFmpeg ister (`VIDEO_FFMPEG`, stüdyonun indirdiği kopya veya sistemdeki); DejaVu Sans `dejavu` paketiyle içinde gelir.
- Stüdyo: Rust (axum), PostgreSQL 19.0, Redis 8.12.2 (önbellek), MinIO, `imageio-ffmpeg` paketinden alınan FFmpeg; Next.js 16, React 19, TypeScript, Node.js 20.9+. Görüntü ve videolar `work/studio/` içinde.
- Servis sürümleri `docker-compose.yml` içinde imaj özetiyle sabittir; `latest` kullanılmaz. Bağlantı noktaları: PostgreSQL 5434, Redis 6390, MinIO 9100 ve 9101. 5432, 5433 ve 9000 kullanıcının başka projelerinde.
- PostgreSQL verisi Docker biriminde tutulur; Windows klasörüne bağlamak yavaş ve bozulmaya açıktır. MinIO verisi `MINIO_DATA_DIR` klasöründe.
- Animasyon stilleri: Lemo-Opuscar `439b98a`, `STYLE_LIBRARY_DIR` klasöründe ayrı kopya. `~/lemo-opuscar` başka bir becerinindir, dokunulmaz.
- İsteğe bağlı Blender 5.2.6 LTS (GPL): indirme 406 MB, açılınca 916 MB. Kendi kurulumu olan `BLENDER_EXE` yazar.
- Windows'ta Rust için Visual Studio C++ araçları gerekir.
- Docker imajı: Debian trixie, Node 24, aynı FFmpeg 9.0.2 paketinin Linux sürümü, Noto yazı tipleri; 1,7 GB (indirme yaklaşık 440 MB).
- Hedef: OpenBot 0.88.0 aktarım biçimi (`openbot-instance-transfer`, sürüm 1).
- Metin dosyaları UTF-8 ve LF (`.gitattributes`). `dist/`, `work/` ve `.env*` git dışıdır.

## Komutlar

Depo kökünde çalıştırın.

```sh
cargo test -p arac
cargo run -p arac -- paket            # standart ZIP'i üret
cargo run -p arac -- paket --check    # ZIP'i kaynaklarla karşılaştır
cargo run -p arac -- paket --profile video --output dist/video-ekibi-codex.zip
cargo run -p arac -- paket --profile senaryo --output dist/video-ekibi-antigravity.zip
cargo run -p arac -- altyazi examples/shotlist.json work/tohum.srt
cargo run --release -p arac -- akis # assets/ içindeki animasyonu yeniler; --preview yalnız work/akis-onizleme.png üretir
docker compose up -d --wait         # PostgreSQL, Redis ve MinIO (başlatıcı bunu kendisi yapar)
cargo run --release                 # Stüdyoyu kurar ve açar; Windows'ta baslat.cmd (--no-browser, --api)
cargo run --release -- seed-yaz     # seed/ dosyalarını veritabanından üretir
cargo test                          # saf, studyo, akis, araclar, redissiz (en çok iki paketi aynı anda başlatın, 100 bağlantı sınırı dolar); önce cargo build --examples ve npm --prefix frontend ci (servisler açık olmalı)
cargo clippy --all-targets
npm --prefix frontend run typecheck
```

## Bilinen tuzaklar

- Docker kurulumunu denerken ayrı proje adı ve bağlantı noktası verin: `STUDYO_PORT=3100 docker compose -p video-ekibi-deneme -f self-hosted/docker-compose.yml up -d --wait`.
- Ayrı bir git çalışma kopyasında `.env` ve FFmpeg bulunmaz; Rust testlerinden önce `POSTGRES_*`, `REDIS_*`, `MINIO_*` ve `VIDEO_FFMPEG` ortam değişkenleri verilmeli.
- Çalışan `video-ekibi.exe` üzerine derlenemez. Deneme sunucusunu başka adla kopyalayıp çalıştırın.
- `--api` dahil başlatıcı `docker compose up` çalıştırır. Başka parolayla açılan deneme sunucusu gerçek servisleri yeniden kurabilir; denemede başlatıcıyı kullanmayın.
- Claude masaüstü uygulamasından `AppData` altına kurulan dosyayı yalnız o uygulama görür; dışarıdan açılan stüdyo bulamaz. Stüdyonun gereksinimlerini `AppData` altına kurmayın.
- Docker Desktop'ı Claude masaüstü uygulamasının içinden doğrudan başlatmak `dockerInference` hatası verebilir; `explorer.exe` ile başlatınca açıldı (2027-01-01). Yine açılmazsa kapatın, `AppData/Local/Docker/run` klasörünü yeniden adlandırıp açın. "Reset to factory defaults" veritabanını siler.
- Mağaza sürümü Python, `AppData/Local` içindeki Playwright tarayıcısını göremez; çizim araçlarını Node veya stüdyo üzerinden çalıştırın.
- Git Bash `/core/` gibi desenleri Windows yoluna çevirir; `MSYS_NO_PATHCONV=1` kullanın.
- Paketteki FFmpeg 9.0.2, NVENC için NVIDIA sürücüsü 610+ ister; eskiyse sıradaki çalışan kodlayıcı (Intel QSV, AMD AMF), o da yoksa `libx264` kullanılır.
- Gizli tarayıcı bölmesi ekranı saniyede bir yeniler; önizleme sayacı testte geride görünebilir.

- Blender betik hatasında 0 ile çıkar; `sahneler.py` hatada 3 ile kapanır. İlk karede gölgelendirici derlemesi bir dakikayı bulabilir.

- README'deki indirme bağlantıları GitHub v1.0.0 sürümüne, oynatıcı bağlantısı `hamidiye.site` adresine gider. Depodaki değişiklikler bunlara kendiliğinden yansımaz.
