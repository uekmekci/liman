//! Kaydırma alanı: yumuşak teker, tutulabilen ince çubuk, klavyeyle görünür yere getirme. Sanal listeler ofsete göre yalnız görüneni çizer.
use super::{ciz::Ciz, girdi::*, tema, tur::*};

#[derive(Clone, Copy, Default)]
pub struct Kaydirma { pub konum: f32, hedef: f32, en_cok: f32, gorunen: f32, tutma: f32, yatay: bool, son: u64 }

impl Girdi {
    /// Teker olayı: imlecin altındaki en içteki alana gider. Alan sonundaysa bile yutulur (dıştaki sıçramasın).
    pub(super) fn tekerle(&mut self, x: f32, y: f32, dikey: f32, yatay: f32) -> bool {
        let aday: Vec<u64> = self.kaydirma_alan.iter().rev().filter(|(_, k)| k.icinde(x, y)).map(|(i, _)| *i).collect();
        for id in aday {
            let Some(k) = self.kaydirmalar.get_mut(&id) else { continue };
            let d = if k.yatay { if yatay != 0.0 { -yatay } else { dikey } } else { dikey };
            if d == 0.0 || k.en_cok <= 0.0 { continue }
            k.hedef = (k.hedef - d * (k.gorunen * 0.22).clamp(60.0, 140.0)).clamp(0.0, k.en_cok);
            return true;
        }
        false
    }
    /// İçerikteki [bas, bas+boy) aralığını görünür yap.
    pub fn kaydir_getir(&mut self, id: u64, bas: f32, boy: f32) {
        let k = self.kaydirmalar.entry(id).or_default();
        if bas < k.hedef { k.hedef = bas } else if bas + boy > k.hedef + k.gorunen { k.hedef = bas + boy - k.gorunen }
        k.hedef = k.hedef.max(0.0);
    }
    /// Canlandırmasız konum (klasör değişti: başa dön).
    pub fn kaydir_kur(&mut self, id: u64, konum: f32) { let k = self.kaydirmalar.entry(id).or_default(); (k.konum, k.hedef) = (konum, konum) }
    pub fn kaydirma(&self, id: u64) -> f32 { self.kaydirmalar.get(&id).map_or(0.0, |k| k.hedef) }
}

impl Ciz<'_> {
    /// Dikey kaydırma alanı. `boy`: içeriğin yüksekliği. Kapanış, ofseti alır; içeriği `y - ofset`e çizer.
    pub fn kaydir<T>(&mut self, id: u64, k: Kutu, boy: f32, f: impl FnOnce(&mut Self, f32) -> T) -> T { self.kaydir_yon(id, k, boy, false, f) }
    pub fn kaydir_yatay<T>(&mut self, id: u64, k: Kutu, en: f32, f: impl FnOnce(&mut Self, f32) -> T) -> T { self.kaydir_yon(id, k, en, true, f) }
    fn kaydir_yon<T>(&mut self, id: u64, k: Kutu, icerik: f32, yatay: bool, f: impl FnOnce(&mut Self, f32) -> T) -> T {
        let gorunen = if yatay { k.w } else { k.h };
        let kare = self.gi.kare;
        let sakin = self.gi.sakin;
        let mut d = self.gi.kaydirmalar.get(&id).copied().unwrap_or_default();
        (d.gorunen, d.en_cok, d.yatay, d.son) = (gorunen, (icerik - gorunen).max(0.0), yatay, kare);
        d.hedef = d.hedef.clamp(0.0, d.en_cok);
        let fark = d.hedef - d.konum;
        if sakin || (fark * self.olcek).abs() < 0.3 { d.konum = d.hedef } else { d.konum += fark * (1.0 - (-self.dt * 18.0).exp()); self.surdur() }
        d.konum = d.konum.clamp(0.0, d.en_cok); // ham değer: yuvarlanmışı saklansa hedefe hiç varmaz
        let ofset = self.px(d.konum);
        self.gi.kaydirmalar.insert(id, d);
        let g = self.disari(k);
        self.gi.kaydirma_alan.push((id, g));
        let s = self.icinde(k, |c| f(c, ofset));
        // çubuk
        if d.en_cok > 0.5 {
            let kalin = 10.0;
            let (yol_bas, yol) = (3.0, gorunen - 6.0);
            let boy = (gorunen / icerik * yol).max(28.0);
            let oran = d.konum / d.en_cok;
            let yer = yol_bas + (yol - boy) * oran;
            let serit = if yatay { kutu(k.x, k.alt_y() - kalin, k.w, kalin) } else { kutu(k.sag_x() - kalin, k.y, kalin, k.h) };
            let e = self.bolge_ayrinti(kimlik((id, "cubuk")), serit, Imlec::Ok, false, "", Rol::Kaydirici);
            let imlec = |c: &Self| c.fare().map_or(0.0, |f| if yatay { f.x - k.x } else { f.y - k.y });
            if e.basti {
                let m = imlec(self);
                d.tutma = if m >= yer && m <= yer + boy { m - yer } else { boy / 2.0 };
            }
            if e.basti || self.gi.basili == e.kimlik {
                let h = ((imlec(self) - d.tutma - yol_bas) / (yol - boy).max(1.0)).clamp(0.0, 1.0) * d.en_cok;
                (d.hedef, d.konum) = (h, h);
                self.gi.kaydirmalar.insert(id, d);
                self.surdur();
            }
            let g = self.gec(kimlik((id, "cubuk-g")), e.uzerinde || self.gi.basili == e.kimlik);
            let w = 3.0 + 3.0 * g;
            let t = if yatay { kutu(k.x + yer, k.alt_y() - w - 2.0, boy, w) } else { kutu(k.sag_x() - w - 2.0, k.y + yer, w, boy) };
            self.dolgu(t, w / 2.0, tema::t().yazi.alfa(0.22 + 0.25 * g));
        }
        s
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{Gorunum, sahne::Sahne, sinama_baslat};
    struct S(f32, bool);
    impl Gorunum for S { fn ciz(&mut self, c: &mut Ciz) { let k = c.alan; let mut o = 0.0; c.kaydir(9, k, 4000.0, |_, x| o = x); self.0 = o; self.1 = c.surer; } }
    #[test] fn kaydirma_durulur() {
        sinama_baslat();
        let s = Sahne::yeni(S(0.0, false), 200.0, 300.0);
        s.p.girdi(|g| g.sakin = false);
        s.tekerle(50.0, 50.0, -1.0);
        for _ in 0..80 { s.zaman_ileri(8.0) }
        let (o, surer) = s.p.ile::<S, _>(|v, _| (v.0, v.1)).unwrap();
        assert!(!surer, "tekerden sonra çizim durmuyor"); assert!((o - 66.0).abs() < 0.7, "{o}");
    }
}
