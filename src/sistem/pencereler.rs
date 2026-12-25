//! Açık pencereler, ön pencere, tam ekran ve Win+D durumu. Olayla güdülür, yoklama yok.
//!
//! Gözlem iş parçacığı gizli bir üst düzey pencereyle kabuk kancasını, dar WinEvent kancalarını, oturum ve ekran haberlerini dinler;
//! olayları biriktirip bir kez bakar, değişen bir şey varsa arayüze verir. Hiçbir pencereye ileti göndermez.
use super::{gecis::{self, Istek, Ne}, kural::{self, *}, ortak::*};
use crate::cekirdek::{dongu, is, kilit, sinamada, ui};
use std::{
    cell::RefCell, collections::HashMap, panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicIsize, Ordering::*}, mpsc}, time::{Duration, Instant},
};
use windows::{
    Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation},
    Win32::{
        Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::{EnhancedStorage::PKEY_AppUserModel_ID, Packaging::Appx::GetApplicationUserModelId},
        System::{Com::{CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc}, LibraryLoader::GetModuleHandleW, Power::*, RemoteDesktop::*, SystemServices::GUID_SESSION_DISPLAY_STATUS, Threading::*},
        UI::{Accessibility::*, HiDpi::*, Shell::{PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}, *}, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct PencereBilgi { pub h: isize, pub pid: u32, pub exe: String, /** AppUserModelID; bilinmiyorsa boş */ pub kimlik: String, pub baslik: String, pub kucuk: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OnDurum { #[default] Masaustu, Normal, Kapli, TamEkran }
/// Barın ekranının o anki hali.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Masa { /** Z sırasıyla (en son kullanılan önce) */ pub pencereler: Vec<PencereBilgi>, pub on: isize, pub durum: OnDurum, /** Win+D: masaüstü gösteriliyor */ pub masaustu: bool, /** dikkat isteyen pencereler */ pub dikkat: Vec<isize> }

type Dinleyen = Arc<dyn Fn(Masa) + Send + Sync>;
static DINLEYENLER: Mutex<Vec<Dinleyen>> = Mutex::new(Vec::new());
static SON: Mutex<Option<Masa>> = Mutex::new(None);
static SIRADA: AtomicBool = AtomicBool::new(false);

/// Değiştikçe arayüz iş parçacığında çağrılır; ilk hali hemen.
pub fn izle(f: impl Fn(Masa) + Send + Sync + 'static) {
    let f: Dinleyen = Arc::new(f);
    if sinamada() { return ui(move || f(Masa::default())) }
    let ilk = { let mut d = kilit(&DINLEYENLER); d.push(f.clone()); d.len() == 1 };
    // iş parçacığı açmak yüklü bilgisayarda 100 ms'yi bulabiliyor: arayüzde değil, işçide
    if ilk { is(|| { let _ = std::thread::Builder::new().name("gozlem".into()).stack_size(1 << 19).spawn(|| { dongu::arka_oncelik(); for _ in 0..5 { if catch_unwind(gozle).is_ok() { break } } }); }) }
    else if let Some(m) = kilit(&SON).clone() { ui(move || f(m)) }
}
/// Arayüz meşgulken biriken ara durumlar atlanır: yalnız sonuncusu verilir.
fn yayimla(m: Masa) {
    *kilit(&SON) = Some(m);
    if SIRADA.swap(true, AcqRel) { return }
    ui(|| { SIRADA.store(false, Release); let (m, l) = (kilit(&SON).clone(), kilit(&DINLEYENLER).clone()); if let Some(m) = m { for f in l { f(m.clone()) } } });
}
/// Pencereyi öne getirir (simge durumundaysa geri açar). Yanıt vermeyen programda bile bekletmez.
pub fn one_getir(h: isize, pid: u32) { gecis::iste(Istek { ne: Ne::One, h, pid }) }
pub fn kucult(h: isize, pid: u32) { gecis::iste(Istek { ne: Ne::Kucult, h, pid }) }
/// Kapanmasını ister (WM_CLOSE); zorlamaz.
pub fn kapat(h: isize, pid: u32) { gecis::iste(Istek { ne: Ne::Kapat, h, pid }) }

// ---------- pencereleri okuma (hiçbiri pencereye ileti göndermez)
fn w(h: isize) -> HWND { HWND(h as _) }
fn no(h: HWND) -> isize { h.0 as isize }
fn d4(r: RECT) -> Dikd { (r.left, r.top, r.right, r.bottom) }
struct Ekran { m: isize, tam: Dikd, alan: Dikd, pay: i32 }
fn birincil() -> Ekran {
    unsafe {
        let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let (mut b, mut dx, mut dy) = (MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }, 96, 96);
        let _ = GetMonitorInfoW(m, &mut b);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        Ekran { m: m.0 as isize, tam: d4(b.rcMonitor), alan: d4(b.rcWork), pay: dx as i32 * 8 / 96 }
    }
}
fn bak(h: HWND, e: &Ekran, biz: u32) -> Bakis {
    unsafe {
        let mut b = Bakis { h: no(h), pid: pencere_pid(h), sinif: sinif(h), stil: GetWindowLongPtrW(h, GWL_STYLE) as u32, ek: GetWindowLongPtrW(h, GWL_EXSTYLE) as u32, kucuk: IsIconic(h).as_bool(), kapli: IsZoomed(h).as_bool(), ..Default::default() };
        // masaüstü (sahipsiz pencerenin "kökü") değil, kendisi
        b.kok = if GetWindow(h, GW_OWNER).is_ok_and(|s| !s.is_invalid()) { no(GetAncestor(h, GA_ROOTOWNER)) } else { b.h };
        let (mut r, mut g, mut ic, mut k) = (RECT::default(), RECT::default(), RECT::default(), POINT::default());
        let _ = GetWindowRect(h, &mut r);
        (b.r, b.gor) = (d4(r), d4(r));
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut g as *mut _ as _, size_of::<RECT>() as u32).is_ok() { b.gor = d4(g) }
        if GetClientRect(h, &mut ic).is_ok() && ClientToScreen(h, &mut k).as_bool() { b.ic = (k.x, k.y, k.x + ic.right, k.y + ic.bottom) }
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut b.ortu as *mut _ as _, 4);
        b.bizde = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize == e.m;
        if b.pid != biz {
            let mut t = [0u16; 512];
            InternalGetWindowText(h, &mut t);
            b.baslik = yazi(&t);
            b.silinmis = !GetPropW(h, w!("ITaskList_Deleted")).is_invalid();
            b.kaba_degil = !GetPropW(h, w!("NonRudeHWND")).is_invalid();
            b.dolu = b.sinif == "ApplicationFrameWindow" && icerik(h, b.pid).is_some();
        }
        b
    }
}
/// Mağaza uygulamasının çerçevesi içindeki, asıl programa ait pencere.
fn icerik(cerceve: HWND, pid: u32) -> Option<u32> { unsafe { FindWindowExW(Some(cerceve), None, w!("Windows.UI.Core.CoreWindow"), None) }.ok().map(pencere_pid).filter(|p| *p != 0 && *p != pid) }
fn tara(e: &Ekran, biz: u32) -> Vec<Bakis> {
    extern "system" fn topla(h: HWND, l: LPARAM) -> BOOL { unsafe { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut Vec<HWND>)).push(h) } } true.into() }
    let mut l: Vec<HWND> = Vec::with_capacity(128);
    unsafe { let _ = EnumWindows(Some(topla), LPARAM(&mut l as *mut _ as isize)); }
    l.into_iter().map(|h| { let mut b = bak(h, e, biz); if b.sinif == "Ghost" { asli(&mut b) } b }).collect()
}
/// Yanıt vermeyen pencerenin yerine Windows'un koyduğu kopya: asıl pencerenin numarasıyla anılır ki bardaki yeri değişmesin.
fn asli(b: &mut Bakis) { if let Some(h) = asil(w(b.h)) { (b.h, b.kok, b.pid) = (no(h), no(h), pencere_pid(h)) } }

