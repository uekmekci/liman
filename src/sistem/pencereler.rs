//! Açık pencereler, ön pencere, tam ekran durumu. Olayla güdülür, yoklama yok.
//! İSKELET: imzalar sözleşmedir.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PencereBilgi { pub h: isize, pub pid: u32, pub exe: String, /** AppUserModelID; bilinmiyorsa boş */ pub kimlik: String, pub baslik: String, pub kucuk: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OnDurum { #[default] Masaustu, Normal, Kapli, TamEkran }
/// Barın ekranının o anki hali.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Masa { /** Z sırasıyla (en son kullanılan önce) */ pub pencereler: Vec<PencereBilgi>, pub on: isize, pub durum: OnDurum, /** Win+D: masaüstü gösteriliyor */ pub masaustu: bool, /** dikkat isteyen pencereler */ pub dikkat: Vec<isize> }
/// Değiştikçe arayüz iş parçacığında çağrılır; ilk hali hemen.
pub fn izle(_f: impl Fn(Masa) + Send + Sync + 'static) {}
/// Pencereyi öne getirir (simge durumundaysa geri açar). Yanıt vermeyen programda bile bekletmez.
pub fn one_getir(_h: isize, _pid: u32) {}
pub fn kucult(_h: isize, _pid: u32) {}
/// Kapanmasını ister (WM_CLOSE); zorlamaz.
pub fn kapat(_h: isize, _pid: u32) {}
