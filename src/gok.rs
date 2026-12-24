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
    /// Işığın gökteki yüksekliği (0 ufukta, 1 günün en tepesinde).
    pub tirmanis: f32,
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
        // güneş öğlen ne kadar yükselirse o günün tepesi orasıdır; ay için aynı yay
        let tirmanis = if gunduz && bugun.is_none() { 0.7 } else { (yol * std::f32::consts::PI).sin().max(0.0) };
        Gok { yukseklik: y, yol, gunduz, tirmanis, dogus: bugun.map(|x| x.0), batis: bugun.map(|x| x.1), ust: k(0), orta: k(1), ufuk: k(2), isik: k(3) }
    }
    /// Kapalı havada renkler griye çekilir (bulut 0-1).
    pub fn bulutlu(self, b: f32) -> Gok {
        let g = |r: Renk, k: f32| { let p = r.parlaklik(); r.karis(Renk { r: p * 0.95, g: p, b: p * 1.08, a: 1.0 }, b * k) };
        Gok { ust: g(self.ust, 0.7), orta: g(self.orta, 0.8), ufuk: g(self.ufuk, 0.75), isik: g(self.isik, 0.35), ..self }
    }
    /// Arayüz teması: gövde rengi duvar kâğıdından (ya da kullanıcının seçiminden), vurgu ışığın tonundan.
    pub fn tema(&self, govde: Renk) -> Tema {
        let (_, c, h) = self.isik.oklch();
        // kullanıcının seçtiği açık gövdede hata ve vurgu yazısı da okunsun: tonu durur, açılır
        let k = Tema::koyu();
        let z = k.uzeri.ustune(govde);
        let ac = |mut r: Renk| { while r.karsitlik(z) < 4.5 && r.isiklilik() < 0.9 { r = r.karis(Renk::BEYAZ, 0.1) } r };
        Tema { panel: govde, vurgu: ac(Renk::oklch_den(0.80, c.max(0.11), h)), uyari: ac(k.uyari), ..k }
    }
}

/// Üstündeki yazılar (imleç altındaki satırda da) okunacak kadar koyu gövde: soluk yazı ≥ 4,5:1.
pub fn okunur(r: Renk) -> Renk {
    let (l, c, h) = r.oklch();
    let (k, mut l) = (Tema::koyu(), l.max(0.12));
    loop { let y = Renk::oklch_den(l, c, h); let z = k.uzeri.ustune(y); if k.soluk.ustune(z).karsitlik(z) >= 4.5 || l < 0.14 { return y } l -= 0.01 }
}
/// Duvar kâğıdının renginden okunur koyu gövde: ton onun, açıklık ve doygunluk bizim.
pub fn govde_rengi(duvar: Renk) -> Renk {
    let (l, c, h) = duvar.oklch();
    if c < 0.02 { return Renk::oklch_den(if l > 0.6 { 0.31 } else { 0.25 }, 0.012, 260.0) }
    Renk::oklch_den(if l > 0.6 { 0.31 } else { 0.25 }, (c * 0.6).clamp(0.028, 0.050), h)
}
/// Ayın evresi (0 yeni ay, 0.5 dolunay). Yanılma en çok ~14 saat, bu boyda görünmez.
pub fn ay_evresi(t: i64) -> f32 { (((t as f64 / 86_400.0) - 10_962.76) / 29.530_588).rem_euclid(1.0) as f32 }

