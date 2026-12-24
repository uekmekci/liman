//! Pencere: Win32 penceresi + DirectComposition yüzeyi + görünüm.
//!
//! Pencere yordamı hiçbir uygulama kodu çalıştırmaz; iletileri olay kuyruğuna yazar, `dongu::isle` sırayla işler. Böylece iç içe
//! ileti (SetWindowPos → WM_SIZE gibi) ödünç alınmış durumu bozamaz.
use super::{ayar, aygit::*, ciz::*, dongu::{self, *}, girdi::*, tur::*};
use std::{any::Any, cell::{Cell, RefCell}, collections::{HashMap, HashSet, VecDeque}, marker::PhantomData, panic::{AssertUnwindSafe, catch_unwind}, rc::Rc};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::{Common::*, *}, DirectComposition::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*},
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
    Teker { x: f32, y: f32, dikey: f32, yatay: f32, ctrl: bool, shift: bool },
    /// Sanal tuş kodu. Metin kutusu odaktayken yazıya ait tuşlar buraya gelmez.
    Tus { tus: u16, ctrl: bool, shift: bool, alt: bool, tekrar: bool }, TusBirak { tus: u16 },
    Yazi(char),
    Odak(bool), Etkin(bool), Boyut, Tasindi, Kapat, Zaman(u32),
    Sistem(SistemOlay),
    /// `dinle` ile istenen ham ileti.
    Ileti { m: u32, w: usize, l: isize },
    /// Çekirdeğin kendi zamanlayıcısı (görünüme gelmez).
    IcZaman(usize),
}

/// Bir pencerenin içeriği. `ciz` her karede çağrılır: hem çizer hem etkileşimi okur.
pub trait Gorunum: Any {
    fn ciz(&mut self, c: &mut Ciz);
    /// true: olay işlendi, varsayılan davranış uygulanmasın.
    fn olay(&mut self, _o: &Olay, _p: &Pencere) -> bool { false }
}

struct Tuval { sc: IDXGISwapChain1, _hedef: IDCompositionTarget, gorsel: IDCompositionVisual, bit: Option<ID2D1Bitmap1>, w: i32, h: i32, nesil: u32 }

pub(super) struct Ic {
    h: isize,
    pub tur: Tur,
    kagit: bool,
    olcek: Cell<f32>, w: Cell<i32>, hh: Cell<i32>,
    kirli: Cell<bool>, pub(super) surer: Cell<bool>, gorunur: Cell<bool>, boyutlaniyor: Cell<bool>,
    en_az: (f32, f32), boyutlanir: bool,
    imlec: Cell<Imlec>,
    tuval: RefCell<Option<Tuval>>,
    kagit_bit: RefCell<Option<(ID2D1Bitmap1, i32, i32, u32)>>,
    girdi: RefCell<Girdi>,
    gorunum: RefCell<Option<Box<dyn Gorunum>>>,
    son_kare: Cell<f64>,
    dinlenen: RefCell<Vec<u32>>,
    izleniyor: Cell<bool>, vekil: Cell<u16>, son_fare: Cell<isize>,
    /// Simge durumunda; son başarılı sunum anı; `kaybol` sürüyor.
    simge: Cell<bool>, son_sunum: Cell<f64>, kapaniyor: Cell<bool>,
    /// Kare çizildi ama ekran meşguldü: yeniden çizmeden sunulacak.
    sunulacak: Cell<bool>,
    buyut: Cell<Kutu>,
    bolge_px: RefCell<Vec<(i32, i32, i32, i32, i32)>>,
    yerlesim: Cell<(i32, i32)>,
}
/// Arayüz iş parçacığındaki pencere tutamacı (ucuz kopya).
#[derive(Clone)]
pub struct Pencere(pub(super) Rc<Ic>);

thread_local! {
    static PENCERELER: RefCell<HashMap<isize, Pencere>> = Default::default();
    static OLAYLAR: RefCell<VecDeque<(isize, Olay)>> = Default::default();
    static KAGIT_NO: Cell<isize> = const { Cell::new(-1000) };
    static CIZILIYOR: Cell<bool> = const { Cell::new(false) };
}

