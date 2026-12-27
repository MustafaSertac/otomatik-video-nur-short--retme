"use client";
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { BlenderInstaller } from "@/components/BlenderPanel";
import { Progress } from "@/components/Progress";
import { api, message, VISUALS, watch, type Blender, type Job, type Run, type Settings, type Styles, type Tool, type VisualConfig } from "@/lib/api";

const TIME: Partial<Record<VisualConfig["kind"], string>> = {
  sade: "Yaklaşık 2 dakika sürer.", stok: "Söze uygun gerçek görüntüler (su, orman, gökyüzü, yağmur) aranır. İndirmeden önce size sorulur; Ayarlar sayfasında otomatik indirmeye izin verebilirsiniz.", karisik: "Yaklaşık 3 dakika sürer. Seçilen görüntüler bilgisayarınıza indirilir.",
};

/** Ücretli araç seçildiğinde hangi aracın kullanılacağını, hazır değilse ne yapılacağını söyler. */
export function ToolNote({ tool }: { tool?: Tool }) {
  if (!tool) return null;
  return tool.ready
    ? <p className="small muted">{tool.tool_name} ile üretilir ve hesabınızdan ücret alınır. Üretmeden önce ne üretileceği gösterilir ve izniniz istenir. <Link href="/ayarlar#araclar">Aracı değiştir</Link></p>
    : <p className="small">Önce <Link href="/ayarlar#araclar">Ayarlar sayfasında</Link> {tool.name.toLocaleLowerCase("tr")} aracını hazırlayın: {tool.tool_name} için {tool.options.find((o) => o.id === tool.tool)?.has_key ? "bir ses seçin" : "anahtarınızı girin"}.</p>;
}

/** Üretimin şu anki görüntüsü. Önerilenlerden kendiliğinden seçilen stil ayarda değil, adımın çıktısında durur. */
export function currentLook(run: Run): VisualConfig {
  const { kind, style } = run.config.visual;
  return { kind, style: style || (kind === "animasyon" ? run.steps.find((s) => s.step === "goruntu")?.output?.style ?? "" : ""), list: [] };
}

/** Animasyon kütüphanesini bir kez kurar. */
export function Installer({ styles, onDone }: { styles: Styles; onDone: () => void }) {
  const [job, setJob] = useState<Job | null>(null);
  const [error, setError] = useState("");
  async function install() {
    setError("");
    try { const done = await watch(await api<Job>("/styles/install", { method: "POST" }), setJob); if (done.status !== "done") setError(done.message); onDone(); } catch (e) { setError(message(e)); } finally { setJob(null); }
  }
  if (styles.installed) return null;
  return (
    <div className="panel">
      <p>Animasyon için çizim kütüphanesi bir kez kurulmalı (yaklaşık 150 MB, çizim tarayıcısı yoksa biraz daha fazla). Klasör: <code>{styles.folder}</code></p>
      {error && <p className="error" role="alert">{error}</p>}
      {job ? <Progress job={job} /> : <button type="button" className="primary" onClick={install}>Kütüphaneyi kur</button>}
    </div>
  );
}

