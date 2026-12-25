//! Pencere: Win32 penceresi + görünüm. Yüzeyi (DirectComposition) çizici iş parçacığındadır.
//!
//! Pencere yordamı hiçbir uygulama kodu çalıştırmaz; iletileri olay kuyruğuna yazar, `dongu::isle` sırayla işler. Böylece iç içe
//! ileti (SetWindowPos → WM_SIZE gibi) ödünç alınmış durumu bozamaz.
//!
//! Kare: görünüm burada çalışır ve komutlarını kaydeder (`ciz_kare`), kayıt çiziciye gider, bitince `bitti` çağrılır. Arayüz çizimi
//! beklemez; pencere ilk karesi ekrana verilince görünür, boyutu yeni boyutun karesi verilince değişir.
use super::{ayar, aygit::*, ciz::*, cizici::{self, Hareket, Kare}, dongu::{self, *}, girdi::*, tur::*};
use std::{any::Any, cell::{Cell, RefCell}, collections::{HashMap, HashSet, VecDeque}, marker::PhantomData, panic::{AssertUnwindSafe, catch_unwind}, rc::Rc, sync::atomic::{AtomicIsize, Ordering::Relaxed}, time::Duration};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Dxgi::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tur {
    /// Üstte, etkinleşmeyen (bar, ipucu, çalan parça, pencere önizlemesi).
    Katman,
    /// Üstte, klavye alan (başlatıcı, denetim merkezi, menü).
    Panel,
    /// Masaüstünde, diğer pencerelerin altında (saat, hava).
    Masaustu,
    /// Sıradan uygulama penceresi: kendi başlık çubuğumuz.
    Normal,
}

/// Pencere açma seçenekleri. Ölçüler DIP.
#[derive(Clone, Debug)]
pub struct Ayar { pub tur: Tur, pub baslik: String, pub en: f32, pub boy: f32, pub en_az: (f32, f32), pub boyutlanir: bool, /** Sol üst köşe (piksel); yoksa ortalanır. */ pub yer: Option<(i32, i32)>, /** Bütün tıklamalar arkadaki pencereye geçer. */ pub gecirgen: bool }
impl Ayar {
    pub fn yeni(tur: Tur, baslik: &str, en: f32, boy: f32) -> Ayar { Ayar { tur, baslik: baslik.into(), en, boy, en_az: (en.min(320.0), boy.min(200.0)), boyutlanir: tur == Tur::Normal, yer: None, gecirgen: false } }
}

#[derive(Clone, Debug)]
pub enum Olay {
    FareGit { x: f32, y: f32 }, FareCikti,
    Bas { d: Dugme, x: f32, y: f32, adet: u8 }, Birak { d: Dugme, x: f32, y: f32 },
    Teker { x: f32, y: f32, dikey: f32, yatay: f32, ctrl: bool },
    /// Sanal tuş kodu. Metin kutusu odaktayken yazıya ait tuşlar buraya gelmez.
    Tus { tus: u16, ctrl: bool, shift: bool, alt: bool, tekrar: bool }, TusBirak { tus: u16 },
    Yazi(char),
    Odak(bool), Etkin(bool), Boyut, Tasindi, Kapat, Zaman(u32),
    Sistem(SistemOlay),
    /// `dinle` ile istenen ham ileti.
    Ileti { m: u32 },
    /// Çekirdeğin kendi zamanlayıcısı (görünüme gelmez).
    IcZaman(usize),
}

/// Bir pencerenin içeriği. `ciz` her karede çağrılır: hem çizer hem etkileşimi okur.
pub trait Gorunum: Any {
    fn ciz(&mut self, c: &mut Ciz);
    /// true: olay işlendi, varsayılan davranış uygulanmasın.
    fn olay(&mut self, _o: &Olay, _p: &Pencere) -> bool { false }
}

pub(super) struct Ic {
    h: isize,
    pub tur: Tur,
    kagit: bool,
    olcek: Cell<f32>, w: Cell<i32>, hh: Cell<i32>,
    kirli: Cell<bool>, pub(super) surer: Cell<bool>, gorunur: Cell<bool>, boyutlaniyor: Cell<bool>,
    en_az: (f32, f32), boyutlanir: bool,
    imlec: Cell<Imlec>,
    /// Çizicideki karenin numarası (0: yok), verilen son numara, çizici meşgulken kaydedilen en yeni kare, son karenin çizim süresi (µs).
    yolda: Cell<u64>, sayac: Cell<u64>, bekleyen: RefCell<Option<Kare>>, son_us: Cell<u64>,
    /// Ekrana çıktı mı; çıkmayı bekliyorsa onu çıkaracak ilk karenin numarası (0: beklemiyor); çıkınca yapılacaklar.
    ekranda: Cell<bool>, ilk: Cell<u64>, gosterilince: RefCell<Vec<Box<dyn FnOnce(&Pencere)>>>,
    /// İlk kareyle başlayacak açılış hareketi; yeni boyutun karesi (numarası sonda) verilince uygulanacak yer; sıradaki karede aygıt denetlensin.
    acilis: Cell<Option<Hareket>>, yer_bekliyor: Cell<Option<(i32, i32, i32, i32, u64)>>, denetle: Cell<bool>,
    girdi: RefCell<Girdi>,
    gorunum: RefCell<Option<Box<dyn Gorunum>>>,
    son_kare: Cell<f64>,
    dinlenen: RefCell<Vec<u32>>,
    izleniyor: Cell<bool>, vekil: Cell<u16>, son_fare: Cell<isize>,
    /// Simge durumunda; son karenin çiziciye verildiği an; `kaybol` sürüyor.
    simge: Cell<bool>, son_sunum: Cell<f64>, kapaniyor: Cell<bool>,
    buyut: Cell<Kutu>,
    bolge_px: RefCell<Vec<(i32, i32, i32, i32, i32)>>,
    yerlesim: Cell<(i32, i32)>,
}
impl Drop for Ic { fn drop(&mut self) { cizici::birak(self.h) } }
/// `WBD_IZ` ortam değişkeni: çizilen her kare iz.txt'ye yazılır ("boştayken ne çiziliyor?" sorusu için).
static IZ: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("WBD_IZ").is_some());
/// Arayüz iş parçacığındaki pencere tutamacı (ucuz kopya).
#[derive(Clone)]
pub struct Pencere(pub(super) Rc<Ic>);

thread_local! {
    static PENCERELER: RefCell<HashMap<isize, Pencere>> = Default::default();
    static OLAYLAR: RefCell<VecDeque<(isize, Olay)>> = Default::default();
    static CIZILIYOR: Cell<bool> = const { Cell::new(false) };
}
// Son kaydedilen karenin istediği uyanma (ms): sınama, boşta duran pencerenin hiç uyanmadığını buradan görür.
#[cfg(test)]
thread_local! { pub(super) static SONRAKI: Cell<Option<u32>> = const { Cell::new(None) }; }
/// Sınama kâğıtlarının numarası: çizici bütün sınama iş parçacıklarına ortaktır, numaralar çakışmasın.
static KAGIT_NO: AtomicIsize = AtomicIsize::new(-1000);

