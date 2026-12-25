//! FTP / FTPS istemcisi: adresler, oturum bilgileri (`ftp.txt`, DPAPI), kontrol ve veri bağlantıları, liste ayrıştırma.
//! Adres biçimi: `{ftp|ftps}://[kullanıcı@]sunucu[:kapı]/yol`; adlar ham durur, yol giriş klasörüne görelidir, `//etc` köktendir.
use super::{ortak::*, tls::*, zip_is::{sayfadan, yerelden}, *};
use std::{collections::{HashMap, HashSet}, io::{ErrorKind, Read, Write}, sync::Mutex, time::{Duration, Instant}};
use windows::Win32::{Foundation::{HLOCAL, LocalFree}, Globalization::WideCharToMultiByte, Security::Cryptography::*, Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT}};

// ---------- adres
pub fn ftp_mu(y: &str) -> bool { let b = |o: &str| y.get(..o.len()).is_some_and(|s| s.eq_ignore_ascii_case(o)); b("ftp://") || b("ftps://") }
/// (kök, yol): `ftp://ali@s:21/a/b` → (`ftp://ali@s:21`, `/a/b`).
pub fn bol(y: &str) -> (&str, &str) { let b = y.find("://").map_or(0, |i| i + 3); match y[b..].find('/') { Some(i) => (&y[..b + i], y[b + i..].trim_end_matches('/')), None => (y, "") } }
pub fn sunucu_adi(kok: &str) -> &str { let s = &kok[kok.find("://").map_or(0, |i| i + 3)..]; s.rfind('@').map_or(s, |i| &s[i + 1..]) }
fn kullanici(kok: &str) -> Option<String> { let s = &kok[kok.find("://")? + 3..]; s.rfind('@').map(|i| yuzde_coz(&s[..i])) }
/// (ad, kapı): kapı yoksa 21. `[::1]:2121` de olur.
fn ad_kapi(kok: &str) -> std::result::Result<(String, u16), Hata> {
    let s = sunucu_adi(kok);
    let (ad, kapi) = match s.rfind(':') { Some(i) if !s[i..].contains(']') => (&s[..i], s[i + 1..].parse().map_err(|_| Hata::Ileti("Adresteki kapı numarası geçerli değil".into()))?), _ => (s, 21) };
    let ad = ad.trim_matches(['[', ']']);
    if ad.is_empty() || ad.contains(char::is_whitespace) || kapi == 0 { return Err(Hata::Ileti("Sunucu adresi geçerli değil".into())) }
    Ok((ad.into(), kapi))
}
fn yuzde_coz(s: &str) -> String { let b = s.as_bytes(); let (mut v, mut i) = (Vec::new(), 0); while i < b.len() { if b[i] == b'%' && let Some(h) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(h); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into() }
fn yuzde_yap(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Yazılan adresi düzenler; içindeki parola yalnız bellekte kalır, adreste görünmez.
pub fn duzelt(y: &str) -> String {
    let i = y.find("://").map_or(0, |i| i + 3);
    let (sema, gerisi) = (y[..i].to_lowercase(), &y[i..]);
    let (yetki, yol) = gerisi.split_at(gerisi.find('/').unwrap_or(gerisi.len()));
    let (kim, sunucu) = match yetki.rfind('@') { Some(i) => (Some(&yetki[..i]), &yetki[i + 1..]), None => (None, yetki) };
    let (ad, parola) = match kim.map(|k| k.split_once(':').unwrap_or((k, "\0"))) { Some((a, "\0")) => (Some(a), None), Some((a, p)) => (Some(a), Some(p)), None => (None, None) };
    let kok = format!("{sema}{}{}", ad.filter(|a| !a.is_empty()).map(|a| format!("{a}@")).unwrap_or_default(), sunucu.to_lowercase());
    if let (Some(a), Some(p)) = (ad, parola) { oturum_koy(&kok, &yuzde_coz(a), &yuzde_coz(p)) }
    kok + yol.trim_end_matches('/')
}

// ---------- oturum bilgileri
static OTURUM: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);
const DOSYA: &str = "ftp.txt";
pub fn oturum_koy(kok: &str, k: &str, p: &str) { kilit(&OTURUM).get_or_insert_default().insert(kok.to_lowercase(), (k.into(), p.into())); }
fn blob(v: &[u8]) -> CRYPT_INTEGER_BLOB { CRYPT_INTEGER_BLOB { cbData: v.len() as u32, pbData: v.as_ptr() as _ } }
/// DPAPI: yalnız bu Windows kullanıcısı açabilir.
fn dpapi(v: &[u8], koru: bool) -> Option<Vec<u8>> {
    unsafe {
        let (g, mut c) = (blob(v), CRYPT_INTEGER_BLOB::default());
        if koru { CryptProtectData(&g, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut c) } else { CryptUnprotectData(&g, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut c) }.ok()?;
        let r = std::slice::from_raw_parts(c.pbData, c.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(c.pbData as _)));
        Some(r)
    }
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn b64_yap(v: &[u8]) -> String { v.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(move |i| if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }) }).collect() }
fn b64_coz(s: &str) -> Option<Vec<u8>> { let s = s.trim().trim_end_matches('='); let (mut v, mut n, mut b) = (Vec::new(), 0u32, 0); for c in s.bytes() { n = n << 6 | B64.iter().position(|x| *x == c)? as u32; b += 6; if b >= 8 { b -= 8; v.push((n >> b) as u8) } } Some(v) }
fn kayitli(uyar: impl Fn(&str) -> bool) -> Option<(String, String)> {
    ayar::oku(DOSYA)?.lines().filter_map(|l| { let p: Vec<&str> = l.split('\t').collect(); (p.len() == 2 && uyar(p[0])).then(|| (p[0].to_string(), p[1].to_string())) }).next().and_then(|(k, b)| Some((kullanici(&k).unwrap_or_default(), String::from_utf8(dpapi(&b64_coz(&b)?, false)?).ok()?)))
}
use crate::cekirdek::ayar;
/// `None`: sakla değil, sil. Yazma atomiktir; başka satırlara dokunulmaz.
fn dosyaya(kok: &str, parola: Option<&str>) {
    static TEK: Mutex<()> = Mutex::new(());
    let _t = kilit(&TEK);
    let eski = ayar::oku(DOSYA).unwrap_or_default();
    let mut l: Vec<String> = eski.lines().filter(|l| !l.split('\t').next().is_some_and(|k| k.to_lowercase() == kok.to_lowercase()) && !l.is_empty()).map(|l| l.into()).collect();
    if let Some(p) = parola { if let Some(b) = dpapi(p.as_bytes(), true) { l.push(format!("{kok}\t{}", b64_yap(&b))) } } else if l.len() == eski.lines().count() { return }
    if !ayar::yaz(DOSYA, &l.iter().map(|s| format!("{s}\r\n")).collect::<String>()) { ayar::kaydet_satir("hata.txt", "ftp.txt yazılamadı: FTP oturumu saklanamadı / silinemedi") }
}
pub fn unut(kok: &str) { kilit(&OTURUM).get_or_insert_default().remove(&kok.to_lowercase()); havuzu_bosalt(kok); dosyaya(kok, None) }
/// Sıra: bellek → adsız kök için aynı sunucunun kayıtlı oturumu, yoksa anonim → dosya. Hiçbiri yoksa None: sorulmalı.
fn oturum_bul(kok: &str) -> Option<(String, String)> {
    if let Some(o) = kilit(&OTURUM).get_or_insert_default().get(&kok.to_lowercase()) { return Some(o.clone()) }
    if !kok.contains('@') { return Some(("anonymous".into(), "anonymous@".into())) }
    let o = kayitli(|k| k.to_lowercase() == kok.to_lowercase())?;
    oturum_koy(kok, &o.0, &o.1);
    Some(o)
}
/// Bu adresle hangi kullanıcı olarak bağlanılıyor (yollar onun ev klasörüne göredir).
pub fn oturum_adi(kok: &str) -> Option<String> { oturum_bul(kok).map(|o| o.0) }
/// Oturum penceresinin yanıtı: bilgiler bu kök ve kullanıcılı kök için geçerli olur. Dönen: kullanıcılı kök.
pub fn oturum_ac(kok: &str, g: &FtpGiris) -> String {
    let k = g.kullanici.trim();
    let sema = &kok[..kok.find("://").map_or(0, |i| i + 3)];
    let yeni = if k.is_empty() { format!("{sema}{}", sunucu_adi(kok)) } else { format!("{sema}{}@{}", yuzde_yap(k), sunucu_adi(kok)) };
    havuzu_bosalt(kok);
    if k.is_empty() { oturum_koy(kok, "anonymous", "anonymous@"); return yeni }
    oturum_koy(kok, k, &g.parola); oturum_koy(&yeni, k, &g.parola);
    dosyaya(&yeni, g.hatirla.then_some(&g.parola));
    yeni
}
/// Reddedilen anonim giriş için aynı sunucuda kayıtlı bir oturum varsa onu dener.
pub fn kayitliyi_dene(kok: &str) -> bool {
    if kok.contains('@') { return false }
    let (sema, ad) = (&kok[..kok.find("://").map_or(0, |i| i + 3)], sunucu_adi(kok));
    let Some(o) = kayitli(|k| k.starts_with(sema) && sunucu_adi(k).eq_ignore_ascii_case(ad)) else { return false };
    if kilit(&OTURUM).get_or_insert_default().get(&kok.to_lowercase()).is_some_and(|e| *e == o) { return false }
    oturum_koy(kok, &o.0, &o.1);
    true
}

