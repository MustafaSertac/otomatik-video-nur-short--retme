"use client";
import { useEffect, useState } from "react";
import { Sites } from "@/components/Sites";
import { api, message, type Asset } from "@/lib/api";

export default function Library() {
  const [items, setItems] = useState<Asset[] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => { api<Asset[]>("/assets").then(setItems, (e) => setError(message(e))); }, []);

  async function remove(item: Asset) {
    if (!confirm(`“${item.title}” kitaplıktan ve diskten silinsin mi?`)) return;
    try {
      await api(`/assets/${item.id}`, { method: "DELETE" });
      setItems((now) => now?.filter((i) => i.id !== item.id) ?? null); setError("");
    } catch (e) { setError(message(e)); }
  }

  return (
    <div className="page">
      <h1>Görüntülerim</h1>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="library">
        <section>
          {items?.length === 0 && <p className="blank">Kitaplık boş. Kendi dosyanızı ekleyin veya proje ekranında stok video arayın.</p>}
          <ul className="grid wide">
            {items?.map((item) => (
              <li key={item.id} className="card">
                {item.kind === "audio" ? <audio controls preload="none" src={`/api/assets/${item.id}/file`} /> : <img src={`/api/assets/${item.id}/thumb`} alt="" loading="lazy" />}
                <strong>{item.title}</strong>
                <span className="small muted">{item.credit}, {item.license}</span>
                <span className="small">{item.page_url && <a href={item.page_url} target="_blank" rel="noreferrer">Kaynak</a>} <button type="button" className="quiet" onClick={() => remove(item)}>Sil</button></span>
              </li>
            ))}
          </ul>
        </section>
        <aside className="panel"><h2>Dosya ekle</h2><Sites onDone={(a) => setItems((now) => [a, ...(now ?? [])])} /></aside>
      </div>
    </div>
  );
}
