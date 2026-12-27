// Çöp adam çizim seti. Film dosyası yalnız sahneleri yazar; figür, eşya, ışık ve geçiş buradadır.
import { eklem, planla } from './hareket.js';
const W = 1080, H = 1920, TAU = Math.PI * 2;
export const RENK = { murekkep: '#f3ead6', kehribar: '#ffbe5c', kirmizi: '#e86e5c', soluk: '#6e8a8e', mavi: '#80bed6', yesil: '#8cc882', zemin: '#11252b', dolgu: '#22424a' };
const R = c => RENK[c] || c;
const D = a => a * Math.PI / 180;
export const sinir = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
/** a ile b saniye arasında 0'dan 1'e yumuşak geçiş */
export const gec = (t, a, b) => { const x = sinir((t - a) / (b - a || 1e-6)); return x * x * (3 - 2 * x); };
export const ara = (a, b, k) => a + (b - a) * k;
const rnd = s => { let a = s | 0; return () => { a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; };

// Açılar derece: 0 sağ, 90 aşağı, 180 sol, 270 yukarı. kol/bacak: [[sol üst, sol alt], [sağ üst, sağ alt]]
export const POZ = {
  dur: { kol: [[112, 98], [68, 82]], bacak: [[99, 95], [81, 85]] },
  dusun: { kol: [[118, 40], [52, 245]], bacak: [[99, 95], [81, 85]] },
  dua: { kol: [[128, 290], [52, 250]], bacak: [[97, 94], [83, 86]] },
  isaret: { kol: [[112, 98], [345, 340]], bacak: [[99, 95], [81, 85]] },
  uzan: { kol: [[60, 5], [25, 345]], bacak: [[104, 98], [78, 84]], egil: 14 },
  al: { kol: [[112, 98], [30, 300]], bacak: [[99, 95], [81, 85]] },
  sevin: { kol: [[215, 255], [325, 285]], bacak: [[104, 96], [76, 84]] },
  uzgun: { kol: [[98, 92], [82, 88]], bacak: [[96, 93], [84, 87]], egil: 26 },
  tasi: { kol: [[235, 285], [305, 255]], bacak: [[106, 98], [74, 82]] },
  sirtla: { kol: [[140, 300], [60, 260]], bacak: [[110, 96], [76, 92]], egil: 34 },
  otur: { kol: [[80, 40], [60, 20]], bacak: [[8, 92], [2, 88]] },
  bagdas: { kol: [[125, 60], [55, 120]], bacak: [[158, 20], [22, 160]] },
  diz: { kol: [[118, 60], [62, 120]], bacak: [[62, 172], [56, 170]] },
  yuru: { kol: [[112, 98], [68, 82]], bacak: [[99, 95], [81, 85]], yuru: 1 },
};

export class Kalem {
  constructor(ctx) { this.c = ctx; this.r = rnd(1); }
  basla(t) { this.t = t; this.r = rnd(Math.floor(t * 8) + 11); }
  j(p, k = 1.5) { return [p[0] + (this.r() * 2 - 1) * k, p[1] + (this.r() * 2 - 1) * k]; }
  _yol(p, kapali, yumusak, k) {
    const c = this.c, q = p.map(a => this.j(a, k)); c.beginPath(); c.moveTo(...q[0]);
    if (yumusak && q.length > 2) { for (let i = 1; i < q.length - 1; i++) c.quadraticCurveTo(...q[i], (q[i][0] + q[i + 1][0]) / 2, (q[i][1] + q[i + 1][1]) / 2); c.lineTo(...q.at(-1)); }
    else for (const a of q.slice(1)) c.lineTo(...a);
    if (kapali) c.closePath();
  }
  _boya({ renk = 'murekkep', kalin = 8, dolgu, saydam = 1, kesik }) {
    const c = this.c; c.save(); c.globalAlpha *= sinir(saydam); c.lineCap = c.lineJoin = 'round';
    if (dolgu) { c.fillStyle = R(dolgu); c.fill(); }
    if (kesik) c.setLineDash(kesik === true ? [20, 18] : kesik);
    if (kalin) { c.strokeStyle = R(renk); c.lineWidth = kalin; c.stroke(); } c.restore();
  }
  /** Noktalardan geçen çizgi: cizgi([[x,y],...], {renk, kalin, saydam, kesik, yumusak, dolgu, kapali, oran}) */
  cizgi(p, o = {}) {
    if (o.oran !== undefined && o.oran < 1) { // çizginin yalnız başını çizer (çizilme hareketi)
      if (o.oran <= 0) return; let L = 0; const u = p.slice(1).map((b, i) => Math.hypot(b[0] - p[i][0], b[1] - p[i][1])); let kal = u.reduce((a, b) => a + b, 0) * o.oran; const q = [p[0]];
      for (let i = 0; i < u.length && kal > 0; i++) { const f = Math.min(1, kal / (u[i] || 1)); q.push([ara(p[i][0], p[i + 1][0], f), ara(p[i][1], p[i + 1][1], f)]); kal -= u[i]; L++; } p = q;
    }
    this._yol(p, o.kapali, o.yumusak, o.titre ?? 1.5); this._boya(o);
  }
  cokgen(p, o = {}) { this.cizgi(p, { ...o, kapali: true }); }
  kutu(x, y, w, h, o = {}) { this.cokgen([[x - w / 2, y - h / 2], [x + w / 2, y - h / 2], [x + w / 2, y + h / 2], [x - w / 2, y + h / 2]], o); }
  daire(x, y, rx, o = {}) { if (rx <= 0) return; const ry = o.ry ?? rx; [x, y] = this.j([x, y], 1); this.c.beginPath(); this.c.ellipse(x, y, rx, Math.max(.1, ry), D(o.don || 0), 0, TAU); this._boya(o); }
  yay(x, y, rx, ry, a0, a1, o = {}) { const p = []; for (let i = 0; i <= 14; i++) { const a = D(ara(a0, a1, i / 14)); p.push([x + rx * Math.cos(a), y + ry * Math.sin(a)]); } this.cizgi(p, { titre: .6, ...o }); }
  ok(x0, y0, x1, y1, o = {}) { this.cizgi([[x0, y0], [x1, y1]], o); if ((o.oran ?? 1) < .95) return; const a = Math.atan2(y1 - y0, x1 - x0), b = o.bas || 28; this.cizgi([[x1 - b * Math.cos(a - .5), y1 - b * Math.sin(a - .5)], [x1, y1], [x1 - b * Math.cos(a + .5), y1 - b * Math.sin(a + .5)]], { ...o, oran: 1, kesik: 0 }); }
  yazi(x, y, m, { boy = 48, renk = 'murekkep', saydam = 1, el = true, don = 0 } = {}) {
    const c = this.c; c.save(); c.globalAlpha *= sinir(saydam); c.translate(x, y); c.rotate(D(don)); c.fillStyle = R(renk); c.textAlign = 'center'; c.textBaseline = 'middle';
    c.font = `${el ? 700 : 400} ${boy}px ${el ? '"Segoe Print","Comic Sans MS",cursive' : 'Georgia,serif'}`; c.fillText(m, 0, 0); c.restore();
  }
  /** Yumuşak ışık lekesi */
  isik(x, y, r, { renk = '#d68c42', guc = .35 } = {}) { if (r <= 0 || guc <= 0) return; const c = this.c, g = c.createRadialGradient(x, y, 0, x, y, r); c.save(); c.globalCompositeOperation = 'screen'; c.globalAlpha *= sinir(guc); g.addColorStop(0, R(renk)); g.addColorStop(1, '#0000'); c.fillStyle = g; c.fillRect(x - r, y - r, 2 * r, 2 * r); c.restore(); }
  /** İçindeki çizimleri taşır, döndürür, büyütür, saydamlaştırır */
  grup({ x = 0, y = 0, don = 0, boy = 1, saydam = 1, ayna = false }, f) { if (saydam <= 0 || boy <= 0) return; const c = this.c; c.save(); c.globalAlpha *= sinir(saydam); c.translate(x, y); c.rotate(D(don)); c.scale(ayna ? -boy : boy, boy); f(); c.restore(); }
  zemin(y = 1040, o = {}) { this.cizgi([[70, y], [360, y], [700, y], [1010, y]], { renk: 'soluk', kalin: 6, ...o }); }

  /**
   * Kişi. x,y ayakların yeri. boy 1 iken yaklaşık 445 piksel uzundur.
   * poz: POZ adı veya {kol, bacak, egil}; pozdan + gecis (0-1): iki poz arası hareket. Önce gövde, sonra üst kol, en son el yerleşir.
   * Adımları x'in değişmesinden kendisi atar, durunca ayaklarını toplar. yol: kişi yerinde kalıp zemin kayıyorsa kayan mesafe (piksel).
   * yuz: duz mutlu sakin uzgun agla saskin konus ye uyku; bak: -1..1; yon: -1 sola döner; bas: takke, ortu; sakal: true
   * yat: 1 ise yatar (x,y yatağın üstündeki bel noktası). Döner: {bas:[x,y], eller:[[x,y],[x,y]], bel:[x,y]}
   */
  kisi({ x, y, boy = 1, poz = 'dur', pozdan, gecis = 1, yuz = 'duz', bak = 0, yon = 1, egil, renk = 'murekkep', bas, sakal, titre = 0, yat = 0, nefes = 1, saydam = 1, elde, yol = 0 }) {
    if (saydam <= 0) return { bas: [x, y], eller: [[x, y], [x, y]], bel: [x, y], omuz: [x, y] };
    const al = p => typeof p === 'string' ? POZ[p] || POZ.dur : { ...POZ.dur, ...p }, B = al(poz), A = pozdan ? al(pozdan) : B, g = sinir(gecis), k = boy;
    // Eklemler sırayla hareket eder: gövde ve bacak, üst kol, alt kol. g 0 ve 1 iken sonuç pozun kendisidir.
    const govde = sinir(g * 1.35), ust = sinir(g * 1.2), alt = sinir((g - .16) / .84), kolG = [ust, alt + .22 * Math.sin(Math.PI * alt) * alt * (1 - alt)];
    const kar = (a, b, w) => a.map((u, i) => u.map((v, j) => { let f = b[i][j] - v; f = ((f + 540) % 360) - 180; return v + f * w[j]; }));
    let kol = kar(A.kol, B.kol, kolG), e = (egil ?? ara(A.egil || 0, B.egil || 0, govde)) * k;
    const bacak = kar(A.bacak, B.bacak, [govde, govde]), yur = ara(A.yuru || 0, B.yuru || 0, govde);
    const ayakta = !yat && bacak.flat().every(a => a > 55 && a < 125), imza = `${bas || ''}|${sakal ? 1 : 0}`;
    this.kayit?.push({ x, y, boy, d: x + yol, ayakta, imza });
    const iz = this._iz(x, y, boy, imza), t = this.t + (iz?.faz || 0);
    const uc = (p, a, L) => [p[0] + L * Math.cos(D(a)), p[1] + L * Math.sin(D(a))];
    let ayak = bacak.map(b => { const d = uc([0, 0], b[0], 77 * k); return [d, uc(d, b[1], 75 * k)]; });
    const boyu = Math.max(...ayak.flat().map(p => p[1])), bel = [0, -boyu], durus = ayak.map(a => yon * a[1][0]);
    let adim = null;
    if (ayakta) {
      const o = yon < 0 ? [durus[1], durus[0]] : durus, sira = yon < 0 ? [1, 0] : [0, 1], oku = s => iz.plan(s, o);
      adim = iz?.plan(this.yt, o, x + yol); const w = adim?.yuru || 0, on = (adim?.yon || 1) * yon;
      // Ağırlık dururken bir ayaktan ötekine geçer, yürürken adımla alçalıp yükselir
      bel[0] = Math.sin(t * .83) * 4 * k * nefes * (1 - w); bel[1] += (adim?.cokme || 0) + (.2 + .15 * Math.cos(t * 1.66)) * k * nefes * (1 - w);
      ayak = ayak.map(([d, u], i) => {
        const y0 = u[1] - boyu, v = adim ? [yon * adim.ayak[sira[i]][0], adim.ayak[sira[i]][1] + y0] : [u[0], y0];
        const duz = Math.sign(d[0] * u[1] - d[1] * u[0]) || 1, a = eklem(bel, v, 77 * k, 75 * k, duz), b = eklem(bel, v, 77 * k, 75 * k, on);
        return [[ara(a.orta[0], b.orta[0], w) - bel[0], ara(a.orta[1], b.orta[1], w) - bel[1]], [a.uc[0] - bel[0], a.uc[1] - bel[1]]];
      });
      if (w > 0) {
        e += yon * Math.tan(D(adim.egim)) * 168 * k;
        const kol0 = oku(this.yt - .04).salla, kol1 = oku(this.yt - .11).salla;
        kol = kol.map(([a, b], i) => {
          // Serbest sarkan kol salınır; bir iş yapan kol yerinde kalır
          const bos = Math.min(...[a, b].map(q => 1 - gec(Math.abs(q - 90), 26, 46))), m = ara(16 * bos, 27, yur) * w, s0 = yon * kol0[sira[i]], s1 = yon * kol1[sira[i]], c = w * Math.max(yur, bos * .8);
          return [ara(a, 90, c) - m * s0, ara(b, 90, c) - m * s1 - on * c * (12 + 14 * Math.max(0, on * s1))];
        });
      }
    }
    if (titre) x += Math.sin(this.t * 45) * titre;
    const c = this.c, w = Math.max(5, 10 * k), kc = { renk, kalin: w, titre: 1.2 }, m = c.getTransform();
    c.save(); c.globalAlpha *= sinir(saydam); c.translate(x, y); if (yon < 0) c.scale(-1, 1); if (yat) { c.rotate(-Math.PI / 2 * yat); c.translate(0, 150 * k * yat); }
    const nf = Math.sin(t * 2.1) * 2.2 * k * nefes, boyun = [bel[0] * .45 + e, bel[1] - 168 * k + Math.abs(e) * .32 + nf], omuz = [boyun[0] - e * .1, boyun[1] + 22 * k], kafa = [boyun[0] + e * .38, boyun[1] - 60 * k + Math.abs(e) * .12];
    ayak.forEach(([d, u]) => this.cizgi([bel, [bel[0] + d[0], bel[1] + d[1]], [bel[0] + u[0], bel[1] + u[1]]], kc));
    this.cizgi([bel, [(bel[0] + boyun[0]) / 2 - e * .08, (bel[1] + boyun[1]) / 2], boyun], { ...kc, yumusak: true });
    const el = kol.map(([a, b]) => { const d = uc(omuz, a, 77 * k), h = uc(d, b, 72 * k); this.cizgi([omuz, d, h], kc); return h; });
    this._kafa(kafa, k, w, { renk, yuz, bak, bas, sakal, t });
    const n = c.getTransform(), dis = p => { const q = m.inverse().multiply(n).transformPoint(new DOMPoint(...p)); return [q.x, q.y]; };
    if (elde) elde(this, el);
    c.restore(); return { bas: dis(kafa), eller: el.map(dis), bel: dis(bel), omuz: dis(omuz) };
  }
  /** Bu kişinin çekim boyunca izlediği yol ve adım planı */
  _iz(x, y, boy, imza) {
    let en = 60, iz = null;
    for (const i of this.izler || []) {
      const u = (this.yt - i.bas) / i.h; if (i.imza !== imza || u < -1.01 || u > i.d.length + .01) continue;
      const q = sinir(u, 0, i.d.length - 1), a = Math.floor(q), b = Math.min(a + 1, i.d.length - 1), f = q - a;
      const uzak = Math.abs(ara(i.x[a], i.x[b], f) - x) + Math.abs(ara(i.y[a], i.y[b], f) - y) + 300 * Math.abs(ara(i.boy[a], i.boy[b], f) - boy);
      if (uzak < en) { en = uzak; iz = i; }
    }
    return iz;
  }
  _kafa([x, y], k, w, { renk, yuz, bak, bas, sakal, t = this.t }) {
    const i = { renk, kalin: Math.max(4, 6 * k), titre: .7 };
    if (bas === 'ortu') this.cizgi([[x - 70 * k, y + 78 * k], [x - 74 * k, y - 10 * k], [x - 40 * k, y - 72 * k], [x + 40 * k, y - 72 * k], [x + 74 * k, y - 10 * k], [x + 70 * k, y + 78 * k]], { renk, kalin: w, dolgu: 'dolgu', yumusak: true, kapali: true });
    this.daire(x, y, 58 * k, { renk, kalin: w, dolgu: 'zemin' });
    if (bas === 'takke') this.cizgi([[x - 52 * k, y - 26 * k], [x - 46 * k, y - 62 * k], [x, y - 78 * k], [x + 46 * k, y - 62 * k], [x + 52 * k, y - 26 * k]], { renk, kalin: w * .8, dolgu: 'dolgu', yumusak: true, kapali: true });
    if (sakal) this.cizgi([[x - 46 * k, y + 22 * k], [x - 26 * k, y + 74 * k], [x, y + 96 * k], [x + 26 * k, y + 74 * k], [x + 46 * k, y + 22 * k]], { renk, kalin: w * .7, dolgu: 'dolgu', yumusak: true });
    const ex = x + bak * 15 * k, ey = y - 6 * k, kapali = t % 3.4 < .12 || ['sakin', 'uyku'].includes(yuz);
    for (const e of [-1, 1]) {
      if (kapali) this.yay(ex + e * 21 * k, ey - 3 * k, 10 * k, 7 * k, 20, 160, i); else this.daire(ex + e * 21 * k, ey, (yuz === 'saskin' ? 10 : 7) * k, { ry: (yuz === 'saskin' ? 12 : 9) * k, renk, dolgu: renk, kalin: 0 });
      if (['uzgun', 'agla'].includes(yuz)) this.cizgi([[ex + e * 36 * k, ey - 19 * k], [ex + e * 14 * k, ey - 29 * k]], i);
      if (yuz === 'agla') for (const f of [0, .5]) { const p = (t * 1.2 + f) % 1; this.daire(ex + e * 34 * k, ey + (16 + 80 * p) * k, 5 * k, { ry: 8 * k, dolgu: 'mavi', kalin: 0, saydam: 1 - p * .6 }); }
    }
    const my = y + 28 * k, b = ex * .7 + x * .3;
    if (yuz === 'mutlu') this.yay(b, my - 12 * k, 24 * k, 20 * k, 12, 168, i); else if (yuz === 'sakin' || yuz === 'uyku') this.yay(b, my - 6 * k, 16 * k, 9 * k, 20, 160, i);
    else if (yuz === 'uzgun' || yuz === 'agla') this.yay(b, my + 8 * k, 18 * k, 12 * k, 200, 340, i);
    else if (yuz === 'konus' || yuz === 'ye') this.daire(b, my, 13 * k, { ry: (5 + 8 * Math.abs(Math.sin(t * 9))) * k, renk, kalin: i.kalin }); else if (yuz === 'saskin') this.daire(b, my + 2 * k, 9 * k, { ry: 12 * k, renk, kalin: i.kalin });
    else this.cizgi([[b - 13 * k, my], [b + 13 * k, my]], i);
  }

  /** Eşya: esya('agac', x, y, {boy, oran, renk, dolu, saydam, don, ...}). x,y tabanın ortasıdır (havada duranlarda merkez). */
  esya(ad, x, y, o = {}) { const f = ESYA[ad]; if (!f) throw new Error(`Bilinmeyen eşya: ${ad}. Olanlar: ${Object.keys(ESYA).join(', ')}`); this.grup({ x, y, boy: o.boy ?? 1, don: o.don, saydam: o.saydam, ayna: o.ayna }, () => f(this, { oran: 1, dolu: 1, ...o })); }
}

const yildiz = (n, r, q) => Array.from({ length: n * 2 }, (_, i) => { const a = -Math.PI / 2 + i * Math.PI / n, s = i % 2 ? q : r; return [s * Math.cos(a), s * Math.sin(a)]; });
export const ESYA = {
  // Yiyecek ve kaplar
  ekmek: k => { k.daire(0, -28, 60, { ry: 30, renk: 'kehribar', dolgu: '#78502a' }); for (const i of [-1, 0, 1]) k.cizgi([[i * 24 - 6, -18], [i * 24 + 8, -42]], { renk: 'kehribar', kalin: 5 }); },
  bardak: (k, o) => { const t = -74 * o.dolu; if (o.dolu > .03) k.cokgen([[-26, -2], [26, -2], [30, t], [-30, t]], { kalin: 0, dolgu: '#40789a' }); k.cizgi([[-34, -90], [-26, 0], [26, 0], [34, -90]], { renk: 'mavi', kalin: 6 }); },
  kase: (k, o) => { if (o.dolu > .03) k.daire(0, -52, 62, { ry: 12, dolgu: o.renk || 'kehribar', kalin: 0 }); k.cizgi([[-72, -54], [-50, -12], [0, 0], [50, -12], [72, -54]], { yumusak: true }); k.daire(0, -54, 72, { ry: 15 }); if (o.sicak) for (const i of [-1, 0, 1]) { const s = Math.sin(k.t * 2 + i) * 9; k.cizgi([[i * 26, -80], [i * 26 + s, -108], [i * 26 - s, -136]], { renk: 'soluk', kalin: 5, yumusak: true }); } },
  meyve: (k, o) => { k.daire(0, -38, 38, { renk: o.renk || 'kirmizi', dolgu: '#6a3430' }); k.cizgi([[0, -74], [6, -96]], { kalin: 6 }); k.daire(24, -92, 18, { ry: 9, don: -20, renk: 'yesil', dolgu: '#345c40', kalin: 5 }); },
  testi: k => k.cizgi([[-24, -120], [-20, -96], [-54, -56], [-34, 0], [34, 0], [54, -56], [20, -96], [24, -120]], { renk: 'kehribar', dolgu: '#5a3c26', yumusak: true, kapali: true }),
  damla: k => k.cizgi([[0, -30], [18, 4], [0, 24], [-18, 4]], { renk: 'mavi', dolgu: '#40789a', yumusak: true, kapali: true }),
  // Ev
  masa: (k, o) => { const w = (o.en || 420) / 2; k.cizgi([[-w, -150], [w, -150]], { kalin: 10 }); for (const e of [-1, 1]) k.cizgi([[e * (w - 40), -150], [e * (w - 30), 0]]); },
  tabure: k => { k.cizgi([[-62, -78], [62, -78]], { kalin: 10 }); for (const e of [-1, 1]) k.cizgi([[e * 44, -78], [e * 54, 0]]); },
  yatak: (k, o) => { const w = (o.en || 560) / 2; k.cizgi([[-w, -190], [-w, 0]], { kalin: 10 }); k.cizgi([[w, -110], [w, 0]], { kalin: 10 }); k.cokgen([[-w, -88], [w, -88], [w, -40], [-w, -40]], { dolgu: 'dolgu' }); k.cizgi([[-w + 24, -92], [-w + 34, -132], [-w + 140, -128], [-w + 150, -92]], { yumusak: true, dolgu: '#2d525b' }); },
  battaniye: (k, o) => { const w = (o.en || 340) / 2; k.cizgi([[-w, 0], [-w + 20, -58], [0, -78], [w - 20, -52], [w, 0]], { yumusak: true, renk: 'kehribar', dolgu: '#5b4328', kapali: true }); },
  kapi: (k, o) => { k.kutu(0, -210, 230, 420, { renk: o.renk, dolgu: '#0c1b20' }); const a = o.acik || 0; if (a < .98) k.cokgen([[-107, -412], [ara(107, -60, a), -412 + 26 * a], [ara(107, -60, a), -8 + 26 * a], [-107, -8]], { dolgu: '#3b2c20', renk: 'kehribar', kalin: 6 }); if (a < .5) k.daire(76, -204, 8, { dolgu: 'kehribar', kalin: 0 }); if (a > .1) k.isik(0, -200, 300 * a, { guc: .5 * a }); },
  pencere: (k, o) => { k.kutu(0, -130, 240, 260, { dolgu: o.gece ? '#0c1b20' : '#2c5966' }); k.cizgi([[0, -258], [0, -2]], { kalin: 6 }); k.cizgi([[-118, -130], [118, -130]], { kalin: 6 }); if (!o.gece) k.isik(0, -130, 330, { guc: .4 }); },
  lamba: (k, o) => { k.cizgi([[-34, 0], [34, 0], [14, -26], [-14, -26]], { kapali: true, dolgu: '#5a3c26', renk: 'kehribar', kalin: 6 }); k.cizgi([[-22, -30], [-30, -70], [-12, -104], [12, -104], [30, -70], [22, -30]], { yumusak: true, kalin: 6 }); if (o.dolu > .03) { k.isik(0, -66, 330 * o.dolu, { guc: .6 * o.dolu }); const s = Math.sin(k.t * 9) * 3; k.cizgi([[-9, -42], [s, -84 - 8 * o.dolu], [9, -42]], { yumusak: true, kapali: true, renk: 'kehribar', dolgu: '#ffe2a8', kalin: 4 }); } },
  mum: (k, o) => { k.kutu(0, -50, 34, 100, { dolgu: '#6b5a48' }); if (o.dolu > .03) { k.isik(0, -124, 260 * o.dolu, { guc: .55 }); k.cizgi([[-9, -104], [Math.sin(k.t * 8) * 3, -146], [9, -104]], { yumusak: true, kapali: true, dolgu: '#ffe2a8', renk: 'kehribar', kalin: 4 }); } },
  saat: (k, o) => { k.daire(0, 0, 90, { dolgu: 'dolgu' }); for (let i = 0; i < 12; i++) { const a = i * TAU / 12; k.cizgi([[74 * Math.cos(a), 74 * Math.sin(a)], [82 * Math.cos(a), 82 * Math.sin(a)]], { kalin: 5 }); } const s = (o.saat ?? k.t * .4) * TAU / 12 - Math.PI / 2, d = (o.saat ?? k.t * .4) * TAU - Math.PI / 2; k.cizgi([[0, 0], [42 * Math.cos(s), 42 * Math.sin(s)]], { kalin: 9 }); k.cizgi([[0, 0], [66 * Math.cos(d), 66 * Math.sin(d)]], { renk: 'kehribar', kalin: 6 }); },
  takvim: (k, o) => { k.kutu(0, 0, 210, 170, { renk: o.renk, dolgu: '#1e383e', kesik: o.kesik }); k.cizgi([[-105, -28], [105, -28]], { renk: o.renk, kalin: 6 }); for (const e of [-60, 60]) k.cizgi([[e, -98], [e, -74]], { renk: o.renk }); if (o.yazi) k.yazi(0, -56, o.yazi, { boy: 34, renk: o.renk }); },
  kitap: (k, o) => { const a = o.acik ?? 1; if (a < .1) { k.kutu(0, -26, 170, 46, { dolgu: '#5a3c26', renk: 'kehribar' }); return; } k.isik(0, -60, 220, { guc: .3 * a }); for (const e of [-1, 1]) { k.cizgi([[0, -10], [e * 60, -34], [e * 130 * a, -20], [e * 130 * a, -112], [e * 60, -126], [0, -100]], { kapali: true, dolgu: '#3d4a48', yumusak: false }); for (let i = 0; i < 3; i++) k.cizgi([[e * 24, -86 + i * 20], [e * 104 * a, -92 + i * 20]], { renk: 'soluk', kalin: 4 }); } },
  sandik: (k, o) => { k.kutu(0, -50, 200, 100, { renk: 'kehribar', dolgu: '#4a3826' }); const a = -(o.acik || 0) * 60; k.grup({ x: -100, y: -100, don: a }, () => k.cizgi([[0, 0], [10, -40], [100, -56], [190, -40], [200, 0]], { yumusak: true, kapali: true, renk: 'kehribar', dolgu: '#5a4430' })); if (o.acik > .2) k.isik(0, -120, 240 * o.acik, { guc: .6 * o.acik }); },
  ev: (k, o) => { k.kutu(0, -110, 300, 220, { dolgu: 'dolgu' }); k.cokgen([[-185, -216], [0, -350], [185, -216]], { dolgu: '#4a3024', renk: 'kehribar' }); k.kutu(0, -65, 74, 130, { dolgu: '#0c1b20', kalin: 6 }); for (const e of [-92, 92]) k.kutu(e, -140, 58, 58, { dolgu: o.isikli ? '#d89a4a' : '#0c1b20', kalin: 6 }); if (o.isikli) k.isik(0, -140, 330, { guc: .35 }); },
  cesme: k => { k.cizgi([[-110, 0], [-110, -260], [0, -330], [110, -260], [110, 0]], { yumusak: false, dolgu: 'dolgu' }); k.cizgi([[0, -190], [52, -190], [52, -172]], { kalin: 12, renk: 'kehribar' }); k.kutu(50, -26, 170, 52, { dolgu: '#1b343b' }); for (let i = 0; i < 6; i++) { const p = (k.t * 1.8 + i / 6) % 1; k.cizgi([[52, -168 + p * 112], [52, -150 + p * 112]], { renk: 'mavi', kalin: 9 }); } },
  // Doğa
  agac: (k, o) => { const g = o.oran; k.cizgi([[0, 0], [-6, -110 * g], [0, -210 * g]], { kalin: 16 * g + 3, renk: '#b08a5a', yumusak: true }); if (g > .25) { const b = (g - .25) / .75; for (const [x, y, r] of [[-70, -230, 74], [66, -236, 78], [0, -300, 92], [0, -214, 70]]) k.daire(x * b, y * g, r * b, { renk: o.renk || 'yesil', dolgu: o.kuru ? undefined : '#2f5a40' }); if (o.meyve) for (const [x, y] of [[-84, -214], [-30, -276], [40, -322], [84, -226], [20, -216]]) k.daire(x * b, y * g, 14 * b, { renk: 'kehribar', dolgu: o.meyve === true ? 'kehribar' : o.meyve, kalin: 4 }); } },
  fidan: (k, o) => { const g = o.oran, u = -40 - 260 * g; k.cizgi([[0, 0], [-6, u / 2], [0, u]], { renk: 'yesil', yumusak: true }); for (let i = 0; i < 8; i++) { const q = (i + 1) / 9, m = sinir((g * 1.05 - q * .9) * 5), e = i % 2 ? 1 : -1; if (m > 0) k.daire(e * 36 * m, u * q - 12 * m, 32 * m, { ry: 14 * m, don: -e * 18, renk: 'yesil', dolgu: '#345c40', kalin: 6 }); } },
  cicek: (k, o) => { const g = o.oran, u = -130 * g; k.cizgi([[0, 0], [6, u / 2], [0, u]], { renk: 'yesil', kalin: 7, yumusak: true }); for (let i = 0; i < 6; i++) { const a = i * TAU / 6; k.daire(24 * g * Math.cos(a), u + 24 * g * Math.sin(a), 17 * g, { renk: o.renk || 'kehribar', dolgu: '#7a4a34', kalin: 5 }); } k.daire(0, u, 12 * g, { dolgu: 'murekkep', kalin: 0 }); },
  basak: k => { const s = Math.sin(k.t * 1.4) * 8; k.cizgi([[0, 0], [s * .4, -90], [s, -170]], { renk: 'kehribar', kalin: 6, yumusak: true }); for (let i = 0; i < 5; i++) for (const e of [-1, 1]) k.daire(s + e * 11, -110 - i * 16, 8, { ry: 13, don: e * 28, renk: 'kehribar', dolgu: '#8a6430', kalin: 4 }); },
  gunes: (k, o) => { const r = 78; k.isik(0, 0, 420, { guc: .55 }); k.daire(0, 0, r, { renk: 'kehribar', dolgu: '#c98a3a' }); for (let i = 0; i < 12; i++) { const a = i * TAU / 12 + k.t * .12, q = o.oran * (i % 2 ? 40 : 56); k.cizgi([[(r + 20) * Math.cos(a), (r + 20) * Math.sin(a)], [(r + 20 + q) * Math.cos(a), (r + 20 + q) * Math.sin(a)]], { renk: 'kehribar' }); } },
  ay: k => { k.isik(0, 0, 300, { renk: '#9ec6d6', guc: .35 }); k.cizgi([[20, -70], [-56, -40], [-62, 34], [16, 72], [-10, 30], [-8, -30]], { yumusak: true, kapali: true, dolgu: '#d8d2bf' }); },
  yildiz: (k, o) => k.cokgen(yildiz(5, 30, 13), { renk: 'kehribar', dolgu: o.dolu > .5 ? 'kehribar' : undefined, kalin: 5 }),
  gokyuzu: k => { const r = rnd(7); for (let i = 0; i < 46; i++) { const x = r() * 980 - 490, y = r() * 520 - 260, s = 2 + r() * 4, f = r() * 6; k.daire(x, y, s, { dolgu: 'murekkep', kalin: 0, saydam: .35 + .45 * Math.sin(k.t * 1.6 + f) ** 2 }); } },
  bulut: (k, o) => { const p = [[-68, 10, 46], [-22, -26, 56], [38, -18, 52], [78, 14, 40], [8, 22, 54]], c = o.renk || 'murekkep'; for (const [x, y, r] of p) k.daire(x, y, r, { renk: c, kalin: 7 }); for (const [x, y, r] of p) k.daire(x, y, r - 4, { dolgu: o.dolgu || '#2a4750', kalin: 0 }); if (o.yuz) { for (const e of [-1, 1]) k.cizgi([[e * 34, -14], [e * 12, -4]], { renk: c, kalin: 6 }); k.yay(0, 40, 22, 16, 200, 340, { renk: c, kalin: 6 }); } if (o.yagmur) for (let i = 0; i < 8; i++) { const q = (k.t * 1.5 + i * .29) % 1; k.cizgi([[-90 + i * 26, 74 + q * 210], [-96 + i * 26, 100 + q * 210]], { renk: 'mavi', kalin: 5, saydam: 1 - q * .5 }); } },
  dag: (k, o) => { const w = (o.en || 620) / 2; k.cizgi([[-w, 0], [-w * .45, -230], [-w * .2, -160], [w * .15, -330], [w * .55, -140], [w, 0]], { dolgu: '#1c353c', renk: 'soluk' }); k.cizgi([[w * .02, -272], [w * .15, -330], [w * .3, -262]], { kalin: 6 }); },
  yol: (k, o) => { k.cizgi([[-190, 0], [-90, -170], [-26, -330]], { renk: 'soluk', yumusak: true, oran: o.oran }); k.cizgi([[190, 0], [90, -170], [26, -330]], { renk: 'soluk', yumusak: true, oran: o.oran }); k.cizgi([[0, -20], [0, -320]], { renk: 'soluk', kesik: true, kalin: 6, oran: o.oran }); },
  kopru: (k, o) => { k.cizgi([[-330, 0], [-170, -90], [0, -120], [170, -90], [330, 0]], { yumusak: true, kalin: 11, oran: o.oran }); for (let i = -2; i <= 2; i++) k.cizgi([[i * 110, -112 + Math.abs(i) * 26], [i * 110, -168 + Math.abs(i) * 26]], { kalin: 6, saydam: o.oran }); },
  kus: (k, o) => { const f = Math.sin(k.t * 7 + (o.faz || 0)) * 22; k.cizgi([[-44, -f], [-18, -16 + f * .2], [0, 0], [18, -16 + f * .2], [44, -f]], { yumusak: true, kalin: 7 }); },
  tas: k => k.cokgen([[-50, -8], [-44, -48], [-10, -74], [34, -62], [52, -26], [42, 0], [-40, 0]], { renk: 'soluk', dolgu: '#2e4248' }),
  deniz: k => { for (let j = 0; j < 3; j++) { const p = []; for (let i = 0; i <= 14; i++) p.push([-500 + i * 72, j * 44 + Math.sin(i * .9 + k.t * 1.6 + j) * 11]); k.cizgi(p, { renk: 'mavi', yumusak: true, saydam: 1 - j * .28 }); } },
  gemi: k => k.grup({ don: Math.sin(k.t * 1.3) * 3 }, () => { k.cizgi([[-130, -50], [-90, 0], [90, 0], [130, -50]], { kapali: true, dolgu: '#4a3826', renk: 'kehribar' }); k.cizgi([[0, -50], [0, -260]]); k.cokgen([[10, -250], [110, -80], [10, -80]], { dolgu: '#3d4a48' }); }),
  // Mana
  kalp: (k, o) => { const s = 1 + .05 * Math.sin(k.t * 5); if (o.isikli) k.isik(0, 0, 260, { guc: .5 }); const p = []; for (let i = 0; i < 26; i++) { const a = i / 26 * TAU; p.push([s * 4.2 * 16 * Math.sin(a) ** 3, -s * 4.2 * (13 * Math.cos(a) - 5 * Math.cos(2 * a) - 2 * Math.cos(3 * a) - Math.cos(4 * a))]); } k.cokgen(p, { renk: o.renk || 'kirmizi', dolgu: o.dolu > .5 ? '#7a3a34' : undefined, titre: .8 }); },
  terazi: (k, o) => { const a = D((o.egim || 0) * 16), L = 170; k.cizgi([[0, 0], [0, -320]], { kalin: 10 }); k.cizgi([[-70, 0], [70, 0]], { kalin: 10 }); const u = e => [e * L * Math.cos(a), -320 + e * L * Math.sin(a)]; k.cizgi([u(-1), u(1)], { kalin: 10 }); for (const e of [-1, 1]) { const [x, y] = u(e); k.cizgi([[x - 58, y + 120], [x, y], [x + 58, y + 120]], { kalin: 5 }); k.cizgi([[x - 66, y + 120], [x - 36, y + 146], [x + 36, y + 146], [x + 66, y + 120]], { kapali: true, dolgu: '#5a4430', renk: 'kehribar', yumusak: true }); } },
  zincir: (k, o) => { for (let i = 0; i < (o.adet || 5); i++) k.daire(0, i * 34, i % 2 ? 9 : 16, { ry: 24, renk: 'soluk', kalin: 7 }); },
  baloncuk: (k, o) => { const w = o.en || 230, h = o.yukseklik || 150; for (const [x, y, r] of [[-w * .7, h + 90, 12], [-w * .5, h + 46, 20]]) k.daire(x, y, r, { renk: 'soluk', kalin: 6 }); k.daire(0, 0, w, { ry: h, renk: 'soluk', kalin: 7, dolgu: '#18303a' }); },
  tik: (k, o) => k.cizgi([[-34, 0], [-8, 28], [42, -36]], { renk: o.renk || 'yesil', kalin: 14, oran: o.oran }),
  carpi: (k, o) => { k.cizgi([[-32, -32], [32, 32]], { renk: o.renk || 'kirmizi', kalin: 14, oran: o.oran }); k.cizgi([[32, -32], [-32, 32]], { renk: o.renk || 'kirmizi', kalin: 14, oran: o.oran }); },
};

/**
 * Filmi kurar. cekimler: [{sahne: [1, 2], ciz(k, t, z) {...}}]
 * t: çekimin başından geçen saniye; z.an(id): o altyazının çekim içindeki başlangıcı; z.son: çekimin süresi
 */
export function film(cekimler) {
  const veri = window.FILM, tuval = document.createElement('canvas'); tuval.width = W; tuval.height = H; document.getElementById('film').append(tuval);
  const ctx = tuval.getContext('2d'), k = new Kalem(ctx), bul = id => veri.sahneler.find(s => s.id === id);
  let sira = 1;
  const plan = cekimler.map(c => { const [a, b = a] = [c.sahne[0], c.sahne.at(-1)]; if (a !== sira || b < a || !bul(b)) throw new Error(`Çekimler 1. sahneden ${veri.sahneler.length}. sahneye sıralı olmalı; ${a}-${b} yanlış yerde`); sira = b + 1; return { ...c, bas: bul(a).bas, son: bul(b).son }; });
  if (sira !== veri.sahneler.length + 1) throw new Error(`${sira}. sahneden sonrası çizilmemiş`);
  const fon = ctx.createLinearGradient(0, 0, 0, H); fon.addColorStop(0, '#0c1c21'); fon.addColorStop(1, '#162e34');
  // Her çekim önce görünmez bir tuvalde baştan sona oynatılır; kişilerin yolu çıkarılıp adımları planlanır.
  const bos = document.createElement('canvas'); bos.width = bos.height = 1;
  const an = c => ({ an: id => bul(id).bas - c.bas, bit: id => bul(id).son - c.bas, son: c.son - c.bas });
  const izle = c => {
    const kuru = new Kalem(bos.getContext('2d')), sure = c.son - c.bas, n = Math.max(1, Math.ceil(sure / .05)), h = sure / n, izler = [];
    for (let i = 0; i <= n; i++) {
      kuru.c.setTransform(1, 0, 0, 1, 0, 0); kuru.c.globalAlpha = 1; kuru.kayit = []; kuru.basla(c.bas + i * h); kuru.c.save(); c.ciz(kuru, i * h, an(c)); kuru.c.restore();
      const acik = izler.filter(z => z.i0 + z.d.length === i);
      for (const r of kuru.kayit) {
        const uzak = z => Math.abs(z.x.at(-1) - r.x) + Math.abs(z.y.at(-1) - r.y) + 300 * Math.abs(z.boy.at(-1) - r.boy);
        let z = acik.filter(z => z.imza === r.imza && z.d.length === i - z.i0 && uzak(z) < 90).sort((a, b) => uzak(a) - uzak(b))[0];
        if (!z) izler.push(z = { i0: i, bas: i * h, h, imza: r.imza, x: [], y: [], boy: [], d: [], izin: [], faz: (r.x * .013 + r.boy * 5.3) % 3 });
        for (const ad of ['x', 'y', 'boy', 'd']) z[ad].push(r[ad]); z.izin.push(r.ayakta);
      }
    }
    for (const z of izler) z.plan = planla(z.d.length > 1 ? z.d : [z.d[0], z.d[0]], z.izin, z.bas, h, 152 * z.boy.reduce((a, b) => a + b, 0) / z.boy.length);
    return izler;
  };
  for (const c of plan) c.izler = izle(c);
  window.DUR = veri.sure;
  window.render = T => {
    const i = Math.max(0, plan.findLastIndex(c => T >= c.bas - 1e-6)), c = plan[i], t = Math.max(0, T - c.bas);
    ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.globalAlpha = 1; ctx.fillStyle = fon; ctx.fillRect(0, 0, W, H);
    k.basla(T); k.izler = c.izler; k.yt = t; ctx.save(); c.ciz(k, t, an(c)); ctx.restore(); ctx.globalAlpha = 1;
    // Çekim geçişi: kısa kararma
    const g = Math.max(i ? 1 - t / .22 : 0, i < plan.length - 1 ? 1 - (c.son - T) / .18 : 0);
    if (g > 0) { ctx.globalAlpha = sinir(g); ctx.fillStyle = fon; ctx.fillRect(0, 0, W, H); ctx.globalAlpha = 1; }
  };
  window.TEXTS = () => []; window.READY = true;
}
