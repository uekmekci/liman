//! Pencere başına etkileşim durumu: bölgeler, fare, odak, tuşlar, yay canlandırmaları, kaydırma ve metin kutusu hafızası.
//! Olaylar geldikçe burada toplanır; `Ciz` bir sonraki karede bölge bölge okur.
use super::{kaydir::Kaydirma, metin::MetinDurum, tur::*};
use std::{any::Any, collections::HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imlec { Ok, El, Yazi, YatayBoyut, DikeyBoyut, /** ↖↘ */ CaprazBoyut, /** ↗↙ */ CaprazBoyut2, Arti, Tasi }

/// Ekran okuyucu için öğe türü.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rol { Dugme, Anahtar, Kaydirici, Metin, Liste, Sekme, Menu, Bilgi }

#[derive(Clone, Debug)]
pub struct Bolge { pub kimlik: u64, pub kutu: Kutu, pub imlec: Imlec, pub odaklanir: bool, pub ad: String, pub rol: Rol, /** ekran okuyucu için değer (0-100): anahtar açık mı, kaydırıcı nerede, sekme seçili mi */ pub durum: Option<u8> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dugme { Sol, Sag, Orta, Geri, Ileri }

/// Bir bölgenin bu karedeki durumu.
#[derive(Clone, Copy, Debug, Default)]
pub struct Etki {
    pub kimlik: u64, pub kutu: Kutu,
    pub uzerinde: bool, pub basili: bool,
    /// Sol tık tamamlandı (ya da odaktayken Enter / Boşluk).
    pub tik: bool, pub cift: bool, pub sag: bool, pub orta: bool,
    /// Sol düğmeye bu karede basıldı.
    pub basti: bool,
    /// Sürükleniyorsa basılan yerden bu yana (dx, dy).
    pub surukle: Option<(f32, f32)>,
    /// Sürükleme bu karede bu bölgede bitti.
    pub birakti: bool,
    /// Klavye odağı burada ve klavyeyle gelindi: odak halkası çizilmeli.
    pub halka: bool,
    /// Basılan / tıklanan yer (yerel).
    pub yer: (f32, f32),
}

#[derive(Clone, Copy)]
struct Yay { deger: f32, hiz: f32, son: u64 }

#[derive(Default)]
pub struct Girdi {
    pub(super) bolgeler: Vec<Bolge>,
    pub(super) onceki: Vec<Bolge>,
    pub(super) tasima: Vec<Kutu>,
    pub fare: Option<(f32, f32)>,
    pub(super) uzerinde: u64,
    pub(super) basili: u64,
    basma: (f32, f32),
    pub(super) suruklenir: bool,
    pub(super) tik: u64, cift: u64, sag: u64, orta: u64, basti: u64, birakti: u64,
    adim: (u64, f32),
    pub(super) odak: u64,
    pub(super) klavyeyle: bool,
    pub(super) fareyi_izle: bool,
    /// (bölge, metin, yer): fare üzerinde durduğunda gösterilecek ipucu.
    pub(super) ipucu: Option<(u64, String, Kutu)>,
    yaylar: HashMap<u64, Yay>,
    pub(super) kare: u64,
    pub(super) kaydirmalar: HashMap<u64, Kaydirma>,
    /// Bu karedeki kaydırma alanları (iç içe olanlarda sonuncusu tekeri alır).
    pub(super) kaydirma_alan: Vec<(u64, Kutu)>,
    pub(super) metinler: HashMap<u64, MetinDurum>,
    /// Yazı imlecinin yeri (IME aday listesi için) ve pencere klavye odağında mı.
    pub(super) imlec_yeri: Option<Kutu>,
    pub(super) pencere_odakta: bool,
    hafiza: HashMap<u64, Box<dyn Any>>,
    /// Değişmezse canlandırmasız (Windows'ta "animasyon efektleri" kapalı ya da sınama).
    pub sakin: bool,
}

impl Girdi {
    pub(super) fn yeni(sakin: bool) -> Girdi { Girdi { sakin, pencere_odakta: true, ..Default::default() } }
    pub(super) fn basla(&mut self) {
        std::mem::swap(&mut self.onceki, &mut self.bolgeler);
        self.bolgeler.clear();
        self.tasima.clear();
        self.kaydirma_alan.clear();
        self.fareyi_izle = false;
        self.ipucu = None;
        self.imlec_yeri = None;
        self.kare += 1;
    }
    /// Kare bitti: tek seferlik işaretler silinir, üzerinde olunan bölge yeni düzene göre bulunur. Değiştiyse true (yeniden çiz).
    pub(super) fn bitir(&mut self) -> bool {
        (self.tik, self.cift, self.sag, self.orta, self.basti, self.birakti) = (0, 0, 0, 0, 0, 0);
        if self.kare % 300 == 0 {
            let k = self.kare;
            self.yaylar.retain(|_, y| k - y.son < 300);
        }
        let y = self.bul(self.fare);
        let degisti = y != self.uzerinde && self.basili == 0;
        if degisti { self.uzerinde = y }
        degisti
    }
    pub(super) fn bul(&self, f: Option<(f32, f32)>) -> u64 { f.and_then(|(x, y)| self.bolgeler.iter().rev().find(|b| b.kutu.icinde(x, y))).map_or(0, |b| b.kimlik) }
    pub(super) fn imlec(&self) -> Imlec {
        let k = if self.basili != 0 { self.basili } else { self.uzerinde };
        self.bolgeler.iter().rev().find(|b| b.kimlik == k).map_or(Imlec::Ok, |b| b.imlec)
    }

    pub(super) fn kaydet(&mut self, b: Bolge, yerel: impl Fn(f32, f32) -> (f32, f32)) -> Etki {
        let id = b.kimlik;
        let (bas, su) = (yerel(self.basma.0, self.basma.1), self.fare.map(|(x, y)| yerel(x, y)));
        let (sol_ust, sag_alt) = (yerel(b.kutu.x, b.kutu.y), yerel(b.kutu.sag_x(), b.kutu.alt_y()));
        let odak = b.odaklanir && self.odak == id;
        self.bolgeler.push(b);
        Etki {
            kimlik: id, kutu: kutu(sol_ust.0, sol_ust.1, sag_alt.0 - sol_ust.0, sag_alt.1 - sol_ust.1),
            uzerinde: self.uzerinde == id && (self.basili == 0 || self.basili == id),
            basili: self.basili == id && self.uzerinde == id,
            tik: self.tik == id, cift: self.cift == id, sag: self.sag == id, orta: self.orta == id, basti: self.basti == id,
            surukle: (self.suruklenir && self.basili == id).then(|| su.map(|s| (s.0 - bas.0, s.1 - bas.1))).flatten(),
            birakti: self.birakti == id,
            halka: odak && self.klavyeyle,
            yer: bas,
        }
    }

    /// Az önce kaydedilen bölgenin ekran okuyucuya söylenecek değeri (0-1).
    pub(super) fn durum(&mut self, v: f32) { if let Some(b) = self.bolgeler.last_mut() { b.durum = Some((v * 100.0).round() as u8) } }

    // ---------- olaylar (pencere çağırır); true: yeniden çizim gerek
    pub(super) fn fare_geldi(&mut self, x: f32, y: f32) -> bool {
        self.fare = Some((x, y));
        let u = self.bul(self.fare);
        let mut d = self.fareyi_izle || self.basili != 0;
        if u != self.uzerinde { self.uzerinde = u; d = true; }
        if self.basili != 0 && !self.suruklenir && ((x - self.basma.0).powi(2) + (y - self.basma.1).powi(2)) > 25.0 { self.suruklenir = true; }
        d
    }
    pub(super) fn fare_gitti(&mut self) -> bool { let d = self.uzerinde != 0 || self.fareyi_izle; if self.basili == 0 { self.fare = None; self.uzerinde = 0; } d }
    pub(super) fn bas(&mut self, d: Dugme, x: f32, y: f32, adet: u8) {
        self.fare = Some((x, y));
        self.uzerinde = self.bul(self.fare);
        self.klavyeyle = false;
        self.basma = (x, y);
        if d == Dugme::Sol {
            (self.basili, self.basti, self.suruklenir) = (self.uzerinde, self.uzerinde, false);
            if adet == 2 { self.cift = self.uzerinde }
            // odaklanabilen bir yere basıldıysa odak oraya; boş yere basılınca odak kalkar
            let b = self.bolgeler.iter().rev().find(|b| b.kimlik == self.uzerinde);
            if b.is_none_or(|b| b.odaklanir) { self.odak = self.uzerinde }
        }
    }
    pub(super) fn birak(&mut self, d: Dugme, x: f32, y: f32) {
        self.fare = Some((x, y));
        let u = self.bul(self.fare);
        match d {
            Dugme::Sol => { if self.suruklenir { self.birakti = self.basili } else if u == self.basili { self.tik = u } self.basili = 0; self.uzerinde = u; }
            Dugme::Sag => self.sag = u,
            Dugme::Orta => self.orta = u,
            _ => {}
        }
    }
    /// Yakalama elinden alındı (başka pencere, sistem menüsü): basılı kalma.
    pub(super) fn birak_iptal(&mut self) { (self.basili, self.suruklenir) = (0, false) }
    /// Pencere gizlendi: fare artık üstünde değil, basılı bir şey yok (Windows gizlenen pencereye ayrılma iletisini her zaman yollamaz;
    /// yeniden açılınca eski yerdeki öğe üzerindeymiş gibi parlamasın, basılı kalmasın).
    pub(super) fn gizlendi(&mut self) { self.birak_iptal(); self.fare_gitti(); self.ipucu = None }
    /// Fare bırakıldıktan sonra sürükleme durumu bir kare daha okunur, sonra temizlenir.
    pub(super) fn surukle_bitti(&mut self) { if self.basili == 0 { self.suruklenir = false } }
    /// Sekme tuşu: odağı sıradaki öğeye taşır.
    pub(super) fn odak_ilerle(&mut self, geri: bool) {
        let l: Vec<u64> = self.bolgeler.iter().filter(|b| b.odaklanir && !b.kutu.bos()).map(|b| b.kimlik).collect();
        if l.is_empty() { return }
        let i = l.iter().position(|k| *k == self.odak);
        self.odak = match (i, geri) { (None, false) => l[0], (None, true) => l[l.len() - 1], (Some(i), false) => l[(i + 1) % l.len()], (Some(i), true) => l[(i + l.len() - 1) % l.len()] };
        self.klavyeyle = true;
    }
    /// Menü tuşu / Shift+F10: odaktaki öğe sağ tıklanmış sayılır. Öğenin yeri döner (menü imlecin değil onun yanında açılsın).
    pub(super) fn odak_sag(&mut self) -> Option<Kutu> { let k = self.bolgeler.iter().find(|b| self.odak != 0 && b.kimlik == self.odak).map(|b| b.kutu)?; self.sag = self.odak; Some(k) }
    /// Ok tuşları, Home, End: odak bir kaydırıcıdaysa adımı saklar (`Ciz::kaydirici` uygular).
    pub(super) fn odak_adim(&mut self, adim: f32) -> bool { let v = self.bolgeler.iter().any(|b| self.odak != 0 && b.kimlik == self.odak && b.rol == Rol::Kaydirici && b.odaklanir); if v { self.adim = (self.odak, adim) } v }
    /// Bu kaydırıcıya klavyeyle verilmiş adım (bir kez okunur).
    pub(super) fn adim_al(&mut self, id: u64) -> f32 { if self.adim.0 == id { std::mem::take(&mut self.adim).1 } else { 0.0 } }
    /// Odaktaki öğeyi tıklanmış say (Enter / Boşluk, ekran okuyucu).
    pub(super) fn odak_tikla(&mut self) -> bool { let v = self.odak != 0 && self.bolgeler.iter().any(|b| b.kimlik == self.odak); if v { self.tik = self.odak } v }
    /// Buraya kadar çizilen her şey etkileşimsiz kalır (tık, teker, sekme odağı, ekran okuyucu): üstüne iletişim kutusu çizilecek.
    pub fn perde(&mut self) { self.bolgeler.clear(); self.kaydirma_alan.clear(); self.ipucu = None }
    /// Basılı düğmeyi bırakılmış say: sürükle-bırak kendi döngüsünde bitti, bırakma iletisi bize gelmedi.
    pub fn basmayi_birak(&mut self) { self.birak_iptal() }
    pub fn tikla(&mut self, id: u64) { self.tik = id }

    /// Klavye odağını bir bölgeye verir (0: hiçbiri).
    pub fn odakla(&mut self, id: u64) { self.odak = id }
    /// Klavyeyle gelinmiş gibi: halkası görünür, Enter çalışır (ok tuşlarıyla gezilen listeler).
    pub fn klavyeyle_odakla(&mut self, id: u64) { (self.odak, self.klavyeyle) = (id, true) }
    pub fn odakta(&self, id: u64) -> bool { self.odak == id }
    pub fn odak(&self) -> u64 { self.odak }
    /// Klavyeyle gelinmişse odaktaki öğenin yeri (pencere koordinatı): kaydırma alanı onu görünür tutsun.
    pub fn odak_yeri(&self) -> Option<Kutu> { if !self.klavyeyle { return None } self.bolgeler.iter().find(|b| b.kimlik == self.odak).map(|b| b.kutu) }
    pub fn surukleniyor(&self) -> bool { self.suruklenir && self.basili != 0 }

    // ---------- canlandırma
    pub(super) fn yaylan(&mut self, id: u64, hedef: f32, sertlik: f32, sonum: f32, dt: f32) -> (f32, bool) {
        let (kare, sakin) = (self.kare, self.sakin);
        let y = self.yaylar.entry(id).or_insert(Yay { deger: hedef, hiz: 0.0, son: kare });
        y.son = kare;
        if sakin { (y.deger, y.hiz) = (hedef, 0.0); return (hedef, false) }
        // kapalı biçim: her dt için kesin, düşük kare hızında da kararlı
        let (w, a, t) = (sertlik.sqrt(), y.deger - hedef, dt);
        if sonum >= 1.0 {
            let (b, e) = (y.hiz + w * a, (-w * t).exp());
            y.deger = hedef + (a + b * t) * e;
            y.hiz = (b - w * (a + b * t)) * e;
        } else {
            let d = w * (1.0 - sonum * sonum).sqrt();
            let (b, e, (s, c)) = ((y.hiz + sonum * w * a) / d, (-sonum * w * t).exp(), (d * t).sin_cos());
            y.deger = hedef + e * (a * c + b * s);
            y.hiz = e * ((b * d - sonum * w * a) * c - (a * d + sonum * w * b) * s);
        }
        // sayı olmayan hedef ya da sıfır sertlik yayı hiç durdurmaz, pencere sonsuza dek çizilirdi
        if !(y.deger.is_finite() && y.hiz.is_finite()) || sertlik <= 0.0 { (y.deger, y.hiz) = (hedef, 0.0); return (hedef, false) }
        // görünür birimde durul: konumda çeyrek piksel, 0-1 değerlerde bir renk basamağı
        let esik = if hedef.abs().max(y.deger.abs()) > 2.0 { 0.17 } else { 0.004 };
        if (y.deger - hedef).abs() < esik && y.hiz.abs() < esik * 16.0 { (y.deger, y.hiz) = (hedef, 0.0); return (hedef, false) }
        (y.deger, true)
    }
    /// Yayı verilen değerden başlatır (açılış canlandırması).
    pub fn yay_kur(&mut self, id: u64, deger: f32) { let kare = self.kare; self.yaylar.insert(id, Yay { deger, hiz: 0.0, son: kare }); }

    /// Bileşene özel kalıcı durum (kimlik başına).
    pub fn hafiza<T: Default + 'static>(&mut self, id: u64) -> &mut T {
        let k = self.hafiza.entry(id).or_insert_with(|| Box::new(T::default()));
        if !k.is::<T>() { *k = Box::new(T::default()) }
        k.downcast_mut().unwrap()
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn b(k: u64, x: f32) -> Bolge { Bolge { kimlik: k, kutu: kutu(x, 0.0, 10.0, 10.0), imlec: Imlec::El, odaklanir: true, ad: String::new(), rol: Rol::Dugme, durum: None } }
    #[test] fn tiklama_ve_surukleme() {
        let mut g = Girdi::default();
        g.basla();
        g.kaydet(b(1, 0.0), |x, y| (x, y)); g.kaydet(b(2, 5.0), |x, y| (x, y)); // 2 üstte
        assert!(!g.bitir());
        assert!(g.fare_geldi(7.0, 5.0)); assert_eq!(g.uzerinde, 2);
        g.bas(Dugme::Sol, 7.0, 5.0, 1); g.birak(Dugme::Sol, 8.0, 5.0);
        g.basla(); assert!(g.kaydet(b(2, 5.0), |x, y| (x, y)).tik); g.bitir();
        g.basla(); assert!(!g.kaydet(b(2, 5.0), |x, y| (x, y)).tik); g.bitir(); // bir kez
        g.bas(Dugme::Sol, 7.0, 5.0, 1); g.fare_geldi(60.0, 5.0);
        g.basla(); let e = g.kaydet(b(2, 5.0), |x, y| (x, y)); assert_eq!(e.surukle, Some((53.0, 0.0))); g.bitir();
        g.birak(Dugme::Sol, 60.0, 5.0);
        g.basla(); let e = g.kaydet(b(2, 5.0), |x, y| (x, y)); assert!(e.birakti && !e.tik); g.bitir();
    }
    #[test] fn yay_hedefe_varir() {
        let mut g = Girdi::default();
        g.yay_kur(1, 0.0);
        let mut n = 0;
        while g.yaylan(1, 100.0, 260.0, 1.0, 1.0 / 60.0).1 { n += 1; assert!(n < 120, "yay durulmuyor") }
        assert_eq!(g.yaylan(1, 100.0, 260.0, 1.0, 1.0 / 60.0).0, 100.0);
        // bozuk girdi (sayı olmayan hedef, sıfır sertlik) canlandırmayı sonsuza dek sürdürmez
        for (h, s) in [(f32::NAN, 260.0), (f32::INFINITY, 260.0), (5.0, 0.0)] { g.yay_kur(3, 0.0); g.yaylan(3, h, s, 1.0, 0.016); assert!(!g.yaylan(3, h, s, 1.0, 0.016).1, "{h} {s}") }
        // tek karede uzun duraklama: patlamaz
        g.yay_kur(2, 0.0); let (v, _) = g.yaylan(2, 1.0, 500.0, 0.6, 0.05); assert!(v.is_finite() && v.abs() < 3.0);
    }
    #[test] fn sekme_odagi() {
        let mut g = Girdi::default();
        g.basla(); g.kaydet(b(1, 0.0), |x, y| (x, y)); g.kaydet(b(2, 20.0), |x, y| (x, y)); g.bitir();
        g.odak_ilerle(false); assert_eq!(g.odak, 1); g.odak_ilerle(true); assert_eq!(g.odak, 2);
        assert!(g.odak_tikla());
    }
}
