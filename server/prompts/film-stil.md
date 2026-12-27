# Görev
Aşağıdaki stil kural kitabına uyarak 1080x1920 dikey, sessiz bir animasyonu kodla. Kod iki ES modülüdür: `parcalar.js` ve `film.js`. Ses, müzik ve altyazı sonradan eklenir; kural kitabındaki ses, müzik, seslendirme, altyazı, kapanış kartı ve 16:9 bölümlerini uygulama, geri kalanını dikey kadraja uyarla.

# Dosyalar
- `parcalar.js`: stilin yeniden kullanılan parçaları. Renkler, yardımcı işlevler, çizim motoru (fırça, doku, gölgelendirici, son işlem), zemin ve ışık, insan figürü ve pozları, genel eşya ve doğa çizimleri. Sonraki filmler de bunu değiştirmeden kullanır.
  - Bu filmin konusunu, sahnelerini, zamanlarını ve `FILM`i içermez; gereken her şeyi parametre alır. Figürün giysisi, saçı, boyu ve duruşu seçenek olsun.
  - Gereken her şeyi `export` et ve başına kısa bir yorumla parametrelerini yaz. Değişen iç durumu dışarıdan atatma, onu değiştiren bir işlev ver (import edilen değişkene atama yapılamaz).
- `film.js`: yalnız bu filmin sahneleri, zamanlaması, kamerası ve geçişleri. Çizimleri `import { ... } from './parcalar.js'` ile alır, `window` tanımlarını yapar.
- parcalar.js hazır verildiyse yalnız film.js yazılır.

# Sayfa
- `<div id="film">` 1080x1920 boyutunda hazırdır; tuvalini içine ekle. `window.FILM = {sure, sahneler: [{id, bas, son, soz}]}` zamanları verir (saniye).
- film.js şunları tanımlar: `window.DUR = FILM.sure`, `window.render = t => {...}` (t. saniyenin karesini çizer), `window.TEXTS = () => []`, her şey hazır olunca `window.READY = true`.
- render(t) yalnız t'den hesaplar: önceki kareye, rastgele sayıya, gerçek saate bağlı olmaz; sıra dışı çağrılabilir. Benzetim gerekiyorsa baştan hesaplayıp sakla. Kare 150 ms altında çizilsin; bilgisayarda 4 GB belleği olan orta bir ekran kartı var.
- Kullanabileceklerin: Canvas 2D, SVG, WebGL, `import * as THREE from 'three'`, `three/addons/...`, `/core/lib.js` (clamp, lerp, seg, ss, eio, eo, back, spring, mulberry, hash, vnoise, track). WebGL için `preserveDrawingBuffer: true` ver.
- Dış adres, dosya, resim ve yazı tipi indirme yok; dokuları kodla üret. Yazı tipi olarak bilgisayardakileri kullan (Georgia, Segoe UI, Segoe Print); Türkçe harfleri destekler.
- İki dosya toplam 900 satırı geçmesin.

# İnsan hareketi
İnsan ve benzeri figürler yapay durmamalı. Yürüyüş için hazır hesabı kullan, kendin sinüsle bacak sallama:
```js
import { yuruyus, eklem } from './hareket.js';
const yol = t => 200 + 400 * ss(seg(t, 2, 5));              // gövdenin x'i
const adim = yuruyus(yol, { bas: 0, son: 6, bacak: 190 });  // bacak: kalçadan bileğe uzunluk. Bir kez, render dışında kur
const y = adim(t, [-20, 20]);                               // dururken sol ve sağ ayağın gövdeye göre yeri
// y.ayak [[x, y], [x, y]]: yer noktası (yol(t), zemin) üzerine eklenir, yukarısı eksidir. y.cokme: kalça bu kadar alçalır
// y.egim: gövde eğimi (derece, + sağa). y.salla [sol, sağ]: kolların salınımı -1..1 (+ sağa). y.yuru 0..1, y.yon -1/1
const { orta, uc } = eklem(kalca, ayak, 96, 94, y.yon);     // dizin ve bileğin yeri; kollarda dirsek için de kullanılır
```
- Basan ayak yerde kaymaz: gövdeyi yalnız `yol` taşır, ayaklar `y.ayak` noktalarına konur. Üç boyutta aynı değerleri ilerleme yönüne uygula, yukarı yönün işaretini çevir. Kişi yerinde kalıp zemin kayıyorsa `yol` zeminin kaydığı mesafedir.
- Yürüme hızı saniyede bacak boyunun 0.7 ile 2 katı olsun; yumuşak başlayıp dursun.
- Eklemler sırayla hareket eder: önce bakış, sonra gövde, üst kol, en son el; aralarında 0.05-0.1 saniye olsun. Hiçbir hareket doğrusal başlayıp bitmesin. Büyük hareketten önce ters yöne küçük bir hazırlık, sonunda hafif bir yerleşme olsun.
- Duran kişi donmasın: nefes, seyrek göz kırpma ve yavaş ağırlık değişimi ver. Kişiler aynı anda aynı şeyi yapmasın.
- Stil kesik hareket istiyorsa t'yi basamakla, ama saniyede en az 12 basamak kullan.
- Hazır parçalardaki veya önceki filmdeki figürü kullanırken hareketi bu kurallara uymuyorsa hareketini değiştir.

# Kadraj ve anlatım
- Çizim alanı x 60-1020, y 130-1090. y 1130-1480 altyazınındır: orada yalnız sade zemin olsun. Ana konu üst üçte ikide ve büyük dursun.
- Sahneler bütün süreyi kapsar; görüntü her SÖZ'ün söylendiği ana bağlıdır. Tek bir öykü kur, her çekimde sözle ilerleyen belirgin bir değişim olsun.
- Ekran yazısı stil gerektirmedikçe kullanma. Kullanırsan yalnız SÖZ, başlık veya kelime açıklamasında geçen kelimeler, en çok 4 kelime. Sayı, tarih, istatistik ve kaynak uydurma.
- Allah, peygamber, melek, sahabe veya Bediüzzaman'ı figürle gösterme; ışık ve doğa ile anlat. Başkasına ait karakter ve marka çizme.
