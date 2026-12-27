"use client";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, use, useEffect, useState } from "react";
import { api, clock, message, type BookPage } from "@/lib/api";
import { useClip } from "@/lib/clip";

function Reader({ uid }: { uid: string }) {
  const router = useRouter();
  const wanted = Number(useSearchParams().get("sayfa")) || 1;
  const [page, setPage] = useState<BookPage | null>(null);
  const [error, setError] = useState("");
  const { audio, playing, busy, listen, makeClip, stopped } = useClip(setError);
  useEffect(() => {
    const stop = new AbortController();
    api<BookPage>(`/books/${uid}/pages/${wanted}`, { signal: stop.signal }).then((p) => { setPage(p); setError(""); },
      (e) => { if (!stop.signal.aborted) setError(message(e)); });
    return () => stop.abort();
  }, [uid, wanted]);

  const go = (number: number) => router.push(`/kitaplar/${uid}?sayfa=${number}`);
  const readings = [...new Map(page?.sentences.map((s) => [s.recording_id, s])).values()];
  return (
    <div className="page">
      <p className="small"><Link href="/kitaplar">Tüm kitaplar</Link></p>
      <div className="titlebar">
        <h1>{page?.name ?? "Kitap"}</h1>
        <form className="row pager" key={wanted} onSubmit={(e) => { e.preventDefault(); go(Number(new FormData(e.currentTarget).get("sayfa"))); }}>
          <button type="button" disabled={!page?.previous} onClick={() => page?.previous && go(page.previous)}>Önceki</button>
          <label>Sayfa<input name="sayfa" type="number" min={1} defaultValue={wanted} required /></label>
          <button type="button" disabled={!page?.following} onClick={() => page?.following && go(page.following)}>Sonraki</button>
        </form>
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {page && (
        <div className="reader">
          <article aria-label={`Sayfa ${page.page} metni`}>{page.text || "Bu sayfada metin yok."}</article>
          <section aria-label="Sesli cümleler">
            {readings.length === 0 && <p className="blank">Bu sayfanın ses kaydı arşivde yok.</p>}
            {readings.map((reading) => (
              <div key={reading.recording_id}>
                <h2>{reading.speaker}</h2>
                <ul className="hits compact">
                  {page.sentences.filter((s) => s.recording_id === reading.recording_id).map((s) => (
                    <li key={s.id}>
                      <button type="button" className="time" onClick={() => listen(s)} aria-label={`${clock(s.start)} anından ${playing === s.id ? "durdur" : "dinle"}`}><span aria-hidden>{playing === s.id ? "❚❚" : "▶"}</span>{clock(s.start)}</button>
                      <div><p dir="auto">{s.text}</p>{s.gap === 1 && <p className="small flags">Öncesinde arşivde olmayan bir bölüm var</p>}</div>
                      <button type="button" disabled={busy !== null} onClick={() => makeClip(s)}>{busy === s.id ? "Hazırlanıyor" : "Video yap"}</button>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </section>
        </div>
      )}
      <audio ref={audio} onEnded={stopped} />
    </div>
  );
}

export default function Page({ params }: { params: Promise<{ uid: string }> }) {
  const { uid } = use(params);
  return <Suspense><Reader uid={uid} /></Suspense>;
}
