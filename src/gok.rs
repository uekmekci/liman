//! Gökyüzü: güneşin gerçek konumu ve o andaki gök renkleri. Arayüzün bütün ışığı buradan gelir. Ağ gerekmez.
use crate::cekirdek::*;
use std::cell::Cell;

/// Konum yoksa: İstanbul.
pub const VARSAYILAN: (f64, f64) = (41.01, 28.98);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gok {
    /// Güneşin ufuktan yüksekliği (derece; gece eksi).
    pub yukseklik: f32,
    /// Gündüzse gün doğumundan batımına, geceyse batımdan doğuma ne kadar yol alındığı (0-1): ışığın bardaki yeri.
    pub yol: f32,
    pub gunduz: bool,
    /// Bugünün doğuş ve batış anı (Unix sn). Kutup günü / gecesinde yok.
    pub dogus: Option<i64>, pub batis: Option<i64>,
    /// Gök renkleri: tepe, orta, ufuk; ışığın (güneş / ay) rengi.
    pub ust: Renk, pub orta: Renk, pub ufuk: Renk, pub isik: Renk,
}

/// Güneşin yüksekliği (derece) ve saat açısı: NOAA'nın kısaltılmış hesabı (hata < 0,1°).
fn gunes(enlem: f64, boylam: f64, t: i64) -> (f64, f64, f64) {
    let g = (t as f64 - 946_728_000.0) / 86_400.0; // J2000'den gün
    let (r, d) = (f64::to_radians, f64::to_degrees);
    let l = (280.460 + 0.985_647_4 * g).rem_euclid(360.0);
    let a = r((357.528 + 0.985_600_3 * g).rem_euclid(360.0));
    let e = r(l + 1.915 * a.sin() + 0.020 * (2.0 * a).sin());
    let eg = r(23.439 - 0.000_000_4 * g);
    let egim = (eg.sin() * e.sin()).asin();
    let sag = d((eg.cos() * e.sin()).atan2(e.cos()));
    let yildiz = (280.460_618_37 + 360.985_647_366_29 * g + boylam).rem_euclid(360.0);
    let sa = (yildiz - sag + 540.0).rem_euclid(360.0) - 180.0; // saat açısı: öğlen 0
    let y = (r(enlem).sin() * egim.sin() + r(enlem).cos() * egim.cos() * r(sa).cos()).asin();
    (d(y), sa, egim)
}

/// Verilen anı içeren günün (yerel öğleye göre) doğuş ve batışı.
fn dogus_batis(enlem: f64, boylam: f64, t: i64) -> (i64, Option<(i64, i64)>) {
    let (_, sa, _) = gunes(enlem, boylam, t);
    let ogle = t - (sa * 240.0) as i64; // güneş 1°'yi 240 sn'de alır
    let yari = |t: i64| -> Option<f64> {
        let egim = gunes(enlem, boylam, t).2;
        let e = enlem.to_radians();
        let c = ((-0.833f64).to_radians().sin() - e.sin() * egim.sin()) / (e.cos() * egim.cos());
        (-1.0..=1.0).contains(&c).then(|| c.acos().to_degrees() * 240.0)
    };
    // eğim gün içinde değişir: doğuş ve batış anında yeniden hesapla
    let v = yari(ogle).and_then(|y| Some((ogle - yari(ogle - y as i64)? as i64, ogle + yari(ogle + y as i64)? as i64)));
    (ogle, v)
}

