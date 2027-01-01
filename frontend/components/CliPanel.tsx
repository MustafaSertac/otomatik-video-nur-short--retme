"use client";
import { useCallback, useEffect, useState } from "react";
import { api, message, type Cli, type Connection, type Settings } from "@/lib/api";

const label = (p: Cli) => (p.signed ? "Oturum açık" : p.installed ? "Oturum kapalı" : "Kurulu değil");

/** CLI yönteminde yapay zekâyı seçtirir; eksik olan adımı bulup sırayla yaptırır. */
export function CliPanel({ chosen, onChosen, children }: { chosen?: Connection; onChosen: (s: Settings) => void; children: React.ReactNode }) {
  const [list, setList] = useState<Cli[] | null>(null);
  const [error, setError] = useState("");
  const [waiting, setWaiting] = useState<"" | "kur" | "giris">("");
  const look = useCallback(() => api<Cli[]>("/cli").then(setList, (e) => setError(message(e))), []);
  useEffect(() => { void look(); }, [look]);
  const p = list?.find((x) => x.protocol === chosen?.protocol);
  const finished = waiting === "kur" ? p?.installed : waiting === "giris" ? p?.signed : false;
  useEffect(() => { if (finished) setWaiting(""); }, [finished]);
  // Program yeni kurulduysa bağlantı satırı da yenilenir.
  const stale = !!p?.installed && !chosen?.program;
  useEffect(() => { if (stale) api<Settings>("/settings").then(onChosen, () => {}); }, [stale]); // eslint-disable-line react-hooks/exhaustive-deps
  // Açılan penceredeki iş bitince sonraki adım kendiliğinden gelir.
  useEffect(() => {
    if (!waiting) return;
    let stop = false, timer: ReturnType<typeof setTimeout>;
    const again = () => { timer = setTimeout(() => void look().then(() => { if (!stop) again(); }), 3000); };
    again();
    return () => { stop = true; clearTimeout(timer); };
  }, [waiting, look]);
  async function choose(protocol: string) { setError(""); setWaiting(""); try { onChosen(await api<Settings>(`/cli/${protocol}`, { method: "POST" })); } catch (e) { setError(message(e)); } }
  async function open(what: "kur" | "giris") { setError(""); try { await api(`/cli/${p!.protocol}/${what}`, { method: "POST" }); setWaiting(what); } catch (e) { setError(message(e)); } }
  if (!list) return error ? <p className="error" role="alert">{error}</p> : <p className="muted">Bu bilgisayardaki yapay zekâ programları aranıyor</p>;
  const ready = list.find((x) => x.signed);
  const step = !p ? 0 : !p.installed ? 1 : !p.signed ? 2 : 3;
  const command = (text: string) => <p className="small muted">{p?.docker ? <>self-hosted klasöründe açtığınız terminalde çalıştırın: <code>{text}</code></> : <>Çalışacak komut: <code>{text}</code></>}</p>;
  return (
    <>
      <fieldset><legend>Hangi yapay zekâyı kullanacaksınız?</legend>
        <div className="methods">{list.map((x) => <label key={x.protocol}><input type="radio" name="program" checked={x.protocol === chosen?.protocol} onChange={() => choose(x.protocol)} />{x.name}<span className="small">{x.about}</span><span><span className={`fit ${x.signed ? "onerilir" : "olur"}`}>{label(x)}</span></span></label>)}</div>
      </fieldset>
      {p && !p.signed && ready && <p className="small">{ready.name} bu bilgisayarda kurulu ve oturumu açık. Beklemek istemezseniz onu seçin.</p>}
      {p && <ol className="guide" aria-live="polite">
        <li className={step > 1 ? "ok" : ""}><h3>{step > 1 ? `${p.name} kurulu` : `${p.name} programını kurun`}</h3>
          {step === 1 && <><p className="small">Gereken: {p.plan}. {p.window ? "Düğme ayrı bir pencere açar ve resmî kurulumu başlatır. Bitince bu sayfa kendiliğinden sonraki adıma geçer." : "Komut bitince “Yeniden denetle” düğmesine basın."}</p>
            {command(p.install)}
            <p className="actions">{p.window && <button type="button" className="primary" onClick={() => open("kur")}>Kurulumu başlat</button>} <a className="button" href={p.site} target="_blank" rel="noreferrer">Resmî sayfa</a></p></>}</li>
        <li className={step > 2 ? "ok" : ""}><h3>{step > 2 ? "Oturum açık" : "Hesabınızla oturum açın"}</h3>
          {step === 2 && <>{p.note && <p className="error">{p.note}</p>}
            <p className="small">{p.docker ? "Komut bir bağlantı verir; tarayıcınızda açıp oturum açın." : "Açılan pencere sizi tarayıcıya yönlendirir veya hesap seçmenizi ister."} Parolanızı stüdyoya yazmazsınız, stüdyo onu görmez.</p>
            {command(p.login)}
            <p className="actions">{p.window && <button type="button" className="primary" onClick={() => open("giris")}>Oturum aç</button>}</p></>}</li>
        <li><h3>Deneyin</h3>{step === 3 ? <><p className="small">“Dene” düğmesi küçük bir soru sorar. Yanıt gelirse video yapmaya başlayabilirsiniz.{p.protocol === "opencode-cli" && " Önce “Model ve sınırlar” bölümünden model seçin. Ücretsiz modellerin sınırı çabuk dolar, bazıları gönderilen metni saklayabilir."}</p>{children}{p.window && <p className="small actions">Yanıt gelmiyorsa aboneliğiniz bitmiş veya anahtarınızın süresi dolmuş olabilir. <button type="button" className="quiet" onClick={() => open("giris")}>Hesabı değiştir</button></p>}</> : <p className="small muted">Önceki adımlar bitince açılır.</p>}</li>
      </ol>}
      {step > 0 && step < 3 && <p className="row"><span className="grow small" role="status">{waiting ? "Açılan pencerede işlemi tamamlayın. Durum birkaç saniyede bir denetleniyor." : ""}</span><button type="button" className="quiet" onClick={() => void look()}>Yeniden denetle</button></p>}
      {error && <p className="error" role="alert">{error}</p>}
    </>
  );
}
