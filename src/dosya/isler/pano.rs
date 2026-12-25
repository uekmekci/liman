//! Dosya panosu ve sürükle-bırak: Windows Gezgini ile ortak biçimler (`CF_HDROP` + `Preferred DropEffect`), posta eki gibi sanal dosyalar,
//! kendi bölmelerimiz arasında FTP adresleri. Panoyu yavaş bir program tutuyor olabilir: hep arka plandaki tek iş parçacığında açılır.
use super::{ftp::ftp_mu, geri, kopya, ortak::*, zip_is, *};
use std::{cell::RefCell, sync::{Mutex, atomic::{AtomicUsize, Ordering::*}, mpsc::channel}, time::Duration};
use windows::{
    Win32::{
        Foundation::*, Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY,
        System::{Com::{StructuredStorage::StgCreateDocfile, *}, DataExchange::*, Memory::*, Ole::*, SystemServices::*, Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}},
        UI::{Shell::*, WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE}},
    },
    core::*,
};

fn bicim(ad: PCWSTR) -> u16 { unsafe { RegisterClipboardFormatW(ad) as u16 } }
const HDROP_: u16 = CF_HDROP.0;
fn ftp_bicimi() -> u16 { bicim(w!("WinBarDesktop.Ftp")) }

// ---------- baytlar
fn u16lar(s: &str) -> impl Iterator<Item = u8> + '_ { s.encode_utf16().chain([0]).flat_map(|x| x.to_le_bytes()) }
/// DROPFILES: 20 baytlık başlık, çift boşla biten UTF-16 yol listesi.
fn hdrop_yap(l: &[String]) -> Vec<u8> { let mut v = vec![0; 20]; v[0] = 20; v[16] = 1; for y in l { v.extend(u16lar(y)) } v.extend([0, 0]); v }
fn hdrop_coz(v: &[u8]) -> Vec<String> {
    if v.len() < 20 { return vec![] }
    let b = u32::from_le_bytes(v[..4].try_into().unwrap()) as usize;
    let Some(v2) = v.get(b..) else { return vec![] };
    if v[16] != 0 { let u: Vec<u16> = v2.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect(); u.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect() }
    else { v2.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| zip_is::sayfadan(0, p)).collect() }
}
/// Kes = 2 (taşı); kopyala = 5 (kopyala | bağlantı).
fn kesik(v: Option<&[u8]>) -> bool { v.is_some_and(|v| v.len() >= 4 && v[0] & 2 != 0) }

// ---------- pano (sınamada sahte)
#[derive(Default)]
struct Sahte { l: Vec<(u16, Vec<u8>)>, sira: u32 }
static SAHTE: Mutex<Sahte> = Mutex::new(Sahte { l: Vec::new(), sira: 1 });
fn sira() -> u32 { if sinamada() { kilit(&SAHTE).sira } else { unsafe { GetClipboardSequenceNumber() } } }
fn hazir(b: u16) -> bool { if sinamada() { kilit(&SAHTE).l.iter().any(|x| x.0 == b) } else { unsafe { IsClipboardFormatAvailable(b as u32) }.is_ok() } }
use crate::cekirdek::pano as cekirdek_pano;
fn yaz_esz(l: Vec<(u16, Vec<u8>)>) -> bool {
    if sinamada() { let mut s = kilit(&SAHTE); s.l = l; s.sira += 1; return true }
    if !cekirdek_pano::ac() { return false }
    let _ = unsafe { EmptyClipboard() };
    let r = l.iter().all(|(b, v)| cekirdek_pano::koy(*b as u32, v));
    let _ = unsafe { CloseClipboard() };
    r
}
fn oku_esz(bicimler: &[u16]) -> Option<Vec<Option<Vec<u8>>>> {
    if sinamada() { let s = kilit(&SAHTE); return Some(bicimler.iter().map(|b| s.l.iter().find(|x| x.0 == *b).map(|x| x.1.clone())).collect()) }
    if !cekirdek_pano::ac() { return None }
    let r = bicimler.iter().map(|b| if hazir(*b) { cekirdek_pano::al(*b as u32) } else { None }).collect();
    let _ = unsafe { CloseClipboard() };
    Some(r)
}
/// FTP öğeleri Windows panosuna dosya olarak sığmaz: burada durur, pano değişince geçersizleşir.
struct FtpPano { yollar: Vec<String>, kes: bool, sira: u32 }
static FTP: Mutex<Option<FtpPano>> = Mutex::new(None);
/// Sıradaki pano yazımları: bitmeden sorulursa "var" denir.
static YAZILAN: AtomicUsize = AtomicUsize::new(0);

