//! Dosya arama: Masaüstü, Belgeler, İndirilenler… klasörlerinin kendi ad listemiz (hizmet istemez, Türkçe harfleri katlar), yazılan yolun içi, Windows komutları, son dosyalar.
//! Hepsi arka planda; geç kalan yanıtı çağıran eler.
use super::esle::{self, Ad, Sorgu};
use crate::{cekirdek::*, gok};
use std::{os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows::{Win32::{Storage::FileSystem::GetDriveTypeW, System::Com::*, System::Threading::*, UI::Shell::*}, core::*};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dosya { pub ad: String, pub yol: String, pub klasor: bool, /** son değişiklik (unix) */ pub zaman: i64 }
impl Dosya {
    pub fn yeni(yol: &str, klasor: bool, zaman: i64) -> Dosya { Dosya { ad: yol.trim_end_matches('\\').rsplit('\\').next().unwrap_or(yol).into(), yol: yol.into(), klasor, zaman } }
    pub fn ust(&self) -> &str { self.yol.rsplit_once('\\').map_or("", |x| x.0) }
}
/// Bir aramanın (parça parça gelen) yanıtı.
#[derive(Clone, Debug, Default)]
pub struct Yanit { pub l: Vec<Dosya>, /** başka yanıt gelmeyecek */ pub bitti: bool, /** Windows araması çalışmıyor */ pub dizin_yok: bool }

struct Satir { ad: String, kat: String, ust: Arc<str>, klasor: bool, zaman: i64, derin: u8 }
struct Kok { yol: PathBuf, an: Option<Instant>, taraniyor: bool, l: Arc<Vec<Satir>> }
static KOKLER: Mutex<Vec<Kok>> = Mutex::new(Vec::new());
const EN_COK: usize = 50_000;
const DERIN: u8 = 8;
const TAZE: Duration = Duration::from_secs(60);
const ATLA: &[&str] = &["node_modules", ".git", ".svn", ".hg", "__pycache__", "venv", ".venv", ".gradle", "target", "code cache", "gpucache", "cachestorage", "service worker"];

fn unix(t: SystemTime) -> i64 { t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// Kökün altındaki adlar. Süre ya da sayı sınırında elde olanla döner; kök okunamadıysa None (eski liste kalır).
fn tara(kok: &Path, sure: Duration) -> Option<Vec<Satir>> {
    let (bas, mut l, mut sira) = (Instant::now(), Vec::new(), std::collections::VecDeque::from([(kok.to_path_buf(), 0u8)]));
    let mut ilk = true;
    while let Some((k, derin)) = sira.pop_front() {
        let Ok(d) = std::fs::read_dir(&k) else { if ilk { return None } continue };
        ilk = false;
        let ust: Arc<str> = k.to_string_lossy().into();
        for e in d.flatten() {
            let Ok(m) = e.metadata() else { continue };
            // gizli, sistem; `is_symlink` bağlantı noktalarını da kapsar ama OneDrive'ın bulut klasörlerini kapsamaz
            if m.file_attributes() & 0x6 != 0 || m.is_symlink() { continue }
            let ad = e.file_name().to_string_lossy().into_owned();
            if ad.starts_with("~$") { continue }
            if m.is_dir() { if ATLA.contains(&ad.to_lowercase().as_str()) { continue } if derin < DERIN { sira.push_back((e.path(), derin + 1)) } }
            l.push(Satir { kat: esle::katla(&ad), ad, ust: ust.clone(), klasor: m.is_dir(), zaman: m.modified().map_or(0, unix), derin });
            if l.len() >= EN_COK { return Some(l) }
        }
        if bas.elapsed() > sure { break }
    }
    Some(l)
}
/// Eskiyen kökleri yeniden okur; her biri bitince `bitince`.
pub fn tazele(bitince: impl Fn() + Send + Sync + 'static) {
    let bitince = Arc::new(bitince);
    is(move || {
        let kokler: Vec<PathBuf> = if sinamada() { vec![] } else { [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(bilinen).collect() };
        for y in kokler {
            {
                let mut k = kilit(&KOKLER);
                let i = k.iter().position(|x| x.yol == y).unwrap_or_else(|| { k.push(Kok { yol: y.clone(), an: None, taraniyor: false, l: Arc::default() }); k.len() - 1 });
                if k[i].taraniyor || k[i].an.is_some_and(|a| a.elapsed() < TAZE) { continue }
                k[i].taraniyor = true;
            }
            let b = bitince.clone();
            is_yolda(&y.clone(), move || {
                let tekrar = kilit(&KOKLER).iter().any(|k| k.yol == y && k.an.is_some());
                // elde liste varken diski başkalarına bırak
                if tekrar { unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); } }
                let l = tara(&y, Duration::from_secs(if tekrar { 8 } else { 3 }));
                if tekrar { unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END); } }
                if let Some(k) = kilit(&KOKLER).iter_mut().find(|k| k.yol == y) { k.taraniyor = false; k.an = Some(Instant::now()); if let Some(l) = l { k.l = Arc::new(l) } }
                b();
            });
        }
    })
}
/// Listelerden biri daha hiç okunmadı: "bulunamadı" demek için erken.
pub fn ilk_tarama() -> bool { let k = kilit(&KOKLER); k.is_empty() || k.iter().any(|k| k.an.is_none()) }
/// Ad listelerini bırakır (taranmakta olan hariç); bir sonraki `tazele` yeniden okur.
pub fn bosalt() { for k in kilit(&KOKLER).iter_mut().filter(|k| !k.taraniyor) { (k.l, k.an) = (Arc::default(), None) } }
fn bilinen(k: &GUID) -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(k, KF_FLAG_DONT_VERIFY, None).ok()?; let y = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); y.filter(|y| !y.is_empty()).map(PathBuf::from) } }

