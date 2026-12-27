"use client";
import Link from "next/link";
import { useEffect, useState } from "react";
import { Marked } from "@/components/Marked";
import { api, message, number, type Book, type PageHit } from "@/lib/api";

const PAGE = 30;

export default function Books() {
  const [books, setBooks] = useState<Book[] | null>(null);
  const [query, setQuery] = useState("");
  const [book, setBook] = useState("");
  const [hits, setHits] = useState<PageHit[] | null>(null);
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => { api<Book[]>("/books").then(setBooks, (e) => setError(message(e))); }, []);

  const address = `/pages?q=${encodeURIComponent(query.trim())}&limit=${PAGE}${book && `&book=${book}`}`;
  useEffect(() => {
    const stop = new AbortController();
    const timer = setTimeout(async () => {
      if (query.trim().length < 2) { setHits(null); return; }
      try {
        const found = await api<PageHit[]>(address, { signal: stop.signal });
        setHits(found); setMore(found.length === PAGE); setError("");
      } catch (e) { if (!stop.signal.aborted) setError(message(e)); }
    }, 160);
    return () => { clearTimeout(timer); stop.abort(); };
  }, [address, query]);

  async function loadMore() {
    const before = hits ?? [];
    try {
      const found = await api<PageHit[]>(`${address}&offset=${before.length}`);
      setHits((now) => (now === before ? [...before, ...found] : now)); setMore(found.length === PAGE);
    } catch (e) { setError(message(e)); }
  }

  return (
    <div className="page narrow">
      <h1>Kitaplar</h1>
      <div className="row filter">
        <label className="grow">Sayfalarda ara<input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Bir kelime veya “tam ifade”" /></label>
        <label>Kitap<select value={book} onChange={(e) => setBook(e.target.value)}><option value="">Tüm kitaplar</option>{books?.map((b) => <option key={b.uid} value={b.uid}>{b.name}</option>)}</select></label>
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {hits ? (
        <section aria-label="Sonuçlar">
          {hits.length === 0 && <p className="blank">Bu kelimeler aynı sayfada birlikte geçmiyor. Daha az kelimeyle deneyin.</p>}
          <ul className="list">
            {hits.map((hit) => (
              <li key={`${hit.book_uid}-${hit.page}`}><Link href={`/kitaplar/${hit.book_uid}?sayfa=${hit.page}`}><strong>{hit.name}, sayfa {hit.page}</strong><span><Marked text={hit.text} marks={hit.marks} /></span></Link></li>
            ))}
          </ul>
          {more && <button type="button" className="quiet" onClick={loadMore}>Daha fazla göster</button>}
        </section>
      ) : (
        <>
          {books?.length === 0 && <p className="blank">Kitaplar henüz yüklenmedi. İlk açılışta kendiliğinden yüklenir; birkaç dakika sonra yeniden bakın.</p>}
          <ul className="list">
            {books?.map((b) => (
              <li key={b.uid}><Link href={`/kitaplar/${b.uid}?sayfa=${b.first_page}`}><strong>{b.name}</strong><span className="muted small">{number(b.pages)} sayfa, {b.recordings ? `${number(b.recordings)} ses kaydı, ${number(Math.round(b.seconds / 360) / 10)} saat` : "ses henüz yok"}</span></Link></li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
