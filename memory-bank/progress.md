# İlerleme

_Son güncelleme: 2027-01-01_

## Tamamlanan

- 6 ajan profili ve becerisi
- Tekrarlanabilir paketleme (`--only`, `--profile`, `--check`)
- Sahne listesinden SRT üretimi
- Kurulum, uygulama ve entegrasyon belgeleri
- 14 bölümlük animasyon ve oynatıcı
- Stüdyo: Rust arka uç, Next.js panel, çift tıkla açılan `baslat.cmd`. Stüdyo testleri: 26 saf, uçtan uca stüdyo, 13 bölümlük akış, 6 bölümlük ücretli araçlar, Redis'siz çalışma; hepsi geçiyor (2027-01-01)
- Akışlar: 9 adım, dört erişim yöntemi, onay, konu listesi, sürdürme; biten videoyu revize etme ve yeniden üretme (ikisinde de görüntü ve animasyon stili değişebilir), önceki sürümler
- **Videolarım** listesinde küçük resimler: videonun 3. saniyesindeki kare ilk istekte çıkarılır, `outputs/` içinde `.thumb.jpg` olarak saklanır; eski videolarda da çalışır (2026-12-27)
- **Görüntülerim**: klasörler, arama, süzme, sıralama, toplu taşıma ve silme, çoklu sürükle bırak ekleme, ad ve lisans düzeltme; sahne seçicide klasör süzme. Beş test paketi geçti, masaüstü ve 375 piksel genişlikte tarayıcıda denendi (2027-01-01)
- Üst çubukta **Geri** düğmesi: sırayla geri dönüş ve doğrudan açılan sayfadan **Video yap** ekranına geçiş tarayıcıda denendi (2027-01-01)
- Çizim tarayıcısı hatası giderildi: tarayıcı kütüphane klasörüne kuruldu, takılan 8, 11 ve 12 numaralı filmlerin kodu onunla kare çizdi (2026-12-27). Kalın Yağlı Boya stiliyle 58 sn'lik film stüdyoda üretildi: kodlama ve denetim 8,5 dk (1 tur), çizim ve kurgu yaklaşık 4 dk
- Hazır çizim parçaları: kod ve testler hazır, sahte yapay zekâyla denendi (2026-12-27). Eski dört kütüphane filminde yeniden kullanılabilir çizimler satırların yaklaşık yarısıydı
- Eski filmden parça ayırma: kurulu beş stilin beşinde de kareler birebir aynı; kodun yüzde 49–76'sı hazır parçaya geçti, stil başına 14–20 sn, yapay zekâ kullanılmadı (2027-01-01)
- Ücretli fotoğraflar 4'erli eş zamanlı: sahte servisle test edildi (2027-01-01)
- Ekran kartı seçeneği: bu bilgisayarda Intel QSV seçiliyor (NVIDIA sürücüsü 512.89, gereken 610+). 15 sn'lik videoda QSV 4,2 sn, işlemci 4,7 sn; QSV dosyası yüzde 22 büyük, yani kazanç küçük (2027-01-01)
- Docker kurulumu: boş kurulum açıldı, kitap sesi indirilip 24,5 sn'lik video üretildi, çizim tarayıcısı, Claude CLI, Codex ve OpenCode kuruldu, Ollama'ya ulaşıldı; imaj yenilenince proje, video ve anahtarlar korundu. Kare başına çizim: Çöp Adam 0,13 sn, WebGL'li kütüphane filmleri 0,6 ile 18 sn üzeri; bu yüzden konteynerde WebGL yasak (2027-01-01)
- CLI ile yapay zekâ seçimi: Claude, Codex, OpenCode. Algılama ve hata iletileri bu bilgisayardaki gerçek Claude ve OpenCode ile, başarılı yanıt yalnız sahte programlarla denendi (2027-01-01)
- Stüdyo imajı GitHub iş akışıyla yayımlandı ve girişsiz indirilebiliyor; iş akışı boş Linux kurulumunu da denedi (2027-01-01)
- Panel yabancı site adıyla gelen `/api` isteklerini reddediyor; doğru ve yabancı adreslerle denendi; 2.0.1 imajından itibaren (2027-01-01)
- 3B sahneler: 12 hazır Blender klibi (18 MB, depoda), Ayarlar'dan tek tıkla kurulan ve kaldırılan Blender, bilgisayara ve konuya göre "önerilir / önerilmez" etiketi. Panelden gerçek kurulum, 19 sn'lik klipli ve özel çizimli video, iptal, sürdürme ve kaldırma denendi (yapay zekâ yanıtları sahte); GTX 1650'de 45 sn'lik video için ölçülen çizim süresi yaklaşık 17 dk (2026-12-27)
- Eş zamanlı film kodlama (1–4, Ayarlar'dan): sayı sınırı ve tek tek çizim sahte işlerle test edildi (2026-12-27)
- Doğa videoları: Wikimedia kaynağı (iletişim adresi ister), izin ayarı, siteden elle indirip ekleme. Gerçek arama ve bir şelale videosunun indirilmesi denendi (2026-12-27)
- Gerçek denemeler (Claude CLI, 2026-12-27): bir yarı otomatik ve iki konuluk tam otomatik çöp adam videosu tamamlandı, 32–49 sn. Kodlama 4–7 dk, film başına yaklaşık 80–120 bin belirteç. Su Mürekkebi stiliyle 61 sn'lik film: onay dışında 14 dk, 168 bin belirteç
- Doğal insan hareketi: planlı adımlar, gövde ağırlığı, sırayla yerleşen eklemler, art arda kare denetimi. Eski dört Çöp Adam filminin koduyla ölçüldü: basan ayağın kayması film 1'de 1.768 pikselden 15'e, film 6'da 1.860'tan 0'a indi (2026-12-27)
- Altyazı zamanlaması: ilk videonun elle bulunan 12 sınırının 12'si ±0,3 sn içinde
- Yeni bilgisayar denemesi: boş veritabanı ve boş ses alanıyla seed yüklendi, kayıt indirildi
- Stil denetimi: 99 örnekten 72'si bu bilgisayarda kare çizdi (eksik yazı tiplerinin yerine sistem yazı tipiyle). 27'si denenemedi: örnekleri depoda bulunmayan görsel, veri veya sayfa istiyor. Çizim motoru hatası görülmedi
- Arşiv dizini: 2.095 sohbet (569.561 cümle, kelime zamanlı) ve 789 kitap kaydı (91.792 cümle, 15 kitap, sayfa bağlı), 5.938 sayfa metni. Seslerin tamamı MinIO'da: 2.884 kayıt, 118 GB, eksik yok (2026-12-27)
- Arama ölçümü, gerçek arşiv (661.353 cümle), indirme ve video üretimi sürerken: konu aramaları 16–96 ms, "bir" ve "ve" gibi en sık kelimeler en çok 284 ms
- Önbellek ölçümü (ortanca): PostgreSQL 47 ms, Redis 10 ms, süreç belleği 6 ms. Redis durdurulduğunda arama sürdü; ilk istek 0,4 sn
- 15 saniyelik deneme videosu işlemciyle 15 saniyede üretildi
- Stüdyo'da ücretli üretim araçları: yapay ses, görsel ve video. Beş servisin biçimini taklit eden yerel sunucuyla test edildi, panelde baştan sona denendi (2026-12-27)
- OpenBot paketi için üretim araçlarını seçtiren `ayarlar.html`; 375 ve 1200 piksel genişlikte tarayıcıda denendi
- Depo araçları Python'dan Rust'a çevrildi (`tools/`, `arac`). ZIP, SRT ve `akis.html` eski Python çıktısıyla bayt bayt aynı, animasyon gözle aynı (SSIM 0,963). 9 test geçiyor (2026-12-27)

## Doğrulanmamış

- Docker kurulumunda Claude, Codex ve OpenCode oturumu ve yapay zekânın yazdığı film; WebGL yasağının kütüphane stillerinin görünüşüne etkisi; macOS
- Codex ve OpenCode ile gerçek başarılı yanıt; kurulum ve giriş pencerelerinin baştan sona kullanımı
- ElevenLabs, OpenAI, Google, FLUX ve Runway'in gerçek servisleriyle üretim (anahtar yok; istek biçimleri resmî belgelerden alındı)
- Yeni hareket kurallarıyla yapay zekânın yazdığı film; kütüphane stillerinde `hareket.js` kullanımı
- Hazır parçaların gerçek filmde kazandırdığı süre ve yapay zekânın iki dosyayı doğru ayırması
- 3B sahne seçimi gerçek yapay zekâyla denenmedi (yalnız sahte yanıtlarla). Blender kurulumu yalnız Windows'ta denendi; macOS ve Linux'ta `BLENDER_EXE` gerekir
- Pexels ve Pixabay araması (API anahtarı yok); gerçek Claude, OpenAI ve Gemini API anahtarları (yalnız sahte sunucuyla denendi); NASA ve The Met'te gerçek arama denendi, gerçek indirme denenmedi
- NVIDIA ve AMD ile kodlama (sürücü eski, AMD kart yok)
- `ayarlar.html` mesajının gerçek OpenBot ajanlarıyla çalışması
- Farklı bir telefonda uçtan uca üretim (README'de belirtiliyor)

## Bilinen eksikler

- Kitaplarda kelime zamanı yok, cümle içinde tahmin edilir. Kitap kayıtlarında 6.287 yerde arşivde olmayan bölüm var; hepsi işaretli.
- Kitap seslerinin lisansı iki veri kümesinde farklı yazıyor (CC BY 4.0 ve ticari olmayan); sohbetlerde lisans yok. Ticari yayından önce netleşmeli.
- 99 stilin çoğu gerçek filmde denenmedi; galeride "Henüz denenmedi" yazar. Üç stil görsel üreten servis ister ve kilitlidir.
- Animasyonlarda müzik ve efekt sesi yok.
- `SKILL.md` ile profil `description` uyumu yalnız üretim ayarı kuralları için test ediliyor.
