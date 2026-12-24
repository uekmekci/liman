//! Pencere önizlemesi: açık uygulamanın pencereleri canlı küçük görüntüleriyle çizgiden yükselir; tarayıcıda sekme adları da.
use super::{panel::Icerik, sekmeler};
use crate::{cekirdek::*, sistem::pencereler::{self, PencereBilgi}};
use std::collections::HashMap;
use windows::Win32::{Foundation::{HWND, RECT, SIZE}, Graphics::Dwm::*};

/// DWM küçük görüntüsü; bırakılınca kaydı silinir.
struct Kucuk { no: isize, boy: SIZE }
impl Drop for Kucuk { fn drop(&mut self) { unsafe { let _ = DwmUnregisterThumbnail(self.no); } } }
pub struct OnizlemeIcerik { l: Vec<PencereBilgi>, k: HashMap<isize, Kucuk>, sekme: HashMap<isize, Vec<String>>, en_uzun: f32, /** panel açık: kapanırken canlı görüntü yeniden kaydedilmez */ canli: bool, pub icerde: bool, /** imleç panelden çıktı */ pub cikti: Box<dyn FnMut()>, pub kapat: Box<dyn FnMut()> }
const SEKME: f32 = 28.0;
/// Sütunun en dar hali: bir programın çok penceresi varken (dar ekranda 13'ten çoğu) panel ekrandan taşıp sondakiler erişilmez kalmasın.
const EN_AZ: f32 = 48.0;
impl OnizlemeIcerik {
    pub fn yeni(cikti: impl FnMut() + 'static, kapat: impl FnMut() + 'static) -> OnizlemeIcerik { OnizlemeIcerik { l: vec![], k: HashMap::new(), sekme: HashMap::new(), en_uzun: 1200.0, canli: false, icerde: false, cikti: Box::new(cikti), kapat: Box::new(kapat) } }
    /// Gösterilecek pencereler (en son kullanılan önce) ve kullanılabilir en.
    pub fn kur(&mut self, mut l: Vec<PencereBilgi>, en_uzun: f32) { l.truncate(((en_uzun - 24.0) / (EN_AZ + 8.0)).max(1.0) as usize); self.k.retain(|h, _| l.iter().any(|p| p.h == *h)); self.sekme.retain(|h, _| l.iter().any(|p| p.h == *h)); (self.l, self.en_uzun) = (l, en_uzun) }
    pub fn sekmeler(&mut self, h: isize, l: Vec<String>) { if self.l.iter().any(|p| p.h == h) { self.sekme.insert(h, l); } }
    pub fn pencereler(&self) -> &[PencereBilgi] { &self.l }
    fn en(&self) -> f32 { ((self.en_uzun - 24.0) / self.l.len().max(1) as f32 - 8.0).clamp(EN_AZ, 236.0) }
}
impl Icerik for OnizlemeIcerik {
    const AD: &'static str = "Açık pencereler";
    fn boyut(&self) -> (f32, f32) {
        let en = self.en();
        let sekme = self.sekme.values().map(|s| (s.len() as f32 * SEKME).min(6.5 * SEKME) + 8.0).fold(0.0, f32::max);
        (self.l.len().max(1) as f32 * (en + 8.0) + 16.0, 20.0 + 32.0 + en * 0.6 + sekme)
    }
    fn etkinlesir(&self) -> bool { false }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let en = self.en();
        // canlı görüntüyü DWM bizim karemizin üstüne basar, panelin kırpması onu kesmez: panel yükselmeden gösterilmez,
        // kapanırken (kayıt silindi, kareler sürüyor) yeniden kaydedilmez
        let canli = self.canli && super::panel::acik().is_none_or(|a| a.2 > 0.9);
        let ac = c.gec(kimlik("kucuk"), canli);
        let a = k.ic2(12.0, 10.0);
        let (mut one, mut kapanan) = (None, None);
        for (i, p) in self.l.iter().enumerate() {
            let mut s = kutu(a.x + i as f32 * (en + 8.0), a.y, en, a.h);
            let e = c.bolge_ayrinti(kimlik(("pencere", p.h)), s, Imlec::El, false, &p.baslik, Rol::Dugme);
            let g = c.gec(kimlik(("pencere-g", p.h)), e.uzerinde);
            c.dolgu(s.ic(-4.0), 12.0, t().uzeri.alfa(g));
            let mut b = s.ust(26.0);
            let x = b.sag(24.0);
            c.yazi(b.ic2(2.0, 0.0), &p.baslik, yz(12.0).kalin(500));
            if g > 0.02 || c.gi.sakin { if c.simge_dugme_ayrinti(kimlik(("kapat", p.h)), x.ortala(22.0, 22.0), simge::KAPAT, "Pencereyi kapat", false, true).tik { kapanan = Some(p.clone()) } }
            s.ust(6.0);
            let r = s.ust(en * 0.6);
            c.dolgu(r, 8.0, t().kart);
            // canlı görüntü: DWM çizer, bizim yüzeyin üstüne bindirir
            let kc = if canli { Some(self.k.entry(p.h).or_insert_with(|| kayit(c.p, p.h))) } else { None };
            let mut yer = r.ic(2.0);
            if let Some(kc) = kc.filter(|k| k.no != 0 && k.boy.cx > 0 && k.boy.cy > 0) {
                let o = c.olcek;
                let q = (yer.w * o / kc.boy.cx as f32).min(yer.h * o / kc.boy.cy as f32).min(1.0);
                yer = yer.ortala(kc.boy.cx as f32 * q / o, kc.boy.cy as f32 * q / o);
                let px = |v: f32| (v * o).round() as i32;
                unsafe { let _ = DwmUpdateThumbnailProperties(kc.no, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: px(yer.x), top: px(yer.y), right: px(yer.sag_x()), bottom: px(yer.alt_y()) }, opacity: (ac * 255.0) as u8, fVisible: true.into(), ..Default::default() }); }
            } else { c.simge(r.ortala(28.0, 28.0), simge::PENCERE, t().soluk) }
            if let Some(l) = self.sekme.get(&p.h) {
                s.ust(8.0);
                let l = l.clone();
                c.kaydir(kimlik(("sekmeler", p.h)), s, l.len() as f32 * SEKME, |c, of| for (j, ad) in l.iter().enumerate() {
                    let r = kutu(s.x, s.y + j as f32 * SEKME - of, s.w, SEKME);
                    if r.alt_y() < s.y || r.y > s.alt_y() { continue }
                    let e = c.bolge_ayrinti(kimlik(("sekme", p.h, j)), r, Imlec::El, false, ad, Rol::Sekme);
                    if e.uzerinde { c.dolgu(r, 8.0, t().uzeri) }
                    c.yazi(r.ic2(8.0, 0.0), ad, yz(12.0).renk(if e.uzerinde { t().yazi } else { t().soluk }));
                    if e.tik { sekmeler::sec(p.h, j, ad.clone()); one = Some(p.clone()) }
                });
            }
            if e.tik { one = Some(p.clone()) }
            if e.orta { kapanan = Some(p.clone()) }
        }
        if let Some(p) = kapanan { pencereler::kapat(p.h, p.pid); self.l.retain(|x| x.h != p.h); self.k.remove(&p.h); if self.l.is_empty() { (self.kapat)() } }
        else if let Some(p) = one { pencereler::one_getir(p.h, p.pid); (self.kapat)() }
    }
    fn olay(&mut self, o: &Olay, _p: &Pencere) -> bool {
        match o { Olay::FareGit { .. } => self.icerde = true, Olay::FareCikti => { self.icerde = false; (self.cikti)() } _ => {} }
        false
    }
    fn acildi(&mut self, _p: &Pencere) { self.canli = true }
    fn kapandi(&mut self, _p: &Pencere) { self.canli = false; self.k.clear(); self.sekme.clear(); self.icerde = false; sekmeler::iptal() }
}
fn kayit(p: &Pencere, h: isize) -> Kucuk {
    if sinamada() { return Kucuk { no: 0, boy: SIZE::default() } }
    unsafe { let no = DwmRegisterThumbnail(p.hwnd(), HWND(h as _)).unwrap_or(0); let boy = if no != 0 { DwmQueryThumbnailSourceSize(no).unwrap_or_default() } else { SIZE::default() }; Kucuk { no, boy } }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::bar::{gorunum::sinama::saatte, klasor::*, model::Uyg, panel::{self, sinama::bar_kur}};
    use crate::cekirdek::{sahne::*, sinama_baslat};
    use std::{cell::RefCell, path::Path, rc::Rc};
    fn masa(l: &[&Pencere]) -> Masa { let g = crate::gok::simdi(); let mut m = Masa::yeni(1920, 1080, [g.ust, g.orta, g.ufuk], Renk::h(0x24304A)); for p in l { m.koy(p); } m }
    #[test] fn onizleme_ve_klasor() {
        sinama_baslat();
        saatte(11.0, 0x3B6EA5);
        let (b, yer) = bar_kur((1920, 1080), 0);
        // önizleme
        let k = Rc::new(RefCell::new(0));
        let k2 = k.clone();
        let p = panel::pencere(OnizlemeIcerik::yeni(|| {}, move || *k2.borrow_mut() += 1));
        let pb = |h: isize, a: &str| PencereBilgi { h, baslik: a.into(), ..Default::default() };
        p.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| { v.i.kur(vec![pb(11, "Hava durumu – Edge"), pb(12, "Uzun başlıklı ikinci bir pencere – Edge"), pb(13, "Posta")], 1200.0); v.i.sekmeler(11, vec!["Hava durumu".into(), "Yol tarifi".into(), "Haberler ve gündem özeti, uzun bir sekme".into()]) });
        panel::ac::<OnizlemeIcerik>(&p, yer, 400.0, 0.5);
        let s = Sahne::al(p.clone()); b.durul();
        masa(&[&b.p, &p]).kaydet(Path::new("target/onizleme.png"));
        let dur = |s: &Sahne, ad: &str| { let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ad}: {d:?}"); let k = s.bul(ad).unwrap(); s.fare(k.mx(), k.my()); let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ad}, imleç üstünde: {d:?}") };
        dur(&s, "Posta");
        s.tikla("Yol tarifi"); assert_eq!(*k.borrow(), 1);
        panel::kapat::<OnizlemeIcerik>(&p); s.durul(); p.kapat(); s.durul();
        // çok pencere: hepsi panele sığar (dar ekran, 30 pencere)
        let p = panel::pencere(OnizlemeIcerik::yeni(|| {}, || {}));
        let b_ = p.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| { v.i.kur((0..30).map(|i| pb(100 + i, &format!("Pencere {i}"))).collect(), 911.0); (v.i.boyut(), v.i.pencereler().len()) }).unwrap();
        assert!(b_.0.0 <= 911.0 && b_.1 >= 15, "{b_:?}");
        p.kapat(); b.durul();
        // klasör
        let l = Rc::new(RefCell::new(vec![]));
        let (l1, l2) = (l.clone(), l.clone());
        let p = panel::pencere(KlasorIcerik::yeni(move |u| l1.borrow_mut().push(format!("aç {}", u.ad)), move |u| l2.borrow_mut().push(format!("çıkar {}", u.ad))));
        let uyeler = b.p.ile::<crate::bar::gorunum::BarGorunum, _>(|v, _| v.ogeler[3].u.uyeler.clone()).unwrap();
        p.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k = Uyg { ad: "Araçlar".into(), uyeler, ..Default::default() });
        panel::ac::<KlasorIcerik>(&p, yer, 250.0, 0.5);
        let s = Sahne::al(p.clone()); b.durul();
        masa(&[&b.p, &p]).kaydet(Path::new("target/klasor.png"));
        dur(&s, "Paint");
        s.tikla("Paint"); s.sag_tikla("Edge");
        sahne_bul::<menu::MenuGorunum>().unwrap().tikla("Klasörden çıkar"); s.durul();
        assert_eq!(*l.borrow(), ["aç Paint", "çıkar Edge"]);
        // basarken 7 DIP kayan el tıktır; gerçek sürükleme bara komut verir, tık saymaz
        let kom = Rc::new(RefCell::new(vec![])); let k2 = kom.clone(); crate::kabuk::isleyen(move |k| k2.borrow_mut().push(k));
        let k = s.bul("Paint").unwrap();
        s.bas(Dugme::Sol, k.mx(), k.my()); s.fare(k.mx() + 7.0, k.my()); s.birak(Dugme::Sol, k.mx() + 7.0, k.my());
        assert_eq!(l.borrow().len(), 3); assert!(kom.borrow().is_empty());
        s.surukle((k.mx(), k.my()), (k.mx(), k.my() + 60.0)); s.durul();
        assert_eq!(l.borrow().len(), 3); assert!(matches!(kom.borrow()[..], [crate::kabuk::Komut::Surukle(..), .., crate::kabuk::Komut::SurukleBirak]), "{:?}", kom.borrow());
        l.borrow_mut().truncate(2); crate::kabuk::isleyen(|_| {});
        panel::kapat::<KlasorIcerik>(&p); s.durul(); p.kapat(); s.durul();
        // uzun adlar iki satıra sığar, kesilmez
        let p = panel::pencere(KlasorIcerik::yeni(|_| {}, |_| {}));
        p.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k = Uyg { ad: "Kısayollar".into(), uyeler: crate::bar::model::KISAYOLLAR.iter().map(|k| Uyg::yeni("", k.0)).collect(), ..Default::default() });
        panel::ac::<KlasorIcerik>(&p, yer, 250.0, 0.5);
        let s = Sahne::al(p.clone()); b.durul();
        masa(&[&b.p, &p]).kaydet(Path::new("target/klasor-uzun.png"));
        panel::kapat::<KlasorIcerik>(&p); s.durul(); p.kapat(); s.durul();
        // ad verme
        let p = panel::pencere(AdIcerik::default());
        let l3 = l.clone();
        p.ile::<panel::Panel<AdIcerik>, _>(|v, _| v.i.sor("Araçlar", move |a| l3.borrow_mut().push(a)));
        panel::ac::<AdIcerik>(&p, yer, 250.0, 0.5);
        let s = Sahne::al(p.clone()); b.durul();
        masa(&[&b.p, &p]).kaydet(Path::new("target/klasor-ad.png"));
        s.yaz("İşler"); dur(&s, "Tamam"); s.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN);
        assert_eq!(l.borrow().last().unwrap(), "İşler");
        p.kapat(); b.p.kapat(); b.durul(); crate::gok::ani_sabitle(None);
    }
}
