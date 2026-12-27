"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { use, useCallback, useEffect, useRef, useState } from "react";
import { Again, type Mode } from "@/components/Again";
import { COLORS, FitBadge } from "@/components/BlenderPanel";
import { Progress } from "@/components/Progress";
import { currentLook, VisualField } from "@/components/VisualField";
import { active, api, clock, message, number, RUN_STATUS, STEPS, type Run, type RunStep, type Scene, type Shot3d, type StepName, type VisualConfig } from "@/lib/api";

/** Onay beklerken kullanıcıya ne yapacağını söyler. */
const TODO: Record<StepName, string> = {
  konu: "Aranacak ifadeler uygunsa onaylayın.", kesit: "Dinleyin ve videoda kullanılacak bölümü seçin.", kaynak: "Sözü kitapla karşılaştırıp onaylayın.",
  senaryo: "Okuyun, isterseniz üzerine yazarak düzeltin. Sözün kendisi değişmez.", kontrol: "İtirazları okuyup karar verin.",
  ses: "Sesi dinleyin, uygunsa onaylayın.", goruntu: "Görüntü istediğiniz gibiyse onaylayın.", uretim: "Videoyu onaylayın.", teslim: "Videoyu izleyin. Değişmesini istediğiniz bir şey varsa Revize et düğmesine basın.",
};

type Panel = { run: Run; step: RunStep; pending: boolean; choice: Record<string, unknown>; setChoice: (value: Record<string, unknown>) => void; extra?: React.ReactNode };
type Candidate = { recording_id: number; start: number; end: number; text: string; title: string; reason: string; recording_title: string; page: number | null };

function Clip({ run, step, pending, choice, setChoice }: Panel) {
  const list = (step.output?.candidates ?? []) as Candidate[];
  const chosen = (choice.choice as number | undefined) ?? step.output?.choice;
  if (!list.length) return <p className="blank">Uygun yer bulunamadı.</p>;
  return (
    <fieldset disabled={!pending}>
      <legend>“{run.topic}” için kesitler</legend>
      {list.map((c, i) => (
        <label key={`${c.recording_id}-${c.start}`} className="choice">
          <input type="radio" name="kesit" checked={chosen === i} onChange={() => setChoice({ choice: i })} />
          <div>
            <strong>{c.title}</strong> <span className="muted small">{[c.recording_title, c.page && `sayfa ${c.page}`, `${Math.round(c.end - c.start)} saniye`].filter(Boolean).join(", ")}</span>
            <p>{c.text}</p>
            <p className="small muted">{c.reason}</p>
            <audio controls preload="none" src={`/api/recordings/${c.recording_id}/audio#t=${c.start},${c.end}`} />
          </div>
        </label>
      ))}
    </fieldset>
  );
}

function Script({ run, step, pending, choice, setChoice }: Panel) {
  const o = step.output, scenes = (o?.scenes ?? []) as Scene[], ideas = (choice.ideas ?? {}) as Record<string, string>;
  const drawn = run.config.visual.kind !== "sade"; // Sade zeminde sahne fikri kullanılmaz.
  return (
    <>
      <label>Başlık<input value={(choice.title as string | undefined) ?? o.title} disabled={!pending} maxLength={90} onChange={(e) => setChoice({ ...choice, title: e.target.value })} /></label>
      <label>Açıklama<textarea rows={3} value={(choice.description as string | undefined) ?? o.description} disabled={!pending} maxLength={600} onChange={(e) => setChoice({ ...choice, description: e.target.value })} /></label>
      <table className={drawn ? "words ideas" : "words"}>
        <thead><tr><th>Zaman</th><th>Altyazı (özgün söz)</th>{drawn && <th>Sahne fikri</th>}</tr></thead>
        <tbody>{scenes.map((s) => (
          <tr key={s.id}><td>{clock(s.start_sec, true)}{s.estimated && <span className="small muted"><br />tahmini</span>}</td><td>{s.text}</td>
            {drawn && <td>{pending ? <textarea rows={2} aria-label={`${s.id}. sahne fikri`} value={ideas[s.id] ?? s.visual} maxLength={380} onChange={(e) => setChoice({ ...choice, ideas: { ...ideas, [s.id]: e.target.value } })} /> : s.visual}</td>}</tr>
        ))}</tbody>
      </table>
      {o.glossary?.length > 0 && <><h3>Kelime açıklamaları</h3><ul className="small">{o.glossary.map((g: { word: string; meaning: string }) => <li key={g.word}><strong>{g.word}</strong>: {g.meaning}</li>)}</ul></>}
      {run.project_id && <p className="actions small"><Link href={`/projeler/${run.project_id}`}>Altyazı bölmelerini ve zamanları düzenleyicide değiştir</Link></p>}
    </>
  );
}

