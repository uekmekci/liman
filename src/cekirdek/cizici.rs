//! Çizici iş parçacığı: Direct3D, Direct2D ve DirectComposition yalnız burada yaşar.
//!
//! Arayüz iş parçacığı bir karenin komutlarını kaydeder (`ciz::Kayit`) ve buraya yollar. Yazılımsal çizicide kare başına 15-30 ms,
//! yüklü ve zayıf bilgisayarda yüzlerce ms süren çizim burada geçer; arayüz onu beklemez, bitince haber alır (`pencere::kare_bitti`).
//! Bir pencerenin aynı anda en çok bir karesi buradadır: kuyruk pencere sayısından uzun olmaz.
use super::{ayar, aygit, ciz::*, dongu::{self, kilit}, tur::*};
use std::{
    collections::HashMap, mem::ManuallyDrop, panic::{AssertUnwindSafe, catch_unwind},
    sync::{Condvar, Mutex, OnceLock, atomic::{AtomicU64, Ordering::{Relaxed, SeqCst}}, mpsc::{self, Receiver, Sender, SyncSender}},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{D2DERR_RECREATE_TARGET, HMODULE, HWND},
        Graphics::{Direct2D::{Common::*, *}, Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}},
    },
    core::*,
};
use windows_numerics::Matrix3x2;

/// Bir pencerenin çizilecek karesi.
pub(super) struct Kare {
    /// Pencere numarası; gerçek pencerede tutamaç da budur, sınama kâğıdında 0.
    pub h: isize, pub hwnd: isize,
    pub no: u64,
    pub w: i32, pub hh: i32, pub olcek: f32,
    pub l: Vec<Komut>,
    /// Bu kareyle birlikte başlayacak açılış hareketi.
    pub hareket: Option<Hareket>,
    /// Önce aygıt hâlâ geçerli mi diye bak (pencere gizliydi ya da Windows yeniden çizim istedi).
    pub denetle: bool,
    /// Bitince arayüze ileti at. Sınamada atılmaz: çağıran bekler.
    pub haber: bool,
}
/// Pencere görselinin birleştiricide yürüyen hareketi: (dx, dy) piksel kayma ve saydamlık a0 → a1.
#[derive(Clone, Copy)]
pub(super) struct Hareket { pub dx: f32, pub dy: f32, pub a0: f32, pub a1: f32, pub ms: u32, pub cikis: bool }

enum Gorev {
    Kare(Kare),
    Birak(isize),
    Hareket(isize, Hareket),
    Sifirla,
    Denetle,
    Dene(SyncSender<Result<()>>),
    #[cfg(test)] Oku(isize, SyncSender<Option<(u32, u32, Vec<u8>)>>),
    Resme { v: Vec<u8>, w: u32, h: u32, kok: (f32, f32), l: Vec<Komut>, yanit: SyncSender<Result<Vec<u8>>> },
}

static KANAL: OnceLock<Sender<Gorev>> = OnceLock::new();
/// Biten son kareler: (pencere, kare no, sonuç kodu, süre µs).
static BITEN: Mutex<Vec<(isize, u64, i32, u64)>> = Mutex::new(Vec::new());
static ZIL: Condvar = Condvar::new();
static NABIZ: AtomicU64 = AtomicU64::new(0);
/// Süren işin başladığı an (ms; 0: boşta). Gözcü bakar.
pub(super) static BAS: AtomicU64 = AtomicU64::new(0);
/// Çizici takılırsa nerede beklediği yazılabilsin (`pencere::cizici_gozle`).
pub(super) static IZ: super::yigin::Iz = super::yigin::Iz::yeni();

