//! Bir çekimin durumu: dondurulmuş ekranlar, seçim, araçlar, çizimler ve geri alma. Bütün ekranların katmanları aynı oturumu paylaşır.
use super::{ekran::*, isaret::*};
use crate::cekirdek::*;
use std::rc::Rc;
use windows_numerics::Vector2;

pub const RENKLER: [(u32, &str); 6] = [(0xFF3B30, "Kırmızı"), (0xFFCC00, "Sarı"), (0x34C759, "Yeşil"), (0x0A84FF, "Mavi"), (0xFFFFFF, "Beyaz"), (0x000000, "Siyah")];
/// Bundan küçük seçim yanlışlıkla sayılır.
pub const EN_AZ: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arac { Tasi, Ciz(Tip), Silgi }
/// Oturumdan dışarı istenen iş.
#[derive(Clone, Debug, PartialEq)]
pub enum Cikis { Vazgec, /** ekran düzeni değişti */ DuzenDegisti, Kopyala, Kaydet, Farkli, Igne, Oku, Gecikme(u32), RenkKopyala(String) }

/// Çekimler arasında hatırlananlar (yakala.txt).
#[derive(Clone, Debug, PartialEq)]
pub struct Tercih { pub alan: Option<Px>, pub renk: usize, pub fosfor: usize, pub kalin: usize }
impl Default for Tercih { fn default() -> Self { Tercih { alan: None, renk: 0, fosfor: 1, kalin: 1 } } }
impl Tercih {
    pub fn coz(m: &str) -> Tercih {
        let mut t = Tercih::default();
        for (k, d) in m.lines().filter_map(|s| s.split_once('=')) {
            let say = |en: usize, y: usize| d.trim().parse::<usize>().ok().filter(|v| *v < en).unwrap_or(y);
            match k.trim() {
                "alan" => { let s: Vec<i32> = d.split(',').filter_map(|x| x.trim().parse().ok()).collect(); if let [x, y, w, h] = s[..] { if (EN_AZ..=100_000).contains(&w) && (EN_AZ..=100_000).contains(&h) && x.unsigned_abs() < 1_000_000 && y.unsigned_abs() < 1_000_000 { t.alan = Some(px(x, y, w, h)) } } }
                "renk" => t.renk = say(RENKLER.len(), t.renk), "fosfor" => t.fosfor = say(RENKLER.len(), t.fosfor), "kalin" => t.kalin = say(4, t.kalin),
                _ => {}
            }
        }
        t
    }
    pub fn yaz(&self) -> String { format!("{}renk={}\r\nfosfor={}\r\nkalin={}\r\n", self.alan.map_or(String::new(), |a| format!("alan={},{},{},{}\r\n", a.x, a.y, a.w, a.h)), self.renk, self.fosfor, self.kalin) }
}

/// Farenin o an sürdürdüğü iş.
pub enum Islem {
    Yok,
    /// Yeni alan: basılan yer, eşik aşıldı mı, önceki seçim.
    Alan { bas: (i32, i32), asildi: bool, eski: Option<Px> },
    Tasi { bas: (i32, i32), alan: Px },
    /// Hangi kenarlar: (-1 sol, 1 sağ), (-1 üst, 1 alt).
    Boyutla { kenar: (i32, i32), bas: (i32, i32), alan: Px },
    Ciz(Isaret),
    IsaretTasi { i: usize, bas: Vector2, asil: Rc<Isaret>, oynadi: bool },
    /// Silinen oldu mu (bir silgi hareketi tek geri alma adımıdır).
    Sil(bool),
}

/// Yazılmakta olan metin.
pub struct Duzenle { pub i: Isaret, pub satirlar: Vec<String>, pub s: usize, pub eski: Option<usize>, pub odakla: bool, /** satırın kutu numarası: her geçişte yenidir, başka satırın imleci ve geri alması karışmaz */ pub no: usize, /** kutuya gidince imlecin yeri (bayt) */ pub imlec: Option<usize> }
impl Duzenle {
    /// `s` satırına geçer, imleç `imlec` baytında.
    pub fn satira(&mut self, s: usize, imlec: usize) { static NO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1); (self.s, self.no, self.imlec, self.odakla) = (s, NO.fetch_add(1, std::sync::atomic::Ordering::Relaxed), Some(imlec), true) }
    pub fn kutu(&self) -> u64 { kimlik(("yazi", self.no)) }
}