thread_local! {
    static KONUM: Cell<(f64, f64)> = const { Cell::new(VARSAYILAN) };
    static BULUT: Cell<f32> = const { Cell::new(0.0) };
    static AN: Cell<Option<i64>> = const { Cell::new(None) };
    static KAYMA: Cell<i64> = const { Cell::new(0) };
    static ONBELLEK: Cell<Option<(i64, Gok)>> = const { Cell::new(None) };
}
/// Masanın saati (Unix sn). Güneş elle çekilirken gerçek saatten kayar; saat, hava ve ışık hep bunu okur.
pub fn unix() -> i64 { KAYMA.get() + AN.get().unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)) }
pub fn konum() -> (f64, f64) { KONUM.get() }
/// Konum ya da bulutluluk öğrenilince çağrılır.
pub fn kur(konum: (f64, f64), bulut: f32) { KONUM.set(konum); BULUT.set(bulut); ONBELLEK.set(None); }
/// Güneşi çek: masanın saatini `sn` kaydırır (0: şimdi). Bütün pencereler o ana göre yeniden çizilir.
pub fn kaydir(sn: i64) { if KAYMA.replace(sn) != sn { ONBELLEK.set(None); hepsini_yenile() } }
pub fn kayma() -> i64 { KAYMA.get() }
/// Yerel saat: (yıl, ay, gün, haftanın günü 0 pazar, saat, dakika, saniye)
pub fn yerel(u: i64) -> (u16, u16, u16, u16, u16, u16, u16) {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*};
    let f = ((u + 11_644_473_600) * 10_000_000) as u64;
    let (f, mut a, mut b) = (FILETIME { dwLowDateTime: f as u32, dwHighDateTime: (f >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe { let _ = FileTimeToSystemTime(&f, &mut a); let _ = SystemTimeToTzSpecificLocalTime(None, &a, &mut b); }
    (b.wYear, b.wMonth, b.wDay, b.wDayOfWeek, b.wHour, b.wMinute, b.wSecond)
}
pub fn saat_yaz(u: i64) -> String { let t = yerel(u); format!("{:02}:{:02}", t.4, t.5) }
pub const GUNLER: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
pub const AYLAR: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
/// "Perşembe, 24 Aralık"
pub fn tarih_yaz(u: i64) -> String { let t = yerel(u); format!("{}, {} {}", GUNLER[t.3 as usize % 7], t.2, AYLAR[(t.1 as usize).clamp(1, 12) - 1]) }
/// "1 sa 12 dk", "8 dk"
pub fn kalan(sn: i64) -> String { let d = (sn.max(0) + 30) / 60; if d >= 60 { format!("{} sa {} dk", d / 60, d % 60) } else { format!("{d} dk") } }
/// "Gün batımına 2 sa 14 dk (17:39)"
pub fn gunes_yazisi() -> String {
    let (g, t) = (simdi(), unix());
    match (g.gunduz, g.dogus, g.batis) {
        (true, _, Some(b)) => format!("Gün batımına {} ({})", kalan(b - t), saat_yaz(b)),
        (false, Some(d), Some(_)) => { let d = if d < t { d + 86_400 } else { d }; format!("Gün doğumuna {} ({})", kalan(d - t), saat_yaz(d)) }
        (true, ..) => "Bugün güneş batmıyor".into(), _ => "Bugün güneş doğmuyor".into(),
    }
}
/// Işığın yolunun `oran` noktasındaki an: güneşi çekerken kullanılır.
pub fn yoldaki_an(g: &Gok, simdi: i64, oran: f32) -> i64 {
    let (Some(d), Some(b)) = (g.dogus, g.batis) else { return simdi };
    let (a, z) = if g.gunduz { (d, b) } else if simdi < d { (b - 86_400, d) } else { (b, d + 86_400) };
    a + ((z - a) as f64 * oran.clamp(0.002, 0.998) as f64) as i64
}
/// Sınama: saati sabitle.
#[cfg(test)]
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
    #[test] fn ay() { assert!((ay_evresi(1_704_067_200 + 25 * 86_400) - 0.5).abs() < 0.04, "25-26 Ocak 2024 dolunay"); assert!(ay_evresi(1_704_067_200 + 40 * 86_400).min(1.0 - ay_evresi(1_704_067_200 + 40 * 86_400)) < 0.05, "9-10 Şubat 2024 yeni ay"); }
    #[test] fn secilen_govde_okunur() {
        // elle yazılmış ya da eski sürümden gelen açık renkte beyaz üstüne beyaz yazılmasın; hata yazısı da okunsun
        for d in [0xFFFFFF, 0xFFEB3B, 0x808080, 0x00FF00, 0x2A665C, 0xB71C1C, 0x000000] {
            let g = crate::ayarlar::govde(&crate::ayarlar::Ayarlar { renk: Some(Renk::h(d)), ..Default::default() });
            let t = Gok::hesapla(41.0, 29.0, G).tema(g);
            for z in [g, t.kart.ustune(g), t.uzeri.ustune(g)] { for (ad, r) in [("yazı", t.yazi), ("soluk", t.soluk), ("uyarı", t.uyari), ("vurgu", t.vurgu)] { let k = r.ustune(z).karsitlik(z); assert!(k >= 4.5, "{d:06X} {ad} {k}") } }
        }
    }
    #[test] fn tema_hep_okunur() {
        for d in [0xFFFFFF, 0x000000, 0x808080, 0xE8A58C, 0x2E7D32, 0x1565C0, 0xFFEB3B, 0xB71C1C] {
            let g = govde_rengi(Renk::h(d));
            for s in 0..48 {
                let t = Gok::hesapla(41.0, 29.0, G + s * 1800).tema(g);
                assert!(t.yazi.ustune(g).karsitlik(g) >= 7.0, "{d:06X} yazı"); assert!(t.soluk.ustune(g).karsitlik(g) >= 4.5, "{d:06X} soluk {}", t.soluk.ustune(g).karsitlik(g));
                assert!(t.vurgu.karsitlik(g) >= 4.5 && Tema::VURGU_YAZI.karsitlik(t.vurgu) >= 7.0, "{d:06X} vurgu {}", t.vurgu.yaz());
            }
        }
    }
}
