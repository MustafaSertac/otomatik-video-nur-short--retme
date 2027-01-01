# Konudan videoya: akışlar

**Video yap** ekranına bir konu yazıp başlatın. Stüdyo uygun bölümü arşivden bulur, altyazıyı, görüntüyü ve videoyu hazırlar. Her satıra bir konu yazarsanız sırayla hepsi üretilir (en çok 30).

## Üç hazır akış

| Akış | Ne yapar? |
| --- | --- |
| Yarı otomatik | Kesit, senaryo, görüntü ve son videoda size sorar |
| Tam otomatik | Sormadan bitirir, yalnız sorun çıkarsa veya ücretli üretimden önce durur |
| Yalnız öneri | Kesit ve senaryo önerir, video üretmez |

**Değiştir** bağlantısından bir akışı düzenleyebilir veya kopyasını oluşturabilirsiniz: hangi adımda durulacağı, ek talimat, hedef süre, kaynak ve görüntü.

## Adımlar

1. **Konu:** arama ifadeleri çıkarılır.
2. **Kesit:** 3–5 bölüm önerilir. Dinleyip seçersiniz. Daha önce kullanılan yer önerilmez.
3. **Kaynak:** kitap okumasında metin basılı sayfayla karşılaştırılır. Eşleşmeyen cümle varsa durulur. Sohbet sözü kitaba mal edilmez.
4. **Senaryo:** başlık, altyazı bölmeleri ve sahne fikirleri. Altyazı özgün sözdür, yapay zekâ onu değiştiremez.
5. **İkinci göz:** başlık ve sahneler söze uygun mu? İtiraz varsa bir kez düzeltilir, sürerse durulur.
6. **Ses:** yalnız yapay ses seçiliyse çalışır. Söz okutulur, altyazılar yeni sese göre zamanlanır.
7. **Görüntü:** animasyon, 3B sahneler, doğa videoları, yapay zekâ görselleri veya videoları, kendi görüntüleriniz ya da sade zemin.
8. **Video** ve 9. **Teslim:** süre, ses düzeyi ve altyazı denetlenir. MP4, SRT ve hazır açıklama metni indirilir.

## Doğa videoları

Görüntü olarak **Doğa videoları** seçilirse stüdyo her sahnenin sözüne uygun kelimeleri arar ve ücretsiz kullanılabilen videoları seçer. İlk kullanımdan önce **Ayarlar → Doğa videoları** bölümüne bir e-posta veya web adresi yazın; Wikimedia otomatik indirenlerden bunu ister.

- **Otomatik indirme kapalıysa** (ilk ayar) bulduklarını önce gösterir: hangi sahne, ne arandı, hangi site, hangi lisans. İstemediğinizin işaretini kaldırıp **İzin ver ve indir** düğmesine basın.
- **Açıksa** sormadan indirir. İzni **Ayarlar → Doğa videoları** bölümünden açıp kapatın.
- Pixabay, Pexels, Mixkit veya Coverr'dan kendiniz indirmek isterseniz **Görseller** sayfasındaki düğmeyle siteyi açın, inen dosyayı aynı yerden ekleyin.

## Ücretli araçlar: yapay ses, görsel ve video

İsteğe bağlıdır. **Ayarlar → Üretim araçları** bölümünde her iş için bir araç seçip kendi anahtarınızı girin:

| İş | Araçlar |
| --- | --- |
| Ses | ElevenLabs |
| Görsel | OpenAI, Google Gemini, FLUX |
| Video | Google Gemini, FLUX, Runway |

ElevenLabs için ayrıca **Sesleri getir** düğmesine basıp bir ses seçin. Sonra **Video yap** ekranında **Ses** ve **Görüntü** alanlarından yapay seçenekleri işaretleyin. Senaryoyu yazan yapay zekâ aynı sayfanın başında seçilir.

- Her ücretli üretimden önce durulur: hangi araç, kaç harf, kaç görsel veya kaç saniye video. İstemediğiniz çekimin işaretini kaldırabilir, seste **Özgün sesle sürdür** diyebilirsiniz. Tam otomatik akışta da böyledir.
- Ücret servisteki hesabınızdan alınır. Stüdyo tutarı hesaplamaz, fiyat sayfasına bağlantı verir.
- Yarıda kalan üretim **Sürdür** ile devam eder; kaydedilmiş dosya yeniden üretilmez. Bağlantı tam üretim sırasında koparsa servis o isteği yine de ücretlendirebilir.
- Altyazı metni ses servisine, sahne tarifleri görüntü servisine gönderilir.
- Yapay ses ve görüntü, videonun açıklamasında belirtilir. Bu satırı silmeyin. Görüntüleri yayından önce tek tek kontrol edin.
- Düzenleyicideki **Özgün sese dön** düğmesi kayıttaki sesi geri getirir. Yapay sesli proje depoya kaydedilemez.