pub fn koy(yollar: Vec<String>, kes: bool) {
    if yollar.is_empty() { return }
    YAZILAN.fetch_add(1, SeqCst);
    cekirdek_pano::calistir(move || {
        let ftp = ftp_mu(&yollar[0]);
        let l = if ftp { vec![(CF_UNICODETEXT.0, u16lar(&yollar.join("\r\n")).collect())] } else { vec![(HDROP_, hdrop_yap(&yollar)), (bicim(CFSTR_PREFERREDDROPEFFECT), (if kes { 2u32 } else { 5 }).to_le_bytes().to_vec())] };
        let oldu = yaz_esz(l);
        *kilit(&FTP) = (ftp && oldu).then(|| FtpPano { yollar, kes, sira: sira() });
        YAZILAN.fetch_sub(1, SeqCst);
        if !oldu { crate::cekirdek::ayar::kaydet_satir("hata.txt", "pano: başka bir program tutuyor, dosyalar konamadı") }
    })
}
pub fn var_mi() -> bool { YAZILAN.load(SeqCst) > 0 || hazir(HDROP_) || kilit(&FTP).as_ref().is_some_and(|f| f.sira == sira()) || hazir(bicim(CFSTR_FILEDESCRIPTORW)) }

/// Yapıştırma: dosya listesi, yoksa FTP listesi, yoksa sanal dosyalar.
pub fn yapistir_is(i: &Is, hedef: &str) -> Sonuc {
    i.yaz("Yapıştırılıyor", -1.0, "");
    let (g, a) = channel();
    // aynı sırada okunur: az önceki "kopyala" kesin bitmiş olur
    cekirdek_pano::calistir(move || { let s = sira(); let _ = g.send((s, oku_esz(&[HDROP_, bicim(CFSTR_PREFERREDDROPEFFECT)]))); });
    let (s, v) = loop { match a.recv_timeout(Duration::from_millis(100)) { Ok(x) => break x, Err(_) if i.dur() => return olmadi("Durduruldu"), Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {} Err(_) => return olmadi("Pano okunamadı") } };
    let Some(v) = v else { return olmadi("Pano okunamadı: başka bir program kullanıyor. Yeniden dene") };
    let yollar = v[0].as_deref().map(hdrop_coz).unwrap_or_default();
    if !yollar.is_empty() {
        let kes = kesik(v[1].as_deref());
        let r = aktar_is(i, &yollar, hedef, kes);
        if kes && r.tamam { cekirdek_pano::calistir(move || kesileni_bosalt_esz(s)) } // ikinci yapıştırma yok olmuş dosyaları aramasın
        return r;
    }
    let f = { let f = kilit(&FTP); f.as_ref().filter(|f| f.sira == sira()).map(|f| (f.yollar.clone(), f.kes)) };
    if let Some((l, kes)) = f {
        if l.iter().any(|y| ayni_klasor(ftp_ust(y), hedef)) { return olmadi("Öğeler zaten bu klasörde") }
        if kes { *kilit(&FTP) = None }
        return aktar_is(i, &l, hedef, kes);
    }
    if !hazir(bicim(CFSTR_FILEDESCRIPTORW)) { return olmadi("Panoda dosya yok") }
    let r = unsafe { OleInitialize(None).and_then(|_| OleGetClipboard()) };
    match r.map_err(|e| hata_metni(kod(&e))).and_then(|d| sanal_cikar(i, &d)) {
        Err(e) => olmadi(if i.dur() { "Durduruldu".into() } else { format!("Yapıştırılamadı: {e}") }),
        Ok(l) if ftp_mu(hedef) => aktar_is(i, &l, hedef, false),
        Ok(l) => { let o = kopya::klasore(i, &l, hedef, true); let n = o.yeni.len(); if n > 0 { geri::ekle(format!("yapıştırma ({n} öğe)"), geri::Adim::Yeni(geri::izle(&o.yeni.iter().map(|x| (String::new(), x.1.clone())).collect::<Vec<_>>()))) } ozetle("yapıştırıldı", o.tamam, l.len(), o.vazgecti, o.hatalar, o.sec) }
    }
}
fn ftp_ust(y: &str) -> &str { &y[..y.trim_end_matches('/').rfind('/').unwrap_or(0)] }
fn ayni_klasor(a: &str, b: &str) -> bool { a.trim_end_matches(['/', '\\']) == b.trim_end_matches(['/', '\\']) }
/// Kes-yapıştır bitti: kaynağa (Gezgin) söyle, pano hâlâ aynıysa boşalt. "Performed DropEffect = taşı" DENMEZ: kaynak dosyaları bir de o silerdi.
fn kesileni_bosalt_esz(s: u32) {
    if sira() != s { return }
    if sinamada() { let mut p = kilit(&SAHTE); p.l.clear(); p.sira += 1; return }
    unsafe {
        if let Ok(d) = OleGetClipboard() { let _ = veri_koy(&d, bicim(CFSTR_PASTESUCCEEDED), &2u32.to_le_bytes()); }
        if sira() == s && cekirdek_pano::ac() { let _ = EmptyClipboard(); let _ = CloseClipboard(); }
    }
}

