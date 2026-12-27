# Yerel sisteme entegrasyon

[OpenBot’a hazır ZIP ile kurulum](../README.md) için bu bölüm gerekmez. Buradaki araçlar için [Rust](https://rustup.rs) kurulu olmalı; Windows’ta kurulum Visual Studio C++ araçlarını da ister. İlk komut araçları derler ve internet ister. Sunucu erişimi ve API anahtarı gerekmez.

## 1. Kaynağı alın ve denetleyin

```sh
git clone https://github.com/ahmedsaidkilic127/openbot-video-ekibi.git
cd openbot-video-ekibi
cargo run -p arac -- paket --check
cargo test -p arac
```

İlk komutun oluşturduğu klasörde çalışın. ZIP denetimi standart paketi kaynaklardan tekrar üretip her baytı karşılaştırır.

## 2. Kendi ajan grubunuzu seçin

Sadece senaryo ve kurgu istiyorsanız aşağıdaki tek komutu çalıştırın.

```sh
cargo run -p arac -- paket --only senaryo kurgu --profile video --output dist/iki-ajan.zip
```

`dist/iki-ajan.zip` dosyasını OpenBot’un Aktarım ekranından seçin. Önizlemede iki ajan olmalı. `--profile video` yalnızca Video ajanının sağlayıcı, model ve akıl yürütme ayarlarını kopyalar. Video ajanını pakete eklemez.

| Seçenek | Değer |
| --- | --- |
| `--only` | Boşlukla ayrılmış `video kesit risale senaryo stok kurgu` adlarından istedikleriniz. Verilmezse altısı da eklenir. |
| `--profile` | Aynı listedeki bir ajanın model ayarları. Verilmezse her ajan kendi ayarını korur. |
| `--output` | Özel paketin hedefi. Varsayılan özel çıktı `dist/ekibim.zip`. |
| `--check` | Aynı parametrelerle oluşturulmuş ZIP’i yazmadan doğrular. |

Hazır paketleri yeniden üretmek için depo kökünde çalıştırın.

```sh
cargo run -p arac -- paket
cargo run -p arac -- paket --profile video --output dist/video-ekibi-codex.zip
cargo run -p arac -- paket --profile senaryo --output dist/video-ekibi-antigravity.zip
```

## 3. Sahne listesini kurguya taşıyın

```sh
cargo run -p arac -- altyazi examples/shotlist.json work/tohum.srt
```

Çıktıyı kurgu programınızın altyazı kanalına aktarın. [Beklenen SRT](../examples/tohum.srt) üç bölüm içerir. İkinci bölüm 4. saniyede başlar ve 8,5. saniyede biter.

Kendi [sahne listenizi](../examples/shotlist.json) `work/shotlist.json` olarak kaydedin. `duration_sec` hedef süredir. `scenes` içindeki her sahne için 1’den başlayan sıralı `id`, film başından itibaren saniye olarak `start_sec` ve `end_sec`, ayrıca `text` zorunludur. `visual` kadraj notudur. Dönüştürücü bitişik zamanları milisaniyeye yuvarlar. Boşluk veya çakışma varsa hata verir. Her sahne tek bir altyazı oluşturur.

```sh
cargo run -p arac -- altyazi work/shotlist.json work/film.srt
```

Aynı çıktı adı tekrar kullanılırsa dosya yenilenir. Araç sesi dinlemez. Tahmini süreleri son ses kaydına göre düzeltin.

## 4. Görevleri uyarlayın

1. Örneğin kurumunuza uygun altyazı stili için [Dikey Kurgu becerisini](../agents/kurgu/skills/video-ekibi-kurgu/SKILL.md) değiştirin. Dosyanın başındaki `name` değerini ve klasör adını koruyun.
2. [Profil dosyasındaki](../openbot-transfer.json) aynı ajanın `description` alanını da güncelleyin. İki metin birbirine ters düşmemeli. Model tercihini değiştirecekseniz kendi kurulumunuzda bulunan sağlayıcı, model kimliği ve desteklenen akıl yürütme düzeyini kullanın.
3. `cargo run -p arac -- paket` ile paketi oluşturun ve testleri tekrarlayın. Özel dosyalarınızı `work/` içinde tutun. Paketleyici yalnızca aktarım tanımını ve seçilen beceri dosyalarını alır. Talimatlara yazılan bilgiler paylaşılır.
4. Ayarlar sayfasına seçenek eklemek için [ayarlar.html](../ayarlar.html) içindeki `catalog` bloğunu düzenleyin. `name` değeri mesaja ve `uretim-ayarlari.json` dosyasına aynen yazılır. İlk hazır seçim [örnek dosyayla](../examples/uretim-ayarlari.json) aynı kalmalıdır.
5. OpenBot dışındaki bir sisteme uyarlarken her SKILL.md dosyasının görev metnini ilgili rolün talimat alanına aktarın. Model ve dosya erişimini o sistemde ayrıca tanımlayın. ZIP, OpenBot aktarım biçimindedir.

[Hazır görev örnekleri](uygulama.md) · [Sorun giderme](kurulum.md)
