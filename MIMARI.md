# Win Bar Desktop – mimari ve yazım kuralları

Rust, yalnız Microsoft'un `windows` paketi. Hedef: zayıf PC'de bile (2 çekirdek, 4 GB, HDD, ekran kartı sürücüsüz, 1366×768'den 4K'ya, Windows 10 1809 → Windows 11 25H2) **hiç donmayan**, boşta %0 işlemci kullanan, tek dosyalık masaüstü kabuğu.

## 1. Süreçler (hepsi aynı exe)

| Komut | Süreç | Neden ayrı |
|---|---|---|
| (yok) | kabuk: bar, başlatıcı, denetim merkezi, masaüstü saati, hava, ayarlar | hep açık |
| `--dosya [yol]`, `--hesap`, `--yakala` | araçlar | takılırsa kabuk etkilenmez, kapanınca belleği gider |
| `--konak` | kabuk eklentileri: simge, küçük resim, sağ tık menüsü | üçüncü taraf kodu yükler; takılırsa öldürülür |
| `--medya` | çalan parça | Windows.Media.MediaControl.dll bazı sürümlerde süreci düşürüyor |
| `--ekran` | harici ekran parlaklığı (DDC/CI) | ekran kartı sürücüsünde dakikalarca takılabiliyor |
| `--bekci <pid>` | bekçi | kabuk düşerse görev çubuğunu geri getirir, yeniden başlatır |
| `--geri` | tek seferlik | görev çubuğunu geri getirir |
| `--tani` | tek seferlik | bu bilgisayarda akıcılığı ölçer, `tani.txt` yazar |

## 2. Değişmez kurallar