type Clip = { asset_id: number | null; first: number; last: number; title: string; credit: string; thumb?: string | null; page_url?: string; provider_name?: string; license?: string; query?: string; duration?: number | null };
/** Videonun nereden, hangi aramayla ve hangi lisansla geldiğini gösterir. */
function ClipInfo({ a, image }: { a: Clip; image?: string | null }) {
  return (
    <>
      {image && <img src={image} alt="" loading="lazy" referrerPolicy="no-referrer" />}
      <strong>Sahne {a.first === a.last ? a.first : `${a.first}-${a.last}`}</strong>
      <span className="small">{a.title.length > 90 ? `${a.title.slice(0, 90)}…` : a.title}</span>
      {a.query && <span className="small muted">Aranan: {a.query}</span>}
      <span className="small muted">{a.provider_name ? `${a.provider_name}, ${a.license}` : a.credit}{a.duration ? `, ${Math.round(a.duration)} sn` : ""}</span>
      {a.page_url && <a className="small" href={a.page_url} target="_blank" rel="noreferrer">Sitede gör</a>}
    </>
  );
}

/** Ücretli işten önce: neyin, hangi araçla üretileceği. */
function Paid({ o, amount }: { o: { tool_name: string; model: string; price: string }; amount: string }) {
  return <p>{o.tool_name} ({o.model}) ile <strong>{amount}</strong> üretilecek. Ücret {o.tool_name} hesabınızdan alınır; <a href={o.price} target="_blank" rel="noreferrer">güncel fiyatlara bakın</a>. İzin vermeden istek gönderilmez.</p>;
}

function Speech({ run, step }: Panel) {
  const o = step.output;
  if (!o) return null;
  if (o.ask_paid) return <><Paid o={o} amount={`${number(o.letters)} harflik ses`} /><p className="small">Ses: {o.voice_name || o.voice}. Altyazı metni aynen okunur ve bunun için {o.tool_name} sunucusuna gönderilir. Videonun açıklamasında sesin yapay olduğu yazar.</p></>;
  if (o.kind === "ozgun") return <p>Kayıttaki özgün ses kullanılıyor.</p>;
  return (
    <>
      <p>Söz yapay sesle okundu: {o.name}, {Math.round(o.duration)} saniye.{o.estimated > 0 && ` ${o.estimated} altyazının zamanı tahmini; düzenleyicide kontrol edin.`}</p>
      <audio className="wide" controls preload="metadata" src={`/api/assets/${o.asset_id}/file`} />
      <p className="small"><Link href={`/projeler/${run.project_id}`}>Düzenleyicide aç</Link></p>
    </>
  );
}

type Shot = { first: number; last: number; prompt: string; seconds: number; asset_id?: number };
const span = (a: { first: number; last: number }) => `Sahne ${a.first === a.last ? a.first : `${a.first}-${a.last}`}`;

