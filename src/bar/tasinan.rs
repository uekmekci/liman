//! Bardan ya da bar klasöründen dışarı sürüklenen öğe: bar penceresinin dışında imleci izleyen küçük resim, masaüstünün üstünde "Masaüstüne çıkar".
use super::{gorunum::oge_ciz, model::Uyg};
use crate::{cekirdek::{pencere::sol_basili, *}, masaustu, sistem::{kural, ortak::sinif}};
use std::cell::{Cell, RefCell};
use windows::Win32::{Foundation::{HWND, POINT}, UI::WindowsAndMessaging::*};

const BOY: (f32, f32) = (190.0, 100.0);
/// Resmin ortası (imlecin yeri), pencere içinde.
const ORTA: (f32, f32) = (95.0, 34.0);
#[derive(Default)]
struct Tasinan { u: Uyg, masada: bool }
impl Gorunum for Tasinan {
    fn ciz(&mut self, c: &mut Ciz) {
        let k = kutu(ORTA.0 - 22.0, ORTA.1 - 22.0, 44.0, 44.0);
        c.golge(k, 12.0, 8.0, Renk::SIYAH.alfa(0.45));
        oge_ciz(c, c.px_kutu(k), &self.u, 0.95);
        if self.masada {
            let (s, m) = (yz(12.0).orta(), "Masaüstüne çıkar");
            let e = kutu(0.0, 66.0, BOY.0, 24.0).ortala(olc(m, s).0 + 24.0, 24.0);
            c.golge(e, 8.0, 6.0, Renk::SIYAH.alfa(0.45)); c.dolgu(e, 8.0, t().panel); c.cerceve(e, 8.0, t().cizgi.alfa(1.6), c.ince());
            c.yazi(e, m, s.renk(t().yazi));
        }
    }
}
thread_local! { static P: RefCell<Option<Pencere>> = const { RefCell::new(None) }; static SURUYOR: Cell<bool> = const { Cell::new(false) }; }

fn imlec() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }
#[cfg(test)] thread_local! { pub static MASADA: Cell<bool> = const { Cell::new(false) }; }
fn alttaki() -> HWND { unsafe { GetAncestor(WindowFromPoint(imlec()), GA_ROOT) } }
fn masa_mi(h: HWND) -> bool { kural::masaustu_sinifi(&sinif(h)) || masaustu::bizim(h.0 as isize) }
/// İmleç masaüstünün üstünde mi (arada bar ya da başka bir pencere yok)?
pub fn masaustunde() -> bool { #[cfg(test)] return MASADA.get(); #[cfg(not(test))] masa_mi(alttaki()) }
/// Sürükleme bırakılmadan bitti (panel kapandı, yakalama başkasına geçti).
pub fn bitir() { SURUYOR.set(false) }

/// Sürükleme başladı: düğme bırakılana kadar resim imleci izler; bar kendi üstündekini kendi çizer.
pub fn basla(u: &Uyg, bar: &Pencere) {
    if sinamada() || SURUYOR.replace(true) { return }
    if P.with(|p| p.borrow().is_none()) { match Pencere::ac(Ayar { gecirgen: true, ..Ayar::yeni(Tur::Katman, "Taşınan", BOY.0, BOY.1) }, Tasinan::default()) { Ok(y) => P.with(|p| *p.borrow_mut() = Some(y)), Err(_) => return SURUYOR.set(false) } }
    let Some(p) = P.with(|p| p.borrow().clone()) else { return };
    p.ile::<Tasinan, _>(|v, _| *v = Tasinan { u: u.clone(), masada: false });
    p.yenile(); izle(p, bar.clone())
}
fn izle(p: Pencere, bar: Pencere) {
    if !SURUYOR.get() || !sol_basili() { SURUYOR.set(false); return p.gizle() }
    let (i, h) = (imlec(), alttaki());
    if h == bar.hwnd() { p.gizle_sessiz() } else {
        let (o, m) = (p.olcek(), masa_mi(h));
        if p.ile::<Tasinan, _>(|v, _| std::mem::replace(&mut v.masada, m) != m) == Some(true) { p.yenile() }
        p.yerlestir(i.x - (ORTA.0 * o) as i32, i.y - (ORTA.1 * o) as i32, (BOY.0 * o) as i32, (BOY.1 * o) as i32);
        p.goster()
    }
    sonra(15, move || izle(p, bar));
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn gorunum() {
        sinama_baslat();
        for (ad, masada) in [("masada", true), ("disarida", false)] {
            let s = sahne::Sahne::yeni(Tasinan { u: Uyg::yeni("Rapor", r"C:\Rapor.pdf"), masada }, BOY.0, BOY.1);
            s.kaydet(std::path::Path::new(&format!("target/bar/tasinan-{ad}.png")), Some((Renk::h(0x3D6FE0), Renk::h(0xFF9A5C))));
        }
    }
}
