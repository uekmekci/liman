//! Windows ile birlikte başlama (zamanlanmış görev; olmazsa Run kaydı) ve "Gezgin yerine aç" kaydı.
//! İSKELET: imzalar sözleşmedir.
use crate::cekirdek::ui;
/// Açılışta başlıyor mu: arka planda okunur.
pub fn oku(f: impl FnOnce(bool) + Send + 'static) { ui(move || f(false)) }
/// Aç / kapat; sonuçta geçerli durum döner.
pub fn kur(_ac: bool, f: impl FnOnce(bool) + Send + 'static) { ui(move || f(false)) }
/// Exe taşındıysa kaydı düzeltir (açılışta, düşük öncelikte).
pub fn onar() {}
/// Klasörler Windows Gezgini yerine Dosyalar ile açılsın mı.
pub fn gezgin_oku(f: impl FnOnce(bool) + Send + 'static) { ui(move || f(false)) }
pub fn gezgin_kur(_ac: bool, f: impl FnOnce(bool) + Send + 'static) { ui(move || f(false)) }
