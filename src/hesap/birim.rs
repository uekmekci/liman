//! Birimler: boyut denetimli çevirme ve hesap (km + m olur, km + kg olmaz). Çarpanlar tam kesirdir, çevirmede yuvarlama birikmez.
use super::ondalik::Ondalik;

/// uzunluk, kütle, süre, veri, sıcaklık üsleri
pub type Boyut = [i8; 5];
/// `pay / payda`: bir birimin temel birimdeki (m, kg, sn, bayt) karşılığı. Aynı boyutun ilk satırı, hesap sonucu için seçilendir.
#[derive(Debug)]
pub struct Birim { pub ad: &'static str, pub tur: &'static str, diger: &'static [&'static str], pub boyut: Boyut, pay: u64, payda: u64 }
impl Birim {
    /// Menüde yanında gösterilen açık adı ("km" → "kilometre"); yoksa boş.
    pub fn uzun_ad(&self) -> &'static str { self.diger.iter().copied().max_by_key(|d| d.chars().count()).filter(|d| d.chars().count() > self.ad.chars().count() + 1).unwrap_or("") }
}
impl PartialEq for Birim { fn eq(&self, o: &Birim) -> bool { self.ad == o.ad } }

macro_rules! tablo { ($($tur:literal $boyut:expr => $(($ad:literal, $pay:expr, $payda:expr, [$($d:literal),*])),*;)*) => { pub const BIRIMLER: &[Birim] = &[$($(Birim { ad: $ad, tur: $tur, diger: &[$($d),*], boyut: $boyut, pay: $pay, payda: $payda }),*),*]; } }
tablo! {
    "Uzunluk" [1, 0, 0, 0, 0] => ("m", 1, 1, ["metre"]), ("km", 1000, 1, ["kilometre"]), ("cm", 1, 100, ["santim", "santimetre"]), ("mm", 1, 1000, ["milim", "milimetre"]), ("mil", 1_609_344, 1000, ["mi", "mile"]), ("ft", 3048, 10_000, ["feet", "fit", "ayak"]), ("inç", 254, 10_000, ["inc", "inch"]), ("yarda", 9144, 10_000, ["yd"]), ("deniz mili", 1852, 1, ["nmi"]);
    "Kütle" [0, 1, 0, 0, 0] => ("kg", 1, 1, ["kilo", "kilogram"]), ("g", 1, 1000, ["gr", "gram"]), ("mg", 1, 1_000_000, ["miligram"]), ("ton", 1000, 1, []), ("libre", 45_359_237, 100_000_000, ["lb", "lbs", "pound"]), ("ons", 28_349_523_125, 1_000_000_000_000, ["oz"]);
    "Süre" [0, 0, 1, 0, 0] => ("sn", 1, 1, ["s", "saniye"]), ("dk", 60, 1, ["dakika"]), ("sa", 3600, 1, ["saat"]), ("gün", 86_400, 1, ["gun"]), ("hafta", 604_800, 1, []), ("ms", 1, 1000, ["milisaniye"]);
    "Veri" [0, 0, 0, 1, 0] => ("MB", 1 << 20, 1, ["megabayt"]), ("GB", 1 << 30, 1, ["gigabayt"]), ("KB", 1 << 10, 1, ["kilobayt"]), ("TB", 1 << 40, 1, ["terabayt"]), ("bayt", 1, 1, ["B", "byte"]), ("bit", 1, 8, []);
    "Sıcaklık" [0, 0, 0, 0, 1] => ("°C", 1, 1, ["C", "santigrat"]), ("°F", 1, 1, ["F", "fahrenhayt"]), ("K", 1, 1, ["kelvin"]);
    "Alan" [2, 0, 0, 0, 0] => ("m²", 1, 1, ["metrekare"]), ("km²", 1_000_000, 1, ["kilometrekare"]), ("cm²", 1, 10_000, ["santimetrekare"]), ("mm²", 1, 1_000_000, []), ("dönüm", 1000, 1, ["donum"]), ("hektar", 10_000, 1, ["ha"]), ("ft²", 9_290_304, 100_000_000, []);
    "Hacim" [3, 0, 0, 0, 0] => ("m³", 1, 1, ["metreküp"]), ("litre", 1, 1000, ["l", "lt", "L"]), ("cm³", 1, 1_000_000, ["cc", "santimetreküp"]), ("ml", 1, 1_000_000, ["mililitre"]), ("cl", 1, 100_000, ["santilitre"]), ("galon", 3_785_411_784, 1_000_000_000_000, ["gal"]);
    "Hız" [1, 0, -1, 0, 0] => ("km/sa", 5, 18, ["km/h", "kmh"]), ("m/sn", 1, 1, ["m/s"]), ("mil/sa", 1_609_344, 3_600_000, ["mph"]), ("knot", 1852, 3600, ["kt"]);
    "Enerji" [2, 1, -2, 0, 0] => ("kJ", 1000, 1, ["kilojul"]), ("kcal", 4184, 1, ["kalori", "kilokalori"]), ("J", 1, 1, ["jul"]), ("kWh", 3_600_000, 1, ["kwsa", "kWsa"]);
}
const SICAKLIK: Boyut = [0, 0, 0, 0, 1];