// ---------- kimlik (arka planda; pencere başına bir kez, HWND + süreç numarasıyla saklanır)
#[derive(Clone, Debug, Default, PartialEq)]
struct Kimlik { exe: String, kimlik: String }
fn uygulama_kimligi(pid: u32) -> Option<String> {
    let s = surec(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut n, mut b) = (256u32, [0u16; 256]);
    (unsafe { GetApplicationUserModelId(s.0, &mut n, Some(PWSTR(b.as_mut_ptr()))) } == ERROR_SUCCESS).then(|| yazi(&b))
}
fn pencere_kimligi(h: isize) -> Option<String> {
    unsafe {
        let d: IPropertyStore = SHGetPropertyStoreForWindow(w(h)).ok()?;
        let p = PropVariantToStringAlloc(&d.GetValue(&PKEY_AppUserModel_ID).ok()?).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.filter(|s| !s.is_empty())
    }
}
fn komut_satiri(pid: u32) -> Option<String> {
    let s = surec(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut b, mut n) = (vec![0u64; 8200], 0);
    unsafe {
        NtQueryInformationProcess(s.0, ProcessCommandLineInformation, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n).ok().ok()?;
        let u = &*(b.as_ptr() as *const UNICODE_STRING);
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(u.Buffer.0, u.Length as usize / 2)))
    }
}
fn kimlik_oku_esz(h: isize, pid: u32, sinif: &str) -> Kimlik {
    let asil = if sinif == "ApplicationFrameWindow" { icerik(w(h), pid).unwrap_or(pid) } else { pid };
    let mut exe = exe(asil);
    let biz = super::tek::bizim_exe(&exe);
    if biz { if let Ok(e) = std::env::current_exe() { exe = e.to_string_lossy().into_owned() } }
    let kimlik = if biz { komut_satiri(pid).map(|k| arac_kimligi(&k).to_string()) }
        else if sinif == "CabinetWClass" { Some("Microsoft.Windows.Explorer".into()) }
        else { pencere_kimligi(h).or_else(|| uygulama_kimligi(asil)) };
    Kimlik { exe, kimlik: kimlik.unwrap_or_default() }
}
struct Bilinen { k: Option<Kimlik>, deneme: usize, sonra: u64 }
/// Web uygulamaları kimliğini geç koyar: boş gelen kimlik bu aralıklarla yeniden sorulur, sonra vazgeçilir.
const YENIDEN: [u64; 3] = [500, 2000, 4000];