// ---------- veri nesnesi
fn istek(b: u16, sirasi: i32, tur: TYMED) -> FORMATETC { FORMATETC { cfFormat: b, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: sirasi, tymed: tur.0 as u32 } }
fn veri_koy(d: &IDataObject, b: u16, v: &[u8]) -> Result<()> {
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, v.len().max(1))?;
        std::ptr::copy_nonoverlapping(v.as_ptr(), GlobalLock(g) as *mut u8, v.len());
        let _ = GlobalUnlock(g);
        let m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: Default::default() };
        d.SetData(&istek(b, -1, TYMED_HGLOBAL), &m, true).inspect_err(|_| { let _ = GlobalFree(Some(g)); })
    }
}
fn hglobal(g: HGLOBAL) -> Vec<u8> { unsafe { let p = GlobalLock(g) as *const u8; if p.is_null() { return vec![] } let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec(); let _ = GlobalUnlock(g); v } }
fn veri_al(d: &IDataObject, b: u16) -> Option<Vec<u8>> { unsafe { let mut m = d.GetData(&istek(b, -1, TYMED_HGLOBAL)).ok()?; let v = (m.tymed == TYMED_HGLOBAL.0 as u32).then(|| hglobal(m.u.hGlobal)); ReleaseStgMedium(&mut m); v } }
fn sunuyor(d: &IDataObject, b: u16) -> bool { unsafe { d.QueryGetData(&istek(b, -1, TYMED_HGLOBAL)) == S_OK } }
/// Nesnedeki yollar: önce kendi FTP biçimimiz, sonra dosya listesi.
fn yollari(d: &IDataObject) -> Vec<String> { if sunuyor(d, ftp_bicimi()) && let Some(v) = veri_al(d, ftp_bicimi()) { return hdrop_coz(&v) } if sunuyor(d, HDROP_) { veri_al(d, HDROP_).map(|v| hdrop_coz(&v)).unwrap_or_default() } else { vec![] } }

/// Geçici dosyalarımızın kökü; bitmiş süreçlerden kalanlar ilk kullanımda, bizimkiler gezgin açılırken `gecici_temizle` ile gider.
pub fn gecici_kok() -> String { format!(r"{}\WinBarDesktop-ftp", if sinamada() { concat!(env!("CARGO_MANIFEST_DIR"), r"\target\sinama-gecici").replace('/', "\\") } else { std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string() }) }
/// Klasör adı sürecin numarasıyla başlar: çalışan başka bir sürecinkine dokunulmaz.
pub fn gecicileri_sil(bizimkiler: bool) {
    let suruyor = |n: u32| unsafe { match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, n) { Ok(h) => { let mut k = 0; let r = GetExitCodeProcess(h, &mut k); let _ = CloseHandle(h); r.is_err() || k == STILL_ACTIVE.0 as u32 } Err(e) => kod(&e) == ERROR_ACCESS_DENIED.0 } };
    let _ = listele(&gecici_kok(), &mut |x| { let no = x.oge.ad.split('-').next().and_then(|n| u32::from_str_radix(n, 16).ok()); if no.is_none_or(|n| if n == std::process::id() { bizimkiler } else { !suruyor(n) }) { let _ = std::fs::remove_dir_all(uzun(&x.oge.yol)); } true });
    if bizimkiler { let _ = std::fs::remove_dir(uzun(&gecici_kok())); }
}
pub fn gecici_klasor() -> std::result::Result<String, String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    static ILK: std::sync::Once = std::sync::Once::new();
    ILK.call_once(|| is(|| gecicileri_sil(false)));
    let k = format!(r"{}\{:x}-{:x}-{:x}", gecici_kok(), std::process::id(), simdi(), N.fetch_add(1, Relaxed));
    std::fs::create_dir_all(uzun(&k)).map(|_| k).map_err(|e| format!("geçici klasör açılamadı; {}", hata_metni(iok(&e))))
}
/// Sanal dosyaları (posta eki, uzak masaüstü panosu, tarayıcı resmi) geçici klasöre yazar; en üst düzeydeki yollar döner.
fn sanal_cikar(i: &Is, d: &IDataObject) -> std::result::Result<Vec<String>, String> {
    let k = gecici_klasor()?;
    sanal_yaz(i, d, &k).inspect_err(|_| { i.temizlik.store(true, Relaxed); let _ = std::fs::remove_dir_all(uzun(&k)); }) // yarım kalan ekler geçici klasörde birikmesin
}
fn sanal_yaz(i: &Is, d: &IDataObject, k: &str) -> std::result::Result<Vec<String>, String> {
    let v = veri_al(d, bicim(CFSTR_FILEDESCRIPTORW)).unwrap_or_default();
    let boy = size_of::<FILEDESCRIPTORW>();
    let n = if v.len() < 4 { 0 } else { (u32::from_le_bytes(v[..4].try_into().unwrap()) as usize).min((v.len() - 4) / boy) };
    if n == 0 { return Err("alınacak dosya yok".into()) }
    let icerik = bicim(CFSTR_FILECONTENTS);
    let mut ust: Vec<String> = Vec::new();
    for j in 0..n {
        if i.dur() { return Err("durduruldu".into()) }
        let t = unsafe { std::ptr::read_unaligned(v[4 + j * boy..].as_ptr() as *const FILEDESCRIPTORW) };
        let ad = { let a = t.cFileName; String::from_utf16_lossy(&a[..a.iter().position(|c| *c == 0).unwrap_or(260)]) };
        let Some(g) = zip_is::guvenli_yol(&ad.replace(':', "_")) else { continue };
        let ilk = g.split('\\').next().unwrap_or("").to_string();
        let mut y = birlestir(k, &g);
        i.yaz("Alınıyor", j as f32 / n as f32, ad);
        if t.dwFlags & FD_ATTRIBUTES.0 as u32 != 0 && t.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 { let _ = std::fs::create_dir_all(uzun(&y)); } else {
            let u = ust_klasor(&y).to_string();
            let _ = std::fs::create_dir_all(uzun(&u));
            if var(&y) { y = birlestir(&u, &bos_ad(son_ad(&y), false, |a| var(&birlestir(&u, a)))) } // aynı adlı iki ek
            let boy = if t.dwFlags & FD_FILESIZE.0 as u32 != 0 { ((t.nFileSizeHigh as u64) << 32 | t.nFileSizeLow as u64) as usize } else { usize::MAX };
            icerik_yaz(i, d, icerik, j as i32, boy, &y)?;
            if t.dwFlags & FD_WRITESTIME.0 as u32 != 0 && let Ok(f) = std::fs::OpenOptions::new().write(true).open(uzun(&y)) { zip_is::tarih_ver(&f, ft(t.ftLastWriteTime)) }
        }
        let y = if g.contains('\\') { birlestir(k, &ilk) } else { y };
        if !ust.contains(&y) { ust.push(y) }
    }
    if ust.is_empty() { Err("alınacak dosya yok".into()) } else { Ok(ust) }
}
/// `boy`: bildirilen boy. Bellekte gelen içerik ayrılan yere yuvarlanmış olabilir, fazlası dosyaya yazılmaz.
fn icerik_yaz(i: &Is, d: &IDataObject, b: u16, j: i32, boy: usize, y: &str) -> std::result::Result<(), String> {
    let hata = |e: &Error| format!("{}: {}", son_ad(y), hata_metni(kod(e)));
    let io = |e: std::io::Error| format!("{}: {}", son_ad(y), hata_metni(iok(&e)));
    unsafe {
        let mut m = d.GetData(&istek(b, j, TYMED(TYMED_ISTREAM.0 | TYMED_HGLOBAL.0 | TYMED_ISTORAGE.0))).map_err(|e| hata(&e))?;
        let r = (|| match TYMED(m.tymed as i32) {
            TYMED_HGLOBAL => { let v = hglobal(m.u.hGlobal); std::fs::write(uzun(y), &v[..v.len().min(boy)]).map_err(io) }
            TYMED_ISTREAM => {
                let s = (*m.u.pstm).clone().ok_or("içerik gelmedi")?;
                let mut f = std::fs::File::create(uzun(y)).map_err(io)?;
                let mut t = vec![0u8; 1 << 18];
                loop {
                    let mut n = 0u32;
                    s.Read(t.as_mut_ptr() as _, t.len() as u32, Some(&mut n)).ok().map_err(|e| hata(&e))?;
                    if n == 0 { return Ok(()) }
                    std::io::Write::write_all(&mut f, &t[..n as usize]).map_err(io)?;
                    if i.dur() { return Err("durduruldu".into()) }
                }
            }
            // Outlook iletiyi (.msg) yapılı depo olarak verir
            TYMED_ISTORAGE => { let s = (*m.u.pstg).clone().ok_or("içerik gelmedi")?; let h = StgCreateDocfile(&w(y), STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE, None).map_err(|e| hata(&e))?; s.CopyTo(None, None, &h).and_then(|_| h.Commit(0)).map_err(|e| hata(&e)) }
            _ => Err(format!("{}: kaynak program dosyayı vermedi", son_ad(y))),
        })();
        ReleaseStgMedium(&mut m);
        r
    }
}