1. **Arayüz iş parçacığı beklemez.** Dosya, kayıt defteri, COM, WMI, kabuk, pano okuma, ağ, süreç başlatma, başka programın penceresine dokunma → `is`, `is_yolda` ya da `Sta`. Sonuç `ui` / `Posta` ile döner. Bekletebilen işlevin adı `_esz` ile biter ve arayüzden çağrılmaz.
2. **Yoklama yok.** Olay varsa olay; yoksa yalnız görünürken çalışan zamanlayıcı. Kilitliyken, ekran kapalıyken, örtülüyken hiçbir şey çalışmaz.
3. **Sonsuz canlandırma yok.** `surdur()` yalnız sonu olan bir hareket için. Bekleyen durum sabit durur. Gizli pencere kare istemez.
4. Başka sürecin penceresine sahip / çocuk / ebeveyn olma. `AttachThreadInput`, `SetParent` yok. Düşük düzey klavye / fare kancası yok.
5. Yabancı pencerede yalnız eşzamansız çağrı: `ShowWindowAsync`, `SWP_ASYNCWINDOWPOS`, `PostMessage`, `SendMessageTimeout(SMTO_ABORTIFHUNG)`; onlar da arka planda.
6. Her dış işin süresi sınırlıdır; süresi dolunca o iş bırakılır, arayüz "olmadı" der ve çalışmayı sürdürür. Boş `catch` yok: hata ya gösterilir ya `ayar::kaydet_satir("hata.txt", …)` ile yazılır.
7. Kullanıcı verisi: yazmalar atomik (`ayar::yaz`), silme geri dönüşüm kutusuna, üzerine yazma soruyla. Bozuk ayar dosyası programı düşürmez, veriyi silmez.
8. Kaynaklar sahibiyle ölür (RAII): kanca, tutamaç, abonelik.
9. Parola, yol, pencere başlığı, ağ adı gibi kişisel bilgi kayda ve ağa yazılmaz.
10. Yeni bağımlılık eklenmez.
11. Tercihler exe'nin yanında (`ayar::oku / yaz`); makineye özel durum, önbellek ve kayıt `ayar::yerel_*` ile kullanıcının yerel klasöründe. Okunamayan dosya "yok" sayılmaz, üzerine yazılmaz (`ayar::Okuma`).
12. DLL yalnız System32'den yüklenir (konak hariç). Gecikmeli kitaplık kullanmadan önce `kitaplik_var("mf.dll")`; 1809'dan yeni her işlev `GetProcAddress` ile alınır: doğrudan çağrı programı eski Windows'ta hiç açtırmaz.
13. Pano yalnız `pano::calistir` içinde açılır. Resim yalnız `resim::coz` ile (Microsoft'un kendi çözücüleri, 64 MP sınırı); başka biçimler konaktan küçük resim olarak gelir. Çizim aygıtı WinRT'ye ya da Media Foundation'a verilmez.
14. Kimlik karşılaştırması (yol, dosya adı, uzantı) `CompareStringOrdinal`; arama katlaması (ı/i, ş/s) yalnız aramada.
15. Başka programın penceresinden bir tıkla bir istek: kapat bir kez, öne getir bir kez; yanıt gelmezse kullanıcı yeniden tıklar.
16. Kötü durumda güvenli olan: görev çubuğu görünür kalır, dosya silinmez, bilgi kaybolmaz.
17. **Çizim çizici iş parçacığındadır** (`cekirdek/cizici.rs`): Direct3D, Direct2D, DirectComposition'a yalnız o dokunur. Arayüz karenin komutlarını kaydeder (`ciz::Kayit`), çiziciye yollar, bitmesini **beklemez**. Bunun sonuçları:
    - `goster()` hemen döner; pencere ilk karesi ekrana verilince görünür (boş pencere parlaması olmaz). Ekrandaki pencerenin boyut değişimi de yeni kareyle birlikte uygulanır. "Gösterdim, şimdi ekranda" diye varsayma: odak, öne getirme gibi işler `Pencere` içinde kendiliğinden ertelenir.
    - Bir pencerenin aynı anda en çok bir karesi çizicidedir; o bitmeden gelen çizim isteklerinin yalnız sonuncusu tutulur.
    - Çiziciyi bekleyen çağrılar (`Pencere::bekle`, `goruntu`, `ciz::resme_ciz`) yalnız sınamada, `--tani`de ve arka plan işçisinde kullanılır.
    - Çizim komutlarına giren her şey başka iş parçacığına geçer: `Resim` (paylaşılan baytlar), `Yol` (düz veri), yazı düzeni (kurulduktan sonra değiştirilmez).
18. **Öncelik**: kabuk süreci normalin bir üstünde çalışır (yazılımsal çizim işlemcide geçer; başka programlar işlemciyi doldurmuşken de akıcı kalsın). Arka plan iş parçacıkları başta `dongu::arka_oncelik()` der: öteki programların önünde, arayüzün ve çizicinin bir basamak altında kalır. `is`, `Sta` ve simge yardımcısı bunu kendisi yapar; elle açılan iş parçacığı unutmasın. Normalin altına inme: bilgisayar doluyken o iş hiç sıra bulamaz.

## 3. Çekirdek (`src/cekirdek`) – anlık kipli küçük araç takımı

`use crate::cekirdek::*;` yeter. Bütün ölçüler DIP. Örnekler için `bilesen.rs`, `menu.rs`, `bar/gorunum.rs` sınamalarına bak.

```rust
struct Sayac { n: u32, ad: String }
impl Gorunum for Sayac {
    fn ciz(&mut self, c: &mut Ciz) {             // hem çizer hem etkileşimi okur
        let mut a = c.alan.ic(16.0);             // Kutu: keserek yerleştir (ust, alt, sol, sag, ic, ortala, sutun)
        c.yazi(a.ust(28.0), "Başlık", yz(20.0).baslik().kalin(500));
        a.ust(8.0);
        if c.dugme(a.ust(36.0), Some(simge::EKLE), "Arttır", true).tik { self.n += 1 }
        a.ust(8.0);
        let k = a.ust(36.0);
        c.dolgu(k, 8.0, t().kart);
        c.metin_kutusu(kimlik("ad"), k.ic2(12.0, 0.0), &mut self.ad, "Adın", yz(14.0));
        c.kaydir(kimlik("liste"), a, 100.0 * 36.0, |c, o| { /* yalnız görünen satırları çiz: y - o */ });
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool { matches!(o, Olay::Tus { tus, .. } if *tus == VK_ESCAPE.0) && { p.kapat(); true } }
}
let p = Pencere::ac(Ayar::yeni(Tur::Normal, "Sayaç", 320.0, 240.0), Sayac { n: 0, ad: String::new() })?;
p.goster();
let posta = p.posta::<Sayac>();
is(move || { let n = yavas_is(); posta.gonder(move |v, _p| v.n = n) });   // arka plandan görünüme
```

- **Etkileşim**: `c.bolge_ayrinti(id, kutu, Imlec, odaklanir, "Ad", Rol)` → `Etki { uzerinde, basili, tik, cift, sag, orta, basti, surukle, birakti, halka… }`. Adı olan her öğe ekran okuyucuda ve sınamada o adla bulunur: her tıklanabilir öğeye **anlamlı Türkçe ad** ver. Simgeli düğmeler `c.simge_dugme(k, simge, "Ad")` (ipucu kendiliğinden).
- **Canlandırma**: `c.yaylan(id, hedef, sertlik)`, `c.gec(id, acik)` (0-1), `c.surdur()`, `c.sonra(ms)`. Uzun durağan bekleyişte `sonra`.
- **Çizim**: `dolgu, cerceve, cizgi, daire, halka, yay, gecis*, isik*, golge, yol_*, simge, resim, resim_kapla, resim_sigdir, ham (ekran görüntüsü gibi ham piksel), katman (pahalı), yolda (yol biçiminde katman), icinde (kırpma), donustur, matris`. Bulanıklaştırma, tam ekran geçiş, her karede yeni doku yok. Çağrılar çizmez, komut kaydeder: pencere dışına (dosyaya, panoya) çizmek için aynı çağrılar `Kayit::yeni(1.0)` üstünde yapılır, `resme_ciz` arka planda piksele çevirir.
- **Menü**: `Menu::<V>::yeni().oge("Kes", simge::KES, "Ctrl+X", |v, p| …).ayrac().alt("Sırala", simge::SIRALA, alt).ac_farede(p)`; açılınca yüklenen alt menü `alt_gecikmeli`.
- **İş parçacığı**: `is`, `is_sonra(iş, sonuç)`, `is_yolda(yol, iş)` (aynı sürücüde en çok 4), `Sta::yeni("ad").calistir(…)`, `ui(…)`, `birazdan`, `sonra(ms, …)`, `kipli` (sürükle-bırak gibi kendi döngüsü olan işler). WinRT işlemlerinde `.join()` yok; süreli bekle.
- **Sistem olayları**: `sistem_dinle(|o| match o { SistemOlay::Ekran => …, … })`, ya da görünümde `Olay::Sistem(o)`. `dongu::ekran_acik()`, `dongu::oturum_kilitli()`, `dongu::pil_tasarrufu()`.
- Görünüm işlenirken aynı pencerenin yerini / boyutunu değiştirme: `birazdan`.

## 4. Tasarım dili: "Ufuk"

**Tek çizgi, tek ışık, tek güneş.** Bar bir ufuk çizgisidir; üstünde yatan ışık gerçek güneşin (gece ayın) günlük yolunu izler. Paneller bu çizginin yükselmesiyle açılır (`bar/panel.rs`). Masaüstü saatinin rakamları çizginin üstünde durur, güneş arkalarından geçer. Işık tutulup çekilince (`gok::kaydir`) bütün masa o saate gider, bırakınca döner.

- **Malzeme**: gövde rengi duvar kâğıdından (`t().panel`, opak), ışık gökten (`gok::simdi().isik`). İkisini karıştırma. Kart `t().kart`, üzerine gelince `t().uzeri`, seçili `t().secili`. Beyaz kenarlık, cam üstünde cam, kart içinde kart yok; bölümleri `ayrac_y` ile (ince çizgi) ya da boşlukla ayır.
- **Vurgu** `t().vurgu` yalnız "açık / seçili / ana eylem" dolgusunda; üstündeki yazı `Tema::VURGU_YAZI`. Işık rengi yalnız ışıkta. Tehlikeli eylem `t().uyari`.
- **Yazı**: `yz(…).baslik()` (Outfit) saat, sıcaklık, büyük sayı ve ≥ 20 başlık; gerisi gövde yazısı. Basamaklar 160 saat · 40 sıcaklık · 20 başlık · 15 birincil · 13 ikincil · 12 not · **11'in altı yok**. İkincil yazı `t().soluk`. Rakam sütununda `.esit()`. Çok satır: `.sar(satır)`.
- **Ölçü**: köşe 8 (satır, kutu) / 12 (karo, menü) / 20 (bar) / 24 (panel); iç köşe = dış − boşluk. Satır 36, dokunma en az 28×28, boşluk 4 / 8 / 12 / 20. Simge 16–20, çizgi simgeler `simge::*` (Lucide). Emoji yok.
- **Hareket**: üzerine gelme 80–120 ms; seçim levhası `yaylan(…, 520)`; panel 220 ms; kapanış 140 ms. Liste gezinme, sekme içeriği, yazma, klavye seçimi **canlandırılmaz**. Menüde seçim anında kapanır. `c.gi.sakin` ise hareket yok.
- **Boş durum** tasarlanır: 32–40 px simge, tek cümle, varsa tek eylem. Hata cümlesi ne olduğunu ve ne yapılacağını söyler. "Yükleniyor" ancak 300 ms sonra görünür.
- **Dil**: doğal, kısa Türkçe; teknik terim yok; cümle düzeni ("Yeni klasör", "Yeni Klasör" değil).
- Karşıtlık: yazı ≥ 4,5:1. Klavyeyle her şey yapılabilir; `bilesen::halka` odağı gösterir.
- Kaçın: neon hale, renkli karo cümbüşü, ilerleme halkası süsü, geçişli yazı, büyüyen rıhtım, çizgi film hava simgesi, güneş ışınları.

## 5. Sınama

- `cargo test --profile hizli <modül>`. Arayüz sınamaları **ekrana pencere açmaz**: `sinama_baslat(); let s = Sahne::yeni(görünüm, en, boy); s.tikla("Ad"); s.yaz("…"); s.t(VK_RETURN); s.kaydet(Path::new("target/x.png"), None)`. Menü: `sahne_bul::<menu::MenuGorunum>()`. Panel içeriği: `bar::panel::sinama` örneğine bak; `sahne::Masa` birden çok pencereyi sahte masaüstünde birleştirir.
- `WinBarDesktop.exe --tani` gerçek pencere döngüsünü ekrana bir şey açmadan zorlar: fare fırtınası, yük altında tıklama, birlikte oynayan pencereler, aygıt kaybı, boşta çizim. Zayıf PC taklidi: süreci iki çekirdeğe sabitle.
- **Sahne gerçek pencere açmaz**: `Sahne` olayları doğrudan görünüme verir; Windows iletileri (`WM_LBUTTONDOWN`, yakalama, odak, etkinleşme) yalnız gerçek süreçte sınanır. Gerçek tıklamada bırakma, basma işlendikten onlarca ms sonra gelir: iletileri art arda atan sınama bunu gizler (böyle bir hata bütün tıklamaları bozmuştu). İleti düzeyindeki davranış `--tani`ye eklenir.
- **Tanılama**: `WBD_KLASOR=<klasör>` ayarları ve kayıtları oraya alır (deneme kopyası: kısayol ve açılış kaydı yapmaz). 250 ms'yi geçen her arayüz işi `yerel\takilma.txt`ye **yığınıyla** yazılır; `python arac/yigin_coz.py <exe> takilma.txt` işlev adlarına çevirir (exe'nin yanında .pdb gerekir: `CARGO_PROFILE_HIZLI_DEBUG=line-tables-only CARGO_PROFILE_HIZLI_STRIP=none cargo build --profile hizli --target-dir target/sembol`). `WBD_IZ=1` çizilen her kareyi ve pencere göster / gizle / etkinleşme olaylarını `yerel\iz.txt`ye yazar: "boştayken ne çiziliyor", "neden açılmadı" sorularının yanıtı oradadır.
- Her modülün görüntüsü üretilir ve **gözle incelenir** (gündüz / akşam / gece, dar / geniş, boş / dolu / hata durumu).
- Sınama sistemin durumunu değiştirmez: ses, parlaklık, ağ, kayıt defteri, görev, görev çubuğu, pano, kullanıcının dosyaları ve programları. Dosya sınaması `target/sinama/…` içinde. Kişisel bilgi yazdırılmaz (yalnız sayı).

