//! Masaüstü pencerelerinin Z sırası: simgelerin üstünde, her şeyin altında; Win+D'de görünür kalırlar.
//!
//! Explorer'ın penceresine sahip / çocuk olunmaz (iki programın girdi kuyruğu birleşir, biri takılınca öbürü de takılır). Masaüstü
//! gösterilirken Windows simge penceresini en üste alır; bizimkiler o sırada onun hemen üstüne konur, bitince yine en alta iner.
use crate::cekirdek::*;
use std::sync::{Mutex, atomic::{AtomicIsize, AtomicU32, Ordering::*}};
use windows::{
    Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*},
    core::*,
};

/// Sırayı yalnız biz değiştiririz: tıklama ya da başka bir araç pencereyi öne çıkaramaz.
pub fn bagla(p: &Pencere) {
    if sinamada() { return }
    static ASIL: AtomicIsize = AtomicIsize::new(0); // bütün pencerelerimizin yordamı aynıdır
    unsafe extern "system" fn islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { if m == WM_WINDOWPOSCHANGING { (*(l.0 as *mut WINDOWPOS)).flags |= SWP_NOZORDER } CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(ASIL.load(Relaxed)), h, m, w, l) } }
    unsafe {
        ASIL.store(GetWindowLongPtrW(p.hwnd(), GWLP_WNDPROC), Relaxed);
        SetWindowLongPtrW(p.hwnd(), GWLP_WNDPROC, islem as *const () as isize);
        let evet = BOOL(1);
        let _ = DwmSetWindowAttribute(p.hwnd(), DWMWA_EXCLUDED_FROM_PEEK, &evet as *const _ as _, 4);
    }
}
/// `ust`, `alt`ın (ikisi de bizim) hep üstünde durur: Windows sahiplenilen pencereyi sahibinin altına indirmez. Sıra, hangisinin ilk karesinin
/// önce ekrana çıktığına kalmaz ("hep üstte" iki pencereden geç çıkan öne geçer; panelin gölgesi panelin önüne geçip onu karartabiliyordu).
pub fn sahiplen(ust: &Pencere, alt: &Pencere) { if !sinamada() { unsafe { SetWindowLongPtrW(ust.hwnd(), GWLP_HWNDPARENT, alt.hwnd().0 as isize); } } }
const BAYRAK: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOOWNERZORDER.0 | SWP_NOACTIVATE.0 | SWP_NOSENDCHANGING.0);
/// Henüz görünmeyen penceremizi hemen en alta koyar: açık bir programın önünde bir an bile belirmesin.
pub fn alta(p: &Pencere) { if !sinamada() { unsafe { let _ = SetWindowPos(p.hwnd(), Some(HWND_BOTTOM), 0, 0, 0, 0, BAYRAK); } } }
/// Masaüstü simgelerini taşıyan pencere (24H2'de Progman, öncesinde bir WorkerW). Explorer her an değiştirebilir: saklanmaz.
fn simge_evi() -> Option<HWND> {
    unsafe {
        let kabuk = GetShellWindow();
        let tasir = |h: HWND| FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok();
        if !kabuk.is_invalid() && tasir(kabuk) { return Some(kabuk) }
        let mut h = HWND::default();
        for _ in 0..64 { h = FindWindowExW(None, (!h.is_invalid()).then_some(h), w!("WorkerW"), None).ok()?; if tasir(h) { return Some(h) } }
        None
    }
}
/// `l`yi (önden arkaya) yerleştirir. Başka pencerelere bakıldığından arka planda; art arda gelen isteklerin yalnız sonuncusu sayılır.
pub fn uygula(goster: bool, l: Vec<isize>) {
    if sinamada() || l.is_empty() { return }
    static SIRA: Mutex<()> = Mutex::new(());
    static ISTEK: AtomicU32 = AtomicU32::new(0);
    let no = ISTEK.fetch_add(1, AcqRel) + 1;
    is(move || {
        let _k = kilit(&SIRA);
        if ISTEK.load(Acquire) != no { return }
        unsafe {
            let koy = |h: isize, once: HWND| SetWindowPos(HWND(h as _), Some(once), 0, 0, 0, 0, BAYRAK).is_ok();
            let mut once = HWND_BOTTOM;
            if goster {
                // simge penceresinin üstündeki ilk "hep üstte" pencerenin arkası: barın ve menülerin altı
                once = HWND_TOPMOST;
                let mut h = simge_evi().unwrap_or_default();
                for _ in 0..2000 {
                    h = match GetWindow(h, GW_HWNDPREV) { Ok(h) => h, Err(_) => break };
                    if !l.contains(&(h.0 as isize)) && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 && koy(l[0], h) { once = h; break }
                }
            }
            for h in l { koy(h, once); once = HWND(h as _); }
        }
    });
}
