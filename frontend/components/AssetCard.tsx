"use client";
import { useState } from "react";
import { api, clock, message, type Asset, type Folder } from "@/lib/api";

type Props = { item: Asset; folders: Folder[]; marked: boolean; onMark: () => void; onDrag: (e: React.DragEvent) => void; onSaved: (asset: Asset) => void; onRemove: () => void };

/** Kitaplıktaki bir dosya: seçme, sürükleme, bilgilerini düzeltme. */
export function AssetCard({ item, folders, marked, onMark, onDrag, onSaved, onRemove }: Props) {
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const mine = item.provider === "upload";

  async function save(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault(); setBusy(true); setError("");
    const form = new FormData(event.currentTarget), value = (name: string, old: string) => String(form.get(name) ?? old);
    const to = Number(form.get("folder")) || null;
    try {
      let saved = await api<Asset>(`/assets/${item.id}`, { method: "PUT", json: { title: value("title", item.title), credit: value("credit", item.credit), license: value("license", item.license), page_url: value("page_url", item.page_url) } });
      if (to !== item.folder_id) { await api("/assets/folder", { method: "POST", json: { ids: [item.id], folder_id: to } }); saved = { ...saved, folder_id: to }; }
      onSaved(saved); setEditing(false);
    } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }

  return (
    <li className={marked ? "card marked" : "card"} draggable={!editing} onDragStart={onDrag}>
      <div className="face">
        {item.kind === "audio" ? <audio controls preload="none" src={`/api/assets/${item.id}/file`} /> : <img src={`/api/assets/${item.id}/thumb`} alt="" loading="lazy" draggable={false} />}
        <label className="mark"><input type="checkbox" checked={marked} onChange={onMark} aria-label={`Seç: ${item.title}`} /></label>
        {item.duration !== null && item.kind === "video" && <span className="length">{clock(item.duration)}</span>}
      </div>
      {editing ? (
        <form onSubmit={save}>
          <label>Ad<input name="title" defaultValue={item.title} maxLength={300} required autoFocus /></label>
          {folders.length > 0 && <label>Klasör<select name="folder" defaultValue={item.folder_id ?? ""}><option value="">Klasörsüz</option>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>}
          {mine && <><label>Kaynak veya üretici<input name="credit" defaultValue={item.credit} required /></label>
            <label>Lisans<input name="license" defaultValue={item.license} required /></label>
            <label>Kaynak adresi<input name="page_url" type="url" defaultValue={item.page_url} placeholder="https://" /></label></>}
          {error && <p className="error" role="alert">{error}</p>}
          <button disabled={busy}>Kaydet</button> <button type="button" className="quiet" onClick={() => { setEditing(false); setError(""); }}>Vazgeç</button>
        </form>
      ) : (
        <>
          <strong>{item.title}</strong>
          <span className="small muted">{item.credit}, {item.license}</span>
          <span className="small tools">{item.page_url && <a href={item.page_url} target="_blank" rel="noreferrer" draggable={false}>Kaynak</a>}<button type="button" className="quiet" onClick={() => setEditing(true)}>Düzenle</button><button type="button" className="quiet" onClick={onRemove}>Sil</button></span>
        </>
      )}
    </li>
  );
}
