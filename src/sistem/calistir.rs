//! Program, dosya ve kendi araçlarımızı açma; son komut; güç işlemleri.
//! İSKELET: imzalar sözleşmedir.
use std::path::PathBuf;
/// Ayrı süreçte çalışan araçlarımız.
#[derive(Clone, Debug, PartialEq)]
pub enum Arac { Dosyalar(Option<PathBuf>), Hesap, Yakala }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guc { Kilitle, Uyku, Kapat, Yeniden, OturumKapat }
/// Program, kısayol, `shell:…`, dosya, klasör ya da `wbd:` kısayolu açar; "son komut" olarak yazar. Sonuç: açılabildi mi.
pub fn ac(_yol: &str, f: impl FnOnce(bool) + Send + 'static) { crate::cekirdek::ui(move || f(true)) }
/// Uygulamanın yeni bir penceresini açar (zaten açıksa da).
pub fn yeni_pencere(yol: &str) { ac(yol, |_| {}) }
/// Yönetici olarak.
pub fn yonetici(_yol: &str) {}
/// En son açılanı yeniden çalıştırır (yeniden başlatmada unutulmaz).
pub fn tekrarla() {}
pub fn arac(_a: Arac) {}
pub fn guc(_g: Guc) {}
