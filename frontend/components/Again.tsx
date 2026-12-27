"use client";
import { useEffect, useState } from "react";
import { currentLook, VisualField } from "@/components/VisualField";
import { api, message, type Run, type StepName, type VisualConfig } from "@/lib/api";

type Part = [StepName, string, string];
/** Revize: seçilen yer, yazılan isteğe göre düzeltilir. İstenirse görüntü ve animasyon stili de değişir. */
const PARTS: Part[] = [
  ["goruntu", "Çizim veya görüntü", "3. sahnede kişi daha büyük olsun, son sahneye gün doğumu ekle"],
  ["senaryo", "Başlık, açıklama ve sahne fikirleri", "Başlık daha kısa olsun, altyazılar daha az kelimeli olsun"],
  ["kesit", "Kullanılan söz", "Daha kısa ve bir benzetme içeren bir yer olsun"],
];

export type Mode = "revize" | "yeni";

/** Biten bir videoyu notla düzeltir veya baştan üretir. Önceki video silinmez. */
export function Again({ runId, mode, onStart, onClose }: { runId: number; mode: Mode; onStart: (run: Run) => void; onClose: () => void }) {
  const [run, setRun] = useState<Run | null>(null);
  const [part, setPart] = useState<StepName | null>(null);
  const [note, setNote] = useState("");
  const [visual, setVisual] = useState<VisualConfig | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => { api<Run>(`/runs/${runId}`).then(setRun, (e) => setError(message(e))); }, [runId]);
  if (!run) return <p className={error ? "error" : "muted"}>{error || "Açılıyor"}</p>;

  const ready = (step: StepName) => run.steps.some((s) => s.step === step);
  const now = currentLook(run), look = visual ?? now;
  const changed = look.kind !== now.kind || (["animasyon", "blender"].includes(look.kind) && look.style !== now.style);
  // Çizilmeyen görüntü notla düzeltilemez, yalnız değiştirilebilir.
  const plain = (kind: VisualConfig["kind"]) => ["sade", "kitaplik"].includes(kind);
  const parts = PARTS.filter(([key]) => ready(key));
  const chosen = part ?? parts.find(([key]) => key !== "goruntu" || !plain(now.kind))?.[0] ?? "goruntu";
  const noted = !(chosen === "goruntu" && plain(look.kind));
  // Görüntü değişiyorsa ayrıca not yazmak gerekmez.
  const optional = chosen === "goruntu" && changed;
  const step: StepName = mode === "revize" ? chosen : part === "kesit" ? "kesit" : "goruntu";

  async function start(event: React.FormEvent) {
    event.preventDefault();
    if (!run) return;
    setBusy(true); setError("");
    const choice = mode === "yeni" ? { visual: look, fresh: true } : changed ? { visual: look } : {};
    try { onStart(await api<Run>(`/runs/${runId}/steps/${step}/redo`, { method: "POST", json: { version: run.version, note: mode === "yeni" || noted ? note : "", choice } })); } catch (e) { setError(message(e)); setBusy(false); }
  }
  if (run.status === "suruyor") return <p>Bu video şu anda yenileniyor. Bitince yeniden düzeltebilirsiniz.</p>;
  return (
    <form className="again" onSubmit={start}>
      <h3>{mode === "revize" ? "Videoyu revize et" : "Videoyu yeniden üret"}</h3>
      {mode === "revize" ? (
        <>
          <fieldset><legend>Neresi değişsin?</legend>{parts.map(([key, label]) => <label key={key} className="check"><input type="radio" name={`yer${runId}`} checked={chosen === key} onChange={() => setPart(key)} />{label}</label>)}</fieldset>
          {noted && <label>{optional ? "Nasıl olsun? (isteğe bağlı)" : "Nasıl olsun?"}<textarea rows={3} required={!optional} autoFocus value={note} maxLength={2000} onChange={(e) => setNote(e.target.value)} placeholder={PARTS.find(([key]) => key === chosen)?.[2]} /></label>}
          <VisualField value={look} onChange={setVisual} ask={false} />
          {look.kind === "animasyon" && chosen === "goruntu" && <p className="small">{changed ? "Stil değiştiği için bütün sahneler yeni stilde baştan çizilir." : "Stili değiştirmezseniz yalnız istediğiniz yer düzeltilir."}</p>}
        </>
      ) : (
        <>
          <fieldset><legend>Ne yenilensin?</legend>
            <label className="check"><input type="radio" name={`yer${runId}`} checked={part !== "kesit"} onChange={() => setPart("goruntu")} />Aynı söz, yeni görüntü</label>
            <label className="check"><input type="radio" name={`yer${runId}`} checked={part === "kesit"} onChange={() => setPart("kesit")} />Aynı konu, başka bir söz</label></fieldset>
          <VisualField value={look} onChange={setVisual} ask={false} />
        </>
      )}
      {error && <p className="error" role="alert">{error}</p>}
      <p className="actions"><button type="submit" className="primary" disabled={busy || (mode === "revize" && !optional && !(noted && note.trim()))}>{mode === "revize" ? "Revize et" : "Yeniden üret"}</button>
        <button type="button" className="quiet" onClick={onClose}>Vazgeç</button></p>
      <p className="small muted">Şimdiki videonuz silinmez, önceki sürümlerde kalır.</p>
    </form>
  );
}
