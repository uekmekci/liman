//! Ondalık sayı: 96 bitlik tam sayı ÷ 10^ölçek (0-28). 0,1 + 0,2 tam 0,3'tür; aralık ve yuvarlama eski sürümünkiyle (.NET Decimal) aynı.
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Default)]
pub struct Ondalik { m: u128, s: u32, eksi: bool }
const EN: u128 = (1 << 96) - 1;
/// 256 bit: (üst, alt)
type Genis = (u128, u128);

const fn on(k: u32) -> u128 { 10u128.pow(k) }
fn carp(a: u128, b: u128) -> Genis {
    let (a1, a0, b1, b0) = (a >> 64, a & u64::MAX as u128, b >> 64, b & u64::MAX as u128);
    let (d, o1, o2) = (a0 * b0, a1 * b0, a0 * b1);
    let o = (d >> 64) + (o1 & u64::MAX as u128) + (o2 & u64::MAX as u128);
    (a1 * b1 + (o1 >> 64) + (o2 >> 64) + (o >> 64), (d & u64::MAX as u128) | o << 64)
}
/// Bölüm ve kalan; bölen < 2^127.
fn bol(v: Genis, d: u128) -> (Genis, u128) {
    if v.0 == 0 { return ((0, v.1 / d), v.1 % d) }
    let (mut b, mut k) = ((0u128, 0u128), 0u128);
    for i in (0..256).rev() {
        k = k << 1 | if i >= 128 { v.0 >> (i - 128) } else { v.1 >> i } & 1;
        if k >= d { k -= d; if i >= 128 { b.0 |= 1 << (i - 128) } else { b.1 |= 1 << i } }
    }
    (b, k)
}
/// Yarımda çifte yuvarla.
fn yuvarla(b: u128, kalan: u128, bolen: u128) -> u128 { b + match (kalan * 2).cmp(&bolen) { Ordering::Greater => 1, Ordering::Equal => b & 1, Ordering::Less => 0 } }
/// Sığana kadar basamak atar. Tam kısım sığmıyorsa None.
fn sigdir(v: Genis, s: u32, eksi: bool) -> Option<Ondalik> {
    let mut k = s.saturating_sub(28);
    while k <= s {
        let (b, r) = bol(v, on(k));
        if b.0 == 0 && b.1 <= EN { let m = yuvarla(b.1, r, on(k)); if m <= EN { return Some(Ondalik { m, s: s - k, eksi }) } }
        k += 1;
    }
    None
}

