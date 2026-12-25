//! Win Bar Desktop: tek exe, birkaç süreç. Kabuk (bar, masaüstü) hep açıktır; dosya gezgini, hesap makinesi ve ekran görüntüsü kendi
//! süreçlerinde çalışır; kabuk eklentilerini yükleyen işler yardımcı süreçtedir. Biri takılırsa öbürleri etkilenmez.
#![windows_subsystem = "windows"]
#![allow(non_upper_case_globals)] // Windows sabitlerinin adları (UIA_…TypeId) örüntülerde böyle geçer
#[cfg(test)] mod tanitim;
mod ayar_pencere; mod ayarlar; mod bar; mod baslatici; mod cekirdek; mod denetim; mod dosya; mod gok; mod hesap; mod kabuk; mod klasor; mod masaustu; mod sistem; mod tani; mod yakala;
use std::path::PathBuf;

/// Görev çubuğunda ve bildirimlerde her aracımız kendi adıyla dursun.
fn kimlik(ad: &str) { unsafe { let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(format!("uekmekci.WinBarDesktop{ad}"))); } }

fn main() {
    // gecikmeli yüklenenler de yalnız System32'den (konak hariç: eklentiler kendi klasörünü ister)
    let a: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect(); // bozuk UTF-16 adlı klasör: args() çökerdi
    let konak = a.iter().any(|x| x == "--konak");
    if !konak { unsafe { let _ = windows::Win32::System::LibraryLoader::SetDefaultDllDirectories(windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32); } }
    let bulundugu = std::env::current_dir().unwrap_or_default();
    // çalışma klasörümüz bir USB'yi ya da klasörü tutmasın
    if let Some(w) = std::env::var_os("SystemRoot") { let _ = std::env::set_current_dir(w); }
    let var = |s: &str| a.iter().position(|x| x == s);
    let deger = |s: &str| var(s).and_then(|i| a.get(i + 1)).filter(|v| !v.starts_with("--")).cloned();
    if var("--geri").is_some() { sistem::cubuk::geri_yukle_esz(); return }
    if var("--kaldir").is_some() { return kabuk::kaldir() }
    if var("--acilis").is_some() { return println!("{}", sistem::acilis::onar_esz()) }
    if let Some(g) = deger("--gezgin") { return println!("{}", if sistem::acilis::gezgin_kur_esz(g == "1") { "açık" } else { "kapalı" }) }
    // inen yeni sürümün bu bilgisayarda gerçekten açılıp çizebildiğini eski sürüm böyle anlar
    if var("--surum").is_some() { if cekirdek::aygit::dene().is_ok() { println!("{}", env!("CARGO_PKG_VERSION")) } return }
    if var("--bekci").is_some() { sistem::cubuk::bekci(deger("--bekci").and_then(|p| p.parse().ok()).unwrap_or(0)) }
    if var("--konak").is_some() { sistem::konak::calistir() }
    if var("--ekran").is_some() { denetim::ekran_calistir() }
    if var("--medya").is_some() { sistem::medya::calistir() }
    if var("--dosya").is_some() {
        // "C:\" kaydı `C:"` olarak gelir: Windows'un tırnak kuralı
        let yol = deger("--dosya").map(|y| PathBuf::from(if y.ends_with('"') { format!("{}\\", y.trim_end_matches('"')) } else { y })).map(|y| { let s = y.to_string_lossy().into_owned(); if y.is_relative() && !s.contains("://") && !s.starts_with("wbd:") && !s.starts_with("::") { bulundugu.join(y) } else { y } }); // `::ag`, `::{…}` kabuk adlarıdır
        kimlik(".Dosyalar");
        dosya::calistir(yol)
    }
    if var("--hesap").is_some() { kimlik(".Hesap"); hesap::calistir() }
    if var("--yakala").is_some() { kimlik(".Yakala"); yakala::calistir() }
    kimlik("");
    if var("--tani").is_some() { tani::calistir() }
    kabuk::calistir(&a)
}
