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

`openbot-transfer.json` + 6 `SKILL.md` → `tools/package.py` → `video-ekibi.zip` (7 dosya, bayt düzeyinde tekrarlanabilir).

## Bozulmaması gerekenler

- Ajan anahtarları ve sırası `package.py` içindeki `KEYS` ile aynı olmalı.
- Beceri yolu `agents/<anahtar>/skills/video-ekibi-<anahtar>/SKILL.md`; dosya başındaki `name` klasör adıyla eşleşmeli.
- Ajanın `description` alanı 1–2000 karakter olmalı ve `SKILL.md` ile çelişmemeli. Eşlik otomatik denetlenmez, ikisi elle birlikte güncellenir.
- `routines` ve `memories` boş; `files`, `avatar`, `settings`, `shared` `null`; `signedIn` boş kalmalı. Böylece kişisel veri pakete girmez.
- Beceri veya profil değişirse `video-ekibi.zip` yeniden üretilmeli, yoksa test başarısız olur.

## Sahne listesi

`shotlist.json`: `id` 1'den sıralı; `start_sec` / `end_sec` film zamanı; sahneler boşluksuz ve çakışmasız; son sahne `duration_sec` ile biter; her sahne tek altyazıdır. `tools/subtitles.py` bunları denetler.

## Üretim ayarları

`ayarlar.html` tek dosyadır; sunucu ve dış kaynak kullanmaz. Seçeneklerin tek kaynağı içindeki `catalog` JSON bloğudur. Çıktı: Video'ya yapıştırılan mesaj veya `uretim-ayarlari.json` (`ses`, `dokum`, `gorsel`, `video`, `senaryo`; değerler görünen adlardır, "Diğer" serbest metindir).

- Video dosyayı yazar ve iletir; Kesit, Senaryo, Stok ve Kurgu uyar. Kural hem `SKILL.md` hem `description` içindedir ve test edilir.
- Ayar izin sayılmaz. Araç bağlı değilse ajan bildirir, sormadan başkasına geçmez.
- OpenBot'un `settings` alanı kullanılmaz, `null` kalır. Senaryo seçimi ajanın modelini değiştirmez; kullanıcı Model ekranından seçer.
- Seçeneklerde sürüm numarası yok; markalar kalıcı, sürümler sık değişiyor. Sora kapatıldığı için yok.

## Animasyon

`tools/animate.py` (`CH` bölüm listesi) + `tools/player.html` şablonu → `assets/akis.gif`, `akis.mp4`, `akis.html`. `assets/akis.html` üretilen dosyadır; değişiklik şablonda yapılır.