// ---------- hatalar
#[derive(Clone, Debug, PartialEq)]
pub enum Hata { /** oturum gerekiyor / reddedildi */ Giris(bool), /** sunucunun ya da bizim iletimiz */ Ileti(String), /** bağlantı koptu: yeniden denenebilir */ Kopuk(String), Durdu }
type R<T> = std::result::Result<T, Hata>;
impl Hata {
    pub fn metin(&self) -> String { match self { Hata::Giris(_) => "Oturum açılamadı: sunucunun klasörünü yeniden açıp giriş yap".into(), Hata::Ileti(s) => s.clone(), Hata::Kopuk(s) => format!("Sunucuyla bağlantı kurulamadı: {s}"), Hata::Durdu => "Durduruldu".into() } }
}
impl From<std::io::Error> for Hata {
    fn from(e: std::io::Error) -> Hata {
        if e.raw_os_error() == Some(1223) { return Hata::Durdu }
        if e.kind() == ErrorKind::PermissionDenied && e.raw_os_error().is_none() { return Hata::Ileti(e.to_string()) } // sertifika: yeniden denemek düzeltmez
        Hata::Kopuk(match e.kind() { ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe => "bağlantı koptu".into(), _ => match e.raw_os_error() { Some(10051 | 10065) => "ağa ulaşılamıyor".into(), Some(k) => hata_metni(k as u32), None => e.to_string() } })
    }
}
fn sunucu_hatasi(k: u16, s: &str) -> Hata {
    let ne = match k { 421 => "sunucu şu an meşgul ya da bağlantı sınırı dolu; biraz sonra yeniden dene", 425 | 426 => "veri bağlantısı kurulamadı ya da koptu", 450 | 550 => "bulunamadı ya da izin yok", 452 | 552 => "sunucuda yer kalmadı", 553 => "sunucu bu adı kabul etmiyor", 500..=504 => "sunucu bu işlemi desteklemiyor", _ => "sunucu kabul etmedi" };
    let t = s.trim().lines().last().unwrap_or("").trim();
    let e = format!("{ne} ({t})");
    if matches!(k, 421 | 426) { Hata::Kopuk(e) } else if matches!(k, 530 | 430) { Hata::Giris(true) } else { Hata::Ileti(e) }
}

