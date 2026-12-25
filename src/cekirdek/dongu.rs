//! Olay döngüsü, arka plan işçileri, kare saati, sistem olayları, takılma gözcüsü.
//!
//! Kural: arayüz iş parçacığı BEKLEMEZ. Dosya, ağ, COM, pano, başka süreçlerin pencereleri → `is` ya da `Sta` ile arka planda;
//! sonuç `ui` ya da `Posta` ile geri gelir.
use super::{ayar, pencere};
use std::{
    cell::{Cell, RefCell}, collections::{HashMap, VecDeque}, panic::{AssertUnwindSafe, catch_unwind}, rc::Rc,
    sync::{Arc, Condvar, Mutex, MutexGuard, atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::*}},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::DwmFlush,
        System::{Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize}, LibraryLoader::*, Power::*, RemoteDesktop::*, SystemServices::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

pub type Is = Box<dyn FnOnce() + Send>;
type Yerel = Box<dyn FnOnce()>;
const WM_ISLE: u32 = WM_APP + 1;
const WM_KARE: u32 = WM_APP + 2;
/// Bir turda arka plan sonuçlarına ayrılan süre: dolunca sıradaki tıklama beklemesin diye girdi alınır.
const BUTCE: Duration = Duration::from_millis(8);

static UI_KUYRUK: Mutex<VecDeque<Is>> = Mutex::new(VecDeque::new());
static UI_PENCERE: AtomicIsize = AtomicIsize::new(0);
static UI_BEKLEYEN: AtomicBool = AtomicBool::new(false);
/// Arayüzün o an ne yaptığı ve ne zamandır yaptığı (takılma gözcüsü okur). 0: boşta.
static MESGUL_BAS: AtomicU64 = AtomicU64::new(0);
static ETIKET: Mutex<String> = Mutex::new(String::new());
/// İşlenen pencere iletisi; 0: kendi işimiz, adı `ETIKET`te.
static ILETI: AtomicU32 = AtomicU32::new(0);
static EKRAN_ACIK: AtomicBool = AtomicBool::new(true);
static KILITLI: AtomicBool = AtomicBool::new(false);
static KOPUK: AtomicBool = AtomicBool::new(false);
static TASARRUF: AtomicBool = AtomicBool::new(false);

/// Zehirlenmiş kilidi de açar: bir işçinin çökmesi arayüzü kilitlemesin.
pub fn kilit<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|z| z.into_inner()) }

struct Zamanli { no: usize, vakit: f64, f: Yerel }
type Dinleyen = Rc<RefCell<dyn FnMut(SistemOlay)>>;
struct Kisayol { f: Rc<RefCell<dyn FnMut()>>, tus: VIRTUAL_KEY, ek: HOT_KEY_MODIFIERS, bizde: bool }
thread_local! {
    static ISLENIYOR: Cell<bool> = const { Cell::new(false) };
    static YEREL: RefCell<VecDeque<Yerel>> = const { RefCell::new(VecDeque::new()) };
    static KIPLI: RefCell<VecDeque<Yerel>> = const { RefCell::new(VecDeque::new()) };
    static ZAMANLI: RefCell<Vec<Zamanli>> = const { RefCell::new(Vec::new()) };
    static ZAMAN_NO: Cell<usize> = const { Cell::new(1000) };
    static SANAL_MS: Cell<f64> = const { Cell::new(0.0) };
    static DINLEYEN: RefCell<Vec<Dinleyen>> = const { RefCell::new(Vec::new()) };
    static KISAYOL: RefCell<HashMap<i32, Kisayol>> = Default::default();
}

static BASLANGIC: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
pub(super) fn gecen() -> f64 { BASLANGIC.get_or_init(Instant::now).elapsed().as_secs_f64() }
/// Süreç başından beri saniye (sınamada sanal olarak ileri alınabilir).
pub fn zaman() -> f64 { gecen() + SANAL_MS.get() / 1000.0 }
#[cfg(test)] pub fn zaman_ileri(ms: f64) { SANAL_MS.set(SANAL_MS.get() + ms) }

/// Ekran açık mı (bu oturumunki, uzak masaüstünde de)? Kapalıyken hiçbir şey çizilmez.
pub fn ekran_acik() -> bool { EKRAN_ACIK.load(Relaxed) }
/// Oturum kilitli ya da başka kullanıcıya geçilmiş / uzak bağlantı kopmuş: kimse bakmıyor.
pub fn oturum_kilitli() -> bool { KILITLI.load(Relaxed) || KOPUK.load(Relaxed) }
/// Windows'un pil tasarrufu açık.
pub fn pil_tasarrufu() -> bool { TASARRUF.load(Relaxed) }

