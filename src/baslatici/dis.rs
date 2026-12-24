//! Başlatıcının dış dünyayla tek dikişi: gerçek bilgisayar ya da sınamanın örnek verisi.
use super::{dizin, dosyalar::{self, Dosya, Yanit}, esle::Sorgu};
use crate::{cekirdek::*, hesap, sistem::{calistir::{self, Arac, Guc}, konak::{self, Uygulama}}};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, Mutex}};

pub type Yaniti = Arc<dyn Fn(Yanit) + Send + Sync>;
pub trait Dis {
    fn uygulamalar(&self, f: Box<dyn Fn(Arc<Vec<Uygulama>>) + Send + Sync>);
    fn simge_hazir(&self, yol: &str) -> Option<Resim>;
    fn simge(&self, yol: &str, f: Box<dyn FnOnce(Option<Resim>) + Send>);
    /// Panel açıldı: uygulama listesini tazele.
    fn tazele(&self);
    /// Yazılmaya başlandı: dosya adlarını tazele; yenisi geldikçe `f`.
    fn adlari_tazele(&self, f: Box<dyn Fn() + Send + Sync>);
    fn son_dosyalar(&self, f: Box<dyn FnOnce(Vec<Dosya>) + Send>);
    fn dosya_ara(&self, yazi: &str, f: Yaniti);
    /// Yalnız kendi ad listemizde (tarama bitince yeniden).
    fn adlarda_ara(&self, yazi: &str, f: Yaniti);
    fn hesapla(&self, ifade: &str) -> Option<String>;
    fn ac(&self, yol: &str, f: Box<dyn FnOnce(bool) + Send>);
    fn yonetici(&self, yol: &str);
    fn klasorde(&self, yol: &str);
    fn guc(&self, g: Guc);
    fn kullanici(&self) -> String;
}
pub struct Gercek;
impl Dis for Gercek {
    fn uygulamalar(&self, f: Box<dyn Fn(Arc<Vec<Uygulama>>) + Send + Sync>) { konak::uygulamalari_izle(f) }
    fn simge_hazir(&self, yol: &str) -> Option<Resim> { konak::simge_hazir(yol, 96) }
    fn simge(&self, yol: &str, f: Box<dyn FnOnce(Option<Resim>) + Send>) { konak::simge(yol, 96, f) }
    fn tazele(&self) { konak::uygulamalari_tazele() }
    fn adlari_tazele(&self, f: Box<dyn Fn() + Send + Sync>) { dosyalar::tazele(move || f()) }
    fn son_dosyalar(&self, f: Box<dyn FnOnce(Vec<Dosya>) + Send>) { is_sonra(|| dosyalar::son_dosyalar_esz(4), f) }
    fn dosya_ara(&self, yazi: &str, f: Yaniti) {
        dizin::vazgec();
        if let Some((klasor, son)) = dosyalar::yol_mu(yazi) { return is_yolda(&PathBuf::from(&klasor), move || f(Yanit { l: dosyalar::yolda_esz(&klasor, &son), bitti: true, dizin_yok: false })) }
        let (y, g) = (yazi.to_string(), f.clone());
        is(move || g(Yanit { l: dosyalar::komut_esz(&y).into_iter().collect(), ..Default::default() }));
        let s = Sorgu::yeni(yazi);
        // iki harfte dizine sorulmaz; son yanıt kendi listemizinkidir
        let kisa = s.boy() < 3;
        if !kisa { let f = f.clone(); dizin::ara(yazi, move |y| f(y)) }
        is(move || f(Yanit { l: dosyalar::ara_esz(&s), bitti: kisa && !dosyalar::ilk_tarama(), dizin_yok: false }))
    }
    fn adlarda_ara(&self, yazi: &str, f: Yaniti) { let s = Sorgu::yeni(yazi); is(move || f(Yanit { l: dosyalar::ara_esz(&s), bitti: s.boy() < 3 && !dosyalar::ilk_tarama(), dizin_yok: false })) }
    fn hesapla(&self, ifade: &str) -> Option<String> { hesap::motor::hesapla(ifade) }
    fn ac(&self, yol: &str, f: Box<dyn FnOnce(bool) + Send>) { calistir::ac(yol, f) }
    fn yonetici(&self, yol: &str) { calistir::yonetici(yol) }
    fn klasorde(&self, yol: &str) { calistir::arac(Arac::Dosyalar(PathBuf::from(yol).parent().map(Into::into))) }
    fn guc(&self, g: Guc) { calistir::guc(g) }
    fn kullanici(&self) -> String { std::env::var("USERNAME").unwrap_or_default() }
}

static BEKLEYEN: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());
static SIRA: Mutex<()> = Mutex::new(());
/// Ayar dosyasını arka planda yazar; art arda gelenlerden sonuncusu kazanır, iki yazma birbirine karışmaz.
pub fn kaydet(ad: &'static str, m: String) {
    kilit(&BEKLEYEN).insert(ad, m);
    is(move || { let _g = kilit(&SIRA); let m = kilit(&BEKLEYEN).remove(ad); if let Some(m) = m { if !ayar::yaz(ad, &m) { ayar::kaydet_satir("hata.txt", &format!("{ad} yazılamadı")) } } })
}
/// Bekleyen yazma kalmadı mı?
#[cfg(test)] pub fn yazildi() -> bool { kilit(&BEKLEYEN).is_empty() && SIRA.try_lock().is_ok() }
