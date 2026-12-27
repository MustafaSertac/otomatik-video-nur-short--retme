"use client";
import { ToolNote } from "@/components/VisualField";
import type { Tool } from "@/lib/api";

/** Özgün ses veya yapay ses. Araç hazır değilken açılış ekranı sade kalsın diye gösterilmez. */
export function VoiceField({ value, onChange, tool, always = false }: { value: string; onChange: (value: string) => void; tool?: Tool; always?: boolean }) {
  if (!value && !always && !tool?.ready) return null;
  return (
    <>
      <label>Ses
        <select value={value} onChange={(e) => onChange(e.target.value)}>
          <option value="">Kayıttaki özgün ses</option>
          <option value="yapay">Yapay ses (ücretli{tool?.voice_name && `, ${tool.voice_name}`})</option>
        </select>
      </label>
      {value && <ToolNote tool={tool} />}
    </>
  );
}
