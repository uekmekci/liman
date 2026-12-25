//! Yazı fabrikası (DirectWrite) ve çizici seçimi.
//!
//! Çizim aygıtının kendisi (D3D11 → Direct2D → DirectComposition) `cizici.rs`'tedir ve yalnız çizici iş parçacığında yaşar.
//! WARP (Windows'un yazılımsal çizicisi) bilinçli seçim: ekran kartı sürücüsüne bağımlılık yok, kurulumu ~20 ms, belleği ~5 MB
//! (sürücüyle ~350 ms / 53 MB). `--gpu` ile ekran kartı denenebilir.
use std::{cell::RefCell, collections::HashMap, sync::{OnceLock, atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed}}};
use windows::{
    Win32::{
        Graphics::{DirectWrite::*, Dxgi::*, Imaging::*},
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::*,
};

/// Yazı fabrikası: süreç boyunca yaşar, her iş parçacığından kullanılır. Yazı biçimi ve düzeni öyle değildir (Microsoft: "may not be
/// thread-safe"): biçimler iş parçacığına özeldir, düzen kurulduğu iş parçacığından çiziciye bir kez geçer ve bir daha ellenmez.
pub struct Fabrika {
    pub dw: IDWriteFactory5,
    pub aile: IDWriteFontCollection1, // gömülü yazı tipleri
    sistem: IDWriteFontCollection,
}
thread_local! { static BICIM: RefCell<HashMap<(u8, u32, u16, bool), IDWriteTextFormat>> = Default::default(); }

/// Yazı ailesi. `Baslik`: gömülü geometrik yazı (büyük rakamlar, başlıklar); `Govde`: sistemin arayüz yazısı.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aile { Govde = 0, Baslik = 1, Kod = 2 }

/// Gömülü yazı tipi (OFL): `varlik/` altında.
static YAZI_TIPLERI: &[&[u8]] = &[include_bytes!("../../varlik/Outfit.ttf")];
pub const BASLIK_AILE: PCWSTR = w!("Outfit");

static NESIL: AtomicU32 = AtomicU32::new(0);

pub fn fabrika() -> &'static Fabrika { fabrika_dene().expect("DirectWrite açılamadı") }
fn fabrika_dene() -> Result<&'static Fabrika> {
    static F: OnceLock<Fabrika> = OnceLock::new();
    if let Some(f) = F.get() { return Ok(f) }
    let f = Fabrika::kur()?;
    Ok(F.get_or_init(|| f))
}
/// Çizim açılabiliyor mu? Süreç başında bir kez: açılamıyorsa nedeni kullanıcıya söylenir.
pub fn dene() -> Result<()> { fabrika_dene()?; super::cizici::dene(yazi_hazirla) }
/// İlk karenin yazısı: biçimleyicinin kitaplığı ile arayüz yazı tipleri soğuk diskte 0,3 sn sürebiliyor; aygıt beklenirken yüklenir.
fn yazi_hazirla() {
    use super::ciz::{olc, yz};
    for k in [400, 500, 600, 700] { olc("Aaığüşöç 0123", yz(13.0).kalin(k)); } olc("0123456789:", yz(40.0).baslik());
    // pencere gövdelerinin bölge işlevleri de ilk çağrıda kitaplık yükler
    unsafe { use windows::Win32::Graphics::Gdi::*; let _ = DeleteObject(CreateRoundRectRgn(0, 0, 9, 9, 2, 2).into()); }
}
/// Çiziciyi şimdiden hazırlar, beklemez (ilk pencere açılana kadar aygıt kurulmuş olur).
pub fn isit() { super::cizici::isit() }
/// Yedek yazı tipleri (Çince, Arapça, emoji, oklar…) ilk kullanıldıklarında diskten okunur: burada her biri 2-4 ms, soğuk bir sabit diskte yüzlerce.
/// Bir dosya ya da program adındaki tek harf arayüzü o kadar durdururdu. Açılıştan az sonra arka planda bir kez ölçülür (fabrika süreçte ortaktır);
/// resim çözücüsünün kitaplığı da burada yüklenir.
pub(super) fn yazi_isit() {
    use super::ciz::{olc, yz};
    const ORNEK: &str = "Aaığüşöç 0123 →✓★♪▶ 😀 日本語 中文 한국어 عربي עברית ไทย हिन्दी Привет Ελληνικά";
    for k in [400, 600] { olc(ORNEK, yz(13.0).kalin(k)); }
    for k in [500, 700] { olc("Aaığüşöç", yz(13.0).kalin(k)); }
    olc("Aaığüşöç", yz(20.0)); olc("0123456789:", yz(40.0).baslik()); olc("Aa", yz(13.0).kod());
    let _ = wic();
}
/// Aygıtın kaçıncı kez kurulduğu (tanı).
pub fn nesil() -> u32 { NESIL.load(Relaxed) }
pub(super) fn nesil_artir() { NESIL.fetch_add(1, Relaxed); }

impl Fabrika {
    fn kur() -> Result<Fabrika> {
        unsafe {
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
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
            Ok(Fabrika { dw, aile, sistem: sistem.ok_or_else(Error::empty)? })
        }
    }

