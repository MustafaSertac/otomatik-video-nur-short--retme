"use client";
import { useState } from "react";
import { Key } from "@/components/Key";
import { api, message, type Settings, type Tool, type Voice } from "@/lib/api";

const ASK: Record<Tool["kind"], string> = { ses: "Sesi hangi araç üretsin?", gorsel: "Görseli hangi araç üretsin?", video: "Videoyu hangi araç üretsin?" };
type Choice = { tool: string; model: string; voice: string; voice_name: string };

function Row({ t, choose, onSaved }: { t: Tool; choose: (patch: Partial<Choice>) => Promise<void>; onSaved: (s: Settings) => void }) {
  const [voices, setVoices] = useState<Voice[] | null>(null);
  const [model, setModel] = useState(t.model);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const option = t.options.find((o) => o.id === t.tool)!;
  async function act(work: () => Promise<unknown>) { setBusy(true); setError(""); try { await work(); } catch (e) { setError(message(e)); } finally { setBusy(false); } }
  const listen = voices?.find((v) => v.id === t.voice)?.preview;
  const group = (turkish: boolean) => voices!.filter((v) => v.turkish === turkish).map((v) => <option key={v.id} value={v.id}>{v.name}</option>);
  return (
    <div className="link">
      <div className="row">
        {t.options.length > 1
          ? <label className="grow">{ASK[t.kind]}<select value={t.tool} disabled={busy} onChange={(e) => act(() => choose({ tool: e.target.value, model: "", voice: "", voice_name: "" }))}>{t.options.map((o) => <option key={o.id} value={o.id}>{o.name}{o.has_key ? " (anahtar kayıtlı)" : ""}</option>)}</select></label>
          : <div className="grow"><h3>{ASK[t.kind]}</h3><span>{option.name}</span></div>}
        <span className={`state ${t.ready ? "bitti" : "onay"}`}>{t.ready ? "Hazır" : option.has_key ? "Ses seçin" : "Anahtar gerekli"}</span>
      </div>
      <Key key={option.env} name={option.env} set={option.has_key} label={`${option.name} anahtarı`} onSaved={onSaved} />
      <p className="small"><a href={option.keys} target="_blank" rel="noreferrer">Anahtarı nereden alırım?</a> <a href={option.price} target="_blank" rel="noreferrer">Fiyatlar</a></p>
      {t.kind === "ses" && option.has_key && (
        <div className="row">
          {voices
            ? <label className="grow">Okuyacak ses<select value={t.voice} disabled={busy} onChange={(e) => act(() => choose({ voice: e.target.value, voice_name: voices.find((v) => v.id === e.target.value)?.name ?? "" }))}><option value="">Seçin</option>
              {voices.some((v) => v.turkish) && <optgroup label="Türkçesi doğrulanmış">{group(true)}</optgroup>}<optgroup label="Diğer sesler">{group(false)}</optgroup></select></label>
            : <p className="grow">{t.voice ? `Okuyacak ses: ${t.voice_name || t.voice}` : "Henüz ses seçilmedi."}</p>}
          {!voices && <button type="button" disabled={busy} onClick={() => act(async () => setVoices(await api<Voice[]>("/settings/voices")))}>{busy ? "Bekleyin" : t.voice ? "Sesi değiştir" : "Sesleri getir"}</button>}
        </div>
      )}
      {listen && <audio className="wide" key={listen} controls preload="none" src={listen} />}
      <details><summary className="small">Model: {t.model}</summary>
        <form className="row" onSubmit={(e) => { e.preventDefault(); void act(() => choose({ model: model.trim() === option.model ? "" : model.trim() })); }}>
          <label className="grow">Model adı<input value={model} maxLength={80} onChange={(e) => setModel(e.target.value)} placeholder={option.model} /></label><button disabled={busy}>Kaydet</button></form>
        <p className="small muted">Servis yeni model çıkarırsa adını buraya yazabilirsiniz. Boş bırakırsanız {option.model} kullanılır.</p>
      </details>
      {error && <p className="error" role="alert">{error}</p>}
    </div>
  );
}

/** Ses, görsel ve video için ücretli araç seçimi. */
export function ToolsPanel({ tools, onSaved }: { tools: Tool[]; onSaved: (s: Settings) => void }) {
  async function choose(kind: Tool["kind"], patch: Partial<Choice>) {
    const all = Object.fromEntries(tools.map((t) => {
      const now: Choice = { tool: t.tool, model: t.model === t.options.find((o) => o.id === t.tool)?.model ? "" : t.model, voice: t.voice, voice_name: t.voice_name };
      return [t.kind, t.kind === kind ? { ...now, ...patch } : now];
    }));
    onSaved(await api<Settings>("/settings/tools", { method: "POST", json: all }));
  }
  return (
    <>
      <p className="muted">İsteğe bağlıdır. Bu servisler ücretlidir ve kendi anahtarınızla çalışır. Stüdyo her üretimden önce ne üretileceğini gösterir ve izninizi ister. Kullanmazsanız videolar kayıttaki ses, animasyon ve ücretsiz görüntülerle üretilir.</p>
      {tools.map((t) => <Row key={`${t.kind}-${t.tool}-${t.model}`} t={t} choose={(patch) => choose(t.kind, patch)} onSaved={onSaved} />)}
    </>
  );
}
