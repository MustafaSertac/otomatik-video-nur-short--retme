# Görsel stil incelemeleri

İncelenen stillerin kendi cümlelerimizle özeti. Henüz hiçbir stil seçilmedi veya projeye eklenmedi.

## Kaynak: Lemo-Opuscar

[Galeri](https://lemomo-ai.github.io/lemo-opuscar/) · [Depo](https://github.com/lemomo-ai/lemo-opuscar) · İnceleme: 2026-12-27

Kodlama ajanına filmi tamamen kodla yaptıran 99 stillik bir kütüphane. Hazır görüntü veya video üreten model kullanmıyor; sahneler tarayıcıda (canvas/WebGL) kare kare çizilip FFmpeg ile birleştiriliyor. Birkaç stil ayrıca görsel üretici istiyor, aşağıdaki 01 istemiyor.

| Konu | Bulgu |
| --- | --- |
| Gereksinim | Node 20+, FFmpeg 7+, Python 3.11+; 3B stiller için ekran kartı önerilir |
| Windows | Git Bash veya WSL ile çalıştığı belirtiliyor; geliştirme macOS'ta yapılmış |
| Boyut | Varsayılan 1920×1080; dikey için `--size 1080x1920`, sayfa düzeni de buna göre kurulmalı |
| Kendi sesimiz | Destekleniyor; ses olduğu gibi kullanılıyor. Kelime zamanlarını faster-whisper ile çıkarmayı öneriyor, bizim indeksimizde zamanlar varsa bu adım gerekmeyebilir |
| Süre | Film başına yaklaşık 30–60 dakika ajan çalışması ve yüksek token kullanımı (kendi beyanları) |

**Lisans:** Kod MIT. `STYLE.md`, `DEMO.md` ve rehberler CC BY-NC 4.0; kendi filmimizi yaparken (ticari olsa da) kullanmaya ek izin var, ama metinleri dağıtmak veya ticari bir ürüne koymak bu iznin dışında. Yapılan filmler yapana ait ve kaynak gösterme zorunluluğu yok; içindeki müzik, font gibi üçüncü taraf malzeme kendi lisansına tabi. Bu depo herkese açık olduğundan stil metinleri buraya kopyalanmaz, yalnız özet ve bağlantı tutulur.

---

## 01 · 2.5D Pixel Art (No.59, `hd-2d`)

[Sayfa](https://lemomo-ai.github.io/lemo-opuscar/styles/hd-2d/) · [STYLE.md](https://github.com/lemomo-ai/lemo-opuscar/blob/main/styles/hd-2d/STYLE.md) · [DEMO.md](https://github.com/lemomo-ai/lemo-opuscar/blob/main/styles/hd-2d/DEMO.md)

**Öz:** Düz piksel karakterler, ışıklı ve sisli 3B bir maket dünyasının içinde duruyor. Kamera yüksekten bakıyor, tilt-shift bulanıklığı sahneyi oyuncak gibi gösteriyor. Anlatının asıl taşıyıcısı ışık.

**Demo:** *The Lampbearer*, 76,5 sn, 60 fps, 6 plan. Sönen deniz feneri için bir kız son ateşi ormandan ve fırtınalı kayalıktan taşıyor.

### Ayırt edici kurallar

- **Hareket:** Karakterler kademeli (6–10 fps yürüyüş), kamera, ışık ve parçacıklar akıcı.
- **Renk:** Geniş soğuk ortam ışığına karşı küçük sıcak ışıklar. Saf siyah yok. Ana karakterin kostüm rengi başka yerde kullanılmıyor.
- **Kamera:** Hep yukarıdan; göz hizası yok. Kesme veya kısa karartma ile geçiş.
- **Yazı:** Başlıkta Cinzel, altyazıda Cormorant Garamond italik. Anlatıcıya altyazı, ekranda konuşana çerçeveli diyalog kutusu.
- **Ses:** Yavaş anlatım, yüzeye göre ayak sesi, duygusal kırılmada sessizlik; konuşmada müzik ve ortam yaklaşık 10 dB geride, çıkış −14 LUFS.
- **İmza hareketler:** Işık yanınca gölgelerin sıçraması, taşınan ışığın hikâyenin göstergesi olması, ışıkların sırayla yanması, havanın sahneden geçmesi.

### Teknik

three.js r170; dokular ve karakterler kodla çiziliyor, hazır 3B model yok. Alan derinliği ve tilt-shift render sırasında tek işlemde hesaplanıyor. İki kat çözünürlükte render edilip küçültülüyor. Demo için bildirilen hız 2 işçiyle 26–37 fps; bizim bilgisayarda ölçülmedi.

Kaynakta belirtilen başlıca tuzaklar: karakterin önüne dolgu ışığı koymak şart, ışık kaynağı karakterin düzleminde olursa rengi patlatıyor, karanlık sahneler okunmaz hale gelebiliyor.

### Bizim projeye uygunluğu (kendi değerlendirmemiz)

- **Güçlü yanı:** Işık, yolculuk, emanet, sabır ve umut gibi temsili hikâyelere çok uygun. `examples/` içindeki tohum hikâyesi de iyi bir deneme konusu olur.
- **Zayıf yanı:** Soyut veya yoğun açıklamalı derslerde görüntü sözün önüne geçebilir.
- **Dikey uyarlama:** Demo 16:9. 9:16 için kamera, tilt-shift bandı, kutu ve altyazı konumları yeniden ayarlanmalı; karakterler telefonda küçük kalabilir.
- **Türkçe font:** Demo fontları yalnız "latin" alt kümesi. ğ, ş, İ, ı için "latin-ext" dosyaları eklenip denenmeli.
- **Alıntılar:** Ayet, hadis ve Risale metni oyun tarzı diyalog kutusuna konmamalı; sade altyazı daha uygun.
- **Ad:** "HD-2D" Square Enix'in markası; film adında veya tanıtımda kullanılmamalı.
- **Maliyet:** Her mekân ayrıca kodlanıyor. 30–40 sn'lik kesit için 1–2 mekânla başlamak makul.

---

## 02 · Stickman Video Director (çöp adam videoları)

[Depo](https://github.com/doorlessai/stickman-video-director) · [Türkçe README](https://github.com/doorlessai/stickman-video-director/blob/main/docs/i18n/README.tr.md) · İnceleme: 2026-12-27

**Öz:** Konu, metin veya senaryodan çöp adam videosu yaptıran bir ajan becerisi (Claude Code, Codex ve diğerleri). 20 stil var; 16:9 ve 9:16 ayrı ayrı destekleniyor. Tek bir stil değil, bir üretim hattı.

### İki üretim yolu

| | A · Model Engine | B · Code Engine |
| --- | --- | --- |
| Yöntem | Video üreten modele (örneğin Google Flow) prompt verilir | Katmanlı görseller kodla canlandırılır, bilgisayarda render edilir |
| Maliyet | Video başına kredi | Video kredisi yok; çoğu stil görsel üretici ister |
| Tutarlılık | Karakter klipler arasında değişebilir | Aynı görseller tekrar kullanıldığı için daha tutarlı |

Beceri tanımına göre **B3, B7 ve B9 görsel API'si olmadan** tamamen kodla çiziliyor.

### Bize yakın stiller (kendi değerlendirmemiz)

| Stil | Neden | Dikkat |
| --- | --- | --- |
| **B9 · Whiteboard** | Ders anlatımına en yakın; fikir konuşmayla birlikte çizgi çizgi kuruluyor, görsel üretici istemiyor | Ortak B1–B4 komutu bu stili üretmiyor; her film için ayrıca çizim kodu yazılıyor |
| **B1 · Minimal Çizgi** | Sade, soyut fikri anlatmaya uygun | Karakter görselleri için görsel üretici gerekiyor |
| **B10 · Gündelik Yaşam** | Yüzsüz karakterler, sakin hava, dikeyde iyi | Varsayılanı anlatıcısız; bizim ses öncelikli işimize uyarlanmalı |

Uygun görülmeyenler: B4 (korku), B6 (meme), B8 (Yunan mitolojisi). Bazı stiller belirli YouTube kanallarından esinleniyor; A8 "Studio Ghibli" adını taşıyor. Kanal, stüdyo veya karakter kimliği taklit edilmemeli.

### Teknik

- Node 20+, FFmpeg ve FFprobe gerekiyor; B9'un çizim yardımcıları Python.
- **Kendi sesimiz:** Mevcut kayıt kullanılabiliyor. Altyazı ve hareketler `words.json` ile gerçek kayda hizalanıyor; hazır kelime zamanları kabul ediliyor, Whisper isteğe bağlı. Ses indeksimizde kelime zamanı varsa `words.json` biçimine çevirmek yeterli olabilir (denenmedi).
- **Türkçe harfler:** B9'un el yazısı alfabesinde (`b9_sketch_kit.py`) ç, ğ, ı, İ, ö, ş, ü tanımı bulunamadı; eksik harfte hata veriyor. Bu harflerin çizimleri eklenmeli.
- Üretimden önce senaryo ve ilk 20 saniyenin sesli önizlemesi onaya sunuluyor. Küçük resim, başlık ve açıklama için ayrı yayın kiti var.
- Depo yaklaşık 1 GB; tam klonlama uzun sürebilir.

### Lisans ve güven

- Kod MIT. Müzik ve ses efektleri kendi lisanslarına tabi, atıf isteyenler var. B9 örneğindeki "Tiptoes" müziği ticari kullanım için ayrıca izin gerektirebilir.
- Beceri talimatları ücretli sponsor hizmetleri (ses ve görsel API'leri) önermeye yönlendiriyor. Kendi sesimiz olduğu için ses hizmeti gerekmiyor; kurulursa ücretli hizmetler kullanıcı onayı olmadan bağlanmamalı.

### 01 ile karşılaştırma

- **Bilgi, kavram ve ders anlatımı:** 02, özellikle B9.
- **Duygusal, temsili hikâye:** 01.
- Önerilen ilk deneme: indeksli bir ders kesitinin 20 saniyesi, B9, 9:16. Alıntılar canlandırılmadan sade altyazıyla verilir; dini şahsiyetler çöp adam olarak çizilmez.
