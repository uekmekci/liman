//! Yazı biçimleri (boyut, tarih, tür) ve ad karşılaştırma: süzme, yazarak bulma.
use crate::gok;

/// "81 KB", "71,5 KB", "82,03 GB"
pub fn boyut(b: u64) -> String {
    let y = |v: f64, basamak: usize, birim: &str| { let s = format!("{v:.basamak$}"); format!("{} {birim}", s.trim_end_matches('0').trim_end_matches('.').replace('.', ",")) };
    match b { 0..1024 => format!("{b} B"), 1024..1_048_576 => y(b as f64 / 1024.0, 1, "KB"), 1_048_576..1_073_741_824 => y(b as f64 / 1_048_576.0, 1, "MB"), 1_073_741_824..1_099_511_627_776 => y(b as f64 / 1_073_741_824.0, 2, "GB"), _ => y(b as f64 / 1_099_511_627_776.0, 2, "TB") }
}
/// Dar yer için: "82 GB", "1,2 TB"
pub fn kisa_boyut(b: u64) -> String { if b < 1 << 30 { boyut(b) } else if b < 1 << 40 { format!("{} GB", b >> 30) } else { boyut(b / (1 << 40) * (1 << 40) + (b % (1 << 40)) / (103 << 30) * (103 << 30)) } }
/// "1.234.567"
pub fn sayi(n: u64) -> String { let s = n.to_string(); let mut y = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { y.push('.') } y.push(c) } y }

const AYLAR: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
/// FILETIME → "Bugün 14:32", "Dün 09:10", "20 Ara 2026 17:58"; bilinmiyorsa boş.
pub fn tarih(f: i64) -> String {
    if f <= 0 { return String::new() }
    let u = f / 10_000_000 - 11_644_473_600;
    let (t, b) = (gok::yerel(u), gok::yerel(gok::unix()));
    let gun = |t: &(u16, u16, u16, u16, u16, u16, u16)| (t.0, t.1, t.2);
    if gun(&t) == gun(&b) { return format!("Bugün {:02}:{:02}", t.4, t.5) }
    if gun(&t) == gun(&gok::yerel(gok::unix() - 86_400)) { return format!("Dün {:02}:{:02}", t.4, t.5) }
    format!("{} {} {} {:02}:{:02}", t.2, AYLAR[(t.1.clamp(1, 12) - 1) as usize], t.0, t.4, t.5)
}
/// "TXT dosyası", "Dosya"
pub fn tur(uzanti: &str) -> String { let u = uzanti.trim_start_matches('.'); if u.is_empty() { "Dosya".into() } else { format!("{} dosyası", u.to_uppercase()) } }

fn kucuk(c: char) -> char { match c { 'A'..='Z' if c != 'I' => (c as u8 + 32) as char, 'I' | 'İ' | 'ı' => 'i', '\0'..='\x7f' => c, _ => c.to_lowercase().next().unwrap_or(c) } }
fn yalin(c: char) -> char { match c { 'ç' => 'c', 'ğ' => 'g', 'ö' => 'o', 'ş' => 's', 'ü' | 'û' => 'u', 'â' => 'a', 'î' => 'i', _ => c } }
/// Aranacak metin. Büyük-küçük harf ve ı/i ayrımı yok; "calisma" yazan "çalışma"yı da bulur, "ş" yazan yalnız ş'yi.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aranan(Vec<char>);
impl Aranan {
    pub fn yeni(m: &str) -> Aranan { Aranan(m.trim().chars().map(kucuk).collect()) }
    pub fn bos(&self) -> bool { self.0.is_empty() }
    fn burada(&self, s: &str) -> Option<usize> { let mut i = s.char_indices(); for a in &self.0 { let k = kucuk(i.next()?.1); if k != *a && yalin(k) != *a { return None } } Some(s.len() - i.as_str().len()) }
    pub fn basinda(&self, ad: &str) -> bool { self.burada(ad).is_some() }
    /// İlk geçtiği yer (bayt aralığı).
    pub fn yeri(&self, ad: &str) -> Option<(usize, usize)> { if self.bos() { return None } ad.char_indices().find_map(|(i, _)| self.burada(&ad[i..]).map(|n| (i, i + n))) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn boyutlar() {
        assert_eq!([0, 1023, 1024, 73_216, 82_944, 5 << 20, 88_080_000_000, 2 << 40].map(boyut), ["0 B", "1023 B", "1 KB", "71,5 KB", "81 KB", "5 MB", "82,03 GB", "2 TB"]);
        assert_eq!([7, 1000, 1_234_567].map(sayi), ["7", "1.000", "1.234.567"]);
        assert_eq!([tur(".ini"), tur(""), tur(".7z")], ["INI dosyası", "Dosya", "7Z dosyası"]);
    }
    #[test] fn tarihler() {
        // 23 Aralık 2026'nın bu bilgisayarın saat dilimindeki gece yarısı
        let gece = { let u = 1_798_027_200; let t = gok::yerel(u); u - t.4 as i64 * 3600 - t.5 as i64 * 60 };
        let gun = gok::yerel(gece).2 as i64;
        gok::ani_sabitle(Some(gece + 15 * 3600));
        let f = |s: i64| tarih((gece + s + 11_644_473_600) * 10_000_000);
        assert_eq!([f(12 * 3600), f(-6 * 3600), f((20 - gun) * 86_400 + 17 * 3600 + 58 * 60), tarih(0)], ["Bugün 12:00", "Dün 18:00", "20 Ara 2026 17:58", ""]);
        gok::ani_sabitle(None);
    }
    #[test] fn arama() {
        let v = |a: &str, s: &str| Aranan::yeni(a).yeri(s).is_some();
        assert!(v("image", "IMAGE.JPG") && v("IŞIK", "ışık.txt") && v("İzmir", "izmir") && v("calisma", "Çalışma.doc") && v("ış", "ALIŞ"));
        assert!(!v("ş", "su") && !v("abc", "ab") && !v("", "a"));
        assert_eq!(Aranan::yeni("ğ").yeri("dağ"), Some((2, 4)));
        assert!(Aranan::yeni("ça").basinda("ÇAY") && !Aranan::yeni("ay").basinda("çay"));
    }
}