const fn s(y: f32, u: u32, o: u32, f: u32, i: u32) -> (f32, [Renk; 4]) { (y, [Renk::h(u), Renk::h(o), Renk::h(f), Renk::h(i)]) }
/// Yükseklik → renkler (tepe, orta, ufuk, ışık). Akşam kızıla, sabah pembeye çalar.
static AKSAM: [(f32, [Renk; 4]); 8] = [
    s(-18.0, 0x04050D, 0x0A0F22, 0x161D3C, 0xCBD8FF), s(-11.0, 0x070A1E, 0x131A40, 0x2C2F62, 0xBFC9FF), s(-6.0, 0x0E1538, 0x2B2F68, 0x7A5590, 0xF0A9B4), s(-1.0, 0x1B2150, 0x67457C, 0xF07C52, 0xFF9455),
    s(4.0, 0x28396C, 0x9C6C6A, 0xFFB064, 0xFFBE70), s(12.0, 0x2A588F, 0x6D99BE, 0xFFDDAA, 0xFFDFA6), s(28.0, 0x1F65AD, 0x5B9FD6, 0xC9E5F6, 0xFFF0CC), s(60.0, 0x1A62B4, 0x55A1DE, 0xCDEAFB, 0xFFF6DE),
];
static SABAH: [(f32, [Renk; 4]); 8] = [
    s(-18.0, 0x04050D, 0x0A0F22, 0x161D3C, 0xCBD8FF), s(-11.0, 0x070B20, 0x141D45, 0x2B3767, 0xBFD0FF), s(-6.0, 0x0F1A3F, 0x33407A, 0x9A6F97, 0xFFB9C0), s(-1.0, 0x1E2C5E, 0x7A6093, 0xFF9C8C, 0xFFAA8C),
    s(4.0, 0x2C4A80, 0x9D8AA6, 0xFFC39A, 0xFFCB9A), s(12.0, 0x2C639C, 0x78A8C9, 0xFFE4C0, 0xFFE6BE), s(28.0, 0x1F68B0, 0x5EA4D9, 0xCDE8F8, 0xFFF2D4), s(60.0, 0x1A62B4, 0x55A1DE, 0xCDEAFB, 0xFFF6DE),
];

impl Gok {
    pub fn hesapla(enlem: f64, boylam: f64, t: i64) -> Gok {
        let (y, sa, _) = gunes(enlem, boylam, t);
        let (ogle, bugun) = dogus_batis(enlem, boylam, t);
        let gunduz = y > -0.833;
        let oran = |a: i64, b: i64| ((t - a) as f32 / (b - a).max(1) as f32).clamp(0.0, 1.0);
        let yol = match bugun {
            Some((d, b)) if gunduz => oran(d, b),
            Some((d, b)) => if t < d { oran(dogus_batis(enlem, boylam, ogle - 86_400).1.map_or(d - 43_200, |x| x.1), d) } else { oran(b, dogus_batis(enlem, boylam, ogle + 86_400).1.map_or(b + 43_200, |x| x.0)) },
            None => ((sa + 180.0) / 360.0) as f32, // kutup günü / gecesi
        };
        let l = if sa < 0.0 { &SABAH } else { &AKSAM };
        let y = y as f32;
        let i = l.iter().rposition(|k| k.0 <= y).unwrap_or(0).min(l.len() - 2);
        let o = ((y - l[i].0) / (l[i + 1].0 - l[i].0)).clamp(0.0, 1.0);
        let k = |j: usize| l[i].1[j].karis(l[i + 1].1[j], o);
        Gok { yukseklik: y, yol, gunduz, dogus: bugun.map(|x| x.0), batis: bugun.map(|x| x.1), ust: k(0), orta: k(1), ufuk: k(2), isik: k(3) }
    }
    /// Kapalı havada renkler griye çekilir (bulut 0-1).
    pub fn bulutlu(self, b: f32) -> Gok {
        let g = |r: Renk, k: f32| { let p = r.parlaklik(); r.karis(Renk { r: p * 0.95, g: p, b: p * 1.08, a: 1.0 }, b * k) };
        Gok { ust: g(self.ust, 0.7), orta: g(self.orta, 0.8), ufuk: g(self.ufuk, 0.75), isik: g(self.isik, 0.35), ..self }
    }
    /// Arayüz temasının renkleri: hep koyu ve okunur, gökten tonlanmış.
    pub fn tema(&self) -> Tema {
        let taban = Renk::h(0x0C0D15);
        // gündüz göğü parlaktır: panele az karışır, ton kalır
        let ton = self.ust.karis(self.orta, 0.35);
        let panel = taban.karis(ton, if ton.parlaklik() > 0.25 { 0.16 } else { 0.42 });
        Tema { panel, vurgu: self.isik, ..Tema::koyu() }
    }
}