/// Başka iş parçacığından pencerenin görünümüne iş gönderme tutamacı. Pencere kapandıysa iş düşer.
pub struct Posta<V> { h: isize, _v: PhantomData<fn(V)> }
impl<V> Clone for Posta<V> { fn clone(&self) -> Self { *self } }
impl<V> Copy for Posta<V> {}
impl<V: Gorunum> Posta<V> {
    /// `f`, arayüz iş parçacığında görünümle çalışır; ardından pencere yeniden çizilir.
    pub fn gonder(&self, f: impl FnOnce(&mut V, &Pencere) + Send + 'static) { let h = self.h; ui(move || { if let Some(p) = bul(h) { p.ile::<V, _>(f); p.yenile(); } }) }
}

pub(super) fn bul(h: isize) -> Option<Pencere> { PENCERELER.with(|p| p.borrow().get(&h).cloned()) }
/// Açık bütün pencereler (sınama ve genel yenileme için).
pub fn pencereler() -> Vec<Pencere> { PENCERELER.with(|p| p.borrow().values().cloned().collect()) }
/// Görünümü V olan ilk pencere.
pub fn bul_tur<V: Gorunum>() -> Option<Pencere> { pencereler().into_iter().find(|p| p.0.gorunum.try_borrow().is_ok_and(|g| g.as_ref().is_some_and(|g| (g.as_ref() as &dyn Any).is::<V>()))) }
/// Tema değişti gibi: hepsini yeniden çiz.
pub fn hepsini_yenile() { for p in pencereler() { p.yenile() } }
/// Çıkışta: döngü bitti, pencereler yalnız ekrandan kalkar.
pub fn hepsini_sakla() { for p in pencereler() { unsafe { let _ = ShowWindow(p.hwnd(), SW_HIDE); } } }

/// Pencere başka sanal masaüstünden geri geldi: o sırada değişmişse eski görüntüsü kalmasın (Windows bunu iletiyle bildirmez).
fn gorunme_kancasi() {
    use windows::Win32::UI::Accessibility::*;
    extern "system" fn geldi(_: HWINEVENTHOOK, _: u32, h: HWND, nesne: i32, _: i32, _: u32, _: u32) { if nesne == 0 { let h = h.0 as isize; birazdan(move || if let Some(p) = bul(h) { p.yenile() }) } }
    static BIR: std::sync::Once = std::sync::Once::new();
    BIR.call_once(|| unsafe { SetWinEventHook(EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED, None, Some(geldi), std::process::id(), 0, WINEVENT_OUTOFCONTEXT); });
}
/// Yeni pencerenin çerçeveli yeri ve boyutu: çalışma alanından büyük olmaz, başlığı ekranın dışında kalmaz (küçük ekran, yüksek ölçek, artık bağlı olmayan ekran).
fn ekrana_sigdir(yer: Option<(i32, i32)>, (w, h): (i32, i32), e: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (w, h) = (w.min(e.2), h.min(e.3));
    let (x, y) = yer.unwrap_or((e.0 + (e.2 - w) / 2, e.1 + (e.3 - h) / 2));
    (x.clamp(e.0 - 16, e.0 + e.2 - w + 16), y.clamp(e.1, e.1 + e.3 - h), w, h) // 16: kenardaki görünmez çerçeve payı
}
/// Barın şeridi düşülmüş alan: bar hep üstte durur, altında açılan pencerenin en alt satırına basılamazdı.
pub fn barsiz(e: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let mut r = RECT::default();
    let var = unsafe { FindWindowW(sinif(), w!("Win Bar Desktop")).is_ok_and(|h| IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok()) };
    if var { seritsiz(e, (r.left, r.top, r.right, r.bottom)) } else { e }
}
/// Bar penceresi `s` (sol, üst, sağ, alt) `e` alanının hangi kenarındaysa oradan düşülür; başka ekrandaysa alan aynı kalır.
/// Pencerenin iç yandaki üçte biri ışık payıdır: bar orada çizilmez, tıklama arkaya geçer.
fn seritsiz(e: (i32, i32, i32, i32), s: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (sag, alt) = (e.0 + e.2, e.1 + e.3);
    let (sol, ust, sg, al) = (s.0.max(e.0), s.1.max(e.1), s.2.min(sag), s.3.min(alt));
    if sol >= sg || ust >= al { return e }
    let k = (al - ust).min(sg - sol) * 66 / 100;
    if sg - sol >= al - ust { if ust - e.1 > alt - al { (e.0, e.1, e.2, al - k - e.1) } else { (e.0, ust + k, e.2, alt - ust - k) } }
    else if sol - e.0 > sag - sg { (e.0, e.1, sg - k - e.0, e.3) } else { (sol + k, e.1, sag - sol - k, e.3) }
}
fn sinif() -> PCWSTR {
    static BIR: std::sync::Once = std::sync::Once::new();
    let ad = w!("WinBarDesktop.Pencere");
    BIR.call_once(|| unsafe {
        let i: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let simge = |b| LoadImageW(Some(i), PCWSTR(1 as _), IMAGE_ICON, b, b, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(islem), hInstance: i, lpszClassName: ad, hIcon: simge(GetSystemMetrics(SM_CXICON)), hIconSm: simge(GetSystemMetrics(SM_CXSMICON)), ..Default::default() });
    });
    ad
}