/** Görüntü tercihi ve animasyon seçilirse stil. */
export function VisualField({ value, onChange, ask = true }: { value: VisualConfig; onChange: (value: VisualConfig) => void; ask?: boolean }) {
  const [styles, setStyles] = useState<Styles | null>(null);
  const [tools, setTools] = useState<Tool[] | null>(null);
  const animation = value.kind === "animasyon", paid = value.kind === "gorsel" || value.kind === "video";
  const load = useCallback(() => { api<Styles>("/styles").then(setStyles, () => undefined); }, []);
  useEffect(() => { if (animation && !styles) load(); }, [animation, styles, load]);
  const [blender, setBlender] = useState<Blender | null>(null);
  const solid = value.kind === "blender";
  const loadBlender = useCallback(() => { api<Blender>("/blender").then(setBlender, () => undefined); }, []);
  useEffect(() => { if (solid && !blender) loadBlender(); }, [solid, blender, loadBlender]);
  useEffect(() => { if (paid && !tools) api<Settings>("/settings").then((s) => setTools(s.tools), () => undefined); }, [paid, tools]);
  const usable = styles?.styles.filter((s) => s.durum !== "gorsel") ?? [];
  const groups = [...new Set(usable.map((s) => s.kategori))];
  const chosen = usable.find((s) => s.slug === value.style);
  const mode = value.list.length ? "liste" : value.style;
  return (
    <>
      <label>Görüntü
        <select value={value.kind} onChange={(e) => { const kind = e.target.value as VisualConfig["kind"]; onChange({ kind, style: kind === "animasyon" ? (solid ? "" : value.style) || "cop-adam" : "", list: kind === "animasyon" ? value.list : [] }); }}>
          {VISUALS.filter(([k]) => ask || k !== "sor").map(([k, label]) => <option key={k} value={k}>{label}</option>)}
        </select>
      </label>
      {TIME[value.kind] && <p className="small muted">{TIME[value.kind]}</p>}
      {solid && (
        <>
          <label>3B görüntü
            <select value={value.style} onChange={(e) => onChange({ ...value, style: e.target.value })}>
              <option value="">Hazır klipler (kurulum istemez)</option>
              <option value="ozel">Blender ile bu videoya özel çiz</option>
            </select>
          </label>
          <p className="small muted">{value.style ? "Sahneler videonun süresine ve havasına göre çizilir." : "Yaklaşık 3 dakika sürer."} Kâinat, tabiat, zaman ve ışık konularında önerilir; insan ve olay anlatımında önerilmez. <Link href="/ayarlar#blender">Ayrıntı</Link></p>
          {value.style === "ozel" && blender && <div className="panel"><BlenderInstaller data={blender} onChange={loadBlender} /></div>}
        </>
      )}
      {paid && <ToolNote tool={tools?.find((t) => t.kind === value.kind)} />}
      {animation && (
        <label>Animasyon stili
          <select value={mode} onChange={(e) => onChange(e.target.value === "liste" ? { ...value, style: "", list: ["cop-adam"] } : { ...value, style: e.target.value, list: [] })}>
            <option value="">Konuya göre önerilsin</option>
            {ask && <option value="liste">Kendi listemden sırayla</option>}
            {value.style && !styles && <option value={value.style}>{value.style === "cop-adam" ? "Çöp Adam" : value.style}</option>}
            {groups.map((g) => <optgroup key={g} label={g}>{usable.filter((s) => s.kategori === g).map((s) => <option key={s.slug} value={s.slug}>{s.ad}</option>)}</optgroup>)}
          </select>
        </label>
      )}
      {animation && value.list.length > 0 && (
        <label>Sırayla kullanılacak stiller
          <select multiple size={8} value={value.list} onChange={(e) => onChange({ ...value, list: [...e.target.selectedOptions].map((o) => o.value) })}>
            {usable.map((s) => <option key={s.slug} value={s.slug}>{s.ad}</option>)}
          </select>
          <span className="small muted">Birden çok seçmek için Ctrl tuşunu basılı tutun.</span>
        </label>
      )}
      {animation && !value.list.length && <p className="small muted">{value.style === "cop-adam" ? "Yaklaşık 8 dakika sürer. " : chosen ? `${chosen.ozet}. Sahneler baştan kodlanır: yaklaşık 15 dakika sürer ve daha çok kullanım harcar. ${chosen.durum === "veri" ? "Gerçek görüntü veya veri ister, bu konuya uymayabilir. " : ""}` : "Üç stil önerilir, seçimi siz yaparsınız. "}<Link href="/stiller">Stillere bak</Link></p>}
      {animation && styles && <Installer styles={styles} onDone={load} />}
    </>
  );
}
