<p align="center"><img src="simge.png" width="96" alt="Win Bar Desktop"></p>

# Win Bar Desktop

[English](README.md) · **Türkçe**

### [⬇ WinBarDesktop.exe dosyasını indir](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe)

Windows 10/11, 64 bit · tek dosya, yaklaşık 71 MB · kurulum ve .NET gerekmez

Win Bar Desktop, Windows 10/11 için bir masaüstü kabuğu katmanıdır: görev çubuğunun yerini alan bir rıhtım, bir başlatıcı, bir denetim merkezi ve masaüstü araçları; hepsi tek, küçük bir WPF programında.

![Masaüstü: saat, hava kartı ve rıhtım](docs/desktop.png)

| Başlatıcı | Denetim merkezi |
|---|---|
| ![Başlatıcı](docs/launcher.png) | ![Denetim merkezi](docs/control-center.png) |

| Hesap makinesi | 14 günlük tahmin |
|---|---|
| ![Hesap makinesi](docs/calculator.png) | ![Tahmin](docs/forecast.png) |

## Özellikler

- **Rıhtım** – ince kenarlı üç cam ada (uygulamalar düğmesi · uygulamalar · durum): sabitlenmiş ve açık uygulamalar (sürükleyerek sırala, sağ tıkla sabitle; denetim merkezi kısayolları da sabitlenir), çalan parça kartı, pil / RAM / işlemci halkası. Altta, üstte, solda ya da sağda; cam, tam şeffaf ya da bulanık.
- **Bar klasörleri** – sabitli uygulamaları barda bir klasöre koy (simgeye sağ tıkla ya da klasörün üstüne bırak); klasöre tıklayınca açılır.
- **Ayarlar penceresi** – bütün seçenekler tek yerde (bara sağ tık → Ayarlar): renk, saydamlık, bar stili ve konumu, gösterge, saat, hava şehri, açılışta başlat.
- **Dosya gezgini** – modern cam tasarımlı kendi gezgini: başlık çubuğunda sekmeler, doluluk çubuklu sürücüler, komut çubuğu, çift bölme (F6), önizleme bölmesi (resim, metin, ses/video, PDF küçük resmi), dev klasörlerde de hızlı karo görünümü, alt klasörlerde ada ya da dosya içeriğine göre arama, dosya işlemlerinde geri al / yinele (Ctrl+Z / Ctrl+Y), ağ konumları (\\bilgisayar paylaşımları, ağ sürücüleri) ve yerleşik FTP / FTPS istemcisi, Windows eklenti komutları (WinRAR, antivirüs, Gönder…) kendi koyu menüsünün içinde, sık kullanılanlar, anında süzme, sürükle-bırak, zip, toplu yeniden adlandırma; klasörleri Windows Gezgini yerine açabilir (Ayarlar, varsayılan kapalı).
- **Saat tasarımları** – ince, kalın, saniyeli, analog, dikey, saniye halkası (Ayarlar → Saat).

  ![Saat tasarımları](docs/clocks.png)
- **Pencere önizlemesi** – açık bir uygulamanın simgesine gelince pencerelerinin canlı görüntüleri yan yana dizilir; tarayıcılarda ve Dosya Gezgini'nde sekmeler de adlarıyla listelenir.
- **Başlatıcı** – arama, tüm uygulamalar, sabitlenenler, uygulama grupları (klasörler), son dosyalar, güç menüsü.
- **Denetim merkezi** – Wi-Fi ağları, Bluetooth cihazları, parlaklık, ses, medya düğmeleri, tema rengi ve saydamlık.
- **Masaüstü araçları** – büyük bir saat (ince ya da kalın, üç boyut) ve havaya göre animasyonlu, saatlik değerli, 14 günlük tahminli bir hava kartı. Kart daraltılabilir.
- **Çalan parça barı** – ekranın üstünde, yalnız bir şey çalarken görünen ince bir bar.
- **Hesap makinesi** – yazarken sonucu gösteren, klavyeyle kullanılan, geçmişli sade bir hesap makinesi.
- **Son komutu tekrarla** – Ctrl+Alt+R (ya da bara da sabitlenebilen denetim merkezi düğmesi) en son açtığın uygulamayı, dosyayı ya da kısayolu yeniden çalıştırır. Yeniden başlatmada unutulmaz.
- **Ekran görüntüsü aracı** – alan seç, üzerine çiz (kalem, fosforlu, kutu, ok), kopyala ya da kaydet. PrtSc ile ya da denetim merkezinden açılır.

## Kurulum

1. [WinBarDesktop.exe dosyasını indir](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe) (eski sürümler [Sürümler](../../releases) sayfasında). .NET kurmak gerekmez.
2. Kalıcı bir klasöre koy (ayarlar exe'nin yanına yazılır) ve çalıştır.
3. Windows ile birlikte açılması için rıhtıma sağ tıkla → **Açılışta başlat**.

Program çalışırken Windows görev çubuğu gizlenir; geri getirmek ya da çıkmak için rıhtıma sağ tıkla. Görev çubuğu gizli kalırsa `WinBarDesktop.exe --geri` komutunu çalıştır.

## Derleme

Windows'ta .NET 11 SDK gerekir.

```
dotnet publish -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -o yayin
yayin\WinBarDesktop.exe --test
```

Taşınabilir tek dosya (çalışma zamanı gerektirmez):

```
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeAllContentForSelfExtract=true -p:EnableCompressionInSingleFile=true -o tasinabilir
```

## Geliştirici

[uekmekci](https://uekmekci.github.io) — diğer uygulama ve oyunlar sitede.

## Gizlilik

Hava durumu [Open-Meteo](https://open-meteo.com)'dan, şehir adı BigDataCloud'un ters coğrafi kodlamasından gelir. Program bu servislere yalnızca yaklaşık konumunu (yaklaşık 1 km'ye yuvarlanmış) gönderir. Sabit bir şehir kullanmak için exe'nin yanına içinde şehir adı yazan bir `sehir.txt` dosyası koy.

## Lisans

[MIT](LICENSE)
