//! Denetim merkezi: ses, parlaklık, Wi-Fi, Bluetooth, medya, kısayollar. Çizgiden yükselen panelin içeriği.
//! İSKELET: `DenetimIcerik` ve `kur` sözleşmedir.
use crate::{bar::panel::{self, Icerik}, cekirdek::*};
pub struct DenetimIcerik {}
impl Icerik for DenetimIcerik {
    fn boyut(&self) -> (f32, f32) { (560.0, 480.0) }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) { c.yazi(k.ic(20.0), "Hazırlanıyor", yz(14.0).ustte()); }
}
/// Gizli panel penceresini kurar (açılıştan sonra, boşta); `panel::ac::<DenetimIcerik>` ile açılır.
pub fn kur() -> Pencere { panel::pencere(DenetimIcerik {}) }
/// Bardaki iki simge (ağ, ses) değiştikçe arayüz iş parçacığında çağrılır.
pub fn ozet_izle(_f: impl Fn(Simge, Simge) + 'static) {}
