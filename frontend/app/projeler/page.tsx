"use client";
import Link from "next/link";
import { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { Again, type Mode } from "@/components/Again";
import { api, clock, message, type ProjectRow } from "@/lib/api";

type Shared = { file: string; title?: string; duration?: number; project_id?: number | null; error?: string };

export default function Projects() {
  const router = useRouter();
  const [rows, setRows] = useState<ProjectRow[] | null>(null);
  const [shared, setShared] = useState<Shared[]>([]);
  const [open, setOpen] = useState<{ id: number; what: "izle" | Mode } | null>(null);
  const [error, setError] = useState("");
  useEffect(() => { api<ProjectRow[]>("/projects").then(setRows, (e) => setError(message(e))); api<Shared[]>("/shared").then(setShared, () => undefined); }, []);

  async function load(file: string) {
    try {
      const made = await api<{ id: number; missing_assets: number }>(`/shared/${encodeURIComponent(file)}`, { method: "POST" });
      router.push(`/projeler/${made.id}`);
    } catch (e) { setError(message(e)); }
  }

  const is = (id: number, what: "izle" | Mode) => open?.id === id && open.what === what;
  const toggle = (id: number, what: "izle" | Mode) => setOpen(is(id, what) ? null : { id, what });
  /** Elle hazırlanan projede sahneler değişmediği için yalnız video yeniden üretilir. */
  async function again(row: ProjectRow) {
    try { await api(`/projects/${row.id}/render`, { method: "POST" }); router.push(`/projeler/${row.id}`); } catch (e) { setError(message(e)); }
  }

  async function remove(row: ProjectRow) {
    if (!confirm(`“${row.title}” silinsin mi? Üretilmiş MP4 dosyaları diskte kalır.`)) return;
    try {
      await api(`/projects/${row.id}`, { method: "DELETE" });
      setRows((now) => now?.filter((r) => r.id !== row.id) ?? null);
    } catch (e) { setError(message(e)); }
  }

  return (
    <div className="page narrow">
      <h1>Videolarım</h1>
      {error && <p className="error" role="alert">{error}</p>}
      {rows?.length === 0 && <p className="blank">Henüz video yok. <Link href="/">Bir konu yazın</Link> veya <Link href="/arsiv">arşivden bir söz seçin</Link>.</p>}
      <ul className="list films">
        {rows?.map((row) => (
          <li key={row.id}>
            <Link href={`/projeler/${row.id}`}>
              {row.film ? <img src={`/api/outputs/${encodeURIComponent(row.film.file)}/thumb`} alt="" loading="lazy" /> : <span className="none" />}
              <span><strong>{row.title}</strong><span className="muted small">{row.recording_title}, {clock(row.duration)}{row.film ? "" : ", henüz video yok"}</span></span>
            </Link>
            {row.film && <><button type="button" onClick={() => toggle(row.id, "izle")} aria-expanded={is(row.id, "izle")}>{is(row.id, "izle") ? "Kapat" : "İzle"}</button>
              <a className="button" href={`/api/outputs/${encodeURIComponent(row.film.file)}?download=true`} aria-label={`${row.title} videosunu indir`}>İndir</a>
              {row.run_id ? <><button type="button" onClick={() => toggle(row.id, "revize")} aria-expanded={is(row.id, "revize")}>Revize et</button><button type="button" onClick={() => toggle(row.id, "yeni")} aria-expanded={is(row.id, "yeni")}>Yeniden üret</button></>
                : <><Link className="button" href={`/projeler/${row.id}`}>Revize et</Link><button type="button" onClick={() => again(row)}>Yeniden üret</button></>}</>}
            <button type="button" className="quiet" onClick={() => remove(row)} aria-label={`${row.title} projesini sil`}>Sil</button>
            {row.film && is(row.id, "izle") && <video controls autoPlay src={`/api/outputs/${encodeURIComponent(row.film.file)}`} />}
            {row.run_id && open?.id === row.id && open.what !== "izle" && <Again key={open.what} runId={row.run_id} mode={open.what} onStart={(r) => router.push(`/akislar/${r.id}`)} onClose={() => setOpen(null)} />}
          </li>
        ))}
      </ul>
      {shared.some((s) => !s.project_id) && (
        <section className="block">
          <h2>Depodaki projeler</h2>
          <ul className="list">{shared.filter((s) => !s.project_id).map((s) => (
            <li key={s.file}><p style={{ margin: ".8rem 0" }}><strong>{s.title ?? s.file}</strong> <span className="muted small">{s.error ?? clock(s.duration ?? 0)}</span></p>{!s.error && <button type="button" onClick={() => load(s.file)}>Bu bilgisayara al</button>}</li>
          ))}</ul>
        </section>
      )}
    </div>
  );
}