/// Başka iş parçacığından pencerenin görünümüne iş gönderme tutamacı. Pencere kapandıysa iş düşer.
pub struct Posta<V> { h: isize, _v: PhantomData<fn(V)> }
impl<V> Clone for Posta<V> { fn clone(&self) -> Self { *self } }
impl<V> Copy for Posta<V> {}
impl<V: Gorunum> Posta<V> {
    /// `f`, arayüz iş parçacığında görünümle çalışır; ardından pencere yeniden çizilir.
    pub fn gonder(&self, f: impl FnOnce(&mut V, &Pencere) + Send + 'static) { let h = self.h; ui(move || { if let Some(p) = bul(h) { p.ile::<V, _>(f); p.yenile(); } }) }
    pub fn pencere(&self) -> Option<Pencere> { bul(self.h) }
}

pub(super) fn bul(h: isize) -> Option<Pencere> { PENCERELER.with(|p| p.borrow().get(&h).cloned()) }
/// Açık bütün pencereler (sınama ve genel yenileme için).
pub fn pencereler() -> Vec<Pencere> { PENCERELER.with(|p| p.borrow().values().cloned().collect()) }
/// Görünümü V olan ilk pencere.
pub fn bul_tur<V: Gorunum>() -> Option<Pencere> { pencereler().into_iter().find(|p| p.0.gorunum.try_borrow().is_ok_and(|g| g.as_ref().is_some_and(|g| (g.as_ref() as &dyn Any).is::<V>()))) }
/// Tema değişti gibi: hepsini yeniden çiz.
pub fn hepsini_yenile() { for p in pencereler() { p.yenile() } }

/// Pencere başka sanal masaüstünden geri geldi: o sırada değişmişse eski görüntüsü kalmasın (Windows bunu iletiyle bildirmez).
fn gorunme_kancasi() {
    use windows::Win32::UI::Accessibility::*;
    extern "system" fn geldi(_: HWINEVENTHOOK, _: u32, h: HWND, nesne: i32, _: i32, _: u32, _: u32) { if nesne == 0 { let h = h.0 as isize; birazdan(move || if let Some(p) = bul(h) { p.yenile() }) } }
    static BIR: std::sync::Once = std::sync::Once::new();
    BIR.call_once(|| unsafe { SetWinEventHook(EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED, None, Some(geldi), std::process::id(), 0, WINEVENT_OUTOFCONTEXT); });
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
            let h = KAGIT_NO.get() - 1; KAGIT_NO.set(h);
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
        let p = Pencere(Rc::new(Ic { h, tur: a.tur, kagit, olcek: Cell::new(olcek), w: Cell::new(w), hh: Cell::new(hh), kirli: Cell::new(true), surer: Cell::new(false), gorunur: Cell::new(false), boyutlaniyor: Cell::new(false), en_az: a.en_az, boyutlanir: a.boyutlanir, imlec: Cell::new(Imlec::Ok), tuval: RefCell::new(None), kagit_bit: RefCell::new(None), girdi: RefCell::new(Girdi::yeni(canlandirma_kapali())), gorunum: RefCell::new(Some(Box::new(v))), son_kare: Cell::new(0.0), dinlenen: Default::default(), izleniyor: Cell::new(false), vekil: Cell::new(0), son_fare: Cell::new(-1), simge: Cell::new(false), son_sunum: Cell::new(-1.0), kapaniyor: Cell::new(false), sunulacak: Cell::new(false), buyut: Cell::new(Kutu::default()), bolge_px: Default::default(), yerlesim: Cell::new(a.yer.unwrap_or((0, 0))) }));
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
                    let mo = p.ekran_px();
                    let (x, y) = a.yer.unwrap_or((mo.0 + (mo.2 - gw) / 2, mo.1 + (mo.3 - gh) / 2));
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
    pub fn tur(&self) -> Tur { self.0.tur }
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

    /// Önce çizer, sonra gösterir: boş kare görünmez.
    pub fn goster(&self) {
        if self.0.gorunur.replace(true) { self.yenile(); return }
        self.0.son_kare.set(0.0);
        if !aygit_gecerli() { aygit_yenile() } // gizliyken aygıt ölmüş olabilir
        self.ciz_kare();
        if self.0.kagit { return }
        unsafe {
            let k = if self.0.tur == Tur::Normal { SW_SHOW } else { SW_SHOWNOACTIVATE };
            let _ = ShowWindow(self.hwnd(), k);
            if self.0.tur == Tur::Katman || self.0.tur == Tur::Panel { let _ = SetWindowPos(self.hwnd(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            // odak ilk kareden sonra ayrı bir turda alınır: yavaş giriş yöntemleri (IME) açılışı bekletmesin
            if self.0.tur == Tur::Panel { let p = self.clone(); birazdan(move || if p.gorunur() { let _ = SetForegroundWindow(p.hwnd()); }) }
        }
    }
    pub fn gizle(&self) {
        if !self.0.gorunur.replace(false) { return }
        self.0.surer.set(false);
        if !self.0.kagit { unsafe { let _ = ShowWindow(self.hwnd(), SW_HIDE); } }
        self.0.kapaniyor.set(false);
        self.yuzey_birak();
        super::ipucu::gizle(self);
    }
    /// Görünmeyen pencere çizim belleği tutmaz.
    fn yuzey_birak(&self) { if self.0.tuval.borrow_mut().take().is_some() { if let Ok(ay) = aygit() { ay.bosalt() } } }
    /// İpucu durumuna dokunmadan gizler (balonun kendisi için).
    pub(super) fn gizle_sessiz(&self) { if self.0.gorunur.replace(false) { self.0.surer.set(false); if !self.0.kagit { unsafe { let _ = ShowWindow(self.hwnd(), SW_HIDE); } } } }
    pub fn kapat(&self) {
        super::ipucu::gizle(self);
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
    pub fn one_getir(&self) {
        if self.0.kagit { return }
        unsafe { if IsIconic(self.hwnd()).as_bool() { let _ = ShowWindow(self.hwnd(), SW_RESTORE); } let _ = SetForegroundWindow(self.hwnd()); }
    }
    pub fn uste_al(&self) { self.sirala(HWND_TOPMOST) }
    pub fn alta(&self) { self.sirala(HWND_BOTTOM) }
    fn sirala(&self, s: HWND) { if !self.0.kagit { unsafe { let _ = SetWindowPos(self.hwnd(), Some(s), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }

    /// Yer ve boyut (piksel; boyut içerik boyutudur).
    pub fn yerlestir(&self, x: i32, y: i32, w: i32, h: i32) {
        let degisti = (w, h) != self.boyut_px();
        if degisti && self.0.gorunur.get() && self.0.gorunum.try_borrow_mut().is_err() { let p = self.clone(); return birazdan(move || p.yerlestir(x, y, w, h)) } // boş kare görünmesin
        self.0.yerlesim.set((x, y));
        self.0.w.set(w.max(1)); self.0.hh.set(h.max(1));
        if degisti { self.0.kirli.set(true); if self.0.gorunur.get() { self.ciz_kare() } }
        if !self.0.kagit { unsafe { let _ = SetWindowPos(self.hwnd(), None, x, y, w.max(1), h.max(1), SWP_NOZORDER | SWP_NOACTIVATE); } }
    }
    /// Sol üst köşe (piksel).
    pub fn yer(&self) -> (i32, i32) { if self.0.kagit { return self.0.yerlesim.get() } let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.hwnd(), &mut r); } (r.left, r.top) }
    /// Klavye odağı kodla taşındı (ok tuşlarıyla liste): ekran okuyucuya bildirir.
    pub fn odak_duyur(&self) { super::erisim::odak_degisti(self) }
    /// Pencerenin bulunduğu ekran (piksel): x, y, en, boy.
    pub fn ekran_px(&self) -> (i32, i32, i32, i32) { ekran(self.hwnd()).0 }
    pub fn calisma_px(&self) -> (i32, i32, i32, i32) { ekran(self.hwnd()).1 }
    /// Yerel DIP kutusunun ekran pikselindeki yeri.
    pub fn ekranda(&self, k: Kutu) -> (i32, i32, i32, i32) { let (x, y) = self.yer(); let o = self.olcek(); let (ox, oy) = if self.0.tur == Tur::Normal && !self.0.kagit { let mut p = POINT::default(); unsafe { let _ = ClientToScreen(self.hwnd(), &mut p); } (p.x, p.y) } else { (x, y) }; (ox + (k.x * o).round() as i32, oy + (k.y * o).round() as i32, (k.w * o).round() as i32, (k.h * o).round() as i32) }
    pub fn kaplandi(&self) -> bool { !self.0.kagit && unsafe { IsZoomed(self.hwnd()).as_bool() } }
    pub fn kucult(&self) { if !self.0.kagit { unsafe { let _ = ShowWindow(self.hwnd(), SW_MINIMIZE); } } }
    pub fn kapla_degis(&self) { if !self.0.kagit { unsafe { let _ = ShowWindow(self.hwnd(), if self.kaplandi() { SW_RESTORE } else { SW_MAXIMIZE }); } } }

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
        // kapanırken yeniden açıldıysa eski zamanlayıcı gizlemesin
        if self.0.kapaniyor.replace(false) && !self.0.kagit { unsafe { let _ = KillTimer(Some(self.hwnd()), Z_KAYBOL); } }
        self.goster();
        self.hareket(dx, dy, 0.0, 1.0, ms, false)
    }
    /// Kapanış: (dx, dy) yönüne kayıp saydamlaşır, sonra gizlenir.
    pub fn kaybol(&self, dx: f32, dy: f32, ms: u32) {
        if !self.gorunur() { return }
        if self.0.kagit || self.0.girdi.try_borrow().is_ok_and(|g| g.sakin) { self.gizle(); return }
        self.0.kapaniyor.set(true);
        self.hareket(dx, dy, 1.0, 0.0, ms, true);
        unsafe { SetTimer(Some(self.hwnd()), Z_KAYBOL, ms + 8, None); }
    }
    fn hareket(&self, dx: f32, dy: f32, a0: f32, a1: f32, ms: u32, cikis: bool) {
        if self.0.kagit || self.0.girdi.try_borrow().is_ok_and(|g| g.sakin) { return }
        let t = self.0.tuval.borrow();
        let (Some(t), Ok(ay)) = (t.as_ref(), aygit()) else { return };
        let (sn, o) = (ms as f64 / 1000.0, self.olcek());
        let r = || -> Result<()> { unsafe {
            // kübik yavaşlama: v(1-t)³ açılımı; çıkışta tersine hızlanma
            let egri = |bas: f32, son: f32| -> Result<IDCompositionAnimation> {
                let a = ay.dc.CreateAnimation()?;
                let f = bas - son;
                let s = sn as f32;
                if cikis { a.AddCubic(0.0, bas, 0.0, 0.0, -f / (s * s * s))?; } else { a.AddCubic(0.0, bas, -3.0 * f / s, 3.0 * f / (s * s), -f / (s * s * s))?; }
                a.End(sn, son)?;
                Ok(a)
            };
            let (x, y) = (dx * o, dy * o);
            let (bx, by, sx, sy) = if cikis { (0.0, 0.0, x, y) } else { (x, y, 0.0, 0.0) };
            if dx != 0.0 { t.gorsel.SetOffsetX(&egri(bx, sx)?)?; } else { t.gorsel.SetOffsetX2(0.0)?; }
            if dy != 0.0 { t.gorsel.SetOffsetY(&egri(by, sy)?)?; } else { t.gorsel.SetOffsetY2(0.0)?; }
            let g = ay.dc.CreateEffectGroup()?;
            // çıkışta saydamlık doğrusal: hızlanan eğri önce takılmış gibi durur
            let sd = if cikis { let a = ay.dc.CreateAnimation()?; a.AddCubic(0.0, a0, (a1 - a0) / sn as f32, 0.0, 0.0)?; a.End(sn, a1)?; a } else { egri(a0, a1)? };
            g.SetOpacity(&sd)?;
            t.gorsel.SetEffect(&g)?;
            ay.dc.Commit()
        } };
        let _ = r();
    }

    // ---------- çizim
    fn hedef(&self, ay: &Aygit) -> Result<ID2D1Bitmap1> {
        let (w, h) = (self.0.w.get().max(1), self.0.hh.get().max(1));
        let oz = |o| D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() };
        unsafe {
            if self.0.kagit {
                let mut k = self.0.kagit_bit.borrow_mut();
                if let Some((b, kw, kh, n)) = &*k { if (*kw, *kh, *n) == (w, h, nesil()) { return Ok(b.clone()) } }
                let b = ay.g.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, None, 0, &oz(D2D1_BITMAP_OPTIONS_TARGET))?;
                *k = Some((b.clone(), w, h, nesil()));
                return Ok(b);
            }
            let mut t = self.0.tuval.borrow_mut();
            if t.as_ref().is_some_and(|t| t.nesil != nesil()) { *t = None }
            if t.is_none() {
                let sc = ay.fab.CreateSwapChainForComposition(&ay.d3d, &DXGI_SWAP_CHAIN_DESC1 { Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None::<&IDXGIOutput>)?;
                let hd = ay.dc.CreateTargetForHwnd(self.hwnd(), true)?;
                let v = ay.dc.CreateVisual()?;
                v.SetContent(&sc)?;
                hd.SetRoot(&v)?;
                ay.dc.Commit()?;
                *t = Some(Tuval { sc, _hedef: hd, gorsel: v, bit: None, w, h, nesil: nesil() });
            }
            let t = t.as_mut().unwrap();
            if (t.w, t.h) != (w, h) {
                t.bit = None;
                ay.g.SetTarget(None::<&ID2D1Image>);
                t.sc.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                (t.w, t.h) = (w, h);
            }
            if t.bit.is_none() { t.bit = Some(ay.g.CreateBitmapFromDxgiSurface(&t.sc.GetBuffer::<IDXGISurface>(0)?, Some(&oz(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?) }
            Ok(t.bit.clone().unwrap())
        }
    }

    /// Şu an çizmenin anlamı var mı: gizli, simge durumunda, başka sanal masaüstünde ya da ekran kapalıyken yok.
    fn cizilir(&self) -> bool {
        let i = &self.0;
        if i.kagit { return true }
        if !i.gorunur.get() || i.simge.get() || !ekran_acik() { return false }
        if i.tur != Tur::Normal { return true }
        let mut v = 0u32;
        unsafe { let _ = DwmGetWindowAttribute(self.hwnd(), DWMWA_CLOAKED, &mut v as *mut _ as _, 4); }
        v == 0
    }
    /// Bir kare çizer ve ekrana verir. Çizilemiyorsa pencere kirli kalır, sırası gelince çizilir.
    pub fn ciz_kare(&self) {
        let i = &self.0;
        i.kirli.set(true);
        // çizim bağlamı ortaktır: bir pencere çizilirken başkası çizilemez, sırasını bekler
        if CIZILIYOR.get() || !self.cizilir() || i.girdi.try_borrow_mut().is_err() || i.gorunum.try_borrow_mut().is_err() { return }
        CIZILIYOR.set(true);
        struct Bitti;
        impl Drop for Bitti { fn drop(&mut self) { CIZILIYOR.set(false) } }
        let bitti = Bitti;
        i.kirli.set(false);
        i.sunulacak.set(false);
        let sonuc = self.ciz_dene();
        drop(bitti);
        match sonuc {
            Ok(()) => {}
            Err(h) if h.code() == DXGI_ERROR_WAS_STILL_DRAWING => { i.sunulacak.set(true); BEKLETILEN.set(BEKLETILEN.get() + 1); i.son_sunum.set(dongu::zaman()); kare_iste(); return } // sıradaki karede
            Err(h) if kayip(h.code()) => return aygit_kaybi(h.code()),
            Err(h) => {
                // bozuk bir görünüm aygıt kaybı değildir: bir kez yaz, aygıtı tut
                thread_local! { static YAZILDI: RefCell<HashSet<i32>> = Default::default(); }
                if YAZILDI.with(|y| y.borrow_mut().insert(h.code().0)) { ayar::kaydet_satir("hata.txt", &format!("çizim: {h}")) }
                if h.code() == DXGI_ERROR_INVALID_CALL { self.yuzey_birak() }
                return;
            }
        }
        if !i.kagit { i.son_sunum.set(dongu::zaman()) }
        let Ok(g) = i.girdi.try_borrow() else { return };
        i.imlec.set(g.imlec());
        let ip = g.ipucu.clone();
        drop(g);
        if (i.surer.get() || i.kirli.get()) && !i.kagit { kare_iste() }
        super::ipucu::guncelle(self, ip);
    }

    /// Hazır kareyi sunar (çizmeden).
    fn sun(&self) { let i = &self.0; let s = i.tuval.borrow().as_ref().map(|t| unsafe { t.sc.Present(0, DXGI_PRESENT_DO_NOT_WAIT) }); i.son_sunum.set(dongu::zaman()); if s == Some(DXGI_ERROR_WAS_STILL_DRAWING) { kare_iste() } else { i.sunulacak.set(false); if i.surer.get() { kare_iste() } } }

    fn ciz_dene(&self) -> Result<()> {
        let i = &self.0;
        let ay = aygit()?;
        onbellek_kare();
        let hedef = self.hedef(&ay)?;
        let (z, o) = (dongu::zaman(), self.olcek());
        let dt = if i.surer.get() && i.son_kare.get() > 0.0 { (z - i.son_kare.get()).clamp(0.001, 0.05) as f32 } else { 1.0 / 60.0 };
        i.son_kare.set(z);
        let (w, h) = self.boyut();
        let (mut gi, mut go) = (i.girdi.borrow_mut(), i.gorunum.borrow_mut());
        let Some(v) = go.as_mut() else { return Ok(()) };
        unsafe {
            ay.g.SetTarget(&hedef);
            ay.g.SetDpi(96.0 * o, 96.0 * o);
            ay.g.BeginDraw();
            ay.g.SetTransform(&windows_numerics::Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 });
            ay.g.Clear(Some(&Renk::YOK.d2()));
        }
        gi.basla();
        let mut c = Ciz::yeni(ay.clone(), self, &mut gi, kutu(0.0, 0.0, w, h), o, z, dt);
        korumali("çizim", || v.ciz(&mut c));
        let (surer, sonraki) = (c.surer, c.sonraki);
        drop(c);
        let sonuc = unsafe { let s = ay.g.EndDraw(None, None); ay.g.SetTarget(None::<&ID2D1Image>); s };
        i.surer.set(surer);
        if gi.bitir() { i.kirli.set(true) }
        sonuc?;
        if !i.kagit {
            if let Some(ms) = sonraki { unsafe { SetTimer(Some(self.hwnd()), Z_SONRA, ms.max(10), None); } }
            if let Some(t) = &*i.tuval.borrow() { unsafe { t.sc.Present(0, DXGI_PRESENT_DO_NOT_WAIT).ok()?; } }
            super::aygit::acildi();
        }
        Ok(())
    }

    /// Son çizilen karenin pikselleri (yalnız sınama kipinde).
    pub fn goruntu(&self) -> Option<Resim> {
        self.ciz_kare();
        let k = self.0.kagit_bit.borrow();
        let (b, w, h, _) = k.as_ref()?;
        let ay = aygit().ok()?;
        unsafe {
            let o = ay.g.CreateBitmap(D2D_SIZE_U { width: *w as u32, height: *h as u32 }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() }).ok()?;
            o.CopyFromBitmap(None, b, None).ok()?;
            let m = o.Map(D2D1_MAP_OPTIONS_READ).ok()?;
            let mut v = vec![0u8; (*w * *h * 4) as usize];
            for y in 0..*h as usize { std::ptr::copy_nonoverlapping(m.bits.add(y * m.pitch as usize), v.as_mut_ptr().add(y * *w as usize * 4), *w as usize * 4) }
            let _ = o.Unmap();
            // Windows bölge dışını göstermez: sınama görüntüsü de göstermesin
            let bolge = self.0.bolge_px.borrow();
            if !bolge.is_empty() {
                let icinde = |x: i32, y: i32| bolge.iter().any(|&(a, b, s, l, c)| { if x < a || y < b || x >= s || y >= l { return false } let r = c / 2; let (dx, dy) = ((a + r - x - 1).max(x - (s - r)).max(0) as f32, (b + r - y - 1).max(y - (l - r)).max(0) as f32); dx * dx + dy * dy <= (r * r) as f32 });
                for y in 0..*h { for x in 0..*w { if !icinde(x, y) { let i = ((y * *w + x) * 4) as usize; v[i..i + 4].fill(0) } } }
            }
            Some(Resim::yeni(*w as u32, *h as u32, v))
        }
    }

    // ---------- olay işleme
    fn gorunum_olay(&self, o: &Olay) -> bool {
        let Ok(mut g) = self.0.gorunum.try_borrow_mut() else { return false };
        let Some(v) = g.as_mut() else { return false };
        korumali("olay", || v.olay(o, self)).unwrap_or(false)
    }
    pub(super) fn olay_isle(&self, o: Olay) {
        let i = &self.0;
        match &o {
            Olay::FareGit { x, y } => {
                if self.gorunum_olay(&o) { return }
                let d = i.girdi.try_borrow_mut().map(|mut g| { let d = g.fare_geldi(*x, *y); i.imlec.set(g.imlec()); d }).unwrap_or(false);
                if d { self.yenile() }
            }
            Olay::FareCikti => { self.gorunum_olay(&o); if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.fare_gitti()) { self.yenile() } super::ipucu::gizle(self); }
            Olay::Bas { d, x, y, adet } => {
                super::ipucu::gizle(self);
                if self.gorunum_olay(&o) { return }
                if let Ok(mut g) = i.girdi.try_borrow_mut() { g.bas(*d, *x, *y, *adet) }
                self.ciz_kare(); // basma aynı anda okunsun
                self.yenile();
            }
            Olay::Birak { d, x, y } => {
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
                super::ipucu::gizle(self);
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
                else if (v == VK_RETURN || v == VK_SPACE) && !*tekrar && !*ctrl && !*alt && i.girdi.try_borrow_mut().is_ok_and(|mut g| g.klavyeyle && g.odak_tikla()) { self.ciz_kare(); self.yenile() }
            }
            Olay::Yazi(k) => {
                if i.girdi.try_borrow_mut().is_ok_and(|mut g| g.metne_yazi(*k)) { self.ciz_kare(); self.yenile(); return }
                if self.gorunum_olay(&o) { self.yenile() }
            }
            Olay::Kapat => { if !self.gorunum_olay(&o) { self.kapat() } }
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

/// Windows'un "metin boyutu" ayarı (1-1,5): bütün arayüz birlikte büyür.
pub fn yazi_olcegi() -> f32 {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (100u32, 4u32);
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)); }
    v.clamp(100, 150) as f32 / 100.0
}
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

/// Kuyruktaki pencere olaylarını işler. İşlenen olduysa true.
pub(super) fn olaylari_isle() -> bool {
    let mut n = 0;
    while let Some((h, o)) = OLAYLAR.with(|q| q.borrow_mut().pop_front()) { if let Some(p) = bul(h) { p.olay_isle(o) } n += 1; if n > 256 { break } }
    n > 0
}
pub(super) fn olay_var() -> bool { OLAYLAR.with(|q| !q.borrow().is_empty()) }
/// Kirli pencereleri çizer. `kapi`: bir pencere ekran yenilemesinden sık çizilmez, sırasını kare saatine bırakır (1000 Hz fare işlemciyi yakmasın).
pub(super) fn kirlileri_ciz(kapi: bool) {
    let sinama = super::sinamada();
    let aralik = KARE_ARALIK.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6;
    for _ in 0..if sinama { 3 } else { 1 } {
        let mut l: Vec<_> = pencereler().into_iter().filter(|p| (p.0.kirli.get() || p.0.sunulacak.get()) && p.cizilir()).collect();
        l.sort_by(|a, b| a.0.son_sunum.get().total_cmp(&b.0.son_sunum.get())); // en uzun bekleyen önce
        let (bas, mut n, b0) = (std::time::Instant::now(), 0, bekletilen());
        for p in l {
            if kapi && !sinama && dongu::zaman() - p.0.son_sunum.get() < aralik - 0.001 { kare_iste(); continue }
            if p.0.kirli.get() { p.ciz_kare(); n += 1 } else { p.sun() }
        }
        if n > 0 { kare_suresi(bas.elapsed().as_micros() as u64, bekletilen() != b0) }
    }
}
/// Kare saati: süren canlandırmaları ilerletir.
pub(super) fn canlananlari_isaretle() { for p in pencereler() { if p.0.surer.get() { p.0.kirli.set(true) } } }
pub(super) fn sistem_olayi(o: SistemOlay) { for p in pencereler() { kuyruga(p.0.h, Olay::Sistem(o)) } }

fn kayip(k: HRESULT) -> bool { matches!(k, DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET | DXGI_ERROR_DEVICE_HUNG | DXGI_ERROR_DRIVER_INTERNAL_ERROR | D2DERR_RECREATE_TARGET) }
/// Çizim aygıtı hâlâ geçerli mi? (WARP'ta kayıp hiçbir hata koduyla bildirilmez.)
fn aygit_gecerli() -> bool { super::sinamada() || aygit().is_ok_and(|a| unsafe { a.dc.CheckDeviceState() }.is_ok_and(|b| b.as_bool())) }
pub(super) fn aygit_denetle() { if aygit_gecerli() { hepsini_yenile() } else { aygit_yenile() } }
/// Aygıtı beklemeden baştan kurar (uykudan dönüş, DWM yeniden başladı): 5-9 ms, kuşkulu her durumda ucuz sigorta.
pub(super) fn aygit_yenile() { if super::sinamada() { return } for p in pencereler() { *p.0.tuval.borrow_mut() = None; p.0.kirli.set(true); } aygit_birak(); if aygit().is_err() { aygit_kaybi(DXGI_ERROR_DEVICE_REMOVED) } }
thread_local! { static BEKLETILEN: Cell<u32> = const { Cell::new(0) }; }
/// Tanı: ekran meşgul olduğu için sıradaki kareye kalan sunum sayısı.
pub fn bekletilen() -> u32 { BEKLETILEN.get() }
/// Tanı: aygıt kaybını taklit eder.
pub fn aygit_kaybi_dene() { birazdan(|| aygit_kaybi(DXGI_ERROR_DEVICE_REMOVED)) }
/// Çizim aygıtı gitti (DWM yeniden başladı, oturum değişti): her şeyi bırak, artan aralarla yeniden kur, bütün pencereleri çiz.
fn aygit_kaybi(k: HRESULT) {
    thread_local! { static BEKLIYOR: Cell<bool> = const { Cell::new(false) }; }
    if BEKLIYOR.replace(true) { return }
    ayar::kaydet_satir("hata.txt", &format!("çizim aygıtı yenileniyor: {:08X}", k.0));
    for p in pencereler() { *p.0.tuval.borrow_mut() = None; p.0.kirli.set(true); }
    aygit_birak();
    fn dene(kez: u32) {
        let ms = [350, 100, 200, 400, 800].get(kez as usize).copied().unwrap_or(5000);
        sonra(ms, move || if aygit().is_ok() { BEKLIYOR.set(false); hepsini_yenile() } else { dene(kez + 1) });
    }
    dene(0);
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
    let a = match i { Imlec::Ok => IDC_ARROW, Imlec::El => IDC_ARROW, Imlec::Yazi => IDC_IBEAM, Imlec::YatayBoyut => IDC_SIZEWE, Imlec::DikeyBoyut => IDC_SIZENS, Imlec::CaprazBoyut => IDC_SIZENWSE, Imlec::CaprazBoyut2 => IDC_SIZENESW, Imlec::Arti => IDC_CROSS, Imlec::Tasi => IDC_SIZEALL, Imlec::Bekle => IDC_APPSTARTING, Imlec::Yasak => IDC_NO };
    unsafe { if let Ok(c) = LoadCursorW(None, a) { SetCursor(Some(c)); } }
}

extern "system" fn islem(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { catch_unwind(AssertUnwindSafe(|| islem_ic(h, m, w, l))).unwrap_or(LRESULT(0)) }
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
    if i.dinlenen.borrow().contains(&m) { at(Olay::Ileti { m, w: w.0, l: l.0 }) }
    unsafe {
        match m {
            WM_MOUSEMOVE => {
                if !i.izleniyor.replace(true) { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
                // pencere duran farenin altında açılınca da gelir: yer değişmediyse sayma
                if i.son_fare.replace(l.0) != l.0 || w.0 != 0 { let (x, y) = xy(l); at(Olay::FareGit { x, y }) }
            }
            WM_MOUSELEAVE => { i.izleniyor.set(false); i.son_fare.set(-1); at(Olay::FareCikti) }
            WM_NCMOUSEMOVE if normal => { let (x, y) = ekrandan(l); at(Olay::FareGit { x, y }); let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }); return DefWindowProcW(h, m, w, l) }
            WM_NCMOUSELEAVE => at(Olay::FareCikti),
            WM_NCLBUTTONDOWN if normal && w.0 as u32 == HTMAXBUTTON => { SetCapture(h); let (x, y) = ekrandan(l); at(Olay::Bas { d: Dugme::Sol, x, y, adet: 1 }) }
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
                let _ = ReleaseCapture();
                let (x, y) = xy(l);
                let d = match m { WM_LBUTTONUP => Dugme::Sol, WM_RBUTTONUP => Dugme::Sag, WM_MBUTTONUP => Dugme::Orta, _ => if (w.0 >> 16) as u16 == 1 { Dugme::Geri } else { Dugme::Ileri } };
                at(Olay::Birak { d, x, y });
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => { let (x, y) = ekrandan(l); let d = ((w.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0; at(Olay::Teker { x, y, dikey: if m == WM_MOUSEWHEEL { d } else { 0.0 }, yatay: if m == WM_MOUSEHWHEEL { d } else { 0.0 }, ctrl: tus(VK_CONTROL), shift: tus(VK_SHIFT) }) }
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
            WM_SYSCHAR => {} // Alt+harf bip sesi çıkarmasın
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) { i.vekil.set(u) } else {
                    let k = if (0xDC00..0xE000).contains(&u) { char::decode_utf16([i.vekil.get(), u]).next().and_then(|r| r.ok()) } else { char::from_u32(u as u32) };
                    if let Some(k) = k.filter(|k| !k.is_control()) { at(Olay::Yazi(k)) }
                }
            }
            WM_SETFOCUS | WM_KILLFOCUS => at(Olay::Odak(m == WM_SETFOCUS)),
            WM_CAPTURECHANGED => { if l.0 != id { if let Ok(mut g) = i.girdi.try_borrow_mut() { if g.basili != 0 && !tus(VK_LBUTTON) && !OLAYLAR.with(|q| q.borrow().iter().any(|(k, o)| *k == id && matches!(o, Olay::Birak { .. }))) { g.birak_iptal() } } } }
            WM_ACTIVATE => { at(Olay::Etkin(w.0 & 0xFFFF != 0)); return DefWindowProcW(h, m, w, l) }
            WM_MOUSEACTIVATE if matches!(i.tur, Tur::Katman | Tur::Masaustu) => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => { if (l.0 & 0xFFFF) as u32 == HTCLIENT { imlec_kur(i.imlec.get()); return LRESULT(1) } return DefWindowProcW(h, m, w, l) }
            WM_GETOBJECT if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId => return super::erisim::yanitla(h, w, l),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                // ValidateRect yetmez: hiç gösterilmemiş saydam (katmanlı) pencerenin bölgesi kirli kalır, ileti saniyede 200 bin kez döner, zamanlayıcılar durur
                let mut b = PAINTSTRUCT::default();
                BeginPaint(h, &mut b);
                let _ = EndPaint(h, &b);
                match aygit() { Ok(ay) if ay.dc.CheckDeviceState().is_ok_and(|b| b.as_bool()) => p.yenile(), _ => birazdan(|| aygit_kaybi(DXGI_ERROR_DEVICE_REMOVED)) }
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
                    if (nw, nh) != (i.w.get(), i.hh.get()) || normal { i.w.set(nw.max(1)); i.hh.set(nh.max(1)); at(Olay::Boyut); if i.boyutlaniyor.get() { isle() } }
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
            WM_DESTROY => { PENCERELER.with(|k| k.borrow_mut().remove(&id)); }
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
            WM_GETMINMAXINFO => { let b = &mut *(l.0 as *mut MINMAXINFO); if normal { b.ptMinTrackSize = POINT { x: (i.en_az.0 * o) as i32, y: (i.en_az.1 * o) as i32 } } }
            _ => return DefWindowProcW(h, m, w, l),
        }
    }
    LRESULT(0)
}

impl Ciz<'_> {
    /// Ekranı kapla düğmesinin yeri: Windows 11'in yerleşim önerileri (Snap) bu düğmede açılsın.
    pub fn buyut_dugmesi(&mut self, k: Kutu) { self.p.0.buyut.set(k) }
}
