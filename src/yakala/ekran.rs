//! Ekranların dondurulmuş resmi ve imlecin altındaki pencereyi bulmak için pencere yerleri. Hepsi sanal masaüstü pikselinde.
use std::sync::Arc;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::*,
};

/// Tam sayı dikdörtgen (sanal masaüstü pikseli; birincilin solundaki ekranlar eksi).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Px { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
pub const fn px(x: i32, y: i32, w: i32, h: i32) -> Px { Px { x, y, w, h } }
impl Px {
    pub fn sag(&self) -> i32 { self.x + self.w }
    pub fn alt(&self) -> i32 { self.y + self.h }
    pub fn bos(&self) -> bool { self.w <= 0 || self.h <= 0 }
    pub fn icinde(&self, x: i32, y: i32) -> bool { x >= self.x && x < self.sag() && y >= self.y && y < self.alt() }
    pub fn kesisim(&self, o: &Px) -> Px { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); px(x, y, (self.sag().min(o.sag()) - x).max(0), (self.alt().min(o.alt()) - y).max(0)) }
    pub fn birlesim(&self, o: &Px) -> Px { if self.bos() { return *o } if o.bos() { return *self } let (x, y) = (self.x.min(o.x), self.y.min(o.y)); px(x, y, self.sag().max(o.sag()) - x, self.alt().max(o.alt()) - y) }
    /// İki köşeden (sırası önemsiz).
    pub fn koseler(a: (i32, i32), b: (i32, i32)) -> Px { px(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
    /// Boyutunu koruyarak `o`nun içine alır.
    pub fn icine_al(&self, o: &Px) -> Px { px(self.x.min(o.sag() - self.w).max(o.x), self.y.min(o.alt() - self.h).max(o.y), self.w.min(o.w), self.h.min(o.h)) }
}

enum Sahip { Dib(isize), #[cfg(test)] Bellek(#[allow(dead_code)] Vec<u8>) }
/// Bir ekranın pikselleri (BGRX, üstten alta). GDI'nin kendi belleği tutulur: 4K'da 33 MB'lık fazladan kopya olmaz.
pub struct Goruntu { pub en: i32, pub boy: i32, bit: *const u8, sahip: Sahip }
// pikseller GdiFlush'tan sonra bir daha yazılmaz
unsafe impl Send for Goruntu {}
unsafe impl Sync for Goruntu {}
impl Goruntu {
    #[cfg(test)] pub fn bellekten(en: i32, boy: i32, v: Vec<u8>) -> Arc<Goruntu> { assert_eq!(v.len(), (en * boy * 4) as usize); Arc::new(Goruntu { en, boy, bit: v.as_ptr(), sahip: Sahip::Bellek(v) }) }
    pub fn veri(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.bit, (self.en * self.boy * 4) as usize) } }
}
impl Drop for Goruntu { fn drop(&mut self) { match self.sahip { Sahip::Dib(h) => unsafe { let _ = DeleteObject(HBITMAP(h as _).into()); }, #[cfg(test)] Sahip::Bellek(_) => {} } } }

impl crate::cekirdek::ciz::Ham for Goruntu { fn boyut(&self) -> (u32, u32) { (self.en as u32, self.boy as u32) } fn veri(&self) -> &[u8] { Goruntu::veri(self) } }

/// Resim paylaşılır: çizici ve çıktıyı birleştiren iş parçacığı kopyalamadan okur.
#[derive(Clone)]
pub struct Ekran { pub yer: Px, pub olcek: f32, pub resim: Arc<Goruntu> }
impl Ekran {
    /// Sanal masaüstü noktasındaki renk (B, G, R).
    pub fn renk(&self, x: i32, y: i32) -> Option<[u8; 3]> { self.yer.icinde(x, y).then(|| { let i = (((y - self.yer.y) * self.resim.en + x - self.yer.x) * 4) as usize; let v = self.resim.veri(); [v[i], v[i + 1], v[i + 2]] }) }
}

/// Bağlı ekranların yeri, ölçeği ve aygıt adı. Yalnız sorgu, beklemez.
pub fn ekranlar() -> Vec<(Px, f32, [u16; 32])> {
    unsafe extern "system" fn f(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let liste = &mut *(l.0 as *mut Vec<(Px, f32, [u16; 32])>);
            let mut b = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
            if GetMonitorInfoW(m, &mut b as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = b.monitorInfo.rcMonitor;
                liste.push((px(r.left, r.top, r.right - r.left, r.bottom - r.top), dx as f32 / 96.0, b.szDevice));
            }
            TRUE
        }
    }
    let mut l = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(f), LPARAM(&mut l as *mut _ as isize)); }
    l
}

