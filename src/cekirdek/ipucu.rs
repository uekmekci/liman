//! İpucu balonu: fare bir öğenin üstünde durunca küçük, tıklama almayan bir pencere.
use super::{ciz::*, pencere::*, tema, tur::*};
use std::cell::RefCell;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Balon { yazi: String }
impl Gorunum for Balon {
    fn ciz(&mut self, c: &mut Ciz) {
        let k = c.alan.ic(6.0);
        c.golge(k, 8.0, 6.0, Renk::SIYAH.alfa(0.45));
        c.dolgu(k, 8.0, tema::t().panel);
        c.cerceve(k, 8.0, tema::t().cizgi.alfa(1.6), c.ince());
        c.yazi(k.ic2(10.0, 0.0), &self.yazi, yz(12.0).renk(tema::t().yazi).sar(16.0));
    }
}
#[derive(Default)]
struct Durum { balon: Option<Pencere>, sahip: isize, bekleyen: Option<(u64, String, Kutu)>, gosterilen: u64, yazi: String, /** tıklanan öğe: fare üstünden ayrılana kadar balonu çıkmaz (açtığı panelin üstüne binmesin) */ sus: u64,
    /** bu pencereye, ipucu daha hiç görülmeden basıldı (hızlı tık, dokunma): bir sonraki karede farenin altında bulunan öğe susar */ basildi: isize }
thread_local! { static D: RefCell<Durum> = Default::default(); }

