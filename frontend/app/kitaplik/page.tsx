"use client";
import { useEffect, useState } from "react";
import { AssetCard } from "@/components/AssetCard";
import { Sites } from "@/components/Sites";
import { api, message, number, type Asset, type Folder } from "@/lib/api";
import { inside, KINDS, ORDERS, ORIGINS, pick, type Order, type Place } from "@/lib/library";

const CARD = "application/x-kitaplik", ORDER = "kitaplik-sira", STEP = 120;

export default function Library() {
  const [items, setItems] = useState<Asset[] | null>(null);
  const [folders, setFolders] = useState<Folder[]>([]);
  const [place, setPlace] = useState<Place>("hepsi");
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("");
  const [origin, setOrigin] = useState("");
  const [order, setOrder] = useState<Order>("yeni");
  const [limit, setLimit] = useState(STEP);
  const [marked, setMarked] = useState<Set<number>>(new Set());
  const [adding, setAdding] = useState(false);
  const [dropped, setDropped] = useState<File[]>([]);
  const [over, setOver] = useState<Place | null>(null);
  const [naming, setNaming] = useState<"yeni" | "ad" | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    Promise.all([api<Asset[]>("/assets"), api<Folder[]>("/folders")]).then(([a, f]) => { setItems(a); setFolders(f); }, (e) => setError(message(e)));
    const saved = localStorage.getItem(ORDER);
    if (ORDERS.some(([id]) => id === saved)) setOrder(saved as Order);
  }, []);

  const all = items ?? [];
  const found = pick(all, { place, query, kind, origin, order });
  // Yalnız ekranda görünen dosyalar işlenir; süzgeç değişince gizlenen seçim etkilenmez.
  const visible = found.slice(0, limit), chosen = visible.filter((a) => marked.has(a.id));
  const folder = folders.find((f) => f.id === place);

  function go(to: Place) { setPlace(to); setMarked(new Set()); setLimit(STEP); setNaming(null); }
  async function attempt(work: () => Promise<void>) {
    setBusy(true); setError("");
    try { await work(); } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }

  const move = (ids: number[], to: number | null) => attempt(async () => {
    await api("/assets/folder", { method: "POST", json: { ids, folder_id: to } });
    setItems((now) => now?.map((a) => (ids.includes(a.id) ? { ...a, folder_id: to } : a)) ?? null);
    setMarked(new Set());
  });

  const remove = (list: Asset[]) => {
    if (!confirm(list.length === 1 ? `“${list[0].title}” kitaplıktan ve diskten silinsin mi?` : `${list.length} dosya kitaplıktan ve diskten silinsin mi?`)) return;
    void attempt(async () => {
      const gone: number[] = [], faults: string[] = [];
      for (const a of list) {
        try { await api(`/assets/${a.id}`, { method: "DELETE" }); gone.push(a.id); } catch (e) { faults.push(`“${a.title}” silinemedi. ${message(e)}`); }
      }
      setItems((now) => now?.filter((a) => !gone.includes(a.id)) ?? null);
      setMarked((now) => new Set([...now].filter((id) => !gone.includes(id))));
      if (faults.length) throw new Error(faults.join("\n"));
    });
  };

  const sorted = (list: Folder[]) => list.sort((a, b) => a.name.localeCompare(b.name, "tr"));
  function name(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = String(new FormData(event.currentTarget).get("name"));
    void attempt(async () => {
      if (naming === "ad" && folder) {
        const saved = await api<Folder>(`/folders/${folder.id}`, { method: "PUT", json: { name: text } });
        setFolders((now) => sorted(now.map((f) => (f.id === saved.id ? saved : f)))); setNaming(null);
      } else {
        const saved = await api<Folder>("/folders", { method: "POST", json: { name: text } });
        setFolders((now) => sorted([...now, saved])); setNaming(null);
      }
    });
  }
  function removeFolder(f: Folder) {
    if (!confirm(`“${f.name}” klasörü kaldırılsın mı? İçindeki dosyalar silinmez, klasörsüz kalır.`)) return;
    void attempt(async () => {
      await api(`/folders/${f.id}`, { method: "DELETE" });
      setFolders((now) => now.filter((x) => x.id !== f.id));
      setItems((now) => now?.map((a) => (a.folder_id === f.id ? { ...a, folder_id: null } : a)) ?? null);
      go("hepsi");
    });
  }

  const nameForm = (value: string, label: string) => (
    <form className="row naming" onSubmit={name}>
      <label className="grow">Klasör adı<input name="name" defaultValue={value} maxLength={60} placeholder="Örneğin Yağmur" required autoFocus /></label>
      <button disabled={busy}>{label}</button><button type="button" className="quiet" onClick={() => setNaming(null)}>Vazgeç</button>
    </form>
  );

  /** Kartlar klasör adının üzerine bırakılabilir. */
  const spot = (to: Place, label: string) => (
    <li key={to}>
      <button type="button" aria-pressed={place === to} className={over === to ? "over-here" : undefined} onClick={() => go(to)}
        onDragOver={(e) => { if (to !== "hepsi" && e.dataTransfer.types.includes(CARD)) { e.preventDefault(); setOver(to); } }}
        onDragLeave={() => setOver(null)}
        onDrop={(e) => { const ids = e.dataTransfer.getData(CARD); setOver(null); if (to !== "hepsi" && ids) { e.preventDefault(); void move(JSON.parse(ids) as number[], to === "yok" ? null : to); } }}>
        <span>{label}</span><span className="muted">{number(all.filter((a) => inside(a, to)).length)}</span>
      </button>
    </li>
  );

  return (
    <div className="page" onDragOver={(e) => { if (e.dataTransfer.types.includes("Files")) e.preventDefault(); }}
      onDrop={(e) => { if (e.defaultPrevented || !e.dataTransfer.files.length) return; e.preventDefault(); setDropped([...e.dataTransfer.files]); setAdding(true); }}>
      <div className="titlebar shelf"><h1>Görüntülerim</h1><button type="button" className={adding ? undefined : "primary"} aria-expanded={adding} onClick={() => { setAdding(!adding); setDropped([]); }}>{adding ? "Kapat" : "Dosya ekle"}</button></div>
      {error && <p className="error lines" role="alert">{error}</p>}
      {adding && <section className="panel adding" aria-label="Dosya ekle"><Sites many folders={folders} folder={folder?.id ?? null} dropped={dropped} onDone={(a) => setItems((now) => [a, ...(now ?? [])])} /></section>}
      <div className="library">
        <nav className="folders" aria-label="Klasörler">
          <ul>{spot("hepsi", "Tüm dosyalar")}{folders.length > 0 && spot("yok", "Klasörsüz")}{folders.map((f) => spot(f.id, f.name))}</ul>
          {naming === "yeni" ? nameForm("", "Oluştur") : <button type="button" className="quiet" onClick={() => setNaming("yeni")}>+ Yeni klasör</button>}
        </nav>
        <section>
          {folder && (naming === "ad" ? nameForm(folder.name, "Kaydet") : (
            <div className="row head"><h2>{folder.name}</h2><button type="button" className="quiet" onClick={() => setNaming("ad")}>Adını değiştir</button><button type="button" className="quiet" disabled={busy} onClick={() => removeFolder(folder)}>Klasörü kaldır</button></div>
          ))}
          {all.length > 0 && (
            <div className="row filter">
              <label className="grow">Ara<input type="search" value={query} onChange={(e) => { setQuery(e.target.value); setLimit(STEP); }} placeholder="Dosya adı veya kaynak" /></label>
              <label>Tür<select value={kind} onChange={(e) => setKind(e.target.value)}><option value="">Hepsi</option>{KINDS.map(([id, text]) => <option key={id} value={id}>{text}</option>)}</select></label>
              <label>Nereden geldi<select value={origin} onChange={(e) => setOrigin(e.target.value)}><option value="">Hepsi</option>{ORIGINS.map(([id, text]) => <option key={id} value={id}>{text}</option>)}</select></label>
              <label>Sırala<select value={order} onChange={(e) => { setOrder(e.target.value as Order); localStorage.setItem(ORDER, e.target.value); }}>{ORDERS.map(([id, text]) => <option key={id} value={id}>{text}</option>)}</select></label>
            </div>
          )}
          {items && !found.length && <p className="blank">{!all.length ? "Kitaplık boş. “Dosya ekle” ile kendi dosyalarınızı ekleyin veya dosyaları bu sayfaya sürükleyin."
            : query || kind || origin ? "Aramaya uyan dosya yok." : "Bu klasör boş. Dosyaları seçip buraya taşıyın veya klasörün adına sürükleyin."}</p>}
          <ul className="grid wide">
            {visible.map((item) => (
              <AssetCard key={item.id} item={item} folders={folders} marked={marked.has(item.id)}
                onMark={() => setMarked((now) => { const next = new Set(now); if (!next.delete(item.id)) next.add(item.id); return next; })}
                onDrag={(e) => { const ids = marked.has(item.id) ? chosen.map((a) => a.id) : [item.id]; e.dataTransfer.setData(CARD, JSON.stringify(ids)); e.dataTransfer.effectAllowed = "move"; }}
                onSaved={(saved) => setItems((now) => now?.map((a) => (a.id === saved.id ? saved : a)) ?? null)} onRemove={() => remove([item])} />
            ))}
          </ul>
          {found.length > limit && <p className="actions"><button type="button" onClick={() => setLimit(limit + STEP)}>Daha fazla göster ({number(found.length - limit)})</button></p>}
          {chosen.length > 0 && (
            <div className="decide actions" role="group" aria-label="Seçilen dosyalar">
              <strong>{number(chosen.length)} dosya seçildi</strong>
              {chosen.length < visible.length && <button type="button" className="quiet" onClick={() => setMarked(new Set(visible.map((a) => a.id)))}>Görünenlerin hepsini seç</button>}
              <select aria-label="Klasöre taşı" value="" disabled={busy} onChange={(e) => void move(chosen.map((a) => a.id), e.target.value === "yok" ? null : Number(e.target.value))}>
                <option value="" disabled>Klasöre taşı</option><option value="yok">Klasörsüz</option>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
              </select>
              <button type="button" disabled={busy} onClick={() => remove(chosen)}>Sil</button>
              <button type="button" className="quiet" onClick={() => setMarked(new Set())}>Seçimi bırak</button>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