// ---------- bağlantı
/// Bu köklerin sunucusu UTF-8 bilmiyor: adlar Windows-1254 ile gidip gelir.
static ESKI_KOD: Mutex<Option<HashSet<String>>> = Mutex::new(None);
fn eski_kod(kok: &str) -> bool { kilit(&ESKI_KOD).as_ref().is_some_and(|k| k.contains(&kok.to_lowercase())) }
/// UTF-8 değilse Windows-1254 sayılır; (yazı, değil miydi).
fn metne(v: &[u8]) -> (String, bool) { std::str::from_utf8(v).map_or_else(|_| (sayfadan(1254, v), true), |s| (s.into(), false)) }
pub struct Ftp { pub kok: String, a: Akis, gelen: Vec<u8>, taban: String, ozellik: HashSet<String>, tls: bool, iptal: Iptal, son: Instant, /** PASV olmadı, EPSV ile sürdür */ epsv: bool, /** son yanıt UTF-8 değildi */ eski: bool, /** aktarma yarıda kaldı: yanıtlar kaydı, bağlantı yeniden kullanılamaz */ pub yarim: bool }
const VERI_SURESI: Duration = Duration::from_secs(60);
/// Bir klasörün listesi en çok bu kadar bayt (yüz binlerce satır): gerisini yollayan sunucu belleği dolduramaz.
const LISTE_SINIRI: u64 = 64 << 20;
impl Ftp {
    /// Bağlanır, gerekiyorsa şifreler, oturum açar.
    fn baglan(kok: &str, iptal: &Iptal) -> R<Ftp> {
        let Some((ad, parola)) = oturum_bul(kok) else { return Err(Hata::Giris(false)) };
        let (sunucu, kapi) = ad_kapi(kok)?;
        let tls = kok.starts_with("ftps");
        let mut a = Akis::Duz(Soket::baglan(&sunucu, kapi, iptal)?);
        if tls && kapi == 990 { a = a.sifrele(&sunucu)? } // örtük TLS
        let mut f = Ftp { kok: kok.into(), a, gelen: vec![], taban: String::new(), ozellik: HashSet::new(), tls, iptal: iptal.clone(), son: Instant::now(), epsv: false, eski: false, yarim: false };
        let (mut k, mut s) = f.yanit()?;
        while k == 120 { (k, s) = f.yanit()? }
        if k != 220 { return Err(sunucu_hatasi(k, &s)) }
        if tls && kapi != 990 {
            if f.komut("AUTH TLS")?.0 / 100 != 2 { return Err(Hata::Ileti("Sunucu güvenli bağlantıyı (FTPS) desteklemiyor. Adresi ftp:// ile yazarsan parola şifresiz gider".into())) }
            f.gelen.clear(); // şifrelemeden önce araya sokulmuş bayt sayılmaz
            f.a = f.a.sifrele(&sunucu)?;
        }
        let (mut k, mut s) = f.komut(&format!("USER {ad}"))?;
        if k == 331 { (k, s) = f.komut(&if parola.is_empty() { "PASS".to_string() } else { format!("PASS {parola}") })? }
        if !matches!(k, 230 | 232 | 202 | 332) { return Err(if k == 421 { sunucu_hatasi(k, &s) } else { Hata::Giris(true) }) }
        if tls { f.iste("PBSZ 0")?; f.iste("PROT P")?; }
        if let Ok((211, s)) = f.komut("FEAT") { f.ozellik = s.lines().skip(1).map(|l| l.trim().to_uppercase()).collect() }
        f.komut("OPTS UTF8 ON")?;
        f.iste("TYPE I")?;
        let (k, s) = f.komut("PWD")?;
        if f.eski { f.eski_say() } // ev klasörünün adı UTF-8 değil
        if k == 257 && let Some(i) = s.find('"') { let t = &s[i + 1..]; let t = t.replace("\"\"", "\0"); f.taban = t[..t.find('"').unwrap_or(0)].replace('\0', "\"").trim_end_matches('/').to_string() }
        Ok(f)
    }
    fn var(&self, o: &str) -> bool { self.ozellik.iter().any(|x| x.starts_with(o)) }
    /// Sunucudaki mutlak yol.
    fn tam(&self, yol: &str) -> String { if let Some(k) = yol.strip_prefix("//") { return format!("/{k}") } let t = format!("{}{yol}", self.taban); if t.is_empty() { "/".into() } else { t } }
    /// Sunucunun yazısında olmayan harf "?" ya da benzeri olup başka bir dosyayı göstermesin.
    fn kodla(&self, s: &str) -> R<Vec<u8>> { if s.is_ascii() || !eski_kod(&self.kok) { return Ok(s.into()) } let u: Vec<u16> = s.encode_utf16().collect(); let v = unsafe { let n = WideCharToMultiByte(1254, 0, &u, None, None, None); let mut v = vec![0; n.max(0) as usize]; WideCharToMultiByte(1254, 0, &u, Some(&mut v), None, None); v }; if sayfadan(1254, &v) == s { Ok(v) } else { Err(Hata::Ileti("Bu eski sunucu addaki bazı harfleri yazamıyor; adı değiştirip yeniden dene".into())) } }
    fn eski_say(&self) { if !self.var("UTF8") { kilit(&ESKI_KOD).get_or_insert_default().insert(self.kok.to_lowercase()); } }
    /// Listenin yazısı. Sunucu UTF-8 diyorsa ya da başka satırlarda UTF-8 harf varsa bozuk satır tek başına 1254 sayılır; yoksa sunucu 1254 konuşuyordur.
    fn coz(&self, v: &[u8]) -> String {
        if let Ok(s) = std::str::from_utf8(v) { return s.into() }
        if !self.var("UTF8") && !v.split(|b| *b == b'\n').any(|l| !l.is_ascii() && std::str::from_utf8(l).is_ok()) { self.eski_say(); return sayfadan(1254, v) }
        v.split_inclusive(|b| *b == b'\n').map(|l| metne(l).0).collect()
    }
    /// Tam bir yanıt (çok satırlı olabilir): (kod, metin).
    fn yanit(&mut self) -> R<(u16, String)> {
        let (mut top, mut ilk, mut okunan) = (String::new(), None::<String>, 0usize);
        self.eski = false;
        loop {
            while !self.gelen.contains(&b'\n') {
                let mut t = [0; 4096];
                let n = self.a.read(&mut t)?;
                if n == 0 { return Err(std::io::Error::from(ErrorKind::ConnectionReset).into()) }
                self.gelen.extend(&t[..n]);
                if self.gelen.len() > 1 << 16 { return Err(Hata::Ileti("Bu bir FTP sunucusu değil".into())) }
            }
            let i = self.gelen.iter().position(|b| *b == b'\n').unwrap();
            let (l, eski) = metne(&self.gelen[..i]);
            self.eski |= eski;
            self.gelen.drain(..=i);
            okunan += i + 1;
            if okunan > 1 << 20 { return Err(Hata::Ileti("Bu bir FTP sunucusu değil".into())) } // sonu gelmeyen çok satırlı yanıt
            let l = l.trim_end();
            let kod = l.get(..3).filter(|k| k.bytes().all(|b| b.is_ascii_digit())).map(String::from);
            if top.len() < 1 << 16 { top += l; top.push('\n') }
            match (&ilk, &kod, l.as_bytes().get(3)) {
                (None, Some(k), Some(b'-')) => ilk = Some(k.clone()),
                (None, Some(k), None | Some(b' ')) => return Ok((k.parse().unwrap_or(0), top)),
                (Some(i), Some(k), None | Some(b' ')) if i == k => return Ok((k.parse().unwrap_or(0), top)),
                (Some(_), ..) => {}
                _ => return Err(Hata::Ileti("Bu bir FTP sunucusu değil".into())),
            }
        }
    }
    fn komut(&mut self, s: &str) -> R<(u16, String)> { self.gonder(s)?; self.yanit() }
    fn gonder(&mut self, s: &str) -> R<()> {
        if s.contains(['\r', '\n', '\0']) { return Err(Hata::Ileti("Ad, sunucuya gönderilemeyecek bir karakter içeriyor".into())) }
        let mut v = self.kodla(s)?;
        v.extend(b"\r\n");
        self.a.write_all(&v)?;
        self.son = Instant::now();
        Ok(())
    }
    /// Olumlu (2xx, 3xx) yanıt bekler.
    fn iste(&mut self, s: &str) -> R<(u16, String)> { let (k, t) = self.komut(s)?; if (200..400).contains(&k) { Ok((k, t)) } else { Err(sunucu_hatasi(k, &t)) } }
    /// Edilgen veri bağlantısı: hep kontrol bağlantısının adresine; yanıttaki IP'ye güvenilmez.
    fn veri_ac(&mut self, komut: &str, yer: u64) -> R<Option<Akis>> {
        let (iptal, uc) = (self.iptal.clone(), self.a.soket().uc()?);
        let mut kapi = None;
        if !uc.is_ipv6() && !self.epsv { let (k, s) = self.komut("PASV")?; if k == 227 { kapi = pasv_kapi(&s) } else { self.epsv = true } }
        if kapi.is_none() { let (k, s) = self.iste("EPSV")?; kapi = if k == 229 { epsv_kapi(&s) } else { None } }
        let Some(kapi) = kapi else { return Err(Hata::Ileti("Sunucunun veri bağlantısı yanıtı anlaşılamadı".into())) };
        let mut v = Soket::baglan(&uc.ip().to_string(), kapi, &iptal)?;
        v.sure = VERI_SURESI;
        if yer > 0 { let (k, s) = self.komut(&format!("REST {yer}"))?; if k != 350 { return Err(sunucu_hatasi(504, &s)) } }
        let (k, s) = self.komut(komut)?;
        if k / 100 == 2 { return Ok(None) } // hemen bitti: boş
        if k / 100 != 1 { return Err(sunucu_hatasi(k, &s)) }
        self.yarim = true;
        let v = Akis::Duz(v);
        Ok(Some(if self.tls { v.sifrele(&ad_kapi(&self.kok)?.0)? } else { v }))
    }
    fn iptal_degis(&mut self, i: &Iptal) { self.iptal = i.clone(); self.a.soket().iptal_degis(i) }
    /// Aktarmanın sonu: sunucu "tamam" demedikçe dosya eksik sayılır.
    fn veri_bitti(&mut self) -> R<()> { self.a.soket().sure = VERI_SURESI; let r = self.yanit(); self.a.soket().sure = Duration::from_secs(20); let (k, s) = r?; (self.yarim, self.son) = (false, Instant::now()); if k / 100 == 2 { Ok(()) } else { Err(sunucu_hatasi(k, &s)) } }

