//! PrtSc tuşu: Windows'un Ekran Alıntısı Aracı onu kendine ayırabiliyor (Windows 11'de öntanımlı). Yalnız kullanıcı isterse devralınır;
//! eski değer saklanır, program kaldırılırken geri konur.
use crate::cekirdek::{ayar, sinamada, surum};
use windows::{Win32::{Foundation::*, System::Registry::*, UI::WindowsAndMessaging::*}, core::*};

const YOL: PCWSTR = w!(r"Control Panel\Keyboard");
const AD: PCWSTR = w!("PrintScreenKeyForSnippingEnabled");
const ESKI: &str = "prtsc.txt";
fn oku() -> Option<u32> { let (mut d, mut n) = (0u32, 4); (unsafe { RegGetValueW(HKEY_CURRENT_USER, YOL, AD, RRF_RT_REG_DWORD, None, Some(&mut d as *mut _ as _), Some(&mut n)) } == ERROR_SUCCESS).then_some(d) }
fn yaz(d: Option<u32>) -> bool {
    let r = unsafe { match d { Some(d) => RegSetKeyValueW(HKEY_CURRENT_USER, YOL, AD, REG_DWORD.0, Some(&d as *const _ as _), 4), None => RegDeleteKeyValueW(HKEY_CURRENT_USER, YOL, AD) } };
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(YOL.0 as _), SMTO_ABORTIFHUNG, 500, None); } // metin taşıyan ileti beklemeden yayınlanamaz
    r == ERROR_SUCCESS
}
/// Tuş, Windows'un kendi ekran görüntüsü aracına mı ayrılmış? Değer hiç yazılmamışsa Windows 11'de açık sayılır.
pub fn windowsun() -> bool { !sinamada() && oku().map_or(surum() >= 22_000, |d| d != 0) }
/// Tuşu Windows'un aracından alır. Ardından `dongu::kisayol_tazele` çağrılmalı.
pub fn devral() -> bool { if sinamada() { return true } if ayar::yerel_oku(ESKI).is_none() && !ayar::yerel_yaz(ESKI, &oku().map_or("yok".into(), |d| d.to_string())) { return false } yaz(Some(0)) }
/// Devraldıysak eski değeri geri koyar.
pub fn birak() -> bool { let Some(e) = ayar::yerel_oku(ESKI) else { return false }; let t = yaz(e.trim().parse().ok()); if t { ayar::yerel_sil(ESKI) } t }
