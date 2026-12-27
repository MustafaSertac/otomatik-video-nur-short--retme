// Filmden örnek kareler alır ve denetler: node denetle.mjs <kütüphane> <film klasörü> <zamanlar>
// Sonuç: <film>/denetim.json, <film>/kareler.png ve art arda kareler: <film>/hareket.png
import path from 'path'; import fs from 'fs'; import { pathToFileURL } from 'url';
const [lib, dir, list] = process.argv.slice(2);
const { openDemo, closeServer } = await import(pathToFileURL(path.join(lib, 'core/render/page.mjs')));
const times = list.split(',').map(Number);
const { browser, page } = await openDemo(dir, { w: 1080, h: 1920 });
const sade = await browser.newPage();
const out = { dur: await page.evaluate(() => window.DUR), kareler: [] };
const shots = [], kucuk = [];
// Kareyi küçültüp ölçer: renk dağılımı, altyazı bandındaki karmaşa, küçük hâli
const olc = buf => sade.evaluate(async src => {
  const im = new Image(); im.src = src; await im.decode();
  const c = document.createElement('canvas'); c.width = 108; c.height = 192; const x = c.getContext('2d', { willReadFrequently: true }); x.drawImage(im, 0, 0, 108, 192);
  const d = x.getImageData(0, 0, 108, 192).data, g = new Float32Array(108 * 192);
  for (let i = 0; i < g.length; i++) g[i] = .3 * d[4 * i] + .59 * d[4 * i + 1] + .11 * d[4 * i + 2];
  const kenar = (a, b) => { let s = 0, n = 0; for (let j = a; j < b; j++) for (let i = 1; i < 108; i++) { s += Math.abs(g[j * 108 + i] - g[j * 108 + i - 1]); n++; } return s / n; };
  let u = 0; for (const v of g) u += v; u /= g.length;
  let s = 0; for (const v of g) s += (v - u) ** 2;
  return { ort: u, sapma: Math.sqrt(s / g.length), sahne: kenar(10, 112), bant: kenar(116, 146), g: Array.from(g) };
}, 'data:image/jpeg;base64,' + buf.toString('base64'));
let onceki = null;
for (const t of times) {
  const t0 = Date.now();
  const yazi = await page.evaluate(t => {
    window.__yazi.clear(); window.render(t);
    const dom = document.getElementById('film').innerText || ''; if (dom.trim()) dom.split('\n').forEach(m => window.__yazi.add(m));
    return [...window.__yazi].filter(m => m.trim());
  }, t);
  const buf = await page.screenshot({ type: 'jpeg', quality: 88 }), ms = Date.now() - t0;
  const { g, ...o } = await olc(buf);
  const fark = onceki ? g.reduce((a, v, i) => a + Math.abs(v - onceki[i]), 0) / g.length : null; onceki = g; kucuk.push(g);
  out.kareler.push({ t, ms, yazi, fark, ...o }); shots.push('data:image/jpeg;base64,' + buf.toString('base64'));
}
// Aynı zaman her çizimde aynı kareyi vermeli
const orta = times[times.length >> 1];
await page.evaluate(t => window.render(t), orta);
const tekrar = (await olc(await page.screenshot({ type: 'jpeg', quality: 88 }))).g;
await page.evaluate(t => { window.render(0); window.render(t); }, orta);
const son = (await olc(await page.screenshot({ type: 'jpeg', quality: 88 }))).g;
out.titreme = son.reduce((a, v, i) => a + Math.abs(v - tekrar[i]), 0) / son.length;
// Kareleri altı sütunlu tek resimde dizer
const diz = async (shots, times, hane, dosya) => {
await sade.evaluate(async ({ shots, times, hane }) => {
  const n = 6, w = 300, h = 533, c = document.createElement('canvas'); c.width = n * w; c.height = Math.ceil(shots.length / n) * h; const x = c.getContext('2d');
  for (let i = 0; i < shots.length; i++) {
    const im = new Image(); im.src = shots[i]; await im.decode(); const a = i % n * w, b = (i / n | 0) * h; x.drawImage(im, a, b, w - 4, h - 4);
    x.fillStyle = '#000a'; x.fillRect(a, b, 84, 30); x.fillStyle = '#fff'; x.font = '20px sans-serif'; x.fillText(times[i].toFixed(hane) + ' sn', a + 6, b + 21);
  }
  document.body.style.margin = 0; document.body.replaceChildren(c);
}, { shots, times, hane });
await sade.locator('canvas').screenshot({ path: path.join(dir, dosya) });
};
// Hareketin en yoğun olduğu 4 an: kısa arayla iki kare karşılaştırılır, sonra o an art arda çizilir
const cek = async t => { await page.evaluate(t => window.render(t), t); return page.screenshot({ type: 'jpeg', quality: 88 }); };
const ARA = .12, KARE = 6, anlar = [];
for (let i = 0; i < times.length; i++) {
  if (times[i] + ARA * KARE > out.dur) continue;
  const { g } = await olc(await cek(times[i] + ARA));
  anlar.push({ t: times[i], fark: g.reduce((a, v, j) => a + Math.abs(v - kucuk[i][j]), 0) / g.length });
}
const secilen = [];
for (const a of anlar.sort((a, b) => b.fark - a.fark)) if (secilen.length < 4 && secilen.every(t => Math.abs(t - a.t) > 1.5)) secilen.push(a.t);
const art = [], artT = [];
for (const t of secilen.sort((a, b) => a - b)) for (let i = 0; i < KARE; i++) { artT.push(t + i * ARA); art.push('data:image/jpeg;base64,' + (await cek(t + i * ARA)).toString('base64')); }
await diz(shots, times, 1, 'kareler.png');
if (art.length) await diz(art, artT, 2, 'hareket.png');
fs.writeFileSync(path.join(dir, 'denetim.json'), JSON.stringify(out));
await browser.close(); closeServer();
