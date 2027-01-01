import type { Asset } from "@/lib/api";

export type Order = "yeni" | "eski" | "ad" | "uzun" | "kisa";
export const ORDERS: [Order, string][] = [["yeni", "En yeni önce"], ["eski", "En eski önce"], ["ad", "Ada göre (A-Z)"], ["uzun", "Uzun videolar önce"], ["kisa", "Kısa videolar önce"]];
export const KINDS: [Asset["kind"], string][] = [["video", "Videolar"], ["image", "Görseller"], ["audio", "Sesler"]];

type Origin = "benim" | "site" | "cizim" | "yapay";
export const ORIGINS: [Origin, string][] = [["benim", "Benim eklediklerim"], ["site", "Otomatik indirilenler"], ["cizim", "Animasyon ve 3B"], ["yapay", "Yapay zekâ üretimi"]];
function origin(provider: string): Origin {
  if (provider === "upload") return "benim";
  if (["commons", "pexels", "pixabay", "nasa", "met"].includes(provider)) return "site";
  return ["animasyon", "blender"].includes(provider) ? "cizim" : "yapay";
}

/** "hepsi", "yok" (klasörsüz) veya klasör numarası. */
export type Place = "hepsi" | "yok" | number;
export const inside = (a: Asset, place: Place) => place === "hepsi" || (place === "yok" ? a.folder_id === null : a.folder_id === place);

/** Türkçe harf ve büyük-küçük harf farkı aramayı etkilemez. */
const plain = (text: string) => text.toLocaleLowerCase("tr").normalize("NFD").replace(/\p{M}/gu, "").replace(/ı/g, "i");

const names = new Intl.Collator("tr", { numeric: true });
/** Süresi olmayanlar iki sıralamada da sona kalır. */
const length = (a: Asset, b: Asset, way: 1 | -1) => (a.duration === null ? 1 : 0) - (b.duration === null ? 1 : 0) || way * ((a.duration ?? 0) - (b.duration ?? 0)) || b.id - a.id;
const COMPARE: Record<Order, (a: Asset, b: Asset) => number> = {
  yeni: (a, b) => b.id - a.id, eski: (a, b) => a.id - b.id, ad: (a, b) => names.compare(a.title, b.title) || b.id - a.id,
  uzun: (a, b) => length(a, b, -1), kisa: (a, b) => length(a, b, 1),
};

export type Filter = { place: Place; query: string; kind: string; origin: string; order: Order };
export function pick(items: Asset[], f: Filter): Asset[] {
  const words = plain(f.query).split(/\s+/).filter(Boolean);
  return items.filter((a) => {
    if (!inside(a, f.place) || (f.kind && a.kind !== f.kind) || (f.origin && origin(a.provider) !== f.origin)) return false;
    const text = plain(`${a.title} ${a.credit} ${a.author}`);
    return words.every((w) => text.includes(w));
  }).sort(COMPARE[f.order]);
}
