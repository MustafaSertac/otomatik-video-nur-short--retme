# OpenBot Video Ekibi

Projenin hafızası `memory-bank/` klasöründedir. Aşağıdaki dosyalar her oturumda yüklenir:

@memory-bank/projectbrief.md
@memory-bank/systemPatterns.md
@memory-bank/techContext.md
@memory-bank/activeContext.md
@memory-bank/progress.md

Kullanıcı akışı veya belgelerle ilgili işlerde `memory-bank/productContext.md` dosyasını, görüntü ve stil işlerinde `memory-bank/visualStyles.md`, stok video ararken `memory-bank/stockSources.md` dosyasını da oku.

## Çalışma kuralları

- Kodda arama yapmadan önce her zaman `memory-bank/` dosyalarına bak; aramayı oradaki modül ve dosya adlarına göre daralt.
- Anlamlı bir iş bitince `memory-bank/activeContext.md` ve `memory-bank/progress.md` dosyalarını güncelle. Kapsam, yapı veya araçlar değiştiyse ilgili diğer dosyaları da güncelle.
- `SKILL.md` veya `openbot-transfer.json` değişirse `cargo run -p arac -- paket` ile ZIP'i yeniden üret ve `cargo test -p arac` çalıştır.
- Depo herkese açık. Parola, API anahtarı, kişisel bilgi veya özel ders içeriği yazma.
