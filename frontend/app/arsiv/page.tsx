"use client";
import { useCallback, useEffect, useState } from "react";
import { Marked } from "@/components/Marked";
import { Progress } from "@/components/Progress";
import { api, active, clock, message, number, watch, type Book, type Hit, type ImportResult, type Job, type Status } from "@/lib/api";
import { useClip } from "@/lib/clip";

const PAGE = 30;

export default function Archive() {
  const [status, setStatus] = useState<Status | null>(null);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");
  const [folder, setFolder] = useState("");
  const [job, setJob] = useState<Job<ImportResult> | null>(null);
  const [books, setBooks] = useState<Book[]>([]);
  const [scope, setScope] = useState("");
  const [sound, setSound] = useState<{ recording: number; text: string } | null>(null);
  const { audio, playing, busy, listen, makeClip, stopped } = useClip(setError);

  const refresh = useCallback(() => api<Status>("/status").then(setStatus, (e) => setError(message(e))), []);
  useEffect(() => { void refresh(); api<Book[]>("/books").then(setBooks, () => undefined); }, [refresh]);

  const address = `/search?q=${encodeURIComponent(query.trim())}&limit=${PAGE}${scope && `&${scope}`}`;

  useEffect(() => {
    const q = query.trim();
    const stop = new AbortController();
    const timer = setTimeout(async () => {
      if (q.length < 2) { setHits(null); return; }
      try {
        const found = await api<Hit[]>(address, { signal: stop.signal });
        setHits(found); setMore(found.length === PAGE); setError("");
      } catch (e) { if (!stop.signal.aborted) setError(message(e)); }
    }, 160);
    return () => { clearTimeout(timer); stop.abort(); };
  }, [address, query]);

  async function loadMore() {
    const before = hits ?? [];
    try {
      const found = await api<Hit[]>(`${address}&offset=${before.length}`);
      setHits((now) => (now === before ? [...before, ...found] : now)); setMore(found.length === PAGE);
    } catch (e) { setError(message(e)); }
  }

  async function fetchSound(hit: Hit) {
    setError(""); setSound({ recording: hit.recording_id, text: "Sırada" });
    try {
      const done = await watch(await api<Job>("/audio", { method: "POST", json: { id: hit.recording_id } }), (j) => setSound({ recording: hit.recording_id, text: j.message || "İniyor" }));
      if (done.status !== "done") throw new Error(done.message);
      setHits((now) => now?.map((h) => (h.recording_id === hit.recording_id ? { ...h, ready: 1 } : h)) ?? null);
    } catch (e) { setError(message(e)); } finally { setSound(null); }
  }

  async function runImport(event: React.FormEvent) {
    event.preventDefault(); setError("");
    try {
      await watch(await api<Job<ImportResult>>("/import", { method: "POST", json: { folder } }), setJob);
      await refresh();
    } catch (e) { setError(message(e)); }
  }

  const empty = status?.recordings === 0;
  const result = job?.status === "done" ? job.result : null;
  return (
    <div className="page narrow">
      <h1>Bir söz bulun, videoya çevirin</h1>
      <input className="search" type="search" value={query} onChange={(e) => setQuery(e.target.value)} autoFocus
        placeholder="Bir kelime, konu veya “tam ifade”" aria-label="Derslerde ara" />
      {status && !empty && <p className="muted">{number(status.recordings)} kayıt, {status.seconds < 3600 ? `${number(Math.max(1, Math.round(status.seconds / 60)))} dakika` : `${number(Math.round(status.seconds / 360) / 10)} saat`}, {number(status.segments)} satır{status.ready < status.recordings && `. Sesi hazır olan: ${number(status.ready)}`}</p>}
      {books.length > 0 && (
        <label className="scope">Nerede aransın?
          <select value={scope} onChange={(e) => setScope(e.target.value)}>
            <option value="">Tüm kayıtlar</option><option value="source=sohbet">Sohbetler</option><option value="source=kitap">Kitap okumaları</option><option value="source=dosya">Kendi dosyalarım</option>
            <optgroup label="Tek kitap">{books.filter((b) => b.recordings).map((b) => <option key={b.uid} value={`source=kitap&book=${b.uid}`}>{b.name}</option>)}</optgroup>
          </select>
        </label>
      )}
      {error && <p className="error" role="alert">{error}</p>}

      {hits && (
        <section aria-label="Sonuçlar">
          {hits.length === 0 && <p className="blank">Bu kelimeler birlikte geçmiyor. Daha az kelimeyle deneyin.</p>}
          <ul className="hits">
            {hits.map((hit) => (
              <li key={hit.id}>
                <button type="button" className="time" disabled={!hit.ready} onClick={() => listen(hit)} aria-label={`${clock(hit.at)} anından ${playing === hit.id ? "durdur" : "dinle"}`}>
                  <span aria-hidden>{playing === hit.id ? "❚❚" : "▶"}</span>{clock(hit.at)}
                </button>
                <div>
                  <p><Marked text={hit.text} marks={hit.marks} /> {hit.next && <span className="muted">{hit.next}</span>}</p>
                  <p className="small muted">{[hit.title, hit.page && `sayfa ${hit.page}`, hit.speaker].filter(Boolean).join(", ")}{!hit.ready && ". Sesi henüz indirilmedi"}</p>
                </div>
                {hit.ready ? <button type="button" disabled={busy !== null} onClick={() => makeClip(hit)}>{busy === hit.id ? "Hazırlanıyor" : "Video yap"}</button>
                  : <button type="button" disabled={sound !== null} onClick={() => fetchSound(hit)}>{sound?.recording === hit.recording_id ? sound.text : "Sesi indir"}</button>}
              </li>
            ))}
          </ul>
          {more && <button type="button" className="quiet" onClick={loadMore}>Daha fazla göster</button>}
        </section>
      )}
      <audio ref={audio} onEnded={stopped} />

      {status && (
        <details className="panel" open={empty || job !== null || undefined}>
          <summary>{empty ? "Ses arşivinizi ekleyin" : "Arşive kayıt ekle"}</summary>
          <p>Ses dosyalarının ve dökümlerin bulunduğu klasörü yazın. Dökümün adı sesle aynı olmalı: <code>ders-01.mp3</code> ve <code>ders-01.srt</code>. SRT, VTT, JSON, JSONL, CSV ve TSV okunur. Dosyalar yerinde kalır.</p>
          <form className="row" onSubmit={runImport}>
            <label className="grow">Klasör yolu<input value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="D:\Dersler" required /></label>
            <button className="primary" disabled={active(job)}>Arşive ekle</button>
          </form>
          {job && active(job) && <Progress job={job} onCancel={() => api(`/jobs/${job.id}/cancel`, { method: "POST" }).catch((e) => setError(message(e)))} />}
          {job?.status === "failed" && <p className="error" role="alert">{job.message}</p>}
          {result && (
            <div role="status">
              <p>{number(result.added)} kayıt eklendi veya yenilendi, {number(result.unchanged)} kayıt zaten günceldi.</p>
              {result.missing_count > 0 && <p>{number(result.missing_count)} seste döküm bulunamadı: {result.missing.slice(0, 5).join(", ")}{result.missing_count > 5 && " ve diğerleri"}</p>}
              {result.error_count > 0 && <><p>{number(result.error_count)} dosya okunamadı:</p><ul className="small">{result.errors.slice(0, 10).map((e) => <li key={e}>{e}</li>)}</ul></>}
            </div>
          )}
        </details>
      )}
    </div>
  );
}