impl Pencere {
    /// Pencereyi (gizli olarak) açar; `goster` ile görünür.
    pub fn ac<V: Gorunum>(a: Ayar, v: V) -> Result<Pencere> {
        let kagit = super::sinamada();
        let (h, olcek, w, hh) = if kagit {
            let h = KAGIT_NO.fetch_sub(1, Relaxed) - 1;
            let o = super::sinama_olcek();
            (h, o, (a.en * o).round() as i32, (a.boy * o).round() as i32)
        } else {
            unsafe {
                let i: HINSTANCE = GetModuleHandleW(None)?.into();
                let (stil, mut ust) = match a.tur {
                    Tur::Katman => (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE),
                    Tur::Panel => (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_TOPMOST),
                    Tur::Masaustu => (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE),
                    Tur::Normal => (if a.boyutlanir { WS_OVERLAPPEDWINDOW } else { WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX }, WS_EX_APPWINDOW),
                };
                // Windows 10 1809'da bu stil, boyutlanan pencerenin kenarlarından tutulmasını bozar
                if !(a.tur == Tur::Normal && a.boyutlanir && super::surum() < 18362) { ust |= WS_EX_NOREDIRECTIONBITMAP }
                if a.gecirgen { ust |= WS_EX_TRANSPARENT | WS_EX_LAYERED }
                let (x, y) = a.yer.unwrap_or((CW_USEDEFAULT, 0));
                let h = CreateWindowExW(ust, sinif(), &HSTRING::from(&a.baslik), stil, if a.tur == Tur::Normal { x } else { a.yer.map_or(0, |y| y.0) }, y, 100, 100, None, None, Some(i), None)?;
                let o = GetDpiForWindow(h) as f32 / 96.0 * yazi_olcegi();
                if a.gecirgen { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); }
                (h.0 as isize, o, (a.en * o).round() as i32, (a.boy * o).round() as i32)
            }
        };
        let p = Pencere(Rc::new(Ic { h, tur: a.tur, kagit, olcek: Cell::new(olcek), w: Cell::new(w), hh: Cell::new(hh), kirli: Cell::new(true), surer: Cell::new(false), gorunur: Cell::new(false), boyutlaniyor: Cell::new(false), en_az: a.en_az, boyutlanir: a.boyutlanir, imlec: Cell::new(Imlec::Ok), yolda: Cell::new(0), sayac: Cell::new(0), bekleyen: RefCell::new(None), son_us: Cell::new(0), ekranda: Cell::new(false), ilk: Cell::new(0), gosterilince: Default::default(), acilis: Cell::new(None), yer_bekliyor: Cell::new(None), denetle: Cell::new(false), girdi: RefCell::new(Girdi::yeni(canlandirma_kapali())), gorunum: RefCell::new(Some(Box::new(v))), son_kare: Cell::new(0.0), dinlenen: Default::default(), izleniyor: Cell::new(false), vekil: Cell::new(0), son_fare: Cell::new(-1), simge: Cell::new(false), son_sunum: Cell::new(-1.0), kapaniyor: Cell::new(false), buyut: Cell::new(Kutu::default()), bolge_px: Default::default(), yerlesim: Cell::new(a.yer.unwrap_or((0, 0))) }));
        PENCERELER.with(|m| m.borrow_mut().insert(h, p.clone()));
        if !kagit && a.tur == Tur::Normal { gorunme_kancasi() }
        if !kagit {
            unsafe {
                let hw = p.hwnd();
                if a.tur == Tur::Normal {
                    // çerçeve hesabı yeniden yapılsın (WM_NCCALCSIZE), gölge kalsın
                    let _ = DwmExtendFrameIntoClientArea(hw, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
                    let koyu = BOOL(1);
                    let _ = DwmSetWindowAttribute(hw, if super::surum() < 18985 { DWMWINDOWATTRIBUTE(19) } else { DWMWA_USE_IMMERSIVE_DARK_MODE }, &koyu as *const _ as _, 4);
                    let mut r = RECT { left: 0, top: 0, right: w, bottom: hh };
                    let _ = AdjustWindowRectExForDpi(&mut r, WINDOW_STYLE(GetWindowLongW(hw, GWL_STYLE) as u32), false, WINDOW_EX_STYLE(0), GetDpiForWindow(hw));
                    let (gw, gh) = (r.right - r.left, hh + r.bottom - hh);
                    let (x, y, gw, gh) = ekrana_sigdir(a.yer, (gw, gh), barsiz(a.yer.map_or_else(|| p.calisma_px(), |(x, y)| calisma_nokta(x + gw / 2, y + 16))));
                    let _ = SetWindowPos(hw, None, x, y, gw, gh, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                } else {
                    let (x, y) = a.yer.unwrap_or_else(|| { let m = p.ekran_px(); (m.0 + (m.2 - w) / 2, m.1 + (m.3 - hh) / 2) });
                    let _ = SetWindowPos(hw, None, x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE);
                    let kapali = DWMNCRP_DISABLED;
                    let _ = DwmSetWindowAttribute(hw, DWMWA_NCRENDERING_POLICY, &kapali as *const _ as _, 4);
                }
            }
        }
        Ok(p)
    }

    pub fn hwnd(&self) -> HWND { if self.0.kagit { HWND::default() } else { HWND(self.0.h as _) } }
    #[cfg(test)] pub fn tur(&self) -> Tur { self.0.tur }
    /// Tekil numara (gerçek pencerede HWND).
    pub fn no(&self) -> isize { self.0.h }
    pub fn olcek(&self) -> f32 { self.0.olcek.get() }
    /// İçerik boyutu (DIP).
    pub fn boyut(&self) -> (f32, f32) { let o = self.olcek(); (self.0.w.get() as f32 / o, self.0.hh.get() as f32 / o) }
    pub fn boyut_px(&self) -> (i32, i32) { (self.0.w.get(), self.0.hh.get()) }
    pub fn posta<V: Gorunum>(&self) -> Posta<V> { Posta { h: self.0.h, _v: PhantomData } }
    /// Görünüme erişir. Görünüm o sırada zaten işleniyorsa None (kendi içinden çağrılmaz).
    pub fn ile<V: Gorunum, R>(&self, f: impl FnOnce(&mut V, &Pencere) -> R) -> Option<R> {
        let mut g = self.0.gorunum.try_borrow_mut().ok()?;
        let v = (g.as_mut()?.as_mut() as &mut dyn Any).downcast_mut::<V>()?;
        Some(f(v, self))
    }
    /// Türü bilinmeyen görünümle çalışır (menü eylemleri).
    pub(super) fn ile_her<R>(&self, f: impl FnOnce(&mut dyn Any, &Pencere) -> R) -> Option<R> { let mut g = self.0.gorunum.try_borrow_mut().ok()?; Some(f(g.as_mut()?.as_mut() as &mut dyn Any, self)) }
    pub fn girdi<R>(&self, f: impl FnOnce(&mut Girdi) -> R) -> Option<R> { self.0.girdi.try_borrow_mut().ok().map(|mut g| f(&mut g)) }
    /// Yeniden çizim iste (birleştirilir).
    pub fn yenile(&self) { if !self.0.kirli.replace(true) { uyandir() } }
    pub fn acik(&self) -> bool { bul(self.0.h).is_some() }
    pub fn gorunur(&self) -> bool { self.0.gorunur.get() }

    /// Gösterir. Pencere ilk karesi çizilip ekrana verilince görünür (boş kare görünmez); arayüz o kareyi beklemez.
    /// `WBD_IZ` açıksa iz.txt'ye bu pencere için bir satır yazar.
    fn iz(&self, ne: &str) { if *IZ { let mut b = [0u16; 64]; let n = unsafe { GetWindowTextW(self.hwnd(), &mut b) }; ayar::kaydet_satir("iz.txt", &format!("{:.3} {} {ne}", dongu::zaman(), String::from_utf16_lossy(&b[..n as usize]))) } }
    pub fn goster(&self) {
        let i = &self.0;
        self.iz("göster");
        if i.gorunur.replace(true) { self.yenile(); return }
        i.son_kare.set(0.0);
        if !i.kagit { i.denetle.set(true); i.ilk.set(i.sayac.get() + 1) } // gizliyken aygıt ölmüş olabilir
        self.ciz_kare();
        if i.kirli.get() { uyandir() } // şu an çizilemedi (görünümü işleniyor): sırası gelince çizilir, o kareyle görünür
    }
    /// İlk karesi ekranda: pencerenin kendisini çıkarır.
    fn ekrana(&self) {
        let i = &self.0;
        i.ilk.set(0);
        if !i.gorunur.get() || i.ekranda.replace(true) { return }
        self.iz("ekrana");
        unsafe {
            let _ = ShowWindow(self.hwnd(), if i.tur == Tur::Normal { SW_SHOW } else { SW_SHOWNOACTIVATE });
            if i.tur == Tur::Katman || i.tur == Tur::Panel { let _ = SetWindowPos(self.hwnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            // odak ilk kareden sonra ayrı bir turda alınır: yavaş giriş yöntemleri (IME) açılışı bekletmesin
            if i.tur == Tur::Panel { let p = self.clone(); birazdan(move || if p.gorunur() { let _ = SetForegroundWindow(p.hwnd()); }) }
        }
        for f in i.gosterilince.take() { f(self) }
    }
    /// Pencere ekrana çıkmayı bekliyorsa çıkınca, yoksa hemen çalıştırır.
    pub fn ekranda_yap(&self, f: impl FnOnce(&Pencere) + 'static) { if self.0.kagit { return } if self.0.ilk.get() != 0 { self.0.gosterilince.borrow_mut().push(Box::new(f)) } else { f(self) } }
    fn gizle_ic(&self) -> bool {
        let i = &self.0;
        if !i.gorunur.replace(false) { return false }
        self.iz("gizle");
        i.surer.set(false);
        i.ilk.set(0);
        i.gosterilince.take();
        i.bekleyen.take();
        i.acilis.take();
        i.izleniyor.set(false); i.son_fare.set(-1);
        if let Ok(mut g) = i.girdi.try_borrow_mut() { g.gizlendi() }
        if i.kagit { return true }
        unsafe {
            // bekleyen yer kaybolmasın: yeniden gösterilince orada açılır
            if let Some((x, y, w, h, _)) = i.yer_bekliyor.take() { let _ = SetWindowPos(self.hwnd(), None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
            let _ = ShowWindow(self.hwnd(), SW_HIDE);
        }
        i.ekranda.set(false);
        true
    }
    pub fn gizle(&self) {
        if !self.gizle_ic() { return }
        self.0.kapaniyor.set(false);
        self.yuzey_birak();
        super::ipucu::gizle(self, false);
    }
    /// Görünmeyen pencere çizim belleği tutmaz.
    fn yuzey_birak(&self) { self.0.bekleyen.take(); cizici::birak(self.0.h) }
    /// İpucu durumuna dokunmadan gizler, yüzeyi tutar (balonun kendisi için).
    pub(super) fn gizle_sessiz(&self) { self.gizle_ic(); }
    pub fn kapat(&self) {
        super::ipucu::gizle(self, false);
        let p = self.clone();
        // görünüm o an işleniyor olabilir: sıraya koy
        birazdan(move || {
            PENCERELER.with(|m| m.borrow_mut().remove(&p.0.h));
            p.yuzey_birak();
            if !p.0.kagit { super::erisim::birak(p.hwnd()); unsafe { let _ = DestroyWindow(p.hwnd()); } }
            let g = p.0.gorunum.try_borrow_mut().ok().and_then(|mut g| g.take());
            drop(g);
        });
    }
    pub fn baslik(&self, s: &str) { if !self.0.kagit { unsafe { let _ = SetWindowTextW(self.hwnd(), &HSTRING::from(s)); } } }
    pub fn one_getir(&self) { self.ekranda_yap(|p| unsafe { if IsIconic(p.hwnd()).as_bool() { let _ = ShowWindow(p.hwnd(), SW_RESTORE); } let _ = SetForegroundWindow(p.hwnd()); }) }

    /// Yer ve boyut (piksel; boyut içerik boyutudur). Ekrandaki pencerenin boyutu, yeni boyutun karesi ekrana verilince değişir.
    pub fn yerlestir(&self, x: i32, y: i32, w: i32, h: i32) {
        let i = &self.0;
        let (w, h) = (w.max(1), h.max(1));
        let degisti = (w, h) != self.boyut_px();
        if degisti && i.gorunur.get() && i.gorunum.try_borrow_mut().is_err() { let p = self.clone(); return birazdan(move || p.yerlestir(x, y, w, h)) } // boş kare görünmesin
        i.yerlesim.set((x, y));
        i.w.set(w); i.hh.set(h);
        if i.kagit { if degisti { i.kirli.set(true); if i.gorunur.get() { self.ciz_kare() } } return }
        if degisti {
            if i.ekranda.get() && self.cizilir() {
                // önce yeni boyutun karesi, o ekrana verilince pencerenin kendisi: boş ya da kırpık kare görünmez
                let once = i.sayac.get();
                self.ciz_kare();
                if i.sayac.get() == once { uyandir() } // şu an çizilemedi: sıradaki karesiyle
                return i.yer_bekliyor.set(Some((x, y, w, h, once + 1)));
            }
            if i.ilk.get() != 0 { i.ilk.set(i.sayac.get() + 1) } // ekrana çıkmayı bekliyor: yeni boyutun karesiyle çıksın
            i.kirli.set(true);
            if i.gorunur.get() { uyandir() }
        }
        if let Some(b) = i.yer_bekliyor.get() { return i.yer_bekliyor.set(Some((x, y, w, h, b.4))) }
        unsafe { let _ = SetWindowPos(self.hwnd(), None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); }
    }
    /// Sol üst köşe (piksel).
    pub fn yer(&self) -> (i32, i32) { let i = &self.0; if i.kagit { return i.yerlesim.get() } if let Some(b) = i.yer_bekliyor.get() { return (b.0, b.1) } let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.hwnd(), &mut r); } (r.left, r.top) }
    /// Klavye odağı kodla taşındı (ok tuşlarıyla liste): ekran okuyucuya bildirir.
    pub fn odak_duyur(&self) { super::erisim::odak_degisti(self) }
    /// Pencerenin bulunduğu ekran (piksel): x, y, en, boy.
    pub fn ekran_px(&self) -> (i32, i32, i32, i32) { ekran(self.hwnd()).0 }
    pub fn calisma_px(&self) -> (i32, i32, i32, i32) { ekran(self.hwnd()).1 }
    /// Yerel DIP kutusunun ekran pikselindeki yeri.
    pub fn ekranda(&self, k: Kutu) -> (i32, i32, i32, i32) { let (x, y) = self.yer(); let o = self.olcek(); let (ox, oy) = if self.0.tur == Tur::Normal && !self.0.kagit { let mut p = POINT::default(); unsafe { let _ = ClientToScreen(self.hwnd(), &mut p); } (p.x, p.y) } else { (x, y) }; (ox + (k.x * o).round() as i32, oy + (k.y * o).round() as i32, (k.w * o).round() as i32, (k.h * o).round() as i32) }
    pub fn kaplandi(&self) -> bool { !self.0.kagit && unsafe { IsZoomed(self.hwnd()).as_bool() } }
    pub fn kucult(&self) { self.ekranda_yap(|p| unsafe { let _ = ShowWindow(p.hwnd(), SW_MINIMIZE); }) }
    pub fn kapla_degis(&self) { self.ekranda_yap(|p| unsafe { let _ = ShowWindow(p.hwnd(), if p.kaplandi() { SW_RESTORE } else { SW_MAXIMIZE }); }) }

    /// Tek seferlik değil: `zaman_durdur`a kadar her `ms`'de Olay::Zaman(kimlik).
    pub fn zamanla(&self, kimlik: u32, ms: u32) { if !self.0.kagit { unsafe { SetTimer(Some(self.hwnd()), kimlik as usize + 100, ms, None); } } }
    pub fn zaman_durdur(&self, kimlik: u32) { if !self.0.kagit { unsafe { let _ = KillTimer(Some(self.hwnd()), kimlik as usize + 100); } } }
    /// Ham iletiyi Olay::Ileti olarak ister (ör. RegisterWindowMessage kimliği).
    pub fn dinle(&self, m: u32) { self.0.dinlenen.borrow_mut().push(m) }

    /// Görünen gövdeler (DIP kutu, köşe yarıçapı). Bunların dışına yapılan tıklama arkadaki pencereye gider. Boş liste: her yer pencerenin.
    pub fn govde(&self, l: &[(Kutu, f32)]) {
        let o = self.olcek();
        let px: Vec<_> = l.iter().map(|(k, r)| ((k.x * o).floor() as i32, (k.y * o).floor() as i32, (k.sag_x() * o).ceil() as i32, (k.alt_y() * o).ceil() as i32, (r * o * 2.0) as i32)).collect();
        if *self.0.bolge_px.borrow() == px { return }
        *self.0.bolge_px.borrow_mut() = px.clone();
        if self.0.kagit { return }
        unsafe {
            if px.is_empty() { SetWindowRgn(self.hwnd(), None, false); return }
            let t = CreateRectRgn(0, 0, 0, 0);
            for (x, y, s, a, r) in px { let b = CreateRoundRectRgn(x, y, s + 1, a + 1, r, r); CombineRgn(Some(t), Some(t), Some(b), RGN_OR); let _ = DeleteObject(b.into()); }
            SetWindowRgn(self.hwnd(), Some(t), false);
        }
    }

    /// Açılış: (dx, dy) DIP uzaktan, saydamdan yerine gelir. Hareketi Windows'un birleştiricisi yürütür, kare çizilmez.
    pub fn belir(&self, dx: f32, dy: f32, ms: u32) {
        let i = &self.0;
        // kapanırken yeniden açıldıysa eski zamanlayıcı gizlemesin
        if i.kapaniyor.replace(false) && !i.kagit { unsafe { let _ = KillTimer(Some(self.hwnd()), Z_KAYBOL); } }
        let h = self.hareket(dx, dy, 0.0, 1.0, ms, false);
        if i.ekranda.get() { self.goster(); if let Some(h) = h { cizici::hareket(i.h, h) } return }
        // hareket, pencereyi ekrana çıkaran kareyle birlikte başlar
        i.acilis.set(h);
        if i.gorunur.get() { i.ilk.set(i.sayac.get() + 1); i.kirli.set(true); uyandir() } else { self.goster() }
    }
    /// Kapanış: (dx, dy) yönüne kayıp saydamlaşır, sonra gizlenir.
    pub fn kaybol(&self, dx: f32, dy: f32, ms: u32) {
        if !self.gorunur() { return }
        let Some(h) = self.hareket(dx, dy, 1.0, 0.0, ms, true).filter(|_| self.0.ekranda.get()) else { return self.gizle() };
        self.0.kapaniyor.set(true);
        cizici::hareket(self.0.h, h);
        unsafe { SetTimer(Some(self.hwnd()), Z_KAYBOL, ms + 8, None); }
    }
    fn hareket(&self, dx: f32, dy: f32, a0: f32, a1: f32, ms: u32, cikis: bool) -> Option<Hareket> {
        let o = self.olcek();
        (!self.0.kagit && !self.0.girdi.try_borrow().is_ok_and(|g| g.sakin)).then_some(Hareket { dx: dx * o, dy: dy * o, a0, a1, ms, cikis })
    }

    // ---------- çizim
    /// Şu an çizmenin anlamı var mı: gizli, simge durumunda, başka sanal masaüstünde, ekran kapalıyken ya da oturum kilitliyken yok
    /// (kilit ekranının arkasında saniyeli saat her saniye çizilmesin). Dönüşte `SistemOlay::Gorunurluk` bütün pencereleri yeniden çizdirir.
    fn cizilir(&self) -> bool {
        let i = &self.0;
        if i.kagit { return true }
        if !i.gorunur.get() || i.simge.get() || !ekran_acik() || oturum_kilitli() || AYGIT_YOK.get() { return false }
        if i.tur != Tur::Normal { return true }
        let mut v = 0u32;
        unsafe { let _ = DwmGetWindowAttribute(self.hwnd(), DWMWA_CLOAKED, &mut v as *mut _ as _, 4); }
        v == 0
    }
    /// Bir kare kaydeder (görünüm çalışır, etkileşimi okur) ve çiziciye verir. Kaydedilemiyorsa pencere kirli kalır, sırası gelince çizilir.
    pub fn ciz_kare(&self) {
        let i = &self.0;
        i.kirli.set(true);
        // görünümler iç içe çalışmaz: sırasını bekler
        if CIZILIYOR.get() || !self.cizilir() || i.girdi.try_borrow_mut().is_err() || i.gorunum.try_borrow_mut().is_err() { return }
        CIZILIYOR.set(true);
        struct Bitti;
        impl Drop for Bitti { fn drop(&mut self) { CIZILIYOR.set(false) } }
        let bitti = Bitti;
        i.kirli.set(false);
        let l = self.kaydet();
        drop(bitti);
        let Some(l) = l else { return };
        let no = i.sayac.get() + 1;
        i.sayac.set(no);
        if !i.kagit { i.son_sunum.set(dongu::zaman()) }
        self.iz(&format!("#{no}"));
        let mut k = Kare { h: i.h, hwnd: if i.kagit { 0 } else { i.h }, no, w: i.w.get(), hh: i.hh.get(), olcek: self.olcek(), l, hareket: i.acilis.take(), denetle: i.denetle.take(), haber: !i.kagit };
        if i.yolda.get() == 0 { self.yolla(k) } else {
            // çizici bu pencerenin önceki karesinde: yalnız en yenisi bekler
            if let Some(e) = i.bekleyen.take() { k.hareket = k.hareket.or(e.hareket); k.denetle |= e.denetle }
            *i.bekleyen.borrow_mut() = Some(k);
        }
        let Ok(g) = i.girdi.try_borrow() else { return };
        i.imlec.set(g.imlec());
        let ip = g.ipucu.clone();
        drop(g);
        if (i.surer.get() || i.kirli.get()) && !i.kagit { kare_iste() }
        super::ipucu::guncelle(self, ip);
    }

    /// Görünümü çalıştırır: çizim komutları kaydedilir, bölgeler ve canlandırmalar güncellenir.
    fn kaydet(&self) -> Option<Vec<Komut>> {
        let i = &self.0;
        onbellek_kare();
        let (z, o) = (dongu::zaman(), self.olcek());
        let dt = if i.surer.get() && i.son_kare.get() > 0.0 { (z - i.son_kare.get()).clamp(0.001, 0.05) as f32 } else { 1.0 / 60.0 };
        i.son_kare.set(z);
        let (w, h) = self.boyut();
        let (mut gi, mut go) = (i.girdi.borrow_mut(), i.gorunum.borrow_mut());
        let v = go.as_mut()?;
        gi.basla();
        let mut c = Ciz::yeni(self, &mut gi, kutu(0.0, 0.0, w, h), o, z, dt);
        korumali("çizim", || v.ciz(&mut c));
        let (surer, sonraki) = (c.surer | eksik_kaldi(), c.sonraki);
        let l = c.bitir();
        #[cfg(test)] SONRAKI.set(sonraki);
        i.surer.set(surer);
        if gi.bitir() { i.kirli.set(true) }
        if !i.kagit { if let Some(ms) = sonraki { unsafe { SetTimer(Some(self.hwnd()), Z_SONRA, ms.max(10), None); } } }
        Some(l)
    }
    fn yolla(&self, k: Kare) {
        let (i, no, sinama) = (&self.0, k.no, !k.haber);
        i.yolda.set(no);
        cizici::kare(k);
        // sınamada kare eşzamanlıdır
        if sinama { self.bekle(30_000); } else { cizici_gozle() }
    }
    /// Çizicideki karenin bitmesini en çok `ms` bekler (canlı boyutlandırma, tanı, sınama). Bittiyse true.
    pub fn bekle(&self, ms: u64) -> bool {
        let no = self.0.yolda.get();
        if no == 0 { return true }
        match cizici::bekle(self.0.h, no, Duration::from_millis(ms)) { Some((kod, us)) => { self.bitti(no, kod, us); true } None => false }
    }
    /// Çizici `no` numaralı kareyi bitirdi (ya da bitiremedi). Aynı kare için iki kez çağrılabilir: beklenerek ve iletiyle.
    fn bitti(&self, no: u64, kod: i32, us: u64) {
        let i = &self.0;
        if i.yolda.get() != no { return }
        i.yolda.set(0);
        i.son_us.set(us);
        let k = HRESULT(kod);
        if k == DXGI_ERROR_WAS_STILL_DRAWING { BEKLETILEN.set(BEKLETILEN.get() + 1); YETISMEDI.set(true); i.kirli.set(true) } // ekran meşguldü: sıradaki karede
        else if cizici::kayip(k) { i.kirli.set(true); i.bekleyen.take(); return aygit_kaybi(k) }
        else {
            if k.is_ok() { KAYIP_KEZ.set(0) } else {
                // bozuk bir görünüm aygıt kaybı değildir: bir kez yaz, pencereyi yine de göster
                thread_local! { static YAZILDI: RefCell<HashSet<i32>> = Default::default(); }
                if YAZILDI.with(|y| y.borrow_mut().insert(kod)) { ayar::kaydet_satir("hata.txt", &format!("çizim: {}", Error::from(k))) }
            }
            if i.ilk.get() != 0 && no >= i.ilk.get() { self.ekrana() }
            if let Some((x, y, w, h, n)) = i.yer_bekliyor.get() { if no >= n { i.yer_bekliyor.set(None); unsafe { let _ = SetWindowPos(self.hwnd(), None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); } } }
        }
        match i.bekleyen.take() {
            Some(k) if self.cizilir() => self.yolla(k),
            _ => { if i.kirli.get() { uyandir() } if i.surer.get() && !i.kagit { kare_iste() } }
        }
    }

    /// Son çizilen karenin pikselleri (yalnız sınama kipinde).
    #[cfg(test)] pub fn goruntu(&self) -> Option<Resim> {
        self.ciz_kare();
        let (w, h, mut v) = cizici::oku(self.0.h)?;
        // Windows bölge dışını göstermez: sınama görüntüsü de göstermesin
        let bolge = self.0.bolge_px.borrow();
        if !bolge.is_empty() {
            let icinde = |x: i32, y: i32| bolge.iter().any(|&(a, b, s, l, c)| { if x < a || y < b || x >= s || y >= l { return false } let r = c / 2; let (dx, dy) = ((a + r - x - 1).max(x - (s - r)).max(0) as f32, (b + r - y - 1).max(y - (l - r)).max(0) as f32); dx * dx + dy * dy <= (r * r) as f32 });
            for y in 0..h as i32 { for x in 0..w as i32 { if !icinde(x, y) { let i = ((y * w as i32 + x) * 4) as usize; v[i..i + 4].fill(0) } } }
        }
        Some(Resim::yeni(w, h, v))
    }

    // ---------- olay işleme
    fn gorunum_olay(&self, o: &Olay) -> bool {
        let Ok(mut g) = self.0.gorunum.try_borrow_mut() else { return false };
        let Some(v) = g.as_mut() else { return false };
        korumali(match o { Olay::FareGit { .. } | Olay::FareCikti => "fare", Olay::Bas { .. } | Olay::Birak { .. } => "tık", Olay::Teker { .. } => "tekerlek", Olay::Tus { .. } | Olay::TusBirak { .. } | Olay::Yazi(_) => "tuş", Olay::Odak(_) | Olay::Etkin(_) => "odak", Olay::Sistem(_) => "sistem olayı", Olay::Boyut | Olay::Tasindi => "boyut", _ => "olay" }, || v.olay(o, self)).unwrap_or(false)
    }
    pub(super) fn olay_isle(&self, o: Olay) {
        let i = &self.0;
        match &o {
            Olay::FareGit { x, y } => {
                if self.gorunum_olay(&o) { return }
                let d = i.girdi.try_borrow_mut().map(|mut g| { let d = g.fare_geldi(*x, *y); i.imlec.set(g.imlec()); d }).unwrap_or(false);
                if d { self.yenile() }
            }
            Olay::FareCikti => { self.gorunum_olay(&o); if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.fare_gitti()) { self.yenile() } super::ipucu::gizle(self, false); }
            Olay::Bas { d, x, y, adet } => {
                super::ipucu::gizle(self, true);
                let e = self.ekranda(kutu(*x, *y, 0.0, 0.0));
                super::menu::TIK.set(Some((i.h, (e.0, e.1))));
                if self.gorunum_olay(&o) { return }
                if let Ok(mut g) = i.girdi.try_borrow_mut() { g.bas(*d, *x, *y, *adet) }
                self.ciz_kare(); // basma aynı anda okunsun
                self.yenile();
            }
            Olay::Birak { d, x, y } => {
                let e = self.ekranda(kutu(*x, *y, 0.0, 0.0));
                super::menu::TIK.set(Some((i.h, (e.0, e.1))));
                if self.gorunum_olay(&o) { return }
                if let Ok(mut g) = i.girdi.try_borrow_mut() { g.birak(*d, *x, *y) }
                self.ciz_kare();
                if let Ok(mut g) = i.girdi.try_borrow_mut() { g.surukle_bitti() }
                self.yenile();
            }
            Olay::Teker { x, y, dikey, yatay, .. } => {
                if self.gorunum_olay(&o) { self.yenile(); return }
                if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.tekerle(*x, *y, *dikey, *yatay)) { self.yenile() }
            }
            Olay::Tus { tus, ctrl, shift, alt, tekrar } => {
                super::menu::TIK.set(None);
                super::ipucu::gizle(self, false);
                // panoyu tutan program yavaşsa arayüz beklemesin: arka planda okunur, sonra yapıştırılır
                if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.yapistirma_mi(*tus, *ctrl, *shift, *alt)) {
                    let h = i.h;
                    return super::pano::yazi_iste(move |y| if let (Some(y), Some(p)) = (y, bul(h)) { p.girdi(|g| g.metne_yapistir(&y)); p.ciz_kare(); p.yenile() });
                }
                let metin = i.girdi.try_borrow_mut().is_ok_and(|mut g| g.metne_tus(*tus, *ctrl, *shift, *alt));
                if metin { self.ciz_kare(); self.yenile(); return }
                if self.gorunum_olay(&o) { self.yenile(); return }
                let v = VIRTUAL_KEY(*tus);
                if v == VK_TAB && !*ctrl && !*alt { if let Ok(mut g) = i.girdi.try_borrow_mut() { g.odak_ilerle(*shift) } super::erisim::odak_degisti(self); self.yenile() }
                else if (v == VK_RETURN || v == VK_SPACE) && !*tekrar && !*ctrl && !*alt && i.girdi.try_borrow_mut().is_ok_and(|mut g| g.klavyeyle && g.odak_tikla()) { self.ciz_kare(); super::erisim::deger_degisti(self); self.yenile() }
                // Menü tuşu / Shift+F10: odaktaki öğenin sağ tık menüsü, öğenin yanında
                else if (v == VK_APPS || v == VK_F10 && *shift) && !*tekrar && !*ctrl && !*alt { if let Some(k) = i.girdi.try_borrow_mut().ok().and_then(|mut g| g.odak_sag()) { super::menu::KLAVYE.set(Some((i.h, k))); self.ciz_kare(); super::menu::KLAVYE.set(None); self.yenile() } }
                else if !*ctrl && !*alt { if let Some(a) = match v { VK_LEFT | VK_DOWN => Some(-0.05), VK_RIGHT | VK_UP => Some(0.05), VK_HOME => Some(-1.0), VK_END => Some(1.0), _ => None } { if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.odak_adim(a)) { self.ciz_kare(); super::erisim::deger_degisti(self); self.yenile() } } }
            }
            Olay::Yazi(k) => {
                if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.metne_yazi(*k)) { self.ciz_kare(); self.yenile(); return }
                if self.gorunum_olay(&o) { self.yenile() }
            }
            // bar, masaüstü saati gibi kapatma düğmesi olmayan pencereler dışarıdan gelen WM_CLOSE ile yok olmaz ("bütün pencereleri kapat"
            // araçları, taskkill): Windows görev çubuğu gizliyken barsız kalınırdı
            Olay::Kapat => { if !self.gorunum_olay(&o) && matches!(i.tur, Tur::Normal | Tur::Panel) { self.kapat() } }
            Olay::IcZaman(z) => match *z { Z_KAYBOL => if i.kapaniyor.get() { self.gizle() }, Z_IPUCU => super::ipucu::goster(self), _ => self.yenile() },
            Olay::Boyut => { self.gorunum_olay(&o); self.yenile() }
            Olay::Zaman(_) => { if self.gorunum_olay(&o) { self.yenile() } }
            Olay::Odak(v) => { if let Ok(mut g) = i.girdi.try_borrow_mut() { g.pencere_odakta = *v; if !v { g.birak_iptal() } } self.gorunum_olay(&o); self.yenile() }
            Olay::Sistem(SistemOlay::Ayar | SistemOlay::Ekran | SistemOlay::Uyandi) => {
                if !i.kagit { i.olcek.set(unsafe { GetDpiForWindow(self.hwnd()) } as f32 / 96.0 * yazi_olcegi()) } // araç pencereleri WM_DPICHANGED kaçırabilir
                if let Ok(mut g) = i.girdi.try_borrow_mut() { g.sakin = canlandirma_kapali() } self.gorunum_olay(&o); self.yenile() }
            _ => { self.gorunum_olay(&o); self.yenile() }
        }
    }
}

