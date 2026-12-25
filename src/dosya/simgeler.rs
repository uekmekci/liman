//! Liste simgeleri ve küçük resimler. Çizim yalnız belleğe bakar; o karede eksik görülenler kare bitince istenir, gözden çıkan istenmez.
use super::{gezgin::Gezgin, tara::Satir, yol};
use crate::{cekirdek::*, sistem::konak};
use std::{collections::HashMap, path::Path};

pub const RESIMLER: [&str; 11] = [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".tif", ".tiff", ".ico", ".webp", ".jfif", ".heic"];
pub fn uzantisi(ad: &str, l: &[&str]) -> bool { let u = yol::uzanti(ad); l.iter().any(|x| x.eq_ignore_ascii_case(u)) }

enum Kayit { Bekliyor, Var(Resim), Yok(f64) }
struct Istek { anahtar: String, yol: String, px: u32, kucuk: bool, /** ağa dokunma: uzantının örnek dosyası */ ornek: bool }
#[derive(Default)]
pub struct Simgeler { l: HashMap<String, (Kayit, u64)>, istek: Vec<Istek>, ucan: usize, /** klasörden her çıkışta artar */ tur: u64, kare: u64, bayt: usize }
const UCAN: usize = 6;
const BELLEK: usize = 96 << 20;

/// Ekran ölçeğine göre kabuğun hazır tuttuğu en yakın simge boyu.
pub fn basamak(px: f32) -> u32 { [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256].into_iter().min_by(|a, b| (*a as f32 - px).abs().total_cmp(&(*b as f32 - px).abs())).unwrap_or(32) }
/// Aynı simgeyi paylaşanların anahtarı: tür (uzantı) ya da öğenin kendisi.
fn anahtar(s: &Satir, tam: &str) -> (String, bool) {
    let kucuk = tam.to_lowercase();
    if yol::kok(tam) { (kucuk, true) }
    else if yol::sanal(tam) { (if s.klasor { "|k".into() } else { yol::uzanti(&s.ad).to_lowercase() }, false) }
    else if s.klasor { if s.oz & 5 != 0 { (kucuk, true) } else { ("|k".into(), false) } } // salt okunur / sistem klasörünün desktop.ini'si olabilir
    else if uzantisi(&s.ad, &[".exe", ".lnk", ".ico", ".url", ".cur"]) { (kucuk, true) }
    else { (yol::uzanti(&s.ad).to_lowercase(), false) }
}
pub fn klasor_ornegi() -> String { format!("{}\\System32", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())) }

