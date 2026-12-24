//! Resmin üstündeki çizimler: nesne olarak tutulur (sanal masaüstü pikselinde), ekrana ve çıktıya aynı kodla çizilir.
use super::ekran::*;
use crate::cekirdek::{aygit::*, *};
use windows::{
    Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM},
    core::Result,
};
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tip { Ok, Kutu, Daire, Cizgi, Kalem, Fosfor, Yazi, Numara, Mozaik, Kapat }
impl Tip {
    /// Dört kalınlık basamağı (%100 ölçekte piksel): çizgi eni, fosforlu ucu, yazı boyu, numara yarıçapı, mozaik karesi.
    pub fn kalinlik(self, i: usize) -> f32 {
        (match self { Tip::Fosfor => [10.0, 16.0, 24.0, 36.0], Tip::Yazi => [14.0, 19.0, 27.0, 40.0], Tip::Numara => [11.0, 14.0, 19.0, 26.0], Tip::Mozaik => [16.0, 20.0, 28.0, 40.0], _ => [2.0, 3.0, 5.0, 8.0] })[i.min(3)]
    }
    pub fn renkli(self) -> bool { self != Tip::Mozaik }
    pub fn kalinlikli(self) -> bool { self != Tip::Kapat }
}

#[derive(Clone, Debug)]
pub struct Isaret {
    pub tip: Tip,
    /// Serbest çizgide bütün noktalar; ötekilerde baş ve son (yazıda sol üst, numarada merkez ve varsa gösterdiği yer).
    pub n: Vec<Vector2>,
    pub renk: Renk,
    pub kalin: f32,
    pub yazi: String,
    /// Mozaiğin küçük kareleri (her piksel bir kare).
    pub mozaik: Option<Resim>,
}

pub const SATIR: f32 = 1.35;
fn yazi_stili(boyut: f32) -> Yz { yz(boyut).kalin(600) }
fn uzak(a: Vector2, b: Vector2) -> f32 { (a.x - b.x).hypot(a.y - b.y) }
/// Noktanın doğru parçasına uzaklığı.
fn parcaya(p: Vector2, a: Vector2, b: Vector2) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let k = dx * dx + dy * dy;
    let t = if k <= 0.0 { 0.0 } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / k).clamp(0.0, 1.0) };
    uzak(p, n(a.x + dx * t, a.y + dy * t))
}
/// Okun iki kanadının ucu: gövdeye 25°, çizgiyle orantılı, kısa okta gövdenin yarısını geçmez.
pub fn kanatlar(a: Vector2, b: Vector2, kalin: f32) -> [Vector2; 2] {
    let u = uzak(a, b).max(0.001);
    let k = (4.0 * kalin + 4.0).min(u / 2.0) / u;
    let (vx, vy) = ((a.x - b.x) * k, (a.y - b.y) * k);
    [25f32, -25.0].map(|d| { let (s, c) = d.to_radians().sin_cos(); n(b.x + vx * c - vy * s, b.y + vx * s + vy * c) })
}
/// Shift: çizgi ve ok 45°'lik yönlere, kutu ve daire eşit kenara oturur.
pub fn kisitla(tip: Tip, a: Vector2, b: Vector2) -> Vector2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    match tip {
        Tip::Cizgi | Tip::Ok => { let (u, k) = (dx.hypot(dy), std::f32::consts::FRAC_PI_4); let y = (dy.atan2(dx) / k).round() * k; n(a.x + u * y.cos(), a.y + u * y.sin()) }
        Tip::Kutu | Tip::Daire | Tip::Mozaik | Tip::Kapat => { let k = dx.abs().max(dy.abs()); n(a.x + k.copysign(dx), a.y + k.copysign(dy)) }
        _ => b,
    }
}