fn gonder(g: Gorev) {
    let k = KANAL.get_or_init(|| {
        let (g, a) = mpsc::channel();
        dongu::ac("cizici", 0, false, move || calis(a)); // açılamazsa kareler yanıtsız kalır, `pencere::cizici_gozle` süreci kapatır
        g
    });
    let _ = k.send(g);
}
pub(super) fn kare(k: Kare) { gonder(Gorev::Kare(k)) }
/// Pencerenin yüzeyini bırakır (gizlendi, kapandı): görünmeyen pencere çizim belleği tutmaz.
pub(super) fn birak(h: isize) { if KANAL.get().is_some() { gonder(Gorev::Birak(h)) } }
pub(super) fn hareket(h: isize, x: Hareket) { gonder(Gorev::Hareket(h, x)) }
/// Aygıtı ve bütün yüzeyleri bırakır; sıradaki kare yenisini kurar (5-9 ms). Uykudan dönüş gibi kuşkulu her durumda ucuz sigorta.
pub(super) fn sifirla() { if KANAL.get().is_some() { gonder(Gorev::Sifirla) } }
/// Aygıt ölmüşse bırakır. (Yazılımsal çizicide kayıp hiçbir hata koduyla bildirilmez.)
pub(super) fn denetle() { if KANAL.get().is_some() { gonder(Gorev::Denetle) } }
/// Biten iş sayısı: çizici yaşıyor mu diye bakılır.
pub(super) fn nabiz() -> u64 { NABIZ.load(Relaxed) }
/// Aygıt kurulabiliyor mu? Çiziciyi bekler, o arada `f`yi yapar: yalnız süreç başında.
pub(super) fn dene(f: impl FnOnce()) -> Result<()> {
    let (g, a) = mpsc::sync_channel(1);
    gonder(Gorev::Dene(g));
    f();
    a.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| Err(DXGI_ERROR_DEVICE_REMOVED.into()))
}
pub(super) fn isit() { gonder(Gorev::Dene(mpsc::sync_channel(1).0)) }
/// Sınama kâğıdının pikselleri (önçarpılmış BGRA).
#[cfg(test)] pub(super) fn oku(h: isize) -> Option<(u32, u32, Vec<u8>)> {
    let (g, a) = mpsc::sync_channel(1);
    gonder(Gorev::Oku(h, g));
    a.recv().ok()?
}
pub(super) fn resme(v: Vec<u8>, w: u32, h: u32, kok: (f32, f32), l: Vec<Komut>) -> Result<Vec<u8>> {
    let (g, a) = mpsc::sync_channel(1);
    gonder(Gorev::Resme { v, w, h, kok, l, yanit: g });
    a.recv().unwrap_or_else(|_| Err(DXGI_ERROR_DEVICE_REMOVED.into()))
}
/// `no` numaralı karenin bitmesini en çok `sure` bekler: (sonuç kodu, süre µs).
pub(super) fn bekle(h: isize, no: u64, sure: Duration) -> Option<(i32, u64)> {
    let bit = Instant::now() + sure;
    let mut b = kilit(&BITEN);
    loop {
        if let Some(x) = b.iter().find(|x| x.0 == h && x.1 >= no) { return Some((x.2, x.3)) }
        let kalan = bit.saturating_duration_since(Instant::now());
        if kalan.is_zero() { return None }
        b = ZIL.wait_timeout(b, kalan).unwrap_or_else(|z| z.into_inner()).0;
    }
}

pub(super) fn kayip(k: HRESULT) -> bool { matches!(k, DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET | DXGI_ERROR_DEVICE_HUNG | DXGI_ERROR_DRIVER_INTERNAL_ERROR | D2DERR_RECREATE_TARGET) }

fn calis(a: Receiver<Gorev>) {
    let mut c = Cizici { ay: None, yuzey: HashMap::new() };
    IZ.kaydol();
    for g in a {
        let bas = Instant::now();
        BAS.store((dongu::gecen() * 1e3) as u64 | 1, SeqCst);
        // buradaki bir çökme arayüzü süresiz bekletmesin: aygıt kaybı sayılır, her kareye yanıt verilir
        match g {
            Gorev::Kare(k) => {
                let (h, no, haber) = (k.h, k.no, k.haber);
                let kod = match catch_unwind(AssertUnwindSafe(|| c.kare(k))) { Ok(Ok(())) => 0, Ok(Err(e)) => e.code().0, Err(_) => { c.sifirla(); DXGI_ERROR_DEVICE_REMOVED.0 } };
                let us = bas.elapsed().as_micros() as u64;
                { let mut b = kilit(&BITEN); match b.iter_mut().find(|x| x.0 == h) { Some(x) => *x = (h, no, kod, us), None => b.push((h, no, kod, us)) } }
                ZIL.notify_all();
                if haber { dongu::ui(move || super::pencere::kare_bitti(h, no, kod, us)) }
            }
            g => if catch_unwind(AssertUnwindSafe(|| c.isle(g))).is_err() { c.sifirla() },
        }
        NABIZ.fetch_add(1, Relaxed);
        BAS.store(0, SeqCst);
        let ms = bas.elapsed().as_millis();
        if ms >= 500 && !super::sinamada() { ayar::kaydet_satir("takilma.txt", &format!("çizici: {ms} ms")) }
    }
}

/// Pencerenin birleştiricideki yüzeyi.
struct Zincir { sc: IDXGISwapChain1, _hedef: IDCompositionTarget, gorsel: IDCompositionVisual }
#[derive(Default)]
struct Yuzey {
    /// Gerçek pencerede takas zinciri; sınama kâğıdında yok (`bit` bellekteki resimdir).
    z: Option<Zincir>,
    bit: Option<ID2D1Bitmap1>,
    w: i32, h: i32,
    /// Dondurulmuş ekranın aygıttaki kopyası (kaynağın adresiyle): pencereyle birlikte bırakılır.
    ham: Option<(usize, ID2D1Bitmap1)>,
}

/// Aygıttaki resimlerin toplamı bunu aşınca son karelerde çizilmeyenler bırakılır (bayt).
const RESIM_SINIR: usize = 64 << 20;

