//! Sağ tık menüsü: kendi penceresinde, simgeli, alt menülü, klavyeyle gezilir.
//!
//! ```ignore
//! Menu::<Dosya>::yeni()
//!     .oge("Kes", simge::KES, "Ctrl+X", |v, p| v.kes(p))
//!     .ayrac()
//!     .alt("Sırala", simge::SIRALA, Menu::<Dosya>::yeni().oge(...))
//!     .ac_farede(p);
//! ```
//! Eylem, menüyü açan pencerenin görünümüyle, menü kapandıktan sonra çalışır.
use super::{ciz::*, dongu::birazdan, girdi::*, pencere::*, simge::{self, Simge}, tema, tur::*};
use std::{any::Any, marker::PhantomData, rc::Rc};
use windows::Win32::{Foundation::POINT, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetCursorPos}};

type Eylem = Box<dyn FnOnce(&mut dyn Any, &Pencere)>;
/// Öğenin solundaki işaret.
#[derive(Clone)]
pub enum Isaret { Yok, Simge(Simge), Resim(Resim), Onay }
impl From<Simge> for Isaret { fn from(s: Simge) -> Isaret { Isaret::Simge(s) } }
impl From<Option<Resim>> for Isaret { fn from(r: Option<Resim>) -> Isaret { r.map_or(Isaret::Yok, Isaret::Resim) } }
impl From<bool> for Isaret { fn from(b: bool) -> Isaret { if b { Isaret::Onay } else { Isaret::Yok } } }

enum Tip { Eylem(Option<Eylem>), Alt(Option<Vec<Oge>>), Gecikmeli(Rc<dyn Fn(isize)>), Ayrac, Baslik }
impl Tip { fn altli(&self) -> bool { matches!(self, Tip::Alt(_) | Tip::Gecikmeli(_)) } }

/// Sonradan dolan alt menünün tutamacı: arka plan işi bitince arayüz iş parçacığında `doldur` çağrılır.
pub struct MenuPosta<V> { h: isize, _v: PhantomData<fn(V)> }
impl<V> Clone for MenuPosta<V> { fn clone(&self) -> Self { *self } }
impl<V> Copy for MenuPosta<V> {}
impl<V: Gorunum> MenuPosta<V> {
    /// Alt menü bu arada kapandıysa bir şey olmaz.
    pub fn doldur(self, m: Menu<V>) { if let Some(p) = bul(self.h) { let l = m.l; let b = p.ile::<MenuGorunum, _>(|v, _| { v.l = l; v.secili = None; boyut(&v.l, &p) }); if let Some((w, h)) = b { let (x, y) = p.yer(); let e = p.calisma_px(); let o = p.olcek(); let (pw, ph) = ((w * o) as i32, (h * o) as i32); p.yerlestir(x.min(e.0 + e.2 - pw + (PAY * o) as i32), y.min(e.1 + e.3 - ph + (PAY * o) as i32), pw, ph); } } }
}
struct Oge { ad: String, kisayol: String, isaret: Isaret, etkin: bool, tehlike: bool, tip: Tip }

