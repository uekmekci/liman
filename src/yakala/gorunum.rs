//! Ekranı kaplayan katman: dondurulmuş resim, karartma, seçim çizgisi, büyüteç ve araç çubuğu. Ekran başına bir pencere, ortak oturum.
use super::{ekran::*, isaret::*, oturum::*};
use crate::{bar::gorunum::isik_huzmesi, cekirdek::{bilesen::halka, pencere::hepsini_yenile, *}, gok};
use std::{cell::RefCell, rc::Rc};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows_numerics::{Matrix3x2, Vector2};

const CIZGI: Simge = Simge("M5 19 19 5");
const MOZAIK: Simge = Simge("M5 3H19A2 2 0 0 1 21 5V19A2 2 0 0 1 19 21H5A2 2 0 0 1 3 19V5A2 2 0 0 1 5 3ZM3 9H21M3 15H21M9 3V21M15 3V21");
const OKU: Simge = Simge("M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M7 8h8M7 12h10M7 16h6");
/// Araçlar: simge, ad, tuş.
const ARACLAR: [(Arac, Simge, &str, VIRTUAL_KEY); 12] = [
    (Arac::Tasi, simge::TASI, "Seç ve taşı (V)", VK_V), (Arac::Ciz(Tip::Ok), simge::OK_CIZ, "Ok (A)", VK_A), (Arac::Ciz(Tip::Kutu), simge::KARE, "Kutu (R)", VK_R), (Arac::Ciz(Tip::Daire), simge::CEMBER, "Daire (C)", VK_C),
    (Arac::Ciz(Tip::Cizgi), CIZGI, "Çizgi (D)", VK_D), (Arac::Ciz(Tip::Kalem), simge::KALEM, "Kalem (P)", VK_P), (Arac::Ciz(Tip::Fosfor), simge::FOSFOR, "Fosforlu (M)", VK_M), (Arac::Ciz(Tip::Yazi), simge::YAZI, "Yazı (T)", VK_T),
    (Arac::Ciz(Tip::Numara), simge::SAYI, "Numara (N)", VK_N), (Arac::Ciz(Tip::Mozaik), MOZAIK, "Mozaik (B)", VK_B), (Arac::Ciz(Tip::Kapat), simge::GOZ_KAPALI, "Tamamen kapat (K): parola ve kart numarası için", VK_K), (Arac::Silgi, simge::SILGI, "Silgi (E)", VK_E),
];
const KENARLAR: [((i32, i32), &str, Imlec); 8] = [
    ((0, -1), "Üst kenar", Imlec::DikeyBoyut), ((0, 1), "Alt kenar", Imlec::DikeyBoyut), ((-1, 0), "Sol kenar", Imlec::YatayBoyut), ((1, 0), "Sağ kenar", Imlec::YatayBoyut),
    ((-1, -1), "Sol üst köşe", Imlec::CaprazBoyut), ((1, 1), "Sağ alt köşe", Imlec::CaprazBoyut), ((1, -1), "Sağ üst köşe", Imlec::CaprazBoyut2), ((-1, 1), "Sol alt köşe", Imlec::CaprazBoyut2),
];
const CUBUK: f32 = 44.0;
const DUGME: f32 = 32.0;
const AYRAC: f32 = 13.0;
const PAY: f32 = 6.0;

#[derive(Clone, Copy, PartialEq)]
enum D { Arac(usize), Ayrac, Geri, Yinele, Oku, Igne, Daha, Kaydet, Kopyala, Kapat }
const EYLEMLER: [D; 10] = [D::Geri, D::Yinele, D::Ayrac, D::Oku, D::Igne, D::Daha, D::Ayrac, D::Kaydet, D::Kopyala, D::Kapat];
enum Eylem { Arac(Arac), Renk(usize), Kalin(usize), Geri, Yinele, TumEkran, SonAlan, Daha(Kutu), Cikis(Cikis) }

pub struct Yuzey {
    pub i: usize,
    pub o: Rc<RefCell<Oturum>>,
    cikis: Rc<dyn Fn(Cikis)>,
    /// Klavyeyle (Tab) geziliyor: Enter odaktaki düğmenindir.
    sekme: bool,
    uzerinde: Option<usize>,
    #[cfg(test)] kare: u32,
}
/// Farenin DIP yeri → ekran pikseli. İleti pikseli ölçeğe böler; geri çarpınca 333 yerine 332,99997 çıkabilir: aşağı değil en yakına yuvarlanır.
fn piksel(v: f32, olcek: f32) -> i32 { (v * olcek).round() as i32 }

fn dugme_eni(d: D) -> f32 { match d { D::Ayrac => AYRAC, D::Kopyala => olc("Kopyala", yz(13.0).kalin(600)).0 + 24.0 + 6.0, _ => DUGME } }
/// Çubuk sığmıyorsa araçlar ve eylemler iki sıraya bölünür.
fn siralar(en: f32) -> Vec<Vec<D>> {
    let a: Vec<D> = (0..ARACLAR.len()).map(D::Arac).collect();
    let tek: Vec<D> = a.iter().copied().chain([D::Ayrac]).chain(EYLEMLER).collect();
    if sira_eni(&tek) <= en { vec![tek] } else { vec![a, EYLEMLER.to_vec()] }
}
fn sira_eni(l: &[D]) -> f32 { l.iter().map(|d| dugme_eni(*d)).sum::<f32>() + 2.0 * PAY }
const RAF: f32 = 2.0 * PAY + 6.0 * 30.0 + AYRAC + 4.0 * DUGME;
/// Çubuğun ve renk rafının yeri (raf sağa mı dayalı). Seçimin altı, üstü, dışında kalan yerler, en son içi; her zaman ekranda.
/// Raf açılınca çubuk yer değiştirmesin diye rafın yeri baştan hesaba katılır.
fn cubuk_yeri(ekran: Kutu, s: Kutu, w: f32, h: f32) -> (Kutu, Kutu, bool) {
    let e = ekran.ic(8.0);
    let x = (s.sag_x() - w).min(e.sag_x() - w).max(e.x);
    let (alt, ust, r) = (s.alt_y() + 10.0, s.y - 10.0 - h, CUBUK + PAY);
    let sigar = |y: f32, h: f32| y >= e.y && y + h <= e.alt_y();
    let y = if sigar(alt, h + r) || !sigar(ust - r, h + r) && sigar(alt, h) { alt } else if sigar(ust, h) { ust } else { (s.alt_y() - 14.0 - h).min(e.alt_y() - h).max(e.y) };
    let k = kutu(x, y, w, h);
    let raf = |x: f32, y: f32| kutu(x, y, RAF, CUBUK);
    let altta = y == alt;
    let (dik, ters) = if altta { (k.alt_y() + PAY, y - r) } else { (y - r, k.alt_y() + PAY) };
    // üst üste sığmazsa çubuğun yanına, orası da darsa seçimin öbür yanına, en son içine
    if sigar(dik, CUBUK) { (k, raf(x, dik), false) }
    else if x - 8.0 - RAF >= e.x { (k, raf(x - 8.0 - RAF, y), true) }
    else if k.sag_x() + 8.0 + RAF <= e.sag_x() { (k, raf(k.sag_x() + 8.0, y), false) }
    else if altta && s.y - 10.0 - CUBUK >= e.y { (k, raf((s.sag_x() - RAF).max(e.x), s.y - 10.0 - CUBUK), true) }
    else { (k, raf(x, ters), false) }
}

/// Bizim gövde: opak panel, üst kenarında ince çizgi. `isikli`: ışık bu yüzeyde (seçim yokken).
pub fn govde(c: &Ciz, k: Kutu, r: f32, isikli: bool) {
    let (g, tm) = (gok::simdi(), t());
    c.golge(k, r, 8.0, Renk::SIYAH.alfa(0.38));
    c.dolgu(k, r, tm.panel);
    let i = k.ic(0.75);
    let r2 = r - 0.75;
    let y = Yol::kur(|y| { y.git(i.x, i.y + r2 + 4.0); y.cizgi(i.x, i.y + r2); y.yay(r2, r2, 0.0, false, true, i.x + r2, i.y); y.cizgi(i.sag_x() - r2, i.y); y.yay(r2, r2, 0.0, false, true, i.sag_x(), i.y + r2); y.cizgi(i.sag_x(), i.y + r2 + 4.0) });
    let kenar = |a: f32| [(0.0, Renk::BEYAZ.alfa(a)), (1.0, Renk::BEYAZ.alfa(0.0))];
    if !isikli { c.yol_gecis_ciz(&y, 1.0, n(k.x, k.y), n(k.x, k.y + r + 6.0), &kenar(0.22)); return }
    let m = n(k.x + r + (k.w - 2.0 * r) * g.yol, i.y);
    c.isik(k, r, m, 150.0, 50.0, &[(0.0, g.isik.alfa(0.13)), (0.5, g.isik.alfa(0.04)), (1.0, g.isik.alfa(0.0))]);
    c.yol_gecis_ciz(&y, 1.5, n(k.x, k.y), n(k.x, k.y + r + 6.0), &kenar(0.22));
    let yr = 26.0 + 40.0 * g.tirmanis;
    isik_huzmesi(c, n((m.x - yr).max(k.x + r), i.y), n((m.x + yr).min(k.sag_x() - r), i.y), m, yr, &g);
}

