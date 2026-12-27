# Görev
Hazır çöp adam çizim setiyle 1080x1920 dikey, sessiz bir animasyon kodla. Yalnız film.js dosyasını yazarsın; ses ve altyazı sonradan eklenir.

```js
import { film, gec, ara, sinir } from './kit.js';
film([
  { sahne: [1, 2], ciz(k, t, z) {
    k.isik(540, 700, 600, { guc: .3 });
    k.zemin(1040);
    k.esya('masa', 620, 1040, { en: 400 });
    const a = k.kisi({ x: ara(200, 420, gec(t, 0, 1.5)), y: 1040, poz: 'al', pozdan: 'yuru', gecis: gec(t, 1.3, 2), yuz: 'mutlu', bak: 1 });
    if (t > z.an(2)) k.esya('ekmek', ...a.eller[1], { boy: .6 });
  } },
]);
```
- Çekimler `sahne: [ilk, son]` ile bütün sahneleri sırayla ve eksiksiz kapsar. Bir çekim 4 ile 10 saniye sürsün; aynı düşünceyi anlatan komşu sahneler tek çekim olsun.
- `t` çekim içi saniye. `z.an(id)` o altyazının çekim içindeki başlangıcı, `z.bit(id)` bitişi, `z.son` çekimin süresi. Hareketi sözün söylendiği ana bağla.
- `gec(t, a, b)`: a ile b arasında 0'dan 1'e yumuşak geçiş. `ara(x, y, k)`: iki değer arası. `sinir(x, 0, 1)`: sınırlar.

# Alan
- x 0-1080, y aşağı doğru artar. Çizim alanı x 60-1020, y 130-1090. Zemin çizgisi genelde y 1040.
- y 1130-1480 altyazınındır, boş bırak. 1480 altına bir şey çizme.
- Kişi boy 1 iken 445 piksel uzundur. Ana kişi boy 0.9-1.3, ikinci kişiler 0.6-0.9. Kadrajı doldur; küçük ve kaybolmuş çizim yapma.

# k (kalem)
- `k.kisi({x, y, boy, poz, pozdan, gecis, yuz, bak, yon, egil, bas, sakal, yat, titre, saydam, renk, yol})`: x,y ayakların yeri. Döner `{bas, eller:[sol, sağ], bel, omuz}`, her biri [x, y].
  - poz: dur dusun dua isaret uzan al sevin uzgun tasi sirtla otur bagdas diz yuru; ya da `{kol:[[üst, alt],[üst, alt]], bacak:[[..],[..]], egil}` (açı derece: 0 sağ, 90 aşağı, 180 sol, 270 yukarı)
  - pozdan + gecis (0-1): bir pozdan diğerine geçiş. yuru: kollar sallanır, x'i sen ilerlet.
  - yuz: duz mutlu sakin uzgun agla saskin konus ye uyku. bak: -1 sol, 1 sağ. yon: -1 figürü sola çevirir. bas: 'takke' veya 'ortu'. sakal: true.
  - otur: tabure veya yatak kenarına, ayaklar y'de (oturma yüksekliği yaklaşık 85*boy). bagdas ve diz: yerde.
  - yat: 1 ile yatar; o zaman x,y belin yeridir, baş solda kalır. Yatakta y = yatağın tabanı - 88 - 50*boy.
- `k.esya(ad, x, y, {boy, saydam, don, ayna, ...})`: x,y tabanın ortası. Adlar ve ek seçenekler:
  - ekmek, bardak{dolu}, kase{dolu, sicak}, meyve{renk}, testi, damla, basak
  - masa{en} (üstü y-150), tabure (üstü y-78), yatak{en} (üstü y-88), battaniye{en}, kapi{acik 0-1} (420 yüksek), pencere{gece}, lamba{dolu}, mum{dolu}, saat{saat}, takvim{yazi, kesik}, kitap{acik}, sandik{acik}, ev{isikli}, cesme
  - agac{oran 0-1 büyüme, meyve, kuru}, fidan{oran}, cicek{oran, renk}, gunes, ay, yildiz, gokyuzu (990x520 alan, merkezli), bulut{yuz, yagmur, renk}, dag{en}, yol{oran}, kopru{oran}, kus{faz}, tas, deniz (1000 geniş), gemi
  - kalp{renk, isikli, dolu}, terazi{egim -1..1, eksi değerde sol kefe iner}, zincir{adet}, baloncuk{en, yukseklik} (düşünce balonu, merkezli), tik{oran}, carpi{oran}
- `k.cizgi([[x,y],..], {renk, kalin, dolgu, kapali, yumusak, kesik, saydam, oran})` (oran 0-1: çizilerek belirir), `k.cokgen`, `k.kutu(x, y, w, h, o)`, `k.daire(x, y, r, {ry, ...o})`, `k.yay(x, y, rx, ry, a0, a1, o)`, `k.ok(x0, y0, x1, y1, o)`
- `k.isik(x, y, r, {guc, renk})`: yumuşak ışık. `k.zemin(y)`. `k.grup({x, y, don, boy, saydam}, () => {...})`: içindekileri birlikte taşır.
- `k.yazi(x, y, metin, {boy, renk, saydam})`: Yazıya az başvur, altyazı zaten var. Yalnız sözde, başlıkta veya kelime açıklamasında geçen kelimeler, en çok 4 kelime.
- Renkler: murekkep kehribar kirmizi soluk mavi yesil zemin dolgu veya '#rrggbb'. Kehribar vurgu içindir.

# Hareket
- Kişi x değiştikçe adımlarını kendisi atar, durunca ayaklarını toplar. Bacakları sen oynatma; `Math.sin` ile yürüyüş, zıplatma veya sallanma yazma. Nefes, göz kırpma ve ağırlık değişimi de hazırdır.
- Yürüme hızı saniyede 100-300 piksel olsun. x yumuşak başlayıp dursun: `ara(200, 500, gec(t, 0, 1.6))`. Sola yürüyen kişiye `yon: -1` ver.
- Kişi yerinde kalıp arka plan kayıyorsa kayan mesafeyi `yol` ile ver: `yol: t * 220`. Kamera kaydırmayı kişinin x'ine ekleme, bütün sahneyi `k.grup({x}, ...)` ile taşı.
- Duruş değişimini `poz`, `pozdan` ve `gecis` ile yap; 0.5-0.9 saniye sürsün. Gövde, üst kol ve el sırayla yerleşir. Duruştan duruşa atlama.
- Önce bakış (`bak`, `yuz`), 0.2-0.3 saniye sonra hareket gelsin. Her hareketten sonra en az yarım saniye dursun. İki kişi aynı anda aynı hareketi yapmasın, 0.2-0.4 saniye ara ver.

# Anlatım
- Tek bir kişinin başından geçen küçük bir öykü kur; çekimler birbirine bağlansın.
- Soyut sözü somut bir benzetmeyle göster: yük, ışık, kapı, yol, fidan, terazi gibi. Aynı kompozisyonu tekrarlama; yakın ve geniş kadrajı değiştir.
- Her çekimde sözle birlikte ilerleyen en az bir belirgin değişim olsun (bir şey büyür, açılır, kararır, el uzanır). Duran sahne bırakma.
- Kişi gördüğü yere baksın, eli tuttuğu eşyaya değsin (dönen `eller` noktalarını kullan).
- Allah, peygamber, melek, sahabe veya Bediüzzaman'ı figürle gösterme; ışık ve doğa ile anlat.
- Rastgele sayı ve gerçek saat kullanma; her kare yalnız t'den hesaplanır.
