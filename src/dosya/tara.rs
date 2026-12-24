//! Klasör okuma motoru: satırlar, Windows Gezgini gibi doğal Türkçe sıralama, süzme, tazelemede birleştirme. Hepsi arka planda çalışır.
use super::{bicim::Aranan, depo::{Iptal, Oge}, yol};
use crate::cekirdek::surum;
use std::{cmp::Ordering::*, sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, Globalization::*, Storage::FileSystem::*, System::LibraryLoader::*}, core::*};

pub const GIZLI: u32 = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
/// İçeriği bu bilgisayarda olmayan bulut dosyası: önizleme ve küçük resim için okunursa iner.
pub const BULUTTA: u32 = 0x1000 | 0x40000 | 0x400000;
pub const BAGLANTI: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0;

/// Listedeki satır. Değişmez; sekmeler, işçiler ve ekran aynı satırı paylaşır.
#[derive(Debug, Default)]
pub struct Satir {
    pub ad: String,
    /// Tam yol; yoksa klasör + ad.
    pub yol: Option<String>,
    pub klasor: bool, pub boyut: u64, pub tarih: i64, pub oz: u32,
    /// Tür sütununda gösterilecek özel yazı (sürücünün boş alanı, ağ yerinin türü).
    pub ek: Option<String>,
    /// Sekme içinde değişmeyen numara: seçim ve odak buna bağlıdır; sıralama, süzme ve tazeleme bozmaz.
    pub no: u32,
    pub(super) anahtar: Vec<u8>,
}
pub type Liste = Arc<Vec<Arc<Satir>>>;
impl Satir {
    pub fn yeni(ad: String, klasor: bool, boyut: u64, tarih: i64, oz: u32) -> Satir { Satir { anahtar: anahtar(&ad), ad, klasor, boyut, tarih, oz, ..Default::default() } }
    /// Sıradaki yerini adından başka bir şey belirler (sürücünün harfi).
    pub fn anahtarla(self, a: &str) -> Satir { Satir { anahtar: anahtar(a), ..self } }
    pub fn tam(&self, klasor: &str) -> String { self.yol.clone().unwrap_or_else(|| yol::birlestir(klasor, &self.ad)) }
    pub fn bulutta(&self) -> bool { self.oz & BULUTTA != 0 }
    fn ayni(&self, o: &Satir) -> bool { self.ad == o.ad && self.yol == o.yol && self.klasor == o.klasor && self.boyut == o.boyut && self.tarih == o.tarih && self.oz == o.oz && self.ek == o.ek }
    fn sira(&self, o: &Satir) -> std::cmp::Ordering { o.klasor.cmp(&self.klasor).then_with(|| self.anahtar.cmp(&o.anahtar)).then_with(|| self.ad.cmp(&o.ad)).then_with(|| self.yol.cmp(&o.yol)) }
}
impl From<Oge> for Satir { fn from(o: Oge) -> Satir { Satir { yol: Some(o.yol), ..Satir::yeni(o.ad, o.klasor, o.boyut, o.tarih, o.oznitelik) } } }

