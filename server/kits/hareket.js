// Yürüyüş hesabı. Gövdenin yolundan adımları önceden planlar: basan ayak yerde sabit kalır, kişi dururken ayaklarını toplar.
// Çizim yapmaz; her stil kendi figürünü bu değerlerle çizer. Sonuç yalnız t'ye bağlıdır.
const sinir = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const yum = x => { x = sinir(x); return x * x * (3 - 2 * x); };
const ara = (a, b, k) => a + (b - a) * k;
const H = .05; // yolun örnekleme aralığı (saniye)

/** Kalça ve ayak arasındaki diz (veya omuz ve el arasındaki dirsek). ust, alt: kemik boyları; yon: 1 sağa, -1 sola bükülür. Döner: {orta, uc} */
export function eklem([x0, y0], [x1, y1], ust, alt, yon = 1) {
  const dx = x1 - x0, dy = y1 - y0, ham = Math.hypot(dx, dy) || 1e-6, u = sinir(ham, Math.abs(ust - alt) + 1e-3, (ust + alt) * .9995);
  const ex = dx / ham, ey = dy / ham, a = (ust * ust - alt * alt + u * u) / (2 * u), h = Math.sqrt(Math.max(0, ust * ust - a * a)) * yon;
  return { orta: [x0 + ex * a + ey * h, y0 + ey * a - ex * h], uc: [x0 + ex * u, y0 + ey * u] };
}

/**
 * yuruyus(t => x, {bas, son, bacak}): bas ile son saniyeleri arasında x yolunu izleyen kişinin adımları.
 * bacak: kalçadan bileğe uzunluk (piksel veya sahne birimi). uygun(t): false iken adım atılmaz (oturma gibi).
 * Dönen işlev: y(t, [solAyak, sagAyak]) -> {
 *   ayak: [[x, y], [x, y]]  gövdenin altındaki yer noktasına göre; y yukarı doğru eksidir
 *   cokme                   kalçanın adımda alçalması (0 ve üstü)
 *   egim                    gövdenin eğimi, derece; artı değer +x yönüne
 *   salla: [sol, sag]       kolların salınımı, -1..1; artı değer +x yönüne
 *   yuru, yon }             yürüme miktarı 0..1 ve yönü -1 / 1
 */
export function yuruyus(yol, { bas = 0, son, bacak = 150, uygun = () => true }) {
  const n = Math.max(1, Math.ceil((son - bas) / H - 1e-6)), h = (son - bas) / n || H;
  const d = Array.from({ length: n + 1 }, (_, i) => yol(bas + i * h)), izin = d.map((_, i) => uygun(bas + i * h));
  return planla(d, izin, bas, h, bacak);
}