struct Cizici { ay: Option<Aygit>, yuzey: HashMap<isize, Yuzey> }

/// Aygıta bağlı her şey; aygıt kaybolursa toptan yenilenir.
struct Aygit {
    d2: ID2D1Factory1,
    /// Yuvarlak uçlu ve köşeli çizgi; düz uçlu, yuvarlak köşeli çizgi (fosforlu kalem).
    yuvarlak: ID2D1StrokeStyle1, duz: ID2D1StrokeStyle1,
    d3d: ID3D11Device, d3c: ID3D11DeviceContext,
    fab: IDXGIFactory2,
    g: ID2D1DeviceContext1,
    firca: ID2D1SolidColorBrush,
    dc: IDCompositionDevice,
    duraklar: HashMap<Vec<u32>, ID2D1GradientStopCollection>,
    /// Kimlik → aygıttaki resim, son çizildiği kare, bayt.
    resim: HashMap<u64, (ID2D1Bitmap1, u64, usize)>,
    simge_yol: HashMap<usize, ID2D1PathGeometry1>,
    simge: HashMap<(usize, u32, u32), ID2D1GeometryRealization>,
    kare: u64,
}

fn ozellik(alfa: D2D1_ALPHA_MODE, o: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 { D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alfa }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: o, ..Default::default() } }
fn hedef_oz() -> D2D1_BITMAP_PROPERTIES1 { ozellik(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_TARGET) }
fn yuvarlak_kutu(k: &Kutu, r: f32) -> D2D1_ROUNDED_RECT { D2D1_ROUNDED_RECT { rect: k.d2(), radiusX: r, radiusY: r } }
fn gecerli(ay: &Aygit) -> bool { unsafe { ay.dc.CheckDeviceState() }.is_ok_and(|b| b.as_bool()) }

/// Aygıttaki resmin piksellerini `v`nin `bas`ından başlayarak (satır adımı `satir` bayt) okur.
unsafe fn geri_oku(g: &ID2D1DeviceContext1, kaynak: &ID2D1Bitmap1, w: u32, h: u32, v: &mut [u8], bas: usize, satir: usize) -> Result<()> {
    unsafe {
        let o = g.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &ozellik(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
        o.CopyFromBitmap(None, kaynak, None)?;
        let m = o.Map(D2D1_MAP_OPTIONS_READ)?;
        for y in 0..h as usize { std::ptr::copy_nonoverlapping(m.bits.add(y * m.pitch as usize), v[bas + y * satir..].as_mut_ptr(), w as usize * 4) }
        o.Unmap()
    }
}

/// Yol verisinden Direct2D şekli. Açık parça yokken gelen çizgi atlanır (şekil bozulup bütün kareyi düşürmesin).
fn yol(d2: &ID2D1Factory1, p: &[Parca]) -> Option<ID2D1PathGeometry1> {
    unsafe {
        let g = d2.CreatePathGeometry().ok()?;
        let s = g.Open().ok()?;
        s.SetFillMode(D2D1_FILL_MODE_WINDING);
        let mut acik = false;
        for p in p {
            match *p {
                Parca::Git(x, y) => { if acik { s.EndFigure(D2D1_FIGURE_END_OPEN) } s.BeginFigure(n(x, y), D2D1_FIGURE_BEGIN_FILLED); acik = true }
                Parca::Kapat => if acik { s.EndFigure(D2D1_FIGURE_END_CLOSED); acik = false },
                _ if !acik => {}
                Parca::Cizgi(x, y) => s.AddLine(n(x, y)),
                Parca::Egri(e) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: n(e[0], e[1]), point2: n(e[2], e[3]), point3: n(e[4], e[5]) }),
                Parca::Egri2(e) => s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: n(e[0], e[1]), point2: n(e[2], e[3]) }),
                Parca::Yay { rx, ry, donus, buyuk, saat, x, y } => s.AddArc(&D2D1_ARC_SEGMENT { point: n(x, y), size: D2D_SIZE_F { width: rx, height: ry }, rotationAngle: donus, sweepDirection: if saat { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if buyuk { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } }),
            }
        }
        if acik { s.EndFigure(D2D1_FIGURE_END_OPEN) }
        s.Close().ok()?;
        Some(g)
    }
}

