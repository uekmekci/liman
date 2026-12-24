//! Çizim aygıtı: D3D11 (WARP) → Direct2D → DirectComposition, yanında DirectWrite.
//!
//! WARP (Windows'un yazılımsal çizicisi) bilinçli seçim: ekran kartı sürücüsüne bağımlılık yok, kurulumu ~20 ms, belleği ~5 MB
//! (sürücüyle ~350 ms / 53 MB). `--gpu` ile ekran kartı denenebilir. Aygıt arayüz iş parçacığına özeldir.
use super::tur::Renk;
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectComposition::*, DirectWrite::*, Dxgi::*, Imaging::*},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::*,
};

/// Aygıttan bağımsız, süreç boyunca yaşayan fabrikalar.
pub struct Fabrika {
    pub d2: ID2D1Factory1,
    pub dw: IDWriteFactory5,
    pub yuvarlak: ID2D1StrokeStyle1, // yuvarlak uçlu çizgi
    pub aile: IDWriteFontCollection1, // gömülü yazı tipleri
    sistem: IDWriteFontCollection,
    bicim: RefCell<HashMap<(u8, u32, u16, bool), IDWriteTextFormat>>,
}

/// Aygıta bağlı nesneler; aygıt kaybolursa toptan yenilenir.
pub struct Aygit {
    pub d3d: ID3D11Device,
    d3c: ID3D11DeviceContext,
    pub fab: IDXGIFactory2,
    pub g: ID2D1DeviceContext1,
    pub firca: ID2D1SolidColorBrush,
    pub dc: IDCompositionDevice,
    duraklar: RefCell<HashMap<Vec<u32>, ID2D1GradientStopCollection>>,
}

/// Yazı ailesi. `Baslik`: gömülü geometrik yazı (büyük rakamlar, başlıklar); `Govde`: sistemin arayüz yazısı.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aile { Govde = 0, Baslik = 1, Kod = 2 }

/// Gömülü yazı tipi (OFL): `varlik/` altında.
static YAZI_TIPLERI: &[&[u8]] = &[include_bytes!("../../varlik/Outfit.ttf")];
pub const BASLIK_AILE: PCWSTR = w!("Outfit");

thread_local! {
    static FABRIKA: RefCell<Option<Rc<Fabrika>>> = const { RefCell::new(None) };
    static AYGIT: RefCell<Option<Rc<Aygit>>> = const { RefCell::new(None) };
    static NESIL: Cell<u32> = const { Cell::new(0) };
}

pub fn fabrika() -> Rc<Fabrika> { fabrika_dene().expect("Direct2D / DirectWrite açılamadı") }
fn fabrika_dene() -> Result<Rc<Fabrika>> { FABRIKA.with(|f| { if let Some(v) = &*f.borrow() { return Ok(v.clone()) } let v = Rc::new(Fabrika::kur()?); *f.borrow_mut() = Some(v.clone()); Ok(v) }) }
/// Çizim açılabiliyor mu? Süreç başında bir kez: açılamıyorsa nedeni kullanıcıya söylenir.
pub fn dene() -> Result<()> { fabrika_dene()?; aygit().map(|_| ()) }
/// Aygıtın kaçıncı kez kurulduğu: önbellekler eski aygıtın nesnesini kullanmasın.
pub fn nesil() -> u32 { NESIL.get() }

pub fn aygit() -> Result<Rc<Aygit>> {
    AYGIT.with(|a| {
        if let Some(v) = &*a.borrow() { return Ok(v.clone()) }
        let v = Rc::new(Aygit::kur()?);
        NESIL.set(NESIL.get() + 1);
        *a.borrow_mut() = Some(v.clone());
        Ok(v)
    })
}

/// Aygıt kaybında (DWM yeniden başladı, sürücü güncellendi) çağrılır; bir sonraki çizim yenisini kurar.
pub fn aygit_birak() { AYGIT.with(|a| *a.borrow_mut() = None); }

