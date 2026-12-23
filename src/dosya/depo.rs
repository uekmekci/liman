//! Gezginin iki yarısı arasındaki sözleşme: arayüz (liste, sekmeler, önizleme) ve işler (kopyala, taşı, sil, geri al, zip, arama, FTP, ağ).
//! Bütün işlevler hemen döner; sonuçlar arayüz iş parçacığında gelir. Yollar metindir: `C:\…`, `\\bilgisayar\pay`, `ftp://sunucu/…`, `wbd:pc`, `wbd:ag`.
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};

/// Listedeki bir dosya ya da klasör.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Oge { pub ad: String, /** tam yol */ pub yol: String, pub klasor: bool, pub boyut: u64, /** FILETIME (UTC), 0 bilinmiyor */ pub tarih: i64, /** FILE_ATTRIBUTE_* */ pub oznitelik: u32 }
/// Paylaşılan iptal bayrağı.
#[derive(Clone, Default)]
pub struct Iptal(Arc<AtomicBool>);
impl Iptal { pub fn et(&self) { self.0.store(true, Relaxed) } pub fn edildi(&self) -> bool { self.0.load(Relaxed) } }

/// Listeleme sonucu parça parça gelir: ilk satırlar klasör bitmeden görünür.
#[derive(Clone, Debug)]
pub enum Parca { Ogeler(Vec<Oge>), Bitti, /** kullanıcıya gösterilecek Türkçe ileti */ Hata(String) }

/// Süren bir işin durumu (kopyalama, zip, aktarma).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ilerleme { pub ne: String, /** 0-1; bilinmiyorsa < 0 */ pub oran: f32, pub ayrinti: String }
/// Biten işin sonucu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sonuc { pub tamam: bool, /** durum çubuğunda gösterilecek ileti */ pub ileti: String, /** oluşan / taşınan öğeler: listede seçilir */ pub yeni: Vec<String> }
