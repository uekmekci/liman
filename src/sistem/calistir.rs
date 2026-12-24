//! Program, dosya ve kendi araçlarımızı açma; son komut; güç işlemleri.
//!
//! Her açılış kendi kısa ömürlü iş parçacığında yürür: kopmuş bir ağ yolunda ya da takılan bir kabuk eklentisinde kalan yalnız odur.
use super::ortak::Tutamac;
use crate::cekirdek::{ayar, dongu, is, kilit, sinamada, ui};
use std::{path::{Path, PathBuf}, process::Command, sync::{Mutex, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, Security::{AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY},
        System::{Com::*, Power::SetSuspendState, Shutdown::*, SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW}, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL}},
    },
    core::*,
};
/// Ayrı süreçte çalışan araçlarımız.
#[derive(Clone, Debug, PartialEq)]
pub enum Arac { Dosyalar(Option<PathBuf>), Hesap, Yakala }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guc { Kilitle, Uyku, Kapat, Yeniden, OturumKapat }

/// Bir yolun nasıl açılacağı.
#[derive(Clone, Debug, PartialEq)]
enum Yontem {
    Arac(Arac), Kilitle, Tekrar,
    /// `!` içeren mağaza kimliği.
    Uygulama(String),
    /// Kabukla: (dosya, parametre).
    Kabuk(String, String),
    /// Tanınmayan `wbd:` kısayolu, boş yol.
    Yok,
}
fn yontem(yol: &str) -> Yontem {
    let gezgin = |p: &str| Yontem::Kabuk(windows_yolu("explorer.exe"), p.into());
    if let Some(k) = yol.strip_prefix("wbd:") {
        return match k {
            "kilit" => Yontem::Kilitle, "tekrar" => Yontem::Tekrar,
            "ekran" => Yontem::Arac(Arac::Yakala), "hesap" => Yontem::Arac(Arac::Hesap), "dosya" => Yontem::Arac(Arac::Dosyalar(None)),
            "yansit" => Yontem::Kabuk(sistem_yolu("DisplaySwitch.exe"), String::new()),
            "gece" => Yontem::Kabuk("ms-settings:nightlight".into(), String::new()),
            "ayar" => Yontem::Kabuk("ms-settings:".into(), String::new()),
            _ => Yontem::Yok,
        };
    }
    if yol.trim().is_empty() { return Yontem::Yok }
    if yol.get(..6).is_some_and(|b| b.eq_ignore_ascii_case("shell:")) {
        let k = yol.get(..16).filter(|b| b.eq_ignore_ascii_case(r"shell:AppsFolder")).and_then(|_| yol[16..].strip_prefix('\\'));
        return match k { Some(k) if k.contains('!') && !k.contains('\\') => Yontem::Uygulama(k.into()), _ => gezgin(yol) };
    }
    let (d, p) = ayir(yol);
    Yontem::Kabuk(d.into(), p.into())
}
/// Elle yazılmış parametreli satır: `"C:\a b\x.exe" -y` → (program, parametreler). Yalnız tırnaklıyken: dosya adı tırnakla başlayamaz, yanlış bölünecek yol yoktur.
fn ayir(yol: &str) -> (&str, &str) { yol.strip_prefix('"').and_then(|k| k.split_once('"')).map_or((yol, ""), |(d, p)| (d, p.trim())) }
fn klasor_oku(f: unsafe fn(Option<&mut [u16]>) -> u32, ad: &str) -> String { let mut b = [0u16; 260]; let n = unsafe { f(Some(&mut b)) } as usize; format!(r"{}\{ad}", String::from_utf16_lossy(&b[..n.min(260)])) }
fn sistem_yolu(ad: &str) -> String { klasor_oku(GetSystemDirectoryW, ad) }
fn windows_yolu(ad: &str) -> String { klasor_oku(GetWindowsDirectoryW, ad) }

// ---------- son komut
const SON_DOSYA: &str = "son.txt";
/// Hep dosyadan: Dosyalar ayrı süreçtir, onun açtığı da son komuttur (bellekteki kopya bayatlıyordu).
fn son_oku_esz() -> String { ayar::oku(SON_DOSYA).unwrap_or_default().trim().replace("liman:", "wbd:") }
/// Diske yalnız değiştiyse yazılır.
fn son_yaz_esz(yol: &str) { if son_oku_esz() != yol { ayar::yaz(SON_DOSYA, yol); } }

