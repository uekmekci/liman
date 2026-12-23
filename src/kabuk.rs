//! Kabuk süreci: bar, başlatıcı, denetim merkezi ve masaüstü araçlarını birbirine bağlar. Modüller birbirini tanımaz, buradan `komut` verir.
use crate::{bar::model::Uyg, cekirdek::*};
use std::cell::RefCell;

/// Modüllerin kabuktan istedikleri.
#[derive(Clone, Debug, PartialEq)]
pub enum Komut {
    /// Ayarlar penceresini aç / öne getir.
    Ayarlar,
    /// Bara sabitle; sabitliyse kaldır.
    SabitDegis(Uyg),
    /// Bir panelden bara sürükleniyor (imlecin ekran pikseli) / bırakıldı / vazgeçildi.
    Surukle(Uyg, (i32, i32)), SurukleBirak, SurukleIptal,
    /// Açık paneli (başlatıcı, denetim merkezi…) kapat.
    PanelKapat,
    GorevCubugu(bool),
    /// Programdan çık (görev çubuğu geri gelir).
    Cik,
}
type Isleyen = Box<dyn FnMut(Komut)>;
thread_local! {
    static ISLEYEN: RefCell<Option<Isleyen>> = const { RefCell::new(None) };
    static SABIT: RefCell<Vec<Uyg>> = const { RefCell::new(Vec::new()) };
}
/// Komut verir; şu anki olay bittikten sonra işlenir.
pub fn komut(k: Komut) { birazdan(move || { let f = ISLEYEN.with(|i| i.borrow_mut().take()); if let Some(mut f) = f { f(k); ISLEYEN.with(|i| { i.borrow_mut().get_or_insert(f); }) } }) }
/// Komutları işleyecek olan (kabuk; sınamada sınamanın kendisi).
pub fn isleyen(f: impl FnMut(Komut) + 'static) { ISLEYEN.with(|i| *i.borrow_mut() = Some(Box::new(f))) }
/// Bara sabitlenenler (klasörler içindekilerle).
pub fn sabitler() -> Vec<Uyg> { SABIT.with(|s| s.borrow().clone()) }
pub fn sabit_kur(l: Vec<Uyg>) { SABIT.with(|s| *s.borrow_mut() = l) }
pub fn sabitli(u: &Uyg) -> bool { SABIT.with(|s| crate::bar::model::sabitli(&s.borrow(), u)) }