impl Fabrika {
    fn kur() -> Result<Fabrika> {
        unsafe {
            let d2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let yuvarlak = d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            // gömülü yazı tipleri: bellekten yüklenir, kuruluma gerek yok
            let yukleyici = dw.CreateInMemoryFontFileLoader()?;
            dw.RegisterFontFileLoader(&yukleyici)?;
            let kurucu: IDWriteFontSetBuilder1 = dw.CreateFontSetBuilder()?;
            for v in YAZI_TIPLERI {
                let d = yukleyici.CreateInMemoryFontFileReference(&dw, v.as_ptr() as _, v.len() as u32, None::<&IUnknown>)?;
                kurucu.AddFontFile(&d)?;
            }
            let aile = dw.CreateFontCollectionFromFontSet(&kurucu.CreateFontSet()?)?;
            let mut sistem = None;
            dw.GetSystemFontCollection(false, &mut sistem as *mut _ as _, false)?;
            Ok(Fabrika { d2, dw, yuvarlak, aile, sistem: sistem.ok_or_else(Error::empty)?, bicim: Default::default() })
        }
    }

    fn var(&self, ad: PCWSTR) -> bool { unsafe { let (mut i, mut v) = (0, BOOL(0)); self.sistem.FindFamilyName(ad, &mut i, &mut v).is_ok() && v.as_bool() } }

    /// Yazı biçimi (önbellekli). Windows 10'da "Segoe UI Variable" yoktur, "Segoe UI" kullanılır.
    pub fn bicim(&self, aile: Aile, boyut: f32, kalin: u16, italik: bool) -> Result<IDWriteTextFormat> {
        let anahtar = (aile as u8, boyut.to_bits(), kalin, italik);
        if let Some(b) = self.bicim.borrow().get(&anahtar) { return Ok(b.clone()) }
        let sec = |adlar: &[PCWSTR]| adlar.iter().copied().find(|a| self.var(*a)).unwrap_or(w!("Segoe UI"));
        let (ad, kol): (PCWSTR, Option<IDWriteFontCollection>) = match aile {
            Aile::Baslik => (BASLIK_AILE, Some(self.aile.cast()?)),
            Aile::Kod => (sec(&[w!("Cascadia Mono"), w!("Consolas")]), None),
            Aile::Govde => (if boyut >= 20.0 { sec(&[w!("Segoe UI Variable Display")]) } else { sec(&[w!("Segoe UI Variable Text")]) }, None),
        };
        let stil = if italik { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        let b = unsafe { self.dw.CreateTextFormat(ad, kol.as_ref(), DWRITE_FONT_WEIGHT(kalin as i32), stil, DWRITE_FONT_STRETCH_NORMAL, boyut, w!("tr-TR"))? };
        self.bicim.borrow_mut().insert(anahtar, b.clone());
        Ok(b)
    }
}

impl Aygit {
    fn kur() -> Result<Aygit> {
        unsafe {
            let bayrak = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED;
            let dene = |tur| {
                let mut d: Option<ID3D11Device> = None;
                let mut c: Option<ID3D11DeviceContext> = None;
                D3D11CreateDevice(None::<&IDXGIAdapter>, tur, HMODULE::default(), bayrak, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).ok()?;
                d.zip(c)
            };
            let gpu = std::env::args().any(|a| a == "--gpu") || warp_cokuyor();
            let (d3d, d3c) = if gpu { dene(D3D_DRIVER_TYPE_HARDWARE).or_else(|| dene(D3D_DRIVER_TYPE_WARP)) } else { dene(D3D_DRIVER_TYPE_WARP).or_else(|| dene(D3D_DRIVER_TYPE_HARDWARE)) }.ok_or_else(Error::from_thread)?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            // sınır aygıtın tamamı içindir: 1 olursa aynı anda oynayan iki pencereden (bar + panel) biri hep bekler
            let _ = dxgi.SetMaximumFrameLatency(16);
            let fab: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let g: ID2D1DeviceContext1 = fabrika().d2.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?.cast()?;
            g.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); // saydam zeminde ClearType çizilemez
            let firca = g.CreateSolidColorBrush(&Renk::BEYAZ.d2(), None)?;
            let dc = DCompositionCreateDevice(&dxgi.cast::<IDXGIDevice>()?)?;
            Ok(Aygit { d3d, d3c, fab, g, firca, dc, duraklar: Default::default() })
        }
    }

