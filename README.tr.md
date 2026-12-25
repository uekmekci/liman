<p align="center"><img src="simge.png" width="96" alt="Win Bar Desktop"></p>

# Win Bar Desktop

[English](README.md) · **Türkçe**

### [⬇ WinBarDesktop.exe dosyasını indir](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe)

Windows 10 (1809 ve sonrası) ve 11, 64 bit · tek dosya, yaklaşık 8,8 MB · kurulum, çalışma zamanı ve ekran kartı sürücüsü gerekmez

Windows için bir masaüstü kabuğu katmanı: görev çubuğunun yerini alan bir bar, başlatıcı, denetim merkezi, hava durumlu masaüstü saati, dosya yöneticisi, hesap makinesi ve ekran görüntüsü aracı. Hepsi Rust ile yazılmış tek, küçük bir programda.

![Saat, hava kartı ve barla masaüstü](docs/desktop.png)

**Bar bir ufuk çizgisidir.** Üstündeki ışık, bulunduğun şehirde güneş (gece ay) nasıl ilerliyorsa öyle ilerler. Paneller bu çizginin yükselmesiyle açılır. Masaüstü saatinin rakamları çizginin üstünde durur, güneş arkalarından geçer. Işığı tutup çekersen bütün masaüstü, hava durumu da içinde, o saati gösterir; bırakınca şimdiye döner.

![Işık sürüklenince bir gün](docs/day.webp)

| Başlatıcı | Denetim merkezi |
|---|---|
| ![Başlatıcı](docs/launcher.png) | ![Denetim merkezi](docs/control-center.png) |

| Dosya yöneticisi | 14 günlük tahmin |
|---|---|
| ![Dosya yöneticisi](docs/files.png) | ![14 günlük tahmin](docs/forecast.png) |

| Hesap makinesi | Ekran görüntüsü aracı |
|---|---|
| ![Hesap makinesi](docs/calculator.png) | ![Ekran görüntüsü aracı](docs/screenshot.png) |

## Donmasın diye kuruldu

3. sürüm, programın Rust ile baştan yazılmış halidir. Eski .NET sürümü yavaş bilgisayarlarda takılabiliyordu; yenisi tek bir kurala uyar: arayüz hiçbir şeyi beklemez.

- **Yavaş iş arkada yapılır.** Dosyalar, kayıt defteri, ağ, simgeler ve öbür programların pencereleri arka planda, her biri süre sınırıyla ele alınır.
- **Başkalarının kodu dışarıda kalır.** Sağ tık menüsü eklentileri ve simge sağlayıcılar ayrı bir yardımcı süreçte çalışır. Biri takılırsa yardımcı kapatılıp yeniden açılır; bar bunu fark etmez.
- **Ekran kartı sürücüsü gerekmez.** Her şey işlemcide, kendi iş parçacığında çizilir; eksik ya da bozuk bir sürücü programı durduramaz.
- **Boşta gerçekten boştadır.** Bir şey değişmiyorsa hiçbir şey çizilmez.
- **Görev çubuğu her durumda geri gelir.** Program zorla kapatılırsa küçük bir bekçi süreç Windows görev çubuğunu geri getirir ve barı yeniden açar.

Yayımlanan dosyayla ölçüldü:

- Boşta: saniyede 0,0 ms işlemci süresi. Ana süreç yaklaşık 30–50 MB bellek kullanır.
- İki işlemci çekirdeğiyle sınırlıyken, başlatıcı, denetim merkezi ve bar kullanılırken arayüzün yanıtı en çok 6 ms sürdü.
- Her gönderimde sınamaların tümü ve gerçek tıklamalar, benim olmayan üç makinede çalışır: Windows Server 2022, Windows Server 2025 ve ARM işlemcili Windows 11. Gezgin dondurulur, program bilerek çökertilir, çözünürlük ve ölçek değiştirilir; görev çubuğu her seferinde geri gelmek zorundadır.

Aynı denetimi kendi bilgisayarında da yapabilirsin: `WinBarDesktop.exe --tani` sonuçları `tani.txt` dosyasına yazar.

## Özellikler

- **Bar** – sabitlenen ve açık uygulamalar (sürükleyerek sırala, çıkarmak için masaüstüne bırak), klasörler, düğmeleriyle çalan parça; pil, bellek ya da işlemci göstergesi. Göstergenin üstüne gelince en çok tüketen beş program listelenir. Altta, üstte, solda ya da sağda; cam, buzlu ya da tam şeffaf. Bir pencere ekranı kaplayınca bar ince bir ışık çizgisine çekilir.
- **Pencere önizlemesi** – açık bir uygulamanın simgesine gelince pencereleri yan yana görünür; tarayıcı ve Dosya Gezgini sekmeleri adlarıyla listelenir.
- **Başlatıcı** – uygulamaları, dosyaları ve Windows ayarlarını bulan, hesap da yapan tek kutu. Sabitlenenler, gruplar, son dosyalar ve bütün listede harfe atlayan bir şerit. Ctrl+Alt+Boşluk her yerden açar.
- **Denetim merkezi** – Wi-Fi ağları, Bluetooth aygıtları, çıkış ve uygulama başına ses, dahili ve harici ekranların parlaklığı, güç modu, gece ışığı, medya.
- **Masaüstü** – üç boyda altı saat tasarımı; canlı göğü, saatlik değerleri ve 14 günlük tahmini olan bir hava kartı.

  ![Saat tasarımları](docs/clocks.png)