/// Karşılaştırması bayt bayt yapılan sıralama anahtarı: Türkçe, harf büyüklüğü önemsiz, "2" "10"dan önce.
pub fn anahtar(ad: &str) -> Vec<u8> {
    let u: Vec<u16> = ad.encode_utf16().collect();
    let mut b = [0u16; 512];
    let al = |b: &mut [u16]| unsafe { LCMapStringEx(w!("tr-TR"), LCMAP_SORTKEY | NORM_LINGUISTIC_CASING.0 | NORM_IGNORECASE.0 | SORT_DIGITSASNUMBERS.0, &u, Some(b), None, None, LPARAM(0)) } as usize; // boy ve dönüş bayt
    let bayt = |b: &[u16], n: usize| b.iter().flat_map(|x| x.to_le_bytes()).take(n).collect();
    match al(&mut b) { 0 if !u.is_empty() => { let mut b = vec![0u16; u.len() * 12 + 64]; let n = al(&mut b); if n == 0 { ad.to_lowercase().into_bytes() } else { bayt(&b, n) } } n => bayt(&b, n) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sutun { Ad, Tarih, Tur, Boyut }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sira { pub sutun: Sutun, pub ters: bool }
impl Default for Sira { fn default() -> Sira { Sira { sutun: Sutun::Ad, ters: false } } }

/// Ekrandaki liste: süzülmüş ve sıralanmış. Klasörler hep önde. `hepsi` ada göre sıralıdır, eşitlikte o sıra korunur.
pub fn duzenle(hepsi: &[Arc<Satir>], s: Sira, suz: &Aranan) -> Vec<Arc<Satir>> {
    let mut l: Vec<Arc<Satir>> = if suz.bos() { hepsi.to_vec() } else { hepsi.iter().filter(|x| suz.yeri(&x.ad).is_some()).cloned().collect() };
    let yon = |o: std::cmp::Ordering| if s.ters { o.reverse() } else { o };
    match s.sutun {
        Sutun::Ad => if s.ters { let k = l.iter().take_while(|x| x.klasor).count(); l[..k].reverse(); l[k..].reverse() },
        Sutun::Tarih => l.sort_by(|a, b| b.klasor.cmp(&a.klasor).then_with(|| yon(a.tarih.cmp(&b.tarih)))),
        Sutun::Boyut => l.sort_by(|a, b| b.klasor.cmp(&a.klasor).then_with(|| yon(a.boyut.cmp(&b.boyut)))),
        Sutun::Tur => { let mut v: Vec<(String, Arc<Satir>)> = l.into_iter().map(|x| (x.ek.clone().unwrap_or_else(|| if x.klasor { String::new() } else { yol::uzanti(&x.ad).to_lowercase() }), x)).collect(); v.sort_by(|a, b| b.1.klasor.cmp(&a.1.klasor).then_with(|| yon(a.0.cmp(&b.0)))); l = v.into_iter().map(|x| x.1).collect() }
    }
    l
}

/// Okunan satırları ada göre sıralı listeye katar. `eski` verilirse sonuç yalnız `yeni`dekilerdir ama değişmeyen satırlar aynen (numarasıyla) kalır.
pub fn birlestir(eski: Option<&[Arc<Satir>]>, mut yeni: Vec<Satir>, no: &AtomicU32) -> Vec<Arc<Satir>> {
    yeni.sort_unstable_by(Satir::sira);
    let mut e = eski.unwrap_or(&[]).iter().peekable();
    yeni.into_iter().map(|mut y| {
        while e.peek().is_some_and(|x| x.sira(&y) == Less) { e.next(); }
        if let Some(x) = e.peek().filter(|x| x.sira(&y) == Equal) { if x.ayni(&y) { return (*x).clone() } y.no = x.no } else { y.no = no.fetch_add(1, Relaxed) }
        Arc::new(y)
    }).collect()
}
/// İki sıralı listeyi birleştirir (parça parça gelen okuma, arama sonuçları).
pub fn ekle(l: Vec<Arc<Satir>>, y: Vec<Arc<Satir>>) -> Vec<Arc<Satir>> {
    if l.is_empty() { return y } if y.is_empty() { return l }
    let mut s = Vec::with_capacity(l.len() + y.len());
    let (mut a, mut b) = (l.into_iter().peekable(), y.into_iter().peekable());
    while let (Some(x), Some(z)) = (a.peek(), b.peek()) { if x.sira(z) != Greater { s.extend(a.next()) } else { s.extend(b.next()) } }
    s.extend(a); s.extend(b);
    s
}
/// Klasörde değişen tek öğe: yeniden adlandırıldıysa eski adı; satırı yoksa silinmiş.
#[derive(Debug, Default)]
pub struct Degisim { pub eski: Option<String>, pub ad: String, pub satir: Option<Satir> }
/// Değişiklikleri listeye işler; dokunulmayan satırlar aynen kalır. Hiçbir satır değişmediyse None.
pub fn isle(l: &[Arc<Satir>], d: Vec<Degisim>, no: &AtomicU32) -> Option<Vec<Arc<Satir>>> {
    use std::collections::HashMap;
    let mut m: HashMap<String, Option<Satir>> = HashMap::new();
    let mut numara: HashMap<String, String> = HashMap::new(); // yeni ad → numarası alınacak eski ad
    for x in d { if let Some(e) = x.eski { m.insert(e.clone(), None); let ilk = numara.remove(&e).unwrap_or(e); numara.insert(x.ad.clone(), ilk); } m.insert(x.ad, x.satir); }
    let mut nolar: HashMap<&str, u32> = HashMap::new();
    let mut degisti = false;
    let mut s: Vec<Arc<Satir>> = Vec::with_capacity(l.len() + 8);
    for x in l { match m.get(&x.ad) {
        None => s.push(x.clone()),
        Some(Some(y)) if x.ayni(y) => { s.push(x.clone()); m.remove(&x.ad); }
        Some(_) => { nolar.insert(&x.ad, x.no); degisti = true }
    } }
    let ekle_l: Vec<Arc<Satir>> = m.into_iter().filter_map(|(ad, y)| y.map(|mut y| { y.no = nolar.get(ad.as_str()).or_else(|| numara.get(&ad).and_then(|e| nolar.get(e.as_str()))).copied().unwrap_or_else(|| no.fetch_add(1, Relaxed)); Arc::new(y) })).collect();
    degisti |= !ekle_l.is_empty();
    degisti.then(|| { let mut e = ekle_l; e.sort_unstable_by(|a, b| a.sira(b)); ekle(s, e) })
}

fn satir(d: &WIN32_FIND_DATAW) -> Satir {
    let n = d.cFileName.iter().position(|x| *x == 0).unwrap_or(d.cFileName.len());
    let klasor = d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    let boyut = if klasor { 0 } else { (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64 };
    // kestirme: eşsiz UTF-16 vekili taşıyan adlar bozuk görünür ve açılamaz, böyle bir ad bildirilirse Vec<u16> tutulmalı
    Satir::yeni(String::from_utf16_lossy(&d.cFileName[..n]), klasor, boyut, (d.ftLastWriteTime.dwHighDateTime as i64) << 32 | d.ftLastWriteTime.dwLowDateTime as i64, d.dwFileAttributes)
}
struct Bul(HANDLE);
impl Drop for Bul { fn drop(&mut self) { unsafe { let _ = FindClose(self.0); } } }
fn kod() -> u32 { unsafe { GetLastError().0 } }
fn bul(desen: &str, d: &mut WIN32_FIND_DATAW) -> std::result::Result<Bul, u32> {
    let y = yol::genis(desen);
    let mut ac = |bilgi, ek| unsafe { FindFirstFileExW(&y, bilgi, d as *mut _ as _, FindExSearchNameMatch, None, ek).map(Bul).map_err(|_| kod()) };
    match ac(FindExInfoBasic, FIND_FIRST_EX_LARGE_FETCH) { Err(1 | 50 | 87) => ac(FindExInfoStandard, FIND_FIRST_EX_FLAGS(0)), s => s }
}
/// Bulut dosyalarının gerçek öznitelikleri görünsün; boş kart okuyucu sistem kutusu açmasın.
pub fn isci_hazirla() {
    use windows::Win32::System::Diagnostics::Debug::*;
    unsafe {
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX, None);
        if surum() >= 17134 { if let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("RtlSetThreadPlaceholderCompatibilityMode"))) { std::mem::transmute::<_, extern "system" fn(i8) -> i8>(f)(2); } }
    }
}
/// Klasörü okur; satırlar `ver`e parça parça gider: ilki ~8 ms'de, sonrakiler 150 ms'de bir. Hata: Windows hata kodu.
pub fn tara_esz(klasor: &str, gizli: bool, iptal: &Iptal, mut ver: impl FnMut(Vec<Satir>)) -> std::result::Result<(), u32> {
    isci_hazirla();
    if iptal.edildi() { return Err(ERROR_CANCELLED.0) } // sırada beklerken vazgeçildi: diske hiç gitme
    let mut d = WIN32_FIND_DATAW::default();
    let h = match bul(&yol::birlestir(klasor, "*"), &mut d) { Ok(h) => h, Err(2 | 18) => return Ok(()), Err(k) => return Err(k) };
    let (mut l, mut son, mut aralik) = (Vec::with_capacity(512), Instant::now(), Duration::from_millis(8));
    for i in 1u32.. {
        let nokta = d.cFileName[0] == 46 && (d.cFileName[1] == 0 || d.cFileName[1] == 46 && d.cFileName[2] == 0);
        if !nokta && (gizli || d.dwFileAttributes & GIZLI == 0) { l.push(satir(&d)) }
        if i % 128 == 0 {
            if iptal.edildi() { return Err(ERROR_CANCELLED.0) }
            if son.elapsed() > aralik && !l.is_empty() { ver(std::mem::take(&mut l)); (son, aralik) = (Instant::now(), Duration::from_millis(150)) }
        }
        if unsafe { FindNextFileW(h.0, &mut d) }.is_err() { let k = kod(); ver(l); return if k == ERROR_NO_MORE_FILES.0 { Ok(()) } else { Err(k) } }
    }
    Ok(())
}
/// Tek bir öğenin şu anki satırı; yoksa None.
pub fn tek_esz(klasor: &str, ad: &str) -> Option<Satir> { let mut d = WIN32_FIND_DATAW::default(); bul(&yol::birlestir(klasor, ad), &mut d).ok().map(|_| satir(&d)) }

