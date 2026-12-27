# Güncel durum

_Son güncelleme: 2026-12-27_

## Şu an

Telefondan takip eklendi: Video ajanı, kullanıcı isterse bağlı Telegram veya WhatsApp sohbetine aşama bildirimi gönderir. Ayrı bot yazılmadı, OpenBot'un hazır bağlantısı kullanılıyor. Rehber: `docs/telefondan-takip.md`.

İlk deneme (2026-12-27, OpenBot 0.96.7, Windows, Claude Sonnet 5.6): Video ajanı ZIP'ten aktarıldı, Telegram doğrudan sohbeti bağlandı. Ajan tohum örneği için üç sahnelik plan verdi ve tek bildirim gönderdi; kullanıcı mesajın geldiğini doğruladı.

## Son değişiklikler (2026-12-14)

- Altı ajan ve Türkçe kurulum rehberi eklendi.
- Özelleştirilebilir paketleyici, SRT dönüştürücü, testler ve örnekler eklendi.
- Animasyon 14 bölüme çıkarıldı, etkileşimli oynatıcı ve MP4 eklendi.

## Yapılacaklar

- [ ] Telefondan soru: Telegram'daki OpenBot sohbetine `Video ajanına sor: tohum-01 hangi aşamada, benden ne bekliyor?` yaz, yanıtı değerlendir.
- [ ] Telegram grubu: "Video takip" grubunu OpenBot'ta **Pazar yeri → Telegram → Sohbet bağla → Bir gruba ekle** ile bağla; grupta soru ve bildirim dene.
- [ ] WhatsApp: resmi ajanı bağla (telefonda **Ayarlar → Agents** menüsü varsa), soru ve kendiliğinden bildirimi dene. Menü yoksa numara bağlamanın engellenme riskini göz önünde tut.
- [ ] Sonuçları `docs/telefondan-takip.md` ve `progress.md` dosyalarına işle.
- [ ] Kullanıcı onaylarsa yeni sürüm yayımla. README indirme bağlantıları hâlâ v1.0.0 paketine gidiyor ve bildirim kuralını içermiyor.
