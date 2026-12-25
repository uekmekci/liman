//! Ayarlar penceresi (kabuk sürecinde). Değişiklik anında uygulanır; üstteki küçük masa sonucu gösterir.
//! Her ayar `S` listesinde bir satırdır: bölümü, adı, tek cümlelik açıklaması ve denetimi. Arama aynı listeyi süzer.
use crate::{gok, ayarlar::{self, Ayarlar, RENKLER, RENK_ADI}, bar::gorunum::ufuk_isareti, cekirdek::*, hesap, kabuk::{self, Komut}, klasor, sistem::{acilis, calistir::{self, Arac}, guncelle::{self, Durum}, konak, olcum, prtsc}};
use sehir::{Hata, Yer};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
mod masa; mod sehir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bolum { Gorunum, Bar, Saat, Hava, Sistem, Hakkinda }
const BOLUMLER: [(Bolum, &str, Simge); 6] = [(Bolum::Gorunum, "Görünüm", simge::PALET), (Bolum::Bar, "Bar", CUBUK), (Bolum::Saat, "Saat", simge::SAAT), (Bolum::Hava, "Hava", simge::PARCALI), (Bolum::Sistem, "Sistem", simge::SURGU), (Bolum::Hakkinda, "Hakkında", simge::BILGI)];
/// Ekranın altında yatan bar.
const CUBUK: Simge = simge::Simge("M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 16h8");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum S { Ton, Klasorler, Canli, Stil, Konum, Saydam, Gosterge, BarSaat, Cizgi, Parca, SaatStil, SaatBoyut, Hava, HavaEn, Sehir, Acilis, Cubuk, Gezgin, Kisayol, Sifirla, Kaldir, Surum, Guncelle, Klasor, Baglar }
use S::*;
/// (ayar, bölüm, ad, açıklama, aramada bulunacağı başka sözler)
const L: [(S, Bolum, &str, &str, &str); 25] = [
    (Ton, Bolum::Gorunum, "Renk", "Barın ve panellerin tonu. Duvar kâğıdından seçilirse kâğıt değişince o da değişir.", "tema palet koyu duvar kâğıdı"),
    (Klasorler, Bolum::Gorunum, "Klasörler", "Dosyalar'daki, aramadaki ve bardaki klasörler böyle görünür. Kendine özel simgesi olan klasör Dosyalar'da onu korur.", "klasör simge ikon tasarım windows"),
    (Canli, Bolum::Gorunum, "Canlandırmalar", "Kapalıyken paneller beklemeden açılır; yavaş bilgisayarda ferahlatır.", "animasyon hareket efekt hız"),
    (Stil, Bolum::Bar, "Bar stili", "Cam duvar kâğıdını hafifçe geçirir, buzlu bulanıklaştırır, şeffafta yalnız çizgi ve simgeler kalır. Çok açık bir duvar kâğıdında gövde, yazılar okunsun diye koyulaşır.", "cam şeffaf buzlu bulanık"),
    (Konum, Bolum::Bar, "Barın yeri", "Paneller de o kenardan açılır.", "konum alt üst sol sağ"),
    (Saydam, Bolum::Bar, "Saydamlık", "Barın arkasındaki duvar kâğıdı ne kadar görünsün.", "opak alfa"),
    (Gosterge, Bolum::Bar, "Gösterge", "Barın ucundaki küçük küre. Üzerine gelince en çok tüketen programları gösterir.", "pil bellek ram işlemci cpu"),
    (BarSaat, Bolum::Bar, "Barda saat", "Masaüstü saati bir pencerenin altında kalınca saat bara geçebilir.", "zaman"),
    (Cizgi, Bolum::Bar, "Ufuk çizgisi hep görünsün", "Tam boy pencerede bar çekilir, yalnız ışıklı çizgisi ekranın kenarında kalır.", "gizle çekil ışık"),
    (Parca, Bolum::Bar, "Çalan parça", "Bir şey çalarken ekranın üst kenarında ince bir şerit görünür.", "müzik medya şarkı"),
    (SaatStil, Bolum::Saat, "Masaüstü saati", "Hepsi şu anı gösterir. Güneş, rakamların arkasından gerçek yerinde geçer.", "analog saniye halka dikey ufuk kalın gizli"),
    (SaatBoyut, Bolum::Saat, "Saatin boyu", "", "büyük küçük orta"),
    (Hava, Bolum::Hava, "Hava kartı", "Masaüstünün sağ üst köşesinde durur; tıklayınca 14 günlük tahmin açılır.", "sıcaklık derece"),
    (HavaEn, Bolum::Hava, "Kartın boyu", "Kısa kart yalnız şimdiki havayı ve beklenen yağışı söyler.", "dar geniş"),
    (Sehir, Bolum::Hava, "Şehir", "Boş bırakırsan bulunduğun yer gösterilir.", "konum yer il"),
    (Acilis, Bolum::Sistem, "Windows ile başlat", "Oturum açılınca bar kendiliğinden gelir.", "açılış otomatik başlangıç"),
    (Cubuk, Bolum::Sistem, "Windows görev çubuğunu gizle", "Program kapanınca görev çubuğu her durumda geri gelir.", "taskbar çubuk görev"),
    (Gezgin, Bolum::Sistem, "Klasörleri Dosyalar ile aç", "Masaüstünden ve öbür programlardan açılan klasörler Dosyalar'da açılır. Win+E yine Windows Gezgini'ni açar.", "explorer gezgin varsayılan"),
    (Kisayol, Bolum::Sistem, "Kısayollar", "", "klavye tuş ekran görüntüsü başlatıcı"),
    (Sifirla, Bolum::Sistem, "Ayarları ilk haline döndür", "Renk, bar, saat ve hava ayarları ilk günkü gibi olur. Sabitlediklerin, geçmişin ve yukarıdaki Windows seçimlerin kalır.", "sıfırla varsayılan fabrika"),
    (Kaldir, Bolum::Sistem, "Bilgisayardan kaldır", "Görev çubuğunu, açılış kaydını, klasör ayarını ve PrtScn tuşunu eski haline getirip programı kapatır. Programın klasörünü sonra silebilirsin.", "sil uninstall kur geri al"),
    (Surum, Bolum::Hakkinda, "Win Bar Desktop", "", "sürüm lisans mit hakkında"),
    (Guncelle, Bolum::Hakkinda, "Yeni sürümü haber ver", "Günde birkaç kez GitHub'a bakar; yeni sürüm varsa bir kart çıkar, tek tıkla indirip kurar. Seninle ilgili bir bilgi gönderilmez.", "güncelleme güncelle update otomatik indir sürüm"),
    (Klasor, Bolum::Hakkinda, "Ayar klasörü", "Ayarlar, sabitlenenler ve hesap geçmişi burada düz metin dosyalarında durur; kopyalarsan yedeğin olur.", "yedek dosya"),
    (Baglar, Bolum::Hakkinda, "Kaynak kod", "Program özgür yazılımdır. Hata ve öneriler için GitHub'daki sayfası kullanılır.", "github lisans hata öneri"),
];
use guncelle::DEPO;

#[derive(Clone, Debug, PartialEq)]
enum Arama { Yok, Suruyor, Bulundu(Yer), Olmadi(Hata) }

struct AyarGorunum {
    bolum: Bolum,
    aranan: String,
    /// İçeriğin bir önceki karede ölçülen boyu.
    boy: f32,
    renk_acik: bool, hex: String, /** seçilen renk okunaklılık için koyulaştırıldı */ koyuldu: bool,
    sehir: String, arama: Arama, arama_no: u32, zamanli: usize,
    /// None: Windows'tan okunuyor. `hata`: istenen olmadı.
    acilis: Option<bool>, gezgin: Option<bool>, hata: Option<S>,
    /// PrtScn Windows'un aracında mı (kayıt defteri: çizimde değil, açılışta işçide okunur).
    prtsc: Option<bool>,
    /// "Döndür" ya da "Kaldır" bir kez tıklandı: emin mi diye soruluyor.
    emin: Option<S>,
    /// Arama sürerken Enter'a basıldı: bulunan yer hemen kullanılır.
    enter: bool,
    /// Görev çubuğunun gizlenmesi en son ne zaman istendi.
    cubuk_an: f64,
    son_odak: u64,
    /// Windows'un klasör simgesi (seçeneklerde gösterilir).
    klasor_simgesi: Option<Resim>,
}