    fn var(&self, ad: PCWSTR) -> bool { unsafe { let (mut i, mut v) = (0, BOOL(0)); self.sistem.FindFamilyName(ad, &mut i, &mut v).is_ok() && v.as_bool() } }

    /// Yazı biçimi (önbellekli). Windows 10'da "Segoe UI Variable" yoktur, "Segoe UI" kullanılır.
    pub fn bicim(&self, aile: Aile, boyut: f32, kalin: u16, italik: bool) -> Result<IDWriteTextFormat> {
        let anahtar = (aile as u8, boyut.to_bits(), kalin, italik);
        if let Some(b) = BICIM.with(|m| m.borrow().get(&anahtar).cloned()) { return Ok(b) }
        let sec = |adlar: &[PCWSTR]| adlar.iter().copied().find(|a| self.var(*a)).unwrap_or(w!("Segoe UI"));
        let (ad, kol): (PCWSTR, Option<IDWriteFontCollection>) = match aile {
            Aile::Baslik => (BASLIK_AILE, Some(self.aile.cast()?)),
            Aile::Kod => (sec(&[w!("Cascadia Mono"), w!("Consolas")]), None),
            Aile::Govde => (if boyut >= 20.0 { sec(&[w!("Segoe UI Variable Display")]) } else { sec(&[w!("Segoe UI Variable Text")]) }, None),
        };
        let stil = if italik { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        let b = unsafe { self.dw.CreateTextFormat(ad, kol.as_ref(), DWRITE_FONT_WEIGHT(kalin as i32), stil, DWRITE_FONT_STRETCH_NORMAL, boyut, w!("tr-TR"))? };
        BICIM.with(|m| { let mut m = m.borrow_mut(); if m.len() > 400 { m.clear() } m.insert(anahtar, b.clone()); }); // canlanan yazı boyutları birikmesin
        Ok(b)
    }
}

// Yazılımsal çizici bir Windows sürümünde ilk karede çökerse program hiç açılamazdı. Kabuk süreci ilk aygıtın çevresinde işaret bırakır,
// başarılı karede siler; iki açılış üst üste çöktüyse "bu Windows yapısında ekran kartını kullan" kararı yazılır. Araçlar kararı yalnız okur.
const ISARET: &str = "ilk-kare.txt";
const KARAR: &str = "cizici.txt";
/// İlk karesini henüz vermemiş kabuk süreci.
static KABUK: AtomicBool = AtomicBool::new(false);
/// Bu süreç kabuktur (bar ve masaüstü): çizici kararını o verir. `baslat`tan önce çağrılır.
pub fn kabuk_sureci() { KABUK.store(true, Relaxed) }
pub(super) fn warp_cokuyor() -> bool {
    use super::ayar;
    if super::sinamada() { return false }
    let yapi = super::surum().to_string();
    if ayar::yerel_oku(KARAR).is_some_and(|k| k.trim() == yapi) { return true }
    if !KABUK.load(Relaxed) || nesil() > 0 { return false }
    let n: u32 = ayar::yerel_oku(ISARET).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if n >= 2 { ayar::yerel_yaz(KARAR, &yapi); ayar::yerel_sil(ISARET); ayar::kaydet_satir("hata.txt", "yazılımsal çizim ilk karede çöküyor, ekran kartı kullanılıyor"); return true }
    ayar::yerel_yaz(ISARET, &(n + 1).to_string());
    false
}
/// İlk başarılı kareden sonra çağrılır.
pub(super) fn acildi() { if KABUK.swap(false, Relaxed) { super::ayar::yerel_sil(ISARET) } }

/// Windows'un kendisi de işlemciyle mi birleştiriyor (ekran kartı sürücüsü yok) ya da uzak masaüstünde miyiz? O zaman hareket ve saydamlık pahalıdır.
/// Bağdaştırıcıya çizici bakar (`birlestirici`): DXGI'ye arayüz iş parçacığı dokunmaz. Yanıt gelene kadar "hayır".
pub fn hafif_kip() -> bool {
    if super::sinamada() { return false }
    YAZILIMSAL.load(Relaxed) == 2 || unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_REMOTESESSION) } != 0
}
/// 0: daha bakılmadı, 1: ekran kartı var, 2: Windows yazılımla birleştiriyor.
static YAZILIMSAL: AtomicU8 = AtomicU8::new(0);
/// Çizici her aygıt kuruluşunda çağırır (sürücü sonradan kurulmuş ya da kalkmış olabilir). Değiştiyse pencereler canlandırma ayarını yeniden okur.
pub(super) fn birlestirici(f: &IDXGIFactory2) {
    let v = unsafe { f.EnumAdapters1(0).and_then(|a| a.GetDesc1()) }.is_ok_and(|d| d.VendorId == 0x1414);
    if (YAZILIMSAL.swap(1 + v as u8, Relaxed) == 2) != v && !super::sinamada() { super::dongu::ui(|| super::pencere::sistem_olayi(super::dongu::SistemOlay::Ayar)) }
}

/// Windows'un resim çözücüsü. Her iş parçacığı kendi örneğini açar (COM açık olmalı).
pub fn wic() -> Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