// ---------- olaylar
enum Ev { /** en geç bu kadar ms sonra bak */ Kirli(u64), /** pencere açıldı / öne geldi */ Yeni, Yak(isize), Sondur(isize), Kilit(bool), Isik(bool), Uyandi, Cubuk, /** Explorer üst düzey pencerelerin sırasını değiştirdi */ Sira }
thread_local! { static OLAYLAR: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) }; }
static ONDEKI: AtomicIsize = AtomicIsize::new(0);
fn at(e: Ev) { OLAYLAR.with(|o| if let Ok(mut o) = o.try_borrow_mut() { o.push(e) }) }

fn kanca(bas: u32, son: u32, pid: u32, ek: u32) -> Option<Kanca> { Kanca::kur(bas, son, pid, ek, olay) }
unsafe extern "system" fn olay(_: HWINEVENTHOOK, ne: u32, h: HWND, nesne: i32, cocuk: i32, _: u32, _: u32) {
    if ne == EVENT_OBJECT_REORDER { if h == unsafe { GetDesktopWindow() } { at(Ev::Sira) } return }
    if nesne != OBJID_WINDOW.0 || cocuk != 0 || h.is_invalid() { return }
    let ust = || unsafe { GetAncestor(h, GA_PARENT) == GetDesktopWindow() };
    match ne {
        EVENT_SYSTEM_FOREGROUND => at(Ev::Yeni),
        EVENT_OBJECT_LOCATIONCHANGE => if no(h) == ONDEKI.load(Relaxed) { at(Ev::Kirli(100)) },
        EVENT_OBJECT_UNCLOAKED => if ust() { at(Ev::Yeni) },
        _ => if ust() { at(Ev::Kirli(30)) },
    }
}
extern "system" fn islem(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    static KABUK: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();
    let (kabuk, cubuk) = *KABUK.get_or_init(|| unsafe { (RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated"))) });
    match m {
        WM_WINDOWPOSCHANGING => unsafe { (*(l.0 as *mut WINDOWPOS)).flags |= SWP_NOZORDER }, // nöbetçinin yerini yalnız biz değiştiririz (SWP_NOSENDCHANGING)
        WM_CLOSE => {}
        WM_WTSSESSION_CHANGE => match wp.0 as u32 { WTS_SESSION_LOCK => at(Ev::Kilit(true)), WTS_SESSION_UNLOCK => at(Ev::Kilit(false)), _ => at(Ev::Uyandi) },
        WM_POWERBROADCAST => {
            if wp.0 as u32 == PBT_POWERSETTINGCHANGE { let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) }; if s.PowerSetting == GUID_SESSION_DISPLAY_STATUS { at(Ev::Isik(s.Data[0] != 0)) } }
            else if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC { at(Ev::Uyandi) }
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => at(Ev::Kirli(300)),
        _ if m == cubuk => at(Ev::Cubuk),
        _ if m == kabuk => {
            const YANIP_SONME: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
            const TAM_EKRANA_GIRDI: u32 = 53;
            const TAM_EKRANDAN_CIKTI: u32 = 54;
            match wp.0 as u32 {
                YANIP_SONME => at(Ev::Yak(l.0)),
                HSHELL_REDRAW => at(Ev::Sondur(l.0)),
                HSHELL_WINDOWCREATED => at(Ev::Yeni),
                HSHELL_WINDOWDESTROYED | HSHELL_WINDOWREPLACED | HSHELL_WINDOWREPLACING | HSHELL_MONITORCHANGED | TAM_EKRANA_GIRDI | TAM_EKRANDAN_CIKTI => at(Ev::Kirli(30)),
                _ => {}
            }
        }
        _ => return unsafe { DefWindowProcW(h, m, wp, l) },
    }
    LRESULT(0)
}

// ---------- Win+D
/// Simgeleri taşıyan masaüstü penceresi (Windows 11 24H2'den beri Progman, öncesinde bazen WorkerW).
fn simge_evi() -> Option<HWND> {
    unsafe {
        let ev = |h: HWND| FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok();
        let p = GetShellWindow();
        if !p.is_invalid() && ev(p) { return Some(p) }
        let mut o = None;
        for _ in 0..64 { let h = FindWindowExW(None, o, w!("WorkerW"), None).ok()?; if ev(h) { return Some(h) } o = Some(h) }
        None
    }
}
const NOBETCI: PCWSTR = w!("WinBarDesktop.Gozlem");
/// Nöbetçi hep en alttadır, yalnız masaüstünün üstünde. Simgelerin altında kaldıysa masaüstü öne alınmıştır.
fn masaustu_onde() -> bool { unsafe { simge_evi().is_some_and(|e| IsWindowVisible(e).as_bool() && FindWindowExW(None, Some(e), NOBETCI, None).is_ok()) } }
fn nobete(h: HWND) { unsafe { let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING); } }

// ---------- gözlem
const HIC: u64 = u64::MAX;
struct Gozlem {
    pencere: HWND, biz: u32, bas: Instant,
    kancalar: Vec<Kanca>, yer: Option<(u32, Kanca)>,
    kimlikler: HashMap<(isize, u32), Bilinen>, gonderen: mpsc::Sender<((isize, u32), Kimlik)>, gelen: mpsc::Receiver<((isize, u32), Kimlik)>,
    masaustu: bool, tam: TamEkran, dikkat: Dikkat, son: Option<Masa>,
    /// Bakış vakitleri: olay, açılıştan yarım saniye sonra (geç hazır olan pencereler), son olaydan 5 sn sonra (kaçan haber), süren gizli hal.
    kirli: u64, ek: u64, son_bakis: u64, gozet: u64, gozet_ara: u64, masa_dene: u8,
    kilitli: bool, isik: bool,
}
impl Gozlem {
    fn yeni() -> Gozlem {
        let (gonderen, gelen) = mpsc::channel();
        let pencere = unsafe {
            let i: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(islem), hInstance: i, lpszClassName: NOBETCI, ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, NOBETCI, None, WS_POPUP | WS_DISABLED, 0, 0, 0, 0, None, None, Some(i), None).unwrap_or_default();
            let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
            let _ = RegisterPowerSettingNotification(HANDLE(h.0), &GUID_SESSION_DISPLAY_STATUS, DEVICE_NOTIFY_WINDOW_HANDLE);
            h
        };
        let mut g = Gozlem { pencere, biz: std::process::id(), bas: Instant::now(), kancalar: Vec::new(), yer: None, kimlikler: HashMap::new(), gonderen, gelen, masaustu: false, tam: Default::default(), dikkat: Default::default(), son: None, kirli: 0, ek: HIC, son_bakis: HIC, gozet: HIC, gozet_ara: 2000, masa_dene: 0, kilitli: false, isik: true };
        g.kancala();
        g
    }
    fn kancala(&mut self) {
        let baska = WINEVENT_SKIPOWNPROCESS;
        // görev çubuğu masaüstünden önce hazır olabilir; ikisi aynı süreçtedir
        let gezgin = unsafe { [GetShellWindow(), FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default()] }.into_iter().map(pencere_pid).find(|p| *p != 0);
        self.kancalar = [
            // Açılan, kapanan, adı değişen pencereyi kabuk kancası söyler. Bunların genel WinEvent kancaları her programın her denetiminden
            // haber getirir (boşta saniyede birkaç, hareketli programda yüzlerce uyanma): kurulmaz.
            kanca(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, 0), kanca(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0, baska), kanca(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, 0, baska),
            // Masaüstü zaten öndeyken Win+D'de "öne geldi" haberi gelmez, yalnız sıra değişir (24H2'den beri): saat ve kart 5 sn masaüstünün altında kalıyordu.
            gezgin.and_then(|p| kanca(EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER, p, 0)),
        ].into_iter().flatten().collect();
        unsafe { let _ = DeregisterShellHookWindow(self.pencere); let _ = RegisterShellHookWindow(self.pencere); }
        nobete(self.pencere);
    }
    fn simdi(&self) -> u64 { self.bas.elapsed().as_millis() as u64 }
    fn olay(&mut self, e: Ev) {
        let z = self.simdi();
        match e {
            Ev::Sira => { if masaustu_onde() != self.masaustu { self.kirli = z } return }
            Ev::Kirli(ms) => self.kirli = self.kirli.min(z + ms),
            Ev::Yeni => { self.kirli = self.kirli.min(z + 30); self.ek = z + 500; self.masa_dene = 5 }
            Ev::Yak(h) => { self.dikkat.yak(h, z); self.kirli = self.kirli.min(z + 30) }
            Ev::Sondur(h) => { self.dikkat.sondur(h, z); self.kirli = self.kirli.min(z + 250) }
            Ev::Kilit(k) => { self.kilitli = k; self.uyan(z) }
            Ev::Isik(a) => { self.isik = a; self.uyan(z) }
            Ev::Uyandi => self.uyan(z),
            Ev::Cubuk => { self.kancala(); self.uyan(z) } // Explorer yeniden başladı
        }
        self.son_bakis = z + 5000;
    }
    /// Kilitliyken ve ekran kapalıyken haberler gelmez: dönüşte hemen ve biraz sonra tam bakış.
    fn uyan(&mut self, z: u64) { self.kirli = z; self.ek = z + 600; }
    fn uyur(&self) -> bool { self.kilitli || !self.isik }
    /// Bir sonraki bakışa kalan ms; None: olay gelene kadar.
    fn bekleme(&self) -> Option<u64> { if self.uyur() { return None } Some([self.kirli, self.ek, self.son_bakis, self.gozet].into_iter().min()?).filter(|v| *v != HIC).map(|v| v.saturating_sub(self.simdi())) }

    fn masaustune_bak(&mut self) {
        let m = masaustu_onde();
        if m != self.masaustu { self.masaustu = m; nobete(self.pencere); self.gozet_ara = 2000 }
    }
    fn bak(&mut self) {
        let z = self.simdi();
        for v in [&mut self.kirli, &mut self.ek, &mut self.son_bakis, &mut self.gozet] { if *v <= z { *v = HIC } }
        let e = birincil();
        self.masaustune_bak();
        let l = tara(&e, self.biz);
        let on = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
        let on = asil(on).unwrap_or(on);
        // Win+D'de masaüstü öne gelir ama Z sırası birkaç ms sonra değişebilir
        if self.masa_dene > 0 { self.masa_dene -= 1; if !on.is_invalid() && masaustu_sinifi(&sinif(on)) != self.masaustu { self.kirli = z + 15 } }
        let on_no = no(on);
        ONDEKI.store(on_no, Relaxed);
        self.yer_kancasi(on);

        let eski = self.son.take();
        let tanidik = |h: isize| eski.as_ref().is_some_and(|m| m.pencereler.iter().any(|p| p.h == h));
        let mut gorulen = std::collections::HashSet::new();
        let ait: Vec<&Bakis> = l.iter().filter(|b| bara_ait(b, self.biz, tanidik(b.h), self.masaustu) && gorulen.insert(b.h)).collect();
        self.kimlikle(&ait, z);
        let pencereler: Vec<PencereBilgi> = ait.iter().map(|b| { let k = self.kimlikler.get(&(b.h, b.pid)).and_then(|x| x.k.clone()).unwrap_or_default(); PencereBilgi { h: b.h, pid: b.pid, exe: k.exe, kimlik: k.kimlik, baslik: b.baslik.clone(), kucuk: b.kucuk } }).collect();

        let ozel = l.iter().any(|b| b.h == on_no && b.pid != self.biz && ekrani_kapsar(b, e.tam) && !kural::tam_ekran(b, self.biz, e.tam)) && unsafe { SHQueryUserNotificationState() }.is_ok_and(|d| d == QUNS_RUNNING_D3D_FULL_SCREEN);
        let (ham, tam, onde) = ekran_durumu(&l, on_no, self.biz, e.tam, e.alan, e.pay, ozel, self.masaustu);
        let (suruyor, t) = if self.masaustu { self.tam = Default::default(); (false, None) } else { self.tam.guncelle(tam, &l, onde, z) };
        let onde_kok = l.iter().find(|b| b.h == on_no).map_or(0, |b| b.kok);
        let on = pencereler.iter().find(|p| p.h == on_no).or_else(|| pencereler.iter().find(|p| p.h == onde_kok)).map_or(0, |p| p.h);
        let (dikkat, d) = self.dikkat.suz(&pencereler.iter().map(|p| (p.h, p.pid)).collect::<Vec<_>>(), pencere_pid(w(on_no)), z);
        let m = Masa { pencereler, on, durum: if suruyor { OnDurum::TamEkran } else { ham }, masaustu: self.masaustu, dikkat };
        for v in [t, d].into_iter().flatten() { self.kirli = self.kirli.min(v) }
        // yalnız gizli bir hal sürerken, seyrekleşen güvenlik bakışı
        if m.masaustu || m.durum == OnDurum::TamEkran { if self.gozet == HIC { self.gozet = z + self.gozet_ara; self.gozet_ara = (self.gozet_ara * 2).min(30_000) } } else { (self.gozet, self.gozet_ara) = (HIC, 2000) }
        if eski.as_ref() != Some(&m) { yayimla(m.clone()) }
        self.son = Some(m);
    }
    /// Yer değiştirme haberi çok gürültülüdür: yalnız öndeki programın sürecinden istenir.
    fn yer_kancasi(&mut self, on: HWND) {
        let p = pencere_pid(on);
        if self.yer.as_ref().map(|y| y.0) == Some(p) { return }
        self.yer = if p == 0 { None } else { kanca(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, p, 0).map(|k| (p, k)) };
    }
    /// Bilinmeyen kimlikleri arka plana sorar, kısa süre bekler: çoğu yetişir ve simge ilk seferde doğru çıkar; geciken sonra işlenir.
    fn kimlikle(&mut self, ait: &[&Bakis], z: u64) {
        self.kimlikler.retain(|k, _| ait.iter().any(|b| (b.h, b.pid) == *k));
        while let Ok((k, v)) = self.gelen.try_recv() { self.isle(k, v) }
        let mut sor = Vec::new();
        for b in ait {
            let x = self.kimlikler.entry((b.h, b.pid)).or_insert(Bilinen { k: None, deneme: 0, sonra: 0 });
            if x.sonra <= z { x.sonra = if x.deneme < YENIDEN.len() { z + YENIDEN[x.deneme] } else { HIC }; x.deneme += 1; sor.push(((b.h, b.pid), b.sinif.clone())) }
        }
        let mut kalan = sor.iter().filter(|s| self.kimlikler[&s.0].k.is_none()).count();
        if !sor.is_empty() {
            let (g, p) = (self.gonderen.clone(), no(self.pencere));
            is(move || { for (k, s) in sor { let _ = g.send((k, kimlik_oku_esz(k.0, k.1, &s))); } unsafe { let _ = PostMessageW(Some(w(p)), WM_NULL, WPARAM(0), LPARAM(0)); } });
        }
        let son = Instant::now() + Duration::from_millis(150);
        while kalan > 0 { let Ok((k, v)) = self.gelen.recv_timeout(son.saturating_duration_since(Instant::now())) else { break }; self.isle(k, v); kalan -= 1 }
        if kalan > 0 { self.kirli = self.kirli.min(z + 400) }
        if let Some(v) = self.kimlikler.values().map(|b| b.sonra).filter(|s| *s != HIC).min() { self.ek = self.ek.min(v.max(z + 30)) }
    }
    fn isle(&mut self, k: (isize, u32), v: Kimlik) { if let Some(b) = self.kimlikler.get_mut(&k) { if !v.kimlik.is_empty() { b.sonra = HIC } if b.k.as_ref().is_none_or(|e| !v.kimlik.is_empty() || e.kimlik.is_empty()) { b.k = Some(v) } } }
}
impl Drop for Gozlem { fn drop(&mut self) { unsafe { let _ = DeregisterShellHookWindow(self.pencere); let _ = WTSUnRegisterSessionNotification(self.pencere); let _ = DestroyWindow(self.pencere); } } }

