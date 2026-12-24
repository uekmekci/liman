//! Gezginin işleri: kopyala / taşı / sil / adlandır, geri al, zip, arama, pano, sürükle-bırak, FTP, ağ.
//! İmzalar arayüzle (dosya/) sözleşmedir. Hepsi hemen döner; `Bildir` ve sonuçlar arayüz iş parçacığında çağrılır.
use super::depo::*;
use crate::cekirdek::*;
use std::sync::Arc;
mod ortak; mod kopya; mod kutu; mod geri; mod ftp; mod deflate; mod zip_is; mod arama; mod pano; mod tls; mod ftp_is; mod ag;
#[cfg(test)] mod sinama; #[cfg(test)] mod ftp_sinama;
use ortak::*;
pub use ortak::son_hatalar;
pub use kopya::toplu_ad;

#[derive(Clone, Debug, PartialEq)]
pub enum IsDurum { Suruyor(Ilerleme), Bitti(Sonuc) }
pub type Bildir = Arc<dyn Fn(IsDurum) + Send + Sync>;
fn yok(b: Bildir) -> Iptal { ui(move || b(IsDurum::Bitti(Sonuc { tamam: false, ileti: "Henüz hazır değil".into(), yeni: vec![] }))); Iptal::default() }

/// Kopyala / taşı: uçlardan biri sunucudaysa FTP, değilse dosya sistemi.
fn aktar_is(i: &Is, kaynaklar: &[String], hedef: &str, tasi: bool) -> Sonuc { if kaynaklar.is_empty() { return olmadi("Seçili öğe yok") } if ftp::ftp_mu(hedef) || ftp::ftp_mu(&kaynaklar[0]) { ftp_is::aktar(i, kaynaklar, hedef, tasi) } else { kopya::kopyala_is(i, kaynaklar, hedef, tasi) } }

