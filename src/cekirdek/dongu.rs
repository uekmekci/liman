//! Olay döngüsü, arka plan işçileri, kare saati, takılma gözcüsü.
//!
//! Kural: arayüz iş parçacığı BEKLEMEZ. Dosya, ağ, COM, başka süreçlerin pencereleri → `is` ya da `Sta` ile arka planda;
//! sonuç `ui` ya da `Posta` ile geri gelir.
use super::{ayar, pencere};
use std::{
    cell::{Cell, RefCell}, collections::VecDeque, panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::*}, mpsc},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::{DwmFlush, DwmGetCompositionTimingInfo, DWM_TIMING_INFO},
        System::{Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize}, LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

pub type Is = Box<dyn FnOnce() + Send>;
pub(super) const WM_ISLE: u32 = WM_APP + 1;
const WM_KARE: u32 = WM_APP + 2;

static UI_KUYRUK: Mutex<Vec<Is>> = Mutex::new(Vec::new());
static UI_PENCERE: AtomicIsize = AtomicIsize::new(0);
static UI_BEKLEYEN: AtomicBool = AtomicBool::new(false);
/// Arayüzün o an ne yaptığı ve ne zamandır yaptığı (takılma gözcüsü okur). 0: boşta.
static MESGUL_BAS: AtomicU64 = AtomicU64::new(0);
static ETIKET: Mutex<String> = Mutex::new(String::new());

/// Zehirlenmiş kilidi de açar: bir işçinin çökmesi arayüzü kilitlemesin.
pub fn kilit<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|z| z.into_inner()) }

thread_local! {
    static ISLENIYOR: Cell<bool> = const { Cell::new(false) };
    static YEREL: RefCell<VecDeque<Box<dyn FnOnce()>>> = const { RefCell::new(VecDeque::new()) };
    static KIPLI: RefCell<VecDeque<Box<dyn FnOnce()>>> = const { RefCell::new(VecDeque::new()) };
    static SANAL_MS: Cell<f64> = const { Cell::new(0.0) };
}

static BASLANGIC: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// Süreç başından beri saniye (sınamada sanal olarak ileri alınabilir).
pub fn zaman() -> f64 { BASLANGIC.get_or_init(Instant::now).elapsed().as_secs_f64() + SANAL_MS.get() / 1000.0 }
pub(super) fn zaman_ileri(ms: f64) { SANAL_MS.set(SANAL_MS.get() + ms) }

// ---------- arayüze iş gönderme
/// Her iş parçacığından çağrılabilir: `f` arayüz iş parçacığında çalışır.
pub fn ui(f: impl FnOnce() + Send + 'static) {
    kilit(&UI_KUYRUK).push(Box::new(f));
    uyandir();
}
pub(super) fn uyandir() {
    let h = UI_PENCERE.load(Acquire);
    if h != 0 && !UI_BEKLEYEN.swap(true, AcqRel) { if unsafe { PostMessageW(Some(HWND(h as _)), WM_ISLE, WPARAM(0), LPARAM(0)) }.is_err() { UI_BEKLEYEN.store(false, Release) } }
}
/// Arayüz iş parçacığında, şu anki olay bittikten sonra çalıştır.
pub fn birazdan(f: impl FnOnce() + 'static) { YEREL.with(|k| k.borrow_mut().push_back(Box::new(f))); uyandir(); }
/// Kendi ileti döngüsünü çalıştıran (sürükle-bırak gibi) işi olay işleyicinin DIŞINDA çalıştır: o sürerken pencereler çizilmeye devam eder.
pub fn kipli(f: impl FnOnce() + 'static) { KIPLI.with(|k| k.borrow_mut().push_back(Box::new(f))); uyandir(); }

// ---------- arka plan havuzu
struct Havuz { isler: VecDeque<Is>, bosta: usize, toplam: usize }
static HAVUZ: Mutex<Havuz> = Mutex::new(Havuz { isler: VecDeque::new(), bosta: 0, toplam: 0 });
static HAVUZ_ZIL: Condvar = Condvar::new();
/// Takılan bir ağ yolu diğer işleri bekletmesin diye havuz büyür; işsiz kalan iş parçacığı 15 sn sonra kapanır.
const HAVUZ_EN_COK: usize = 24;

/// Arka planda çalıştır (COM: çok iş parçacıklı). Çökmesi programı düşürmez.
pub fn is(f: impl FnOnce() + Send + 'static) {
    let mut h = kilit(&HAVUZ);
    h.isler.push_back(Box::new(f));
    if h.bosta < h.isler.len() && h.toplam < HAVUZ_EN_COK {
        h.toplam += 1;
        drop(h);
        if std::thread::Builder::new().name("isci".into()).stack_size(1 << 20).spawn(isci).is_err() { kilit(&HAVUZ).toplam -= 1 }
    }
    HAVUZ_ZIL.notify_one();
}
fn isci() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE); }
    let mut h = kilit(&HAVUZ);
    loop {
        if let Some(i) = h.isler.pop_front() {
            drop(h);
            let _ = catch_unwind(AssertUnwindSafe(i));
            h = kilit(&HAVUZ);
            continue;
        }
        h.bosta += 1;
        let (y, s) = HAVUZ_ZIL.wait_timeout(h, Duration::from_secs(15)).unwrap_or_else(|z| z.into_inner());
        h = y;
        h.bosta -= 1;
        if s.timed_out() && h.isler.is_empty() { h.toplam -= 1; break }
    }
    drop(h);
    unsafe { CoUninitialize() }
}