impl Isaret {
    pub fn yeni(tip: Tip, bas: Vector2, renk: Renk, kalin: f32) -> Isaret { Isaret { tip, n: vec![bas], renk, kalin, yazi: String::new(), mozaik: None } }
    fn son(&self) -> Vector2 { *self.n.last().unwrap() }
    fn iki(&self) -> Kutu { let (a, b) = (self.n[0], self.son()); kutu(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs()) }
    /// Kapladığı yer (çizgi kalınlığı içinde).
    pub fn sinir(&self) -> Kutu {
        match self.tip {
            Tip::Yazi => { let w = self.yazi.lines().map(|s| olc(s, yazi_stili(self.kalin)).0).fold(0.0, f32::max); kutu(self.n[0].x, self.n[0].y, w, self.yazi.split('\n').count() as f32 * self.kalin * SATIR) }
            Tip::Numara => self.n.iter().skip(1).fold(kutu(self.n[0].x, self.n[0].y, 0.0, 0.0).ic(0.0), |k, p| { let (x, y) = (k.x.min(p.x), k.y.min(p.y)); kutu(x, y, k.sag_x().max(p.x) - x, k.alt_y().max(p.y) - y) }).buyut(self.kalin),
            Tip::Mozaik | Tip::Kapat => self.iki(),
            _ => {
                let u = if self.tip == Tip::Ok { kanatlar(self.n[0], self.son(), self.kalin).to_vec() } else { vec![] };
                let (mut a, mut b) = (self.n[0], self.n[0]);
                for p in self.n.iter().chain(&u) { a = n(a.x.min(p.x), a.y.min(p.y)); b = n(b.x.max(p.x), b.y.max(p.y)); }
                kutu(a.x, a.y, b.x - a.x, b.y - a.y).buyut(self.kalin / 2.0)
            }
        }
    }
    /// Nokta çizimin üstünde mi (çizgide çizginin kendisi, dolu olanda içi).
    pub fn degiyor(&self, p: Vector2, pay: f32) -> bool {
        let (e, k) = (self.kalin / 2.0 + pay, self.iki());
        let cizgi = |l: &[Vector2]| if l.len() < 2 { uzak(l[0], p) <= e } else { l.windows(2).any(|c| parcaya(p, c[0], c[1]) <= e) };
        match self.tip {
            Tip::Kalem | Tip::Fosfor | Tip::Cizgi => cizgi(&self.n),
            Tip::Ok => { let [x, y] = kanatlar(self.n[0], self.son(), self.kalin); cizgi(&[self.n[0], self.son(), x]) || cizgi(&[self.son(), y]) }
            Tip::Kutu => cizgi(&[n(k.x, k.y), n(k.sag_x(), k.y), n(k.sag_x(), k.alt_y()), n(k.x, k.alt_y()), n(k.x, k.y)]),
            Tip::Daire => { let l: Vec<_> = (0..=48).map(|i| { let (s, c) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos(); n(k.mx() + k.w / 2.0 * c, k.my() + k.h / 2.0 * s) }).collect(); cizgi(&l) }
            Tip::Numara => uzak(self.n[0], p) <= self.kalin + pay || self.n.len() > 1 && parcaya(p, self.n[0], self.son()) <= self.kalin * 0.3 + pay,
            Tip::Yazi | Tip::Mozaik | Tip::Kapat => self.sinir().buyut(pay).icinde(p.x, p.y),
        }
    }
    pub fn kaydir(&mut self, dx: f32, dy: f32) { for p in &mut self.n { *p = n(p.x + dx, p.y + dy) } }
    /// Yanlışlıkla tıklanmış (sürüklenmemiş) şekil ya da boş yazı: listeye girmesin.
    pub fn bos(&self) -> bool { match self.tip { Tip::Yazi => self.yazi.trim().is_empty(), Tip::Mozaik | Tip::Kapat => self.iki().w < 3.0 || self.iki().h < 3.0, Tip::Ok | Tip::Kutu | Tip::Daire | Tip::Cizgi => uzak(self.n[0], self.son()) < 3.0, _ => false } }
    /// Mozaiği dondurulmuş resimden (öteki çizimler karışmadan) yeniden hesaplar.
    pub fn mozaikle(&mut self, e: &[Ekran]) { if self.tip == Tip::Mozaik { let k = self.iki(); self.mozaik = mozaik(e, px(k.x.floor() as i32, k.y.floor() as i32, k.w.ceil() as i32, k.h.ceil() as i32), self.kalin.round() as i32) } }
}
trait Buyut { fn buyut(&self, k: f32) -> Kutu; }
impl Buyut for Kutu { fn buyut(&self, k: f32) -> Kutu { kutu(self.x - k, self.y - k, self.w + 2.0 * k, self.h + 2.0 * k) } }

