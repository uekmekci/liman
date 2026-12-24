//! Dosya işlerinin ortak parçaları: uzun yol, listeleme, ağaç yürüyüşü, Türkçe hata metni, iş yürütücü, sürücü sırası.
use super::*;
use std::{collections::HashMap, os::windows::ffi::OsStrExt, panic::{AssertUnwindSafe, catch_unwind}, path::PathBuf, sync::{Condvar, Mutex, atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*}, mpsc::{RecvTimeoutError, channel}}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, Globalization::{LCMAP_UPPERCASE, LCMapStringEx, LOCALE_NAME_INVARIANT}, Storage::FileSystem::*,
        System::{Com::*, Diagnostics::Debug::*, IO::*, Ioctl::*, LibraryLoader::*, Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState}, RestartManager::*, Threading::*},
        UI::Shell::{SHCNE_UPDATEDIR, SHCNF_PATHW, SHChangeNotify},
    },
    core::*,
};

// ---------- yollar
/// Her Win32 çağrısı için yol: `\\?\` öneki uzun yolları, sonu noktalı ve `nul` gibi adları da açar.
pub fn uzun(yol: &str) -> PathBuf {
    let y = yol.replace('/', "\\");
    let b = y.as_bytes();
    PathBuf::from(if y.starts_with(r"\\?\") || y.starts_with(r"\\.\") { y } else if let Some(s) = y.strip_prefix(r"\\") { format!(r"\\?\UNC\{s}") } else if b.len() > 1 && b[1] == b':' { format!(r"\\?\{}{}", y, if b.len() == 2 { "\\" } else { "" }) } else { y })
}
pub fn w(yol: &str) -> HSTRING { HSTRING::from(uzun(yol).as_os_str()) }
pub fn birlestir(klasor: &str, ad: &str) -> String { if klasor.ends_with(['\\', '/']) { format!("{klasor}{ad}") } else if ftp::ftp_mu(klasor) { format!("{klasor}/{ad}") } else { format!("{klasor}\\{ad}") } }
/// Yolun son parçası; sürücü kökünde (`D:\`) harfi.
pub fn son_ad(yol: &str) -> &str { let y = yol.trim_end_matches(['\\', '/']); y.rsplit(['\\', '/']).next().unwrap_or(y).trim_end_matches(':') }
pub fn ust_klasor(yol: &str) -> &str { let y = yol.trim_end_matches('\\'); match y.rfind('\\') { Some(i) if y[..i].ends_with(':') => &y[..i + 1], Some(i) if !y[..i].starts_with(r"\\") || y[2..i].contains('\\') => &y[..i], _ => "" } }
/// Adı ikiye böler: gövde ve noktalı uzantı (`.gitignore` bütünüyle gövdedir).
pub fn govde_uzanti(ad: &str) -> (&str, &str) { match ad.rfind('.') { Some(i) if i > 0 => ad.split_at(i), _ => (ad, "") } }
/// Büyük / küçük harf gözetmeyen karşılaştırma anahtarı, dosya sisteminin kurallarıyla: i ile İ, ı ile I, ß ile SS ayrı adlardır.
/// (`to_uppercase` bunları eşit sayar: aynı klasörde yan yana durabilen iki dosya "aynı ad" görünürdü.)
pub fn anahtar(s: &str) -> String {
    if s.is_ascii() { return s.to_ascii_uppercase() }
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut t = vec![0u16; u.len()];
    if unsafe { LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE, &u, Some(&mut t), None, None, Default::default()) } as usize != u.len() { return s.into() }
    String::from_utf16_lossy(&t)
}
pub fn ayni(a: &str, b: &str) -> bool { anahtar(a.trim_end_matches('\\')) == anahtar(b.trim_end_matches('\\')) }
/// Dosya sistemindeki gerçek yer: bağlantı, `subst` ve eşlenmiş sürücü çözülmüş.
pub fn gercek(yol: &str) -> Option<String> {
    unsafe {
        let h = CreateFileW(&w(yol), 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).ok()?;
        let mut t = vec![0u16; 33000];
        let n = GetFinalPathNameByHandleW(h, &mut t, Default::default()) as usize;
        let _ = CloseHandle(h);
        (n > 0 && n < t.len()).then(|| String::from_utf16_lossy(&t[..n]))
    }
}
pub fn oznitelik(yol: &str) -> std::result::Result<u32, u32> { let a = unsafe { GetFileAttributesW(&w(yol)) }; if a == INVALID_FILE_ATTRIBUTES { Err(son_hata()) } else { Ok(a) } }
/// Orada bir şey var mı? Erişim izni olmasa da "var" sayılır.
/// Başka her hata (çıkarılmış sürücü, kopmuş ağ, geçersiz ad) "yok"tur: yoksa boş ad arayan döngü hiç bitmez.
pub fn var(yol: &str) -> bool { matches!(oznitelik(yol), Ok(_) | Err(5 | 32 | 33 | 225 | 303 | 395 | 1392 | 1920)) }
/// Birimin seri numarası, dosya numarası, boy ve yazılma zamanı. İki yolun ilk ikisi eşitse aynı dosyadır.
pub fn dosya_kimligi(yol: &str) -> std::result::Result<(u32, u64, u64, i64), u32> {
    unsafe {
        let h = CreateFileW(&w(yol), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).map_err(|e| kod(&e))?;
        let mut b = BY_HANDLE_FILE_INFORMATION::default();
        let r = GetFileInformationByHandle(h, &mut b).map_err(|e| kod(&e));
        let _ = CloseHandle(h);
        r.map(|_| (b.dwVolumeSerialNumber, (b.nFileIndexHigh as u64) << 32 | b.nFileIndexLow as u64, (b.nFileSizeHigh as u64) << 32 | b.nFileSizeLow as u64, ft(b.ftLastWriteTime)))
    }
}
/// `gercek`ten gelen yol ağda mı?
pub fn ag_yolu(g: &str) -> bool { g.starts_with(r"\\?\UNC\") }
pub fn klasor_mu(yol: &str) -> bool { oznitelik(yol).is_ok_and(|a| a & FILE_ATTRIBUTE_DIRECTORY.0 != 0) }
/// Yeni ad: `ad (2).uz`, `ad (3).uz`… `dolu` olmayan ilki.
pub fn bos_ad(ad: &str, klasor: bool, mut dolu: impl FnMut(&str) -> bool) -> String {
    let (g, u) = if klasor { (ad, "") } else { govde_uzanti(ad) };
    if !dolu(ad) { return ad.into() }
    (2..10_000).map(|i| format!("{g} ({i}){u}")).find(|a| !dolu(a)).unwrap_or_else(|| ad.into()) // hepsi "dolu" (izin yok): asıl adla denensin, hatayı motor söylesin
}
/// Aynı klasöre kopya: `ad - Kopya.uz`, `ad - Kopya (2).uz`.
pub fn kopya_adi(ad: &str, klasor: bool, dolu: impl FnMut(&str) -> bool) -> String { let (g, u) = if klasor { (ad, "") } else { govde_uzanti(ad) }; bos_ad(&format!("{g} - Kopya{u}"), klasor, dolu) }
/// Windows'un kabul etmeyeceği ad için neden.
pub fn ad_kusuru(ad: &str) -> Option<String> {
    let ayrilmis = |g: &str| { let g = g.to_ascii_uppercase(); matches!(g.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || g.strip_prefix("COM").or_else(|| g.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n)) };
    if ad.trim().is_empty() { return Some("Ad boş olamaz".into()) }
    if ad.chars().any(|c| (c as u32) < 32 || "\"<>|:*?\\/".contains(c)) { return Some("Ad şu karakterleri içeremez: \\ / : * ? \" < > |".into()) }
    if ad.ends_with(['.', ' ']) { return Some("Ad nokta ya da boşlukla bitemez".into()) }
    if ayrilmis(ad.split('.').next().unwrap_or("").trim_end()) { return Some(format!("“{ad}” Windows'a ayrılmış bir ad")) }
    (ad.encode_utf16().count() > 255).then(|| "Ad çok uzun".into())
}
/// Uzaktan ya da zip'ten gelen adı Windows'ta oluşturulabilir yapar.
pub fn ad_temizle(ad: &str) -> String {
    // önce 255 birime kes (sunucudan megabaytlık "ad" gelebilir), sonra sonu düzelt: kesilen yer nokta ya da boşlukla bitmesin
    let mut u = 0;
    let mut s: String = ad.chars().take_while(|c| { u += c.len_utf16(); u <= 255 }).map(|c| if (c as u32) < 32 || "\"<>|:*?\\/".contains(c) { '_' } else { c }).collect();
    let n = s.trim_end_matches(['.', ' ']).len();
    if n < s.len() { let k = s.len() - n; s.truncate(n); s.push_str(&"_".repeat(k)) }
    if ad_kusuru(&s).is_some() { s.insert(0, '_'); if s.encode_utf16().count() > 255 { s.pop(); } }
    s
}

// ---------- listeleme
/// Listelenen öğe; `baglanti`: kavşak ya da simgesel bağlantı (içine girilmez).
pub struct Kayit { pub oge: Oge, pub baglanti: bool }
/// Klasörün içi. `f` false dönerse durur. Bulut yer tutucuları indirilmez, gerçek öznitelikleriyle görünür.
pub fn listele(klasor: &str, f: &mut dyn FnMut(Kayit) -> bool) -> std::result::Result<(), u32> {
    unsafe {
        bulut_gor();
        let ara = HSTRING::from(uzun(&birlestir(klasor, "*")).as_os_str());
        let mut d = WIN32_FIND_DATAW::default();
        let ilk = |d: &mut WIN32_FIND_DATAW, b, x| FindFirstFileExW(&ara, b, d as *mut _ as _, FindExSearchNameMatch, None, x);
        let h = match ilk(&mut d, FindExInfoBasic, FIND_FIRST_EX_LARGE_FETCH) {
            Err(e) if matches!(kod(&e), 1 | 18 | 50 | 87) => ilk(&mut d, FindExInfoStandard, FIND_FIRST_EX_FLAGS(0)), // eski sunucu / sürücü
            r => r,
        };
        let h = match h { Ok(h) => h, Err(e) if kod(&e) == 2 => return Ok(()), Err(e) => return Err(kod(&e)) };
        let r = loop {
            let n = d.cFileName.iter().position(|c| *c == 0).unwrap_or(260);
            let ad = String::from_utf16_lossy(&d.cFileName[..n]);
            if ad != "." && ad != ".." {
                let (a, k) = (d.dwFileAttributes, d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0);
                let oge = Oge { yol: birlestir(klasor, &ad), ad, klasor: k, boyut: if k { 0 } else { (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64 }, tarih: ft(d.ftLastWriteTime), oznitelik: a };
                if !f(Kayit { oge, baglanti: a & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && d.dwReserved0 & 0x2000_0000 != 0 }) { break Ok(()) }
            }
            if let Err(e) = FindNextFileW(h, &mut d) { break if kod(&e) == 18 { Ok(()) } else { Err(kod(&e)) } }
        };
        let _ = FindClose(h);
        r
    }
}
pub fn ft(f: FILETIME) -> i64 { (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64 }
pub fn simdi() -> i64 { ft(unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }) }
/// Tek öğenin bilgisi (üst klasörü okumadan).
pub fn bilgi(yol: &str) -> std::result::Result<Kayit, u32> {
    bulut_gor();
    let m = std::fs::symlink_metadata(uzun(yol)).map_err(|e| e.raw_os_error().unwrap_or(2) as u32)?;
    use std::os::windows::fs::MetadataExt;
    let a = m.file_attributes();
    let k = a & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    Ok(Kayit { baglanti: m.file_type().is_symlink(), oge: Oge { ad: son_ad(yol).into(), yol: yol.into(), klasor: k, boyut: if k { 0 } else { m.file_size() }, tarih: m.last_write_time() as i64, oznitelik: a } })
}
/// Windows bulut dosyalarının özniteliklerini uygulamalardan gizleyebiliyor: bu iş parçacığında göster.
fn bulut_gor() { unsafe { type F = unsafe extern "system" fn(i8) -> i8; if let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("RtlSetThreadPlaceholderCompatibilityMode"))) { std::mem::transmute::<_, F>(f)(2); } } }
/// İçeriği bu bilgisayarda değil (OneDrive, Google Drive…): okumak indirmek demektir.
pub fn bulutta(a: u32) -> bool { a & (0x1000 | 0x40000 | 0x400000) != 0 }

/// Bir ağacın parmak izi: geri alırken "o günden beri değişti mi" sorusuna yanıt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Iz { pub adet: u64, pub boyut: u64, /** dosyaların en yeni yazılma zamanı */ pub tarih: i64 }
pub fn iz(yol: &str, sinir: u64, iptal: &Iptal) -> std::result::Result<Iz, u32> {
    let k = bilgi(yol)?;
    let mut t = Iz { adet: 1, boyut: k.oge.boyut, tarih: if k.oge.klasor { 0 } else { k.oge.tarih } };
    let mut y = if k.oge.klasor && !k.baglanti { vec![k.oge.yol] } else { vec![] };
    while let Some(d) = y.pop() {
        let r = listele(&d, &mut |k| {
            if k.oge.ad.to_ascii_lowercase().contains(".wbd-parca") { return true } // kendi yarım dosyamız: yazılırken ya da antivirüs tutarken görünebilir
            t.adet += 1; t.boyut += k.oge.boyut;
            if !k.oge.klasor { t.tarih = t.tarih.max(k.oge.tarih) } else if !k.baglanti { y.push(k.oge.yol) }
            !iptal.edildi() && t.boyut <= sinir
        }); // okunamayan alt klasör atlanır: tek bir "izin yok" bütün ağacı 0 bayt göstermesin (kutuya sığar sanılmasın)
        if let (Err(e), true) = (r, t.adet == 1) { return Err(e) }
        if iptal.edildi() { return Err(ERROR_CANCELLED.0) }
        if t.boyut > sinir { break }
    }
    Ok(t)
}

// ---------- hatalar
/// Kendi kodumuz: kaynak, taşınırken değişti (kopyası doğrulanamadı).
pub const DEGISTI: u32 = 0xE000_0001;
pub fn son_hata() -> u32 { unsafe { GetLastError().0 } }
/// Windows hatasının çıplak kodu (0x8007xxxx sarmalı açılmış).
pub fn kod(e: &Error) -> u32 { hr(e.code()) }
pub fn hr(h: HRESULT) -> u32 { let c = h.0 as u32; if c >> 16 == 0x8007 { c & 0xFFFF } else { c } }
pub fn iok(e: &std::io::Error) -> u32 { e.raw_os_error().map_or(ERROR_GEN_FAILURE.0, |k| k as u32) }
/// Windows hata kodunun kısa Türkçesi: ne oldu, gerekiyorsa ne yapılmalı.
pub fn hata_metni(k: u32) -> String {
    match k {
        DEGISTI => "kopyalanırken değişti; özgün dosya yerinde bırakıldı",
        2 | 3 | 15 | 1168 => "bulunamadı",
        5 | 1314 => "izin yok; yönetici hakları gerekebilir",
        4 | 1450 | 8 | 14 => "Windows'un kaynakları tükendi; birkaç programı kapatıp yeniden dene",
        17 => "farklı sürücüde", 19 => "disk yazmaya karşı korumalı",
        21 | 1112 | 1167 | 433 | 20 => "sürücü hazır değil ya da çıkarılmış",
        23 | 1 | 27 | 1117 | 1392 | 1393 | 483 | 1005 | 1006 => "disk okunamıyor ya da bozuk",
        32 | 33 | 1224 => "başka bir program kullanıyor",
        39 | 112 | 1295 => "hedefte yer kalmadı",
        50 | 87 => "bu sürücü bu işlemi desteklemiyor",
        51 | 53 | 54 | 55 | 59 | 64 | 67 | 121 | 1203 | 1222 | 1231 | 1232 | 1236 | 240 => "ağ yolu yanıt vermiyor; bağlantıyı denetle",
        80 | 183 => "bu adda bir öğe zaten var",
        123 | 161 | 267 => "ad ya da yol geçerli değil",
        145 => "klasör boş değil", 206 | 111 => "yol çok uzun",
        223 | 1391 => "dosya bu sürücü için çok büyük (FAT32 en çok 4 GB)",
        225 | 226 => "virüs koruması engelledi",
        303 => "silinmek üzere; kullanan program kapanınca gider",
        362 | 363 | 364 | 379 | 382 | 389 | 397 | 404 | 426 => "bulut dosyası indirilemedi; eşitleme programını denetle",
        395 => "bulut eşitlemesi izin vermedi",
        995 | 1223 => "durduruldu",
        86 | 1219 | 1244 | 1326 | 1327 | 1330 | 1331 | 1907 | 1909 | 2202 => "oturum açılamadı; kullanıcı adını ve parolayı denetle",
        1265 | 6000..=6010 => "şifreli dosya buraya kopyalanamıyor",
        2250 => "böyle bir ağ bağlantısı yok", 2401 | 2404 => "sürücüde açık dosyalar var; onları kapatıp yeniden dene",
        _ => return unsafe {
            let mut t = [0u16; 512];
            let n = FormatMessageW(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, None, k, 0, PWSTR(t.as_mut_ptr()), 512, None) as usize;
            let s = String::from_utf16_lossy(&t[..n]);
            let s = s.trim().trim_end_matches('.').replace("\r\n", " ");
            if s.is_empty() { format!("Windows hatası {k:#x}") } else { s }
        },
    }.into()
}
/// Dosyayı tutan programların adı ("Word, Excel"). Yeniden Başlatma Yöneticisi sorulur; bekletebilir.
pub fn kullanan(yol: &str) -> Option<String> {
    unsafe {
        let (mut o, mut ad) = (0u32, [0u16; 33]);
        if RmStartSession(&mut o, None, PWSTR(ad.as_mut_ptr())) != ERROR_SUCCESS { return None }
        let y = HSTRING::from(yol);
        let (mut gerek, mut n, mut neden) = (0u32, 8u32, 0u32);
        let mut l = [RM_PROCESS_INFO::default(); 8];
        let r = if RmRegisterResources(o, Some(&[PCWSTR(y.as_ptr())]), None, None) == ERROR_SUCCESS { RmGetList(o, &mut gerek, &mut n, Some(l.as_mut_ptr()), &mut neden) } else { ERROR_GEN_FAILURE };
        let _ = RmEndSession(o);
        let mut a: Vec<String> = l[..n.min(8) as usize].iter().map(|p| String::from_utf16_lossy(&p.strAppName).trim_end_matches('\0').to_string()).filter(|s| !s.is_empty()).collect();
        a.dedup();
        (r == ERROR_SUCCESS && !a.is_empty()).then(|| a.join(", "))
    }
}
/// `ad: neden` satırı; dosya kullanımdaysa hangi programın tuttuğuyla.
pub fn hata_satiri(yol: &str, k: u32) -> String {
    let neden = if matches!(k, 32 | 33 | 1224) { kullanan(yol).map(|p| format!("{p} kullanıyor")) } else { None };
    format!("{}: {}", son_ad(yol), neden.unwrap_or_else(|| hata_metni(k)))
}

// ---------- yazı
pub fn boyut_yaz(b: u64) -> String {
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1023.5 && i < 4 { v /= 1024.0; i += 1 }
    format!("{} {}", if i == 0 || v >= 99.95 { format!("{v:.0}") } else { format!("{v:.1}").replace('.', ",") }, ["bayt", "KB", "MB", "GB", "TB"][i])
}
fn sure_yaz(sn: f64) -> String { if sn < 60.0 { format!("{} sn kaldı", (sn.max(1.0) / 5.0).ceil() as u32 * 5) } else { let dk = (sn / 60.0).round() as u64; if dk < 60 { format!("{dk} dk kaldı") } else { format!("{} sa {} dk kaldı", dk / 60, dk % 60) } } }

// ---------- iş yürütücü
/// Sınamada hata enjekte etmek için; gerçek işte boş.
#[derive(Clone, Copy, Default)]
pub struct Deneme { pub ayri_birim: bool, pub bos_yer: Option<u64> }
/// Süren iş: iptal, ilerleme, ağda takılan çağrıları kesebilmek için iş parçacıklarının tutamaçları.
#[derive(Default)]
pub struct Is { pub iptal: Iptal, pub durum: Arc<Mutex<Ilerleme>>, iplik: Mutex<Vec<isize>>, /** iptalden sonra kendi yarım dosyalarını siliyor: çağrıları kesilmez, uzun sürebilir */ pub temizlik: AtomicBool, pub deneme: Deneme }
impl Drop for Is { fn drop(&mut self) { for h in kilit(&self.iplik).drain(..) { unsafe { let _ = CloseHandle(HANDLE(h as _)); } } } }
impl Is {
    pub fn yaz(&self, ne: &str, oran: f32, ayrinti: impl Into<String>) { *kilit(&self.durum) = Ilerleme { ne: ne.into(), oran, ayrinti: ayrinti.into() } }
    pub fn dur(&self) -> bool { self.iptal.edildi() }
    /// Bu iş parçacığı bekleten çağrı yapacak: iptalde `CancelSynchronousIo` ile kesilebilsin.
    pub fn kaydol(&self) { unsafe { if let Ok(h) = OpenThread(THREAD_TERMINATE, false, GetCurrentThreadId()) { kilit(&self.iplik).push(h.0 as isize) } } }
    fn kes(&self) { for h in kilit(&self.iplik).iter() { unsafe { let _ = CancelSynchronousIo(HANDLE(*h as _)); } } }
}
pub fn oldu(ileti: impl Into<String>, yeni: Vec<String>) -> Sonuc { Sonuc { tamam: true, ileti: ileti.into(), yeni } }
pub fn olmadi(ileti: impl Into<String>) -> Sonuc { Sonuc { tamam: false, ileti: ileti.into(), yeni: vec![] } }

static SUREN: AtomicUsize = AtomicUsize::new(0);
/// Süren işler bitene kadar bekler; en çok `sure`. Dönen: hepsi bitti mi.
pub fn bitsin_esz(sure: Duration) -> bool { let b = Instant::now(); loop { if SUREN.load(SeqCst) == 0 { return true } if b.elapsed() > sure { return false } std::thread::sleep(Duration::from_millis(10)) } }
/// İşi kendi iş parçacığında (tek iş parçacıklı COM) çalıştırır; ilerlemeyi 100 ms'de bir, sonucu bir kez bildirir.
/// İptalden 2 sn sonra bekleyen çağrılar kesilir; sürücü 15 sn'de de bırakmazsa iş terk edilir, arayüz beklemez.
pub fn yurut(b: Bildir, f: impl FnOnce(&Is) -> Sonuc + Send + 'static) -> Iptal { yurut_ile(Deneme::default(), b, f) }
pub fn yurut_ile(deneme: Deneme, b: Bildir, f: impl FnOnce(&Is) -> Sonuc + Send + 'static) -> Iptal {
    let mut i = Is::default();
    i.deneme = deneme;
    hatalari_koy(vec![]);
    let (iptal, i) = (i.iptal.clone(), Arc::new(i));
    let bildir = move |d: IsDurum| { let b = b.clone(); ui(move || b(d)) };
    let b2 = bildir.clone();
    let bekci = move || {
        let (g, a) = channel();
        let j = i.clone();
        let r = std::thread::Builder::new().name("dosya işi".into()).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None); // boş kart okuyucu soru penceresi açmasın
            dongu::arka_oncelik();
            if !sinamada() { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED); } // uzun kopyanın ortasında bilgisayar uyumasın; iş parçacığı bitince kendiliğinden kalkar
            j.kaydol();
            SUREN.fetch_add(1, SeqCst);
            let s = catch_unwind(AssertUnwindSafe(|| f(&j))).unwrap_or_else(|_| olmadi("Beklenmeyen bir hata oldu; ayrıntısı hata.txt dosyasında"));
            SUREN.fetch_sub(1, SeqCst);
            CoUninitialize();
            let _ = g.send(s);
        });
        if r.is_err() { return bildir(IsDurum::Bitti(olmadi(hata_metni(8)))) }
        let (mut son, mut durdu, mut kesildi) = (Ilerleme::default(), None::<Instant>, Instant::now());
        loop {
            match a.recv_timeout(Duration::from_millis(100)) {
                Ok(s) => return bildir(IsDurum::Bitti(s)),
                Err(RecvTimeoutError::Disconnected) => return bildir(IsDurum::Bitti(olmadi("İş yarıda kesildi"))),
                Err(_) => {}
            }
            let d = kilit(&i.durum).clone();
            if d != son && !d.ne.is_empty() { son = d.clone(); bildir(IsDurum::Suruyor(d)) }
            if i.dur() {
                let t = *durdu.get_or_insert_with(Instant::now);
                if i.temizlik.load(Relaxed) && t.elapsed() < Duration::from_secs(600) { continue }
                if t.elapsed() > Duration::from_secs(15) { return bildir(IsDurum::Bitti(olmadi("Durduruldu; sürücü yanıt vermiyor"))) }
                if t.elapsed() > Duration::from_secs(2) && kesildi.elapsed() > Duration::from_millis(500) { kesildi = Instant::now(); i.kes() }
            }
        }
    };
    // iş parçacığı açmak yüklü bilgisayarda 100 ms'yi aşabiliyor: çağıran (arayüz) değil, işçi açar
    is(move || if std::thread::Builder::new().name("iş bekçisi".into()).stack_size(1 << 18).spawn(bekci).is_err() { b2(IsDurum::Bitti(olmadi(hata_metni(8)))) });
    iptal
}

