"use client";
import { useEffect, useState } from "react";
import { Sites } from "@/components/Sites";
import { api, message, watch, type Asset, type Folder, type Job, type Provider, type StockItem } from "@/lib/api";
import { pick, type Place } from "@/lib/library";

type Props = { assets: Asset[]; selected: number | null; onPick: (id: number | null) => void; onAdded: (id: number) => Promise<void> };

export function MediaPicker({ assets, selected, onPick, onAdded }: Props) {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [tab, setTab] = useState("library");
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<StockItem[] | null>(null);
  const [page, setPage] = useState(1);
  const [busy, setBusy] = useState(false);
  const [job, setJob] = useState<{ key: string; job: Job } | null>(null);
  const [error, setError] = useState("");
  const [folders, setFolders] = useState<Folder[]>([]);
  const [place, setPlace] = useState<Place>("hepsi");
  const [name, setName] = useState("");
  useEffect(() => { api<Folder[]>("/folders").then(setFolders, (e) => setError(message(e))); }, []);
  useEffect(() => { api<{ providers: Provider[] }>("/status").then((s) => setProviders(s.providers), (e) => setError(message(e))); }, []);
  const provider = providers.find((p) => p.id === tab);

  async function find(next: number) {
    setBusy(true); setError("");
    try {
      const found = await api<StockItem[]>(`/stock?provider=${tab}&q=${encodeURIComponent(query)}&page=${next}`);
      setItems((now) => (next === 1 ? found : [...(now ?? []), ...found])); setPage(next);
    } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }

  async function take(item: StockItem) {
    if (item.asset_id) { onPick(item.asset_id); return; }
    setError("");
    try {
      const start = await api<Job<{ asset_id: number }>>("/stock", { method: "POST", json: { provider: item.provider, provider_id: item.provider_id } });
      const done = await watch(start, (j) => setJob({ key: item.provider_id, job: j }));
      if (done.status !== "done" || !done.result) throw new Error(done.message);
      const id = done.result.asset_id;
      setItems((now) => now?.map((i) => (i.provider_id === item.provider_id && i.provider === item.provider ? { ...i, asset_id: id } : i)) ?? null);
      await onAdded(id);
    } catch (e) { setError(message(e)); } finally { setJob(null); }
  }

  function open(id: string) { setTab(id); setItems(null); setError(""); }
  const visual = assets.filter((a) => a.kind !== "audio");
  const shown = pick(visual, { place, query: name, kind: "", origin: "", order: "yeni" });
  return (
    <div className="picker">
      <div className="tabs" role="group" aria-label="Görüntü kaynağı">
        <button type="button" aria-pressed={tab === "library"} onClick={() => open("library")}>Kitaplık</button>
        {providers.map((p) => <button key={p.id} type="button" aria-pressed={tab === p.id} onClick={() => open(p.id)}>{p.name}</button>)}
        <button type="button" aria-pressed={tab === "site"} onClick={() => open("site")}>Siteden kendim indireyim</button>
      </div>
      {tab === "site" && <Sites query={query} folders={folders} onDone={(a) => void onAdded(a.id)} />}
      {error && <p className="error" role="alert">{error}</p>}
      {tab === "library" && visual.length > 0 && (
        <div className="row">
          {folders.length > 0 && <label>Klasör<select value={place} onChange={(e) => setPlace(["hepsi", "yok"].includes(e.target.value) ? (e.target.value as Place) : Number(e.target.value))}>
            <option value="hepsi">Tüm dosyalar</option><option value="yok">Klasörsüz</option>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>}
          <label>Kitaplıkta ara<input type="search" value={name} onChange={(e) => setName(e.target.value)} placeholder="Dosya adı" /></label>
        </div>
      )}
      {tab === "library" && (
        <ul className="grid">
          <li><button type="button" className="tile plain" aria-pressed={selected === null} onClick={() => onPick(null)}>Düz zemin</button></li>
          {shown.map((a) => (
            <li key={a.id}><button type="button" className="tile" aria-pressed={selected === a.id} onClick={() => onPick(a.id)} title={a.title}>
              <img src={`/api/assets/${a.id}/thumb`} alt={a.title} loading="lazy" /></button></li>
          ))}
        </ul>
      )}
      {provider && !provider.ready && provider.id === "commons" && <p className="blank">Wikimedia için bir kez <a href="/ayarlar#indirme">Ayarlar</a> sayfasına iletişim bilginizi yazın.</p>}
      {provider && !provider.ready && provider.id !== "commons" && (
        <p className="blank">{provider.name} araması için ücretsiz API anahtarı gerekir. <a href={provider.home} target="_blank" rel="noreferrer">Hesabınızdan</a> aldığınız anahtarı <a href="/ayarlar">Ayarlar</a> sayfasına girin.</p>
      )}
      {provider?.ready && (
        <>
          <form className="row" onSubmit={(e) => { e.preventDefault(); void find(1); }}>
            <label className="grow">Arama<input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={tab === "met" ? "calligraphy" : tab === "nasa" ? "stars" : tab === "commons" ? "şelale, orman, yağmur, deniz" : "yağmur"} required /></label>
            <button disabled={busy}>{busy ? "Aranıyor" : "Ara"}</button>
          </form>
          {items?.length === 0 && <p className="blank">Sonuç yok. İngilizce bir kelimeyle deneyin.</p>}
          <ul className="grid">
            {items?.map((item) => {
              const loading = job?.key === item.provider_id ? job.job : null;
              return (
                <li key={item.provider_id}>
                  <button type="button" className="tile" aria-pressed={item.asset_id !== null && item.asset_id === selected} disabled={job !== null} onClick={() => take(item)} title={item.title}>
                    {item.thumb ? <img src={item.thumb} alt={item.title} loading="lazy" referrerPolicy="no-referrer" /> : item.title}
                    {loading && <span className="over">{loading.message}</span>}
                  </button>
                  <a className="small" href={item.page_url} target="_blank" rel="noreferrer">{item.author || provider.name}</a>
                </li>
              );
            })}
          </ul>
          {items && items.length > 0 && <p className="small muted">Görüntüler: <a href={provider.home} target="_blank" rel="noreferrer">{provider.name}</a>. Seçtiğiniz dosya bilgisayarınıza indirilir. <button type="button" className="quiet" disabled={busy} onClick={() => find(page + 1)}>Daha fazla göster</button></p>}
        </>
      )}
    </div>
  );
}
