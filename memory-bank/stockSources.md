# Stok video kaynakları

Kullanıcının gerçekçi çekimler için seçtiği dört site. Onaylanan ek kaynaklar sayfanın altındadır. Lisans özetleri 2026-12-27'de sitelerden okundu. Hukuki metnin yerine geçmez; indirme sırasında klibin kendi sayfası tekrar kontrol edilir.

| Kaynak | Ücretsiz kullanım | Atıf | API |
| --- | --- | --- | --- |
| [Pexels](https://www.pexels.com/videos/) | Evet, düzenlenebilir | Siteden indirmede zorunlu değil | Var, ücretsiz anahtar; 200 istek/saat, 20.000/ay. API kullanımında Pexels'e görünür bağlantı ve mümkünse çeken kişinin adı isteniyor |
| [Pixabay](https://pixabay.com/videos/) | Evet, düzenlenebilir | Zorunlu değil | Var, anahtar gerekli; 100 istek/dakika, sonuçlar 24 saat önbellekte tutulmalı, toplu indirme yasak. Arama sonuçları gösterilirken kaynak belirtilmeli. Türkçe arama var (`lang=tr`) |
| [Mixkit](https://mixkit.co/free-stock-video/) | **Klibe göre değişiyor**, aşağıya bakın | Zorunlu değil | API'ye rastlanmadı; elle indirilir |
| [Coverr](https://coverr.co/) | Evet, ticari dahil | Siteden indirmede zorunlu değil | Var; ücretsiz katmanda uygulamada ve paylaşımın açıklamasında "Videos by Coverr (coverr.co)" yazılmalı. Dikey filtre: `is_vertical:true` |

[Pexels lisansı](https://www.pexels.com/license/) · [Pixabay lisans özeti](https://pixabay.com/service/license-summary/) · [Mixkit lisansları](https://mixkit.co/license/) · [Coverr lisansı](https://coverr.co/license)

## Dikkat

- **Mixkit:** Yalnız "Stock Video Free License" klipler kullanılır. "Restricted License" olanlar YouTube videolarında, ticari işlerde ve kurum hesaplarında kullanılamaz.
- **Coverr:** "Premium" klipler ücretli planda; filigranlı önizleme kullanılamaz ve filigran silinemez. "AI generated" etiketli klipler gerçek çekim değildir, gerçekçi görüntü istendiğinde elenir.
- **Ortak yasaklar:** Klibi işlemeden satmak veya başka stok sitelerine yüklemek; tanınabilir kişileri kötü veya yanıltıcı gösterecek biçimde kullanmak.
- Marka, logo, özel mülk ve tanınabilir yüzler ayrıca hak gerektirebilir.

## Otomatik kaynak: Wikimedia Commons

Kullanıcı doğa videolarının anahtarsız ve otomatik inmesini istedi (2026-12-27). Stüdyo `commons` kaynağıyla "Videos of …" kategorilerinden alır.

- Yalnız kamu malı, CC0 ve CC BY alınır. CC BY-SA alınmaz, çünkü türev videoyu aynı lisansa bağlar.
- CC BY'de çekenin adı zorunludur; akış bunu video açıklamasına kendisi yazar.
- Sık istekte 429 döner. Kategori listesi 7 gün saklanır, istekler sırayla yapılır, yoğunlukta beklenir. Metin araması (`filetype:video`) deneme sırasında yoğunluktan yanıt vermedi, bu yüzden kategoriler kullanılıyor.
- [Robot kuralı](https://wikitech.wikimedia.org/wiki/Robot_policy): istemci adında çalıştırana ulaşılacak e-posta veya web adresi olmalı; en çok 2 eşzamanlı indirme, 25 Mbit. Adres olmadan dosyalar 429 ile geri çevriliyor. Kullanıcı adresi Ayarlar'a kendisi yazar (`.env` içinde `WIKIMEDIA_CONTACT`), yazmadıkça istek gitmez. Tarayıcı gibi görünmek kurala aykırıdır.

## Çalışma kuralı

1. Sahne için arama terimi çıkar. İngilizce terimler genellikle daha çok sonuç verir.
2. Önce dikey (9:16) klip ara; yoksa konu ortada kalacak biçimde kırpılabilen yatay klip seç.
3. İndirmeden önce kullanıcı onayı al. İndirilen klipler git dışındaki `work/` klasöründe tutulur.
4. Her klip için kaydet: kaynak, klip kimliği, sayfa adresi, üretici, lisans adı, kontrol tarihi, kullanılan aralık.
5. API anahtarları yalnız `.env` içinde tutulur; depoya veya memory bank'e yazılmaz.

Ders içeriğine uygunluk için insan yüzü yerine doğa, ışık, su, gökyüzü, el işi, kitap ve mimari ayrıntılar tercih edilebilir (öneri).

## Ek kaynaklar (kullanıcı onayladı, 2026-12-27)

Koşullar 2026-12-27'de kaynak sitelerden okundu. Bunların çoğunda **atıf zorunludur**; video açıklamasına eklenir.

| Kaynak | Ne için | Koşul |
| --- | --- | --- |
| [ESA/Hubble](https://esahubble.org/videos/) | Galaksi, yıldız, uzay videoları | CC BY 4.0; görünür atıf, örneğin "ESA/Hubble" |
| [ESO](https://www.eso.org/public/videos/) | Gece gökyüzü, teleskop, timelapse | CC BY 4.0; dosyadaki atıf metni aynen yazılır |
| [NASA](https://images.nasa.gov/) | Dünya, güneş, uzay | Genelde telifsiz; kaynak olarak NASA belirtilir, destek veriyormuş izlenimi ve logo kullanılmaz, üçüncü taraf içerik ayrıca kontrol edilir |
| [Dareful](https://dareful.com/) | 4K doğa ve manzara | CC BY 4.0; atıf gerekli |
| [The Met, İslam sanatı](https://www.metmuseum.org/art/collection) | Hat, tezhip, çini, el yazması görselleri (durağan) | Yalnız "Public Domain / Open Access" işaretli eserler; anahtarsız API var, `isPublicDomain` alanı kontrol edilir |
| [Library of Congress](https://www.loc.gov/free-to-use/) | Tarihî fotoğraf, harita, film | "Free to Use" setleri; ögenin hak notu okunur |
| [Wikimedia Commons](https://commons.wikimedia.org/) | Mekân, cami, şehir, tarihî görsel | Her dosyanın lisansı farklı; atıf ve aynı lisansla paylaşma şartı olabilir |

### Ses ve müzik

| Kaynak | Koşul |
| --- | --- |
| [YouTube Ses Kitaplığı](https://support.google.com/youtube/answer/3376882) | YouTube Studio içinden; CC lisanslı parçalarda atıf zorunlu, diğerlerinde değil. YouTube dışında kullanım ayrıca kontrol edilir |
| [Freesound](https://freesound.org/) | Ortam ve efekt sesi. CC0 tercih edilir; BY atıf ister, BY-NC para kazanılan videoda kullanılmaz |

### Listeye alınmayanlar

- **Vecteezy ücretsiz lisansı:** Atıf zorunlu ve ticari kullanım sınırlı; "Editorial Use Only" içerikler tanıtımda kullanılamaz.
- **Videvo, Mazwai:** Lisans sayfaları okunamadı, doğrulanmadan kullanılmaz.

### Konuya göre ilk bakılacak yer

- Kâinat, tefekkür, gece ve yıldız: ESA/Hubble, ESO, NASA
- Tohum, yağmur, deniz, mevsim, ışık: Pexels, Pixabay, Coverr
- Hat, tezhip, eski eser: The Met; durağan görsele yavaş yakınlaşma verilir
- Tarih ve mekân: Wikimedia Commons, Library of Congress
