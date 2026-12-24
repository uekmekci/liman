//! Pano: yalnız kendi iş parçacığında açılır (kopyalayan program yavaşsa arayüz beklemez), sahibi oranın gizli penceresidir.
use super::Sta;
use std::sync::OnceLock;
use windows::{Win32::{Foundation::*, System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT}, UI::WindowsAndMessaging::*}, core::w};

thread_local! { static SAHIP: std::cell::Cell<isize> = const { std::cell::Cell::new(0) }; }
/// Pano iş parçacığında çalıştırır.
pub fn calistir(f: impl FnOnce() + Send + 'static) { S.get_or_init(|| Sta::yeni("pano")).calistir(f) }
static S: OnceLock<Sta> = OnceLock::new();
/// Çıkıştan önce: verilmiş pano işleri süreçle birlikte ölmesin (pano başkasındaysa ~1 sn dener; en çok 1,5 sn beklenir).
pub fn bosalt_esz() { if let Some(s) = S.get() { let (g, a) = std::sync::mpsc::channel(); s.calistir(move || { let _ = g.send(()); }); let _ = a.recv_timeout(std::time::Duration::from_millis(1500)); } }
/// Bu iş parçacığının pano sahibi penceresi (sahipsiz panoya veri konamaz).
pub fn sahip() -> HWND {
    if SAHIP.get() == 0 { if let Ok(h) = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) } { SAHIP.set(h.0 as isize) } }
    HWND(SAHIP.get() as _)
}
/// Pano başka programca tutuluyorsa ~1 sn dener. Yalnız pano iş parçacığında.
pub fn ac() -> bool { for _ in 0..60 { if unsafe { OpenClipboard(Some(sahip())) }.is_ok() { return true } std::thread::sleep(std::time::Duration::from_millis(16)); } false }
pub fn kapat() { unsafe { let _ = CloseClipboard(); } }

/// Verilen biçimde bayt koyar (pano açık ve boşaltılmış olmalı).
pub fn koy(bicim: u32, v: &[u8]) -> bool {
    unsafe {
        let Ok(b) = GlobalAlloc(GMEM_MOVEABLE, v.len().max(1)) else { return false };
        let p = GlobalLock(b) as *mut u8;
        if p.is_null() { return false }
        std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len());
        let _ = GlobalUnlock(b);
        let t = SetClipboardData(bicim, Some(HANDLE(b.0))).is_ok();
        if !t { let _ = GlobalFree(Some(b)); } // pano almadıysa bellek bizimdir
        t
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

fn u16lar(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(|x| x.to_le_bytes()).collect() }
fn yazi_yaz(u: &[u8]) -> bool { ac() && { unsafe { let _ = EmptyClipboard(); } let t = koy(CF_UNICODETEXT.0 as u32, u); kapat(); t } }
pub fn yazi_koy(s: &str) { yazi_koy_sonra(s, |_| {}) }
/// Kopyalar ve sonucu bekler: yalnız arka plan işlerinden.
pub fn yazi_koy_esz(s: &str) -> bool { if super::sinamada() { SAHTE.with(|p| *p.borrow_mut() = Some(s.into())); return true } let (u, (g, a)) = (u16lar(s), std::sync::mpsc::channel()); calistir(move || { let _ = g.send(yazi_yaz(&u)); }); a.recv().unwrap_or(false) }
/// Kopyalar; sonuç (kopyalandı mı) arayüz iş parçacığında.
pub fn yazi_koy_sonra(s: &str, f: impl FnOnce(bool) + Send + 'static) {
    if super::sinamada() { SAHTE.with(|p| *p.borrow_mut() = Some(s.into())); return super::birazdan(move || f(true)) } // sınama kullanıcının panosuna dokunmaz
    let u = u16lar(s);
    calistir(move || { let t = yazi_yaz(&u); super::ui(move || f(t)) })
}
/// Panodaki yazı; sonuç arayüz iş parçacığında.
pub fn yazi_iste(f: impl FnOnce(Option<String>) + Send + 'static) {
    if super::sinamada() { let y = yazi_al(); return super::birazdan(move || f(y)) }
    calistir(move || { let y = yazi_al(); super::ui(move || f(y)) })
}
/// Yalnız pano iş parçacığında (sınamada her yerde: sahte pano).
pub fn yazi_al() -> Option<String> {
    if super::sinamada() { return SAHTE.with(|p| p.borrow().clone()) }
    if !ac() { return None }
    let v = al(CF_UNICODETEXT.0 as u32);
    kapat();
    let u: Vec<u16> = v?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|x| *x != 0).collect();
    Some(String::from_utf16_lossy(&u))
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Alttaki sınamanın açtığı süreç: pano işi sürerken biter (panonun kendisine dokunmaz).
    #[test] #[ignore] fn cikan_surec() { let Some(y) = std::env::var_os("WBD_PANO_SINAMA") else { return }; calistir(move || { std::thread::sleep(std::time::Duration::from_millis(200)); std::fs::write(y, "bitti").unwrap(); }); crate::cekirdek::dongu::bitir(0) }
    /// Ctrl+C'nin hemen ardından kapatılan program kopyayı yitirmez: pano o an başkasındaysa yazma ~1 sn sürebilir.
    #[test] fn cikis_panoyu_bekler() {
        let k = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(r"target\sinama"); std::fs::create_dir_all(&k).unwrap();
        let y = k.join(format!("pano-{}.txt", std::process::id())); let _ = std::fs::remove_file(&y);
        std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "cekirdek::pano::sinama::cikan_surec", "--ignored"]).env("WBD_PANO_SINAMA", &y).stdout(std::process::Stdio::null()).status().unwrap();
        let v = std::fs::read_to_string(&y); let _ = std::fs::remove_file(&y); assert_eq!(v.ok().as_deref(), Some("bitti"), "süreç pano işini yarıda kesti");
    }
}