/// Tazelik ve yakınlık kademe içinde sıralar; dosyanın uzantısız adı tam yazıldıysa en üstte.
fn puanla(s: &Sorgu, q: &str, ad: &str, kat: &str, zaman: i64, derin: i32, simdi: i64) -> Option<(i32, i32, usize)> {
    let a = Ad::yeni(ad);
    let (t, p, _) = s.bul(&a)?;
    let t = if kat.rsplit_once('.').is_some_and(|x| x.0 == q) { 5 } else { t };
    let gun = (simdi - zaman).max(0) / 86_400;
    let taze = if gun < 1 { 25 } else if gun < 7 { 15 } else if gun < 30 { 8 } else { 0 };
    Some((-t, -(p + taze - 4 * derin.min(8)), a.boy()))
}
fn listede(l: &[Satir], s: &Sorgu, simdi: i64) -> Vec<((i32, i32, usize), Dosya)> {
    let kelime: Vec<String> = s.kelimeler().collect();
    let q = kelime.join(" ");
    l.iter().filter(|x| if s.boy() < 3 { x.kat.starts_with(&q) } else { kelime.iter().all(|k| x.kat.contains(k.as_str())) })
        .filter_map(|x| Some((puanla(s, &q, &x.ad, &x.kat, x.zaman, x.derin as i32, simdi)?, Dosya { ad: x.ad.clone(), yol: format!("{}\\{}", x.ust.trim_end_matches('\\'), x.ad), klasor: x.klasor, zaman: x.zaman }))).collect()
}
/// Kendi listemizde arar (en az iki harf).
pub fn ara_esz(s: &Sorgu) -> Vec<Dosya> {
    if s.boy() < 2 { return vec![] }
    let kokler: Vec<Arc<Vec<Satir>>> = kilit(&KOKLER).iter().map(|k| k.l.clone()).collect();
    let simdi = unix(SystemTime::now());
    let mut l: Vec<_> = kokler.iter().flat_map(|k| listede(k, s, simdi)).collect();
    l.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.yol.cmp(&b.1.yol)));
    l.truncate(20);
    l.into_iter().map(|x| x.1).collect()
}

