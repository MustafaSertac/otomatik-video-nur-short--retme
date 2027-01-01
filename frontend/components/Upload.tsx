"use client";
import { useEffect, useRef, useState } from "react";
import { api, message, type Asset, type Folder } from "@/lib/api";

const KNOWN = /\.(mp4|mov|webm|mkv|jpe?g|png|webp|mp3|wav|m4a|ogg|flac)$/i;
export type UploadProps = { onDone: (asset: Asset) => void; folders?: Folder[]; folder?: number | null; many?: boolean; dropped?: File[] };

export function Upload({ onDone, sites = [], folders = [], folder = null, many = false, dropped }: UploadProps & { sites?: { name: string; license: string }[] }) {
  const form = useRef<HTMLFormElement>(null), input = useRef<HTMLInputElement>(null);
  const [count, setCount] = useState(0);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");

  function put(files: File[]) {
    const box = new DataTransfer();
    files.forEach((f) => box.items.add(f));
    if (input.current) input.current.files = box.files;
    setCount(files.length);
  }
  useEffect(() => { if (dropped?.length) put(dropped); }, [dropped]);

  /** Site seçilince kaynak ve lisans alanları dolar. */
  function fill(name: string) {
    const site = sites.find((s) => s.name === name), f = form.current;
    if (!f) return;
    (f.elements.namedItem("source") as HTMLInputElement).value = site?.name ?? "";
    (f.elements.namedItem("license") as HTMLInputElement).value = site?.license ?? "";
  }
  async function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault(); setError("");
    const files = [...(input.current?.files ?? [])], fields = new FormData(event.currentTarget);
    const left: File[] = [], faults: string[] = [];
    for (const [i, file] of files.entries()) {
      setBusy(files.length > 1 ? `Ekleniyor: ${i + 1} / ${files.length}` : "Ekleniyor");
      try {
        if (!KNOWN.test(file.name)) throw new Error("Bu dosya türü desteklenmiyor.");
        fields.set("file", file);
        onDone(await api<Asset>("/assets", { method: "POST", body: fields }));
      } catch (e) { left.push(file); faults.push(files.length > 1 ? `${file.name}: ${message(e)}` : message(e)); }
    }
    // Eklenemeyenler seçili kalır, diğerleri yeniden gönderilmez.
    put(left); setError(faults.join("\n")); setBusy("");
    if (!left.length) form.current?.reset();
  }
  return (
    <form ref={form} className="stack" onSubmit={submit}>
      <label>{many ? "Dosyalar" : "Dosya"}
        <input ref={input} className={many ? "drop" : undefined} type="file" name="file" multiple={many} accept="video/*,image/*,audio/*,.mkv" required onChange={(e) => setCount(e.target.files?.length ?? 0)} />
        {many && <span className="small muted">Birden çok dosya seçebilir veya buraya sürükleyebilirsiniz.</span>}
      </label>
      {folders.length > 0 && <label>Klasör<select key={folder ?? 0} name="folder_id" defaultValue={folder ?? ""}><option value="">Klasörsüz</option>{folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select></label>}
      {sites.length > 0 && <label>Nereden indirdiniz?<select defaultValue="" onChange={(e) => fill(e.target.value)}><option value="">Kendi dosyam veya başka yer</option>{sites.map((s) => <option key={s.name}>{s.name}</option>)}</select></label>}
      <label>Kaynak veya üretici<input name="source" placeholder="Kendi çekimim" required /></label>
      <label>Lisans<input name="license" placeholder="Bana ait" required /></label>
      {count < 2 && <label>Kaynak adresi (varsa)<input name="page_url" type="url" placeholder="https://" /></label>}
      {count > 1 && <p className="small muted">Kaynak ve lisans {count} dosyanın hepsine yazılır. Sonra tek tek düzeltebilirsiniz.</p>}
      {error && <p className="error lines" role="alert">{error}</p>}
      <button className={many ? "primary" : undefined} disabled={busy !== ""}>{busy || (count > 1 ? `${count} dosyayı ekle` : "Kitaplığa ekle")}</button>
    </form>
  );
}