// ---------- dışarı sürükleme
/// Kendi döngüsü vardır: `kipli` içinde çağrılır. Kaynak dosyalar hiçbir zaman burada silinmez; taşımayı hedef yapar.
pub fn surukle(p: &Pencere, yollar: Vec<String>) {
    if sinamada() || yollar.is_empty() || !pencere::sol_basili() { return } // düğme bu arada bırakılmış
    let r = veri_nesnesi(&yollar).and_then(|d| unsafe { SHDoDragDrop(Some(p.hwnd()), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE) });
    if let Err(e) = r { crate::cekirdek::ayar::kaydet_satir("hata.txt", &format!("sürükleme başlatılamadı: {:#x}", e.code().0)) }
}
fn veri_nesnesi(yollar: &[String]) -> Result<IDataObject> {
    // Eşzamansız değilse Gezgin kopyayı `Drop` çağrısının İÇİNDE yapar: o bitene dek sürükleme döngümüz dönmez, penceremiz tıklamaya yanıt vermez.
    // Kabuğun nesnesi bunu ancak OLUŞURKEN iş parçacığının başvurusu varsa kabul eder; sayaç süreç boyunca yaşar (nesne sürüklemeden sonra da ona dokunur).
    thread_local! { static BASVURU: std::cell::OnceCell<Option<IUnknown>> = const { std::cell::OnceCell::new() }; }
    BASVURU.with(|b| { b.get_or_init(|| unsafe { let mut p = None; SHCreateThreadRef(Box::leak(Box::new(0i32)), &mut p).ok().and(p).inspect(|p| { let _ = SHSetThreadRef(p); }) }); });
    let d: IDataObject = unsafe { SHCreateDataObject(None, None, None)? };
    veri_koy(&d, if ftp_mu(&yollar[0]) { ftp_bicimi() } else { HDROP_ }, &hdrop_yap(yollar))?;
    if let Ok(a) = d.cast::<IDataObjectAsyncCapability>() { unsafe { let _ = a.SetAsyncMode(true); } }
    Ok(d)
}

