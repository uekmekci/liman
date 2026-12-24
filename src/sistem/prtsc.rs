//! PrtSc tuşu: Windows'un Ekran Alıntısı Aracı onu kendine ayırabiliyor (Windows 11 22H2'den beri öntanımlı). Yalnız kullanıcı isterse devralınır;
//! eski değer saklanır, program kaldırılırken geri konur.
use crate::cekirdek::{ayar, dongu, is_sonra, kilit, pencere, sinamada, surum};
use std::{path::Path, sync::{Mutex, atomic::{AtomicU8, Ordering::SeqCst}}, time::{Duration, Instant}};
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
/// Son okunan değer: 0 daha okunmadı, 1 Windows'un değil, 2 Windows'un.
static KIMDE: AtomicU8 = AtomicU8::new(0);
static OKUNDU: Mutex<Option<Instant>> = Mutex::new(None);
/// Kayıt defterinden okur; değiştiyse true.
pub fn tazele_esz() -> bool { *kilit(&OKUNDU) = Some(Instant::now()); let y = 1 + oku().map_or(surum() >= 22_621, |d| d != 0) as u8; KIMDE.swap(y, SeqCst) != y }
/// Tuş, Windows'un kendi ekran görüntüsü aracına mı ayrılmış? Değer hiç yazılmamışsa Windows 11 22H2'den beri açık sayılır.
/// Beklemez (çizerken de çağrılır): son bilineni söyler, eskiyse işçide yeniden okur.
pub fn windowsun() -> bool {
    if sinamada() { return false }
    let eski = { let mut o = kilit(&OKUNDU); let e = o.is_none_or(|t| t.elapsed() > Duration::from_secs(2)); if e { *o = Some(Instant::now()) } e };
    if eski { bak() }
    KIMDE.load(SeqCst) == 2
}
/// Windows'un ayarı değişmiş olabilir: işçide okunur.
pub fn bak() { is_sonra(tazele_esz, |d| if d { degisti() }) }
/// Tuşun sahibi değişti. Tuş Windows'un elindeyken yapılmış kaydımız sonradan canlanmaz (26100 ve 26200'de denendi): yeniden kaydedilir.
fn degisti() { dongu::kisayol_tazele(); pencere::hepsini_yenile() }
/// Kullanıcı istedi: tuş Windows'un aracından alınır. Gezgin tuşu ayarı okuyunca bırakır, o yüzden birkaç kez denenir.
pub fn devral() { is_sonra(devral_esz, |oldu| if oldu { for ms in [300, 1500, 5000] { dongu::sonra(ms, degisti); } }) }
fn devral_esz() -> bool {
    if sinamada() { return true }
    let o = oku();
    if o != Some(0) && (!yaz_eski(&ayar::yerel_yol(ESKI), o) || !yaz(Some(0))) { return false }
    tazele_esz(); true
}
/// İlk değer saklanır, sonrakiler üstüne yazmaz.
fn yaz_eski(h: &Path, o: Option<u32>) -> bool { h.exists() || ayar::yaz_dosya(h, o.map_or("yok".into(), |d| d.to_string()).as_bytes()) }
/// Devraldıysak eski değeri geri koyar. Kullanıcı tuşu bu arada kendisi geri verdiyse ona dokunmaz.
pub fn birak() -> bool {
    let Some(e) = ayar::yerel_oku(ESKI) else { return false };
    let t = match konacak(oku(), &e) { Some(d) => yaz(d), None => { ayar::yerel_sil(ESKI); return false } };
    if t { ayar::yerel_sil(ESKI) } t
}
fn konacak(simdi: Option<u32>, eski: &str) -> Option<Option<u32>> { (simdi == Some(0)).then(|| eski.trim().parse().ok()) }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn eski_deger() {
        assert_eq!([konacak(Some(0), "1"), konacak(Some(0), "yok\n"), konacak(Some(0), "0"), konacak(Some(1), "yok"), konacak(None, "yok")], [Some(Some(1)), Some(None), Some(Some(0)), None, None]);
        let h = Path::new("target/sinama").join(format!("prtsc-{}.txt", std::process::id())); std::fs::create_dir_all("target/sinama").unwrap();
        assert!(yaz_eski(&h, None) && yaz_eski(&h, Some(0))); assert_eq!(std::fs::read_to_string(&h).unwrap(), "yok", "ilk saklanan kalır"); std::fs::remove_file(h).unwrap();
    }
    #[test] fn degisince_haber_verir() { crate::cekirdek::sinama_baslat(); tazele_esz(); assert!(!tazele_esz(), "değişmeyen değer pencereleri yeniletmez"); assert!(KIMDE.load(SeqCst) > 0 && !windowsun()); }
}
