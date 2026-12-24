//! Arayüz çekirdeği: küçük, anlık kipli bir araç takımı. Dışarıya yalnız buradaki adlar görünür.
pub mod aygit; pub mod ayar; pub mod baslik; pub mod bilesen; pub mod ciz; mod cizici; pub mod dongu; mod erisim; pub mod girdi; mod golge; mod ipucu; pub mod kaydir; pub mod menu; pub mod metin; pub mod pano; pub mod pencere; pub mod resim; pub mod sahne; pub mod simge; mod svg; pub mod tema; pub mod tur; pub mod yigin;

pub use ciz::{Ciz, Resim, Yol, Yz, olc, olc_sarili, resme_ciz, yz};
pub use dongu::{SistemOlay, Sta, birazdan, is, is_sonra, is_yolda, kilit, kipli, sistem_dinle, sonra, sonra_iptal, ui, zaman};
pub use menu::Menu;
pub use simge::Simge;
pub use girdi::{Dugme, Etki, Girdi, Imlec, Rol};
pub use pencere::{Ayar, Gorunum, Olay, Pencere, Posta, Tur, bul_tur, hepsini_yenile};
#[cfg(test)]
pub use pencere::pencereler;
pub use tema::{Tema, t};
pub use tur::{Hiza, Kutu, Renk, kimlik, kutu, n};

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static SINAMA: AtomicU32 = AtomicU32::new(0);
/// Sınama kipi: hiçbir pencere ekrana açılmaz, pano ve canlandırma sahtedir.
pub fn sinama_kur(olcek: f32) { SINAMA.store(olcek.to_bits(), Relaxed) }
pub fn sinamada() -> bool { SINAMA.load(Relaxed) != 0 }
pub(crate) fn sinama_olcek() -> f32 { f32::from_bits(SINAMA.load(Relaxed)) }
/// `cargo test` arayüz sınamalarının başı (tek iş parçacığında, sırayla koşarlar).
#[cfg(test)]
pub fn sinama_baslat() { sinama_kur(1.5); unsafe { std::env::set_var("WBD_KLASOR", concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama-klasor")) }; dongu::baslat() }
/// Windows yapı numarası (ör. 26100). Uyumluluk kipinden etkilenmez.
pub fn surum() -> u32 {
    static S: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *S.get_or_init(|| unsafe {
        use windows::{Win32::System::{LibraryLoader::*, SystemInformation::OSVERSIONINFOW}, core::*};
        type F = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;
        let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
        if let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("RtlGetVersion"))) { std::mem::transmute::<_, F>(f)(&mut v); }
        v.dwBuildNumber
    })
}
/// Gecikmeli yüklenen kitaplık bu Windows'ta var mı (N sürümlerinde mf.dll yok)? Yoksa çağırmak süreci düşürürdü: özelliği kapat.
pub fn kitaplik_var(ad: &str) -> bool {
    use std::{collections::HashMap, sync::Mutex};
    static B: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
    *kilit(&B).get_or_insert_default().entry(ad.to_string()).or_insert_with(|| unsafe { windows::Win32::System::LibraryLoader::LoadLibraryExW(&windows::core::HSTRING::from(ad), None, windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_ok())
}
