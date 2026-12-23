//! Duvar kâğıdı: baskın renk, bulanık küçük kopya, bir bölgenin parlaklığı. Arka planda okunur, değişince yenilenir.
//! İSKELET: imzalar sözleşmedir.
use crate::cekirdek::*;
use std::sync::Arc;
#[derive(Clone, Debug)]
pub struct Duvar { /** baskın renk */ pub renk: Renk, /** ekranı dolduran, bulanıklaştırılmış küçük kopya (kısa kenarı ~128 px) */ pub bulanik: Resim, /** ekranla aynı orandaki küçük, keskin kopya: `parlaklik` buradan okur */ pub kucuk: Resim }
impl Duvar {
    /// Ekranın [0,1] oranlı bölgesinin ortalama parlaklığı (0-1) ve sapması: üstüne koyu mu açık mı yazılacağı.
    pub fn parlaklik(&self, _k: Kutu) -> (f32, f32) { (0.3, 0.1) }
}
/// Birincil ekranın duvar kâğıdı; ilk hali ve her değişiklik arayüz iş parçacığında.
pub fn izle(_f: impl Fn(Arc<Duvar>) + Send + Sync + 'static) {}