/// Son işin hataları ("ad: neden"): durum satırına sığmayan ayrıntı.
static HATALAR: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn son_hatalar() -> Vec<String> { kilit(&HATALAR).clone() }
pub fn hatalari_koy(l: Vec<String>) { *kilit(&HATALAR) = l }
/// İşin son cümlesi. `fiil`: "kopyalandı"; `ileti` örnekleri: "3 öğe kopyalandı", "5 öğeden 3'ü kopyalandı. a.txt: izin yok (ve 1 hata daha)".
pub fn ozetle(fiil: &str, tamam: usize, toplam: usize, durdu: bool, hatalar: Vec<String>, yeni: Vec<String>) -> Sonuc {
    let ek = |n: usize| match (n % 10, n % 100 / 10) { (0, 0) if n % 1000 == 0 => "'i", (0, 0) | (3 | 4, _) => "'ü", (0, 1 | 3) | (9, _) => "'u", (0, 2 | 5) | (2 | 7, _) => "'si", (0, 7 | 8) | (1 | 5 | 8, _) => "'i", (0, _) => "'ı", _ => "'sı" };
    let say = if tamam == 0 { format!("Hiçbir öğe {}", olumsuz(fiil)) } else if tamam == toplam { format!("{tamam} öğe {fiil}") } else { format!("{toplam} öğeden {tamam}{} {fiil}", ek(tamam)) };
    let mut s = if durdu { format!("Durduruldu ({tamam}/{toplam} öğe {fiil})") } else { say };
    if let (Some(h), false) = (hatalar.first(), durdu) { if toplam == 1 { s = h.clone() } else { s += &format!(". {h}") } if hatalar.len() > 1 { s += &format!(" (ve {} hata daha)", hatalar.len() - 1) } }
    let tamam = hatalar.is_empty() && !durdu;
    hatalari_koy(hatalar);
    Sonuc { tamam, ileti: s, yeni }
}
fn olumsuz(f: &str) -> String { let n = f.trim_end_matches(|c| "ıiuü".contains(c)); let k = f.chars().last().unwrap_or('ı'); let k2 = if "ıu".contains(k) { 'a' } else { 'e' }; let g = n.trim_end_matches(['d', 't']); format!("{g}m{k2}d{}", if k2 == 'a' { 'ı' } else { 'i' }) }

