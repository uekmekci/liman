//! `--konak`: yardımcı sürecin kendisi. Ana iş parçacığı borudan istek okur; işler ileti döngülü COM dairelerinde (STA) yapılır.
//! Takılan iş yalnız kendi dairesini tutar; kabuk süresi dolunca bütün süreci öldürüp yenisini açar.
use super::{Cozum, kabuk_is::{self, KabukMenu}, protokol::*};
use crate::{cekirdek::{ayar, dongu, kilit}, sistem::simge_cikar::{Pidl, cikar}};
use std::{
    collections::VecDeque, fs::File, os::windows::io::FromRawHandle, panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering::*}}, time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Console::*, Diagnostics::Debug::*, LibraryLoader::GetModuleHandleW, ProcessStatus::K32EmptyWorkingSet, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Simge / küçük resim dairesi sayısı: iki çekirdekli PC'de bir, güçlüde üç.
pub fn daire_sayisi() -> usize { (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).clamp(1, 3) }

type Is = Box<dyn FnOnce() + Send>;
/// İletilerini hep işleyen tek iş parçacıklı COM dairesi; işi yokken hiç uyanmaz. İşin değeri düşene (menü bırakılana) kadar yaşar.
struct Daire { isler: Mutex<VecDeque<Is>>, zil: isize, yuk: AtomicUsize }
impl Daire {
    fn yeni() -> Arc<Daire> {
        let d = Arc::new(Daire { isler: Default::default(), zil: unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as isize), yuk: AtomicUsize::new(0) });
        let i = d.clone();
        let _ = std::thread::Builder::new().name("daire".into()).spawn(move || unsafe {
            dongu::arka_oncelik();
            let _ = windows::Win32::System::Ole::OleInitialize(None);
            loop {
                while let Some(f) = { let f = kilit(&i.isler).pop_front(); f } { let _ = catch_unwind(AssertUnwindSafe(f)); i.yuk.fetch_sub(1, AcqRel); }
                MsgWaitForMultipleObjectsEx(Some(&[HANDLE(i.zil as _)]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
            }
        });
        d
    }
    fn calistir(&self, f: impl FnOnce() + Send + 'static) { self.yuk.fetch_add(1, AcqRel); kilit(&self.isler).push_back(Box::new(f)); unsafe { let _ = SetEvent(HANDLE(self.zil as _)); } }
}
/// Aynı işi yapan daireler: iş en boş olana gider, gerekmedikçe yenisi açılmaz.
struct Takim { l: Vec<Arc<Daire>>, en_cok: usize }
impl Takim {
    fn yeni(en_cok: usize) -> Takim { Takim { l: Vec::new(), en_cok } }
    fn calistir(&mut self, f: impl FnOnce() + Send + 'static) {
        if self.l.len() < self.en_cok && self.l.iter().all(|d| d.yuk.load(Acquire) > 0) { self.l.push(Daire::yeni()) }
        if let Some(d) = self.l.iter().min_by_key(|d| d.yuk.load(Acquire)) { d.calistir(f) }
    }
}

struct Yazici(Mutex<File>);
impl Yazici {
    /// Boru kapandıysa kabuk gitmiştir: ana iş parçacığı da görüp çıkar.
    fn yaz(&self, no: u32, y: Yanit) { let c = cerceve(no, &y); let _ = std::io::Write::write_all(&mut *kilit(&self.0), &c); }
}

pub fn calistir() -> ! {
    dongu::arka_oncelik();
    let (oku, yaz) = unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX); // "sürücüde disk yok" ve çökme pencereleri açılmasın
        let al = |t| GetStdHandle(t).ok().filter(|h| !h.is_invalid());
        let (Some(g), Some(c)) = (al(STD_INPUT_HANDLE), al(STD_OUTPUT_HANDLE)) else { dongu::bitir(2) };
        // eklentilerin yazdıkları bizim boruya karışmasın
        let _ = SetStdHandle(STD_INPUT_HANDLE, HANDLE::default());
        let _ = SetStdHandle(STD_OUTPUT_HANDLE, HANDLE::default());
        (File::from_raw_handle(g.0), File::from_raw_handle(c.0))
    };
    std::panic::set_hook(Box::new(|b| ayar::kaydet_satir("hata.txt", &format!("konak {}", b.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default()))));
    let mut oku = std::io::BufReader::new(oku);
    let y = Arc::new(Yazici(Mutex::new(yaz)));
    // kabuk iş parçacıkları (sıkıştırma, kopyalama) süreç başvurusu alır: sayaç, bizimkinden büyükse iş sürüyordur
    static BASVURU: AtomicI32 = AtomicI32::new(0);
    let mut basvuru = None;
    unsafe { if SHCreateThreadRef(BASVURU.as_ptr(), &mut basvuru).is_ok() { SHSetInstanceExplorer(basvuru.as_ref()); } }
    let kendi = BASVURU.load(Acquire);
    let n = daire_sayisi();
    let (mut simge, mut kucuk, mut genel, mut izleniyor) = (Takim::yeni(n), Takim::yeni(n), Takim::yeni(1), false);
    let mut menuler: Vec<(u32, Arc<Daire>)> = Vec::new();
    static KOMUT: AtomicU32 = AtomicU32::new(0);
    let mut komut_vakti: Option<Instant> = None;
    if std::io::Write::write_all(&mut *kilit(&y.0), &SELAM).is_err() { dongu::bitir(0) }

