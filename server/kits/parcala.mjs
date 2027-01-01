// Parçaları ayrılmamış eski bir filmi ikiye böler: parcalar.js (yeniden kullanılan çizimler) ve film.js (sahneler).
// node parcala.mjs <kütüphane> <typescript.js> <film.js> <çalışma klasörü>
// Kod yeniden yazılmaz, yalnız taşınır. İki hâl aynı kareleri çizmiyorsa hata verir; o zaman eski yol kullanılır.
import fs from 'fs'; import path from 'path'; import { pathToFileURL } from 'url';
const [lib, tsYolu, kaynak, is] = process.argv.slice(2);
const ts = (await import(pathToFileURL(tsYolu))).default;
const kod = fs.readFileSync(kaynak, 'utf8'), ad = '/film.js';
const dosya = ts.createSourceFile(ad, kod, ts.ScriptTarget.ESNext, true, ts.ScriptKind.JS);
const program = ts.createProgram([ad], { allowJs: true, noLib: true, noResolve: true, target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext },
  { getSourceFile: n => n === ad ? dosya : undefined, getDefaultLibFileName: () => '', writeFile() {}, getCurrentDirectory: () => '/', getCanonicalFileName: n => n, useCaseSensitiveFileNames: () => true, getNewLine: () => '\n', fileExists: n => n === ad, readFile: () => undefined });
const denetci = program.getTypeChecker(), K = ts.SyntaxKind;

// Birimler: her üst düzey tanım ayrı bir birimdir (const a = 1, b = 2 iki birim sayılır).
const birimler = [], importlar = [];
for (const s of dosya.statements) {
  if (ts.isImportDeclaration(s)) { importlar.push(s.getText()); continue; }
  const bas = s.getFullStart();
  if (ts.isVariableStatement(s)) {
    const tur = s.declarationList.flags & ts.NodeFlags.Const ? 'const' : s.declarationList.flags & ts.NodeFlags.Let ? 'let' : 'var';
    s.declarationList.declarations.forEach((d, i) => birimler.push({ dugum: d, on: (i ? '\n' : kod.slice(bas, s.getStart())) + tur + ' ', son: ';', degisken: tur !== 'const' }));
  } else birimler.push({ dugum: s, on: kod.slice(bas, s.getStart()), son: '', islev: ts.isFunctionDeclaration(s) || ts.isClassDeclaration(s) });
}
const sahip = new Map(); // tanım düğümü -> birim
const adlar = (n, b) => { if (ts.isIdentifier(n)) { b.adlar.push(n.text); } else for (const e of n.elements) if (!ts.isOmittedExpression(e)) { sahip.set(e, b); adlar(e.name, b); } };
for (const b of birimler) { b.adlar = []; sahip.set(b.dugum, b); if (b.dugum.name) adlar(b.dugum.name, b); }
const bul = n => {
  const s = ts.isShorthandPropertyAssignment(n.parent) && n.parent.name === n ? denetci.getShorthandAssignmentValueSymbol(n.parent) : denetci.getSymbolAtLocation(n);
  for (const d of s?.declarations ?? []) if (sahip.has(d)) return sahip.get(d);
};
const atama = n => n.kind >= K.FirstAssignment && n.kind <= K.LastAssignment;
const cokIslev = n => n && (ts.isArrayLiteralExpression(n) ? n.elements : ts.isObjectLiteralExpression(n) ? n.properties.map(p => p.initializer ?? p) : [])
  .filter(e => ts.isArrowFunction(e) || ts.isFunctionExpression(e) || ts.isMethodDeclaration(e) || ts.isCallExpression(e)).length >= 3;
