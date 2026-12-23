//! Çalan parça (Windows'un ortam denetimi). Yardımcı süreçte okunur: o kitaplık bazı sürümlerde süreci düşürüyor.
//! İSKELET: imzalar sözleşmedir.
use crate::cekirdek::Resim;
#[derive(Clone, Debug, Default)]
pub struct MedyaDurum { pub baslik: String, pub sanatci: String, pub kapak: Option<Resim>, pub caliyor: bool, pub konum: f32, pub sure: f32, /** `konum`un ölçüldüğü an (`zaman()`) */ pub an: f64 }
impl MedyaDurum { pub fn simdi(&self, z: f64) -> f32 { let k = self.konum + if self.caliyor { (z - self.an) as f32 } else { 0.0 }; if self.sure > 0.0 { k.min(self.sure) } else { k } } }
/// Değiştikçe arayüz iş parçacığında; hiçbir şey yoksa None.
pub fn izle(_f: impl Fn(Option<MedyaDurum>) + Send + Sync + 'static) {}
/// -1 önceki, 0 oynat / duraklat, 1 sonraki.
pub fn komut(_k: i8) {}
/// Parçanın saniyesine git.
pub fn git(_sn: f32) {}
/// `--medya`: yardımcı süreç.
pub fn calistir() -> ! { crate::cekirdek::dongu::bitir(0) }
