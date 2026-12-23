//! Masaüstü araçları: ufuk saati, hava kartı, 14 günlük tahmin, çalan parça barı.
//! İSKELET: `kur` ve `durum` sözleşmedir.
use crate::sistem::pencereler::Masa;
/// Pencereleri kurar ve gösterir; ayarları ve duvar kâğıdını kendisi izler.
pub fn kur() {}
/// Pencere durumu değişti: Win+D'de öne gel, örtülünce canlandırmayı durdur, tam ekranda gizlen.
pub fn durum(_m: &Masa) {}