thread_local! {
    static KONUM: Cell<(f64, f64)> = const { Cell::new(VARSAYILAN) };
    static BULUT: Cell<f32> = const { Cell::new(0.0) };
    static AN: Cell<Option<i64>> = const { Cell::new(None) };
    static ONBELLEK: Cell<Option<(i64, Gok)>> = const { Cell::new(None) };
}
pub fn unix() -> i64 { AN.get().unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)) }
pub fn konum() -> (f64, f64) { KONUM.get() }
/// Konum ya da bulutluluk öğrenilince çağrılır.
pub fn kur(konum: (f64, f64), bulut: f32) { KONUM.set(konum); BULUT.set(bulut); ONBELLEK.set(None); }
/// Sınama ve tanıtım: saati sabitle.
pub fn ani_sabitle(t: Option<i64>) { AN.set(t); ONBELLEK.set(None); }
/// Şu anki gök (30 sn'lik önbellek).
pub fn simdi() -> Gok {
    let t = unix() / 30;
    if let Some((k, g)) = ONBELLEK.get() { if k == t { return g } }
    let (e, b) = KONUM.get();
    let g = Gok::hesapla(e, b, t * 30).bulutlu(BULUT.get());
    ONBELLEK.set(Some((t, g)));
    g
}

#[cfg(test)]
mod sinama {
    use super::*;
    // 2026-12-23 00:00 UTC
    const G: i64 = 1_797_984_000;
    #[test] fn istanbul_kis() {
        let g = Gok::hesapla(41.01, 28.98, G + 9 * 3600);
        // gerçek: doğuş 08:25, batış 17:39 (UTC+3)
        let yakin = |a: i64, s: f64| ((a - G) as f64 / 3600.0 + 3.0 - s).abs() < 0.05;
        assert!(yakin(g.dogus.unwrap(), 8.42), "{}", (g.dogus.unwrap() - G) as f64 / 3600.0 + 3.0);
        assert!(yakin(g.batis.unwrap(), 17.65), "{}", (g.batis.unwrap() - G) as f64 / 3600.0 + 3.0);
        assert!(g.gunduz && g.yukseklik > 20.0 && g.yukseklik < 27.0);
        assert!((g.yol - 0.39).abs() < 0.05, "{}", g.yol);
        let a = Gok::hesapla(41.01, 28.98, G + 22 * 3600);
        assert!(!a.gunduz && a.yol > 0.3 && a.yol < 0.65, "{}", a.yol);
        let s = Gok::hesapla(41.01, 28.98, G + 2 * 3600);
        assert!(!s.gunduz && s.yol > 0.6, "gece yarısından sonra da ilerler: {}", s.yol);
    }
    #[test] fn uc_yerler() {
        assert!(Gok::hesapla(69.6, 18.9, G + 11 * 3600).dogus.is_none()); // Tromsø: kutup gecesi
        for sa in 0..24 { for (e, b) in [(0.0, 0.0), (-33.9, 151.2), (64.1, -21.9), (90.0, 0.0), (41.0, 179.9)] { let g = Gok::hesapla(e, b, G + sa * 3600); assert!((0.0..=1.0).contains(&g.yol) && g.yukseklik.is_finite()); } }
    }
    #[test] fn tema_hep_okunur() { for d in 0..288 { let t = Gok::hesapla(41.0, 29.0, G + d * 300).tema(); assert!(t.panel.parlaklik() < 0.13, "{d}: {}", t.panel.yaz()); assert!(t.vurgu.parlaklik() > 0.45); } }
}
