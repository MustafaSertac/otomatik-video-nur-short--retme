"use client";
import { useRouter } from "next/navigation";
import { useRef, useState } from "react";
import { api, message, type Project } from "./api";

type Line = { id: number; recording_id: number; start: number; at?: number };

/** Bir satırı dinleme ve ondan kesit oluşturma. Arama ve kitap ekranları ortak kullanır. */
export function useClip(onError: (text: string) => void) {
  const router = useRouter();
  const audio = useRef<HTMLAudioElement>(null);
  const [playing, setPlaying] = useState<number | null>(null);
  const [busy, setBusy] = useState<number | null>(null);

  function listen(line: Line) {
    const player = audio.current;
    if (!player) return;
    if (playing === line.id) { player.pause(); setPlaying(null); return; }
    player.src = `/api/recordings/${line.recording_id}/audio#t=${line.at ?? line.start}`;
    player.play().then(() => setPlaying(line.id), (error: Error) => {
      if (error.name !== "AbortError") onError("Ses açılamadı. Birkaç saniye sonra yeniden deneyin.");
    });
  }

  async function makeClip(line: Line) {
    setBusy(line.id);
    try {
      const range = await api<{ recording_id: number; start: number; end: number }>(`/suggest/${line.id}`);
      const project = await api<Project>("/projects", { method: "POST", json: range });
      router.push(`/projeler/${project.id}`);
    } catch (e) { onError(message(e)); setBusy(null); }
  }
  return { audio, playing, busy, listen, makeClip, stopped: () => setPlaying(null) };
}
