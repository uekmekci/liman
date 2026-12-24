//! Çizim bağlamı: bir karede hem çizer hem etkileşimi okur (anlık kip). Bütün ölçüler DIP.
//!
//! Buradaki çizim işlevleri yalnız komut kaydeder; Direct2D'ye çizici iş parçacığı çevirir (`cizici.rs`). Arayüz çiziciyi beklemez.
use super::{aygit::*, girdi::*, pencere::Pencere, simge::Simge, tur::*};
use std::{cell::RefCell, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, ops::Deref, sync::{Arc, atomic::{AtomicU64, Ordering}}};
use windows::{Win32::Graphics::DirectWrite::*, core::*};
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

/// Hazır yol (şekil): yalnız veri, iş parçacıkları arasında taşınır. `Yol::kur(|y| ...)` ile üretilir, istenirse saklanıp yeniden çizilir.
#[derive(Clone)]
pub struct Yol(pub(super) Arc<Vec<Parca>>);
#[derive(Clone, Copy)]
pub(super) enum Parca { Git(f32, f32), Cizgi(f32, f32), Egri([f32; 6]), Egri2([f32; 4]), Yay { rx: f32, ry: f32, donus: f32, buyuk: bool, saat: bool, x: f32, y: f32 }, Kapat }
pub struct YolKurucu(Vec<Parca>);
impl Yol {
    pub fn kur(f: impl FnOnce(&mut YolKurucu)) -> Yol { let mut k = YolKurucu(Vec::new()); f(&mut k); Yol(Arc::new(k.0)) }
    /// SVG yol verisinden ("M4 6h16…").
    pub fn svg(d: &str) -> Yol { Yol::kur(|y| super::svg::yol(d, y)) }
}
impl YolKurucu {
    /// Yeni parça başlatır (önceki açık kalır).
    pub fn git(&mut self, x: f32, y: f32) { self.0.push(Parca::Git(x, y)) }
    pub fn cizgi(&mut self, x: f32, y: f32) { self.0.push(Parca::Cizgi(x, y)) }
    pub fn egri(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { self.0.push(Parca::Egri([x1, y1, x2, y2, x, y])) }
    pub fn egri2(&mut self, x1: f32, y1: f32, x: f32, y: f32) { self.0.push(Parca::Egri2([x1, y1, x, y])) }
    /// Yay: yarıçaplar, dönüş (derece), büyük yay mı, saat yönünde mi, bitiş.
    pub fn yay(&mut self, rx: f32, ry: f32, donus: f32, buyuk: bool, saat: bool, x: f32, y: f32) { self.0.push(Parca::Yay { rx, ry, donus, buyuk, saat, x, y }) }
    pub fn kapat(&mut self) { self.0.push(Parca::Kapat) }
}

/// Aygıta olduğu gibi yüklenen büyük ham görüntü (BGRX, opak; dondurulmuş ekran): kopyası tutulmaz, en yakın pikselle çizilir.
pub trait Ham: Send + Sync { fn boyut(&self) -> (u32, u32); fn veri(&self) -> &[u8]; }

/// Renk durakları: (konum 0-1, renk).
pub(super) type Durak = Vec<(f32, Renk)>;
pub(super) enum Firca { Duz(Renk), Dogrusal(Vector2, Vector2, Durak), Isinsal(Vector2, f32, f32, Durak) }
/// Kaydedilen çizim komutu. Çizici iş parçacığı sırayla Direct2D'ye çevirir (`cizici::Aygit::oynat`).
pub(super) enum Komut {
    /// Yarıçap eksiyse köşesiz dikdörtgen.
    Dolgu(Kutu, f32, Firca),
    Cerceve(Kutu, f32, Firca, f32),
    Cizgi(Vector2, Vector2, Renk, f32),
    /// Merkez, yarıçaplar; kalınlık yoksa dolu.
    Elips(Vector2, f32, f32, Renk, Option<f32>),
    YolDoldur(Yol, Firca),
    /// Kalınlık; uçlar düz mü (fosforlu kalem), yoksa yuvarlak.
    YolCiz(Yol, Firca, f32, bool),
    /// Renkli yazı tipi (emoji) açık mı, kutusuna kırpılsın mı.
    Yazi(Vector2, IDWriteTextLayout, Renk, bool, bool),
    /// 24'lük ızgaradaki çizgi simge: kenar boyu, sol üst köşe.
    Simge { s: Simge, b: f32, x: f32, y: f32, kalinlik: f32, renk: Renk },
    Resim { r: Resim, hedef: Kutu, kaynak: Option<Kutu>, opak: f32, yakin: bool },
    /// Resimle doldurulmuş yuvarlak köşeli kutu.
    ResimFirca { r: Resim, k: Kutu, yaricap: f32, opak: f32, m: Matrix3x2 },
    Ham(Arc<dyn Ham>, Kutu),
    Kirp(Kutu),
    /// Sınır, köşe yarıçapı, saydamlık, maske.
    Katman(Kutu, f32, f32, Option<Yol>),
    /// Son açılan kırpmayı ya da katmanı kapatır.
    Bitti,
    Donusum(Matrix3x2),
}

struct YaziKayit { l: IDWriteTextLayout, w: f32, h: f32, kare: u64 }
#[derive(Default)]
struct Onbellek { kare: u64, yazi: HashMap<u64, YaziKayit>, kucuk: HashMap<(u64, u32, u32), (Option<Resim>, u64)>, /** bu karede küçültmeye giden süre */ kucuk_sure: std::time::Duration, /** küçültülemeden kabaca çizilen resim var: sıradaki karede tamamlansın */ eksik: bool }
thread_local! { static ONBELLEK: RefCell<Onbellek> = Default::default(); }

/// Bir karede resim küçültmeye ayrılan süre.
const KUCULT_BUTCE: std::time::Duration = std::time::Duration::from_millis(5);
/// Son karede nitelikli küçültülemeyen resim kaldı mı (pencere bir kare daha çizer; simge pürüzlü kalmasın).
pub(super) fn eksik_kaldi() -> bool { ONBELLEK.with(|o| std::mem::take(&mut o.borrow_mut().eksik)) }
#[cfg(test)] pub(super) fn kucultulen(k: &[u64]) -> usize { ONBELLEK.with(|o| { let o = o.borrow(); k.iter().filter(|k| o.kucuk.keys().any(|x| x.0 == **k)).count() }) }
/// Her kare başında: uzun süredir kullanılmayan yazı düzenlerini ve küçültülmüş resimleri bırak.
pub(super) fn onbellek_kare() {
    ONBELLEK.with(|o| {
        let mut o = o.borrow_mut();
        o.kare += 1;
        o.kucuk_sure = Default::default();
        let k = o.kare;
        if k % 120 == 0 { o.yazi.retain(|_, v| k - v.kare < 600); o.kucuk.retain(|_, v| k - v.1 < 600); }
        if o.yazi.len() > 6000 { o.yazi.retain(|_, v| k - v.kare < 4); }
        if o.kucuk.len() > 100 && o.kucuk.values().filter_map(|v| v.0.as_ref()).map(|r| r.veri.len()).sum::<usize>() > 32 << 20 { o.kucuk.retain(|_, v| k - v.1 < 4) }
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
            let mut mt = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut mt);
            // "…" yalnız sığmayan yazıya ve her düzene kendi işareti: düzen çiziciye geçer, Microsoft yazı nesnelerinin iki iş parçacığından
            // birden kullanılabileceğini söylemiyor ("may not be thread-safe"); paylaşılan işareti arayüz ölçerken çizici çiziyor olurdu
            if mt.widthIncludingTrailingWhitespace > w || mt.height > h { if let Ok(i) = f.dw.CreateEllipsisTrimmingSign(&l) { let _ = l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &i); let _ = l.GetMetrics(&mut mt); } }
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


/// Çizim komutlarının kaydı. Penceresiz de kullanılır (resmin üstüne çizim): `Kayit::yeni(1.0)`, sonra `resme_ciz`.
pub struct Kayit { pub olcek: f32, l: RefCell<Vec<Komut>> }

impl Kayit {
    pub fn yeni(olcek: f32) -> Kayit { Kayit { olcek, l: RefCell::new(Vec::with_capacity(256)) } }
    fn ekle(&self, k: Komut) { self.l.borrow_mut().push(k) }
    pub(super) fn bitir(self) -> Vec<Komut> { self.l.into_inner() }

    /// Ekran pikseline oturt (ince çizgiler bulanmasın).
    pub fn px(&self, v: f32) -> f32 { (v * self.olcek).round() / self.olcek }
    pub fn px_kutu(&self, k: Kutu) -> Kutu { let (x, y) = (self.px(k.x), self.px(k.y)); kutu(x, y, self.px(k.sag_x()) - x, self.px(k.alt_y()) - y) }
    /// Bir ekran pikseli (DIP).
    pub fn ince(&self) -> f32 { 1.0 / self.olcek }

    // ---------- şekiller
    pub fn dolgu(&self, k: Kutu, r: f32, renk: Renk) { if renk.a > 0.0 && !k.bos() { self.ekle(Komut::Dolgu(k, if r <= 0.0 { -1.0 } else { r.min(k.w / 2.0).min(k.h / 2.0) }, Firca::Duz(renk))) } }
    /// Kutunun içine oturan çerçeve.
    pub fn cerceve(&self, k: Kutu, r: f32, renk: Renk, kalinlik: f32) { if renk.a > 0.0 { self.cerceve_f(k, r, Firca::Duz(renk), kalinlik) } }
    fn cerceve_f(&self, k: Kutu, r: f32, f: Firca, kalinlik: f32) {
        let i = k.ic(kalinlik / 2.0);
        if !i.bos() { self.ekle(Komut::Cerceve(i, (r - kalinlik / 2.0).max(0.0).min(i.w / 2.0).min(i.h / 2.0), f, kalinlik)) }
    }
    pub fn cizgi(&self, a: Vector2, b: Vector2, renk: Renk, kalinlik: f32) { self.ekle(Komut::Cizgi(a, b, renk, kalinlik)) }
    /// Bir piksellik yatay / dikey ayraç.
    pub fn ayrac_y(&self, x: f32, y: f32, w: f32, renk: Renk) { self.dolgu(kutu(x, self.px(y), w, self.ince()), 0.0, renk) }
    pub fn ayrac_d(&self, x: f32, y: f32, h: f32, renk: Renk) { self.dolgu(kutu(self.px(x), y, self.ince(), h), 0.0, renk) }
    pub fn daire(&self, m: Vector2, r: f32, renk: Renk) { self.ekle(Komut::Elips(m, r, r, renk, None)) }
    pub fn halka(&self, m: Vector2, r: f32, renk: Renk, kalinlik: f32) { self.ekle(Komut::Elips(m, r, r, renk, Some(kalinlik))) }
    /// Kutuya oturan elipsin çizgisi.
    pub fn elips(&self, k: Kutu, renk: Renk, kalinlik: f32) { self.ekle(Komut::Elips(k.orta(), k.w / 2.0, k.h / 2.0, renk, Some(kalinlik))) }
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
    pub fn yol_doldur(&self, y: &Yol, renk: Renk) { self.ekle(Komut::YolDoldur(y.clone(), Firca::Duz(renk))) }
    /// Yuvarlak uçlu ve köşeli çizgi.
    pub fn yol_ciz(&self, y: &Yol, renk: Renk, kalinlik: f32) { self.ekle(Komut::YolCiz(y.clone(), Firca::Duz(renk), kalinlik, false)) }
    /// Düz uçlu çizgi (fosforlu kalem).
    pub fn yol_ciz_duz(&self, y: &Yol, renk: Renk, kalinlik: f32) { self.ekle(Komut::YolCiz(y.clone(), Firca::Duz(renk), kalinlik, true)) }

    // ---------- geçişler ve ışık
    fn doldur_f(&self, k: Kutu, r: f32, f: Firca) { self.ekle(Komut::Dolgu(k, r.min(k.w / 2.0).min(k.h / 2.0).max(0.0), f)) }
    /// a → b doğrultusunda renk geçişiyle doldurur.
    pub fn gecis(&self, k: Kutu, r: f32, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { self.doldur_f(k, r, Firca::Dogrusal(a, b, d.to_vec())) }
    pub fn gecis_dikey(&self, k: Kutu, r: f32, d: &[(f32, Renk)]) { self.gecis(k, r, n(k.x, k.y), n(k.x, k.alt_y()), d) }
    pub fn gecis_yatay(&self, k: Kutu, r: f32, d: &[(f32, Renk)]) { self.gecis(k, r, n(k.x, k.y), n(k.sag_x(), k.y), d) }
    /// Kutuyu, merkezi `m` olan ışıkla doldurur.
    pub fn isik(&self, k: Kutu, r: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { self.doldur_f(k, r, Firca::Isinsal(m, rx, ry, d.to_vec())) }
    /// Çerçeveyi ışıkla çizer: kenarın ışığa yakın yeri parlar.
    pub fn isik_cerceve(&self, k: Kutu, r: f32, kalinlik: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { self.cerceve_f(k, r, Firca::Isinsal(m, rx, ry, d.to_vec()), kalinlik) }
    pub fn yol_gecis(&self, y: &Yol, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { self.ekle(Komut::YolDoldur(y.clone(), Firca::Dogrusal(a, b, d.to_vec()))) }
    pub fn yol_isik(&self, y: &Yol, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { self.ekle(Komut::YolDoldur(y.clone(), Firca::Isinsal(m, rx, ry, d.to_vec()))) }
    pub fn yol_isik_ciz(&self, y: &Yol, kalinlik: f32, m: Vector2, rx: f32, ry: f32, d: &[(f32, Renk)]) { self.ekle(Komut::YolCiz(y.clone(), Firca::Isinsal(m, rx, ry, d.to_vec()), kalinlik, false)) }
    pub fn yol_gecis_ciz(&self, y: &Yol, kalinlik: f32, a: Vector2, b: Vector2, d: &[(f32, Renk)]) { self.ekle(Komut::YolCiz(y.clone(), Firca::Dogrusal(a, b, d.to_vec()), kalinlik, false)) }

    /// Yumuşak gölge (önceden hesaplanmış dokudan, bulanıklaştırma yapılmaz).
    pub fn golge(&self, k: Kutu, r: f32, yayilma: f32, renk: Renk) { super::golge::ciz(self, k, r, yayilma, renk) }

    // ---------- yazı
    /// Yazıyı kutuya çizer, genişliğini verir.
    pub fn yazi(&self, k: Kutu, m: &str, s: Yz) -> f32 { self.yazi_ic(k, m, s, true) }
    /// Kutusundan taşabilen yazı (kırpılmaz): resmin üstüne yazılan not.
    pub fn yazi_tasan(&self, k: Kutu, m: &str, s: Yz) -> f32 { self.yazi_ic(k, m, s, false) }
    fn yazi_ic(&self, k: Kutu, m: &str, s: Yz, kirp: bool) -> f32 {
        if m.is_empty() || k.bos() { return 0.0 }
        let Some((l, w, _)) = yazi_duzeni(m, &s, k.w, k.h) else { return 0.0 };
        if s.renk.a > 0.0 { self.ekle(Komut::Yazi(n(k.x, k.y), l, s.renk, true, kirp)) }
        w.min(k.w)
    }
    /// Hazır düzeni çizer (metin kutusu: imleç yerleri aynı düzenden okunur).
    pub(super) fn duzen_ciz(&self, yer: Vector2, l: &IDWriteTextLayout, renk: Renk) { self.ekle(Komut::Yazi(yer, l.clone(), renk, false, true)) }

    // ---------- simge
    /// Çizgi simge: kutunun ortasına, kısa kenara sığdırılır; çizgi kalınlığı boyutla orantılı.
    pub fn simge(&self, k: Kutu, s: Simge, renk: Renk) { let b = k.w.min(k.h); self.simge_kalin(k, s, renk, (b / 11.5).clamp(1.2, 2.4)) }
    pub fn simge_kalin(&self, k: Kutu, s: Simge, renk: Renk, kalinlik: f32) {
        let b = k.w.min(k.h);
        if b >= 2.0 && renk.a > 0.0 { self.ekle(Komut::Simge { s, b, x: self.px(k.mx() - b / 2.0), y: self.px(k.my() - b / 2.0), kalinlik, renk }) }
    }

    // ---------- resim
    /// Resmi kutuya yayarak çizer. Küçültülecekse tam ekran pikseli boyutunda kopyası bir kez üretilir (kare içinde pahalı ölçekleme yok).
    pub fn resim(&self, k: Kutu, r: &Resim, opak: f32) {
        let (w, h) = ((k.w * self.olcek).round() as u32, (k.h * self.olcek).round() as u32);
        if w == 0 || h == 0 || w * 8 > r.en * 7 || h * 8 > r.boy * 7 { return self.resim_parca(k, r, None, opak) }
        let kucuk = ONBELLEK.with(|o| {
            let mut o = o.borrow_mut();
            let kare = o.kare;
            if let Some(x) = o.kucuk.get_mut(&(r.kimlik, w, h)) { x.1 = kare; return x.0.clone() }
            // küçültme arayüzde yapılır (simge başına 0,6 ms, zayıf işlemcide birkaç katı): yüzlerce simge birden gelince kareler arasında bölünür
            if o.kucuk_sure > KUCULT_BUTCE { o.eksik = true; return None }
            let bas = std::time::Instant::now();
            let y = super::resim::kucult(r, w, h).ok();
            o.kucuk_sure += bas.elapsed();
            o.kucuk.insert((r.kimlik, w, h), (y.clone(), kare));
            y
        });
        match kucuk { Some(y) => self.resim_parca(k, &y, None, opak), None => self.resim_parca(k, r, None, opak) }
    }
    /// Resmin `kaynak` parçasını (piksel) çizer.
    pub fn resim_parca(&self, k: Kutu, r: &Resim, kaynak: Option<Kutu>, opak: f32) { self.ekle(Komut::Resim { r: r.clone(), hedef: k, kaynak, opak, yakin: false }) }
    /// Yumuşatmadan, her pikseli kare olarak büyütür (mozaik).
    pub fn resim_yakin(&self, k: Kutu, r: &Resim) { self.ekle(Komut::Resim { r: r.clone(), hedef: k, kaynak: None, opak: 1.0, yakin: true }) }
    /// Oranını koruyarak kutunun ortasına sığdırır; büyütmez. Çizilen yeri verir.
    pub fn resim_sigdir(&self, k: Kutu, r: &Resim, opak: f32) -> Kutu {
        let o = (k.w * self.olcek / r.en as f32).min(k.h * self.olcek / r.boy as f32).min(1.0);
        let h = self.px_kutu(k.ortala(r.en as f32 * o / self.olcek, r.boy as f32 * o / self.olcek));
        self.resim(h, r, opak);
        h
    }
    /// Yuvarlak köşeli, kutuyu dolduracak şekilde kırpılmış resim.
    pub fn resim_kapla(&self, k: Kutu, r: f32, rs: &Resim, opak: f32) {
        let o = (k.w / rs.en as f32).max(k.h / rs.boy as f32);
        let m = Matrix3x2 { m11: o, m12: 0.0, m21: 0.0, m22: o, m31: k.x + (k.w - rs.en as f32 * o) / 2.0, m32: k.y + (k.h - rs.boy as f32 * o) / 2.0 };
        self.ekle(Komut::ResimFirca { r: rs.clone(), k, yaricap: r.min(k.w / 2.0).min(k.h / 2.0).max(0.0), opak, m })
    }
    /// Ham ekran görüntüsünü kutuya çizer.
    pub fn ham(&self, k: Kutu, r: Arc<dyn Ham>) { self.ekle(Komut::Ham(r, k)) }
    /// `f`in çizdikleri `k` kutusuna kırpılır (etkileşim bölgeleri için `Ciz::icinde`).
    pub fn kirp(&self, k: Kutu, f: impl FnOnce()) { self.ekle(Komut::Kirp(k)); f(); self.ekle(Komut::Bitti) }
}

/// Kaydı `w` × `h` piksellik resmin (önçarpılmış BGRA) üstüne çizer; `kok`: resmin sol üst köşesinin çizim koordinatı.
/// Çiziciyi bekler: arayüzden değil, arka plandan çağrılır.
pub fn resme_ciz(v: Vec<u8>, w: u32, h: u32, kok: (f32, f32), k: Kayit) -> Result<Vec<u8>> { super::cizici::resme(v, w, h, kok, k.bitir()) }

/// Bir karenin çizim ve etkileşim bağlamı. Çizim işlevleri `Kayit`tadır.
pub struct Ciz<'a> {
    kayit: Kayit,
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
impl Deref for Ciz<'_> { type Target = Kayit; fn deref(&self) -> &Kayit { &self.kayit } }

pub(super) const BIRIM: Matrix3x2 = Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 };

impl<'a> Ciz<'a> {
    pub(super) fn yeni(p: &'a Pencere, gi: &'a mut Girdi, alan: Kutu, olcek: f32, zaman: f64, dt: f32) -> Ciz<'a> {
        Ciz { kayit: Kayit::yeni(olcek), p, gi, alan, olcek, zaman, dt, surer: false, sonraki: None, kirpma: vec![alan], donusum: BIRIM }
    }
    pub(super) fn bitir(self) -> Vec<Komut> { self.kayit.bitir() }

    /// Canlandırma sürüyor: bir sonraki ekran yenilemesinde yeniden çiz.
    pub fn surdur(&mut self) { self.surer = true }
    /// En geç `ms` sonra yeniden çiz (saat gibi seyrek güncellemeler; sürekli çizimden ucuz).
    pub fn sonra(&mut self, ms: u32) { self.sonraki = Some(self.sonraki.map_or(ms, |s| s.min(ms))) }

    // ---------- kırpma, saydamlık, dönüşüm
    fn sarili<T>(&mut self, k: Komut, kirp: Option<Kutu>, f: impl FnOnce(&mut Self) -> T) -> T {
        self.ekle(k);
        if let Some(k) = kirp { let e = self.kirpma.last().copied().unwrap_or(self.alan); self.kirpma.push(e.kesisim(&self.disari(k))) }
        let s = f(self);
        if kirp.is_some() { self.kirpma.pop(); }
        self.ekle(Komut::Bitti); // içerideki çizim çökerse açık kalır: çizici kendisi kapatır
        s
    }
    pub fn icinde<T>(&mut self, k: Kutu, f: impl FnOnce(&mut Self) -> T) -> T { self.sarili(Komut::Kirp(k), Some(k), f) }
    /// Yuvarlak köşeli kırpma ve / veya grup saydamlığı (katman açar; ucuz değil, küçük alanlarda kullan).
    pub fn katman<T>(&mut self, k: Kutu, r: f32, opak: f32, f: impl FnOnce(&mut Self) -> T) -> T { self.sarili(Komut::Katman(k, r, opak, None), Some(k), f) }
    /// Yalnız `y` yolunun içini çizer (`k`: yolun sınırı).
    pub fn yolda<T>(&mut self, y: &Yol, k: Kutu, f: impl FnOnce(&mut Self) -> T) -> T { self.sarili(Komut::Katman(k, 0.0, 1.0, Some(y.clone())), None, f) }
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
    /// İçeriği verilen dönüşümle çizer (geçerli dönüşümün üstüne).
    pub fn matris<T>(&mut self, y: Matrix3x2, f: impl FnOnce(&mut Self) -> T) -> T {
        let e = self.donusum;
        self.donusum = carp(&y, &e);
        self.ekle(Komut::Donusum(self.donusum));
        let s = f(self);
        self.donusum = e;
        self.ekle(Komut::Donusum(e));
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
pub(super) fn carp(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 { m11: a.m11 * b.m11 + a.m12 * b.m21, m12: a.m11 * b.m12 + a.m12 * b.m22, m21: a.m21 * b.m11 + a.m22 * b.m21, m22: a.m21 * b.m12 + a.m22 * b.m22, m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31, m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32 }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn sigmayan_yazi_kesilir() {
        let (m, s) = ("Çok uzun bir dosya adı, sığmayacak kadar.txt", yz(13.0));
        let tam = olc(m, s).0;
        let (_, w, _) = yazi_duzeni(m, &s, 80.0, 20.0).unwrap();
        assert!(w <= 80.0 && w > 40.0 && tam > 200.0, "kesilmiş genişlik {w}, tamı {tam}");
        let (_, w, _) = yazi_duzeni("Kısa", &s, 80.0, 20.0).unwrap();
        assert_eq!(w.ceil(), olc("Kısa", s).0, "sığan yazı değişmez");
        // sarılan yazı kutunun boyunu aşarsa son satırda kesilir
        let (_, _, h) = yazi_duzeni(&m.repeat(6), &Yz { dikey: Hiza::Bas, ..s.sar(16.0) }, 120.0, 40.0).unwrap();
        assert!(h <= 48.0, "{h}");
    }
}