## Güncelleme (`sistem/guncelle.rs`)

- GitHub'ın son yayını sorulur; yalnız kendi depomuzun `WinBarDesktop.exe`'si, SHA-256 özeti tutarsa ve `--surum` ile bu bilgisayarda açılıp çizebildiği görülürse kurulur. Yayına exe `WinBarDesktop.exe` adıyla konur, etiket `vX.Y.Z` olur.
- Çalışan exe'nin adı değişir, yenisi yerini alır, yeni kabuk `goster <sürüm>` ile eskisini kapatır. Kapanmazsa eskisi geri konur. Artıklar sonraki açılışta silinir.
- Güncelleme sırasında açık kalan eski araç pencereleri yeni exe'nin yardımcısını (`--konak`) başlatabilir: konak ve boru iletişimi sürümler arasında uyumlu kalmalı.
- Yayımdan önce denemek için: `WBD_KLASOR` + `WBD_SURUM=2.9.0` + `WBD_GUNCELLE=<surum.json ve exe'nin klasörü>`.

## 6. Kod üslubu

En az kodla tam iş. Türkçe adlar (ASCII), sıkı satırlar, yorum yalnız kodun gösteremediği "neden" için. Var olanı kullan (`cekirdek`, `gok`, `ayarlar`, `sistem`), yeniden yazma. Bilinen sınırlı kestirme: `// kestirme: <sınır>, <ne zaman büyütülmeli>`. Her karmaşık mantığın küçük bir sınaması vardır. `unsafe` blokları dar tutulur; HRESULT yutulmaz.

## 7. Modüller

| Yol | İş |
|---|---|
| `cekirdek/` | pencere, çizim kaydı (`ciz`), çizici iş parçacığı (`cizici`), girdi, menü, döngü, takılma yığını (`yigin`), sınama sahnesi |
| `gok.rs` | güneş / ay konumu, gök renkleri, masanın saati (`gok::unix()`, `gok::yerel()`) |
| `klasor.rs` | klasör görünümleri (Windows'unki ve bizim beş çizimimiz) |
| `ayarlar.rs` | kalıcı ayarlar + tema (`ayarlar::al()`, `degistir(|a| …)`, `dinle`) |
| `kabuk.rs` | modüller arası komutlar (`kabuk::komut(Komut::…)`), sabitlenenler |
| `bar/` | bar, çizgiden yükselen panel, bar klasörleri, pencere önizlemesi |
| `sistem/` | konak, pencereler, calistir, cubuk, acilis, tek, olcum, medya, duvar, ag (HTTPS), guncelle, (denetim merkezinin aygıtları), (hava) |
| `baslatici/`, `denetim/`, `masaustu/`, `ayar_pencere/` | kabuk sürecindeki arayüzler |
| `hesap/`, `yakala/`, `dosya/` | araç süreçleri |
