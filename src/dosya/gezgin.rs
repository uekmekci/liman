//! Gezgin penceresi: sekmeler ve bölmeler, klasör açma, değişikliklerin listeye işlenmesi, süren işler, kalıcı durum. Çizim `ust`, `yan`, `liste`, `onizleme`, `soru` dosyalarında.
use super::{bicim, depo::*, durum::Durum, isler::{self, *}, izle::*, onizleme::Onizleme, sekme::*, simgeler::Simgeler, soru::Soru, tara::{self, *}, yerler::{self, Yerler}, yol};
use crate::cekirdek::*;
use std::{collections::VecDeque, sync::Arc};

pub fn liste_id(sag: bool) -> u64 { kimlik(("liste", sag)) }
/// Bir işin sonunda yapılacak.
pub type Sonra = Box<dyn FnOnce(&mut Gezgin, &Pencere, &Sonuc)>;
pub struct Suren { no: u64, pub durum: Ilerleme, pub iptal: Iptal, sonra: Option<Sonra>, tazele: bool, /** önizlemenin bu sürede açmayacağı ses / video yolları */ pub tutulan: Vec<String> }
pub struct Bildirim { pub yazi: String, pub son: f64, pub hata: bool, /** yanında "Geri al" düğmesi */ pub geri: bool }
/// Adres kutusu açıkken: yazılan, öneriler ve seçili öneri.
#[derive(Default)]
pub struct Adres { pub metin: String, pub oneriler: Vec<String>, pub secili: Option<usize>, pub bilet: u64, /** süren öneri taraması */ pub iptal: Iptal }
pub type OdakIstek = Box<dyn Fn(&mut Girdi)>;
/// Boş yerden çekilen seçim çerçevesi (içerik koordinatında).
pub struct Kement { pub sag: bool, pub bas: (f32, f32), pub onceki: Secim }
#[derive(Clone, Debug, PartialEq)]
pub enum Hedef { Klasor(String), Sekme(usize), Sik }

pub struct Gezgin {
    pub sekmeler: Vec<Yer>, pub aktif: usize,
    /// İkinci bölmenin durumu kapatılınca da saklanır.
    pub ikinci: Option<Yer>, pub cift: bool, pub sagda: bool,
    pub kapananlar: Vec<String>,
    pub yerler: Yerler, pub simgeler: Simgeler, pub oniz: Onizleme,
    pub karo: bool, pub oniz_acik: bool, pub yan_acik: bool, pub gizli: bool, pub icerik: bool,
    pub adres: Option<Adres>, pub isler: Vec<Suren>, pub bildirim: Option<Bildirim>, pub sorular: VecDeque<Soru>,
    pub sutunlar: Vec<(Sutun, f32)>, pub oniz_en: f32,
    pub yazma: (String, f64), pub ekler: (bool, bool),
    pub kement: Option<Kement>, pub sekme_surukle: Option<(usize, f32)>, pub surukleniyor: bool,
    /// Bırakılabilecek yerler (son kareden) ve sürüklenenin üstünde durduğu.
    pub hedefler: Vec<(Kutu, Hedef, u64)>, pub ustunde: Option<(u64, f64)>,
    /// Odaktaki satırın yeri: menü tuşu orada açar.
    pub odak_kutu: Kutu,
    pub soru_no: u64, pub baslik: String,
    /// Silinmekte olan yollar: ikinci Del aynı öğeleri yeniden silmeye kalkmasın.
    pub silinen: std::collections::HashSet<String>,
    /// "Durdur ve kapat" dendi: işler bitince kapanır.
    pub kapaniyor: bool, /** kapanma ya da vazgeçme sırası: eskiyen zamanlayıcı süreci bitirmesin */ pub cikis: u32,
    pub odak_istek: Vec<OdakIstek>,
    sayac: u64, olcu: (f32, f32), kayit: usize, sakla: Option<Durum>,
}

