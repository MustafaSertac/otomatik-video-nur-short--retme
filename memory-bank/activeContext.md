# Güncel durum

_Son güncelleme: 2026-12-27_

## Şu an

Stüdyo Rust'a taşındı ve otomatik akışlar çalışıyor: konu yazılıyor, video çıkıyor. Kullanım: [docs/studyo.md](../docs/studyo.md), [docs/akislar.md](../docs/akislar.md).

## Kararlar

- Arka uç Rust (kullanıcı kararı). Eski Python sürümü `backend/` ve `studio.py` içinde karşılaştırma için duruyor; silmek için kullanıcıya sorulacak.
- Belirleyici olan sağlayıcı değil erişim yöntemi: CLI (varsayılan), tek API, çok yönlü, yerel.
- Öncelik kolay kullanım (kullanıcı isteği). Yeni özellik eklerken açılış ekranı sade kalmalı.
- Doğa videoları otomatik iner, ama önce kullanıcı izni gerekir ve ne yapıldığı ekranda anlaşılır biçimde yazar (kullanıcı isteği). Pixabay otomatik arama için kullanıcının ücretsiz anahtarını ister.
- Whisper kullanılmıyor. Ses ve zamanlı metin kaynağı Hugging Face'teki `risaleinur` hesabı.
- Sohbet metni depoya girmez, kaynağından iner. Sesler gerektikçe veya toplu iner. Projeler `seed/projeler/` klasörüne kullanıcı isterse yazılır.
- PostgreSQL 19.0, MinIO ve Redis; sürümler sabit. Elasticsearch gereksiz bulundu. Blender yok.
- Sohbetlerin 48 kHz sürümü alınır.
- Git geçmişi kullanıcı isteğiyle sıfırlandı. Uzak depo: `MustafaSertac/otomatik-video-nur-short--retme` (herkese açık, `main`); kullanıcı isteyince push yapılır.

## Sıradaki adım

- Kullanıcı Ayarlar'a Wikimedia iletişim adresini yazınca indirmeyi bu kimlikle yeniden dene (yeni kimlikle henüz denenmedi).
- Yerel Ollama modeliyle akışı bir kez dene.
- Python `backend/` ve `studio.py` silinsin mi, kullanıcıya sor.
- Pexels ve Pixabay kaynaklarını anahtar girilince dene.
- OpenBot paketi için `ayarlar.html` eklendi. Ses, görsel ve video aracı seçimi Stüdyo'nun Ayarlar ekranına da eklensin mi, kullanıcıya sor.
- README'deki v1.0.0 indirmeleri yeni ajan kurallarını içermiyor; yeni sürüm gerekir.
