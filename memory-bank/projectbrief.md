# Proje özeti

**OpenBot Video Ekibi**, bir ders kaydını veya özgün metni kısa dikey videoya (9:16) dönüştürmek için OpenBot'a içe aktarılan 6 Türkçe ajan ve 6 beceri paketidir. Bağımsız topluluk çalışmasıdır.

## Teslim edilenler

- OpenBot aktarım ZIP'i: standart, Codex ve Antigravity sürümleri
- Ajan talimatları (`agents/`) ve profilleri (`openbot-transfer.json`)
- Paketleme ve altyazı araçları, örnek proje, Türkçe belgeler
- OpenBot ajanlarının üretim araçlarını seçtiren ayarlar sayfası (`ayarlar.html`)
- Stüdyo: konudan veya seçilen sözden MP4 üreten yerel web paneli (`baslat.cmd`, `server/`, `frontend/`); yalnız Docker ile kurulum: `self-hosted/`
- İş akışını anlatan 14 bölümlük animasyon ve oynatıcı

## Kapsam dışı

OpenBot paketi; hesap, API anahtarı, kitap arşivi, özel sohbet, zamanlanmış iş veya medya aracı içermez. Ajanların MP4 üretimi, çalıştıkları ortamdaki kurgu aracına bağlıdır. Stüdyo ise kendi FFmpeg'iyle, istenirse kurduğu Blender ile üretir; animasyonu yapay zekânın yazdığı kodla çizer. Yapay ses, görsel ve video isteğe bağlıdır; kullanıcının anahtarıyla ücretli servislerde üretilir. Ses dökümü ve yayınlama kapsamında değildir.

## Temel ilkeler

- Doğrulanmamış alıntı yayımlanmaz; kaynak, lisans veya zaman değeri uydurulmaz.
- Ücretli işlem, dış servise yükleme ve yayın için önce kullanıcı izni alınır.
- Özgün dosyalar korunur.
