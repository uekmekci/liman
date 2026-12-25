//! Çizgiden yükselen soru kartı: başlık, tek cümle, iki düğme; istenirse geri sayım (süre dolarsa None).
//! Soru yanıtlanana ya da süresi dolana kadar bekler: kart başka bir panel açıldığı için kapanırsa yanıt verilmiş sayılmaz,
//! kabuk onu yeniden gösterir ve geri sayım baştan başlar.
use super::panel::Icerik;
use crate::{cekirdek::*, kabuk::{self, Komut}};

#[derive(Default)]
pub struct SoruIcerik { baslik: String, metin: String, evet: String, hayir: String, sure: Option<f64>, bitis: Option<f64>, yanit: Option<Box<dyn FnOnce(Option<bool>)>>, /** düğme yerine ilerleme çizgisi (0-1); None dönünce kart kapanır */ ilerleme: Option<fn() -> Option<f32>> }
impl SoruIcerik {
    pub fn sor(&mut self, baslik: &str, metin: &str, evet: &str, hayir: &str, sure: Option<f64>, f: impl FnOnce(Option<bool>) + 'static) { (self.baslik, self.metin, self.evet, self.hayir, self.sure, self.bitis) = (baslik.into(), metin.into(), evet.into(), hayir.into(), sure, sure.map(|s| zaman() + s)); self.yanit = Some(Box::new(f)); self.ilerleme = None }
    /// Süren işi gösterir. Kullanıcı kartı kapatırsa iş arkada sürer, kart geri gelmez.
    pub fn izle(&mut self, baslik: &str, metin: &str, f: fn() -> Option<f32>) { (self.baslik, self.metin, self.sure, self.bitis, self.yanit, self.ilerleme) = (baslik.into(), metin.into(), None, None, None, Some(f)) }
    /// Yanıtı bekleyen bir soru var (kartı görünmüyor olabilir).
    pub fn bekliyor(&self) -> bool { self.yanit.is_some() }
    fn ver(&mut self, e: Option<bool>) { if let Some(f) = self.yanit.take() { birazdan(move || f(e)) } kabuk::komut(Komut::PanelKapat) }
}
impl Icerik for SoruIcerik {
    const AD: &'static str = "Soru";
    fn boyut(&self) -> (f32, f32) { (420.0, 132.0 + olc_sarili(&self.metin, yz(13.0).sar(19.0), 380.0)) }
    fn etkinlesir(&self) -> bool { false } // kullanıcının yazdığı pencereden odağı almaz
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let mut a = k.ic(20.0);
        c.yazi(a.ust(26.0), &self.baslik, yz(20.0).baslik().kalin(500));
        a.ust(8.0);
        if let Some(f) = self.ilerleme {
            let Some(o) = f() else { return kabuk::komut(Komut::PanelKapat) };
            let mut d = a.alt(36.0);
            a.alt(14.0);
            if c.dugme(d.sag(96.0), None, "Gizle", false).tik { kabuk::komut(Komut::PanelKapat) }
            d.sag(16.0);
            let l = d.ortala(d.w, 4.0);
            c.yazi(a, &self.metin, yz(13.0).sar(19.0).ustte().renk(t().soluk));
            let o = c.yaylan(kimlik("ilerleme"), o, 200.0).clamp(0.0, 1.0);
            c.dolgu(l, 2.0, t().secili);
            c.dolgu(Kutu { w: (l.w * o).max(4.0), ..l }, 2.0, t().vurgu);
            return
        }
        let mut d = a.alt(36.0);
        a.alt(16.0);
        c.yazi(a, &self.metin, yz(13.0).sar(19.0).ustte().renk(t().soluk));
        let hayir = match self.bitis { Some(b) => { let k = b - c.zaman; let s = k.ceil().max(0.0); if s <= 0.0 { return self.ver(None) } c.sonra(((k - s + 1.0) * 1000.0) as u32 + 10); format!("{} ({s:.0})", self.hayir) } None => self.hayir.clone() };
        let (e, h) = (self.evet.clone(), hayir);
        let w = d.w * 0.5 - 4.0;
        if c.dugme(d.sol(w), None, &h, false).tik { self.ver(Some(false)) }
        d.sol(8.0);
        if c.dugme(d, None, &e, true).tik { self.ver(Some(true)) }
    }
    fn acildi(&mut self, _p: &Pencere) { self.bitis = self.sure.map(|s| zaman() + s) } // kart göründüğü sürece sayar
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::bar::{gorunum::sinama::saatte, panel::{self, sinama::bar_kur}};
    use crate::cekirdek::{sahne::*, sinama_baslat};
    use std::{cell::RefCell, path::Path, rc::Rc};
    #[test] fn soru_karti() {
        sinama_baslat();
        saatte(16.8, 0x2C5F7C);
        let (b, yer) = bar_kur((1920, 1080), 0);
        let l = Rc::new(RefCell::new(vec![]));
        let p = panel::pencere(SoruIcerik::default());
        let sor = |p: &Pencere, l: &Rc<RefCell<Vec<Option<bool>>>>| { let l = l.clone(); p.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor("Windows görev çubuğu gizlendi", "Yerini bu bar aldı, Windows ile birlikte de açılacak. Böyle kalsın mı? Yanıt vermezsen görev çubuğu kendiliğinden geri gelir.", "Böyle kalsın", "Geri getir", Some(15.0), move |e| l.borrow_mut().push(e))); };
        sor(&p, &l);
        panel::ac::<SoruIcerik>(&p, yer, yer.uzun / 2.0, 0.5);
        let s = Sahne::al(p.clone()); b.durul();
        let g = crate::gok::simdi();
        let mut m = Masa::yeni(1920, 1080, [g.ust, g.orta, g.ufuk], Renk::h(0x1E3242)); m.koy(&b.p).koy(&p); m.kaydet(Path::new("target/soru.png"));
        s.tikla("Böyle kalsın"); assert_eq!(*l.borrow(), [Some(true)]);
        sor(&p, &l); panel::ac::<SoruIcerik>(&p, yer, yer.uzun / 2.0, 0.5); s.durul();
        s.zaman_ileri(15_500.0); assert_eq!(*l.borrow(), [Some(true), None], "süre dolunca yanıtsız");
        // başka panel açılırken kart kapanır: yanıt sayılmaz (görev çubuğu geri gelmez), soru bekler; yeniden gösterilince süre baştan
        sor(&p, &l); panel::ac::<SoruIcerik>(&p, yer, yer.uzun / 2.0, 0.5); s.durul();
        assert!(s.durulma().is_some_and(|d| d < 1.5), "geri sayım kare istemez, saniyede bir uyanır");
        s.zaman_ileri(9_000.0);
        panel::hemen_kapat::<SoruIcerik>(&p); s.durul(); s.zaman_ileri(20_000.0);
        assert_eq!(l.borrow().len(), 2, "yanıtsız kapanan soru yanıtlanmış sayılmaz"); assert!(p.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.bekliyor()).unwrap());
        panel::ac::<SoruIcerik>(&p, yer, yer.uzun / 2.0, 0.5); s.durul();
        assert!(s.var("Geri getir (15)"), "{:?}", s.adlar());
        s.tikla("Geri getir (15)"); assert_eq!(l.borrow().last(), Some(&Some(false)));
        assert!(!p.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.bekliyor()).unwrap());
        // süren iş: düğmesiz, soru sayılmaz; bitince kart kapanmak ister
        thread_local! { static O: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(Some(0.42)) }; }
        p.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.izle("Win Bar Desktop 3.2.0 iniyor", "Bitince bar bir an kaybolur ve yeni sürümle geri gelir. Ayarların ve sabitlediklerin yerinde kalır.", || O.get()));
        let k = Rc::new(RefCell::new(vec![])); let k2 = k.clone(); kabuk::isleyen(move |x| k2.borrow_mut().push(x));
        panel::ac::<SoruIcerik>(&p, yer, yer.uzun / 2.0, 0.5); s.durul();
        assert!(!s.var("Geri getir") && !p.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.bekliyor()).unwrap()); assert!(s.durulma().is_some_and(|d| d < 1.5)); assert!(k.borrow().is_empty()); s.durul();
        let mut m = Masa::yeni(1920, 1080, [g.ust, g.orta, g.ufuk], Renk::h(0x1E3242)); m.koy(&b.p).koy(&p); m.kaydet(Path::new("target/soru-ilerleme.png"));
        O.set(None); p.yenile(); s.durul(); assert!(k.borrow().contains(&Komut::PanelKapat));
        panel::hemen_kapat::<SoruIcerik>(&p); p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
}
