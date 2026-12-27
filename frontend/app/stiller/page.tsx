"use client";
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { Installer } from "@/components/VisualField";
import { api, message, type Styles } from "@/lib/api";

const SITE = "https://lemomo-ai.github.io/lemo-opuscar/styles";

export default function StylesPage() {
  const [data, setData] = useState<Styles | null>(null);
  const [group, setGroup] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => api<Styles>("/styles").then(setData, (e) => setError(message(e))), []);
  useEffect(() => { void load(); }, [load]);
  const groups = [...new Set(data?.styles.map((s) => s.kategori))];
  const shown = data?.styles.filter((s) => group === "" || (group === "onerilen" ? s.onerilen : s.kategori === group));
  return (
    <div className="page">
      <h1>Animasyon stilleri</h1>
      <p className="muted">Çöp Adam hazır setle çizilir ve en hızlısıdır. Diğerlerinde yapay zekâ sahneleri stilin kurallarına göre baştan kodlar.</p>
      {error && <p className="error" role="alert">{error}</p>}
      {data && <Installer styles={data} onDone={load} />}
      <label className="scope actions">Göster<select value={group} onChange={(e) => setGroup(e.target.value)}><option value="">Bütün stiller</option><option value="onerilen">Bu metinlere yakışanlar</option>{groups.map((g) => <option key={g}>{g}</option>)}</select></label>
      <ul className="styles">
        {shown?.map((s) => (
          <li key={s.slug}>
            {s.poster ? <img src={`/api/styles/${s.slug}/poster`} alt="" loading="lazy" /> : <div className="none" />}
            <h3>{s.ad}</h3>
            <p>{s.ozet}</p>
            <p className="small muted">{s.durum === "gorsel" ? "Kilitli: görsel üreten bir servis ister" : s.films ? `${s.films} filmde kullanıldı` : "Henüz denenmedi"}{s.durum === "veri" && ". Gerçek görüntü veya veri ister"}{s.agir && ". Çizimi uzun sürebilir"}{s.no > 0 && <>. <a href={`${SITE}/${s.slug}/`} target="_blank" rel="noreferrer">Örnek film</a></>}</p>
            {s.durum !== "gorsel" && <p><Link className="button" href={`/?stil=${s.slug}`} aria-label={`${s.ad} stiliyle video yap`}>Video yap</Link></p>}
          </li>
        ))}
      </ul>
      <p className="small muted">Stiller: <a href="https://github.com/lemomo-ai/lemo-opuscar" target="_blank" rel="noreferrer">Lemo-Opuscar</a>. Kural kitapları ticari olmayan lisanslıdır; onlarla yaptığınız filmler sizindir.</p>
    </div>
  );
}
