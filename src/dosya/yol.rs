//! Yollar metindir: `C:\…`, `\\sunucu\pay\…`, `ftp://…`, `wbd:pc` (Bu bilgisayar), `wbd:ag` (Ağ). Buradaki hiçbir işlev diske ya da ağa bakmaz.
use windows::{Win32::System::Environment::ExpandEnvironmentStringsW, core::HSTRING};

pub const PC: &str = "wbd:pc";
pub const AG: &str = "wbd:ag";

fn basi(y: &str, on: &str) -> bool { y.get(..on.len()).is_some_and(|b| b.eq_ignore_ascii_case(on)) }
pub fn ftp(y: &str) -> bool { basi(y, "ftp://") || basi(y, "ftps://") }
/// `\\bilgisayar` (paylaşım adı yok).
pub fn sunucu(y: &str) -> bool { y.starts_with(r"\\") && { let a = y.trim_matches('\\'); !a.is_empty() && !a.contains('\\') } }
/// Dosya sistemi yolu değil: varlık denetimi, boş alan, izleme ve küçük resim yok.
pub fn sanal(y: &str) -> bool { y == PC || y == AG || ftp(y) || sunucu(y) }
/// Yalnız gezilen listeler: içlerine dosya konmaz, dosya işlemi yapılmaz.
pub fn liste(y: &str) -> bool { y == PC || y == AG || sunucu(y) }
/// Sürücü harfinin kökü: `C:\`.
pub fn kok(y: &str) -> bool { let b = y.as_bytes(); b.len() == 3 && b[1] == b':' && b[2] == b'\\' }
/// Harfli yolun sürücüsü (`C:\`).
pub fn surucu(y: &str) -> Option<&str> { y.get(..3).filter(|k| kok(k)) }

/// (kök, klasör): `ftp://ali@s:21/a/b` → (`ftp://ali@s:21`, `/a/b`).
pub fn ftp_ayir(y: &str) -> (&str, &str) { let b = y.find("://").map_or(0, |i| i + 3); let k = y[b..].find('/').map_or(y.len(), |i| b + i); (&y[..k], y[k..].trim_end_matches('/')) }

/// Üst klasör. Kökler: sürücü ve Ağ → Bu bilgisayar, sunucu ve FTP kökü → Ağ.
pub fn ust(y: &str) -> String {
    if y == PC || y == AG || kok(y) { return PC.into() }
    if ftp(y) { let (k, p) = ftp_ayir(y); return match p.rfind('/') { Some(i) => format!("{k}{}", &p[..i]), None => AG.into() } }
    if sunucu(y) { return AG.into() }
    let k = y.trim_end_matches('\\');
    match k.rfind('\\') { Some(2) if k.as_bytes()[1] == b':' => k[..3].into(), Some(i) if i > 1 => k[..i].into(), _ => PC.into() }
}
/// Kökten yola: `C:\a` → [`wbd:pc`, `C:\`, `C:\a`].
pub fn zincir(y: &str) -> Vec<String> { let mut l = vec![y.to_string()]; while l.last().is_some_and(|s| s != PC) && l.len() < 200 { let u = ust(&l[l.len() - 1]); l.push(u) } l.reverse(); l }
/// Görünen ad: son parça.
pub fn ad(y: &str) -> &str {
    match y { PC => return "Bu bilgisayar", AG => return "Ağ", _ => {} }
    if ftp(y) { let (k, p) = ftp_ayir(y); return if p.is_empty() { &k[k.find("://").map_or(0, |i| i + 3)..] } else { &p[p.rfind('/').map_or(0, |i| i + 1)..] } }
    if kok(y) { return &y[..2] }
    if sunucu(y) { return y }
    let k = y.trim_end_matches('\\');
    &k[k.rfind('\\').map_or(0, |i| i + 1)..]
}
pub fn birlestir(klasor: &str, ad: &str) -> String { if ftp(klasor) { format!("{}/{ad}", klasor.trim_end_matches('/')) } else { format!("{}\\{ad}", klasor.trim_end_matches('\\')) } }
/// Aynı yer mi (büyük-küçük harf ve sondaki ayraç önemsiz)?
pub fn ayni(a: &str, b: &str) -> bool { let k = |s: &str| s.trim_end_matches(['\\', '/']).to_lowercase(); a == b || k(a) == k(b) }
/// `y`, `ustu`nün içinde ya da kendisi mi?
pub fn icinde(y: &str, ustu: &str) -> bool { ayni(y, ustu) || y.get(..ustu.len()).is_some_and(|b| b.to_lowercase() == ustu.to_lowercase()) && (ustu.ends_with(['\\', '/']) || y[ustu.len()..].starts_with(['\\', '/'])) }
/// Noktasıyla birlikte uzantı (".txt"); yoksa boş. ".gitignore" bütünüyle uzantıdır.
pub fn uzanti(ad: &str) -> &str { let b = ad.rfind(['\\', '/']).map_or(0, |i| i + 1); ad[b..].rfind('.').filter(|i| b + i + 1 < ad.len()).map_or("", |i| &ad[b + i..]) }
/// Uzantısız ad; yeniden adlandırırken seçilen bölüm.
pub fn govde(ad: &str) -> &str { let u = uzanti(ad); if u.len() == ad.len() { ad } else { &ad[..ad.len() - u.len()] } }