/// Görselin hareketi: kübik yavaşlama, v(1-t)³ açılımı; çıkışta tersine hızlanma.
fn canlandir(ay: &Aygit, v: &IDCompositionVisual, h: &Hareket) -> Result<()> {
    unsafe {
        let sn = h.ms.max(1) as f64 / 1000.0; // sıfıra bölünmesin
        let egri = |bas: f32, son: f32| -> Result<IDCompositionAnimation> {
            let a = ay.dc.CreateAnimation()?;
            let (f, s) = (bas - son, sn as f32);
            if h.cikis { a.AddCubic(0.0, bas, 0.0, 0.0, -f / (s * s * s))?; } else { a.AddCubic(0.0, bas, -3.0 * f / s, 3.0 * f / (s * s), -f / (s * s * s))?; }
            a.End(sn, son)?;
            Ok(a)
        };
        let (bx, by, sx, sy) = if h.cikis { (0.0, 0.0, h.dx, h.dy) } else { (h.dx, h.dy, 0.0, 0.0) };
        if h.dx != 0.0 { v.SetOffsetX(&egri(bx, sx)?)?; } else { v.SetOffsetX2(0.0)?; }
        if h.dy != 0.0 { v.SetOffsetY(&egri(by, sy)?)?; } else { v.SetOffsetY2(0.0)?; }
        let g = ay.dc.CreateEffectGroup()?;
        // çıkışta saydamlık doğrusal: hızlanan eğri önce takılmış gibi durur
        let sd = if h.cikis { let a = ay.dc.CreateAnimation()?; a.AddCubic(0.0, h.a0, (h.a1 - h.a0) / sn as f32, 0.0, 0.0)?; a.End(sn, h.a1)?; a } else { egri(h.a0, h.a1)? };
        g.SetOpacity(&sd)?;
        v.SetEffect(&g)?;
        ay.dc.Commit()
    }
}

