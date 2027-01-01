"use client";
import { useEffect, useState } from "react";
import { BlenderPanel } from "@/components/BlenderPanel";
import { CliPanel } from "@/components/CliPanel";
import { Key } from "@/components/Key";
import { SoundsPanel } from "@/components/SoundsPanel";
import { ToolsPanel } from "@/components/ToolsPanel";
import { api, message, number, type Access, type Connection, type Settings, type Used } from "@/lib/api";

const METHODS: [Access["method"], string, string][] = [
  ["cli", "CLI ile", "Claude, ChatGPT veya OpenCode hesabınızla çalışır, anahtar istemez. Kurulumu adım adım gösterir."],
  ["api", "Tek API ile", "Bir adres ve bir anahtar. Bütün adımlar oradan çalışır, kullandıkça ücret öder."],
  ["coklu", "Çok yönlü", "Birden çok bağlantı. Adım başına seçer, sınır dolunca sıradakine geçer."],
  ["yerel", "Yerel", "Bu bilgisayardaki model. Metin dışarı gitmez, küçük modellerde kalite düşebilir."],
];
type Draft = Partial<Connection> & { name: string; protocol: string; address: string };

function Link({ c, reload }: { c: Connection; reload: (s?: Settings) => void }) {
  const [draft, setDraft] = useState(c);
  const [models, setModels] = useState<string[] | null>(null);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  async function act(work: () => Promise<string | void>) { setBusy(true); setNote(null); try { const text = await work(); if (text) setNote({ ok: true, text }); } catch (e) { setNote({ ok: false, text: message(e) }); } finally { setBusy(false); } }
  const patch = (p: Partial<Connection>) => setDraft({ ...draft, ...p });
  const put = () => api(`/connections/${c.id}`, { method: "PUT", json: { name: draft.name, method: c.method, protocol: c.protocol, address: draft.address, model: draft.model, limit_usd: draft.limit_usd, limit_tokens: draft.limit_tokens, price_in: draft.price_in, price_out: draft.price_out } });
  const cloud = c.method !== "cli" && /cloud$/i.test(draft.model) && /localhost|127\.0\.0\.1/.test(c.address);
  const list = () => act(async () => { const found = await api<string[]>(`/connections/${c.id}/models`); setModels(found); return found.length ? `${found.length} model bulundu: ${found.slice(0, 8).join(", ")}` : "Bu sunucuda model yok."; });
  const num = (v: string) => (v === "" ? null : Number(v));
  return (
    <div className="link">
      <div className="row"><div className="grow"><h3>{c.name}</h3><span className="small muted">{c.method === "cli" ? c.program ?? "Program bulunamadı" : c.address}. Bu ay {number(c.month_input + c.month_output)} belirteç{c.month_cost > 0 && `, ${number(Math.round(c.month_cost * 100) / 100)} dolar`}</span></div>
        <button type="button" disabled={busy} onClick={() => act(async () => { const u = await api<Used>(`/connections/${c.id}/test`, { method: "POST" }); return `Çalışıyor. ${u.model || "Model"} ${number(Math.round(u.seconds * 10) / 10)} saniyede yanıt verdi.`; })}>{busy ? "Bekleyin" : "Dene"}</button></div>
      {c.method === "api" && <Key name={`AI_KEY_${c.id}`} set={c.has_key} label="API anahtarı" onSaved={reload} />}
      <details open={c.method !== "cli" && !c.model} onToggle={(e) => { if (e.currentTarget.open && c.method !== "cli" && !models && !busy && (c.method !== "api" || c.has_key)) void list(); }}><summary className="small">Model ve sınırlar{c.model && `: ${c.model}`}</summary>
        <div className="row">
          <label className="grow">Model<input list={`m${c.id}`} value={draft.model} onChange={(e) => patch({ model: e.target.value })} placeholder={c.method === "cli" ? "Programın varsayılanı" : "Listeden seçin veya yazın"} /></label>
          <datalist id={`m${c.id}`}>{models?.map((m) => <option key={m} value={m} />)}</datalist>
          {(c.method !== "cli" || c.protocol === "opencode-cli") && <button type="button" disabled={busy} onClick={list}>Modelleri getir</button>}
        </div>
        <div className="row">
          {c.method === "api" && <label>Aylık sınır (dolar)<input type="number" min={0} step={0.5} value={draft.limit_usd ?? ""} onChange={(e) => patch({ limit_usd: num(e.target.value) })} /></label>}
          <label>Aylık sınır (belirteç)<input type="number" min={0} step={10000} value={draft.limit_tokens ?? ""} onChange={(e) => patch({ limit_tokens: num(e.target.value) })} /></label>
          {c.method === "api" && !c.priced && <><label>1 milyon giriş fiyatı<input type="number" min={0} step={0.01} value={draft.price_in ?? ""} onChange={(e) => patch({ price_in: num(e.target.value) })} /></label><label>1 milyon çıkış fiyatı<input type="number" min={0} step={0.01} value={draft.price_out ?? ""} onChange={(e) => patch({ price_out: num(e.target.value) })} /></label></>}
        </div>
        {cloud && <p className="small actions">Bu model buluttadır: metin bilgisayarınızdan çıkar.</p>}
        {c.protocol === "anthropic" && <p className="small muted actions">claude-opus-5-6 modeli, gönderilen metnin 30 gün saklanmasını gerektirir.</p>}
        <p className="actions"><button type="button" disabled={busy} onClick={() => act(async () => { await put(); reload(); return "Kaydedildi."; })}>Kaydet</button>
          <button type="button" className="quiet" disabled={busy} onClick={() => confirm(`“${c.name}” bağlantısı ve anahtarı silinsin mi?`) && act(async () => { await api(`/connections/${c.id}`, { method: "DELETE" }); reload(); })}>Bağlantıyı sil</button></p>
      </details>
      {note && <p className={note.ok ? "small" : "error"} role="status">{note.text}</p>}
    </div>
  );
}