/// Adres kutusundan (ya da dışarıdan) gelen metni yola çevirir. `simdi`: göreli yazılanın başlangıcı. Parola adrese girmez; giriş sayfası sorar.
pub fn coz(m: &str, simdi: &str) -> String {
    let m = m.trim().trim_matches('"').trim();
    let mut m = if m.contains('%') && !ftp(m) { genislet(m) } else { m.to_string() };
    if m.is_empty() || m == PC { return PC.into() }
    if m == AG || m == "::ag" || matches!(m.as_str(), "ağ" | "Ağ" | "AĞ" | "aĞ") { return AG.into() }
    if basi(&m, "ftp.") { m.insert_str(0, "ftp://") }
    if ftp(&m) { return ftp_duzelt(&m) }
    if basi(&m, "file:///") { m = m[8..].into() }
    if basi(&m, "file://") { m = m[5..].into() }
    if basi(&m, r"\\?\UNC\") { m.replace_range(2..8, "") } else if m.starts_with(r"\\?\") { m = m[4..].into() } // uzun yol yazımı
    if m.starts_with(r"\\") || m.starts_with("//") { let y = m.replace('/', "\\"); let y = y.trim_end_matches('\\'); return if y.len() <= 2 { AG.into() } else { y.into() } }
    m = m.replace('/', "\\");
    let b = m.as_bytes();
    if b.len() == 2 && b[1] == b':' { m.push('\\') }
    let harfli = m.len() > 2 && m.as_bytes()[1] == b':' && m.as_bytes()[2] == b'\\';
    if !harfli { m = if sanal(simdi) { return m } else if m.starts_with('\\') { format!("{}{}", surucu(simdi).unwrap_or(r"C:\"), m.trim_start_matches('\\')) } else { birlestir(simdi, &m) } }
    let y = std::path::absolute(&m).map_or(m, |y| y.to_string_lossy().into_owned()); // "..", sondaki nokta ve boşluk
    if y.len() > 3 { y.trim_end_matches('\\').into() } else { y[..1].to_uppercase() + &y[1..] }
}
fn ftp_duzelt(m: &str) -> String {
    let b = m.find("://").unwrap_or(0) + 3;
    let (k, p) = ftp_ayir(m);
    let (kim, yer) = k[b..].rfind('@').map_or(("", &k[b..]), |i| (&k[b..b + i], &k[b + i + 1..]));
    let kim = kim.split(':').next().unwrap_or("");
    format!("{}{}{}{}{p}", m[..b].to_lowercase(), kim, if kim.is_empty() { "" } else { "@" }, yer.to_lowercase())
}
/// Adreste parola yazılıysa ham adres: oturumu açan taraf bir kez görsün.
pub fn parolali(m: &str) -> Option<String> { let m = m.trim().trim_matches('"'); let k = if ftp(m) { ftp_ayir(m).0 } else { return None }; let k = &k[k.find("://")? + 3..]; k[..k.rfind('@')?].contains(':').then(|| m.to_string()) }
fn genislet(m: &str) -> String {
    let (k, mut b) = (HSTRING::from(m), vec![0u16; 32_768]);
    let n = unsafe { ExpandEnvironmentStringsW(&k, Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { m.into() } else { String::from_utf16_lossy(&b[..n - 1]) }
}
/// Win32 çağrıları için: uzun yollarda `\\?\` öneki.
pub fn genis(y: &str) -> HSTRING {
    if y.len() < 240 && y.encode_utf16().count() < 240 || y.starts_with(r"\\?\") { return HSTRING::from(y) }
    HSTRING::from(match y.strip_prefix(r"\\") { Some(k) => format!(r"\\?\UNC\{k}"), None => format!(r"\\?\{y}") })
}
/// Windows'un dosya adında kabul etmediği bir şey varsa açıklaması.
pub fn ad_hatasi(a: &str) -> Option<&'static str> {
    let ilk = a.split('.').next().unwrap_or("").trim_end().to_uppercase();
    if a.trim().is_empty() { Some("Ad boş olamaz") }
    else if a.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || a.chars().any(|c| (c as u32) < 32) { Some("Adda şunlar kullanılamaz:  \\ / : * ? \" < > |") }
    else if a.ends_with(['.', ' ']) { Some("Ad nokta ya da boşlukla bitemez") }
    else if matches!(ilk.as_str(), "CON" | "PRN" | "AUX" | "NUL") || ilk.len() == 4 && (ilk.starts_with("COM") || ilk.starts_with("LPT")) && ilk.as_bytes()[3].is_ascii_digit() { Some("Bu adı Windows kendisi için ayırmış") }
    else { None }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn z(y: &str) -> String { zincir(y).join("|") }
    #[test] fn turler() {
        assert!(sunucu(r"\\pc") && sunucu(r"\\pc\") && !sunucu(r"\\pc\ortak") && !sunucu(r"C:\") && !sunucu(r"\\"));
        assert!(ftp("FTP://x") && ftp("ftps://x") && !ftp("ftp.x") && !ftp("ğ"));
        assert_eq!(uzanti("a.b.txt"), ".txt"); assert_eq!(uzanti("nokta."), ""); assert_eq!(uzanti(".gitignore"), ".gitignore"); assert_eq!(uzanti(r"x.y\dosya"), "");
        assert_eq!(govde("rapor.son.pdf"), "rapor.son"); assert_eq!(govde(".gitignore"), ".gitignore"); assert_eq!(govde("klasör"), "klasör");
        assert_eq!(surucu(r"D:\a"), Some(r"D:\")); assert_eq!(surucu(r"\\p\o"), None);
    }
    #[test] fn zincirler() {
        assert_eq!(z("ftp://s/a/b"), "wbd:pc|wbd:ag|ftp://s|ftp://s/a|ftp://s/a/b");
        assert_eq!(z(r"\\pc\ortak\x"), r"wbd:pc|wbd:ag|\\pc|\\pc\ortak|\\pc\ortak\x");
        assert_eq!(z(r"C:\a\b"), r"wbd:pc|C:\|C:\a|C:\a\b");
        assert_eq!(z(PC), PC); assert_eq!(ust(r"Z:\"), PC);
        assert_eq!([ad(r"C:\"), ad(r"C:\a\Belgeler"), ad(r"\\pc"), ad(r"\\pc\ortak"), ad("ftp://ali@s:2121"), ad("ftp://s/a/b"), ad(AG)], ["C:", "Belgeler", r"\\pc", "ortak", "ali@s:2121", "b", "Ağ"]);
    }
    #[test] fn adres() {
        let c = |m| coz(m, r"C:\Kullanıcı");
        assert_eq!(c(r"\\pc\"), r"\\pc"); assert_eq!(c("//pc/ortak/"), r"\\pc\ortak"); assert_eq!(c("ftp.ornek.org/pub/"), "ftp://ftp.ornek.org/pub"); assert_eq!(c(r"\\"), AG); assert_eq!(c("Ağ"), AG); assert_eq!(c("::ag"), AG);
        assert_eq!(c("FTP://Ali:gizli@Sunucu.Com:2121/a/b/"), "ftp://Ali@sunucu.com:2121/a/b"); assert_eq!(c("ftp://a%20b/x%20y"), "ftp://a%20b/x%20y");
        assert_eq!(c("  \"C:\\Windows\\\" "), r"C:\Windows"); assert_eq!(c("c:"), r"C:\"); assert_eq!(c(""), PC); assert_eq!(c("C:/a/../b"), r"C:\b"); assert_eq!(c("alt"), r"C:\Kullanıcı\alt"); assert_eq!(c("file:///C:/a"), r"C:\a"); assert_eq!(c("file://pc/ortak"), r"\\pc\ortak"); assert_eq!(c(r"\\?\C:\a\b"), r"C:\a\b"); assert_eq!(c(r"\\?\UNC\pc\ortak"), r"\\pc\ortak");
        assert!(!c("%WINDIR%").contains('%')); assert_eq!(c(r"\kök"), r"C:\kök");
        assert_eq!(parolali("ftp://a:b@s/x").as_deref(), Some("ftp://a:b@s/x")); assert_eq!(parolali("ftp://a@s:21/x"), None);
    }
    #[test] fn iliski() {
        assert!(icinde(r"C:\A\b", r"c:\a") && icinde(r"C:\A", r"C:\a\") && !icinde(r"C:\Ab", r"C:\A") && icinde(r"C:\x", r"C:\"));
        assert!(ayni(r"C:\USERS", r"c:\users\") && !ayni(r"C:\a", r"C:\b"));
        assert_eq!(birlestir(r"C:\", "a"), r"C:\a"); assert_eq!(birlestir("ftp://s/", "a"), "ftp://s/a");
        assert!(genis(&format!(r"\\pc\pay\{}", "u".repeat(250))).to_string_lossy().starts_with(r"\\?\UNC\pc\pay"));
        assert!(ad_hatasi("a:b").is_some() && ad_hatasi("Con.txt").is_some() && ad_hatasi("LPT1").is_some() && ad_hatasi("a.").is_some() && ad_hatasi("COMA.txt").is_none() && ad_hatasi("rapor (2).pdf").is_none());
    }
}