impl Simgeler {
    pub fn kare_basi(&mut self) { self.kare += 1; self.istek.clear() }
    fn al(&mut self, anahtar: String, istek: impl FnOnce(String) -> Istek) -> Option<Resim> {
        let kare = self.kare;
        match self.l.get_mut(&anahtar) {
            Some((Kayit::Var(r), k)) => { *k = kare; return Some(r.clone()) }
            Some((Kayit::Yok(t), _)) if dongu::zaman() - *t > 30.0 => {}
            Some(_) => return None,
            None => {}
        }
        self.istek.push(istek(anahtar));
        None
    }
    /// Satırın simgesi; henüz yoksa None (yerine çizgi simge çizilir).
    pub fn simge(&mut self, s: &Satir, klasor: &str, px: u32) -> Option<Resim> {
        let tam = s.tam(klasor);
        let (a, ozel) = anahtar(s, &tam);
        let (sanal, surucu) = (yol::sanal(&tam), yol::kok(&tam));
        let r = self.al(format!("{a}|{px}"), |anahtar| Istek { anahtar, yol: if s.klasor && !ozel { klasor_ornegi() } else { tam }, px, kucuk: false, ornek: sanal && !s.klasor });
        // özel simgesi gelene kadar türününki
        if r.is_none() && ozel && s.klasor && !surucu { return self.al(format!("|k|{px}"), |anahtar| Istek { anahtar, yol: klasor_ornegi(), px, kucuk: false, ornek: false }) }
        r
    }
    /// Bizim klasör çizimimizle mi gösterilsin: kendine özel simgesi olan klasör ve sürücü Windows'unkini korur. Özel olabilecek klasörün simgesi
    /// sıradan klasörünkiyle aynıysa (yalnız adı ya da görünümü özelleştirilmiş) o da bizimkiyle çizilir.
    pub fn siradan_klasor(&mut self, s: &Satir, klasor: &str, px: u32) -> bool {
        if !s.klasor || !anahtar(s, &s.tam(klasor)).1 { return s.klasor }
        if yol::kok(&s.tam(klasor)) { return false }
        let ornek = self.al(format!("|k|{px}"), |anahtar| Istek { anahtar, yol: klasor_ornegi(), px, kucuk: false, ornek: false });
        match (self.simge(s, klasor, px), ornek) { (Some(a), Some(b)) => a.kimlik() == b.kimlik() || a.veri == b.veri, _ => true }
    }
    /// İçerikten küçük resim (resim, video, PDF…).
    pub fn kucuk(&mut self, s: &Satir, klasor: &str, px: u32) -> Option<Resim> {
        let tam = s.tam(klasor);
        if s.klasor || s.bulutta() || yol::sanal(&tam) { return None }
        self.al(format!("{}|{}|{}|k{px}", tam.to_lowercase(), s.tarih, s.boyut), |anahtar| Istek { anahtar, yol: tam, px, kucuk: true, ornek: false })
    }
    /// Kare bitti: eksikleri iste (aynı anda en çok 6), bellek sınırını koru.
    pub fn kare_sonu(&mut self, p: &Pencere) {
        for i in std::mem::take(&mut self.istek) {
            if self.ucan >= UCAN { break }
            if self.l.get(&i.anahtar).is_some_and(|k| matches!(k.0, Kayit::Bekliyor)) { continue }
            self.l.insert(i.anahtar.clone(), (Kayit::Bekliyor, self.kare));
            self.ucan += 1;
            let (posta, a, tur) = (p.posta::<Gezgin>(), i.anahtar, self.tur);
            let bitti = move |r: Option<Resim>| posta.gonder(move |g, _| g.simgeler.geldi(a, tur, r));
            if i.ornek {
                is(move || { let o = std::env::temp_dir().join(format!("WinBarDesktop-simge{}", yol::uzanti(&i.yol))); if !o.exists() { let _ = std::fs::write(&o, b""); } ui(move || konak::simge(&o.to_string_lossy(), i.px, bitti)) })
            } else if i.kucuk && uzantisi(&i.yol, &RESIMLER) {
                is_yolda(Path::new(&i.yol.clone()), move || bitti(resim::coz(Path::new(&i.yol), i.px).ok().map(|r| r.0)))
            } else if i.kucuk { konak::kucuk_resim(&i.yol, i.px, bitti) }
            else { konak::simge(&i.yol, i.px, bitti) }
        }
        if self.bayt > BELLEK {
            let mut v: Vec<(u64, String)> = self.l.iter().filter(|(_, k)| matches!(k.0, Kayit::Var(_)) && k.1 < self.kare).map(|(a, k)| (k.1, a.clone())).collect();
            v.sort();
            for (_, a) in v { if self.bayt < BELLEK * 3 / 4 { break } if let Some((Kayit::Var(r), _)) = self.l.remove(&a) { self.bayt -= r.veri.len() } }
        }
    }
    #[cfg(test)] pub fn bosta(&self) -> bool { self.ucan == 0 }
    #[cfg(test)] pub fn kare(&self) -> u64 { self.kare }
    /// Dosya değişti: kendine özel simgesi (.exe, .ico…) yeniden istenir. Yoldaki istek sürer.
    pub fn unut(&mut self, tam: &str) {
        let k = format!("{}|", tam.to_lowercase());
        let bayt = &mut self.bayt;
        self.l.retain(|a, (v, _)| !a.starts_with(&k) || match v { Kayit::Bekliyor => true, Kayit::Var(r) => { *bayt -= r.veri.len(); false } Kayit::Yok(_) => false });
    }
    /// Klasörden çıkıldı: oranın başlamamış istekleri düşer, sürenler (ölü ağ yeri) yeni klasörün simgelerine sıra bekletmez.
    pub fn birak(&mut self, klasor: &str) { konak::vazgec(klasor); self.tur += 1; self.ucan = 0 }
    fn geldi(&mut self, a: String, tur: u64, r: Option<Resim>) {
        if tur == self.tur { self.ucan -= 1 } else if r.is_none() { self.l.remove(&a); return } // bırakılan istek "simgesi yok" demek değil: klasöre dönülünce yeniden istenir
        self.bayt += r.as_ref().map_or(0, |r| r.veri.len());
        self.l.insert(a, (match r { Some(r) => Kayit::Var(r), None => Kayit::Yok(dongu::zaman()) }, self.kare));
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn anahtarlar() {
        let a = |ad: &str, k: bool, oz: u32| anahtar(&Satir::yeni(ad.into(), k, 0, 0, oz), &format!(r"C:\x\{ad}"));
        assert_eq!(a("A.TXT", false, 0), (".txt".into(), false)); assert_eq!(a("K.EXE", false, 0), (r"c:\x\k.exe".into(), true)); assert_eq!(a("dosya", false, 0), ("".into(), false));
        assert_eq!(a("k", true, 0), ("|k".into(), false)); assert_eq!(a("Özel", true, 1), (r"c:\x\özel".into(), true));
        assert_eq!([20.0, 25.0, 30.0, 35.0, 40.0, 144.0].map(basamak), [20, 24, 32, 32, 40, 128]);
        let mut s = Simgeler::default();
        for a in [r"c:\x\k.exe|32", r"c:\x\k.exe2|32", ".txt|32"] { s.l.insert(a.into(), (Kayit::Yok(0.0), 0)); }
        s.l.insert(r"c:\x\k.exe|64".into(), (Kayit::Bekliyor, 0));
        // bırakılan klasörün geç yanıtı: yok sayılmaz, unutulur; gelen simge saklanır; yeni klasörün sayacına dokunmaz
        s.ucan = 2; s.birak(r"C:\x"); assert_eq!(s.ucan, 0); s.ucan = 1;
        s.l.insert("eski".into(), (Kayit::Bekliyor, 0)); s.geldi("eski".into(), 0, None); assert!(!s.l.contains_key("eski")); s.geldi("geç".into(), 0, Some(Resim::yeni(1, 1, vec![0; 4]))); assert!(matches!(s.l.remove("geç"), Some((Kayit::Var(_), _)))); assert_eq!(s.ucan, 1);
        s.geldi("yeni".into(), 1, None); assert!(matches!(s.l.remove("yeni"), Some((Kayit::Yok(_), _)))); assert_eq!(s.ucan, 0);
        s.unut(r"C:\x\K.exe"); let mut a: Vec<_> = s.l.keys().cloned().collect(); a.sort(); assert_eq!(a, [".txt|32", r"c:\x\k.exe2|32", r"c:\x\k.exe|64"]);
    }
}
