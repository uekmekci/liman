//! Denetim merkezi: ses, parlaklık, Wi-Fi, Bluetooth, medya, kısayollar. Çizgiden yükselen panelin içeriği.
//! Arayüz (`gorunum`, `sayfa`, `cizgi`) aygıtlarla yalnız `durum` üzerinden konuşur; her aygıtın kendi uzun ömürlü işçisi vardır (`isci`).
use crate::{bar::panel, cekirdek::Pencere};
mod cizgi; mod durum; mod gorunum; mod isci; mod sayfa; mod yan;
mod ag; mod ekran; mod guc; mod mavi; mod parlaklik; mod radyo; mod ses;
#[cfg(test)] mod sinama;
pub use durum::ozet_izle;
/// `--ekran`: harici ekranlarla konuşan yardımcı süreç.
pub use ekran::calistir as ekran_calistir;
pub use gorunum::DenetimIcerik;
/// Gizli panel penceresini kurar (açılıştan sonra, boşta); `panel::ac::<DenetimIcerik>` ile açılır.
pub fn kur() -> Pencere { durum::kur(); isci::isin(); panel::pencere(DenetimIcerik::yeni()) }
