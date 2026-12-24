//! Sınama sahnesi: pencereleri ekrana hiç açmadan resme çizer, fare ve klavyeyi taklit eder.
//! Kullanıcının faresine, klavyesine, panosuna dokunmaz. Öğeler ekran okuyucu adıyla bulunur: `s.tikla("Sil")`.
use super::{dongu, girdi::*, pencere::*, resim, tur::*};
use std::path::Path;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Sahne { pub p: Pencere }
impl Sahne {
    pub fn yeni<V: Gorunum>(v: V, en: f32, boy: f32) -> Sahne { let p = Pencere::ac(Ayar::yeni(Tur::Normal, "sınama", en, boy), v).expect("pencere"); Sahne::al(p) }
    pub fn al(p: Pencere) -> Sahne { p.goster(); let s = Sahne { p }; s.durul(); s }
    /// Bekleyen işler bitip çizim durulana kadar yürüt (en çok ~3 sn).
    pub fn durul(&self) { for _ in 0..4 { dongu::pompala(4); self.p.ciz_kare(); } }
    /// Canlandırmalar açıkken, girdi gelmezse görünüm kaç saniyede durulur? 5 sn'de durulmuyorsa None: bitmeyen canlandırma işlemciyi yer.
    pub fn durulma(&self) -> Option<f64> {
        self.p.girdi(|g| g.sakin = false);
        let r = (0..300).find(|_| { dongu::zaman_ileri(1000.0 / 60.0); dongu::isle(); self.p.ciz_kare(); !self.p.0.surer.get() }).map(|n| n as f64 / 60.0);
        self.p.girdi(|g| g.sakin = true);
        r
    }
    /// Görünüm kendini kaç ms sonra yeniden çizdirecek? None: boşta hiç uyanmıyor.
    #[cfg(test)] pub fn sonraki(&self) -> Option<u32> { self.p.ciz_kare(); SONRAKI.get() }
    pub fn bekle(&self, ms: u64, kosul: impl FnMut() -> bool) -> bool { let r = dongu::bekle(ms, kosul); self.durul(); r }
    pub fn zaman_ileri(&self, ms: f64) { dongu::zaman_ileri(ms); self.durul() }
    /// Yalnız olayı işler; durulmayı beklemez.
    pub fn olay(&self, o: Olay) { kuyruga(self.p.no(), o); dongu::isle(); }
    pub fn fare(&self, x: f32, y: f32) { self.olay(Olay::FareGit { x, y }); self.durul() }
    pub fn bas(&self, d: Dugme, x: f32, y: f32) { self.olay(Olay::FareGit { x, y }); self.olay(Olay::Bas { d, x, y, adet: 1 }) }
    pub fn birak(&self, d: Dugme, x: f32, y: f32) { self.olay(Olay::Birak { d, x, y }); self.durul() }
    pub fn tikla_yer(&self, x: f32, y: f32) { self.bas(Dugme::Sol, x, y); self.birak(Dugme::Sol, x, y) }
    pub fn sag_tikla_yer(&self, x: f32, y: f32) { self.bas(Dugme::Sag, x, y); self.birak(Dugme::Sag, x, y) }
    pub fn cift_tikla_yer(&self, x: f32, y: f32) { self.tikla_yer(x, y); self.olay(Olay::Bas { d: Dugme::Sol, x, y, adet: 2 }); self.birak(Dugme::Sol, x, y) }
    pub fn surukle(&self, a: (f32, f32), b: (f32, f32)) { self.bas(Dugme::Sol, a.0, a.1); for i in 1..=8 { let t = i as f32 / 8.0; self.olay(Olay::FareGit { x: a.0 + (b.0 - a.0) * t, y: a.1 + (b.1 - a.1) * t }) } self.birak(Dugme::Sol, b.0, b.1) }
    pub fn tekerle(&self, x: f32, y: f32, d: f32) { self.olay(Olay::Teker { x, y, dikey: d, yatay: 0.0, ctrl: false }); self.durul() }
    /// Adı verilen öğenin yeri (tam ad; yoksa içinde geçen).
    pub fn bul(&self, ad: &str) -> Option<Kutu> { self.p.girdi(|g| { let l = &g.bolgeler; l.iter().rev().find(|b| b.ad == ad).or_else(|| l.iter().rev().find(|b| b.ad.contains(ad))).map(|b| b.kutu) }).flatten() }
    pub fn adlar(&self) -> Vec<String> { self.p.girdi(|g| g.bolgeler.iter().filter(|b| !b.ad.is_empty()).map(|b| b.ad.clone()).collect()).unwrap_or_default() }
    pub fn var(&self, ad: &str) -> bool { self.bul(ad).is_some() }
    /// Bu adlı anahtar açık mı (ekran okuyucunun söylediği).
    #[cfg(test)] pub fn isaretli(&self, ad: &str) -> Option<bool> { self.p.girdi(|g| g.bolgeler.iter().rev().find(|b| b.ad == ad).and_then(|b| b.durum).map(|d| d > 0)).flatten() }
    #[track_caller] fn yeri(&self, ad: &str) -> (f32, f32) { let k = self.bul(ad).unwrap_or_else(|| panic!("öğe yok: {ad}\nolanlar: {:?}", self.adlar())); (k.mx(), k.my()) }
    #[track_caller] pub fn tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.tikla_yer(x, y) }
    #[track_caller] pub fn sag_tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.sag_tikla_yer(x, y) }
    #[track_caller] pub fn cift_tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.cift_tikla_yer(x, y) }
    pub fn yaz(&self, s: &str) { for k in s.chars() { self.olay(Olay::Yazi(k)) } self.durul() }
    pub fn tus(&self, v: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) { self.olay(Olay::Tus { tus: v.0, ctrl, shift, alt, tekrar: false }); self.olay(Olay::TusBirak { tus: v.0 }); self.durul() }
    pub fn t(&self, v: VIRTUAL_KEY) { self.tus(v, false, false, false) }
    pub fn boyutla(&self, w: f32, h: f32) { let o = self.p.olcek(); let (x, y) = self.p.yer(); self.p.yerlestir(x, y, (w * o) as i32, (h * o) as i32); self.durul() }
    /// Kareyi PNG olarak yazar. `zemin`: saydam yerlerin arkasına konacak renk geçişi (duvar kâğıdı yerine).
    pub fn kaydet(&self, yol: &Path, zemin: Option<(Renk, Renk)>) {
        self.durul();
        let r = self.p.goruntu().expect("görüntü");
        let r = match zemin { None => r, Some((a, b)) => {
            let mut v = r.veri.as_ref().clone();
            for y in 0..r.boy { for x in 0..r.en {
                let i = ((y * r.en + x) * 4) as usize;
                let z = a.karis(b, (x as f32 / r.en as f32 + y as f32 / r.boy as f32) / 2.0);
                let s = 1.0 - v[i + 3] as f32 / 255.0;
                for (j, k) in [z.b, z.g, z.r].into_iter().enumerate() { v[i + j] = (v[i + j] as f32 + k * 255.0 * s).min(255.0) as u8 }
                v[i + 3] = 255;
            } }
            super::ciz::Resim::yeni(r.en, r.boy, v)
        } };
        if let Some(k) = yol.parent() { let _ = std::fs::create_dir_all(k); }
        resim::png_yaz(&r, yol).expect("png");
    }
}
/// Görünümü V olan (sınama kipinde açılmış) pencerenin sahnesi: menü, iletişim kutusu, alt pencere.
pub fn sahne_bul<V: Gorunum>() -> Option<Sahne> { dongu::pompala(2); bul_tur::<V>().map(Sahne::al) }