const Z_SONRA: usize = 1;
const Z_KAYBOL: usize = 2;
pub(super) const Z_IPUCU: usize = 3;

/// Yavaş makinede kare hızını kendiliğinden düşürür: bütün pencerelerin çizim süresinin en az iki katı ara verilir, girdiye hep yer kalır.
/// `yetismedi`: çizici önceki kareyi daha bitirmemişti (süresi arka planda geçer, ölçülemez); aralık yarı yarıya açılır, sonra yavaşça geri kapanır.
fn kare_suresi(us: u64, yetismedi: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    thread_local! { static ORT: Cell<u64> = const { Cell::new(2000) }; }
    let o = if yetismedi { (ORT.get().max(4_000) * 3 / 2).min(25_000) } else { (ORT.get() * 15 + us) / 16 };
    ORT.set(o);
    KARE_ARALIK.store((o * 2).clamp(if hafif_kip() { 33_000 } else { 8_000 }, 50_000), Relaxed);
}

thread_local! { static CANLI: Cell<bool> = const { Cell::new(true) }; }
/// Kullanıcının kendi "canlandırmalar" ayarı.
pub fn canli_kur(acik: bool) { if CANLI.replace(acik) != acik { sistem_olayi(SistemOlay::Ayar) } }
/// Windows'ta animasyon efektleri kapalıysa, kullanıcı istemediyse ya da ekran kartı yoksa canlandırma yapma.
pub fn canlandirma_kapali() -> bool { if super::sinamada() || !CANLI.get() || hafif_kip() { return true } let mut v = BOOL(1); unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut v as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } !v.as_bool() }