/// Aynı adlı öğe varsa ne yapılacağı arayüzde sorulur (`Cakisma`), iş yanıtı bekler.
#[derive(Clone, Debug)]
pub struct Cakisma { pub kaynak: Oge, pub hedef: Oge, /** sırada kaç çakışma daha var (biliniyorsa) */ pub kalan: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CakismaYanit { UzerineYaz, Atla, IkisiniDeTut, Vazgec }
/// Arayüz kendi sorusunu buraya kaydeder: `yanitla(yanıt, hepsine_uygula)`.
pub type CakismaSor = Arc<dyn Fn(Cakisma, Box<dyn FnOnce(CakismaYanit, bool) + Send>) + Send + Sync>;
pub fn cakisma_soran(f: CakismaSor) { kopya::soran(f) }

pub fn kopyala(kaynaklar: Vec<String>, hedef: String, tasi: bool, b: Bildir) -> Iptal { yurut(b, move |i| aktar_is(i, &kaynaklar, &hedef, tasi)) }
/// Geri dönüşüm kutusuna; `kalici` ise tamamen (arayüz önceden sorar).
pub fn sil(yollar: Vec<String>, kalici: bool, b: Bildir) -> Iptal { yurut(b, move |i| if kalici && yollar.first().is_some_and(|y| ftp::ftp_mu(y)) { ftp_is::sil(i, &yollar) } else { kopya::sil_is(i, &yollar, kalici) }) }
pub fn adlandir(yol: String, yeni_ad: String, b: Bildir) -> Iptal { toplu_adlandir(vec![(yol, yeni_ad)], b) }
/// (eski yol, yeni ad) çiftleri; tek geri alma adımı.
pub fn toplu_adlandir(l: Vec<(String, String)>, b: Bildir) -> Iptal { yurut(b, move |i| if l.first().is_some_and(|x| ftp::ftp_mu(&x.0)) { ftp_is::adlandir(i, &l) } else { kopya::adlandir_is(l) }) }
pub fn klasor_yap(ust: String, ad: String, b: Bildir) -> Iptal { yurut(b, move |i| if ftp::ftp_mu(&ust) { ftp_is::klasor_yap(i, &ust, &ad) } else { kopya::yeni_is(&ust, &ad, true) }) }
pub fn dosya_yap(ust: String, ad: String, b: Bildir) -> Iptal { yurut(b, move |_| if ftp::ftp_mu(&ust) { olmadi("Sunucuda boş dosya oluşturulmuyor; bilgisayarında oluşturup yükle") } else { kopya::yeni_is(&ust, &ad, false) }) }
/// Kısayol (.lnk) oluşturur.
pub fn kisayol_yap(hedef: String, klasor: String, b: Bildir) -> Iptal { yurut(b, move |_| kopya::kisayol_is(&hedef, &klasor)) }
/// `hedef_zip` boşsa ilk öğenin yanında, onun adıyla; o ad doluysa ` (2)`.
pub fn zip(yollar: Vec<String>, hedef_zip: String, b: Bildir) -> Iptal { yurut(b, move |i| zip_is::yap_is(i, &yollar, &hedef_zip)) }
/// `hedef`: oluşturulacak yeni klasör (boşsa zip'in yanında, onun adıyla); o ad doluysa ` (2)`.
pub fn zip_ac(zip: String, hedef: String, b: Bildir) -> Iptal { yurut(b, move |i| zip_is::ac_is(i, &zip, &hedef)) }

/// Geri alınacak / yinelenecek işin adı ("3 öğeyi taşı"); yoksa None.
pub fn geri_adi() -> Option<String> { geri::geri_adi() }
pub fn yinele_adi() -> Option<String> { geri::yinele_adi() }
pub fn geri_al(b: Bildir) -> Iptal { yurut(b, |i| geri::uygula(i, true)) }
pub fn yinele(b: Bildir) -> Iptal { yurut(b, |i| geri::uygula(i, false)) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arama { pub metin: String, /** dosyaların içinde de ara */ pub icerik: bool, pub gizli: bool }
/// Alt klasörlerde arar; sonuçlar parça parça.
pub fn ara(kok: String, a: Arama, iptal: Iptal, f: Arc<dyn Fn(Parca) + Send + Sync>) { arama::ara(kok, a, iptal, f) }
/// Satırın "Tür" sütununda gösterilecek ek bilgi: içerik aramasında bulunan satır ("12: …"), ağ listesinde yerin türü.
pub fn ek_bilgi(yol: &str) -> Option<String> { arama::satir(yol) }
/// Süren içerik aramasında bakılan dosya sayısı.
pub fn ara_taranan() -> usize { arama::taranan() }

/// Yerel olmayan yerlerin listesi: `ftp://…`, `wbd:ag`, `\\bilgisayar` (paylaşımlar).
pub fn uzak_listele(yol: String, iptal: Iptal, f: Arc<dyn Fn(Parca) + Send + Sync>) { ag::uzak_listele(yol, iptal, f) }
/// Uzaktaki dosyayı geçici klasöre indirir (açmak, önizlemek için); sonuçta `yeni[0]` yerel yol.
pub fn uzak_indir(yol: String, b: Bildir) -> Iptal { yurut(b, move |i| ftp_is::gecici_indir(i, &yol)) }
/// Yan paneldeki ağ yerleri: (ad, yol, ayrıntı).
pub fn ag_yerleri(f: impl FnOnce(Vec<(String, String, String)>) + Send + 'static) { ui(move || f(Vec::new())) }
/// FTP oturumu ister: arayüz kullanıcı adı / parola sorar. (sunucu, önceki hata) → yanıt(None: vazgeç)
pub struct FtpGiris { pub kullanici: String, pub parola: String, pub hatirla: bool }
pub type GirisSor = Arc<dyn Fn(String, Option<String>, Box<dyn FnOnce(Option<FtpGiris>) + Send>) + Send + Sync>;
pub fn giris_soran(f: GirisSor) { ftp_is::soran(f) }
pub fn surucu_bagla(_yol: String, b: Bildir) -> Iptal { yok(b) }
pub fn surucu_kes(_yol: String, b: Bildir) -> Iptal { yok(b) }

/// Dosyaları panoya koyar (Windows Gezgini ile ortak).
pub fn pano_koy(yollar: Vec<String>, kes: bool) { pano::koy(yollar, kes) }
/// Panoda dosya var mı (beklemez).
pub fn pano_var() -> bool { pano::var_mi() }
/// Panodakileri hedefe yapıştırır (kesilmişse taşır).
pub fn yapistir(hedef: String, b: Bildir) -> Iptal { yurut(b, move |i| pano::yapistir_is(i, &hedef)) }

/// Dosyaları pencereden dışarı sürüklemeye başlar (kendi döngüsü var: `kipli` içinde çağrılır).
pub fn surukle(p: &Pencere, yollar: Vec<String>) { pano::surukle(p, yollar) }
#[derive(Clone, Debug)]
pub enum BirakOlay { /** imleç üzerinde (DIP); dönen: buraya bırakılabilir hedef klasör */ Uzerinde(f32, f32), Ayrildi, /** bırakıldı: yollar, taşı mı, yer */ Birakildi(Vec<String>, bool, f32, f32) }
/// Pencereyi bırakma hedefi yapar. `hedef(x, y)`: o noktadaki hedef klasör (yoksa bırakılamaz).
pub fn birakma_kur(p: &Pencere, hedef: impl Fn(BirakOlay) -> Option<String> + 'static) { pano::birakma_kur(p, hedef) }
/// Bırakılan sanal dosyalar (posta eki) alınırken ilerleme ve hata buraya gelir; dosyalar gelince `Birakildi` olur.
pub fn birakma_bildir(b: Bildir) { pano::bildiren(b) }