impl Yuzey {
    pub fn yeni(i: usize, o: Rc<RefCell<Oturum>>, cikis: Rc<dyn Fn(Cikis)>) -> Yuzey { Yuzey { i, o, cikis, sekme: false, uzerinde: None, #[cfg(test)] kare: 0 } }
    fn cik(&self, c: Cikis) { let f = self.cikis.clone(); birazdan(move || f(c)) }

    fn eylem(&mut self, e: Eylem, p: &Pencere) {
        let mut o = self.o.borrow_mut();
        match e {
            Eylem::Arac(a) => { o.yazi_bitir(); o.arac = a; o.secili = None }
            Eylem::Renk(r) => o.bicimle(Some(r), None),
            Eylem::Kalin(k) => o.bicimle(None, Some(k)),
            Eylem::Geri => { o.yazi_bitir(); o.geri_al() }
            Eylem::Yinele => o.yinele(),
            Eylem::TumEkran => { let e = o.ekranlar[self.i].yer; o.sec(e) }
            Eylem::SonAlan => if let Some(a) = o.son_alan() { o.sec(a) },
            Eylem::Cikis(c) => { o.yazi_bitir(); drop(o); self.cik(c) }
            Eylem::Daha(k) => {
                let p = p.clone();
                birazdan(move || Menu::<Yuzey>::yeni()
                    .oge("Farklı kaydet…", simge::KAYDET, "Ctrl+Shift+S", |v, _| v.cik(Cikis::Farkli)).ayrac()
                    .baslik("Yeniden çek")
                    .oge("3 saniye sonra", simge::ZAMANLAYICI, "", |v, _| v.cik(Cikis::Gecikme(3)))
                    .oge("5 saniye sonra", simge::ZAMANLAYICI, "", |v, _| v.cik(Cikis::Gecikme(5)))
                    .oge("10 saniye sonra", simge::ZAMANLAYICI, "", |v, _| v.cik(Cikis::Gecikme(10)))
                    .ac_altinda(&p, k));
            }
        }
        hepsini_yenile();
    }
}

/// Seçim çizgisi: beyaz ince çizgi, üstünde ışık. `m` ışığın yeri.
fn cizgi(c: &Ciz, k: Kutu, m: Vector2, g: &gok::Gok) {
    let k = c.px_kutu(k);
    c.cerceve(k.ic(-2.0 * c.ince()), 0.0, Renk::SIYAH.alfa(0.38), 2.0 * c.ince());
    c.isik_cerceve(k.ic(-1.0 / c.olcek), 0.0, 1.5, m, 340.0, 340.0, &[(0.0, g.isik), (0.35, g.isik.karis(Renk::BEYAZ, 0.6)), (1.0, Renk::BEYAZ.alfa(0.92))]);
}
/// Çizginin üstüne yatan ışık ve dışarıya düşen parıltısı.
fn isik_yatir(c: &Ciz, k: Kutu, m: Vector2, g: &gok::Gok) {
    let yr = (34.0 + 50.0 * g.tirmanis).min(k.w * 0.4);
    let yay = (yr * 2.2).min(k.w * 0.5);
    c.isik(kutu(m.x - yay, m.y - 34.0, yay * 2.0, 34.0 - 1.0), 0.0, n(m.x, m.y), yay, 34.0, &[(0.0, g.isik.alfa(0.42)), (0.35, g.isik.alfa(0.16)), (1.0, g.isik.alfa(0.0))]);
    isik_huzmesi(c, n((m.x - yr).max(k.x), m.y - 0.5), n((m.x + yr).min(k.sag_x()), m.y - 0.5), n(m.x, m.y - 0.5), yr, g);
}
/// Tutamaklar çizginin kalınlaşan parçalarıdır: köşelerde dirsek, kenar ortalarında kısa çizgi.
fn tutamaklar(c: &Ciz, k: Kutu) {
    let k = c.px_kutu(k).ic(-1.25);
    let (u, r) = (16f32.min(k.w / 3.0).min(k.h / 3.0), Renk::BEYAZ);
    let y = Yol::kur(|y| {
        for (x, yy, sx, sy) in [(k.x, k.y, 1.0, 1.0), (k.sag_x(), k.y, -1.0, 1.0), (k.sag_x(), k.alt_y(), -1.0, -1.0), (k.x, k.alt_y(), 1.0, -1.0)] { y.git(x + u * sx, yy); y.cizgi(x, yy); y.cizgi(x, yy + u * sy) }
        if k.w > 84.0 { for yy in [k.y, k.alt_y()] { y.git(k.mx() - 9.0, yy); y.cizgi(k.mx() + 9.0, yy) } }
        if k.h > 84.0 { for x in [k.x, k.sag_x()] { y.git(x, k.my() - 9.0); y.cizgi(x, k.my() + 9.0) } }
    });
    c.yol_ciz(&y, Renk::SIYAH.alfa(0.30), 4.5);
    c.yol_ciz(&y, r, 3.0);
}

impl Gorunum for Yuzey {
    fn ciz(&mut self, c: &mut Ciz) {
        let rc = self.o.clone();
        let mut o = rc.borrow_mut();
        let o = &mut *o;
        #[cfg(test)] { self.kare += 1; }
        let (i, g) = (self.i, gok::simdi());
        let (yer, olcek) = (o.ekranlar[i].yer, c.olcek);
        c.ham(kutu(0.0, 0.0, yer.w as f32 / olcek, yer.h as f32 / olcek), o.ekranlar[i].resim.clone());
        let dip = |p: Px| kutu((p.x - yer.x) as f32 / olcek, (p.y - yer.y) as f32 / olcek, p.w as f32 / olcek, p.h as f32 / olcek);
        let burada = o.ekran_no(o.fare) == i;
        let fare = n((o.fare.0 - yer.x) as f32 / olcek, (o.fare.1 - yer.y) as f32 / olcek);
        let bosta = matches!(o.islem, Islem::Yok);
        let alan_ciziliyor = matches!(o.islem, Islem::Alan { asildi: true, .. });
        let boyutlaniyor = alan_ciziliyor || matches!(o.islem, Islem::Boyutla { .. });
        o.cubuklar.retain(|x| x.0 != i);
        let mut eylem: Option<Eylem> = None;

        // 1. karartma: seçimin ya da imlecin altındaki pencerenin dışı
        let acik = o.secim.unwrap_or_else(|| o.hedef());
        let gk = acik.kesisim(&yer);
        let (tam, k) = (c.alan, if gk.bos() { kutu(0.0, 0.0, 0.0, 0.0) } else { dip(gk) });
        let kara = Renk::SIYAH.alfa(0.56);
        if gk.bos() { c.dolgu(tam, 0.0, kara) } else {
            for d in [kutu(0.0, 0.0, tam.w, k.y), kutu(0.0, k.alt_y(), tam.w, tam.h - k.alt_y()), kutu(0.0, k.y, k.x, k.h), kutu(k.sag_x(), k.y, tam.w - k.sag_x(), k.h)] { c.dolgu(c.px_kutu(d), 0.0, kara) }
        }
        c.bolge_ayrinti(kimlik("alan"), tam, if o.secim.is_none() { Imlec::Arti } else { Imlec::Ok }, false, "Ekran görüntüsü alanı", Rol::Bilgi);

        // 2. çizimler
        if o.secim.is_some() && !gk.bos() {
            let gizli = o.yazi.as_ref().and_then(|y| y.eski);
            let mut l: Vec<&Isaret> = o.l.iter().enumerate().filter(|(j, _)| Some(*j) != gizli).map(|(_, m)| &**m).collect();
            if let Islem::Ciz(m) = &o.islem { l.push(m) }
            if !l.is_empty() {
                // çizimler sanal masaüstü pikselindedir
                let s = 1.0 / olcek;
                c.icinde(k, |c| c.matris(Matrix3x2 { m11: s, m12: 0.0, m21: 0.0, m22: s, m31: -yer.x as f32 * s, m32: -yer.y as f32 * s }, |c| super::isaret::ciz(c, &l)));
            }
        }

        // 3. seçim çizgisi, ölçü, tutamaklar
        let mut tum = dip(acik);
        // ekranın kenarına dayanan çizgi dışarıda kalmasın
        let ic = 3.0;
        if acik.x == yer.x { tum.x += ic; tum.w -= ic } if acik.y == yer.y { tum.y += ic; tum.h -= ic }
        if acik.sag() == yer.sag() { tum.w -= ic } if acik.alt() == yer.alt() { tum.h -= ic }
        let hedef_isik = if boyutlaniyor || matches!(o.islem, Islem::Alan { .. }) { n(fare.x.clamp(tum.x, tum.sag_x()), fare.y.clamp(tum.y, tum.alt_y())) } else { n(tum.x + tum.w * (0.06 + 0.88 * g.yol), tum.y) };
        let (ix, iy) = (kimlik("isik-x"), kimlik("isik-y"));
        if boyutlaniyor || o.secim.is_none() { c.gi.yay_kur(ix, hedef_isik.x); c.gi.yay_kur(iy, hedef_isik.y) }
        let m = n(c.yaylan(ix, hedef_isik.x, 260.0), c.yaylan(iy, hedef_isik.y, 260.0));
        if !gk.bos() || o.secim.is_some() { cizgi(c, tum, m, &g) }
        if o.secim.is_some() {
            let ic_imlec = match o.arac { Arac::Tasi => Imlec::Tasi, Arac::Ciz(Tip::Yazi) => Imlec::Yazi, _ => Imlec::Arti };
            c.bolge_ayrinti(kimlik("secim"), tum, ic_imlec, false, "Seçilen alan", Rol::Bilgi);
            if bosta && o.yazi.is_none() {
                let y = 7.0;
                for (kn, ad, im) in KENARLAR {
                    let kk = |v: i32, a: f32, u: f32| match v { -1 => (a - y, 2.0 * y), 1 => (a + u - y, 2.0 * y), _ => (a + y, (u - 2.0 * y).max(0.0)) };
                    let ((x, w), (yy, h)) = (kk(kn.0, tum.x, tum.w), kk(kn.1, tum.y, tum.h));
                    c.bolge_ayrinti(kimlik(("kenar", kn)), kutu(x, yy, w, h), im, false, ad, Rol::Bilgi);
                }
            }
            if !alan_ciziliyor { tutamaklar(c, tum) }
        }
        if !boyutlaniyor && yer.icinde(acik.x + (acik.w as f32 * (0.06 + 0.88 * g.yol)) as i32, acik.y) { isik_yatir(c, tum, m, &g) }
        if let Some(u) = self.uzerinde.or(o.secili).filter(|_| matches!(o.islem, Islem::Yok | Islem::IsaretTasi { .. })) {
            if let Some(m) = o.l.get(u).filter(|_| o.arac != Arac::Tasi || !o.kenar().is_some_and(|_| bosta)) {
                let s = m.sinir();
                let k = kutu((s.x - yer.x as f32) / olcek, (s.y - yer.y as f32) / olcek, s.w / olcek, s.h / olcek).ic(-5.0);
                let secili = o.secili == Some(u);
                c.cerceve(k, 5.0, Renk::SIYAH.alfa(0.35), 2.5);
                c.cerceve(k.ic(0.5), 4.5, Renk::BEYAZ.alfa(if secili { 0.95 } else { 0.6 }), if secili { 1.5 } else { 1.0 });
            }
        }

        // 4. araç çubuğu (seçimin sağ alt köşesinin ekranında)
        let mut ust_dolu = None;
        if let Some(s) = o.secim {
            if o.ekran_no((s.sag() - 1, s.alt() - 1)) == i && (bosta || matches!(o.islem, Islem::Ciz(_) | Islem::Sil(_) | Islem::IsaretTasi { .. })) {
                let cizilir = matches!(o.islem, Islem::Yok | Islem::IsaretTasi { .. });
                let sira = siralar(tam.w - 16.0);
                let w = sira.iter().map(|l| sira_eni(l)).fold(0.0, f32::max);
                let raf = o.raf();
                let h = CUBUK + (sira.len() as f32 - 1.0) * (DUGME + 4.0);
                let (b, rk, saga) = cubuk_yeri(tam, dip(s), w, h);
                let ck = c.px_kutu(b);
                if b.y < tum.y { ust_dolu = Some(b.x) }
                if raf.is_some() && rk.y < tum.y && ust_dolu.is_none() { ust_dolu = Some(rk.x) }
                // çizerken çubuğun altına da girilebilsin: solar, tıklama almaz
                if cizilir { o.cubuklar.push((i, ck)); eylem = self.cubuk(c, o, ck, &sira) }
                if let Some(t) = raf.filter(|_| cizilir) { if t.renkli() || t.kalinlikli() { let (rk, e) = raf_ciz(c, o, t, rk, saga); o.cubuklar.push((i, rk)); eylem = eylem.or(e) } }
            }
            // ölçü: seçimin üstünde solda; yer yoksa içinde
            let (en, d) = (dip(s), yz(13.0).baslik().kalin(500).esit());
            let m = format!("{} × {}", s.w, s.h);
            let w = olc(&m, d).0;
            let ustte = en.y >= 40.0 && ust_dolu.is_none_or(|x| en.x.max(8.0) + w + 24.0 < x);
            if o.ekran_no((s.x, s.y)) == i {
                let kk = if ustte { kutu(en.x.max(8.0) - 1.0, en.y - 32.0, w + 18.0, 24.0) } else { kutu(en.x.max(0.0) + 10.0, en.y.max(0.0) + 10.0, w + 18.0, 24.0) };
                c.dolgu(kk, 8.0, t().panel.alfa(0.92));
                c.yazi(kk, &m, d.orta().renk(t().yazi));
            }
        }

        // 5. yazı kutusu
        let burasi = o.yazi.as_ref().is_some_and(|d| o.ekran_no((d.i.n[0].x as i32, d.i.n[0].y as i32)) == i);
        if let Some(d) = o.yazi.as_mut().filter(|_| burasi) {
            let (b, h) = (d.i.kalin / olcek, d.i.kalin * SATIR / olcek);
            let (x, y) = ((d.i.n[0].x - yer.x as f32) / olcek, (d.i.n[0].y - yer.y as f32) / olcek);
            let st = yz(b).kalin(600).renk(d.i.renk);
            let w = d.satirlar.iter().map(|s| olc(s, st).0).fold(0.0, f32::max);
            let tk = kutu(x, y, (w + 24.0).max(72.0), h * d.satirlar.len() as f32).ic2(-6.0, -3.0);
            c.cerceve(tk, 5.0, Renk::SIYAH.alfa(0.35), 2.5);
            c.cerceve(tk.ic(0.75), 4.5, Renk::BEYAZ.alfa(0.9), 1.0);
            // satır başında geri silme üst satırla birleştirir (tuş kutunundur, kutu işlemeden önce bakılır)
            if d.s > 0 && c.gi.metin_secimi(d.kutu()) == (0, 0) && c.gi.metin_bekleyen(d.kutu(), VK_BACK, false) { let a = d.satirlar.remove(d.s); let u = d.satirlar[d.s - 1].len(); d.satirlar[d.s - 1] += &a; d.satira(d.s - 1, u) }
            // Ctrl+C de kutunundur: seçili yazı yoksa görüntüyü kopyalar
            if c.gi.metin_bekleyen(d.kutu(), VK_C, true) { let (a, b) = c.gi.metin_secimi(d.kutu()); if a == b { eylem = Some(Eylem::Cikis(Cikis::Kopyala)) } }
            let mut git = None;
            for j in 0..d.satirlar.len() {
                let sk = kutu(x, y + j as f32 * h, tk.w - 6.0, h);
                if j != d.s { if c.bolge_ayrinti(kimlik(("yazi-satir", j)), sk, Imlec::Yazi, false, &d.satirlar[j], Rol::Metin).basti { git = Some(j) } c.yazi(sk, &d.satirlar[j], st); continue }
                let id = d.kutu();
                if std::mem::take(&mut d.odakla) { c.gi.odakla(id); if let Some(k) = d.imlec.take() { c.gi.metin_araligi(id, k, k) } c.surdur() }
                c.metin_kutusu(id, sk, &mut d.satirlar[j], "Yazı", st);
            }
            if let Some(j) = git { d.satira(j, usize::MAX); c.surdur() }
            o.cubuklar.push((i, tk));
        }

        // 6. seçimden önce: ne yapılacağı ve hazır alanlar
        if o.secim.is_none() && burada && bosta { let e = serit(c, o, i); eylem = eylem.or(e) }

        // 7. büyüteç ve fırça ucu
        let cubukta = o.cubuklar.iter().any(|(j, k)| *j == i && k.icinde(fare.x, fare.y));
        if burada && !cubukta && (o.secim.is_none() || boyutlaniyor) { buyutec(c, o, fare, tam) }
        if burada && !cubukta && bosta && o.yazi.is_none() && o.secim.is_some_and(|s| s.icinde(o.fare.0, o.fare.1)) && o.kenar().is_none() {
            if let Arac::Ciz(t @ (Tip::Kalem | Tip::Fosfor | Tip::Numara)) = o.arac {
                let (r, b) = (Renk::h(RENKLER[*o.renk_no()].0), t.kalinlik(o.tercih.kalin));
                match t { Tip::Fosfor => c.dolgu(kutu(fare.x - b * 0.19, fare.y - b / 2.0, b * 0.38, b), 0.0, r.alfa(0.5)), Tip::Numara => c.daire(fare, b, r.alfa(0.4)), _ => c.daire(fare, (b / 2.0).max(1.5), r) }
            }
        }
        if let Some(e) = eylem { let p = c.p.clone(); birazdan(move || { p.ile::<Yuzey, _>(|v, p| v.eylem(e, p)); }) }
    }

    fn olay(&mut self, ol: &Olay, p: &Pencere) -> bool {
        let rc = self.o.clone();
        let mut o = rc.borrow_mut();
        let yer = o.ekranlar[self.i].yer;
        // sahibi olduğumuz ekranın dışına sürüklenince de (fare yakalıyken) koordinat gelir
        let px = |x: f32, y: f32| (yer.x + piksel(x, p.olcek()), yer.y + piksel(y, p.olcek()));
        match ol {
            Olay::FareGit { x, y } => {
                let (eh, ee) = (o.hedef(), o.ekran_no(o.fare));
                o.fare = px(*x, *y);
                if !matches!(o.islem, Islem::Yok) { o.kaydi(); drop(o); hepsini_yenile(); return true }
                let u = if o.secim.is_some_and(|s| s.icinde(o.fare.0, o.fare.1)) && matches!(o.arac, Arac::Tasi | Arac::Silgi) && o.yazi.is_none() { o.uzerindeki() } else { None };
                let izle = o.secim.is_none() || matches!(o.arac, Arac::Ciz(Tip::Kalem | Tip::Fosfor | Tip::Numara));
                // öbür ekranlar ancak imleç ekran ya da hedef pencere değiştirince çizilir: üç 4K ekran her fare adımında yeniden çizilmesin
                let cok = o.ekranlar.len() > 1 && o.secim.is_none() && (o.hedef() != eh || o.ekran_no(o.fare) != ee);
                if std::mem::replace(&mut self.uzerinde, u) != u || izle { drop(o); if cok { hepsini_yenile() } else { p.yenile() } }
                false
            }
            Olay::Bas { d, x, y, adet } => {
                self.sekme = false;
                o.fare = px(*x, *y);
                if o.cubuklar.iter().any(|(j, k)| *j == self.i && k.icinde(*x, *y)) { return false }
                match d {
                    Dugme::Sol => if let Some(c) = o.basti(*adet == 2) { self.cik(c) },
                    Dugme::Sag => if o.vazgec() { self.cik(Cikis::Vazgec) },
                    _ => {}
                }
                self.uzerinde = None;
                drop(o); hepsini_yenile();
                true
            }
            Olay::Birak { x, y, .. } => {
                if matches!(o.islem, Islem::Yok) { return false }
                o.fare = px(*x, *y);
                o.kaydi(); o.birakti();
                drop(o); hepsini_yenile();
                true
            }
            // Alt+Tab, bildirim: süren hareket olduğu yerde biter, çizim kaybolmaz
            Olay::Odak(false) => { if !matches!(o.islem, Islem::Yok) { o.birakti() } o.shift = false; false }
            Olay::Teker { dikey, .. } => {
                let k = o.tercih.kalin;
                let y = if *dikey > 0.0 { (k + 1).min(3) } else { k.saturating_sub(1) };
                if o.raf().is_some_and(Tip::kalinlikli) && y != k { o.bicimle(None, Some(y)) }
                true
            }
            Olay::TusBirak { tus } => {
                match VIRTUAL_KEY(*tus) {
                    VK_SHIFT => { o.shift = false; if !matches!(o.islem, Islem::Yok) { o.kaydi(); drop(o); hepsini_yenile() } }
                    _ => {}
                }
                false
            }
            Olay::Tus { tus, ctrl, shift, alt, tekrar } => self.tus(&mut o, VIRTUAL_KEY(*tus), (*ctrl, *shift, *alt, *tekrar), p),
            // başka bir program pencereyi oynatırsa ekrana geri otur
            Olay::Boyut => { if p.boyut_px() != (yer.w, yer.h) { let p = p.clone(); birazdan(move || p.yerlestir(yer.x, yer.y, yer.w, yer.h)) } false }
            // Esc, odak bize verilmediyse genel kısayol olarak gelir
            Olay::Ileti { m, .. } if *m == windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY => { self.cik(Cikis::Vazgec); true }
            Olay::Kapat => { self.cik(Cikis::Vazgec); true }
            // ekran takıldı, çıkarıldı ya da ölçek değişti: donmuş resim artık masaya oturmuyor
            Olay::Sistem(SistemOlay::Ekran) if !sinamada() => { if !ekranlar().iter().map(|e| (e.0, e.1)).eq(o.ekranlar.iter().map(|e| (e.yer, e.olcek))) { self.cik(Cikis::DuzenDegisti) } false }
            _ => false,
        }
    }
}

impl Yuzey {
    fn tus(&mut self, o: &mut Oturum, v: VIRTUAL_KEY, (ctrl, shift, alt, tekrar): (bool, bool, bool, bool), p: &Pencere) -> bool {
        if v == VK_ESCAPE { self.cik(Cikis::Vazgec); return true }
        if v == VK_SHIFT { o.shift = true; if !matches!(o.islem, Islem::Yok) { o.kaydi() } return true }
        if v == VK_TAB { self.sekme = true; return false }
        // bir hareket sürerken (düğme basılı) tuşlar beklesin
        if alt || !matches!(o.islem, Islem::Yok) { return false }
        if ctrl {
            let secili = o.secim.is_some() && (o.yazi.is_none() || matches!(v, VK_C | VK_S)); // yazarken Ctrl+ok seçimi boyutlamasın
            match v {
                VK_A => { let m = o.masa(); o.yazi_bitir(); o.sec(m) }
                VK_C if secili && !shift => { o.yazi_bitir(); self.cik(Cikis::Kopyala) }
                VK_S if secili => { o.yazi_bitir(); self.cik(if shift { Cikis::Farkli } else { Cikis::Kaydet }) }
                VK_Z if o.yazi.is_none() => if shift { o.yinele() } else { o.geri_al() },
                VK_Y => o.yinele(),
                VK_LEFT if secili => o.oynat(if shift { -10 } else { -1 }, 0, true), VK_RIGHT if secili => o.oynat(if shift { 10 } else { 1 }, 0, true),
                VK_UP if secili => o.oynat(0, if shift { -10 } else { -1 }, true), VK_DOWN if secili => o.oynat(0, if shift { 10 } else { 1 }, true),
                VK_RETURN if o.yazi.is_some() => o.yazi_bitir(),
                _ => return false,
            }
            hepsini_yenile();
            return true;
        }
        if let Some(d) = &mut o.yazi {
            let (a, b) = p.girdi(|g| g.metin_secimi(d.kutu())).unwrap_or_default();
            match v {
                VK_RETURN => { let s = &mut d.satirlar[d.s]; let (a, b) = (a.min(s.len()), b.min(s.len())); let y = s.split_off(b); s.truncate(a); d.satirlar.insert(d.s + 1, y); d.satira(d.s + 1, 0) }
                VK_UP if d.s > 0 => d.satira(d.s - 1, b),
                VK_DOWN if d.s + 1 < d.satirlar.len() => d.satira(d.s + 1, b),
                _ => return false,
            }
            p.yenile();
            return true;
        }
        if matches!(v, VK_RETURN | VK_SPACE) && self.sekme { return false }
        if v == VK_RETURN { if !tekrar { if o.secim.is_some() { self.cik(Cikis::Kopyala) } else { let e = o.ekranlar[o.ekran_no(o.fare)].yer; o.sec(e); hepsini_yenile() } } return true }
        if o.secim.is_none() {
            match v {
                VK_R => if let Some(a) = o.son_alan() { o.sec(a) },
                VK_C => { let r = o.ekranlar[o.ekran_no(o.fare)].renk(o.fare.0, o.fare.1); if let Some([b, g, r]) = r { self.cik(Cikis::RenkKopyala(format!("#{r:02X}{g:02X}{b:02X}"))) } }
                _ => return false,
            }
            hepsini_yenile();
            return true;
        }
        let k = if shift { 10 } else { 1 };
        match v {
            VK_LEFT => o.oynat(-k, 0, false), VK_RIGHT => o.oynat(k, 0, false), VK_UP => o.oynat(0, -k, false), VK_DOWN => o.oynat(0, k, false),
            VK_DELETE | VK_BACK => if let Some(i) = o.secili { o.sil(i) },
            _ => match ARACLAR.iter().find(|a| a.3 == v) { Some(a) if !shift => { o.arac = a.0; o.secili = None } _ => return false },
        }
        self.uzerinde = None;
        hepsini_yenile();
        true
    }

    fn cubuk(&mut self, c: &mut Ciz, o: &mut Oturum, k: Kutu, sira: &[Vec<D>]) -> Option<Eylem> {
        govde(c, k, 14.0, false);
        let mut s = None;
        let mut a = k.ic(PAY);
        for l in sira {
            let mut r = a.ust(DUGME);
            a.ust(4.0);
            // iki sırada eylemler sağa dayanır
            let bosluk = r.w - (sira_eni(l) - 2.0 * PAY);
            if l[0] == D::Geri { r.sol(bosluk); }
            for d in l {
                let b = r.sol(dugme_eni(*d));
                let mut basit = |c: &mut Ciz, si, ad, etkin, e| if c.simge_dugme_ayrinti(kimlik(("yd", ad)), b, si, ad, false, etkin).tik { s = Some(e) };
                match *d {
                    D::Ayrac => c.ayrac_d(b.mx(), b.y + 7.0, b.h - 14.0, t().cizgi.alfa(1.4)),
                    D::Arac(i) => { let (ar, si, ad, _) = ARACLAR[i]; if c.simge_dugme_ayrinti(kimlik(("yd", ad)), b, si, ad, o.arac == ar, true).tik { s = Some(Eylem::Arac(ar)) } }
                    D::Geri => basit(c, simge::GERI_AL, "Geri al (Ctrl+Z)", o.geri_var(), Eylem::Geri),
                    D::Yinele => basit(c, simge::YINELE, "Yinele (Ctrl+Y)", o.ileri_var(), Eylem::Yinele),
                    D::Oku => basit(c, OKU, "Metni al", true, Eylem::Cikis(Cikis::Oku)),
                    D::Igne => basit(c, simge::IGNE, "Ekrana sabitle", true, Eylem::Cikis(Cikis::Igne)),
                    D::Daha => basit(c, simge::DAHA, "Diğer", true, Eylem::Daha(b)),
                    D::Kaydet => basit(c, simge::KAYDET, "Kaydet (Ctrl+S)", true, Eylem::Cikis(Cikis::Kaydet)),
                    D::Kapat => basit(c, simge::KAPAT, "Vazgeç (Esc)", true, Eylem::Cikis(Cikis::Vazgec)),
                    D::Kopyala => {
                        let b = b.ic2(3.0, 1.0);
                        let e = c.bolge_ayrinti(kimlik("kopyala"), b, Imlec::El, true, "Kopyala (Ctrl+C)", Rol::Dugme);
                        let g = c.gec(kimlik("kopyala-g"), e.uzerinde);
                        c.dolgu(b, 9.0, t().vurgu.karis(Renk::BEYAZ, 0.14 * g));
                        if e.basili { c.dolgu(b, 9.0, Renk::SIYAH.alfa(0.12)) }
                        c.yazi(b, "Kopyala", yz(13.0).kalin(600).orta().renk(Tema::VURGU_YAZI));
                        c.ipucu(&e, "Ctrl+C");
                        halka(c, &e, 9.0);
                        if e.tik { s = Some(Eylem::Cikis(Cikis::Kopyala)) }
                    }
                }
            }
        }
        s
    }
}

/// Renk ve kalınlık rafı: çubuğun yanında. Çizdiği yeri de verir.
fn raf_ciz(c: &mut Ciz, o: &mut Oturum, tip: Tip, yer: Kutu, saga: bool) -> (Kutu, Option<Eylem>) {
    let (renkli, kalinlikli) = (tip.renkli(), tip.kalinlikli());
    let w = 2.0 * PAY + if renkli { 6.0 * 30.0 } else { 0.0 } + if kalinlikli { 4.0 * DUGME } else { 0.0 } + if renkli && kalinlikli { AYRAC } else { 0.0 };
    let k = c.px_kutu(Kutu { x: if saga { yer.sag_x() - w } else { yer.x }, w, ..yer });
    govde(c, k, 14.0, false);
    let mut a = k.ic(PAY);
    let mut s = None;
    let fosforlu = tip == Tip::Fosfor;
    if renkli {
        let secili = match o.secili.and_then(|i| o.l.get(i)).filter(|_| o.arac == Arac::Tasi) { Some(m) => RENKLER.iter().position(|r| Renk::h(r.0) == m.renk).unwrap_or(9), None => *o.renk_no() };
        for (i, (r, ad)) in RENKLER.iter().enumerate() {
            let b = a.sol(30.0);
            let e = c.bolge_ayrinti(kimlik(("renk", i)), b, Imlec::El, true, ad, Rol::Dugme);
            let g = c.gec(kimlik(("renk-g", i)), e.uzerinde);
            c.daire(b.orta(), 8.0 + g, Renk::h(*r));
            c.halka(b.orta(), 7.5 + g, Renk::BEYAZ.alfa(0.28), 1.0);
            if secili == i { c.halka(b.orta(), 12.0, t().yazi, 1.5) }
            c.ipucu(&e, ad);
            halka(c, &e, 10.0);
            if e.tik { s = Some(Eylem::Renk(i)) }
        }
        if kalinlikli { let b = a.sol(AYRAC); c.ayrac_d(b.mx(), b.y + 7.0, b.h - 14.0, t().cizgi.alfa(1.4)) }
    }
    if kalinlikli {
        for i in 0..4 {
            let b = a.sol(DUGME);
            let ad = ["İnce", "Orta", "Kalın", "Çok kalın"][i];
            let e = c.bolge_ayrinti(kimlik(("kalin", i)), b, Imlec::El, true, ad, Rol::Dugme);
            let g = c.gec(kimlik(("kalin-g", i)), e.uzerinde);
            if o.tercih.kalin == i { c.dolgu(b, 9.0, t().secili) }
            c.dolgu(b, 9.0, t().uzeri.alfa(g));
            let y = t().yazi;
            match tip {
                Tip::Yazi => { c.yazi(b, "A", yz([12.0, 15.0, 18.0, 22.0][i]).kalin(600).orta().renk(y)); }
                Tip::Mozaik => { let u = [5.0, 7.0, 9.0, 11.0][i]; let q = b.ortala(u * 2.0, u * 2.0); c.dolgu(kutu(q.x, q.y, u, u), 0.0, y); c.dolgu(kutu(q.mx(), q.my(), u, u), 0.0, y); c.dolgu(q, 0.0, y.alfa(0.3)) }
                Tip::Numara => c.daire(b.orta(), [4.0, 5.5, 7.5, 9.5][i], y),
                _ => { let q = b.ortala(16.0, 1.0); c.cizgi(n(q.x, q.my()), n(q.sag_x(), q.my()), y, if fosforlu { [3.0, 5.0, 8.0, 11.0] } else { [1.5, 3.0, 5.0, 7.5] }[i]) }
            }
            c.ipucu(&e, ad);
            halka(c, &e, 9.0);
            if e.tik { s = Some(Eylem::Kalin(i)) }
        }
    }
    (k, s)
}

/// Seçim yokken üstte duran şerit. Yalnız düğmeleri tıklama alır; yazının üstünden alan seçilebilir.
fn serit(c: &mut Ciz, o: &mut Oturum, i: usize) -> Option<Eylem> {
    let son = o.son_alan().is_some();
    let yazi = "Alan için sürükle, pencere için tıkla";
    let (st, dst) = (yz(13.0).renk(t().soluk), yz(13.0).kalin(500));
    let genis = c.alan.w >= 760.0;
    let en = |m: &str| olc(m, dst).0 + 20.0;
    let mut dugmeler = vec![("Tüm ekran", "Tüm ekran (Enter)", en("Tüm ekran"))];
    if son { dugmeler.push(("Son alan", "Son alan (R)", en("Son alan"))) }
    let yw = if genis { olc(yazi, st).0 + 14.0 + AYRAC } else { 0.0 };
    let w = 2.0 * PAY + yw + dugmeler.iter().map(|d| d.2).sum::<f32>() + AYRAC + 28.0 + 3.0 * 32.0 + 22.0 + AYRAC + DUGME;
    let k = c.px_kutu(kutu((c.alan.w - w) / 2.0, 20.0, w, CUBUK));
    govde(c, k, 14.0, false);
    let mut a = k.ic(PAY);
    let mut s = None;
    let ayrac = |c: &mut Ciz, a: &mut Kutu| { let b = a.sol(AYRAC); c.ayrac_d(b.mx(), b.y + 7.0, b.h - 14.0, t().cizgi.alfa(1.4)) };
    if genis { a.sol(10.0); c.yazi(a.sol(yw - AYRAC - 10.0), yazi, st); ayrac(c, &mut a) }
    let bas = a.x;
    let yazili = |c: &mut Ciz, b: Kutu, m: &str, ad: &str| {
        let e = c.bolge_ayrinti(kimlik(("serit", ad)), b, Imlec::El, true, ad, Rol::Dugme);
        let g = c.gec(kimlik(("serit-g", ad)), e.uzerinde);
        c.dolgu(b, 9.0, t().uzeri.alfa(g));
        c.yazi(b, m, dst.orta().renk(t().yazi));
        c.ipucu(&e, ad);
        halka(c, &e, 9.0);
        e.tik
    };
    for (j, (m, ad, w)) in dugmeler.iter().enumerate() { if yazili(c, a.sol(*w), m, ad) { s = Some(if j == 0 { Eylem::TumEkran } else { Eylem::SonAlan }) } }
    ayrac(c, &mut a);
    let z = a.sol(28.0);
    c.simge(z.ortala(17.0, 17.0), simge::ZAMANLAYICI, t().soluk);
    for sn in [3u32, 5, 10] { if yazili(c, a.sol(32.0), &sn.to_string(), &format!("{sn} saniye sonra çek")) { s = Some(Eylem::Cikis(Cikis::Gecikme(sn))) } }
    c.yazi(a.sol(22.0), "sn", st);
    ayrac(c, &mut a);
    if c.simge_dugme_ayrinti(kimlik("serit-kapat"), a.sol(DUGME), simge::KAPAT, "Vazgeç (Esc)", false, true).tik { s = Some(Eylem::Cikis(Cikis::Vazgec)) }
    o.cubuklar.push((i, Kutu { x: bas, w: k.sag_x() - bas, ..k }));
    s
}

/// Büyüteç: 15 × 15 piksel, ortadaki seçilir; altında yeri ve rengi.
fn buyutec(c: &mut Ciz, o: &Oturum, f: Vector2, alan: Kutu) {
    const ADET: i32 = 15;
    let h = (9.0 * c.olcek).round() / c.olcek;
    let b = h * ADET as f32;
    let (w, y) = (b, b + 46.0);
    let ara = 22.0;
    let x0 = if f.x + ara + w + 8.0 > alan.w { f.x - ara - w } else { f.x + ara };
    let y0 = if f.y + ara + y + 8.0 > alan.h { f.y - ara - y } else { f.y + ara };
    let k = c.px_kutu(kutu(x0.max(8.0), y0.max(8.0), w, y));
    c.golge(k, 10.0, 8.0, Renk::SIYAH.alfa(0.45));
    c.katman(k, 10.0, 1.0, |c| {
        c.dolgu(k, 0.0, t().panel);
        let renk = |dx: i32, dy: i32| { let (x, y) = (o.fare.0 + dx, o.fare.1 + dy); o.ekranlar.iter().find_map(|e| e.renk(x, y)).map_or(Renk::SIYAH, |[b, g, r]| Renk::h((r as u32) << 16 | (g as u32) << 8 | b as u32)) };
        for j in 0..ADET { for i in 0..ADET { c.dolgu(kutu(k.x + i as f32 * h, k.y + j as f32 * h, h, h), 0.0, renk(i - ADET / 2, j - ADET / 2)) } }
        // ortadaki pikselin sırası ve sütunu
        let o0 = (ADET / 2) as f32 * h;
        for q in [kutu(k.x, k.y + o0, o0, h), kutu(k.x + o0 + h, k.y + o0, o0, h), kutu(k.x + o0, k.y, h, o0), kutu(k.x + o0, k.y + o0 + h, h, o0)] { c.dolgu(q, 0.0, Renk::BEYAZ.alfa(0.16)) }
        let m = kutu(k.x + o0, k.y + o0, h, h);
        c.cerceve(m.ic(-2.5), 0.0, Renk::SIYAH.alfa(0.55), 1.0);
        c.cerceve(m.ic(-1.5), 0.0, Renk::BEYAZ, 1.5);
        let g = gok::simdi();
        c.ayrac_y(k.x, k.y + b, k.w, g.isik.alfa(0.9));
        let orta = renk(0, 0);
        let mut alt = kutu(k.x, k.y + b + 4.0, k.w, 40.0).ic2(10.0, 0.0);
        let ust = alt.ust(20.0);
        c.yazi(ust, &format!("{}, {}", o.fare.0, o.fare.1), yz(12.0).esit().renk(t().soluk));
        let mut s = alt.ust(18.0);
        let kare = s.sol(11.0).ortala(11.0, 11.0);
        c.dolgu(kare, 3.0, orta);
        c.cerceve(kare, 3.0, Renk::BEYAZ.alfa(0.35), 1.0);
        s.sol(7.0);
        c.yazi(s, &orta.yaz(), yz(12.5).kalin(600).esit().renk(t().yazi));
        if o.secim.is_none() { c.yazi(ust, "C: kopyala", yz(11.0).sona().renk(t().soluk)); }
    });
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    use crate::{bar::gorunum::sinama::saatte, cekirdek::{menu::MenuGorunum, sahne::*, sinama_baslat, sinama_kur}};
    use std::path::Path;

    /// Çizilmiş sahte masaüstü: manzara üstünde açık renk bir belge ve koyu bir pencere. Gerçek ekran hiç kullanılmaz.
    struct Sahte(Vec<Px>);
    impl Gorunum for Sahte {
        fn ciz(&mut self, c: &mut Ciz) {
            for (i, p) in self.0.clone().into_iter().enumerate() {
                let o = c.olcek;
                let k = kutu(p.x as f32 / o, p.y as f32 / o, p.w as f32 / o, p.h as f32 / o);
                let (zemin, yazi) = if i == 0 { (Renk::h(0xFBFAF7), Renk::h(0x25272B)) } else { (Renk::h(0x1D2129), Renk::h(0xD7DAE0)) };
                c.golge(k, 8.0, 14.0, Renk::SIYAH.alfa(0.4));
                c.dolgu(k, 8.0, zemin);
                let mut a = k.ic(18.0);
                c.yazi(a.ust(26.0), if i == 0 { "Haftalık plan" } else { "Notlar" }, yz(20.0).baslik().kalin(600).renk(yazi));
                a.ust(8.0);
                let l = ["Pazartesi  Toplantı notlarını düzenle", "Salı  Tasarım incelemesi, saat 10.30", "Çarşamba  Kart numarası 4242 4242 4242", "Perşembe  Görsel teslimi", "Cuma  Haftayı kapat, yedek al"];
                for s in l { if a.h < 24.0 { break } c.yazi(a.ust(24.0), s, yz(13.5).renk(yazi)); }
                for (j, r) in [0x3E7BFA, 0xF2994A, 0x27AE60].into_iter().enumerate() { if a.h > 70.0 { let g = a.ic2(0.0, 12.0).sutun(j, 3, 12.0); c.dolgu(g, 6.0, Renk::h(r).alfa(0.85)) } }
            }
        }
    }
    pub fn sahte_ekran(yer: Px, olcek: f32, pencere: Vec<Px>) -> Ekran {
        sinama_kur(olcek);
        let g = gok::simdi();
        let mut m = Masa::yeni(yer.w as u32, yer.h as u32, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440));
        let s = Sahne::yeni(Sahte(pencere), yer.w as f32 / olcek, yer.h as f32 / olcek);
        m.koy(&s.p); s.p.kapat(); s.durul();
        let r = m.goruntu();
        Ekran { yer, olcek, resim: Goruntu::bellekten(yer.w, yer.h, r.veri.as_ref().clone()) }
    }
    type Istek = Rc<RefCell<Vec<Cikis>>>;
    pub struct Deneme { pub s: Vec<Sahne>, pub o: Rc<RefCell<Oturum>>, pub istek: Istek }
    impl Drop for Deneme { fn drop(&mut self) { for s in &self.s { s.p.kapat() } self.s[0].durul(); sinama_kur(1.5) } }
    pub fn kur(ekranlar: Vec<Ekran>, pencereler: Vec<Px>, tercih: Tercih, fare: (i32, i32)) -> Deneme {
        let o = Rc::new(RefCell::new(Oturum::yeni(ekranlar, pencereler, tercih, fare)));
        let istek: Istek = Default::default();
        let n = o.borrow().ekranlar.len();
        let s = (0..n).map(|i| {
            let (yer, olcek) = { let o = o.borrow(); (o.ekranlar[i].yer, o.ekranlar[i].olcek) };
            sinama_kur(olcek);
            let q = istek.clone();
            let p = Pencere::ac(Ayar::yeni(Tur::Panel, "", yer.w as f32 / olcek, yer.h as f32 / olcek), Yuzey::yeni(i, o.clone(), Rc::new(move |c| q.borrow_mut().push(c)))).unwrap();
            p.yerlestir(yer.x, yer.y, yer.w, yer.h);
            Sahne::al(p)
        }).collect();
        Deneme { s, o, istek }
    }
    const PENCERELER: [Px; 2] = [px(330, 170, 860, 620), px(980, 420, 660, 470)];
    pub fn tek(saat: f64, duvar: u32) -> Deneme {
        saatte(saat, duvar);
        let e = sahte_ekran(px(0, 0, 1920, 1080), 1.5, PENCERELER.to_vec());
        // koyu pencere üstte çizilir: imleç onu önce bulur
        kur(vec![e], vec![PENCERELER[1], PENCERELER[0]], Tercih { alan: Some(px(200, 200, 500, 300)), ..Default::default() }, (700, 500))
    }
    fn kaydet(s: &Sahne, ad: &str) { s.kaydet(Path::new(&format!("target/yakala-{ad}.png")), None) }
    fn sec(d: &Deneme) -> Option<Px> { d.o.borrow().secim }

    #[test] fn yer() {
        let e = kutu(0.0, 0.0, 1280.0, 720.0);
        let (w, h) = (720.0, 44.0);
        let y = |s: Kutu| { let (k, r, saga) = cubuk_yeri(e, s, w, h); assert!(k.kesisim(&r).bos() && e.ic(8.0).kesisim(&k) == k && e.ic(8.0).kesisim(&r) == r, "{k:?} {r:?}"); (k, r, saga) };
        assert_eq!(y(kutu(400.0, 100.0, 500.0, 300.0)).0, kutu(180.0, 410.0, w, h));
        assert_eq!(y(kutu(400.0, 300.0, 500.0, 400.0)).0, kutu(180.0, 246.0, w, h));
        let s = kutu(200.0, 80.0, 920.0, 540.0); let (k, r, saga) = y(s); assert!(k.y == 630.0 && r.y == 630.0 && saga && r.kesisim(&s).bos(), "raf yana geçer, seçim örtülmez");
        let (k, _, _) = y(e); assert!(k.y > 600.0 && k.alt_y() < 720.0, "tam ekranda içeride");
        for s in [kutu(0.0, 0.0, 20.0, 20.0), kutu(1260.0, 700.0, 20.0, 20.0), kutu(0.0, 700.0, 8.0, 8.0)] { let (k, r, _) = y(s); assert!(k.kesisim(&s).bos() && r.kesisim(&s).bos()) }
        assert_eq!(siralar(1264.0).len(), 1); assert_eq!(siralar(600.0).len(), 2);
    }
    /// %125, %150, %175… ölçekte her piksel kendine döner: seçim kenarı tıklanan pikselin bir solunda kalmaz.
    #[test] fn fare_pikseli() {
        for o in [1.0f32, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5] { for p in 0..8000 { assert_eq!(piksel(p as f32 / o, o), p, "ölçek {o}") } }
    }
    /// Seçimden önce fare gezerken öbür ekranların katmanı ancak imleç ekran ya da hedef pencere değiştirince çizilir.
    #[test] fn cok_ekranda_bosuna_cizmez() {
        sinama_baslat(); saatte(11.0, 0x1F3D2E);
        let sol = sahte_ekran(px(-1024, 120, 1024, 700), 1.5, vec![px(120, 90, 700, 480)]);
        let sag = sahte_ekran(px(0, 0, 1366, 768), 1.0, vec![px(90, 80, 640, 480)]);
        let d = kur(vec![sag, sol], vec![px(700, 100, 300, 300)], Tercih::default(), (-300, 300));
        let kare = |s: &Sahne| s.p.ile::<Yuzey, _>(|v, _| v.kare).unwrap();
        d.s[0].fare(300.0, 300.0); d.s[1].durul(); d.s[0].durul();
        let n = kare(&d.s[1]);
        for x in [320.0, 360.0, 420.0, 500.0] { d.s[0].fare(x, 310.0) }
        assert_eq!(kare(&d.s[1]), n, "fare sağ ekranda gezerken sol ekran yeniden çizildi");
        d.s[0].fare(800.0, 200.0); assert!(kare(&d.s[1]) > n, "hedef pencere değişince bütün ekranlar çizilir");
        let n = kare(&d.s[0]); d.s[1].fare(200.0, 200.0); assert!(kare(&d.s[0]) > n, "imleç ekran değiştirince eskisi de çizilir (büyüteç kalksın)");
        gok::ani_sabitle(None);
    }
    /// Katmanın her durumunda canlandırma biter.
    #[test] fn durulur() {
        sinama_baslat();
        let d = tek(10.5, 0x3A4A6B);
        let s = &d.s[0];
        let bak = |ne: &str| { let x = s.durulma(); assert!(x.is_some_and(|x| x < 1.5), "{ne}: durulmuyor ({x:?})") };
        s.fare(700.0, 400.0); bak("seçmeden önce");
        s.bas(Dugme::Sol, 260.0, 160.0); s.fare(640.0, 420.0); bak("sürüklerken"); s.birak(Dugme::Sol, 640.0, 420.0); bak("seçili");
        let k = s.bul("Kopyala (Ctrl+C)").unwrap(); s.fare(k.mx(), k.my()); bak("düğme üstünde");
        s.tikla("Kutu"); s.surukle((300.0, 200.0), (420.0, 300.0)); bak("çizince");
        s.tikla("Mozaik"); s.surukle((440.0, 200.0), (560.0, 300.0)); bak("mozaik");
        s.t(VK_T); s.tikla_yer(320.0, 360.0); s.yaz("Şöyle ığ"); bak("yazarken"); s.tus(VK_RETURN, true, false, false); bak("yazı bitince");
        s.t(VK_V); s.tikla_yer(360.0, 200.0); bak("çizim seçili");
        s.tikla("Diğer"); let m = sahne_bul::<MenuGorunum>().unwrap(); assert!(m.durulma().is_some_and(|x| x < 1.0), "menü"); m.t(VK_ESCAPE); s.durul();
        gok::ani_sabitle(None);
    }
    #[test] fn secim_akisi() {
        sinama_baslat();
        let d = tek(10.5, 0x3A4A6B);
        let s = &d.s[0];
        s.fare(700.0, 400.0); kaydet(s, "pencere");
        assert!(s.var("Son alan (R)") && s.var("Tüm ekran"));
        // büyüteçli sürükleme
        s.bas(Dugme::Sol, 260.0, 160.0); s.fare(640.0, 420.0); kaydet(s, "suruklerken");
        s.birak(Dugme::Sol, 640.0, 420.0);
        assert_eq!(sec(&d), Some(px(390, 240, 571, 391)));
        kaydet(s, "secili");
        s.t(VK_RIGHT); s.tus(VK_DOWN, false, true, false); assert_eq!(sec(&d), Some(px(391, 250, 571, 391)));
        s.tus(VK_LEFT, true, false, false); assert_eq!(sec(&d).unwrap().w, 570);
        // köşeden büyüt, içinden taşı
        let k = s.bul("Sağ alt köşe").unwrap(); s.surukle((k.mx(), k.my()), (k.mx() + 40.0, k.my() + 20.0));
        let y = sec(&d).unwrap(); assert_eq!((y.w, y.h), (630, 421));
        s.surukle((400.0, 300.0), (420.0, 290.0)); assert_eq!((sec(&d).unwrap().x, sec(&d).unwrap().y), (421, 235));
        // çift tık kopyalar, sağ tık geri gider, Esc hemen çıkar
        s.cift_tikla_yer(450.0, 300.0); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Kopyala));
        s.sag_tikla_yer(450.0, 300.0); assert_eq!(sec(&d), None);
        s.t(VK_R); assert_eq!(sec(&d), Some(px(200, 200, 500, 300)));
        s.sag_tikla_yer(450.0, 300.0); s.tikla_yer(900.0, 500.0); assert_eq!(sec(&d), Some(PENCERELER[1]), "tık pencereyi alır");
        s.sag_tikla_yer(450.0, 300.0); s.t(VK_RETURN); assert_eq!(sec(&d), Some(px(0, 0, 1920, 1080)));
        kaydet(s, "tam-ekran");
        s.t(VK_ESCAPE); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Vazgec));
        s.sag_tikla_yer(450.0, 300.0); s.fare(300.0, 300.0); s.t(VK_C); assert!(matches!(d.istek.borrow_mut().pop(), Some(Cikis::RenkKopyala(r)) if r.len() == 7));
        s.tikla("5 saniye sonra"); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Gecikme(5)));
        s.fare(1270.0, 710.0); kaydet(s, "kose");
    }
    #[test] fn cizim_akisi() {
        sinama_baslat();
        let d = tek(18.3, 0x5B3A6E);
        let s = &d.s[0];
        d.o.borrow_mut().sec(px(300, 130, 1380, 800)); s.durul();
        let say = || d.o.borrow().l.len();
        s.tikla("Fosforlu"); s.surukle((236.0, 178.0), (400.0, 179.0)); s.surukle((300.0, 178.0), (452.0, 178.0));
        s.tikla("Mozaik"); s.surukle((388.0, 216.0), (488.0, 237.0));
        s.tikla("Ok (A)"); s.surukle((560.0, 380.0), (425.0, 262.0));
        s.tikla("Kutu"); s.tikla("Mavi"); s.surukle((229.0, 288.0), (418.0, 506.0));
        s.t(VK_C); s.tikla("Yeşil"); s.surukle((660.0, 354.0), (882.0, 382.0));
        s.t(VK_P); s.tikla("Sarı"); s.surukle((640.0, 520.0), (760.0, 560.0));
        s.tikla("Numara"); s.tikla("Kırmızı"); s.tikla_yer(652.0, 312.0); s.surukle((900.0, 480.0), (960.0, 440.0));
        s.t(VK_K); s.tikla("Siyah"); s.surukle((735.0, 384.0), (925.0, 402.0));
        assert_eq!(say(), 10, "{:?}", d.o.borrow().l.iter().map(|i| i.tip).collect::<Vec<_>>());
        s.t(VK_T); s.tikla("Mavi"); s.tikla("Kalın"); s.tikla_yer(470.0, 440.0);
        s.yaz("Burayı "); s.tikla("Kırmızı"); s.yaz("düzelt"); s.t(VK_RETURN); s.yaz("önemli"); kaydet(s, "yazarken");
        // boş satırda geri silme üst satıra döner
        s.t(VK_RETURN); assert_eq!(d.o.borrow().yazi.as_ref().unwrap().satirlar.len(), 3); s.t(VK_BACK); assert_eq!(d.o.borrow().yazi.as_ref().unwrap().satirlar.len(), 2);
        s.tus(VK_RETURN, true, false, false);
        assert_eq!(say(), 11); assert_eq!(d.o.borrow().l[10].yazi, "Burayı düzelt\nönemli");
        s.t(VK_N); s.fare(700.0, 300.0); kaydet(s, "cizimler");
        // seç, yeniden renklendir, sil, geri al
        s.t(VK_V); s.tikla_yer(500.0, 440.0); assert_eq!(d.o.borrow().secili, Some(10)); kaydet(s, "secili-cizim");
        s.tikla("Beyaz"); assert_eq!(d.o.borrow().l[10].renk, Renk::BEYAZ);
        s.t(VK_DELETE); assert_eq!(say(), 10); s.tikla("Geri al"); assert_eq!(say(), 11); s.tus(VK_Y, true, false, false); assert_eq!(say(), 10); s.tus(VK_Z, true, false, false);
        // yazıya çift tık yeniden düzenler
        s.cift_tikla_yer(500.0, 440.0); assert!(d.o.borrow().yazi.is_some()); s.yaz("!"); s.tikla_yer(1000.0, 590.0); assert!(d.o.borrow().l[10].yazi.ends_with("önemli!"));
        s.t(VK_E); s.surukle((229.0, 340.0), (235.0, 340.0)); assert_eq!(say(), 10);
        s.tikla("Metni al"); s.tikla("Ekrana sabitle"); s.tus(VK_S, true, false, false); s.tikla("Kopyala (Ctrl+C)");
        assert_eq!(d.istek.borrow_mut().drain(..).collect::<Vec<_>>(), [Cikis::Oku, Cikis::Igne, Cikis::Kaydet, Cikis::Kopyala]);
        s.tikla("Diğer"); let m = sahne_bul::<MenuGorunum>().unwrap(); m.tikla("Farklı kaydet…"); s.durul(); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Farkli));
        // klavyeyle: Tab ile düğmeye gel, Enter onu çalıştırır
        s.t(VK_TAB); s.t(VK_RETURN); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Kaydet), "odak sıradaki düğmede");
        gok::ani_sabitle(None);
    }
    /// Yazarken Ctrl kısayolları metin kutusunundur; ekranın kenarına tıklanınca da kutu görünür.
    #[test] fn yazarken_kisayollar() {
        sinama_baslat();
        let d = tek(18.3, 0x5B3A6E);
        let s = &d.s[0];
        let alan = px(0, 0, 1380, 1080);
        d.o.borrow_mut().sec(alan); s.durul();
        s.t(VK_T); s.tikla_yer(320.0, 200.0); s.yaz("bir iki");
        let l = || d.o.borrow().yazi.as_ref().expect("yazı bitti").satirlar.clone();
        s.tus(VK_LEFT, true, false, false); assert_eq!(sec(&d), Some(alan), "Ctrl+ok yazarken seçimi boyutladı"); s.yaz("x"); assert_eq!(l(), ["bir xiki"]);
        for v in [VK_UP, VK_DOWN] { s.tus(v, true, false, false); assert_eq!(sec(&d), Some(alan), "Ctrl+ok yazarken seçimi boyutladı") }
        s.tus(VK_Z, true, false, false); assert_eq!(l(), ["bir iki"]); s.tus(VK_Y, true, false, false); assert_eq!(l(), ["bir xiki"]);
        s.tus(VK_A, true, false, false); assert_eq!(sec(&d), Some(alan), "Ctrl+A yazıyı seçer");
        s.tus(VK_C, true, false, false); assert!(d.istek.borrow().is_empty(), "seçili yazı varken Ctrl+C onu kopyalar"); s.yaz("y"); assert_eq!(l(), ["y"]);
        s.tus(VK_C, true, false, false); assert_eq!(d.istek.borrow_mut().pop(), Some(Cikis::Kopyala)); assert!(d.o.borrow().yazi.is_none());
        for (y, m) in [(12.0, "üst"), (708.0, "alt")] { s.tikla_yer(600.0, y); s.yaz(m); { let o = d.o.borrow(); let y = o.yazi.as_ref().unwrap(); assert_eq!(y.satirlar, [m], "{m} kenarda kutu yazıyı almıyor"); let (y, k) = (y.i.n[0].y, y.i.kalin * SATIR); assert!(y >= 0.0 && y + k <= 1080.0, "{m} kenarda taşıyor: {y}"); } s.tus(VK_RETURN, true, false, false); }
        gok::ani_sabitle(None);
    }
    /// Her yazı kendi imleci ve geri almasıyla başlar; satırlar ortadan bölünür, birleşir, tıklanır.
    #[test] fn yazi_satirlari() {
        sinama_baslat();
        let d = tek(18.3, 0x5B3A6E);
        let s = &d.s[0];
        let l = || d.o.borrow().yazi.as_ref().unwrap().satirlar.clone();
        let z = || s.tus(VK_Z, true, false, false);
        d.o.borrow_mut().sec(px(300, 130, 1380, 800)); s.durul();
        s.t(VK_T); s.tikla_yer(320.0, 200.0); s.yaz("bir"); s.tus(VK_RETURN, true, false, false);
        s.tikla_yer(320.0, 400.0); s.yaz("iki"); for _ in 0..6 { z(); assert!(!l()[0].contains('b'), "geri al önceki yazıyı getirdi: {:?}", l()) }
        s.yaz("önemlisatır"); for _ in 0..5 { s.t(VK_LEFT) } s.t(VK_RETURN); assert_eq!(l(), ["önemli", "satır"], "Enter satırı imleçten böler");
        s.yaz("k"); assert_eq!(l(), ["önemli", "ksatır"]); s.t(VK_BACK); s.t(VK_BACK); assert_eq!(l(), ["önemlisatır"], "satır başında geri silme birleştirir"); s.yaz("-"); assert_eq!(l(), ["önemli-satır"]);
        s.t(VK_END); s.t(VK_RETURN); s.yaz("alt"); s.t(VK_UP); s.t(VK_HOME); s.t(VK_BACK); assert_eq!(l().len(), 2, "ilk satırın başında silinecek bir şey yok"); s.yaz(">"); assert_eq!(l(), [">önemli-satır", "alt"]);
        let k = s.bul("alt").expect("öbür satır tıklanır"); s.tikla_yer(k.mx(), k.my()); s.yaz("ta"); assert_eq!(l(), [">önemli-satır", "altta"]);
        s.tus(VK_RETURN, true, false, false); s.t(VK_V); s.cift_tikla_yer(330.0, 400.0); s.yaz("!"); assert_eq!(l(), [">önemli-satır", "altta!"], "yeniden düzenlerken imleç sondadır");
        gok::ani_sabitle(None);
    }
    #[test] fn dar_ve_cok_ekran() {
        sinama_baslat();
        saatte(23.0, 0x1F3D2E);
        // solda %150 küçük ekran, sağda %100: seçim ikisine yayılır
        let sol = sahte_ekran(px(-1024, 120, 1024, 700), 1.5, vec![px(120, 90, 700, 480)]);
        let sag = sahte_ekran(px(0, 0, 1366, 768), 1.0, vec![px(90, 80, 640, 480)]);
        let d = kur(vec![sag, sol], vec![], Tercih::default(), (-300, 300));
        d.s[1].surukle((300.0, 150.0), (900.0, 300.0));
        assert_eq!(sec(&d), Some(px(-574, 345, 901, 226)));
        kaydet(&d.s[0], "ekran-sag"); kaydet(&d.s[1], "ekran-sol");
        assert!(d.s[0].var("Kopyala (Ctrl+C)") && !d.s[1].var("Kopyala (Ctrl+C)"));
        d.o.borrow_mut().sec(px(-900, 300, 500, 300)); d.o.borrow_mut().arac = Arac::Ciz(Tip::Kalem); d.s[1].durul(); d.s[0].durul();
        assert!(d.s[1].var("Kopyala (Ctrl+C)") && !d.s[0].var("Kopyala (Ctrl+C)"));
        kaydet(&d.s[1], "dar");
        d.o.borrow_mut().secim = None; d.s[1].fare(200.0, 300.0); kaydet(&d.s[1], "dar-serit");
        gok::ani_sabitle(None);
    }
    /// Kare süresi: 4K'da fareyi izleyen büyüteç ve araç çubuğu. Eşik gevşek; asıl sayı (ortanca) ekrana yazılır.
    /// Eşiğe en hızlı karelerle bakılır: yanında başka işler koşarken ortanca makinenin yükünü ölçer, çizimi değil.
    #[test] fn kare_suresi() {
        sinama_baslat(); saatte(12.0, 0x3A4A6B);
        for (w, h) in [(1920, 1080), (3840, 2160)] {
            let d = kur(vec![sahte_ekran(px(0, 0, w, h), 1.5, vec![px(330, 170, 860, 620)])], vec![], Tercih::default(), (700, 500));
            let olc = |ad: &str| { let mut l: Vec<_> = (0..30).map(|i| { d.o.borrow_mut().fare = (400 + i * 9, 400 + i * 5); let t = std::time::Instant::now(); d.s[0].p.ciz_kare(); t.elapsed().as_secs_f64() * 1e3 }).collect(); l.sort_by(f64::total_cmp); println!("{w}x{h} {ad}: {:.1} ms", l[15]); assert!(l[3] < 60.0) };
            olc("seçmeden önce"); d.o.borrow_mut().sec(px(300, 200, 900, 500)); olc("araç çubuğu");
        }
        gok::ani_sabitle(None);
    }
}