/// İş sonucunu arayüze taşır: `is_sonra(|| yavaş(), |sonuç| göster(sonuç))`.
pub fn is_sonra<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, g: impl FnOnce(T) + Send + 'static) { is(move || { let s = f(); ui(move || g(s)) }) }

/// Tek iş parçacıklı COM dairesi (kabuk arayüzleri ister): işler sırayla, ileti döngüsüyle çalışır.
#[derive(Clone)]
pub struct Sta { g: mpsc::Sender<Is>, no: Arc<AtomicU64> }
impl Sta {
    pub fn yeni(ad: &str) -> Sta {
        let (g, a) = mpsc::channel::<Is>();
        let no = Arc::new(AtomicU64::new(0));
        let n2 = no.clone();
        let _ = std::thread::Builder::new().name(ad.into()).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let mut m = MSG::default();
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // ileti kuyruğu oluşsun
            n2.store(GetCurrentThreadId() as u64, Release);
            loop {
                loop {
                    match a.try_recv() {
                        Ok(i) => { let _ = catch_unwind(AssertUnwindSafe(i)); }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => { CoUninitialize(); return }
                    }
                }
                if GetMessageW(&mut m, None, 0, 0).0 <= 0 { CoUninitialize(); return }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        });
        Sta { g, no }
    }
    pub fn calistir(&self, f: impl FnOnce() + Send + 'static) {
        let _ = self.g.send(Box::new(f));
        let mut n = self.no.load(Acquire);
        while n == 0 { std::thread::yield_now(); n = self.no.load(Acquire); }
        unsafe { let _ = PostThreadMessageW(n as u32, WM_NULL, WPARAM(0), LPARAM(0)); }
    }
}

// ---------- kare saati
static KARE_ISTEK: Mutex<bool> = Mutex::new(false);
static KARE_ZIL: Condvar = Condvar::new();
/// Kareler arası en kısa süre (µs): hızlı ekranda 120 kare/sn; çizim yavaşsa kendiliğinden uzar.
pub(super) static KARE_ARALIK: AtomicU64 = AtomicU64::new(8_000);
pub(super) fn kare_iste() { *kilit(&KARE_ISTEK) = true; KARE_ZIL.notify_one(); }
fn kare_dongusu() {
    let mut son = Instant::now();
    loop {
        let mut i = kilit(&KARE_ISTEK);
        while !*i { i = KARE_ZIL.wait(i).unwrap_or_else(|z| z.into_inner()) }
        *i = false;
        drop(i);
        let aralik = Duration::from_micros(KARE_ARALIK.load(Relaxed));
        // ekran yenilemesine otur; DWM yanıt vermiyorsa (uzak masaüstü, kapalı ekran) uykuya düş
        loop {
            let b = Instant::now();
            if unsafe { DwmFlush() }.is_err() || b.elapsed() < Duration::from_micros(200) { std::thread::sleep(aralik.max(Duration::from_millis(8))) }
            if son.elapsed() + Duration::from_micros(1500) >= aralik { break }
        }
        son = Instant::now();
        unsafe { let _ = PostMessageW(Some(HWND(UI_PENCERE.load(Acquire) as _)), WM_KARE, WPARAM(0), LPARAM(0)); }
    }
}
/// Ekranın yenileme hızı (bilinmiyorsa 60).
pub fn yenileme_hizi() -> f32 {
    let mut t = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    if unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut t) }.is_ok() { let r = t.rateRefresh; if r.uiDenominator > 0 { return r.uiNumerator as f32 / r.uiDenominator as f32 } }
    60.0
}

// ---------- takılma gözcüsü
/// Arayüz iş parçacığında uzun sürebilecek işin adı (takılma kaydına yazılır).
pub fn etiket(s: &str) { let mut e = kilit(&ETIKET); e.clear(); e.push_str(s); }
/// 250 ms'den uzun süren her arayüz işini exe yanındaki takilma.txt'ye yazar: "dondu" şikâyetinin kanıtı orada.
fn gozcu() {
    let mut yazilan = 0u64;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let b = MESGUL_BAS.load(Relaxed);
        let simdi = (BASLANGIC.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3) as u64;
        if b != 0 && b != yazilan && simdi.saturating_sub(b) > 250 {
            yazilan = b;
            let bas = Instant::now();
            while MESGUL_BAS.load(Relaxed) == b && bas.elapsed() < Duration::from_secs(60) { std::thread::sleep(Duration::from_millis(20)) }
            let sure = (BASLANGIC.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3) as u64 - b;
            ayar::kaydet_satir("takilma.txt", &format!("{} ms: {}", sure, kilit(&ETIKET)));
        }
    }
}
pub(super) struct Mesgul(bool);
pub(super) fn mesgul() -> Mesgul {
    let ilk = MESGUL_BAS.load(Relaxed) == 0;
    if ilk { MESGUL_BAS.store((BASLANGIC.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3) as u64 | 1, Relaxed) }
    Mesgul(ilk)
}
impl Drop for Mesgul { fn drop(&mut self) { if self.0 { MESGUL_BAS.store(0, Relaxed) } } }

