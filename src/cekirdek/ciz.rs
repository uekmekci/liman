//! Çizim bağlamı: bir karede hem çizer hem etkileşimi okur (anlık kip). Bütün ölçüler DIP.
use super::{aygit::*, girdi::*, pencere::Pencere, simge::Simge, tur::*};
use std::{cell::RefCell, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, mem::ManuallyDrop, rc::Rc, sync::{Arc, atomic::{AtomicU64, Ordering}}};
use windows::{
    Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM},
    core::*,
};
use windows_numerics::{Matrix3x2, Vector2};

/// Yazı stili. Kurucular zincirlenir: `yz(13.0).kalin(600).renk(r).orta()`.
#[derive(Clone, Copy, Debug)]
pub struct Yz { pub boyut: f32, pub kalinlik: u16, pub aile: Aile, pub renk: Renk, pub yatay: Hiza, pub dikey: Hiza, pub sarma: bool, pub satir: f32, pub aralik: f32, pub esit: bool, pub italik: bool }

/// Gövde yazısı; dikey ortalı, sola dayalı, sığmazsa "…" ile kesilir.
pub const fn yz(boyut: f32) -> Yz { Yz { boyut, kalinlik: 400, aile: Aile::Govde, renk: Renk::BEYAZ, yatay: Hiza::Bas, dikey: Hiza::Orta, sarma: false, satir: 0.0, aralik: 0.0, esit: false, italik: false } }

impl Yz {
    pub const fn kalin(self, k: u16) -> Yz { Yz { kalinlik: k, ..self } }
    pub const fn renk(self, r: Renk) -> Yz { Yz { renk: r, ..self } }
    pub const fn baslik(self) -> Yz { Yz { aile: Aile::Baslik, ..self } }
    pub const fn kod(self) -> Yz { Yz { aile: Aile::Kod, ..self } }
    pub const fn orta(self) -> Yz { Yz { yatay: Hiza::Orta, ..self } }
    pub const fn sona(self) -> Yz { Yz { yatay: Hiza::Son, ..self } }
    pub const fn ustte(self) -> Yz { Yz { dikey: Hiza::Bas, ..self } }
    pub const fn altta(self) -> Yz { Yz { dikey: Hiza::Son, ..self } }
    /// Çok satırlı; satır yüksekliği DIP (0: yazı tipinin doğal yüksekliği).
    pub const fn sar(self, satir: f32) -> Yz { Yz { sarma: true, satir, ..self } }
    /// Harf aralığı (DIP).
    pub const fn aralik(self, a: f32) -> Yz { Yz { aralik: a, ..self } }
    /// Eşit genişlikte rakamlar (saat, tablo).
    pub const fn esit(self) -> Yz { Yz { esit: true, ..self } }
}

