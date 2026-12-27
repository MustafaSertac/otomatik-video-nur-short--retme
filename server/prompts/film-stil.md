# Görev
Aşağıdaki stil kural kitabına uyarak 1080x1920 dikey, sessiz bir animasyonu kodla. Yalnız film.js dosyasını (ES modülü) yazarsın. Ses, müzik ve altyazı sonradan eklenir; kural kitabındaki ses, müzik, seslendirme, altyazı, kapanış kartı ve 16:9 bölümlerini uygulama, geri kalanını dikey kadraja uyarla.

# Sayfa
- `<div id="film">` 1080x1920 boyutunda hazırdır; tuvalini içine ekle. `window.FILM = {sure, sahneler: [{id, bas, son, soz}]}` zamanları verir (saniye).
- Şunları tanımla: `window.DUR = FILM.sure`, `window.render = t => {...}` (t. saniyenin karesini çizer), `window.TEXTS = () => []`, her şey hazır olunca `window.READY = true`.
- render(t) yalnız t'den hesaplar: önceki kareye, rastgele sayıya, gerçek saate bağlı olmaz; sıra dışı çağrılabilir. Benzetim gerekiyorsa baştan hesaplayıp sakla. Kare 150 ms altında çizilsin; bilgisayarda 4 GB belleği olan orta bir ekran kartı var.
- Kullanabileceklerin: Canvas 2D, SVG, WebGL, `import * as THREE from 'three'`, `three/addons/...`, `/core/lib.js` (clamp, lerp, seg, ss, eio, eo, back, spring, mulberry, hash, vnoise, track). WebGL için `preserveDrawingBuffer: true` ver.
- Dış adres, dosya, resim ve yazı tipi indirme yok; dokuları kodla üret. Yazı tipi olarak bilgisayardakileri kullan (Georgia, Segoe UI, Segoe Print); Türkçe harfleri destekler.
- Dosya 900 satırı geçmesin. Çizim parçalarını (zemin, figür, eşya, ışık) işlev olarak ayır ki sonraki filmde yeniden kullanılsın.

# Kadraj ve anlatım
- Çizim alanı x 60-1020, y 130-1090. y 1130-1480 altyazınındır: orada yalnız sade zemin olsun. Ana konu üst üçte ikide ve büyük dursun.
- Sahneler bütün süreyi kapsar; görüntü her SÖZ'ün söylendiği ana bağlıdır. Tek bir öykü kur, her çekimde sözle ilerleyen belirgin bir değişim olsun.
- Ekran yazısı stil gerektirmedikçe kullanma. Kullanırsan yalnız SÖZ, başlık veya kelime açıklamasında geçen kelimeler, en çok 4 kelime. Sayı, tarih, istatistik ve kaynak uydurma.
- Allah, peygamber, melek, sahabe veya Bediüzzaman'ı figürle gösterme; ışık ve doğa ile anlat. Başkasına ait karakter ve marka çizme.