/// Windows'un "metin boyutu" ayarı (1-1,5): bütün arayüz birlikte büyür. Kayıt defteri bir kez (ilk pencereden önce) okunur;
/// sonrası arka planda tazelenir (`yazi_olcegi_oku`), arayüz her ayar yayınında her pencere için kayıt defterine gitmez.
pub fn yazi_olcegi() -> f32 { let v = YAZI_OLCEGI.load(Relaxed); (if v != 0 { v } else { yazi_olcegi_oku().0 }) as f32 / 100.0 }
static YAZI_OLCEGI: AtomicIsize = AtomicIsize::new(0);
/// (yüzde, değişti mi)
pub(super) fn yazi_olcegi_oku() -> (isize, bool) {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (100u32, 4u32);
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)); }
    let v = v.clamp(100, 150) as isize;
    let e = YAZI_OLCEGI.swap(v, Relaxed);
    (v, e != 0 && e != v)
}
/// Birincil fare düğmesi fiziksel olarak basılı mı (düğmeleri değiştirilmiş farede sağdaki).
pub fn sol_basili() -> bool { unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON }.0 as i32) < 0 } }
/// Pencerenin (boş tutamaçta birincil) ekranı ve çalışma alanı: (x, y, en, boy).
pub fn ekran(h: HWND) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    if super::sinamada() { return ((0, 0, 1920, 1080), (0, 0, 1920, 1080)) }
    unsafe {
        let m = if h.is_invalid() { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
        let mut b = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut b);
        let k = |r: RECT| (r.left, r.top, r.right - r.left, r.bottom - r.top);
        (k(b.rcMonitor), k(b.rcWork))
    }
}