/// Bir ekranı kopyalar. CAPTUREBLT yok: gerçek fare imlecini yanıp söndürür; DWM saydam pencereleri zaten birleştirmiştir.
fn kopyala(yer: Px, aygit: &[u16; 32]) -> Option<Goruntu> {
    unsafe {
        let dc = CreateDCW(w!("DISPLAY"), PCWSTR(aygit.as_ptr()), None, None);
        if dc.is_invalid() { return None }
        let bellek = CreateCompatibleDC(Some(dc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: yer.w, biHeight: -yer.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bit = std::ptr::null_mut();
        let sonuc = CreateDIBSection(Some(bellek), &bi, DIB_RGB_COLORS, &mut bit, None, 0).ok().and_then(|dib| {
            let g = Goruntu { en: yer.w, boy: yer.h, bit: bit as _, sahip: Sahip::Dib(dib.0 as isize) };
            let eski = SelectObject(bellek, dib.into());
            let tamam = BitBlt(bellek, 0, 0, yer.w, yer.h, Some(dc), 0, 0, SRCCOPY).is_ok();
            let _ = GdiFlush();
            SelectObject(bellek, eski);
            tamam.then_some(g)
        });
        let _ = DeleteDC(bellek);
        let _ = DeleteDC(dc);
        sonuc
    }
}

/// Bütün ekranları dondurur. Kilit ekranında, yönetici izni sorulurken ya da kopan uzak oturumda boş döner.
pub fn dondur_esz() -> (Vec<Ekran>, Vec<Px>) {
    std::thread::scope(|s| {
        let p = s.spawn(pencereler_esz);
        let e = ekranlar().into_iter().filter_map(|(yer, olcek, ad)| Some(Ekran { yer, olcek, resim: Arc::new(kopyala(yer, &ad)?) })).collect();
        (e, p.join().unwrap_or_default())
    })
}

/// Görünen pencerelerin yeri, en üstteki önce. Yabancı pencereye ileti gönderilmez, takılmış program bekletmez.
fn pencereler_esz() -> Vec<Px> {
    unsafe extern "system" fn f(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let ust = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let var = |s: WINDOW_EX_STYLE| ust & s.0 != 0;
            // tıklama geçiren tuvaller ve etkinleşmeyen katmanlar (kendi barımız da) ekranı kaplar ama pencere değildir
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || var(WS_EX_LAYERED) && var(WS_EX_TRANSPARENT) || var(WS_EX_TOOLWINDOW) && var(WS_EX_NOACTIVATE) { return TRUE }
            let mut gizli = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut gizli as *mut _ as _, 4);
            if gizli != 0 { return TRUE }
            let mut ad = [0u16; 64];
            let n = GetClassNameW(h, &mut ad) as usize;
            if matches!(String::from_utf16_lossy(&ad[..n]).as_str(), "Progman" | "WorkerW" | "CEF-OSC-WIDGET") { return TRUE }
            let mut r = RECT::default();
            // GetWindowRect görünmez kenar payını da sayar
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() { let _ = GetWindowRect(h, &mut r); }
            let p = px(r.left, r.top, r.right - r.left, r.bottom - r.top);
            if p.w >= 8 && p.h >= 8 { (*(l.0 as *mut Vec<Px>)).push(p) }
            TRUE
        }
    }
    let mut l = Vec::new();
    unsafe { let _ = EnumWindows(Some(f), LPARAM(&mut l as *mut _ as isize)); }
    l
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn dikdortgen() {
        let a = Px::koseler((10, 50), (-30, 20));
        assert_eq!(a, px(-30, 20, 40, 30));
        assert!(a.icinde(-30, 20) && !a.icinde(10, 50));
        assert_eq!(a.kesisim(&px(0, 0, 100, 25)), px(0, 20, 10, 5));
        assert!(a.kesisim(&px(200, 0, 10, 10)).bos());
        assert_eq!(px(90, -5, 20, 20).icine_al(&px(0, 0, 100, 100)), px(80, 0, 20, 20));
        assert_eq!(a.birlesim(&px(100, 100, 1, 1)), px(-30, 20, 131, 81));
    }
    /// Yalnız boyut ve süre; pikseller okunmadan bırakılır.
    #[test] fn yakalama_hizi() {
        // yük altında (yanında derleme koşarken) tek ölçüm yanıltır: üç denemenin en iyisi
        let mut ms = u128::MAX;
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let (e, p) = dondur_esz();
            ms = ms.min(t.elapsed().as_millis());
            println!("{} ekran, {} pencere, {ms} ms", e.len(), p.len());
            for x in &e { assert!(x.yer.w > 0 && x.olcek >= 1.0 && x.resim.veri().len() == (x.yer.w * x.yer.h * 4) as usize) }
            if ms < 2000 { break }
        }
        assert!(ms < 2000);
    }
}
