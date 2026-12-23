//! SVG yol verisi çözücüsü (M L H V C S Q T A Z, büyük/küçük harf). Yalnız gömülü simgeler için; hatalı veri sessizce kesilir.
use super::ciz::YolKurucu;

struct Okur<'a> { b: &'a [u8], i: usize }
impl Okur<'_> {
    fn atla(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b',' | b'\n' | b'\r' | b'\t') { self.i += 1 } }
    fn komut(&mut self) -> Option<u8> { self.atla(); let c = *self.b.get(self.i)?; c.is_ascii_alphabetic().then(|| { self.i += 1; c }) }
    fn sayi(&mut self) -> Option<f32> {
        self.atla();
        let bas = self.i;
        let mut nokta = false;
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'0'..=b'9' => {}
                b'-' | b'+' if self.i == bas || matches!(self.b[self.i - 1], b'e' | b'E') => {}
                b'.' if !nokta => nokta = true,
                b'e' | b'E' if self.i > bas => {}
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.b[bas..self.i]).ok()?.parse().ok()
    }
    /// Yay bayrağı: tek hane, ayraçsız yazılabilir ("a2 2 0 012 2").
    fn bayrak(&mut self) -> Option<bool> { self.atla(); let c = *self.b.get(self.i)?; self.i += 1; Some(c == b'1') }
}

pub(super) fn yol(d: &str, y: &mut YolKurucu) {
    let mut o = Okur { b: d.as_bytes(), i: 0 };
    let (mut x, mut yy, mut bx, mut by) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32); // son denetim noktası
    let (mut k, mut onceki) = (b'M', b' ');
    let mut kapandi = false;
    loop {
        match o.komut() { Some(c) => k = c, None => { o.atla(); if o.i >= o.b.len() { return } if matches!(k, b'Z' | b'z') { return } if k == b'M' { k = b'L' } else if k == b'm' { k = b'l' } } }
        let g = k.is_ascii_lowercase();
        let (ox, oy) = if g { (x, yy) } else { (0.0, 0.0) };
        // Z'den sonra M gelmeden çizim sürerse yeni parça aynı başlangıçtan açılır
        if kapandi && !matches!(k, b'M' | b'm' | b'Z' | b'z') { y.git(x, yy); kapandi = false; }
        let sonuc: Option<()> = (|| {
            match k.to_ascii_uppercase() {
                b'M' => { (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); (bx, by) = (x, yy); y.git(x, yy); kapandi = false; }
                b'L' => { (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.cizgi(x, yy); }
                b'H' => { x = o.sayi()? + ox; y.cizgi(x, yy); }
                b'V' => { yy = o.sayi()? + oy; y.cizgi(x, yy); }
                b'C' => { let (a, b) = (o.sayi()? + ox, o.sayi()? + oy); (sx, sy) = (o.sayi()? + ox, o.sayi()? + oy); (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.egri(a, b, sx, sy, x, yy); }
                b'S' => { let (a, b) = if matches!(onceki, b'C' | b'S') { (2.0 * x - sx, 2.0 * yy - sy) } else { (x, yy) }; (sx, sy) = (o.sayi()? + ox, o.sayi()? + oy); (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.egri(a, b, sx, sy, x, yy); }
                b'Q' => { (sx, sy) = (o.sayi()? + ox, o.sayi()? + oy); (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.egri2(sx, sy, x, yy); }
                b'T' => { (sx, sy) = if matches!(onceki, b'Q' | b'T') { (2.0 * x - sx, 2.0 * yy - sy) } else { (x, yy) }; (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.egri2(sx, sy, x, yy); }
                b'A' => { let (rx, ry, d, b, s) = (o.sayi()?, o.sayi()?, o.sayi()?, o.bayrak()?, o.bayrak()?); (x, yy) = (o.sayi()? + ox, o.sayi()? + oy); y.yay(rx, ry, d, b, s, x, yy); }
                b'Z' => { y.kapat(); (x, yy) = (bx, by); kapandi = true; }
                _ => return None,
            }
            Some(())
        })();
        if sonuc.is_none() { return }
        onceki = k.to_ascii_uppercase();
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Bütün simgeler tek görüntüde: gözle denetim (target/simgeler.png).
    #[test] fn simge_tablosu() {
        use crate::cekirdek::{Ciz, Gorunum, Simge, kutu, sahne::Sahne, sinama_baslat, t, yz};
        struct S(Vec<(&'static str, &'static str)>);
        impl Gorunum for S { fn ciz(&mut self, c: &mut Ciz) { c.dolgu(c.alan, 0.0, t().panel); for (i, (ad, y)) in self.0.iter().enumerate() { let k = kutu(8.0 + (i % 16) as f32 * 68.0, 8.0 + (i / 16) as f32 * 58.0, 64.0, 54.0); c.simge(kutu(k.x + 20.0, k.y + 4.0, 24.0, 24.0), Simge(y), t().yazi); c.yazi(kutu(k.x, k.y + 32.0, k.w, 16.0), ad, yz(9.0).orta().renk(t().soluk)); } } }
        sinama_baslat();
        let l: Vec<_> = include_str!("simge.rs").lines().filter_map(|s| { let s = s.strip_prefix("pub const ")?; let (ad, r) = s.split_once(':')?; Some((ad, r.split('"').nth(1)?)) }).collect();
        assert!(l.len() > 170);
        let h = l.len().div_ceil(16) as f32 * 58.0 + 16.0;
        Sahne::yeni(S(l), 1104.0, h).kaydet(std::path::Path::new("target/simgeler.png"), None);
    }
    #[test] fn sayilar() {
        let mut o = Okur { b: b"-1.5.5-2e1,3", i: 0 };
        assert_eq!([o.sayi(), o.sayi(), o.sayi(), o.sayi(), o.sayi()], [Some(-1.5), Some(0.5), Some(-20.0), Some(3.0), None]);
        let mut o = Okur { b: b"2 2 0 012 2", i: 0 };
        assert_eq!((o.sayi(), o.sayi(), o.sayi(), o.bayrak(), o.bayrak(), o.sayi(), o.sayi()), (Some(2.0), Some(2.0), Some(0.0), Some(false), Some(true), Some(2.0), Some(2.0)));
    }
}