// ---------- döngü
extern "system" fn islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ISLE => { UI_BEKLEYEN.store(false, Release); isle(); LRESULT(0) }
        WM_KARE => { let _m = mesgul(); pencere::kare(); LRESULT(0) }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// Bekleyen bütün işleri çalıştırır, kirlenen pencereleri çizer. İç içe girmez.
pub(super) fn isle() {
    if ISLENIYOR.replace(true) { return }
    {
        let _m = mesgul();
        for _ in 0..64 {
            let gelen = std::mem::take(&mut *kilit(&UI_KUYRUK));
            let yerel: Vec<_> = YEREL.with(|k| k.borrow_mut().drain(..).collect());
            if gelen.is_empty() && yerel.is_empty() && !pencere::olaylari_isle() { break }
            for f in yerel { korumali("yerel iş", f); }
            for f in gelen { korumali("arka plan sonucu", f); }
        }
        pencere::kirlileri_ciz();
    }
    ISLENIYOR.set(false);
    // kipli işler (sürükle-bırak…) burada: kendi döngüleri isle()'yi yeniden çağırabilir
    while let Some(f) = KIPLI.with(|k| k.borrow_mut().pop_front()) { korumali("kipli iş", f); }
    if !kilit(&UI_KUYRUK).is_empty() || YEREL.with(|k| !k.borrow().is_empty()) { uyandir() }
}

/// Çökmeyi yakalar: tek bir hatalı işlem programı (ve gizli görev çubuğuyla masaüstünü) düşürmesin.
pub(super) fn korumali<T>(ne: &str, f: impl FnOnce() -> T) -> Option<T> {
    etiket(ne);
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// Arayüz iş parçacığını hazırlar. `main`in en başında bir kez.
pub fn baslat() {
    BASLANGIC.get_or_init(Instant::now);
    std::panic::set_hook(Box::new(|b| {
        let yer = b.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let ne = b.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| b.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        ayar::kaydet_satir("hata.txt", &format!("{yer}: {ne} ({})", kilit(&ETIKET)));
        eprintln!("ÇÖKME {yer}: {ne}");
    }));
    unsafe {
        let _ = windows::Win32::System::Ole::OleInitialize(None); // tek iş parçacıklı COM + sürükle-bırak
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let i: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let ad = w!("WinBarDesktop.Dongu");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(islem), hInstance: i, lpszClassName: ad, ..Default::default() });
        if let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), ad, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(i), None) { UI_PENCERE.store(h.0 as isize, Release) }
    }
    if !super::sinamada() {
        let _ = std::thread::Builder::new().name("kare".into()).stack_size(1 << 18).spawn(kare_dongusu);
        let _ = std::thread::Builder::new().name("gozcu".into()).stack_size(1 << 18).spawn(gozcu);
    }
    uyandir();
}

/// Program kapanana kadar iletileri işler.
pub fn calistir() {
    unsafe {
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
pub fn cik() { unsafe { PostQuitMessage(0) } }
/// Süreç başlatıldığından (işletim sistemi kaydı) bu yana geçen ms: açılış ölçümü.
pub fn surec_ms() -> f64 {
    use windows::Win32::System::{SystemInformation::GetSystemTimePreciseAsFileTime, Threading::{GetCurrentProcess, GetProcessTimes}};
    unsafe {
        let (mut a, mut b, mut k, mut u) = Default::default();
        let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4;
        t(GetSystemTimePreciseAsFileTime()) - t(a)
    }
}
/// Süreci hemen bitirir: çizim aygıtının yıkıcıları kapanışta kilitlenmesin / çökmesin (bellek zaten işletim sistemine döner).
pub fn bitir(kod: u32) -> ! { use std::io::Write; let _ = std::io::stdout().flush(); unsafe { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), kod); } std::process::exit(kod as i32) }

/// Sınama: arka plan işleri bitene ya da süre dolana kadar döngüyü elle yürütür.
pub fn pompala(ms: u64) {
    let b = Instant::now();
    loop {
        isle();
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } }
        if b.elapsed() >= Duration::from_millis(ms) { return }
        std::thread::sleep(Duration::from_millis(2));
    }
}
/// Sınama: koşul sağlanana kadar bekler.
pub fn bekle(en_cok_ms: u64, mut kosul: impl FnMut() -> bool) -> bool {
    let b = Instant::now();
    loop { pompala(0); if kosul() { return true } if b.elapsed() >= Duration::from_millis(en_cok_ms) { return false } std::thread::sleep(Duration::from_millis(3)); }
}
