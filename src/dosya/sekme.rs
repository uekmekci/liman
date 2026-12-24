//! Bir sekmenin (ya da ikinci bölmenin) durumu: yer, geçmiş, liste, seçim, sıralama, süzme.
use super::{bicim::Aranan, depo::Iptal, izle::Izleyici, tara::*, yol};
use std::{collections::HashMap, sync::{Arc, atomic::AtomicU32}};

/// Seçili satırların numaraları (bit kümesi): yüz bin satır 12 KB.
#[derive(Default, Clone)]
pub struct Secim { b: Vec<u64>, adet: usize }
impl Secim {
    pub fn var(&self, no: u32) -> bool { self.b.get(no as usize / 64).is_some_and(|x| x >> (no % 64) & 1 == 1) }
    pub fn koy(&mut self, no: u32, v: bool) {
        if self.var(no) == v { return }
        let i = no as usize / 64;
        if i >= self.b.len() { self.b.resize(i + 1, 0) }
        self.b[i] ^= 1 << (no % 64);
        if v { self.adet += 1 } else { self.adet -= 1 }
    }
    pub fn adet(&self) -> usize { self.adet }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nasil { Yeni, Geri, Ileri, Yenile, /** sekmenin ilk açılışı */ Ilk }
pub struct Yukleme { pub hedef: String, pub nasil: Nasil, pub bas: f64, pub izleyici: Option<(IzNo, Izleyici)>, /** okuma sürerken değişenler */ pub bekleyen: Vec<Degisim> }
/// İzleyicinin numarası: eski izleyicinin geç gelen haberi yeni klasöre işlenmesin.
pub type IzNo = (u64, u64);
#[derive(Clone, Debug, Default)]
pub struct AramaDurum { pub metin: String, pub icerik: bool, pub bitti: bool, pub kesildi: bool }
/// Satır içi yeniden adlandırma.
pub struct Adlandirma { pub no: u32, pub metin: String }

pub struct Yer {
    pub no: u64,
    pub yol: String, pub geri: Vec<String>, pub ileri: Vec<String>,
    /// Klasörün tamamı (ada göre) ve ekrandaki hâli.
    pub hepsi: Liste, pub gor: Liste,
    pub secim: Secim, /** seçili (adet, bayt) */ pub ozet: (usize, u64),
    pub odak: Option<usize>, pub capa: Option<usize>,
    pub sira: Sira, pub suz: String,
    pub yukleme: Option<Yukleme>, pub hazir: bool, pub hata: Option<String>, pub son_okuma: f64,
    pub bilet: u64, pub surum: u64, pub iptal: Iptal, pub isleniyor: bool, pub bekleyen: Vec<Degisim>,
    pub arama: Option<AramaDurum>,
    pub izleyici: Option<(IzNo, Izleyici)>,
    pub bos_alan: Option<u64>,
    /// Elle hesaplatılan klasör boyutları ve içerik aramasında bulunan satırlar (numaraya göre).
    pub boyutlar: HashMap<u32, u64>, pub alinti: HashMap<u32, Option<String>>,
    pub adlanan: Option<Adlandirma>,
    /// Okuma bitince seçilecek yollar; `true`: ilki için ad kutusu da açılır.
    pub sec_sonra: Option<(Vec<String>, bool)>,
    pub kay: f32, /** kaydırma konumu bir sonraki karede uygulansın */ pub kay_kur: bool, /** odaktaki satır görünür yapılsın */ pub getir: bool,
    /// Son çizimdeki sütun ve sayfa (satır) sayısı: ok tuşları için.
    pub duzen: (usize, usize),
    pub sonraki_no: Arc<AtomicU32>,
}
impl Drop for Yer { fn drop(&mut self) { self.iptal.et() } }

impl Yer {
    pub fn yeni(no: u64, yol: String) -> Yer {
        Yer { no, yol, geri: vec![], ileri: vec![], hepsi: Default::default(), gor: Default::default(), secim: Default::default(), ozet: (0, 0), odak: None, capa: None, sira: Default::default(), suz: String::new(), yukleme: None, hazir: false, hata: None, son_okuma: 0.0, bilet: 0, surum: 0, iptal: Default::default(), isleniyor: false, bekleyen: vec![], arama: None, izleyici: None, bos_alan: None, boyutlar: Default::default(), alinti: Default::default(), adlanan: None, sec_sonra: None, kay: 0.0, kay_kur: true, getir: false, duzen: (1, 1), sonraki_no: Default::default() }
    }
    /// Gösterilen yer: ilk klasörü henüz açılmayan sekme, açılmakta olanın adını taşır.
    pub fn hedef(&self) -> &str { match &self.yukleme { Some(y) if !self.hazir => &y.hedef, _ => &self.yol } }
    pub fn aranan(&self) -> Aranan { if self.arama.is_some() { Aranan::default() } else { Aranan::yeni(&self.suz) } }
    pub fn secili(&self, i: usize) -> bool { self.gor.get(i).is_some_and(|s| self.secim.var(s.no)) }
    pub fn secililer(&self) -> Vec<Arc<Satir>> { if self.secim.adet() == 0 { vec![] } else { self.gor.iter().filter(|s| self.secim.var(s.no)).cloned().collect() } }
    /// Seçili olan tek satır.
    pub fn tek(&self) -> Option<&Arc<Satir>> { if self.secim.adet() != 1 { return None } self.odak.filter(|i| self.secili(*i)).and_then(|i| self.gor.get(i)).or_else(|| self.gor.iter().find(|s| self.secim.var(s.no))) }
    pub fn secili_yollar(&self) -> Vec<String> { self.secililer().iter().map(|s| s.tam(&self.yol)).collect() }
    pub fn boyutu(&self, s: &Satir) -> Option<u64> { if s.klasor { self.boyutlar.get(&s.no).copied() } else { Some(s.boyut) } }
    /// İçinde dosya işlemi yapılabilir mi.
    pub fn yazilir(&self) -> bool { self.hazir && !yol::liste(&self.yol) && self.arama.is_none() }