// ---------- açma
/// Çift tık ya da sabırsız ikinci tık aynı şeyi iki kez açmasın.
fn yinelenen(son: &mut Option<(String, Instant)>, yol: &str, simdi: Instant) -> bool {
    if son.as_ref().is_some_and(|s| s.0 == yol && simdi.saturating_duration_since(s.1) < Duration::from_millis(500)) { return true }
    *son = Some((yol.into(), simdi));
    false
}
fn yinelendi(yol: &str) -> bool { static S: Mutex<Option<(String, Instant)>> = Mutex::new(None); yinelenen(&mut kilit(&S), yol, Instant::now()) }
/// Sonucun beklendiği süre. Yavaş diskte soğuk açılan mağaza uygulaması, uyuyan diskteki kısayol 10 sn'yi aşabiliyor: erken "olmadı", açılan program için yanlış hata gösteriyordu.
const SINIR: Duration = Duration::from_secs(60);
/// İşi kendi COM iş parçacığında yürütür; sonucu en çok `SINIR` bekleyip bildirir. İş sürse de arayan bekletilmez.
/// Aynı şey (`ad`) daha açılıyorken yenisi başlamaz: kopuk ağ yoluna sabırsız tıklar bütün yerleri doldurmasın.
fn ayri(ad: &str, is_: impl FnOnce() -> bool + Send + 'static, f: impl FnOnce(bool) + Send + 'static) {
    static SUREN: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
    let an = Instant::now();
    {
        let mut s = kilit(&SUREN);
        if s.iter().any(|x| x.0 == ad && x.1.elapsed() < SINIR) { drop(s); return ui(move || f(true)) }
        if s.len() >= 12 { drop(s); return ui(move || f(false)) } // hepsi takılı: yenisi de takılır
        s.push((ad.into(), an));
    }
    let ad = ad.to_string();
    let bitti = move || { let mut s = kilit(&SUREN); if let Some(i) = s.iter().position(|x| x.0 == ad && x.1 == an) { s.swap_remove(i); } };
    // iş parçacığını işçi açar: yüklü bilgisayarda açmak 100 ms'yi bulabiliyor, tıklanan arayüz beklemesin
    is(move || {
        let (tx, rx) = mpsc::channel();
        let b = bitti.clone();
        let kuruldu = std::thread::Builder::new().name("calistir".into()).spawn(move || {
            dongu::arka_oncelik();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); let r = is_(); CoUninitialize(); r })).unwrap_or(false);
            b();
            let _ = tx.send(r);
        }).is_ok();
        if !kuruldu { bitti() }
        let r = rx.recv_timeout(SINIR).unwrap_or(false);
        ui(move || f(r))
    });
}
/// Çalışma klasörü: Gezgin'deki gibi açılan dosyanın klasörü (toplu iş dosyaları ve göreli yol kullanan programlar buna güvenir; yoksa hepsi
/// C:\Windows'ta çalışırdı). Kısayol kendi "başlangıç yeri"ni kullanır. Kabuk adlarında (`shell:`, `ms-settings:`, adres) klasör yoktur.
fn klasoru(dosya: &str) -> String { Path::new(dosya).parent().filter(|_| dosya.get(1..3) == Some(r":\") || dosya.starts_with(r"\\")).map(|k| k.to_string_lossy().into_owned()).unwrap_or_default() }
fn kabukla(dosya: &str, parametre: &str, yonetici: bool) -> bool {
    let (d, p, klasor) = (HSTRING::from(dosya), HSTRING::from(parametre), HSTRING::from(klasoru(dosya)));
    let ver = |s: &HSTRING| if s.is_empty() { PCWSTR::null() } else { PCWSTR(s.as_ptr()) };
    kabuk_dene(yonetici, |fiil| {
        let mut b = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: fiil,
            lpFile: ver(&d), lpParameters: ver(&p), lpDirectory: ver(&klasor), nShow: SW_SHOWNORMAL.0, ..Default::default()
        };
        unsafe { ShellExecuteExW(&mut b) }
    })
}
/// Kullanıcının vazgeçmesi (izin sorusuna "Hayır") hata sayılmaz. Bu türü açan program yoksa Gezgin gibi "neyle açılsın" sorulur.
fn kabuk_dene(yonetici: bool, mut calistir: impl FnMut(PCWSTR) -> Result<()>) -> bool {
    let mut r = calistir(if yonetici { w!("runas") } else { PCWSTR::null() });
    if !yonetici && r.as_ref().is_err_and(|e| e.code() == ERROR_NO_ASSOCIATION.to_hresult()) { r = calistir(w!("openas")) }
    r.map_or_else(|e| e.code() == ERROR_CANCELLED.to_hresult(), |_| true)
}
fn uygulama_ac(kimlik: &str) -> bool {
    unsafe {
        let m: Result<IApplicationActivationManager> = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER | CLSCTX_INPROC_SERVER);
        m.and_then(|m| { let _ = CoAllowSetForegroundWindow(&m, None); m.ActivateApplication(&HSTRING::from(kimlik), None, AO_NONE) }).is_ok()
    }
}
fn arac_komutu(a: &Arac) -> Vec<std::ffi::OsString> {
    match a { Arac::Dosyalar(y) => std::iter::once("--dosya".into()).chain(y.iter().map(|y| y.as_os_str().to_owned())).collect(), Arac::Hesap => vec!["--hesap".into()], Arac::Yakala => vec!["--yakala".into()] }
}
/// Aracın kendisi açık bir kopyası varsa `tek` ile ona devreder; öne gelme hakkı bizden araca, araçtan o kopyaya geçer.
fn arac_esz(a: &Arac) -> bool {
    let c = std::env::current_exe().and_then(|e| Command::new(e).args(arac_komutu(a)).spawn());
    if let Ok(c) = &c { unsafe { let _ = AllowSetForegroundWindow(c.id()); } }
    c.is_ok()
}
fn yurut_esz(y: &Yontem, yol: &str) -> bool {
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    match y {
        Yontem::Arac(a) => arac_esz(a),
        Yontem::Kilitle => unsafe { LockWorkStation() }.is_ok(),
        Yontem::Uygulama(k) => uygulama_ac(k) || kabukla(&windows_yolu("explorer.exe"), yol, false),
        Yontem::Kabuk(d, p) => kabukla(d, p, false),
        Yontem::Tekrar | Yontem::Yok => false,
    }
}
/// Program, kısayol, `shell:…`, dosya, klasör ya da `wbd:` kısayolu açar; "son komut" olarak yazar. Sonuç: açılabildi mi.
pub fn ac(yol: &str, f: impl FnOnce(bool) + Send + 'static) {
    if sinamada() || yinelendi(yol) { return ui(move || f(true)) }
    let yol = yol.to_string();
    ayri(&yol.clone(), move || {
        let (yol, y) = match yontem(&yol) { Yontem::Tekrar => { let s = son_oku_esz(); let y = yontem(&s); (s, y) } y => (yol, y) };
        if matches!(y, Yontem::Yok | Yontem::Tekrar) { return false }
        // açık panel kapansın, görüntüye girmesin (PrtSc doğrudan `arac` çağırır)
        if y == Yontem::Arac(Arac::Yakala) { std::thread::sleep(Duration::from_millis(200)) }
        let oldu = yurut_esz(&y, &yol);
        if !["http:", "https:", "mailto:", "ms-settings:"].iter().any(|b| yol.starts_with(b)) { son_yaz_esz(&yol) }
        oldu
    }, f)
}
/// Uygulamanın yeni bir penceresini açar (zaten açıksa da).
pub fn yeni_pencere(yol: &str) { ac(yol, |_| {}) }
/// Yönetici olarak. Kendi kısayollarımızda anlamı yoktur; son komut sayılmaz.
pub fn yonetici(yol: &str) {
    if sinamada() || yol.starts_with("wbd:") || yinelendi(yol) { return }
    let yol = yol.to_string();
    ayri(&format!("yönetici {yol}"), move || { unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); } let (d, p) = ayir(&yol); kabukla(d, p, true) }, |_| {})
}
/// En son açılanı yeniden çalıştırır (yeniden başlatmada unutulmaz).
pub fn tekrarla() { ac("wbd:tekrar", |_| {}) }
pub fn arac(a: Arac) { if !sinamada() && !yinelendi(&format!("{a:?}")) { ayri(&format!("{a:?}"), move || arac_esz(&a), |_| {}) } }