/// Aktarma sayacı: bayt ve dosya, hız ve kalan süre.
pub struct Sayac { ne: &'static str, toplam: (u64, u64), pub bayt: AtomicU64, pub dosya: AtomicU64, bas: Instant, son: Mutex<Instant> }
impl Sayac {
    pub fn yeni(ne: &'static str, bayt: u64, dosya: u64) -> Sayac { Sayac { ne, toplam: (bayt, dosya), bayt: 0.into(), dosya: 0.into(), bas: Instant::now(), son: Mutex::new(Instant::now() - Duration::from_secs(1)) } }
    pub fn yaz(&self, i: &Is, ad: &str) {
        { let Ok(mut s) = self.son.try_lock() else { return }; if s.elapsed() < Duration::from_millis(80) { return } *s = Instant::now(); }
        let (b, d) = (self.bayt.load(Relaxed), self.dosya.load(Relaxed));
        // küçük dosyaların bedeli baytından değil sayısından gelir
        let agir = |b: u64, d: u64| b as f64 + d as f64 * 65536.0;
        let (oran, t) = ((agir(b, d) / agir(self.toplam.0, self.toplam.1).max(1.0)).min(1.0), self.bas.elapsed().as_secs_f64());
        let mut s = ad.to_string();
        if self.toplam.1 > 1 { s += &format!("  ·  {} / {}", (d + 1).min(self.toplam.1), self.toplam.1) }
        if self.toplam.0 >= 1 << 20 { s += &format!("  ·  {} / {}", boyut_yaz(b), boyut_yaz(self.toplam.0)) }
        if t > 3.0 && oran > 0.01 { s += &format!("  ·  {}/sn  ·  {}", boyut_yaz((b as f64 / t) as u64), sure_yaz(t / oran - t)) }
        i.yaz(self.ne, oran as f32, s)
    }
}

// ---------- diskler ve sıra
#[derive(Clone, Debug, PartialEq)]
pub struct Disk { /** aynı fiziksel disk = aynı anahtar */ pub anahtar: String, pub iplik: usize, pub ssd: bool, pub ag: bool }
/// Yolun durduğu birimin kökü (`C:\`, `\\pc\pay\`); klasörün kendisi yoksa var olan üstünden.
pub fn birim_koku(yol: &str) -> String {
    let mut t = [0u16; 1024];
    let y = if yol.starts_with(r"\\") || yol.len() < 240 { yol } else { &yol[..3] };
    if unsafe { GetVolumePathNameW(&HSTRING::from(y), &mut t) }.is_ok() { return String::from_utf16_lossy(&t).trim_end_matches('\0').to_string() }
    yol.split_inclusive('\\').take(if yol.starts_with(r"\\") { 4 } else { 1 }).collect()
}
/// Diskin türü ve aynı anda kaç dosya kopyalanmalı: dönen disk ve USB bellekte tek tek, ağda iki, SSD'de daha çok.
pub fn disk(yol: &str) -> Disk {
    static BILINEN: Mutex<Option<HashMap<String, Disk>>> = Mutex::new(None);
    let kok = birim_koku(yol);
    if let Some(d) = kilit(&BILINEN).as_ref().and_then(|b| b.get(&kok)) { return d.clone() }
    let ag = kok.starts_with(r"\\") || unsafe { GetDriveTypeW(&HSTRING::from(&*kok)) } == 4;
    let mut d = Disk { anahtar: kok.clone(), iplik: if ag { 2 } else { 1 }, ssd: false, ag };
    if !ag { unsafe {
        let ad = HSTRING::from(format!(r"\\.\{}", kok.trim_end_matches('\\').trim_start_matches(r"\\?\")));
        if let Ok(h) = CreateFileW(&ad, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) {
            let mut n = 0u32;
            let mut no = STORAGE_DEVICE_NUMBER::default();
            if DeviceIoControl(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, Some(&mut no as *mut _ as _), size_of_val(&no) as u32, Some(&mut n), None).is_ok() { d.anahtar = format!("disk{}.{}", no.DeviceType, no.DeviceNumber) }
            let mut sor = |k, p: *mut std::ffi::c_void, b: usize| { let s = STORAGE_PROPERTY_QUERY { PropertyId: k, QueryType: PropertyStandardQuery, AdditionalParameters: [0] }; DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&s as *const _ as _), size_of_val(&s) as u32, Some(p), b as u32, Some(&mut n), None).is_ok() };
            let (mut ara, mut tur) = (DEVICE_SEEK_PENALTY_DESCRIPTOR::default(), STORAGE_DEVICE_DESCRIPTOR::default());
            let ssd = sor(StorageDeviceSeekPenaltyProperty, &mut ara as *mut _ as _, size_of_val(&ara)) && ara.IncursSeekPenalty == 0;
            let tur_var = sor(StorageDeviceProperty, &mut tur as *mut _ as _, size_of_val(&tur));
            if ssd && tur_var && ![BusTypeUsb, BusTypeSd, BusTypeMmc].contains(&tur.BusType) { d.ssd = true; d.iplik = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 8) }
            let _ = CloseHandle(h);
        }
    } }
    kilit(&BILINEN).get_or_insert_default().insert(kok, d.clone());
    d
}

static SIRA: Mutex<(u64, Vec<(u64, Vec<String>)>)> = Mutex::new((0, Vec::new()));
static SIRA_ZIL: Condvar = Condvar::new();
/// Büyük aktarmalar aynı fiziksel diskte (ya da aynı FTP sunucusunda) sırayla yürür: iki kopya diski dövüştürmez.
pub struct Sira(u64);
impl Drop for Sira { fn drop(&mut self) { kilit(&SIRA).1.retain(|x| x.0 != self.0); SIRA_ZIL.notify_all() } }
impl Sira {
    /// Önümüzde aynı diske yazan iş varken bekler. İptal edilirse None.
    pub fn al(i: &Is, anahtarlar: Vec<String>) -> Option<Sira> {
        let mut s = kilit(&SIRA);
        s.0 += 1;
        let ben = Sira(s.0);
        s.1.push((ben.0, anahtarlar.clone()));
        while s.1.iter().take_while(|x| x.0 != ben.0).any(|x| x.1.iter().any(|a| anahtarlar.contains(a))) {
            i.yaz("Sırada bekliyor", -1.0, "önceki aktarma bitince başlayacak");
            if i.dur() { drop(s); return None }
            s = SIRA_ZIL.wait_timeout(s, Duration::from_millis(200)).unwrap_or_else(|z| z.into_inner()).0;
        }
        drop(s);
        Some(ben)
    }
}
/// Klasörün içi değişti: izleyemeyen pencereler (ağ, masaüstü) bir kez yenilensin.
pub fn duyur(klasor: &str) { if !sinamada() { let k: Vec<u16> = std::ffi::OsStr::new(klasor).encode_wide().chain([0]).collect(); unsafe { SHChangeNotify(SHCNE_UPDATEDIR, SHCNF_PATHW, Some(k.as_ptr() as _), None) } } }

#[cfg(test)]
pub mod sinama {
    use super::*;
    /// Sınama dosyaları yalnız burada: `target/sinama/<ad>` (her seferinde boş).
    pub fn alan(ad: &str) -> String {
        let k = format!(r"{}\target\sinama\{ad}", env!("CARGO_MANIFEST_DIR").replace('/', "\\"));
        let _ = std::fs::remove_dir_all(uzun(&k));
        std::fs::create_dir_all(uzun(&k)).unwrap();
        k
    }
    pub fn yaz(yol: &str, v: impl AsRef<[u8]>) { std::fs::create_dir_all(uzun(ust_klasor(yol))).unwrap(); std::fs::write(uzun(yol), v).unwrap() }
    pub fn oku(yol: &str) -> Vec<u8> { std::fs::read(uzun(yol)).unwrap_or_else(|e| panic!("{yol}: {e}")) }
    /// İşi başlatır, bitene kadar döngüyü yürütür; (sonuç, ara bildirimler).
    pub fn bekle(f: impl FnOnce(Bildir) -> Iptal) -> (Sonuc, Vec<Ilerleme>) { bekle_iken(f, |_, _| {}) }
    pub fn bekle_iken(f: impl FnOnce(Bildir) -> Iptal, mut g: impl FnMut(&Ilerleme, &Iptal)) -> (Sonuc, Vec<Ilerleme>) {
        sinama_baslat();
        let l = Arc::new(Mutex::new((None, Vec::new())));
        let l2 = l.clone();
        let i = f(Arc::new(move |d| { let mut l = kilit(&l2); match d { IsDurum::Suruyor(x) => l.1.push(x), IsDurum::Bitti(s) => { assert!(l.0.is_none(), "iki kez bitti"); l.0 = Some(s) } } }));
        let mut n = 0;
        assert!(dongu::bekle(60_000, || { let y: Vec<_> = { let l = kilit(&l); l.1[n..].to_vec() }; n += y.len(); for x in y { g(&x, &i) } kilit(&l).0.is_some() }), "iş bitmedi");
        let l = kilit(&l);
        (l.0.clone().unwrap(), l.1.clone())
    }

