"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";
import { VisualField } from "@/components/VisualField";
import { VoiceField } from "@/components/VoiceField";
import { api, message, RUN_STATUS, STEPS, type Flow, type Run, type RunRow, type Settings, type Tool, type VisualConfig } from "@/lib/api";

const EXAMPLES = ["Musibete karşı sabır", "Şükrün insana kazandırdıkları", "Namazın verdiği huzur"];
const LAST = "son-secim";
const stepName = (step: string) => STEPS.find(([k]) => k === step)?.[1] ?? step;

/** Yapay zekâ bağlantısında eksik varsa ne yapılacağını söyler. */
function missing(s: Settings): string {
  const { access, connections } = s;
  const c = access.method === "coklu" ? connections.find((x) => x.id === access.order[0]) : connections.find((x) => x.id === access.single && x.method === access.method) ?? connections.find((x) => x.method === access.method);
  if (!c) return "Yapay zekâ bağlantısı seçilmemiş.";
  if (c.method === "cli" && !c.program) return "Claude programı bu bilgisayarda bulunamadı.";
  if (c.method === "api" && !c.has_key) return `${c.name} için anahtar girilmemiş.`;
  if (c.method === "yerel" && !c.model) return `${c.name} için model seçilmemiş.`;
  return "";
}

export default function Home() {
  const router = useRouter();
  const [flows, setFlows] = useState<Flow[]>([]);
  const [flowId, setFlowId] = useState(0);
  const [visual, setVisual] = useState<VisualConfig | null>(null);
  const [voice, setVoice] = useState<string | null>(null);
  const [voiceTool, setVoiceTool] = useState<Tool>();
  const [topics, setTopics] = useState("");
  const [runs, setRuns] = useState<RunRow[] | null>(null);
  const [need, setNeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const flow = flows.find((f) => f.id === flowId);
  const look = visual ?? flow?.config.visual, speech = voice ?? flow?.config.voice ?? "";

  const refresh = useCallback(() => api<{ runs: RunRow[] }>("/runs").then((r) => setRuns(r.runs), (e) => setError(message(e))), []);
  useEffect(() => {
    api<Flow[]>("/flows").then((list) => {
      let last: { flow?: number; visual?: VisualConfig; voice?: string | null } = {};
      try { last = JSON.parse(localStorage.getItem(LAST) ?? "{}"); } catch { /* bozuk kayıt yok sayılır */ }
      const known = list.find((f) => f.id === last.flow);
      setFlows(list); setFlowId((known ?? list[0])?.id ?? 0);
      const style = new URLSearchParams(location.search).get("stil"); // Stil galerisinden gelindiyse o stil seçili açılır.
      if (style) setVisual({ kind: "animasyon", style, list: [] });
      else if (known && last.visual) setVisual(last.visual);
      if (known && last.voice) setVoice(last.voice);
    }, (e) => setError(message(e)));
    api<Settings>("/settings").then((s) => { setNeed(missing(s)); setVoiceTool(s.tools.find((t) => t.kind === "ses")); }, () => undefined);
    void refresh();
    const timer = setInterval(() => { if (!document.hidden) void refresh(); }, 2500);
    return () => clearInterval(timer);
  }, [refresh]);

  const count = topics.split("\n").filter((t) => t.trim()).length;
  async function start(event: React.FormEvent) {
    event.preventDefault();
    if (!flow || !look) return;
    setBusy(true); setError("");
    try {
      const made = await api<Run[]>("/runs", { method: "POST", json: { flow_id: flow.id, topics, config: { ...flow.config, visual: look, voice: speech } } });
      localStorage.setItem(LAST, JSON.stringify({ flow: flow.id, visual, voice }));
      setTopics("");
      if (made.length === 1) router.push(`/akislar/${made[0].id}`); else await refresh();
    } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }

  const gates = flow ? STEPS.filter(([k]) => flow.config.steps[k]?.gate && !(k === "goruntu" && look?.kind === "sade") && !(k === "ses" && !speech)).map(([, label]) => label.toLocaleLowerCase("tr")) : [];
  const paid = speech !== "" || look?.kind === "gorsel" || look?.kind === "video";
  const waiting = runs?.filter((r) => r.status === "onay" || r.status === "durdu") ?? [], others = runs?.filter((r) => !waiting.includes(r)) ?? [];
  const list = (rows: RunRow[]) => (
    <ul className="list">
      {rows.map((r) => (
        <li key={r.id}>
          <Link href={`/akislar/${r.id}`}><strong>{r.title || r.topic}</strong>
            <span className="muted small">{r.status === "suruyor" ? `${stepName(r.step)}: ${r.job_message || "sırada"}` : r.status === "onay" ? `${stepName(r.step)} adımında onayınızı bekliyor` : r.message || r.topic}</span></Link>
          <span className={`state ${r.status}`}>{RUN_STATUS[r.status]}</span>
        </li>
      ))}
    </ul>
  );
  return (
    <div className="page narrow">
      <h1>Hangi konuda video istersiniz?</h1>
      {need && <p className="error">{need} <Link href="/ayarlar">Ayarlardan tamamlayın</Link></p>}
      <form className="starter" onSubmit={start}>
        <div>
          <textarea aria-label="Konu" value={topics} onChange={(e) => setTopics(e.target.value)} placeholder="Konuyu yazın" required autoFocus />
          <p className="small muted">{topics ? "Birden çok video için her satıra bir konu yazın." : <>Örnek: {EXAMPLES.map((t) => <button key={t} type="button" className="quiet" onClick={() => setTopics(t)}>{t}</button>)}</>}</p>
        </div>
        <div>
          <label>Nasıl ilerlesin?
            <select value={flowId} onChange={(e) => { setFlowId(Number(e.target.value)); setVisual(null); setVoice(null); }}>{flows.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>
          </label>
          {flow && <p className="small muted">{gates.length ? `Şu adımlarda size sorar: ${gates.join(", ")}.` : paid ? "Yalnız ücretli üretimden önce veya bir sorun çıkarsa durur." : "Size sormadan bitirir. Yalnız bir sorun çıkarsa durur."}{flow.config.stop_after === "senaryo" && " Senaryoda biter, video üretmez."} <Link href={`/akislar/ayar/${flow.id}`}>Değiştir</Link></p>}
          {look && <VisualField value={look} onChange={setVisual} />}
          <VoiceField value={speech} onChange={setVoice} tool={voiceTool} />
        </div>
        <div className="actions"><button className="primary big" disabled={busy || !count}>{busy ? "Başlatılıyor" : count > 1 ? `${count} videoyu başlat` : "Videoyu başlat"}</button></div>
        {error && <p className="error actions" role="alert">{error}</p>}
      </form>

      {waiting.length > 0 && <section className="block"><h2>Sizi bekleyenler</h2>{list(waiting)}</section>}
      {others.length > 0 && <section className="block"><h2>Diğer üretimler</h2>{list(others)}</section>}
      {runs?.length === 0 && <p className="blank">Bir konu yazıp başlatın: uygun bölüm arşivden bulunur, altyazı ve görüntü hazırlanır. Sözü kendiniz seçmek isterseniz <Link href="/arsiv">arşivde arayın</Link>.</p>}
    </div>
  );
}
