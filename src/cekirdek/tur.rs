//! Temel türler: Kutu (dikdörtgen, DIP), Renk, kimlik.
use std::hash::{DefaultHasher, Hash, Hasher};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows_numerics::Vector2;

pub fn n(x: f32, y: f32) -> Vector2 { Vector2 { x, y } }

/// Dikdörtgen (DIP). Yerleşim "keserek" yapılır: `ust(40.0)` üstten 40 birim keser ve kesilen parçayı verir.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kutu { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

pub const fn kutu(x: f32, y: f32, w: f32, h: f32) -> Kutu { Kutu { x, y, w, h } }

impl Kutu {
    pub fn sag_x(&self) -> f32 { self.x + self.w }
    pub fn alt_y(&self) -> f32 { self.y + self.h }
    pub fn mx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn my(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn orta(&self) -> Vector2 { n(self.mx(), self.my()) }
    pub fn icinde(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.sag_x() && y >= self.y && y < self.alt_y() }
    pub fn bos(&self) -> bool { self.w <= 0.0 || self.h <= 0.0 }
    /// Dört yandan içeri alır (eksi değer büyütür).
    pub fn ic(&self, k: f32) -> Kutu { self.ic2(k, k) }
    pub fn ic2(&self, yatay: f32, dikey: f32) -> Kutu { kutu(self.x + yatay, self.y + dikey, (self.w - 2.0 * yatay).max(0.0), (self.h - 2.0 * dikey).max(0.0)) }
    pub fn kay(&self, dx: f32, dy: f32) -> Kutu { kutu(self.x + dx, self.y + dy, self.w, self.h) }
    pub fn kesisim(&self, o: &Kutu) -> Kutu {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        kutu(x, y, (self.sag_x().min(o.sag_x()) - x).max(0.0), (self.alt_y().min(o.alt_y()) - y).max(0.0))
    }
    pub fn birlesim(&self, o: &Kutu) -> Kutu {
        if self.bos() { return *o } if o.bos() { return *self }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        kutu(x, y, self.sag_x().max(o.sag_x()) - x, self.alt_y().max(o.alt_y()) - y)
    }
    // --- keserek yerleşim: kesilen parça döner, kutu küçülür
    pub fn ust(&mut self, h: f32) -> Kutu { let h = h.min(self.h); let k = kutu(self.x, self.y, self.w, h); self.y += h; self.h -= h; k }
    pub fn alt(&mut self, h: f32) -> Kutu { let h = h.min(self.h); self.h -= h; kutu(self.x, self.y + self.h, self.w, h) }
    pub fn sol(&mut self, w: f32) -> Kutu { let w = w.min(self.w); let k = kutu(self.x, self.y, w, self.h); self.x += w; self.w -= w; k }
    pub fn sag(&mut self, w: f32) -> Kutu { let w = w.min(self.w); self.w -= w; kutu(self.x + self.w, self.y, w, self.h) }
    /// Ortalanmış w × h kutu.
    pub fn ortala(&self, w: f32, h: f32) -> Kutu { kutu(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h) }
    /// Eşit genişlikte n sütunun i'ncisi.
    pub fn sutun(&self, i: usize, adet: usize, bosluk: f32) -> Kutu {
        let w = (self.w - bosluk * (adet as f32 - 1.0)) / adet as f32;
        kutu(self.x + i as f32 * (w + bosluk), self.y, w, self.h)
    }
    pub(crate) fn d2(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.sag_x(), bottom: self.alt_y() } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Renk { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }

impl Renk {
    pub const BEYAZ: Renk = Renk::h(0xFFFFFF);
    pub const SIYAH: Renk = Renk::h(0x000000);
    pub const YOK: Renk = Renk { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    /// 0xRRGGBB
    pub const fn h(v: u32) -> Renk { Renk { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 } }
    /// Saydamlığı çarpar.
    pub const fn alfa(self, a: f32) -> Renk { Renk { a: self.a * a, ..self } }
    /// "#RRGGBB" ya da "RRGGBB".
    pub fn coz(s: &str) -> Option<Renk> { let s = s.trim().trim_start_matches('#'); (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok().map(Renk::h)).flatten() }
    pub fn yaz(self) -> String { let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8; format!("#{:02X}{:02X}{:02X}", b(self.r), b(self.g), b(self.b)) }
    pub fn karis(self, o: Renk, t: f32) -> Renk {
        let k = |a: f32, b: f32| a + (b - a) * t.clamp(0.0, 1.0);
        Renk { r: k(self.r, o.r), g: k(self.g, o.g), b: k(self.b, o.b), a: k(self.a, o.a) }
    }
    /// Algılanan parlaklık (0-1): üstüne koyu mu açık mı yazılacağına karar vermek için.
    pub fn parlaklik(self) -> f32 { 0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b }
    /// OKLCH (algısal açıklık 0-1, doygunluk, ton derecesi).
    pub fn oklch(self) -> (f32, f32, f32) {
        let d = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let (r, g, b) = (d(self.r), d(self.g), d(self.b));
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let (a, b) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s);
        (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
    }
    /// OKLCH'den; ekranın gösteremediği doygunluk açıklık ve ton korunarak azaltılır.
    pub fn oklch_den(l: f32, c: f32, h: f32) -> Renk {
        let dene = |c: f32| {
            let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
            let (x, y, z) = ((l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3), (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3), (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3));
            [4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z, -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z, -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z]
        };
        let mut c = c;
        while c > 0.001 && dene(c).iter().any(|v| *v < -0.0005 || *v > 1.0005) { c -= 0.004 }
        let g = |v: f32| { let v = v.clamp(0.0, 1.0); if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } };
        let [r, gg, b] = dene(c.max(0.0));
        Renk { r: g(r), g: g(gg), b: g(b), a: 1.0 }
    }
    /// WCAG bağıl ışıklılığı ve iki opak rengin karşıtlığı (1-21).
    pub fn isiklilik(self) -> f32 { let d = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; 0.2126 * d(self.r) + 0.7152 * d(self.g) + 0.0722 * d(self.b) }
    pub fn karsitlik(self, o: Renk) -> f32 { let (a, b) = (self.isiklilik(), o.isiklilik()); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
    /// Bu rengi (alfasıyla) opak zeminin üstüne serer.
    pub fn ustune(self, zemin: Renk) -> Renk { Renk { a: 1.0, ..zemin.karis(Renk { a: 1.0, ..self }, self.a) } }
    pub(crate) fn d2(self) -> D2D1_COLOR_F { D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a } }
}

/// Etkileşim / canlandırma kimliği: `kimlik("sil")`, `kimlik(("satir", 12))`.
pub fn kimlik(h: impl Hash) -> u64 { let mut d = DefaultHasher::new(); h.hash(&mut d); d.finish() | 1 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hiza { Bas, Orta, Son }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kesme() {
        let mut k = kutu(0.0, 0.0, 100.0, 50.0);
        assert_eq!(k.ust(10.0), kutu(0.0, 0.0, 100.0, 10.0));
        assert_eq!(k.sag(30.0), kutu(70.0, 10.0, 30.0, 40.0));
        assert_eq!(k, kutu(0.0, 10.0, 70.0, 40.0));
        assert_eq!(k.sol(500.0).w, 70.0); // taşmaz
        assert!(k.bos());
        assert_eq!(kutu(0.0, 0.0, 100.0, 10.0).sutun(1, 2, 10.0), kutu(55.0, 0.0, 45.0, 10.0));
    }
    #[test] fn renk() {
        assert_eq!(Renk::coz("#0C0C0E").unwrap().yaz(), "#0C0C0E");
        assert!(Renk::coz("#XYZ").is_none());
        assert_ne!(kimlik("a"), kimlik("b"));
        for h in [0x1F65AD, 0xFFB86B, 0x808080, 0x05060A] { let r = Renk::h(h); let (l, c, t) = r.oklch(); assert_eq!(Renk::oklch_den(l, c, t).yaz(), r.yaz()); }
        assert!((Renk::BEYAZ.karsitlik(Renk::SIYAH) - 21.0).abs() < 0.01);
        assert!((Renk::oklch_den(0.8, 0.4, 60.0).oklch().0 - 0.8).abs() < 0.02, "doygunluk azalır, açıklık kalır");
    }
}
