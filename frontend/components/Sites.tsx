"use client";
import { Upload } from "@/components/Upload";
import type { Asset } from "@/lib/api";

const SITES: [string, string, string, (q: string) => string][] = [
  ["Pixabay", "Pixabay İçerik Lisansı", "https://pixabay.com/videos/", (q) => `https://pixabay.com/videos/search/${encodeURIComponent(q)}/`],
  ["Pexels", "Pexels Lisansı", "https://www.pexels.com/videos/", (q) => `https://www.pexels.com/search/videos/${encodeURIComponent(q)}/`],
  ["Mixkit", "Mixkit Stock Video Free License", "https://mixkit.co/free-stock-video/", (q) => `https://mixkit.co/free-stock-video/${encodeURIComponent(q.toLowerCase().replace(/\s+/g, "-"))}/`],
  ["Coverr", "Coverr Lisansı", "https://coverr.co/", (q) => `https://coverr.co/s?q=${encodeURIComponent(q)}`],
];

/** Kullanıcı siteye gidip videoyu kendisi indirir, sonra dosyayı buradan ekler. */
export function Sites({ query = "", onDone }: { query?: string; onDone: (asset: Asset) => void }) {
  return (
    <>
      <p className="small">Videoyu sitede açıp indirin, sonra inen dosyayı aşağıdan ekleyin.</p>
      <p className="actions">{SITES.map(([name, , home, search]) => <a key={name} className="button" href={query.trim() ? search(query.trim()) : home} target="_blank" rel="noreferrer">{name}&apos;de aç</a>)}</p>
      <Upload onDone={onDone} sites={SITES.map(([name, license]) => ({ name, license }))} />
    </>
  );
}
