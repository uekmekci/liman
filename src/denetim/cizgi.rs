//! Çizgiler: denetim merkezinde kutu yoktur, her şey bir çizginin üstünde durur ve her çizginin bir işi vardır. Kabaran çizgi
//! ayarlanır (bardaki dalganın küçüğü; tepesi değerin yeridir), düz çizgi yalnız gösterir, üzerinde ışık duran çizgi bekletir.
use crate::{bar::gorunum::isik_huzmesi, cekirdek::*, gok};

/// Kabarmanın yarı eni: değer çizginin iki ucunda bu kadar içeride başlar ve biter.
pub const YARI: f32 = 15.0;
const KALIN: f32 = 2.0;

/// Kaydırıcının bu karedeki hali.
#[derive(Clone, Copy, Default)]
pub struct Kaydir { pub etki: Etki, pub degisti: bool, pub tutuluyor: bool }

/// Çizginin değere kadar dolu, sonrası sönük hali.
pub fn olcek(c: &Ciz, x: f32, y: f32, w: f32, v: f32, dolu: Renk) {
    let y = c.px(y - KALIN / 2.0);
    let d = c.px(w * v.clamp(0.0, 1.0));
    c.dolgu(kutu(x, y, w, KALIN), KALIN / 2.0, Renk::BEYAZ.alfa(0.17));
    if d > 0.5 { c.dolgu(kutu(x, y, d, KALIN), KALIN / 2.0, dolu) }
}
/// Sessizdeki kaydırıcının rengi (opak: kabarma çizginin üstüne binince koyulaşmaz).
pub fn sonuk() -> Renk { t().panel.karis(Renk::BEYAZ, 0.45) }
/// Her görünüm karesinin başında: bekleyişler aralıksız çizilip çizilmediklerini bununla anlar.
pub fn kare(c: &mut Ciz) { *c.gi.hafiza::<u64>(kimlik("denetim-kare")) += 1 }
/// Bir bekleyişin başından beri geçen saniye. Araya bu bekleyişin çizilmediği bir kare girdiyse bekleyiş yenidir
/// (son çizimin anına bakılmaz: duran pencere saniyelerce kare çizmez).
pub fn bekleyis(c: &mut Ciz, id: u64) -> f64 {
    let (z, k) = (c.zaman, *c.gi.hafiza::<u64>(kimlik("denetim-kare")));
    let b = c.gi.hafiza::<(f64, u64)>(id);
    if b.1 + 1 < k || b.1 == 0 { b.0 = z }
    b.1 = k;
    z - b.0
}
/// Bekleme: ışık çizgiye soldan bir kez girer, ortasında durur. Bekleyiş sürdükçe kare çizilmez: bitmeyen canlandırma zayıf
/// bilgisayarda işlemciyi tam da iş sürerken yer.
pub fn kosan_isik(c: &mut Ciz, id: u64, x: f32, y: f32, w: f32) {
    olcek(c, x, y, w, 0.0, Renk::YOK);
    let yr = 54.0;
    let s = if c.gi.sakin { 1.0 } else { (bekleyis(c, id) / 0.7).min(1.0) as f32 };
    if s < 1.0 { c.surdur() }
    let m = x - yr + (w / 2.0 + yr) * (1.0 - (1.0 - s).powi(3));
    c.icinde(kutu(x, y - 4.0, w, 8.0), |c| isik_huzmesi(c, n(m - yr, y), n(m + yr, y), n(m, y), yr, &gok::simdi()));
}
/// Ayarlanan çizgi. `k`: dokunma alanı, çizgi `y`dedir. `duz`: üzerine gelinmedikçe kabarmaz (parça süresi). Değer 0-1.
pub fn kaydirici(c: &mut Ciz, id: u64, k: Kutu, y: f32, ad: &str, deger: &mut f32, dolu: Renk, duz: bool) -> Kaydir {
    let e = c.bolge_ayrinti(id, k, Imlec::El, true, ad, Rol::Kaydirici);
    let eski = *deger;
    let tutuluyor = e.basti || e.basili || e.surukle.is_some();
    if tutuluyor { if let Some(f) = c.fare() { *deger = ((f.x - k.x - YARI) / (k.w - 2.0 * YARI)).clamp(0.0, 1.0) } }
    // elle sürüklenirken imlecin tam altında; dışarıdan değişince yaylanarak
    let v = if tutuluyor { c.gi.yay_kur(kimlik((id, "v")), *deger); *deger } else { c.yaylan(kimlik((id, "v")), *deger, 700.0).clamp(0.0, 1.0) };
    let h = c.yaylan(kimlik((id, "h")), if tutuluyor { 11.0 } else if e.uzerinde || e.halka { 9.5 } else if duz { 0.0 } else { 7.5 }, 520.0).max(0.0);
    let m = k.x + YARI + (k.w - 2.0 * YARI) * v;
    olcek(c, k.x, y, k.w, (m - k.x) / k.w, dolu);
    if h > 0.2 {
        let t = c.px(y + KALIN / 2.0);
        c.yol_doldur(&Yol::kur(|p| { p.git(m - YARI, t); p.egri(m - YARI * 0.42, t, m - YARI * 0.46, t - h - KALIN, m, t - h - KALIN); p.egri(m + YARI * 0.46, t - h - KALIN, m + YARI * 0.42, t, m + YARI, t); p.kapat() }), dolu);
    }
    bilesen::halka(c, &Etki { kutu: kutu(k.x, y - 12.0, k.w, 16.0), ..e }, 6.0);
    Kaydir { etki: e, degisti: *deger != eski, tutuluyor }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::sahne::Sahne;
    struct B { bekle: bool, son: f64 }
    impl Gorunum for B { fn ciz(&mut self, c: &mut Ciz) { kare(c); if self.bekle { self.son = bekleyis(c, kimlik("b")) } } }
    /// Duran pencere saniyelerce çizilmez: bekleyiş bu yüzden baştan başlamaz; araya beklemesiz bir kare girince başlar.
    #[test] fn bekleyis_kesilmez() {
        sinama_baslat();
        let s = Sahne::yeni(B { bekle: true, son: -1.0 }, 100.0, 100.0);
        let son = |s: &Sahne| s.p.ile::<B, _>(|v, _| v.son).unwrap();
        s.zaman_ileri(60_000.0); assert!(son(&s) > 59.0, "{}", son(&s));
        s.p.ile::<B, _>(|v, _| v.bekle = false); s.durul(); s.p.ile::<B, _>(|v, _| v.bekle = true); s.zaman_ileri(1.0); assert!(son(&s) < 59.0, "{}", son(&s)); // sınır geniş: yüklü makinede kareler arası gerçek zaman da geçer
        s.p.kapat(); s.durul();
    }
}