    while let Ok((no, i)) = cerceve_oku::<Istek>(&mut oku) {
        let y = y.clone();
        /// Çöken iş de yanıt verir: kabuk boşuna beklemesin.
        fn dene<T>(f: impl FnOnce() -> T) -> Option<T> { catch_unwind(AssertUnwindSafe(f)).ok() }
        match i {
            // her iş başlarken haber verir: kabuk süreyi gönderdiği andan değil buradan sayar
            Istek::Simge(yol, b) => simge.calistir(move || { y.yaz(no, Yanit::Basladi()); #[cfg(test)] sinama_tuzagi(&yol); y.yaz(no, Yanit::Resim(dene(|| cikar(&yol, b as i32, false)).flatten())) }),
            Istek::Kucuk(yol, b) => kucuk.calistir(move || { y.yaz(no, Yanit::Basladi()); y.yaz(no, Yanit::Resim(dene(|| cikar(&yol, b as i32, true)).flatten())) }),
            Istek::Uygulamalar() => genel.calistir(move || { y.yaz(no, Yanit::Basladi()); y.yaz(no, Yanit::Uygulamalar(dene(kabuk_is::uygulamalar).flatten().unwrap_or_default())) }),
            Istek::Coz(yol) => genel.calistir(move || { y.yaz(no, Yanit::Basladi()); y.yaz(no, Yanit::Cozum(dene(|| kabuk_is::coz(&yol)).unwrap_or_else(Cozum::default))) }),
            Istek::Izle() => if !std::mem::replace(&mut izleniyor, true) { let _ = std::thread::Builder::new().name("izle".into()).spawn(move || izle(&[FOLDERID_AppsFolder, FOLDERID_Programs, FOLDERID_CommonPrograms].map(bilinen), Duration::from_secs(3), move |o| y.yaz(0, o))); },
            Istek::Menu(yollar, zemin, genis) => {
                // son dört menü çalıştırılabilir kalır; en eskisi bırakılır ve boştaysa dairesi yeniden kullanılır
                let mut d = None;
                if menuler.len() >= 4 { let (eski, e) = menuler.remove(0); if e.yuk.load(Acquire) == 0 { d = Some(e.clone()) } e.calistir(move || menu_birak(eski)) }
                let d = d.unwrap_or_else(Daire::yeni);
                menuler.push((no, d.clone()));
                d.calistir(move || {
                    y.yaz(no, Yanit::Basladi());
                    let sahip = sahip_pencere();
                    #[cfg(test)] sinama_tuzagi(yollar.first().map_or("", |y| y));
                    let m = dene(|| KabukMenu::ac(sahip, &yollar, zemin, genis)).and_then(|m| m.ok()).filter(|m| !m.ogeler.is_empty());
                    y.yaz(no, Yanit::Menu(m.as_ref().map(|m| m.ogeler.clone()).unwrap_or_default()));
                    if let Some(m) = m { MENU.with(|l| l.borrow_mut().push((no, sahip.0 as isize, m))) }
                });
            }
            Istek::Calistir(menu, komut) => if let Some((_, d)) = menuler.iter().find(|m| m.0 == menu) {
                komut_vakti = Some(Instant::now());
                KOMUT.fetch_add(1, AcqRel);
                d.calistir(move || {
                    struct Bitti; impl Drop for Bitti { fn drop(&mut self) { KOMUT.fetch_sub(1, AcqRel); } }
                    let _b = Bitti;
                    let m = MENU.with(|l| { let mut l = l.borrow_mut(); l.iter().position(|m| m.0 == menu).map(|i| l.remove(i)) });
                    if let Some((_, sahip, m)) = m {
                        if let Err(h) = m.calistir(HWND(sahip as _), komut) { ayar::kaydet_satir("hata.txt", &format!("konak: menü komutu {:#x}", h.code().0)) }
                        MENU.with(|l| l.borrow_mut().push((menu, sahip, m)));
                    }
                });
            },
            Istek::Dinlen() => unsafe { let _ = K32EmptyWorkingSet(GetCurrentProcess()); },
        }
    }
    // kabuk gitti ya da artık gerekmiyoruz: süren komut (sıkıştırma, açık pencere) yarım kalmasın
    if let Some(v) = komut_vakti {
        let bas = Instant::now();
        loop {
            let pencere = penceremiz_var();
            let suruyor = KOMUT.load(Acquire) > 0 || BASVURU.load(Acquire) > kendi;
            if !pencere && (!suruyor && v.elapsed() > Duration::from_secs(if cfg!(test) { 1 } else { 20 }) || bas.elapsed() > Duration::from_secs(3600)) { break }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    dongu::bitir(0)
}
thread_local! { static MENU: std::cell::RefCell<Vec<(u32, isize, KabukMenu)>> = const { std::cell::RefCell::new(Vec::new()) }; }

fn menu_birak(no: u32) { let m = MENU.with(|m| { let mut m = m.borrow_mut(); m.iter().position(|x| x.0 == no).map(|i| m.remove(i)) }); if let Some((_, h, _m)) = m { unsafe { let _ = DestroyWindow(HWND(h as _)); } } }

/// Eklenti pencerelerinin sahibi: imlecin bulunduğu ekranın ortasında, görünmez.
fn sahip_pencere() -> HWND {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut b = windows::Win32::Graphics::Gdi::MONITORINFO { cbSize: size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32, ..Default::default() };
        let _ = windows::Win32::Graphics::Gdi::GetMonitorInfoW(windows::Win32::Graphics::Gdi::MonitorFromPoint(p, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST), &mut b);
        let r = b.rcWork;
        CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Win Bar Desktop"), WS_POPUP, (r.left + r.right) / 2, (r.top + r.bottom) / 2, 0, 0, None, None, None, None).unwrap_or_default()
    }
}
/// Bu sürecin açık (görünen) bir penceresi var mı?
fn penceremiz_var() -> bool {
    unsafe extern "system" fn bak(h: HWND, l: LPARAM) -> BOOL {
        unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); if p == GetCurrentProcessId() && IsWindowVisible(h).as_bool() { *(l.0 as *mut bool) = true; return false.into() } }
        true.into()
    }
    let mut v = false;
    unsafe { let _ = EnumWindows(Some(bak), LPARAM(&mut v as *mut bool as isize)); }
    v
}

// ---------- değişiklik izleme
fn bilinen(k: GUID) -> Option<Pidl> { unsafe { SHGetKnownFolderIDList(&k, KF_FLAG_DEFAULT.0 as u32, None) }.ok().map(Pidl) }
const WM_KABUK: u32 = WM_APP + 1;
struct Izleyen { bildir: Box<dyn Fn(Yanit)>, kayit: u32, girdiler: Vec<SHChangeNotifyEntry>, sessiz: Duration, ilk: Option<Instant>, gorev_cubugu: u32 }
/// Klasörlerdeki değişikliği kabuğun bildirimleriyle izler (yoklama yok). Kurulum bitsin diye `sessiz` kadar durulunca, en çok 20 sn sonra haber verir.
fn izle(klasorler: &[Option<Pidl>], sessiz: Duration, bildir: impl Fn(Yanit) + 'static) {
    unsafe {
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        let ad = w!("WinBarDesktop.Izle");
        let i: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(izle_islem), hInstance: i, lpszClassName: ad, ..Default::default() });
        // üst düzey pencere: Explorer'ın yeniden başladığı yalnız bunlara duyurulur
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, ad, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(i), None) else { return };
        let mut d = Izleyen { bildir: Box::new(bildir), kayit: 0, girdiler: klasorler.iter().flatten().map(|p| SHChangeNotifyEntry { pidl: p.0, fRecursive: true.into() }).collect(), sessiz, ilk: None, gorev_cubugu: RegisterWindowMessageW(w!("TaskbarCreated")) };
        d.kaydol(h);
        SetWindowLongPtrW(h, GWLP_USERDATA, &mut d as *mut _ as isize);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); }
    }
}
impl Izleyen {
    fn kaydol(&mut self, h: HWND) {
        unsafe {
            if self.kayit != 0 { let _ = SHChangeNotifyDeregister(self.kayit); }
            let olaylar = SHCNE_CREATE.0 | SHCNE_DELETE.0 | SHCNE_MKDIR.0 | SHCNE_RMDIR.0 | SHCNE_RENAMEITEM.0 | SHCNE_RENAMEFOLDER.0 | SHCNE_UPDATEITEM.0 | SHCNE_UPDATEDIR.0 | SHCNE_ASSOCCHANGED.0;
            self.kayit = SHChangeNotifyRegister(h, SHCNRF_SOURCE(SHCNRF_InterruptLevel.0 | SHCNRF_ShellLevel.0 | SHCNRF_RecursiveInterrupt.0 | SHCNRF_NewDelivery.0), olaylar as i32, WM_KABUK, self.girdiler.len() as i32, self.girdiler.as_ptr());
        }
    }
}
unsafe extern "system" fn izle_islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let d = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Izleyen;
        if d.is_null() { return DefWindowProcW(h, m, w, l) }
        let d = &mut *d;
        match m {
            WM_KABUK => {
                let mut olay = 0;
                let k = SHChangeNotification_Lock(HANDLE(w.0 as _), l.0 as u32, None, Some(&mut olay));
                if !k.is_invalid() { let _ = SHChangeNotification_Unlock(k); }
                let iliski = olay as u32 & SHCNE_ASSOCCHANGED.0 as u32 != 0;
                if iliski { SetTimer(Some(h), 2, 1000, None); return LRESULT(0) }
                let ilk = *d.ilk.get_or_insert_with(Instant::now);
                let kalan = Duration::from_secs(20).saturating_sub(ilk.elapsed()).min(d.sessiz);
                SetTimer(Some(h), 1, kalan.as_millis() as u32, None);
            }
            WM_TIMER => {
                let _ = KillTimer(Some(h), w.0);
                if w.0 == 1 { d.ilk = None; (d.bildir)(Yanit::UygulamaDegisti()) } else { (d.bildir)(Yanit::IliskiDegisti()) }
            }
            // Explorer yeniden başladı: bildirimleri o dağıtır, yeniden kaydol ve kaçırmış olabileceğimizi sor
            _ if m == d.gorev_cubugu => { d.kaydol(h); d.ilk = Some(Instant::now()); SetTimer(Some(h), 1, 5000, None); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// Sınama: takılan ve çöken eklentiyi taklit eder.
#[cfg(test)]
fn sinama_tuzagi(yol: &str) {
    if yol.contains("TAKIL") { std::thread::sleep(Duration::from_secs(600)) }
    // yalnız ilk denemede yavaş: yüklü bilgisayarda sıra bulamayan sağlam öğe
    if yol.contains("YAVAS") { let m = format!("{yol}.denendi"); if !std::path::Path::new(&m).exists() { let _ = std::fs::write(&m, b""); std::thread::sleep(Duration::from_secs(9)) } }
    if yol.contains("COK") { dongu::bitir(77) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn klasor_izleme() {
        let k = std::path::Path::new(&env!("CARGO_MANIFEST_DIR").replace('/', "\\")).join(format!(r"target\sinama\konak-izle-{}", std::process::id())); // her koşuya yeni ad: Explorer silinip yeniden kurulan klasörün eski tanıtıcısını izlemeyi sürdürüyor
        std::fs::create_dir_all(&k).unwrap();
        let (g, a) = std::sync::mpsc::channel();
        let k2 = k.clone();
        std::thread::spawn(move || {
            let mut p = std::ptr::null_mut();
            unsafe { let _ = windows::Win32::System::Ole::OleInitialize(None); SHParseDisplayName(&HSTRING::from(k2.as_path()), None, &mut p, 0, None).unwrap(); }
            izle(&[Some(Pidl(p))], Duration::from_millis(300), move |y| if matches!(y, Yanit::UygulamaDegisti()) { let _ = g.send(()); })
        });
        // Kabuk bildirimleri kendi sırasıyla, yüklü bilgisayarda saniyeler sonra dağıtır; kaydın bittiğini de söylemez: süre tutulmaz, olay beklenir.
        let durul = || { let mut n = 0; while a.recv_timeout(Duration::from_millis(1500)).is_ok() { n += 1 } n };
        // klasörün kendi oluşturulması yüklü bilgisayarda kayıttan sonra gelebiliyor; ardı arkası kesilmeyen bildirim hatadır
        let mut tur = 0; while durul() > 0 { tur += 1; assert!(tur < 10, "değişiklik yokken bildirim") }
        let mut ilk = 0;
        while a.recv_timeout(Duration::from_secs(2)).is_err() { ilk += 1; assert!(ilk < 30, "değişiklik bildirilmedi"); std::fs::write(k.join(format!("ilk{ilk}.lnk")), b"x").unwrap(); }
        durul();
        for i in 0..8 { std::fs::write(k.join(format!("{i}.lnk")), b"x").unwrap(); }
        // Windows yük altında bildirimi düşürebiliyor: gelmezse değişiklik yinelenir
        let mut ek = 0; while a.recv_timeout(Duration::from_secs(20)).is_err() { ek += 1; assert!(ek < 4, "toplu değişiklik bildirilmedi"); std::fs::write(k.join(format!("ek{ek}.lnk")), b"x").unwrap(); } assert!(durul() < 3, "birleştirilmedi");
        assert!((0..4).any(|i| { std::fs::remove_file(k.join(format!("{i}.lnk"))).unwrap(); a.recv_timeout(Duration::from_secs(20)).is_ok() }), "silme bildirilmedi"); let _ = std::fs::remove_dir_all(&k);
    }
}