pub struct Oturum {
    pub ekranlar: Vec<Ekran>,
    pub pencereler: Vec<Px>,
    pub tercih: Tercih,
    pub secim: Option<Px>,
    pub arac: Arac,
    pub l: Vec<Rc<Isaret>>,
    geri: Vec<Vec<Rc<Isaret>>>,
    ileri: Vec<Vec<Rc<Isaret>>>,
    /// Ok tuşuyla en son itilen çizim: art arda itişler tek geri alma adımıdır.
    itilen: Option<Rc<Isaret>>,
    pub secili: Option<usize>,
    pub islem: Islem,
    pub fare: (i32, i32),
    pub shift: bool,
    pub yazi: Option<Duzenle>,
    /// Son karede çizilen çubuklar (ekran, DIP kutu): üstlerindeki tıklama araç takımınındır.
    pub cubuklar: Vec<(usize, Kutu)>,
}

impl Oturum {
    pub fn yeni(ekranlar: Vec<Ekran>, pencereler: Vec<Px>, tercih: Tercih, fare: (i32, i32)) -> Oturum {
        Oturum { ekranlar, pencereler, tercih, secim: None, arac: Arac::Tasi, l: vec![], geri: vec![], ileri: vec![], itilen: None, secili: None, islem: Islem::Yok, fare, shift: false, yazi: None, cubuklar: vec![] }
    }
    pub fn masa(&self) -> Px { self.ekranlar.iter().fold(Px::default(), |a, e| a.birlesim(&e.yer)) }
    /// Noktanın ekranı (boşluktaysa en yakını).
    pub fn ekran_no(&self, (x, y): (i32, i32)) -> usize {
        let uzaklik = |p: &Px| { let (dx, dy) = ((p.x - x).max(x - p.sag() + 1).max(0) as i64, (p.y - y).max(y - p.alt() + 1).max(0) as i64); dx * dx + dy * dy };
        self.ekranlar.iter().enumerate().min_by_key(|(_, e)| uzaklik(&e.yer)).map_or(0, |x| x.0)
    }
    pub fn olcek(&self) -> f32 { self.ekranlar[self.ekran_no(self.fare)].olcek }
    /// İmlecin altındaki pencere; yoksa ekranın tamamı.
    pub fn hedef(&self) -> Px {
        let (x, y) = self.fare;
        self.pencereler.iter().find(|p| p.icinde(x, y)).map(|p| p.kesisim(&self.masa())).unwrap_or(self.ekranlar[self.ekran_no(self.fare)].yer)
    }
    /// Son alan bugünkü ekranlara hâlâ oturuyor mu.
    pub fn son_alan(&self) -> Option<Px> { let m = self.masa(); self.tercih.alan.map(|a| a.kesisim(&m)).filter(|a| a.w >= EN_AZ && a.h >= EN_AZ && self.ekranlar.iter().any(|e| !e.yer.kesisim(a).bos())) }
    pub fn sec(&mut self, p: Px) { self.secim = Some(p); self.islem = Islem::Yok }
    pub fn renk_no(&mut self) -> &mut usize { if self.arac == Arac::Ciz(Tip::Fosfor) { &mut self.tercih.fosfor } else { &mut self.tercih.renk } }
    /// Raf hangi çizim türünün renk ve kalınlığını gösterir: seçili çizim ya da eldeki araç.
    pub fn raf(&self) -> Option<Tip> { match self.arac { Arac::Ciz(t) => Some(t), Arac::Tasi => self.secili.and_then(|i| self.l.get(i)).map(|i| i.tip), Arac::Silgi => None } }