/// Türkçe küçük harf (İ → i, I → ı).
pub fn kucuk(s: &str) -> String { s.chars().flat_map(|c| match c { 'İ' => 'i', 'I' => 'ı', c => c.to_lowercase().next().unwrap_or(c) }.to_lowercase()).collect() }
/// Önce olduğu gibi (MB, K), sonra büyük / küçük harf ayırmadan ("k" yazan km ya da kg yazıyordur).
pub fn bul(s: &str) -> Option<&'static Birim> {
    let ara = |f: &dyn Fn(&str) -> bool| BIRIMLER.iter().find(|b| f(b.ad) || b.diger.iter().any(|d| f(d)));
    ara(&|a| a == s).or_else(|| { let k = kucuk(s); ara(&|a| a != "K" && kucuk(a) == k) })
}
/// Yazılmakta olan sözcük bir birimin başı mı?
pub fn basi_mi(s: &str) -> bool { let k = kucuk(s); BIRIMLER.iter().any(|b| kucuk(b.ad).starts_with(&k) || b.diger.iter().any(|d| kucuk(d).starts_with(&k))) }

fn ebob(a: u128, b: u128) -> u128 { if b == 0 { a } else { ebob(b, a % b) } }
/// v × pay ÷ payda
fn oran(v: Ondalik, pay: u128, payda: u128) -> Option<Ondalik> { let e = ebob(pay, payda); let o = |x: u128| u64::try_from(x / e).ok().map(Ondalik::tam); v.carp(o(pay)?)?.bol(o(payda)?) }
/// `a`daki değeri `b`ye çevirir. Boyutlar farklıysa ya da taşarsa None.
pub fn cevir(v: Ondalik, a: &Birim, b: &Birim) -> Option<Ondalik> {
    if a.boyut != b.boyut { return None }
    if a == b { return Some(v) }
    if a.boyut == SICAKLIK {
        let (n, kelvin) = (Ondalik::tam, Ondalik::coz("273,15")?);
        let c = match a.ad { "°F" => oran(v.cikar(n(32))?, 5, 9)?, "K" => v.cikar(kelvin)?, _ => v };
        return match b.ad { "°F" => oran(c, 9, 5)?.topla(n(32)), "K" => c.topla(kelvin), _ => Some(c) };
    }
    oran(v, a.pay as u128 * b.payda as u128, a.payda as u128 * b.pay as u128)
}
/// Birimlerin çarpımı / bölümü: `v` iki sayının çarpımı ya da bölümü. Bilinen bir birim çıkmıyorsa None.
pub fn birlestir(v: Ondalik, a: &'static Birim, b: &'static Birim, bol: bool) -> Option<(Ondalik, Option<&'static Birim>)> {
    if a.boyut == SICAKLIK || b.boyut == SICAKLIK { return None }
    let y: Boyut = std::array::from_fn(|i| if bol { a.boyut[i] - b.boyut[i] } else { a.boyut[i] + b.boyut[i] });
    let (bp, bq) = if bol { (b.payda, b.pay) } else { (b.pay, b.payda) };
    let (pay, payda) = (a.pay as u128 * bp as u128, a.payda as u128 * bq as u128);
    if y == [0; 5] { return Some((oran(v, pay, payda)?, None)) }
    let ayni = |x: &&Birim| x.boyut == y;
    // çarpanı tutan birim varsa sayı değişmez: cm × cm = cm²
    if let Some(u) = BIRIMLER.iter().filter(ayni).find(|x| x.pay as u128 * payda == pay * x.payda as u128) { return Some((v, Some(u))) }
    let u = BIRIMLER.iter().find(ayni)?;
    Some((oran(v, pay.checked_mul(u.payda as u128)?, payda.checked_mul(u.pay as u128)?)?, Some(u)))
}
/// Aynı boyuttaki öbür birimlerden okunaklı büyüklükte olanlar (en yakından başlayarak).
pub fn oneriler(v: Ondalik, b: &'static Birim) -> Vec<(Ondalik, &'static Birim)> {
    let mut l: Vec<_> = BIRIMLER.iter().filter(|x| x.boyut == b.boyut && *x != b).filter_map(|x| cevir(v, b, x).map(|d| (d, x))).collect();
    let uzak = |d: Ondalik| (d.mutlak().f64().max(1e-30).log10() - 1.0).abs();
    if b.boyut != SICAKLIK { l.retain(|(d, _)| uzak(*d) < 4.2); l.sort_by(|a, b| uzak(a.0).total_cmp(&uzak(b.0))) }
    l
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn c(v: &str, a: &str, b: &str) -> String { cevir(Ondalik::coz(v).unwrap(), bul(a).unwrap(), bul(b).unwrap()).map_or("yok".into(), |d| d.yaz(6, true)) }
    #[test] fn cevirme() {
        assert_eq!(c("12", "km", "mil"), "7,456454"); assert_eq!(c("1", "inç", "cm"), "2,54"); assert_eq!(c("1", "libre", "kg"), "0,453592"); assert_eq!(c("100", "°C", "F"), "212"); assert_eq!(c("0", "K", "C"), "-273,15"); assert_eq!(c("98,6", "°F", "°C"), "37");
        assert_eq!(c("1,5", "GB", "MB"), "1.536"); assert_eq!(c("100", "km/h", "m/s"), "27,777778"); assert_eq!(c("1", "dönüm", "m²"), "1.000"); assert_eq!(c("1", "kg", "km"), "yok"); assert_eq!(c("1", "m³", "litre"), "1.000"); assert_eq!(c("1", "ons", "g"), "28,349523");
        for b in BIRIMLER { let d = Ondalik::coz("7,25").unwrap(); for x in BIRIMLER.iter().filter(|x| x.boyut == b.boyut) { let g = cevir(cevir(d, b, x).unwrap(), x, b).unwrap(); assert!((g.f64() - 7.25).abs() < 1e-9, "{} {}", b.ad, x.ad) } }
    }
    #[test] fn adlar() {
        assert_eq!(bul("mb").unwrap().ad, "MB"); assert_eq!(bul("KİLO").unwrap().ad, "kg"); assert_eq!(bul("Km").unwrap().ad, "km"); assert!(bul("abc").is_none()); assert!(basi_mi("sant") && !basi_mi("zz"));
        let mut hepsi: Vec<&str> = BIRIMLER.iter().flat_map(|b| b.diger.iter().copied().chain([b.ad])).collect(); let n = hepsi.len(); hepsi.sort(); hepsi.dedup(); assert_eq!(n, hepsi.len(), "aynı ad iki birimde");
    }
    #[test] fn birlesik() {
        let f = |v: &str, a: &str, b: &str, bol: bool| birlestir(Ondalik::coz(v).unwrap(), bul(a).unwrap(), bul(b).unwrap(), bol).map(|(d, u)| format!("{} {}", d.yaz(6, true), u.map_or("", |u| u.ad)));
        assert_eq!(f("12", "m", "m", false).unwrap(), "12 m²"); assert_eq!(f("60", "km", "sa", true).unwrap(), "60 km/sa"); assert_eq!(f("5", "km", "m", true).unwrap(), "5.000 "); assert_eq!(f("2", "cm", "cm²", false).unwrap(), "2 cm³"); assert_eq!(f("2", "km/sa", "dk", false).unwrap(), "33,333333 m"); assert!(f("1", "kg", "m", false).is_none());
    }
}