function ayir(blokFilmde) {
for (const b of birimler) {
  b.filme = false; b.bag = new Map(); b.yazar = []; // bağ: birim -> [kullanım, çağrılmadan geçen ad]
  const gez = n => {
    if (ts.isIdentifier(n)) {
      if (n.text === 'FILM') b.filme = true;
      const hedef = bul(n);
      if (hedef && hedef !== b) { const k = b.bag.get(hedef) ?? [0, 0]; k[0]++; if (!(ts.isCallExpression(n.parent) && n.parent.expression === n)) k[1]++; b.bag.set(hedef, k); }
      const u = n.parent;
      if (hedef && hedef !== b && ((ts.isBinaryExpression(u) && u.left === n && atama(u.operatorToken)) || ((ts.isPrefixUnaryExpression(u) || ts.isPostfixUnaryExpression(u)) && [K.PlusPlusToken, K.MinusMinusToken].includes(u.operator)))) b.yazar.push({ u, n, hedef });
      else if (hedef && hedef !== b && hedef.degisken) { // [a, b] = ... gibi atamalar taşınamaz
        let p = u; while (p && (ts.isArrayLiteralExpression(p) || ts.isObjectLiteralExpression(p) || ts.isPropertyAssignment(p) || ts.isShorthandPropertyAssignment(p) || ts.isSpreadElement(p) || ts.isParenthesizedExpression(p))) { if (ts.isBinaryExpression(p.parent) && p.parent.left === p && atama(p.parent.operatorToken)) hedef.filme = true; p = p.parent; }
      }
    }
    // window.render, window.DUR gibi tanımlar ve çağrılar filmindir.
    if (ts.isPropertyAccessExpression(n) && n.expression.getText() === 'window' && (['render', 'DUR', 'READY', 'TEXTS', 'FILM'].includes(n.name.text) || (ts.isBinaryExpression(n.parent) && n.parent.left === n))) b.filme = true;
    ts.forEachChild(n, gez);
  };
  gez(b.dugum);
  const ifade = ts.isExpressionStatement(b.dugum) && b.dugum.expression;
  // Sahne işlevleri, sahne listeleri ve sahne kuran { ... } blokları bu filme özeldir. Blok ortak bir tablo da kurabilir; bu yüzden iki yol da denenir.
  if (blokFilmde && ts.isBlock(b.dugum)) b.filme = true;
  if (b.adlar.some(a => /^(s|p|sahne|scene|shot|cekim)_?\d+$/i.test(a)) || cokIslev(b.dugum.initializer)) b.filme = true;
  if (ifade && ts.isBinaryExpression(ifade) && ts.isElementAccessExpression(ifade.left) && (ts.isArrowFunction(ifade.right) || ts.isFunctionExpression(ifade.right))) b.filme = true;
}
for (let degisti = true; degisti;) {
  degisti = false;
  const isaretle = b => { if (!b.filme) { b.filme = degisti = true; } };
  for (const b of birimler) {
    if ([...b.bag.keys()].some(h => h.filme)) isaretle(b);
    // Yalnız bir sahne listesine adıyla verilen çizim de sahnedir.
    const kullanan = birimler.filter(x => x.bag.has(b));
    if (b.islev && kullanan.length === 1 && kullanan[0].filme && cokIslev(kullanan[0].dugum.initializer) && kullanan[0].bag.get(b)[1] > 0) isaretle(b);
  }
}
const parca = birimler.filter(b => !b.filme), film = birimler.filter(b => b.filme);
// Film, parçalardaki bir değişkene atama yapamaz; onu değiştiren işlevi çağırır.
const kurulan = new Set();
const metin = b => {
  const isler = b.filme ? b.yazar.filter(y => !y.hedef.filme) : [], bas = b.dugum.getStart();
  const yaz = (n) => { // iç içe atamalar için içten dışa kurar
    const y = isler.find(y => y.u === n);
    if (y) {
      kurulan.add(y.n.text);
      const a = y.n.text, f = `ata_${a}`;
      if (!ts.isBinaryExpression(n)) { const isaret = n.operator === K.PlusPlusToken ? '+' : '-'; return ts.isPrefixUnaryExpression(n) ? `${f}(${a} ${isaret} 1)` : `(${f}(${a} ${isaret} 1) ${isaret === '+' ? '-' : '+'} 1)`; }
      const op = n.operatorToken.getText(), sag = yaz(n.right);
      return op === '=' ? `${f}(${sag})` : `${f}(${a} ${op.slice(0, -1)} (${sag}))`;
    }
    let out = '', at = n.getStart();
    ts.forEachChild(n, c => { const s = c.getStart(); if (s < at) return; out += kod.slice(at, s) + yaz(c); at = c.getEnd(); });
    return out + kod.slice(at, n.getEnd());
  };
  return b.on + (isler.length ? yaz(b.dugum) : kod.slice(bas, b.dugum.getEnd())) + b.son;
};
const filmGovde = film.map(metin).join(''), parcaGovde = parca.map(metin).join('').replace(/\bFILM\b/g, 'film'); // yalnız açıklamalarda kalmış olabilir
const disa = [...new Set(parca.flatMap(b => b.adlar))], gerek = new Set(film.flatMap(b => [...b.bag.keys()].filter(h => !h.filme).flatMap(h => h.adlar)));
const atayan = [...kurulan].map(a => `\nexport const ata_${a} = v => (${a} = v);`).join('');
const parcalar = `// Bu stilin önceki filminden ayrılan hazır çizimler. Değiştirmeden import edilir.\n${importlar.join('\n')}\n${parcaGovde}\n${atayan}\nexport { ${disa.join(', ')} };\n`;
const yeni = `${importlar.join('\n')}\nimport { ${[...gerek, ...[...kurulan].map(a => `ata_${a}`)].join(', ')} } from './parcalar.js';\n${filmGovde}\n`;
return { parcalar, yeni, parca: parcaGovde.length, film: filmGovde.length };
}