impl Yuzey {
    fn hedef(&mut self, ay: &Aygit, k: &Kare) -> Result<ID2D1Bitmap1> {
        let (w, h) = (k.w.max(1), k.hh.max(1));
        unsafe {
            if k.hwnd == 0 {
                if self.bit.is_none() || (self.w, self.h) != (w, h) { self.bit = Some(ay.g.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, None, 0, &hedef_oz())?); (self.w, self.h) = (w, h) }
                return Ok(self.bit.clone().unwrap());
            }
            if self.z.is_none() {
                let sc = ay.fab.CreateSwapChainForComposition(&ay.d3d, &DXGI_SWAP_CHAIN_DESC1 { Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None::<&IDXGIOutput>)?;
                let hd = ay.dc.CreateTargetForHwnd(HWND(k.hwnd as _), true)?;
                let v = ay.dc.CreateVisual()?;
                v.SetContent(&sc)?;
                hd.SetRoot(&v)?;
                ay.dc.Commit()?;
                self.z = Some(Zincir { sc, _hedef: hd, gorsel: v });
                self.bit = None;
                (self.w, self.h) = (w, h);
            }
            let z = self.z.as_ref().unwrap();
            if (self.w, self.h) != (w, h) {
                self.bit = None;
                ay.g.SetTarget(None::<&ID2D1Image>);
                z.sc.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                (self.w, self.h) = (w, h);
            }
            if self.bit.is_none() { self.bit = Some(ay.g.CreateBitmapFromDxgiSurface(&z.sc.GetBuffer::<IDXGISurface>(0)?, Some(&ozellik(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?) }
            Ok(self.bit.clone().unwrap())
        }
    }
}

impl Cizici {
    fn sifirla(&mut self) { self.yuzey.clear(); self.ay = None }
    /// Aygıt yoksa kurar. Kurulamaması da kayıptır: arayüz artan aralarla yeniden dener.
    fn aygit(&mut self) -> Result<()> {
        if self.ay.is_none() { self.ay = Some(Aygit::kur().map_err(|_| Error::from(DXGI_ERROR_DEVICE_REMOVED))?); aygit::nesil_artir() }
        Ok(())
    }

    fn isle(&mut self, g: Gorev) {
        match g {
            Gorev::Kare(_) => {}
            Gorev::Birak(h) => {
                kilit(&BITEN).retain(|x| x.0 != h);
                if self.yuzey.remove(&h).is_some() { if let Some(ay) = &mut self.ay { ay.bellegi_ver() } }
            }
            Gorev::Hareket(h, x) => if let (Some(ay), Some(z)) = (&self.ay, self.yuzey.get(&h).and_then(|y| y.z.as_ref())) { let _ = canlandir(ay, &z.gorsel, &x); },
            Gorev::Sifirla => self.sifirla(),
            Gorev::Denetle => if self.ay.as_ref().is_some_and(|ay| !gecerli(ay)) { self.sifirla() },
            Gorev::Dene(y) => { let _ = y.send(self.aygit()); }
            #[cfg(test)] Gorev::Oku(h, y) => {
                let oku = || { let (ay, yz) = (self.ay.as_ref()?, self.yuzey.get(&h)?); let (w, hh) = (yz.w as u32, yz.h as u32); let mut v = vec![0u8; (w * hh * 4) as usize]; unsafe { geri_oku(&ay.g, yz.bit.as_ref()?, w, hh, &mut v, 0, w as usize * 4) }.ok()?; Some((w, hh, v)) };
                let _ = y.send(oku());
            }
            Gorev::Resme { mut v, w, h, kok, l, yanit } => {
                // bozuk aygıtla bir kez daha denenir; o zaman pencerelerin yüzeyi de gitmiştir, hepsi yeniden çizilir
                let s = self.resme(&mut v, w, h, kok, &l).or_else(|_| { self.sifirla(); if !super::sinamada() { dongu::ui(super::pencere::hepsini_ciz) } self.resme(&mut v, w, h, kok, &l) });
                let _ = yanit.send(s.map(|_| v));
            }
        }
    }

    fn kare(&mut self, k: Kare) -> Result<()> {
        let h = k.h;
        let s = self.kare_ic(k);
        if let Err(e) = &s { if kayip(e.code()) { self.sifirla() } else if e.code() == DXGI_ERROR_INVALID_CALL { self.yuzey.remove(&h); } }
        s
    }
    fn kare_ic(&mut self, k: Kare) -> Result<()> {
        if k.denetle && k.hwnd != 0 && self.ay.as_ref().is_some_and(|ay| !gecerli(ay)) { self.sifirla(); dongu::ui(super::pencere::hepsini_ciz) }
        self.aygit()?;
        let ay = self.ay.as_mut().unwrap();
        let y = self.yuzey.entry(k.h).or_default();
        let hedef = y.hedef(ay, &k)?;
        ay.kare_basi();
        unsafe {
            ay.g.SetTarget(&hedef);
            ay.g.SetDpi(96.0 * k.olcek, 96.0 * k.olcek);
            ay.g.BeginDraw();
            ay.g.Clear(Some(&Renk::YOK.d2()));
        }
        ay.oynat(&k.l, k.olcek, &BIRIM, &mut y.ham);
        let s = unsafe { let s = ay.g.EndDraw(None, None); ay.g.SetTarget(None::<&ID2D1Image>); s };
        s?;
        let Some(z) = &y.z else { return Ok(()) };
        if let Some(x) = &k.hareket { let _ = canlandir(ay, &z.gorsel, x); }
        // ekran önceki kareyle meşgulse arayüz değil çizici bekler
        let bit = Instant::now() + Duration::from_millis(250);
        loop {
            let s = unsafe { z.sc.Present(0, DXGI_PRESENT_DO_NOT_WAIT) };
            if s != DXGI_ERROR_WAS_STILL_DRAWING || Instant::now() >= bit { s.ok()?; break }
            std::thread::sleep(Duration::from_millis(1));
        }
        aygit::acildi();
        Ok(())
    }

    /// Komutları `w` × `h` piksellik resmin üstüne çizer. Yazılımsal çizicinin doku sınırını aşan (çok ekranlı) resim parça parça çizilir.
    fn resme(&mut self, v: &mut [u8], w: u32, h: u32, kok: (f32, f32), l: &[Komut]) -> Result<()> {
        const PARCA: u32 = 4096;
        self.aygit()?;
        let ay = self.ay.as_mut().unwrap();
        let satir = w as usize * 4;
        for py in (0..h).step_by(PARCA as usize) {
            for px in (0..w).step_by(PARCA as usize) {
                let (pw, ph) = (PARCA.min(w - px), PARCA.min(h - py));
                let bas = py as usize * satir + px as usize * 4;
                unsafe {
                    let hedef = ay.g.CreateBitmap(D2D_SIZE_U { width: pw, height: ph }, Some(v[bas..].as_ptr() as _), satir as u32, &hedef_oz())?;
                    ay.g.SetTarget(&hedef);
                    ay.g.SetDpi(96.0, 96.0);
                    ay.g.BeginDraw();
                    ay.oynat(l, 1.0, &Matrix3x2 { m31: -(kok.0 + px as f32), m32: -(kok.1 + py as f32), ..BIRIM }, &mut None);
                    let s = ay.g.EndDraw(None, None);
                    ay.g.SetTarget(None::<&ID2D1Image>);
                    s?;
                    geri_oku(&ay.g, &hedef, pw, ph, v, bas, satir)?;
                }
            }
        }
        Ok(())
    }
}

impl Aygit {
    fn kur() -> Result<Aygit> {
        unsafe {
            let d2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let yuvarlak = d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            let duz = d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
            let bayrak = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED;
            let dene = |tur| {
                let mut d: Option<ID3D11Device> = None;
                let mut c: Option<ID3D11DeviceContext> = None;
                D3D11CreateDevice(None::<&IDXGIAdapter>, tur, HMODULE::default(), bayrak, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c)).ok()?;
                d.zip(c)
            };
            let gpu = std::env::args_os().any(|a| a == "--gpu") || aygit::warp_cokuyor();
            let (d3d, d3c) = if gpu { dene(D3D_DRIVER_TYPE_HARDWARE).or_else(|| dene(D3D_DRIVER_TYPE_WARP)) } else { dene(D3D_DRIVER_TYPE_WARP).or_else(|| dene(D3D_DRIVER_TYPE_HARDWARE)) }.ok_or_else(Error::from_thread)?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            // sınır aygıtın tamamı içindir: 1 olursa aynı anda oynayan iki pencereden (bar + panel) biri hep bekler
            let _ = dxgi.SetMaximumFrameLatency(16);
            let fab: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            aygit::birlestirici(&fab);
            let g: ID2D1DeviceContext1 = d2.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?.cast()?;
            g.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); // saydam zeminde ClearType çizilemez
            let firca = g.CreateSolidColorBrush(&Renk::BEYAZ.d2(), None)?;
            let dc = DCompositionCreateDevice(&dxgi.cast::<IDXGIDevice>()?)?;
            Ok(Aygit { d2, yuvarlak, duz, d3d, d3c, fab, g, firca, dc, duraklar: HashMap::new(), resim: HashMap::new(), simge_yol: HashMap::new(), simge: HashMap::new(), kare: 0 })
        }
    }