    /// Durdurulan iş kendi yarımlarını silerken bekçi çağrılarını kesmez; öbür beklemeleri 2 sn sonra keser.
    #[test] fn temizlik_kesilmez() {
        for temizlik in [true, false] {
            let (s, _) = bekle(|b| { let i = yurut(b, move |i| { let (mut r, mut y) = std::io::pipe().unwrap(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(4500)); let _ = std::io::Write::write_all(&mut y, b"x"); }); i.temizlik.store(temizlik, Relaxed); while !i.dur() { std::thread::sleep(Duration::from_millis(5)) } oldu(if std::io::Read::read(&mut r, &mut [0]).is_ok() { "bitti" } else { "kesildi" }, vec![]) }); i.et(); i });
            assert_eq!(s.ileti, if temizlik { "bitti" } else { "kesildi" });
        }
    }
    #[test] fn bos_ad_hep_biter() { assert_eq!(bos_ad("a.txt", false, |_| true), "a.txt"); assert!(!var(r"Q:\yok\a") && !var(&format!(r"{}\a<b>|", alan("bosad")))); assert_eq!(bos_ad("a.txt", false, |a| a != "a (3).txt"), "a (3).txt") }
    #[test] fn yollar() {
        assert_eq!(uzun(r"C:\a").to_str(), Some(r"\\?\C:\a")); assert_eq!(uzun(r"\\pc\pay\x").to_str(), Some(r"\\?\UNC\pc\pay\x")); assert_eq!(uzun("C:").to_str(), Some(r"\\?\C:\")); assert_eq!(uzun("C:/a/b").to_str(), Some(r"\\?\C:\a\b"));
        assert_eq!([r"C:\a\b", r"C:\a", r"C:\", r"\\pc\pay\x", r"\\pc\pay"].map(ust_klasor), [r"C:\a", r"C:\", "", r"\\pc\pay", ""]);
        assert_eq!([r"C:\a\b.txt", r"D:\", "ftp://s/a/ç"].map(son_ad), ["b.txt", "D", "ç"]);
        assert_eq!(kopya_adi("a.b.txt", false, |a| a == "a.b - Kopya.txt"), "a.b - Kopya (2).txt"); assert_eq!(kopya_adi("k.1", true, |_| false), "k.1 - Kopya"); assert_eq!(bos_ad(".git", false, |a| a == ".git"), ".git (2)");
        assert!(["", " ", "a:b", "CON", "nul.txt", "com1", "lpt².txt", "conin$", "a.", "a "].iter().all(|a| ad_kusuru(a).is_some())); assert!(["a", ".gitignore", "com0", "com", "com12", "conx", "çğş #1.txt"].iter().all(|a| ad_kusuru(a).is_none()));
        assert_eq!(["a:b?.txt", "con", "son.. ", "iyi"].map(ad_temizle), ["a_b_.txt", "_con", "son___", "iyi"]);
    }
    #[test] fn metinler() {
        assert_eq!([1.0, 61.0, 3590.0, 7199.0, 7300.0].map(sure_yaz), ["5 sn kaldı", "1 dk kaldı", "1 sa 0 dk kaldı", "2 sa 0 dk kaldı", "2 sa 2 dk kaldı"]);
        assert_eq!([0, 1023, 1536, 1 << 20, 150 << 20, 5 << 40].map(boyut_yaz), ["0 bayt", "1023 bayt", "1,5 KB", "1,0 MB", "150 MB", "5,0 TB"]);
        assert_eq!(ozetle("kopyalandı", 3, 3, false, vec![], vec![]).ileti, "3 öğe kopyalandı");
        assert_eq!(ozetle("taşındı", 3, 5, false, vec!["a: x".into(), "b: y".into()], vec![]).ileti, "5 öğeden 3'ü taşındı. a: x (ve 1 hata daha)");
        assert_eq!(ozetle("silindi", 0, 1, false, vec!["izin.txt: izin yok".into()], vec![]).ileti, "izin.txt: izin yok");
        assert_eq!(ozetle("silindi", 0, 2, false, vec![], vec![]).ileti, "Hiçbir öğe silinmedi"); assert_eq!(ozetle("kopyalandı", 0, 2, false, vec![], vec![]).ileti, "Hiçbir öğe kopyalanmadı");
        assert_eq!(ozetle("silindi", 1, 9, true, vec![], vec![]).ileti, "Durduruldu (1/9 öğe silindi)");
        assert_eq!(hata_metni(112), "hedefte yer kalmadı"); assert!(!hata_metni(1008).is_empty());
        assert_eq!(kod(&Error::from_hresult(HRESULT(0x80070020u32 as i32))), 32);
    }
    #[test] fn sira() {
        let i = Is::default();
        let a = Sira::al(&i, vec!["d1".into(), "d2".into()]).unwrap();
        let _c = Sira::al(&i, vec!["d3".into()]).unwrap(); // başka disk beklemez
        let (g, al) = channel();
        std::thread::scope(|s| { s.spawn(|| { let i = Is::default(); let _b = Sira::al(&i, vec!["d2".into()]).unwrap(); g.send(()).unwrap() }); assert!(al.recv_timeout(Duration::from_millis(120)).is_err()); drop(a); al.recv_timeout(Duration::from_secs(5)).unwrap(); });
        let _k = Sira::al(&i, vec!["d9".into()]); i.iptal.et(); assert!(Sira::al(&i, vec!["d9".into()]).is_none()); assert_eq!(kilit(&SIRA).1.iter().filter(|x| x.1[0].starts_with("d")).count(), 2);
    }
    #[test] fn diskler() { let d = disk(env!("CARGO_MANIFEST_DIR")); assert!(d.iplik >= 1 && d.anahtar.starts_with("disk"), "{d:?}"); assert!(disk(r"\\yok-boyle-pc\pay\x").ag); }
}
