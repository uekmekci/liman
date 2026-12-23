//! Pil, bellek, işlemci ve en çok tüketenler. Ucuz sistem çağrıları (başlık sayaçları); süreç listesi arka planda.
//! İSKELET: `en_cok` geçici.
use windows::Win32::{Foundation::FILETIME, System::{Power::*, SystemInformation::*, Threading::GetSystemTimes}};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pil { pub yuzde: u8, pub fiste: bool }
/// Pil yoksa None.
pub fn pil() -> Option<Pil> { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut s).ok()? }; (s.BatteryLifePercent <= 100 && s.BatteryFlag & 128 == 0).then_some(Pil { yuzde: s.BatteryLifePercent, fiste: s.ACLineStatus == 1 }) }
/// (yüzde, kullanılan GB, toplam GB)
pub fn bellek() -> (u8, f32, f32) { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { let _ = GlobalMemoryStatusEx(&mut m); } let g = |b: u64| b as f32 / (1u64 << 30) as f32; (m.dwMemoryLoad as u8, g(m.ullTotalPhys - m.ullAvailPhys), g(m.ullTotalPhys)) }
/// Son çağrıdan bu yana işlemci kullanımı (yüzde).
pub fn islemci() -> u8 {
    thread_local! { static SON: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) }; }
    let (mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { let _ = GetSystemTimes(Some(&mut b), Some(&mut k), Some(&mut u)); }
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let (bos, top) = (t(b), t(k) + t(u)); // çekirdek süresi boştakini içerir
    let (b0, t0) = SON.replace((bos, top));
    if top <= t0 { 0 } else { (100.0 - 100.0 * (bos - b0) as f64 / (top - t0) as f64).round().clamp(0.0, 100.0) as u8 }
}
/// En çok tüketen beş program: (ad, "%12,3" / "1,2 GB"). `islemci`: işlemciye göre, değilse belleğe göre.
pub fn en_cok(_islemci: bool, f: impl FnOnce(Vec<(String, String)>) + Send + 'static) { crate::cekirdek::ui(move || f(Vec::new())) }
#[cfg(test)]
mod sinama { #[test] fn olcumler() { let (y, k, t) = super::bellek(); assert!((1..=100).contains(&y) && k > 0.0 && k < t); super::islemci(); std::thread::sleep(std::time::Duration::from_millis(60)); assert!(super::islemci() <= 100); let _ = super::pil(); } }