// ---------- bırakma hedefi
/// Yolun kökü: aynı kökte bırakma taşır, farklı kökte kopyalar.
fn kok(y: &str) -> String { let n = if y.starts_with(r"\\") { 4 } else { 1 }; anahtar(&y.split('\\').take(n).collect::<Vec<_>>().join("\\")) }
/// Bırakınca ne olacak. Shift taşır, Ctrl kopyalar; tuşsuz: aynı sürücüde taşı, değilse (ve FTP'de) kopyala.
fn etki(yollar: &[String], sanal: bool, hedef: &str, tus: MODIFIERKEYS_FLAGS, izin: DROPEFFECT) -> DROPEFFECT {
    let ic = |y: &String| { if ftp_mu(y) || ftp_mu(hedef) { let y = y.trim_end_matches('/'); ayni_klasor(y, hedef) || hedef.starts_with(&format!("{y}/")) || ayni_klasor(ftp_ust(y), hedef) } else { ayni(y, hedef) || ayni(ust_klasor(y), hedef) || anahtar(hedef).starts_with(&format!("{}\\", anahtar(y.trim_end_matches('\\')))) } };
    if (yollar.is_empty() && !sanal) || yollar.iter().any(ic) { return DROPEFFECT_NONE }
    let ftp = ftp_mu(hedef) || yollar.iter().any(|y| ftp_mu(y));
    let tasi = !sanal && (tus.contains(MK_SHIFT) || (!tus.contains(MK_CONTROL) && !ftp && kok(&yollar[0]) == kok(hedef)));
    let sira = if tasi { [DROPEFFECT_MOVE, DROPEFFECT_COPY] } else if sanal { [DROPEFFECT_COPY; 2] } else { [DROPEFFECT_COPY, DROPEFFECT_MOVE] };
    // izin verilen öbür etki ancak zararsız yöndeyse: kopya isterken taşınmaz
    if izin.contains(sira[0]) { sira[0] } else if tasi && izin.contains(DROPEFFECT_COPY) { DROPEFFECT_COPY } else { DROPEFFECT_NONE }
}
/// OLE bu nesneyi yalnız kaydedildiği arayüz iş parçacığında çağırır.
struct Arayuzde<T>(T);
unsafe impl<T> Send for Arayuzde<T> {}
unsafe impl<T> Sync for Arayuzde<T> {}
struct Hedef { h: HWND, yer: Box<dyn Fn(i32, i32) -> (f32, f32)>, f: std::rc::Rc<dyn Fn(BirakOlay) -> Option<String>>, d: RefCell<(Vec<String>, bool)>, yardim: Option<IDropTargetHelper> }
#[implement(IDropTarget)]
struct Birakma(Arayuzde<Hedef>);
static BILDIREN: Mutex<Option<Bildir>> = Mutex::new(None);
/// Bırakılan sanal dosyaların (posta eki) alınışı nereye bildirilsin.
pub fn bildiren(b: Bildir) { *kilit(&BILDIREN) = Some(b) }
impl Birakma_Impl {
    fn bak(&self, tus: MODIFIERKEYS_FLAGS, pt: &POINTL, izin: DROPEFFECT) -> (DROPEFFECT, f32, f32) {
        let z = &self.0.0;
        let (x, y) = (z.yer)(pt.x, pt.y);
        let hedef = (z.f)(BirakOlay::Uzerinde(x, y));
        let d = z.d.borrow();
        (hedef.map_or(DROPEFFECT_NONE, |h| etki(&d.0, d.1, &h, tus, izin)), x, y)
    }
}
impl IDropTarget_Impl for Birakma_Impl {
    fn DragEnter(&self, o: Ref<IDataObject>, tus: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let (z, o) = (&self.0.0, o.ok()?);
        let l = yollari(o);
        let sanal = l.is_empty() && sunuyor(o, bicim(CFSTR_FILEDESCRIPTORW));
        *z.d.borrow_mut() = (l, sanal);
        unsafe { *e = self.bak(tus, pt, *e).0; if let Some(y) = &z.yardim { let _ = y.DragEnter(z.h, o, &POINT { x: pt.x, y: pt.y }, *e); } }
        Ok(())
    }
    fn DragOver(&self, tus: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { *e = self.bak(tus, pt, *e).0; if let Some(y) = &self.0.0.yardim { let _ = y.DragOver(&POINT { x: pt.x, y: pt.y }, *e); } } Ok(()) }
    fn DragLeave(&self) -> Result<()> { let z = &self.0.0; *z.d.borrow_mut() = Default::default(); if let Some(y) = &z.yardim { unsafe { let _ = y.DragLeave(); } } (z.f)(BirakOlay::Ayrildi); Ok(()) }
    fn Drop(&self, o: Ref<IDataObject>, tus: MODIFIERKEYS_FLAGS, pt: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let (z, o) = (&self.0.0, o.ok()?);
        let (etki, x, y) = self.bak(tus, pt, unsafe { *e });
        if let Some(h) = &z.yardim { unsafe { let _ = h.Drop(o, &POINT { x: pt.x, y: pt.y }, etki); } }
        let (l, sanal) = std::mem::take(&mut *z.d.borrow_mut());
        (z.f)(BirakOlay::Ayrildi);
        // taşımayı biz yapıyoruz: kaynağa "taşındı" denirse dosyaları o siler, işimiz yarım kalırsa ikisi birden gider
        unsafe { *e = if etki == DROPEFFECT_COPY { DROPEFFECT_COPY } else { DROPEFFECT_NONE } }
        if etki == DROPEFFECT_NONE { return Ok(()) }
        let f = z.f.clone();
        if !sanal { birazdan(move || { f(BirakOlay::Birakildi(l, etki == DROPEFFECT_MOVE, x, y)); }); if etki == DROPEFFECT_MOVE { let _ = veri_koy(o, bicim(CFSTR_PERFORMEDDROPEFFECT), &0u32.to_le_bytes()); } return Ok(()) }
        // sanal dosya: içerik arka planda alınır, kaynak program ve pencere bu arada donmaz
        let uyumsuz: Option<IDataObjectAsyncCapability> = o.cast().ok().filter(|a: &IDataObjectAsyncCapability| unsafe { a.GetAsyncMode() }.is_ok_and(|b| b.as_bool()) && unsafe { a.StartOperation(None) }.is_ok());
        let (r, au) = (AgileReference::new(o)?, uyumsuz.and_then(|u| AgileReference::new(&u).ok()));
        let b = kilit(&BILDIREN).clone();
        let hedefe = Arayuzde(f);
        let sonra = Arc::new(Mutex::new(Some(hedefe)));
        yurut(Arc::new(move |d| {
            if let IsDurum::Bitti(s) = &d {
                let f = kilit(&sonra).take(); // Rc: iş nasıl biterse bitsin burada, arayüzde bırakılır
                if let (Some(Arayuzde(f)), true) = (f, s.tamam) { f(BirakOlay::Birakildi(s.yeni.clone(), false, x, y)); }
            }
            if let Some(b) = &b { b(d) }
        }), move |i| {
            let s = r.resolve().map_err(|e| hata_metni(kod(&e))).and_then(|o| sanal_cikar(i, &o));
            if let Some(a) = au.and_then(|a| a.resolve().ok()) { unsafe { let _ = a.EndOperation(if s.is_ok() { S_OK } else { E_FAIL }, None, DROPEFFECT_COPY.0); } }
            match s { Ok(l) => oldu(format!("{} öğe alındı", l.len()), l), Err(e) => olmadi(format!("Alınamadı: {e}")) }
        });
        Ok(())
    }
}
fn birakma(h: HWND, yer: impl Fn(i32, i32) -> (f32, f32) + 'static, f: impl Fn(BirakOlay) -> Option<String> + 'static) -> IDropTarget {
    let yardim = if h.is_invalid() { None } else { unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok() };
    Birakma(Arayuzde(Hedef { h, yer: Box::new(yer), f: std::rc::Rc::new(f), d: Default::default(), yardim })).into()
}
pub fn birakma_kur(p: &Pencere, f: impl Fn(BirakOlay) -> Option<String> + 'static) {
    if sinamada() { return }
    let p = p.clone();
    let kur = Arayuzde(move || {
        let (p2, h) = (p.clone(), p.hwnd());
        if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(h)) }.as_bool() { return } // o arada kapanmış
        let d = birakma(h, move |x, y| { let (o, (ox, oy, ..)) = (p2.olcek(), p2.ekranda(kutu(0.0, 0.0, 0.0, 0.0))); ((x - ox) as f32 / o, (y - oy) as f32 / o) }, f);
        if let Err(e) = unsafe { RegisterDragDrop(h, &d) } { crate::cekirdek::ayar::kaydet_satir("hata.txt", &format!("bırakma hedefi kurulamadı: {:#x}", e.code().0)) }
    });
    // sürükleme yardımcısı kabuk kitaplıklarını yükler, ilk kayıt da sürecin COM kanallarını kurar: soğuk diskte arayüz 1,2 sn, yavaş ARM'da 0,4 sn
    // duruyordu. Önce arka planda, görünmeyen bir pencerede bir kez yapılıp bırakılır
    is_sonra(|| { let _ = std::thread::spawn(|| unsafe {
        let _ = OleInitialize(None);
        if let Ok(h) = CreateWindowExW(Default::default(), w!("STATIC"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) { let _ = RegisterDragDrop(h, &birakma(h, |_, _| (0.0, 0.0), |_| None)); let _ = RevokeDragDrop(h); let _ = DestroyWindow(h); }
        OleUninitialize();
    }).join(); }, move |_| { let k = kur; (k.0)() })
}

