//! Yazılanı düzeltme: `*` → ×, `.` → virgül, p → π, yapıştırılan binlik noktaları; ekrandaki tuşların ekledikleri. Bayt konumlu imleçle birlikte.
use super::motor;

fn harf(c: Option<char>) -> bool { c.is_some_and(|c| c.is_alphabetic() && c != 'π') }
/// 1.234.567 ya da 1.234,5: noktaları kuşkusuz binlik ayırıcı; İngilizce yazımda (1,234.56, 1,234,567) virgülleri. Atılacak ayırıcıyı verir.
fn binlik(s: &str) -> Option<char> {
    let rakam = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    [('.', ','), (',', '.')].into_iter().find(|&(g, o)| {
        let (tam, kesir) = s.split_once(o).map_or((s, None), |(a, b)| (a, Some(b)));
        let l: Vec<&str> = tam.split(g).collect();
        // "1,234." yazılmakta olan bir Türkçe sayı da olabilir: İngilizce yazım ancak kesri de varsa kuşkusuzdur
        l.len() > 1 && (l.len() > 2 || kesir.is_some()) && (1..=3).contains(&l[0].len()) && rakam(l[0]) && l[1..].iter().all(|x| x.len() == 3 && rakam(x)) && kesir.is_none_or(|k| rakam(k) && (g == '.' || !k.is_empty()))
    }).map(|x| x.0)
}
/// Düzeltilmiş metin ve imlecin yeni yeri.
pub fn duzelt(s: &str, imlec: usize) -> (String, usize) {
    let (mut y, mut yeni) = (String::with_capacity(s.len() + 8), None);
    let mut i = 0;
    while let Some(c) = s[i..].chars().next() {
        if yeni.is_none() && i >= imlec { yeni = Some(y.len()) }
        let (once, kalan) = (y.chars().next_back(), &s[i + c.len_utf8()..]);
        let sonra = |n: usize| kalan.chars().nth(n);
        if c.is_ascii_digit() {
            let son = s[i..].find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map_or(s.len(), |k| i + k);
            if let Some(g) = binlik(&s[i..son]) { for (k, c) in s[i..son].char_indices() { if yeni.is_none() && i + k >= imlec { yeni = Some(y.len()) } if c != g { y.push(if c == '.' { ',' } else { c }) } } i = son; continue }
        }
        i += c.len_utf8();
        match c {
            '*' | '·' => y.push('×'), '.' => y.push(','), '-' | '–' => y.push('−'),
            '>' if once == Some('−') => { y.pop(); y.push('→') }
            '/' if !harf(y.trim_end().chars().next_back()) => y.push('÷'),
            'p' | 'P' if !harf(once) && !harf(sonra(0)) => y.push('π'),
            'p' | 'P' if !harf(once) && sonra(0) == Some('i') && !harf(sonra(1)) => { y.push('π'); i += 1 }
            'π' if sonra(0) == Some('i') && !harf(sonra(1)) => { y.push('π'); i += 1 }
            'π' if harf(sonra(0)) => y.push('p'), // "pound" yazılıyormuş
            c if c.is_alphanumeric() || "+−×÷^()%√!π→,°²³/:".contains(c) => y.push(c),
            c if c.is_whitespace() => if !y.is_empty() && once != Some(' ') { y.push(' ') },
            _ => {}
        }
    }
    let n = y.len();
    (y, yeni.unwrap_or(n).min(n))
}
fn islec(c: Option<char>) -> bool { c.is_none_or(|c| "+−×÷^(√→".contains(c)) }
/// Tuşun ekleyeceği: "2" ile "π" arasına çarpı koyar.
pub fn eklenecek(once: &str, tus: &str) -> String {
    let (o, t) = (once.trim_end().chars().next_back(), tus.chars().next().unwrap_or(' '));
    let carpilir = if t.is_ascii_digit() { o.is_some_and(|c| ")%!π".contains(c)) } else { (t.is_alphabetic() || "(√π".contains(t)) && !islec(o) && o != Some(',') };
    if carpilir { format!("×{tus}") } else { tus.into() }
}
/// ±: imlecin solundaki terimin (sayı, birimli sayı, ayraç, işlev) işaretini çevirir.
pub fn isaret(s: &str, imlec: usize) -> (String, usize) {
    let once: Vec<(usize, char)> = s[..imlec].char_indices().collect();
    let mut i = once.len();
    let mut derin = 0;
    while i > 0 {
        let c = once[i - 1].1;
        match c { ')' => derin += 1, '(' if derin > 0 => derin -= 1, _ if derin > 0 => {} c if c.is_alphanumeric() || ",%!√ °²³".contains(c) => {} _ => break }
        i -= 1;
    }
    while once.get(i).is_some_and(|x| x.1 == ' ') { i += 1 }
    let b = once.get(i).map_or(imlec, |x| x.0);
    let eksi = i > 0 && once[i - 1].1 == '−' && islec(s[..once[i - 1].0].trim_end().chars().next_back());
    if eksi { let e = once[i - 1].0; (format!("{}{}", &s[..e], &s[b..]), imlec - '−'.len_utf8()) } else { (format!("{}−{}", &s[..b], &s[b..]), imlec + '−'.len_utf8()) }
}
/// "12 km" + "mil" → "12 km kaç mil"; birimi olmayan sayıya birimi ekler.
pub fn birim_ekle(s: &str, ad: &str) -> String {
    let govde = s.rfind(" kaç ").or_else(|| s.rfind('→')).map_or(s, |i| &s[..i]).trim_end();
    if motor::coz(govde, &Default::default()).is_ok_and(|d| d.b.is_some()) { format!("{govde} kaç {ad}") } else { format!("{} {ad}", s.trim_end()) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn d(s: &str) -> String { duzelt(s, s.len()).0 }
    #[test] fn duzeltme() {
        for (a, b) in [("2*3-1/4", "2×3−1÷4"), ("2.5", "2,5"), ("1.234,56+1.234.567", "1234,56+1234567"), ("1.250", "1,250"), ("1.25,5", "1,25,5"), ("2×p", "2×π"), ("pi/2", "π÷2"), ("πi", "π"), ("πo", "po"), ("5 km/sa", "5 km/sa"), ("5  &km", "5 km"), ("5 km->", "5 km→"), (" 3", "3"), ("₺1.250,50", "1250,50"), ("5 kp", "5 kp"),
            // İngilizce yazım: virgül binlik, nokta ondalık (yalnız kuşkusuz olduğunda)
            ("1,234.56", "1234,56"), ("$1,234,567.5+1", "1234567,5+1"), ("1,234,567", "1234567"), ("1,234", "1,234"), ("1,234.", "1,234,"), ("12,34.5", "12,34,5"), ("1,234.5.6", "1,234,5,6")] { assert_eq!(d(a), b, "{a}") }
        assert_eq!(duzelt("1,234.5+1", 7), ("1234,5+1".into(), 6));
        assert_eq!(duzelt("2*3", 2), ("2×3".into(), 3)); assert_eq!(duzelt("2*3", 0).1, 0); assert_eq!(duzelt("1.234,5+1", 8).0, "1234,5+1"); assert_eq!(duzelt("1.234,5+1", 7).1, 6);
    }
    #[test] fn tuslar() { for (o, t, b) in [("2", "π", "×π"), ("", "π", "π"), ("2+", "(", "("), ("(2)", "3", "×3"), ("2", "3", "3"), ("2", "sin(", "×sin("), ("√", "4", "4"), ("π", "yanıt", "×yanıt")] { assert_eq!(eklenecek(o, t), b) } }
    #[test] fn isaret_degistir() {
        for (a, b) in [("", "−"), ("5", "−5"), ("200+10", "200+−10"), ("5−3", "5−−3"), ("2×(3+4)", "2×−(3+4)"), ("sin(30)", "−sin(30)"), ("5 km + 3 km", "5 km + −3 km"), ("√9", "−√9")] { let (y, i) = isaret(a, a.len()); assert_eq!((y.as_str(), i), (b, b.len())); if !a.is_empty() { assert_eq!(isaret(&y, i).0, a) } }
    }
    #[test] fn birim() { assert_eq!(birim_ekle("12", "km"), "12 km"); assert_eq!(birim_ekle("12 km", "mil"), "12 km kaç mil"); assert_eq!(birim_ekle("12 km kaç mil", "m"), "12 km kaç m"); }
}