/// Noktanın (piksel) bulunduğu ekranın çalışma alanı: iki ekrana yayılmış pencerede menü, tıklanan ekranda açılsın.
pub fn calisma_nokta(x: i32, y: i32) -> (i32, i32, i32, i32) {
    if super::sinamada() { return (0, 0, 1920, 1080) }
    let mut b = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut b); }
    (b.rcWork.left, b.rcWork.top, b.rcWork.right - b.rcWork.left, b.rcWork.bottom - b.rcWork.top)
}

/// Noktanın bulunduğu ekranın ölçeği: yeni pencere oraya hangi boyutla açılmalı.
pub(super) fn olcek_nokta(x: i32, y: i32) -> f32 {
    let (mut dx, mut dy) = (96, 96);
    unsafe { let _ = GetDpiForMonitor(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dx, &mut dy); }
    dx as f32 / 96.0 * yazi_olcegi()
}

/// Kuyruktaki pencere olaylarını işler. İşlenen olduysa true.
pub(super) fn olaylari_isle() -> bool {
    let mut n = 0;
    while let Some((h, o)) = OLAYLAR.with(|q| q.borrow_mut().pop_front()) { if let Some(p) = bul(h) { p.olay_isle(o) } n += 1; if n > 256 { break } }
    n > 0
}
pub(super) fn olay_var() -> bool { OLAYLAR.with(|q| !q.borrow().is_empty()) }
/// Kirli pencereleri çizer. `kapi`: bir pencere ekran yenilemesinden sık çizilmez, sırasını kare saatine bırakır (1000 Hz fare işlemciyi yakmasın).
/// Karesi çizicide olan pencere atlanır: o bitince sırası yeniden gelir.
pub(super) fn kirlileri_ciz(kapi: bool) {
    let sinama = super::sinamada();
    let aralik = KARE_ARALIK.load(Relaxed) as f64 / 1e6;
    for _ in 0..if sinama { 3 } else { 1 } {
        let mut l: Vec<_> = pencereler().into_iter().filter(|p| p.0.kirli.get() && p.0.yolda.get() == 0 && p.cizilir()).collect();
        l.sort_by(|a, b| a.0.son_sunum.get().total_cmp(&b.0.son_sunum.get())); // en uzun bekleyen önce
        // kare aralığı: bu turda çizilen pencerelerin son çizim süreleri (çizicide geçer) + buradaki kayıt süresi
        let (bas, mut us, mut n) = (std::time::Instant::now(), 0, 0);
        for p in l {
            // kare saatinin turunda da: araya olayla çizilmiş bir kare girdiyse bu pencere sıradaki tura kalır (saatin kendi aralığı eşiğin üstündedir)
            if !sinama && dongu::zaman() - p.0.son_sunum.get() < if kapi { aralik - 0.001 } else { aralik * 0.75 } { kare_iste(); continue }
            us += p.0.son_us.get();
            p.ciz_kare();
            n += 1;
        }
        if n > 0 { kare_suresi(us + bas.elapsed().as_micros() as u64, YETISMEDI.replace(false)) }
    }
}
/// Çizici bir kareyi bitirdi: arayüz iş parçacığında, iletiyle gelir.
pub(super) fn kare_bitti(h: isize, no: u64, kod: i32, us: u64) { if let Some(p) = bul(h) { p.bitti(no, kod, us) } }
/// Bütün pencereleri yeniden çizer (kirli olanı da uyandırır).
pub(super) fn hepsini_ciz() { for p in pencereler() { p.0.kirli.set(true) } uyandir() }
/// Kare saati: süren canlandırmaları ilerletir.
pub(super) fn canlananlari_isaretle() { for p in pencereler() { if p.0.surer.get() { p.0.kirli.set(true) } } }
pub(super) fn sistem_olayi(o: SistemOlay) { for p in pencereler() { kuyruga(p.0.h, Olay::Sistem(o)) } }

