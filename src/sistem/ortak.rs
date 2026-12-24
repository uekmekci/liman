//! `sistem` modüllerinin ortak yardımcıları: tutamaç, süreç ve pencere kimliği.
use std::sync::OnceLock;
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS},
    Win32::{Foundation::*, Storage::FileSystem::{GetLogicalDrives, QueryDosDeviceW}, Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser}, System::{LibraryLoader::{GetModuleHandleW, GetProcAddress}, Threading::*}, UI::{Accessibility::*, WindowsAndMessaging::*}},
    core::*,
};

/// Kapanınca bırakılan çekirdek tutamacı.
pub struct Tutamac(pub HANDLE);
unsafe impl Send for Tutamac {}
impl Drop for Tutamac { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }

/// WinEvent kancası; bırakılınca sökülür. Haberler, kuran iş parçacığının ileti döngüsüne gelir.
pub struct Kanca(HWINEVENTHOOK);
type KancaIslevi = unsafe extern "system" fn(HWINEVENTHOOK, u32, HWND, i32, i32, u32, u32);
impl Kanca { pub fn kur(bas: u32, son: u32, pid: u32, ek: u32, f: KancaIslevi) -> Option<Kanca> { let h = unsafe { SetWinEventHook(bas, son, None, Some(f), pid, 0, WINEVENT_OUTOFCONTEXT | ek) }; (!h.is_invalid()).then_some(Kanca(h)) } }
impl Drop for Kanca { fn drop(&mut self) { unsafe { let _ = UnhookWinEvent(self.0); } } }

/// Sıfırla biten UTF-16 tampon → yazı.
pub fn yazi(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
pub fn surec(pid: u32, hak: PROCESS_ACCESS_RIGHTS) -> Option<Tutamac> { if pid == 0 { return None } unsafe { OpenProcess(hak, false, pid) }.ok().map(Tutamac) }
/// Programın tam yolu; yönetici olarak ya da başka kullanıcıyla çalışanda da okunur. Okunamazsa boş.
pub fn exe(pid: u32) -> String {
    let Some(s) = surec(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return exe_acmadan(pid) };
    let (mut b, mut n) = (vec![0u16; 2048], 2048);
    if unsafe { QueryFullProcessImageNameW(s.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }.is_err() { return String::new() }
    yazi(&b)
}
/// Süreç açılamıyorsa: çekirdeğin bildiği aygıt yolu, sürücü harfine çevrilmiş.
fn exe_acmadan(pid: u32) -> String {
    #[repr(C)] struct Sorgu { pid: usize, ad: UNICODE_STRING }
    let mut b = vec![0u16; 1024];
    let mut s = Sorgu { pid: pid as usize, ad: UNICODE_STRING { Length: 0, MaximumLength: 2048, Buffer: PWSTR(b.as_mut_ptr()) } };
    const SUREC_YOLU: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(88); // SystemProcessIdInformation
    if pid == 0 || unsafe { NtQuerySystemInformation(SUREC_YOLU, &mut s as *mut _ as _, size_of::<Sorgu>() as u32, std::ptr::null_mut()) }.is_err() { return String::new() }
    let yol = String::from_utf16_lossy(&b[..(s.ad.Length as usize / 2).min(b.len())]);
    let harfler = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| harfler >> i & 1 == 1).find_map(|i| {
        let (h, mut k) = (format!("{}:", (b'A' + i) as char), [0u16; 512]);
        if unsafe { QueryDosDeviceW(&HSTRING::from(h.as_str()), Some(&mut k)) } == 0 { return None }
        yol.strip_prefix(&yazi(&k)).filter(|s| s.starts_with('\\')).map(|s| h.clone() + s)
    }).unwrap_or_default()
}
pub fn dosya_adi(yol: &str) -> &str { yol.rsplit(['\\', '/']).next().unwrap_or(yol) }
/// Sürecin başladığı an: numarası başkasına verilmiş mi bununla anlaşılır. 0: süreç yok.
pub fn baslangic(pid: u32) -> u64 {
    let Some(s) = surec(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return 0 };
    let (mut a, mut b, mut c, mut d) = Default::default();
    if unsafe { GetProcessTimes(s.0, &mut a, &mut b, &mut c, &mut d) }.is_err() { return 0 }
    (a.dwHighDateTime as u64) << 32 | a.dwLowDateTime as u64
}
pub fn pencere_pid(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p }
pub fn sinif(h: HWND) -> String { let mut b = [0u16; 256]; unsafe { GetClassNameW(h, &mut b); } yazi(&b) }
type Esle = unsafe extern "system" fn(HWND) -> HWND;
fn user32(ad: PCSTR) -> Option<Esle> { unsafe { GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, ad).map(|f| std::mem::transmute::<_, Esle>(f)) } }
/// Windows'un donmuş pencerenin yerine koyduğu kopyadan ("Ghost") aslı.
pub fn asil(kopya: HWND) -> Option<HWND> { static F: OnceLock<Option<Esle>> = OnceLock::new(); F.get_or_init(|| user32(s!("HungWindowFromGhostWindow"))).map(|f| unsafe { f(kopya) }).filter(|h| !h.is_invalid()) }
/// Donmuş pencerenin ekrandaki kopyası.
pub fn hayaleti(h: HWND) -> Option<HWND> { static F: OnceLock<Option<Esle>> = OnceLock::new(); F.get_or_init(|| user32(s!("GhostWindowFromHungWindow"))).map(|f| unsafe { f(h) }).filter(|h| !h.is_invalid()) }
/// Oturum açmış kullanıcının güvenlik numarası (S-1-5-…).
pub fn sid() -> String { sahibi(unsafe { GetCurrentProcess() }) }
/// Sürecin kullanıcısı; okunamazsa boş.
pub fn sahibi(surec: HANDLE) -> String {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(surec, TOKEN_QUERY, &mut t).is_err() { return String::new() }
        let t = Tutamac(t);
        let (mut b, mut n) = ([0u64; 32], 0); // TOKEN_USER işaretçi hizası ister
        if GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n).is_err() { return String::new() }
        let mut p = PWSTR::null();
        if ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut p).is_err() { return String::new() }
        let s = p.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(p.0 as _)));
        s
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kendimiz() {
        let p = std::process::id();
        assert_eq!(exe(p).to_lowercase(), std::env::current_exe().unwrap().to_string_lossy().to_lowercase());
        assert_eq!(exe_acmadan(p).to_lowercase(), exe(p).to_lowercase());
        assert!(baslangic(p) > 0 && baslangic(0) == 0 && exe(0).is_empty());
        let m = unsafe { GetDesktopWindow() }; assert!(asil(m).is_none() && hayaleti(m).is_none() && asil(HWND::default()).is_none(), "donmamış pencerenin kopyası yok");
        assert!(user32(s!("HungWindowFromGhostWindow")).is_some() && user32(s!("GhostWindowFromHungWindow")).is_some());
        assert_eq!(sahibi(surec(p, PROCESS_QUERY_LIMITED_INFORMATION).unwrap().0), sid());
        assert!(sid().starts_with("S-1-"));
        assert_eq!((dosya_adi(r"C:\a\b.exe"), dosya_adi("b.exe"), yazi(&[65, 66, 0, 67]).as_str()), ("b.exe", "b.exe", "AB"));
    }
}
