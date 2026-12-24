//! Çizgiden yükselen panel: başlatıcı, denetim merkezi, bar klasörü ve pencere önizlemesi barın çizgisi kabararak açılır.
//!
//! Panel kendi penceresindedir ama barla aynı çizgiyi, gövdeyi ve ışığı paylaşır. Tek bir yay (0-1) biçimi, kırpmayı ve saydamlığı
//! sürer; yarıda geri çevrilebilir. İçerik son yerinde durur, çizgi üstünden geçince görünür.
use super::gorunum::Yon;
use crate::{cekirdek::*, gok};
use std::cell::Cell;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId}};
use windows_numerics::Vector2;

/// Köşe, etek ve gölge payı.
pub const KOSE: f32 = 24.0;
const ETEK: f32 = 16.0;
pub const PAY: f32 = 22.0;

/// Barın ekrandaki yeri ve ölçüleri: panel buna göre yerleşir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarYeri {
    pub yon: Yon,
    /// Çizginin başladığı nokta (barın u = 0, v = 0 köşesi; ekran pikseli) ve uzunluğu (DIP).
    pub kok: (i32, i32), pub uzun: f32,
    pub olcek: f32,
}
thread_local! {
    /// Açık panelin çizgideki aralığı ve ne kadar yükseldiği: bar o aralıkta çizgisini çizmez, gövdesini opaklaştırır.
    static ACIK: Cell<Option<(isize, f32, f32, f32)>> = const { Cell::new(None) };
}
/// (baş, son, yükseliş 0-1)
pub fn acik() -> Option<(f32, f32, f32)> { ACIK.get().map(|a| (a.1, a.2, a.3)) }

pub trait Icerik: 'static {
    /// Pencerenin adı (ekran okuyucu söyler).
    const AD: &'static str = "Win Bar Desktop";
    /// Panelin istediği gövde boyutu (DIP).
    fn boyut(&self) -> (f32, f32);
    /// İçeriği `k`ye çizer (gövdenin tamamı; iç boşluk içeriğin işi). Küçük ekranda `k` istenenden küçük olabilir: taşan kısım kaydırılmalı.
    fn ciz(&mut self, c: &mut Ciz, k: Kutu);
    fn olay(&mut self, _o: &Olay, _p: &Pencere) -> bool { false }
    /// Panel açıldı / kapandı.
    fn acildi(&mut self, _p: &Pencere) {}
    fn kapandi(&mut self, _p: &Pencere) {}
    /// Açık panel barla birlikte başka yere taşındı.
    fn tasindi(&mut self) {}
    /// Klavye alır mı (önizleme almaz).
    fn etkinlesir(&self) -> bool { true }
}

pub struct Panel<I: Icerik> {
    pub i: I,
    yer: BarYeri,
    /// Çizgide panelin açıldığı yer (u) ve panelin başı.
    capa: f32, hiza: f32, bas: f32,
    /// Ekranda panele kalan yer (çizgi boyunca, çizgiden dışarı).
    sinir: (f32, f32),
    acik: bool,
    /// Panel kendi kendine kapanmaya başladı (Esc, başka pencereye geçiş).
    pub kapandiginda: Option<std::rc::Rc<dyn Fn()>>,
    pub yenilenen: Option<Box<dyn Fn()>>,
}