    /// Yeni listeyi yerine koyar; odak ve seçim aynı satırlarda kalır, görünmeyen satır seçili kalmaz.
    pub fn kur(&mut self, hepsi: Liste, gor: Vec<Arc<Satir>>) {
        let bul = |i: Option<usize>, eski: &Liste| i.and_then(|i| eski.get(i)).map(|s| s.no);
        let (o, c) = (bul(self.odak, &self.gor), bul(self.capa, &self.gor));
        let eski_sira = self.odak;
        let yer = |no: Option<u32>| no.and_then(|n| gor.iter().position(|s| s.no == n));
        (self.odak, self.capa) = (yer(o), yer(c));
        // odaktaki satır silindiyse yerine geleni odakla
        if self.odak.is_none() && o.is_some() && !gor.is_empty() { self.odak = eski_sira.map(|i| i.min(gor.len() - 1)) }
        if self.secim.adet() > 0 { let mut s = Secim::default(); for x in &gor { if self.secim.var(x.no) { s.koy(x.no, true) } } self.secim = s; }
        let at = (std::mem::replace(&mut self.hepsi, hepsi), std::mem::replace(&mut self.gor, Arc::new(gor)));
        if at.0.len() > 20_000 { crate::cekirdek::is(move || drop(at)) }
        self.surum += 1;
        self.ozetle();
    }
    pub fn ozetle(&mut self) { self.ozet = if self.secim.adet() == 0 { (0, 0) } else { self.gor.iter().filter(|s| self.secim.var(s.no)).fold((0, 0), |(n, b), s| (n + 1, b + self.boyutu(s).unwrap_or(0))) } }

    pub fn birak(&mut self) { self.secim = Secim::default(); self.ozet = (0, 0) }
    pub fn yalniz(&mut self, i: usize) { self.birak(); if let Some(s) = self.gor.get(i) { self.secim.koy(s.no, true); (self.odak, self.capa) = (Some(i), Some(i)); self.ozetle() } }
    /// Fare ya da klavyeyle `i`ye gelindi. ctrl: tek tek ekle / çıkar, shift: çapadan buraya.
    pub fn sec(&mut self, i: usize, ctrl: bool, shift: bool) {
        let Some(s) = self.gor.get(i).cloned() else { return };
        if shift {
            let c = self.capa.unwrap_or(i).min(self.gor.len() - 1);
            if !ctrl { self.secim = Secim::default() }
            for x in &self.gor[c.min(i)..=c.max(i)] { self.secim.koy(x.no, true) }
            (self.odak, self.capa) = (Some(i), Some(c));
        } else if ctrl { self.secim.koy(s.no, !self.secim.var(s.no)); (self.odak, self.capa) = (Some(i), Some(i)) }
        else { return self.yalniz(i) }
        self.ozetle()
    }
    pub fn hepsini_sec(&mut self) { for s in self.gor.iter() { self.secim.koy(s.no, true) } self.ozetle() }
    pub fn ters_sec(&mut self) { for s in self.gor.iter() { self.secim.koy(s.no, !self.secim.var(s.no)) } self.ozetle() }
    /// Yolları seçer, ilkini odaklar. Bulunan var mı.
    pub fn yollari_sec(&mut self, l: &[String]) -> bool {
        let ara: std::collections::HashSet<String> = l.iter().map(|y| y.trim_end_matches(['\\', '/']).to_lowercase()).collect();
        let v: Vec<usize> = (0..self.gor.len()).filter(|i| ara.contains(&self.gor[*i].tam(&self.yol).trim_end_matches(['\\', '/']).to_lowercase())).collect();
        let Some(ilk) = v.first().copied() else { return false };
        self.birak();
        for i in &v { self.secim.koy(self.gor[*i].no, true) }
        (self.odak, self.capa, self.getir) = (Some(ilk), Some(ilk), true);
        self.ozetle();
        true
    }
    /// Yazarak bulma: `m` ile başlayan sıradaki satır (`ileri`: şimdikinden sonrakiyle başla).
    pub fn yazarak_bul(&self, m: &str, ileri: bool) -> Option<usize> {
        let (a, n) = (Aranan::yeni(m), self.gor.len());
        let bas = self.odak.map_or(0, |i| i + ileri as usize);
        (0..n).map(|k| (bas + k) % n).find(|i| a.basinda(&self.gor[*i].ad))
    }
}