// Denetim: 20 kısa sahnelik deneme verisiyle eski ve yeni hâl aynı kareleri çizmeli.
const veri = `window.FILM = ${JSON.stringify({ sure: 60, sahneler: Array.from({ length: 20 }, (_, i) => ({ id: i + 1, bas: i * 3, son: i * 3 + 3, soz: 'deneme' })) })};\n`;
const kur = (ad, dosyalar) => { const d = path.join(is, ad); fs.mkdirSync(d, { recursive: true }); for (const f of ['index.html', 'hareket.js']) fs.copyFileSync(path.join(is, f), path.join(d, f)); for (const [f, t] of Object.entries({ 'veri.js': veri, ...dosyalar })) fs.writeFileSync(path.join(d, f), t); return d; };
const { openDemo, closeServer } = await import(pathToFileURL(path.join(lib, 'core/render/page.mjs')));
const zaman = [1, 8.2, 16.4, 25.1, 34.3, 43.6, 52.7];
const ciz = async d => {
  const { browser, page } = await openDemo(d, { w: 1080, h: 1920 }), list = [];
  for (const t of zaman) { await page.evaluate(t => window.render(t), t); list.push(await page.screenshot({ type: 'png' })); }
  await browser.close();
  return list;
};
const yollar = [true, false].map(ayir).filter((y, i, l) => y.parca >= 3000 && (!i || y.parcalar !== l[0].parcalar));
if (!yollar.length) throw new Error('Ayrılabilecek yeterli çizim yok.');
const asil = await ciz(kur('eski', { 'film.js': kod }));
if (new Set(asil.map(k => k.toString('base64'))).size < 2) throw new Error('Deneme kareleri boş görünüyor.');
let uyan;
for (const [i, y] of yollar.entries()) {
  const kareler = await ciz(kur(`yeni${i}`, { 'film.js': y.yeni, 'parcalar.js': y.parcalar }));
  if (asil.every((k, n) => k.equals(kareler[n]))) { uyan = y; break; }
}
closeServer();
if (!uyan) throw new Error('Ayrılan kod aynı kareyi çizmedi.');
fs.writeFileSync(path.join(is, 'parcalar.js'), uyan.parcalar);
console.log(JSON.stringify({ parca: uyan.parca, film: uyan.film }));
