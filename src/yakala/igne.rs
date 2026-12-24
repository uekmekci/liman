//! Ekrana sabitlenen görüntü: her şeyin üstünde duran, taşınan, tekerle büyüyen küçük pencere.
use super::{Canli, cikti::Kirpik, ekran::*};
use crate::{bar::gorunum::isik_huzmesi, cekirdek::*, gok};
use std::sync::Arc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Gölge payı.
const PAY: f32 = 16.0;

pub struct Igne { k: Arc<Kirpik>, zum: f32, opak: f32, /** farenin ve pencerenin sürükleme başındaki yeri */ tut: Option<((i32, i32), (i32, i32))>, gosterge: f64, /** gölge payı (piksel): açılıştaki ölçekle sabit kalır; başka ölçekli ekrana taşınınca resim bulanmasın */ pay: i32, _c: Canli }

/// Görüntüyü kesildiği yerin tam üstüne koyar. Pencere açılamazsa false.
pub fn ac(k: Arc<Kirpik>, yer: Px) -> bool {
    let v = Igne { k, zum: 1.0, opak: 1.0, tut: None, gosterge: 0.0, pay: 0, _c: Canli::yeni() };
    let Ok(p) = Pencere::ac(Ayar { yer: Some((yer.x, yer.y)), ..Ayar::yeni(Tur::Panel, "Sabitlenen görüntü", 100.0, 100.0) }, v) else { return false };
    let b = (PAY * p.olcek()).round() as i32;
    p.ile::<Igne, _>(|v, _| v.pay = b);
    p.yerlestir(yer.x - b, yer.y - b, yer.w + 2 * b, yer.h + 2 * b);
    p.belir(0.0, 0.0, 160);
    true
}

/// Farenin ekrandaki yeri. İletideki yer, pencere o arada taşındıysa eskimiştir; titremesin diye imlecin kendisi okunur.
fn imlec(pencere: (i32, i32), (x, y): (f32, f32), o: f32) -> (i32, i32) {
    let mut f = windows::Win32::Foundation::POINT::default();
    if sinamada() || unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut f) }.is_err() { return (pencere.0 + (x * o).round() as i32, pencere.1 + (y * o).round() as i32) }
    (f.x, f.y)
}