## Videoyu değiştirme

Biten videonun yanında ve **Videolarım** listesinde iki düğme vardır:

- **Revize et:** neresinin değişeceğini seçip isteğinizi yazın ("3. sahnede kişi daha büyük olsun"). Stil aynı kalırsa çizimde yalnız istenen yer düzeltilir. İsterseniz aynı yerden görüntüyü veya animasyon stilini değiştirin; stil değişince not yazmak gerekmez ve bütün sahneler baştan çizilir.
- **Yeniden üret:** aynı sözü, seçtiğiniz görüntü ve stille baştan çizdirir veya aynı konuda başka bir söz bulur.

Önceki video silinmez, **Önceki sürümler** altında kalır. Üretim sürerken beklediği bir adımı da not yazıp yeniden yaptırabilir, **Görüntü** adımında stili değiştirebilirsiniz; sonraki adımlar yenilenir. Stüdyo kapanırsa **Sürdür** ile kaldığı adımdan devam eder. Video hiçbir yere yüklenmez.

## Yapay zekâya erişim

**Ayarlar** sayfasında dört yöntemden birini seçin, **Dene** ile sınayın.

| Yöntem | Gereken |
| --- | --- |
| CLI ile | Claude, ChatGPT (Codex) veya OpenCode hesabı. Kurulu programı ve aboneliğinizi kullanır |
| Tek API ile | Bir adres ve anahtar: Claude, OpenAI, Gemini, OpenRouter veya uyumlu başka bir servis |
| Çok yönlü | Birden çok bağlantı ve deneme sırası; adım başına bağlantı seçilebilir |
| Yerel | Ollama veya bu bilgisayardaki uyumlu bir sunucu |

### CLI ile: yapay zekâyı seçmek

**CLI ile** seçilince stüdyo üç programı bu bilgisayarda arar ve durumunu yazar: Kurulu değil, Oturum kapalı, Oturum açık. Birini seçin, kalan adımları sırayla gösterir:

1. **Kurulumu başlat** ayrı bir pencere açar ve resmî kurulum komutunu çalıştırır. OpenCode, Node.js ile gelen `npm` ile kurulur.
2. **Oturum aç** programın kendi giriş ekranını açar. Parolanızı stüdyo görmez.
3. **Dene** küçük bir soru sorar. "Oturum açık" aboneliğin geçerli olduğunu göstermez; bunu yalnız bu deneme gösterir.

Pencereler yalnız Windows'ta açılır. macOS ve Linux'ta ekrandaki komutu terminalde çalıştırın. Program bulunamazsa yerini `.env` dosyasında `CLAUDE_CLI`, `CODEX_CLI` veya `OPENCODE_CLI` ile yazın.

- Codex API anahtarıyla bağlıysa stüdyo kullanmaz, çünkü her çağrı ücretlidir. ChatGPT hesabıyla oturum açın.
- OpenCode'da modeli **Model ve sınırlar** bölümünden seçin. Ücretsiz modellerin sınırı çabuk dolar. Ücreti, OpenCode'a bağladığınız hesap belirler. OpenCode çağrıları sırayla yapılır, bu yüzden birden çok filmi aynı anda kodlatmak hız kazandırmaz.

### Bilinmesi gerekenler

- Seçilen metinler sağlayıcıya gider, ses dosyaları gitmez. Yerel yöntemde metin bilgisayardan çıkmaz; adında "cloud" geçen Ollama modelleri bunun dışındadır.
- Ücretli yedeğe geçiş kapalı gelir. Aylık dolar veya belirteç sınırı koyabilirsiniz.
- `claude-opus-5-6` modeli gönderilen metnin 30 gün saklanmasını gerektirir.
- Claude aboneliği kişisel kullanım içindir. Stüdyoyu kullanan herkes kendi hesabıyla veya anahtarıyla çalışmalıdır.
- Anahtarlar yalnız `.env` dosyasında durur, panelde gösterilmez.

## Animasyon