    pub fn liste(&mut self, yol: &str) -> R<Vec<Satir>> {
        let t = self.tam(yol);
        self.iste(&format!("CWD {t}"))?;
        for mlsd in [true, false] {
            if mlsd && !self.var("MLST") && !self.var("MLSD") { continue }
            let a = match self.veri_ac(if mlsd { "MLSD" } else { "LIST" }, 0) { Err(Hata::Ileti(_)) if mlsd => { self.ozellik.retain(|o| !o.starts_with("ML")); continue } r => r? };
            let Some(mut a) = a else { return Ok(vec![]) };
            let mut v = Vec::new();
            (&mut a).take(LISTE_SINIRI + 1).read_to_end(&mut v)?;
            if v.len() as u64 > LISTE_SINIRI { return Err(Hata::Ileti("Klasörün listesi alınamayacak kadar büyük".into())) } // bağlantı `yarim` kalır: yeniden kullanılmaz
            a.bitir();
            self.veri_bitti()?;
            let s = self.coz(&v);
            return Ok(if mlsd { s.lines().filter_map(mlsd_coz).collect() } else { liste_coz(&s, yerel_simdi()) });
        }
        unreachable!()
    }
    /// Klasör mü? (bağlantının nereye gittiği ancak girilerek anlaşılır)
    pub fn klasor_mu(&mut self, yol: &str) -> R<bool> { let t = self.tam(yol); match self.komut(&format!("CWD {t}"))? { (k, _) if k / 100 == 2 => Ok(true), (421, s) => Err(sunucu_hatasi(421, &s)), _ => Ok(false) } }
    /// `yer`den sürdürerek indirir; parçalar `f`ye.
    pub fn indir(&mut self, yol: &str, yer: u64, f: &mut dyn FnMut(&[u8]) -> R<()>) -> R<()> {
        let k = format!("RETR {}", self.tam(yol));
        let Some(mut a) = self.veri_ac(&k, yer)? else { return Ok(()) };
        let mut t = vec![0; 1 << 17];
        loop { let n = a.read(&mut t)?; if n == 0 { break } f(&t[..n])? }
        a.bitir();
        self.veri_bitti()
    }
    /// `f` 0 döndürene kadar okur, gönderir. `ekle`: sunucudaki yarım dosyanın sonuna.
    pub fn yukle(&mut self, yol: &str, ekle: bool, f: &mut dyn FnMut(&mut [u8]) -> R<usize>) -> R<()> {
        let k = format!("{} {}", if ekle { "APPE" } else { "STOR" }, self.tam(yol));
        let Some(mut a) = self.veri_ac(&k, 0)? else { return Err(Hata::Ileti("Sunucu dosyayı almadı".into())) };
        let mut t = vec![0; 1 << 17];
        let r = loop { let n = f(&mut t)?; if n == 0 { break Ok(()) } if let Err(e) = a.write_all(&t[..n]) { break Err(Hata::from(e)) } };
        a.bitir();
        match (self.veri_bitti(), r) { (Err(e), _) => Err(e), (_, r) => r } // sunucunun nedeni ("yer kalmadı") soket hatasından iyidir
    }
    pub fn boyut(&mut self, yol: &str) -> R<Option<u64>> { let t = self.tam(yol); let (k, s) = self.komut(&format!("SIZE {t}"))?; Ok((k == 213).then(|| s[4..].trim().parse().ok()).flatten()) }
    pub fn degisme(&mut self, yol: &str) -> R<i64> { let t = self.tam(yol); let (k, s) = self.komut(&format!("MDTM {t}"))?; Ok(if k == 213 { utc_coz(s[4..].trim()) } else { 0 }) }
    pub fn klasor_yap(&mut self, yol: &str) -> R<()> { let t = self.tam(yol); self.iste(&format!("MKD {t}")).map(|_| ()) }
    pub fn dosya_sil(&mut self, yol: &str) -> R<()> { let t = self.tam(yol); self.iste(&format!("DELE {t}")).map(|_| ()) }
    pub fn klasor_sil(&mut self, yol: &str) -> R<()> { let t = self.tam(yol); self.iste("CWD /").ok(); self.iste(&format!("RMD {t}")).map(|_| ()) }
    pub fn tasi(&mut self, e: &str, y: &str) -> R<()> { let (e, y) = (self.tam(e), self.tam(y)); self.iste(&format!("RNFR {e}"))?; self.iste(&format!("RNTO {y}")).map(|_| ()) }
}
/// Boşta bekleyen bağlantılar: klasörden klasöre geçerken yeniden oturum açılmaz. Sunucu başına bir, en çok 40 sn.
static HAVUZ: Mutex<Vec<Ftp>> = Mutex::new(Vec::new());
const BOSTA: Duration = Duration::from_secs(40);
pub fn havuzu_bosalt(kok: &str) { kilit(&HAVUZ).retain(|f| !f.kok.eq_ignore_ascii_case(kok)) }
pub fn al(kok: &str, iptal: &Iptal) -> R<Ftp> {
    let hazir = { let mut h = kilit(&HAVUZ); h.retain(|f| f.son.elapsed() < BOSTA); h.iter().position(|f| f.kok == kok).map(|i| h.swap_remove(i)) };
    if let Some(mut f) = hazir { f.iptal_degis(iptal); if f.son.elapsed() < Duration::from_secs(2) || f.komut("NOOP").is_ok() { return Ok(f) } }
    // selamlamada kopan ya da "meşgul" diyen sunucu bir kez daha denenir
    match Ftp::baglan(kok, iptal) { Err(Hata::Kopuk(_)) if !iptal.edildi() => { std::thread::sleep(Duration::from_millis(400)); Ftp::baglan(kok, iptal) } r => r }
}
pub fn birak(mut f: Ftp) {
    if f.yarim { return }
    f.iptal_degis(&Iptal::default()); f.son = Instant::now();
    static SUPURUCU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let mut h = kilit(&HAVUZ);
    if h.iter().any(|x| x.kok == f.kok) { return }
    h.push(f);
    // süresi dolanlara "QUIT" diyen TEK iş parçacığı (her bırakışta bir tane açılırsa klasör gezerken yüzlercesi birikir); havuz boşalınca biter
    if SUPURUCU.swap(true, std::sync::atomic::Ordering::SeqCst) { return }
    drop(h);
    let supur = || loop {
        std::thread::sleep(Duration::from_secs(5));
        let (g, bitti): (Vec<Ftp>, bool) = { let mut h = kilit(&HAVUZ); let (a, b) = std::mem::take(&mut *h).into_iter().partition(|f| f.son.elapsed() >= BOSTA); *h = b; if h.is_empty() { SUPURUCU.store(false, std::sync::atomic::Ordering::SeqCst) } (a, h.is_empty()) };
        for mut f in g { f.a.soket().sure = Duration::from_secs(1); let _ = f.komut("QUIT"); }
        if bitti { return }
    };
    if std::thread::Builder::new().name("ftp havuzu".into()).stack_size(1 << 17).spawn(supur).is_err() { SUPURUCU.store(false, std::sync::atomic::Ordering::SeqCst) }
}

