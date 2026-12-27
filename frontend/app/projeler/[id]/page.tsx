"use client";
import { use, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { MediaPicker } from "@/components/MediaPicker";
import { Progress } from "@/components/Progress";
import { Share } from "@/components/Share";
import { api, active, clock, message, watch, type Asset, type Job, type Plan, type Project, type RenderResult, type Scene } from "@/lib/api";

const round = (v: number) => Math.round(v * 1000) / 1000;
const renumber = (scenes: Scene[]) => scenes.map((s, i) => ({ ...s, id: i + 1 }));

export default function Editor({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const [project, setProject] = useState<Project | null>(null);
  const [assets, setAssets] = useState<Asset[]>([]);
  const [job, setJob] = useState<Job<RenderResult> | null>(null);
  const [index, setIndex] = useState(0);
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const edits = useRef(0);
  const latest = useRef<Project | null>(null);
  const saving = useRef<Promise<unknown>>(Promise.resolve());
  const audio = useRef<HTMLAudioElement>(null);
  const clip = useRef<HTMLVideoElement>(null);

  const loadAssets = useCallback(() => api<Asset[]>("/assets").then(setAssets), []);
  useEffect(() => {
    const stop = new AbortController();
    Promise.all([api<Project>(`/projects/${id}`, { signal: stop.signal }), loadAssets()]).then(([p]) => {
      setProject(p); setJob(p.job);
      if (p.job && active(p.job)) return watch(p.job, setJob, stop.signal);
    }).catch((e) => { if (!stop.signal.aborted) setError(message(e)); });
    return () => stop.abort();
  }, [id, loadAssets]);

  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);

  useEffect(() => { latest.current = project; }, [project]);
  const touch = () => { edits.current++; setDirty(true); };
  /** Sırayla kaydeder; kayıt sürerken yazılanlar korunur. */
  const save = useCallback((range?: { start: number; end: number }) => {
    const next = saving.current.catch(() => undefined).then(async () => {
      const p = latest.current!, mark = edits.current;
      const saved = await api<Project>(`/projects/${p.id}`, { method: "PUT", json: { version: p.version, title: p.title, start: p.start, end: p.end, plan: p.plan, ...range } });
      const same = edits.current === mark;
      latest.current = same ? saved : { ...latest.current!, version: saved.version };
      setProject(latest.current);
      if (same) { setDirty(false); setError(""); }
      return saved;
    });
    saving.current = next;
    return next;
  }, []);
  useEffect(() => {
    if (!dirty) return;
    const timer = setTimeout(() => { save().catch((e) => setError(message(e))); }, 1000);
    return () => clearTimeout(timer);
  }, [dirty, project, save]);

  const voice = project?.plan.voice, start = voice ? 0 : project?.start ?? 0, duration = project?.duration ?? 0;
  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    const tick = () => {
      const player = audio.current;
      if (player) {
        const now = player.currentTime - start;
        if (now >= duration || player.ended) { player.pause(); setTime(duration); return; }
        setTime(Math.max(0, now));
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, start, duration]);

  const scenes = useMemo(() => project?.plan.scenes ?? [], [project]);
  const now = Math.max(0, scenes.findIndex((s) => time < s.end_sec) === -1 ? scenes.length - 1 : scenes.findIndex((s) => time < s.end_sec));
  const live = scenes[now];
  const shown = assets.find((a) => a.id === live?.asset_id);
  useEffect(() => {
    const video = clip.current;
    if (!video) return;
    if (playing) void video.play().catch(() => undefined); else video.pause();
  }, [playing, shown?.id]);

  if (!project) return <div className="page narrow">{error ? <p className="error" role="alert">{error}</p> : <p className="muted">Proje açılıyor</p>}</div>;

  const current = scenes[Math.min(index, scenes.length - 1)];
  const at = Math.min(index, scenes.length - 1);
  function setPlan(patch: Partial<Plan>) { setProject((p) => p && { ...p, plan: { ...p.plan, ...patch } }); touch(); }
  const setScenes = (next: Scene[]) => setPlan({ scenes: renumber(next) });
  const edit = (patch: Partial<Scene>, target = at) => setScenes(scenes.map((s, i) => (i === target ? { ...s, ...patch } : s)));

  function seek(to: number) {
    setTime(to);
    if (audio.current) audio.current.currentTime = start + to;
    setIndex(Math.max(0, scenes.findIndex((s) => to < s.end_sec)));
  }
  function toggle() {
    const player = audio.current;
    if (!player) return;
    if (playing) { player.pause(); return; }
    player.currentTime = start + (time >= duration - .05 ? 0 : time);
    player.play().catch(() => setError("Ses açılamadı. Dosyanın yerinde olduğunu kontrol edin."));
  }
  function setEnd(value: number) {
    const next = scenes[at + 1];
    if (!next || !Number.isFinite(value)) return;
    const end = round(Math.min(next.end_sec - .2, Math.max(current.start_sec + .2, value)));
    setScenes(scenes.map((s, i) => (i === at ? { ...s, end_sec: end, estimated: false } : i === at + 1 ? { ...s, start_sec: end } : s)));
  }
  function split() {
    const words = current.text.split(" "), half = Math.ceil(words.length / 2);
    if (words.length < 2) return;
    const left = words.slice(0, half).join(" "), mid = round(current.start_sec + (current.end_sec - current.start_sec) * left.length / current.text.length);
    setScenes([...scenes.slice(0, at), { ...current, end_sec: mid, text: left }, { ...current, start_sec: mid, text: words.slice(half).join(" "), estimated: true }, ...scenes.slice(at + 1)]);
  }
  function merge() {
    const next = scenes[at + 1];
    if (!next) return;
    setScenes([...scenes.slice(0, at), { ...current, end_sec: next.end_sec, text: `${current.text} ${next.text}`, verified: false }, ...scenes.slice(at + 2)]);
  }

  async function act(work: () => Promise<unknown>) {
    setBusy(true); setError("");
    try { await work(); } catch (e) { setError(message(e)); } finally { setBusy(false); }
  }
  function changeRange(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const range = { start: Number(form.get("start")), end: Number(form.get("end")) };
    if (range.start === project!.start && range.end === project!.end) return;
    if (!confirm("Sahneler yeni aralıktan baştan kurulacak. Metin ve görüntü seçimleriniz silinir. Devam edilsin mi?")) return;
    void act(async () => { audio.current?.pause(); await save(range); setIndex(0); setTime(0); });
  }
  const produce = () => act(async () => {
    if (dirty) await save();
    void watch(await api<Job<RenderResult>>(`/projects/${project.id}/render`, { method: "POST" }), setJob).catch((e) => setError(message(e)));
  });

  const pending = scenes.filter((s) => s.kind === "quote" && !s.verified).length;
  const film = (job?.status === "done" && job.id !== project.job?.id ? job.result : null) ?? project.film;
  return (
    <div className="page">
      <div className="titlebar">
        <input className="title" value={project.title} aria-label="Video adı" maxLength={160} onChange={(e) => { setProject({ ...project, title: e.target.value }); touch(); }} />
        <span className="small muted" role="status">{dirty ? "Kaydediliyor" : "Kaydedildi"}</span>
        <button type="button" className="primary" disabled={busy || active(job)} onClick={produce}>{pending ? "Taslak video üret" : "Video üret"}</button>
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {job && active(job) && <Progress job={job} onCancel={() => api(`/jobs/${job.id}/cancel`, { method: "POST" }).catch((e) => setError(message(e)))} />}
      {job?.status === "failed" && <p className="error" role="alert">Video üretilemedi. {job.message}</p>}

      {project.gaps > 0 && <p className="error">Bu aralığın içinde arşivde bulunmayan bir bölüm var. Anlam bütünlüğünü basılı metinden kontrol edin.</p>}

      {voice && <p>Söz yapay sesle okunuyor ({voice.name}). Altyazı metnini değiştirirseniz ses değişmez. <button type="button" disabled={busy || dirty} onClick={() => confirm("Kayıttaki özgün sese dönülsün mü? Altyazı zamanları da kayda göre ayarlanır.") && act(async () => { audio.current?.pause(); const back = await api<Project>(`/projects/${project.id}/voice`, { method: "DELETE" }); latest.current = back; setProject(back); setTime(0); setIndex(0); })}>Özgün sese dön</button></p>}

      <div className="editor">
        <section className="stage" aria-label="Önizleme">
          <div className="phone">
            {shown && live.fit === "contain" && <img src={`/api/assets/${shown.id}/thumb`} alt="" className="cover blur" />}
            {shown?.kind === "video" && <video key={shown.id} ref={clip} src={`/api/assets/${shown.id}/file`} muted loop playsInline poster={`/api/assets/${shown.id}/thumb`} className={live.fit} />}
            {shown?.kind === "image" && <img src={`/api/assets/${shown.id}/file`} alt="" className={live.fit} />}
            {shown && <div className="shade" style={{ opacity: project.plan.dim }} />}
            {live && (project.plan.captions || live.kind === "quote") && <p className={`caption ${live.kind}`}>{live.text}{live.kind === "quote" && live.verified && <small>{live.source_ref}</small>}</p>}
            {pending > 0 && <span className="stamp">TASLAK</span>}
          </div>
          <div className="transport">
            <button type="button" className="round" onClick={toggle} aria-label={playing ? "Durdur" : "Oynat"}>{playing ? "❚❚" : "▶"}</button>
            <span className="digits">{clock(time, true)} / {clock(duration, true)}</span>
          </div>
          <audio ref={audio} src={voice ? `/api/assets/${voice.asset_id}/file` : `/api/recordings/${project.recording_id}/audio`} preload="metadata" onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} />
        </section>

        <section className="scenes" aria-label="Sahneler">
          <div className="track">
            {scenes.map((s, i) => (
              <button key={s.id} type="button" style={{ flexGrow: s.end_sec - s.start_sec }} className={`${s.kind} ${s.asset_id ? "filled" : ""}`} aria-current={i === at ? "true" : undefined} aria-label={`Sahne ${s.id}`} onClick={() => { seek(s.start_sec); setIndex(i); }} />
            ))}
            <i style={{ left: `${(time / duration) * 100}%` }} />
          </div>
          <ol>
            {scenes.map((s, i) => (
              <li key={s.id} aria-current={i === at ? "true" : undefined} className={i === now && playing ? "now" : ""}>
                <button type="button" className="time" onClick={() => { seek(s.start_sec); setIndex(i); }} aria-label={`Sahne ${s.id}, ${clock(s.start_sec, true)}`}>{clock(s.start_sec, true)}</button>
                <textarea rows={2} value={s.text} maxLength={400} aria-label={`Sahne ${s.id} altyazısı`} onFocus={() => setIndex(i)} onChange={(e) => edit({ text: e.target.value, verified: false }, i)} />
                <span className="flags small">{s.kind === "quote" && (s.verified ? "Alıntı doğrulandı" : "Alıntı bekliyor")}{s.estimated && " Süre tahmini"}</span>
              </li>
            ))}
          </ol>
          <details className="panel">
            <summary>Kesit aralığı ve genel ayarlar</summary>
            <form className="row" onSubmit={changeRange} key={`${project.start}-${project.end}`}>
              <label>Başlangıç (sn)<input name="start" type="number" step="0.001" min={0} max={project.recording_duration} defaultValue={project.start} required /></label>
              <label>Bitiş (sn)<input name="end" type="number" step="0.001" min={0} max={project.recording_duration} defaultValue={project.end} required /></label>
              <button disabled={busy}>Aralığı değiştir</button>
            </form>
            <label className="check"><input type="checkbox" checked={project.plan.captions} onChange={(e) => setPlan({ captions: e.target.checked })} />Konuşma altyazısını göster</label>
            <label>Görüntüyü karart<input type="range" min={0} max={0.8} step={0.05} value={project.plan.dim} onChange={(e) => setPlan({ dim: Number(e.target.value) })} /></label>
            <label>Ortam sesi
              <select value={project.plan.ambience_id ?? ""} onChange={(e) => setPlan({ ambience_id: e.target.value ? Number(e.target.value) : null })}>
                <option value="">Yok</option>
                {assets.filter((a) => a.kind === "audio" && a.provider !== "elevenlabs").map((a) => <option key={a.id} value={a.id}>{a.title}</option>)}
              </select>
            </label>
            {project.plan.ambience_id && <label>Ortam sesi düzeyi: {project.plan.ambience_db} dB<input type="range" min={-40} max={-10} step={1} value={project.plan.ambience_db} onChange={(e) => setPlan({ ambience_db: Number(e.target.value) })} /></label>}
            <p className="small">Kayıt: {project.recording_title}. <a href={`/api/projects/${project.id}/srt`}>Altyazıyı indir</a>, <a href={`/api/projects/${project.id}/shotlist`}>sahne listesini indir</a>{dirty && " (son kaydedilen hâli)"}</p>
          </details>
        </section>

        <aside className="inspector" aria-label={`Sahne ${current.id} ayarları`}>
          <h2>Sahne {current.id}</h2>
          <div className="row">
            <label>Bitiş (sn)<input key={`${current.id}-${current.end_sec}`} type="number" step="0.1" defaultValue={current.end_sec} disabled={at === scenes.length - 1} onBlur={(e) => { if (Number(e.target.value) !== current.end_sec) setEnd(Number(e.target.value)); }} /></label>
            <button type="button" onClick={split} disabled={!current.text.includes(" ") || current.end_sec - current.start_sec < .6}>Böl</button>
            <button type="button" onClick={merge} disabled={at === scenes.length - 1 || current.text.length + (scenes[at + 1]?.text.length ?? 0) >= 400}>Sonrakiyle birleştir</button>
          </div>
          <label className="check"><input type="checkbox" checked={current.kind === "quote"} onChange={(e) => edit({ kind: e.target.checked ? "quote" : "speech", verified: false })} />Ayet, hadis veya kitap alıntısı</label>
          {current.kind === "quote" && (
            <div className="quote-box">
              <label>Eser, baskı ve sayfa<input value={current.source_ref} maxLength={300} onChange={(e) => edit({ source_ref: e.target.value, verified: false })} /></label>
              <label className="check"><input type="checkbox" checked={current.verified} disabled={!current.source_ref.trim()} onChange={(e) => edit({ verified: e.target.checked })} />Basılı kaynakla karşılaştırdım</label>
            </div>
          )}
          <h3>Görüntü</h3>
          <MediaPicker assets={assets} selected={current.asset_id} onPick={(asset_id) => edit({ asset_id, asset_start: 0 })}
            onAdded={async (asset_id) => { await loadAssets(); edit({ asset_id, asset_start: 0 }); }} />
          {current.asset_id !== null && (
            <div className="row">
              <label>Yerleşim<select value={current.fit} onChange={(e) => edit({ fit: e.target.value as Scene["fit"] })}><option value="cover">Ekranı doldur</option><option value="contain">Tamamını göster</option></select></label>
              {assets.find((a) => a.id === current.asset_id)?.kind === "video" && <label>Klip başlangıcı (sn)<input type="number" min={0} step={0.5} value={current.asset_start} onChange={(e) => edit({ asset_start: Math.max(0, Number(e.target.value)) })} /></label>}
              <button type="button" onClick={() => setScenes(scenes.map((s) => ({ ...s, asset_id: current.asset_id, asset_start: current.asset_start, fit: current.fit })))}>Tüm sahnelere uygula</button>
            </div>
          )}
        </aside>
      </div>

      {film && (
        <section className="film" aria-label="Üretilen video">
          <video controls preload="metadata" src={`/api/outputs/${encodeURIComponent(film.file)}`} />
          <div>
            <h2>{film.draft ? "Taslak video hazır" : "Video hazır"}</h2>
            <p className="muted">{clock(film.duration, true)}, {(film.bytes / 1e6).toLocaleString("tr-TR", { maximumFractionDigits: 1 })} MB, 1080×1920</p>
            {film.version !== project.version || dirty ? <p>Bu video, projenin önceki hâlinden üretildi.</p> : null}
            <p className="row"><a className="button primary" href={`/api/outputs/${encodeURIComponent(film.file)}?download=true`}>MP4 indir</a>
              <a className="button" href={`/api/outputs/${encodeURIComponent(film.srt)}?download=true`}>SRT indir</a>
              <a className="button" href={`/api/outputs/${encodeURIComponent(film.credits)}?download=true`}>Kaynak listesi</a></p>
          </div>
        </section>
      )}
      {!dirty && !voice && <Share key={project.version} id={project.id} />}
    </div>
  );
}