pub struct Menu<V> { l: Vec<Oge>, _v: PhantomData<fn(V)> }
impl<V: Gorunum> Menu<V> {
    pub fn yeni() -> Self { Menu { l: Vec::new(), _v: PhantomData } }
    fn ekle(mut self, ad: &str, isaret: Isaret, kisayol: &str, tip: Tip) -> Self { self.l.push(Oge { ad: ad.into(), kisayol: kisayol.into(), isaret, etkin: true, tehlike: false, tip }); self }
    pub fn oge(self, ad: &str, isaret: impl Into<Isaret>, kisayol: &str, f: impl FnOnce(&mut V, &Pencere) + 'static) -> Self {
        self.ekle(ad, isaret.into(), kisayol, Tip::Eylem(Some(Box::new(move |v, p| if let Some(v) = v.downcast_mut::<V>() { f(v, p) }))))
    }
    /// Koşula bağlı öğe.
    pub fn oge_ise(self, kosul: bool, ad: &str, isaret: impl Into<Isaret>, kisayol: &str, f: impl FnOnce(&mut V, &Pencere) + 'static) -> Self { if kosul { self.oge(ad, isaret, kisayol, f) } else { self } }
    pub fn alt(self, ad: &str, isaret: impl Into<Isaret>, m: Menu<V>) -> Self { self.ekle(ad, isaret.into(), "", Tip::Alt(Some(m.l))) }
    /// İçeriği açılınca yüklenen alt menü (yavaş kabuk eklentileri menüyü bekletmesin).
    pub fn alt_gecikmeli(self, ad: &str, isaret: impl Into<Isaret>, yukle: impl Fn(MenuPosta<V>) + 'static) -> Self { self.ekle(ad, isaret.into(), "", Tip::Gecikmeli(Rc::new(move |h| yukle(MenuPosta { h, _v: PhantomData })))) }
    pub fn baslik(self, ad: &str) -> Self { self.ekle(ad, Isaret::Yok, "", Tip::Baslik) }
    /// Art arda ve baştaki / sondaki ayraçlar kendiliğinden düşer.
    pub fn ayrac(mut self) -> Self { if self.l.last().is_some_and(|o| !matches!(o.tip, Tip::Ayrac)) { self = self.ekle("", Isaret::Yok, "", Tip::Ayrac) } self }
    /// Son eklenen öğeyi soluklaştırır.
    pub fn etkin(mut self, e: bool) -> Self { if let Some(o) = self.l.last_mut() { o.etkin = e } self }
    /// Son eklenen öğe geri alınamaz bir iş yapar: kırmızı.
    pub fn tehlikeli(mut self) -> Self { if let Some(o) = self.l.last_mut() { o.tehlike = true } self }
    pub fn bos(&self) -> bool { self.l.is_empty() }
    pub fn birlestir(mut self, o: Menu<V>) -> Self { self.l.extend(o.l); self }

    /// Fare imlecinin yerinde açar.
    pub fn ac_farede(self, p: &Pencere) { let mut n = POINT::default(); if !super::sinamada() { unsafe { let _ = GetCursorPos(&mut n); } } self.ac(p, (n.x, n.y, 0, 0)) }
    /// Bir öğenin altında (sığmazsa üstünde) açar.
    pub fn ac_altinda(self, p: &Pencere, k: Kutu) { let e = p.ekranda(k); self.ac(p, e) }
    fn ac(mut self, p: &Pencere, capa: (i32, i32, i32, i32)) {
        while self.l.last().is_some_and(|o| matches!(o.tip, Tip::Ayrac)) { self.l.pop(); }
        if self.l.is_empty() { return }
        let (sahip, l) = (p.no(), self.l);
        let p = p.clone();
        birazdan(move || { kapat_hepsi(); pencere_ac(&p, sahip, l, capa, Tur::Panel, None); });
    }
}

const YUKLENIYOR: &str = "Yükleniyor…";
const SATIR: f32 = 32.0;
const AYRAC: f32 = 11.0;
const PAY: f32 = 14.0; // gölge payı
const IC: f32 = 6.0;

/// Açık bir menü düzeyi.
pub struct MenuGorunum { l: Vec<Oge>, sahip: isize, ust: Option<isize>, alt: Option<(usize, isize)>, secili: Option<usize>, klavye: bool, kapaniyor: bool }

fn boy(l: &[Oge]) -> f32 { l.iter().map(|o| if matches!(o.tip, Tip::Ayrac) { AYRAC } else { SATIR }).sum::<f32>() + 2.0 * IC }
/// Pencere boyutu (gölge payıyla, DIP).
fn boyut(l: &[Oge], p: &Pencere) -> (f32, f32) {
    let isaretli = l.iter().any(|o| !matches!(o.isaret, Isaret::Yok));
    let en = l.iter().map(|o| olc(&o.ad, yz(13.0)).0 + if o.kisayol.is_empty() { 0.0 } else { 28.0 + olc(&o.kisayol, yz(12.0)).0 } + if o.tip.altli() { 26.0 } else { 0.0 }).fold(120.0f32, f32::max).min(420.0) + 24.0 + 2.0 * IC + if isaretli { 28.0 } else { 0.0 };
    (en + 2.0 * PAY, boy(l).min(p.calisma_px().3 as f32 / p.olcek() - 16.0) + 2.0 * PAY)
}
fn kapat_hepsi() { for p in pencereler() { if p.ile::<MenuGorunum, _>(|v, _| v.kapaniyor = true).is_some() { p.gizle(); p.kapat() } } }

fn pencere_ac(p: &Pencere, sahip: isize, l: Vec<Oge>, capa: (i32, i32, i32, i32), tur: Tur, ust: Option<isize>) -> Option<Pencere> {
    let (w, h) = boyut(&l, p);
    let (o, e) = (p.olcek(), p.calisma_px());
    let m = Pencere::ac(Ayar { en_az: (10.0, 10.0), ..Ayar::yeni(tur, "Menü", w, h) }, MenuGorunum { l, sahip, ust, alt: None, secili: None, klavye: false, kapaniyor: false }).ok()?;
    let (pw, ph, pay) = ((w * o) as i32, (h * o) as i32, (PAY * o) as i32);
    let (cx, cy, cw, ch) = capa;
    // alt menü yana, kök menü aşağı açılır; sığmazsa ters yöne
    let (x, yy) = if ust.is_some() {
        let sag = cx + cw - pay - (2.0 * o) as i32;
        (if sag + pw - pay <= e.0 + e.2 { sag } else { cx - pw + pay + (2.0 * o) as i32 }, cy - pay - (IC * o) as i32)
    } else {
        (cx - pay, if cy + ch + ph - pay <= e.1 + e.3 { cy + ch - pay + if ch > 0 { (4.0 * o) as i32 } else { 0 } } else { cy - ph + pay - if ch > 0 { (4.0 * o) as i32 } else { 0 } })
    };
    m.yerlestir(x.clamp(e.0 - pay, (e.0 + e.2 - pw + pay).max(e.0 - pay)), yy.clamp(e.1 - pay, (e.1 + e.3 - ph + pay).max(e.1 - pay)), pw, ph);
    m.belir(0.0, if ust.is_some() { 0.0 } else { -6.0 }, 110);
    Some(m)
}

impl MenuGorunum {
    fn alt_kapat(&mut self) {
        let Some((i, h)) = self.alt.take() else { return };
        let Some(p) = bul(h) else { return };
        // içerik geri alınır: aynı alt menü yeniden açılabilsin
        if let Some(l) = p.ile::<MenuGorunum, _>(|v, _| { v.kapaniyor = true; v.alt_kapat(); std::mem::take(&mut v.l) }) { if !l.is_empty() && l[0].ad != YUKLENIYOR { self.l[i].tip = Tip::Alt(Some(l)) } }
        p.gizle();
        p.kapat();
    }
    fn alt_ac(&mut self, i: usize, p: &Pencere, k: Kutu) -> bool {
        if self.alt.is_some_and(|(j, _)| j == i) { return true }
        self.alt_kapat();
        let (sahip, kok) = (self.sahip, p.no());
        let (l, yukle) = match &mut self.l[i].tip {
            Tip::Alt(l) => (l.take(), None),
            Tip::Gecikmeli(f) => (Some(vec![Oge { ad: YUKLENIYOR.into(), kisayol: String::new(), isaret: Isaret::Yok, etkin: false, tehlike: false, tip: Tip::Baslik }]), Some(f.clone())),
            _ => return false,
        };
        let Some(a) = l.and_then(|l| pencere_ac(p, sahip, l, p.ekranda(k), Tur::Katman, Some(kok))) else { return false };
        self.alt = Some((i, a.no()));
        if let Some(f) = yukle { f(a.no()) }
        true
    }
    fn calistir(&mut self, i: usize) {
        if !self.l[i].etkin { return }
        let Tip::Eylem(e) = &mut self.l[i].tip else { return };
        let Some(e) = e.take() else { return };
        let h = self.sahip;
        birazdan(move || { kapat_hepsi(); birazdan(move || if let Some(p) = bul(h) { p.ile_her(|v, p| e(v, p)); p.yenile() }) });
    }
    fn sec(&mut self, ileri: bool) {
        let n = self.l.len();
        let mut i = self.secili.unwrap_or(if ileri { n - 1 } else { 0 });
        for _ in 0..n { i = if ileri { (i + 1) % n } else { (i + n - 1) % n }; if self.l[i].etkin && !matches!(self.l[i].tip, Tip::Ayrac | Tip::Baslik) { self.secili = Some(i); self.klavye = true; return } }
    }
    fn satir_kutu(&self, i: usize, k: Kutu) -> Kutu { let y: f32 = self.l[..i].iter().map(|o| if matches!(o.tip, Tip::Ayrac) { AYRAC } else { SATIR }).sum(); kutu(k.x, k.y + y, k.w, SATIR) }
}

impl Gorunum for MenuGorunum {
    fn ciz(&mut self, c: &mut Ciz) {
        let t = tema::t();
        let k = c.alan.ic(PAY);
        c.golge(k, 12.0, 12.0, Renk::SIYAH.alfa(0.5));
        c.dolgu(k, 12.0, t.panel);
        c.cerceve(k, 12.0, t.cizgi.alfa(1.5), c.ince());
        let ic = k.ic(IC);
        let p = c.p.clone();
        let isaretli = self.l.iter().any(|o| !matches!(o.isaret, Isaret::Yok));
        c.kaydir(kimlik("menu"), kutu(k.x, k.y, k.w, k.h), boy(&self.l), |c, of| {
            let mut y = ic.y - of;
            for i in 0..self.l.len() {
                if matches!(self.l[i].tip, Tip::Ayrac) { c.ayrac_y(ic.x + 8.0, y + AYRAC / 2.0, ic.w - 16.0, t.cizgi); y += AYRAC; continue }
                let s = kutu(ic.x, y, ic.w, SATIR);
                y += SATIR;
                if matches!(self.l[i].tip, Tip::Baslik) { c.yazi(s.ic2(10.0, 0.0), &self.l[i].ad, yz(11.5).kalin(600).renk(t.soluk)); continue }
                let e = c.bolge_ayrinti(kimlik(("menu", i)), s, Imlec::El, false, &self.l[i].ad.clone(), Rol::Menu);
                if e.uzerinde && self.secili != Some(i) { self.secili = Some(i); self.klavye = false; if !self.l[i].tip.altli() { self.alt_kapat() } }
                let secili = (self.secili == Some(i) && (e.uzerinde || self.klavye)) || self.alt.is_some_and(|(j, _)| j == i);
                if secili && self.l[i].etkin { c.dolgu(s, 7.0, if self.l[i].tehlike { t.uyari.alfa(0.20) } else { t.uzeri }) }
                let o = &self.l[i];
                let r = if !o.etkin { t.yazi.alfa(0.35) } else if o.tehlike && secili { t.uyari } else { t.yazi };
                let mut a = s.ic2(10.0, 0.0);
                if isaretli {
                    let ik = a.sol(16.0).ortala(16.0, 16.0);
                    match &o.isaret { Isaret::Simge(s) => c.simge(ik, *s, r.alfa(0.85)), Isaret::Resim(s) => { c.resim_sigdir(ik, s, if o.etkin { 1.0 } else { 0.4 }); } Isaret::Onay => c.simge(ik, simge::ONAY, t.vurgu), Isaret::Yok => {} }
                    a.sol(12.0);
                }
                if o.tip.altli() { c.simge(a.sag(12.0), simge::SAG, r.alfa(0.6)); }
                else if !o.kisayol.is_empty() { let w = olc(&o.kisayol, yz(12.0)).0; c.yazi(a.sag(w), &o.kisayol, yz(12.0).renk(t.soluk.alfa(0.85)).sona()); }
                c.yazi(a, &o.ad, yz(13.0).renk(r));
                if self.l[i].tip.altli() { if e.uzerinde || e.tik { self.alt_ac(i, &p, s); } } else if e.tik { self.calistir(i) }
            }
        });
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            // odak başka pencereye geçti: bütün menü kapanır (alt menüler odak almaz)
            Olay::Etkin(false) if self.ust.is_none() && !self.kapaniyor => { birazdan(kapat_hepsi); true }
            Olay::Tus { tus, .. } => {
                // tuşlar kök menüye gelir; en içteki açık düzeye ilet
                if let Some((_, h)) = self.alt { if let Some(a) = bul(h) {
                    if a.ile::<MenuGorunum, _>(|v, p| v.secili.is_some() && v.klavye && v.tus(*tus, p)).unwrap_or(false) { a.yenile(); return true }
                    if VIRTUAL_KEY(*tus) == VK_LEFT { self.alt_kapat(); return true }
                } }
                self.tus(*tus, p);
                true
            }
            _ => false,
        }
    }
}
impl MenuGorunum {
    fn tus(&mut self, t: u16, p: &Pencere) -> bool {
        match VIRTUAL_KEY(t) {
            VK_DOWN => self.sec(true),
            VK_UP => self.sec(false),
            VK_ESCAPE | VK_LEFT if self.ust.is_some() => return false,
            VK_ESCAPE => birazdan(kapat_hepsi),
            VK_RETURN | VK_SPACE | VK_RIGHT => if let Some(i) = self.secili {
                if self.l[i].tip.altli() {
                    let k = self.satir_kutu(i, kutu(PAY + IC, PAY + IC, p.boyut().0 - 2.0 * (PAY + IC), 0.0));
                    if self.alt_ac(i, p, k) { if let Some(a) = self.alt.and_then(|(_, h)| bul(h)) { a.ile::<MenuGorunum, _>(|v, _| { v.secili = None; v.sec(true) }); a.yenile() } }
                } else if VIRTUAL_KEY(t) != VK_RIGHT { self.calistir(i) }
            },
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{sahne::*, sinama_baslat, ui};
    struct S { tik: Vec<&'static str> }
    impl Gorunum for S {
        fn ciz(&mut self, c: &mut Ciz) {
            let k = kutu(10.0, 10.0, 100.0, 30.0);
            let e = c.dugme(k, None, "Aç", true);
            if e.sag {
                Menu::<S>::yeni().oge("Kes", simge::KES, "Ctrl+X", |v, _| v.tik.push("kes")).ayrac().ayrac()
                    .alt("Sırala", simge::SIRALA, Menu::<S>::yeni().oge("Ad", true, "", |v, _| v.tik.push("ad")).oge("Boyut", false, "", |v, _| v.tik.push("boyut")))
                    .alt_gecikmeli("Diğer", Isaret::Yok, |m: MenuPosta<S>| ui(move || m.doldur(Menu::<S>::yeni().oge("WinRAR", Isaret::Yok, "", |v: &mut S, _| v.tik.push("winrar")))))
                    .oge("Kapalı", Isaret::Yok, "", |v, _| v.tik.push("kapalı")).etkin(false).ayrac().ac_farede(c.p);
            }
        }
    }
    #[test] fn menu_akisi() {
        sinama_baslat();
        let s = Sahne::yeni(S { tik: vec![] }, 200.0, 100.0);
        let tik = |s: &Sahne| s.p.ile::<S, _>(|v, _| v.tik.clone()).unwrap();
        s.sag_tikla("Aç");
        let m = sahne_bul::<MenuGorunum>().unwrap();
        assert_eq!(m.adlar(), ["Kes", "Sırala", "Diğer", "Kapalı"]); // sondaki ve art arda ayraç düştü
        m.tikla("Kapalı"); assert!(tik(&s).is_empty());
        m.tikla("Kes"); s.durul(); assert_eq!(tik(&s), ["kes"]);
        assert!(sahne_bul::<MenuGorunum>().is_none(), "menü kapandı");
        // alt menü: klavyeyle aç, seç
        s.sag_tikla("Aç");
        let m = sahne_bul::<MenuGorunum>().unwrap();
        for v in [VK_DOWN, VK_DOWN, VK_RIGHT] { m.t(v) }
        m.t(VK_DOWN); m.t(VK_RETURN); s.durul(); assert_eq!(tik(&s), ["kes", "boyut"]);
        // gecikmeli alt menü: iki kez açılabilir
        s.sag_tikla("Aç");
        let m = sahne_bul::<MenuGorunum>().unwrap();
        m.tikla("Diğer"); m.tikla("Sırala"); m.tikla("Diğer"); m.durul();
        let a = pencereler().into_iter().find(|p| p.ile::<MenuGorunum, _>(|v, _| v.ust.is_some()).unwrap_or(false)).map(Sahne::al).unwrap();
        a.tikla("WinRAR"); s.durul(); assert_eq!(tik(&s), ["kes", "boyut", "winrar"]);
    }
}