/// `C:\Kla` ya da `\\sunucu\pay\` yazıldıysa: (klasör, aranan son parça).
pub fn yol_mu(s: &str) -> Option<(String, String)> {
    let s = s.trim().trim_matches('"').replace('/', "\\");
    let b = s.as_bytes();
    let yerel = b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
    let ag = s.strip_prefix("\\\\").is_some_and(|k| k.split('\\').filter(|p| !p.is_empty()).count() >= 2 && k.matches('\\').count() >= 2);
    if !yerel && !ag { return None }
    let (k, son) = s.rsplit_once('\\')?;
    Some((format!("{k}\\"), son.into()))
}
/// Klasörün içi: klasörler önce, adı yazılan parçayla başlayanlar içinde geçenlerden önce.
pub fn yolda_esz(klasor: &str, son: &str) -> Vec<Dosya> {
    let q = esle::katla(son);
    let Ok(d) = std::fs::read_dir(klasor) else { return vec![] };
    let mut l: Vec<(bool, bool, String, Dosya)> = d.flatten().take(5000).filter_map(|e| {
        let m = e.metadata().ok()?;
        if m.file_attributes() & 0x4 != 0 { return None }
        let kat = esle::katla(&e.file_name().to_string_lossy());
        kat.contains(&q).then(|| (!kat.starts_with(&q), !m.is_dir(), kat, Dosya::yeni(&format!("{klasor}{}", e.file_name().to_string_lossy()), m.is_dir(), m.modified().map_or(0, unix))))
    }).collect();
    l.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    l.truncate(20);
    l.into_iter().map(|x| x.3).collect()
}
/// Adı aynen yazılan Windows aracı: winver, devmgmt, ncpa… Konsol programları (find, sort) pencere açıp kapanacağından sayılmaz.
pub fn komut_esz(q: &str) -> Option<Dosya> {
    let q = q.trim().to_lowercase();
    if q.len() < 3 || q.len() > 32 || !q.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') || q.contains("..") { return None }
    let win = std::env::var("SystemRoot").ok()?;
    let ad = q.rsplit_once('.').filter(|x| ["exe", "msc", "cpl"].contains(&x.1)).map_or(q.as_str(), |x| x.0);
    [("System32", "msc"), ("System32", "cpl"), ("System32", "exe"), ("", "exe")].iter().map(|(k, u)| format!("{win}\\{k}{}{ad}.{u}", if k.is_empty() { "" } else { "\\" })).find(|y| if y.ends_with(".exe") { pencereli(y) } else { Path::new(y).is_file() }).map(|y| Dosya::yeni(&y, false, 0))
}
fn pencereli(yol: &str) -> bool {
    use std::io::Read;
    let mut b = [0u8; 1024];
    let n = std::fs::File::open(yol).and_then(|mut f| f.read(&mut b)).unwrap_or(0);
    let pe = if n >= 0x40 { u32::from_le_bytes([b[0x3C], b[0x3D], b[0x3E], b[0x3F]]) as usize } else { return false };
    pe + 0x5E <= n && &b[pe..pe + 4] == b"PE\0\0" && b[pe + 0x5C] == 2
}

/// En son açılan dosyalar (Windows'un "Son öğeler" kısayollarından), yenisi önce. Klasörler ve silinmiş dosyalar elenir.
pub fn son_dosyalar_esz(kac: usize) -> Vec<Dosya> {
    let Some(d) = bilinen(&FOLDERID_Recent).and_then(|k| std::fs::read_dir(k).ok()) else { return vec![] };
    let mut l: Vec<(i64, PathBuf)> = d.flatten().filter_map(|e| { let y = e.path(); let lnk = y.extension().is_some_and(|u| u.eq_ignore_ascii_case("lnk")); (lnk && y.file_stem().is_some_and(|a| Path::new(a).extension().is_some())).then(|| (e.metadata().ok().and_then(|m| m.modified().ok()).map_or(0, unix), y)) }).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut s: Vec<Dosya> = Vec::new();
    for (z, y) in l.into_iter().take(kac * 4) {
        let Some(h) = hedef(&y) else { continue };
        if s.iter().any(|d| d.yol.eq_ignore_ascii_case(&h)) { continue }
        // ağ yolunda varlık sorulmaz: kapalı sunucu saniyelerce bekletir
        let yerel = h.get(..3).is_some_and(|k| k.is_ascii() && unsafe { GetDriveTypeW(&HSTRING::from(k)) } == 3);
        if yerel && !Path::new(&h).is_file() { continue }
        s.push(Dosya::yeni(&h, false, z));
        if s.len() == kac { break }
    }
    s
}
/// Kısayolun gösterdiği yer; aranmaz, onarılmaz.
fn hedef(lnk: &Path) -> Option<String> {
    unsafe {
        let k: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        k.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        k.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
        (s.len() > 3).then_some(s)
    }
}

