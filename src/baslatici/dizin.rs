//! Windows Search dizini (OLE DB). Tek iş parçacığı, yalnız en yeni istek: yazarken biriken sorgular atlanır. Hizmet kapalıysa ya da takılırsa yalnız burası bekler.
use super::{dosyalar::{Dosya, Yanit}, esle::{Ad, Sorgu}};
use crate::cekirdek::kilit;
use std::{sync::{Condvar, Mutex}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, System::{Com::*, Search::*}}, core::*};

type Yaniti = Box<dyn Fn(Yanit) + Send>;
struct Durum { istek: Option<(String, Yaniti)>, /** yürüyen iş parçacığının sırası; 0: yok */ yuruyen: u64, son_no: u64, /** şu anki sorgu ne zaman başladı */ mesgul: Option<Instant> }
static D: Mutex<Durum> = Mutex::new(Durum { istek: None, yuruyen: 0, son_no: 0, mesgul: None });
static ZIL: Condvar = Condvar::new();
const YOK: Duration = Duration::from_secs(30);

/// `f` arka planda bir ya da iki kez çağrılır (yazıldığı gibi, sonra Türkçe harf seçenekleriyle); araya yeni istek girerse çağrılmaz.
pub fn ara(yazi: &str, f: impl Fn(Yanit) + Send + 'static) {
    let mut d = kilit(&D);
    d.istek = Some((yazi.into(), Box::new(f)));
    if d.yuruyen == 0 || d.mesgul.is_some_and(|m| m.elapsed() > Duration::from_secs(15)) {
        d.son_no += 1;
        (d.yuruyen, d.mesgul) = (d.son_no, None);
        let no = d.son_no;
        // iş parçacığı arayüzde açılmaz: üçüncü harfte ilk kez çağrılır, CreateThread yüklü bilgisayarda yüzlerce ms tutabiliyor
        crate::cekirdek::is(move || if std::thread::Builder::new().name("dizin".into()).stack_size(1 << 20).spawn(move || dongu(no)).is_err() { let mut d = kilit(&D); if d.yuruyen == no { d.yuruyen = 0 } });
    }
    ZIL.notify_all();
}
/// Bekleyen isteği düşürür.
pub fn vazgec() { kilit(&D).istek = None }

fn dongu(no: u64) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE); }
    let (mut oturum, mut kapali): (Option<Oturum>, Option<Instant>) = (None, None);
    loop {
        // istek bekle; 30 sn iş yoksa oturumu ve iş parçacığını bırak
        let (yazi, f) = {
            let mut d = kilit(&D);
            d.mesgul = None;
            loop {
                if d.yuruyen != no { drop(d); drop(oturum); unsafe { CoUninitialize() } return } // yerimize yenisi geçmiş
                if d.istek.is_some() {
                    // yazma durulsun: 80 ms içinde yenisi gelirse ona geç
                    let eski = d.istek.take();
                    let (g, _) = ZIL.wait_timeout(d, Duration::from_millis(80)).unwrap_or_else(|z| z.into_inner());
                    d = g;
                    if d.istek.is_some() { continue }
                    if let Some(i) = eski { if d.yuruyen != no { d.istek = Some(i); ZIL.notify_all(); continue } d.mesgul = Some(Instant::now()); break i }
                }
                let (g, s) = ZIL.wait_timeout(d, Duration::from_secs(30)).unwrap_or_else(|z| z.into_inner());
                d = g;
                if s.timed_out() && d.istek.is_none() { if d.yuruyen == no { d.yuruyen = 0 } drop(d); drop(oturum); unsafe { CoUninitialize() } return }
            }
        };
        if kapali.is_some_and(|k| k.elapsed() < YOK) { f(Yanit { bitti: true, dizin_yok: true, l: vec![] }); continue }
        let s = Sorgu::yeni(&yazi);
        let kelime: Vec<String> = yazi.split_whitespace().map(temiz).filter(|k| !k.is_empty()).take(6).collect();
        if kelime.is_empty() { f(Yanit { bitti: true, ..Default::default() }); continue }
        let mut sor = |c: &[Vec<String>]| -> Result<Vec<Dosya>> { if oturum.is_none() { oturum = Some(Oturum::ac()?) } let r = oturum.as_ref().unwrap().sor(&sql(c)); if r.is_err() { oturum = None } r };
        let suz = |l: Vec<Dosya>| -> Vec<Dosya> { l.into_iter().filter(|d| s.bul(&Ad::yeni(&d.ad)).is_some()).collect() };
        match sor(&kelime.iter().map(|k| vec![k.clone()]).collect::<Vec<_>>()) {
            Err(_) => { kapali = Some(Instant::now()); f(Yanit { bitti: true, dizin_yok: true, l: vec![] }) }
            Ok(l) => {
                kapali = None;
                let secenek: Vec<Vec<String>> = kelime.iter().map(|k| yazimlar(k)).collect();
                let bitti = l.len() >= 20 || secenek.iter().all(|x| x.len() == 1);
                f(Yanit { l: suz(l), bitti, dizin_yok: false });
                if bitti || kilit(&D).istek.is_some() { continue }
                f(Yanit { l: sor(&secenek).map(suz).unwrap_or_default(), bitti: true, dizin_yok: false });
            }
        }
    }
}

