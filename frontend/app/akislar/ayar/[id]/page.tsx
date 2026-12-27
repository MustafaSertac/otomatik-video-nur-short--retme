"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { use, useEffect, useState } from "react";
import { VisualField } from "@/components/VisualField";
import { VoiceField } from "@/components/VoiceField";
import { api, message, STEPS, type Flow, type FlowConfig, type Settings, type StepConfig, type StepName } from "@/lib/api";

const WHAT: Record<StepName, string> = {
  konu: "Konudan arama ifadeleri çıkarır", kesit: "Arşivden uygun bölümleri önerir", kaynak: "Metni basılı sayfayla karşılaştırır", senaryo: "Başlık, altyazı ve sahne fikri hazırlar",
  kontrol: "Hazırlananın söze sadık olduğunu denetler", ses: "Sözü yapay sesle okutur, altyazıyı ona göre zamanlar", goruntu: "Animasyonu veya görüntüleri hazırlar", uretim: "Videoyu üretir", teslim: "Süre, ses ve altyazıyı denetler",
};
const NOTES: StepName[] = ["konu", "kesit", "senaryo", "kontrol", "goruntu"];

export default function FlowSettings({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const router = useRouter();
  const [flow, setFlow] = useState<Flow | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [saved, setSaved] = useState(true);
  const [error, setError] = useState("");
  useEffect(() => { Promise.all([api<Flow>(`/flows/${id}`), api<Settings>("/settings")]).then(([f, s]) => { setFlow(f); setSettings(s); }, (e) => setError(message(e))); }, [id]);
  if (!flow || !settings) return <div className="page narrow">{error ? <p className="error" role="alert">{error}</p> : <p className="muted">Akış açılıyor</p>}</div>;

  const c = flow.config, many = (c.access || settings.access.method) === "coklu";
  const change = (patch: Partial<FlowConfig>) => { setFlow({ ...flow, config: { ...c, ...patch } }); setSaved(false); };
  const step = (key: StepName): StepConfig => c.steps[key] ?? { gate: false, note: "", connection: null };
  const setStep = (key: StepName, patch: Partial<StepConfig>) => change({ steps: { ...c.steps, [key]: { ...step(key), ...patch } } });
  async function save(copy: boolean) {
    setError("");
    try {
      const body = { name: copy ? `${flow!.name} (kopya)` : flow!.name, config: c };
      const next = await api<Flow>(copy ? "/flows" : `/flows/${id}`, { method: copy ? "POST" : "PUT", json: body });
      if (copy) router.push(`/akislar/ayar/${next.id}`); else { setFlow(next); setSaved(true); }
    } catch (e) { setError(message(e)); }
  }
  async function remove() {
    if (!confirm(`“${flow!.name}” akışı silinsin mi?`)) return;
    try { await api(`/flows/${id}`, { method: "DELETE" }); router.push("/"); } catch (e) { setError(message(e)); }
  }

  return (
    <div className="page narrow">
      <p className="small"><Link href="/">Video yap</Link></p>
      <div className="titlebar"><input className="title" aria-label="Akış adı" value={flow.name} maxLength={80} onChange={(e) => { setFlow({ ...flow, name: e.target.value }); setSaved(false); }} />
        <button type="button" onClick={() => save(true)}>Kopyasını oluştur</button><button type="button" className="primary" disabled={saved} onClick={() => save(false)}>{saved ? "Kaydedildi" : "Kaydet"}</button></div>
      {error && <p className="error" role="alert">{error}</p>}

      <h2>Adımlar</h2>
      <p className="muted">Sıra sabittir, çünkü doğrulama adımları atlanamaz. Kaynak uyuşmazlığı gibi sorunlarda akış onay istemeseniz de durur.</p>
      {STEPS.filter(([key]) => key !== "ses" || c.voice).map(([key, label]) => (
        <div key={key} className="link">
          <div className="row"><div className="grow"><h3>{label}</h3><span className="small muted">{WHAT[key]}</span></div>
            <label className="check"><input type="checkbox" checked={step(key).gate} onChange={(e) => setStep(key, { gate: e.target.checked })} />Onayımı bekle</label></div>
          {NOTES.includes(key) && <details><summary className="small">Ek talimat{step(key).note && " (yazılı)"}</summary><textarea aria-label={`${label} için ek talimat`} rows={3} maxLength={2000} value={step(key).note} onChange={(e) => setStep(key, { note: e.target.value })} /></details>}
          {many && NOTES.includes(key) && <label>Bağlantı<select value={step(key).connection ?? ""} onChange={(e) => setStep(key, { connection: e.target.value ? Number(e.target.value) : null })}><option value="">Genel sıradaki ilk bağlantı</option>{settings.connections.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>}
        </div>
      ))}

      <h2 className="actions">Video</h2>
      <VisualField value={c.visual} onChange={(visual) => change({ visual })} />
      <VoiceField value={c.voice} onChange={(voice) => change({ voice })} tool={settings.tools.find((t) => t.kind === "ses")} always />
      <div className="row">
        <label>Hedef süre (saniye)<input type="number" min={15} max={120} value={c.target} onChange={(e) => change({ target: Number(e.target.value) })} /></label>
        <label>Kaynak<select value={c.source} onChange={(e) => change({ source: e.target.value })}><option value="">Sohbet ve kitaplar</option><option value="sohbet">Yalnız sohbetler</option><option value="kitap">Yalnız kitap okumaları</option></select></label>
        <label>Akış nerede bitsin?<select value={c.stop_after} onChange={(e) => change({ stop_after: e.target.value })}><option value="">Video hazır olunca</option><option value="kesit">Kesit önerisinde</option><option value="senaryo">Senaryoda</option></select></label>
      </div>
      <label className="actions">Yapay zekâ erişimi<select value={c.access} onChange={(e) => change({ access: e.target.value })}><option value="">Genel ayarı kullan</option><option value="cli">CLI ile</option><option value="api">Tek API ile</option><option value="coklu">Çok yönlü</option><option value="yerel">Yerel</option></select></label>
      {!flow.builtin && <p className="actions"><button type="button" className="quiet" onClick={remove}>Bu akışı sil</button></p>}
    </div>
  );
}
