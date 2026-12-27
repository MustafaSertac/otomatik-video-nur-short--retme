"use client";
import { useRef, useState } from "react";
import { api, message, type Asset } from "@/lib/api";

export function Upload({ onDone, sites = [] }: { onDone: (asset: Asset) => void; sites?: { name: string; license: string }[] }) {
  const form = useRef<HTMLFormElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  /** Site seçilince kaynak ve lisans alanları dolar. */
  function fill(name: string) {
    const site = sites.find((s) => s.name === name), f = form.current;
    if (!f) return;
    (f.elements.namedItem("source") as HTMLInputElement).value = site?.name ?? "";
    (f.elements.namedItem("license") as HTMLInputElement).value = site?.license ?? "";
  }
  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault(); setBusy(true); setError("");
    try {
      onDone(await api<Asset>("/assets", { method: "POST", body: new FormData(event.currentTarget) }));
      form.current?.reset();
    } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }
  return (
    <form ref={form} className="stack" onSubmit={submit}>
      <label>Dosya<input type="file" name="file" accept="video/*,image/*,audio/*,.mkv" required /></label>
      {sites.length > 0 && <label>Nereden indirdiniz?<select defaultValue="" onChange={(e) => fill(e.target.value)}><option value="">Kendi dosyam veya başka yer</option>{sites.map((s) => <option key={s.name}>{s.name}</option>)}</select></label>}
      <label>Kaynak veya üretici<input name="source" placeholder="Kendi çekimim" required /></label>
      <label>Lisans<input name="license" placeholder="Bana ait" required /></label>
      <label>Kaynak adresi (varsa)<input name="page_url" type="url" placeholder="https://" /></label>
      {error && <p className="error" role="alert">{error}</p>}
      <button disabled={busy}>{busy ? "Ekleniyor" : "Kitaplığa ekle"}</button>
    </form>
  );
}