- **Dosya yöneticisi** – sekmeler, çift bölme (F6), resim, metin, ses, video ve PDF önizlemesi, alt klasörlerde ada ya da içeriğe göre arama, geri al ve yinele, zip, toplu yeniden adlandırma, ağ yerleri, yerleşik FTP / FTPS istemcisi ve bilgisayarındaki sağ tık eklentilerinin komutları. İstersen klasörler Windows Gezgini yerine bununla açılır (Ayarlar → Sistem, başta kapalı).
- **Hesap makinesi** – klavye için yapıldı; geçmişi, birim çevirisi ve tam ondalık hesabı var.
- **Ekran görüntüsü aracı** (PrtScn) – alan ya da pencere seç, üstüne çiz, özel yerleri kapat, adımları numarala, resimdeki yazıyı al; sonra kopyala, kaydet ya da ekrana sabitle.
- **Son komutu tekrarla** – Ctrl+Alt+R en son açtığın uygulamayı, dosyayı ya da kısayolu yeniden açar.
- **Klasör görünümleri** – Windows'un klasör simgesi kalabilir ya da beş tasarımdan biri seçilir: Ufuk (göğün renklerini alır), Kâğıtlı, Mavi, Cam ve Çizgi. Dosyalar'da, başlatıcıda ve barda kullanılır.
- **Kendini günceller** – yeni sürüm çıkınca bir kart haber verir; tek tıkla iner, denetlenir ve eskisinin yerini alır. Bir şey ters giderse eski sürüm yerinde kalır.
- **Ayarlar** – bütün seçenekler, içinde arama yapılabilen tek pencerede (bara sağ tık → Ayarlar).

Her şeye klavyeyle ulaşılır ve her öğenin ekran okuyucu için bir adı vardır.

## Kurulum

1. [WinBarDesktop.exe dosyasını indir](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe) ve kalıcı bir klasöre koy; ayarlar exe'nin yanında durur.
2. Çalıştır. Windows görev çubuğunu gizler ve böyle kalsın mı diye sorar; yanıt vermezsen görev çubuğu geri gelir. "Böyle kalsın" dersen program bundan sonra Windows ile birlikte de açılır (Ayarlar → Sistem → **Windows ile başlat** ile kapatılır).

**2.x'ten geçiş:** eski sürüm açıkken yeni exe'yi çalıştır. Eskisini kapatmayı önerir; ayarların, sabitlediklerin, klasörlerin ve grupların başka klasörde olsa bile gelir.

Exe henüz imzalı değil; Windows ilk açılışta uyarı gösterebilir. Her sürümün SHA-256 değeri [sürüm sayfasında](../../releases) yazar; istersen programı kendin de derleyebilirsin.

**Kaldırmak için:** Ayarlar → Hakkında → **Bilgisayardan kaldır** (ya da `WinBarDesktop.exe --kaldir`) Windows'ta değiştirilen her şeyi eski haline getirir; sonra klasörü sil. Görev çubuğu bir gün gizli kalırsa `WinBarDesktop.exe --geri` komutunu çalıştır.

## Derleme

[Rust](https://rustup.rs) ve Visual Studio C++ derleme araçları gerekir. Tek bağımlılık Microsoft'un kendi `windows` paketidir.

```
cargo build --release
cargo test --profile hizli
```

Program `target\release\WinBarDesktop.exe` olarak çıkar. [MIMARI.md](MIMARI.md) programın nasıl kurulduğunu ve kodun hangi kurallara uyduğunu anlatır.

## Gizlilik

Hesap ve kullanım ölçümü yok. Program ağı kendiliğinden iki şey için kullanır. Günde birkaç kez GitHub'a son sürüm numarasını sorar; seninle ilgili bir bilgi gönderilmez, Ayarlar → Hakkında bölümünden kapatılır. Öteki hava durumudur: [Open-Meteo](https://open-meteo.com) yaklaşık konumunu (yaklaşık 1 km'ye yuvarlanmış) ya da yazdığın şehri alır. BigDataCloud konumu şehir adına çevirir; Windows konumu kapalıysa bulunduğun şehri internet adresinden tahmin eder. Sabit bir şehir kullanmak istersen Ayarlar → Hava bölümüne yaz.

## Geliştirici

[uekmekci](https://uekmekci.github.io); diğer uygulama ve oyunlar sitede.

## Lisans

[MIT](LICENSE)
