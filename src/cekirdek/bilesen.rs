//! Hazır bileşenler. Hepsi klavyeyle kullanılabilir ve ekran okuyucuya adıyla görünür.
use super::{ciz::*, girdi::*, simge::Simge, tema, tur::*};

/// Klavye odağı halkası: dışı açık, içi koyu; her zeminde görünür.
pub fn halka(c: &Ciz, e: &Etki, r: f32) { if e.halka { c.cerceve(e.kutu.ic(-3.0), r + 3.0, Renk::BEYAZ.alfa(0.95), 2.0); c.cerceve(e.kutu.ic(-1.0), r + 1.0, Renk::SIYAH.alfa(0.7), 1.0) } }

impl Ciz<'_> {
    /// Yalnız simgeli düğme; adı ipucu olarak görünür.
    pub fn simge_dugme(&mut self, k: Kutu, s: Simge, ad: &str) -> Etki { self.simge_dugme_ayrinti(kimlik(("sd", ad)), k, s, ad, false, true) }
    /// `secili`: basılı kalan (aç/kapa) düğme. `etkin` değilse tıklanmaz.
    pub fn simge_dugme_ayrinti(&mut self, id: u64, k: Kutu, s: Simge, ad: &str, secili: bool, etkin: bool) -> Etki {
        let t = tema::t();
        let mut e = self.bolge_ayrinti(id, k, if etkin { Imlec::El } else { Imlec::Ok }, etkin, ad, Rol::Dugme);
        if !etkin { (e.tik, e.basili, e.uzerinde) = (false, false, e.uzerinde) }
        let r = (k.w.min(k.h) * 0.28).min(10.0);
        let g = self.gec(kimlik((id, "g")), e.uzerinde && etkin);
        if secili { self.dolgu(k, r, t.secili) }
        self.dolgu(k, r, t.uzeri.alfa(g));
        if e.basili { self.dolgu(k, r, t.uzeri) }
        let b = (k.w.min(k.h) * 0.52).clamp(12.0, 22.0);
        self.simge(k.ortala(b, b), s, t.yazi.alfa(if !etkin { 0.3 } else if e.basili { 0.75 } else { 0.92 }));
        self.ipucu(&e, ad);
        halka(self, &e, r);
        e
    }
    /// Yazılı düğme. `ana`: vurgu renginde.
    pub fn dugme(&mut self, k: Kutu, s: Option<Simge>, ad: &str, ana: bool) -> Etki {
        let t = tema::t();
        let id = kimlik(("d", ad));
        let e = self.bolge_ayrinti(id, k, Imlec::El, true, ad, Rol::Dugme);
        let g = self.gec(kimlik((id, "g")), e.uzerinde);
        let r = 10.0;
        let yazi = if ana { self.dolgu(k, r, t.vurgu.karis(Renk::BEYAZ, 0.14 * g)); tema::Tema::VURGU_YAZI } else { self.dolgu(k, r, t.kart.karis(t.secili, g)); self.cerceve(k, r, t.cizgi, self.ince()); t.yazi };
        if e.basili { self.dolgu(k, r, Renk::SIYAH.alfa(0.12)) }
        let y = yz(13.0).kalin(if ana { 600 } else { 500 }).renk(yazi);
        let w = olc(ad, y).0;
        let top = w + if s.is_some() { 24.0 } else { 0.0 };
        let mut ic = k.ortala(top.min(k.w - 12.0), k.h);
        if let Some(s) = s { self.simge(ic.sol(16.0).ortala(16.0, 16.0), s, yazi); ic.sol(8.0); }
        self.yazi(ic, ad, y);
        halka(self, &e, r);
        e
    }
    /// Aç / kapa anahtarı. Değiştiyse true.
    pub fn anahtar(&mut self, k: Kutu, ad: &str, acik: &mut bool) -> bool {
        let t = tema::t();
        let id = kimlik(("a", ad));
        let e = self.bolge_ayrinti(id, k, Imlec::El, true, ad, Rol::Anahtar);
        if e.tik { *acik = !*acik }
        self.gi.durum(*acik as u8 as f32);
        let g = self.gec(kimlik((id, "g")), *acik);
        let y = k.ortala(40.0, 22.0);
        self.dolgu(y, 11.0, t.secili.karis(t.vurgu, g));
        let r = 8.0 + if e.basili { 0.8 } else { 0.0 };
        self.daire(n(y.x + 11.0 + 18.0 * g, y.my()), r, Renk::BEYAZ.karis(tema::Tema::VURGU_YAZI, g * 0.85));
        halka(self, &e, 11.0);
        e.tik
    }
    /// Yatay kaydırıcı (0-1): sürükle, tıkla; odaktayken ok tuşları %5, Home / End uçlara. Değiştiyse true. Sahibi ok tuşlarını `olay`da kendisi
    /// işliyorsa (odak: `kimlik(("k", ad))`) buraya gelmez; teker sayfayı kaydırır.
    pub fn kaydirici(&mut self, k: Kutu, ad: &str, deger: &mut f32) -> bool {
        let t = tema::t();
        let id = kimlik(("k", ad));
        let e = self.bolge_ayrinti(id, k, Imlec::El, true, ad, Rol::Kaydirici);
        let eski = *deger;
        if e.basti || e.basili || e.surukle.is_some() { if let Some(f) = self.fare() { *deger = ((f.x - k.x - 8.0) / (k.w - 16.0).max(1.0)).clamp(0.0, 1.0) } }
        let adim = self.gi.adim_al(id);
        if adim != 0.0 { *deger = (*deger + adim).clamp(0.0, 1.0) }
        self.gi.durum(*deger);
        let g = self.gec(kimlik((id, "g")), e.uzerinde || e.surukle.is_some());
        let v = self.yaylan(kimlik((id, "v")), *deger, 900.0).clamp(0.0, 1.0);
        let ray = kutu(k.x, k.my() - 3.0, k.w, 6.0);
        self.dolgu(ray, 3.0, t.secili);
        let x = k.x + 8.0 + (k.w - 16.0) * v;
        self.dolgu(kutu(ray.x, ray.y, x - ray.x, 6.0), 3.0, t.vurgu);
        self.daire(n(x, k.my()), 7.0 + 1.5 * g, Renk::BEYAZ);
        halka(self, &e, 8.0);
        *deger != eski
    }
    /// Yan yana seçenekler. Değiştiyse true.
    pub fn secim(&mut self, k: Kutu, ad: &str, l: &[&str], secili: &mut usize) -> bool {
        let t = tema::t();
        let mut d = false;
        if l.is_empty() { return false }
        self.dolgu(k, 10.0, t.kart);
        let ic = k.ic(3.0);
        let x = self.yaylan(kimlik(("s", ad)), ic.sutun((*secili).min(l.len() - 1), l.len(), 2.0).x, 520.0);
        self.dolgu(Kutu { x, ..ic.sutun(0, l.len(), 2.0) }, 7.5, t.secili);
        for (i, m) in l.iter().enumerate() {
            let s = ic.sutun(i, l.len(), 2.0);
            let e = self.bolge_ayrinti(kimlik(("s", ad, i)), s, Imlec::El, true, m, Rol::Sekme);
            if e.tik && *secili != i { *secili = i; d = true }
            self.gi.durum((*secili == i) as u8 as f32);
            self.yazi(s, m, yz(12.5).kalin(if *secili == i { 600 } else { 400 }).orta().renk(if *secili == i || e.uzerinde { t.yazi } else { t.soluk }));
            halka(self, &e, 7.5);
        }
        d
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{pencere::*, sahne::*, simge, sinama_baslat};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    #[derive(Default)] struct S { acik: bool, deger: f32, sec: usize, tik: u32 }
    impl Gorunum for S {
        fn ciz(&mut self, c: &mut Ciz) {
            let mut a = c.alan.ic(16.0);
            c.anahtar(a.ust(30.0), "Wi-Fi", &mut self.acik); a.ust(8.0);
            c.kaydirici(a.ust(30.0), "Ses", &mut self.deger); a.ust(8.0);
            c.secim(a.ust(34.0), "Konum", &["Alt", "Üst", "Sol"], &mut self.sec); a.ust(8.0);
            if c.dugme(a.ust(36.0), Some(simge::KAYDET), "Kaydet", true).tik { self.tik += 1 } a.ust(8.0);
            if c.simge_dugme(a.ust(36.0).sutun(0, 6, 8.0), simge::COP, "Sil").tik { self.tik += 10 }
        }
    }
    #[test] fn bilesenler() {
        sinama_baslat();
        let s = Sahne::yeni(S::default(), 320.0, 280.0);
        let al = |s: &Sahne| s.p.ile::<S, _>(|v, _| (v.acik, v.sec, v.tik)).unwrap();
        s.tikla("Wi-Fi"); s.tikla("Üst"); s.tikla("Kaydet"); s.tikla("Sil");
        assert_eq!(al(&s), (true, 1, 11));
        let k = s.bul("Ses").unwrap();
        s.surukle((k.x + 10.0, k.my()), (k.x + k.w * 0.75, k.my()));
        let d = s.p.ile::<S, _>(|v, _| v.deger).unwrap(); assert!((d - 0.75).abs() < 0.03, "{d}");
        // klavye: odak son dokunulan "Ses"te: ok tuşları kaydırıcıyı oynatır
        let deger = |s: &Sahne| s.p.ile::<S, _>(|v, _| v.deger).unwrap();
        s.t(VK_LEFT); assert!((deger(&s) - (d - 0.05)).abs() < 0.001, "{}", deger(&s));
        s.t(VK_END); assert_eq!(deger(&s), 1.0); s.t(VK_HOME); assert_eq!(deger(&s), 0.0); s.t(VK_UP); assert!((deger(&s) - 0.05).abs() < 0.001);
        // sekme sonraki öğeye (Alt) geçer, boşluk onu seçer; ok tuşu artık kaydırıcıya gitmez
        s.t(VK_TAB); s.t(VK_SPACE); assert_eq!(al(&s), (true, 0, 11));
        s.t(VK_RIGHT); assert!((deger(&s) - 0.05).abs() < 0.001);
        // hiçbir durumda çizim sürüp gitmez: üzerinde, basılı, odakta
        let k = s.bul("Kaydet").unwrap();
        s.fare(k.mx(), k.my()); assert!(s.durulma().is_some_and(|x| x < 1.0));
        s.bas(Dugme::Sol, k.mx(), k.my()); assert!(s.durulma().is_some_and(|x| x < 1.0)); s.birak(Dugme::Sol, k.mx(), k.my());
        s.tikla("Wi-Fi"); assert!(s.durulma().is_some_and(|x| x < 1.5)); assert_eq!(s.sonraki(), None); s.tikla("Wi-Fi");
        // dar kutu ve boş seçenek listesi çökmez, değer sayı kalır
        struct Dar(f32);
        impl Gorunum for Dar { fn ciz(&mut self, c: &mut Ciz) { c.kaydirici(kutu(0.0, 0.0, 12.0, 20.0), "Dar", &mut self.0); let mut i = 0; c.secim(kutu(0.0, 30.0, 100.0, 30.0), "Boş", &[], &mut i); } }
        let dar = Sahne::yeni(Dar(0.5), 120.0, 80.0);
        dar.tikla_yer(6.0, 10.0); assert!(dar.p.ile::<Dar, _>(|v, _| v.0).unwrap().is_finite());
        s.kaydet(std::path::Path::new("target/bilesen.png"), Some((Renk::h(0x12131C), Renk::h(0x12131C))));
    }
}
