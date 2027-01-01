# Video Ekibi Stüdyo

Stüdyo, ders arşivinden altyazılı dikey (9:16) video üretir. İki yolu vardır:

- **Konu yazın:** yapay zekâ bölümü bulur ve videoyu hazırlar. [Akış rehberi](akislar.md)
- **Sözü kendiniz seçin:** arşivde arayın, sahneleri elle düzenleyin. Yapay zekâ gerekmez.

Kendi bilgisayarınızda çalışır.

## Başlatma

Yalnız Docker ile, başka bir şey kurmadan çalıştırmak için [Docker ile kurulum](docker.md) sayfasına bakın. Ekran kartını ve bütün çizim stillerini kullanmak için aşağıdaki yolu izleyin.

Bir kez kurulması gerekenler: [Docker Desktop](https://www.docker.com/products/docker-desktop/), [Node.js 20.9+](https://nodejs.org) ve [Rust](https://rustup.rs). Sonra depo klasöründeki **`baslat.cmd`** dosyasına çift tıklayın. macOS ve Linux'ta:

```sh
cargo run --release
```

İlk açılışta parolalar üretilir, servisler ve panel hazırlanır, kitap dizini yüklenir. Sonra tarayıcıda <http://localhost:3000> açılır. Kapatmak için siyah pencerede Ctrl+C'ye basın.

## Arşiv ve sesler

Kitaplarda arama ilk açılıştan sonra hazırdır. Sohbetlerin metni arkada iner (yaklaşık 120 MB). Sesler siz dinleyince veya video üretince iner; isterseniz **Ayarlar → Sesler** bölümünden toplu indirin.

| Arşiv | İçerik | Tamamı |
| --- | --- | --- |
| Sohbetler | 2.095 sohbet, 955 saat, 48 kHz | 106 GB |
| Kitap okumaları | 15 kitaptan 91.792 cümle, 203 saat, 16 kHz | 18 GB indirme |

- İndirme kesilirse kaldığı yerden sürer. Diskte yer yetmeyecekse başlamaz.
- Kitap sesleri cümle cümle yayımlanmıştır. Arşivde olmayan bölümün yerine 2 saniye sessizlik konur ve panel uyarır.
- Sohbetlerde her kelimenin zamanı bellidir. Kitaplarda cümle zamanı kesin, kelime zamanı tahminidir.

**Kullanım koşulları:** Kitap sesleri bir veri kümesinde CC BY 4.0, diğerinde yalnız ticari olmayan kullanım koşuluyla yayımlanmış. Sohbet veri kümesinde izin alındığı yazıyor, ama lisans belirtilmemiş. Reklamlı veya ücretli yayından önce hak sahiplerine sorun. Kaynak bilgisi her videonun kaynak listesine eklenir.

## Kendi ses arşivinizi ekleme

Ses ile dökümü aynı klasöre, aynı adla koyun: `ders-01.mp3` ve `ders-01.srt`. **Arşiv** ekranındaki **Arşive kayıt ekle** bölümüne klasör yolunu yazın. Alt klasörler de taranır, dosyalarınız yerinde kalır. Klasörü yeniden eklediğinizde yalnız değişen kayıtlar işlenir.

| Biçim | Beklenen içerik |
| --- | --- |
| SRT, VTT | Standart zamanlı altyazı |
| JSON, JSONL | `start`, `end`, `text` alanlı satırlar; JSON'da `segments` listesi de olur |
| CSV, TSV | `start`, `end`, `text` sütunları |

Arama Türkçe harf farkını ve Arapça harekeleri dikkate almaz: `saksiya` yazınca `saksıya` da bulunur. Tam ifade için tırnak kullanın. **Kitap sayfaları** ekranı basılı sayfalarda arar ve sayfayı okuyan sesi cümle cümle dinletir.

## Sözü kendiniz seçerek video hazırlama

1. Arama sonucunda **Video yap** düğmesine basın. Yaklaşık 36 saniyelik bir bölüm önerilir. Üst sınır 180 saniyedir.
2. Sahnelerin metnini ve süresini düzeltin; değişiklikler kendiliğinden kaydedilir. "Süre tahmini" yazan sahneleri sesle karşılaştırın.
3. Ayet, hadis ve kitap alıntılarını işaretleyin. Eser, baskı ve sayfayı yazıp basılı kaynakla karşılaştırın. Karşılaştırılmamış alıntı varsa videoya **TASLAK** yazısı basılır.
4. Her sahneye kitaplıktan veya stok aramasından görüntü seçin.
5. **Video üret** düğmesine basın. MP4, SRT ve kaynak listesini indirin.

## Stok görüntü

NASA ve The Met'in İslam sanatı koleksiyonu anahtarsız çalışır. Wikimedia Commons'taki doğa videoları için anahtar yerine Ayarlar sayfasına yazacağınız bir iletişim adresi gerekir. Wikimedia'dan yalnız kamu malı, CC0 ve CC BY lisanslı videolar alınır; çekenin adı akışla üretilen videonun açıklamasına yazılır. Paylaşırken bu satırı silmeyin. Pexels ve Pixabay için ücretsiz API anahtarını **Ayarlar** sayfasına girin.

Dosya siz seçince, akışta izin verince veya otomatik indirme açıksa indirilir. Kaynak, üretici ve lisans bilgisi dosyayla saklanır. Mixkit, Coverr ve diğer sitelerden indirdiğiniz dosyaları **Görseller** ekranından ekleyin.

### Görüntüleri düzenleme

**Görseller → Görüntülerim** ekranında:

- **Dosya ekle** ile veya dosyaları sayfaya sürükleyerek birden çok dosyayı birlikte ekleyin. Kaynak ve lisans hepsine yazılır. Açık olan klasör hazır seçili gelir.
- Soldan **Yeni klasör** açın. Dosyayı klasörün adına sürükleyin ya da köşesindeki kutuyla seçip **Klasöre taşı** deyin; bir kerede birçok dosya taşınabilir.
- Ada göre arayın; türe veya nereden geldiğine göre süzün; tarihe, ada veya süreye göre sıralayın. Sıralama seçiminiz hatırlanır.
- **Düzenle** ile adı ve klasörü değiştirin. Kaynak ve lisans yalnız kendi eklediğiniz dosyalarda değişir.

Klasörü kaldırmak içindeki dosyaları silmez. Klasörler yalnız stüdyoda görünür, dosyaların diskteki yeri değişmez. Sahneye görüntü seçerken de klasöre göre süzebilirsiniz.

## Dosyalar

| Ne | Nerede |
| --- | --- |
| Görüntüler ve üretilen videolar | `work/studio/` veya `.env` içindeki `VIDEO_DATA_DIR` |
| Ses arşivi | MinIO, `.env` içindeki `MINIO_DATA_DIR` klasörü |
| İndeks ve projeler | PostgreSQL, Docker birimi `video-ekibi_postgres-data` |
| Arama önbelleği | Redis; yedek gerekmez, kapanırsa arama çalışmaya devam eder |

Projelerin yedeğini almak için:

```sh
docker compose exec postgres pg_dump -U video_ekibi -Fc -f /tmp/yedek.dump video_ekibi
docker compose cp postgres:/tmp/yedek.dump yedek.dump
```

`docker compose down -v` veritabanını siler; `-v` olmadan kullanın. MinIO paneli <http://127.0.0.1:9101> adresindedir, giriş bilgileri `.env` dosyasındadır.

## Ekran kartı

[3B sahneleri Blender ile çizmek](akislar.md#3b-sahneler) isteğe bağlıdır ve ekran kartı ister; hazır klipler istemez.

Stüdyo açılırken NVIDIA, Intel ve AMD kartlarını dener; çalışanı MP4 kodlamada kullanır, yoksa işlemciyle sürer. **Ayarlar → Video kodlama** bölümünde hangisinin kullanıldığı yazar, isterseniz kapatırsınız. Paketteki FFmpeg 9.0.2, NVIDIA sürücüsünün 610 veya üstü olmasını ister; güncelledikten sonra stüdyoyu yeniden açın.

## Sınırlar

- Ses kaydını yazıya dökmez. Döküm hazır olmalıdır.
- Fotoğraf gibi gerçekçi görüntüyü ve yapay sesi kendisi üretmez; bunun için [ücretli araçlardan](akislar.md#ücretli-araçlar-yapay-ses-görsel-ve-video) birinin anahtarı gerekir.
- Tek kullanıcı içindir ve yalnız bu bilgisayardan açılır.