/// Sahte masaüstü: birden çok pencereyi ekrandaki yerleriyle, çizilmiş bir manzaranın üstünde birleştirir (inceleme ve tanıtım görüntüleri).
pub struct Masa { en: u32, boy: u32, v: Vec<u8> }
impl Masa {
    /// `gok`: tepe, orta, ufuk rengi; `tepe`: en öndeki tepenin rengi.
    pub fn yeni(en: u32, boy: u32, gok: [Renk; 3], tepe: Renk) -> Masa {
        let mut v = vec![255u8; (en * boy * 4) as usize];
        for y in 0..boy { for x in 0..en {
            let (fx, fy) = (x as f32 / en as f32, y as f32 / boy as f32);
            let t = (fy / 0.72).min(1.0);
            let mut r = if t < 0.55 { gok[0].karis(gok[1], t / 0.55) } else { gok[1].karis(gok[2], (t - 0.55) / 0.45) };
            for (i, (yer, dalga, faz, koyu)) in [(0.60, 0.05, 0.3, 0.42), (0.70, 0.045, 2.1, 0.68), (0.80, 0.05, 4.0, 1.0)].into_iter().enumerate() {
                let h = yer - dalga * ((fx * (5.0 + i as f32 * 1.7) + faz).sin() + 0.4 * (fx * 11.0 + faz * 2.0).sin());
                let k = ((fy - h) * boy as f32).clamp(0.0, 1.0);
                r = r.karis(gok[2].karis(tepe, koyu), k);
            }
            let i = ((y * en + x) * 4) as usize;
            for (j, k) in [r.b, r.g, r.r].into_iter().enumerate() { v[i + j] = (k * 255.0) as u8 }
        } }
        Masa { en, boy, v }
    }
    /// Pencereyi ekrandaki yerine koyar.
    pub fn koy(&mut self, p: &Pencere) -> &mut Masa { let (x, y) = p.yer(); if let Some(r) = p.goruntu() { self.resim(&r, x, y) } self }
    pub fn resim(&mut self, r: &super::ciz::Resim, x0: i32, y0: i32) {
        for y in 0..r.boy as i32 { for x in 0..r.en as i32 {
            let (dx, dy) = (x + x0, y + y0);
            if dx < 0 || dy < 0 || dx >= self.en as i32 || dy >= self.boy as i32 { continue }
            let (i, j) = (((dy as u32 * self.en + dx as u32) * 4) as usize, ((y as u32 * r.en + x as u32) * 4) as usize);
            let s = 255 - r.veri[j + 3] as u32;
            for k in 0..3 { self.v[i + k] = (r.veri[j + k] as u32 + self.v[i + k] as u32 * s / 255).min(255) as u8 }
        } }
    }
    pub fn goruntu(&self) -> super::ciz::Resim { super::ciz::Resim::yeni(self.en, self.boy, self.v.clone()) }
    pub fn kaydet(&self, yol: &Path) { if let Some(k) = yol.parent() { let _ = std::fs::create_dir_all(k); } resim::png_yaz(&self.goruntu(), yol).expect("png") }
}
