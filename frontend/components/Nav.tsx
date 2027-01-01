"use client";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import { Back } from "@/components/Back";
import { api, type RunRow } from "@/lib/api";

// Her başlık, altındaki sayfalarla birlikte
const LINKS: [string, [string, string][]][] = [
  ["Video yap", [["/", ""], ["/akislar", ""]]],
  ["Arşiv", [["/arsiv", "Sesler"], ["/kitaplar", "Kitap sayfaları"]]],
  ["Videolarım", [["/projeler", ""]]],
  ["Görseller", [["/kitaplik", "Görüntülerim"], ["/stiller", "Animasyon stilleri"]]],
  ["Ayarlar", [["/ayarlar", ""]]],
];
const inside = (path: string, href: string) => (href === "/" ? path === "/" : path.startsWith(href));

export function Nav() {
  const path = usePathname();
  const [waiting, setWaiting] = useState(0);
  useEffect(() => {
    // Sekme arkadayken de bakılır ki onay bekleyen iş sekme adında görünsün.
    const look = () => api<{ waiting: number; runs: RunRow[] }>("/runs").then((r) => setWaiting(r.waiting), () => undefined);
    look();
    const timer = setInterval(look, 10000);
    return () => clearInterval(timer);
  }, [path]);
  useEffect(() => { document.title = `${waiting ? `(${waiting}) ` : ""}Video Ekibi Stüdyo`; }, [waiting, path]);
  const pages = LINKS.find(([, list]) => list.some(([href]) => inside(path, href)))?.[1].filter(([, label]) => label) ?? [];
  return (
    <>
      <header className="nav">
        <Back />
        <Link href="/" className="brand">Video Ekibi</Link>
        <nav aria-label="Ana menü">
          {LINKS.map(([label, list]) => (
            <Link key={label} href={list[0][0]} aria-current={list.some(([href]) => inside(path, href)) ? "page" : undefined}>{label}{list[0][0] === "/" && waiting > 0 && <span className="badge" aria-label={`${waiting} üretim onay bekliyor`}>{waiting}</span>}</Link>
          ))}
        </nav>
      </header>
      {pages.length > 1 && <nav className="sub" aria-label="Bölümler">{pages.map(([href, label]) => <Link key={href} href={href} aria-current={inside(path, href) ? "page" : undefined}>{label}</Link>)}</nav>}
    </>
  );
}
