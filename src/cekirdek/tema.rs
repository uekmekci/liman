//! Renk düzeni. Değerler kopyalanır; tema değişince `kur` + `hepsini_yenile`.
use super::tur::*;
use std::cell::Cell;

#[derive(Clone, Copy, Debug)]
pub struct Tema {
    /// Panel gövdesi (neredeyse opak), kart, üzerine gelince, seçili.
    pub panel: Renk, pub kart: Renk, pub uzeri: Renk, pub secili: Renk,
    pub cizgi: Renk, pub yazi: Renk, pub soluk: Renk, pub vurgu: Renk, pub uyari: Renk,
}
impl Tema {
    /// Vurgu rengiyle dolu yüzeyin üstündeki yazı.
    pub const VURGU_YAZI: Renk = Renk::h(0x14110E);
    pub const fn koyu() -> Tema {
        Tema { panel: Renk::h(0x232734), kart: Renk { a: 0.055, ..Renk::BEYAZ }, uzeri: Renk { a: 0.09, ..Renk::BEYAZ }, secili: Renk { a: 0.14, ..Renk::BEYAZ }, cizgi: Renk { a: 0.10, ..Renk::BEYAZ }, yazi: Renk { a: 0.94, ..Renk::BEYAZ }, soluk: Renk { a: 0.74, ..Renk::BEYAZ }, vurgu: Renk::h(0xFFB86B), uyari: Renk::h(0xF2777A) }
    }
}
thread_local! { static T: Cell<Tema> = const { Cell::new(Tema::koyu()) }; }
pub fn t() -> Tema { T.get() }
pub fn kur(t: Tema) { T.set(t); super::pencere::hepsini_yenile() }