/// Oturum açmakla geçebilecek ağ hataları.
pub fn giris_ister(k: u32) -> bool { matches!(k, 5 | 86 | 1219 | 1244 | 1326 | 1327 | 1330 | 1331 | 1907 | 2202) }
/// Kullanıcıya gösterilecek neden ve çözüm.
pub fn hata_yazi(k: u32, y: &str) -> String {
    let ad = yol::ad(y);
    match k {
        2 | 3 | 15 | 123 | 161 => format!("Klasör bulunamadı: {y}"),
        5 => format!("“{ad}” klasörünü görme iznin yok"),
        21 | 1112 | 1005 | 1167 => format!("{ad} sürücüsü hazır değil: disk takılı mı?"),
        super::yerler::KILITLI => format!("{ad} BitLocker ile kilitli: sağ tık › Diğer seçenekler'den kilidini aç"),
        53 | 59 | 64 | 67 | 121 | 1203 | 1222 | 1231 | 1232 | 1460 => format!("{ad} yanıt vermiyor: ağ bağlantısını ve bilgisayarın açık olduğunu denetle"),
        k if giris_ister(k) => format!("{ad} için oturum açılamadı"),
        k => { let m = Error::from(WIN32_ERROR(k)).message(); let m = m.trim().trim_end_matches('.'); if m.is_empty() { format!("“{ad}” açılamadı (hata {k})") } else { m.into() } }
    }
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    use std::path::PathBuf;
    pub fn klasor(ad: &str) -> PathBuf { let k = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama")).join(ad); let _ = std::fs::remove_dir_all(&k); std::fs::create_dir_all(&k).unwrap(); k }
    pub fn yazi(k: &std::path::Path) -> String { k.to_string_lossy().replace('/', "\\") }
    fn l(ad: &[&str]) -> Vec<Arc<Satir>> { birlestir(None, ad.iter().map(|a| Satir::yeni(a.trim_end_matches('/').into(), a.ends_with('/'), a.len() as u64, 0, 0)).collect(), &AtomicU32::new(0)) }
    fn ad(l: &[Arc<Satir>]) -> Vec<&str> { l.iter().map(|x| x.ad.as_str()).collect() }
    #[test] fn dogal_turkce_sira() {
        assert_eq!(ad(&l(&["dosya 10.txt", "Zil", "dosya 2.txt", "çam", "Cam", "ışık", "iğne", "b/", "A/", "şeker", "Su"])), ["A", "b", "Cam", "çam", "dosya 2.txt", "dosya 10.txt", "ışık", "iğne", "Su", "şeker", "Zil"]);
        assert!(!anahtar(&"uzun ad ".repeat(400)).is_empty());
        let x = l(&["a.txt", "bb.jpg", "ccc.txt", "k/", "m/"]);
        let d = |sutun, ters| ad(&duzenle(&x, Sira { sutun, ters }, &Aranan::default())).join(" ");
        assert_eq!([d(Sutun::Ad, true), d(Sutun::Boyut, true), d(Sutun::Tur, false), d(Sutun::Tarih, false)], ["m k ccc.txt bb.jpg a.txt", "k m ccc.txt bb.jpg a.txt", "k m bb.jpg a.txt ccc.txt", "k m a.txt bb.jpg ccc.txt"]);
        assert_eq!(ad(&duzenle(&x, Sira::default(), &Aranan::yeni("TXT"))), ["a.txt", "ccc.txt"]);
    }
    #[test] fn tazeleme_numarayi_korur() {
        let n = AtomicU32::new(10);
        let e = l(&["a", "b", "c"]);
        let y = birlestir(Some(&e), vec![Satir::yeni("c".into(), false, 1, 0, 0), Satir::yeni("b".into(), false, 99, 0, 0), Satir::yeni("0".into(), false, 1, 0, 0)], &n);
        assert_eq!(ad(&y), ["0", "b", "c"]);
        assert_eq!(y.iter().map(|x| x.no).collect::<Vec<_>>(), [10, 1, 2]);
        assert!(Arc::ptr_eq(&y[2], &e[2]) && !Arc::ptr_eq(&y[1], &e[1]), "değişmeyen satır aynı kalır");
    }
    #[test] fn degisim_isleme() {
        let n = AtomicU32::new(10);
        let e = l(&["a", "b", "c"]);
        let s = |a: &str, b| Some(Satir::yeni(a.into(), false, b, 0, 0));
        assert!(isle(&e, vec![Degisim { ad: "b".into(), satir: s("b", 1), eski: None }, Degisim { ad: "yok".into(), ..Default::default() }], &n).is_none(), "gerçekte değişmedi");
        let y = isle(&e, vec![Degisim { ad: "z".into(), eski: Some("a".into()), satir: s("z", 1) }, Degisim { ad: "c".into(), ..Default::default() }, Degisim { ad: "aa".into(), satir: s("aa", 5), eski: None }], &n).unwrap();
        assert_eq!(y.iter().map(|x| (x.ad.as_str(), x.no)).collect::<Vec<_>>(), [("aa", 10), ("b", 1), ("z", 0)]);
        // güvenli kaydetme: a → yedek, geçici → a. "a" yeni numara alır, yedek eskisini taşır
        let y = isle(&e, vec![Degisim { ad: "a.yedek".into(), eski: Some("a".into()), satir: s("a.yedek", 1) }, Degisim { ad: "a".into(), eski: Some("tmp".into()), satir: s("a", 7) }], &n).unwrap();
        assert_eq!(ad(&y), ["a", "a.yedek", "b", "c"]);
    }
    #[test] fn kilitli_surucu() { assert!(hata_yazi(0x8031_0000, r"E:\").starts_with("E: BitLocker")); }
    #[test] fn klasor_okuma() {
        let k = klasor("tara");
        for i in 0..300 { std::fs::write(k.join(format!("d{i}.txt")), vec![0; i]).unwrap() }
        std::fs::create_dir(k.join("Alt Klasör")).unwrap();
        let mut n = Vec::new();
        assert_eq!(tara_esz(&yazi(&k), false, &Iptal::default(), |l| n.extend(l)), Ok(()));
        assert_eq!(n.len(), 301); assert!(n.iter().any(|x| x.klasor && x.ad == "Alt Klasör") && n.iter().any(|x| x.ad == "d7.txt" && x.boyut == 7 && x.tarih > 0));
        assert_eq!(tek_esz(&yazi(&k), "d9.txt").map(|x| x.boyut), Some(9)); assert!(tek_esz(&yazi(&k), "yok").is_none());
        assert_eq!(tara_esz(&yazi(&k.join("yok")), false, &Iptal::default(), |_| {}), Err(3));
        assert_eq!(tara_esz(&yazi(&k.join("d1.txt")), false, &Iptal::default(), |_| {}), Err(267));
        assert_eq!(tara_esz(&yazi(&k.join("Alt Klasör")), false, &Iptal::default(), |l| assert!(l.is_empty())), Ok(()));
        let i = Iptal::default(); i.et(); assert_eq!(tara_esz(&yazi(&k), false, &i, |_| {}), Err(ERROR_CANCELLED.0));
        let uzun = k.join("u".repeat(200)).join("v".repeat(200)); std::fs::create_dir_all(format!(r"\\?\{}", yazi(&uzun))).unwrap(); std::fs::write(format!(r"\\?\{}\son.txt", yazi(&uzun)), b"").unwrap();
        let mut n = 0; tara_esz(&yazi(&uzun), false, &Iptal::default(), |l| n += l.len()).unwrap(); assert_eq!(n, 1, "260 karakterden uzun yol");
    }
    /// Elle: `cargo test --profile hizli yuz_bin -- --ignored --nocapture`
    #[test] #[ignore] fn yuz_bin() {
        let k = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama/yuzbin"));
        if !k.exists() { std::fs::create_dir_all(&k).unwrap(); std::thread::scope(|s| for t in 0..8 { let k = &k; s.spawn(move || for i in (t..100_000).step_by(8) { std::fs::write(k.join(format!("IMG_{i} çalışma ({}).{}", i % 97, ["jpg", "txt", "pdf"][i % 3])), b"").unwrap() }); }) }
        for _ in 0..3 {
            let (b, mut ilk, n, mut l) = (Instant::now(), None, AtomicU32::new(0), Vec::new());
            tara_esz(&yazi(&k), false, &Iptal::default(), |y| { l = ekle(std::mem::take(&mut l), birlestir(None, y, &n)); let _ = duzenle(&l, Sira::default(), &Aranan::default()); ilk.get_or_insert((b.elapsed(), l.len())); }).unwrap();
            let t = b.elapsed();
            let s = Instant::now(); let g = duzenle(&l, Sira { sutun: Sutun::Tur, ters: true }, &Aranan::yeni("ça")).len(); let s = s.elapsed();
            println!("{} satır: ilk {:?}, hepsi {t:?}; süz + türe göre sırala {g}: {s:?}", l.len(), ilk.unwrap());
        }
    }
}