impl AyarGorunum {
    fn yeni() -> AyarGorunum { let a = ayarlar::al(); AyarGorunum { bolum: Bolum::Gorunum, aranan: String::new(), boy: 0.0, renk_acik: false, hex: String::new(), koyuldu: false, sehir: a.sehir, arama: Arama::Yok, arama_no: 0, zamanli: 0, acilis: None, gezgin: None, hata: None, prtsc: None, emin: None, enter: false, cubuk_an: f64::NEG_INFINITY, son_odak: 0, klasor_simgesi: None } }
    fn bolume(&mut self, g: &mut Girdi, b: Bolum) { self.bolum = b; self.emin = None; self.aranan.clear(); g.kaydir_kur(kimlik("icerik"), 0.0) }
    fn gorunen(&self) -> Vec<S> {
        let a = hesap::kucuk(self.aranan.trim());
        L.iter().filter(|(_, b, ad, ac, ek)| if a.is_empty() { *b == self.bolum } else { let h = hesap::kucuk(&format!("{ad} {ac} {ek}")); a.split_whitespace().all(|s| h.contains(s)) }).map(|x| x.0).collect()
    }
    /// Yazma durunca (yarım saniye) arar; arkadan gelen eski yanıt düşer.
    fn sehir_ara(&mut self, p: &Pencere) {
        self.arama_no += 1;
        self.enter = false;
        sonra_iptal(self.zamanli);
        let ad = self.sehir.trim().to_string();
        if ad.chars().count() < 2 || ad == ayarlar::al().sehir { self.arama = Arama::Yok; return }
        self.arama = Arama::Suruyor;
        let (no, posta) = (self.arama_no, p.posta::<AyarGorunum>());
        self.zamanli = sonra(500, move || is(move || { let s = std::panic::catch_unwind(move || if sinamada() { sahte_sehir(&ad) } else { sehir::ara_esz(&ad) }).unwrap_or(Err(Hata::Ag)); posta.gonder(move |v, _| if v.arama_no == no { v.arama = match s { Ok(y) if v.enter => return v.sehir_kur(y.ad), Ok(y) => Arama::Bulundu(y), Err(h) => Arama::Olmadi(h) } }) }));
    }
    fn sehir_kur(&mut self, ad: String) { self.sehir = ad.clone(); self.arama_no += 1; self.arama = Arama::Yok; ayarlar::degistir(|a| a.sehir = ad) }

    // ---------- satır düzeni
    /// Ad, açıklama ve sağda denetim yeri. Dar pencerede geniş denetim alta iner.
    fn satir(c: &mut Ciz, a: &mut Kutu, s: S, dw: f32, dh: f32) -> Kutu {
        let t = t();
        let (.., ad, ac, _) = L.iter().find(|x| x.0 == s).unwrap();
        let altta = dw > a.w * 0.5;
        let mw = if altta { a.w } else { a.w - dw - 24.0 };
        let ya = yz(13.0).renk(t.soluk).sar(18.0);
        let ah = if ac.is_empty() { 0.0 } else { olc_sarili(ac, ya, mw) + 2.0 };
        let mh = 20.0 + ah;
        a.ust(16.0);
        let mut k = a.ust(if altta { mh + if dh > 0.0 { 12.0 + dh } else { 0.0 } } else { mh.max(dh) });
        a.ust(16.0);
        let d = if altta { k.alt(dh) } else { let d = k.sag(dw); kutu(d.x, d.y + ((mh.max(dh)) - dh) / 2.0, dw, dh) };
        let mut m = if altta { kutu(k.x, k.y, mw, mh) } else { kutu(k.x, k.y + (k.h - mh) / 2.0, mw, mh) };
        c.yazi(m.ust(20.0), ad, yz(15.0).kalin(500).renk(t.yazi));
        c.yazi(m, ac, ya.ustte());
        d
    }
    fn anahtar_satiri(c: &mut Ciz, a: &mut Kutu, s: S, acik: bool) -> Option<bool> { let d = Self::satir(c, a, s, 44.0, 28.0); let mut v = acik; let ad = L.iter().find(|x| x.0 == s).unwrap().2; c.anahtar(d, ad, &mut v).then_some(v) }
    fn secim_satiri(c: &mut Ciz, a: &mut Kutu, s: S, l: &[&str], sec: usize) -> Option<usize> { let w = (l.len() as f32 * 80.0).min(a.w); let d = Self::satir(c, a, s, w, 34.0); let mut v = sec; c.secim(d, L.iter().find(|x| x.0 == s).unwrap().2, l, &mut v).then_some(v) }
    /// Çizimli seçenekler: seçili olan vurgu çerçeveli, adı altında.
    fn karolar(c: &mut Ciz, a: &mut Kutu, s: S, en_az: f32, oran: f32, l: &[(&str, u8)], sec: u8, mut f: impl FnMut(&mut Ciz, Kutu, u8)) -> Option<u8> {
        let t = t();
        let sutun = ((a.w + 12.0) / (en_az + 12.0)).floor().clamp(1.0, l.len() as f32) as usize;
        let kw = ((a.w + 12.0) / sutun as f32 - 12.0).min(210.0);
        let kh = (kw * oran).round();
        let satir = l.len().div_ceil(sutun);
        let d = Self::satir(c, a, s, a.w, satir as f32 * (kh + 34.0) - 8.0);
        let mut y = None;
        for (i, (ad, no)) in l.iter().enumerate() {
            let k = c.px_kutu(kutu(d.x + (i % sutun) as f32 * (kw + 12.0), d.y + (i / sutun) as f32 * (kh + 34.0), kw, kh));
            let e = c.bolge_ayrinti(kimlik(("karo", s as u8, *no)), Kutu { h: kh + 26.0, ..k }, Imlec::El, true, ad, Rol::Dugme);
            let (secili, g) = (*no == sec, c.gec(kimlik((e.kimlik, "g")), e.uzerinde));
            f(c, k, *no);
            if secili { c.cerceve(k.ic(-4.0), 16.0, t.vurgu, 2.0) } else { c.cerceve(k.ic(-4.0), 16.0, t.yazi.alfa(0.28 * g), 1.5) }
            c.yazi(kutu(k.x, k.alt_y() + 6.0, k.w, 20.0), ad, yz(13.0).kalin(if secili { 600 } else { 400 }).orta().renk(if secili || e.uzerinde { t.yazi } else { t.soluk }));
            bilesen::halka(c, &Etki { kutu: k.ic(-5.0), ..e }, 16.0);
            if e.tik && !secili { y = Some(*no) }
        }
        y
    }
    fn not(c: &mut Ciz, a: &mut Kutu, m: &str, renk: Renk) { let y = yz(12.0).renk(renk).sar(17.0); a.y -= 8.0; let h = olc_sarili(m, y, a.w); c.yazi(a.ust(h), m, y.ustte()); a.ust(14.0); }