impl<I: Icerik> Panel<I> {
    pub fn yeni(i: I) -> Panel<I> { Panel { i, yer: BarYeri { yon: Yon::yeni(0), kok: (0, 0), uzun: 0.0, olcek: 1.0 }, capa: 0.0, hiza: 0.0, bas: 0.0, sinir: (9999.0, 9999.0), acik: false, kapandiginda: None, yenilenen: None } }
    /// Panelin çizgi boyunca eni ve çizgiden uzaklığı.
    fn olcu(&self) -> (f32, f32) { let (w, h) = self.i.boyut(); let (en, d) = if self.yer.yon.dikey() { (h, w) } else { (w, h) }; (en.min(self.sinir.0), d.min(self.sinir.1)) }
    pub fn acik_mi(&self) -> bool { self.acik }
    /// Çizgideki aralığı bara bildirir. Yükseliş 1/16 adımla: bar panelin her karesinde değil, görünür bir şey değişince çizilir.
    fn bildir(&self, a: Option<(isize, f32, f32, f32)>) { if ACIK.replace(a) != a { if let Some(f) = &self.yenilenen { f() } } }
}
/// Panelin eteğiyle birlikte oturabilmesi için gereken çizgi uzunluğu.
pub fn gereken<I: Icerik>(p: &Pencere, yon: Yon) -> f32 { p.ile::<Panel<I>, _>(|v, _| { let b = v.i.boyut(); if yon.dikey() { b.1 } else { b.0 } }).unwrap_or(0.0) + 2.0 * (20.0 + ETEK) }
/// Paneli çizgide `capa`ya (barın u ekseni) bağlı açar. `hiza`: panel çapanın neresinde dursun (0 baş, 0.5 orta, 1 son).
pub fn ac<I: Icerik>(p: &Pencere, yer: BarYeri, capa: f32, hiza: f32) { yerles::<I>(p, yer, capa, hiza, false) }
/// Bar yer değiştirdi (Windows görev çubuğu gizlendi ya da döndü, ayar değişti): açık panel çizgisiyle birlikte gider, içeriği baştan başlamaz.
pub fn tasi<I: Icerik>(p: &Pencere, yer: BarYeri) { if let Some((c, h)) = p.ile::<Panel<I>, _>(|v, _| (v.acik && v.yer != yer).then_some((v.capa + (yer.uzun - v.yer.uzun) / 2.0, v.hiza))).flatten() { yerles::<I>(p, yer, c, h, true) } }
fn yerles<I: Icerik>(p: &Pencere, yer: BarYeri, capa: f32, hiza: f32, tasindi: bool) {
    let b = p.ile::<Panel<I>, _>(|v, p| {
        (v.yer, v.capa, v.hiza, v.acik) = (yer, capa, hiza, true);
        // 1366×768 %150'de ekran 911×512 DIP'tir: panel çizgiden ekranın öbür kenarına kadar olan yere sığar
        let (e, o) = (p.ekran_px(), yer.olcek);
        let kalan = match yer.yon.konum { 0 => yer.kok.1 - e.1, 1 => e.1 + e.3 - yer.kok.1, 2 => e.0 + e.2 - yer.kok.0, _ => yer.kok.0 - e.0 } as f32 / o;
        v.sinir = ((if yer.yon.dikey() { e.3 } else { e.2 }) as f32 / o - 2.0 * PAY, kalan - 12.0);
        let (en, d) = v.olcu();
        // eteği çizgiye otursun: köşe yaylarına taşma; bar panelden kısaysa ortala
        let (enaz, encok) = (20.0 + ETEK, yer.uzun - 20.0 - ETEK - en);
        v.bas = if encok < enaz { (yer.uzun - en) / 2.0 } else { (capa - en * hiza).clamp(enaz, encok) };
        // çizgi ekran pikseline otursun
        v.bas = (v.bas * yer.olcek).round() / yer.olcek;
        if tasindi { v.i.tasindi() } else { v.i.acildi(p) }
        (en, d)
    });
    let Some((en, d)) = b else { return };
    let bas = p.ile::<Panel<I>, _>(|v, _| v.bas).unwrap_or(0.0);
    // tıklama bölgesi açık biçim için bir kez kurulur: her karede değişmesin, gölge kesilmesin
    {
        let (u, q) = (PAY - ETEK - 4.0, en + 2.0 * (ETEK + 4.0));
        let (gv, et) = ((PAY - 10.0, en + 20.0, PAY - 10.0, d + 10.0), ETEK + 4.0);
        let yer_ = |u: f32, v: f32, du: f32, dv: f32| match yer.yon.konum { 0 => kutu(u, v, du, dv), 1 => kutu(u, d + PAY - v - dv, du, dv), 2 => kutu(d + PAY - v - dv, u, dv, du), _ => kutu(v, u, dv, du) };
        p.govde(&[(yer_(gv.0, gv.2, gv.1, gv.3), KOSE + 8.0), (yer_(u, d + PAY - et, q, et), 0.0)]);
    }
    let o = yer.olcek;
    let px = |v: f32| (v * o).round() as i32;
    // pencere: gövde + çevresinde gölge payı; çizgi kenarı tam barın çizgisinde biter
    let (u0, en_px, d_px) = (px(bas - PAY), px(en + 2.0 * PAY), px(d + PAY));
    let (x, y, w, h) = match yer.yon.konum { 0 => (yer.kok.0 + u0, yer.kok.1 - d_px, en_px, d_px), 1 => (yer.kok.0 + u0, yer.kok.1, en_px, d_px), 2 => (yer.kok.0, yer.kok.1 + u0, d_px, en_px), _ => (yer.kok.0 - d_px, yer.kok.1 + u0, d_px, en_px) };
    if !p.gorunur() { p.girdi(|g| g.yay_kur(kimlik("panel-s"), 0.0)); }
    p.yerlestir(x, y, w, h);
    p.goster();
    p.yenile();
}
/// Açık panelin içeriği boy değiştirdi: aynı çapada yeniden yerleştirir (`acildi` yeniden çağrılır).
pub fn boyut_degisti<I: Icerik>(p: &Pencere, hiza: f32) { if let Some((y, c)) = p.ile::<Panel<I>, _>(|v, _| v.acik.then_some((v.yer, v.capa))).flatten() { ac::<I>(p, y, c, hiza) } }
/// Paneli kapatır (çizgiye geri iner).
pub fn kapat<I: Icerik>(p: &Pencere) { if p.ile::<Panel<I>, _>(|v, p| { let a = v.acik; if a { v.acik = false; v.i.kapandi(p); if let Some(f) = v.kapandiginda.clone() { f() } } a }) == Some(true) { p.yenile() } }