    // ---------- çizim listesi ve geri alma
    pub fn adim(&mut self) { self.geri.push(self.l.clone()); if self.geri.len() > 100 { self.geri.remove(0); } self.ileri.clear(); self.itilen = None }
    pub fn geri_var(&self) -> bool { !self.geri.is_empty() }
    pub fn ileri_var(&self) -> bool { !self.ileri.is_empty() }
    pub fn geri_al(&mut self) { if let Some(e) = self.geri.pop() { self.ileri.push(std::mem::replace(&mut self.l, e)); self.secili = None } }
    /// Yazılmakta olan yazı önce biter: listedeki yeri, liste değişince geçersiz kalırdı.
    pub fn yinele(&mut self) { self.yazi_bitir(); if let Some(y) = self.ileri.pop() { self.geri.push(std::mem::replace(&mut self.l, y)); self.secili = None } }
    pub fn ekle(&mut self, i: Isaret) { if !i.bos() { self.adim(); self.l.push(Rc::new(i)) } }
    pub fn sil(&mut self, i: usize) { self.adim(); self.l.remove(i); self.secili = None }
    /// Noktadaki en üst çizim. Fosforlular altta durur, en son bakılır.
    pub fn uzerindeki(&self) -> Option<usize> {
        let (p, pay) = (self.nokta(), 4.0 * self.olcek());
        let bul = |f: bool| self.l.iter().rposition(|i| (i.tip == Tip::Fosfor) == f && i.degiyor(p, pay));
        bul(false).or_else(|| bul(true))
    }
    /// İmlecin bulunduğu pikselin ortası.
    pub fn nokta(&self) -> Vector2 { n(self.fare.0 as f32 + 0.5, self.fare.1 as f32 + 0.5) }
    /// Seçili çizimin (varsa) ya da aracın rengi / kalınlığı değişir.
    pub fn bicimle(&mut self, renk: Option<usize>, kalin: Option<usize>) {
        if let Some(i) = self.secili.filter(|i| *i < self.l.len() && self.arac == Arac::Tasi) {
            self.adim();
            let (o, e) = (self.olcek(), std::mem::take(&mut self.ekranlar));
            let m = Rc::make_mut(&mut self.l[i]);
            if let Some(r) = renk { m.renk = Renk::h(RENKLER[r].0) }
            if let Some(k) = kalin { m.kalin = m.tip.kalinlik(k) * o; m.mozaikle(&e) }
            self.ekranlar = e;
        }
        if let Some(r) = renk { *self.renk_no() = r; let y = Renk::h(RENKLER[r].0); if let Some(d) = &mut self.yazi { d.i.renk = y } }
        if let Some(k) = kalin { self.tercih.kalin = k; let o = self.olcek(); if let Some(d) = &mut self.yazi { d.i.kalin = Tip::Yazi.kalinlik(k) * o } }
        // düğmeye basınca klavye odağı ona geçti: yazı kaldığı yerden sürsün
        if let Some(d) = &mut self.yazi { d.odakla = true }
    }

    // ---------- yazı
    pub fn yazi_basla(&mut self, eski: Option<usize>) {
        let i = match eski { Some(k) => (*self.l[k]).clone(), None => { let k = Tip::Yazi.kalinlik(self.tercih.kalin) * self.olcek(); let (p, e) = (self.nokta(), self.ekranlar[self.ekran_no(self.fare)].yer); /* ekranın kenarında kutu dışarı taşmasın */ Isaret::yeni(Tip::Yazi, n(p.x.floor(), (p.y - k * SATIR / 2.0).min(e.alt() as f32 - k * SATIR).max(e.y as f32).floor()), Renk::h(RENKLER[self.tercih.renk].0), k) } };
        let satirlar: Vec<String> = i.yazi.split('\n').map(str::to_string).collect();
        self.secili = None;
        let mut d = Duzenle { s: 0, i, satirlar, eski, odakla: true, no: 0, imlec: None };
        d.satira(d.satirlar.len() - 1, usize::MAX);
        self.yazi = Some(d);
    }
    pub fn yazi_bitir(&mut self) {
        let Some(mut d) = self.yazi.take() else { return };
        d.i.yazi = d.satirlar.join("\n").trim_end().to_string();
        match d.eski {
            None => self.ekle(d.i),
            Some(i) if d.i.bos() => self.sil(i),
            Some(i) => if self.l[i].yazi != d.i.yazi || self.l[i].renk != d.i.renk || self.l[i].kalin != d.i.kalin { self.adim(); self.l[i] = Rc::new(d.i) },
        }
    }