/** Eşit aralıklı yol örneklerinden plan kurar */
export function planla(d, izin, bas, h, L) {
  const n = d.length - 1, hiz = i => (d[i + 1] - d[i]) / h, parca = [];
  for (let i = 0; i < n; i++) {
    const v = hiz(i); if (Math.abs(v) < .06 * L || !izin[i] || !izin[i + 1]) continue;
    const yon = Math.sign(v), p = parca.at(-1);
    if (p && p.yon === yon && i - p.b <= 3) p.b = i + 1; else parca.push({ a: i, b: i + 1, yon });
  }
  const plan = [];
  for (const { a, b, yon } of parca) {
    const yolu = Math.abs(d[b] - d[a]), v = yolu / ((b - a) * h);
    if (yolu < .1 * L || v > 6 * L) continue; // küçük kıpırtı veya kamera kayması
    const T = [], S = [], ta = bas + a * h, tb = bas + b * h; let adim = sinir(.51 * Math.sqrt(v * L), .3 * L, .72 * L); // yavaş yürüyen daha kısa ve seyrek adım atar
    // Yürürken başlayan veya biten çekimde yolun önü ve arkası varmış gibi sürdürülür
    const v0 = Math.abs(hiz(a)), v1 = Math.abs(hiz(b - 1)), on = a === 0 && v0 > .3 * L ? 1.5 * adim : 0, arka = b === n && v1 > .3 * L ? 1.5 * adim : 0;
    if (on) { T.push(ta - on / v0); S.push(0); }
    for (let i = a; i <= b; i++) { T.push(bas + i * h); S.push(Math.max(S.at(-1) ?? 0, on + Math.abs(d[i] - d[a]))); }
    if (arka) { T.push(tb + arka / v1); S.push(S.at(-1) + arka); }
    const top = S.at(-1), say = Math.max(1, Math.round(top / adim)); adim = top / say;
    const an = s => { s = sinir(s * adim, 0, top); let i = 1; while (i < S.length - 1 && S[i] < s) i++; const f = (s - S[i - 1]) / (S[i] - S[i - 1] || 1); return ara(T[i - 1], T[i], sinir(f)); };
    // Hemen ardından dönüyorsa toplanma adımı dönüşten önce biter
    const p = plan.at(-1); if (p && p.t1 > ta) { p.t1 = ta; for (const l of p.ayak) for (const e of l) { e.t1 = Math.min(e.t1, ta); e.t0 = Math.min(e.t0, ta - .02); } }
    const d0 = d[a] - yon * on, yer = k => d0 + yon * adim * k, ilk = yon > 0 ? 1 : 0, ayak = [[], []], once = plan.at(-1)?.t1 ?? -1e9;
    // o: ayakların durma açıklığı; yürürken iki ayak aynı çizgiye yaklaşır
    const son = [{ d: d0, o: 1 }, { d: d0, o: 1 }];
    for (let k = 0; k <= say; k++) {
      const f = (ilk + k) % 2, kapan = k === say, hedef = { d: yer(Math.min(k + 1, say)), o: k >= say - 1 ? 1 : .25 };
      const t0 = k ? an(k - (kapan ? .42 : .38)) : Math.max(T[0] - .08, once), t1 = kapan ? Math.max(T.at(-1) + .16, t0 + .26) : an(k + .38);
      ayak[f].push({ t0, t1: Math.max(t1, t0 + .02), a: son[f], b: hedef }); son[f] = hedef;
    }
    plan.push({ t0: Math.min(ayak[0][0].t0, ayak[1][0]?.t0 ?? 1e9), t1: Math.max(...ayak.flat().map(e => e.t1)), ayak, yon });
  }
  const D = t => { const u = (t - bas) / h; if (u <= 0) return d[0] + (parca[0]?.a === 0 ? u * (d[1] - d[0]) : 0); if (u >= n) return d[n] + (parca.at(-1)?.b === n ? (u - n) * (d[n] - d[n - 1]) : 0); const i = Math.floor(u); return ara(d[i], d[i + 1], u - i); };
  const V = t => (D(t + .1) - D(t - .1)) / .2;
  const bul = t => plan.find(p => t >= p.t0 && t < p.t1);
  const yeri = (p, f, t, o, x) => {
    let yer = p.ayak[f][0]?.a ?? { d: x, o: 1 };
    for (const e of p.ayak[f]) {
      if (t < e.t0) break;
      if (t < e.t1) { const q = (t - e.t0) / (e.t1 - e.t0), k = yum(q), a = e.a.d + e.a.o * o, b = e.b.d + e.b.o * o; return [ara(a, b, k) - x, -.17 * L * sinir(Math.abs(b - a) / (.9 * L), .25, 1) * Math.sin(Math.PI * q ** .85)]; }
      yer = e.b;
    }
    return [yer.d + yer.o * o - x, 0];
  };
  const duz = .985 * L, cok = s => duz - Math.sqrt(Math.max(0, duz * duz - Math.min(s, 1.4 * L) ** 2 / 4));
  return (t, durus = [-.12 * L, .12 * L], x = D(t)) => {
    const p = bul(t); if (!p) return { ayak: [[durus[0], 0], [durus[1], 0]], cokme: 0, egim: 0, salla: [0, 0], yuru: 0, yon: 1 };
    const ayak = [0, 1].map(f => yeri(p, f, t, durus[f], x)), w = yum((t - p.t0) / .22) * (1 - yum((t - p.t1 + .28) / .28)), v = V(t), i = (V(t + .1) - V(t - .1)) / .2;
    const fark = sinir((ayak[1][0] - ayak[0][0]) / (.72 * L), -1, 1) * w;
    return { ayak, cokme: Math.max(0, cok(Math.abs(ayak[1][0] - ayak[0][0])) - cok(durus[1] - durus[0])), egim: w * (sinir(v / L * 2.2, -6, 6) + sinir(i / L * .5, -5, 5)), salla: [fark, -fark], yuru: w, yon: p.yon };
  };
}