**Çöp Adam** hazır setle çizilir ve hızlıdır. [Lemo-Opuscar](https://github.com/lemomo-ai/lemo-opuscar) kütüphanesinden 99 stil daha vardır; bir stilin ilk filminde yapay zekâ bütün çizimi kodlar, süre ve kullanım belirgin biçimde artar.

- Yapay zekâ yalnız çizim kodunu yazar; dosya, komut ve internet erişimi yoktur. Kareleri stüdyo çizip denetler, en çok 4 tur düzelttirir. Çizim tarayıcısı eksikse film kodlanmadan önce kurulur; çizim aracı yine de çalışmazsa akış, tur harcamadan durur.
- Birden çok film sıradayken sahneleri aynı anda kodlanır. Sayıyı **Ayarlar → Animasyon hızı** bölümünden seçin (1–4, ilk değer 2). Çizim tek tek yapılır. Sayı arttıkça kullanım sınırınız daha çabuk dolar.
- İnsan yürüyüşünü stüdyonun hazır hesabı (`server/kits/hareket.js`) planlar: basan ayak yerde kaymaz, kişi durunca ayaklarını toplar. Yapay zekâ, hareketin yoğun olduğu 4 anın art arda karelerine de bakar. Eski videolar kendiliğinden değişmez; yeniden üretmek gerekir.
- Bir stilin ilk filmi onaylanıp üretilince zemin, ışık, figür ve eşya çizimleri `work/studio/setler/<stil>/parcalar.js` dosyasında saklanır. Sonraki filmlerde yapay zekâ yalnız sahneleri yazar; görünüm de tutarlı kalır. Bir filme istediğiniz düzeltme bu dosyayı değiştirmez. Tek dosyalı eski filmlerin çizimleri stüdyo açılınca arkada kendiliğinden ayrılır; yapay zekâ kullanılmaz. Parçaları beğenmezseniz stilin klasörünü silin, sonraki film onları yeniden yazar.
- Ekranda yalnız sözde geçen kelimeler yazılabilir. Peygamberler, sahabeler ve kutsal kişiler çizdirilmez.
- Görsel üreten servis isteyen 3 stil kilitlidir. "Henüz denenmedi" yazan stiller bu bilgisayarda film üretmemiştir.
- Altyazı koyu zeminde beyaz, açık zeminde koyu yazılır.
- Kütüphane kodu MIT, kural kitapları ticari olmayan lisanslıdır; yaptığınız filmler sizindir.

Ölçülen örnekler (GTX 1650, Claude Pro): 45 ve 49 saniyelik iki çöp adam filmi, onay beklemeleri dışında yaklaşık 8–9 dakikada hazır oldu; film başına 3–5 yapay zekâ çağrısıyla yaklaşık 80–120 bin belirteç kullanıldı. Kütüphaneden Su Mürekkebi stiliyle 61 saniyelik film, onay beklemesi dışında 14 dakika ve 168 bin belirteç tuttu.

## 3B sahneler

Görüntü olarak **3B sahneler** seçilirse yapay zekâ her söze 12 hazır sahneden uyanı seçer: dünya, gezegenler, galaksi, deniz, dağlar, filizlenen tohum, ağaç, yağmur, kemerli geçit, kandil, kitap ve kum saati. Uygun sahne yoksa orada sade zemin kullanılır. Sahnelerde insan ve yazı bulunmaz.

| Seçenek | Kurulum | Ne zaman? |
| --- | --- | --- |
| Hazır klipler | Gerekmez | Çoğu video için. Klip hemen yerleşir, rengi sabittir |
| Blender ile özel çizim | **Ayarlar → 3B sahneler ve Blender** | Sahnenin rengi ve hareketi o videoya göre olsun istenirse |

- **Bilgisayara göre öneri:** kurulumdan önce ekran kartına ve boş alana bakılır. Kurulumdan sonra gerçek çizim süresi ölçülür: 45 saniyelik video 20 dakikaya kadarsa "önerilir", bir saati geçerse "önerilmez" yazar.
- **Konuya göre öneri:** kâinat, tabiat, zaman ve ışık benzetmelerinde önerilir; insan, olay ve soyut açıklamada önerilmez. Videonun yüzde 40'ından azına uygun sahne bulunursa tam otomatik akış da durup sorar.
- Blender resmî siteden iner (406 MB), özeti doğrulanır ve yalnız stüdyonun klasörüne açılır (yaklaşık 1 GB). Aynı yerden kaldırılır; videolar ve klipler kalır.
- Yapay zekâ Blender kodu yazmaz, yalnız hazır listeden sahne ve renk seçer.
- Yarıda kalan çizim **Sürdür** ile kaldığı kareden devam eder.

## Projeyi depoya kaydetme

Video düzenleyicisinin altındaki **Projeyi depoya kaydet** bölümü önce neyin herkese açık olacağını gösterir, sonra `seed/projeler/` klasörüne yazar. Git işlemi yapmaz. Diğer bilgisayarda **Videolarım** sayfasından alınır.