fn gozle() {
    let mut g = Gozlem::yeni();
    loop {
        let ms = g.bekleme();
        if ms != Some(0) { unsafe { MsgWaitForMultipleObjectsEx(None, ms.map_or(INFINITE, |m| m.min(86_400_000) as u32), QS_ALLINPUT, MWMO_INPUTAVAILABLE); } }
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        for e in OLAYLAR.take() { g.olay(e) }
        if g.bekleme() == Some(0) { let _ = catch_unwind(AssertUnwindSafe(|| g.bak())); }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Yalnız okur; ekranda bir şey göstermez, ad yazmaz: `cargo test --profile hizli gercek_pencereler -- --ignored --nocapture`
    #[test] #[ignore] fn gercek_pencereler() {
        let (e, biz) = (birincil(), std::process::id());
        let b = Instant::now(); let l = tara(&e, biz); let ms = b.elapsed().as_secs_f64() * 1e3;
        let ait: Vec<_> = l.iter().filter(|x| bara_ait(x, biz, false, false)).collect();
        let k: Vec<_> = ait.iter().map(|x| kimlik_oku_esz(x.h, x.pid, &x.sinif)).collect();
        let on = no(unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) });
        println!("görünür {} · barda {} · exe'si bilinen {} · kimlikli {} · mağaza {} · tarama {ms:.1} ms · durum {:?} · masaüstü evi {}", l.len(), ait.len(), k.iter().filter(|x| !x.exe.is_empty()).count(), k.iter().filter(|x| !x.kimlik.is_empty()).count(), k.iter().filter(|x| x.kimlik.contains('!')).count(), ekran_durumu(&l, on, biz, e.tam, e.alan, e.pay, false, false).0, simge_evi().is_some());
        let mut g = Gozlem::yeni();
        let b = Instant::now(); g.bak(); let ilk = b.elapsed().as_secs_f64() * 1e3;
        let b = Instant::now(); g.bak();
        println!("ilk bakış {ilk:.1} ms · sonraki {:.1} ms · pencere {} · kanca {} · Win+D {}", b.elapsed().as_secs_f64() * 1e3, g.son.as_ref().unwrap().pencereler.len(), g.kancalar.len(), g.masaustu);
        assert_eq!(g.kancalar.len(), 3);
        drop(g);
        let sure = || { let (mut a, mut c, mut k, mut u) = Default::default(); unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut c, &mut k, &mut u).unwrap(); } (k.dwLowDateTime + u.dwLowDateTime) as f64 / 1e4 };
        izle(|_| {}); std::thread::sleep(Duration::from_secs(1)); let once = sure(); std::thread::sleep(Duration::from_secs(8));
        println!("gözlem 8 saniyede {:.1} ms işlemci", sure() - once);
        assert!(kilit(&SON).is_some());
    }
    #[test] fn bizim_komut_satiri() { assert!(komut_satiri(std::process::id()).is_some_and(|k| !k.is_empty())); assert!(uygulama_kimligi(std::process::id()).is_none()); }
}
