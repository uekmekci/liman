//! Tek örnek ve süreçler arası komut (adlandırılmış boru, yalnız aynı kullanıcı, aynı oturum).
//!
//! İleti: 4 bayt uzunluk + her biri sıfır baytıyla biten UTF-8 parçalar. Yanıt: 1 bayt; 1 ancak karşı tarafın ARAYÜZÜ işi aldıysa.
//! Böylece takılmış bir süreç komutu yutmaz: çağıran "yok" sayıp kendi yolunu seçer.
use super::ortak::*;
use crate::cekirdek::{ayar, dongu, is, kilit, ui};
use std::{sync::{Arc, Mutex, atomic::{AtomicU8, Ordering::SeqCst}, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, Security::{Authorization::*, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES}, Storage::FileSystem::*,
        System::{IO::*, Pipes::*, RemoteDesktop::ProcessIdToSessionId, Threading::*}, UI::WindowsAndMessaging::{AllowSetForegroundWindow, EnumWindows, FindWindowW, PostMessageW, WM_CLOSE},
    },
    core::*,
};

/// Çağıranın toplam bekleyişi.
const SINIR: Duration = Duration::from_millis(400);
/// Arayüzün komutu alması için tanınan süre; çağıranın sınırından kısa ki yanıt ona yetişsin.
const ARAYUZ: Duration = Duration::from_millis(250);
const EN_UZUN: usize = 256 * 1024;

/// 2.x sürümü de "kabuk" için bu adı kullanır: ikisi birden görev çubuğuyla uğraşmasın.
fn kilit_adi(kanal: &str) -> HSTRING { let d = ayar::deneme(); HSTRING::from(if kanal == "kabuk" { format!("WinBarDesktop.TekOrnek{d}") } else { format!("WinBarDesktop.TekOrnek.{kanal}{d}") }) }
fn boru_adi(kanal: &str) -> HSTRING { let mut o = 0; unsafe { let _ = ProcessIdToSessionId(std::process::id(), &mut o); } HSTRING::from(format!(r"\\.\pipe\WinBarDesktop.{kanal}.{o}.{}{}", sid(), ayar::deneme())) }

/// `kanal`: "kabuk", "dosya", "hesap"… Bu kanalın ilk süreci mi?
pub fn ilk_mi(kanal: &str) -> bool {
    static BIZIM: Mutex<Vec<(String, Tutamac)>> = Mutex::new(Vec::new());
    let mut b = kilit(&BIZIM);
    if b.iter().any(|x| x.0 == kanal) { return true }
    let ad = kilit_adi(kanal);
    match unsafe { CreateMutexW(None, false, &ad) } {
        Ok(h) => { let var = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS; let t = Tutamac(h); if !var { b.push((kanal.into(), t)) } !var }
        Err(e) => e.code() != ERROR_ACCESS_DENIED.to_hresult(), // yönetici olarak çalışan kopyamız var
    }
}
/// Bu kanalda çalışan bir süreç var mı (kendimiz de sayılırız).
pub fn var_mi(kanal: &str) -> bool { match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &kilit_adi(kanal)) } { Ok(h) => { drop(Tutamac(h)); true } Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult() } }

