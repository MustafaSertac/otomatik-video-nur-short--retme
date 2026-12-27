"use client";
import { useCallback, useEffect, useState } from "react";
import { Progress } from "@/components/Progress";
import { api, message, number, size, type Book, type Sounds } from "@/lib/api";

const NAMES: Record<string, string> = { sohbet: "Sohbetler", kitap: "Kitap okumaları" };

export function SoundsPanel() {
  const [data, setData] = useState<Sounds | null>(null);
  const [books, setBooks] = useState<Book[]>([]);
  const [book, setBook] = useState("");
  const [error, setError] = useState("");
  const refresh = useCallback(() => api<Sounds>("/audio").then(setData, (e) => setError(message(e))), []);
  useEffect(() => {
    void refresh(); api<Book[]>("/books").then(setBooks, () => undefined);
    const timer = setInterval(() => { if (!document.hidden) void refresh(); }, 3000);
    return () => clearInterval(timer);
  }, [refresh]);
  async function send(method: string, json: unknown) { setError(""); try { await api("/audio", { method, json }); await refresh(); } catch (e) { setError(message(e)); } }
  const running = data?.jobs.filter((j) => j.status === "queued" || j.status === "running") ?? [];
  return (
    <>
      <p>Metin araması ses olmadan da çalışır. Bir kaydı dinlediğinizde veya video ürettiğinizde sesi kendisi iner.</p>
      {error && <p className="error" role="alert">{error}</p>}
      {data?.groups.map((g) => (
        <div key={g.source} className="link row">
          <div className="grow"><h3>{NAMES[g.source] ?? g.source}</h3><span className="small muted">{number(g.ready)} / {number(g.total)} kaydın sesi bu bilgisayarda{g.untold > 0 && `. ${number(g.untold)} kaydın metni iniyor`}</span></div>
          {g.ready < g.total && <button type="button" disabled={running.some((j) => j.kind === "ses-toplu")} onClick={() => send("POST", { source: g.source })}>Kalanı indir ({size(g.missing_bytes)})</button>}
          {g.ready > 0 && <button type="button" className="quiet" onClick={() => confirm(`${NAMES[g.source]} sesleri bu bilgisayardan silinsin mi? ${number(g.ready)} dosya silinir. Kaynağında durdukça yeniden indirilebilir.`) && send("DELETE", { source: g.source })}>Bu bilgisayardan sil</button>}
        </div>
      ))}
      <div className="link row">
        <label className="grow">Tek kitabın sesi<select value={book} onChange={(e) => setBook(e.target.value)}><option value="">Kitap seçin</option>{books.filter((b) => b.recordings).map((b) => <option key={b.uid} value={b.uid}>{b.name}</option>)}</select></label>
        <button type="button" disabled={!book} onClick={() => send("POST", { source: "kitap", book })}>İndir</button>
      </div>
      {data?.jobs.map((j) => j.status === "failed" ? <p key={j.id} className="error">{j.message}</p> : <Progress key={j.id} job={j} onCancel={() => api(`/jobs/${j.id}/cancel`, { method: "POST" }).then(refresh, (e) => setError(message(e)))} />)}
      {data && <p className="small muted">Klasör: <code>{data.folder}</code>, boş alan {size(data.free)}</p>}
    </>
  );
}
