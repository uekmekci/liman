//! Bar klasörünün açılırı ve klasöre ad verme: ikisi de çizgiden yükselen küçük paneller.
use super::{gorunum::oge_ciz, model::Uyg, panel::Icerik};
use crate::{cekirdek::*, kabuk::{self, Komut}};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const HUCRE: (f32, f32) = (88.0, 92.0);
pub struct KlasorIcerik { pub k: Uyg, pub ac: Box<dyn FnMut(&Uyg)>, pub cikar: Box<dyn FnMut(&Uyg)>, suruklenen: Option<usize> }
impl KlasorIcerik {
    pub fn yeni(ac: impl FnMut(&Uyg) + 'static, cikar: impl FnMut(&Uyg) + 'static) -> KlasorIcerik { KlasorIcerik { k: Uyg::default(), ac: Box::new(ac), cikar: Box::new(cikar), suruklenen: None } }
    fn sutun(&self) -> usize { self.k.uyeler.len().clamp(2, 4) }
}
impl Icerik for KlasorIcerik {
    const AD: &'static str = "Klasör";
    fn boyut(&self) -> (f32, f32) { let s = self.sutun(); (s as f32 * HUCRE.0 + 24.0, self.k.uyeler.len().div_ceil(s).clamp(1, 4) as f32 * HUCRE.1 + 60.0) }
    fn kapandi(&mut self, _p: &Pencere) { self.suruklenen = None }
    // etkinleşir: dışarı tıklanınca ve Esc ile kapanır, üyeleri Tab ve Enter ile açılır
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let mut a = k.ic(12.0);
        c.yazi(a.ust(32.0).ic2(8.0, 0.0), &self.k.ad, yz(14.0).kalin(600));
        let s = self.sutun();
        let mut tik = None;
        let boy = self.k.uyeler.len().div_ceil(s) as f32 * HUCRE.1;
        let uyeler = self.k.uyeler.clone();
        c.kaydir(kimlik("klasor"), a, boy, |c, o| for (i, u) in uyeler.iter().enumerate() {
            let h = kutu(a.x + (i % s) as f32 * HUCRE.0, a.y + (i / s) as f32 * HUCRE.1 - o, HUCRE.0, HUCRE.1).ic(2.0);
            if h.alt_y() < a.y || h.y > a.alt_y() { continue }
            let e = c.bolge_ayrinti(kimlik(("uye", i)), h, Imlec::El, true, &u.ad, Rol::Dugme);
            let g = c.gec(kimlik(("uye-g", i)), e.uzerinde);
            c.dolgu(h, 12.0, t().uzeri.alfa(g));
            bilesen::halka(c, &e, 12.0);
            let mut ic = h.ic(6.0);
            let sk = ic.ust(48.0);
            oge_ciz(c, c.px_kutu(sk.ortala(40.0, 40.0)), u, 1.0);
            c.yazi(ic, &u.ad, yz(12.0).orta().ustte().sar(14.0)); // "Ekran görüntüsü", "Son komutu tekrarla": iki satır
            if e.tik || e.birakti && self.suruklenen.is_none() { tik = Some(u.clone()) } // 10 DIP'e varmadan bırakılan basış tıktır
            if e.surukle.is_some_and(|(x, y)| self.suruklenen.is_some() || x * x + y * y > 100.0) { if let Some(f) = c.fare() { let y = c.p.ekranda(kutu(f.x, f.y, 0.0, 0.0)); kabuk::komut(Komut::Surukle(u.clone(), (y.0, y.1))); self.suruklenen = Some(i) } }
            if e.birakti && self.suruklenen.take().is_some() { kabuk::komut(Komut::SurukleBirak) }
            if e.sag { let u = u.clone(); Menu::<super::panel::Panel<KlasorIcerik>>::yeni().baslik(&u.ad.clone()).oge_ise(u.masaya_cikar(), "Masaüstüne çıkar", simge::MASAUSTU, "", { let u = u.clone(); move |v, _| kabuk::komut(Komut::Masaustune(u, Some(v.i.k.yol.clone()))) }).oge("Bara çıkar", simge::KLASOR_ACIK, "", move |v, _| (v.i.cikar)(&u)).ac_farede(c.p) }
        });
        if let Some(u) = tik { (self.ac)(&u) }
    }
}

/// Klasöre ad verme.
#[derive(Default)]
pub struct AdIcerik { pub ad: String, pub bitti: Option<Box<dyn FnOnce(String)>>, ilk: bool }
impl AdIcerik {
    pub fn sor(&mut self, ad: &str, f: impl FnOnce(String) + 'static) { self.ad = ad.into(); self.bitti = Some(Box::new(f)); self.ilk = true }
    fn tamam(&mut self) { let ad = self.ad.trim().to_string(); if let Some(f) = self.bitti.take() { if !ad.is_empty() { f(ad) } } kabuk::komut(Komut::PanelKapat) }
}
impl Icerik for AdIcerik {
    const AD: &'static str = "Klasör adı";
    fn boyut(&self) -> (f32, f32) { (320.0, 116.0) }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let mut a = k.ic(18.0);
        c.yazi(a.ust(22.0), "Klasör adı", yz(13.0).renk(t().soluk));
        a.ust(8.0);
        let mut s = a.ust(38.0);
        let d = s.sag(84.0);
        s.sag(8.0);
        c.dolgu(s, 8.0, t().kart);
        let id = kimlik("klasor-adi");
        if std::mem::take(&mut self.ilk) { c.gi.metin_sec(id) }
        c.metin_kutusu(id, s.ic2(12.0, 0.0), &mut self.ad, "Ad", yz(14.0));
        if c.dugme(d, None, "Tamam", true).tik { self.tamam() }
    }
    fn olay(&mut self, o: &Olay, _p: &Pencere) -> bool { matches!(o, Olay::Tus { tus, tekrar: false, .. } if *tus == VK_RETURN.0) && { self.tamam(); true } }
    fn kapandi(&mut self, _p: &Pencere) { self.bitti = None }
}