/// Her kareye kendi ortalamasını koyar. Yalnız ortalama tahmin edilerek geri çözülebilir: kareye rastgele sapma eklenir.
fn mozaik(e: &[Ekran], r: Px, kare: i32) -> Option<Resim> {
    if r.bos() { return None }
    static TOHUM: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let tohum = *TOHUM.get_or_init(|| std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), 0));
    let (sut, sat, adim) = ((r.w + kare - 1) / kare, (r.h + kare - 1) / kare, (kare / 8).max(1) as usize);
    let mut v = Vec::with_capacity((sut * sat * 4) as usize);
    for j in 0..sat { for i in 0..sut {
        let (mut t, mut adet) = ([0u32; 3], 0u32);
        for y in (r.y + j * kare..(r.y + (j + 1) * kare).min(r.alt())).step_by(adim) { for x in (r.x + i * kare..(r.x + (i + 1) * kare).min(r.sag())).step_by(adim) {
            if let Some(k) = e.iter().find_map(|e| e.renk(x, y)) { for c in 0..3 { t[c] += k[c] as u32 } adet += 1 }
        } }
        let sapma = (kimlik((tohum, r.x + i * kare, r.y + j * kare)) >> 8) as i32 & 0xFFFF;
        for t in t { v.push(((t / adet.max(1)) as i32 + sapma % 25 - 12).clamp(0, 255) as u8) }
        v.push(255);
    } }
    Some(Resim::yeni(sut as u32, sat as u32, v))
}