    fn renk_ciz(&mut self, c: &mut Ciz, a: &mut Kutu, ay: &Ayarlar) {
        let t = t();
        let (cap, ara) = (36.0, 12.0);
        let sutun = (((a.w + ara) / (cap + ara)) as usize).clamp(1, 10);
        let d = Self::satir(c, a, Ton, a.w, 10usize.div_ceil(sutun) as f32 * (cap + ara) - ara + 4.0);
        let hazir = RENKLER.iter().position(|h| ay.renk == Some(Renk::h(*h)));
        for i in 0..10 {
            let k = kutu(d.x + 4.0 + (i % sutun) as f32 * (cap + ara), d.y + 4.0 + (i / sutun) as f32 * (cap + ara), cap, cap);
            let ad = match i { 0 => "Duvar kâğıdından", 9 => "Kendi rengin", i => RENK_ADI[i - 1] };
            let secili = match i { 0 => ay.renk.is_none(), 9 => ay.renk.is_some() && hazir.is_none(), i => hazir == Some(i - 1) };
            let e = c.bolge_ayrinti(kimlik(("renk", i)), k.ic(-4.0), Imlec::El, true, ad, Rol::Dugme);
            let (g, m, r) = (c.gec(kimlik((e.kimlik, "g")), e.uzerinde), k.orta(), cap / 2.0);
            match i {
                0 => masa::duvar_ciz(c, k, r, ay),
                9 => { let o = if secili { ay.renk } else { None }; if let Some(x) = o { c.daire(m, r, x) } else { for j in 0..36 { let h = j as f32 * 10.0; c.yay(m, r - 3.0, h, h + 11.0, Renk::oklch_den(0.62, 0.11, h), 6.0) } } c.simge(k.ortala(15.0, 15.0), simge::DAMLALIK, t.yazi) }
                i => { c.daire(m, r, Renk::h(RENKLER[i - 1])); c.halka(m, r - 0.5, t.cizgi.alfa(1.6), 1.0) }
            }
            if secili { c.halka(m, r + 3.5, t.vurgu, 2.0) } else { c.halka(m, r + 3.5, t.yazi.alfa(0.3 * g), 1.5) }
            bilesen::halka(c, &Etki { kutu: k.ic(-4.0), ..e }, r + 4.0);
            c.ipucu(&e, ad);
            if e.tik {
                self.koyuldu = false;
                match i { 0 => { self.renk_acik = false; ayarlar::degistir(|a| a.renk = None) } 9 => { self.renk_acik ^= true; self.hex = ayarlar::govde(ay).yaz() } i => { self.renk_acik = false; ayarlar::degistir(|a| a.renk = Some(Renk::h(RENKLER[i - 1]))) } }
            }
        }
        if self.renk_acik { self.renk_alani(c, a, ay) }
    }
    /// Ton (yatay) × doygunluk (dikey) alanı, açıklık ve renk kodu. Alan, tonlar seçilsin diye sonuçtan açık çizilir; sonuç tutamacın içindedir. Açık renk seçilemez: yazılar hep beyazdır.
    fn renk_alani(&mut self, c: &mut Ciz, a: &mut Kutu, ay: &Ayarlar) {
        let t = t();
        let simdi = ayarlar::govde(ay);
        let (l, cr, h) = simdi.oklch();
        let (en_doygun, mut yeni) = (0.12, None);
        let k = c.px_kutu(a.ust(110.0));
        let id = kimlik("renk-alani");
        let e = c.bolge_ayrinti(id, k, Imlec::Arti, true, "Ton ve doygunluk", Rol::Kaydirici);
        c.katman(k, 12.0, 1.0, |c| for i in 0..22 { let d = en_doygun * (1.0 - (i as f32 + 0.5) / 22.0); let s: Vec<_> = (0..=24).map(|j| (j as f32 / 24.0, Renk::oklch_den(0.46, d, j as f32 * 15.0))).collect(); c.gecis_yatay(kutu(k.x, k.y + i as f32 * 5.0, k.w, 5.7), 0.0, &s) });
        if e.basti || e.basili || e.surukle.is_some() { if let Some(f) = c.fare() { yeni = Some((l, en_doygun * (1.0 - ((f.y - k.y) / k.h).clamp(0.0, 1.0)), ((f.x - k.x) / k.w).clamp(0.0, 0.999) * 360.0)) } }
        let m = n(k.x + h / 360.0 * k.w, k.y + (1.0 - (cr / en_doygun).min(1.0)) * k.h);
        let m = n(m.x.clamp(k.x + 12.0, k.sag_x() - 12.0), m.y.clamp(k.y + 12.0, k.alt_y() - 12.0)); c.daire(m, 9.0, simdi); c.halka(m, 9.0, Renk::BEYAZ, 2.0);
        bilesen::halka(c, &e, 12.0);
        a.ust(12.0);
        let mut s = a.ust(32.0);
        let kod = s.sag(96.0);
        s.sag(16.0);
        c.yazi(s.sol(66.0), "Açıklık", yz(13.0).renk(t.soluk));
        let mut v = ((l - 0.16) / 0.20).clamp(0.0, 1.0);
        if c.kaydirici(s, "Açıklık", &mut v) { yeni = Some((0.16 + 0.20 * v, cr, h)) }
        c.dolgu(kod, 8.0, t.kart);
        let hid = kimlik("renk-kodu");
        if c.metin_kutusu(hid, kod.ic2(12.0, 0.0), &mut self.hex, "#RRGGBB", yz(13.0).kod().renk(t.yazi)).degisti {
            if let Some(r) = Renk::coz(&self.hex) { let o = gok::okunur(r); self.koyuldu = o.yaz() != r.yaz() && r.oklch().0 - o.oklch().0 > 0.01; let y = if self.koyuldu { o } else { r }; ayarlar::degistir(|a| a.renk = Some(y)) }
        }
        if let Some((l, d, h)) = yeni { let r = gok::okunur(Renk::oklch_den(l, d, h)); self.koyuldu = false; self.hex = r.yaz(); ayarlar::degistir(|a| a.renk = Some(r)) }
        a.ust(12.0);
        if self.koyuldu { a.ust(6.0); Self::not(c, a, "Üstündeki yazılar okunsun diye biraz koyulaştırıldı.", t.soluk) }
    }
    fn sehir_ciz(&mut self, c: &mut Ciz, a: &mut Kutu, ay: &Ayarlar) {
        let t = t();
        let kw = 260.0f32.min(a.w);
        let d = Self::satir(c, a, Sehir, kw, 36.0);
        c.dolgu(d, 8.0, t.kart);
        let mut k = d.ic2(12.0, 0.0);
        c.simge(k.sol(16.0).ortala(16.0, 16.0), simge::KONUM, t.soluk);
        k.sol(8.0);
        let id = kimlik("sehir");
        if !self.sehir.is_empty() { let e = c.simge_dugme(Kutu { x: d.sag_x() - 32.0, w: 28.0, y: d.y + 4.0, h: 28.0 }, simge::KAPAT, "Şehri sil"); if e.tik { self.sehir_kur(String::new()); c.gi.odakla(id) } k.w -= 20.0 }
        let m = c.metin_kutusu(id, k, &mut self.sehir, "Şehir ya da ilçe", yz(14.0).renk(t.yazi));
        if m.degisti { let p = c.p.clone(); self.sehir_ara(&p) }
        if m.odakta { c.cerceve(d, 8.0, t.vurgu.alfa(0.8), 1.5) }
        // sonuç: aynı yerde, aynı boyda
        let mut s = a.ust(44.0);
        let not = |c: &mut Ciz, s: Kutu, i: Simge, m: &str| { let mut s = s; c.simge(s.sol(18.0).ortala(18.0, 18.0), i, t.soluk); s.sol(10.0); c.yazi(s, m, yz(13.0).renk(t.soluk).sar(18.0)); };
        let g = c.gec(kimlik("ariyor"), self.arama == Arama::Suruyor);
        match self.arama.clone() {
            Arama::Yok => {
                let yer = crate::masaustu::yer();
                if ay.sehir.is_empty() && yer.as_ref().is_some_and(|y| !y.1) { let dg = s.sag(136.0).ortala(136.0, 34.0); s.sag(12.0); if c.dugme(dg, None, "Konumumu kullan", false).tik { crate::masaustu::konum_iste() } }
                not(c, s, if ay.sehir.is_empty() { simge::PUSULA } else { simge::ONAY }, &konum_sozu(&ay.sehir, yer))
            }
            Arama::Suruyor => { if g > 0.9 { not(c, s, simge::ARA, "Aranıyor") } }
            Arama::Bulundu(y) => {
                let dg = s.sag(118.0).ortala(118.0, 34.0);
                if c.dugme(dg, None, "Bu yeri kullan", true).tik { self.sehir_kur(y.ad.clone()) }
                c.simge(s.sol(18.0).ortala(18.0, 18.0), simge::KONUM, t.vurgu); s.sol(10.0);
                let w = c.yazi(s, &y.ad, yz(15.0).kalin(500).renk(t.yazi)); s.sol(w + 8.0);
                c.yazi(s, &y.bolge, yz(13.0).renk(t.soluk));
            }
            Arama::Olmadi(h) => {
                if h == Hata::Ag { let dg = s.sag(118.0).ortala(118.0, 34.0); if c.dugme(dg, None, "Yine de kullan", false).tik { let ad = self.sehir.trim().to_string(); self.sehir_kur(ad) } }
                not(c, s, if h == Hata::Ag { simge::WIFI_KAPALI } else { simge::YARDIM }, if h == Hata::Ag { "İnternete ulaşılamadı, ad denetlenemedi." } else { "Böyle bir yer bulunamadı. Yazımını denetle ya da yakın bir şehir yaz." })
            }
        }
        a.ust(8.0);
    }
    fn windows_satiri(&mut self, c: &mut Ciz, a: &mut Kutu, s: S) {
        let v = if s == Acilis { self.acilis } else { self.gezgin };
        if let Some(y) = Self::anahtar_satiri(c, a, s, v.unwrap_or(false)).filter(|_| v.is_some()) {
            // istenen hemen görünür; Windows kabul etmezse geri döner ve söylenir
            self.hata = None;
            if s == Acilis { self.acilis = Some(y) } else { self.gezgin = Some(y) }
            let posta = c.p.posta::<AyarGorunum>();
            let son = move |g: bool| posta.gonder(move |v, _| { if s == Acilis { v.acilis = Some(g) } else { v.gezgin = Some(g) } if g != y { v.hata = Some(s) } });
            if sinamada() { son(y && s == Acilis) } else if s == Acilis { acilis::kur(y, son) } else { acilis::gezgin_kur(y, son) }
        }
        if self.hata == Some(s) { Self::not(c, a, if ayar::gecici_kopya() { "Program geçici bir klasörden (zip'in içinden) çalışıyor. Önce kalıcı bir klasöre çıkarıp oradan aç." } else { "Windows bu değişikliği kabul etmedi. Yönetilen bir bilgisayarda izin kapalı olabilir." }, { let t = t(); t.uyari.karis(t.yazi, 0.45) }) }
    }
    /// Geri dönüşü olmayan iş: ilk tıklama sorar, "evet" yapar.
    fn emin_satiri(&mut self, c: &mut Ciz, a: &mut Kutu, s: S, ilk: &str, evet: &str) -> bool {
        let sor = self.emin == Some(s);
        let d = Self::satir(c, a, s, if sor { 232.0 } else { 112.0 }, 34.0);
        if !sor { if c.dugme(d, None, ilk, false).tik { self.emin = Some(s) } return false }
        if c.dugme(kutu(d.x, d.y, 112.0, 34.0), None, "Vazgeç", false).tik { self.emin = None }
        let e = c.dugme(kutu(d.x + 120.0, d.y, 112.0, 34.0), None, evet, true).tik;
        if e { self.emin = None }
        e
    }
    fn ayar_ciz(&mut self, c: &mut Ciz, a: &mut Kutu, s: S, ay: &Ayarlar) {
        let t = t();
        match s {
            Ton => self.renk_ciz(c, a, ay),
            Klasorler => {
                let w = self.klasor_simgesi.clone();
                if let Some(v) = Self::karolar(c, a, s, 92.0, 0.72, &klasor::STILLER, ay.klasor, |c, k, v| {
                    c.dolgu(k, 12.0, t.kart);
                    let b = c.px_kutu(k.ortala(k.h * 0.74, k.h * 0.74));
                    match &w { _ if v > 0 => { klasor::ciz(c, b, v, false, None, 1.0); } Some(r) => { c.resim_sigdir(b, r, 1.0); } None => c.simge(b.ic(b.w * 0.14), simge::KLASOR, t.soluk) }
                }) { ayarlar::degistir(|a| a.klasor = v) }
            }
            Canli => if let Some(v) = Self::anahtar_satiri(c, a, s, ay.canli) { ayarlar::degistir(|a| a.canli = v) },
            Stil => if let Some(v) = Self::karolar(c, a, s, 104.0, 0.56, &[("Cam", 0), ("Şeffaf", 1), ("Buzlu", 2)], ay.bar, |c, k, v| {
                // fark görünsün diye örnek, seçilenden saydamdır
                masa::duvar_ciz(c, k, 12.0, ay); masa::bar_ciz(c, k, &Ayarlar { bar: v, konum: 0, bar_saat: 2, gosterge: 3, saydam: ay.saydam.max(0.5), ..ay.clone() }, k.w / 330.0, 0.88)
            }) { ayarlar::degistir(|a| a.bar = v) },
            Konum => if let Some(v) = Self::karolar(c, a, s, 116.0, 0.6, &[("Altta", 0), ("Üstte", 1), ("Solda", 2), ("Sağda", 3)], ay.konum, |c, k, v| { masa::duvar_ciz(c, k, 10.0, ay); masa::bar_ciz(c, k.ic(1.0), &Ayarlar { konum: v, ..ay.clone() }, 0.2, 0.62) }) { ayarlar::degistir(|a| a.konum = v) },
            Saydam => {
                let d = Self::satir(c, a, s, 260.0f32.min(a.w), 32.0);
                let mut d = d;
                let y = d.sag(48.0);
                if ay.bar == 1 { c.yazi(kutu(d.x, d.y, d.w + 48.0, d.h), "Şeffaf stilde gövde yok", yz(13.0).sona().renk(t.soluk)); return }
                let mut v = ay.saydam / 0.9;
                if c.kaydirici(d, "Saydamlık", &mut v) { ayarlar::degistir(|a| a.saydam = (v * 90.0).round() / 100.0) }
                c.yazi(y, &format!("%{:.0}", ay.saydam * 100.0), yz(14.0).sona().esit().renk(t.yazi));
            }
            Gosterge => {
                if let Some(v) = Self::secim_satiri(c, a, s, &["Pil", "Bellek", "İşlemci", "Gizli"], ay.gosterge as usize) { ayarlar::degistir(|a| a.gosterge = v as u8) }
                if ay.gosterge == 0 && olcum::pil().is_none() { Self::not(c, a, "Bu bilgisayarda pil yok; gösterge gizli kalır.", t.soluk) }
            }
            BarSaat => if let Some(v) = Self::secim_satiri(c, a, s, &["Gerekince", "Her zaman", "Hiç"], ay.bar_saat as usize) { ayarlar::degistir(|a| a.bar_saat = v as u8) },
            Cizgi => if let Some(v) = Self::anahtar_satiri(c, a, s, ay.cizgi) { ayarlar::degistir(|a| a.cizgi = v) },
            Parca => if let Some(v) = Self::anahtar_satiri(c, a, s, ay.parca) { ayarlar::degistir(|a| a.parca = v) },
            SaatStil => {
                let l = [("Ufuk", 0), ("Kalın", 1), ("Saniyeli", 3), ("Analog", 4), ("Dikey", 5), ("Halka", 6), ("Gizli", 2)];
                if let Some(v) = Self::karolar(c, a, s, 132.0, 0.68, &l, ay.saat_stil, |c, k, v| { masa::duvar_ciz(c, k, 12.0, ay); c.dolgu(k, 12.0, Renk::SIYAH.alfa(0.22)); masa::saat_ciz(c, k, v, k.h * if matches!(v, 0 | 1) { 0.36 } else if v == 3 { 0.29 } else { 0.38 }) }) { ayarlar::degistir(|a| a.saat_stil = v) }
                if c.onde() { c.sonra(saniye_sonu(1)) }
            }
            SaatBoyut => if let Some(v) = Self::secim_satiri(c, a, s, &["Küçük", "Orta", "Büyük"], ay.saat_boyut as usize) { ayarlar::degistir(|a| a.saat_boyut = v as u8) },
            Hava => if let Some(v) = Self::anahtar_satiri(c, a, s, ay.hava) { ayarlar::degistir(|a| a.hava = v) },
            HavaEn => if let Some(v) = Self::secim_satiri(c, a, s, &["Tam", "Kısa"], ay.hava_dar as usize) { ayarlar::degistir(|a| a.hava_dar = v == 1) },
            Sehir => self.sehir_ciz(c, a, ay),
            Acilis | Gezgin => self.windows_satiri(c, a, s),
            Cubuk => {
                if let Some(v) = Self::anahtar_satiri(c, a, s, ay.cubuk_gizle) { self.cubuk_an = c.zaman; ayarlar::degistir(|a| a.cubuk_gizle = v); kabuk::komut(Komut::GorevCubugu(v)) }
                // anahtar isteği gösterir; çubuk gerçekte duruyorsa söylenir (Explorer yeni açıldıysa gizlemek birkaç saniye sürer)
                if ay.cubuk_gizle && cubuk_gorunur() { if c.zaman - self.cubuk_an > 6.0 { Self::not(c, a, "Görev çubuğu şu an ekranda. Gizlemek için kapatıp yeniden aç.", t.uyari.karis(t.yazi, 0.45)) } c.sonra(2000) }
            }
            Kisayol => {
                let l = [("Başlatıcı", &["Ctrl", "Alt", "Boşluk"][..]), ("Ekran görüntüsü", &["PrtScn"]), ("Son komutu tekrarla", &["Ctrl", "Alt", "R"])];
                let mut d = Self::satir(c, a, s, a.w, l.len() as f32 * 34.0);
                for (ad, tuslar) in l {
                    let mut r = d.ust(34.0);
                    for m in tuslar.iter().rev() { let y = yz(12.0).kalin(500).renk(t.yazi); let k = r.sag(olc(m, y).0 + 18.0).ortala(olc(m, y).0 + 18.0, 24.0); c.dolgu(k, 6.0, t.secili); c.yazi(k, m, y.orta()); r.sag(6.0); }
                    c.yazi(r, ad, yz(13.0).renk(t.soluk));
                }
                // tuş başka programdaysa söyle, Windows'unkiyse almayı öner
                let uyari = t.uyari.karis(t.yazi, 0.45);
                match (dongu::kisayol_bizde(VK_SNAPSHOT, HOT_KEY_MODIFIERS(0)), self.prtsc) {
                    (Some(_), Some(true)) => {
                        Self::not(c, a, "PrtScn tuşunu şimdi Windows'un Ekran Alıntısı Aracı kullanıyor.", uyari);
                        let d = a.ust(34.0); a.ust(14.0);
                        if c.dugme(kutu(d.x, d.y, 210.0, 34.0), None, "Bu tuşu bana ver", false).tik { prtsc::devral() }
                    }
                    (Some(false), Some(false)) => Self::not(c, a, "PrtScn tuşunu başka bir program tutuyor (çoğu zaman OneDrive ya da Dropbox). Onun ayarından kapatırsan burada çalışır.", uyari),
                    _ => {}
                }
                for (ad, tus) in [("Ctrl + Alt + Boşluk", VK_SPACE), ("Ctrl + Alt + R", VK_R)] { if dongu::kisayol_bizde(tus, MOD_CONTROL | MOD_ALT) == Some(false) { Self::not(c, a, &format!("{ad} başka bir programda; o program açıkken burada çalışmaz."), uyari) } }
            }
            Sifirla => if self.emin_satiri(c, a, s, "Döndür…", "Evet, döndür") {
                // yeni kurulumun ayarları; görev çubuğu seçimi Windows'la ilgilidir, kalır
                ayarlar::degistir(|a| *a = Ayarlar { duvar: a.duvar, cubuk_gizle: a.cubuk_gizle, ..Ayarlar::eskiden("", "", olcum::pil().is_some()) });
                (self.sehir, self.arama, self.renk_acik) = (String::new(), Arama::Yok, false); self.arama_no += 1
            },
            Kaldir => if self.emin_satiri(c, a, s, "Kaldır…", "Evet, kaldır") && !sinamada() { is(|| { let _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--kaldir").spawn()); }) },
            Surum => {
                a.ust(8.0);
                let mut d = a.ust(64.0);
                let i = d.sol(64.0);
                c.dolgu(i, 18.0, t.kart); ufuk_isareti(c, i.ic(8.0), 1.0, t.vurgu); d.sol(16.0);
                d = d.ortala(d.w, 48.0);
                c.yazi(d.ust(27.0), "Win Bar Desktop", yz(20.0).baslik().kalin(500).renk(t.yazi));
                c.yazi(d, &format!("Sürüm {}  ·  MIT lisansı", env!("CARGO_PKG_VERSION")), yz(13.0).renk(t.soluk));
                a.ust(16.0);
            }
            Guncelle => {
                if let Some(v) = Self::anahtar_satiri(c, a, s, ay.guncelle) { ayarlar::degistir(|a| a.guncelle = v) }
                // sürümün hali: aynı yerde, aynı boyda
                let d = guncelle::durum();
                let dugme = match &d { Durum::Bakiliyor | Durum::Iniyor(..) | Durum::Kuruluyor(_) => None, Durum::Var(_) => Some(("İndir ve kur", true)), Durum::Olmadi(..) => Some(("Yeniden dene", false)), _ => Some(("Şimdi denetle", false)) };
                let (i, m) = match &d {
                    Durum::Bilinmiyor => (simge::BILGI, format!("{} sürümünü kullanıyorsun.", guncelle::bizim())),
                    Durum::Bakiliyor => (simge::ARA, "Bakılıyor…".into()),
                    Durum::Guncel => (simge::ONAY, format!("En yeni sürümü kullanıyorsun: {}.", guncelle::bizim())),
                    Durum::Var(s) => (simge::INDIR, format!("{} sürümü hazır, {}.", s.ad, guncelle::boyut_yazi(s.boyut))),
                    Durum::Iniyor(s, o) => (simge::INDIR, format!("{} sürümü iniyor: %{:.0}", s.ad, o * 100.0)),
                    Durum::Kuruluyor(s) => (simge::INDIR, format!("{} sürümü kuruluyor. Bar bir an kaybolup geri gelecek.", s.ad)),
                    Durum::Olmadi(_, h) => (simge::UYARI, h.clone()),
                };
                let yazi = yz(13.0).renk(if matches!(d, Durum::Olmadi(..)) { t.uyari.karis(t.yazi, 0.45) } else { t.soluk }).sar(18.0);
                let mut k = a.ust(olc_sarili(&m, yazi, a.w - 28.0 - if dugme.is_some() { 144.0 } else { 0.0 }).max(36.0));
                a.ust(16.0);
                if let Some((ad, ana)) = dugme {
                    let b = k.sag(132.0).ortala(132.0, 34.0); k.sag(12.0);
                    if c.dugme(b, None, ad, ana).tik { if matches!(d, Durum::Var(_) | Durum::Olmadi(Some(_), _)) { guncelle::kur(|_| {}) } else { guncelle::denetle(true, |_| {}) } }
                }
                if let Durum::Iniyor(_, o) = &d { let l = kutu(k.x, k.alt_y(), a.w, 3.0); c.dolgu(l, 1.5, t.secili); c.dolgu(Kutu { w: (l.w * o).max(3.0), ..l }, 1.5, t.vurgu) }
                c.simge(k.sol(18.0).ortala(18.0, 18.0), i, if matches!(d, Durum::Var(_)) { t.vurgu } else { t.soluk }); k.sol(10.0);
                c.yazi(k, &m, yazi);
            }
            Klasor => { let d = Self::satir(c, a, s, 128.0, 34.0); if c.dugme(d, Some(simge::KLASOR_ACIK), "Klasörü aç", false).tik && !sinamada() { calistir::arac(Arac::Dosyalar(Some(ayar::klasor().clone()))) } }
            Baglar => {
                let l = [("GitHub sayfası", ""), ("Sorun bildir", "/issues"), ("Lisans", "/blob/main/LICENSE")];
                let d = Self::satir(c, a, s, a.w, 34.0);
                let mut x = d.x;
                for (ad, ek) in l { let w = olc(ad, yz(13.0).kalin(500)).0 + 52.0; if c.dugme(kutu(x, d.y, w, 34.0), Some(simge::DIS_BAG), ad, false).tik && !sinamada() { calistir::ac(&format!("{DEPO}{ek}"), |_| {}) } x += w + 8.0 }
            }
        }
    }
}
/// Şehir kutusunun altındaki söz. `yer`: havanın gösterdiği yer ve onu Windows'un bildirip bildirmediği.
fn konum_sozu(sehir: &str, yer: Option<(String, bool)>) -> String {
    match yer {
        _ if !sehir.is_empty() => format!("Hava {sehir} için gösteriliyor."),
        Some((ad, true)) if ad != "Konumum" => format!("Windows'un bildirdiği yer: {ad}."),
        Some((ad, false)) => format!("Windows konum bildirmiyor; internet bağlantına göre {ad} gösteriliyor."),
        _ => "Konumu Windows bildirir.".into(),
    }
}
#[cfg(test)] thread_local! { static CUBUK_DENEY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Windows'un görev çubuğu gerçekten ekranda mı: yalnız bakılır, Explorer beklenmez.
fn cubuk_gorunur() -> bool {
    #[cfg(test)] { CUBUK_DENEY.get() }
    #[cfg(not(test))] { use windows::Win32::UI::WindowsAndMessaging::*; unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) } }
}
/// Bir sonraki tam saniyeye / dakikaya kaç ms var.
fn saniye_sonu(adim: u64) -> u32 { let m = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64); (adim * 1000 - m % (adim * 1000)) as u32 + 15 }
fn sahte_sehir(ad: &str) -> Result<Yer, Hata> { match ad { "yok" => Err(Hata::Yok), "ağ" => Err(Hata::Ag), _ => Ok(Yer { ad: "Ankara".into(), bolge: "Türkiye".into() }) } }

impl Gorunum for AyarGorunum {
    fn ciz(&mut self, c: &mut Ciz) {
        let (t, ay) = (t(), ayarlar::al());
        let mut a = c.alan;
        c.dolgu(a, 0.0, t.panel);
        let genis = a.w >= 700.0;
        let mut ray = a.sol(if genis { 204.0 } else { 60.0 });
        c.dolgu(ray, 0.0, Renk::SIYAH.alfa(0.16));
        // başlık ve arama
        c.tasima_alani(kutu(ray.x, ray.y, ray.w, 48.0));
        let mut b = ray.ust(48.0);
        b.sol(if genis { 24.0 } else { 14.0 });
        if genis { c.yazi(b, "Ayarlar", yz(14.0).kalin(500).renk(t.yazi.alfa(if c.onde() { 0.86 } else { 0.5 }))); } else { ufuk_isareti(c, b.sol(32.0), 0.0, t.yazi.alfa(0.86)) }
        let mut b = c.baslik_cubugu(a.ust(48.0), true);
        // geniş ekranda satırlar dağılmasın: içerik ortada durur, arama kutusu da onunla
        let kenar = ((a.w - 820.0) / 2.0).max(28.0);
        b.sol(kenar);
        let aw = 240.0f32.min(b.w);
        let ara = b.sol(aw).ortala(aw, 32.0);
        c.dolgu(ara, 8.0, t.kart);
        let mut k = ara.ic2(10.0, 0.0);
        c.simge(k.sol(15.0).ortala(15.0, 15.0), simge::ARA, t.soluk); k.sol(8.0);
        let aid = kimlik("ara");
        if !self.aranan.is_empty() { let e = c.simge_dugme(kutu(ara.sag_x() - 30.0, ara.y + 2.0, 28.0, 28.0), simge::KAPAT, "Aramayı temizle"); if e.tik { self.aranan.clear(); c.gi.odakla(aid) } k.w -= 20.0 }
        if c.metin_kutusu(aid, k, &mut self.aranan, "Ayar ara", yz(13.0).renk(t.yazi)).degisti { c.gi.kaydir_kur(kimlik("icerik"), 0.0) }
        // ray
        let aramada = !self.aranan.trim().is_empty();
        let mut r = ray.ic2(10.0, 0.0);
        r.ust(4.0);
        let i = BOLUMLER.iter().position(|x| x.0 == self.bolum).unwrap_or(0);
        let y = c.yaylan(kimlik("ray"), r.y + i as f32 * 40.0, 520.0);
        if !aramada { c.dolgu(kutu(r.x, y, r.w, 36.0), 8.0, t.secili) }
        for (bl, ad, s) in BOLUMLER {
            let mut k = r.ust(36.0); r.ust(4.0);
            let e = c.bolge_ayrinti(kimlik(("bolum", ad)), k, Imlec::El, true, ad, Rol::Sekme);
            let (sec, g) = (bl == self.bolum && !aramada, c.gec(kimlik((e.kimlik, "g")), e.uzerinde));
            if !sec { c.dolgu(k, 8.0, t.uzeri.alfa(g)) }
            let rk = if sec || e.uzerinde { t.yazi } else { t.soluk };
            if genis { k.sol(12.0); c.simge(k.sol(18.0).ortala(18.0, 18.0), s, rk); k.sol(12.0); c.yazi(k, ad, yz(14.0).kalin(if sec { 600 } else { 400 }).renk(rk)); } else { c.simge(k.ortala(19.0, 19.0), s, rk); c.ipucu(&e, ad) }
            bilesen::halka(c, &e, 8.0);
            if e.tik { self.bolume(c.gi, bl) }
        }
        let mut a = a.ic2(kenar, 0.0);
        a.ust(8.0);
        if let Some(h) = ayar::kayit_hatasi() {
            let mut u = a.ust(38.0); a.ust(8.0);
            c.dolgu(u, 8.0, t.uyari.alfa(0.16));
            u.sol(12.0); c.simge(u.sol(17.0).ortala(17.0, 17.0), simge::UYARI, t.uyari); u.sol(10.0); u.w -= 12.0;
            c.yazi(u, &format!("Değişiklikler kalıcı değil: {h}"), yz(13.0).renk(t.yazi));
        }
        let masali = !aramada && matches!(self.bolum, Bolum::Gorunum | Bolum::Bar | Bolum::Saat | Bolum::Hava);
        let mh = (a.h * 0.36).min(a.w * 0.42).min(224.0);
        if masali && mh > 124.0 {
            let k = c.px_kutu(a.ust(mh));
            let sehir = if ay.sehir.is_empty() { "Konumum" } else { &ay.sehir };
            masa::masa_ciz(c, k, &ay, sehir);
            c.sonra(saniye_sonu(if ay.saat_stil >= 3 && c.onde() { 1 } else { 60 })); // arkadayken saniye saymaz
            a.ust(8.0);
        }
        let l = self.gorunen();
        if l.is_empty() {
            let mut m = a.ortala(a.w, 120.0);
            c.simge_kalin(m.ust(36.0).ortala(36.0, 36.0), simge::ARA, t.yazi.alfa(0.35), 1.7); m.ust(12.0);
            c.yazi(m.ust(20.0), &format!("“{}” ile ilgili ayar yok", self.aranan.trim()), yz(14.0).orta().renk(t.soluk));
            return;
        }
        let kid = kimlik("icerik");
        let yer = Kutu { w: a.w + 20.0, x: a.x - 8.0, ..a };
        let boy = self.boy;
        let son = c.kaydir(kid, yer, boy, |c, o| {
            let mut k = kutu(a.x, a.y - o, a.w, 100_000.0);
            for (i, s) in l.iter().enumerate() { if i > 0 { c.ayrac_y(k.x, k.y, k.w, t.cizgi) } self.ayar_ciz(c, &mut k, *s, &ay) }
            k.y + o - a.y + 20.0
        });
        if (son - self.boy).abs() > 0.5 { self.boy = son; c.surdur() }
        // klavyeyle gelinen öğe, altındakiyle birlikte görünür kalsın
        if c.gi.odak() != self.son_odak { self.son_odak = c.gi.odak(); if let Some(k) = c.gi.odak_yeri().filter(|k| k.y >= yer.y - 1.0 && k.x >= yer.x) { let o = c.gi.kaydirma(kid); c.gi.kaydir_getir(kid, (k.y - yer.y + o - 90.0).max(0.0), k.h + 220.0); c.surdur() } }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        let Olay::Tus { tus, ctrl, alt: false, .. } = o else { return false };
        let odak = p.girdi(|g| g.odak()).unwrap_or(0);
        let ok = match VIRTUAL_KEY(*tus) { VK_LEFT => (-1.0, 0.0), VK_RIGHT => (1.0, 0.0), VK_UP => (0.0, 1.0), VK_DOWN => (0.0, -1.0), _ => (0.0, 0.0) };
        let kay = |ad: &str| odak == kimlik(("k", ad));
        match VIRTUAL_KEY(*tus) {
            VK_ESCAPE => { if self.aranan.is_empty() { p.kapat() } else { self.aranan.clear() } true }
            VK_F if *ctrl => { p.girdi(|g| g.metin_sec(kimlik("ara"))); true }
            VK_RETURN if odak == kimlik("sehir") => { match self.arama.clone() { Arama::Bulundu(y) => self.sehir_kur(y.ad), Arama::Suruyor => self.enter = true, _ if self.sehir.trim().is_empty() => self.sehir_kur(String::new()), _ => {} } true }
            _ if ok == (0.0, 0.0) || *ctrl => false,
            _ if kay("Saydamlık") => { ayarlar::degistir(|a| a.saydam = (a.saydam + (ok.0 + ok.1) * 0.05).clamp(0.0, 0.9)); true }
            _ if kay("Açıklık") || odak == kimlik("renk-alani") => {
                let (l, c, h) = ayarlar::govde(&ayarlar::al()).oklch();
                let r = gok::okunur(if kay("Açıklık") { Renk::oklch_den((l + (ok.0 + ok.1) * 0.01).clamp(0.16, 0.36), c, h) } else { Renk::oklch_den(l, (c + ok.1 * 0.01).clamp(0.0, 0.12), (h + ok.0 * 6.0).rem_euclid(360.0)) });
                self.hex = r.yaz(); ayarlar::degistir(|a| a.renk = Some(r)); true
            }
            _ => match BOLUMLER.iter().position(|b| kimlik(("bolum", b.1)) == odak) {
                Some(i) if ok.1 != 0.0 => { let y = BOLUMLER[(i as i32 - ok.1 as i32).rem_euclid(BOLUMLER.len() as i32) as usize]; p.girdi(|g| { self.bolume(g, y.0); g.odakla(kimlik(("bolum", y.1))) }); true }
                _ => false,
            },
        }
    }
}

/// Açar ya da öne getirir.
pub fn ac() {
    if let Some(p) = bul_tur::<AyarGorunum>() { p.one_getir(); return oku(&p) }
    masa::duvar_izle();
    let p = match Pencere::ac(Ayar { en_az: (460.0, 400.0), ..Ayar::yeni(Tur::Normal, "Ayarlar", 900.0, 680.0) }, AyarGorunum::yeni()) { Ok(p) => p, Err(h) => return ayar::kaydet_satir("hata.txt", &format!("ayarlar penceresi: {h}")) };
    baslik::sigdir(&p);
    p.goster();
    p.one_getir();
    oku(&p)
}
/// Windows'taki gerçek durumlar: pencere açılırken ve yeniden çağrılınca (arada bardan ya da Windows'tan değişmiş olabilir).
fn oku(p: &Pencere) {
    let posta = p.posta::<AyarGorunum>();
    let p2 = posta.clone(); konak::simge(&crate::dosya::klasor_ornegi(), 96, move |r| p2.gonder(move |v, _| v.klasor_simgesi = r));
    if sinamada() { posta.gonder(|v, _| (v.acilis, v.gezgin, v.prtsc) = (Some(false), Some(false), Some(false))); return }
    let p2 = posta.clone(); is_sonra(prtsc::windowsun, move |w| p2.gonder(move |v, _| v.prtsc = Some(w)));
    let p2 = posta.clone(); acilis::oku(move |a| p2.gonder(move |v, _| v.acilis = Some(a)));
    acilis::gezgin_oku(move |a| posta.gonder(move |v, _| v.gezgin = Some(a)));
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::gok;
    use crate::{bar::gorunum::sinama::saatte, cekirdek::sahne::*, sistem::duvar::Duvar};
    use std::path::Path;
    /// Sahte duvar kâğıdı: çizilmiş tepeler.
    fn duvar(gok: [u32; 3], tepe: u32) { let r = Masa::yeni(480, 270, gok.map(Renk::h), Renk::h(tepe)).goruntu(); let b = resim::kucult(&resim::kucult(&r, 16, 9).unwrap(), 16, 9).unwrap(); masa::duvar_kur(Some(Duvar { renk: Renk::h(gok[1]), bulanik: b, kucuk: r })) }
    fn sahne(w: f32, h: f32) -> Sahne { ac(); let p = bul_tur::<AyarGorunum>().unwrap(); let s = Sahne::al(p); s.boyutla(w, h); s }
    fn kapat(s: Sahne) { s.p.kapat(); s.durul() }
    fn sifirla(duvar: u32) { ayarlar::degistir(|a| *a = Ayarlar { duvar: Renk::h(duvar), sehir: "İzmir".into(), ..Default::default() }) }
    #[test] fn her_ayar_degisir() {
        sinama_baslat(); sifirla(0x3A4A6B);
        let s = sahne(900.0, 1500.0);
        let al = ayarlar::al;
        assert!(al().renk.is_none());
        s.tikla("Çam"); assert_eq!(al().renk, Some(Renk::h(0x1B3F2F))); s.tikla("Duvar kâğıdından"); assert!(al().renk.is_none());
        s.tikla("Canlandırmalar"); assert!(!al().canli);
        for (ad, n) in klasor::STILLER.iter().rev().filter(|x| x.0 != "Çizgi").chain([&("Çizgi", 5)]) { s.tikla(ad); assert_eq!(al().klasor, *n, "{ad}") } s.tikla("Windows");
        // kendi rengi: alandan, koddan, okunaklılık
        s.tikla("Kendi rengin"); let k = s.bul("Ton ve doygunluk").unwrap(); s.surukle((k.x + 5.0, k.y + 5.0), (k.x + k.w * 0.5, k.y + 10.0));
        let h = al().renk.unwrap().oklch(); assert!((h.2 - 180.0).abs() < 25.0, "{h:?}");
        s.tikla("#RRGGBB"); s.tus(VK_A, true, false, false); s.yaz("#2B1B4A"); assert_eq!(al().renk, Some(Renk::h(0x2B1B4A)));
        s.tus(VK_A, true, false, false); s.yaz("#FFFFFF"); let r = al().renk.unwrap(); assert!(t().soluk.ustune(r).karsitlik(r) >= 4.5, "{}", r.yaz());
        s.tikla("Ton ve doygunluk"); let e = al().renk; s.t(VK_TAB); s.tus(VK_TAB, false, true, false); s.t(VK_RIGHT); assert_ne!(al().renk, e, "alan ok tuşlarıyla");
        s.tikla("Bar");
        for (ad, f) in [("Buzlu", Ayarlar { bar: 2, ..al() }), ("Solda", Ayarlar { bar: 2, konum: 2, ..al() }), ("Bellek", Ayarlar { bar: 2, konum: 2, gosterge: 1, ..al() }), ("Her zaman", Ayarlar { bar: 2, konum: 2, gosterge: 1, bar_saat: 1, ..al() })] { s.tikla(ad); assert_eq!(al(), f, "{ad}") }
        s.tikla("Ufuk çizgisi hep görünsün"); assert!(!al().cizgi); s.tikla("Çalan parça"); assert!(!al().parca);
        let k = s.bul("Saydamlık").unwrap(); s.tikla_yer(k.x + k.w - 3.0, k.my()); assert_eq!(al().saydam, 0.9); s.t(VK_LEFT); assert!((al().saydam - 0.85).abs() < 0.001);
        s.tikla("Şeffaf"); assert!(!s.var("Saydamlık"), "şeffafta kaydırıcı yok");
        s.tikla("Saat"); for (ad, n) in [("Kalın", 1), ("Saniyeli", 3), ("Analog", 4), ("Dikey", 5), ("Halka", 6), ("Gizli", 2), ("Ufuk", 0)] { s.tikla(ad); assert_eq!(al().saat_stil, n) } s.tikla("Büyük"); assert_eq!(al().saat_boyut, 2);
        s.tikla("Hava"); s.tikla("Kısa"); assert!(al().hava_dar); s.tikla("Hava kartı"); assert!(!al().hava);
        s.tikla("Sistem"); let istek = std::rc::Rc::new(std::cell::RefCell::new(Vec::new())); let i = istek.clone(); kabuk::isleyen(move |k| i.borrow_mut().push(k));
        s.tikla("Windows görev çubuğunu gizle"); assert!(!al().cubuk_gizle); assert_eq!(*istek.borrow(), [Komut::GorevCubugu(false)]);
        s.tikla("Windows ile başlat"); assert_eq!(s.p.ile::<AyarGorunum, _>(|v, _| (v.acilis, v.hata)), Some((Some(true), None)));
        s.tikla("Klasörleri Dosyalar ile aç"); assert_eq!(s.p.ile::<AyarGorunum, _>(|v, _| (v.gezgin, v.hata)), Some((Some(false), Some(Gezgin))), "olmayınca geri döner ve söyler");
        s.kaydet(Path::new("target/ayar-sistem-hata.png"), None);
        // çubuk istendiği halde ekrandaysa söylenir, gizlenince söz kalkar
        s.tikla("Windows görev çubuğunu gizle"); CUBUK_DENEY.set(true); let boy = |s: &Sahne| { s.p.yenile(); s.durul(); s.p.ile::<AyarGorunum, _>(|v, _| v.boy).unwrap() };
        let once = boy(&s); s.zaman_ileri(7000.0); assert!(boy(&s) > once + 15.0, "görev çubuğu hâlâ ekranda"); s.kaydet(Path::new("target/ayar-cubuk.png"), None); CUBUK_DENEY.set(false); assert!((boy(&s) - once).abs() < 1.0);
        // ilk haline döndürme sorar; vazgeçilince dokunmaz; Windows'la ilgili seçimlere dokunmaz
        ayarlar::degistir(|a| (a.cubuk_gizle, a.sehir) = (false, "İzmir".into())); let e = al();
        s.tikla("Döndür…"); assert_eq!(al(), e); s.tikla("Vazgeç"); assert_eq!(al(), e); s.tikla("Döndür…"); s.kaydet(Path::new("target/ayar-sifirla.png"), None); s.tikla("Evet, döndür");
        let y = al(); assert_eq!(y, Ayarlar { duvar: e.duvar, cubuk_gizle: false, gosterge: y.gosterge, ..Default::default() }); assert!(s.var("Döndür…")); s.tikla("Hava"); assert!(!s.var("Şehri sil"), "kutu da boşalır");
        kapat(s);
    }
    #[test] fn guncelleme() {
        sinama_baslat(); sifirla(0x3A4A6B);
        let s = sahne(900.0, 700.0); let o = guncelle::sinama::ornek(); let koy = |d: Durum, ad: &str| { guncelle::koy(d); s.durul(); s.kaydet(Path::new(&format!("target/ayar-guncelle-{ad}.png")), None); assert!(s.durulma().is_some_and(|d| d < 1.5), "{ad}") };
        s.tikla("Hakkında"); s.tikla("Yeni sürümü haber ver"); assert!(!ayarlar::al().guncelle); s.tikla("Yeni sürümü haber ver");
        s.tikla("Şimdi denetle"); assert_eq!(guncelle::durum(), Durum::Bakiliyor); assert!(!s.var("Şimdi denetle"));
        koy(Durum::Guncel, "guncel"); assert!(s.var("Şimdi denetle"));
        koy(Durum::Var(o.clone()), "var"); s.tikla("İndir ve kur"); assert_eq!(guncelle::durum(), Durum::Iniyor(o.clone(), 0.0)); assert!(!s.var("İndir ve kur"), "iki kez başlatılamaz");
        guncelle::denetle(true, |_| {}); assert!(matches!(guncelle::durum(), Durum::Iniyor(..)), "inerken denetleme durumu bozmaz");
        koy(Durum::Iniyor(o.clone(), 0.42), "iniyor"); koy(Durum::Kuruluyor(o.clone()), "kuruluyor");
        koy(Durum::Olmadi(Some(o.clone()), "Yeni sürüm bu bilgisayarda açılamadı; antivirüs ya da kurum kuralı engellemiş olabilir. Eski sürüm yerinde.".into()), "olmadi");
        s.boyutla(460.0, 700.0); s.kaydet(Path::new("target/ayar-guncelle-dar.png"), None); s.tikla("Yeniden dene"); assert!(matches!(guncelle::durum(), Durum::Iniyor(..)), "yeniden dener");
        koy(Durum::Olmadi(None, "İnternete ulaşılamadı.".into()), "ag"); s.tikla("Yeniden dene"); assert_eq!(guncelle::durum(), Durum::Bakiliyor);
        guncelle::koy(Durum::Bilinmiyor); kapat(s);
    }
    #[test] fn sehir_aramasi() {
        sinama_baslat(); sifirla(0x3A4A6B);
        let s = sahne(900.0, 800.0);
        let dene = |s: &Sahne, ad: &str| { s.tikla("Şehir ya da ilçe"); s.tus(VK_A, true, false, false); s.yaz(ad); s.durul(); s.zaman_ileri(600.0); s.bekle(2000, || s.p.ile::<AyarGorunum, _>(|v, _| v.arama != Arama::Suruyor).unwrap()); };
        s.tikla("Hava"); dene(&s, "Ank"); s.kaydet(Path::new("target/ayar-sehir.png"), None);
        s.tikla("Bu yeri kullan"); assert_eq!(ayarlar::al().sehir, "Ankara");
        dene(&s, "yok"); s.kaydet(Path::new("target/ayar-sehir-yok.png"), None); assert!(!s.var("Bu yeri kullan")); s.t(VK_RETURN); assert_eq!(ayarlar::al().sehir, "Ankara");
        dene(&s, "ağ"); s.tikla("Yine de kullan"); assert_eq!(ayarlar::al().sehir, "ağ"); s.tikla("Şehri sil"); assert_eq!(ayarlar::al().sehir, "");
        dene(&s, "anka"); s.t(VK_RETURN); assert_eq!(ayarlar::al().sehir, "Ankara", "Enter uygular");
        // yazıp hemen Enter: sonuç gelince uygulanır; bulunamayınca eskisi kalır
        ayarlar::degistir(|a| a.sehir = "İzmir".into());
        let hemen = |ad: &str| { s.tikla("Şehir ya da ilçe"); s.tus(VK_A, true, false, false); s.yaz(ad); s.t(VK_RETURN); s.zaman_ileri(600.0); s.bekle(2000, || s.p.ile::<AyarGorunum, _>(|v, _| v.arama != Arama::Suruyor).unwrap()); ayarlar::al().sehir };
        assert_eq!(hemen("anka"), "Ankara"); assert_eq!(hemen("yok"), "Ankara");
        // konum bildirilmiyorsa İstanbul "Windows bildirdi" diye gösterilmez
        assert!(konum_sozu("", Some(("İstanbul".into(), false))).contains("bildirmiyor") && konum_sozu("", Some(("Bursa".into(), true))).contains("Bursa") && konum_sozu("Van", Some(("Bursa".into(), true))).contains("Van") && !konum_sozu("", None).is_empty());
        kapat(s);
    }
    /// Her bölüm, her durumda (açık, imleç üstünde, yazarken, aranırken, hata gösterirken) kısa sürede durulur: boşta kare çizilmez.
    #[test] fn her_hal_durulur() {
        sinama_baslat(); sifirla(0x3A4A6B);
        let s = sahne(900.0, 680.0);
        let dur = |ne: &str| { let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ne}: {d:?}") };
        dur("açılış");
        for b in ["Görünüm", "Bar", "Saat", "Hava", "Sistem", "Hakkında"] { s.tikla(b); dur(b); let k = s.bul(b).unwrap(); s.fare(k.mx() + 300.0, k.my() + 40.0); dur(b); s.tekerle(500.0, 300.0, -3.0); dur(b); s.fare(-50.0, -50.0); dur(b) }
        s.tikla("Görünüm"); s.tikla("Kendi rengin"); dur("renk alanı"); s.tikla("#RRGGBB"); s.yaz("#12"); dur("yarım renk kodu");
        s.tikla("Hava"); s.tikla("Şehir ya da ilçe"); s.tus(VK_A, true, false, false); s.yaz("Ank"); dur("şehir aranırken");
        for ad in ["Ank", "yok", "ağ"] { s.tus(VK_A, true, false, false); s.yaz(ad); s.zaman_ileri(600.0); s.bekle(2000, || s.p.ile::<AyarGorunum, _>(|v, _| v.arama != Arama::Suruyor).unwrap()); dur(ad) }
        s.tikla("Sistem"); s.tikla("Klasörleri Dosyalar ile aç"); assert!(s.p.ile::<AyarGorunum, _>(|v, _| v.hata.is_some()).unwrap()); dur("hata gösterilirken");
        s.tus(VK_F, true, false, false); s.yaz("saat"); dur("arama"); s.tus(VK_A, true, false, false); s.yaz("zzz"); dur("boş arama");
        s.boyutla(460.0, 400.0); dur("en küçük boy"); s.boyutla(1366.0, 728.0); dur("1366x768");
        kapat(s);
    }
    #[test] fn arama_ve_klavye() {
        sinama_baslat(); sifirla(0x3A4A6B);
        let s = sahne(900.0, 600.0);
        s.tus(VK_F, true, false, false); s.yaz("çubuk"); assert!(s.var("Windows görev çubuğunu gizle") && !s.var("Çam"));
        s.tus(VK_A, true, false, false); s.yaz("cpu"); assert!(s.var("İşlemci")); s.tus(VK_A, true, false, false); s.yaz("İŞLEMCİ"); assert!(s.var("İşlemci"));
        s.kaydet(Path::new("target/ayar-ara.png"), None);
        s.tus(VK_A, true, false, false); s.yaz("zzz"); s.kaydet(Path::new("target/ayar-ara-bos.png"), None); s.t(VK_ESCAPE); assert!(s.var("Çam"));
        // sekmeyle dipteki ayara kadar inilir, görünen yer izler
        s.tikla("Bar"); let mut son = false; for _ in 0..60 { s.t(VK_TAB); if s.p.girdi(|g| g.odakta(kimlik(("a", "Çalan parça")))).unwrap() { son = true; break } } assert!(son, "sekme en alttaki ayara ulaşır");
        s.durul(); let k = s.bul("Çalan parça").unwrap(); assert!(k.alt_y() <= 600.0 && k.h > 20.0); s.t(VK_SPACE); assert!(!ayarlar::al().parca);
        s.tikla("Bar"); s.t(VK_TAB); s.tus(VK_TAB, false, true, false); s.t(VK_DOWN); assert!(s.var("Analog"), "rayda ok tuşu");
        ac(); assert_eq!(pencereler().iter().filter(|p| p.ile::<AyarGorunum, _>(|_, _| ()).is_some()).count(), 1, "ikinci istek yeni pencere açmaz");
        s.t(VK_ESCAPE); s.durul(); assert!(!s.p.acik());
    }
    #[test] fn renk_okunur() { for r in [0xFFFFFF, 0xFFEB3B, 0x808080, 0x00FF00, 0x17181D, 0x000000] { let y = gok::okunur(Renk::h(r)); assert!(t().soluk.ustune(y).karsitlik(y) >= 4.5, "{r:06X} → {}", y.yaz()) } for r in RENKLER { assert_eq!(gok::okunur(Renk::h(r)).oklch().0 <= Renk::h(r).oklch().0 + 0.01, true) } }
    #[test] fn goruntuler() {
        sinama_baslat();
        let aksam = [0x2B2350, 0xA8557A, 0xF3A66B]; let gun = [0x3F7FC4, 0x9CC8EA, 0xF2F6FA]; let gece = [0x070B1E, 0x121A3C, 0x2A3566];
        for (ad, saat, d, tepe, w, h, bolum, ay) in [
            ("gorunum", 17.2, aksam, 0x241A38, 900.0, 680.0, "Görünüm", Ayarlar::default()), ("bar", 12.5, gun, 0x3C6E57, 900.0, 960.0, "Bar", Ayarlar { konum: 2, ..Default::default() }), ("saat", 9.4, [0x5E88B8, 0xE6B9A6, 0xFBE3C8], 0x4A5A48, 900.0, 860.0, "Saat", Ayarlar { saat_stil: 6, ..Default::default() }),
            ("hava", 23.0, gece, 0x05070F, 900.0, 680.0, "Hava", Ayarlar { saat_stil: 5, ..Default::default() }), ("sistem", 17.2, aksam, 0x241A38, 900.0, 680.0, "Sistem", Ayarlar::default()), ("hakkinda", 12.5, gun, 0x3C6E57, 900.0, 680.0, "Hakkında", Ayarlar::default()),
            ("dar", 17.2, aksam, 0x241A38, 460.0, 640.0, "Bar", Ayarlar { bar: 2, konum: 1, bar_saat: 1, ..Default::default() }), ("dar-saat", 23.0, gece, 0x05070F, 460.0, 760.0, "Saat", Ayarlar { saat_stil: 4, hava_dar: true, ..Default::default() }), ("basik", 12.5, gun, 0x3C6E57, 1200.0, 420.0, "Görünüm", Ayarlar { bar: 1, ..Default::default() }),
        ] {
            duvar(d, tepe);
            ayarlar::degistir(|a| *a = Ayarlar { duvar: Renk::h(d[1]), sehir: "İstanbul".into(), ..ay.clone() });
            saatte(saat + 0.0102, d[1]); ayarlar::uygula();
            let s = sahne(w, h); s.tikla(bolum); s.fare(1.0, 1.0);
            s.kaydet(Path::new(&format!("target/ayar-{ad}.png")), None);
            if ad == "gorunum" { s.tikla("Kendi rengin"); s.durul(); s.kaydet(Path::new("target/ayar-renk.png"), None) }
            kapat(s);
        }
        masa::duvar_kur(None); gok::ani_sabitle(None);
    }
    #[test] fn olay_firtinasi() {
        sinama_baslat();
        for t in 1..=4 { sifirla(0x3A4A6B); let s = sahne(900.0, 700.0); firtina_ile(t, 400, |ad, o| t % 2 == 0 || ad != "Kapat" && !matches!(o, Olay::Tus { tus: 27, .. })); for p in pencereler() { p.kapat() } s.durul(); }
        sifirla(0x3A4A6B);
    }
}