/// Tırnak ve joker sorgu dilinin parçasıdır; kullanıcının yazısı oraya karışmaz.
fn temiz(k: &str) -> String { k.chars().filter(|c| !"\"*?'%[]".contains(*c) && !c.is_control()).take(64).collect() }
fn sql(kelime: &[Vec<String>]) -> String {
    let k: Vec<String> = kelime.iter().map(|s| format!("CONTAINS(System.FileName, '{}')", s.iter().map(|y| format!("\"{y}*\"")).collect::<Vec<_>>().join(" OR "))).collect();
    format!("SELECT TOP 40 System.ItemUrl, System.ItemType FROM SystemIndex WHERE SCOPE='file:' AND {} ORDER BY System.DateModified DESC", k.join(" AND "))
}
/// Dizin ş ile s'yi ayırır: aksansız yazılan kelimenin olası Türkçe yazılışları (en çok 8: yazıldığı gibi, hepsi Türkçe, tek harfi, iki harfi değişmiş).
fn yazimlar(k: &str) -> Vec<String> {
    let cevir = |c: char| match c { 'c' => 'ç', 'g' => 'ğ', 'i' => 'ı', 'ı' => 'i', 'o' => 'ö', 's' => 'ş', 'u' => 'ü', _ => c };
    let h: Vec<char> = k.chars().flat_map(|c| if c == 'I' || c == 'İ' { 'i'.to_lowercase() } else { c.to_lowercase() }).filter(|c| *c != '\u{307}').collect();
    let yer: Vec<usize> = (0..h.len()).filter(|i| cevir(h[*i]) != h[*i]).collect();
    let yap = |l: &[usize]| h.iter().enumerate().map(|(i, c)| if l.contains(&i) { cevir(*c) } else { *c }).collect::<String>();
    let mut s = vec![yap(&[]), yap(&yer)];
    s.extend(yer.iter().map(|i| yap(&[*i])));
    for (n, a) in yer.iter().enumerate() { for b in &yer[n + 1..] { s.push(yap(&[*a, *b])) } }
    let mut t: Vec<String> = Vec::new();
    for y in s { if !t.contains(&y) { t.push(y) } if t.len() == 8 { break } }
    t
}
/// `file:C:/a/b%20c.txt` olduğu gibidir; yalnız `file:///` ve `file://sunucu` biçimleri yüzdeyle kodlanır.
fn yol(url: &str) -> Option<String> {
    let s = url.strip_prefix("file:")?;
    let coz = |s: &str| { let b = s.as_bytes(); let (mut v, mut i) = (Vec::with_capacity(b.len()), 0); while i < b.len() { match (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten() { Some(x) => { v.push(x); i += 3 } None => { v.push(b[i]); i += 1 } } } String::from_utf8_lossy(&v).into_owned() };
    let y = if let Some(k) = s.strip_prefix("///") { coz(k) } else if let Some(k) = s.strip_prefix("//") { format!("//{}", coz(k)) } else { s.into() }.replace('/', "\\");
    let b = y.as_bytes();
    (y.starts_with("\\\\") || b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\").then_some(y)
}

const EN: usize = 1040; // UTF-16 birimi
#[repr(C)]
struct Satir { d1: u32, d2: u32, b1: usize, b2: usize, url: [u16; EN], tur: [u16; 64] }
struct Oturum(IDBCreateCommand);
impl Oturum {
    fn ac() -> Result<Oturum> {
        unsafe {
            let m: ISearchManager = CoCreateInstance(&CSearchManager, None, CLSCTX_LOCAL_SERVER)?;
            let c = m.GetCatalog(w!("SystemIndex"))?.GetQueryHelper()?.ConnectionString()?;
            let i: IDataInitialize = CoCreateInstance(&MSDAINITIALIZE, None, CLSCTX_INPROC_SERVER)?;
            let mut k = None;
            let r = i.GetDataSource(None, CLSCTX_INPROC_SERVER.0, PCWSTR(c.0), &IDBInitialize::IID, &mut k);
            CoTaskMemFree(Some(c.0 as _));
            r?;
            let k: IDBInitialize = k.ok_or(E_POINTER)?.cast()?;
            k.Initialize()?;
            Ok(Oturum(k.cast::<IDBCreateSession>()?.CreateSession(None, &IDBCreateCommand::IID)?.cast()?))
        }
    }
    fn sor(&self, sql: &str) -> Result<Vec<Dosya>> {
        unsafe {
            let k: ICommandText = self.0.CreateCommand(None, &ICommandText::IID)?.cast()?;
            k.SetCommandText(&GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d), &HSTRING::from(sql))?;
            let mut r = None;
            // yalnız gürültü sözcük: hata değil, sonuç yok
            if let Err(e) = k.Execute(None, &IRowset::IID, None, None, Some(&mut r)) { return if e.code().0 as u32 == 0x8004_1605 { Ok(vec![]) } else { Err(e) } }
            let Some(r) = r else { return Ok(vec![]) };
            let (r, e): (IRowset, IAccessor) = (r.cast()?, r.cast()?);
            let bag = |n: usize, d: usize, b: usize, v: usize, en: usize| DBBINDING { iOrdinal: n, obValue: v, obLength: b, obStatus: d, dwPart: (DBPART_VALUE.0 | DBPART_LENGTH.0 | DBPART_STATUS.0) as u32, dwMemOwner: DBMEMOWNER_CLIENTOWNED.0 as u32, eParamIO: DBPARAMIO_NOTPARAM.0 as u32, cbMaxLen: en, wType: DBTYPE_WSTR.0 as u16, ..Default::default() };
            use std::mem::offset_of;
            let baglar = [bag(1, offset_of!(Satir, d1), offset_of!(Satir, b1), offset_of!(Satir, url), EN * 2), bag(2, offset_of!(Satir, d2), offset_of!(Satir, b2), offset_of!(Satir, tur), 128)];
            let mut h = HACCESSOR::default();
            e.CreateAccessor(DBACCESSOR_ROWDATA.0 as u32, 2, baglar.as_ptr(), 0, &mut h, None)?;
            let mut l = Vec::new();
            let mut sat: Box<Satir> = Box::new(std::mem::zeroed());
            loop {
                let (mut n, mut satirlar) = (0usize, [0usize; 32]);
                // satır tutamaçları bizim diziye yazılsın (boş işaretçide sağlayıcı kendi ayırır)
                let mut p = satirlar.as_mut_ptr();
                let son = (Interface::vtable(&r).GetNextRows)(Interface::as_raw(&r), 0, 0, 32, &mut n, &mut p as *mut _ as _);
                for s in &satirlar[..n.min(32)] {
                    // durum her sütunda okunur: boş değer, önceki satırın yazısını tamponda bırakır
                    (sat.d1, sat.d2) = (u32::MAX, u32::MAX);
                    if r.GetData(*s, h, &mut *sat as *mut Satir as _).is_err() || sat.d1 != DBSTATUS_S_OK.0 as u32 { continue }
                    let yazi = |b: &[u16], n: usize| String::from_utf16_lossy(&b[..(n / 2).min(b.len())]);
                    let Some(y) = yol(&yazi(&sat.url, sat.b1)) else { continue };
                    let kucuk = y.to_lowercase();
                    if kucuk.contains("\\appdata\\") || kucuk.contains("\\start menu\\") || kucuk.contains("\\$recycle.bin\\") { continue }
                    l.push(Dosya::yeni(&y, sat.d2 == DBSTATUS_S_OK.0 as u32 && yazi(&sat.tur, sat.b2) == "Directory", 0));
                }
                if n > 0 { let _ = r.ReleaseRows(n, satirlar.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut()); }
                if son != S_OK || n == 0 { break }
            }
            let _ = e.ReleaseAccessor(h, None);
            Ok(l)
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::{super::esle, *};
    /// İş parçacığı arka plandan açılır; yanıt yine gelir (gerçek dizin, salt okuma; yalnız geldiğine bakılır).
    #[test] fn ara_yanitlar() {
        let (g, a) = std::sync::mpsc::channel();
        ara("wbd-olmayan-dosya-adi", move |y| if y.bitti { let _ = g.send(()); });
        a.recv_timeout(Duration::from_secs(60)).expect("dizin yanıtlamadı");
    }
    #[test] fn sorgu_metni() {
        assert_eq!(temiz("ra\"p*or'"), "rapor"); let s = sql(&[vec!["a".into(), "b".into()], vec!["c".into()]]);
        assert!(s.contains("CONTAINS(System.FileName, '\"a*\" OR \"b*\"') AND CONTAINS(System.FileName, '\"c*\"')"), "{s}");
    }
    #[test] fn yazilislar() {
        assert_eq!(yazimlar("guz")[..2], ["guz", "ğüz"]); assert!(yazimlar("guz").contains(&"güz".to_string()));
        assert_eq!(yazimlar("tablet"), ["tablet"]); assert!(yazimlar("siir").contains(&"şiir".to_string())); assert!(yazimlar("cocuklugumuz").len() == 8); assert!(yazimlar("İŞ").iter().all(|y| esle::katla(y) == "is"));
    }
    #[test] fn adres_cevirme() {
        for (u, y) in [("file:C:/a/b%20c.txt", Some(r"C:\a\b%20c.txt")), ("file:C:/a/x#1.txt", Some(r"C:\a\x#1.txt")), ("file:///C:/a%20b/%C5%9F.txt", Some(r"C:\a b\ş.txt")), ("file://sunucu/pay/a%20b", Some(r"\\sunucu\pay\a b")), ("csc://x/y", None), ("file:x", None)] { assert_eq!(yol(u).as_deref(), y, "{u}") }
    }
    /// Gerçek dizin (salt okuma): çalışıyorsa sorgu hatasız döner. Yalnız sayı yazılır.
    #[test] fn dizin_calisir() {
        let s = std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            match Oturum::ac() { Ok(o) => { let l = o.sor(&sql(&[vec!["a".into()]])).expect("sorgu"); assert!(l.iter().all(|d| !d.ad.is_empty())); let t = Instant::now(); let n = o.sor(&sql(&[vec!["re".into(), "ra".into()]])).expect("sorgu").len(); format!("dizin: {} ve {n} sonuç, {} ms", l.len(), t.elapsed().as_millis()) } Err(e) => format!("dizin yok: {:x}", e.code().0) }
        }).join().unwrap();
        println!("{s}");
    }
}