    /// Bırakılan yüzeylerin belleğini hemen geri ver.
    pub fn bosalt(&self) { unsafe { let _ = self.dc.Commit(); self.d3c.ClearState(); self.d3c.Flush(); } }

    /// Renk durakları (önbellekli). (konum 0-1, renk)
    pub fn duraklar(&self, d: &[(f32, Renk)]) -> Result<ID2D1GradientStopCollection> {
        let anahtar: Vec<u32> = d.iter().flat_map(|(k, r)| [k.to_bits(), r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]).collect();
        if let Some(v) = self.duraklar.borrow().get(&anahtar) { return Ok(v.clone()) }
        let s: Vec<D2D1_GRADIENT_STOP> = d.iter().map(|(k, r)| D2D1_GRADIENT_STOP { position: *k, color: r.d2() }).collect();
        let v: ID2D1GradientStopCollection = unsafe { self.g.CreateGradientStopCollection(&s, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)? }.into();
        let mut o = self.duraklar.borrow_mut();
        if o.len() > 400 { o.clear() } // canlandırılan renkler önbelleği şişirmesin
        o.insert(anahtar, v.clone());
        Ok(v)
    }
}

// Yazılımsal çizici bir Windows sürümünde ilk karede çökerse program hiç açılamazdı. Kabuk süreci ilk aygıtın çevresinde işaret bırakır,
// başarılı karede siler; iki açılış üst üste çöktüyse "bu Windows yapısında ekran kartını kullan" kararı yazılır. Araçlar kararı yalnız okur.
const ISARET: &str = "ilk-kare.txt";
const KARAR: &str = "cizici.txt";
thread_local! { static KABUK: Cell<bool> = const { Cell::new(false) }; }
/// Bu süreç kabuktur: çizici kararını o verir. `baslat`tan önce çağrılır.
pub fn kabuk_sureci() { KABUK.set(true) }
fn warp_cokuyor() -> bool {
    use super::ayar;
    if super::sinamada() { return false }
    let yapi = super::surum().to_string();
    if ayar::yerel_oku(KARAR).is_some_and(|k| k.trim() == yapi) { return true }
    if !KABUK.get() || nesil() > 0 { return false }
    let n: u32 = ayar::yerel_oku(ISARET).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if n >= 2 { ayar::yerel_yaz(KARAR, &yapi); ayar::yerel_sil(ISARET); ayar::kaydet_satir("hata.txt", "yazılımsal çizim ilk karede çöküyor, ekran kartı kullanılıyor"); return true }
    ayar::yerel_yaz(ISARET, &(n + 1).to_string());
    false
}
/// İlk başarılı kareden sonra çağrılır.
pub(super) fn acildi() { if KABUK.replace(false) { super::dongu::is(|| super::ayar::yerel_sil(ISARET)) } }

/// Windows'un kendisi de işlemciyle mi birleştiriyor (ekran kartı sürücüsü yok) ya da uzak masaüstünde miyiz? O zaman hareket ve saydamlık pahalıdır.
pub fn hafif_kip() -> bool {
    thread_local! { static B: Cell<Option<bool>> = const { Cell::new(None) }; }
    if super::sinamada() { return false }
    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_REMOTESESSION) } != 0 { return true }
    B.get().unwrap_or_else(|| { let v = unsafe { CreateDXGIFactory2::<IDXGIFactory2>(DXGI_CREATE_FACTORY_FLAGS(0)).and_then(|f| f.EnumAdapters1(0)).and_then(|a| a.GetDesc1()) }.is_ok_and(|d| d.VendorId == 0x1414); B.set(Some(v)); v })
}

/// Windows'un resim çözücüsü. Her iş parçacığı kendi örneğini açar (COM açık olmalı).
pub fn wic() -> Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