/// Bu süreç bizim exe'mizden mi: güncellemeden önce açılmış araç pencereleri adı değişmiş eski exe'den çalışır (`guncelle::degistir_esz`).
pub fn bizim_exe(yol: &str) -> bool { std::env::current_exe().is_ok_and(|e| bizim(&e.to_string_lossy(), yol)) }
fn bizim(asil: &str, yol: &str) -> bool {
    let (a, y) = (asil.to_lowercase(), yol.to_lowercase());
    y.strip_prefix(&a).is_some_and(|k| k.is_empty() || k.strip_prefix('.').and_then(|k| k.strip_suffix(".eski")).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}
/// Bizim exe'mizden çalışan öbür süreçler.
pub fn kardesler() -> Vec<u32> {
    let (mut l, mut n) = (vec![0u32; 8192], 0);
    if unsafe { windows::Win32::System::ProcessStatus::EnumProcesses(l.as_mut_ptr(), 32_768, &mut n) }.is_err() { return Vec::new() }
    let no = std::process::id();
    l[..n as usize / 4].iter().copied().filter(|p| *p != no && *p > 4).filter(|p| bizim_exe(&exe(*p))).collect()
}
/// Üst düzey pencerelerin süreçleri ve sınıfları.
fn pencereler() -> Vec<(HWND, u32, String)> { extern "system" fn her(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) } true.into() } let mut v: Vec<HWND> = Vec::new(); unsafe { let _ = EnumWindows(Some(her), LPARAM(&mut v as *mut _ as _)); } v.into_iter().map(|h| (h, pencere_pid(h), sinif(h))).collect() }
/// Çalışan kabuğun (3.x) exe'si.
pub fn calisan_exe() -> Option<String> { let h = unsafe { FindWindowW(w!("WinBarDesktop.Pencere"), w!("Win Bar Desktop")) }.ok()?; Some(exe(pencere_pid(h))).filter(|e| !e.is_empty()) }
/// Çalışan 2.x (WPF) kopyasının süreci: aynı kilidi tutar ama konuşulacak borusu yoktur.
pub fn eski_kopya() -> Option<(u32, String)> { pencereler().into_iter().find(|(_, p, s)| s.starts_with("HwndWrapper[") && ["winbardesktop.exe", "kabuk.exe", "liman.exe"].contains(&dosya_adi(&exe(*p)).to_lowercase().as_str())).map(|x| (x.1, exe(x.1))) }
/// Süreci bitirir (kullanıcı onayladıysa) ve bitmesini bekler.
pub fn bitir_esz(pid: u32) -> bool { surec(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE).is_some_and(|s| unsafe { TerminateProcess(s.0, 0).is_ok() && WaitForSingleObject(s.0, 5000) == WAIT_OBJECT_0 }) }
/// Öbür süreçlerimizin pencerelerine kapanmalarını söyler, en çok `sure` bekler. Dönen: hâlâ çalışan var mı (ör. süren bir kopyalama).
pub fn kapat_hepsini_esz(sure: Duration) -> bool {
    let (b, l) = (Instant::now(), kardesler());
    for (h, p, s) in pencereler() { if s == "WinBarDesktop.Pencere" && l.contains(&p) { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
    loop { if kardesler().is_empty() { return false } if b.elapsed() > sure { return true } std::thread::sleep(Duration::from_millis(200)) }
}

fn paketle(k: &[String]) -> Vec<u8> {
    let g: Vec<u8> = k.iter().flat_map(|s| s.bytes().filter(|b| *b != 0).chain([0])).collect();
    [&(g.len() as u32).to_le_bytes()[..], &g].concat()
}
fn coz(g: &[u8]) -> Vec<String> { g.split_inclusive(|b| *b == 0).map(|s| String::from_utf8_lossy(s.strip_suffix(&[0]).unwrap_or(s)).into_owned()).collect() }

/// Süreli örtüşük işlem; süresi dolunca iptal edilir. Dönen: aktarılan bayt.
fn sureli(h: HANDLE, ms: u32, f: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Option<u32> {
    unsafe {
        let olay = Tutamac(CreateEventW(None, true, false, None).ok()?);
        let mut o = OVERLAPPED { hEvent: olay.0, ..Default::default() };
        match f(&mut o) {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => if WaitForSingleObject(olay.0, ms) != WAIT_OBJECT_0 { let _ = CancelIoEx(h, Some(&o)); },
            Err(e) if [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].iter().any(|k| e.code() == k.to_hresult()) => return Some(0), // karşı taraf çoktan bağlandı (ve belki gitti)
            Err(_) => return None,
        }
        let mut n = 0;
        GetOverlappedResult(h, &o, &mut n, true).ok()?; // iptalde de bekler: tampon yığında, erken dönülmez
        Some(n)
    }
}
fn kalan(son: Instant) -> u32 { son.saturating_duration_since(Instant::now()).as_millis() as u32 }
fn oku_tam(h: HANDLE, b: &mut [u8], son: Instant) -> Option<()> { let mut i = 0; while i < b.len() { let n = sureli(h, kalan(son), |o| unsafe { ReadFile(h, Some(&mut b[i..]), None, Some(o)) })?; if n == 0 { return None } i += n as usize } Some(()) }
fn yaz_tam(h: HANDLE, b: &[u8], son: Instant) -> Option<()> { let mut i = 0; while i < b.len() { let n = sureli(h, kalan(son), |o| unsafe { WriteFile(h, Some(&b[i..]), None, Some(o)) })?; if n == 0 { return None } i += n as usize } Some(()) }

type Isleyen = Arc<dyn Fn(Vec<String>) + Send + Sync>;
fn boru_kur(ad: &HSTRING) -> Result<Tutamac> {
    unsafe {
        // sahibi ve tek yetkilisi bu kullanıcı
        let mut t = PSECURITY_DESCRIPTOR::default();
        let s = sid();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(format!("O:{s}D:P(A;;GA;;;{s})")), SDDL_REVISION_1, &mut t, None)?;
        let g = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: t.0, bInheritHandle: false.into() };
        let h = CreateNamedPipeW(ad, PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, Some(&g));
        let e = Error::from_thread();
        LocalFree(Some(HLOCAL(t.0)));
        if h.is_invalid() { Err(e) } else { Ok(Tutamac(h)) }
    }
}
fn karsila(h: HANDLE, f: &Isleyen) -> Option<()> {
    let son = Instant::now() + Duration::from_secs(1);
    let mut u = [0u8; 4];
    oku_tam(h, &mut u, son)?;
    let n = u32::from_le_bytes(u) as usize;
    if n > EN_UZUN { return None }
    let mut g = vec![0u8; n];
    oku_tam(h, &mut g, son)?;
    // 0 bekliyor, 1 arayüz aldı, 2 vazgeçildi: iki taraf aynı işi birden yapmasın
    let (durum, (tx, rx)) = (Arc::new(AtomicU8::new(0)), mpsc::channel());
    let (d, f, k) = (durum.clone(), f.clone(), coz(&g));
    ui(move || if d.compare_exchange(0, 1, SeqCst, SeqCst).is_ok() { let _ = tx.send(()); f(k) });
    // İstemci süresi dolup gittiyse (kendi penceresini açacak) arayüz bu işi artık almasın: yüklü bilgisayarda ikisi birden yapıyordu
    let bas = Instant::now();
    let alindi = loop {
        if rx.recv_timeout(Duration::from_millis(10)).is_ok() { break true }
        if bas.elapsed() >= ARAYUZ || unsafe { PeekNamedPipe(h, None, 0, None, None, None) }.is_err() { break durum.compare_exchange(0, 2, SeqCst, SeqCst).is_err() }
    };
    yaz_tam(h, &[alindi as u8], Instant::now() + SINIR)?;
    let mut son_bayt = [0u8; 1];
    let _ = oku_tam(h, &mut son_bayt, Instant::now() + SINIR); // karşı taraf yanıtı okuyup kapatana kadar: erken ayrılma yanıtı siler
    Some(())
}
/// Bu kanala gelen komutları dinler (arayüz iş parçacığında çağrılır).
pub fn dinle(kanal: &str, f: impl Fn(Vec<String>) + Send + Sync + 'static) {
    let (ad, f): (_, Isleyen) = (boru_adi(kanal), Arc::new(f));
    // iş parçacığı açmak yüklü bilgisayarda 100 ms'yi bulabiliyor: arayüzde değil, işçide
    is(move || { let _ = std::thread::Builder::new().name("boru".into()).stack_size(1 << 18).spawn(move || {
        dongu::arka_oncelik();
        let mut ara = 1;
        loop {
            if let Ok(b) = boru_kur(&ad) {
                while sureli(b.0, INFINITE, |o| unsafe { ConnectNamedPipe(b.0, Some(o)) }).is_some() { ara = 1; karsila(b.0, &f); unsafe { let _ = DisconnectNamedPipe(b.0); } }
            }
            std::thread::sleep(Duration::from_secs(ara));
            ara = (ara * 2).min(60);
        }
    }); });
}
fn bizden(pid: u32) -> bool { let s = sid(); !s.is_empty() && surec(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|p| sahibi(p.0) == s) }
/// Çalışan sürece komut verir; öne gelme hakkını da devreder. Yanıt veren yoksa false. En çok ~400 ms sürer.
pub fn gonder_esz(kanal: &str, komut: &[String]) -> bool {
    let (ad, son) = (boru_adi(kanal), Instant::now() + SINIR);
    let boru = loop {
        // kimliğimize bürünmesine izin verme: borunun adını başkası kapmış olabilir
        match unsafe { CreateFileW(&ad, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None) } {
            Ok(h) => break Tutamac(h),
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() && kalan(son) > 0 => unsafe { let _ = WaitNamedPipeW(&ad, kalan(son).max(1)); },
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() && kalan(son) > 0 && var_mi(kanal) => std::thread::sleep(Duration::from_millis(20)), // süreç daha açılıyor
            Err(_) => return false,
        }
    };
    let (h, mut p, mut y) = (boru.0, 0, [0u8; 1]);
    // borunun adını başka bir kullanıcı kapmış olabilir: yol ve öne gelme hakkı ona verilmez. Exe yolu sorulmaz: güncellemede başka klasördeki
    // yeni sürüm, çalışan eskisinden yerini ister
    if unsafe { GetNamedPipeServerProcessId(h, &mut p) }.is_err() || !bizden(p) { return false }
    unsafe { let _ = AllowSetForegroundWindow(p); }
    yaz_tam(h, &paketle(komut), son).and_then(|_| oku_tam(h, &mut y, son)).is_some() && y[0] == 1
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{dongu, sinama_baslat};
    fn s(l: &[&str]) -> Vec<String> { l.iter().map(|x| x.to_string()).collect() }
    #[test] fn eski_exe_de_bizim() {
        let a = r"C:\Uğur\WinBarDesktop.exe";
        for y in [a, r"c:\uğur\winbardesktop.exe", r"C:\Uğur\WinBarDesktop.exe.1234.eski"] { assert!(bizim(a, y), "{y}") }
        for y in ["", r"C:\Uğur\WinBarDesktop.exe.eski", r"C:\Uğur\WinBarDesktop.exe..eski", r"C:\Uğur\WinBarDesktop.exe.12.yeni.exe", r"C:\Başka\WinBarDesktop.exe"] { assert!(!bizim(a, y), "{y}") }
    }
    #[test] fn paket() {
        for l in [&[][..], &[""], &["ac", r"C:\Şu klasör\ğ"], &["a", "", "b"]] { let p = paketle(&s(l)); assert_eq!(p[..4], ((p.len() - 4) as u32).to_le_bytes()); assert_eq!(coz(&p[4..]), s(l)); }
        assert_eq!(coz(&paketle(&s(&["a\0b"]))[4..]), s(&["ab"]), "sıfır baytı parçayı bölemez");
    }
    #[test] fn tek_ornek() {
        let k = format!("sinama{}", std::process::id());
        assert!(!var_mi(&k)); assert!(ilk_mi(&k)); assert!(ilk_mi(&k), "aynı süreç kendini engellemez"); assert!(var_mi(&k));
        let h = Tutamac(unsafe { CreateMutexW(None, false, &kilit_adi(&format!("{k}b"))) }.unwrap()); // "başka süreç"
        assert!(!ilk_mi(&format!("{k}b"))); drop(h); assert!(ilk_mi(&format!("{k}b")));
    }
    #[test] fn sunucunun_sahibi() {
        // aynı kullanıcının başka klasördeki kopyası bizdendir (güncelleme); sistemin süreci değildir
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd.exe").args(["/c", "pause"]).creation_flags(CREATE_NO_WINDOW.0).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (baska, y) = (exe(c.id()) != exe(std::process::id()), bizden(c.id())); let _ = c.kill(); let _ = c.wait();
        assert!(baska && y && bizden(std::process::id())); assert!(!bizden(4) && !bizden(0));
    }
    #[test] fn boru() {
        sinama_baslat();
        let k: &'static str = Box::leak(format!("sinamaboru{}", std::process::id()).into_boxed_str());
        let b = Instant::now(); assert!(!gonder_esz(k, &[])); assert!(b.elapsed() < SINIR, "dinleyen yoksa hemen döner");
        let l = Arc::new(Mutex::new(Vec::new()));
        let l2 = l.clone(); dinle(k, move |v| kilit(&l2).push(v));
        assert!(dongu::bekle(10_000, || unsafe { WaitNamedPipeW(&boru_adi(k), 1) }.as_bool()), "boru açılmadı");
        // kilit var, boru yok (süreç daha açılıyor): sınır dolana kadar beklenir, sonra "yok" denir
        let k2 = format!("{k}b"); assert!(ilk_mi(&k2)); let b = Instant::now(); assert!(!gonder_esz(&k2, &[])); assert!(b.elapsed() >= Duration::from_millis(300));
        let uzun = "ş".repeat(20_000);
        for v in [s(&["ac", r"C:\Şu klasör"]), s(&[]), vec![uzun]] {
            // yüklü bilgisayarda arayüz 250 ms içinde alamayabilir: o zaman yanıt "yok"tur ve komut işlenmemiştir, yeniden denenir
            let mut y = false;
            for _ in 0..20 {
                let (tx, rx) = mpsc::channel(); let v2 = v.clone();
                std::thread::spawn(move || tx.send(gonder_esz(k, &v2)));
                let mut r = None; assert!(dongu::bekle(10_000, || { r = r.or(rx.try_recv().ok()); r.is_some() }));
                if r == Some(true) { y = true; break }
            }
            assert!(y); assert_eq!(kilit(&l).pop(), Some(v)); assert!(kilit(&l).is_empty(), "yanıtı \"yok\" olan komut işlenmez");
        }
        // arayüz takılı: çağıran sınırda döner, komut sonradan da işlenmez
        let b = Instant::now(); assert!(!gonder_esz(k, &s(&["gec"]))); assert!(b.elapsed() < Duration::from_millis(1500));
        dongu::pompala(100); assert!(kilit(&l).is_empty());
    }
}