/// İşlemcide duran resim (önçarpılmış BGRA). Ucuz kopyalanır, iş parçacıkları arasında taşınır; ekrana ilk çizilişte aygıta yüklenir.
#[derive(Clone)]
pub struct Resim { pub en: u32, pub boy: u32, pub veri: Arc<Vec<u8>>, kimlik: u64 }
static RESIM_NO: AtomicU64 = AtomicU64::new(1);
impl Resim {
    pub fn yeni(en: u32, boy: u32, veri: Vec<u8>) -> Resim { debug_assert_eq!(veri.len(), (en * boy * 4) as usize); Resim { en, boy, veri: Arc::new(veri), kimlik: RESIM_NO.fetch_add(1, Ordering::Relaxed) } }
    pub fn kimlik(&self) -> u64 { self.kimlik }
}
impl PartialEq for Resim { fn eq(&self, o: &Resim) -> bool { self.kimlik == o.kimlik } }
impl std::fmt::Debug for Resim { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Resim({}x{})", self.en, self.boy) } }

/// Hazır yol (şekil). `Yol::kur(|y| ...)` ile üretilir, istenirse saklanıp yeniden çizilir.
#[derive(Clone)]
pub struct Yol(pub ID2D1PathGeometry1);
pub struct YolKurucu { s: ID2D1GeometrySink, acik: bool }
impl Yol {
    pub fn kur(f: impl FnOnce(&mut YolKurucu)) -> Yol {
        unsafe {
            let g = fabrika().d2.CreatePathGeometry().expect("yol");
            let s = g.Open().expect("yol");
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut k = YolKurucu { s, acik: false };
            f(&mut k);
            k.bitir(false);
            let _ = k.s.Close();
            Yol(g)
        }
    }
    /// SVG yol verisinden ("M4 6h16…").
    pub fn svg(d: &str) -> Yol { Yol::kur(|y| super::svg::yol(d, y)) }
}
impl YolKurucu {
    pub fn git(&mut self, x: f32, y: f32) { self.bitir(false); unsafe { self.s.BeginFigure(n(x, y), D2D1_FIGURE_BEGIN_FILLED) }; self.acik = true; }
    pub fn cizgi(&mut self, x: f32, y: f32) { unsafe { self.s.AddLine(n(x, y)) } }
    pub fn egri(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { unsafe { self.s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: n(x1, y1), point2: n(x2, y2), point3: n(x, y) }) } }
    pub fn egri2(&mut self, x1: f32, y1: f32, x: f32, y: f32) { unsafe { self.s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: n(x1, y1), point2: n(x, y) }) } }
    /// Yay: yarıçaplar, dönüş (derece), büyük yay mı, saat yönünde mi, bitiş.
    pub fn yay(&mut self, rx: f32, ry: f32, donus: f32, buyuk: bool, saat: bool, x: f32, y: f32) {
        unsafe { self.s.AddArc(&D2D1_ARC_SEGMENT { point: n(x, y), size: D2D_SIZE_F { width: rx, height: ry }, rotationAngle: donus, sweepDirection: if saat { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if buyuk { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } }) }
    }
    pub fn kapat(&mut self) { self.bitir(true) }
    fn bitir(&mut self, kapali: bool) { if self.acik { unsafe { self.s.EndFigure(if kapali { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }) }; self.acik = false; } }
}

struct YaziKayit { l: IDWriteTextLayout, w: f32, h: f32, kare: u64 }
struct ResimKayit { b: ID2D1Bitmap1, kare: u64 }
#[derive(Default)]
struct Onbellek { nesil: u32, kare: u64, yazi: HashMap<u64, YaziKayit>, resim: HashMap<u64, ResimKayit>, uc_nokta: HashMap<u64, IDWriteInlineObject>, kucuk: HashMap<(u64, u32, u32), (Option<Resim>, u64)>, kucuk_kare: u64, kucuk_adet: u32, simge_yol: HashMap<usize, Yol>, simge: HashMap<(usize, u32, u32), ID2D1GeometryRealization> }
thread_local! { static ONBELLEK: RefCell<Onbellek> = Default::default(); }

/// Her kare başında: eski aygıtın resimlerini at, uzun süredir kullanılmayan yazı ve resimleri bırak.
pub(super) fn onbellek_kare() {
    ONBELLEK.with(|o| {
        let mut o = o.borrow_mut();
        o.kare += 1;
        if o.nesil != nesil() { o.nesil = nesil(); o.resim.clear(); o.simge.clear(); }
        if o.simge.len() > 800 { o.simge.clear() } // canlandırılan boyutlar birikmesin
        let k = o.kare;
        if k % 120 == 0 { o.yazi.retain(|_, v| k - v.kare < 600); o.resim.retain(|_, v| k - v.kare < 600); o.kucuk.retain(|_, v| k - v.1 < 600); }
        if o.yazi.len() > 6000 { o.yazi.retain(|_, v| k - v.kare < 4); }
    })
}