    /// Bir pencere gizlendi: belleğini hemen geri ver. Yüzeyi bırakmak yetmez: WARP ve Direct2D boşalan belleği kendi havuzunda tutar
    /// (ölçüldü: hava paneli 66 yerine 43 MB). Boştayken kare gelmediğinden resimler de `kare_basi`yı beklemeden burada bırakılır.
    fn bellegi_ver(&mut self) {
        self.resim.clear();
        unsafe {
            let _ = self.dc.Commit();
            self.d3c.ClearState();
            self.d3c.Flush();
            if let Ok(d) = self.g.GetDevice() { d.ClearResources(0) }
            if let Ok(d) = self.d3d.cast::<IDXGIDevice3>() { d.Trim() }
        }
    }

    /// Her kare başında: uzun süredir çizilmeyen resimleri bırak.
    fn kare_basi(&mut self) {
        self.kare += 1;
        let k = self.kare;
        if k % 120 == 0 { self.resim.retain(|_, v| k - v.1 < 600) }
        if self.resim.values().map(|v| v.2).sum::<usize>() > RESIM_SINIR { self.resim.retain(|_, v| k - v.1 < 8) } // hızla kaydırılan küçük resimler
        if self.simge.len() > 800 { self.simge.clear() } // canlandırılan boyutlar birikmesin
    }

