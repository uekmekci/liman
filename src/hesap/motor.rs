//! İfade hesabı: hesap makinesi ve başlatıcı aynı motoru kullanır.
//!
//! ```text
//! Tümü   := Toplam [ ('kaç' | '→') birim ]
//! Toplam := Çarpım { ('+' | '−') Çarpım }          sağ terim yüzdeyle bitiyorsa sol toplamın yüzdesi: 200+10% = 220
//! Çarpım := Üs { ('×' | '÷' | 'mod') Üs }
//! Üs     := Tekli [ '^' Üs ]                       sağdan
//! Tekli  := ('−' | '√' | işlev) Tekli | ('%' sayı | sayı [birim] | π | e | yanıt | '(' Toplam ')') { '%' | '!' }
//! ```
//! Tekli eksi ve kök, üsten önce bağlanır (−2^2 = 4): eski sürümle aynı.
use super::{birim::{self, Birim}, ondalik::Ondalik};

#[derive(Clone, Copy, Debug)]
pub struct Deger { pub d: Ondalik, pub b: Option<&'static Birim> }
impl Deger {
    /// "1.234,5 km". Birimli sonuç kısa yazılır: 12 kesir basamağı orada gürültüdür.
    pub fn yaz(&self) -> String { match self.b { None => self.d.yaz(12, true), Some(b) => format!("{} {}", self.d.yaz(if self.d.mutlak().f64() < 0.001 { 12 } else { 6 }, true), b.ad) } }
    /// Binlik noktasız: yeniden ifadeye yazılabilir.
    pub fn yalin(&self) -> String { self.yaz().replace('.', "").replace('-', "−") }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Hata { /** boş */ Bos, /** yazılmakta: hata değil */ Eksik, /** ne olduğunu söyleyen kısa cümle */ Soz(String) }
fn soz<T>(s: &str) -> Result<T, Hata> { Err(Hata::Soz(s.into())) }
type Sonuc = Result<Deger, Hata>;
const BUYUK: &str = "Sayı çok büyük";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Islev { Sin, Cos, Tan, Asin, Acos, Atan, Ln, Log, Mutlak }
#[derive(Clone, Debug, PartialEq)]
enum Oge { Sayi(String), /** + − × ÷ ^ ( ) % √ ! m(od) π e y(anıt) → */ Im(char), Islev(Islev), Birim(&'static Birim), Bilinmez(String) }
use Oge::*;

const SOZLER: &[(&str, Oge)] = &[
    ("sin", Islev(Islev::Sin)), ("cos", Islev(Islev::Cos)), ("tan", Islev(Islev::Tan)), ("asin", Islev(Islev::Asin)), ("acos", Islev(Islev::Acos)), ("atan", Islev(Islev::Atan)), ("arcsin", Islev(Islev::Asin)), ("arccos", Islev(Islev::Acos)), ("arctan", Islev(Islev::Atan)),
    ("ln", Islev(Islev::Ln)), ("log", Islev(Islev::Log)), ("abs", Islev(Islev::Mutlak)), ("mutlak", Islev(Islev::Mutlak)), ("kök", Im('√')), ("sqrt", Im('√')), ("mod", Im('m')), ("π", Im('π')), ("pi", Im('π')), ("p", Im('π')), ("e", Im('e')), ("yanıt", Im('y')), ("ans", Im('y')), ("x", Im('×')),
    ("kaç", Im('→')), ("kac", Im('→')), ("in", Im('→')), ("to", Im('→')),
];

fn ayir(m: &str) -> Result<Vec<Oge>, Hata> {
    if m.chars().count() > 256 { return soz("İfade çok uzun") }
    let k: Vec<char> = m.chars().collect();
    let harf = |c: char| c.is_alphabetic() && c != 'π' || c == '°';
    let (mut l, mut i) = (Vec::new(), 0);
    while i < k.len() {
        let c = k[i];
        if c.is_whitespace() { i += 1; continue }
        if c.is_ascii_digit() || matches!(c, ',' | '.') {
            // boşluk sayıyı bölmez: 1 000 = 1000
            let mut s = String::new();
            while i < k.len() { match k[i] { ' ' | '\u{a0}' if k[i..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| c.is_ascii_digit() || matches!(c, ',' | '.')) => {} c if c.is_ascii_digit() => s.push(c), ',' | '.' => s.push(','), _ => break } i += 1 }
            if !s.contains(|c: char| c.is_ascii_digit()) { return if i == k.len() { Err(Hata::Eksik) } else { soz("İfade anlaşılmadı") } }
            if s.matches(',').count() > 1 { return soz("Sayıda birden çok virgül var") }
            l.push(Sayi(s));
            continue;
        }
        if harf(c) {
            let b = i;
            while i < k.len() && harf(k[i]) { i += 1 }
            let mut s: String = k[b..i].iter().collect();
            // m², m2, m^2 ve km/sa tek birimdir
            let gor = |i: usize| k.get(i).copied().unwrap_or(' ');
            for (ek, n) in [(gor(i), 1), (if gor(i) == '^' { gor(i + 1) } else { ' ' }, 2)] {
                let us = match ek { '2' | '²' => '²', '3' | '³' => '³', _ => continue };
                if gor(i + n).is_ascii_digit() || gor(i + n) == ',' { continue }
                if birim::bul(&format!("{s}{us}")).is_some() { s.push(us); i += n; break }
            }
            if matches!(gor(i), '/' | '÷') { let son = (i + 1..k.len()).find(|j| !harf(k[*j])).unwrap_or(k.len()); let y = format!("{s}/{}", k[i + 1..son].iter().collect::<String>()); if birim::bul(&y).is_some() { s = y; i = son } }
            if s == "deniz" && k[i..].iter().collect::<String>().trim_start().starts_with("mil") { while k[i].is_whitespace() { i += 1 } i += 3; s = "deniz mili".into(); if k.get(i) == Some(&'i') { i += 1 } }
            let kucuk = birim::kucuk(&s);
            l.push(SOZLER.iter().find(|(a, _)| *a == kucuk).map(|x| x.1.clone()).or_else(|| birim::bul(&s).map(Birim)).unwrap_or(Bilinmez(s)));
            continue;
        }
        i += 1;
        l.push(Im(match c {
            '*' | '×' | '·' => '×', '/' | '÷' | ':' => '÷', '-' | '−' | '–' => { if k.get(i) == Some(&'>') { i += 1; '→' } else { '−' } }
            '+' | '^' | '(' | ')' | '%' | '√' | '!' | 'π' | '→' => c,
            '²' | '³' => { l.push(Im('^')); l.push(Sayi(if c == '²' { "2" } else { "3" }.into())); continue }
            _ => return soz(&format!("“{c}” burada kullanılmaz")),
        }));
    }
    Ok(l)
}

struct Cozucu { l: Vec<Oge>, i: usize, radyan: bool, yanit: Option<Deger>, yuzde: bool, derin: u32 }
fn sade(d: Option<Ondalik>) -> Sonuc { d.map(|d| Deger { d, b: None }).ok_or(Hata::Soz(BUYUK.into())) }
fn birimsiz(v: Deger) -> Result<Ondalik, Hata> { if v.b.is_some() { soz("Bu işlem birimsiz sayı ister") } else { Ok(v.d) } }
fn carp(a: Deger, b: Deger, bol: bool) -> Sonuc {
    if bol && b.d.sifir() { return soz("Sıfıra bölünmez") }
    let d = if bol { a.d.bol(b.d) } else { a.d.carp(b.d) }.ok_or(Hata::Soz(BUYUK.into()))?;
    match (a.b, b.b) {
        (x, None) => Ok(Deger { d, b: x }), (None, y) if !bol => Ok(Deger { d, b: y }),
        (Some(x), Some(y)) => birim::birlestir(d, x, y, bol).map(|(d, b)| Deger { d, b }).ok_or_else(|| Hata::Soz(format!("{} ile {} {}", x.ad, y.ad, if bol { "bölünmez" } else { "çarpılmaz" }))),
        _ => soz("Birimsiz sayı birime bölünmez"),
    }
}
fn topla(a: Deger, b: Deger) -> Sonuc {
    let y = match (a.b, b.b) {
        (None, None) => b.d, (Some(x), Some(y)) if x == y => b.d,
        (Some(x), Some(y)) if x.boyut == y.boyut && x.tur != "Sıcaklık" => birim::cevir(b.d, y, x).ok_or(Hata::Soz(BUYUK.into()))?,
        (Some(x), Some(y)) => return Err(Hata::Soz(format!("{} ile {} toplanmaz", x.ad, y.ad))),
        _ => return soz("Birimli ve birimsiz sayı toplanmaz"),
    };
    Ok(Deger { d: a.d.topla(y).ok_or(Hata::Soz(BUYUK.into()))?, b: a.b })
}

impl Cozucu {
    fn al(&mut self, c: &str) -> Option<char> { match self.l.get(self.i) { Some(Im(k)) if c.contains(*k) => { self.i += 1; Some(*k) } _ => None } }
    fn tumu(&mut self) -> Sonuc {
        let mut v = self.toplam()?;
        if self.al("→").is_some() {
            match self.l.get(self.i) {
                Some(Birim(h)) => { self.i += 1; let Some(b) = v.b else { return soz("Çevrilecek sayının birimi yok") }; v = Deger { d: birim::cevir(v.d, b, h).ok_or_else(|| Hata::Soz(if b.boyut == h.boyut { BUYUK.into() } else { format!("{} → {} çevrilmez", b.ad, h.ad) }))?, b: Some(h) } }
                None => return Err(Hata::Eksik), _ => return self.anlasilmadi(),
            }
        }
        if self.i < self.l.len() { self.anlasilmadi() } else { Ok(v) }
    }
    fn anlasilmadi(&self) -> Sonuc {
        match &self.l[self.i] {
            Bilinmez(s) if self.i + 1 == self.l.len() && (birim::basi_mi(s) || SOZLER.iter().any(|(a, _)| a.starts_with(&birim::kucuk(s)))) => Err(Hata::Eksik),
            Bilinmez(s) => Err(Hata::Soz(format!("“{s}” bilinmiyor"))),
            Birim(_) if self.i == 0 || !matches!(self.l[self.i - 1], Birim(_)) => soz("Birimin önüne sayı yaz"),
            Birim(b) => Err(Hata::Soz(format!("Çevirmek için “kaç {}” yaz", b.ad))),
            Im(')') => soz("Fazladan ) var"),
            Sayi(_) | Islev(_) | Im('(' | 'π' | 'e' | '√' | 'y') if self.i > 0 && !matches!(self.l[self.i - 1], Im('+' | '−' | '×' | '÷' | '^' | '(' | '√' | 'm' | '→')) => soz("Araya × koy"),
            _ => soz("İfade anlaşılmadı"),
        }
    }
    fn toplam(&mut self) -> Sonuc {
        let mut v = self.carpim()?;
        while let Some(k) = self.al("+−") {
            self.yuzde = false;
            let mut r = self.carpim()?;
            if self.yuzde && r.b.is_none() { r = carp(v, r, false)? }
            v = topla(v, if k == '−' { Deger { d: r.d.eksile(), ..r } } else { r })?;
        }
        Ok(v)
    }
    fn carpim(&mut self) -> Sonuc {
        let mut v = self.us()?;
        while let Some(k) = self.al("×÷m") {
            let r = self.us()?;
            v = if k == 'm' { let (a, b) = (birimsiz(v)?, birimsiz(r)?); if b.sifir() { return soz("Sıfıra bölünmez") } sade(a.kalan(b))? } else { carp(v, r, k == '÷')? };
            self.yuzde = false;
        }
        Ok(v)
    }
    fn us(&mut self) -> Sonuc {
        let v = self.tekli()?;
        if self.al("^").is_none() { return Ok(v) }
        self.yuzde = false;
        let u = { self.derin += 1; let u = self.us(); self.derin -= 1; birimsiz(u?)? };
        if v.b.is_some() { return match u.tam_sayi() { Some(n @ 1..=3) => (1..n).try_fold(v, |a, _| carp(a, v, false)), _ => soz("Birimli sayının bu kuvveti alınmaz") } }
        if v.d.sifir() && u.eksi_mi() { return soz("Sıfıra bölünmez") }
        if v.d.eksi_mi() && u.tam_sayi().is_none() && !u.kirp().cikar(u).is_some_and(Ondalik::sifir) { return soz("Eksi sayının kesirli kuvveti yok") }
        sade(v.d.us(u))
    }
    fn tekli(&mut self) -> Sonuc {
        self.derin += 1;
        if self.derin > 64 { return soz("İfade çok karışık") }
        let v = self.tekli_ic();
        self.derin -= 1;
        v
    }
    fn tekli_ic(&mut self) -> Sonuc {
        if self.al("−").is_some() { let v = self.tekli()?; return Ok(Deger { d: v.d.eksile(), ..v }) }
        if self.al("√").is_some() { let v = birimsiz(self.tekli()?)?; return if v.eksi_mi() { soz("Eksi sayının karekökü yok") } else { sade(v.karekok()) } }
        if let Some(Islev(f)) = self.l.get(self.i).cloned() { self.i += 1; let v = self.tekli()?; return if f == Islev::Mutlak { Ok(Deger { d: v.d.mutlak(), ..v }) } else { self.islev(f, birimsiz(v)?) } }
        let Some(o) = self.l.get(self.i).cloned() else { return Err(Hata::Eksik) };
        self.i += 1;
        let mut v = match o {
            Sayi(s) => sade(Ondalik::coz(&s))?,
            Im('π') => sade(Some(Ondalik::PI))?, Im('e') => sade(Some(Ondalik::E))?,
            Im('y') => match self.yanit { Some(y) => y, None => return soz("Önceki yanıt yok") },
            Im('%') => match self.l.get(self.i).cloned() { Some(Sayi(s)) => { self.i += 1; self.yuzde = true; sade(sade(Ondalik::coz(&s))?.d.bol(Ondalik::tam(100)))? } None => return Err(Hata::Eksik), _ => { self.i -= 1; return self.anlasilmadi() } },
            Im('(') => { let v = self.toplam()?; if self.al(")").is_none() { return if self.i == self.l.len() { Err(Hata::Eksik) } else { self.anlasilmadi() } } self.yuzde = false; v }
            _ => { self.i -= 1; return self.anlasilmadi() }
        };
        if let (None, Some(Birim(b))) = (v.b, self.l.get(self.i)) { v.b = Some(b); self.i += 1 }
        while let Some(k) = self.al("%!") {
            let d = birimsiz(v)?;
            v = if k == '%' { self.yuzde = true; sade(d.bol(Ondalik::tam(100)))? } else {
                match d.tam_sayi() { Some(n @ 0..=27) => sade((2..=n as u64).try_fold(Ondalik::tam(1), |a, x| a.carp(Ondalik::tam(x))))?, Some(28..) => return soz(BUYUK), _ => return soz("Faktöriyel, eksi olmayan tam sayı ister") }
            };
        }
        Ok(v)
    }
    fn islev(&self, f: Islev, d: Ondalik) -> Sonuc {
        let x = d.f64();
        let don = |y: f64| sade(Ondalik::yaklasik(if self.radyan { y } else { y.to_degrees() }));
        match f {
            Islev::Ln | Islev::Log if x <= 0.0 => soz("Logaritma sıfırdan büyük sayı ister"),
            Islev::Ln => sade(Ondalik::yaklasik(x.ln())), Islev::Log => sade(Ondalik::yaklasik(x.log10())),
            Islev::Asin | Islev::Acos if x.abs() > 1.0 => soz("−1 ile 1 arasında sayı ister"),
            Islev::Asin => don(x.asin()), Islev::Acos => don(x.acos()), Islev::Atan => don(x.atan()),
            _ => {
                // derecede tam turlar ondalıkla atılır: sin 180° tam 0
                let a = if self.radyan { x } else { d.kalan(Ondalik::tam(360)).unwrap_or_default().f64().to_radians() };
                let (s, c) = a.sin_cos();
                match f { Islev::Sin => sade(Ondalik::yaklasik(s)), Islev::Cos => sade(Ondalik::yaklasik(c)), _ if c.abs() < 1e-15 => soz("Bu açının tanjantı yok"), _ => sade(Ondalik::yaklasik(s / c)) }
            }
        }
    }
}

/// Bağlam: açı birimi ve son yanıt ("yanıt" sözcüğü tam duyarlıkla bunu kullanır).
#[derive(Clone, Copy, Debug, Default)]
pub struct Baglam { pub radyan: bool, pub yanit: Option<Deger> }

pub fn coz(ifade: &str, b: &Baglam) -> Sonuc {
    let l = ayir(ifade)?;
    if l.is_empty() { return Err(Hata::Bos) }
    Cozucu { l, i: 0, radyan: b.radyan, yanit: b.yanit, yuzde: false, derin: 0 }.tumu()
}
/// Yarım ifadenin tamamlanmış hali: sondaki işleçler atılır, açık ayraçlar kapanır ("2×(3+4+" → "2×(3+4)").
pub fn tamamla(ifade: &str) -> String {
    let s = ifade.trim_end_matches(|c: char| c.is_whitespace() || "+-−–*×·/÷:^√(,.".contains(c));
    let acik = s.matches('(').count().saturating_sub(s.matches(')').count());
    format!("{s}{}", ")".repeat(acik))
}
/// Açı kullanan bir işlev var mı?
pub fn aci_var(ifade: &str) -> bool { ayir(ifade).is_ok_and(|l| l.iter().any(|o| matches!(o, Islev(Islev::Sin | Islev::Cos | Islev::Tan | Islev::Asin | Islev::Acos | Islev::Atan)))) }

/// Başlatıcı için: "12*3+%8" → "38,88"; ifade değilse / hesaplanamıyorsa None. Yarım kalan ("12*3+", "(2+3") tamamlanmış sayılır.
/// Yapıştırılan binlik ayırıcılar (1.234,5 / 1,234.5) hesap makinesindeki gibi okunur.
pub fn hesapla(ifade: &str) -> Option<String> {
    if ifade.len() > 1024 { return None } // başlatıcıya yapıştırılan uzun metin
    let t = tamamla(&super::yazim::duzelt(ifade, 0).0);
    let l = ayir(&t).ok()?;
    let islem = l.iter().enumerate().any(|(i, o)| matches!(o, Islev(_) | Im('+' | '×' | '÷' | '^' | '√' | '!' | '%' | 'm' | '→')) || i > 0 && *o == Im('−'));
    if !islem || !l.iter().any(|o| matches!(o, Sayi(_) | Im('π' | 'e'))) { return None }
    coz(&t, &Baglam::default()).ok().map(|d| d.yaz())
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn h(s: &str) -> String { match coz(s, &Baglam::default()) { Ok(d) => d.yaz(), Err(Hata::Soz(s)) => format!("! {s}"), Err(Hata::Eksik) => "…".into(), Err(Hata::Bos) => String::new() } }
    /// Rastgele dizilen parçalar: hiçbir ifade çökmez, bitmeyen hesap yoktur, düzeltme imleci karakter ortasında bırakmaz.
    #[test] fn rastgele_ifade() {
        use super::super::yazim::*;
        let p: Vec<&str> = "0 1 9 99999999999999999999 0,000000000000000000000001 , . ( ) + - − × * / ÷ ^ ! % √ ² ³ ⁻¹ π e sin( cos⁻¹( tan ln( log( mod yanıt km m² L sa dk °C °F kg GB İ ı ş ₺ 😀 10^28 → = ' ’".split(' ').chain([" ", "\u{a0}", "km/sa"]).collect();
        let mut t = 0x9E37_79B9_7F4A_7C15u64;
        let mut r = |n: usize| { t ^= t << 13; t ^= t >> 7; t ^= t << 17; (t >> 20) as usize % n };
        let bas = std::time::Instant::now();
        for _ in 0..60_000 {
            let s: String = (0..1 + r(9)).map(|_| p[r(p.len())]).collect();
            let sinir: Vec<usize> = s.char_indices().map(|x| x.0).chain([s.len()]).collect();
            let i = sinir[r(sinir.len())];
            let (d, k) = duzelt(&s, i); assert!(d.is_char_boundary(k), "{s:?} {i} → {d:?} {k}");
            let (y, k) = isaret(&s, i); assert!(y.is_char_boundary(k), "{s:?}");
            let _ = (eklenecek(&s[..i], p[r(p.len())]), birim_ekle(&s, "km"), tamamla(&s), aci_var(&s), hesapla(&s));
            for radyan in [true, false] { if let Ok(v) = coz(&s, &Baglam { radyan, ..Baglam::default() }) { let _ = (v.yaz(), v.yalin()); if let Some(b) = v.b { birim::oneriler(v.d, b); } } }
        }
        assert!(bas.elapsed().as_secs() < 60, "{:?}", bas.elapsed());
    }
    /// Eski sürümün 1.474 ifadesi. vektor.txt'de bilerek değişen 28 satır yenidir: tam üs ve kök artık tam (eskisi 99,99² = 9.998,000099999999), "%18" yazımı geçerli.
    #[test] fn eski_surumle_ayni() {
        let mut n = 0;
        let mut fark = Vec::new();
        for s in include_str!("vektor.txt").lines() {
            let Some((i, b)) = s.split_once('\t') else { continue };
            let c = coz(i, &Baglam::default()).map_or("null".to_string(), |d| d.yaz());
            n += 1;
            if c != b { fark.push(format!("{i}\t{b}\t{c}")) }
        }
        assert!(fark.is_empty() && n > 1400, "{} / {n} farklı; ilk 40:\n{}", fark.len(), fark.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }
    #[test] fn yeni_islevler() {
        for (i, b) in [
            ("99,99^2", "9.998,0001"), ("10^28", "10.000.000.000.000.000.000.000.000.000"), ("200+%10", "220"), ("%18×50", "9"), ("5!", "120"), ("3²+4²", "25"), ("17 mod 5", "2"), ("sin 30", "0,5"), ("sin(180)", "0"), ("cos 60+tan 45", "1,5"), ("asin 1", "90"), ("log 1000", "3"), ("ln e", "1"), ("|", "! “|” burada kullanılmaz"),
            ("12 km kaç mil", "7,456454 mil"), ("12 km → m", "12.000 m"), ("5 km + 300 m", "5,3 km"), ("3 m × 4 m", "12 m²"), ("120 km ÷ 2 sa", "60 km/sa"), ("20 C kaç F", "68 °F"), ("100 km/h kaç m/s", "27,777778 m/sn"), ("5 m2 + 1 m^2", "6 m²"), ("(3 m)^2", "9 m²"), ("5 km + %10", "5,5 km"), ("2 deniz mili kaç km", "3,704 km"), ("8 GB ÷ 100 MB", "81,92"), ("4x5", "20"), ("0,5 mm kaç km", "0,0000005 km"),
            ("5 km + 3 kg", "! km ile kg toplanmaz"), ("5 km + 3", "! Birimli ve birimsiz sayı toplanmaz"), ("5 km kaç kg", "! km → kg çevrilmez"), ("5 kaç kg", "! Çevrilecek sayının birimi yok"), ("2 kg × 3 m", "! kg ile m çarpılmaz"), ("5 km mil", "! Çevirmek için “kaç mil” yaz"),
            ("1÷0", "! Sıfıra bölünmez"), ("√-4", "! Eksi sayının karekökü yok"), ("2π", "! Araya × koy"), ("2(3)", "! Araya × koy"), ("10^29", "! Sayı çok büyük"), ("28!", "! Sayı çok büyük"), ("tan 90", "! Bu açının tanjantı yok"), ("2+3)", "! Fazladan ) var"), ("5 zz", "! “zz” bilinmiyor"), ("yanıt+1", "! Önceki yanıt yok"), ("(−8)^0,5", "! Eksi sayının kesirli kuvveti yok"), ("1,2,3", "! Sayıda birden çok virgül var"),
            ("2+", "…"), ("(2+3", "…"), ("12 k", "…"), ("12 km kaç", "…"), ("12 km kaç kilom", "…"), ("si", "…"), (",", "…"), ("", ""),
        ] { assert_eq!(h(i), b, "{i}") }
        let y = Some(Deger { d: Ondalik::tam(1).bol(Ondalik::tam(3)).unwrap(), b: None });
        assert_eq!(coz("yanıt×3", &Baglam { yanit: y, radyan: false }).unwrap().yaz(), "1");
        assert_eq!(coz("sin(π÷2)", &Baglam { radyan: true, yanit: None }).unwrap().yaz(), "1");
        assert!(matches!(coz(&"(".repeat(200), &Baglam::default()), Err(Hata::Soz(_)))); assert!(matches!(coz(&"−".repeat(300), &Baglam::default()), Err(Hata::Soz(_)))); assert!(matches!(coz(&"2^".repeat(120), &Baglam::default()), Err(_)));
    }
    #[test] fn baslatici_icin() {
        for (i, b) in [("12*3+%8", Some("38,88")), ("2+2", Some("4")), ("12*3+", Some("36")), ("(2+3", None), ("(2+3)*(4", Some("20")), ("6700*0.03", Some("201")), ("1250", None), ("-5", None), ("firefox", None), ("7-zip", None), ("7-", None), ("c++", None), ("e", None), ("12 km kaç mil", Some("7,456454 mil")), ("√16", Some("4")), ("1/0", None), ("", None), ("not defteri", None), ("5 km", None), ("sin 30", Some("0,5")), ("1.234,5*2", Some("2.469")), ("1,234.5*2", Some("2.469")), ("2*p", Some("6,28318530718")), ("mp3", None), ("p2p", None), ("a-b", None), ("2p", None)] {
            let b = if i == "(2+3" { Some("5") } else { b };
            assert_eq!(hesapla(i).as_deref(), b, "{i}")
        }
    }
    #[test] fn yarim_ifade() { assert_eq!(tamamla("2×(3+4+"), "2×(3+4)"); assert_eq!(tamamla("5−("), "5"); assert!(aci_var("2×sin(3") && !aci_var("5 km")); }
}