function Look({ run, step, pending, choice, setChoice }: Panel) {
  const o = step.output;
  const asked = (choice.visual as VisualConfig | undefined) ?? { ...run.config.visual, kind: "animasyon", style: "cop-adam", list: [] };
  useEffect(() => { if (pending && o?.ask && !choice.visual) setChoice({ visual: asked }); });
  if (!o) return null;
  if (o.ask) return <VisualField value={asked} onChange={(visual) => setChoice({ visual })} ask={false} />;
  if (o.suggest) return (
    <fieldset disabled={!pending}>
      <legend>Bu metne uyan stiller</legend>
      {o.suggest.map((s: { slug: string; ad: string; ozet: string; neden: string }) => (
        <label key={s.slug} className="choice"><input type="radio" name="stil" checked={choice.style === s.slug} onChange={() => setChoice({ style: s.slug })} /><div><strong>{s.ad}</strong><p className="small muted">{s.ozet}</p><p>{s.neden}</p></div></label>
      ))}
      <p className="small"><Link href="/stiller">Bütün stilleri gör</Link></p>
    </fieldset>
  );
  if (o.library) return <p>Sahnelere kendi görüntülerinizi <Link href={`/projeler/${run.project_id}`}>düzenleyicide seçin</Link>, sonra bu sayfaya dönüp onaylayın.</p>;
  if (o.kind === "animasyon") return <><p>{o.name} stilinde örnek kareler. Alt bölüm altyazı için boş bırakıldı.</p><img className="frames" src={`/api/runs/${run.id}/frames?v=${encodeURIComponent(step.updated)}`} alt="Animasyonun zaman sırasıyla örnek kareleri" /></>;
  if (o.ask_paid) {
    const skip = (choice.skip as number[] | undefined) ?? [], picks = o.picks as Shot[], left = picks.filter((p) => !skip.includes(p.first));
    const total = left.reduce((a, p) => a + p.seconds, 0);
    return (
      <fieldset disabled={!pending}>
        <legend>Üretilecek {o.kind === "video" ? "videolar" : "görseller"}</legend>
        <Paid o={o} amount={o.kind === "video" ? `${left.length} video, toplam ${total} saniye` : `${left.length} görsel`} />
        <p className="small">İstemediğinizin işaretini kaldırın; o sahnede sade zemin kullanılır. Tarifler İngilizcedir, çünkü araçlar İngilizceyi daha iyi anlar.</p>
        {picks.map((p) => <label key={p.first} className="choice"><input type="checkbox" checked={!skip.includes(p.first)} onChange={(e) => setChoice({ ...choice, skip: e.target.checked ? skip.filter((n) => n !== p.first) : [...skip, p.first] })} />
          <div><strong>{span(p)}</strong>{p.seconds > 0 && <span className="small muted"> {p.seconds} saniye</span>}<p lang="en">{p.prompt}</p></div></label>)}
      </fieldset>
    );
  }
  if (o.made) return (
    <>
      <p className="small">{o.tool_name} ({o.model}) ile üretildi. Yayınlamadan önce her birine bakın; yapay zekâ yanlış veya uygunsuz ayrıntı çizebilir.</p>
      {o.refused.length > 0 && <ul className="small">{o.refused.map((r: string) => <li key={r}>{r}</li>)}</ul>}
      <ul className="grid wide">{(o.made as Shot[]).map((a) => <li key={a.first} className="card tall">
        {o.kind === "video" ? <video controls muted preload="metadata" src={`/api/assets/${a.asset_id}/file`} /> : <img src={`/api/assets/${a.asset_id}/file`} alt={a.prompt} loading="lazy" />}
        <strong>{span(a)}</strong></li>)}</ul>
      <p className="actions small"><Link href={`/projeler/${run.project_id}`}>Düzenleyicide değiştir</Link></p>
    </>
  );
  if (o.ask_download) {
    const skip = (choice.skip as number[] | undefined) ?? [];
    return (
      <fieldset disabled={!pending}>
        <legend>İndirilecek videolar</legend>
        <p className="small">Sahnelerin sözüne bakıp aşağıdaki kelimeleri aradım ve ücretsiz kullanılabilen bu videoları seçtim. Henüz hiçbiri indirilmedi. İstemediğinizin işaretini kaldırın; o sahnede sade zemin kullanılır.</p>
        <ul className="grid wide">{o.picks.map((a: Clip) => <li key={a.first} className="card"><ClipInfo a={a} image={a.thumb} />
          <label className="check"><input type="checkbox" checked={!skip.includes(a.first)} onChange={(e) => setChoice({ ...choice, skip: e.target.checked ? skip.filter((n) => n !== a.first) : [...skip, a.first] })} />İndir</label></li>)}</ul>
        <label className="check"><input type="checkbox" checked={choice.always === true} onChange={(e) => setChoice({ ...choice, always: e.target.checked })} />Bundan sonra sormadan indir (Ayarlar sayfasından kapatılır)</label>
      </fieldset>
    );
  }
  if (o.kind === "blender") return (
    <>
      <p><FitBadge fit={o.fit} /> Videonun yüzde {Math.round(o.share * 100)} kadarına uygun 3B sahne bulundu. {o.custom ? "Onaylayınca Blender ile çizilir." : "Hazır klipler kullanılır."}</p>
      {o.custom && o.share > 0 && <img className="frames" src={`/api/runs/${run.id}/frames3d?v=${encodeURIComponent(step.updated)}`} alt="Seçilen 3B sahnelerin örnek kareleri" />}
      <ul className="grid wide">{o.shots.map((s: Shot3d) => <li key={s.first} className="card">{!o.custom && s.scene && <video className="clip3d" src={`/api/blender/${s.scene}/clip`} preload="metadata" controls muted playsInline aria-label={s.name} />}
        <strong>{s.name}</strong><span className="small muted">Sahne {s.first === s.last ? s.first : `${s.first}–${s.last}`}, {Math.round(s.seconds)} saniye{s.scene && `, ${COLORS[s.color] ?? s.color}`}</span><span className="small">{s.why}</span></li>)}</ul>
    </>
  );
  if (o.kind === "stok") return (
    <>
      {o.assets.length > 0 && <p className="small">Bu videolar bilgisayarınıza indirildi ve Görseller sayfasına eklendi.</p>}
      <ul className="grid wide">{o.assets.map((a: Clip) => <li key={a.first} className="card"><ClipInfo a={a} image={`/api/assets/${a.asset_id}/thumb`} /></li>)}</ul>
      <p className="actions small"><Link href={`/projeler/${run.project_id}`}>Düzenleyicide değiştir</Link></p>
    </>
  );
  return <p>Sahneler sade, renk geçişli zeminle üretilir.</p>;
}

