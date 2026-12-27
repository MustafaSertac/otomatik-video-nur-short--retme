"use client";
import { useState } from "react";
import { api, message, type Settings } from "@/lib/api";

/** Bir anahtarı veya iletişim bilgisini `.env` dosyasına kaydeder. Kayıtlı değer geri gösterilmez. */
export function Key({ name, set, label, onSaved, word = "Anahtar" }: { name: string; set: boolean; label: string; onSaved: (s: Settings) => void; word?: string }) {
  const [value, setValue] = useState("");
  const [error, setError] = useState("");
  async function save(next: string) { setError(""); try { onSaved(await api<Settings>("/settings/key", { method: "POST", json: { name, value: next } })); setValue(""); } catch (e) { setError(message(e)); } }
  return (
    <form className="row" onSubmit={(e) => { e.preventDefault(); void save(value); }}>
      <label className="grow">{label}<input type={word === "Anahtar" ? "password" : "text"} autoComplete="off" value={value} onChange={(e) => setValue(e.target.value)} placeholder={set ? "Kayıtlı. Değiştirmek için yenisini yazın" : word === "Anahtar" ? "Anahtarı yapıştırın" : "ad@ornek.com"} /></label>
      <button disabled={!value.trim()}>{word === "Anahtar" ? "Anahtarı kaydet" : "Kaydet"}</button>
      {set && <button type="button" className="quiet" onClick={() => confirm("Kayıtlı bilgi silinsin mi?") && save("")}>Sil</button>}
      {error && <p className="error" role="alert">{error}</p>}
    </form>
  );
}