export default function SettingsPage() {
  const [data, setData] = useState<Settings | null>(null);
  const [error, setError] = useState("");
  const [draft, setDraft] = useState<Draft | null>(null);
  const load = (s?: Settings) => { if (s) setData(s); else api<Settings>("/settings").then(setData, (e) => setError(message(e))); };
  useEffect(() => { load(); }, []);
  if (!data) return <div className="page narrow">{error ? <p className="error" role="alert">{error}</p> : <p className="muted">Ayarlar açılıyor</p>}</div>;

  const { access, connections } = data;
  async function set(patch: Partial<Access>) { setError(""); try { setData(await api<Settings>("/settings", { method: "PUT", json: { ...access, ...patch } })); } catch (e) { setError(message(e)); } }
  async function add(event: React.FormEvent) {
    event.preventDefault();
    if (!draft) return;
    const local = access.method === "yerel" || /^http:\/\/(localhost|127\.0\.0\.1)/.test(draft.address);
    try { await api("/connections", { method: "POST", json: { name: draft.name, method: local ? "yerel" : "api", protocol: draft.protocol, address: draft.address, model: draft.model ?? "" } }); setDraft(null); setError(""); load(); } catch (e) { setError(message(e)); }
  }
  const many = access.method === "coklu", cli = access.method === "cli", shown = connections.filter((c) => many || c.method === access.method);
  const current = shown.find((c) => c.id === access.single) ?? shown[0];
  const order = access.order.filter((i) => connections.some((c) => c.id === i));
  const move = (i: number, by: number) => { const next = [...order]; [next[i], next[i + by]] = [next[i + by], next[i]]; void set({ order: next }); };
  return (
    <div className="page narrow settings">
      <h1>Ayarlar</h1>
      {error && <p className="error" role="alert">{error}</p>}
      <section>
        <fieldset><legend>Senaryoyu ve diğer adımları hangi yapay zekâ hazırlasın?</legend>
          <div className="methods">{METHODS.map(([key, label, text]) => <label key={key}><input type="radio" name="yontem" checked={access.method === key} onChange={() => set({ method: key, order: key === "coklu" && !order.length ? connections.map((c) => c.id) : order })} />{label}<span className="small">{text}</span></label>)}</div>
        </fieldset>
        {many && <><h3>Deneme sırası</h3>
          <ol>{order.map((i, n) => <li key={i} className="row link"><span className="grow">{n + 1}. {connections.find((c) => c.id === i)?.name}</span><button type="button" className="quiet" disabled={n === 0} onClick={() => move(n, -1)}>Yukarı</button><button type="button" className="quiet" disabled={n === order.length - 1} onClick={() => move(n, 1)}>Aşağı</button><button type="button" className="quiet" onClick={() => set({ order: order.filter((x) => x !== i) })}>Çıkar</button></li>)}</ol>
          {connections.filter((c) => !order.includes(c.id)).map((c) => <button key={c.id} type="button" className="quiet" onClick={() => set({ order: [...order, c.id] })}>{c.name} ekle</button>)}
          <label className="check"><input type="checkbox" checked={access.paid_fallback} onChange={(e) => set({ paid_fallback: e.target.checked })} />Sınır dolunca ücretli API bağlantısına geçebilir</label></>}
        {!many && !cli && shown.length > 1 && <label>Kullanılacak bağlantı<select value={access.single ?? shown[0].id} onChange={(e) => set({ single: Number(e.target.value) })}>{shown.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}</select></label>}
        {!cli && shown.length === 0 && <p className="blank">Bu yöntem için bağlantı yok. Aşağıdan ekleyin.</p>}
        {cli ? <CliPanel chosen={current} onChosen={load}>{current && <Link key={`${current.id}-${current.model}-${current.limit_tokens}`} c={current} reload={load} />}</CliPanel>
          : shown.map((c) => <Link key={`${c.id}-${c.model}-${c.limit_usd}-${c.limit_tokens}`} c={c} reload={load} />)}
        {access.method !== "cli" && !draft && <p className="actions"><button type="button" onClick={() => setDraft(access.method === "yerel" ? { name: "Yerel sunucu", protocol: "openai", address: "http://127.0.0.1:1234/v1" } : { ...data.presets[0] })}>Bağlantı ekle</button></p>}
        {draft && <form className="panel" onSubmit={add}>
          {access.method !== "yerel" && <label>Hazır adresler<select value={draft.name} onChange={(e) => setDraft({ ...data.presets.find((p) => p.name === e.target.value)! })}>{data.presets.map((p) => <option key={p.name}>{p.name}</option>)}{!data.presets.some((p) => p.name === draft.name) && <option>{draft.name}</option>}</select></label>}
          <label>Ad<input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} required maxLength={80} /></label>
          <label>Adres<input value={draft.address} onChange={(e) => setDraft({ ...draft, address: e.target.value })} required placeholder="https://" /></label>
          <p className="actions"><button className="primary">Ekle</button><button type="button" className="quiet" onClick={() => setDraft(null)}>Vazgeç</button></p>
          <p className="small muted">Anahtarı bağlantıyı ekledikten sonra girersiniz. Anahtarlar yalnız bu bilgisayardaki <code>.env</code> dosyasında durur.</p>
        </form>}
      </section>
      <section id="araclar"><h2>Üretim araçları</h2><ToolsPanel tools={data.tools} onSaved={setData} /></section>
      <section id="kodlama"><h2>Video kodlama</h2>
        <label className="check"><input type="checkbox" checked={data.encoding.auto} onChange={async (e) => { setError(""); try { setData(await api<Settings>("/settings/encoding", { method: "POST", json: { auto: e.target.checked } })); } catch (x) { setError(message(x)); } }} />Ekran kartı uygunsa videoyu onunla kodla</label>
        <p className="small muted">{!data.encoding.auto ? "Kapalı: videolar işlemciyle kodlanır." : data.encoding.card ? `${data.encoding.card} bulundu, videolar onunla kodlanır.` : "Kullanılabilir ekran kartı bulunamadı, videolar işlemciyle kodlanır."} {data.encoding.note}</p>
      </section>
      <section id="hiz"><h2>Animasyon hızı</h2>
        <label>Aynı anda kodlanacak film sayısı<select value={data.films} onChange={async (e) => { setError(""); try { setData(await api<Settings>("/settings/films", { method: "POST", json: { films: Number(e.target.value) } })); } catch (x) { setError(message(x)); } }}>{[1, 2, 3, 4].map((n) => <option key={n} value={n}>{n} film</option>)}</select></label>
        <p className="small muted">Her filmi ayrı bir yapay zekâ çağrısı yazar. Sayı arttıkça birden çok film daha erken biter, ama kullanım sınırınız da daha çabuk dolar. Çizim her zaman tek tek yapılır. Süren filmler etkilenmez.</p></section>
      <section id="indirme"><h2>Doğa videoları</h2>
        <label className="check"><input type="checkbox" checked={data.auto_download} onChange={async (e) => { setError(""); try { setData(await api<Settings>("/settings/downloads", { method: "POST", json: { auto: e.target.checked } })); } catch (x) { setError(message(x)); } }} />Doğa videolarını benim için otomatik indir</label>
        <p className="small muted">{data.auto_download ? "Açık: stüdyo bulduğu videoları sormadan indirir." : "Kapalı: stüdyo bulduğu videoları önce gösterir, siz izin verince indirir."}</p>
        <Key name="WIKIMEDIA_CONTACT" word="İletişim" set={data.stock.some((p) => p.id === "commons" && p.ready)} label="Wikimedia için iletişim bilgisi" onSaved={setData} />
        <p className="small muted">E-posta veya web adresi yazın. Wikimedia ücretsizdir ve üyelik istemez, ama otomatik indiren herkesin ulaşılabilir bir adres vermesini şart koşar. Bilgi yalnız bu bilgisayarda durur ve yalnız Wikimedia&apos;ya gönderilir.</p>
        <details><summary>Nasıl çalışır?</summary><ol className="small">
          <li>Yapay zekâ her sahnenin sözüne bakar ve aranacak doğa kelimelerini yazar.</li>
          <li>Stüdyo bu kelimeleri {data.stock.filter((p) => p.ready).map((p) => p.name).join(", ")} sitelerinde arar. Sitelere arama kelimeleri, Wikimedia&apos;ya ayrıca iletişim bilginiz gider.</li>
          <li>Yapay zekâ listeden söze uygun videoları seçer. Yalnız ücretsiz kullanım izni olan kaynaklara bakılır.</li>
          <li>Seçilenler bu bilgisayara iner. Hangi video, hangi siteden, hangi lisansla geldi: üretimin Görüntü adımında ve Görseller sayfasında yazar.</li>
        </ol></details></section>
      <section><h2>Stok video anahtarları</h2><p className="muted">İsteğe bağlıdır. Bu ücretsiz anahtarlar daha çok ve daha iyi video bulunmasını sağlar. Sitedeki hesabınızdan alınır.</p>
        {data.stock.filter((p) => p.env && p.id !== "commons").map((p) => <div key={p.id} className="link"><h3>{p.name} <a className="small" href={p.home} target="_blank" rel="noreferrer">Sitesi</a></h3><Key name={p.env!} set={p.ready} label="Anahtar" onSaved={setData} /></div>)}</section>
      <section id="blender"><h2>3B sahneler ve Blender</h2><BlenderPanel /></section>
      <section id="sesler"><h2>Sesler</h2><SoundsPanel /></section>
    </div>
  );
}