function Delivery({ run, step, extra }: Panel) {
  const o = step.output;
  const older = (run.films ?? []).filter((f) => f.file !== o?.file);
  if (!o?.file) return null;
  return (
    <div className="result">
      <video controls preload="metadata" src={`/api/outputs/${o.file}`} />
      <div>
        <p className="prose">{o.description}</p>
        <p className="small muted">{Math.round(o.duration)} saniye, ses düzeyi {number(o.loudness)} LUFS, {number(Math.round(o.bytes / 1e5) / 10)} MB</p>
        <p className="actions"><a className="button primary" href={`/api/outputs/${o.file}?download=true`}>Videoyu indir</a><a className="button" href={`/api/outputs/${o.srt}?download=true`}>Altyazı</a><a className="button" href={`/api/outputs/${o.credits}?download=true`}>Açıklama ve kaynak</a></p>
        {extra}
        {older.length > 0 && <details><summary className="small">Önceki sürümler ({older.length})</summary><ul className="small">{older.map((f, i) => <li key={f.file}><a href={`/api/outputs/${encodeURIComponent(f.file)}`} target="_blank" rel="noreferrer">{older.length - i}. sürüm</a>, {Math.round(f.duration)} saniye, <a href={`/api/outputs/${encodeURIComponent(f.file)}?download=true`}>indir</a></li>)}</ul></details>}
      </div>
    </div>
  );
}

