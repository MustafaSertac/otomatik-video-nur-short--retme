# Sistem yapısı

## Ajan hattı

| Anahtar | Ajan | Başlıca çıktılar |
| --- | --- | --- |
| `video` | Video (yönetici) | `project.json`, görev dağılımı, son kontrol |
| `kesit` | Kesit | `SECIM.json`, `kesit.mp3`, `kesit_transkript.json` |
| `risale` | Risale Doğrulama | `tags.json`, `sources.md` |
| `senaryo` | Senaryo | `shotlist.json`, `sound_plan.md` |
| `stok` | Stok Video Üretme | `HANDOFF.json` |
| `kurgu` | Dikey Kurgu | MP4 ve SRT, araç yoksa kurgu planı |

Her geçişte proje kodu ve sürüm taşınır. Kaynak değişirse eski doğrulama geçersizdir.

## Paketleme

`openbot-transfer.json` + 6 `SKILL.md` → `arac paket` (`tools/src/package.rs`) → `video-ekibi.zip` (7 dosya, bayt düzeyinde tekrarlanabilir).

## Bozulmaması gerekenler

- Ajan anahtarları ve sırası `package.rs` içindeki `KEYS` ile aynı olmalı.
- Beceri yolu `agents/<anahtar>/skills/video-ekibi-<anahtar>/SKILL.md`; dosya başındaki `name` klasör adıyla eşleşmeli.
- Ajanın `description` alanı 1–2000 karakter olmalı ve `SKILL.md` ile çelişmemeli. Eşlik otomatik denetlenmez, ikisi elle birlikte güncellenir.
- `routines` ve `memories` boş; `files`, `avatar`, `settings`, `shared` `null`; `signedIn` boş kalmalı. Böylece kişisel veri pakete girmez.
- Beceri veya profil değişirse `video-ekibi.zip` yeniden üretilmeli, yoksa test başarısız olur.

## Sahne listesi

`shotlist.json`: `id` 1'den sıralı; `start_sec` / `end_sec` film zamanı; sahneler boşluksuz ve çakışmasız; son sahne `duration_sec` ile biter; her sahne tek altyazıdır. `arac altyazi` (`tools/src/subtitles.rs`) bunları denetler.

## Üretim ayarları (OpenBot paketi)

Stüdyo'nun Ayarlar ekranından (`frontend/app/ayarlar`) ayrıdır; ikisi veri paylaşmaz.

`ayarlar.html` tek dosyadır; sunucu ve dış kaynak kullanmaz. Seçeneklerin tek kaynağı içindeki `catalog` JSON bloğudur. Çıktı: Video'ya yapıştırılan mesaj veya `uretim-ayarlari.json` (`ses`, `dokum`, `gorsel`, `video`, `senaryo`; değerler görünen adlardır, "Diğer" serbest metindir).

- Video dosyayı yazar ve iletir; Kesit, Senaryo, Stok ve Kurgu uyar. Kural hem `SKILL.md` hem `description` içindedir ve test edilir.
- Ayar izin sayılmaz. Araç bağlı değilse ajan bildirir, sormadan başkasına geçmez.
- OpenBot'un `settings` alanı kullanılmaz, `null` kalır. Senaryo seçimi ajanın modelini değiştirmez; kullanıcı Model ekranından seçer.
- Seçeneklerde sürüm numarası yok; markalar kalıcı, sürümler sık değişiyor. Sora kapatıldığı için yok.

## Stüdyo

`frontend/` (Next.js, 3000) → `/api/*` → `server/src/http.rs` (Rust, axum, 8000) → `server/src/modules/`:

| Modül | Görev |
| --- | --- |
| `archive`, `transcripts`, `books` | Döküm okuma, cümle ve sayfa araması, kesit önerisi |
| `hub`, `seed` | Ses ve sohbet metnini indirme, MinIO; `seed/` üretme ve yükleme |
| `ai`, `settings` | Bağlantılar, `ask`, harcama sınırı; `.env` anahtarları |
| `cli` | Claude, Codex ve OpenCode programları: bulma, oturum denetimi, kurulum ve giriş penceresi, çağrı |
| `flows`, `steps` | Akış durumu ve 9 adım: konu, kesit, kaynak, senaryo, kontrol, ses (yalnız yapay ses seçiliyse), görüntü, üretim, teslim. İstemler `server/prompts/` |
| `tools` | Ücretli araçlar: ElevenLabs; OpenAI, Google, FLUX, Runway. Seçim `meta.araclar`, anahtar `TOOL_KEY_*` |
| `align` | Altyazı bölmelerini sesteki duraklamalarla eşler |
| `styles`, `animate` | 99 stil + Çöp Adam (`server/kits/`), film kodu üretme, denetleme, çizme |
| `blender` | 3B sahneler: hazır klipler, isteğe bağlı Blender kurulumu, ölçüm, çizim (`server/kits/blender/`) |
| `projects`, `share` | Sahne planı, sürüm çakışması, SRT; projeyi `seed/projeler/` klasörüne yazma ve alma |
| `stock`, `render`, `jobs` | Stok ve lisans kaydı; MP4; iş kuyruğu (şeritler: genel, video, ses, toplu, zeka, cizim, arac) |