pub(super) fn aygit_denetle() { if !super::sinamada() { cizici::denetle() } hepsini_ciz() }
/// Aygıtı beklemeden baştan kurdurur (uykudan dönüş, DWM yeniden başladı): 5-9 ms, kuşkulu her durumda ucuz sigorta.
pub(super) fn aygit_yenile() { if super::sinamada() { return } cizici::sifirla(); hepsini_ciz() }
thread_local! {
    static BEKLETILEN: Cell<u32> = const { Cell::new(0) };
    static YETISMEDI: Cell<bool> = const { Cell::new(false) };
    /// Aygıt gitti, yeniden denenmesi bekleniyor: o ana kadar hiçbir pencere çizilmez. Kaçıncı üst üste kayıp.
    static AYGIT_YOK: Cell<bool> = const { Cell::new(false) };
    static KAYIP_KEZ: Cell<u32> = const { Cell::new(0) };
}
/// Tanı: ekran meşgul olduğu için sıradaki kareye kalan sunum sayısı.
pub fn bekletilen() -> u32 { BEKLETILEN.get() }
/// Tanı: aygıt kaybını taklit eder.
pub fn aygit_kaybi_dene() { birazdan(|| aygit_kaybi(DXGI_ERROR_DEVICE_REMOVED)) }
/// Çizim aygıtı gitti (DWM yeniden başladı, oturum değişti): çizici her şeyi bırakır; artan aralarla yeniden denenir, bütün pencereler çizilir.
fn aygit_kaybi(k: HRESULT) {
    if AYGIT_YOK.replace(true) { return }
    let kez = KAYIP_KEZ.replace(KAYIP_KEZ.get() + 1);
    if kez == 0 { ayar::kaydet_satir("hata.txt", &format!("çizim aygıtı yenileniyor: {:08X}", k.0)) }
    cizici::sifirla();
    sonra([350, 100, 200, 400, 800].get(kez as usize).copied().unwrap_or(5000), || { AYGIT_YOK.set(false); hepsini_ciz() });
}
/// Çizici takılırsa arayüz canlı ama ekran donuk kalırdı. Karesi beklerken 20 sn'dir tek iş bitirmediyse süreç çökmüş sayılır: kabuğu bekçi yeniden başlatır.
fn cizici_gozle() {
    thread_local! { static KURULU: Cell<bool> = const { Cell::new(false) }; }
    fn kur(onceki: Option<u64>) {
        let n = cizici::nabiz();
        sonra(10_000, move || {
            if !pencereler().iter().any(|p| p.0.yolda.get() != 0) { return KURULU.set(false) }
            if cizici::nabiz() != n { return kur(None) }
            if onceki != Some(n) { return kur(Some(n)) } // uykudan dönüşte süre bir anda dolar: ikinci kez de kıpırdamadıysa
            ayar::kaydet_satir("hata.txt", &format!("çizici 20 saniyedir yanıt vermiyor: program kapatılıyor. yığın: {}", cizici::IZ.yigin()));
            ayar::kayit_bosalt();
            dongu::bitir(101); // `exit` DLL'leri boşaltırken takılı çiziciyi beklerdi
        });
    }
    if !KURULU.replace(true) { kur(None) }
}

pub(super) fn kuyruga(h: isize, o: Olay) {
    OLAYLAR.with(|q| {
        let mut q = q.borrow_mut();
        // art arda gelen fare hareketleri birleşir
        if let (Olay::FareGit { .. }, Some((sh, s @ Olay::FareGit { .. }))) = (&o, q.back_mut()) { if *sh == h { *s = o; return } }
        q.push_back((h, o));
    });
    uyandir();
}

fn imlec_kur(i: Imlec) {
    let a = match i { Imlec::Ok => IDC_ARROW, Imlec::El => IDC_ARROW, Imlec::Yazi => IDC_IBEAM, Imlec::YatayBoyut => IDC_SIZEWE, Imlec::DikeyBoyut => IDC_SIZENS, Imlec::CaprazBoyut => IDC_SIZENWSE, Imlec::CaprazBoyut2 => IDC_SIZENESW, Imlec::Arti => IDC_CROSS, Imlec::Tasi => IDC_SIZEALL };
    unsafe { if let Ok(c) = LoadCursorW(None, a) { SetCursor(Some(c)); } }
}

