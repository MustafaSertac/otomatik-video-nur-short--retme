# Güncel durum

_Son güncelleme: 2027-01-01_

## Şu an

Stüdyo Rust'a taşındı ve otomatik akışlar çalışıyor: konu yazılıyor, video çıkıyor. Kullanım: [docs/studyo.md](../docs/studyo.md), [docs/akislar.md](../docs/akislar.md).

Son eklenen (kullanıcı isteği, kolay kurulum): yalnız Docker ile kurulum, `self-hosted/` ve [docs/docker.md](../docs/docker.md). İmaj henüz yayımlanmadı.

Ondan önce (kullanıcı isteği): her sayfada **Geri** düğmesi (`frontend/components/Back.tsx`). Önceki sayfaya döner; geride stüdyo sayfası yoksa **Video yap** ekranını açar. O ekranda düğme görünmez.

Ondan önce (kullanıcı isteği): **CLI ile** seçilince Claude, ChatGPT (Codex) veya OpenCode seçilir; stüdyo kurulum, giriş ve denemeyi adım adım yaptırır (`cli.rs`, `CliPanel.tsx`).

Ondan önce (kullanıcı isteği, hız için): hazır çizim parçaları eski filmlerden kendiliğinden ayrılır; ücretli fotoğraflar ve film kodlama eş zamanlı (Ayarlar → **Animasyon hızı**); ekran kartıyla kodlama Ayarlar'da seçenek.

Ondan önce: 3B sahneler (`blender.rs`, `server/kits/blender/`).

Ondan önce: kütüphane stillerinde hazır çizim parçaları (`parcalar.js`); ikinci filmden sonra yapay zekâ yalnız sahneleri yazar (kullanıcı isteği, hız için).

Önceki düzeltme: “Animasyon 4 turda düzelmedi … headless browser is not installed” hatası. Çizim tarayıcısı artık kütüphane klasöründe; eksikse kendiliğinden kurulur.

Önceki ekleme: **Videolarım** listesinde küçük resimler (`render::thumb`, `/api/outputs/{dosya}/thumb`).

## Kararlar

- Arka uç ve depo araçları Rust (kullanıcı kararı). Eski Python sürümü `backend/` ve `studio.py` içinde karşılaştırma için duruyor; kullanıcı kalmasını istedi (2026-12-27).
- Kodda arama yapmadan önce memory bank'e bakılır (kullanıcı kuralı, `CLAUDE.md`).
- Fotoğraflar eş zamanlı, video sırayla üretilir (kullanıcı kararı, 2027-01-01).
- Belirleyici olan sağlayıcı değil erişim yöntemi: CLI (varsayılan), tek API, çok yönlü, yerel.
- Öncelik kolay kullanım (kullanıcı isteği). Yeni özellik eklerken açılış ekranı sade kalmalı.
- Ses, görsel ve video için ücretli araçlar Stüdyo ayarlarından seçilir (kullanıcı isteği). Whisper, Sora ve Veo yok: Whisper kullanılmıyor, Sora kapatıldı, Veo da Gemini API'den kalktı (yerine Gemini Omni Flash).
- Doğa videoları otomatik iner, ama önce kullanıcı izni gerekir ve ne yapıldığı ekranda anlaşılır biçimde yazar (kullanıcı isteği). Pixabay otomatik arama için kullanıcının ücretsiz anahtarını ister.
- Whisper kullanılmıyor. Ses ve zamanlı metin kaynağı Hugging Face'teki `risaleinur` hesabı.
- Sohbet metni depoya girmez, kaynağından iner. Sesler gerektikçe veya toplu iner. Projeler `seed/projeler/` klasörüne kullanıcı isterse yazılır.
- PostgreSQL 19.0, MinIO ve Redis; sürümler sabit. Elasticsearch gereksiz bulundu.
- 3B sahneler (kullanıcı kararı, 2026-12-27): hazır Blender klipleri varsayılan; Blender Ayarlar'dan isteğe bağlı kurulur, kullanıma göre "önerilir / önerilmez" yazılır.
- Sohbetlerin 48 kHz sürümü alınır.
- Git geçmişi kullanıcı isteğiyle sıfırlandı. Uzak depo: `MustafaSertac/otomatik-video-nur-short--retme` (herkese açık, `main`); kullanıcı isteyince push yapılır.

## Sıradaki adım

- Stüdyo imajını yayımla: GitHub'da Actions → **Stüdyo imajı** → Run workflow, sonra paketi herkese açık yap. O zamana kadar `docker compose up` imajı koddan derler.
- Docker kurulumunda Claude oturumu açıp bir Çöp Adam ve bir kütüphane stili filmi üret.
- Panel, `/api` isteklerini `Host` başlığını değiştirerek ilettiği için yabancı adla gelen okuma istekleri de yanıtlanıyor; her iki kurulumda da panelde adres denetimi eklenmeli.
- CLI programlarını geçerli bir hesapla **Dene** ile sına, sonra bir video üret.
- Yeni insan hareketiyle bir Çöp Adam ve bir kütüphane filmi üretip izle (yalnız eski film kodlarıyla denendi, yapay zekâ çağrılmadı).
- Aynı kütüphane stilinde art arda iki film üretip hazır parçaların kazandırdığı süreyi ölç. Kurulu beş eski stilin parçaları açılışta ayrıldığı için kazanç ilk filmde beklenir.
- İki filmi gerçek yapay zekâyla aynı anda kodlat, süreyi ve kullanım sınırını izle.
- 3B sahnelerle gerçek yapay zekânın seçtiği bir video üretip izle.
- Kullanıcı Ayarlar'a Wikimedia iletişim adresini yazınca indirmeyi bu kimlikle yeniden dene (yeni kimlikle henüz denenmedi).
- Yerel Ollama modeliyle akışı bir kez dene.
- Pexels ve Pixabay kaynaklarını anahtar girilince dene.
- Kullanıcı bir araç anahtarı girince Üretim araçlarını gerçek servisle, önce kısa bir seslendirmeyle dene.
- README'deki v1.0.0 indirmeleri yeni ajan kurallarını içermiyor; yeni sürüm gerekir.
