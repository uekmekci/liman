//! Pencere geçişleri: öne getirme, küçültme, kapatma. Başka programın yanıtını bekleyebilen her şey tek bir iş parçacığında; yalnız en yeni istek yürür.
//!
//! Sıra bozulmaz: küçültülmüş pencereye TEK bir geri açma isteği gider, pencere yerine gelene kadar başka hiçbir şey yapılmaz.
//! (İkinci istek geç kalan ilkiyle çakışıp kaplanmış pencereyi küçük açıyordu.)
use super::ortak::*;
use crate::cekirdek::kilit;
use std::{collections::VecDeque, sync::{Condvar, Mutex, atomic::{AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ne { One, Kucult, Kapat }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Istek { pub ne: Ne, pub h: isize, pub pid: u32 }

/// Pencerelere dokunan bütün çağrılar; sınamada sahtesi geçer.
pub trait Os {
    /// Pencere hâlâ aynı programın ve görünür mü.
    fn gecerli(&self, h: isize, pid: u32) -> bool;
    /// Donmuş pencerenin yerinde Windows'un koyduğu kopya duruyorsa istek ona gider.
    fn hayalet(&self, i: Istek) -> Istek;
    fn kucuk(&self, h: isize) -> bool;
    /// Açılmış ve ekrandaki yerine gelmiş.
    fn yerinde(&self, h: isize) -> bool;
    fn etkin(&self, h: isize) -> bool;
    fn takili(&self, h: isize) -> bool;
    fn kapli_idi(&self, h: isize) -> bool;
    fn kapli_ac(&mut self, h: isize) -> bool;
    fn ac_beklemeden(&mut self, h: isize, kapli: bool);
    /// Alt+Tab'ın yaptığı: açar ve öne alır.
    fn gecir(&mut self, h: isize);
    fn one_al(&mut self, h: isize);
    /// Asıl öne gelecek pencere (açık iletişim kutusu varsa o).
    fn hedef(&self, h: isize) -> isize;
    fn onde(&self, h: isize) -> bool;
    /// Başlat ya da Arama açık: Windows o sürerken kimseyi öne almaz.
    fn baslat_acik(&self) -> bool;
    fn baslati_kapat(&mut self);
    fn disarida(&self, h: isize) -> bool;
    fn iceri_al(&mut self, h: isize);
    fn kucultulur(&self, h: isize) -> bool;
    fn kucult_iste(&mut self, h: isize);
    fn kucult_beklemeden(&mut self, h: isize);
    fn kapat_iste(&mut self, h: isize);
    fn kapat_kesin(&mut self, h: isize);
    fn uyu(&mut self, ms: u32);
    /// Arkadan daha yeni bir geçiş isteği geldi.
    fn yenisi_var(&self) -> bool;
    /// Son klavye / fare girdisinin anı.
    fn girdi(&self) -> u32;
    /// Bu pencereye az önce geri açma isteği gitti; yanıtı bekleniyor.
    fn aciliyor(&self, h: isize) -> bool;
    /// 0: bekleyen yok.
    fn acma_gitti(&mut self, h: isize);
    /// Program şu an ileti işliyor mu (en çok `ms` bekler).
    fn canli(&self, h: isize, ms: u32) -> bool;
}
/// Koşul sağlanana kadar bekler; süre dolunca, yeni istek gelince ya da program takılıysa false.
fn bekle<O: Os>(o: &mut O, h: isize, en_cok: u32, ara: u32, kosul: impl Fn(&O) -> bool) -> bool {
    let mut t = 0;
    loop {
        if kosul(o) { return true }
        if t >= en_cok || o.yenisi_var() || t > 0 && o.takili(h) { return false }
        o.uyu(ara);
        t += ara;
    }
}
pub fn yurut(o: &mut impl Os, i: Istek) {
    let i = o.hayalet(i);
    let h = i.h;
    if !o.gecerli(h, i.pid) { return }
    match i.ne { Ne::One => one_getir(o, h), Ne::Kucult => kucult(o, h), Ne::Kapat => kapat(o, h) }
}
fn one_getir(o: &mut impl Os, h: isize) {
    let baslat = o.baslat_acik();
    if baslat { o.baslati_kapat(); bekle(o, h, 600, 15, |o| !o.baslat_acik()); }
    if o.kucuk(h) {
        if !o.aciliyor(h) {
            let kapli = o.kapli_idi(h);
            if !o.etkin(h) || o.takili(h) { o.ac_beklemeden(h, kapli) }
            else if !(kapli && o.kapli_ac(h)) { o.gecir(h) }
            o.acma_gitti(h);
        }
        if !bekle(o, h, 2000, 50, |o| o.yerinde(h)) { return }
        o.acma_gitti(0); // yerine geldi: sonradan yeniden küçültülürse yeni istek gider
    }
    if o.disarida(h) { o.iceri_al(h) }
    let t = o.hedef(h);
    if !o.onde(t) {
        o.one_al(t);
        if !bekle(o, h, 120, 15, |o| o.onde(t)) && !o.yenisi_var() { o.gecir(t) }
    }
    if baslat {
        // Başlat kapanırken Windows önceki tam ekran programı öne alabiliyor; kullanıcı bir şeye dokunmadıysa bir kez daha
        let g = o.girdi();
        o.uyu(300);
        if !o.yenisi_var() && o.girdi() == g && !o.onde(t) { o.one_al(t) }
    }
}
fn kucult(o: &mut impl Os, h: isize) {
    if !o.kucultulur(h) || !o.etkin(h) || o.kucuk(h) { return }
    if !o.takili(h) { o.kucult_iste(h) }
    // kendi çerçevesini çizen bazı pencereler komutu duymaz; bildirim alanına inen ise kendini gizlemiştir, geri çıkarılmaz
    if o.gecerli(h, 0) && !o.kucuk(h) { o.kucult_beklemeden(h) }
}
fn kapat(o: &mut impl Os, h: isize) {
    // "Kaydedilsin mi?" açıkken ikinci kez kapatma isteme: soruyu öne getir
    if !o.etkin(h) { return one_getir(o, h) }
    o.kapat_iste(h);
    // meşgul program isteği daha görmedi: ikincisi, işi bitince açacağı "Kaydedilsin mi?" sorusunun üstüne düşerdi
    if !o.canli(h, 240) { return }
    o.uyu(240);
    if o.gecerli(h, 0) && o.etkin(h) && o.hedef(h) == h && !o.takili(h) { o.kapat_kesin(h) }
}

// ---------- gerçek Windows
struct Win { is_no: u64, acilan: Option<(isize, Instant)> }
fn w(h: isize) -> HWND { HWND(h as _) }
fn kok(h: HWND) -> HWND { unsafe { GetAncestor(h, GA_ROOTOWNER) } }
impl Os for Win {
    fn gecerli(&self, h: isize, pid: u32) -> bool { unsafe { IsWindow(Some(w(h))).as_bool() && IsWindowVisible(w(h)).as_bool() && (pid == 0 || pencere_pid(w(h)) == pid) } }
    fn hayalet(&self, i: Istek) -> Istek { match hayaleti(w(i.h)) { Some(g) if pencere_pid(w(i.h)) == i.pid => Istek { h: g.0 as isize, pid: pencere_pid(g), ..i }, _ => i } }
    fn kucuk(&self, h: isize) -> bool { unsafe { IsIconic(w(h)).as_bool() } }
    fn yerinde(&self, h: isize) -> bool { let mut r = RECT::default(); unsafe { !IsIconic(w(h)).as_bool() && GetWindowRect(w(h), &mut r).is_ok() && r.left > -32000 } }
    fn etkin(&self, h: isize) -> bool { unsafe { IsWindowEnabled(w(h)).as_bool() } }
    fn takili(&self, h: isize) -> bool { unsafe { IsHungAppWindow(w(h)).as_bool() || sinif(w(h)) == "Ghost" } }
    fn kapli_idi(&self, h: isize) -> bool { let mut y = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; unsafe { GetWindowPlacement(w(h), &mut y).is_ok() && y.flags.contains(WPF_RESTORETOMAXIMIZED) } }
    fn kapli_ac(&mut self, h: isize) -> bool {
        let mut y = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe {
            if GetWindowPlacement(w(h), &mut y).is_err() { return false }
            y.showCmd = SW_SHOWMAXIMIZED.0 as u32;
            y.flags |= WPF_ASYNCWINDOWPLACEMENT;
            SetWindowPlacement(w(h), &y).is_ok()
        }
    }
    fn ac_beklemeden(&mut self, h: isize, kapli: bool) { unsafe { let _ = ShowWindowAsync(w(h), if kapli { SW_SHOWMAXIMIZED } else { SW_RESTORE }); } }
    fn gecir(&mut self, h: isize) { unsafe { SwitchToThisWindow(w(h), true) } }
    fn one_al(&mut self, h: isize) { unsafe { let _ = SetForegroundWindow(w(h)); } }
    fn hedef(&self, h: isize) -> isize {
        unsafe {
            let t = if IsWindowEnabled(w(h)).as_bool() { GetLastActivePopup(w(h)) } else { GetWindow(w(h), GW_ENABLEDPOPUP).unwrap_or_default() };
            if !t.is_invalid() && IsWindowVisible(t).as_bool() && IsWindowEnabled(t).as_bool() { t.0 as isize } else { h }
        }
    }
    fn onde(&self, h: isize) -> bool { let f = unsafe { GetForegroundWindow() }; f == w(h) || !f.is_invalid() && kok(f) == w(h) }
    fn baslat_acik(&self) -> bool {
        let f = unsafe { GetForegroundWindow() };
        !f.is_invalid() && sinif(f) == "Windows.UI.Core.CoreWindow" && { let e = exe(pencere_pid(f)).to_lowercase(); ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "searchui.exe", "shellexperiencehost.exe"].contains(&dosya_adi(&e)) }
    }
    fn baslati_kapat(&mut self) {
        let t = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: f, ..Default::default() } } };
        unsafe { SendInput(&[t(KEYBD_EVENT_FLAGS(0)), t(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32); }
    }
    fn disarida(&self, h: isize) -> bool { let mut r = RECT::default(); unsafe { GetWindowRect(w(h), &mut r).is_ok() && MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() } }
    fn iceri_al(&mut self, h: isize) {
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        unsafe {
            if GetWindowRect(w(h), &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(w(h), MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return }
            let (x, y, en, boy) = iceri((r.left, r.top, r.right, r.bottom), (m.rcWork.left, m.rcWork.top, m.rcWork.right, m.rcWork.bottom));
            let _ = SetWindowPos(w(h), None, x, y, en, boy, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
    fn kucultulur(&self, h: isize) -> bool { unsafe { GetWindowLongPtrW(w(h), GWL_STYLE) as u32 & WS_MINIMIZEBOX.0 != 0 } }
    fn kucult_iste(&mut self, h: isize) { unsafe { SendMessageTimeoutW(w(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0), SMTO_ABORTIFHUNG, 500, None); } }
    fn kucult_beklemeden(&mut self, h: isize) { unsafe { let _ = ShowWindowAsync(w(h), SW_MINIMIZE); } }
    fn kapat_iste(&mut self, h: isize) { unsafe { let _ = PostMessageW(Some(w(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); } }
    fn kapat_kesin(&mut self, h: isize) { unsafe { let _ = PostMessageW(Some(w(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    fn uyu(&mut self, ms: u32) { std::thread::sleep(Duration::from_millis(ms as u64)) }
    fn yenisi_var(&self) -> bool { NO.load(SeqCst) != self.is_no }
    fn aciliyor(&self, h: isize) -> bool { self.acilan.is_some_and(|a| a.0 == h && a.1.elapsed() < Duration::from_secs(2)) }
    fn acma_gitti(&mut self, h: isize) { self.acilan = Some((h, Instant::now())) }
    fn canli(&self, h: isize, ms: u32) -> bool { unsafe { SendMessageTimeoutW(w(h), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ms, None).0 != 0 } }
    fn girdi(&self) -> u32 { let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; unsafe { let _ = GetLastInputInfo(&mut l); } l.dwTime }
}
/// Ekranların dışında kalmış pencerenin yeni yeri (x, y, en, boy): alana sığdır, ortala.
fn iceri(r: super::kural::Dikd, a: super::kural::Dikd) -> (i32, i32, i32, i32) {
    let (en, boy) = ((r.2 - r.0).min(a.2 - a.0).max(1), (r.3 - r.1).min(a.3 - a.1).max(1));
    (a.0 + (a.2 - a.0 - en) / 2, a.1 + (a.3 - a.1 - boy) / 2, en, boy)
}

// ---------- iş parçacığı
struct Sira { l: VecDeque<Istek>, nesil: u32, bas: Option<Instant> }
static SIRA: Mutex<Sira> = Mutex::new(Sira { l: VecDeque::new(), nesil: 0, bas: None });
static ZIL: Condvar = Condvar::new();
/// Son geçiş isteğinin numarası: süren geçiş bununla eskidiğini anlar.
static NO: AtomicU64 = AtomicU64::new(0);

/// Yalnız en yeni geçiş kalır; kapatmalar atlanmaz.
fn sirala(l: &mut VecDeque<Istek>, i: Istek) { if i.ne == Ne::Kapat { if !l.contains(&i) { l.push_back(i) } } else { l.retain(|x| x.ne == Ne::Kapat); l.push_back(i) } }
pub fn iste(i: Istek) {
    if crate::cekirdek::sinamada() || i.h == 0 || i.pid == 0 { return } // süreci bilinmeyen pencere kapanmıştır; numarası başkasında olabilir
    let mut s = kilit(&SIRA);
    if i.ne != Ne::Kapat { NO.fetch_add(1, SeqCst); }
    sirala(&mut s.l, i);
    // iş parçacığı bir programın içinde 5 sn'dir takılıysa geride bırak, yenisiyle sür
    let takildi = s.bas.is_some_and(|b| b.elapsed() > Duration::from_secs(5));
    if s.nesil == 0 || takildi && s.nesil < 4 {
        s.nesil += 1;
        s.bas = None;
        let n = s.nesil;
        // iş parçacığı açmak yüklü bilgisayarda 100 ms'yi bulabiliyor: tıklanan arayüzde değil, işçide
        crate::cekirdek::is(move || { let _ = std::thread::Builder::new().name("gecis".into()).stack_size(1 << 18).spawn(move || { crate::cekirdek::dongu::arka_oncelik(); dongu(n) }); });
    }
    ZIL.notify_all();
}
fn dongu(nesil: u32) {
    let mut w = Win { is_no: 0, acilan: None };
    loop {
        let i = {
            let mut s = kilit(&SIRA);
            loop {
                if s.nesil != nesil { return }
                // numara kilit altında okunur: araya giren yeni istek gözden kaçmasın
                if let Some(i) = s.l.pop_front() { s.bas = Some(Instant::now()); w.is_no = NO.load(SeqCst); break i }
                s = ZIL.wait(s).unwrap_or_else(|z| z.into_inner());
            }
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| yurut(&mut w, i)));
        let mut s = kilit(&SIRA);
        if s.nesil != nesil { return }
        s.bas = None;
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use std::cell::RefCell;
    /// Sahte pencere: `acilma` ms sonra geri açılır, `one_ms` sonra öne gelir.
    #[derive(Default)]
    struct Sahte { mesgul: bool, aciliyor: bool, kucuk: bool, kapli: bool, pasif: bool, takili: bool, yetki_yok: bool, acilma: Option<u32>, an: u32, acilis: Option<u32>, onde: bool, one_direnir: bool, kutu: bool, yeni_an: Option<u32>, baslat: bool, dis: bool, kapanmaz: bool, kapandi: bool, tepsiye: bool, donuk: bool, girdi: u32, l: RefCell<Vec<&'static str>> }
    impl Sahte { fn y(&self, s: &'static str) { self.l.borrow_mut().push(s) } fn acacak(&mut self) { self.acilis = self.acilma.map(|m| self.an + m) } fn log(&self) -> Vec<&'static str> { self.l.borrow().clone() } }
    impl Os for Sahte {
        fn gecerli(&self, h: isize, pid: u32) -> bool { if self.donuk { return h == 3 && [0, 9].contains(&pid) } !self.kapandi && h == 1 && (pid == 0 || pid == 7) }
        fn hayalet(&self, i: Istek) -> Istek { if self.donuk && i.h == 1 && i.pid == 7 { Istek { h: 3, pid: 9, ..i } } else { i } }
        fn kucuk(&self, _: isize) -> bool { self.kucuk && self.acilis.is_none_or(|a| self.an < a) }
        fn yerinde(&self, h: isize) -> bool { !self.kucuk(h) }
        fn etkin(&self, _: isize) -> bool { !self.pasif }
        fn takili(&self, _: isize) -> bool { self.takili }
        fn kapli_idi(&self, _: isize) -> bool { self.kapli }
        fn kapli_ac(&mut self, _: isize) -> bool { if self.yetki_yok { return false } self.y("kapla"); self.acacak(); true }
        fn ac_beklemeden(&mut self, _: isize, k: bool) { self.y(if k { "kapla?" } else { "ac?" }); self.acacak() }
        fn gecir(&mut self, h: isize) { self.y("gecir"); if self.kucuk(h) { self.acacak() } self.onde = true }
        fn one_al(&mut self, h: isize) { self.y(if h == 2 { "one kutu" } else { "one" }); if !self.one_direnir { self.onde = true } }
        fn hedef(&self, h: isize) -> isize { if self.kutu { 2 } else { h } }
        fn onde(&self, _: isize) -> bool { self.onde }
        fn baslat_acik(&self) -> bool { self.baslat }
        fn baslati_kapat(&mut self) { self.y("esc"); self.baslat = false }
        fn disarida(&self, _: isize) -> bool { self.dis }
        fn iceri_al(&mut self, _: isize) { self.y("iceri") }
        fn kucultulur(&self, _: isize) -> bool { !self.yetki_yok }
        fn kucult_iste(&mut self, _: isize) { self.y("kucult"); self.kucuk = !self.one_direnir; self.kapandi = self.tepsiye }
        fn kucult_beklemeden(&mut self, _: isize) { self.y("kucult?") }
        fn kapat_iste(&mut self, _: isize) { self.y("kapat"); self.kapandi = !self.kapanmaz }
        fn kapat_kesin(&mut self, _: isize) { self.y("kapat!") }
        fn uyu(&mut self, ms: u32) { self.an += ms }
        fn yenisi_var(&self) -> bool { self.yeni_an.is_some_and(|y| self.an >= y) }
        fn girdi(&self) -> u32 { self.girdi }
        fn aciliyor(&self, _: isize) -> bool { self.aciliyor }
        fn acma_gitti(&mut self, h: isize) { self.aciliyor = h != 0 }
        fn canli(&self, _: isize, _: u32) -> bool { !self.mesgul }
    }
    fn dene(ne: Ne, mut s: Sahte) -> (Vec<&'static str>, u32) { yurut(&mut s, Istek { ne, h: 1, pid: 7 }); (s.log(), s.an) }
    #[test] fn one_getirme() {
        assert_eq!(dene(Ne::One, Sahte::default()).0, ["one"]);
        assert!(dene(Ne::One, Sahte { onde: true, ..Default::default() }).0.is_empty());
        assert_eq!(dene(Ne::One, Sahte { one_direnir: true, ..Default::default() }).0, ["one", "gecir"]);
        assert_eq!(dene(Ne::One, Sahte { kutu: true, ..Default::default() }).0, ["one kutu"], "açık iletişim kutusu öne gelir");
        assert_eq!(dene(Ne::One, Sahte { dis: true, ..Default::default() }).0, ["iceri", "one"]);
        let mut s = Sahte::default(); yurut(&mut s, Istek { ne: Ne::One, h: 1, pid: 8 }); assert!(s.log().is_empty(), "numara başka programa geçmiş");
    }
    #[test] fn geri_acma_bir_kez() {
        assert_eq!(dene(Ne::One, Sahte { kucuk: true, acilma: Some(0), ..Default::default() }).0, ["gecir"]);
        assert_eq!(dene(Ne::One, Sahte { kucuk: true, kapli: true, acilma: Some(700), ..Default::default() }).0, ["kapla", "one"], "yavaş pencere: bir istek, sonra sabır");
        assert_eq!(dene(Ne::One, Sahte { kucuk: true, kapli: true, yetki_yok: true, acilma: Some(100), ..Default::default() }).0, ["gecir"], "yönetici penceresi");
        assert_eq!(dene(Ne::One, Sahte { kucuk: true, pasif: true, acilma: Some(100), ..Default::default() }).0, ["ac?", "one"]);
        let (l, t) = dene(Ne::One, Sahte { kucuk: true, ..Default::default() }); assert_eq!((l, t), (vec!["gecir"], 2000));
        let (l, t) = dene(Ne::One, Sahte { kucuk: true, takili: true, kapli: true, ..Default::default() }); assert_eq!(l, ["kapla?"]); assert!(t <= 50, "takılı programda beklenmez");
        let (l, t) = dene(Ne::One, Sahte { kucuk: true, yeni_an: Some(200), ..Default::default() }); assert_eq!((l, t), (vec!["gecir"], 200));
        // sabırsız ikinci tık: ilk geri açma isteği yoldayken yenisi gönderilmez, yalnız beklenir
        let mut s = Sahte { kucuk: true, acilma: Some(700), yeni_an: Some(200), ..Default::default() }; let i = Istek { ne: Ne::One, h: 1, pid: 7 };
        yurut(&mut s, i); s.yeni_an = None; yurut(&mut s, i); assert_eq!(s.log(), ["gecir"]); assert!(s.an >= 700);
        s.acilis = None; yurut(&mut s, i); assert_eq!(s.log(), ["gecir", "gecir"], "açıldıktan sonra yeniden küçültülen pencere yeniden açılır");
    }
    #[test] fn baslat_acikken() {
        assert_eq!(dene(Ne::One, Sahte { baslat: true, ..Default::default() }).0, ["esc", "one"]);
        assert_eq!(dene(Ne::One, Sahte { baslat: true, one_direnir: true, ..Default::default() }).0, ["esc", "one", "gecir"]);
    }
    #[test] fn kucultme_kapatma() {
        assert_eq!(dene(Ne::Kucult, Sahte::default()).0, ["kucult"]);
        assert_eq!(dene(Ne::Kucult, Sahte { one_direnir: true, ..Default::default() }).0, ["kucult", "kucult?"]);
        assert_eq!(dene(Ne::Kucult, Sahte { one_direnir: true, tepsiye: true, ..Default::default() }).0, ["kucult"], "bildirim alanına inen pencere geri çıkarılmaz");
        assert_eq!(dene(Ne::Kucult, Sahte { takili: true, ..Default::default() }).0, ["kucult?"]);
        for s in [Sahte { pasif: true, ..Default::default() }, Sahte { yetki_yok: true, ..Default::default() }, Sahte { kucuk: true, ..Default::default() }] { assert!(dene(Ne::Kucult, s).0.is_empty()) }
        assert_eq!(dene(Ne::Kapat, Sahte::default()).0, ["kapat"]);
        assert_eq!(dene(Ne::Kapat, Sahte { kapanmaz: true, ..Default::default() }).0, ["kapat", "kapat!"]);
        assert_eq!(dene(Ne::Kapat, Sahte { kapanmaz: true, kutu: true, ..Default::default() }).0, ["kapat"], "soru açıldı");
        assert_eq!(dene(Ne::Kapat, Sahte { kapanmaz: true, mesgul: true, ..Default::default() }).0, ["kapat"], "meşgul program ilk isteği daha görmedi: ikincisi gitmez");
        assert_eq!(dene(Ne::Kapat, Sahte { pasif: true, kutu: true, ..Default::default() }).0, ["one kutu"]);
    }
    #[test] fn donuk_program() {
        // yanıt vermeyen pencerenin aslı gizlidir, ekranda Windows'un kopyası durur: istek ona gider
        let d = || Sahte { donuk: true, takili: true, kapanmaz: true, ..Default::default() };
        assert_eq!(dene(Ne::One, d()).0, ["one"]); assert_eq!(dene(Ne::Kucult, d()).0, ["kucult?"]); assert_eq!(dene(Ne::Kapat, d()).0, ["kapat"], "\"yanıt vermiyor\" sorusu bir kez çıkar");
    }
    #[test] fn siradakiler() {
        let i = |ne, h| Istek { ne, h, pid: 1 };
        let mut l = VecDeque::new();
        for x in [i(Ne::One, 1), i(Ne::Kapat, 2), i(Ne::One, 3), i(Ne::Kapat, 2), i(Ne::Kapat, 4), i(Ne::Kucult, 5)] { sirala(&mut l, x) }
        assert_eq!(l, [i(Ne::Kapat, 2), i(Ne::Kapat, 4), i(Ne::Kucult, 5)]);
        assert_eq!(iceri((-31000, -31000, -30200, -30400), (0, 0, 1920, 1040)), (560, 220, 800, 600));
        assert_eq!(iceri((5000, 0, 9000, 3000), (0, 0, 1920, 1040)), (0, 0, 1920, 1040));
    }
}