extern "system" fn islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { let _g = dongu::ileti_gozle(m); catch_unwind(AssertUnwindSafe(|| islem_ic(h, m, w, l))).unwrap_or(LRESULT(0)) }
/// AltGr, Windows'ta Ctrl+Alt görünür. Bu ikili bir karakter üretiyorsa (Türkçe Q: @ € ₺ { [ ] } \\ |) kısayol değil yazıdır.
fn altgr_yazi(tus: u16, tarama: u32) -> bool {
    unsafe {
        let mut d = [0u8; 256];
        let _ = GetKeyboardState(&mut d);
        yazi_uretir(tus, tarama, &d, GetKeyboardLayout(0))
    }
}
fn yazi_uretir(tus: u16, tarama: u32, durum: &[u8; 256], duzen: HKL) -> bool {
    let mut b = [0u16; 8];
    let n = unsafe { ToUnicodeEx(tus as u32, tarama, durum, &mut b, 4, Some(duzen)) }; // 4: ölü tuş durumuna dokunma
    n < 0 || n > 0 && b[0] >= 32 && b[0] != 127
}
fn islem_ic(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(p) = bul(h.0 as isize) else { return unsafe { DefWindowProcW(h, m, w, l) } };
    let (i, id) = (&p.0, h.0 as isize);
    let o = i.olcek.get();
    let xy = |l: LPARAM| ((l.0 & 0xFFFF) as i16 as f32 / o, ((l.0 >> 16) & 0xFFFF) as i16 as f32 / o);
    let ekrandan = |l: LPARAM| { let mut n = POINT { x: (l.0 & 0xFFFF) as i16 as i32, y: ((l.0 >> 16) & 0xFFFF) as i16 as i32 }; unsafe { let _ = ScreenToClient(h, &mut n); } (n.x as f32 / o, n.y as f32 / o) };
    let tus = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) } < 0;
    let at = |o: Olay| kuyruga(id, o);
    let normal = i.tur == Tur::Normal;
    let birakma_yok = || !OLAYLAR.with(|q| q.borrow().iter().any(|(k, o)| *k == id && matches!(o, Olay::Birak { .. })));
    if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_KEYDOWN) { dongu::kullanici_burada() }
    if i.dinlenen.borrow().contains(&m) { at(Olay::Ileti { m }) }
    unsafe {
        match m {
            WM_MOUSEMOVE => {
                if !i.izleniyor.replace(true) { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
                // düğme basılı değil ama bırakma hiç gelmedi (yakalamayı başka pencere ya da sürükle-bırak döngüsü aldı): öğe basılı kalmasın
                if w.0 & 1 == 0 && birakma_yok() { if let Ok(mut g) = i.girdi.try_borrow_mut() { if g.basili != 0 { g.birak_iptal(); drop(g); p.yenile() } } }
                // pencere duran farenin altında açılınca da gelir: yer değişmediyse sayma
                if i.son_fare.replace(l.0) != l.0 || w.0 != 0 { let (x, y) = xy(l); at(Olay::FareGit { x, y }) }
            }
            WM_MOUSELEAVE => { i.izleniyor.set(false); i.son_fare.set(-1); at(Olay::FareCikti) }
            WM_NCMOUSEMOVE if normal => { let (x, y) = ekrandan(l); at(Olay::FareGit { x, y }); let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }); return DefWindowProcW(h, m, w, l) }
            WM_NCMOUSELEAVE => at(Olay::FareCikti),
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if normal && w.0 as u32 == HTMAXBUTTON => { SetCapture(h); let (x, y) = ekrandan(l); at(Olay::Bas { d: Dugme::Sol, x, y, adet: 1 }) }
            WM_NCLBUTTONUP if normal && w.0 as u32 == HTMAXBUTTON => { let (x, y) = ekrandan(l); at(Olay::Birak { d: Dugme::Sol, x, y }) }
            // başlığa basınca sistem ~500 ms sürükleme bekler ve her şey durur: sahte hareket bekleyişi keser
            WM_NCLBUTTONDOWN if normal && w.0 as u32 == HTCAPTION => { let _ = PostMessageW(Some(h), WM_MOUSEMOVE, WPARAM(0), LPARAM(0)); return DefWindowProcW(h, m, w, l) }
            WM_NCRBUTTONUP | WM_NCRBUTTONDOWN if normal && w.0 as u32 == HTCAPTION => {}
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => {
                SetCapture(h);
                let (x, y) = xy(l);
                let d = match m { WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => Dugme::Sol, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => Dugme::Sag, WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => Dugme::Orta, _ => if (w.0 >> 16) as u16 == 1 { Dugme::Geri } else { Dugme::Ileri } };
                at(Olay::Bas { d, x, y, adet: if matches!(m, WM_LBUTTONDBLCLK) { 2 } else { 1 } });
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => {
                let (x, y) = xy(l);
                let d = match m { WM_LBUTTONUP => Dugme::Sol, WM_RBUTTONUP => Dugme::Sag, WM_MBUTTONUP => Dugme::Orta, _ => if (w.0 >> 16) as u16 == 1 { Dugme::Geri } else { Dugme::Ileri } };
                at(Olay::Birak { d, x, y });
                // bırakma sıraya girdikten SONRA: yoksa buradan doğan WM_CAPTURECHANGED basmayı iptal eder, tıklama kaybolur
                let _ = ReleaseCapture();
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => { let (x, y) = ekrandan(l); let d = ((w.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0; at(Olay::Teker { x, y, dikey: if m == WM_MOUSEWHEEL { d } else { 0.0 }, yatay: if m == WM_MOUSEHWHEEL { d } else { 0.0 }, ctrl: tus(VK_CONTROL) }) }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let v = VIRTUAL_KEY(w.0 as u16);
                let alt = m == WM_SYSKEYDOWN && (l.0 >> 29) & 1 == 1;
                if alt && matches!(v, VK_F4 | VK_SPACE) { return DefWindowProcW(h, m, w, l) }
                let mut ctrl = tus(VK_CONTROL);
                let mut alt = alt;
                if ctrl && tus(VK_MENU) { let y = altgr_yazi(v.0, ((l.0 >> 16) & 0xFF) as u32); (ctrl, alt) = (!y, !y) }
                at(Olay::Tus { tus: v.0, ctrl, shift: tus(VK_SHIFT), alt, tekrar: (l.0 >> 30) & 1 == 1 });
            }
            WM_KEYUP | WM_SYSKEYUP => at(Olay::TusBirak { tus: w.0 as u16 }),
            // Alt+Boşluk'un sistem menüsünü bu ileti açar (WM_SYSKEYDOWN değil); gerisi yutulur: Alt+harf bip sesi çıkarmasın
            WM_SYSCHAR => if normal && w.0 == 0x20 { return DefWindowProcW(h, m, w, l) },
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) { i.vekil.set(u) } else {
                    let k = if (0xDC00..0xE000).contains(&u) { char::decode_utf16([i.vekil.replace(0), u]).next().and_then(|r| r.ok()) } else { char::from_u32(u as u32) };
                    if let Some(k) = k.filter(|k| !k.is_control()) { at(Olay::Yazi(k)) }
                }
            }
            WM_SETFOCUS | WM_KILLFOCUS => at(Olay::Odak(m == WM_SETFOCUS)),
            WM_CAPTURECHANGED => { if l.0 != id { if let Ok(mut g) = i.girdi.try_borrow_mut() { if g.basili != 0 && !sol_basili() && birakma_yok() { g.birak_iptal() } } } }
            WM_ACTIVATE => { p.iz(if w.0 & 0xFFFF != 0 { "etkin" } else { "edilgen" }); at(Olay::Etkin(w.0 & 0xFFFF != 0)); return DefWindowProcW(h, m, w, l) }
            WM_MOUSEACTIVATE if matches!(i.tur, Tur::Katman | Tur::Masaustu) => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => { if (l.0 & 0xFFFF) as u32 == HTCLIENT { imlec_kur(i.imlec.get()); return LRESULT(1) } return DefWindowProcW(h, m, w, l) }
            WM_GETOBJECT if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId => return super::erisim::yanitla(h, w, l).unwrap_or_else(|| DefWindowProcW(h, m, w, l)),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                // ValidateRect yetmez: hiç gösterilmemiş saydam (katmanlı) pencerenin bölgesi kirli kalır, ileti saniyede 200 bin kez döner, zamanlayıcılar durur
                let mut b = PAINTSTRUCT::default();
                BeginPaint(h, &mut b);
                let _ = EndPaint(h, &b);
                i.denetle.set(true); // aygıt sessizce ölmüş olabilir: çizici kareden önce bakar
                p.yenile();
            }
            WM_IME_STARTCOMPOSITION => {
                // aday listesi imlecin yanında açılsın
                if let Some(k) = i.girdi.try_borrow().ok().and_then(|g| g.imlec_yeri) {
                    use windows::Win32::UI::Input::Ime::*;
                    let c = ImmGetContext(h);
                    let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: (k.x * o) as i32, y: (k.y * o) as i32 }, ..Default::default() });
                    let _ = ImmReleaseContext(h, c);
                }
                return DefWindowProcW(h, m, w, l);
            }
            WM_SIZE => {
                let simge = w.0 as u32 == SIZE_MINIMIZED;
                if i.simge.replace(simge) != simge { if simge { p.yuzey_birak() } else { p.yenile() } }
                if !simge {
                    let (nw, nh) = ((l.0 & 0xFFFF) as i32, ((l.0 >> 16) & 0xFFFF) as i32);
                    if (nw, nh) != (i.w.get(), i.hh.get()) || normal { i.w.set(nw.max(1)); i.hh.set(nh.max(1)); at(Olay::Boyut); if i.boyutlaniyor.get() { isle(); p.bekle(30); } } // kenardan tutulurken içerik kenarı izlesin
                }
            }
            WM_ENTERSIZEMOVE => i.boyutlaniyor.set(true),
            WM_EXITSIZEMOVE => { i.boyutlaniyor.set(false); at(Olay::Tasindi) }
            WM_TIMER => if w.0 >= 100 { at(Olay::Zaman(w.0 as u32 - 100)) } else { let _ = KillTimer(Some(h), w.0); at(Olay::IcZaman(w.0)) },
            WM_DPICHANGED => {
                i.olcek.set((w.0 & 0xFFFF) as f32 / 96.0 * yazi_olcegi());
                let r = &*(l.0 as *const RECT);
                if normal { let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
                at(Olay::Sistem(SistemOlay::Ekran));
            }
            WM_CLOSE => at(Olay::Kapat),
            // bizim `kapat`ımız pencereyi listeden önce çıkarır, buraya gelmez: pencereyi başkası yok etti, yüzeyi ve ekran okuyucu bağı kalmasın
            WM_DESTROY => { PENCERELER.with(|k| k.borrow_mut().remove(&id)); p.yuzey_birak(); super::erisim::birak(h); }
            WM_NCCALCSIZE if normal && w.0 != 0 => {
                // kenarlardaki görünmez boyutlandırma payı kalsın, üstteki başlık şeridi bizim olsun
                let pr = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let ust = pr.rgrc[0].top;
                let s = DefWindowProcW(h, m, w, l);
                pr.rgrc[0].top = ust;
                if IsZoomed(h).as_bool() { let d = GetDpiForWindow(h); pr.rgrc[0].top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d); }
                return if s.0 == 0 { LRESULT(0) } else { s };
            }
            WM_NCHITTEST if normal => {
                let s = DefWindowProcW(h, m, w, l);
                if s.0 as u32 != HTCLIENT { return s }
                let (x, y) = ekrandan(l);
                if i.boyutlanir && !p.kaplandi() && y < 6.0 { return LRESULT(if x < 12.0 { HTTOPLEFT } else if x > p.boyut().0 - 12.0 { HTTOPRIGHT } else { HTTOP } as isize) }
                if i.buyut.get().icinde(x, y) { return LRESULT(HTMAXBUTTON as isize) }
                if let Ok(g) = i.girdi.try_borrow() { if g.bul(Some((x, y))) == 0 && g.tasima.iter().any(|k| k.icinde(x, y)) { return LRESULT(HTCAPTION as isize) } }
                return LRESULT(HTCLIENT as isize);
            }
            WM_GETMINMAXINFO => { let b = &mut *(l.0 as *mut MINMAXINFO); if normal { let e = p.calisma_px(); b.ptMinTrackSize = POINT { x: ((i.en_az.0 * o) as i32).min(e.2), y: ((i.en_az.1 * o) as i32).min(e.3) } } } // küçük ekran, yüksek ölçek: yine sığabilsin
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

impl Ciz<'_> {
    /// Ekranı kapla düğmesinin yeri: Windows 11'in yerleşim önerileri (Snap) bu düğmede açılsın.
    pub fn buyut_dugmesi(&mut self, k: Kutu) { self.p.0.buyut.set(k) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kucuk_ekrana_sigar() {
        let e = (0, 0, 1366, 728);
        assert_eq!(ekrana_sigdir(None, (1500, 900), e), (0, 0, 1366, 728), "%125 ölçekte pencere ekrandan taşardı, başlığı tutulamazdı");
        assert_eq!(ekrana_sigdir(None, (1000, 600), e), (183, 64, 1000, 600));
        assert_eq!(ekrana_sigdir(Some((-7, 0)), (700, 728), e), (-7, 0, 700, 728), "sola yaslı pencere yerinde kalır");
        assert_eq!(ekrana_sigdir(Some((3000, -900)), (700, 500), e), (682, 0, 700, 500), "artık bağlı olmayan ekrandaki yer");
        assert_eq!(ekrana_sigdir(Some((-1900, 50)), (700, 500), (-1920, 0, 1920, 1040)), (-1900, 50, 700, 500), "soldaki ikinci ekran");
        // barın altında kalan yer sayılmaz: alt, üst, sol, sağ; bar başka ekrandaysa alan aynı
        let e = (0, 0, 1366, 768);
        for (s, y) in [((0, 668, 1366, 768), (0, 0, 1366, 702)), ((0, 0, 1366, 100), (0, 66, 1366, 702)), ((0, 0, 100, 768), (66, 0, 1300, 768)), ((1266, 0, 1366, 768), (0, 0, 1300, 768)), ((1366, 668, 2732, 768), e)] { assert_eq!(seritsiz(e, s), y, "{s:?}") }
    }
}
