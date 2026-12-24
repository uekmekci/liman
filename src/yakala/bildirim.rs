//! İşin sonucunu söyleyen küçük pencere ve gecikmeli çekimin geri sayımı. Windows'un bildirimi kullanılmaz: bazı sürümlerde çağıranı dondurur.
use super::{Canli, gorunum::govde};
use crate::{bar::gorunum::isik_huzmesi, cekirdek::*, gok};
use std::rc::Rc;
use windows::Win32::{Foundation::HWND, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::WM_HOTKEY}};

const PAY: f32 = 14.0;
const EN: f32 = 380.0;

pub struct Bildirim { pub baslik: String, pub alt: String, pub hata: bool, pub kucuk: Option<Resim>, pub eylemler: Vec<(&'static str, Rc<dyn Fn()>)> }
struct Gorunen { b: Bildirim, bitis: f64, /** fare üstünde dursa da bundan sonra kapanır */ en_gec: f64, ustunde: bool, _c: Canli }

/// Sağ alt köşeye, iş alanının içine açar; eskisinin yerini alır.
pub fn goster(b: Bildirim) {
    kapat();
    let sure = if b.hata { 12.0 } else if b.eylemler.is_empty() { 2.2 } else { 6.0 };
    let boy = 14.0 * 2.0 + 56.0 + if b.eylemler.is_empty() { 0.0 } else { 44.0 };
    if let Some(p) = kose(boy, Gorunen { b, bitis: zaman() + sure, en_gec: zaman() + 60.0, ustunde: false, _c: Canli::yeni() }) { p.belir(0.0, 12.0, 200); sure_bekle(p, sure) }
}
/// Kapanış çizime bağlı değildir: ekran kapalıyken, kilitliyken ya da çizim aygıtı düşmüşken kare gelmez, süreç açık kalırdı.
fn sure_bekle(p: Pencere, sn: f64) {
    sonra((sn * 1000.0) as u32 + 10, move || match p.ile::<Gorunen, _>(|v, _| { let t = zaman(); if v.ustunde { v.bitis = t + 2.5 } v.bitis.min(v.en_gec) - t }) {
        Some(kalan) if kalan > 0.0 => sure_bekle(p, kalan),
        Some(_) => { p.kaybol(0.0, 8.0, 140); sonra(180, move || p.kapat()); }
        None => {}
    });
}
/// Önce gizler (hemen), sonra kapatır (sırası gelince): ardından çekilen ekran görüntüsünde bildirim kalmasın.
pub fn kapat() { if let Some(p) = bul_tur::<Gorunen>() { p.gizle(); p.kapat() } }
fn kose<V: Gorunum>(boy: f32, v: V) -> Option<Pencere> {
    let (_, i) = pencere::ekran(HWND::default());
    let p = Pencere::ac(Ayar { yer: Some((i.0, i.1)), ..Ayar::yeni(Tur::Katman, "Win Bar Desktop", EN + 2.0 * PAY, boy + 2.0 * PAY) }, v).ok()?;
    let ((w, h), k) = (p.boyut_px(), (8.0 * p.olcek()) as i32);
    p.yerlestir(i.0 + i.2 - w - k, i.1 + i.3 - h - k, w, h);
    p.govde(&[(kutu(PAY, PAY, EN, boy), 16.0)]);
    Some(p)
}

impl Gorunum for Gorunen {
    fn ciz(&mut self, c: &mut Ciz) {
        let k = c.alan.ic(PAY);
        let e = c.bolge_ayrinti(kimlik("bildirim"), k, Imlec::Ok, false, &format!("{}. {}", self.b.baslik, self.b.alt), Rol::Bilgi);
        govde(c, k, 16.0, true);
        let mut a = k.ic(14.0);
        let mut ust = a.ust(56.0);
        if let Some(r) = &self.b.kucuk {
            let y = ust.sol(84.0);
            c.resim_kapla(y, 8.0, r, 1.0);
            c.cerceve(y, 8.0, t().cizgi.alfa(1.6), c.ince());
            ust.sol(14.0);
        } else if self.b.hata { let y = ust.sol(28.0); c.simge(kutu(y.x, y.y + 2.0, 20.0, 20.0), simge::UYARI, t().uyari); ust.sol(6.0); }
        let kapa = ust.sag(28.0);
        let alt_sar = yz(12.5).sar(17.0).ustte().renk(t().soluk);
        let h = if self.b.alt.is_empty() { 0.0 } else { olc_sarili(&self.b.alt, alt_sar, ust.w - 6.0).min(34.0) };
        // hatada yazı simgenin hizasından başlar, ötekinde küçük resmin ortasına oturur
        let ys = if self.b.hata { ust.y } else { ust.y + (56.0 - 22.0 - h) / 2.0 };
        c.yazi(kutu(ust.x, ys, ust.w - 6.0, 22.0), &self.b.baslik, yz(14.0).kalin(600).renk(t().yazi));
        c.yazi(kutu(ust.x, ys + 23.0, ust.w - 6.0, 34.0), &self.b.alt, alt_sar);
        let mut kapansin = c.simge_dugme(kutu(kapa.x + 4.0, kapa.y - 4.0, 28.0, 28.0), simge::KAPAT, "Kapat").tik;
        if !self.b.eylemler.is_empty() {
            a.ust(12.0);
            let n = self.b.eylemler.len();
            for (i, (ad, f)) in self.b.eylemler.iter().enumerate() { if c.dugme(a.sutun(i, n, 8.0), None, ad, false).tik { let f = f.clone(); birazdan(move || f()); kapansin = true } }
        }
        // fare üstündeyken bekler
        self.ustunde = e.uzerinde || c.fare().is_some_and(|f| k.icinde(f.x, f.y));
        if self.ustunde { self.bitis = self.bitis.max(c.zaman + 2.5) }
        if kapansin { c.p.kapat() }
    }
}

/// Geri sayım: ışık çizgi boyunca ilerler, sona varınca çekilir.
struct Sayac { bas: f64, sn: u32, bitince: Option<Box<dyn FnOnce(bool)>> }
pub fn say(sn: u32, bitince: impl FnOnce(bool) + 'static) {
    kapat();
    let Some(p) = kose(64.0, Sayac { bas: zaman(), sn, bitince: Some(Box::new(bitince)) }) else { return };
    p.goster();
    let q = p.clone();
    sonra(sn * 1000 + 50, move || { q.ile::<Sayac, _>(|v, p| v.bitir(p, true)); }); // çizilmese de biter
    // etkinleşmeyen pencere tuş almaz: Esc sayım süresince genel kısayoldur
    if !sinamada() { p.dinle(WM_HOTKEY); unsafe { let _ = RegisterHotKey(Some(p.hwnd()), 1, MOD_NOREPEAT, VK_ESCAPE.0 as u32); } }
}
/// Süren sayımı hemen bitirir (PrtSc'ye yeniden basıldı). Sayım yoksa false.
pub fn hemen() -> bool { let Some(p) = bul_tur::<Sayac>() else { return false }; p.ile::<Sayac, _>(|v, p| v.bitir(p, true)); true }
impl Sayac {
    /// Pencere gizlenmeden çekilmesin: önce gizle, sonra haber ver.
    fn bitir(&mut self, p: &Pencere, cek: bool) { let Some(f) = self.bitince.take() else { return }; let p = p.clone(); birazdan(move || { if !sinamada() { unsafe { let _ = UnregisterHotKey(Some(p.hwnd()), 1); } } p.gizle(); p.kapat(); f(cek) }) }
}
impl Gorunum for Sayac {
    fn ciz(&mut self, c: &mut Ciz) {
        let gecen = c.zaman - self.bas;
        let kalan = self.sn as f64 - gecen;
        if kalan <= 0.0 { let p = c.p.clone(); return self.bitir(&p, true) }
        let k = c.alan.ic(PAY);
        govde(c, k, 16.0, false);
        let g = gok::simdi();
        let (x0, x1) = (k.x + 18.0, k.sag_x() - 18.0);
        let m = n(x0 + (x1 - x0) * (gecen.floor() as f32 + 1.0) / self.sn as f32, k.y + 0.75);
        c.isik(k, 16.0, m, 130.0, 46.0, &[(0.0, g.isik.alfa(0.16)), (1.0, g.isik.alfa(0.0))]);
        isik_huzmesi(c, n((m.x - 40.0).max(x0), m.y), n((m.x + 40.0).min(x1), m.y), m, 40.0, &g);
        let mut a = k.ic2(16.0, 0.0);
        let rakam = yz(34.0).baslik().kalin(500).esit().renk(t().yazi);
        c.yazi(a.sol(olc(&self.sn.to_string(), rakam).0 + 16.0), &(kalan.ceil() as u32).to_string(), rakam);
        let kp = a.sag(28.0);
        c.yazi(kutu(a.x, k.y + 11.0, a.w, 22.0), "Ekran görüntüsüne hazırlan", yz(14.0).kalin(600).renk(t().yazi));
        c.yazi(kutu(a.x, k.y + 33.0, a.w, 18.0), "PrtScn: hemen çek, Esc: vazgeç", yz(12.5).renk(t().soluk));
        if c.simge_dugme(kp.ortala(28.0, 28.0), simge::KAPAT, "Vazgeç").tik { let p = c.p.clone(); return self.bitir(&p, false) }
        // saniyede bir kare yeter
        c.sonra(((kalan - (kalan.ceil() - 1.0)) * 1000.0) as u32 + 5);
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool { if matches!(o, Olay::Ileti { m, .. } if *m == WM_HOTKEY) { self.bitir(p, false); return true } false }
}