    // ---------- fare
    /// Seçimin tutulan kenarı: köşe ve kenar boyunca `pay` piksel.
    pub fn kenar(&self) -> Option<(i32, i32)> {
        let (s, (x, y), pay) = (self.secim?, self.fare, (7.0 * self.olcek()) as i32);
        if x < s.x - pay || x > s.sag() + pay || y < s.y - pay || y > s.alt() + pay { return None }
        let yon = |v: i32, a: i32, b: i32| { let (u, w) = ((v - a).abs(), (v - b).abs()); if u.min(w) > pay { 0 } else if u < w { -1 } else { 1 } };
        Some((yon(x, s.x, s.sag()), yon(y, s.y, s.alt()))).filter(|k| *k != (0, 0))
    }
    pub fn basti(&mut self, cift: bool) -> Option<Cikis> {
        if self.yazi.is_some() { self.yazi_bitir(); return None }
        let Some(s) = self.secim else { self.islem = Islem::Alan { bas: self.fare, asildi: false, eski: None }; return None };
        if let Some(kenar) = self.kenar() { self.islem = Islem::Boyutla { kenar, bas: self.fare, alan: s }; return None }
        let icte = s.icinde(self.fare.0, self.fare.1);
        match self.arac {
            Arac::Tasi => {
                let u = self.uzerindeki().filter(|_| icte);
                if cift { match u { Some(i) if self.l[i].tip == Tip::Yazi => self.yazi_basla(Some(i)), None if icte => return Some(Cikis::Kopyala), _ => {} } return None }
                self.secili = u;
                self.islem = match u {
                    Some(i) => Islem::IsaretTasi { i, bas: self.nokta(), asil: self.l[i].clone(), oynadi: false },
                    None if icte => Islem::Tasi { bas: self.fare, alan: s },
                    None => Islem::Alan { bas: self.fare, asildi: false, eski: Some(s) },
                };
            }
            Arac::Silgi => { self.islem = Islem::Sil(false); self.sildir() }
            Arac::Ciz(_) if !icte => {}
            Arac::Ciz(Tip::Yazi) => self.yazi_basla(None),
            Arac::Ciz(t) => { let k = t.kalinlik(self.tercih.kalin) * self.olcek(); let r = Renk::h(RENKLER[*self.renk_no()].0); self.islem = Islem::Ciz(Isaret::yeni(t, self.nokta(), r, k)) }
        }
        None
    }
    fn sildir(&mut self) { while let Some(i) = self.uzerindeki() { if let Islem::Sil(v) = &mut self.islem { if !std::mem::replace(v, true) { self.adim() } } self.l.remove(i); } }
    pub fn kaydi(&mut self) {
        let (f, p, o, shift, masa) = (self.fare, self.nokta(), self.olcek(), self.shift, self.masa());
        let mut is = std::mem::replace(&mut self.islem, Islem::Yok);
        match &mut is {
            Islem::Yok => {}
            Islem::Alan { bas, asildi, .. } => {
                let esik = (4.0 * o) as i32;
                *asildi |= (f.0 - bas.0).abs() >= esik || (f.1 - bas.1).abs() >= esik;
                if *asildi {
                    let (mut dx, mut dy) = (f.0 - bas.0, f.1 - bas.1);
                    if shift { let k = dx.abs().max(dy.abs()); (dx, dy) = (if dx < 0 { -k } else { k }, if dy < 0 { -k } else { k }) }
                    // iki uçtaki piksel de seçime girer
                    let r = Px::koseler(*bas, (bas.0 + dx, bas.1 + dy));
                    self.secim = Some(px(r.x, r.y, r.w + 1, r.h + 1).kesisim(&masa));
                }
            }
            Islem::Tasi { bas, alan } => self.secim = Some(px(alan.x + f.0 - bas.0, alan.y + f.1 - bas.1, alan.w, alan.h).icine_al(&masa)),
            Islem::Boyutla { kenar, bas, alan } => self.secim = Some(boyutla(*alan, *kenar, (f.0 - bas.0, f.1 - bas.1)).kesisim(&masa)),
            Islem::Ciz(i) => match i.tip {
                Tip::Kalem | Tip::Fosfor => { let s = i.n[i.n.len() - 1]; if (s.x - p.x).abs() + (s.y - p.y).abs() >= 1.5 * o { if shift { i.n.truncate(1); i.n.push(kisitla(Tip::Cizgi, i.n[0], p)) } else { i.n.push(p) } } }
                _ => { i.n.truncate(1); let b = if shift { kisitla(i.tip, i.n[0], p) } else { p }; i.n.push(b); i.mozaikle(&self.ekranlar) }
            },
            Islem::IsaretTasi { i, bas, asil, oynadi } => {
                let (dx, dy) = (p.x - bas.x, p.y - bas.y);
                if !*oynadi && dx.abs() + dy.abs() >= 3.0 * o { *oynadi = true; self.adim() }
                if *oynadi { let mut y = (**asil).clone(); y.kaydir(dx, dy); if let Some(x) = self.l.get_mut(*i) { *x = Rc::new(y) } }
            }
            Islem::Sil(_) => { self.islem = is; self.sildir(); return }
        }
        self.islem = is;
    }
    pub fn birakti(&mut self) {
        match std::mem::replace(&mut self.islem, Islem::Yok) {
            Islem::Alan { asildi: false, eski, .. } => if eski.is_none() { self.secim = Some(self.hedef()) },
            Islem::Alan { eski, .. } => if self.secim.is_none_or(|s| s.w < EN_AZ || s.h < EN_AZ) { self.secim = eski },
            Islem::Ciz(i) => self.ekle(i),
            Islem::IsaretTasi { i, oynadi: true, .. } if self.l.get(i).is_some_and(|m| m.tip == Tip::Mozaik) => { let mut m = (*self.l[i]).clone(); m.mozaikle(&self.ekranlar); self.l[i] = Rc::new(m) }
            _ => {}
        }
    }
    /// Ok tuşları: seçili çizimi ya da seçimi kaydırır; `boyut` sağ alt köşeyi oynatır.
    pub fn oynat(&mut self, dx: i32, dy: i32, boyut: bool) {
        let m = self.masa();
        if let (Some(i), false) = (self.secili, boyut) { if !self.itilen.as_ref().is_some_and(|x| Rc::ptr_eq(x, &self.l[i])) { self.adim() } let mut y = (*self.l[i]).clone(); y.kaydir(dx as f32, dy as f32); y.mozaikle(&self.ekranlar); self.l[i] = Rc::new(y); self.itilen = Some(self.l[i].clone()) }
        else if let Some(s) = self.secim { self.secim = Some(if boyut { px(s.x, s.y, (s.w + dx).max(EN_AZ), (s.h + dy).max(EN_AZ)).kesisim(&m) } else { px(s.x + dx, s.y + dy, s.w, s.h).icine_al(&m) }) }
    }
    /// Sağ tık: bir adım geri. Geri gidecek yer yoksa true (kapat).
    pub fn vazgec(&mut self) -> bool {
        if let Islem::Alan { eski, .. } = &self.islem { let e = *eski; self.secim = e; self.islem = Islem::Yok; return false }
        if !matches!(std::mem::replace(&mut self.islem, Islem::Yok), Islem::Yok) { return false }
        if self.yazi.is_some() { self.yazi_bitir(); return false }
        if self.secili.take().is_some() { return false }
        if self.arac != Arac::Tasi { self.arac = Arac::Tasi; return false }
        self.secim.take().is_none()
    }
}
/// Tutulan kenarı `d` kadar oynatır; karşı kenarı geçince seçim ters döner, en az boyutun altına inmez.
fn boyutla(a: Px, k: (i32, i32), d: (i32, i32)) -> Px {
    let eks = |bas: i32, son: i32, k: i32, d: i32| {
        let (b, s) = match k { -1 => (bas + d, son), 1 => (bas, son + d), _ => (bas, son) };
        let (b, s) = (b.min(s), b.max(s));
        if k != 0 && s - b < EN_AZ { if k < 0 { (s - EN_AZ, s) } else { (b, b + EN_AZ) } } else { (b, s) }
    };
    let ((x0, x1), (y0, y1)) = (eks(a.x, a.sag(), k.0, d.0), eks(a.y, a.alt(), k.1, d.1));
    px(x0, y0, x1 - x0, y1 - y0)
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    pub fn duz(yer: Px, olcek: f32) -> Ekran { Ekran { yer, olcek, resim: Goruntu::bellekten(yer.w, yer.h, vec![128; (yer.w * yer.h * 4) as usize]) } }
    fn iki() -> Oturum { Oturum::yeni(vec![duz(px(0, 0, 400, 300), 1.0), duz(px(-200, -50, 200, 200), 1.5)], vec![px(50, 50, 100, 80), px(-300, 0, 200, 60)], Tercih::default(), (0, 0)) }
    fn git(o: &mut Oturum, a: (i32, i32), b: (i32, i32)) { o.fare = a; o.basti(false); o.fare = b; o.kaydi(); o.birakti() }
    #[test] fn secim() {
        let mut o = iki();
        assert_eq!(o.masa(), px(-200, -50, 600, 350));
        o.fare = (60, 60); assert_eq!(o.hedef(), px(50, 50, 100, 80));
        o.fare = (-150, 10); assert_eq!(o.hedef(), px(-200, 0, 100, 60), "pencerenin ekran dışı parçası sayılmaz");
        o.fare = (300, 200); assert_eq!(o.hedef(), px(0, 0, 400, 300));
        git(&mut o, (60, 60), (61, 60)); assert_eq!(o.secim, Some(px(50, 50, 100, 80)), "tık pencereyi seçer");
        o.secim = None; git(&mut o, (10, 10), (15, 40)); assert_eq!(o.secim, None, "çok dar alan atılır");
        git(&mut o, (100, 100), (-60, 20)); assert_eq!(o.secim, Some(px(-60, 20, 161, 81)), "alan iki ekrana yayılır");
        git(&mut o, (0, 50), (-1000, 50)); assert_eq!(o.secim, Some(px(-200, 20, 161, 81)), "taşınan seçim masadan çıkmaz");
        git(&mut o, (-39, 60), (-300, 60)); assert_eq!(o.secim.unwrap().w, EN_AZ.max(0).min(o.secim.unwrap().w));
        o.secim = Some(px(10, 10, 100, 100)); git(&mut o, (110, 110), (150, 130)); assert_eq!(o.secim, Some(px(10, 10, 140, 120)));
        o.shift = true; o.secim = None; git(&mut o, (10, 10), (40, 90)); assert_eq!(o.secim, Some(px(10, 10, 81, 81)));
    }
    #[test] fn ters_donme() { assert_eq!(boyutla(px(10, 10, 50, 50), (1, 0), (-70, 0)), px(-10, 10, 20, 50)); assert_eq!(boyutla(px(10, 10, 50, 50), (-1, -1), (48, 0)), px(52, 10, 8, 50)); }
    #[test] fn geri_yinele_silgi() {
        let mut o = iki(); o.secim = Some(px(0, 0, 300, 250));
        o.arac = Arac::Ciz(Tip::Kutu); git(&mut o, (20, 20), (100, 80)); o.arac = Arac::Ciz(Tip::Ok); git(&mut o, (30, 200), (200, 200));
        assert_eq!(o.l.len(), 2); o.geri_al(); assert_eq!(o.l.len(), 1); o.yinele(); assert_eq!(o.l.len(), 2);
        o.arac = Arac::Silgi; git(&mut o, (20, 50), (20, 50)); assert_eq!(o.l.len(), 1); o.geri_al(); assert_eq!(o.l.len(), 2, "silinen geri gelir");
        o.arac = Arac::Tasi; git(&mut o, (100, 200), (110, 180)); assert_eq!((o.l[1].n[0].x, o.l[1].n[0].y), (40.5, 180.5)); assert_eq!(o.secili, Some(1));
        o.bicimle(Some(2), Some(3)); assert_eq!((o.l[1].renk, o.l[1].kalin), (Renk::h(0x34C759), 8.0)); o.geri_al(); assert_eq!(o.l[1].kalin, 3.0);
        // basılı tutulan ok tuşu tek adımdır: tekrarlar önceki çizimleri geri alma listesinden düşürmesin
        o.secili = Some(1); let (g, n0) = (o.geri.len(), o.l[1].n[0]); for _ in 0..150 { o.oynat(1, 0, false) } assert_eq!((o.geri.len(), o.l[1].n[0].x), (g + 1, n0.x + 150.0));
        o.geri_al(); assert_eq!(o.l[1].n[0], n0); o.secili = Some(1); o.oynat(1, 0, false); o.ekle({ let mut k = Isaret::yeni(Tip::Kutu, n(1.0, 1.0), Renk::BEYAZ, 3.0); k.n.push(n(50.0, 50.0)); k }); o.oynat(1, 0, false); o.geri_al(); assert_eq!((o.l.len(), o.l[1].n[0].x), (3, n0.x + 1.0), "araya giren çizimden sonra yeni adım");
        for _ in 0..150 { o.adim() } assert!(o.geri.len() <= 100);
    }
    #[test] fn adim_adim_vazgec() {
        let mut o = iki(); o.secim = Some(px(0, 0, 200, 200)); o.arac = Arac::Ciz(Tip::Kalem);
        assert!(!o.vazgec()); assert_eq!(o.arac, Arac::Tasi); assert!(!o.vazgec()); assert!(o.secim.is_none()); assert!(o.vazgec());
    }
    /// Silinip geri alınan yazı düzenlenirken "Yinele": liste kısalır, yazının dizini boşa düşer.
    #[test] fn yazi_duzenlerken_yinele() {
        let mut o = iki(); o.secim = Some(px(0, 0, 300, 250));
        let mut y = Isaret::yeni(Tip::Yazi, n(20.0, 20.0), Renk::BEYAZ, 14.0); y.yazi = "a".into(); o.ekle(y);
        o.sil(0); o.geri_al(); assert_eq!(o.l.len(), 1);
        o.yazi_basla(Some(0)); o.yinele(); o.yazi_bitir();
        assert!(o.yazi.is_none() && o.l.is_empty());
        // düzenlenen yazı değiştiyse yinelenecek gelecek kalmaz: yazı korunur
        o.geri_al(); o.yazi_basla(Some(0)); o.yazi.as_mut().unwrap().satirlar[0] = "b".into(); o.yinele(); assert_eq!(o.l[0].yazi, "b");
    }
    #[test] fn tercih_dosyasi() {
        assert_eq!(Tercih::coz("alan=-2147483648,-2147483648,100,100"), Tercih::default());
        let t = Tercih { alan: Some(px(-100, 20, 640, 480)), renk: 3, fosfor: 2, kalin: 0 };
        assert_eq!(Tercih::coz(&t.yaz()), t);
        assert_eq!(Tercih::coz("alan=1,2,3\nrenk=99\nkalin=x\n\u{0}bozuk"), Tercih::default());
        assert_eq!(Tercih::coz("alan=0,0,2147483647,2147483647"), Tercih::default());
        let mut o = iki(); o.tercih.alan = Some(px(5000, 0, 100, 100)); assert_eq!(o.son_alan(), None, "artık olmayan ekrandaki alan sunulmaz");
    }
}