#[cfg(test)]
mod sinama {
    use super::{super::{ortak::sinama::*, sinama::{agac, tek}}, *};
    use std::{cell::Cell, rc::Rc};
    #[test] fn baytlar() {
        let l = vec![r"C:\a b\çğş.txt".to_string(), r"D:\x".into()]; assert_eq!(hdrop_coz(&hdrop_yap(&l)), l); assert!(hdrop_coz(&[1, 2]).is_empty()); assert!(hdrop_coz(&[200; 24]).is_empty());
        let mut a = vec![0u8; 20]; a[0] = 20; a.extend(b"C:\\a\0D:\\b\0\0"); assert_eq!(hdrop_coz(&a), [r"C:\a", r"D:\b"]);
        assert!(kesik(Some(&[2, 0, 0, 0])) && !kesik(Some(&[5, 0, 0, 0])) && !kesik(Some(&[2])) && !kesik(None));
    }
    #[test] fn etkiler() {
        let (hep, l) = (DROPEFFECT_COPY | DROPEFFECT_MOVE, |s: &str| vec![s.to_string()]); let yok = MODIFIERKEYS_FLAGS(0);
        let e = |k: &str, h: &str, t, i| etki(&l(k), false, h, t, i);
        assert_eq!(e(r"C:\a\x", r"C:\b", yok, hep), DROPEFFECT_MOVE); assert_eq!(e(r"C:\a\x", r"D:\b", yok, hep), DROPEFFECT_COPY); assert_eq!(e(r"C:\a\x", r"C:\b", MK_CONTROL, hep), DROPEFFECT_COPY); assert_eq!(e(r"C:\a\x", r"D:\b", MK_SHIFT | MK_CONTROL, hep), DROPEFFECT_MOVE);
        assert_eq!(e(r"\\p\s\a\x", r"\\P\S\b", yok, hep), DROPEFFECT_MOVE); assert_eq!(e(r"\\p\s\x", r"\\p\t\b", yok, hep), DROPEFFECT_COPY); assert_eq!(e("ftp://s/a/x", "ftp://s/b", yok, hep), DROPEFFECT_COPY); assert_eq!(e("ftp://s/a/x", "ftp://s/b", MK_SHIFT, hep), DROPEFFECT_MOVE);
        for (k, h) in [(r"C:\a\x", r"c:\A"), (r"C:\a", r"C:\a"), (r"C:\a", r"C:\a\b\c"), ("ftp://s/a/x", "ftp://s/a"), ("ftp://s/a", "ftp://s/a/b")] { assert_eq!(e(k, h, MK_CONTROL, hep), DROPEFFECT_NONE, "{k} {h}") }
        assert_eq!(e(r"C:\ab", r"C:\a", yok, hep), DROPEFFECT_MOVE); assert_eq!(e(r"C:\a\x", r"C:\b", yok, DROPEFFECT_COPY), DROPEFFECT_COPY); assert_eq!(e(r"C:\a\x", r"D:\b", yok, DROPEFFECT_MOVE), DROPEFFECT_NONE); assert_eq!(etki(&[], true, r"C:\a", MK_SHIFT, hep), DROPEFFECT_COPY); assert_eq!(etki(&[], false, r"C:\a", yok, hep), DROPEFFECT_NONE);
    }
    #[test] fn kopyala_kes_yapistir() {
        let _t = tek(); sinama_baslat();
        let k = alan("pano"); for a in ["a.txt", "b.txt"] { yaz(&birlestir(&k, a), a) } for a in ["h", "h2"] { std::fs::create_dir(uzun(&birlestir(&k, a))).unwrap() }
        pano_koy(vec![birlestir(&k, "a.txt")], false); assert!(pano_var()); let (s, _) = bekle(|b| yapistir(birlestir(&k, "h"), b)); assert!(s.tamam, "{s:?}"); assert!(pano_var()); let (s, _) = bekle(|b| yapistir(k.clone(), b)); assert_eq!(s.yeni, [birlestir(&k, "a - Kopya.txt")]);
        pano_koy(vec![birlestir(&k, "b.txt")], true); let (s, _) = bekle(|b| yapistir(birlestir(&k, "h2"), b)); assert!(s.tamam, "{s:?}"); assert!(!var(&birlestir(&k, "b.txt")) && var(&format!(r"{k}\h2\b.txt")));
        assert!(dongu::bekle(2000, || !pano_var()), "taşınınca pano boşalır"); let (s, _) = bekle(|b| yapistir(k.clone(), b)); assert_eq!(s.ileti, "Panoda dosya yok");
        // FTP öğeleri yalnız bizde; pano değişince geçersiz
        pano_koy(vec!["ftp://s/a/x.txt".into()], true); assert!(dongu::bekle(2000, || YAZILAN.load(SeqCst) == 0)); assert!(pano_var()); assert_eq!(oku_esz(&[CF_UNICODETEXT.0]).unwrap()[0].as_ref().unwrap().len(), 32); let (s, _) = bekle(|b| yapistir("ftp://s/a".into(), b)); assert_eq!(s.ileti, "Öğeler zaten bu klasörde"); yaz_esz(vec![]); assert!(!pano_var());
    }
    /// Gerçek OLE nesneleriyle, ekran ve fare olmadan: sürükle-bırakın bütün olayları.
    #[test] fn birakma_olaylari() {
        let _t = tek(); sinama_baslat();
        let olay = Rc::new(RefCell::new(Vec::new())); let (o2, izin) = (olay.clone(), Rc::new(Cell::new(true))); let i2 = izin.clone();
        let t = birakma(HWND::default(), |x, y| (x as f32 / 2.0, y as f32 / 2.0), move |o| { let r = matches!(&o, BirakOlay::Uzerinde(..)).then(|| r"C:\hedef".to_string()).filter(|_| i2.get()); if !matches!(o, BirakOlay::Uzerinde(..)) { o2.borrow_mut().push(format!("{o:?}")) } r });
        let d = veri_nesnesi(&[r"C:\k\a.txt".into(), r"C:\k\b".into()]).unwrap(); let p = POINTL { x: 20, y: 40 };
        let mut e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        unsafe {
            t.DragEnter(&d, MK_LBUTTON, p, &mut e).unwrap(); assert_eq!(e, DROPEFFECT_MOVE); e = DROPEFFECT_COPY | DROPEFFECT_MOVE; t.DragOver(MK_LBUTTON | MK_CONTROL, p, &mut e).unwrap(); assert_eq!(e, DROPEFFECT_COPY); izin.set(false); t.DragOver(MK_LBUTTON, p, &mut e).unwrap(); assert_eq!(e, DROPEFFECT_NONE); izin.set(true); t.DragLeave().unwrap(); assert_eq!(*olay.borrow(), ["Ayrildi"]);
            e = DROPEFFECT_COPY | DROPEFFECT_MOVE; t.DragEnter(&d, MK_LBUTTON, p, &mut e).unwrap(); e = DROPEFFECT_COPY | DROPEFFECT_MOVE; t.Drop(&d, MK_LBUTTON, p, &mut e).unwrap(); assert_eq!(e, DROPEFFECT_NONE, "taşımayı kaynağa bildirmeyiz"); assert_eq!(olay.borrow().len(), 2, "iş, bırakma çağrısı dönünce başlar");
        }
        dongu::pompala(5); assert_eq!(olay.borrow()[2], r#"Birakildi(["C:\\k\\a.txt", "C:\\k\\b"], true, 10.0, 20.0)"#); assert_eq!(veri_al(&d, bicim(CFSTR_PERFORMEDDROPEFFECT)), Some(vec![0; 4]));
        let f = veri_nesnesi(&["ftp://s/a/ç x".into()]).unwrap(); assert!(!sunuyor(&f, HDROP_)); assert_eq!(yollari(&f), ["ftp://s/a/ç x"]);
        assert!(unsafe { d.cast::<IDataObjectAsyncCapability>().unwrap().GetAsyncMode() }.unwrap().as_bool(), "sürüklenen nesne eşzamansız: Gezgin kopyalarken penceremiz donmaz");
        // sanal dosyalar: iki ek, biri kaçmaya çalışan adla
        let v: IDataObject = unsafe { SHCreateDataObject(None, None, None).unwrap() }; let ads = [r"ekler\fatura.pdf", "fatura.pdf", r"..\kacak.txt"]; let mut b = 3u32.to_le_bytes().to_vec();
        for a in ads { let mut z = FILEDESCRIPTORW::default(); let mut u = [0u16; 260]; for (h, c) in u.iter_mut().zip(a.encode_utf16()) { *h = c } z.cFileName = u; b.extend(unsafe { std::slice::from_raw_parts(&z as *const _ as *const u8, size_of::<FILEDESCRIPTORW>()) }) }
        veri_koy(&v, bicim(CFSTR_FILEDESCRIPTORW), &b).unwrap(); let koy_ic = |j: i32, m: &[u8]| unsafe { let g = GlobalAlloc(GMEM_MOVEABLE, m.len()).unwrap(); std::ptr::copy_nonoverlapping(m.as_ptr(), GlobalLock(g) as *mut u8, m.len()); let _ = GlobalUnlock(g); v.SetData(&istek(bicim(CFSTR_FILECONTENTS), j, TYMED_HGLOBAL), &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: Default::default() }, true).unwrap() }; for j in 0..3 { koy_ic(j, b"ek") }
        olay.borrow_mut().clear(); let mut e = DROPEFFECT_COPY; unsafe { t.DragEnter(&v, MK_LBUTTON, p, &mut e).unwrap(); assert_eq!(e, DROPEFFECT_COPY); e = DROPEFFECT_COPY; t.Drop(&v, MK_LBUTTON, p, &mut e).unwrap() }
        assert!(dongu::bekle(5000, || olay.borrow().len() == 2), "{:?}", olay.borrow()); let s = olay.borrow()[1].clone(); assert!(s.starts_with("Birakildi([") && s.contains("ekler\"") && s.contains("fatura.pdf\"") && s.contains("false") && !s.contains("kacak"), "{s}");
        let l = sanal_cikar(&Is::default(), &v).unwrap(); assert_eq!(l.len(), 2); assert_eq!(agac(ust_klasor(&l[0])).len(), 3); let _ = std::fs::remove_dir_all(gecici_kok());
    }
}