impl Gezgin {
    /// `acilan`: dışarıdan verilen klasör; yoksa son oturum.
    pub fn olustur(d: Durum, sik: Vec<String>, acilan: Option<String>) -> Gezgin {
        let mut g = Gezgin { sekmeler: vec![], aktif: 0, ikinci: None, cift: false, sagda: false, kapananlar: vec![], yerler: Yerler { sik, ..Default::default() }, simgeler: Default::default(), oniz: Default::default(), karo: d.karo, oniz_acik: d.onizleme, yan_acik: d.yan, gizli: false, icerik: false, adres: None, isler: vec![], bildirim: None, sorular: Default::default(), sutunlar: d.sutunlar.clone(), oniz_en: d.oniz_en, yazma: Default::default(), ekler: (false, false), kement: None, sekme_surukle: None, surukleniyor: false, hedefler: vec![], ustunde: None, odak_kutu: Kutu::default(), soru_no: 0, baslik: String::new(), silinen: Default::default(), kapaniyor: false, cikis: 0, odak_istek: vec![], sayac: 0, olcu: (d.en, d.boy), kayit: 0, sakla: None };
        match acilan {
            Some(y) => { g.sekme_ekle(y); g.sakla = Some(d) }
            None => {
                let l = if d.sekmeler.is_empty() { vec![yerler::ev()] } else { d.sekmeler };
                for y in l { g.sekme_ekle(y) }
                g.aktif = d.secili.min(g.sekmeler.len() - 1);
                if let Some(y) = d.ikinci { g.ikinci = Some(g.yer_yap(y)); g.cift = true }
            }
        }
        g
    }
    fn no(&mut self) -> u64 { self.sayac += 1; self.sayac }
    fn yer_yap(&mut self, y: String) -> Yer { let n = self.no(); let mut s = Yer::yeni(n, y); s.sira = self.sekmeler.get(self.aktif).map_or(Default::default(), |a| a.sira); s }
    fn sekme_ekle(&mut self, y: String) { let y = self.yer_yap(y); self.sekmeler.push(y) }
    /// Pencere hazır: görünen klasörleri açar (ilk kare çizildikten sonra).
    pub fn basla(&mut self, p: &Pencere) {
        self.yerleri_yenile(p);
        self.gorunenleri_ac(p);
        self.odakla(p, |g| g.odakla(liste_id(false)));
        p.yenile();
    }
    /// Klavye odağını değiştirir. Çizim sırasında girdi durumu meşguldür: istek bir sonraki karenin başında uygulanır.
    pub fn odakla(&mut self, p: &Pencere, f: impl Fn(&mut Girdi) + 'static) { if p.girdi(|g| f(g)).is_none() { self.odak_istek.push(Box::new(f)); p.yenile() } }

    // ---------- bölmeler
    pub fn bolme(&self, sag: bool) -> &Yer { match &self.ikinci { Some(y) if sag => y, _ => &self.sekmeler[self.aktif] } }
    pub fn bolme_mut(&mut self, sag: bool) -> &mut Yer { match &mut self.ikinci { Some(y) if sag => y, _ => &mut self.sekmeler[self.aktif] } }
    pub fn yer(&self) -> &Yer { self.bolme(self.sagda) }
    pub fn yer_mut(&mut self) -> &mut Yer { self.bolme_mut(self.sagda) }
    pub fn bul(&mut self, no: u64) -> Option<&mut Yer> { self.sekmeler.iter_mut().chain(self.ikinci.as_mut()).find(|y| y.no == no) }
    /// Ekranda olan bölmeler.
    pub fn yerler_acik(&self) -> impl Iterator<Item = &Yer> { std::iter::once(&self.sekmeler[self.aktif]).chain(self.ikinci.as_ref().filter(|_| self.cift)) }
    fn gorunur_mu(&self, no: u64) -> bool { self.yerler_acik().any(|y| y.no == no) }
    pub fn bolme_sec(&mut self, sag: bool, p: &Pencere) { self.sagda = sag && self.cift; let s = self.sagda; self.odakla(p, move |g| g.odakla(liste_id(s))) }
    /// Görünür olup henüz okunmamış ya da arkadayken eskimiş olanları okur.
    fn gorunenleri_ac(&mut self, p: &Pencere) {
        let l: Vec<(u64, String, bool)> = self.yerler_acik().filter(|y| y.yukleme.is_none() && (!y.hazir && y.hata.is_none() || y.hazir && y.izleyici.is_none() && y.arama.is_none() && !yol::sanal(&y.yol))).map(|y| (y.no, y.yol.clone(), y.hazir)).collect();
        for (no, y, hazir) in l { self.yukle(no, y, if hazir { Nasil::Yenile } else { Nasil::Ilk }, p) }
    }

    // ---------- sekmeler
    pub fn sekme_ac(&mut self, y: String, p: &Pencere) { self.sekme_ekle(y); let i = self.sekmeler.len() - 1; self.sekme_sec(i, p); self.kaydet(p) }
    pub fn sekme_sec(&mut self, i: usize, p: &Pencere) {
        if i >= self.sekmeler.len() { return }
        if i != self.aktif { self.ad_bitir(false, true, p); let e = &mut self.sekmeler[self.aktif]; e.izleyici = None; e.kay_kur = true; e.adlanan = None; self.sekmeler[i].kay_kur = true; self.aktif = i; self.kement = None }
        self.adres = None;
        self.bolme_sec(false, p);
        self.gorunenleri_ac(p);
        p.yenile();
    }
    pub fn sekme_kapat(&mut self, i: usize, p: &Pencere) {
        if i >= self.sekmeler.len() { return }
        if self.sekmeler.len() == 1 { return self.kapanis(p) }
        let y = self.sekmeler.remove(i);
        if !yol::sanal(&y.yol) { self.simgeler.birak(&y.yol) }
        if self.kapananlar.len() >= 20 { self.kapananlar.remove(0); }
        self.kapananlar.push(y.hedef().to_string());
        if i < self.aktif { self.aktif -= 1 } else if i == self.aktif { self.aktif = self.aktif.min(self.sekmeler.len() - 1); self.sekmeler[self.aktif].kay_kur = true; self.gorunenleri_ac(p); self.bolme_sec(self.sagda, p) }
        self.kaydet(p);
        p.yenile();
    }
    pub fn sekme_geri_ac(&mut self, p: &Pencere) { if let Some(y) = self.kapananlar.pop() { self.sekme_ac(y, p) } }
    pub fn sekme_tasi(&mut self, i: usize, j: usize) {
        let no = self.sekmeler[self.aktif].no;
        let y = self.sekmeler.remove(i);
        self.sekmeler.insert(j, y);
        self.aktif = self.sekmeler.iter().position(|y| y.no == no).unwrap_or(0);
    }
    pub fn cift_degis(&mut self, p: &Pencere) {
        self.cift = !self.cift;
        if self.cift && self.ikinci.is_none() { let y = self.sekmeler[self.aktif].hedef().to_string(); self.ikinci = Some(self.yer_yap(y)) }
        if let Some(y) = &mut self.ikinci { y.kay_kur = true; if !self.cift { y.izleyici = None } }
        self.bolme_sec(self.cift, p);
        self.gorunenleri_ac(p);
        self.kaydet(p);
    }
    /// Dışarıdan (başka süreç, komut satırı) gelen yol.
    pub fn disaridan(&mut self, y: Option<String>, p: &Pencere) {
        if let Some(y) = y { self.sakla = None; self.sekme_ac(yol::coz(&y, &yerler::ev()), p) }
        // kapanmak üzere gizlenmiş pencere geri gelir: komutu biz aldık, başka süreç açılmayacak
        self.kapaniyor = false; self.cikis += 1;
        if !sinamada() && !p.gorunur() { p.goster() }
        p.one_getir();
    }

    // ---------- gezinme
    pub fn git(&mut self, y: String, p: &Pencere) { let no = self.yer().no; self.adres = None; self.yukle(no, y, Nasil::Yeni, p); let s = self.sagda; self.bolme_sec(s, p) }
    pub fn geri(&mut self, p: &Pencere) { if let Some(y) = self.yer().geri.last().cloned() { let no = self.yer().no; self.yukle(no, y, Nasil::Geri, p) } }
    pub fn ileri(&mut self, p: &Pencere) { if let Some(y) = self.yer().ileri.last().cloned() { let no = self.yer().no; self.yukle(no, y, Nasil::Ileri, p) } }
    pub fn yukari(&mut self, p: &Pencere) {
        if self.yer().arama.is_some() { return self.aramadan_cik(p) }
        let (y, no) = (self.yer().yol.clone(), self.yer().no);
        let u = yol::ust(&y);
        if u != y { self.yukle(no, u, Nasil::Yeni, p) }
    }
    /// Görünen her şeyi yeniden okur; seçim, kaydırma ve önizleme yerinde kalır.
    pub fn yenile(&mut self, p: &Pencere) {
        for (no, y) in self.yerler_acik().map(|y| (y.no, y.yol.clone())).collect::<Vec<_>>() { self.yukle(no, y, Nasil::Yenile, p) }
        self.yerleri_yenile(p);
    }
    pub fn yukle(&mut self, no: u64, hedef: String, nasil: Nasil, p: &Pencere) {
        let (gizli, posta) = (self.gizli, p.posta::<Gezgin>());
        let pencere = p.hwnd().0 as isize;
        let agda = self.ag_mi(&hedef, true);
        if let Some(e) = self.bul(no).map(|y| y.yol.clone()).filter(|e| !yol::sanal(e) && !yol::ayni(e, &hedef)) { self.simgeler.birak(&e) }
        let Some(y) = self.bul(no) else { return };
        y.iptal.et();
        y.bilet += 1;
        y.iptal = Iptal::default();
        y.adlanan = None;
        let (bilet, iptal, sira, sonraki) = (y.bilet, y.iptal.clone(), y.sira, y.sonraki_no.clone());
        let ayni = nasil == Nasil::Yenile && yol::ayni(&hedef, &y.yol);
        let nasil = if ayni { nasil } else if nasil == Nasil::Yenile { Nasil::Yeni } else { nasil };
        let iz = (no, bilet);
        // izleme okumadan önce başlar: arada değişen öğe kaçmaz
        let izleyici = (!yol::sanal(&hedef)).then(|| (iz, Izleyici::yeni(&hedef, gizli, move |h| posta.gonder(move |g, p| g.haber(iz, h, p)))));
        let izlenir = izleyici.as_ref().map(|i| i.1.hazir());
        y.yukleme = Some(Yukleme { hedef: hedef.clone(), nasil, bas: dongu::zaman(), izleyici, bekleyen: vec![] });
        p.yenile();
        if hedef == yol::PC { let s = self.pc_satirlari(); return self.geldi_hepsi(no, s, p) }
        if yol::sanal(&hedef) {
            let ayni = ayni && y.hazir && y.arama.is_none();
            let f = self.uzak_parcalar(no, ayni, p);
            return isler::uzak_listele(hedef, iptal, f);
        }
        let (eski, suz) = if ayni && y.arama.is_none() { (Some(y.hepsi.clone()), y.aranan()) } else { Default::default() };
        // yanıt vermeyen ağ yeri 12 sn sonra bırakılır; satırlar gelmeye başladıysa yavaş bağlantı kesilmez
        let canli = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if agda { let (c, h) = (canli.clone(), hedef.clone()); sonra(12_000, move || posta.gonder(move |g, p| g.sure_doldu(no, bilet, &h, c.load(std::sync::atomic::Ordering::Relaxed), p))); }
        is_yolda(std::path::Path::new(&hedef.clone()), move || {
            if let Some(h) = &izlenir { h.bekle_esz() }
            let dene = |l: &mut Liste, birikme: &mut Vec<Satir>| tara_esz(&hedef, gizli, &iptal, |s| {
                canli.store(true, std::sync::atomic::Ordering::Relaxed);
                if eski.is_some() { birikme.extend(s); return } // tazelemede eski liste, yenisi bitene kadar durur
                *l = Arc::new(tara::ekle(l.as_ref().clone(), birlestir(None, s, &sonraki)));
                let (h, g) = (l.clone(), duzenle(l, sira, &suz));
                posta.gonder(move |x, p| x.geldi(no, bilet, h, g, sira, false, p));
            });
            let (mut l, mut birikme) = (Liste::default(), Vec::new());
            let mut s = dene(&mut l, &mut birikme);
            canli.store(true, std::sync::atomic::Ordering::Relaxed); // yanıt geldi (hata da olsa): oturum penceresi açıkken süre dolmasın
            if let Err(k) = s { if hedef.starts_with(r"\\") && giris_ister(k) && !iptal.edildi() && nasil != Nasil::Yenile && isler::windows_oturumu_esz(&hedef, pencere) { s = dene(&mut l, &mut birikme) } }
            match s {
                Ok(()) => { let l = match &eski { Some(e) => Arc::new(birlestir(Some(e), birikme, &sonraki)), None => l }; let g = duzenle(&l, sira, &suz); posta.gonder(move |x, p| x.geldi(no, bilet, l, g, sira, true, p)) }
                Err(k) => { let _ = k; if !iptal.edildi() { posta.gonder(move |x, p| x.basarisiz(no, k, p)) } }
            }
        });
    }
    /// Okunan liste (tamamı ya da şimdiye kadarı) geldi.
    #[allow(clippy::too_many_arguments)]
    fn geldi(&mut self, no: u64, bilet: u64, hepsi: Liste, gor: Vec<Arc<Satir>>, sira: Sira, bitti: bool, p: &Pencere) {
        let Some(y) = self.bul(no) else { return };
        if y.bilet != bilet { return }
        let ilk = y.yukleme.as_ref().is_some_and(|u| u.nasil != Nasil::Yenile || !y.hazir || y.arama.is_some());
        let yeni_yer = y.yukleme.is_some() && ilk;
        if yeni_yer { self.yerles(no, p) }
        let Some(y) = self.bul(no) else { return };
        y.kur(hepsi, gor);
        if y.sira != sira || !y.suz.is_empty() { self.duzenle(no, p) }
        let Some(y) = self.bul(no) else { return };
        if bitti {
            if let Some(mut u) = y.yukleme.take() { if let Some(i) = u.izleyici.take() { y.izleyici = Some(i) } y.bekleyen.append(&mut u.bekleyen) }
            y.son_okuma = dongu::zaman();
            y.hata = None;
            let yer = y.yol.clone();
            if !y.bekleyen.is_empty() { // okuma sürerken değişenler: hangisi daha yeni bilinmez, bir kez daha bak
                let (mut d, posta, iz, yer, gizli) = (std::mem::take(&mut y.bekleyen), p.posta::<Gezgin>(), y.izleyici.as_ref().map(|i| i.0), yer.clone(), self.gizli);
                is_yolda(std::path::Path::new(&yer.clone()), move || { for x in &mut d { x.satir = tek_esz(&yer, &x.ad).filter(|s| gizli || s.oz & GIZLI == 0) } posta.gonder(move |g, p| if let Some(y) = g.bul(no) { if y.izleyici.as_ref().map(|i| i.0) == iz { y.bekleyen.splice(0..0, d); g.bekleyeni_isle(no, p) } }) });
            }
            self.secilecegi_sec(no, true, p);
            if !yol::sanal(&yer) { self.boslugu_oku(no, &yer, p) }
        }
    }
    pub fn geldi_hepsi(&mut self, no: u64, l: Vec<Satir>, p: &Pencere) {
        let Some(y) = self.bul(no) else { return };
        let h = Arc::new(birlestir(y.hazir.then_some(&y.hepsi), l, &y.sonraki_no));
        let (g, b, s) = (duzenle(&h, y.sira, &y.aranan()), y.bilet, y.sira);
        self.geldi(no, b, h, g, s, true, p)
    }
    /// Uzak yerin (FTP, ağ) listesini parça parça alır. On binlerce satır arayüzde kurulup sıralanmaz; tazelemede eski liste, yenisi bitene kadar durur.
    pub(super) fn uzak_parcalar(&mut self, no: u64, ayni: bool, p: &Pencere) -> Arc<dyn Fn(Parca) + Send + Sync> {
        let (gizli, posta) = (self.gizli, p.posta::<Gezgin>());
        let y = self.bul(no).unwrap();
        let (bilet, sira, suz, sonraki) = (y.bilet, y.sira, if ayni { y.aranan() } else { Default::default() }, y.sonraki_no.clone());
        let gelen = std::sync::Mutex::new((vec![], 0));
        let kurulan = Arc::new(std::sync::Mutex::new((if ayni { y.hepsi.clone() } else { Liste::default() }, 0)));
        Arc::new(move |c| {
            let mut g = kilit(&gelen);
            let bitti = match c {
                Parca::Ogeler(l) => { g.0.extend(l); if ayni { return } false }
                Parca::Bitti => true,
                Parca::Hata(m) => return posta.gonder(move |g, p| if g.bul(no).is_some_and(|y| y.bilet == bilet) { g.basarisiz_yazi(no, m, p) }),
            };
            g.1 += 1;
            let (l, n, suz, sonraki, kurulan) = (g.0.clone(), g.1, suz.clone(), sonraki.clone(), kurulan.clone());
            is(move || {
                let mut k = kilit(&kurulan);
                if n < k.1 { return } // sonraki parça önce kuruldu: bunu da içeriyor
                let l = Arc::new(birlestir(Some(&k.0), l.into_iter().map(Satir::from).filter(|s: &Satir| gizli || s.oz & GIZLI == 0).collect(), &sonraki));
                *k = (l.clone(), n);
                let d = duzenle(&l, sira, &suz);
                posta.gonder(move |g, p| g.geldi(no, bilet, l, d, sira, bitti, p));
            });
        })
    }
    /// Yeni klasörün ilk satırları geldi: sekme oraya geçti sayılır (geçmiş, süzme, seçim).
    fn yerles(&mut self, no: u64, p: &Pencere) {
        let yazi_kutusu = self.yer().no == no;
        let Some(y) = self.bul(no) else { return };
        let Some(u) = &mut y.yukleme else { return };
        let (hedef, nasil) = (u.hedef.clone(), u.nasil);
        y.izleyici = u.izleyici.take();
        y.bekleyen = std::mem::take(&mut u.bekleyen);
        u.nasil = Nasil::Yenile; // sonraki parçalar yeniden yerleştirmesin
        let eski = std::mem::replace(&mut y.yol, hedef.clone());
        if y.hazir && !yol::ayni(&eski, &hedef) {
            match nasil { Nasil::Geri => { y.geri.pop(); y.ileri.push(eski.clone()) } Nasil::Ileri => { y.ileri.pop(); y.geri.push(eski.clone()) } _ => { y.geri.push(eski.clone()); y.ileri.clear() } }
            // yukarı ya da geri gidince çıkılan klasör seçili gelsin
            if y.sec_sonra.is_none() { let z = yol::zincir(&eski); if let Some(i) = z.iter().position(|x| yol::ayni(x, &hedef)) { if let Some(c) = z.get(i + 1) { y.sec_sonra = Some((vec![c.clone()], false)) } } }
        } else if nasil == Nasil::Geri { y.geri.pop(); }
        let farkli = !y.hazir || !yol::ayni(&eski, &hedef);
        y.hazir = true;
        y.hata = None;
        y.suz.clear();
        y.arama = None;
        y.boyutlar.clear(); y.alinti.clear();
        if farkli { (y.hepsi, y.gor, y.odak, y.capa) = Default::default(); y.birak(); (y.kay, y.kay_kur, y.bos_alan) = (0.0, true, None) }
        // açılan paylaşımın bilgisayarı Ağ listesine girer (sunucu ve FTP listelerini işler kendisi ekler)
        if farkli && hedef.starts_with(r"\\") && !yol::sanal(&hedef) && !sinamada() { isler::ag_hatirla(hedef.clone()) }
        if yazi_kutusu { self.kement = None }
        self.kaydet(p);
    }
    /// `kesin`: liste tam; aranan yoksa artık bekleme.
    pub fn secilecegi_sec(&mut self, no: u64, kesin: bool, p: &Pencere) {
        let Some(y) = self.bul(no) else { return };
        let Some((l, ad)) = y.sec_sonra.take() else { return };
        if y.yollari_sec(&l) { if ad { self.adlandir(p) } } else if !kesin { y.sec_sonra = Some((l, ad)) } // izleyicinin haberi henüz gelmemiş olabilir
    }
    /// 12 sn doldu: ağ yerinden hiç yanıt gelmediyse okuma bırakılır.
    pub(super) fn sure_doldu(&mut self, no: u64, bilet: u64, hedef: &str, canli: bool, p: &Pencere) { if !canli && self.ag_mi(hedef, false) && self.bul(no).is_some_and(|y| y.bilet == bilet && y.yukleme.is_some()) { self.basarisiz(no, 1460, p) } }
    fn basarisiz(&mut self, no: u64, k: u32, p: &Pencere) {
        let Some((hedef, nasil)) = self.bul(no).and_then(|y| y.yukleme.as_ref().map(|u| (u.hedef.clone(), u.nasil))) else { return };
        if k == 267 { // adres bir dosya: klasörünü aç, onu seç
            if let Some(y) = self.bul(no) { y.sec_sonra = Some((vec![hedef.clone()], false)) }
            return self.yukle(no, yol::ust(&hedef), nasil, p);
        }
        let m = hata_yazi(k, &hedef);
        if nasil == Nasil::Yenile && matches!(k, 2 | 3) { self.yitti(no, p) }
        self.basarisiz_yazi(no, m, p)
    }
    fn basarisiz_yazi(&mut self, no: u64, m: String, p: &Pencere) {
        let gorunur = self.gorunur_mu(no);
        let Some(y) = self.bul(no) else { return };
        y.iptal.et();
        y.bilet += 1;
        let Some(u) = y.yukleme.take() else { return };
        y.sec_sonra = None;
        if y.hazir { if gorunur { self.bildir(m, true, p) } } else { y.yol = u.hedef; y.hata = Some(m) }
        p.yenile();
    }
    /// Açık klasör artık yok: var olan en yakın üst klasöre çık.
    fn yitti(&mut self, no: u64, p: &Pencere) {
        let Some(y) = self.bul(no) else { return };
        y.izleyici = None;
        let (yer, posta, bilet) = (y.yol.clone(), p.posta::<Gezgin>(), y.bilet);
        if self.ag_mi(&yer, true) { return }
        is(move || {
            let var = |y: &str| std::path::Path::new(y).is_dir();
            if var(&yer) { return posta.gonder(move |g, p| { if g.bul(no).is_some_and(|y| y.bilet == bilet && dongu::zaman() - y.son_okuma > 2.0) { g.yukle(no, yer, Nasil::Yenile, p) } }) }
            let u = yol::zincir(&yer).into_iter().rev().find(|y| *y == yol::PC || var(y)).unwrap_or_else(|| yol::PC.into());
            posta.gonder(move |g, p| if g.bul(no).is_some_and(|y| yol::ayni(&y.yol, &yer)) { g.yukle(no, u, Nasil::Yeni, p); g.bildir(format!("“{}” artık yok", yol::ad(&yer)), true, p) });
        });
    }

    // ---------- izleyiciden gelenler
    fn haber(&mut self, iz: (u64, u64), h: Haber, p: &Pencere) {
        let no = iz.0;
        // içeriği değişen dosyanın kendi simgesi ve küçük resmi eskidi: yardımcının belleği yola göre tutar
        if let (Haber::Degisti(d), Some(yer)) = (&h, self.bul(no).map(|y| y.yol.clone())) { for x in d.iter().filter(|x| x.satir.as_ref().is_some_and(|s| !s.klasor)) { let t = yol::birlestir(&yer, &x.ad); crate::sistem::konak::simge_unut(&t); self.simgeler.unut(&t) } }
        let Some(y) = self.bul(no) else { return };
        let yeni = y.yukleme.as_mut().filter(|u| u.izleyici.as_ref().is_some_and(|i| i.0 == iz));
        if yeni.is_none() && y.izleyici.as_ref().is_none_or(|i| i.0 != iz) { return }
        match h {
            Haber::Degisti(d) => { if let Some(u) = yeni { u.bekleyen.extend(d) } else { y.bekleyen.extend(d); self.bekleyeni_isle(no, p) } }
            // çok değişen klasör en çok saniyede bir baştan okunur
            Haber::BastanOku => {
                let (kalan, yer) = (1.0 - (dongu::zaman() - y.son_okuma), y.yol.clone());
                if y.yukleme.is_some() || y.adlanan.is_some() || kalan > 0.0 { let posta = p.posta::<Gezgin>(); sonra((kalan * 1000.0).max(250.0) as u32, move || posta.gonder(move |g, p| g.haber(iz, Haber::BastanOku, p))); }
                else if y.arama.is_none() { self.yukle(no, yer, Nasil::Yenile, p) }
            }
            _ if yeni.is_some() => {}
            Haber::Yitti => self.yitti(no, p),
            Haber::Cikariliyor(_gonderen) => {
                let s = yol::surucu(&y.yol).unwrap_or("").to_string();
                self.oniz.birak(&s);
                let l: Vec<u64> = self.sekmeler.iter().chain(self.ikinci.as_ref()).filter(|y| y.hazir && !s.is_empty() && yol::icinde(&y.yol, &s)).map(|y| y.no).collect();
                for no in l { self.yukle(no, yol::PC.into(), Nasil::Yeni, p) }
            }
        }
    }
    /// Biriken değişiklikleri listeye işler. Ad yazılırken ve okuma sürerken bekler: satırlar yazının altından kaymaz.
    pub fn bekleyeni_isle(&mut self, no: u64, p: &Pencere) {
        let posta = p.posta::<Gezgin>();
        let Some(y) = self.bul(no) else { return };
        if y.bekleyen.is_empty() || y.isleniyor || y.adlanan.is_some() || y.arama.is_some() || y.yukleme.as_ref().is_some_and(|u| u.nasil == Nasil::Yenile) { return }
        let (d, hepsi, sira, suz, sonraki, surum) = (std::mem::take(&mut y.bekleyen), y.hepsi.clone(), y.sira, y.aranan(), y.sonraki_no.clone(), y.surum);
        let cok = hepsi.len() > 3000;
        let yap = move || isle(&hepsi, d, &sonraki).map(|h| { let g = duzenle(&h, sira, &suz); (Arc::new(h), g) });
        let bitir = move |g: &mut Gezgin, p: &Pencere, s: Option<(Liste, Vec<Arc<Satir>>)>| {
            let Some(y) = g.bul(no) else { return };
            y.isleniyor = false;
            match s { Some(_) if y.surum != surum => { let yer = y.yol.clone(); if y.yukleme.is_none() { g.yukle(no, yer, Nasil::Yenile, p) } } Some((h, l)) => { y.kur(h, l); if y.sec_sonra.is_some() { g.secilecegi_sec(no, false, p) } p.yenile() } None => {} }
            g.bekleyeni_isle(no, p);
        };
        if !cok { let s = yap(); return bitir(self, p, s) }
        y.isleniyor = true;
        is(move || { let s = yap(); posta.gonder(move |g, p| bitir(g, p, s)) });
    }
    /// Süzme ya da sıralama değişti: ekrandaki listeyi yeniden kur (büyük listede arka planda).
    pub fn duzenle(&mut self, no: u64, p: &Pencere) {
        let posta = p.posta::<Gezgin>();
        let Some(y) = self.bul(no) else { return };
        let (h, s, a) = (y.hepsi.clone(), y.sira, y.aranan());
        if h.len() <= 3000 { let g = duzenle(&h, s, &a); return y.kur(h, g) }
        let surum = y.surum;
        is(move || { let g = duzenle(&h, s, &a); posta.gonder(move |x, p| if let Some(y) = x.bul(no) { if y.sira != s || y.aranan() != a { return } if y.surum == surum { y.kur(h, g) } else { x.duzenle(no, p) } }) });
    }
    pub fn sirala(&mut self, sag: bool, s: Sutun, p: &Pencere) { let y = self.bolme_mut(sag); y.sira = Sira { sutun: s, ters: y.sira.sutun == s && !y.sira.ters }; y.getir = y.secim.adet() == 1; let no = y.no; self.duzenle(no, p) }

    // ---------- arama
    pub fn suzuldu(&mut self, p: &Pencere) {
        let y = self.yer();
        if y.arama.is_some() { if y.suz.trim().is_empty() { self.aramadan_cik(p) } return }
        let no = y.no;
        self.yer_mut().kay = 0.0; self.yer_mut().kay_kur = true;
        self.duzenle(no, p)
    }
    pub fn ara(&mut self, p: &Pencere) {
        let (gizli, icerik, posta) = (self.gizli, self.icerik, p.posta::<Gezgin>());
        let y = self.yer();
        if y.suz.trim().is_empty() || !y.hazir { return }
        if yol::liste(&y.yol) || yol::ftp(&y.yol) { return self.bildir("Alt klasör araması yalnız yerel ve ağ klasörlerinde yapılır; burada yazdıkça süzebilirsin".into(), false, p) }
        let y = self.yer_mut();
        y.iptal.et();
        y.bilet += 1;
        y.iptal = Iptal::default();
        (y.yukleme, y.izleyici) = (None, None);
        let metin = y.suz.trim().to_string();
        y.arama = Some(AramaDurum { metin: metin.clone(), icerik, ..Default::default() });
        y.kur(Default::default(), vec![]);
        y.alinti.clear();
        (y.odak, y.kay, y.kay_kur) = (None, 0.0, true);
        let (no, bilet, kok, iptal) = (y.no, y.bilet, y.yol.clone(), y.iptal.clone());
        // arama kendi iş parçacıklarını açar: arayüzde değil
        is(move || isler::ara(kok, Arama { metin, icerik, gizli }, iptal, Arc::new(move |c| posta.gonder(move |g, p| g.bulundu(no, bilet, c, p)))));
    }
    fn bulundu(&mut self, no: u64, bilet: u64, c: Parca, p: &Pencere) {
        let Some(y) = self.bul(no) else { return };
        if y.bilet != bilet { return }
        let Some(a) = &mut y.arama else { return };
        match c {
            Parca::Ogeler(mut l) => {
                let yer = ARAMA_SINIRI.saturating_sub(y.hepsi.len());
                if l.len() >= yer { l.truncate(yer); (a.kesildi, a.bitti) = (true, true); y.iptal.et(); }
                let h = tara::ekle(y.hepsi.as_ref().clone(), birlestir(None, l.into_iter().map(Satir::from).collect(), &y.sonraki_no));
                let g = duzenle(&h, y.sira, &Default::default());
                y.kur(Arc::new(h), g);
            }
            Parca::Bitti => a.bitti = true,
            Parca::Hata(m) => { a.bitti = true; self.bildir(m, true, p) }
        }
    }
    pub fn aramadan_cik(&mut self, p: &Pencere) { let y = self.yer_mut(); y.suz.clear(); if y.arama.is_some() { let (no, k) = (y.no, y.yol.clone()); self.yukle(no, k, Nasil::Yenile, p) } else { let no = y.no; self.duzenle(no, p) } }

    // ---------- süren işler
    /// İşi başlatır; ilerlemesi ufuk çizgisinde ve durum satırında görünür. `sonra`, iş bitince çalışır.
    pub fn is_yap(&mut self, p: &Pencere, tazele: bool, baslat: impl FnOnce(Bildir) -> Iptal + 'static, sonra: impl FnOnce(&mut Gezgin, &Pencere, &Sonuc) + 'static) {
        let no = self.no();
        self.isler.push(Suren { no, durum: Ilerleme { oran: -1.0, ..Default::default() }, iptal: Iptal::default(), sonra: Some(Box::new(sonra)), tazele, tutulan: std::mem::take(&mut self.oniz.tutulan) });
        self.is_baslat(no, Box::new(baslat), 0, p);
        p.yenile();
    }
    /// Önizlemede çalan dosya kapanana kadar (en çok ~0,6 sn) bekler: kendi tuttuğumuz dosya silinemez, taşınamaz.
    fn is_baslat(&mut self, no: u64, baslat: Box<dyn FnOnce(Bildir) -> Iptal>, kez: u32, p: &Pencere) {
        if !self.oniz.serbest() && kez < 20 { let p = p.clone(); sonra(30, move || { p.ile::<Gezgin, _>(|g, p| g.is_baslat(no, baslat, kez + 1, p)); }); return }
        let posta = p.posta::<Gezgin>();
        let iptal = baslat(Arc::new(move |d| posta.gonder(move |g, p| g.is_durum(no, d, p))));
        if let Some(x) = self.isler.iter_mut().find(|x| x.no == no) { if x.iptal.edildi() { iptal.et() } x.iptal = iptal }
    }
    /// Bırakılan posta ekleri getiriliyor: bu işi biz başlatmadık, satırı ilk haberde açılır.
    pub fn getirilen(&mut self, d: IsDurum, p: &Pencere) {
        const NO: u64 = u64::MAX;
        if !self.isler.iter().any(|x| x.no == NO) { self.isler.push(Suren { no: NO, durum: Ilerleme { oran: -1.0, ..Default::default() }, iptal: Iptal::default(), sonra: None, tazele: true, tutulan: vec![] }) }
        self.is_durum(NO, d, p)
    }
    fn is_durum(&mut self, no: u64, d: IsDurum, p: &Pencere) {
        let Some(i) = self.isler.iter().position(|x| x.no == no) else { return };
        match d {
            IsDurum::Suruyor(d) => self.isler[i].durum = d,
            IsDurum::Bitti(s) => {
                let mut x = self.isler.remove(i);
                if !s.ileti.is_empty() {
                    let h = isler::son_hatalar();
                    if !s.tamam && s.ileti.contains('\n') { let (b, m) = s.ileti.split_once('\n').unwrap_or_default(); self.sor(Soru::bilgi(b, m), p) }
                    // birden çok öğe olmadı: hangileri ve neden, durum satırına sığmaz
                    else if let (false, [ilk, _, ..], false) = (s.tamam, &h[..], s.ileti.starts_with("Durduruldu")) { self.sor(Soru::bilgi(s.ileti.split_once(&format!(". {ilk}")).map_or(&*s.ileti, |x| x.0), &hata_listesi(&h)), p) }
                    else { self.bildir(s.ileti.clone(), !s.tamam, p); if s.tamam && x.tazele && isler::geri_adi().is_some() { if let Some(b) = &mut self.bildirim { b.geri = true } } }
                }
                if x.tazele {
                    if !s.yeni.is_empty() { let ad = false; for y in self.sekmeler.iter_mut().chain(self.ikinci.as_mut()) { if s.yeni.iter().any(|n| yol::ayni(&yol::ust(n), &y.yol)) { y.sec_sonra = Some((s.yeni.clone(), ad)) } } }
                    self.islemden_sonra(p);
                }
                if let Some(f) = x.sonra.take() { f(self, p, &s) }
                self.oniz.is_bitti(&x.tutulan);
                if self.kapaniyor && self.isler.is_empty() { self.kapanis(p) }
            }
        }
    }
    /// Kendi işimiz bitti: izlenmeyen yerleri okur, izlenenlerde haberi beklemeden tazeler.
    fn islemden_sonra(&mut self, p: &Pencere) {
        for (no, y) in self.yerler_acik().filter(|y| y.hazir && y.arama.is_none() && y.yukleme.is_none() && y.adlanan.is_none()).map(|y| (y.no, y.yol.clone())).collect::<Vec<_>>() { self.yukle(no, y, Nasil::Yenile, p) }
        self.yerleri_yenile(p);
    }
    pub fn bildir(&mut self, yazi: String, hata: bool, p: &Pencere) { self.bildirim = Some(Bildirim { yazi: yazi.trim().trim_end_matches('.').into(), son: dongu::zaman() + if hata { 12.0 } else { 8.0 }, hata, geri: false }); p.yenile() }
    pub fn sor(&mut self, s: Soru, p: &Pencere) { self.sorular.push_back(s); if self.sorular.len() == 1 { self.soru_odakla(p) } p.yenile() }

    // ---------- durum
    pub fn durum(&self) -> Durum {
        let mut d = Durum { en: self.olcu.0, boy: self.olcu.1, kapli: false, karo: self.karo, onizleme: self.oniz_acik, yan: self.yan_acik, ikinci: self.ikinci.as_ref().filter(|_| self.cift).map(|y| y.hedef().to_string()), sekmeler: self.sekmeler.iter().map(|y| y.hedef().to_string()).collect(), secili: self.aktif, oniz_en: self.oniz_en, sutunlar: self.sutunlar.clone() };
        // dışarıdan tek klasör için açılıp kapanan pencere, son oturumun sekmelerini silmesin
        if let Some(e) = self.sakla.as_ref().filter(|_| self.sekmeler.len() == 1) { (d.sekmeler, d.secili, d.ikinci) = (e.sekmeler.clone(), e.secili, e.ikinci.clone()) }
        d
    }
    /// Durulunca yazar.
    pub fn kaydet(&mut self, p: &Pencere) {
        if sinamada() { return }
        sonra_iptal(self.kayit);
        let posta = p.posta::<Gezgin>();
        self.kayit = sonra(2000, move || posta.gonder(|g, p| { let m = g.kayit_yazisi(p); is(move || { ayar::yaz("dosya.txt", &m); }) }));
    }
    fn kayit_yazisi(&self, p: &Pencere) -> String { Durum { kapli: p.kaplandi(), ..self.durum() }.yaz() }
    pub fn boyutlandi(&mut self, p: &Pencere) { if !p.kaplandi() && p.boyut().0 >= super::durum::EN_AZ.0 { self.olcu = p.boyut(); } self.kaydet(p) }
    /// Pencere kapanıyor: önce gizle, sonra yaz ve çık.
    pub fn kapanis(&mut self, p: &Pencere) {
        let suren = self.isler.len();
        if suren > 0 {
            const DUR: &str = "Durdur ve kapat";
            if self.kapaniyor || self.sorular.iter().any(|s| matches!(s, Soru::Onay { dugme, .. } if dugme == DUR)) { return }
            // işler durup yarım dosyalarını silene kadar süreç yaşar (en çok 5 sn): pencere hemen gizlenir
            let s = Soru::onay("İşlem sürüyor", &format!("{} Pencereyi kapatırsan yarıda kalır.", if suren == 1 { "Bir dosya işlemi henüz bitmedi.".into() } else { format!("{suren} dosya işlemi henüz bitmedi.") }), DUR, true, |g, p| {
                for i in &g.isler { i.iptal.et() }
                g.kapaniyor = true;
                g.sorular.clear(); // yanıt bekleyen iş "vazgeç" sayar
                g.cikis += 1; let n = g.cikis;
                if !sinamada() { p.gizle() }
                let posta = p.posta::<Gezgin>();
                sonra(5000, move || posta.gonder(move |g, p| if g.cikis == n { g.isler.clear(); g.kapanis(p) }));
            });
            self.sorular.push_front(s); self.soru_odakla(p); return p.yenile() // açık bir sorunun arkasında görünmez kalmasın
        }
        self.oniz.birak("");
        if sinamada() { return p.kapat() }
        let m = self.kayit_yazisi(p);
        p.gizle();
        self.cikis += 1;
        let (n, posta) = (self.cikis, p.posta::<Gezgin>());
        let cik = move || posta.gonder(move |g, _| if g.cikis == n { dongu::cik() });
        is_sonra(move || ayar::yaz("dosya.txt", &m), move |_| cik());
        sonra(1500, cik); // yazma takılırsa süreç asılı kalmasın
    }
    /// Oturum kapanıyor (Windows 5 sn tanır): süren işler durur ve yarım dosyalarını silene kadar beklenir; taşımada kaynak zaten yerindedir.
    pub fn hemen_yaz(&self, p: &Pencere) { for i in &self.isler { i.iptal.et() } if !sinamada() { ayar::yaz("dosya.txt", &self.kayit_yazisi(p)); } isler::bitsin_esz(std::time::Duration::from_millis(3500)); }
    /// Pencereye dönüldü: izlenemeyen ağ klasörü eskimiş olabilir.
    pub fn one_geldi(&mut self, p: &Pencere) {
        let l: Vec<(u64, String)> = self.yerler_acik().filter(|y| y.hazir && y.yukleme.is_none() && y.arama.is_none() && y.adlanan.is_none() && y.hepsi.len() <= 10_000 && dongu::zaman() - y.son_okuma > 5.0 && !yol::sanal(&y.yol) && self.ag_mi(&y.yol, false)).map(|y| (y.no, y.yol.clone())).collect();
        for (no, y) in l { self.yukle(no, y, Nasil::Yenile, p) }
    }
}
pub const ARAMA_SINIRI: usize = 5000;

/// Bir işin olmayan öğeleri, satır satır; uzunu kısalır.
pub fn hata_listesi(h: &[String]) -> String { let mut s = h.iter().take(8).cloned().collect::<Vec<_>>().join("\n"); if h.len() > 8 { s += &format!("\n… ve {} hata daha", h.len() - 8) } s }
/// "3 öğe", "1.204 öğe"
pub fn oge(n: usize) -> String { format!("{} öğe", bicim::sayi(n as u64)) }
/// "3 öğeyi"
pub fn ogeyi(n: usize) -> String { format!("{} öğeyi", bicim::sayi(n as u64)) }