// ---------- güç
/// Kaydedilmemiş işi olan program kapanışı durdurabilsin: hiçbirinde zorlama yok.
fn guc_bayragi(g: Guc) -> Option<EXIT_WINDOWS_FLAGS> { match g { Guc::Kapat => Some(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN), Guc::Yeniden => Some(EWX_REBOOT | EWX_ARSO), Guc::OturumKapat => Some(EWX_LOGOFF), _ => None } }
/// Hızlı başlatma ya da ARSO kapalıysa / desteklenmiyorsa (1809, ilke) istek reddedilebilir: aynı işin düz hali.
fn guc_yedegi(b: EXIT_WINDOWS_FLAGS) -> EXIT_WINDOWS_FLAGS { EXIT_WINDOWS_FLAGS(b.0 & !(EWX_HYBRID_SHUTDOWN.0 | EWX_ARSO.0)) }
fn kapatma_yetkisi() {
    unsafe {
        let (mut t, mut l) = (HANDLE::default(), LUID::default());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() { return }
        let t = Tutamac(t);
        if LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut l).is_ok() { let _ = AdjustTokenPrivileges(t.0, false, Some(&TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: l, Attributes: SE_PRIVILEGE_ENABLED }] }), 0, None, None); }
    }
}
pub fn guc(g: Guc) {
    if sinamada() || yinelendi(&format!("{g:?}")) { return }
    ayri(&format!("{g:?}"), move || unsafe {
        kapatma_yetkisi();
        let r = match guc_bayragi(g) {
            Some(b) => ExitWindowsEx(b, SHTDN_REASON_FLAG_PLANNED).or_else(|h| if guc_yedegi(b) != b { ExitWindowsEx(guc_yedegi(b), SHTDN_REASON_FLAG_PLANNED) } else { Err(h) }),
            None if g == Guc::Kilitle => LockWorkStation(),
            None => if SetSuspendState(0, 0, 0) != 0 { Ok(()) } else { Err(Error::from_thread()) },
        };
        if let Err(e) = &r { ayar::kaydet_satir("hata.txt", &format!("güç işlemi yapılamadı ({g:?}): {:08X}", e.code().0)) }
        r.is_ok()
    }, |_| {})
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{dongu, sinama_baslat};
    #[test] fn yontemler() {
        assert_eq!([yontem("wbd:kilit"), yontem("wbd:tekrar"), yontem("wbd:ekran"), yontem("wbd:hesap"), yontem("wbd:dosya")], [Yontem::Kilitle, Yontem::Tekrar, Yontem::Arac(Arac::Yakala), Yontem::Arac(Arac::Hesap), Yontem::Arac(Arac::Dosyalar(None))]);
        for y in ["wbd:klasor:1", "wbd:yok", "", "  "] { assert_eq!(yontem(y), Yontem::Yok) }
        let k = |y: &str| match yontem(y) { Yontem::Kabuk(d, p) => (d, p), y => panic!("{y:?}") };
        assert_eq!(k("wbd:gece").0, "ms-settings:nightlight"); assert_eq!(k("wbd:ayar").0, "ms-settings:");
        assert!(Path::new(&k("wbd:yansit").0).is_absolute());
        assert_eq!(k(r"C:\Şu yer\a.lnk"), (r"C:\Şu yer\a.lnk".into(), String::new()));
        assert_eq!(yontem(r"shell:AppsFolder\Ornek_abc!App"), Yontem::Uygulama("Ornek_abc!App".into()));
        for y in [r"shell:AppsFolder\{6D809377-6AF0-444B-8957-A3773F02200E}\a!b\x.exe", r"shell:AppsFolder\Chrome", "shell:Downloads", "SHELL:RecycleBinFolder"] { let (d, p) = k(y); assert!(d.to_lowercase().ends_with(r"\explorer.exe") && Path::new(&d).exists()); assert_eq!(p, y) }
        assert_eq!(k("şşş").0, "şşş", "çok baytlı kısa yolda dilimleme çökmez"); assert_eq!(k("shellş").0, "shellş");
        // elle yazılmış parametreli satır yalnız tırnaklıyken bölünür: tırnaksız yol bölünseydi adı ".exe " içeren klasördeki belge başka programı çalıştırırdı
        assert_eq!(k(r#""C:\Şu yer\a.exe" --x "b c""#), (r"C:\Şu yer\a.exe".into(), r#"--x "b c""#.into()));
        assert_eq!(k(r"C:\in\kur.exe yedek\oku.txt"), (r"C:\in\kur.exe yedek\oku.txt".into(), String::new()));
    }
    #[test] fn calisma_klasoru() {
        assert_eq!(klasoru(r"C:\İşler\derle.bat"), r"C:\İşler", "toplu iş dosyası kendi klasöründe çalışır");
        assert_eq!((klasoru(r"C:\a.lnk"), klasoru(r"C:\Şu yer\x.exe"), klasoru(r"\\sunucu\pay\alt\a.cmd")), (r"C:\".into(), r"C:\Şu yer".into(), r"\\sunucu\pay\alt".into()));
        for y in ["shell:Downloads", "ms-settings:", "https://ornek.com/a/b", "mailto:a@b", r"C:\", "notepad.exe", "şş", ""] { assert_eq!(klasoru(y), "", "{y}") }
    }
    #[test] fn araclar() {
        let y = |a: Arac| arac_komutu(&a).iter().map(|s| s.to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!((y(Arac::Dosyalar(Some(r"C:\Şu klasör".into()))), y(Arac::Dosyalar(None)), y(Arac::Hesap), y(Arac::Yakala)), (vec!["--dosya".into(), r"C:\Şu klasör".into()], vec!["--dosya".into()], vec!["--hesap".into()], vec!["--yakala".into()]));
    }
    #[test] fn cift_tik() {
        let (mut s, t) = (None, Instant::now()); let ms = Duration::from_millis;
        assert!(!yinelenen(&mut s, "a", t)); assert!(yinelenen(&mut s, "a", t + ms(400))); assert!(!yinelenen(&mut s, "a", t + ms(600)), "ilk tıktan sayılır");
        assert!(!yinelenen(&mut s, "b", t + ms(700))); assert!(!yinelenen(&mut s, "a", t + ms(800)));
    }
    #[test] fn son_komut() {
        sinama_baslat();
        assert!(ayar::yaz(SON_DOSYA, "\u{feff}liman:hesap\r\n")); assert_eq!(son_oku_esz(), "wbd:hesap");
        son_yaz_esz(r"C:\a.lnk"); assert_eq!(ayar::oku(SON_DOSYA).as_deref(), Some(r"C:\a.lnk"));
        let an = || std::fs::metadata(ayar::yol(SON_DOSYA)).unwrap().modified().unwrap();
        let once = an(); std::thread::sleep(Duration::from_millis(30)); son_yaz_esz(r"C:\a.lnk"); assert_eq!(an(), once, "değişmediyse yazılmaz");
        // Dosyalar ayrı süreçtir: onun açtığını kabuk da "son komut" bilir, eskisini üstüne yazmaz
        assert!(ayar::yaz(SON_DOSYA, r"C:\b.txt")); assert_eq!(son_oku_esz(), r"C:\b.txt");
        son_yaz_esz(r"C:\a.lnk"); assert_eq!(ayar::oku(SON_DOSYA).as_deref(), Some(r"C:\a.lnk"));
        let _ = std::fs::remove_file(ayar::yol(SON_DOSYA)); assert_eq!(son_oku_esz(), "");
    }
    #[test] fn sinamada_acilmaz() { sinama_baslat(); let (tx, rx) = mpsc::channel(); ac(r"C:\Windows\System32\olmayan.exe", move |t| tx.send(t).unwrap()); assert!(dongu::bekle(10_000, || rx.try_recv() == Ok(true))); guc(Guc::Kapat); arac(Arac::Hesap); yonetici("x"); }
    #[test] fn ayri_isler() {
        sinama_baslat();
        let (tx, rx) = mpsc::channel(); let t2 = tx.clone();
        ayri("a", || panic!("bilerek"), move |t| t2.send(t).unwrap()); let mut l = vec![]; assert!(dongu::bekle(10_000, || { l.extend(rx.try_iter()); l.len() == 1 })); assert_eq!(l, [false]);
        ayri("a", || true, move |t| tx.send(t).unwrap()); assert!(dongu::bekle(10_000, || rx.try_recv() == Ok(true)));
    }
    #[test] fn takili_acilis_yinelenmez() {
        sinama_baslat();
        let (tx, rx) = mpsc::channel::<()>(); let (s, sr) = mpsc::channel(); let (a, b) = (s.clone(), s);
        ayri("kopuk yol", move || rx.recv().is_ok(), move |t| a.send(("ilk", t)).unwrap());
        // aynı yol daha açılıyorken yeni iş parçacığı harcanmaz; başka yol etkilenmez
        let c = b.clone(); ayri("kopuk yol", || panic!("ikinci kez açıldı"), move |t| b.send(("ikinci", t)).unwrap());
        let mut l = vec![]; assert!(dongu::bekle(10_000, || { l.extend(sr.try_iter()); l.len() == 1 })); assert_eq!(l, [("ikinci", true)]);
        ayri("öbür", || true, move |t| c.send(("öbür", t)).unwrap()); assert!(dongu::bekle(10_000, || { l.extend(sr.try_iter()); l.len() == 2 })); assert_eq!(l[1], ("öbür", true));
        tx.send(()).unwrap(); assert!(dongu::bekle(10_000, || { l.extend(sr.try_iter()); l.len() == 3 })); assert_eq!(l[2], ("ilk", true));
    }
    #[test] fn kabuk_yanitlari() {
        let dene = |yonetici: bool, y: &[WIN32_ERROR]| { let (mut i, mut l) = (0, vec![]); let r = kabuk_dene(yonetici, |f| { l.push(if f.is_null() { String::new() } else { unsafe { f.to_string().unwrap() } }); i += 1; y[i - 1].ok() }); (r, l.join(",")) };
        assert_eq!(dene(false, &[ERROR_SUCCESS]), (true, "".into())); assert_eq!(dene(false, &[ERROR_FILE_NOT_FOUND]), (false, "".into()));
        assert_eq!(dene(true, &[ERROR_CANCELLED]), (true, "runas".into()), "izin sorusuna Hayır demek hata değildir");
        assert_eq!(dene(false, &[ERROR_CANCELLED]), (true, "".into()));
        // bu türü açan program yok: Gezgin gibi "neyle açılsın" sorulur
        assert_eq!(dene(false, &[ERROR_NO_ASSOCIATION, ERROR_SUCCESS]), (true, ",openas".into())); assert_eq!(dene(false, &[ERROR_NO_ASSOCIATION, ERROR_CANCELLED]), (true, ",openas".into()));
        assert_eq!(dene(true, &[ERROR_NO_ASSOCIATION]), (false, "runas".into()));
    }
    #[test] fn guc_zorlamaz() {
        for g in [Guc::Kapat, Guc::Yeniden, Guc::OturumKapat] { let b = guc_bayragi(g).unwrap(); assert_eq!(b.0 & (EWX_FORCE.0 | EWX_FORCEIFHUNG.0), 0) }
        // hızlı başlatma / ARSO kapalıysa ya da desteklenmiyorsa düz haliyle yeniden denenir: "Kapat" işlevsiz kalmaz
        assert_eq!([Guc::Kapat, Guc::Yeniden, Guc::OturumKapat].map(|g| guc_yedegi(guc_bayragi(g).unwrap())), [EWX_POWEROFF, EWX_REBOOT, EWX_LOGOFF]);
        assert!(guc_bayragi(Guc::Uyku).is_none() && guc_bayragi(Guc::Kilitle).is_none());
    }
}
