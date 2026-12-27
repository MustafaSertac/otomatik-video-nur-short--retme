# Telefondan takip: Telegram ve WhatsApp

Video üretiminin aşamalarını telefonunuzdan izleyin, soru sorun ve onay verin. Bağlantıyı OpenBot sağlar. Bu paket ayrı bir bot, hesap veya anahtar içermez; herkes bağlantıyı kendi OpenBot'unda bir kez kurar.

Adımlar OpenBot 0.88.0 ve sonraki sürümlerin [mesajlaşma belgesine](https://github.com/openbot-hub/openbot/blob/HEAD/docs/messaging.md) göre yazıldı. Video ajanının Telegram doğrudan sohbetine bildirim göndermesi OpenBot 0.96.7 ile denendi. Grup ve WhatsApp adımları henüz denenmedi. Düğme adları sürüme göre değişebilir.

## Hangisini seçmeliyim?

| İhtiyacınız | Seçenek | Dosya sınırı |
| --- | --- | --- |
| Birkaç kişi birlikte takip edecek | [Telegram grubu](#telegram) | 20 MB |
| Yalnız ben takip edeceğim | [Telegram doğrudan sohbet](#telegram) veya [WhatsApp ajanı](#whatsapp-ajanı) | Telegram 20 MB, WhatsApp 16 MB (resim 5 MB) |
| Grup mutlaka WhatsApp'ta olacak | [WhatsApp'a numara bağlama](#whatsappa-numara-bağlama) | 64 MB |

Emin değilseniz Telegram ile başlayın.

## Telegram

OpenBot hesabınız ve **Server settings** içinde bilgisayarınıza verilmiş bir ad gerekir.

1. Takip için ayrı bir Telegram grubu açın. Bot gruptaki bütün mesajları alır.
2. OpenBot'ta **Marketplace → Apps → Telegram** ekranını açın. **Connect Telegram** düğmesi varsa seçin.
3. Grup için **Add to a group**, tek kişi için **Open a direct chat** seçin. Bağlantı 15 dakika geçerlidir. Botu Telegram'dan elle eklerseniz grup bağlanmaz.
4. Telegram Orchestrator için bir model seçip **Add agent** deyin. Bu ajan mesajları ekipteki doğru ajana iletir.
5. Grupta deneyin: `@meetOpenBot Video ajanına sor: ders-01 hangi aşamada?`

Onay istekleri **Approve** ve **Deny** düğmeleriyle gelir. Yalnız işi isteyen kişi yanıtlayabilir.

## WhatsApp ajanı

WhatsApp'ın resmi yoludur. Yalnız siz yazabilirsiniz, gruplarda çalışmaz.

1. Telefonda **WhatsApp → Ayarlar → Agents → Add an agent** yolunu açın, ad verin ve API anahtarını kopyalayın. Bu menü yoksa Telegram'ı veya numara bağlamayı kullanın.
2. OpenBot'ta **Marketplace → Apps → WhatsApp → Connect WhatsApp** ekranına anahtarı yapıştırın. Anahtarı başka bir yere yazmayın.
3. Yanıtlayacak ajan olarak **Video**'yu seçin.
4. WhatsApp'ta bu ajana yazın: `ders-01 hangi aşamada?`

Onay için `1`, ret için `2` yazın. Bu sohbet uçtan uca şifreli değildir.

## WhatsApp'a numara bağlama

> Bu yol resmi olmayan bir istemci kullanır. WhatsApp, otomatik gördüğü numarayı kısıtlayabilir veya engelleyebilir. Kişisel numaranızı değil, yalnız OpenBot için ayırdığınız bir numarayı bağlayın.

1. **Marketplace → Apps → WhatsApp** ekranında **Link a number as a device** seçeneğini açın. Eski sürümlerde adı **Legacy** ile başlar.
2. **Link WhatsApp** deyin ve **A number only for OpenBot** seçin.
3. **QR code** seçip telefonda **Bağlı cihazlar → Cihaz bağla** ile okutun. **Pairing code** ile de bağlanabilirsiniz.
4. WhatsApp Orchestrator için model seçip **Add agent** deyin.
5. **Who can write** altında yalnız iş verebilecek kişi ve grupları ekleyin.
6. Grupta bağlı numaradan bahsederek (`@`) veya onun mesajını yanıtlayarak yazın.

Onay için `1`, ret için `2` yazın.

## Bildirimleri açma

Bağlantı tek başına bildirim göndermez. OpenBot'ta **Video** ajanına kendi sohbet adınızla yazın:

> ders-01 için aşama bildirimlerini Telegram'daki "Video takip" grubuna gönder. Aşama bitince, onayım gerekince, hata olunca ve teslimde kısa mesaj yaz. Dosya gönderme.

WhatsApp için sohbetin yerini "WhatsApp'taki … grubu" olarak değiştirin. Örnek bildirim:

> **ders-01 · sürüm 1 · Senaryo bitti**
> Sırada: Dikey Kurgu
> Sizden beklenen: üç açılıştan birini seçin

Taslağı da görmek isterseniz "Taslak videoyu da bu gruba gönderebilirsin" diye açıkça izin verin. Dosya sınırı aşılırsa ajan küçük bir önizleme önerir veya dosyanın yerini yazar.

Durdurmak için Video ajanına `ders-01 bildirimlerini kapat` yazın.

## Telefondan yazılabilecekler

Telegram grubunda başına `@meetOpenBot` ekleyin.

- `Video ajanına sor: ders-01 hangi aşamada, benden ne bekliyor?`
- `Video ajanına ilet: ders-01 için ikinci açılışı seçtim.`
- `stop` (botun mesajını yanıtlayarak, süren isteği durdurur)

Mesajlaşma sohbeti, OpenBot'taki eski konuşmalarınızı kendiliğinden görmez. Bu yüzden proje kodunu her mesajda yazın.

## Güvenlik

- Telegram grubuna yazabilen herkes ajanlara iş verebilir. Yalnız izleyecek kişilerin mesaj gönderme iznini grup ayarlarından kapatın.
- Bağlı sohbetten iş alan ajanlara **Full access** vermeyin. Bu ayarda komutlar sorulmadan çalışır.
- Özel ders kaydını, kişisel bilgiyi ve parolayı gruba göndermeyin.

## Sorun giderme

| Belirti | Kontrol |
| --- | --- |
| Bot yanıt vermiyor | OpenBot'un çalıştığı bilgisayar veya sunucu açık olmalı. Telegram'da bilgisayar kapalıyken yazılan mesaj kaybolur, yeniden gönderin. |
| Bot "sohbet bağlı değil" diyor | Botu OpenBot'taki bağlantıyla yeniden ekleyin. |
| Grup OpenBot'ta "kaldırıldı" görünüyor | Telegram grubu süper gruba dönüşmüş olabilir. **Link a chat** ile yeniden bağlayın. |
| Yanıt var, bildirim gelmiyor | Video ajanına sohbet adını yazıp "bağlı sohbetleri listele" deyin. WhatsApp ajanı sohbetine kendiliğinden bildirim gönderimi doğrulanmadı; gelmezse durumu oradan sorun. |
| WhatsApp anahtarı kabul edilmiyor | WhatsApp'ta yeni anahtar oluşturup **Connect again** ile yapıştırın. |

[Kuruluma dön](../README.md) · [Hazır görev örnekleri](uygulama.md)
