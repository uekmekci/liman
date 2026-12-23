//! Pano: yazı alma / koyma. (Dosya listesi gezginde, resim ekran görüntüsünde.)
use windows::Win32::{Foundation::*, System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT}};

/// Pano başka programca tutuluyorsa birkaç kez dener (en çok ~40 ms).
pub fn ac(h: HWND) -> bool { for _ in 0..8 { if unsafe { OpenClipboard(Some(h)) }.is_ok() { return true } std::thread::sleep(std::time::Duration::from_millis(5)); } false }

/// Verilen biçimde bayt koyar (pano açık ve boşaltılmış olmalı).
pub fn koy(bicim: u32, v: &[u8]) -> bool {
    unsafe {
        let Ok(b) = GlobalAlloc(GMEM_MOVEABLE, v.len().max(1)) else { return false };
        let p = GlobalLock(b) as *mut u8;
        if p.is_null() { return false }
        std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len());
        let _ = GlobalUnlock(b);
        SetClipboardData(bicim, Some(HANDLE(b.0))).is_ok()
    }
}
/// Verilen biçimdeki baytlar (pano açık olmalı).
pub fn al(bicim: u32) -> Option<Vec<u8>> {
    unsafe {
        let h = GetClipboardData(bicim).ok()?;
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() { return None }
        let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}
thread_local! { static SAHTE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }

pub fn yazi_koy(s: &str) {
    if super::sinamada() { SAHTE.with(|p| *p.borrow_mut() = Some(s.into())); return } // sınama kullanıcının panosuna dokunmaz
    if !ac(HWND::default()) { return }
    let u: Vec<u8> = s.encode_utf16().chain([0]).flat_map(|x| x.to_le_bytes()).collect();
    unsafe { let _ = EmptyClipboard(); }
    koy(CF_UNICODETEXT.0 as u32, &u);
    unsafe { let _ = CloseClipboard(); }
}
/// Panodaki yazıyı arka planda okur, sonucu arayüzde verir: kopyalayan program yavaşsa bile pencere donmaz.
pub fn yazi_iste(f: impl FnOnce(Option<String>) + Send + 'static) {
    if super::sinamada() { let y = yazi_al(); return super::birazdan(move || f(y)) }
    super::is_sonra(yazi_al, f)
}
/// Bekletebilir: arayüzde değil, arka planda çağır.
pub fn yazi_al() -> Option<String> {
    if super::sinamada() { return SAHTE.with(|p| p.borrow().clone()) }
    if !ac(HWND::default()) { return None }
    let v = al(CF_UNICODETEXT.0 as u32);
    unsafe { let _ = CloseClipboard(); }
    let u: Vec<u16> = v?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|x| *x != 0).collect();
    Some(String::from_utf16_lossy(&u))
}