function Detail(p: Panel) {
  const o = p.step.output;
  switch (p.step.step) {
    case "konu": return o ? <p>Arşivde aranan ifadeler: {o.queries.join(", ")}</p> : null;
    case "kesit": return o ? <Clip {...p} /> : null;
    case "kaynak": return o ? <><p>{o.ref ? `Kaynak: ${o.ref}. ${o.checked ?? 0} cümle basılı sayfayla karşılaştırıldı.` : o.note}</p>{o.missing?.length > 0 && <><h3>Sayfada birebir bulunamayan cümleler</h3><ul className="small">{o.missing.map((m: string) => <li key={m}>{m}</li>)}</ul></>}</> : null;
    case "senaryo": return o ? <Script {...p} /> : null;
    case "kontrol": return o ? (o.ok ? <p>Başlık, açıklama ve sahneler özgün söze uygun bulundu.</p> : <ul className="small">{o.issues.map((i: { where: string; problem: string; fix: string }) => <li key={i.where + i.problem}><strong>{i.where}</strong>: {i.problem} Öneri: {i.fix}</li>)}</ul>) : null;
    case "ses": return <Speech {...p} />;
    case "goruntu": return <Look {...p} />;
    case "uretim": return o ? <p>Video üretildi: {Math.round(o.duration)} saniye.</p> : null;
    case "teslim": return <Delivery {...p} />;
  }
}