fn yazi_duzeni(m: &str, s: &Yz, w: f32, h: f32) -> Option<(IDWriteTextLayout, f32, f32)> {
    let mut d = DefaultHasher::new();
    (m, s.kalinlik, s.aile, s.yatay, s.dikey, s.sarma, s.esit, s.italik).hash(&mut d);
    [s.boyut, s.satir, s.aralik, w, h].map(f32::to_bits).hash(&mut d);
    let anahtar = d.finish();
    ONBELLEK.with(|o| {
        let mut o = o.borrow_mut();
        let kare = o.kare;
        if let Some(k) = o.yazi.get_mut(&anahtar) { k.kare = kare; return Some((k.l.clone(), k.w, k.h)) }
        unsafe {
            let f = fabrika();
            let b = f.bicim(s.aile, s.boyut, s.kalinlik, s.italik).ok()?;
            let u: Vec<u16> = m.encode_utf16().collect();
            let l = f.dw.CreateTextLayout(&u, &b, w.max(0.0), h.max(0.0)).ok()?;
            let _ = l.SetTextAlignment(match s.yatay { Hiza::Bas => DWRITE_TEXT_ALIGNMENT_LEADING, Hiza::Orta => DWRITE_TEXT_ALIGNMENT_CENTER, Hiza::Son => DWRITE_TEXT_ALIGNMENT_TRAILING });
            let _ = l.SetParagraphAlignment(match s.dikey { Hiza::Bas => DWRITE_PARAGRAPH_ALIGNMENT_NEAR, Hiza::Orta => DWRITE_PARAGRAPH_ALIGNMENT_CENTER, Hiza::Son => DWRITE_PARAGRAPH_ALIGNMENT_FAR });
            let _ = l.SetWordWrapping(if s.sarma { DWRITE_WORD_WRAPPING_EMERGENCY_BREAK } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if s.satir > 0.0 { let _ = l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, s.satir, s.satir * 0.78); }
            let uz = DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 };
            if s.aralik != 0.0 { if let Ok(l1) = l.cast::<IDWriteTextLayout1>() { let _ = l1.SetCharacterSpacing(0.0, s.aralik, 0.0, uz); } }
            if s.esit { if let Ok(t) = f.dw.CreateTypography() { let _ = t.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 }); let _ = l.SetTypography(&t, uz); } }
            let ua = (s.aile as u64) << 48 | (s.kalinlik as u64) << 32 | s.boyut.to_bits() as u64;
            let isaret = match o.uc_nokta.get(&ua) { Some(i) => Some(i.clone()), None => { let i = f.dw.CreateEllipsisTrimmingSign(&b).ok(); if let Some(i) = &i { o.uc_nokta.insert(ua, i.clone()); } i } };
            if let Some(i) = isaret { let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &i); }
            let mut mt = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut mt);
            let k = YaziKayit { l: l.clone(), w: mt.widthIncludingTrailingWhitespace, h: mt.height, kare };
            let c = (l, k.w, k.h);
            o.yazi.insert(anahtar, k);
            Some(c)
        }
    })
}

/// Metnin tek satırlık boyutu.
pub fn olc(m: &str, s: Yz) -> (f32, f32) { yazi_duzeni(m, &Yz { yatay: Hiza::Bas, dikey: Hiza::Bas, sarma: false, ..s }, 100_000.0, 10_000.0).map_or((0.0, 0.0), |(_, w, h)| (w.ceil(), h)) }
/// Verilen genişlikte sarılmış metnin yüksekliği.
pub fn olc_sarili(m: &str, s: Yz, w: f32) -> f32 { yazi_duzeni(m, &Yz { dikey: Hiza::Bas, sarma: true, ..s }, w, 100_000.0).map_or(0.0, |(_, _, h)| h.ceil()) }
/// İmleç yerleri: her karakter sınırının x'i (UTF-16 birimi başına) — metin kutusu için.
pub(super) fn duzen(m: &str, s: Yz, w: f32, h: f32) -> Option<IDWriteTextLayout> { yazi_duzeni(m, &s, w, h).map(|x| x.0) }

/// Bir karenin çizim ve etkileşim bağlamı.
pub struct Ciz<'a> {
    pub g: ID2D1DeviceContext1,
    pub ay: Rc<Aygit>,
    pub p: &'a Pencere,
    pub gi: &'a mut Girdi,
    /// Pencerenin tamamı.
    pub alan: Kutu,
    pub olcek: f32,
    /// Süreç başından beri geçen saniye ve son kareden bu yana geçen süre.
    pub zaman: f64,
    pub dt: f32,
    pub(super) surer: bool,
    pub(super) sonraki: Option<u32>,
    kirpma: Vec<Kutu>,
    donusum: Matrix3x2,
}

/// Kırpma / katman, içindeki çizim çökse bile kapanır (yoksa çizim aygıtı bozuldu sanılır).
struct Kapat(ID2D1DeviceContext1, bool);
impl Drop for Kapat { fn drop(&mut self) { unsafe { if self.1 { self.0.PopLayer() } else { self.0.PopAxisAlignedClip() } } } }

const BIRIM: Matrix3x2 = Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 };