// ---------- arayüze iş gönderme
/// Her iş parçacığından çağrılabilir: `f` arayüz iş parçacığında çalışır.
pub fn ui(f: impl FnOnce() + Send + 'static) {
    kilit(&UI_KUYRUK).push_back(Box::new(f));
    uyandir();
}
fn ana() -> HWND { HWND(UI_PENCERE.load(Acquire) as _) }
pub(super) fn uyandir() {
    if UI_PENCERE.load(Acquire) != 0 && !UI_BEKLEYEN.swap(true, AcqRel) && unsafe { PostMessageW(Some(ana()), WM_ISLE, WPARAM(0), LPARAM(0)) }.is_err() { UI_BEKLEYEN.store(false, Release) }
}
/// Arayüz iş parçacığında, şu anki olay bittikten sonra çalıştır.
pub fn birazdan(f: impl FnOnce() + 'static) { YEREL.with(|k| k.borrow_mut().push_back(Box::new(f))); uyandir(); }
/// Kendi ileti döngüsünü çalıştıran (sürükle-bırak gibi) işi olay işleyicinin DIŞINDA çalıştır: o sürerken pencereler çizilmeye devam eder.
pub fn kipli(f: impl FnOnce() + 'static) { KIPLI.with(|k| k.borrow_mut().push_back(Box::new(f))); uyandir(); }
/// `ms` sonra bir kez çalıştır. Dönen numarayla `sonra_iptal` edilebilir.
pub fn sonra(ms: u32, f: impl FnOnce() + 'static) -> usize {
    let no = ZAMAN_NO.get() + 1;
    ZAMAN_NO.set(no);
    ZAMANLI.with(|z| z.borrow_mut().push(Zamanli { no, vakit: zaman() + ms as f64 / 1000.0, f: Box::new(f) }));
    if !super::sinamada() { unsafe { SetTimer(Some(ana()), no, ms.max(10), None); } }
    no
}
pub fn sonra_iptal(no: usize) { ZAMANLI.with(|z| z.borrow_mut().retain(|x| x.no != no)); if !super::sinamada() { unsafe { let _ = KillTimer(Some(ana()), no); } } }
fn vakti_gelen() -> Option<Yerel> {
    let t = zaman() + 0.004;
    ZAMANLI.with(|z| { let mut z = z.borrow_mut(); let i = z.iter().enumerate().filter(|(_, x)| x.vakit <= t).min_by(|a, b| a.1.vakit.total_cmp(&b.1.vakit))?.0; Some(z.remove(i).f) })
}

// ---------- sistem olayları ve genel kısayollar
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SistemOlay {
    /// Ekran düzeni / ölçek değişti.
    Ekran,
    /// Windows ayarı (duvar kâğıdı, animasyon, dil…) değişti.
    Ayar, Tema,
    /// Saat elle ya da yaz saatiyle değişti.
    Saat,
    /// Pil / fiş durumu.
    Guc,
    /// Ekran açıldı ya da kapandı (`ekran_acik`), oturum kilitlendi ya da açıldı (`oturum_kilitli`), pil tasarrufu.
    Gorunurluk,
    /// Uykudan dönüldü.
    Uyandi,
    /// Explorer yeniden başladı: görev çubuğu yeniden oluştu.
    GorevCubugu,
    /// Başka bir sürecimiz ayarlar.txt'yi değiştirdi.
    BizimAyar,
    /// Oturum kapanıyor.
    Kapaniyor,
}
/// Bütün sistem olaylarını dinler (süreç boyunca).
pub fn sistem_dinle(f: impl FnMut(SistemOlay) + 'static) { DINLEYEN.with(|d| d.borrow_mut().push(Rc::new(RefCell::new(f)))) }
pub(super) fn sistem_yay(o: SistemOlay) {
    let l = DINLEYEN.with(|d| d.borrow().clone());
    for f in l { korumali("sistem olayı", || if let Ok(mut f) = f.try_borrow_mut() { f(o) }); }
    pencere::sistem_olayi(o);
}
/// Genel kısayol (her programda çalışır). Başka program almışsa kilit açılınca / uykudan dönünce yeniden denenir. Dönen: bizde mi.
pub fn kisayol(tus: VIRTUAL_KEY, ek: HOT_KEY_MODIFIERS, f: impl FnMut() + 'static) -> bool {
    let no = KISAYOL.with(|k| k.borrow().len() as i32) + 1;
    let bizde = !super::sinamada() && ayar::deneme().is_empty() && unsafe { RegisterHotKey(Some(ana()), no, ek | MOD_NOREPEAT, tus.0 as u32) }.is_ok();
    KISAYOL.with(|k| k.borrow_mut().insert(no, Kisayol { f: Rc::new(RefCell::new(f)), tus, ek, bizde }));
    bizde
}
/// Tuş bileşimi şu an bizde mi (ayarlar penceresi). None: bu süreç o tuşu hiç istemedi.
pub fn kisayol_bizde(tus: VIRTUAL_KEY, ek: HOT_KEY_MODIFIERS) -> Option<bool> { if !ayar::deneme().is_empty() { return None } KISAYOL.with(|k| k.borrow().values().find(|x| x.tus == tus && x.ek == ek).map(|x| x.bizde)) }
/// Kayıtları yeniler: aynı tuşu ikinci kez kaydetmek de "dolu" der, o yüzden önce bırakılır.
pub fn kisayol_tazele() { if !super::sinamada() && ayar::deneme().is_empty() { KISAYOL.with(|k| for (no, x) in k.borrow_mut().iter_mut() { unsafe { if x.bizde { let _ = UnregisterHotKey(Some(ana()), *no); } x.bizde = RegisterHotKey(Some(ana()), *no, x.ek | MOD_NOREPEAT, x.tus.0 as u32).is_ok(); } }) } }

// ---------- arka plan havuzu
/// `basladi`: şimdiye kadar başlayan iş sayısı; `bakici`: havuzun takılıp takılmadığına bakan var mı.
struct Havuz { isler: VecDeque<Is>, bosta: usize, toplam: usize, basladi: u64, bakici: bool }
static HAVUZ: Mutex<Havuz> = Mutex::new(Havuz { isler: VecDeque::new(), bosta: 0, toplam: 0, basladi: 0, bakici: false });
static HAVUZ_ZIL: Condvar = Condvar::new();
/// Takılan bir ağ yolu diğer işleri bekletmesin diye havuz büyür; işsiz kalan iş parçacığı 15 sn sonra kapanır.
const HAVUZ_EN_COK: usize = 32;
/// Bu sayıya kadar iş gelir gelmez açılır. Üstüne yalnız öndekiler takılmışsa çıkılır: art arda gelen yüzlerce kısa iş (simge, tür adı) 32 iş parçacığı açtırmasın.
const HAVUZ_TABAN: usize = 8;

/// Arka planda çalıştır (COM: çok iş parçacıklı). Çökmesi programı düşürmez.
pub fn is(f: impl FnOnce() + Send + 'static) {
    let mut h = kilit(&HAVUZ);
    h.isler.push_back(Box::new(f));
    if h.bosta < h.isler.len() {
        if h.toplam < HAVUZ_TABAN {
            h.toplam += 1;
            drop(h);
            // iş parçacığı açılamazsa (kapanış bırakılır) sayı geri alınır
            struct Sayi;
            impl Drop for Sayi { fn drop(&mut self) { kilit(&HAVUZ).toplam -= 1 } }
            let s = Sayi;
            ac("isci", 1 << 20, false, move || { std::mem::forget(s); isci() });
        } else { bakici(h) }
    }
    HAVUZ_ZIL.notify_one();
}
/// Bekleyen iş varken 60 ms boyunca hiçbir iş başlamıyorsa havuz takılmıştır: bakan iş parçacığı kendisi işçi olur, gerekiyorsa yerine yenisini bırakır.
fn bakici(mut h: std::sync::MutexGuard<Havuz>) {
    if h.bakici || h.toplam >= HAVUZ_EN_COK { return }
    h.bakici = true;
    drop(h);
    struct Bak;
    impl Drop for Bak { fn drop(&mut self) { kilit(&HAVUZ).bakici = false } }
    let bak = Bak;
    ac("isci", 1 << 20, false, move || {
        std::mem::forget(bak);
        loop {
            let n = kilit(&HAVUZ).basladi;
            std::thread::sleep(Duration::from_millis(60));
            let mut h = kilit(&HAVUZ);
            if !h.isler.is_empty() && h.basladi != n { continue }
            h.bakici = false;
            if h.isler.is_empty() { return }
            h.toplam += 1;
            if h.isler.len() > 1 { bakici(h) }
            break
        }
        isci()
    });
}

// ---------- iş parçacığı açma
// İş parçacığı açmak çekirdeğe, csrss'e ve virüs korumasına gider: yüklü bilgisayarda 100 ms'yi geçtiği ölçüldü. Arayüz bunu beklemesin diye
// açma işi tek bir yönetici iş parçacığına verilir; o da yalnız istek varken uyanır.
type Acilacak = (String, usize, bool, Is);
static ACILACAK: Mutex<(bool, VecDeque<Acilacak>)> = Mutex::new((false, VecDeque::new()));
static ACILACAK_ZIL: Condvar = Condvar::new();
fn ac_simdi((ad, yigin, arka, f): Acilacak) -> bool {
    let b = std::thread::Builder::new().name(ad);
    if yigin > 0 { b.stack_size(yigin) } else { b }.spawn(move || { if arka { arka_oncelik() } f() }).is_ok()
}
/// Adlı iş parçacığını çağıranı bekletmeden açar. `yigin`: 0 ise olağan boyut.
pub(super) fn ac(ad: &str, yigin: usize, arka: bool, f: impl FnOnce() + Send + 'static) {
    let mut k = kilit(&ACILACAK);
    k.1.push_back((ad.into(), yigin, arka, Box::new(f)));
    if k.0 { return ACILACAK_ZIL.notify_one() }
    k.0 = true;
    drop(k);
    // yöneticinin kendisi: süreçte bir kez (`baslat`ta, daha pencere yokken)
    let yonetici = || loop {
        let i = { let mut k = kilit(&ACILACAK); loop { if let Some(i) = k.1.pop_front() { break i } k = ACILACAK_ZIL.wait(k).unwrap_or_else(|z| z.into_inner()) } };
        ac_simdi(i);
    };
    if std::thread::Builder::new().name("yonetici".into()).stack_size(1 << 17).spawn(yonetici).is_err() { let l = { let mut k = kilit(&ACILACAK); k.0 = false; std::mem::take(&mut k.1) }; for i in l { ac_simdi(i); } }
}
/// Uzun ömürlü, adlı bir hizmet iş parçacığı başlatır; iş parçacığı çağıranın (arayüzün) iş parçacığında AÇILMAZ, çağrı hemen döner.
/// `arka_oncelik` kendiliğinden uygulanır. Kısa işler için `is`.
pub fn parcacik(ad: &str, f: impl FnOnce() + Send + 'static) { ac(ad, 0, true, f) }
/// Arka plan iş parçacığı başında çağırır. Kabuk süreci ve simge yardımcısı normalin üstünde çalışır (kabuk::calistir):
/// arka plan işleri öteki programların önünde ama arayüzün ve çizicinin bir basamak altında kalsın.
pub fn arka_oncelik() { unsafe { if GetPriorityClass(GetCurrentProcess()) == ABOVE_NORMAL_PRIORITY_CLASS.0 { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); } } }
fn isci() {
    arka_oncelik();
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE); }
    let mut h = kilit(&HAVUZ);
    loop {
        if let Some(i) = h.isler.pop_front() {
            h.basladi += 1;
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

/// Kök → (süren işlerin başlama anları, bekleyenler).
type Kok = (Vec<Instant>, VecDeque<Is>);
static KOKLER: Mutex<Option<HashMap<String, Kok>>> = Mutex::new(None);
/// Dosya sistemi işi: aynı kökte (sürücü, ağ paylaşımı) en çok 4 iş birden. Kopmuş bir ağ sürücüsü bütün havuzu tutmasın.
/// `KOK_TAKILDI`dan uzun süren iş takılmış sayılır, yerine bir yenisi başlar (en çok 8): paylaşım geri geldiyse sonraki istek eskileri beklemesin.
pub fn is_yolda(yol: &std::path::Path, f: impl FnOnce() + Send + 'static) {
    let kok = yol.components().next().map(|k| k.as_os_str().to_string_lossy().to_uppercase()).unwrap_or_default();
    {
        let mut k = kilit(&KOKLER);
        k.get_or_insert_default().entry(kok.clone()).or_default().1.push_back(Box::new(f));
    }
    /// Yer varsa sıradaki işi başlatır.
    fn yurut(kok: String) {
        let (f, bas) = {
            let mut k = kilit(&KOKLER);
            let g = k.get_or_insert_default().entry(kok.clone()).or_default();
            if g.0.len() >= 8 || g.0.iter().filter(|b| b.elapsed() < KOK_TAKILDI).count() >= 4 { return }
            let Some(f) = g.1.pop_front() else { return };
            let bas = Instant::now();
            g.0.push(bas);
            (f, bas)
        };
        is(move || {
            let _ = catch_unwind(AssertUnwindSafe(f));
            if let Some(g) = kilit(&KOKLER).get_or_insert_default().get_mut(&kok) { if let Some(i) = g.0.iter().position(|b| *b == bas) { g.0.swap_remove(i); } }
            yurut(kok)
        })
    }
    yurut(kok)
}
const KOK_TAKILDI: Duration = if cfg!(test) { Duration::from_millis(400) } else { Duration::from_secs(20) };

/// Tek iş parçacıklı COM dairesi (kabuk arayüzleri ister): işler sırayla, ileti döngüsüyle çalışır.
#[derive(Clone)]
pub struct Sta(Arc<StaIc>);
struct StaIc { isler: Mutex<VecDeque<Is>>, zil: isize }
/// Son sahibi bırakınca iş parçacığı uyanır, zili kapatıp çıkar.
impl Drop for StaIc { fn drop(&mut self) { unsafe { let _ = SetEvent(HANDLE(self.zil as _)); } } }
impl Sta {
    pub fn yeni(ad: &str) -> Sta {
        let zil = unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as isize);
        let s = Sta(Arc::new(StaIc { isler: Default::default(), zil }));
        let i = Arc::downgrade(&s.0);
        parcacik(ad, move || unsafe {
            let _ = windows::Win32::System::Ole::OleInitialize(None);
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            loop {
                let Some(s) = i.upgrade() else { let _ = CloseHandle(HANDLE(zil as _)); return CoUninitialize() };
                while let Some(f) = { let f = kilit(&s.isler).pop_front(); f } { let _ = catch_unwind(AssertUnwindSafe(f)); }
                drop(s);
                MsgWaitForMultipleObjectsEx(Some(&[HANDLE(zil as _)]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
            }
        });
        s
    }
    pub fn calistir(&self, f: impl FnOnce() + Send + 'static) { kilit(&self.0.isler).push_back(Box::new(f)); unsafe { let _ = SetEvent(HANDLE(self.0.zil as _)); } }
}

// ---------- kare saati
static KARE_ISTEK: Mutex<bool> = Mutex::new(false);
static KARE_ZIL: Condvar = Condvar::new();
/// Kareler arası en kısa süre (µs): hızlı ekranda 120 kare/sn; çizim yavaşsa kendiliğinden uzar.
pub(super) static KARE_ARALIK: AtomicU64 = AtomicU64::new(8_000);
/// Kuyrukta en çok bir kare iletisi durur: çizim yavaşsa birikip tıklamaların önünü kesmesin.
static KARE_YOLDA: AtomicBool = AtomicBool::new(false);
pub(super) fn kare_iste() { *kilit(&KARE_ISTEK) = true; KARE_ZIL.notify_one(); }
type BilesimSaati = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;
fn kare_dongusu() {
    // Windows 11'in birleştirici saati değişken yenileme hızını izler; yoksa DwmFlush
    let saat: Option<BilesimSaati> = unsafe { LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok().and_then(|m| GetProcAddress(m, s!("DCompositionWaitForCompositorClock"))).map(|f| std::mem::transmute(f)) };
    let mut son = Instant::now();
    loop {
        let mut i = kilit(&KARE_ISTEK);
        while !*i || !ekran_acik() { i = KARE_ZIL.wait(i).unwrap_or_else(|z| z.into_inner()) }
        *i = false;
        drop(i);
        let aralik = Duration::from_micros(KARE_ARALIK.load(Relaxed));
        loop {
            let b = Instant::now();
            match saat { Some(f) => unsafe { f(0, std::ptr::null(), 100); }, None => unsafe { let _ = DwmFlush(); } }
            if b.elapsed() < Duration::from_micros(400) { std::thread::sleep(aralik.max(Duration::from_millis(8))) } // ekran yok / uzak masaüstü: dönüp durma
            if son.elapsed() + Duration::from_micros(1500) >= aralik || !ekran_acik() { break }
        }
        son = Instant::now();
        if !KARE_YOLDA.swap(true, AcqRel) && unsafe { PostMessageW(Some(ana()), WM_KARE, WPARAM(0), LPARAM(0)) }.is_err() { KARE_YOLDA.store(false, Release) }
    }
}

// ---------- takılma gözcüsü
/// Arayüz iş parçacığında uzun sürebilecek işin adı (takılma kaydına yazılır).
pub fn etiket(s: &str) { ILETI.store(0, Relaxed); let mut e = kilit(&ETIKET); e.clear(); e.push_str(s); }
static UI_IZ: super::yigin::Iz = super::yigin::Iz::yeni();
static GOZCU_UYKU: Mutex<bool> = Mutex::new(false);
static GOZCU_UYUYOR: AtomicBool = AtomicBool::new(false);
static GOZCU_ZIL: Condvar = Condvar::new();
/// 250 ms'den uzun süren her arayüz işini takilma.txt'ye yazar: başladığında bir satır (program o an kapatılsa da kanıt kalır), bitince süresi.
/// Çizicinin yarım saniyeyi aşan işinin de yığınını yazar. İkisi de boştayken gözcü uyur: bilgisayarı uyandırmaz.
fn gozcu() {
    let ms = || (gecen() * 1e3) as u64;
    let (mut cizim, mut yazilan) = (0, 0); // çizicinin son görülen ve son yazılan işi
    loop {
        let c = super::cizici::BAS.load(SeqCst);
        if c != 0 && c != yazilan && c == cizim && ms().saturating_sub(c) > 500 { yazilan = c; let y = super::cizici::IZ.yigin(); ayar::kaydet_satir("takilma.txt", &format!("çizici sürüyor\n  yığın: {y}")) }
        cizim = c;
        if c == 0 && MESGUL_BAS.load(SeqCst) == 0 {
            let mut u = kilit(&GOZCU_UYKU);
            GOZCU_UYUYOR.store(true, SeqCst);
            while MESGUL_BAS.load(SeqCst) == 0 && !std::mem::take(&mut *u) { u = GOZCU_ZIL.wait(u).unwrap_or_else(|z| z.into_inner()) }
            GOZCU_UYUYOR.store(false, SeqCst);
        }
        let b = MESGUL_BAS.load(SeqCst);
        std::thread::sleep(Duration::from_millis(260));
        if b == 0 || MESGUL_BAS.load(SeqCst) != b || ms().saturating_sub(b) > 5_000 { continue } // 5 sn'lik sıçrama: bilgisayar uyumuş
        // nerede beklediği: hemen, sürüyorsa 2 saniye sonra bir kez daha (uzun donmada ikisi aynı yeri gösterir). İlki dosyadan önce: soğuk diske
        // yazmak takılmanın kendisinden uzun sürebiliyor, yığın bitmiş işin arkasından alınıyordu
        let ilk = UI_IZ.yigin();
        let e = match ILETI.load(Relaxed) { 0 => kilit(&ETIKET).clone(), m => format!("ileti {m:04X}") };
        ayar::kaydet_satir("takilma.txt", &format!("başladı: {e}\n  yığın: {ilk}"));
        let mut n = 0;
        while MESGUL_BAS.load(SeqCst) == b { if n == 70 { let y = UI_IZ.yigin(); if !y.is_empty() { ayar::kaydet_satir("takilma.txt", &format!("  yığın: {y}")) } } n += 1; std::thread::sleep(Duration::from_millis(25)) }
        ayar::kaydet_satir("takilma.txt", &format!("bitti: {} ms: {e}", ms() - b));
    }
}
pub(super) struct Mesgul(bool);
fn mesgul_ol() { MESGUL_BAS.store((gecen() * 1e3) as u64 | 1, SeqCst) }
fn mesgul() -> Mesgul {
    let ilk = MESGUL_BAS.load(Relaxed) == 0;
    if ilk { mesgul_ol(); if GOZCU_UYUYOR.load(SeqCst) { *kilit(&GOZCU_UYKU) = true; GOZCU_ZIL.notify_one() } }
    Mesgul(ilk)
}
impl Drop for Mesgul { fn drop(&mut self) { if self.0 { MESGUL_BAS.store(0, SeqCst) } } }
/// Pencere yordamı da gözlenir: ekran okuyucunun sorusu, etkinleşme, Windows'un gönderdiği her ileti arayüzü bizim işlerimiz kadar durdurabilir.
/// Dışarıda kalanlar: kendi döngüsünü çalıştıranlar (taşıma, boyutlama, sistem menüsü; kullanıcı bırakana kadar sürer) ve `isle_kapi`nin gözledikleri.
pub(super) fn ileti_gozle(m: u32) -> Option<Mesgul> {
    if matches!(m, WM_ISLE | WM_KARE | WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_SYSCOMMAND | WM_SYSKEYDOWN | WM_SYSCHAR) { return None }
    let g = mesgul();
    if g.0 { ILETI.store(m, Relaxed) }
    Some(g)
}

// ---------- döngü
extern "system" fn islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { let _g = ileti_gozle(m); catch_unwind(AssertUnwindSafe(|| islem_ic(h, m, w, l))).unwrap_or(LRESULT(0)) }
fn islem_ic(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    static CUBUK: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    static KIM: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let yay = |o: SistemOlay| birazdan(move || sistem_yay(o));
    match m {
        WM_ISLE => { UI_BEKLEYEN.store(false, Release); isle() }
        WM_KARE => { KARE_YOLDA.store(false, Release); pencere::canlananlari_isaretle(); isle_kapi(false) }
        // Windows zamanlayıcıyı birkaç ms erken de verebilir: saate bakılsaydı iş bir daha hiç çalışmazdı (zamanlayıcı burada söndürülüyor)
        WM_TIMER => { unsafe { let _ = KillTimer(Some(h), w.0); } ZAMANLI.with(|z| if let Some(x) = z.borrow_mut().iter_mut().find(|x| x.no == w.0) { x.vakit = 0.0 }); uyandir() }
        WM_HOTKEY => if let Some(f) = KISAYOL.with(|k| k.borrow().get(&(w.0 as i32)).map(|x| x.f.clone())) { birazdan(move || if let Ok(mut f) = f.try_borrow_mut() { f() }) },
        WM_CLOSE => {} // "bütün pencereleri kapat" kuyruğumuzu yok etmesin
        WM_QUERYENDSESSION => return LRESULT(1),
        // kaydedip çıkılır: kurulum programı (Restart Manager) da böyle kapatır; sürseydik görev çubuğu geri verilmiş, yarım bir kopya kalırdı
        WM_ENDSESSION => if w.0 != 0 { sistem_yay(SistemOlay::Kapaniyor); cik() },
        WM_DISPLAYCHANGE => yay(SistemOlay::Ekran),
        WM_SETTINGCHANGE => { yay(SistemOlay::Ayar); is(|| if pencere::yazi_olcegi_oku().1 { ui(|| sistem_yay(SistemOlay::Ayar)) }) }
        WM_THEMECHANGED | WM_SYSCOLORCHANGE => yay(SistemOlay::Tema),
        WM_TIMECHANGE => yay(SistemOlay::Saat),
        WM_WTSSESSION_CHANGE => {
            let geldi = match w.0 as u32 { WTS_SESSION_LOCK => { KILITLI.store(true, Relaxed); false } WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => { KOPUK.store(true, Relaxed); false } WTS_SESSION_UNLOCK => { KILITLI.store(false, Relaxed); KOPUK.store(false, Relaxed); true } WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => { KOPUK.store(false, Relaxed); true } _ => return LRESULT(0) };
            yay(SistemOlay::Gorunurluk);
            if geldi { donus() }
        }
        WM_DWMCOMPOSITIONCHANGED => birazdan(pencere::aygit_yenile),
        WM_POWERBROADCAST => {
            match w.0 as u32 {
                PBT_POWERSETTINGCHANGE => unsafe {
                    let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                    let v = s.Data[0];
                    if s.PowerSetting == GUID_SESSION_DISPLAY_STATUS { let _k = kilit(&KARE_ISTEK); EKRAN_ACIK.store(v != 0, Relaxed); drop(_k); KARE_ZIL.notify_one(); if v != 0 { birazdan(pencere::aygit_denetle) } }
                    if s.PowerSetting == GUID_POWER_SAVING_STATUS { TASARRUF.store(v != 0, Relaxed) }
                    yay(SistemOlay::Gorunurluk)
                },
                PBT_APMRESUMEAUTOMATIC => donus(),
                _ => yay(SistemOlay::Guc),
            }
            return LRESULT(1);
        }
        _ if m == *CUBUK.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }) => yay(SistemOlay::GorevCubugu),
        _ if m == *KIM.get_or_init(ayar_iletisi) => if w.0 as u32 != std::process::id() { yay(SistemOlay::BizimAyar) },
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}
fn ayar_iletisi() -> u32 { unsafe { RegisterWindowMessageW(w!("WinBarDesktop.AyarDegisti")) } }
/// Ayar dosyası yazıldı: açık öbür süreçlerimiz yeniden okusun.
pub fn ayar_duyur() { if !super::sinamada() { unsafe { let _ = PostMessageW(Some(HWND_BROADCAST), ayar_iletisi(), WPARAM(std::process::id() as usize), LPARAM(0)); } } }

/// Bir penceremize tıklandı ya da tuşa basıldı: oturum açık, ekran açık demektir. Kilit açılma / bağlanma bildirimi kaçmışsa bütün pencereler donuk kalırdı.
pub(super) fn kullanici_burada() {
    if ekran_acik() && !oturum_kilitli() { return }
    KILITLI.store(false, Relaxed); KOPUK.store(false, Relaxed);
    { let _k = kilit(&KARE_ISTEK); EKRAN_ACIK.store(true, Relaxed); }
    KARE_ZIL.notify_one();
    birazdan(|| sistem_yay(SistemOlay::Gorunurluk));
    donus()
}
/// Uykudan, kilitten ya da başka kullanıcıdan dönüldü: çizim aygıtı sessizce ölmüş olabilir (kurmak 5-9 ms), kısayollar düşmüş olabilir.
fn donus() { birazdan(|| { pencere::aygit_yenile(); kisayol_tazele(); sistem_yay(SistemOlay::Uyandi) }) }
/// Bekleyen işleri çalıştırır, kirlenen pencereleri çizer. İç içe girmez.
pub fn isle() { isle_kapi(true) }
/// Kendi döngümüzde ileti dağıtımı. Gönderilen iletiler girdinin önüne geçer: kare ve iş iletisinden önce bekleyen tıklama alınır.
/// Başkasının kipli döngüsünde (pencere taşıma, sürükle-bırak) yapılmaz, onun fare iletileri çalınmış olurdu.
unsafe fn dagit(m: &MSG) { unsafe {
    let gonder = |m: &MSG| { let _ = TranslateMessage(m); DispatchMessageW(m); };
    if matches!(m.message, WM_KARE | WM_ISLE) { let mut g = MSG::default(); while PeekMessageW(&mut g, None, 0, 0, PM_REMOVE | PM_QS_INPUT).as_bool() { gonder(&g) } }
    gonder(m)
} }
fn isle_kapi(kapi: bool) {
    if ISLENIYOR.replace(true) { return }
    // buradaki bir çökme bayrağı açık bırakırsa arayüz bir daha hiçbir iş işlemezdi
    struct Bitti;
    impl Drop for Bitti { fn drop(&mut self) { ISLENIYOR.set(false) } }
    let bitti = Bitti;
    let mut kaldi = false;
    {
        let _m = mesgul();
        let bas = Instant::now();
        loop {
            let girdi = pencere::olaylari_isle(); // her turda önce girdi
            let f = vakti_gelen().or_else(|| YEREL.with(|k| k.borrow_mut().pop_front()));
            let g = if f.is_none() { kilit(&UI_KUYRUK).pop_front() } else { None };
            match (f, g) { (Some(f), _) => { korumali("yerel iş", f); } (_, Some(g)) => { korumali("arka plan sonucu", g); } _ => if !girdi { break } }
            if bas.elapsed() > BUTCE && !super::sinamada() { kaldi = true; break }
        }
        pencere::kirlileri_ciz(kapi);
    }
    drop(bitti);
    // kipli işler (sürükle-bırak…) burada: kendi döngüleri isle()'yi yeniden çağırabilir; kullanıcı bırakana kadar sürer, takılma sayılmaz
    while let Some(f) = KIPLI.with(|k| k.borrow_mut().pop_front()) { MESGUL_BAS.store(0, SeqCst); korumali("kipli iş", f); }
    if kaldi || pencere::olay_var() || !kilit(&UI_KUYRUK).is_empty() || YEREL.with(|k| !k.borrow().is_empty()) { uyandir() }
}

/// Çökmeyi yakalar: tek bir hatalı işlem programı (ve gizli görev çubuğuyla masaüstünü) düşürmesin.
pub(super) fn korumali<T>(ne: &str, f: impl FnOnce() -> T) -> Option<T> {
    etiket(ne);
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// Arayüz iş parçacığını hazırlar. `main`in en başında bir kez.
pub fn baslat() {
    BASLANGIC.get_or_init(Instant::now);
    UI_IZ.kaydol();
    std::panic::set_hook(Box::new(|b| {
        let yer = b.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let ne = b.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| b.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        ayar::kaydet_satir("hata.txt", &format!("{yer}: {ne} ({})", kilit(&ETIKET)));
        eprintln!("ÇÖKME {yer}: {ne}");
    }));
    let sinama = super::sinamada();
    unsafe {
        // bildirimdeki (manifest) ayarın yedeği; COM gizli pencere açmadan önce olmalı
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Ole::OleInitialize(None); // tek iş parçacıklı COM + sürükle-bırak
        let i: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let ad = w!("WinBarDesktop.Dongu");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(islem), hInstance: i, lpszClassName: ad, ..Default::default() });
        // yayın iletileri (ayar, ekran, oturum) yalnız üst düzey pencereye gelir
        if let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, ad, None, WS_POPUP, 0, 0, 0, 0, sinama.then_some(HWND_MESSAGE), None, Some(i), None) {
            UI_PENCERE.store(h.0 as isize, Release);
            if !sinama {
                let _ = RegisterPowerSettingNotification(HANDLE(h.0), &GUID_SESSION_DISPLAY_STATUS, DEVICE_NOTIFY_WINDOW_HANDLE);
                let _ = RegisterPowerSettingNotification(HANDLE(h.0), &GUID_POWER_SAVING_STATUS, DEVICE_NOTIFY_WINDOW_HANDLE);
                oturum_kaydi(24);
            }
        }
    }
    if !sinama {
        etiket("açılış"); mesgul_ol(); // döngü başlayana kadar
        ac("kare", 1 << 18, false, kare_dongusu);
        ac("gozcu", 1 << 18, false, gozcu);
        sonra(2000, || is(super::aygit::yazi_isit)); // ilk kare ekrana çıktıktan sonra
    }
    uyandir();
}

/// Oturum açılırken hizmet henüz hazır olmayabilir: iki dakika boyunca 5 sn'de bir denenir.
fn oturum_kaydi(kalan: u32) { if unsafe { WTSRegisterSessionNotification(ana(), NOTIFY_FOR_THIS_SESSION) }.is_err() && kalan > 0 { sonra(5000, move || oturum_kaydi(kalan - 1)); } }

/// Döngü bittikten sonra `t`yi bekler. Bu arada başka programların gönderdiği iletiler yanıtlanır (yoksa yanıt vermiyor sayılırız), sıraya konanlar işlenmez.
pub fn bitene_kadar(t: std::thread::JoinHandle<bool>) {
    while !t.is_finished() { unsafe { let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE); } std::thread::sleep(Duration::from_millis(5)) }
    let _ = t.join();
}
/// Program kapanana kadar iletileri işler.
pub fn calistir() {
    MESGUL_BAS.store(0, SeqCst); // açılış bitti
    unsafe {
        let mut m = MSG::default();
        let (mut say, mut bas, mut yazildi) = (0, Instant::now(), false);
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            say += 1;
            // saniyede on binlerce ileti: bir pencere kendini durmadan çağırıyor, zamanlayıcılara sıra gelmiyor demektir; kanıtı kalsın
            if say == 20_000 {
                if !yazildi && bas.elapsed() < Duration::from_secs(1) { yazildi = true; ayar::kaydet_satir("takilma.txt", &format!("ileti fırtınası: {:04X}", m.message)) }
                (say, bas) = (0, Instant::now());
            }
            dagit(&m);
        }
    }
}
pub fn cik() { unsafe { PostQuitMessage(0) } }
/// Süreç başlatıldığından (işletim sistemi kaydı) bu yana geçen ms: açılış ölçümü.
pub fn surec_ms() -> f64 {
    use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
    unsafe {
        let (mut a, mut b, mut k, mut u) = Default::default();
        let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4;
        t(GetSystemTimePreciseAsFileTime()) - t(a)
    }
}
/// Süreci hemen bitirir: çizim aygıtının yıkıcıları kapanışta kilitlenmesin / çökmesin (bellek zaten işletim sistemine döner).
/// Tutulduğu sürece süreç bitmez (en çok 12 sn): exe'nin yeri değişirken yarıda kalmasın.
pub static YARIDA: Mutex<()> = Mutex::new(());
pub fn bitir(kod: u32) -> ! {
    use std::io::Write;
    let b = Instant::now();
    while matches!(YARIDA.try_lock(), Err(std::sync::TryLockError::WouldBlock)) && b.elapsed().as_secs() < 12 { std::thread::sleep(Duration::from_millis(20)) }
    super::pano::bosalt_esz(); ayar::kayit_bosalt(); let _ = std::io::stdout().flush(); unsafe { let _ = TerminateProcess(GetCurrentProcess(), kod); } std::process::exit(kod as i32) }

/// Sınama: arka plan işleri bitene ya da süre dolana kadar döngüyü elle yürütür.
pub fn pompala(ms: u64) {
    let b = Instant::now();
    MESGUL_BAS.store(0, SeqCst);
    loop {
        isle();
        // yavaş bilgisayarda kuyruk hiç boşalmayabilir
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { dagit(&m); if b.elapsed() >= Duration::from_millis(ms + 500) { return } } }
        if b.elapsed() >= Duration::from_millis(ms) { return }
        std::thread::sleep(Duration::from_millis(2));
    }
}
/// Bekleyen iş kalmadı mı (tanı).
pub fn bos() -> bool { kilit(&UI_KUYRUK).is_empty() && YEREL.with(|k| k.borrow().is_empty()) }
/// Sınama: koşul sağlanana kadar bekler.
pub fn bekle(en_cok_ms: u64, mut kosul: impl FnMut() -> bool) -> bool {
    let b = Instant::now();
    loop { pompala(0); if kosul() { return true } if b.elapsed() >= Duration::from_millis(en_cok_ms) { return false } std::thread::sleep(Duration::from_millis(3)); }
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Girdiye bakan ara tur "çık" iletisini yutmaz: yutsaydı program kapanmazdı.
    #[test] fn cik_yutulmaz() {
        std::thread::spawn(|| unsafe {
            let mut m = MSG::default(); let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
            PostQuitMessage(0);
            dagit(&MSG { message: WM_ISLE, ..Default::default() });
            assert!(PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() && m.message == WM_QUIT, "çık iletisi yitti");
        }).join().unwrap();
    }
    use crate::cekirdek::sinama_baslat;
    #[test] fn isler() {
        sinama_baslat();
        let s = Arc::new(Mutex::new(Vec::new()));
        for i in 0..40 { let s = s.clone(); is_sonra(move || i * 2, move |v| kilit(&s).push(v)); }
        assert!(bekle(3000, || kilit(&s).len() == 40));
        // aynı kökte en çok 4 iş birden; hepsi biter
        let (a, c, n) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        for _ in 0..20 { let (a, c, n) = (a.clone(), c.clone(), n.clone()); is_yolda(std::path::Path::new(r"\\yok\pay\x"), move || { let k = a.fetch_add(1, SeqCst) + 1; c.fetch_max(k, SeqCst); std::thread::sleep(Duration::from_millis(5)); a.fetch_sub(1, SeqCst); n.fetch_add(1, SeqCst); }) }
        assert!(bekle(3000, || n.load(SeqCst) == 20)); assert!(c.load(SeqCst) <= 4, "{}", c.load(SeqCst));
        // dört işi takılan kökte (kopuk paylaşım) sonraki iş süresiz beklemez; takılan başka kökü etkilemez
        let (dur, n2) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        for _ in 0..4 { let d = dur.clone(); is_yolda(std::path::Path::new(r"\\olu\pay\x"), move || while !d.load(SeqCst) { std::thread::sleep(Duration::from_millis(5)) }) }
        std::thread::sleep(Duration::from_millis(500));
        { let n = n2.clone(); is_yolda(std::path::Path::new(r"\\olu\pay\y"), move || { n.fetch_add(1, SeqCst); }); }
        assert!(bekle(10_000, || n2.load(SeqCst) == 1), "takılan dört iş kökü süresiz kapattı");
        dur.store(true, SeqCst);
        // sıralı tek iş parçacığı, biri çökse de sürer
        let (t, l) = (Sta::yeni("sinama"), Arc::new(Mutex::new(Vec::new())));
        for i in 0..5 { let l = l.clone(); t.calistir(move || { if i == 2 { panic!("bilerek") } kilit(&l).push(i) }) }
        assert!(bekle(3000, || kilit(&l).len() == 4)); assert_eq!(*kilit(&l), [0, 1, 3, 4]);
    }
    /// Arayüzün çağırdığı hiçbir giriş noktası iş parçacığını kendi üstünde açmaz; çöken iş havuzu küçültmez.
    #[test] fn parcacik_ve_havuz() {
        sinama_baslat();
        let ben = std::thread::current().id();
        let (g, a) = std::sync::mpsc::channel();
        let g2 = g.clone();
        parcacik("sinama-hizmet", move || { let _ = g2.send(std::thread::current().name().map(String::from)); });
        assert_eq!(a.recv_timeout(Duration::from_secs(20)).unwrap().as_deref(), Some("sinama-hizmet"));
        // açan iş parçacığı yöneticidir: `ac` çağıranın üstünde hiçbir şey açmaz
        let (g3, a3) = std::sync::mpsc::channel();
        ac("sinama-kim", 0, false, move || { let _ = g3.send(()); });
        a3.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(kilit(&ACILACAK).0, "yönetici yok");
        // 200 işin yarısı çöker: kalanların hepsi biter, havuz sınırını aşmaz, sonraki iş de çalışır
        let n = Arc::new(AtomicU64::new(0));
        for i in 0..200 { let n = n.clone(); is(move || { if i % 2 == 0 { panic!("bilerek") } n.fetch_add(1, SeqCst); }) }
        assert!(bekle(20_000, || n.load(SeqCst) == 100), "{}", n.load(SeqCst));
        assert!(kilit(&HAVUZ).toplam <= HAVUZ_EN_COK);
        let n2 = n.clone(); is_sonra(move || std::thread::current().id(), move |k| { assert_ne!(k, ben); n2.fetch_add(1, SeqCst); });
        assert!(bekle(20_000, || n.load(SeqCst) == 101));
    }
    /// Kısa iş yağmuru havuzu şişirmez; gerçekten takılan işler (birbirini bekleyen 20 iş) havuzu büyütür, kimse sonsuza dek beklemez.
    #[test] fn havuz_buyumesi() {
        sinama_baslat();
        let (n, en) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        for _ in 0..300 { let (n, en) = (n.clone(), en.clone()); is(move || { std::thread::sleep(Duration::from_millis(1)); en.fetch_max(kilit(&HAVUZ).toplam as u64, SeqCst); n.fetch_add(1, SeqCst); }) }
        assert!(bekle(20_000, || n.load(SeqCst) == 300));
        assert!(en.load(SeqCst) < 16, "300 kısa iş için {} iş parçacığı açıldı", en.load(SeqCst));
        let b = Arc::new(AtomicU64::new(0));
        for _ in 0..20 { let b = b.clone(); is(move || { b.fetch_add(1, SeqCst); while b.load(SeqCst) < 20 { std::thread::sleep(Duration::from_millis(2)) } b.fetch_add(100, SeqCst); }) }
        assert!(bekle(30_000, || b.load(SeqCst) == 2020), "takılan havuz büyümedi: {}", b.load(SeqCst));
    }
    /// Windows zamanlayıcıyı erken verirse iş kaybolmaz.
    #[test] fn erken_zamanlayici() {
        sinama_baslat();
        let c = Rc::new(Cell::new(false));
        let c2 = c.clone();
        let no = sonra(60_000, move || c2.set(true));
        pompala(0); assert!(!c.get());
        unsafe { SendMessageW(ana(), WM_TIMER, Some(WPARAM(no)), Some(LPARAM(0))); }
        pompala(0); assert!(c.get(), "zamanlayıcı iletisi geldi ama iş çalışmadı");
    }
    /// Kilit açılma bildirimi kaçsa da gerçek girdi pencereleri uyandırır.
    #[test] fn kacan_kilit_bildirimi() {
        sinama_baslat();
        let ilet = |k: u32| unsafe { SendMessageW(ana(), WM_WTSSESSION_CHANGE, Some(WPARAM(k as usize)), Some(LPARAM(0))); };
        ilet(WTS_REMOTE_DISCONNECT); ilet(WTS_SESSION_LOCK); assert!(oturum_kilitli());
        kullanici_burada(); assert!(!oturum_kilitli() && ekran_acik(), "pencereler sonsuza dek donuk kalırdı");
        ilet(WTS_REMOTE_DISCONNECT); ilet(WTS_SESSION_UNLOCK); assert!(!oturum_kilitli());
        pompala(5);
    }
    /// Oturum kapanırken (ya da bir kurulum programı dosyamızı güncellerken) her şey kaydedildikten sonra süreç biter; vazgeçilen kapanışta (w = 0) sürer.
    #[test] fn oturum_kapanisi() {
        sinama_baslat();
        let n = Rc::new(Cell::new(0)); let n2 = n.clone(); sistem_dinle(move |o| if o == SistemOlay::Kapaniyor { n2.set(n2.get() + 1) });
        let cikiyor = || unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { return true } dagit(&m) } false }; // WM_QUIT kuyruk boşalınca gelir
        assert_eq!(unsafe { SendMessageW(ana(), WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) }.0, 1);
        unsafe { SendMessageW(ana(), WM_ENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))); } assert!(n.get() == 0 && !cikiyor());
        unsafe { SendMessageW(ana(), WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(1))); } assert_eq!(n.get(), 1); assert!(cikiyor(), "görev çubuğu geri verildi ama program çalışmayı sürdürüyor");
    }
    #[test] fn yazi_isinir() {
        sinama_baslat();
        let b = Arc::new(AtomicBool::new(false));
        let b2 = b.clone();
        is(move || { crate::cekirdek::aygit::yazi_isit(); b2.store(true, SeqCst) });
        assert!(bekle(30_000, || b.load(SeqCst)), "arka planda yazı ölçülemedi");
        assert!(crate::cekirdek::olc("日本語 😀", crate::cekirdek::yz(13.0)).0 > 20.0);
    }
    #[test] fn zamanli() {
        sinama_baslat();
        let l = Rc::new(RefCell::new(Vec::new()));
        for (ms, a) in [(300, 'b'), (100, 'a'), (500, 'c')] { let l = l.clone(); sonra(ms, move || l.borrow_mut().push(a)); }
        let l2 = l.clone(); let no = sonra(200, move || l2.borrow_mut().push('x')); sonra_iptal(no);
        pompala(0); assert!(l.borrow().is_empty());
        zaman_ileri(350.0); pompala(0); assert_eq!(l.borrow().iter().collect::<String>(), "ab");
        zaman_ileri(200.0); pompala(0); assert_eq!(l.borrow().len(), 3);
    }
}
