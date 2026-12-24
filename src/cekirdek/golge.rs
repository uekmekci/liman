//! Yumuşak gölge: yuvarlak köşeli kutunun Gauss bulanığı bir kez hesaplanır, dokuz parçaya bölünüp gerilir.
use super::{ciz::{Kayit, Resim}, tur::*};
use std::{cell::RefCell, collections::HashMap};

thread_local! { static DOKU: RefCell<HashMap<(u32, u32, [u8; 4]), Resim>> = Default::default(); }

/// Gauss birikimli dağılımı (yaklaşık).
fn dagilim(x: f32) -> f32 { let t = 1.0 / (1.0 + 0.3275911 * x.abs()); let e = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-x * x).exp(); 0.5 * (1.0 + e.copysign(x)) }

fn uret(r: u32, y: u32, c: [u8; 4]) -> Resim {
    // köşe = yarıçap + yayılma, ortada tek piksellik gerilen şerit
    let k = (r + 2 * y) as i32;
    let en = (2 * k + 1) as u32;
    let s = (y as f32 / 2.0).max(0.5) * std::f32::consts::SQRT_2;
    let ic = r as f32;
    let mut v = vec![0u8; (en * en * 4) as usize];
    for py in 0..en as i32 {
        for px in 0..en as i32 {
            // en yakın köşenin merkezine göre uzaklık (yuvarlak köşeli kutunun işaretli uzaklığı)
            let (dx, dy) = (((px - k).abs() - (k - y as i32 - r as i32)).max(0) as f32, ((py - k).abs() - (k - y as i32 - r as i32)).max(0) as f32);
            let u = (dx * dx + dy * dy).sqrt() - ic;
            // gövdenin altı boş: saydam gövde koyulmasın, parçaların ek yeri görünmesin
            let a = (1.0 - dagilim(u / s)) * c[3] as f32 / 255.0 * ((u + 2.0).clamp(0.0, 1.0));
            let i = ((py as u32 * en + px as u32) * 4) as usize;
            for j in 0..3 { v[i + j] = (c[2 - j] as f32 * a) as u8 }
            v[i + 3] = (a * 255.0) as u8;
        }
    }
    Resim::yeni(en, en, v)
}

pub(super) fn ciz(c: &Kayit, k: Kutu, r: f32, yayilma: f32, renk: Renk) {
    if renk.a <= 0.0 || k.bos() { return }
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    let (ri, yi) = (r.round().max(1.0) as u32, yayilma.round().clamp(2.0, 64.0) as u32);
    let anahtar = (ri, yi, [b(renk.r), b(renk.g), b(renk.b), b(renk.a)]);
    let d = DOKU.with(|d| { let mut d = d.borrow_mut(); if d.len() > 60 { d.clear() } d.entry(anahtar).or_insert_with(|| uret(ri, yi, anahtar.2)).clone() });
    let kose = (ri + 2 * yi) as f32;
    let en = d.en as f32;
    let dis = k.ic(-(yi as f32));
    // küçük kutularda köşeler üst üste binmesin
    let (kx, ky) = (kose.min(dis.w / 2.0), kose.min(dis.h / 2.0));
    let (xs, ys) = ([dis.x, dis.x + kx, dis.sag_x() - kx, dis.sag_x()], [dis.y, dis.y + ky, dis.alt_y() - ky, dis.alt_y()]);
    let u = [0.0, kose, en - kose, en];
    for j in 0..3 { for i in 0..3 {
        if (i, j) == (1, 1) { continue } // orta parça boştur
        let h = kutu(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
        if h.w > 0.0 && h.h > 0.0 { c.resim_parca(h, &d, Some(kutu(u[i], u[j], u[i + 1] - u[i], u[j + 1] - u[j])), 1.0) }
    } }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn doku() {
        let d = uret(12, 10, [0, 0, 0, 255]);
        let a = |x: u32, y: u32| d.veri[((y * d.en + x) * 4 + 3) as usize];
        let o = d.en / 2;
        assert_eq!(a(o, o), 0, "gövdenin altı boş");
        assert!(a(0, 0) < 4 && a(o, 0) < 16, "dışı söner: {} {}", a(0, 0), a(o, 0));
        assert!((1..10).all(|x| a(x, o) >= a(x - 1, o)) && a(9, o) > 90, "gövdeye doğru artar");
    }
}
