"use client";
import { useState } from "react";
import { api, message } from "@/lib/api";

type Preview = { file: string; exists: boolean; notes: string[]; content: string };

/** Projeyi herkese açık depoya kaydetmeden önce ne yazılacağını gösterir. */
export function Share({ id }: { id: number }) {
  const [view, setView] = useState<Preview | null>(null);
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  async function act(work: () => Promise<void>) { setError(""); try { await work(); } catch (e) { setError(message(e)); } }
  return (
    <details className="panel" onToggle={(e) => { if (e.currentTarget.open) { setText(""); void act(async () => setView(await api<Preview>(`/projects/${id}/share`))); } }}>
      <summary>Projeyi depoya kaydet</summary>
      <p>Projeyi başka bilgisayarda da açabilmek için depo klasörüne yazar. Depo herkese açık olduğu için aşağıdaki içerik de açık olur. Git işlemi yapılmaz.</p>
      {error && <p className="error" role="alert">{error}</p>}
      {view && <><ul className="small">{view.notes.map((n) => <li key={n}>{n}</li>)}</ul><textarea readOnly rows={10} aria-label="Yazılacak içerik" value={view.content} /><p className="actions"><button type="button" onClick={() => act(async () => { const r = await api<{ file: string }>(`/projects/${id}/share`, { method: "POST" }); setText(`Yazıldı: ${r.file}`); })}>{view.exists ? "Depodaki dosyayı yenile" : "Depoya kaydet"}</button> {text && <span role="status">{text}</span>}</p></>}
    </details>
  );
}