/// `227 … (h1,h2,h3,h4,p1,p2)`: parantezsiz yazan sunucular da var.
fn pasv_kapi(s: &str) -> Option<u16> { let s = s.lines().last()?.get(4..)?; let l: Vec<u16> = s.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect(); let n = l.len(); (n >= 6 && l[n - 6..].iter().all(|x| *x < 256)).then(|| l[n - 2] * 256 + l[n - 1]).filter(|k| *k > 0) }
fn epsv_kapi(s: &str) -> Option<u16> { s.get(s.rfind('(')? + 1..s.rfind(')')?)?.split('|').nth(3)?.parse().ok() }

// ---------- liste ayrıştırma
type Zaman = (u16, u16, u16, u16, u16);
#[derive(Clone, Debug, PartialEq)]
pub struct Satir { pub ad: String, pub klasor: bool, pub baglanti: bool, /** bilinmiyorsa None */ pub boyut: Option<u64>, zaman: Option<Zaman>, /** MLSD: UTC */ utc: i64 }
impl Satir {
    pub fn tarih(&self) -> i64 { if self.utc != 0 { self.utc } else { self.zaman.map_or(0, |z| yerelden(z.0, z.1, z.2, z.3, z.4, 0)) } }
    pub fn oge(&self, klasor: &str) -> Oge { Oge { ad: self.ad.clone(), yol: birlestir(klasor, &self.ad), klasor: self.klasor, boyut: if self.klasor { 0 } else { self.boyut.unwrap_or(0) }, tarih: self.tarih(), oznitelik: if self.klasor { FILE_ATTRIBUTE_DIRECTORY.0 } else { 0 } | if self.baglanti { FILE_ATTRIBUTE_REPARSE_POINT.0 } else { 0 } | if self.ad.starts_with('.') { FILE_ATTRIBUTE_HIDDEN.0 } else { 0 } } }
}
fn yerel_simdi() -> Zaman { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute) }
fn ay_gunu(y: u16, a: u16) -> u16 { match a { 2 => 28 + (y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)) as u16, 4 | 6 | 9 | 11 => 30, _ => 31 } }
fn gecerli(z: Zaman) -> Option<Zaman> { ((1..=12).contains(&z.1) && z.2 >= 1 && z.2 <= ay_gunu(z.0, z.1) && z.3 < 24 && z.4 < 60 && z.0 >= 1601).then_some(z) }
fn ertesi(z: Zaman) -> Zaman { if z.2 < ay_gunu(z.0, z.1) { (z.0, z.1, z.2 + 1, z.3, z.4) } else if z.1 < 12 { (z.0, z.1 + 1, 1, z.3, z.4) } else { (z.0 + 1, 1, 1, z.3, z.4) } }
fn rakam(s: &str, en_az: usize, en_cok: usize) -> Option<u16> { ((en_az..=en_cok).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten() }
fn saat(s: &str) -> Option<(u16, u16)> { let (a, b) = s.split_once(':')?; Some((rakam(a, 1, 2)?, rakam(b, 2, 2)?)) }
/// Boşlukla ayrılmış parçalar ve satırdaki yerleri.
fn parcalar(s: &str) -> Vec<(usize, &str)> { let mut l = Vec::new(); let mut b = None; for (i, c) in s.char_indices().chain([(s.len(), ' ')]) { match (c.is_whitespace(), b) { (false, None) => b = Some(i), (true, Some(j)) => { l.push((j, &s[j..i])); b = None } _ => {} } } l }
fn unix_coz(s: &str, simdi: Zaman) -> Option<Satir> {
    let b = s.as_bytes();
    if b.len() < 11 || !b"-dlbcps".contains(&b[0]) || !b[1..10].iter().all(|c| c.is_ascii_alphabetic() || *c == b'-') { return None }
    let p = parcalar(s);
    if p[0].1.chars().count() > 11 || !p.get(1)?.1.bytes().all(|c| c.is_ascii_digit()) { return None }
    // ad, tarihin son parçasından sonraki TEK boşluğun ardından başlar: fazlası adındır
    let ad = |(i, t): (usize, &str)| { let k = &s[i + t.len()..]; let mut c = k.chars(); c.next()?; let a = c.as_str(); (!a.is_empty()).then(|| a.to_string()) };
    let tur = |ad: String, boyut: u64, zaman| { let (l, ad) = (b[0] == b'l', ad); Some(Satir { ad: if l { ad.split(" -> ").next().unwrap_or("").into() } else { ad }, klasor: b[0] == b'd', baglanti: l, boyut: Some(boyut), zaman, utc: 0 }) };
    let boy = |t: &str| t.bytes().all(|c| c.is_ascii_digit()).then(|| t.parse::<i64>().ok().map(|x| x as u64));
    const AYLAR: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    // sahip / grup sütunu 0 ile 3 arası olabilir
    for k in 2..=5 { let (Some(x), Some(ay), Some(gun), Some(z)) = (p.get(k), p.get(k + 1), p.get(k + 2), p.get(k + 3)) else { break };
        let (Some(by), Some(g)) = (boy(x.1), rakam(gun.1, 1, 2)) else { continue };
        if ay.1.len() != 3 || !ay.1.bytes().all(|c| c.is_ascii_alphabetic()) { continue }
        let (yil, sa) = (rakam(z.1, 4, 4), saat(z.1));
        if yil.is_none() && sa.is_none() { continue }
        let ad = ad(*z)?;
        let zaman = match AYLAR.iter().position(|a| a.eq_ignore_ascii_case(ay.1)) {
            None => None,
            Some(a) => { let a = a as u16 + 1; Some(match (yil, sa) { (Some(y), _) => gecerli((y, a, g, 0, 0))?, (_, Some((h, m))) => { let mut t = gecerli((simdi.0, a, g.min(ay_gunu(simdi.0, a)), h, m))?; if t > ertesi(simdi) { t.0 -= 1; t.2 = t.2.min(ay_gunu(t.0, a)) } t } _ => return None }) }
        };
        return tur(ad, by?, zaman);
    }
    for k in 2..=5 { let (Some(x), Some(t), Some(z)) = (p.get(k), p.get(k + 1), p.get(k + 2)) else { break };
        let Some(by) = boy(x.1) else { continue };
        let t: Vec<&str> = t.1.split('-').collect();
        let [y, a, g] = t[..] else { continue };
        let (Some(y), Some(a), Some(g)) = (rakam(y, 4, 4), rakam(a, 2, 2), rakam(g, 2, 2)) else { continue };
        let u = z.1;
        if !(u.len() == 5 || (u.len() == 8 && u.as_bytes()[5] == b':' && rakam(&u[6..], 2, 2).is_some())) || !u.is_ascii() { continue }
        let Some((h, m)) = saat(&u[..5]) else { continue };
        return tur(ad(*z)?, by?, Some(gecerli((y, a, g, h, m))?));
    }
    None
}
fn dos_coz(s: &str) -> Option<Satir> {
    let p = parcalar(s);
    if p.first()?.0 != 0 { return None }
    let t: Vec<&str> = p[0].1.split('-').collect();
    let [a, g, y] = t[..] else { return None };
    let (a, g, mut y) = (rakam(a, 2, 2)?, rakam(g, 2, 2)?, rakam(y, 2, 4)?);
    if t[2].len() == 2 { y += if y >= 70 { 1900 } else { 2000 } }
    // "12:34PM" bitişik ya da "12:34 PM" ayrı
    let (z, mut k) = (p.get(1)?.1, 2);
    let (sa, mut ek) = match z.len() { 6 | 7 if z.is_ascii() && z.as_bytes()[z.len() - 1].is_ascii_alphabetic() => (&z[..z.len() - 2], &z[z.len() - 2..]), _ => (z, "") };
    if ek.is_empty() && let Some(x) = p.get(2) && matches!(x.1.to_ascii_uppercase().as_str(), "AM" | "PM") { ek = x.1; k = 3 }
    let (mut h, m) = saat(sa)?;
    match ek.to_ascii_uppercase().as_str() { "" => {} "AM" if h <= 12 => h %= 12, "PM" if h <= 12 => h = h % 12 + 12, _ => return None }
    let (x, ad) = (p.get(k)?.1, &s[p.get(k + 1)?.0..]);
    let klasor = x == "<DIR>";
    if !klasor && !x.bytes().all(|c| c.is_ascii_digit()) { return None }
    Some(Satir { ad: ad.into(), klasor, baglanti: false, boyut: if klasor { None } else { Some(x.parse::<i64>().ok()? as u64) }, zaman: Some(gecerli((y, a, g, h, m))?), utc: 0 })
}
/// `LIST` çıktısı: Unix, ISO tarihli Unix ve Windows (IIS) biçimleri. Hiçbir satır tanınmıyorsa her satır bir dosya adı sayılır.
pub fn liste_coz(s: &str, simdi: Zaman) -> Vec<Satir> {
    let (mut l, mut bilinmeyen) = (Vec::new(), Vec::new());
    for x in s.split(['\r', '\n']).filter(|x| !x.trim().is_empty() && !x.get(..6).is_some_and(|b| b.eq_ignore_ascii_case("total "))) { match unix_coz(x, simdi).or_else(|| dos_coz(x)) { Some(o) => l.push(o), None => bilinmeyen.push(x.trim()) } }
    if l.is_empty() { l = bilinmeyen.into_iter().map(|a| Satir { ad: a.into(), klasor: false, baglanti: false, boyut: None, zaman: None, utc: 0 }).collect() }
    l.retain(|o| o.ad != "." && o.ad != ".." && !o.ad.is_empty());
    l
}
/// `yyyyMMddHHmmss[.sss]` (UTC) → FILETIME.
fn utc_coz(s: &str) -> i64 {
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| rakam(x, b - a, b - a));
    let (Some(y), Some(a), Some(g), Some(h), Some(m), Some(sn)) = (n(0, 4), n(4, 6), n(6, 8), n(8, 10), n(10, 12), n(12, 14)) else { return 0 };
    let (t, mut f) = (windows::Win32::Foundation::SYSTEMTIME { wYear: y, wMonth: a, wDay: g, wHour: h, wMinute: m, wSecond: sn.min(59), ..Default::default() }, Default::default());
    if unsafe { windows::Win32::System::Time::SystemTimeToFileTime(&t, &mut f) }.is_ok() { ft(f) } else { 0 }
}
/// `type=file;size=10;modify=…; ad`
fn mlsd_coz(s: &str) -> Option<Satir> {
    let (olgu, ad) = s.trim_end_matches('\r').split_once(' ')?;
    let mut o = Satir { ad: ad.into(), klasor: false, baglanti: false, boyut: None, zaman: None, utc: 0 };
    for p in olgu.split(';') { let Some((k, d)) = p.split_once('=') else { continue }; match k.to_ascii_lowercase().as_str() {
        "type" => { let d = d.to_ascii_lowercase(); match d.as_str() { "cdir" | "pdir" => return None, "dir" => o.klasor = true, d if d.contains("link") => o.baglanti = true, _ => {} } }
        "size" => o.boyut = d.parse().ok(), "modify" => o.utc = utc_coz(d), _ => {}
    } }
    (!o.ad.is_empty() && o.ad != "." && o.ad != "..").then_some(o)
}
#[cfg(test)] pub fn oturumlari_unut() { *kilit(&OTURUM) = None; kilit(&HAVUZ).clear() }
