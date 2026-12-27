# İlerleme

_Son güncelleme: 2026-12-27_

## Tamamlanan

- 6 ajan profili ve becerisi
- Tekrarlanabilir paketleme (`--only`, `--profile`, `--check`)
- Sahne listesinden SRT üretimi
- Kurulum, uygulama ve entegrasyon belgeleri
- 14 bölümlük animasyon ve oynatıcı
- Stüdyo: Rust arka uç, Next.js panel, çift tıkla açılan `baslat.cmd`. Rust testleri: 16 saf, uçtan uca stüdyo, 10 bölümlük akış, 6 bölümlük ücretli araçlar, Redis'siz çalışma; hepsi geçiyor (2026-12-27)
- Akışlar: 8 adım, dört erişim yöntemi, onay, konu listesi, sürdürme; biten videoyu revize etme ve yeniden üretme, önceki sürümler
- Doğa videoları: Wikimedia kaynağı (iletişim adresi ister), izin ayarı, siteden elle indirip ekleme. Gerçek arama ve bir şelale videosunun indirilmesi denendi (2026-12-27)
- Gerçek denemeler (Claude CLI, 2026-12-27): bir yarı otomatik ve iki konuluk tam otomatik çöp adam videosu tamamlandı, 32–49 sn. Kodlama 4–7 dk, film başına yaklaşık 80–120 bin belirteç. Su Mürekkebi stiliyle 61 sn'lik film: onay dışında 14 dk, 168 bin belirteç
- Altyazı zamanlaması: ilk videonun elle bulunan 12 sınırının 12'si ±0,3 sn içinde
- Yeni bilgisayar denemesi: boş veritabanı ve boş ses alanıyla seed yüklendi, kayıt indirildi
- Stil denetimi: 99 örnekten 72'si bu bilgisayarda kare çizdi (eksik yazı tiplerinin yerine sistem yazı tipiyle). 27'si denenemedi: örnekleri depoda bulunmayan görsel, veri veya sayfa istiyor. Çizim motoru hatası görülmedi
- Arşiv dizini: 2.095 sohbet (569.561 cümle, kelime zamanlı) ve 789 kitap kaydı (91.792 cümle, 15 kitap, sayfa bağlı), 5.938 sayfa metni. Seslerin tamamı MinIO'da: 2.884 kayıt, 118 GB, eksik yok (2026-12-27)
- Arama ölçümü, gerçek arşiv (661.353 cümle), indirme ve video üretimi sürerken: konu aramaları 16–96 ms, "bir" ve "ve" gibi en sık kelimeler en çok 284 ms
- Önbellek ölçümü (ortanca): PostgreSQL 47 ms, Redis 10 ms, süreç belleği 6 ms. Redis durdurulduğunda arama sürdü; ilk istek 0,4 sn
- 15 saniyelik deneme videosu işlemciyle 15 saniyede üretildi
- Stüdyo'da ücretli üretim araçları: yapay ses, görsel ve video. Beş servisin biçimini taklit eden yerel sunucuyla test edildi, panelde baştan sona denendi (2026-12-27)
- OpenBot paketi için üretim araçlarını seçtiren `ayarlar.html`; 375 ve 1200 piksel genişlikte tarayıcıda denendi
- 8 Python testinin tamamı geçiyor (2026-12-27); `video-ekibi.zip` kaynaklarla eşleşiyor

## Doğrulanmamış

- ElevenLabs, OpenAI, Google, FLUX ve Runway'in gerçek servisleriyle üretim (anahtar yok; istek biçimleri resmî belgelerden alındı)
- Pexels ve Pixabay araması (API anahtarı yok); gerçek Claude, OpenAI ve Gemini API anahtarları (yalnız sahte sunucuyla denendi); NASA ve The Met'te gerçek arama denendi, gerçek indirme denenmedi
- Ekran kartıyla kodlama (kurulu sürücü eski)
- `ayarlar.html` mesajının gerçek OpenBot ajanlarıyla çalışması
- Farklı bir telefonda uçtan uca üretim (README'de belirtiliyor)

## Bilinen eksikler

- Kitaplarda kelime zamanı yok, cümle içinde tahmin edilir. Kitap kayıtlarında 6.287 yerde arşivde olmayan bölüm var; hepsi işaretli.
- Kitap seslerinin lisansı iki veri kümesinde farklı yazıyor (CC BY 4.0 ve ticari olmayan); sohbetlerde lisans yok. Ticari yayından önce netleşmeli.
- 99 stilin çoğu gerçek filmde denenmedi; galeride "Henüz denenmedi" yazar. Üç stil görsel üreten servis ister ve kilitlidir.
- Animasyonlarda müzik ve efekt sesi yok.
- `tools/animate.py` için test yok; Windows'a özgü sorunları [techContext.md](techContext.md) içinde.
- `SKILL.md` ile profil `description` uyumu yalnız üretim ayarı kuralları için test ediliyor.