    fn duraklar(&mut self, d: &[(f32, Renk)]) -> Option<ID2D1GradientStopCollection> {
        let anahtar: Vec<u32> = d.iter().flat_map(|(k, r)| [k.to_bits(), r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]).collect();
        if let Some(v) = self.duraklar.get(&anahtar) { return Some(v.clone()) }
        let s: Vec<D2D1_GRADIENT_STOP> = d.iter().map(|(k, r)| D2D1_GRADIENT_STOP { position: *k, color: r.d2() }).collect();
        let v: ID2D1GradientStopCollection = unsafe { self.g.CreateGradientStopCollection(&s, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED).ok()? }.into();
        if self.duraklar.len() > 400 { self.duraklar.clear() } // canlandırılan renkler önbelleği şişirmesin
        self.duraklar.insert(anahtar, v.clone());
        Some(v)
    }
    fn renk(&self, r: Renk) -> &ID2D1SolidColorBrush { unsafe { self.firca.SetColor(&r.d2()) }; &self.firca }
    fn firca(&mut self, f: &Firca) -> Option<ID2D1Brush> {
        unsafe {
            match f {
                Firca::Duz(r) => Some(self.renk(*r).clone().into()),
                Firca::Dogrusal(a, b, d) => { let s = self.duraklar(d)?; self.g.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: *a, endPoint: *b }, None, &s).ok().map(Into::into) }
                Firca::Isinsal(m, rx, ry, d) => { let s = self.duraklar(d)?; self.g.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: *m, gradientOriginOffset: n(0.0, 0.0), radiusX: *rx, radiusY: *ry }, None, &s).ok().map(Into::into) }
            }
        }
    }
    fn bitmap(&mut self, r: &Resim) -> Option<ID2D1Bitmap1> {
        let kare = self.kare;
        if let Some(k) = self.resim.get_mut(&r.kimlik()) { k.1 = kare; return Some(k.0.clone()) }
        let b = unsafe { self.g.CreateBitmap(D2D_SIZE_U { width: r.en, height: r.boy }, Some(r.veri.as_ptr() as _), r.en * 4, &ozellik(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_NONE)).ok()? };
        self.resim.insert(r.kimlik(), (b.clone(), kare, r.veri.len()));
        Some(b)
    }

    /// Kaydı sırayla çizer. `taban`: kaydın koordinatından hedefe dönüşüm. Açık kalan kırpma ve katmanlar (çizerken çöken görünüm) sonda kapatılır.
    fn oynat(&mut self, l: &[Komut], olcek: f32, taban: &Matrix3x2, ham: &mut Option<(usize, ID2D1Bitmap1)>) {
        let g = self.g.clone();
        let mut acik: Vec<bool> = Vec::new();
        let mut simdi = *taban;
        unsafe {
            g.SetTransform(taban);
            for k in l {
                match k {
                    Komut::Dolgu(k, r, f) => if let Some(b) = self.firca(f) { if *r < 0.0 { g.FillRectangle(&k.d2(), &b) } else { g.FillRoundedRectangle(&yuvarlak_kutu(k, *r), &b) } },
                    Komut::Cerceve(k, r, f, kalinlik) => if let Some(b) = self.firca(f) { g.DrawRoundedRectangle(&yuvarlak_kutu(k, *r), &b, *kalinlik, None::<&ID2D1StrokeStyle>) },
                    Komut::Cizgi(a, b, r, kalinlik) => g.DrawLine(*a, *b, self.renk(*r), *kalinlik, &self.yuvarlak),
                    Komut::Elips(m, rx, ry, r, kalinlik) => {
                        let e = D2D1_ELLIPSE { point: *m, radiusX: *rx, radiusY: *ry };
                        match kalinlik { Some(k) => g.DrawEllipse(&e, self.renk(*r), *k, None::<&ID2D1StrokeStyle>), None => g.FillEllipse(&e, self.renk(*r)) }
                    }
                    Komut::YolDoldur(y, f) => if let (Some(y), Some(b)) = (yol(&self.d2, &y.0), self.firca(f)) { g.FillGeometry(&y, &b, None::<&ID2D1Brush>) },
                    Komut::YolCiz(y, f, kalinlik, duz) => if let (Some(y), Some(b)) = (yol(&self.d2, &y.0), self.firca(f)) { g.DrawGeometry(&y, &b, *kalinlik, if *duz { &self.duz } else { &self.yuvarlak }) },
                    Komut::Yazi(yer, d, r, renkli, kirp) => {
                        let mut o = D2D1_DRAW_TEXT_OPTIONS_NONE;
                        if *renkli { o |= D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT }
                        if *kirp { o |= D2D1_DRAW_TEXT_OPTIONS_CLIP }
                        g.DrawTextLayout(*yer, d, self.renk(*r), o)
                    }
                    Komut::Simge { s, b, x, y, kalinlik, renk } => {
                        let o = b / 24.0;
                        let anahtar = (s.0.as_ptr() as usize, (b * olcek * 4.0) as u32, (kalinlik * 32.0) as u32);
                        let gr = match self.simge.get(&anahtar) {
                            Some(gr) => gr.clone(),
                            None => {
                                let sekil = match self.simge_yol.get(&anahtar.0) { Some(y) => y.clone(), None => { let Some(y) = yol(&self.d2, &Yol::svg(s.0).0) else { continue }; self.simge_yol.insert(anahtar.0, y.clone()); y } };
                                let Ok(gr) = g.CreateStrokedGeometryRealization(&sekil, 0.2 / (o * olcek), kalinlik / o, &self.yuvarlak) else { continue };
                                self.simge.insert(anahtar, gr.clone());
                                gr
                            }
                        };
                        g.SetTransform(&carp(&Matrix3x2 { m11: o, m12: 0.0, m21: 0.0, m22: o, m31: *x, m32: *y }, &simdi));
                        g.DrawGeometryRealization(&gr, self.renk(*renk));
                        g.SetTransform(&simdi);
                    }
                    Komut::Resim { r, hedef, kaynak, opak, yakin } => if let Some(b) = self.bitmap(r) {
                        let kn = kaynak.map(|x| x.d2());
                        g.DrawBitmap(&b, Some(&hedef.d2()), *opak, if *yakin { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_LINEAR }, kn.as_ref().map(|x| x as *const _), None)
                    },
                    Komut::ResimFirca { r, k, yaricap, opak, m } => if let Some(b) = self.bitmap(r) {
                        if let Ok(f) = g.CreateBitmapBrush(&b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR }), Some(&D2D1_BRUSH_PROPERTIES { opacity: *opak, transform: *m })) { g.FillRoundedRectangle(&yuvarlak_kutu(k, *yaricap), &f) }
                    },
                    Komut::Ham(r, k) => {
                        let adres = std::sync::Arc::as_ptr(r) as *const u8 as usize;
                        if ham.as_ref().is_none_or(|x| x.0 != adres) {
                            // GDI'nin dördüncü baytı anlamsızdır: opak say
                            let (en, boy) = r.boyut();
                            *ham = g.CreateBitmap(D2D_SIZE_U { width: en, height: boy }, Some(r.veri().as_ptr() as _), en * 4, &ozellik(D2D1_ALPHA_MODE_IGNORE, D2D1_BITMAP_OPTIONS_NONE)).ok().map(|b| (adres, b));
                        }
                        if let Some((_, b)) = ham { g.DrawBitmap(&*b, Some(&k.d2()), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None) }
                    }
                    Komut::Kirp(k) => { g.PushAxisAlignedClip(&k.d2(), D2D1_ANTIALIAS_MODE_ALIASED); acik.push(false) }
                    Komut::Katman(k, r, opak, maske) => {
                        let m: Option<ID2D1Geometry> = match maske { Some(y) => yol(&self.d2, &y.0).map(Into::into), None if *r > 0.0 => self.d2.CreateRoundedRectangleGeometry(&yuvarlak_kutu(k, *r)).ok().map(Into::into), None => None };
                        let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: k.d2(), geometricMask: ManuallyDrop::new(m), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: BIRIM, opacity: *opak, opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
                        g.PushLayer(&p, None::<&ID2D1Layer>);
                        ManuallyDrop::drop(&mut p.geometricMask);
                        acik.push(true)
                    }
                    Komut::Bitti => match acik.pop() { Some(true) => g.PopLayer(), Some(false) => g.PopAxisAlignedClip(), None => {} },
                    Komut::Donusum(m) => { simdi = carp(m, taban); g.SetTransform(&simdi) }
                }
            }
            while let Some(katman) = acik.pop() { if katman { g.PopLayer() } else { g.PopAxisAlignedClip() } }
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::super::*;
    use super::*;
    /// Beyaz zemine çizer, pikselleri verir.
    fn ciz(w: u32, h: u32, kok: (f32, f32), f: impl FnOnce(&ciz::Kayit)) -> Vec<u8> { let k = ciz::Kayit::yeni(1.0); f(&k); ciz::resme_ciz(vec![255; (w * h * 4) as usize], w, h, kok, k).unwrap() }
    fn nokta(v: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] { let i = ((y * w + x) * 4) as usize; [v[i + 2], v[i + 1], v[i]] }
    #[test] fn resmin_ustune() {
        sinama_baslat();
        let kirmizi = Renk::h(0xFF0000);
        let v = ciz(40, 20, (100.0, 50.0), |c| {
            c.dolgu(kutu(100.0, 50.0, 10.0, 10.0), 0.0, kirmizi);
            c.yol_doldur(&Yol::kur(|y| { y.cizgi(0.0, 0.0); y.git(120.0, 50.0); y.cizgi(130.0, 50.0); y.cizgi(130.0, 60.0); y.cizgi(120.0, 60.0); y.kapat(); y.cizgi(0.0, 0.0) }), kirmizi);
        });
        assert_eq!([nokta(&v, 40, 5, 5), nokta(&v, 40, 15, 5), nokta(&v, 40, 25, 5), nokta(&v, 40, 5, 15)], [[255, 0, 0], [255, 255, 255], [255, 0, 0], [255, 255, 255]], "kök kayması, dolgu ve yol");
    }
    #[test] fn resim_bellegi() {
        let mut ay = Aygit::kur().unwrap();
        // hızla kaydırılan 400 küçük resim (100 MB): toplam sınırda kalır
        for _ in 0..400 { ay.kare_basi(); let r = Resim::yeni(256, 256, vec![0; 256 * 256 * 4]); assert!(ay.bitmap(&r).is_some()); }
        assert!(ay.resim.values().map(|v| v.2).sum::<usize>() <= RESIM_SINIR + (1 << 20), "{} resim tutuluyor", ay.resim.len());
        ay.bellegi_ver();
        assert!(ay.resim.is_empty(), "gizlenen pencerenin resimleri bellekte kaldı");
        // geri verilen bellekten sonra çizim sürer
        assert!(ay.bitmap(&Resim::yeni(2, 2, vec![255; 16])).is_some());
    }
    #[test] fn acik_kalan_kirpma() {
        sinama_baslat();
        let n0 = aygit::nesil();
        // kapanmamış kırpma ve katman (çizerken çöken görünüm), fazladan kapatma: kare yine çizilir, aygıt yerinde kalır
        let komutlar = || vec![Komut::Bitti, Komut::Kirp(kutu(0.0, 0.0, 5.0, 5.0)), Komut::Katman(kutu(0.0, 0.0, 9.0, 9.0), 2.0, 0.5, None), Komut::Dolgu(kutu(0.0, 0.0, 10.0, 10.0), -1.0, Firca::Duz(Renk::h(0x0000FF)))];
        let v = resme(vec![255; 400], 10, 10, (0.0, 0.0), komutlar()).unwrap();
        let ic = nokta(&v, 10, 2, 2);
        assert!((126..=129).contains(&ic[0]) && ic[2] == 255 && nokta(&v, 10, 7, 7) == [255, 255, 255], "yarı saydam katman yalnız kırpmanın içinde: {ic:?}");
        let v = resme(vec![255; 400], 10, 10, (0.0, 0.0), vec![Komut::Dolgu(kutu(6.0, 6.0, 2.0, 2.0), -1.0, Firca::Duz(Renk::h(0x00FF00)))]).unwrap();
        assert_eq!(nokta(&v, 10, 7, 7), [0, 255, 0], "sonraki çizim etkilenmez");
        assert!(aygit::nesil() == n0 || n0 == 0, "aygıt yeniden kurulmadı");
    }
}