/// Kare sonunda: üzerinde durulan öğe değiştiyse süreyi baştan başlat.
pub(super) fn guncelle(p: &Pencere, i: Option<(u64, String, Kutu)>) {
    if super::sinamada() { return }
    let h = p.no();
    match D.with(|d| d.borrow_mut().karar(h, i)) {
        1 => { kapat_balon(); unsafe { SetTimer(Some(p.hwnd()), Z_IPUCU, 480, None); } }
        3 => goster(p),
        2 => { unsafe { let _ = KillTimer(Some(p.hwnd()), Z_IPUCU); } kapat_balon() }
        _ => {}
    }
}
fn kapat_balon() { if let Some(b) = D.with(|d| d.borrow().balon.clone()) { b.gizle_sessiz() } }
/// `basildi`: fareyle basıldı (yoksa fare çıktı, tuşa basıldı ya da pencere gizlendi).
pub(super) fn gizle(p: &Pencere, basildi: bool) { if D.with(|d| d.borrow_mut().sustur(p.no(), basildi)) { kapat_balon() } }
impl Durum {
    /// 1: süreyi baştan başlat, 2: kapat, 3: açık balonun yazısı değişti, 0: bir şey yapma.
    fn karar(&mut self, h: isize, i: Option<(u64, String, Kutu)>) -> u8 {
        let bizim = self.sahip == h;
        let basildi = self.basildi == h;
        if basildi { self.basildi = 0 }
        match i {
            Some(y) => {
                if basildi { (self.sahip, self.sus, self.gosterilen, self.bekleyen) = (h, y.0, 0, None); return 2 }
                if bizim && self.sus == y.0 { return 0 }
                self.sus = 0;
                if bizim && self.gosterilen == y.0 && self.yazi != y.1 { self.bekleyen = Some(y); return 3 }
                if bizim && (self.gosterilen == y.0 || self.bekleyen.as_ref().is_some_and(|b| b.0 == y.0)) { return 0 }
                self.sahip = h; self.gosterilen = 0; self.bekleyen = Some(y); 1
            }
            None => { if bizim { self.sus = 0 } if bizim && (self.bekleyen.take().is_some() || self.gosterilen != 0) { self.gosterilen = 0; 2 } else { 0 } }
        }
    }
    /// Bekleyen ya da açık ipucu `h` penceresininse bırakır. Balon kapatılacaksa true.
    fn sustur(&mut self, h: isize, basildi: bool) -> bool {
        self.basildi = if basildi { h } else { 0 };
        let b = self.sahip == h && (self.bekleyen.is_some() || self.gosterilen != 0);
        if b { self.sus = self.bekleyen.take().map_or(self.gosterilen, |b| b.0); self.gosterilen = 0 }
        b
    }
}
/// `h` penceresinin süresi doldu: bekleyen ipucu onunsa verir. Fare bu arada başka penceremizdeki bir öğeye geçmişse bekleyen onundur ve
/// kendi süresini bekler: eski pencerenin zamanlayıcısı onu alırsa balon yanlış pencereye göre yerleşir, vaktinden önce çıkardı.
fn suresi_dolan(d: &mut Durum, h: isize) -> Option<(u64, String, Kutu)> { if d.sahip == h { d.bekleyen.take() } else { None } }
fn balon_boyu(yazi: &str) -> (f32, f32) { let en = olc(yazi, yz(12.0)).0.min(360.0) + 1.0; (en + 32.0, olc_sarili(yazi, yz(12.0).sar(16.0), en) + 24.0) }
/// Süre doldu: balonu öğenin üstünde (sığmazsa altında) göster.
pub(super) fn goster(p: &Pencere) {
    let Some((id, yazi, k)) = D.with(|d| suresi_dolan(&mut d.borrow_mut(), p.no())) else { return };
    if super::menu::acik() { return D.with(|d| d.borrow_mut().sus = id) } // menünün üstüne binmesin
    let (w, h) = balon_boyu(&yazi);
    let b = match D.with(|d| d.borrow().balon.clone()) { Some(b) => b, None => { let Ok(b) = Pencere::ac(Ayar::yeni(Tur::Katman, "İpucu", w, h), Balon { yazi: String::new() }) else { return }; D.with(|d| d.borrow_mut().balon = Some(b.clone())); b } };
    D.with(|d| d.borrow_mut().yazi = yazi.clone());
    b.ile::<Balon, _>(|v, _| v.yazi = yazi);
    let (x, y, bw, bh) = p.ekranda(k);
    let (o, e) = (p.olcek(), p.ekran_px());
    let (pw, ph) = ((w * o) as i32, (h * o) as i32);
    let bx = (x + bw / 2 - pw / 2).clamp(e.0 + 4, (e.0 + e.2 - pw - 4).max(e.0 + 4));
    let ust = y - ph - (2.0 * o) as i32;
    b.yerlestir(bx, if ust >= e.1 { ust } else { y + bh + (2.0 * o) as i32 }, pw, ph);
    b.goster();
    D.with(|d| { let mut d = d.borrow_mut(); d.gosterilen = id; });
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn baska_pencerenin_suresi() {
        let mut d = Durum { sahip: 2, bekleyen: Some((7, "Ses".into(), kutu(0.0, 0.0, 10.0, 10.0))), ..Default::default() };
        assert!(suresi_dolan(&mut d, 1).is_none() && d.bekleyen.is_some(), "eski pencerenin zamanlayıcısı yeni pencerenin ipucunu aldı");
        assert_eq!(suresi_dolan(&mut d, 2).map(|b| b.0), Some(7));
    }
    /// Balon kendi ölçüsüne sığar (uzun yazı satırlara bölünür) ve durulur.
    #[test] fn balon() {
        use crate::cekirdek::{sahne::Sahne, sinama_baslat};
        sinama_baslat();
        for (ad, y) in [("kisa", "Ses"), ("uzun", "Masaüstü saati bir pencerenin altında kalınca saat bara geçer; uzun açıklamalar satırlara bölünür, kırpılmaz ğüşıöç")] {
            let (w, h) = balon_boyu(y); assert!(w <= 393.0);
            let s = Sahne::yeni(Balon { yazi: y.into() }, w, h);
            assert!(s.durulma().is_some_and(|x| x < 0.1)); assert_eq!(s.sonraki(), None);
            s.kaydet(std::path::Path::new(&format!("target/sinama/cekirdek-ipucu/{ad}.png")), Some((Renk::h(0x3D6FE0), Renk::h(0xFF9A5C))));
        }
    }
    #[test] fn basilan_oge_susar() {
        let y = |n: u64| Some((n, "Ses".to_string(), kutu(0.0, 0.0, 10.0, 10.0)));
        let mut d = Durum::default();
        // üzerinde durulmadan basıldı (hızlı tık, dokunma, sağ tık): öğe ilk kez basma karesinde görülür
        assert!(!d.sustur(1, true));
        assert_ne!(d.karar(1, y(7)), 1, "tıklanan öğenin ipucu 480 ms sonra açılan menünün üstüne çıkardı");
        assert_eq!((d.karar(1, y(7)), d.bekleyen.is_none()), (0, true));
        assert_eq!(d.karar(1, y(8)), 1, "başka öğeye geçince çıkar");
        assert!(d.sustur(1, true)); assert_eq!(d.karar(1, y(8)), 2); assert_eq!(d.karar(1, None), 0); assert_eq!(d.karar(1, y(8)), 1, "ayrılıp dönünce çıkar");
        // boş yere basmak sonraki öğeyi susturmaz; başka pencereye basmak da
        d.sustur(1, true); d.karar(1, None); assert_eq!(d.karar(1, y(9)), 1);
        d.karar(1, None); d.sustur(2, true); assert_eq!(d.karar(1, y(9)), 1);
        // fare çıkıp dönünce çıkar
        d.sustur(1, false); d.karar(1, None); assert_eq!(d.karar(1, y(9)), 1);
    }
}