- **Yapay zekâ seçer, kod doğrular.** Yalnız verilen numaralardan seçer; saniye, alıntı, kaynak veya lisans yazamaz. Altyazı özgün sözle kelimesi kelimesine aynıdır.
- Yapay zekânın aracı yoktur: dosya, komut ve internet kapalı. Film kodunu yapılandırılmış yanıt olarak döndürür, dosyayı stüdyo yazar. (Plandaki dosya araçlarından bilerek vazgeçildi.)
- İnsan hareketi `server/kits/hareket.js` ile hesaplanır, bütün stiller kullanabilir. Çöp Adam seti her çekimi önce görünmez tuvalde oynatıp kişilerin yolundan adımları planlar; film kodu bacak oynatmaz. `denetle.mjs` ayrıca `hareket.png` (art arda kareler) üretir.
- Kütüphane stillerinde film iki dosyadır: `parcalar.js` (yeniden kullanılan çizimler, `FILM` içermez) ve `film.js` (sahneler). İlk onaylı filmin parçaları `setler/<stil>/parcalar.js` olur (`styles::kit`); sonraki filmde yalnız `film.js` istenir. Düzeltme filmin kendi kopyasına yapılır, set değişmez. Tek dosyalı eski `setler/<stil>/film.js` (`old_kit`) açılışta veya filmden önce `animate::split` ile ayrılır: `server/kits/parcala.mjs` kodu TypeScript ile çözümler (panelin `node_modules` klasöründen), yeniden yazmadan taşır, iki hâl 7 anda aynı kareyi çizmezse dosya çıkmaz. Başarısızsa `ayrilamadi.txt` yazılır ve sonraki filmde parçaları yapay zekâ ayırır. Çöp Adam bunun dışındadır.
- 3B sahnelerde yapay zekâ Blender kodu yazmaz; `sahneler.json` listesinden sahne ve renk seçer, kod süreyi ve tekrarı denetler. `Visual.kind="blender"`, `style` boşsa hazır klip, `"ozel"` ise kurulu Blender. Uygun sahne payı yüzde 40'ın altındaysa her modda durur ("önerilmez").
- Blender sürümü ve SHA-256 özeti `blender.rs` içinde sabittir; `araclar/blender` klasörüne açılır, kaldırma yalnız oraya dokunur. Öneri etiketi önce ekran kartına, kurulumdan sonra ölçülen kare süresine bakar.
- `sahneler.py` değişirse özel çizimlerin önbelleği kendiliğinden geçersiz olur, hazır klipler ise elle yeniden çizilir. EEVEE'de gölge en pahalı hesaptır: `GOLGELI` ve `GOLGESIZ_AD` listeleri bu yüzden var.
- Film düzeltmeleri `[{eski, yeni}]` parçaları olarak istenir, dosya yeniden yazdırılmaz; en çok 4 tur. Kurulum hataları (`animate::setup_error`) yapay zekâya gönderilmez, akış durur.
- Çizim tarayıcısı `STYLE_LIBRARY_DIR/.tarayici` içindedir; Node çizim komutları `styles::node` ile açılır. `styles::install` her filmden önce çağrılır, eksik tarayıcıyı kurar.
- Tam otomatikte de durulan yerler: kaynak uyuşmazlığı, ikinci gözün itirazı, bozuk çıktı, sınır.
- Ücretli üretim her seferinde izin ister (`ask_paid`); "hep izin ver" seçeneği bilerek yoktur. Üretilen dosya izin kodu, model ve tarifin özetiyle saklanır; sürdürmede yeniden ödenmez.
- Ücretli fotoğraflar 4'erli eş zamanlı istenir, videolar sırayla (`steps::together`, kullanıcı isteği). Durdurucu hatada yenisi başlamaz, yoldakiler beklenip kaydedilir.
- Kodlayıcı üretimin başında bir kez seçilir (`render::encoder`); `ffmpeg::card` açılışta NVENC, QSV ve AMF'yi gerçekten dener. `meta.kodlayici`: `otomatik` (ilk değer) veya `islemci`.
- Yapay ses `plan.voice` içindedir: süre ve sahne zamanları ona göredir, `origin` kayıttaki zamanları tutar. Yalnız `set_voice` ve `drop_voice` değiştirir. Yapay içerik video açıklamasında yazar.
- Araç anahtarı yalnız servisin kendi adresine gider; dosya sunucusuna ve yönlendirmeye gitmez. `TOOL_TEST_ADDRESS` yalnız testler içindir ve yerel adres dışında yok sayılır.
- Biten adımlar kalıcıdır; bir adım yenilenirse sonrakiler geçersiz olur. Yeniden açılışta **Sürdür**.
- CLI programları `cli::PROGRAMS` listesindedir; kurulum ve giriş komutları sabittir, panel yalnız hangisinin açılacağını seçer. Yeni program, araçlarının tamamen kapandığı doğrulanmadan eklenmez; Antigravity bu yüzden yok. Gemini CLI kişisel hesaplara kapandı.
- Codex: salt okunur kum havuzu, kapalı araçlar (`CODEX_OFF`), API anahtarıyla bağlıysa reddedilir. OpenCode: bütün izinler `deny`; tek veritabanı kullandığı için çağrılar kilitle sıralanır; sınır dolunca hata vermeden beklediği için günlüğü izlenir (`opencode_watch`); oturum kaydı iş bitince silinir.
- Claude CLI alt sürecinden `ANTHROPIC_API_KEY` çıkarılır, yoksa ücretli API'ye geçebilir. Panelden serbest komut yazılamaz.
- `seed/` ve `share`: sohbet metni, anahtar veya yerel dosya yolu yazılmaz. Sohbet projesinde kelime aralığı ve özet durur. Kayıtlar numarayla değil `path` ile eşlenir.
- Projenin videoları `projects::films` ile bulunur (`jobs` ve eski kayıtlar için `run_steps`). Revize ve yeniden üretme (`flows::redo`) önceki videoyu silmez; `fresh` çizimi eskisinden değil baştan başlatır. Animasyon stili değişirse çizim her durumda baştan başlar; stil belirtilmezse son filmin stili sürer.
- Kitaplık klasörleri (`folders` tablosu, `assets.folder_id`) tek düzeydir ve yalnız görünümdür: dosya diskte taşınmaz, klasör silinince dosya kalır. Arama, süzme ve sıralama panelde yapılır (`frontend/lib/library.ts`). Kaynak ve lisans yalnız `provider='upload'` dosyalarda düzeltilir (`stock::edit`).
- Altyazı rengi `render::light_band` ile zeminin parlaklığına göre seçilir.
- Yalnız animasyon `cizim` şeridini bekler; sade ve stok görüntü beklemez. Şeritte en çok 4 film birlikte kodlanır; sayı `meta.film_sayisi` (`jobs::films`, ilk değer 2). Kare çizimi ve film çizimi `animate::drawing` kilidiyle tek tek yapılır. Film sahnelere bölünüp ayrı ajanlara verilmez: kişi ve stil tutarlılığı bozulur.
- Doğrulanmamış alıntı varsa çıktı TASLAK damgalıdır; metin veya kaynak değişince doğrulama düşer.
- Her görüntünün lisans kaydı vardır. İndirme yalnız kullanıcı seçince, akışta izin verince veya otomatik indirme ayarı açıkken (`meta.indirme`, ilk değer kapalı) izinli adreslerden yapılır. Ne arandığı, site ve lisans kullanıcıya gösterilir. Doğa videoları Wikimedia'dan gelir; ayrıntı [stockSources.md](stockSources.md).
- API yalnız yerel adrese yanıt verir; hata iletilerine adres veya anahtar yazılmaz.
- Arama: `tsv` sütunu uygulamada üretilir (`archive`), GIN ile bulunur. En çok 5.000 aday puanlanır.
- Önbellek (`cache.rs`): süreç belleği (30 sn) → Redis (1 saat) → PostgreSQL. Dizini değiştiren kod commit'ten sonra geçersiz kılar. Redis yoksa arama sürer; Redis'te kalıcı veri veya kuyruk yoktur.
- `segments.gap=1`: bu cümlenin önünde arşivde olmayan bölüm var; otomatik kesit bu sınırı geçmez.
- `recordings.ready=0`: dizinde var, sesi inmedi. Özeti tutmayan ses hazır sayılmaz.
- Testler geçici veritabanı ve klasör kurar; gerçek veriye, `.env` dosyasına dokunmaz.

