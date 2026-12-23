//! Başlatıcı: arama, uygulamalar, gruplar, son dosyalar, güç menüsü. Çizgiden yükselen panelin içeriği.
//! İSKELET: `BaslaticiIcerik` ve `kur` sözleşmedir.
use crate::{bar::panel::{self, Icerik}, cekirdek::*};
pub struct BaslaticiIcerik {}
impl Icerik for BaslaticiIcerik {
    fn boyut(&self) -> (f32, f32) { (560.0, 480.0) }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) { c.yazi(k.ic(20.0), "Hazırlanıyor", yz(14.0).ustte()); }
}
/// Gizli panel penceresini kurar (açılıştan sonra, boşta); `panel::ac::<BaslaticiIcerik>` ile açılır.
pub fn kur() -> Pencere { panel::pencere(BaslaticiIcerik {}) }
