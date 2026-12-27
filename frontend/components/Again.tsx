"use client";
import { useEffect, useState } from "react";
import { VisualField } from "@/components/VisualField";
import { api, message, type Run, type StepName, type VisualConfig } from "@/lib/api";

type Part = [StepName, string, string];
/** Revize: seçilen yer, yazılan isteğe göre düzeltilir. */
const PARTS: Part[] = [
  ["goruntu", "Çizim veya görüntü", "3. sahnede kişi daha büyük olsun, son sahneye gün doğumu ekle"],
  ["senaryo", "Başlık, açıklama ve sahne fikirleri", "Başlık daha kısa olsun, altyazılar daha az kelimeli olsun"],
  ["kesit", "Kullanılan söz", "Daha kısa ve bir benzetme içeren bir yer olsun"],
];

export type Mode = "revize" | "yeni";

/** Biten bir videoyu notla düzeltir veya baştan üretir. Önceki video silinmez. */
export function Again({ runId, mode, onStart, onClose }: { runId: number; mode: Mode; onStart: (run: Run) => void; onClose: () => void }) {
  const [run, setRun] = useState<Run | null>(null);
  const [part, setPart] = useState<StepName>("goruntu");
  const [note, setNote] = useState("");
  const [visual, setVisual] = useState<VisualConfig | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => { api<Run>(`/runs/${runId}`).then(setRun, (e) => setError(message(e))); }, [runId]);
  if (!run) return <p className={error ? "error" : "muted"}>{error || "Açılıyor"}</p>;

  const ready = (step: StepName) => run.steps.some((s) => s.step === step);
  // Çizilmeyen görüntü notla düzeltilemez.
  const parts = PARTS.filter(([key]) => ready(key) && !(key === "goruntu" && ["sade", "kitaplik"].includes(run.config.visual.kind)));
  const chosen = parts.some(([key]) => key === part) ? part : parts[0]?.[0];
  const step: StepName = mode === "revize" ? chosen : part === "kesit" ? "kesit" : "goruntu";
  const look = visual ?? run.config.visual;

  async function start(event: React.FormEvent) {
    event.preventDefault();
    if (!run) return;
    setBusy(true); setError("");
    const choice = mode === "yeni" ? { visual: look, fresh: true } : {};
    try { onStart(await api<Run>(`/runs/${runId}/steps/${step}/redo`, { method: "POST", json: { version: run.version, note, choice } })); } catch (e) { setError(message(e)); setBusy(false); }
  }
  if (run.status === "suruyor") return <p>Bu video şu anda yenileniyor. Bitince yeniden düzeltebilirsiniz.</p>;
  return (
    <form className="again" onSubmit={start}>
      <h3>{mode === "revize" ? "Videoyu revize et" : "Videoyu yeniden üret"}</h3>
      {mode === "revize" ? (
        <>
          <fieldset><legend>Neresi değişsin?</legend>{parts.map(([key, label]) => <label key={key} className="check"><input type="radio" name={`yer${runId}`} checked={chosen === key} onChange={() => setPart(key)} />{label}</label>)}</fieldset>
          <label>Nasıl olsun?<textarea rows={3} required autoFocus value={note} maxLength={2000} onChange={(e) => setNote(e.target.value)} placeholder={PARTS.find(([key]) => key === chosen)?.[2]} /></label>
        </>
      ) : (
        <>
          <fieldset><legend>Ne yenilensin?</legend>
            <label className="check"><input type="radio" name={`yer${runId}`} checked={part !== "kesit"} onChange={() => setPart("goruntu")} />Aynı söz, yeni görüntü</label>
            <label className="check"><input type="radio" name={`yer${runId}`} checked={part === "kesit"} onChange={() => setPart("kesit")} />Aynı konu, başka bir söz</label></fieldset>
          <VisualField value={look} onChange={setVisual} />
        </>
      )}
      {error && <p className="error" role="alert">{error}</p>}
      <p className="actions"><button type="submit" className="primary" disabled={busy || (mode === "revize" && !note.trim())}>{mode === "revize" ? "Revize et" : "Yeniden üret"}</button>
        <button type="button" className="quiet" onClick={onClose}>Vazgeç</button></p>
      <p className="small muted">Şimdiki videonuz silinmez, önceki sürümlerde kalır.</p>
    </form>
  );
}