## Docker kurulumu

`self-hosted/`: `Dockerfile` (derleme bağlamı depo kökü), tek başına çalışan `docker-compose.yml`, `baslat.cmd`, `claude-baglan`. Belge: `docs/docker.md`. Kök `docker-compose.yml` ile proje adı, birim ve parolalar ayrıdır.

- `ayar` servisi `video-ekibi ayar-yaz` ile `/veri/.env` dosyasını ve parolaları üretir; diğer servisler parolayı `/parola` biriminden okur. Stüdyo `--docker` ile başlar: servis açmaz, panel derlemez.
- İmaj değişkenleri: `STUDIO_ENV` (.env yeri), `STUDIO_SECRETS`, `STUDIO_NO_GPU=1`, `STUDIO_HOST_ADDRESS`. Sonuncusu yerel yapay zekâ isteğini konteynerden bilgisayara yönlendirir (`ai::reach`); kayıtlı adres `127.0.0.1` kalır.
- `STUDIO_NO_GPU=1` iken film kodunda WebGL ve three.js yasaktır (`animate::needs_card`): işlemciyle bir kare 18 saniyeyi aşabiliyor.
- CLI programları imaja konmaz, kalıcı birime kurulur: Claude için `claude-baglan`, hepsi için panelin gösterdiği `docker compose exec` komutları (`cli::shown`, `config::docker`).
- Panel yalnız `127.0.0.1` adresine açılır, çünkü giriş ekranı yoktur. Panel `/api` isteğini yalnız `localhost` veya `127.0.0.1` adıyla gelirse iletir (`next.config.ts`, `has`); iletirken `Host` değiştiği için API yabancı adı göremez. Denetim `proxy.ts` ile yapılmaz, büyük yüklemeleri keser.
- İmaj `.github/workflows/studyo-imaji.yml` ile yalnız elle veya `studyo-v*` etiketiyle yayımlanır (`ghcr.io/mustafasertac/video-ekibi-studyo`, amd64).

## Animasyon

`arac akis` (`tools/src/animate.rs`, `CHAPTERS` bölüm listesi) + `tools/player.html` şablonu → `assets/akis.gif`, `akis.mp4`, `akis.html`. `assets/akis.html` üretilen dosyadır; değişiklik şablonda yapılır.
