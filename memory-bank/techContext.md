# Teknik bağlam

- Python 3.10+; paketleme, altyazı ve testler yalnız standart kütüphaneyi kullanır.
- Animasyon için ayrıca Pillow, DejaVu Sans ve FFmpeg gerekir.
- Hedef: OpenBot 0.88.0 aktarım biçimi (`openbot-instance-transfer`, sürüm 1).
- Metin dosyaları UTF-8 ve LF (`.gitattributes`). `dist/`, `work/` ve `.env*` git dışıdır.

## Komutlar

Depo kökünde çalıştırın. Windows'ta `python3` yerine `py -3` kullanılabilir.

```sh
python3 -m unittest discover -s tests -v
python3 tools/package.py            # standart ZIP'i üret
python3 tools/package.py --check    # ZIP'i kaynaklarla karşılaştır
python3 tools/package.py --profile video --output dist/video-ekibi-codex.zip
python3 tools/package.py --profile senaryo --output dist/video-ekibi-antigravity.zip
python3 tools/subtitles.py examples/shotlist.json work/tohum.srt
python3 tools/animate.py            # assets/ içindeki animasyonu yeniler
```

## Bilinen tuzaklar

- Telefondan takip OpenBot'un kendi mesajlaşma özelliğine dayanır (0.88.0'da var). Bağlantı bilgisi ZIP'e konamaz. Düğme adları sürüme göre değişebilir.
- `tools/animate.py`, `player.html` dosyasını kodlama belirtmeden okuyup yazar; UTF-8 varsayılanı olmayan Windows Python'da Türkçe karakterler bozulabilir. `python -X utf8` ile çalıştırın.
- `animate.py --preview` çıktıyı sabit `/tmp/ob-detail.png` yoluna yazar; Windows'ta bu klasör olmayabilir.
- README'deki indirme bağlantıları GitHub v1.0.0 sürümüne, oynatıcı bağlantısı `hamidiye.site` adresine gider. Depodaki değişiklikler bunlara kendiliğinden yansımaz.