export default function RunPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const router = useRouter();
  const [run, setRun] = useState<Run | null>(null);
  const [open, setOpen] = useState<StepName | null>(null);
  const [choice, setChoice] = useState<Record<string, unknown>>({});
  const [note, setNote] = useState("");
  const [visual, setVisual] = useState<VisualConfig | null>(null);
  const [again, setAgain] = useState<Mode | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const version = useRef(0);

  const take = useCallback((next: Run) => {
    if (next.version !== version.current) { version.current = next.version; setChoice({}); setNote(""); setVisual(null); setOpen(null); setAgain(null); }
    setRun(next);
  }, []);
  const refresh = useCallback(() => api<Run>(`/runs/${id}`).then(take, (e) => setError(message(e))), [id, take]);
  useEffect(() => { void refresh(); const timer = setInterval(() => { if (!document.hidden) void refresh(); }, 1200); return () => clearInterval(timer); }, [refresh]);

  if (!run) return <div className="page narrow">{error ? <p className="error" role="alert">{error}</p> : <p className="muted">Üretim açılıyor</p>}</div>;
  const shown = open ?? run.step;
  const step = run.steps.find((s) => s.step === shown);
  const pending = run.status === "onay" && run.step === shown;
  const skipped = Array.isArray(choice.skip) && choice.skip.length === step?.output?.picks?.length;
  const needsStyle = shown === "goruntu" && step?.output?.suggest && !choice.style;

  async function act(path: string, body?: unknown) {
    setBusy(true); setError("");
    try { take(await api<Run>(`/runs/${id}${path}`, { method: "POST", json: body ?? {} })); } catch (e) { setError(message(e)); await refresh(); } finally { setBusy(false); }
  }
  async function remove() {
    if (!confirm("Bu üretimin kaydı silinsin mi? Proje ve videolar kalır.")) return;
    try { await api(`/runs/${id}`, { method: "DELETE" }); router.push("/"); } catch (e) { setError(message(e)); }
  }
  const used = run.steps.flatMap((s) => s.used), tokens = used.reduce((a, u) => a + u.input + u.output, 0), cost = used.reduce((a, u) => a + (u.cost ?? 0), 0);

  return (
    <div className="page narrow">
      <p className="small"><Link href="/">Video yap</Link></p>
      <h1>{run.topic}</h1>
      <p><span className={`state ${run.status}`}>{RUN_STATUS[run.status]}</span> <span className="muted small">{run.flow_name}</span></p>
      <ol className="steps">
        {STEPS.filter(([key]) => key !== "ses" || run.config.voice).map(([key, label]) => {
          const s = run.steps.find((x) => x.step === key);
          return <li key={key}><button type="button" className={s?.status ?? ""} disabled={!s} aria-pressed={shown === key} onClick={() => { setOpen(key); setNote(""); }}><strong>{label}</strong><span>{s?.status === "onay" ? "bekliyor" : s?.status === "hata" ? "durdu" : s?.status === "suruyor" ? "sürüyor" : s?.seconds ? `${Math.max(1, Math.round(s.seconds))} sn` : ""}</span></button></li>;
        })}
      </ol>
      {error && <p className="error" role="alert">{error}</p>}
      {run.status === "suruyor" && run.job && active(run.job) && <Progress job={run.job} onCancel={() => act("/cancel")} />}
      {run.message && run.status !== "suruyor" && <p className={run.status === "durdu" ? "error" : ""} role="status">{run.message}</p>}
      {(run.status === "durdu" || run.status === "iptal") && <p className="actions"><button type="button" className="primary" disabled={busy} onClick={() => act("/resume", { version: run.version })}>Sürdür</button></p>}

      {step && (
        <section aria-label={STEPS.find(([k]) => k === shown)?.[1]}>
          {pending && !run.message && <p className="todo">{TODO[shown]}</p>}
          <Detail run={run} step={step} pending={pending} choice={choice} setChoice={setChoice} extra={run.status !== "suruyor" && (again
            ? <Again key={again} runId={run.id} mode={again} onStart={take} onClose={() => setAgain(null)} />
            : <p className="actions"><button type="button" onClick={() => setAgain("revize")}>Revize et</button><button type="button" onClick={() => setAgain("yeni")}>Yeniden üret</button></p>)} />
          {pending && <p className="actions decide"><button type="button" className="primary" disabled={busy || needsStyle} onClick={() => act(`/steps/${shown}/approve`, { version: run.version, choice })}>{shown === "teslim" ? "Videoyu onayla" : step.output?.ask_download ? "İzin ver ve indir" : step.output?.ask_paid ? (skipped ? "Üretmeden sürdür" : "İzin ver ve üret") : "Onayla ve sürdür"}</button>
            {shown === "ses" && step.output?.ask_paid && <button type="button" disabled={busy} onClick={() => act("/steps/ses/approve", { version: run.version, choice: { original: true } })}>Özgün sesle sürdür</button>}
            <button type="button" className="quiet" disabled={busy} onClick={() => act("/cancel")}>Üretimi iptal et</button></p>}
          {run.status !== "suruyor" && shown === "ses" && step.output && !(pending && step.output.ask_paid) && (
            <p className="actions"><button type="button" disabled={busy} onClick={() => act("/steps/ses/redo", { version: run.version, note: "" })}>Sesi yeniden üret</button> <span className="small muted">Önce izniniz istenir. Görüntü ve video adımları da yenilenir. Başka bir ses için önce <Link href="/ayarlar#araclar">Ayarlar</Link> sayfasından seçin.</span></p>
          )}
          {run.status !== "suruyor" && step.status !== "suruyor" && !["kaynak", "ses", "uretim", "teslim"].includes(shown) && (
            <details className="panel">
              <summary>{shown === "kesit" ? "Başka öner" : shown === "goruntu" ? "Stili değiştir veya notla yeniden yap" : "Notla yeniden yap"}</summary>
              <label>Ne değişsin?<textarea rows={3} value={note} maxLength={2000} onChange={(e) => setNote(e.target.value)} placeholder={shown === "goruntu" ? "3. sahnede kişi daha büyük olsun" : "Daha kısa ve bir benzetme içeren bir yer olsun"} /></label>
              {shown === "goruntu" && !step.output?.ask && <VisualField value={visual ?? currentLook(run)} onChange={setVisual} ask={false} />}
              <button type="button" disabled={busy} onClick={() => act(`/steps/${shown}/redo`, { version: run.version, note, choice: shown === "goruntu" && visual ? { visual } : {} })}>Yeniden yap</button>
              <p className="small muted actions">Bu adımdan sonraki adımlar da yenilenir.</p>
            </details>
          )}
        </section>
      )}
      <details className="panel small">
        <summary>Kullanım: {number(tokens)} belirteç{cost > 0 && `, ${number(Math.round(cost * 100) / 100)} dolar`}</summary>
        <table className="words"><tbody>{run.steps.flatMap((s) => s.used.map((u, i) => <tr key={`${s.step}-${i}`}><td>{STEPS.find(([k]) => k === s.step)?.[1]}</td><td>{u.connection}, {u.model}</td><td>{u.input + u.output > 0 && `${number(u.input)} giriş, ${number(u.output)} çıkış, `}{Math.round(u.seconds)} sn</td></tr>))}</tbody></table>
        {run.status !== "suruyor" && <button type="button" className="quiet" onClick={remove}>Üretim kaydını sil</button>}
      </details>
    </div>
  );
}