impl<'a> Ciz<'a> {
    pub(super) fn yeni(ay: Rc<Aygit>, p: &'a Pencere, gi: &'a mut Girdi, alan: Kutu, olcek: f32, zaman: f64, dt: f32) -> Ciz<'a> {
        Ciz { g: ay.g.clone(), ay, p, gi, alan, olcek, zaman, dt, surer: false, sonraki: None, kirpma: vec![alan], donusum: BIRIM }
    }

    /// Canlandırma sürüyor: bir sonraki ekran yenilemesinde yeniden çiz.
    pub fn surdur(&mut self) { self.surer = true }
    /// En geç `ms` sonra yeniden çiz (saat gibi seyrek güncellemeler; sürekli çizimden ucuz).
    pub fn sonra(&mut self, ms: u32) { self.sonraki = Some(self.sonraki.map_or(ms, |s| s.min(ms))) }
    /// Ekran pikseline oturt (ince çizgiler bulanmasın).
    pub fn px(&self, v: f32) -> f32 { (v * self.olcek).round() / self.olcek }
    pub fn px_kutu(&self, k: Kutu) -> Kutu { let (x, y) = (self.px(k.x), self.px(k.y)); kutu(x, y, self.px(k.sag_x()) - x, self.px(k.alt_y()) - y) }
    /// Bir ekran pikseli (DIP).
    pub fn ince(&self) -> f32 { 1.0 / self.olcek }

    fn f(&self, r: Renk) -> &ID2D1SolidColorBrush { unsafe { self.ay.firca.SetColor(&r.d2()) }; &self.ay.firca }

    // ---------- şekiller
    pub fn dolgu(&self, k: Kutu, r: f32, renk: Renk) {
        if renk.a <= 0.0 || k.bos() { return }
        let b = self.f(renk);
        unsafe { if r <= 0.0 { self.g.FillRectangle(&k.d2(), b) } else { let r = r.min(k.w / 2.0).min(k.h / 2.0); self.g.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: k.d2(), radiusX: r, radiusY: r }, b) } }
    }
    /// Kutunun içine oturan çerçeve.
    pub fn cerceve(&self, k: Kutu, r: f32, renk: Renk, kalinlik: f32) { if renk.a > 0.0 { let b = self.f(renk).clone(); self.cerceve_f(k, r, &b, kalinlik) } }
    fn cerceve_f(&self, k: Kutu, r: f32, b: &ID2D1Brush, kalinlik: f32) {
        let i = k.ic(kalinlik / 2.0);
        if i.bos() { return }
        let r = (r - kalinlik / 2.0).max(0.0).min(i.w / 2.0).min(i.h / 2.0);
        unsafe { self.g.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: i.d2(), radiusX: r, radiusY: r }, b, kalinlik, None::<&ID2D1StrokeStyle>) }
    }
    pub fn cizgi(&self, a: Vector2, b: Vector2, renk: Renk, kalinlik: f32) { unsafe { self.g.DrawLine(a, b, self.f(renk), kalinlik, &fabrika().yuvarlak) } }
    /// Bir piksellik yatay / dikey ayraç.
    pub fn ayrac_y(&self, x: f32, y: f32, w: f32, renk: Renk) { self.dolgu(kutu(x, self.px(y), w, self.ince()), 0.0, renk) }
    pub fn ayrac_d(&self, x: f32, y: f32, h: f32, renk: Renk) { self.dolgu(kutu(self.px(x), y, self.ince(), h), 0.0, renk) }
    pub fn daire(&self, m: Vector2, r: f32, renk: Renk) { unsafe { self.g.FillEllipse(&D2D1_ELLIPSE { point: m, radiusX: r, radiusY: r }, self.f(renk)) } }
    pub fn halka(&self, m: Vector2, r: f32, renk: Renk, kalinlik: f32) { unsafe { self.g.DrawEllipse(&D2D1_ELLIPSE { point: m, radiusX: r, radiusY: r }, self.f(renk), kalinlik, None::<&ID2D1StrokeStyle>) } }
    /// Yay parçası: açılar derece, 0 = saat 12, saat yönünde.
    pub fn yay(&self, m: Vector2, r: f32, bas: f32, son: f32, renk: Renk, kalinlik: f32) {
        let fark = son - bas;
        if fark.abs() < 0.05 { return }
        if fark.abs() >= 359.9 { return self.halka(m, r, renk, kalinlik) }
        let nk = |a: f32| { let t = (a - 90.0).to_radians(); n(m.x + r * t.cos(), m.y + r * t.sin()) };
        let (a, b) = (nk(bas), nk(son));
        let y = Yol::kur(|y| { y.git(a.x, a.y); y.yay(r, r, 0.0, fark.abs() > 180.0, fark > 0.0, b.x, b.y) });
        self.yol_ciz(&y, renk, kalinlik);
    }
    pub fn yol_doldur(&self, y: &Yol, renk: Renk) { unsafe { self.g.FillGeometry(&y.0, self.f(renk), None::<&ID2D1Brush>) } }
    pub fn yol_ciz(&self, y: &Yol, renk: Renk, kalinlik: f32) { unsafe { self.g.DrawGeometry(&y.0, self.f(renk), kalinlik, &fabrika().yuvarlak) } }

    // ---------- geçişler ve ışık
    fn dogrusal(&self, a: Vector2, b: Vector2, d: &[(f32, Renk)]) -> Option<ID2D1LinearGradientBrush> { unsafe { self.g.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: a, endPoint: b }, None, &self.ay.duraklar(d).ok()?).ok() } }
    fn isinsal(&self, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) -> Option<ID2D1RadialGradientBrush> { unsafe { self.g.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: m, gradientOriginOffset: n(0.0, 0.0), radiusX: rx, radiusY: ry }, None, &self.ay.duraklar(d).ok()?).ok() } }
    fn doldur_f(&self, k: Kutu, r: f32, b: &ID2D1Brush) { let r = r.min(k.w / 2.0).min(k.h / 2.0); unsafe { self.g.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: k.d2(), radiusX: r, radiusY: r }, b) } }
    /// a → b doğrultusunda renk geçişiyle doldurur.
    pub fn gecis(&self, k: Kutu, r: f32, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { if let Some(f) = self.dogrusal(a, b, d) { self.doldur_f(k, r, &f.into()) } }
    pub fn gecis_dikey(&self, k: Kutu, r: f32, d: &[(f32, Renk)]) { self.gecis(k, r, n(k.x, k.y), n(k.x, k.alt_y()), d) }
    pub fn gecis_yatay(&self, k: Kutu, r: f32, d: &[(f32, Renk)]) { self.gecis(k, r, n(k.x, k.y), n(k.sag_x(), k.y), d) }
    /// Kutuyu, merkezi `m` olan ışıkla doldurur.
    pub fn isik(&self, k: Kutu, r: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { if let Some(f) = self.isinsal(m, rx, ry, d) { self.doldur_f(k, r, &f.into()) } }
    /// Çerçeveyi ışıkla çizer: kenarın ışığa yakın yeri parlar.
    pub fn isik_cerceve(&self, k: Kutu, r: f32, kalinlik: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { if let Some(f) = self.isinsal(m, rx, ry, d) { self.cerceve_f(k, r, &f.into(), kalinlik) } }
    pub fn yol_gecis(&self, y: &Yol, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { if let Some(f) = self.dogrusal(a, b, d) { unsafe { self.g.FillGeometry(&y.0, &f, None::<&ID2D1Brush>) } } }
    pub fn yol_isik(&self, y: &Yol, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { if let Some(f) = self.isinsal(m, rx, ry, d) { unsafe { self.g.FillGeometry(&y.0, &f, None::<&ID2D1Brush>) } } }
    pub fn yol_isik_ciz(&self, y: &Yol, kalinlik: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { if let Some(f) = self.isinsal(m, rx, ry, d) { unsafe { self.g.DrawGeometry(&y.0, &f, kalinlik, &fabrika().yuvarlak) } } }
    pub fn yol_gecis_ciz(&self, y: &Yol, kalinlik: f32, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { if let Some(f) = self.dogrusal(a, b, d) { unsafe { self.g.DrawGeometry(&y.0, &f, kalinlik, &fabrika().yuvarlak) } } }

    /// Yumuşak gölge (önceden hesaplanmış dokudan, bulanıklaştırma yapılmaz).
    pub fn golge(&self, k: Kutu, r: f32, yayilma: f32, renk: Renk) { super::golge::ciz(self, k, r, yayilma, renk) }

    // ---------- yazı
    /// Yazıyı kutuya çizer, genişliğini verir.
    pub fn yazi(&self, k: Kutu, m: &str, s: Yz) -> f32 {
        if m.is_empty() || k.bos() { return 0.0 }
        let Some((l, w, _)) = yazi_duzeni(m, &s, k.w, k.h) else { return 0.0 };
        if s.renk.a > 0.0 { unsafe { self.g.DrawTextLayout(n(k.x, k.y), &l, self.f(s.renk), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP) } }
        w.min(k.w)
    }

    // ---------- simge
    /// Çizgi simge: kutunun ortasına, kısa kenara sığdırılır; çizgi kalınlığı boyutla orantılı.
    pub fn simge(&self, k: Kutu, s: Simge, renk: Renk) { let b = k.w.min(k.h); self.simge_kalin(k, s, renk, (b / 11.5).clamp(1.2, 2.4)) }
    pub fn simge_kalin(&self, k: Kutu, s: Simge, renk: Renk, kalinlik: f32) {
        let b = k.w.min(k.h);
        if b < 2.0 || renk.a <= 0.0 { return }
        let o = b / 24.0;
        let anahtar = (s.0.as_ptr() as usize, (b * self.olcek * 4.0) as u32, (kalinlik * 32.0) as u32);
        let g = ONBELLEK.with(|c| {
            let mut c = c.borrow_mut();
            if let Some(g) = c.simge.get(&anahtar) { return Some(g.clone()) }
            let y = c.simge_yol.entry(anahtar.0).or_insert_with(|| Yol::svg(s.0)).clone();
            let g = unsafe { self.g.CreateStrokedGeometryRealization(&y.0, 0.2 / (o * self.olcek), kalinlik / o, &fabrika().yuvarlak).ok()? };
            c.simge.insert(anahtar, g.clone());
            Some(g)
        });
        let Some(g) = g else { return };
        let (x, y) = (self.px(k.mx() - b / 2.0), self.px(k.my() - b / 2.0));
        unsafe {
            self.g.SetTransform(&carp(&Matrix3x2 { m11: o, m12: 0.0, m21: 0.0, m22: o, m31: x, m32: y }, &self.donusum));
            self.g.DrawGeometryRealization(&g, self.f(renk));
            self.g.SetTransform(&self.donusum);
        }
    }

    // ---------- resim
    pub(super) fn bitmap(&self, r: &Resim) -> Option<ID2D1Bitmap1> {
        ONBELLEK.with(|o| {
            let mut o = o.borrow_mut();
            let kare = o.kare;
            if let Some(k) = o.resim.get_mut(&r.kimlik) { k.kare = kare; return Some(k.b.clone()) }
            let b = unsafe { self.g.CreateBitmap(D2D_SIZE_U { width: r.en, height: r.boy }, Some(r.veri.as_ptr() as _), r.en * 4, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() }).ok()? };
            o.resim.insert(r.kimlik, ResimKayit { b: b.clone(), kare });
            Some(b)
        })
    }
    /// Resmi kutuya yayarak çizer. Küçültülecekse tam ekran pikseli boyutunda kopyası bir kez üretilir (kare içinde pahalı ölçekleme yok).
    pub fn resim(&self, k: Kutu, r: &Resim, opak: f32) {
        let (w, h) = ((k.w * self.olcek).round() as u32, (k.h * self.olcek).round() as u32);
        if w == 0 || h == 0 || w * 8 > r.en * 7 || h * 8 > r.boy * 7 { return self.resim_parca(k, r, None, opak) }
        let kucuk = ONBELLEK.with(|o| {
            let mut o = o.borrow_mut();
            let kare = o.kare;
            if let Some(x) = o.kucuk.get_mut(&(r.kimlik, w, h)) { x.1 = kare; return x.0.clone() }
            // canlanan boyutlar her karede yeni kopya üretmesin
            let yeni = o.kucuk_kare == kare && o.kucuk_adet >= 24;
            if o.kucuk_kare != kare { (o.kucuk_kare, o.kucuk_adet) = (kare, 0) }
            if yeni { return None }
            o.kucuk_adet += 1;
            let y = super::resim::kucult(r, w, h).ok();
            o.kucuk.insert((r.kimlik, w, h), (y.clone(), kare));
            y
        });
        match kucuk { Some(y) => self.resim_parca(k, &y, None, opak), None => self.resim_parca(k, r, None, opak) }
    }
    /// Resmin `kaynak` parçasını (piksel) çizer.
    pub fn resim_parca(&self, k: Kutu, r: &Resim, kaynak: Option<Kutu>, opak: f32) {
        if let Some(b) = self.bitmap(r) { let kn = kaynak.map(|x| x.d2()); unsafe { self.g.DrawBitmap(&b, Some(&k.d2()), opak, D2D1_INTERPOLATION_MODE_LINEAR, kn.as_ref().map(|x| x as *const _), None) } }
    }
    /// Oranını koruyarak kutunun ortasına sığdırır; büyütmez. Çizilen yeri verir.
    pub fn resim_sigdir(&self, k: Kutu, r: &Resim, opak: f32) -> Kutu {
        let o = (k.w * self.olcek / r.en as f32).min(k.h * self.olcek / r.boy as f32).min(1.0);
        let h = self.px_kutu(k.ortala(r.en as f32 * o / self.olcek, r.boy as f32 * o / self.olcek));
        self.resim(h, r, opak);
        h
    }
    /// Yuvarlak köşeli, kutuyu dolduracak şekilde kırpılmış resim.
    pub fn resim_kapla(&self, k: Kutu, r: f32, rs: &Resim, opak: f32) {
        let Some(b) = self.bitmap(rs) else { return };
        let o = (k.w / rs.en as f32).max(k.h / rs.boy as f32);
        let t = Matrix3x2 { m11: o, m12: 0.0, m21: 0.0, m22: o, m31: k.x + (k.w - rs.en as f32 * o) / 2.0, m32: k.y + (k.h - rs.boy as f32 * o) / 2.0 };
        unsafe {
            if let Ok(f) = self.g.CreateBitmapBrush(&b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR }), Some(&D2D1_BRUSH_PROPERTIES { opacity: opak, transform: t })) { self.doldur_f(k, r, &f.into()) }
        }
    }

    // ---------- kırpma, saydamlık, dönüşüm
    pub fn icinde<T>(&mut self, k: Kutu, f: impl FnOnce(&mut Self) -> T) -> T {
        unsafe { self.g.PushAxisAlignedClip(&k.d2(), D2D1_ANTIALIAS_MODE_ALIASED) };
        let _kapat = Kapat(self.g.clone(), false);
        let e = self.kirpma.last().copied().unwrap_or(self.alan);
        self.kirpma.push(e.kesisim(&self.disari(k)));
        let s = f(self);
        self.kirpma.pop();
        s
    }
    /// Yuvarlak köşeli kırpma ve / veya grup saydamlığı (katman açar; ucuz değil, küçük alanlarda kullan).
    pub fn katman<T>(&mut self, k: Kutu, r: f32, opak: f32, f: impl FnOnce(&mut Self) -> T) -> T {
        unsafe {
            let maske: Option<ID2D1Geometry> = (r > 0.0).then(|| fabrika().d2.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: k.d2(), radiusX: r, radiusY: r }).ok().map(Into::into)).flatten();
            let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: k.d2(), geometricMask: ManuallyDrop::new(maske), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: BIRIM, opacity: opak, opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
            self.g.PushLayer(&p, None::<&ID2D1Layer>);
            ManuallyDrop::drop(&mut p.geometricMask);
        }
        let _kapat = Kapat(self.g.clone(), true);
        let e = self.kirpma.last().copied().unwrap_or(self.alan);
        self.kirpma.push(e.kesisim(&self.disari(k)));
        let s = f(self);
        self.kirpma.pop();
        s
    }
    /// İçeriği `merkez` etrafında ölçekler ve kaydırır (etkileşim bölgeleri de birlikte taşınır).
    pub fn donustur<T>(&mut self, dx: f32, dy: f32, olcek: f32, merkez: Vector2, f: impl FnOnce(&mut Self) -> T) -> T {
        let y = Matrix3x2 { m11: olcek, m12: 0.0, m21: 0.0, m22: olcek, m31: merkez.x * (1.0 - olcek) + dx, m32: merkez.y * (1.0 - olcek) + dy };
        self.matris(y, f)
    }
    /// Derece cinsinden döndürür (yalnız çizim için; bölgeler dönmez).
    pub fn dondur<T>(&mut self, derece: f32, m: Vector2, f: impl FnOnce(&mut Self) -> T) -> T {
        let (s, c) = derece.to_radians().sin_cos();
        self.matris(Matrix3x2 { m11: c, m12: s, m21: -s, m22: c, m31: m.x - m.x * c + m.y * s, m32: m.y - m.x * s - m.y * c }, f)
    }
    fn matris<T>(&mut self, y: Matrix3x2, f: impl FnOnce(&mut Self) -> T) -> T {
        let e = self.donusum;
        self.donusum = carp(&y, &e);
        unsafe { self.g.SetTransform(&self.donusum) };
        let s = f(self);
        self.donusum = e;
        unsafe { self.g.SetTransform(&self.donusum) };
        s
    }
    /// Yerel kutunun pencere koordinatı.
    pub(super) fn disari(&self, k: Kutu) -> Kutu { let d = &self.donusum; kutu(k.x * d.m11 + d.m31, k.y * d.m22 + d.m32, k.w * d.m11, k.h * d.m22) }

    // ---------- etkileşim
    /// Tıklanabilir bölge. Aynı yerde birden çok bölge varsa sonuncusu üsttedir.
    pub fn bolge(&mut self, id: u64, k: Kutu) -> Etki { self.bolge_ayrinti(id, k, Imlec::El, true, "", Rol::Dugme) }
    /// Ekran okuyucuya adıyla görünen bölge.
    pub fn bolge_ayrinti(&mut self, id: u64, k: Kutu, imlec: Imlec, odaklanir: bool, ad: &str, rol: Rol) -> Etki {
        let g = self.disari(k).kesisim(self.kirpma.last().unwrap_or(&self.alan));
        let d = self.donusum;
        self.gi.kaydet(Bolge { kimlik: id, kutu: g, imlec, odaklanir, ad: ad.to_string(), rol }, |x, y| ((x - d.m31) / d.m11, (y - d.m32) / d.m22))
    }
    /// Fare konumu (yerel koordinat); pencere dışındaysa yok.
    pub fn fare(&self) -> Option<Vector2> { let d = &self.donusum; self.gi.fare.map(|(x, y)| n((x - d.m31) / d.m11, (y - d.m32) / d.m22)) }
    /// Fare her kıpırdadığında bu pencereyi yeniden çiz (dalga gibi imleci izleyen çizimler).
    pub fn fareyi_izle(&mut self) { self.gi.fareyi_izle = true }
    /// Pencerenin bu bölümünden tutulup taşınabilmesi (başlık çubuğu).
    pub fn tasima_alani(&mut self, k: Kutu) { let k = self.disari(k); self.gi.tasima.push(k) }

    /// Yay canlandırması: `hedef`e yumuşakça giden değer. Sertlik: 120 ağır, 260 dengeli, 500 çabuk.
    pub fn yaylan(&mut self, id: u64, hedef: f32, sertlik: f32) -> f32 {
        let (v, surer) = self.gi.yaylan(id, hedef, sertlik, 1.0, self.dt);
        self.surer |= surer;
        v
    }
    /// Salınımlı yay (sönüm < 1 taşar).
    pub fn yaylan_sonum(&mut self, id: u64, hedef: f32, sertlik: f32, sonum: f32) -> f32 {
        let (v, surer) = self.gi.yaylan(id, hedef, sertlik, sonum, self.dt);
        self.surer |= surer;
        v
    }
    /// 0-1 arası üzerinde / seçili geçişi.
    pub fn gec(&mut self, id: u64, acik: bool) -> f32 { self.yaylan(id, acik as u8 as f32, 420.0).clamp(0.0, 1.0) }
    /// Fare bölgenin üzerinde durunca ipucu gösterir.
    pub fn ipucu(&mut self, e: &Etki, m: &str) { if e.uzerinde && !m.is_empty() { self.gi.ipucu = Some((e.kimlik, m.to_string(), self.disari(e.kutu))) } }
}

/// a sonra b.
fn carp(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 { m11: a.m11 * b.m11 + a.m12 * b.m21, m12: a.m11 * b.m12 + a.m12 * b.m22, m21: a.m21 * b.m11 + a.m22 * b.m21, m22: a.m21 * b.m12 + a.m22 * b.m22, m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31, m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32 }
}
