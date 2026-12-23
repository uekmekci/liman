//! Yardımcı süreç ("konak"): üçüncü taraf kabuk eklentilerini yükleyebilen her iş orada yapılır. Takılırsa öldürülür, kabuk etkilenmez.
//! İSKELET: imzalar sözleşmedir; gövdeler geçici (aynı süreçte, arka planda).
use super::simge_cikar;
use crate::cekirdek::*;
use std::{path::PathBuf, sync::Arc};

/// Simge (piksel boyutunda). Bellekten, diskteki önbellekten ya da konaktan; sonuç arayüz iş parçacığında. Aynı istek birleşir.
pub fn simge(yol: &str, piksel: u32, f: impl FnOnce(Option<Resim>) + Send + 'static) { let y = yol.to_string(); is_sonra(move || simge_cikar::cikar(&y, piksel as i32, false), f) }
/// Bellekte hazırsa hemen verir (ilk karede yer tutucu görünmesin).
pub fn simge_hazir(_yol: &str, _piksel: u32) -> Option<Resim> { None }
/// Dosyanın küçük resmi (resim, video, PDF…); yoksa None.
pub fn kucuk_resim(yol: &str, piksel: u32, f: impl FnOnce(Option<Resim>) + Send + 'static) { let y = yol.to_string(); is_sonra(move || simge_cikar::cikar(&y, piksel as i32, true), f) }

/// Yüklü bir uygulama ("Tüm uygulamalar").
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Uygulama { pub ad: String, /** `shell:AppsFolder\…` */ pub yol: String, /** programın tam yolu, biliniyorsa */ pub exe: String }
/// Yüklü uygulamaları izler: son bilinen liste hemen, sonra her değişiklikte (kurma / kaldırma) yenisi.
pub fn uygulamalari_izle(f: impl Fn(Arc<Vec<Uygulama>>) + Send + Sync + 'static) { ui(move || f(Arc::new(Vec::new()))) }

/// Bir kısayolun / uygulama kimliğinin çözümü.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cozum { pub exe: String, /** AppUserModelID */ pub kimlik: String, /** dosyanın görünen adı (FileDescription) */ pub ad: String }
/// .lnk, `shell:AppsFolder\…` ya da exe yolunu çözer.
pub fn coz(yol: &str, f: impl FnOnce(Cozum) + Send + 'static) { let y = yol.to_string(); ui(move || f(Cozum { exe: y, ..Default::default() })) }

/// Kabuk sağ tık menüsünün bir öğesi.
#[derive(Clone, Debug, Default)]
pub struct MenuOge { pub ad: String, pub simge: Option<Resim>, pub komut: u32, pub etkin: bool, pub isaretli: bool, pub ayrac: bool, pub alt: Vec<MenuOge> }
/// Dosyaların kabuk menüsünü (WinRAR, antivirüs, Gönder…) yükler. Dönen numara `menu_calistir` ister. Zaman aşımında boş liste.
pub fn kabuk_menusu(_yollar: Vec<PathBuf>, f: impl FnOnce(u64, Vec<MenuOge>) + Send + 'static) { ui(move || f(0, Vec::new())) }
pub fn menu_calistir(_menu: u64, _komut: u32) {}

/// `--konak`: yardımcı sürecin kendisi.
pub fn calistir() -> ! { dongu::bitir(0) }
