# Stüdyoyu Docker ile kurma

Yalnız Docker gerekir; Rust, Node.js ve FFmpeg kurulmaz. Windows, Linux ve sunucuda aynı biçimde çalışır. İmaj yalnız 64 bit Intel/AMD işlemciler içindir.

## Kurulum

[Docker Desktop](https://www.docker.com/products/docker-desktop/) kurun (Linux'ta Docker Engine yeterli). Depoyu indirip `self-hosted` klasöründe çalıştırın:

```sh
docker compose up -d --wait
```

Windows'ta aynı klasördeki `baslat.cmd` dosyasına çift tıklayabilirsiniz. Sonra <http://localhost:3000> adresini açın. Parolalar ilk açılışta üretilir. Docker açıldıkça stüdyo da kendiliğinden başlar.

Hazır imaj indirilemezse Docker onu depodaki koddan derler; bu 10 dakikadan uzun sürebilir.

## Yapay zekâyı bağlama

| Yöntem | Ne yapmalı? |
| --- | --- |
| Claude aboneliği | `docker compose exec studyo claude-baglan` komutunu bir kez çalıştırıp oturum açın |
| ChatGPT (Codex), OpenCode | Panelde **Ayarlar → CLI ile** bölümünden seçip ekrandaki komutları çalıştırın |
| API anahtarı | Paneldeki **Ayarlar** sayfasına girin |
| Ollama, LM Studio | Bilgisayarda açık olsun; panelde adres `127.0.0.1` olarak kalır. Linux'ta programın Docker ağından gelen bağlantıyı kabul etmesi gerekir |

## Ayarlar

İsteğe bağlıdır. `self-hosted/.env` dosyasına yazıp `docker compose up -d` komutunu yeniden çalıştırın.

| Ayar | Anlamı |
| --- | --- |
| `STUDYO_PORT=3001` | Panelin bağlantı noktası; `baslat.cmd` ile kurulan stüdyo da açıksa değiştirin |
| `ARSIV_KLASORU=D:/dersler` | Kendi ses ve dökümleriniz. Panelde klasör yolu olarak `/arsiv` yazın |
| `SES_KLASORU=E:/sesler` | İndirilen seslerin yeri (tamamı yaklaşık 120 GB). İlk açılıştan önce seçin |

## Güncelleme ve yedek

```sh
docker compose pull
docker compose up -d --wait
```

Projelerin yedeği:

```sh
docker compose exec postgres pg_dump -U video_ekibi -Fc -f /tmp/yedek.dump video_ekibi
docker compose cp postgres:/tmp/yedek.dump yedek.dump
```

Videolar ve görüntüler `veri` birimindedir: `docker compose cp studyo:/veri/studio ./studyo-yedek`. Kapatmak için `docker compose down` kullanın; `-v` eklerseniz bütün veriler silinir.

## Bilmeniz gerekenler

- Panelde giriş ekranı yoktur, bu yüzden yalnız kurulduğu bilgisayardan açılır. Ağa veya internete açmayın.
- Kök klasördeki `baslat.cmd` ile kurulan stüdyodan ayrıdır; projeler, sesler ve anahtarlar ortak değildir.
- Ekran kartı kullanılmaz; video işlemciyle çizilir ve kodlanır. Çöp Adam için fark etmez. Kütüphane stilleri 3B yerine düz çizimle hazırlanır, görünüşleri örneklerden farklı olabilir. Bu stilleri asıl hâliyle istiyorsanız kök klasördeki `baslat.cmd` kurulumunu kullanın.
- Hazır 3B klipler çalışır. Özel Blender çizimi yalnız `baslat.cmd` kurulumunda vardır.
- Altyazılarda Segoe UI ve Georgia yerine Noto Sans ve Noto Serif kullanılır.
