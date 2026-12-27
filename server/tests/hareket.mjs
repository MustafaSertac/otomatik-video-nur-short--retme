// Yürüyüş hesabının kuralları: node hareket.mjs <hareket.js>
import fs from 'fs'; import assert from 'assert';
const { yuruyus, eklem } = await import('data:text/javascript,' + encodeURIComponent(fs.readFileSync(process.argv[2], 'utf8')));
const gec = (t, a, b) => { const x = Math.max(0, Math.min(1, (t - a) / (b - a))); return x * x * (3 - 2 * x); };
const L = 150, durus = [-18, 18];
const yollar = {
  sag: t => 200 + 500 * gec(t, .5, 3), sol: t => 800 - 400 * gec(t, .5, 3), yavas: t => 200 + 60 * t, hizli: t => 100 + 900 * gec(t, .5, 3),
  donus: t => t < 2 ? 200 + 400 * gec(t, 0, 2) : 600 - 400 * gec(t, 2, 4), kisa: t => 200 + 40 * gec(t, 1, 1.5),
};
for (const [ad, x] of Object.entries(yollar)) {
  const y = yuruyus(x, { bas: 0, son: 4, bacak: L }); let once = null, adim = 0;
  for (let t = 0; t <= 4; t += 1 / 60) {
    const a = y(t, durus); assert.deepEqual(a, y(t, durus), ad);
    const yer = a.ayak.map(([dx, dy]) => [dx + x(t), dy]);
    for (const f of [0, 1]) {
      assert(yer[f][1] <= 1e-9 && yer[f][1] > -.2 * L, `${ad}: ayak yere batıyor veya çok kalkıyor`);
      assert(Math.abs(a.ayak[f][0]) < .75 * L, `${ad}: ayak gövdeden kopuyor (${t.toFixed(2)}, ${a.ayak[f][0].toFixed(0)})`);
      if (!once) continue;
      const kay = Math.abs(yer[f][0] - once[f][0]);
      if (once[f][1] === 0 && yer[f][1] === 0) assert(kay < .035 * L, `${ad}: basan ayak kayıyor (${t.toFixed(2)}, ${kay.toFixed(1)})`);
      assert(kay < .3 * L, `${ad}: ayak sıçrıyor (${t.toFixed(2)}, ${kay.toFixed(1)})`);
      if (once[f][1] === 0 && yer[f][1] < 0) adim++;
    }
    once = yer;
  }
  assert(adim >= 2, `${ad}: adım atmıyor`);
}
const dur = yuruyus(() => 300, { bas: 0, son: 4, bacak: L })(2, durus);
assert.deepEqual(dur.ayak, [[-18, 0], [18, 0]]); assert.equal(dur.yuru, 0);
const otur = yuruyus(yollar.sag, { bas: 0, son: 4, bacak: L, uygun: () => false })(1.5, durus); assert.equal(otur.yuru, 0);
const d = eklem([0, 0], [0, 140], 77, 75, 1); assert(d.orta[0] > 0 && Math.abs(Math.hypot(...d.orta) - 77) < 1e-6 && Math.abs(d.uc[1] - 140) < 1e-6);
