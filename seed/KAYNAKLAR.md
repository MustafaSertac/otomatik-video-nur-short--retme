# Bu klasördeki verinin kaynağı

Dosyalar, Hugging Face'teki [risaleinur](https://huggingface.co/risaleinur) hesabının yayımladığı verilerden `video-ekibi seed-yaz` komutuyla üretilir. Elle düzenlemeyin.

| Dosya | İçerik | Koşul |
| --- | --- | --- |
| `kayitlar.jsonl.gz` | 2.884 kaydın başlığı, süresi ve indirme yeri | Yalnız künye bilgisi |
| `cumleler.jsonl.gz` | Kitap okumalarının cümleleri ve zamanları | CC BY 4.0, kaynak gösterilir |
| `sayfalar.jsonl.gz` | 15 kitabın basılı sayfa metni | Ticari olmayan kullanım |
| `projeler/` | Panelden bilerek kaydedilen video projeleri | Sözün kaynağına bağlı |

- Eserler Bediüzzaman Said Nursî'nindir. Sayfa metinlerinin baskısı RNK Neşriyat'a aittir.
- Kitap seslerinin koşulu iki veri kümesinde farklı yazar: birinde CC BY 4.0, diğerinde ticari olmayan kullanım. Reklamlı veya ücretli yayından önce hak sahibine sorun.
- Sohbet veri kümesinde açık bir lisans yoktur. Bu yüzden sohbetlerin metni ve sesi burada bulunmaz, stüdyo onları kaynağından indirir. Sohbetten yapılan projelerde sözün yerine kelime sırası ve metin özeti yazılır.
- Sesler ve API anahtarları depoda yoktur.