impl Igne {
    /// `m` (ekran noktası) yerinde kalacak şekilde ölçekler.
    fn olcekle(&mut self, z: f32, m: (i32, i32), p: &Pencere) {
        let (en, boy) = (self.k.r.en as f32, self.k.r.boy as f32);
        let enaz = (40.0 * p.olcek() / en.min(boy)).min(1.0);
        let z = z.clamp(enaz, (6000.0 / en.max(boy)).max(1.0).min(8.0));
        let z = if (z - 1.0).abs() < 0.04 { 1.0 } else { z }; // özgün boyuta otur
        let (b, (x, y), o) = (self.pay, p.yer(), z / self.zum);
        self.zum = z;
        self.gosterge = zaman() + 0.9;
        let kay = |v: i32, m: i32| m - ((m - v - b) as f32 * o).round() as i32 - b;
        let (x, y, w, h) = (kay(x, m.0), kay(y, m.1), (en * z).round() as i32 + 2 * b, (boy * z).round() as i32 + 2 * b);
        let p = p.clone();
        birazdan(move || p.yerlestir(x, y, w, h));
    }
    fn orta(p: &Pencere) -> (i32, i32) { let ((x, y), (w, h)) = (p.yer(), p.boyut_px()); (x + w / 2, y + h / 2) }
    fn menu(&self, p: &Pencere) {
        let op = [100, 80, 60, 40].into_iter().fold(Menu::<Igne>::yeni(), |m, y| { let v = y as f32 / 100.0; let sec = (self.opak - v).abs() < 0.05; m.oge(&format!("%{y}"), if sec { menu::Isaret::Onay } else { menu::Isaret::Yok }, "", move |i, p| { i.opak = v; p.yenile() }) });
        Menu::<Igne>::yeni()
            .oge("Kopyala", simge::KOPYALA, "Ctrl+C", |i, _| super::kopyala(i.k.clone()))
            .oge("Kaydet", simge::KAYDET, "Ctrl+S", |i, _| super::kaydet(i.k.clone())).ayrac()
            .oge("Özgün boyut", simge::TEKRAR, "0", |i, p| i.olcekle(1.0, Igne::orta(p), p))
            .alt("Saydamlık", simge::GOZ, op).ayrac()
            .oge("Kapat", simge::KAPAT, "Esc", |_, p| p.kapat()).ac_farede(p);
    }
}
impl Gorunum for Igne {
    fn ciz(&mut self, c: &mut Ciz) {
        let k = c.px_kutu(c.alan.ic(self.pay as f32 / c.olcek));
        c.golge(k, 0.0, 10.0, Renk::SIYAH.alfa(0.42 * self.opak));
        c.resim(k, &self.k.r, self.opak);
        let g = gok::simdi();
        c.cerceve(k.ic(-c.ince()), 0.0, Renk::BEYAZ.alfa(0.34), c.ince());
        let m = n(k.x + k.w * (0.06 + 0.88 * g.yol), k.y - 0.5);
        let yr = (30.0 + 30.0 * g.tirmanis).min(k.w * 0.4);
        isik_huzmesi(c, n((m.x - yr).max(k.x), m.y), n((m.x + yr).min(k.sag_x()), m.y), m, yr, &g);
        let e = c.bolge_ayrinti(kimlik("igne"), k, Imlec::Tasi, false, "Sabitlenen görüntü", Rol::Bilgi);
        let d = kutu(k.sag_x() - 36.0, k.y + 8.0, 28.0, 28.0);
        let ustunde = c.fare().is_some_and(|f| k.icinde(f.x, f.y));
        if e.uzerinde || ustunde {
            c.dolgu(d, 9.0, t().panel.alfa(0.92));
            if c.simge_dugme(d, simge::KAPAT, "Kapat (Esc)").tik { c.p.kapat() }
        }
        if c.zaman < self.gosterge {
            let z = kutu(k.x + 8.0, k.y + 8.0, 58.0, 26.0);
            c.dolgu(z, 8.0, t().panel.alfa(0.92));
            c.yazi(z, &format!("%{:.0}", self.zum * 100.0), yz(13.0).baslik().kalin(500).orta().renk(t().yazi));
            c.sonra(((self.gosterge - c.zaman) * 1000.0) as u32 + 10);
        }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        let ekranda = |x: f32, y: f32| { let (a, b) = p.yer(); (a + (x * p.olcek()).round() as i32, b + (y * p.olcek()).round() as i32) };
        match o {
            Olay::Bas { d: Dugme::Sol, x, y, adet } => {
                let (en, b) = (p.boyut().0, self.pay as f32 / p.olcek());
                if *x > en - b - 38.0 && *y < b + 38.0 { return false }
                if *adet == 2 { p.kapat() } else { self.tut = Some((ekranda(*x, *y), p.yer())) }
                true
            }
            Olay::FareGit { x, y } => { let Some((m, b)) = self.tut else { return false }; let f = imlec(b, (*x, *y), p.olcek()); let (w, h) = p.boyut_px(); p.yerlestir(b.0 + f.0 - m.0, b.1 + f.1 - m.1, w, h); true }
            Olay::Birak { d: Dugme::Sol, .. } => self.tut.take().is_some(),
            Olay::Birak { d: Dugme::Sag, .. } => { self.menu(p); true }
            Olay::Birak { d: Dugme::Orta, .. } => { p.kapat(); true }
            Olay::Odak(false) => { self.tut = None; false }
            Olay::Teker { x, y, dikey, ctrl, .. } => { if *ctrl { self.opak = (self.opak + 0.1 * dikey.signum()).clamp(0.2, 1.0) } else { self.olcekle(self.zum * 1.1f32.powf(*dikey), ekranda(*x, *y), p) } true }
            // AltGr (Ctrl+Alt) kısayol değildir
            Olay::Tus { tus, ctrl, shift, alt: false, tekrar } => {
                let k = if *shift { 10 } else { 1 };
                let git = |dx: i32, dy: i32| { let ((x, y), (w, h)) = (p.yer(), p.boyut_px()); p.yerlestir(x + dx, y + dy, w, h) };
                match VIRTUAL_KEY(*tus) {
                    VK_ESCAPE => p.kapat(),
                    // basılı tutulan tuş tek iş yapar
                    VK_C | VK_S if *ctrl && *tekrar => {}
                    VK_C if *ctrl => super::kopyala(self.k.clone()), VK_S if *ctrl => super::kaydet(self.k.clone()),
                    VK_ADD | VK_OEM_PLUS => self.olcekle(self.zum * 1.1, Igne::orta(p), p), VK_SUBTRACT | VK_OEM_MINUS => self.olcekle(self.zum / 1.1, Igne::orta(p), p), VK_0 | VK_NUMPAD0 => self.olcekle(1.0, Igne::orta(p), p),
                    VK_LEFT => git(-k, 0), VK_RIGHT => git(k, 0), VK_UP => git(0, -k), VK_DOWN => git(0, k),
                    _ => return false,
                }
                true
            }
            _ => false,
        }
    }
}
