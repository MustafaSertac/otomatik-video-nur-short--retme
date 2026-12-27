"use client";
import { useCallback, useEffect, useState } from "react";
import { Progress } from "@/components/Progress";
import { active, api, message, size, watch, type Blender, type Fit, type Job } from "@/lib/api";

export const FITS: Record<Fit, string> = { onerilir: "Önerilir", olur: "Olabilir", onerilmez: "Önerilmez" };
export const COLORS: Record<string, string> = { safak: "şafak", gunduz: "gündüz", aksam: "akşam", gece: "gece" };
export function FitBadge({ fit }: { fit: Fit }) { return <span className={`fit ${fit}`}>{FITS[fit]}</span>; }

/** Kullanıma göre öneri: 3B sahne nerede işe yarar, nerede yaramaz. */
const USES: [string, Fit, Fit, string][] = [
  ["Kâinat, gökyüzü, deniz, dağ, yağmur", "onerilir", "onerilir", "3B derinlik en çok burada fark eder."],
  ["Tohum, ağaç, zaman, ışık, yol benzetmeleri", "onerilir", "onerilir", "Hazır sahneler bu benzetmeler için yapıldı."],
  ["Belli renk veya süre istenen video", "olur", "onerilir", "Klibin rengi sabittir, Blender videoya göre çizer."],
  ["Çok sayıda veya acele video", "onerilir", "onerilmez", "Klip beklemeden kullanılır, Blender her videoyu yeniden çizer."],
  ["İnsan, konuşma, olay anlatımı", "onerilmez", "onerilmez", "3B sahnelerde insan yoktur. Çöp Adam daha uygundur."],
  ["Soyut açıklama, tanım, uzun izah", "onerilmez", "onerilmez", "Görüntü sözün önüne geçer. Sade zemin daha uygundur."],
];

/** Blender'ı kurar, kurulumu izler ve kaldırır. */
export function BlenderInstaller({ data, onChange, removable = false }: { data: Blender; onChange: () => void; removable?: boolean }) {
  const [job, setJob] = useState<Job | null>(null);
  const [error, setError] = useState("");
  const follow = useCallback(async (first: Job) => {
    try { const done = await watch(first, setJob); if (done.status === "failed") setError(done.message); } catch (e) { setError(message(e)); } finally { setJob(null); onChange(); }
  }, [onChange]);
  // Sayfa kurulum sürerken açıldıysa ilerleme yine görünür.
  useEffect(() => { if (data.job && active(data.job) && !job) void follow(data.job); }, [data.job]); // eslint-disable-line react-hooks/exhaustive-deps
  async function install() { setError(""); try { void follow(await api<Job>("/blender/install", { method: "POST" })); } catch (e) { setError(message(e)); } }
  async function remove() { setError(""); try { await api("/blender", { method: "DELETE" }); onChange(); } catch (e) { setError(message(e)); } }
  return (
    <>
      <p><FitBadge fit={data.advice.level} /> {data.advice.text}</p>
      {error && <p className="error" role="alert">{error}</p>}
      {job ? <Progress job={job} onCancel={() => void api(`/jobs/${job.id}/cancel`, { method: "POST" }).catch((e) => setError(message(e)))} />
        : data.installed ? <p className="row"><span className="grow">{data.own ? `Blender ${data.version} kurulu.` : "Bilgisayarınızdaki Blender kullanılıyor (.env dosyasındaki BLENDER_EXE)."}</span>
          {removable && data.own && <button type="button" className="quiet" onClick={() => confirm("Stüdyonun kurduğu Blender bu bilgisayardan silinsin mi? Videolarınız ve hazır klipler kalır.") && remove()}>Kaldır</button>}</p>
          : data.installable ? <><button type="button" className={data.advice.level === "onerilir" ? "primary" : ""} onClick={install}>Blender&apos;ı indir ve kur ({size(data.download)})</button>
            <p className="small muted actions">Resmî siteden (download.blender.org) sürüm {data.version} iner, özeti doğrulanır. Açılınca yaklaşık 1 GB yer tutar. Yalnız stüdyonun klasörüne kurulur: <code>{data.folder}</code></p></>
            : <p className="small muted">Otomatik kurulum yalnız Windows&apos;ta var. Blender {data.version} kurup <code>.env</code> dosyasına <code>BLENDER_EXE</code> yolunu yazın.</p>}
    </>
  );
}

/** Ayarlar sayfasındaki bölüm. */
export function BlenderPanel() {
  const [data, setData] = useState<Blender | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => { api<Blender>("/blender").then(setData, (e) => setError(message(e))); }, []);
  useEffect(load, [load]);
  if (!data) return <p className={error ? "error" : "muted"}>{error || "Açılıyor"}</p>;
  return (
    <>
      <p>12 hazır klip kurulum istemez, hemen kullanılır. Blender kurarsanız aynı sahneler her videonun süresine ve havasına göre yeniden çizilir.</p>
      <BlenderInstaller data={data} onChange={load} removable />
      <h3>Hangi videoda önerilir?</h3>
      <div className="scroll"><table className="words"><thead><tr><th>Konu</th><th>Hazır klip</th><th>Blender ile çizim</th><th>Neden</th></tr></thead>
        <tbody>{USES.map(([use, ready, own, why]) => <tr key={use}><td>{use}</td><td><FitBadge fit={ready} /></td><td><FitBadge fit={own} /></td><td className="small">{why}</td></tr>)}</tbody></table></div>
      <p className="small muted actions">Her üretimde ayrıca o söze bakılır. Uygun sahne azsa stüdyo durup “önerilmez” der ve size sorar.</p>
      <details><summary>Hazır sahneleri izle</summary>
        <ul className="grid wide">{data.scenes.map((s) => <li key={s.slug} className="card">{s.clip && <video className="clip3d" src={`/api/blender/${s.slug}/clip`} preload="metadata" controls muted loop playsInline aria-label={s.ad} />}<strong>{s.ad}</strong><span className="small muted">{s.ozet}</span></li>)}</ul></details>
    </>
  );
}