/// "bugün 14:20", "dün 09:07", "5 Oca 2025"
pub fn zaman_yazisi(t: i64, simdi: i64) -> String {
    const AY: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
    let (a, b, d) = (gok::yerel(t), gok::yerel(simdi), gok::yerel(simdi - 86_400));
    let gun = |x: (u16, u16, u16, u16, u16, u16, u16)| (x.0, x.1, x.2);
    let ay = AY[(a.1.max(1) as usize - 1).min(11)];
    if gun(a) == gun(b) { format!("bugün {}", gok::saat_yaz(t)) } else if gun(a) == gun(d) { format!("dün {}", gok::saat_yaz(t)) } else if a.0 == b.0 { format!("{} {ay} {}", a.2, gok::saat_yaz(t)) } else { format!("{} {ay} {}", a.2, a.0) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn alan(ad: &str) -> PathBuf { let k = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama")).join(ad); let _ = std::fs::remove_dir_all(&k); std::fs::create_dir_all(&k).unwrap(); k }
    #[test] fn ad_listesi() {
        let k = alan("baslatici-liste");
        for y in ["Bütçe 2026.xlsx", "Bütçe.docx", "eski/bütçe taslağı.txt", "node_modules/bütçe.js", "Şiir/güz.txt", "~$Bütçe.docx"] { let y = k.join(y); std::fs::create_dir_all(y.parent().unwrap()).unwrap(); std::fs::write(y, b"x").unwrap(); }
        let l = tara(&k, Duration::from_secs(3)).unwrap();
        let ara = |q: &str| { let mut l = listede(&l, &Sorgu::yeni(q), unix(SystemTime::now())); l.sort_by(|a, b| a.0.cmp(&b.0)); l.into_iter().map(|x| x.1.ad).collect::<Vec<_>>() };
        assert_eq!(ara("butce"), ["Bütçe.docx", "Bütçe 2026.xlsx", "bütçe taslağı.txt"]); assert_eq!(ara("2026 butce"), ["Bütçe 2026.xlsx"]);
        assert_eq!(ara("gü"), ["güz.txt"]); assert_eq!(ara("si"), ["Şiir"]); assert!(ara("tc").is_empty(), "iki harf yalnız ad başında");
        assert!(tara(&k.join("yok"), Duration::from_secs(1)).is_none());
    }
    #[test] fn yazilan_yol() {
        assert_eq!(yol_mu(r"C:\Win"), Some((r"C:\".into(), "Win".into()))); assert_eq!(yol_mu("d:/a/b/"), Some((r"d:\a\b\".into(), "".into()))); assert_eq!(yol_mu(r"\\s\p\x"), Some((r"\\s\p\".into(), "x".into())));
        for y in ["C:", "c:x", r"\\sunucu", r"\\sunucu\", r"\\s\p", "a\\b", ""] { assert_eq!(yol_mu(y), None, "{y}") }
        let k = alan("baslatici-yol");
        for a in ["Alfa.txt", "beta alfa.txt", "gama.txt"] { std::fs::write(k.join(a), b"").unwrap() } std::fs::create_dir(k.join("alfabe")).unwrap();
        let k = format!("{}\\", k.to_string_lossy().replace('/', "\\"));
        assert_eq!(yolda_esz(&k, "ALFA").iter().map(|d| d.ad.clone()).collect::<Vec<_>>(), ["alfabe", "Alfa.txt", "beta alfa.txt"]); assert!(yolda_esz("Q:\\yok\\", "").is_empty());
    }
    #[test] fn windows_komutlari() { assert!(komut_esz("winver").is_some_and(|d| d.ad == "winver.exe")); assert!(komut_esz("devmgmt.msc").is_some()); for q in ["find", "yokboyle", r"..\x", "a b"] { assert!(komut_esz(q).is_none(), "{q}") } }
    #[test] fn zaman() {
        let s = 1_797_984_000 + 12 * 3600; // 2026-12-23, öğleden sonra
        assert!(zaman_yazisi(s - 60, s).starts_with("bugün ")); assert!(zaman_yazisi(s - 86_400, s).starts_with("dün ")); assert!(zaman_yazisi(s - 20 * 86_400, s).starts_with("3 Ara ")); assert_eq!(zaman_yazisi(s - 400 * 86_400, s), "18 Kas 2025");
    }
    #[test] fn son_dosyalar_okunur() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let l = son_dosyalar_esz(4); assert!(l.len() <= 4 && l.iter().all(|d| !d.yol.is_empty() && !d.klasor)); println!("son dosya: {}", l.len()); }
}