/// Çizimleri sırayla çizer; bağlamın dönüşümü sanal pikseli hedefe taşır. Fosforlular en altta, aynı renktekiler tek katman (üst üste binince koyulaşmaz).
pub fn ciz(ay: &Aygit, l: &[&Isaret]) -> Result<()> {
    let (g, f) = (&ay.g, &ay.firca);
    let renk = |r: Renk| unsafe { f.SetColor(&D2D1_COLOR_F { r: r.r, g: r.g, b: r.b, a: r.a }) };
    let mut gruplar: Vec<(Renk, f32, Vec<&Isaret>)> = Vec::new();
    for i in l.iter().filter(|i| i.tip == Tip::Fosfor) {
        match gruplar.iter_mut().find(|x| x.0 == i.renk && x.1 == i.kalin) { Some(x) => x.2.push(i), None => gruplar.push((i.renk, i.kalin, vec![i])) }
    }
    if !gruplar.is_empty() {
        let duz = unsafe { fabrika().d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() }, None)? };
        for (r, k, uye) in gruplar {
            let y = Yol::kur(|y| for i in &uye { if i.n.len() < 2 { let p = i.n[0]; y.git(p.x - k * 0.19, p.y); y.cizgi(p.x + k * 0.19, p.y) } else { serbest(y, &i.n) } });
            renk(r.alfa(0.5));
            unsafe { g.DrawGeometry(&y.0, f, k, &duz) }
        }
    }
    let mut sayi = 0;
    for i in l {
        let (a, b, k) = (i.n[0], i.son(), i.kalin);
        renk(i.renk);
        let uc = &fabrika().yuvarlak;
        unsafe {
            match i.tip {
                Tip::Fosfor => {}
                Tip::Kalem if i.n.len() < 2 => g.FillEllipse(&D2D1_ELLIPSE { point: a, radiusX: k / 2.0, radiusY: k / 2.0 }, f),
                Tip::Kalem => g.DrawGeometry(&Yol::kur(|y| serbest(y, &i.n)).0, f, k, uc),
                Tip::Cizgi => g.DrawLine(a, b, f, k, uc),
                Tip::Ok => { let w = kanatlar(a, b, k); g.DrawGeometry(&Yol::kur(|y| { y.git(a.x, a.y); y.cizgi(b.x, b.y); y.git(w[0].x, w[0].y); y.cizgi(b.x, b.y); y.cizgi(w[1].x, w[1].y) }).0, f, k, uc) }
                Tip::Kutu => g.DrawRectangle(&d2(i.iki()), f, k, uc),
                Tip::Daire => { let e = i.iki(); g.DrawEllipse(&D2D1_ELLIPSE { point: e.orta(), radiusX: e.w / 2.0, radiusY: e.h / 2.0 }, f, k, uc) }
                Tip::Kapat => g.FillRectangle(&d2(i.iki()), f),
                Tip::Mozaik => if let Some(m) = &i.mozaik {
                    let e = i.iki();
                    let e = kutu(e.x.floor(), e.y.floor(), e.w.ceil(), e.h.ceil());
                    let oz = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
                    let bit = g.CreateBitmap(D2D_SIZE_U { width: m.en, height: m.boy }, Some(m.veri.as_ptr() as _), m.en * 4, &oz)?;
                    g.PushAxisAlignedClip(&d2(e), D2D1_ANTIALIAS_MODE_ALIASED);
                    g.DrawBitmap(&bit, Some(&d2(kutu(e.x, e.y, m.en as f32 * k.round(), m.boy as f32 * k.round()))), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
                    g.PopAxisAlignedClip();
                },
                Tip::Yazi => for (s, m) in i.yazi.split('\n').enumerate() { satir(g, f, m, k, Aile::Govde, 600, kutu(a.x, a.y + s as f32 * k * SATIR, 100_000.0, k * SATIR), DWRITE_TEXT_ALIGNMENT_LEADING)? },
                Tip::Numara => {
                    sayi += 1; // numara sıradan gelir: biri silinince sonrakiler kendiliğinden kayar
                    if i.n.len() > 1 && uzak(a, b) > k {
                        let y = (b.y - a.y).atan2(b.x - a.x);
                        let t = |d: f32| n(a.x + k * 0.92 * (y + d).cos(), a.y + k * 0.92 * (y + d).sin());
                        let (p, q) = (t(0.62), t(-0.62));
                        g.FillGeometry(&Yol::kur(|y| { y.git(p.x, p.y); y.cizgi(b.x, b.y); y.cizgi(q.x, q.y); y.kapat() }).0, f, None::<&ID2D1Brush>);
                    }
                    g.FillEllipse(&D2D1_ELLIPSE { point: a, radiusX: k, radiusY: k }, f);
                    renk(if i.renk.isiklilik() > 0.36 { Renk::h(0x14110E) } else { Renk::BEYAZ });
                    let m = sayi.to_string();
                    satir(g, f, &m, k * [1.2, 1.02, 0.8][m.len().min(3) - 1], Aile::Baslik, 600, kutu(a.x - k, a.y - k, 2.0 * k, 2.0 * k), DWRITE_TEXT_ALIGNMENT_CENTER)?;
                }
            }
        }
    }
    Ok(())
}
fn d2(k: Kutu) -> D2D_RECT_F { D2D_RECT_F { left: k.x, top: k.y, right: k.sag_x(), bottom: k.alt_y() } }
/// Elle çizilen çizgi: ardışık noktaların ortalarından geçen eğri, titremeyi alır.
fn serbest(y: &mut ciz::YolKurucu, l: &[Vector2]) {
    y.git(l[0].x, l[0].y);
    for c in l.windows(2).skip(1) { y.egri2(c[0].x, c[0].y, (c[0].x + c[1].x) / 2.0, (c[0].y + c[1].y) / 2.0) }
    let s = l[l.len() - 1];
    y.cizgi(s.x, s.y);
}
unsafe fn satir(g: &ID2D1DeviceContext1, f: &ID2D1SolidColorBrush, m: &str, boyut: f32, aile: Aile, kalin: u16, k: Kutu, yatay: DWRITE_TEXT_ALIGNMENT) -> Result<()> {
    unsafe {
        let fb = fabrika();
        let l = fb.dw.CreateTextLayout(&m.encode_utf16().collect::<Vec<_>>(), &fb.bicim(aile, boyut, kalin, false)?, k.w, k.h)?;
        l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        l.SetTextAlignment(yatay)?;
        l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        g.DrawTextLayout(n(k.x, k.y), &l, f, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        Ok(())
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn i(tip: Tip, a: (f32, f32), b: (f32, f32)) -> Isaret { let mut i = Isaret::yeni(tip, n(a.0, a.1), Renk::h(0xFF3B30), 3.0); i.n.push(n(b.0, b.1)); i }
    #[test] fn ok_ve_kisit() {
        // eski sürümün oku: 3 kalınlıkta 16 piksellik iki kanat, 25°
        for w in kanatlar(n(380.0, 200.0), n(230.0, 130.0), 3.0) { assert!((uzak(w, n(230.0, 130.0)) - 16.0).abs() < 0.01) }
        assert!((uzak(kanatlar(n(0.0, 0.0), n(10.0, 0.0), 3.0)[0], n(10.0, 0.0)) - 5.0).abs() < 0.01, "kısa okta gövdenin yarısı");
        let k = kisitla(Tip::Cizgi, n(0.0, 0.0), n(100.0, 8.0)); assert!(k.y.abs() < 0.01 && k.x > 100.0);
        let k = kisitla(Tip::Kutu, n(0.0, 0.0), n(-30.0, 80.0)); assert_eq!((k.x, k.y), (-80.0, 80.0));
    }
    #[test] fn uzerinde() {
        let k = i(Tip::Kutu, (10.0, 10.0), (110.0, 60.0));
        assert!(k.degiyor(n(60.0, 11.0), 2.0) && !k.degiyor(n(60.0, 35.0), 2.0), "kutunun içi boştur");
        let d = i(Tip::Daire, (0.0, 0.0), (100.0, 100.0)); assert!(d.degiyor(n(100.0, 50.0), 1.0) && !d.degiyor(n(2.0, 2.0), 1.0));
        let o = i(Tip::Kapat, (0.0, 0.0), (50.0, 50.0)); assert!(o.degiyor(n(25.0, 25.0), 0.0));
        let s = k.sinir(); assert_eq!((s.x, s.w), (8.5, 103.0));
        let mut y = i(Tip::Yazi, (0.0, 0.0), (0.0, 0.0)); assert!(y.bos()); y.yazi = "a\nb".into(); assert!(!y.bos() && (y.sinir().h - 2.0 * 3.0 * SATIR).abs() < 0.01);
    }
    #[test] fn mozaik_ortalar() {
        let v: Vec<u8> = (0..64 * 32).flat_map(|i| if i % 64 < 32 { [200, 100, 50, 0] } else { [20, 20, 20, 0] }).collect();
        let e = [Ekran { yer: px(-64, 0, 64, 32), olcek: 1.0, resim: Goruntu::bellekten(64, 32, v) }];
        let m = mozaik(&e, px(-64, 0, 64, 32), 16).unwrap();
        assert_eq!((m.en, m.boy), (4, 2));
        for (g, b) in [(m.veri[0], 200), (m.veri[1], 100), (m.veri[2], 50), (m.veri[12], 20)] { assert!((g as i32 - b).abs() <= 12, "{g} {b}") }
        assert_eq!(e[0].renk(-1, 0), Some([20, 20, 20])); assert_eq!(e[0].renk(0, 0), None);
    }
}