/// Canlandırmadan kapatır: başka bir panel açılırken.
pub fn hemen_kapat<I: Icerik>(p: &Pencere) {
    if !p.gorunur() { return }
    p.ile::<Panel<I>, _>(|v, p| { if std::mem::take(&mut v.acik) { v.i.kapandi(p) } if ACIK.get().is_some_and(|a| a.0 == p.no()) { v.bildir(None) } });
    p.gizle();
}

/// Panelin açtığı menü bitince: ön pencere bizdeyse panel öne döner, kullanıcı başka yere geçtiyse kapanır.
fn menuyu_bekle<I: Icerik>(p: Pencere) {
    sonra(60, move || {
        if bul_tur::<menu::MenuGorunum>().is_some() { return menuyu_bekle::<I>(p) }
        if !p.gorunur() || p.ile::<Panel<I>, _>(|v, _| v.acik) != Some(true) { return }
        let on = unsafe { GetForegroundWindow() };
        if on == p.hwnd() { return }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(on, Some(&mut pid)); }
        if on.0.is_null() || pid == std::process::id() { p.one_getir() } else { kapat::<I>(&p) }
    });
}
impl<I: Icerik> Gorunum for Panel<I> {
    fn ciz(&mut self, c: &mut Ciz) {
        let id = kimlik("panel-s");
        let s = if self.acik { c.yaylan_sonum(id, 1.0, 900.0, 0.86) } else { c.yaylan(id, 0.0, 2600.0) }.max(0.0);
        let (en, d) = self.olcu();
        let yon = self.yer.yon;
        if !self.acik && s <= 0.004 {
            if ACIK.get().is_some_and(|a| a.0 == c.p.no()) { self.bildir(None) }
            let p = c.p.clone();
            // sıra gelene kadar yeniden açılmış olabilir
            birazdan(move || if p.ile::<Panel<I>, _>(|v, _| v.acik) != Some(true) { p.gizle() });
            return;
        }
        if self.acik || ACIK.get().is_none_or(|a| a.0 == c.p.no()) { self.bildir(Some((c.p.no(), self.bas, self.bas + en, (s.min(1.0) * 16.0).round() / 16.0))) }

        // (u, v): u panelin başından, v çizgiden dışarı artı
        let derin = d + PAY;
        let xy = |u: f32, v: f32| -> Vector2 { let u = u + PAY; match yon.konum { 0 => n(u, derin - v), 1 => n(u, v), 2 => n(v, u), _ => n(derin - v, u) } };
        let kut = |u: f32, v: f32, du: f32, dv: f32| { let (a, b) = (xy(u, v), xy(u + du, v + dv)); kutu(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs()) };
        // yükselirken genişler: dar bir kabarmadan panele
        let e = 1.0 - (1.0 - s.min(1.0)).powi(3);
        let cu = (self.capa - self.bas).clamp(40.0, en - 40.0);
        let (sol, sag) = ((cu - 46.0) * (1.0 - e), en - (en - cu - 46.0) * (1.0 - e));
        let y = d * s;
        let kose = KOSE.min(y / 2.0).min((sag - sol) / 2.0);
        let etek = ETEK.min(y / 2.0);
        let saat = matches!(yon.konum, 0 | 2);
        let (sol_etek, sag_etek) = (self.bas + sol - etek >= 0.0, self.bas + sag + etek <= self.yer.uzun);
        let bicim = |kapali: bool| Yol::kur(|k| {
            let g = |k: &mut ciz::YolKurucu, u: f32, v: f32, r: f32, sa: bool| { let p = xy(u, v); k.yay(r, r, 0.0, false, sa, p.x, p.y) };
            let l = |k: &mut ciz::YolKurucu, u: f32, v: f32| { let p = xy(u, v); k.cizgi(p.x, p.y) };
            if sol_etek { let p = xy(sol - etek, 0.0); k.git(p.x, p.y); g(k, sol, etek, etek, !saat) } else { let p = xy(sol, 0.0); k.git(p.x, p.y) }
            l(k, sol, y - kose); g(k, sol + kose, y, kose, saat);
            l(k, sag - kose, y); g(k, sag, y - kose, kose, saat);
            if sag_etek { l(k, sag, etek); g(k, sag + etek, 0.0, etek, !saat) } else { l(k, sag, 0.0) }
            if kapali { k.kapat() }
        });
        let (dolu, cizgi) = (bicim(true), bicim(false));
        let (g, tm) = (gok::simdi(), t());
        c.golge(kut(sol, 0.0, sag - sol, y), kose, 9.0, Renk::SIYAH.alfa(0.34 * s.min(1.0)));
        c.yol_doldur(&dolu, tm.panel);
        // ışık çizgide nerede? panelin altındaysa panelin üst kenarına çıkar
        let gu = 20.0 + (self.yer.uzun - 40.0) * g.yol - self.bas;
        let ustte = gu > sol && gu < sag;
        let m = xy(gu, if ustte { y } else { 0.0 });
        c.yol_isik(&dolu, m, 210.0, if yon.dikey() { 210.0 } else { 90.0 }, &[(0.0, g.isik.alfa(0.12)), (0.4, g.isik.alfa(0.04)), (1.0, g.isik.alfa(0.0))]);
        super::gorunum::isikli_cizgi(c, &cizgi, m, &g);
        if ustte { let (yr, a, b) = (26.0 + 70.0 * g.tirmanis, sol + kose, sag - kose); let (x, z) = ((gu - yr).max(a), (gu + yr).min(b)); if z > x { super::gorunum::isik_huzmesi(c, xy(x, y), xy(z, y), m, yr, &g) } }
        // içerik: çizgi üstünden geçtikçe görünür
        let op = ((s - 0.45) / 0.5).clamp(0.0, 1.0);
        let k = kut(0.0, 0.0, en, d);
        if op > 0.0 {
            let kirp = kut(sol, 0.0, sag - sol, y);
            let i = &mut self.i;
            if op >= 1.0 { c.icinde(kirp, |c| i.ciz(c, k)) } else { c.icinde(kirp, |c| c.katman(k, 0.0, op, |c| i.ciz(c, k))) }
        }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        // çizgiye inen panel artık tıklama ve tuş almaz: ikinci tık işi iki kez yapar, kapanmış panelin yanına liste açardı
        if !self.acik && matches!(o, Olay::Bas { .. } | Olay::Tus { .. }) { return true }
        if self.i.olay(o, p) { return true }
        match o {
            Olay::Etkin(false) if self.i.etkinlesir() && self.acik => { let p = p.clone(); if bul_tur::<menu::MenuGorunum>().is_some() { menuyu_bekle::<I>(p) } else { birazdan(move || kapat::<I>(&p)) } true }
            // Alt+F4 pencereyi yok etmesin
            Olay::Kapat => { let p = p.clone(); birazdan(move || kapat::<I>(&p)); true }
            Olay::Tus { tus, .. } if VIRTUAL_KEY(*tus) == VK_ESCAPE => { let p = p.clone(); birazdan(move || kapat::<I>(&p)); true }
            _ => false,
        }
    }
}
/// Gizli panel penceresi kurar.
pub fn pencere<I: Icerik>(i: I) -> Pencere {
    let tur = if i.etkinlesir() { Tur::Panel } else { Tur::Katman };
    Pencere::ac(Ayar::yeni(tur, I::AD, 100.0, 100.0), Panel::yeni(i)).expect("panel penceresi")
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    use crate::bar::gorunum::sinama::{ornek, saatte};
    use crate::cekirdek::{sahne::*, sinama_baslat};
    use std::path::Path;
    struct Bos(f32, f32);
    impl Icerik for Bos {
        fn boyut(&self) -> (f32, f32) { (self.0, self.1) }
        fn ciz(&mut self, c: &mut Ciz, k: Kutu) { let mut k = k.ic(20.0); c.dolgu(k.ust(44.0), 12.0, t().kart); k.ust(16.0); for i in 0..5 { let s = k.ust(44.0); c.yazi(s, &format!("Örnek satır {i}"), yz(14.0)); } }
    }
    /// Barı alt ortaya yerleştirip yerini verir.
    pub fn bar_kur(m: (i32, i32), konum: u8) -> (Sahne, BarYeri) {
        let mut v = ornek(|_, _| {}); v.yon = Yon::yeni(konum);
        let (w, h) = v.boyut();
        let (kok, uzun) = v.cizgi_yeri(if konum >= 2 { h } else { w });
        let s = crate::bar::gorunum::sinama::ac(v);
        let o = s.p.olcek();
        let (pw, ph) = ((w * o) as i32, (h * o) as i32);
        let (x, y) = match konum { 0 => ((m.0 - pw) / 2, m.1 - ph), 1 => ((m.0 - pw) / 2, 0), 2 => (0, (m.1 - ph) / 2), _ => (m.0 - pw, (m.1 - ph) / 2) };
        s.p.yerlestir(x, y, pw, ph); s.durul();
        let yer = BarYeri { yon: Yon::yeni(konum), kok: (x + (kok.x * o).round() as i32, y + (kok.y * o).round() as i32), uzun, olcek: o };
        (s, yer)
    }
    fn masa(m: (i32, i32)) -> Masa { let g = crate::gok::simdi(); Masa::yeni(m.0 as u32, m.1 as u32, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440)) }
    #[test] fn yukselis() {
        sinama_baslat();
        let m = (1920, 1080);
        saatte(17.2, 0x5B3A6E);
        let (b, yer) = bar_kur(m, 0);
        let p = pencere(Bos(560.0, 480.0));
        p.girdi(|g| g.sakin = false);
        ac::<Bos>(&p, yer, 33.0, 0.0);
        let s = Sahne { p: p.clone() };
        // kare kare: yarı yolda ve sonunda görüntü al
        for i in 0..60 {
            crate::cekirdek::dongu::zaman_ileri(12.0); p.ciz_kare(); b.p.ciz_kare();
            if i == 5 { let mut d = masa(m); d.koy(&b.p).koy(&p); d.kaydet(Path::new("target/panel-yarim.png")) }
        }
        s.durul(); b.durul();
        let mut d = masa(m); d.koy(&b.p).koy(&p); d.kaydet(Path::new("target/panel-acik.png"));
        assert!(acik().is_some_and(|a| (a.2 - 1.0).abs() < 0.01));
        s.t(VK_ESCAPE);
        for _ in 0..60 { crate::cekirdek::dongu::zaman_ileri(12.0); p.ciz_kare(); s.durul() }
        assert!(acik().is_none() && !p.gorunur(), "Esc paneli çizgiye indirir");
        p.kapat(); b.p.kapat(); b.durul();
        crate::gok::ani_sabitle(None);
    }
    /// Kapanışın son karesi "gizle" der; o sıradayken panel yeniden açılırsa açık kalır (yoksa açık sanılan görünmez panel, boşa giden tıklama).
    #[test] fn kapanirken_acilan() {
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        let (b, yer) = bar_kur((1920, 1080), 0);
        let p = pencere(Bos(560.0, 480.0)); let s = Sahne { p: p.clone() };
        p.girdi(|g| g.sakin = false);
        let kare = || { crate::cekirdek::dongu::zaman_ileri(12.0); p.yenile(); p.ciz_kare() };
        ac::<Bos>(&p, yer, 33.0, 0.0); for _ in 0..60 { kare() }
        kapat::<Bos>(&p); let mut n = 0; while acik().is_some() && n < 200 { kare(); n += 1 }
        assert!(n > 1 && n < 200); ac::<Bos>(&p, yer, 33.0, 0.0); s.durul();
        assert!(p.gorunur() && p.ile::<Panel<Bos>, _>(|v, _| v.acik_mi()) == Some(true));
        p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
    /// Panel açıkken bar yer değiştirirse (açılışta görev çubuğu geç gizlenir, ayardan başka kenar seçilir) panel çizgide kalır.
    #[test] fn barla_tasinir() {
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        struct Sayan(u32, u32);
        impl Icerik for Sayan { fn boyut(&self) -> (f32, f32) { (420.0, 360.0) } fn ciz(&mut self, _: &mut Ciz, _: Kutu) {} fn acildi(&mut self, _: &Pencere) { self.0 += 1 } fn tasindi(&mut self) { self.1 += 1 } }
        let (b, yer) = bar_kur((1920, 1080), 0);
        let p = pencere(Sayan(0, 0)); let s = Sahne { p: p.clone() };
        let say = || p.ile::<Panel<Sayan>, _>(|v, _| (v.i.0, v.i.1)).unwrap();
        tasi::<Sayan>(&p, yer); assert!(!p.gorunur(), "kapalı panel açılmaz");
        ac::<Sayan>(&p, yer, yer.uzun / 2.0, 0.5); s.durul(); let y = p.yer();
        let alt = BarYeri { kok: (yer.kok.0, yer.kok.1 - 72), ..yer };
        tasi::<Sayan>(&p, alt); tasi::<Sayan>(&p, alt); s.durul(); assert_eq!((p.yer(), say()), ((y.0, y.1 - 72), (1, 1)));
        // başka kenar: sağdaki çizginin ortasında, solunda durur
        let sag = BarYeri { yon: Yon::yeni(3), kok: (1900, 100), uzun: 800.0, olcek: yer.olcek }; tasi::<Sayan>(&p, sag); s.durul();
        let (y, k) = (p.yer(), p.boyut_px()); assert!(y.0 + k.0 == 1900 && ((y.1 + k.1 / 2) as f32 - 100.0 - 400.0 * yer.olcek).abs() < 3.0, "{y:?} {k:?}");
        p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
    #[test] fn bari_az_yenile() {
        // bar yalnız panel yükselirken / inerken yenilenir: açık paneldeki imleç yanıp sönmesi barı çizdirmez
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        let (b, yer) = bar_kur((1920, 1080), 0);
        let p = pencere(Bos(560.0, 480.0));
        let n = std::rc::Rc::new(Cell::new(0)); let n2 = n.clone();
        p.ile::<Panel<Bos>, _>(|v, _| v.yenilenen = Some(Box::new(move || n2.set(n2.get() + 1))));
        p.girdi(|g| g.sakin = false);
        let kare = |k| for _ in 0..k { crate::cekirdek::dongu::zaman_ileri(1000.0 / 60.0); p.yenile(); p.ciz_kare() };
        ac::<Bos>(&p, yer, 33.0, 0.0); kare(60);
        assert!((1..=17).contains(&n.get()), "açılış: {}", n.get());
        n.set(0); kare(60); assert_eq!(n.get(), 0, "açık dururken");
        kapat::<Bos>(&p); kare(60); assert!((1..=17).contains(&n.get()) && acik().is_none(), "kapanış: {}", n.get());
        ac::<Bos>(&p, yer, 33.0, 0.0); kare(30); n.set(0);
        hemen_kapat::<Bos>(&p); assert!(n.get() == 1 && acik().is_none(), "canlandırmasız kapanış da bara bildirilir");
        p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
    #[test] fn kisa_bar_uzar() {
        sinama_baslat();
        saatte(20.0, 0x3B2F5B);
        let (b, yer) = bar_kur((1920, 1080), 0);
        b.p.ile::<crate::bar::gorunum::BarGorunum, _>(|v, _| { v.ogeler.truncate(2); v.medya = None });
        let p = pencere(Bos(600.0, 480.0));
        let gerek = gereken::<Bos>(&p, yer.yon);
        let (kok, uzun) = b.p.ile::<crate::bar::gorunum::BarGorunum, _>(|v, p| { v.en_az = gerek; v.cizgi_yeri(p.boyut().0) }).unwrap();
        assert!((uzun - gerek).abs() < 0.5, "{uzun} {gerek}");
        let o = b.p.olcek();
        let yer = BarYeri { kok: (b.p.yer().0 + (kok.x * o).round() as i32, yer.kok.1), uzun, ..yer };
        ac::<Bos>(&p, yer, 33.0, 0.0);
        b.durul();
        let mut d = masa((1920, 1080)); d.koy(&b.p).koy(&p); d.kaydet(Path::new("target/panel-kisa.png"));
        kapat::<Bos>(&p); b.durul(); p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
    #[test] fn her_kenarda() {
        sinama_baslat();
        let m = (1920, 1400);
        for konum in 1..4u8 {
            saatte(11.0, 0x2F5D43);
            let (b, yer) = bar_kur(m, konum);
            let p = pencere(Bos(420.0, 360.0));
            ac::<Bos>(&p, yer, yer.uzun - 30.0, 1.0);
            b.durul();
            let mut d = masa(m); d.koy(&b.p).koy(&p); d.kaydet(Path::new(&format!("target/panel-konum{konum}.png")));
            kapat::<Bos>(&p); b.durul(); p.kapat(); b.p.kapat(); b.durul();
        }
        crate::gok::ani_sabitle(None);
    }
}