impl Ondalik {
    pub const PI: Ondalik = Ondalik { m: 31415926535897932384626433833, s: 28, eksi: false };
    pub const E: Ondalik = Ondalik { m: 27182818284590452353602874714, s: 28, eksi: false };
    pub const fn tam(n: u64) -> Ondalik { Ondalik { m: n as u128, s: 0, eksi: false } }
    /// Rakamlar ve en çok bir ayırıcı (',' ya da '.'). Fazla kesir basamağı yuvarlanır; tam kısım sığmazsa None.
    pub fn coz(y: &str) -> Option<Ondalik> {
        let (mut m, mut s, mut kesir, mut dolu) = (0u128, 0, false, false);
        for k in y.chars() {
            let Some(r) = k.to_digit(10) else { if kesir { return None } kesir = true; continue };
            let yeni = m * 10 + r as u128;
            if dolu { continue }
            if yeni > EN || kesir && s == 28 { if !kesir { return None } dolu = true; if r >= 5 && m < EN { m += 1 } continue }
            m = yeni; if kesir { s += 1 }
        }
        Some(Ondalik { m, s, eksi: false })
    }
    pub fn sifir(self) -> bool { self.m == 0 }
    pub fn eksi_mi(self) -> bool { self.eksi && self.m != 0 }
    pub fn eksile(self) -> Ondalik { Ondalik { eksi: !self.eksi, ..self } }
    pub fn mutlak(self) -> Ondalik { Ondalik { eksi: false, ..self } }
    /// Kesrini atar.
    pub fn kirp(self) -> Ondalik { Ondalik { m: self.m / on(self.s), s: 0, ..self } }
    /// Kesirsizse tam sayı değeri.
    pub fn tam_sayi(self) -> Option<i64> { let b = on(self.s); (self.m % b == 0).then(|| i64::try_from(self.m / b).ok()).flatten().map(|v| if self.eksi { -v } else { v }) }
    pub fn topla(self, o: Ondalik) -> Option<Ondalik> {
        let s = self.s.max(o.s);
        let (a, b) = (carp(self.m, on(s - self.s)), carp(o.m, on(s - o.s)));
        if self.eksi == o.eksi { let (alt, tasti) = a.1.overflowing_add(b.1); return sigdir((a.0 + b.0 + tasti as u128, alt), s, self.eksi) }
        let (b, k, eksi) = if a >= b { (a, b, self.eksi) } else { (b, a, o.eksi) };
        let (alt, borc) = b.1.overflowing_sub(k.1);
        sigdir((b.0 - k.0 - borc as u128, alt), s, eksi)
    }
    pub fn cikar(self, o: Ondalik) -> Option<Ondalik> { self.topla(o.eksile()) }
    pub fn carp(self, o: Ondalik) -> Option<Ondalik> { sigdir(carp(self.m, o.m), self.s + o.s, self.eksi != o.eksi) }
    /// Sıfıra bölme ve taşma: None.
    pub fn bol(self, o: Ondalik) -> Option<Ondalik> {
        if o.m == 0 { return None }
        let (mut b, mut r, mut s) = (self.m / o.m, self.m % o.m, self.s as i32 - o.s as i32);
        while s < 0 || r != 0 && s < 28 {
            let y = b * 10 + r * 10 / o.m;
            if y > EN { if s < 0 { return None } break }
            (b, r, s) = (y, r * 10 % o.m, s + 1);
        }
        let m = yuvarla(b, r, o.m);
        if m > EN { return sigdir((0, m), s as u32, self.eksi != o.eksi) }
        Some(Ondalik { m, s: s as u32, eksi: self.eksi != o.eksi })
    }
    /// Bölümden kalan (işareti bölünenin). Bölümden geri hesaplanmaz: 28 basamağa yuvarlanan büyük bölüm eksi kalan verir.
    pub fn kalan(self, o: Ondalik) -> Option<Ondalik> {
        if o.m == 0 { return None }
        let s = self.s.max(o.s);
        let (a, b, mut k): (_, _, Genis) = (carp(self.m, on(s - self.s)), carp(o.m, on(s - o.s)), (0, 0));
        for i in (0..256).rev() {
            k = (k.0 << 1 | k.1 >> 127, k.1 << 1 | if i >= 128 { a.0 >> (i - 128) } else { a.1 >> i } & 1);
            if k >= b { let (alt, borc) = k.1.overflowing_sub(b.1); k = (k.0 - b.0 - borc as u128, alt) }
        }
        sigdir(k, s, self.eksi)
    }
    /// Tam üsler ondalık çarpmayla tam çıkar (99,99² = 9.998,0001); kesirli üs kayan noktayla.
    pub fn us(self, u: Ondalik) -> Option<Ondalik> {
        let Some(n) = u.tam_sayi().filter(|n| n.abs() <= 100_000) else { return Ondalik::f(self.f64().powf(u.f64())) };
        // 0,5^-60: 1'den küçüğün büyük kuvveti 28 basamakta anlamlı rakamını yitirir, önce tersi alınır
        if n < 0 && self.m != 0 && self.m < on(self.s) { return Ondalik::tam(1).bol(self)?.us(u.eksile()) }
        let (mut s, mut t, mut k) = (Ondalik::tam(1), self, n.unsigned_abs());
        let mut dene = || { while k > 0 { if k & 1 == 1 { s = s.carp(t)? } k >>= 1; if k > 0 { t = t.carp(t)? } } Some(s) };
        match dene() { Some(v) if n < 0 => Ondalik::tam(1).bol(v), None if n < 0 => Some(Ondalik::default()), v => v }
    }
    /// Karekök: kayan noktayla yaklaşır, ondalıkla (Newton) son basamağa kadar düzeltir.
    pub fn karekok(self) -> Option<Ondalik> {
        if self.eksi_mi() { return None }
        let mut x = Ondalik::f(self.f64().sqrt())?;
        for _ in 0..3 { if x.m == 0 { break } x = x.topla(self.bol(x)?)?.bol(Ondalik::tam(2))? }
        Some(x)
    }
    pub fn f64(self) -> f64 { format!("{}{}e-{}", if self.eksi { "-" } else { "" }, self.m, self.s).parse().unwrap_or(f64::NAN) }
    /// Kayan noktanın ikili değeri olduğu gibi.
    pub fn f(x: f64) -> Option<Ondalik> {
        if !x.is_finite() { return None }
        if x == 0.0 { return Some(Ondalik::default()) }
        let b = x.abs().to_bits();
        let e = (b >> 52) as i32;
        let (mut n, mut k) = if e == 0 { (b, 1074) } else { (b & ((1 << 52) - 1) | 1 << 52, 1075 - e) };
        (n, k) = (n >> n.trailing_zeros(), k - n.trailing_zeros() as i32);
        if k <= 0 { return (-k < 96).then(|| (n as u128).checked_mul(1 << -k)).flatten().filter(|m| *m <= EN).map(|m| Ondalik { m, s: 0, eksi: x < 0.0 }) }
        if k >= 200 { return Some(Ondalik::default()) }
        for s in (0..=k.min(28) as u32).rev() {
            let v = carp(n as u128, on(s));
            let k = k as u32;
            let (q, r) = if k >= 128 { ((0, v.0 >> (k - 128)), (v.0 & ((1 << (k - 128)) - 1), v.1)) } else { ((v.0 >> k, v.1 >> k | v.0 << (128 - k)), (0, v.1 & ((1 << k) - 1))) };
            let yarim = if k > 128 { (1 << (k - 129), 0) } else { (0, 1u128 << (k - 1)) };
            let m = q.1 + match r.cmp(&yarim) { Ordering::Greater => 1, Ordering::Equal => q.1 & 1, Ordering::Less => 0 };
            if q.0 == 0 && m <= EN { return Some(Ondalik { m, s, eksi: x < 0.0 }) }
        }
        None
    }
    /// Trigonometri ve logaritma sonucu: 15 anlamlı basamak, ikili artığı yok (sin 30° = 0,5).
    pub fn yaklasik(x: f64) -> Option<Ondalik> {
        if !x.is_finite() || x.abs() > 1e15 { return None }
        if x.abs() < 1e-15 { return Some(Ondalik::default()) }
        let y = format!("{:.14e}", x.abs());
        let (r, u) = y.split_once('e')?;
        let (m, s) = (r.replace('.', "").parse::<u128>().ok()?, 14 - u.parse::<i32>().ok()?);
        sigdir((0, m * on(s.min(0).unsigned_abs())), s.max(0) as u32, x < 0.0)
    }
    /// Türkçe yazım: en çok `kesir` basamak (yarım yukarı), sondaki sıfırlar atılır.
    pub fn yaz(self, kesir: u32, grup: bool) -> String {
        let (mut m, mut s) = (self.m, self.s);
        if s > kesir { let d = on(s - kesir); (m, s) = (m / d + (m % d * 2 >= d) as u128, kesir) }
        while s > 0 && m % 10 == 0 { m /= 10; s -= 1 }
        let (tam, k) = ((m / on(s)).to_string(), m % on(s));
        let mut y = String::from(if self.eksi && m != 0 { "-" } else { "" });
        for (i, c) in tam.chars().enumerate() { if grup && i > 0 && (tam.len() - i) % 3 == 0 { y.push('.') } y.push(c) }
        if s > 0 { y += &format!(",{k:0en$}", en = s as usize) }
        y
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn o(s: &str) -> Ondalik { let e = s.starts_with('-'); let v = Ondalik::coz(s.trim_start_matches('-')).unwrap(); if e { v.eksile() } else { v } }
    fn y(v: Option<Ondalik>) -> String { v.map_or("yok".into(), |v| v.yaz(28, false)) }
    #[test] fn islemler() {
        assert_eq!(y(o("0,1").topla(o("0,2"))), "0,3");
        assert_eq!(y(o("1").bol(o("3"))), "0,3333333333333333333333333333");
        assert_eq!(y(o("2").bol(o("3"))), "0,6666666666666666666666666667");
        assert_eq!(y(o("79228162514264337593543950335").topla(o("0,4"))), "79228162514264337593543950335");
        assert_eq!(y(o("79228162514264337593543950335").topla(o("1"))), "yok");
        assert_eq!(y(o("79228162514264337593543950335").carp(o("0,1"))), "7922816251426433759354395033,5");
        assert_eq!(y(o("-5,5").cikar(o("-5,5"))), "0");
        assert_eq!(y(o("0,0000000000000000000000000001").bol(o("2"))), "0"); // yarım, çifte
        assert_eq!(y(o("0,0000000000000000000000000003").bol(o("2"))), "0,0000000000000000000000000002");
        assert_eq!(y(o("1").bol(o("0"))), "yok");
        assert_eq!(y(o("-7,5").kalan(o("2"))), "-1,5");
        // bölüm yukarı yuvarlanınca kalan işaret değiştirirdi
        assert_eq!(y(o("79228162514264337593543950335").kalan(o("2"))), "1"); assert_eq!(y(o("-79228162514264337593543950335").kalan(o("2"))), "-1"); assert_eq!(y(o("20000000000000000000000000001").kalan(o("-3"))), "0"); assert_eq!(y(o("70000000000000000000000000000").kalan(o("0,3"))), "0,1"); assert_eq!(y(o("5,75").kalan(o("0,0000000000000000000000000004"))), "0");
    }
    #[test] fn us_ve_kok() {
        assert_eq!(y(o("99,99").us(o("2"))), "9998,0001"); assert_eq!(y(o("10").us(o("28"))), "10000000000000000000000000000"); assert_eq!(y(o("10").us(o("29"))), "yok");
        assert_eq!(y(o("2").us(o("-2"))), "0,25"); assert_eq!(y(o("10").us(o("-40"))), "0"); assert_eq!(y(o("0").us(o("0"))), "1");
        assert_eq!(y(o("0,01").karekok()), "0,1"); assert_eq!(o("2").karekok().unwrap().yaz(20, false), "1,4142135623730950488");
        assert_eq!(y(o("0,5").us(o("-60"))), "1152921504606846976"); assert_eq!(y(o("-0,1").us(o("-27"))), "-1000000000000000000000000000"); assert_eq!(y(o("0,001").us(o("-10"))), "yok");
        assert_eq!(y(o("-1").karekok()), "yok"); assert_eq!(y(o("0").karekok()), "0");
    }
    #[test] fn kayan_nokta() {
        assert_eq!(y(Ondalik::f(0.1)), "0,1000000000000000055511151231"); assert_eq!(y(Ondalik::f(-2.5)), "-2,5");
        assert_eq!(y(Ondalik::f(1e-300)), "0"); assert_eq!(y(Ondalik::f(1e29)), "yok"); assert_eq!(y(Ondalik::f(18446744073709551616.0)), "18446744073709551616");
        for v in [1.5e-20, 3.3, 7e27, 123456.789, 5e-324, 2f64.powi(-130)] { let g = Ondalik::f(v).unwrap(); assert!((g.f64() - v).abs() <= v * 1e-8 + 1e-28, "{v}") }
        assert_eq!(y(Ondalik::yaklasik(30f64.to_radians().sin())), "0,5"); assert_eq!(y(Ondalik::yaklasik(std::f64::consts::PI.sin())), "0"); assert_eq!(y(Ondalik::yaklasik(-1234.5)), "-1234,5");
    }
    #[test] fn yazim() {
        assert_eq!(o("1234567,50").yaz(12, true), "1.234.567,5"); assert_eq!(o("0,0000000000005").yaz(12, true), "0,000000000001"); assert_eq!(o("-0,0000000000001").yaz(12, true), "0");
        assert_eq!(o("-1000").yaz(12, true), "-1.000"); assert_eq!(o("999,9999999999999").yaz(12, true), "1.000"); assert_eq!(o("123").yaz(12, true), "123");
        assert!(Ondalik::coz("1,2,3").is_none()); assert!(Ondalik::coz("999999999999999999999999999999").is_none());
    }
}
