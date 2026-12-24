//! Aygıtların son bilinen hali ve arayüzün aygıtlardan istedikleri. Arayüz yalnız bunlarla konuşur: işçiler `yayinla` ile
//! değiştirir, arayüz `iste` ile ister. Sınamada istekler aygıta gitmez, listede birikir.
use crate::{bar::panel::Panel, cekirdek::*, sistem::medya::MedyaDurum};
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};

/// Aç / kapa anahtarı olan bir aygıtın hali. `Engelli`: donanım düğmesi ya da kurum kuralı kapatmış, buradan açılamaz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Radyo { #[default] Bilinmiyor, Yok, Kapali, Acik, Engelli }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CikisTuru { Hoparlor, Kulaklik, Ekran, Bluetooth }
#[derive(Clone, Debug, PartialEq)]
pub struct Cikis { pub id: String, pub ad: String, /** sürücünün / aygıtın adı */ pub aygit: String, pub tur: CikisTuru, pub secili: bool }
/// Ses çıkaran bir uygulama (aynı programın oturumları birleşik).
#[derive(Clone, Debug, PartialEq)]
pub struct UygSes { pub id: String, pub ad: String, pub yol: String, pub simge: Option<Resim>, pub duzey: f32, pub sessiz: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ses { /** None: henüz okunmadı; Some(false): ses çıkışı yok */ pub var: Option<bool>, pub duzey: f32, pub sessiz: bool, pub cikislar: Vec<Cikis>, pub uygulamalar: Vec<UygSes> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guvenlik { Acik, Parola, /** kurumsal: kullanıcı adı, sertifika… Windows'un penceresi sorar */ Kurumsal }
#[derive(Clone, Debug, PartialEq)]
pub struct AgOge { pub ad: String, /** kayıtlıysa profilinin adı */ pub profil: Option<String>, /** yüzde */ pub sinyal: u8, pub guvenlik: Guvenlik, pub bagli: bool }
/// Ağ listesinin yerine geçen hal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgListe { #[default] Var, /** konum izni yok */ Izin, Okunamadi }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kablo { #[default] Yok, Takili, Internet }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ag {
    pub radyo: Radyo, /** bağlı olunan ağ */ pub bagli: Option<String>, pub sinyal: u8, pub internet: bool, pub kablo: Kablo, pub ucak: bool,
    pub liste: Vec<AgOge>, pub liste_hali: AgListe, pub araniyor: bool,
    /// Bağlanılmakta olan ağ; son denemenin (ağ, neden) hatası.
    pub deneniyor: Option<String>, pub hata: Option<(String, AgHata)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgHata { Parola, Kapsam, Olmadi }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CihazTuru { Kulaklik, Hoparlor, Telefon, Bilgisayar, Fare, Klavye, Oyun, Diger }
#[derive(Clone, Debug, PartialEq)]
pub struct Cihaz { pub id: String, pub ad: String, pub tur: CihazTuru, pub bagli: bool, pub pil: Option<u8>, /** buradan bağlanıp kesilebilir (ses aygıtı) */ pub baglanir: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mavi { pub radyo: Radyo, /** None: henüz okunmadı */ pub liste: Option<Vec<Cihaz>>, pub deneniyor: Option<(String, bool)>, pub hata: Option<String> }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisHal { #[default] Bilinmiyor, Soruluyor, Hazir, /** parlaklık komutu desteklemiyor */ Desteklemiyor, /** süresi içinde yanıt vermedi */ Yanitsiz }
/// Harici ekran.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisEkran { pub id: String, pub ad: String, pub hal: DisHal, pub deger: f32 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parlaklik { /** dizüstünün kendi ekranı (0-1) */ pub ic: Option<f32>, pub dis: Vec<DisEkran> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pil { pub yuzde: u8, pub fiste: bool, pub sarj: bool, /** boşalmasına / dolmasına kalan dakika */ pub kalan: Option<u32> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GucModu { Tasarruf, Dengeli, Basarim }

#[derive(Clone, Debug, Default)]
pub struct Durum { pub ses: Ses, pub ag: Ag, pub mavi: Mavi, pub parlaklik: Parlaklik, pub pil: Option<Pil>, pub guc: Option<GucModu>, /** gece ışığı açık mı; okunamıyorsa None */ pub gece: Option<bool>, pub medya: Option<MedyaDurum> }

/// Arayüzün istedikleri. Kaydırıcı istekleri işçide birleşir: sırada bekleyenin yalnız sonuncusu uygulanır.
#[derive(Clone, Debug, PartialEq)]
pub enum Istek {
    /// Panel açıldı: her aygıt kendini tazeler. Kapandı: yalnız açıkken gereken izlemeler biter.
    Acildi, Kapandi,
    Ses(f32), Sessiz(bool), Cikis(String), /** Ses sayfası açık mı (uygulamalar yalnız o zaman izlenir) */ SesSayfasi(bool), UygSes(String, f32), UygSessiz(String, bool),
    Parlaklik(f32), DisParlaklik(String, f32), /** harici ekranlara ilk kez parlaklık sor; true: yanıt vermeyene de */ EkranlariYokla(bool),
    Wifi(bool), Bluetooth(bool), Ucak(bool),
    /** Ağ sayfası açıldı / yenile: izin istenir, taranır */ AglariTara, /** ağ listesi kapandı: liste artık okunmaz */ AglariBirak, AgaBaglan(AgOge, Option<Parola>), AgiKes, AgiUnut(String),
    CihazlariIzle(bool), CihazBagla(String, bool),
    Gece(bool), GucModu(GucModu),
    Medya(i8), MedyaGit(f32),
    /// `wbd:` kısayolu, `ms-settings:` sayfası.
    Ac(String),
}
/// Kullanıcının yazdığı ağ parolası: kayda düşmez, işi bitince bellekten silinir.
#[derive(Clone, PartialEq, Default)]
pub struct Parola(pub String);
impl std::fmt::Debug for Parola { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Parola(…)") } }
impl Drop for Parola { fn drop(&mut self) { unsafe { for b in self.0.as_bytes_mut() { std::ptr::write_volatile(b, 0) } } } }

/// Elde tutulan kaydırıcı: aygıttan gelen değer onu geri çekmesin.
#[derive(Clone, Debug, PartialEq)]
pub enum Ayarlanan { Ses, Uyg(String), Parlaklik, Dis(String), Saydam, Medya }

type Dinleyen = Box<dyn Fn(Simge, Simge)>;
thread_local! {
    static DURUM: RefCell<Rc<Durum>> = RefCell::new(Rc::new(Durum::default()));
    static OZET: RefCell<(Option<Dinleyen>, Option<(Simge, Simge)>)> = const { RefCell::new((None, None)) };
    static TUTULAN: RefCell<Option<(Ayarlanan, f64)>> = const { RefCell::new(None) };
    static ISTEKLER: RefCell<Vec<Istek>> = const { RefCell::new(Vec::new()) };
    static KURULU: Cell<bool> = const { Cell::new(false) };
    /// Süren bekleyişlerin zamanlayıcıları.
    static SURELER: RefCell<HashMap<&'static str, usize>> = Default::default();
}
/// O anki durum (ucuz kopya).
pub fn durum() -> Rc<Durum> { DURUM.with(|d| d.borrow().clone()) }
/// İşçilerden: durumu değiştirir; bardaki simgeler ve açık panel yenilenir.
pub fn yayinla(f: impl FnOnce(&mut Durum) + Send + 'static) { ui(move || degistir(f)) }
/// Arayüz iş parçacığında durumu değiştirir. Elde tutulan kaydırıcının değeri korunur. Panel açılınca yedi işçi de son değerini
/// yineler: değişen yoksa hiçbir şey yeniden çizilmez (panelin bir karesi zayıf işlemcide 6 ms'dir).
pub fn degistir(f: impl FnOnce(&mut Durum)) {
    if !DURUM.with(|d| { let mut d = d.borrow_mut(); let eski = d.clone(); let y = Rc::make_mut(&mut d); f(y); tutulani_koru(&eski, y); !ayni(&eski, y) }) { return }
    ozet_duyur();
    if let Some(p) = bul_tur::<Panel<super::DenetimIcerik>>() { super::gorunum::durum_degisti(&p) }
    super::yan::durum_degisti();
}
/// Kullanıcının değiştirdiği, çizim içinden: o kare zaten çiziliyor; panelle yan listeden öbürü de yenilenir.
pub fn yerinde_degistir(f: impl FnOnce(&mut Durum)) { DURUM.with(|d| f(Rc::make_mut(&mut d.borrow_mut()))); ozet_duyur(); super::yan::tazele() }
fn ayni(a: &Durum, b: &Durum) -> bool {
    let m = |d: &Durum| d.medya.as_ref().map(|m| (m.baslik.clone(), m.sanatci.clone(), m.kapak.clone(), m.caliyor, m.konum, m.sure, m.an));
    (&a.ses, &a.ag, &a.mavi, &a.parlaklik, a.pil, a.guc, a.gece) == (&b.ses, &b.ag, &b.mavi, &b.parlaklik, b.pil, b.guc, b.gece) && m(a) == m(b)
}
/// İşçi yanıt vermezse arayüz beklemeyi `ms` sonra kendisi bitirir. Aynı işin (`ne`) yeni denemesi eskisinin süresini siler: yoksa
/// eskiden kalan süre yeni denemeyi yarıda "olmadı" sayardı.
pub fn sureli(ne: &'static str, ms: u32, f: impl FnOnce(&mut Durum) + 'static) { let no = sonra(ms, || degistir(f)); if let Some(e) = SURELER.with(|s| s.borrow_mut().insert(ne, no)) { sonra_iptal(e) } }
fn tutulani_koru(eski: &Durum, y: &mut Durum) {
    let Some(t) = TUTULAN.with(|t| t.borrow().as_ref().filter(|t| zaman() < t.1).map(|t| t.0.clone())) else { return };
    match t {
        Ayarlanan::Ses => (y.ses.duzey, y.ses.sessiz) = (eski.ses.duzey, eski.ses.sessiz),
        Ayarlanan::Parlaklik => if y.parlaklik.ic.is_some() { y.parlaklik.ic = eski.parlaklik.ic.or(y.parlaklik.ic) },
        Ayarlanan::Uyg(id) => if let (Some(e), Some(y)) = (eski.ses.uygulamalar.iter().find(|u| u.id == id), y.ses.uygulamalar.iter_mut().find(|u| u.id == id)) { (y.duzey, y.sessiz) = (e.duzey, e.sessiz) },
        Ayarlanan::Dis(id) => if let (Some(e), Some(y)) = (eski.parlaklik.dis.iter().find(|u| u.id == id), y.parlaklik.dis.iter_mut().find(|u| u.id == id)) { y.deger = e.deger },
        Ayarlanan::Medya => if let (Some(e), Some(y)) = (&eski.medya, &mut y.medya) { if e.baslik == y.baslik { (y.konum, y.an) = (e.konum, e.an) } },
        Ayarlanan::Saydam => {}
    }
}
/// Kullanıcı bir değeri değiştiriyor: aygıt yetişene kadar (0,8 sn) onun dediği görünür.
pub fn tut(a: Ayarlanan) { TUTULAN.with(|t| *t.borrow_mut() = Some((a, zaman() + 0.8))) }

/// Aygıttan bir şey ister; beklemez.
pub fn iste(i: Istek) { if sinamada() { ISTEKLER.with(|l| l.borrow_mut().push(i)) } else { super::isci::dagit(i) } }
/// Sınama: biriken istekleri alır.
#[cfg(test)]
pub fn istekler() -> Vec<Istek> { ISTEKLER.with(|l| std::mem::take(&mut *l.borrow_mut())) }

/// Bardaki iki simge değiştikçe çağrılır (ilk hali hemen).
pub fn ozet_izle(f: impl Fn(Simge, Simge) + 'static) { OZET.with(|o| *o.borrow_mut() = (Some(Box::new(f)), None)); ozet_duyur(); kur() }
fn ozet_duyur() {
    let y = { let d = durum(); (ag_simgesi(&d.ag), ses_simgesi(&d.ses)) };
    OZET.with(|o| { let mut o = o.borrow_mut(); if o.1 != Some(y) { o.1 = Some(y); if let Some(f) = &o.0 { f(y.0, y.1) } } })
}
/// Aygıt işçilerini bir kez başlatır.
pub fn kur() { if !KURULU.replace(true) && !sinamada() { super::isci::baslat() } }

// ---------- görünen adlar ve simgeler
pub fn ses_simgesi(s: &Ses) -> Simge { if s.var.is_none() { simge::SES } else if s.var == Some(false) || s.sessiz || s.duzey < 0.005 { simge::SES_KAPALI } else if s.duzey < 0.5 { simge::SES_AZ } else { simge::SES } }
pub fn sinyal_simgesi(yuzde: u8) -> Simge { match yuzde { 0..=39 => simge::WIFI_AZ, 40..=69 => simge::WIFI_ORTA, _ => simge::WIFI } }
/// Bardaki ağ simgesi: internete nereden bağlıysa o.
pub fn ag_simgesi(a: &Ag) -> Simge {
    if a.kablo == Kablo::Internet { simge::AG } // yalnız takılı olan sanal bağdaştırıcı da olabilir
    else if a.bagli.is_some() { sinyal_simgesi(a.sinyal) }
    else if a.ucak { simge::UCAK }
    else { match a.radyo { Radyo::Acik | Radyo::Bilinmiyor => simge::WIFI, Radyo::Yok => simge::AG, _ => simge::WIFI_KAPALI } }
}
impl CikisTuru { pub fn simge(self) -> Simge { match self { CikisTuru::Hoparlor => simge::HOPARLOR, CikisTuru::Kulaklik | CikisTuru::Bluetooth => simge::KULAKLIK, CikisTuru::Ekran => simge::EKRAN } } }
impl CihazTuru { pub fn simge(self) -> Simge { match self { CihazTuru::Kulaklik => simge::KULAKLIK, CihazTuru::Hoparlor => simge::HOPARLOR, CihazTuru::Telefon => simge::TELEFON, CihazTuru::Bilgisayar => simge::DIZUSTU, CihazTuru::Fare => simge::FARE, CihazTuru::Klavye => simge::KLAVYE, CihazTuru::Oyun => simge::OYUN, CihazTuru::Diger => simge::BLUETOOTH } } }
impl GucModu {
    pub const HEPSI: [GucModu; 3] = [GucModu::Tasarruf, GucModu::Dengeli, GucModu::Basarim];
    pub fn ad(self) -> &'static str { match self { GucModu::Tasarruf => "Tasarruflu", GucModu::Dengeli => "Dengeli", GucModu::Basarim => "Yüksek başarım" } }
}
/// Pilin yanındaki cümle: "3 sa 20 dk kaldı", "dolmasına 45 dk", "fişte".
pub fn pil_yazisi(p: &Pil) -> String {
    let sure = crate::sistem::olcum::sure_yazi;
    match (p.fiste, p.sarj, p.kalan) {
        (true, true, Some(d)) if d > 0 => format!("dolmasına {}", sure(d)),
        (true, true, _) => "şarj oluyor".into(), (true, false, _) => if p.yuzde >= 99 { "dolu" } else { "fişte" }.into(),
        (false, _, Some(d)) if d > 0 => format!("{} kaldı", sure(d)),
        _ => "pilde".into(),
    }
}
/// Wi-Fi karosunun ikinci satırı.
pub fn wifi_yazisi(a: &Ag) -> String {
    match a.radyo {
        Radyo::Bilinmiyor => String::new(), Radyo::Yok => "Yok".into(), Radyo::Engelli => "Donanımdan kapalı".into(),
        Radyo::Kapali => if a.ucak { "Uçak modu" } else { "Kapalı" }.into(),
        Radyo::Acik => if a.deneniyor.is_some() { "Bağlanıyor…".into() } else { match &a.bagli { Some(b) if a.internet => b.clone(), Some(b) => format!("{b}, internet yok"), None if a.kablo == Kablo::Internet => "Kabloyla bağlı".into(), None => "Bağlı değil".into() } },
    }
}
/// Bluetooth karosunun ikinci satırı: bağlı aygıt (piliyle) ya da sayısı.
pub fn mavi_yazisi(m: &Mavi) -> String {
    match m.radyo {
        Radyo::Bilinmiyor => String::new(), Radyo::Yok => "Yok".into(), Radyo::Engelli => "Donanımdan kapalı".into(), Radyo::Kapali => "Kapalı".into(),
        Radyo::Acik => { let b: Vec<&Cihaz> = m.liste.iter().flatten().filter(|c| c.bagli).collect(); match b[..] { [] => "Açık".into(), [c] => c.pil.map_or(c.ad.clone(), |p| format!("{} %{p}", c.ad)), _ => format!("{} aygıt bağlı", b.len()) } }
    }
}
pub fn yuzde(v: f32) -> String { ((v * 100.0).round() as i32).to_string() }
/// Parçanın süresi: "3:20", "1:02:05".
pub fn sure(s: f32) -> String { let s = s.max(0.0) as u32; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn yazilar() {
        let p = |fiste, sarj, kalan, yuzde| pil_yazisi(&Pil { yuzde, fiste, sarj, kalan });
        assert_eq!([p(false, false, Some(200), 62), p(true, true, Some(45), 62), p(true, true, None, 62), p(true, false, None, 100), p(true, false, None, 80), p(false, false, None, 62), p(false, false, Some(120), 62)], ["3 sa 20 dk kaldı", "dolmasına 45 dk", "şarj oluyor", "dolu", "fişte", "pilde", "2 sa kaldı"]);
        let mut a = Ag { radyo: Radyo::Acik, ..Default::default() };
        assert_eq!(wifi_yazisi(&a), "Bağlı değil"); a.bagli = Some("Ev".into()); assert_eq!(wifi_yazisi(&a), "Ev, internet yok"); a.internet = true; assert_eq!(wifi_yazisi(&a), "Ev");
        a.sinyal = 30; assert_eq!(ag_simgesi(&a), simge::WIFI_AZ); a.kablo = Kablo::Internet; assert_eq!(ag_simgesi(&a), simge::AG);
        let c = |bagli, pil| Cihaz { id: "1".into(), ad: "Kulaklık".into(), tur: CihazTuru::Kulaklik, bagli, pil, baglanir: true };
        let m = |l| mavi_yazisi(&Mavi { radyo: Radyo::Acik, liste: Some(l), ..Default::default() });
        assert_eq!([m(vec![]), m(vec![c(true, Some(80))]), m(vec![c(true, None), c(false, None)]), m(vec![c(true, None), c(true, None)])], ["Açık", "Kulaklık %80", "Kulaklık", "2 aygıt bağlı"]);
        assert_eq!([sure(63.4), sure(3725.0), sure(-1.0)], ["1:03", "1:02:05", "0:00"]);
        assert_eq!(format!("{:?}", Istek::AgaBaglan(AgOge { ad: "x".into(), profil: None, sinyal: 1, guvenlik: Guvenlik::Parola, bagli: false }, Some(Parola("gizli".into())))).contains("gizli"), false);
    }
    #[test] fn ozet_yalniz_degisince() {
        let l: Rc<RefCell<Vec<(Simge, Simge)>>> = Default::default(); let l2 = l.clone();
        sinama_kur(1.5); DURUM.with(|d| *d.borrow_mut() = Default::default());
        ozet_izle(move |a, s| l2.borrow_mut().push((a, s)));
        degistir(|d| d.ses = Ses { var: Some(true), duzey: 0.8, ..Default::default() }); degistir(|d| d.ses.duzey = 0.7); degistir(|d| d.ses.sessiz = true);
        assert_eq!(l.borrow().iter().map(|x| x.1).collect::<Vec<_>>(), [simge::SES, simge::SES_KAPALI]);
        // elde tutulan değer aygıttan gelenle geri sıçramaz; süre dolunca aygıtınki geçerlidir
        degistir(|d| d.ses = Ses { var: Some(true), duzey: 0.3, ..Default::default() }); tut(Ayarlanan::Ses); degistir(|d| d.ses.duzey = 0.9); assert_eq!(durum().ses.duzey, 0.3);
        dongu::zaman_ileri(900.0); degistir(|d| d.ses.duzey = 0.9); assert_eq!(durum().ses.duzey, 0.9);
        OZET.with(|o| *o.borrow_mut() = (None, None));
    }
}
