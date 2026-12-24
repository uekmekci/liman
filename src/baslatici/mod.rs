//! Başlatıcı: çizgiden yükselen panelin içeriği. Yazınca arar (uygulama, araç, ayar sayfası, hesap, web adresi, dosya); yazmadan tek sayfa:
//! sabitlenenler, gruplar, son dosyalar, A–Z bütün uygulamalar. Çizimi `cizim.rs`'te.
use crate::{bar::{model::Uyg, panel::{self, Icerik, Panel}}, cekirdek::*, kabuk::{self, Komut}, sistem::calistir::Guc};
use std::{cell::Cell, collections::{HashMap, HashSet}, rc::Rc, sync::Arc};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
mod cizim; mod dis; mod dizin; mod dosyalar; mod esle; mod gruplar; mod katalog; mod kullanim;
#[cfg(test)] mod sinama;
use dis::Dis;
use dosyalar::{Dosya, Yanit};
use esle::Sorgu;
use gruplar::Grup;
use katalog::{BIZIM_AYAR, Cins, Katalog};
use kullanim::Kullanim;

type P = Panel<BaslaticiIcerik>;
/// Gizli panel penceresini kurar (açılıştan sonra, boşta); `panel::ac::<BaslaticiIcerik>` ile açılır.
pub fn kur() -> Pencere { kur_dis(Rc::new(dis::Gercek)) }
fn kur_dis(d: Rc<dyn Dis>) -> Pencere { let p = panel::pencere(BaslaticiIcerik::yeni(d)); p.ile::<P, _>(|v, p| v.i.bagla(p)); p }

/// Sayfadaki bir öğenin ne olduğu.
#[derive(Clone, Debug, PartialEq)]
enum Hedef { /** katalogdaki sıra */ Kayit(usize), /** bara sabitli */ Sabit(Uyg), Grup(usize), Dosya(Dosya), Web(String), Hesap(String) }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Bolum { Sabit, Grup, Son, Hepsi, Uye, Sonuc, Dosya }
/// Yerleşmiş öğe; kutu liste içeriğinin koordinatında.
#[derive(Clone, Debug)]
struct Yer { h: Hedef, k: Kutu, b: Bolum, ad: String, alt: String, iz: Vec<(usize, usize)> }
/// Açık sayfa: ana sayfa, bir grubun içi, bar klasörünün içi.
#[derive(Clone, Debug, PartialEq)]
enum Sayfa { Ev, Grup(usize), Klasor(String) }
#[derive(Clone, Debug, PartialEq)]
enum AdNe { Yeni(String), Grup(usize) }
struct Tasinan { h: Hedef, ad: String, /** panelin dışında, bar gösteriyor */ disarida: bool }
struct Ileti { yazi: String, hata: bool, /** ilk çizildiği an */ an: Option<f64> }

pub struct BaslaticiIcerik {
    dis: Rc<dyn Dis>, p: Option<Pencere>,
    katalog: Katalog, geldi: bool, /** ilk okuma başarısız oldu (konak yeniden dener) */ okunamadi: bool, kuruldu: f64, /** kaçıncı açılış */ acilis: u64, /** dosya adları bu açılışta tazelendi */ adlar: u64,
    simgeler: HashMap<String, Resim>, istenen: HashSet<String>,
    sabit: Vec<Uyg>, gruplar: Vec<Grup>, /** gruplar ve kullanım diskten geldi: ondan önce yazılmaz */ okundu: bool, /** gruplar.txt yok: liste gelince hazır gruplar kurulur */ grupsuz: bool,
    kullanim: Kullanim, son: Vec<Dosya>,
    sorgu: String, dosya: Vec<Dosya>, ara_no: u64, araniyor: Option<f64>, dizin_yok: bool,
    sayfa: Sayfa, adlama: Option<(AdNe, String)>, secili: Option<usize>, duyur: bool, tasinan: Option<Tasinan>,
    yer: Vec<Yer>, baslik: Vec<(f32, String)>, harf: Vec<(char, f32)>, boy: f32, kirli: bool, yer_en: f32,
    /** listenin ekrandaki yeri ve kaymış miktarı (son kare) */ liste: (Kutu, f32), harf_istek: Option<(char, f32)>,
    ileti: Option<Ileti>, bekleyen: Option<String>, #[cfg(test)] sinir: Option<(f32, f32)>,
}

const ARA: &str = "b-ara";
const ADLAMA: &str = "b-adlama";
fn sayfa_no(s: &Sayfa, arama: bool) -> u64 { kimlik(("b-liste", arama, match s { Sayfa::Ev => 0, Sayfa::Grup(i) => i + 1, Sayfa::Klasor(_) => usize::MAX })) }
fn yer_no(b: Bolum, i: usize) -> u64 { kimlik(("b-yer", b, i)) }
/// "ornek.com", "https://…" → açılacak adres.
fn web_adresi(s: &str) -> Option<String> {
    const SON: &[&str] = &["com", "net", "org", "tr", "edu", "gov", "io", "dev", "app", "info", "biz", "me", "co", "tv", "ai", "de", "fr", "uk", "eu", "nl", "it", "es", "ru", "us", "xyz", "online", "site", "shop", "blog", "cloud"];
    let s = s.trim();
    if s.contains(char::is_whitespace) || s.contains(['\\', '"', '<', '>']) { return None }
    let (kok, on) = match s.split_once("://") { Some((p, k)) => { if !["http", "https"].contains(&p.to_lowercase().as_str()) { return None } (k, "") } None => (s, "https://") };
    let konak = kok.split(['/', '?', '#']).next()?.split(':').next()?;
    let l: Vec<&str> = konak.split('.').collect();
    let gecerli = l.len() >= 2 && l.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'));
    (gecerli && (on.is_empty() || SON.contains(&l[l.len() - 1].to_lowercase().as_str())) || konak == "localhost" && !on.is_empty() && kok.contains(':')).then(|| format!("{}{s}", if konak == "localhost" { "http://" } else { on }))
}

impl BaslaticiIcerik {
    fn yeni(dis: Rc<dyn Dis>) -> BaslaticiIcerik {
        BaslaticiIcerik {
            dis, p: None, katalog: Katalog::kur(&[]), geldi: false, okunamadi: false, kuruldu: zaman(), acilis: 0, adlar: 0, simgeler: HashMap::new(), istenen: HashSet::new(), sabit: vec![], gruplar: vec![], okundu: false, grupsuz: false, kullanim: Kullanim::default(), son: vec![],
            sorgu: String::new(), dosya: vec![], ara_no: 0, araniyor: None, dizin_yok: false, sayfa: Sayfa::Ev, adlama: None, secili: None, duyur: false, tasinan: None,
            yer: vec![], baslik: vec![], harf: vec![], boy: 0.0, kirli: true, yer_en: 0.0, liste: (Kutu::default(), 0.0), harf_istek: None, ileti: None, bekleyen: None, #[cfg(test)] sinir: None,
        }
    }
    /// Kalıcı bilgiler arka planda okunur; uygulama listesi geldikçe işlenir.
    fn bagla(&mut self, p: &Pencere) {
        self.p = Some(p.clone());
        self.sabit = kabuk::sabitler();
        let s = p.posta::<P>();
        is(move || {
            let (g, k) = (ayar::oku(gruplar::DOSYA), ayar::oku(kullanim::DOSYA));
            // var olup okunamayan dosyanın üstüne hazır gruplar yazılmaz
            let yok = g.is_none() && !ayar::yol(gruplar::DOSYA).exists();
            s.gonder(move |v, _| { let v = &mut v.i; 
                // okunana dek yapılanlar dosyadakilerin üstüne yazılmaz, onlara eklenir
                let (yeni, once) = (std::mem::take(&mut v.gruplar), std::mem::take(&mut v.kullanim));
                (v.gruplar, v.grupsuz, v.okundu) = (g.as_deref().map(gruplar::oku).unwrap_or_default(), yok && yeni.is_empty(), true);
                if let Some(k) = k { v.kullanim = Kullanim::oku(&k) }
                if !yeni.is_empty() { v.gruplar.extend(yeni); v.gruplari_yaz() }
                for y in once.yollar() { v.say(y) }
                v.hazir_gruplar(); v.kirli = true
            })
        });
        let s = p.posta::<P>();
        // sıralama Windows'un dil tablolarını okutur: yeni açılmış yavaş makinede 0,7 sn; arayüzde yapılmaz. O arada yenisi geldiyse eskisi atılır
        thread_local! { static NO: Cell<u32> = const { Cell::new(0) }; }
        self.dis.uygulamalar(Box::new(move |l| {
            let (s, no) = (s.clone(), NO.get() + 1);
            NO.set(no);
            is_sonra(move || Katalog::oku(&l), move |k| if NO.get() == no { s.gonder(move |v, _| v.i.liste_geldi(k)) })
        }));
        self.simge_iste();
    }
    fn liste_geldi(&mut self, k: Option<Katalog>) {
        let Some(k) = k else { self.okunamadi = !self.geldi; return }; // başarısız okuma: eldeki liste kalır
        (self.geldi, self.okunamadi) = (true, false);
        self.katalog = k;
        // sıra numaraları kaydı: eski yerleşim başka uygulamayı gösterir (kare çizilmeden gelen Enter onu açardı)
        self.yer.clear();
        self.tasima_iptal();
        self.kirli = true;
        self.secili = self.secili.filter(|_| !self.sorgu.is_empty());
        // alınamayan simgeler yeniden denenir
        self.istenen.retain(|y| self.simgeler.contains_key(y));
        self.hazir_gruplar();
        self.simge_iste();
    }
    fn hazir_gruplar(&mut self) {
        if !self.grupsuz || !self.geldi { return }
        self.grupsuz = false;
        self.gruplar = gruplar::varsayilan(self.katalog.harfler.iter().flat_map(|h| &h.1).map(|i| { let k = &self.katalog.l[*i]; (k.ad.as_str(), k.yol.as_str()) }));
        self.gruplari_yaz();
    }
    fn gruplari_yaz(&mut self) { self.kirli = true; if self.okundu { dis::kaydet(gruplar::DOSYA, gruplar::yaz(&self.gruplar)) } }

    // ---------- simgeler
    /// Panel açılınca ilk karede görünenler: sabitlenenler, grupların ilk dördü, listenin başı.
    fn ilk_simgeler(&self) -> Vec<String> {
        self.sabit.iter().flat_map(|u| if u.klasor() { u.uyeler.iter().collect::<Vec<_>>() } else { vec![u] }).map(|u| u.yol.clone())
            .chain(self.gruplar.iter().flat_map(|g| g.yollar.iter().filter(|y| self.katalog.bul(y).is_some()).take(4)).cloned()).chain(self.katalog.harfler.iter().flat_map(|h| &h.1).take(16).map(|i| self.katalog.l[*i].yol.clone())).filter(|y| !y.starts_with("wbd:")).collect()
    }
    /// İlk karede görünenlerin simgesi önceden istenir; gerisi çizilirken, yalnız görünen satır için (`simge_gerek`). Konak en son isteneni önce verir: sondan başa.
    fn simge_iste(&mut self) { for y in self.ilk_simgeler().into_iter().rev() { self.simge_al(y.clone(), &y) } }
    fn simge_gerek(&mut self, yol: &str) { if !yol.starts_with("wbd:") && !self.simgeler.contains_key(yol) && !self.istenen.contains(yol) { self.simge_al(yol.into(), yol) } }
    /// Panel bir süredir kapalı: ilk kare için gerekenler dışındaki simgeler ve dosya adı listesi bırakılır (bir sonraki açılışta yine gelir).
    fn birak(&mut self) {
        let tut: HashSet<String> = self.ilk_simgeler().into_iter().chain(self.son.iter().map(Self::dosya_anahtari)).collect();
        self.simgeler.retain(|y, _| tut.contains(y));
        self.istenen.retain(|y| self.simgeler.contains_key(y));
        dosyalar::bosalt();
    }
    /// Liste yenilenince sıra numaraları kayar: sonraya kalan iş (menü, tık) hedefini yoluyla yeniden bulur.
    fn kalici(&self, h: &Hedef) -> impl Fn(&BaslaticiIcerik) -> Option<Hedef> + Clone + 'static {
        let (h, yol) = (h.clone(), if let Hedef::Kayit(i) = h { Some(self.katalog.l.get(*i).map(|k| k.yol.clone()).unwrap_or_default()) } else { None });
        move |v| match &yol { Some(y) => v.katalog.bul(y).map(Hedef::Kayit), None => Some(h.clone()) }
    }
    fn simge_al(&mut self, anahtar: String, yol: &str) {
        if self.simgeler.contains_key(&anahtar) || !self.istenen.insert(anahtar.clone()) { return }
        if let Some(r) = self.dis.simge_hazir(yol) { self.simgeler.insert(anahtar, r); return }
        let Some(s) = self.p.as_ref().map(|p| p.posta::<P>()) else { return };
        self.dis.simge(yol, Box::new(move |r| if let Some(r) = r { s.gonder(move |v, _| { v.i.simgeler.insert(anahtar, r); }) }));
    }
    /// Dosya simgesi türüne göre bir kez alınır; programların ve kısayolların kendi simgesi vardır.
    fn dosya_anahtari(d: &Dosya) -> String {
        let u = d.ad.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
        if d.klasor { "tür:klasör".into() } else if ["exe", "lnk", "ico", "url", "msc", "cpl"].contains(&u.as_str()) { d.yol.clone() } else { format!("tür:{u}") }
    }

    // ---------- arama
    fn sorgu_degisti(&mut self) {
        self.kirli = true;
        self.ara_no += 1;
        (self.araniyor, self.dizin_yok, self.harf_istek) = (None, false, None);
        let s = Sorgu::yeni(&self.sorgu);
        self.ileti = None;
        // yeni yazı: seçim eskiyi izlemez, ilk satıra döner
        self.yer.clear();
        self.secili = (!self.sorgu.trim().is_empty()).then_some(0);
        // yeni yanıt gelene kadar eskilerden hâlâ uyanlar durur: liste boşalıp dolmaz
        self.dosya.retain(|d| s.bul(&esle::Ad::yeni(&d.ad)).is_some());
        let no = sayfa_no(&self.sayfa, true);
        if let Some(p) = &self.p { p.girdi(|g| g.kaydir_kur(no, 0.0)); }
        // klasörler her açılışta değil, ilk harfte okunur: uygulama açıp geçene diski taratma
        if s.boy() > 0 && std::mem::replace(&mut self.adlar, self.acilis) != self.acilis && let Some(p) = &self.p {
            let p = p.posta::<P>();
            self.dis.adlari_tazele(Box::new(move || p.gonder(|v, _| if v.i.sorgu.trim().chars().count() >= 2 { v.i.dis.adlarda_ara(v.i.sorgu.trim(), v.i.yanitla()) })));
        }
        if s.boy() < 2 { self.dosya.clear(); dizin::vazgec(); return }
        self.araniyor = Some(zaman());
        self.dis.dosya_ara(self.sorgu.trim(), self.yanitla());
    }
    fn yanitla(&self) -> dis::Yaniti {
        let (no, s) = (self.ara_no, self.p.as_ref().map(|p| p.posta::<P>()));
        Arc::new(move |y: Yanit| if let Some(s) = &s { s.gonder(move |v, _| v.i.yanit_geldi(no, y)) })
    }
    /// Gelen dosyalar yalnız sona eklenir: görünen satır yerinden oynamaz.
    fn yanit_geldi(&mut self, no: u64, y: Yanit) {
        if no != self.ara_no { return }
        for d in y.l { if self.dosya.len() < 24 && !self.dosya.iter().any(|x| x.yol.eq_ignore_ascii_case(&d.yol)) { self.dosya.push(d) } }
        if y.bitti { self.araniyor = None; self.dizin_yok = y.dizin_yok }
        self.kirli = true;
        if self.secili.is_none() { self.secili = Some(0) }
    }

    // ---------- eylemler
    fn odak_ara(&mut self) { let n = self.sorgu.len(); if let Some(p) = &self.p { p.girdi(|g| g.metin_araligi(kimlik(ARA), n, n)); } }
    fn sayfa_ac(&mut self, s: Sayfa) {
        self.sayfa = s; self.sorgu.clear(); self.dosya.clear(); self.ara_no += 1; self.araniyor = None; self.secili = None; self.harf_istek = None; self.kirli = true;
        let no = sayfa_no(&self.sayfa, false);
        if self.sayfa != Sayfa::Ev { if let Some(p) = &self.p { p.girdi(|g| g.kaydir_kur(no, 0.0)); } }
        self.odak_ara();
    }
    fn bildir(&mut self, yazi: String, hata: bool) { self.ileti = Some(Ileti { yazi, hata, an: None }) }
    fn calistir(&mut self, h: &Hedef, yonetici: bool) {
        match h {
            Hedef::Kayit(i) => {
                let Some(k) = self.katalog.l.get(*i).cloned() else { return };
                if k.yol == BIZIM_AYAR { self.say(&k.yol); return kabuk::komut(Komut::Ayarlar) }
                if yonetici && k.cins == Cins::Uygulama { self.say(&k.yol); self.dis.yonetici(&k.yol); return kabuk::komut(Komut::PanelKapat) }
                self.ac(k.yol, k.ad, true)
            }
            Hedef::Sabit(u) if u.klasor() => self.sayfa_ac(Sayfa::Klasor(u.yol.clone())),
            Hedef::Sabit(u) => if yonetici && !u.yol.starts_with("wbd:") { self.dis.yonetici(&u.yol); kabuk::komut(Komut::PanelKapat) } else { self.ac(u.yol.clone(), u.ad.clone(), true) },
            Hedef::Grup(i) => self.sayfa_ac(Sayfa::Grup(*i)),
            Hedef::Dosya(d) => if yonetici && d.yol.to_lowercase().ends_with(".exe") { self.dis.yonetici(&d.yol); kabuk::komut(Komut::PanelKapat) } else { self.ac(d.yol.clone(), d.ad.clone(), false) },
            Hedef::Web(u) => self.ac(u.clone(), u.clone(), false),
            Hedef::Hesap(s) => { let s = s.replace('.', ""); self.kopyala(&s, format!("{s} kopyalandı")) }
        }
    }
    /// Pano başka programda kilitliyse "kopyalandı" denmez.
    fn kopyala(&mut self, s: &str, oldu: String) {
        let p = self.p.as_ref().map(|p| p.posta::<P>());
        pano::yazi_koy_sonra(s, move |t| if let Some(p) = p { p.gonder(move |v, _| v.i.bildir(if t { oldu } else { "Kopyalanamadı: pano şu an başka bir programda. Yeniden dene.".into() }, !t)) });
    }
    fn say(&mut self, yol: &str) { self.kullanim.say(yol, crate::gok::unix()); if self.okundu { dis::kaydet(kullanim::DOSYA, self.kullanim.yaz()) } }
    /// Panel, program açılınca kapanır; açılamadıysa açık kalıp söyler. Yavaş programda 150 ms sonra yine de kapanır.
    fn ac(&mut self, yol: String, ad: String, ogren: bool) {
        let Some(p) = self.p.clone() else { return };
        let (d, s, y) = (self.dis.clone(), p.posta::<P>(), yol.clone());
        let sonuc = Box::new(move |tamam: bool| s.gonder(move |v, _| {
            let v = &mut v.i;
            if tamam && ogren { v.say(&y) }
            if !tamam { v.bildir(format!("“{ad}” açılamadı. Taşınmış ya da kaldırılmış olabilir."), true) }
            if v.bekleyen.as_ref() == Some(&y) { v.bekleyen = None; if tamam { kabuk::komut(Komut::PanelKapat) } }
        }));
        // ekran görüntüsünde panel çıkmasın
        if yol == "wbd:ekran" { kabuk::komut(Komut::PanelKapat); sonra(200, move || d.ac(&yol, sonuc)); return }
        self.bekleyen = Some(yol.clone());
        d.ac(&yol, sonuc);
        sonra(150, move || { if p.ile::<P, _>(|v, _| v.i.bekleyen.take() == Some(yol)) == Some(true) { kabuk::komut(Komut::PanelKapat) } });
    }
    fn hedef_yolu(&self, h: &Hedef) -> Option<String> { match h { Hedef::Kayit(i) => self.katalog.l.get(*i).filter(|k| k.cins != Cins::Ayar && k.yol != BIZIM_AYAR).map(|k| k.yol.clone()), Hedef::Sabit(u) if !u.klasor() => Some(u.yol.clone()), _ => None } }
    fn hedef_uyg(&self, h: &Hedef) -> Option<Uyg> { let y = self.hedef_yolu(h)?; let u = match h { Hedef::Kayit(i) => self.katalog.l[*i].uyg(), Hedef::Sabit(u) => u.clone(), _ => return None }; Some(Uyg { simge: self.simgeler.get(&y).cloned(), ..u }) }
    fn gruba_ekle(&mut self, i: usize, yol: &str, ad: &str) { gruplar::ekle(&mut self.gruplar, i, yol); if let Some(g) = self.gruplar.get(i) { let m = format!("“{ad}”, {} grubuna eklendi", g.ad); self.bildir(m, false) } self.gruplari_yaz() }
    fn adla(&mut self, ne: AdNe) {
        let ad = match &ne { AdNe::Grup(i) => self.gruplar.get(*i).map(|g| g.ad.clone()).unwrap_or_default(), _ => String::new() };
        self.adlama = Some((ne, ad));
        if let Some(p) = &self.p { p.girdi(|g| g.metin_sec(kimlik(ADLAMA))); }
    }
    fn adlama_bitti(&mut self, kaydet: bool) {
        let Some((ne, ad)) = self.adlama.take() else { return };
        self.odak_ara();
        if !kaydet { return }
        match ne { AdNe::Yeni(yol) => if let Some(i) = gruplar::olustur(&mut self.gruplar, &ad, &yol) { self.sayfa_ac(Sayfa::Grup(i)) }, AdNe::Grup(i) => gruplar::adlandir(&mut self.gruplar, i, &ad) }
        self.gruplari_yaz();
        self.simge_iste();
    }
    fn dagit(&mut self, i: usize) { if i < self.gruplar.len() { let g = self.gruplar.remove(i); if matches!(self.sayfa, Sayfa::Grup(_)) { self.sayfa_ac(Sayfa::Ev) } self.bildir(format!("{} grubu dağıtıldı; uygulamalar duruyor", g.ad), false); self.gruplari_yaz() } }
    fn gruptan_cikar(&mut self, i: usize, yol: &str) { if gruplar::cikar(&mut self.gruplar, i, yol) { self.sayfa_ac(Sayfa::Ev) } self.secili = None; self.gruplari_yaz() }

    // ---------- menüler
    fn menu(&self, h: &Hedef) -> Menu<P> {
        let m = Menu::<P>::yeni();
        let k = self.kalici(h);
        let ac = |m: Menu<P>, ad: &str| { let k = k.clone(); m.oge(ad, simge::DIS_BAG, "Enter", move |v, _| if let Some(h) = k(&v.i) { v.i.calistir(&h, false) }) };
        match h {
            Hedef::Grup(i) => { let i = *i; self.grup_menusu(ac(m, "Aç"), i) }
            Hedef::Web(_) => ac(m, "Tarayıcıda aç"),
            Hedef::Hesap(_) => { let h = h.clone(); m.oge("Sonucu kopyala", simge::KOPYALA, "Enter", move |v, _| v.i.calistir(&h, false)) }
            Hedef::Dosya(d) => { let (y, z) = (d.yol.clone(), d.yol.clone()); ac(m, "Aç").oge("Klasöründe göster", simge::KLASOR_ACIK, "", move |v, _| { v.i.dis.klasorde(&y); kabuk::komut(Komut::PanelKapat) }).oge("Yolu kopyala", simge::KOPYALA, "", move |v, _| v.i.kopyala(&z, "Yol kopyalandı".into())) }
            _ => {
                let mut m = ac(m, "Aç");
                let (Some(yol), Some(u)) = (self.hedef_yolu(h), self.hedef_uyg(h)) else { return m };
                if !yol.starts_with("wbd:") { let k = k.clone(); m = m.oge("Yönetici olarak aç", simge::KALKAN, "Ctrl+Enter", move |v, _| if let Some(h) = k(&v.i) { v.i.calistir(&h, true) }); }
                if !u.exe.is_empty() && !yol.starts_with("wbd:") { let e = u.exe.clone(); m = m.oge("Dosya konumunu aç", simge::KLASOR_ACIK, "", move |v, _| { v.i.dis.klasorde(&e); kabuk::komut(Komut::PanelKapat) }); }
                let (s, ad) = (kabuk::sabitli(&u), u.ad.clone());
                m = m.ayrac().oge(if s { "Bardan kaldır" } else { "Bara sabitle" }, if s { simge::IGNE_KALDIR } else { simge::IGNE }, "", move |_, p| sabitle(u, p));
                let mut a = Menu::<P>::yeni();
                for (i, g) in self.gruplar.iter().enumerate().filter(|g| !g.1.yollar.contains(&yol)) { let (y, ad) = (yol.clone(), ad.clone()); a = a.oge(&g.ad, simge::KLASOR, "", move |v, _| v.i.gruba_ekle(i, &y, &ad)); }
                let y = yol.clone();
                m = m.alt("Gruba ekle", simge::KLASOR_EKLE, a.ayrac().oge("Yeni grup…", simge::EKLE, "", move |v, _| v.i.adla(AdNe::Yeni(y))));
                if let Sayfa::Grup(i) = self.sayfa { if self.sorgu.is_empty() { m = m.oge("Gruptan çıkar", simge::CIKAR, "", move |v, _| v.i.gruptan_cikar(i, &yol)) } }
                m
            }
        }
    }
    fn grup_menusu(&self, m: Menu<P>, i: usize) -> Menu<P> { m.oge("Adını değiştir", simge::ADLANDIR, "F2", move |v, _| v.i.adla(AdNe::Grup(i))).ayrac().oge("Grubu dağıt", simge::KLASOR, "", move |v, _| v.i.dagit(i)) }
    fn guc_menusu() -> Menu<P> {
        let yap = |g: Guc| move |v: &mut P, _: &Pencere| { let d = v.i.dis.clone(); kabuk::komut(Komut::PanelKapat); sonra(180, move || d.guc(g)); };
        Menu::<P>::yeni().oge("Kilitle", simge::KILIT, "", yap(Guc::Kilitle)).oge("Uyku", simge::AY, "", yap(Guc::Uyku)).oge("Oturumu kapat", simge::CIKIS, "", yap(Guc::OturumKapat)).ayrac().oge("Yeniden başlat", simge::YENILE, "", yap(Guc::Yeniden)).oge("Bilgisayarı kapat", simge::GUC, "", yap(Guc::Kapat))
    }

    // ---------- klavye
    /// Oklar en yakın komşuya; alttan / üstten taşınca None (yukarı taşma arama satırına döner).
    fn komsu(&self, i: usize, t: VIRTUAL_KEY) -> Option<usize> {
        let a = self.yer.get(i)?.k;
        match t {
            VK_LEFT => i.checked_sub(1),
            VK_RIGHT => (i + 1 < self.yer.len()).then_some(i + 1),
            _ => {
                let asagi = t == VK_DOWN;
                let ilgili = |k: &Kutu| if asagi { k.y >= a.alt_y() - 1.0 } else { k.alt_y() <= a.y + 1.0 };
                let satir = self.yer.iter().map(|y| y.k).filter(ilgili).map(|k| if asagi { k.y } else { -k.alt_y() }).min_by(f32::total_cmp)?;
                self.yer.iter().enumerate().filter(|(_, y)| ilgili(&y.k) && ((if asagi { y.k.y } else { -y.k.alt_y() }) - satir).abs() < 1.0).min_by(|x, y| (x.1.k.mx() - a.mx()).abs().total_cmp(&(y.1.k.mx() - a.mx()).abs())).map(|x| x.0)
            }
        }
    }
    fn sec(&mut self, i: Option<usize>, p: &Pencere) {
        self.secili = i;
        self.harf_istek = None;
        let no = sayfa_no(&self.sayfa, !self.sorgu.is_empty());
        match i.and_then(|i| self.yer.get(i).map(|y| (i, y))) {
            // ilk satırda bölüm başlığı da görünsün
            Some((i, y)) => { p.girdi(|g| { g.kaydir_getir(no, if i == 0 { 0.0 } else { y.k.y - 34.0 }, y.k.h + 42.0); g.odakla(yer_no(y.b, i)) }); self.duyur = true }
            None => { p.girdi(|g| g.kaydir_getir(no, 0.0, 1.0)); self.odak_ara() }
        }
    }
    fn tus(&mut self, t: VIRTUAL_KEY, ctrl: bool, shift: bool, p: &Pencere) -> bool {
        if t == VK_ESCAPE && self.tasinan.is_some() { self.tasima_iptal(); return true }
        if self.adlama.is_some() { match t { VK_RETURN => self.adlama_bitti(true), VK_ESCAPE => self.adlama_bitti(false), _ => return t == VK_TAB } return true }
        let odak = p.girdi(|g| g.odak()).unwrap_or(0);
        let yazida = odak == kimlik(ARA);
        let listede = self.secili.is_some_and(|i| self.yer.get(i).is_some_and(|y| yer_no(y.b, i) == odak));
        // düğmelerde (geri, güç) tuşlar araç takımının
        let bizde = yazida || listede || odak == 0;
        match t {
            VK_ESCAPE if self.sayfa != Sayfa::Ev && self.sorgu.is_empty() => self.sayfa_ac(Sayfa::Ev),
            VK_TAB if bizde && !ctrl => {
                let b = self.secili.filter(|_| listede || !self.sorgu.is_empty()).map(|i| self.yer[i.min(self.yer.len().max(1) - 1)..].first().map(|y| y.b)).unwrap_or(None);
                let yeni = if shift { b.and_then(|b| { let o = self.yer.iter().rev().find(|y| y.b < b)?.b; self.yer.iter().position(|y| y.b == o) }) } else { self.yer.iter().position(|y| b.is_none_or(|b| y.b > b)) };
                match yeni { Some(i) => self.sec(Some(i), p), None if shift && listede => self.sec(self.secili.filter(|_| !self.sorgu.is_empty()).map(|_| 0), p), None => { p.girdi(|g| g.odakla(kimlik(ARA))); if self.sorgu.is_empty() { self.secili = None } return false } }
            }
            VK_RETURN if bizde => if let Some(h) = self.secili.and_then(|i| self.yer.get(i)).map(|y| y.h.clone()) { self.calistir(&h, ctrl) },
            VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR | VK_HOME | VK_END if bizde => {
                if self.yer.is_empty() { return true }
                let yon = if matches!(t, VK_DOWN | VK_NEXT) { VK_DOWN } else { VK_UP };
                let y = match (t, self.secili) {
                    (VK_HOME, _) => Some(0), (VK_END, _) => Some(self.yer.len() - 1),
                    (VK_UP | VK_PRIOR, None) => None, (_, None) => Some(0),
                    (VK_NEXT | VK_PRIOR, Some(i)) => { let mut i = i; for _ in 0..6 { i = self.komsu(i, yon).unwrap_or(i) } Some(i) }
                    (_, Some(i)) => self.komsu(i, yon).or((yon == VK_DOWN).then_some(i)),
                };
                // aramada ilk satır hep seçili kalır; yukarı taşınca yazıya dönülür
                if y.is_none() && !self.sorgu.is_empty() { self.sec(Some(0), p); self.odak_ara() } else { self.sec(y, p) }
            }
            VK_LEFT | VK_RIGHT if listede => if self.sorgu.is_empty() { if let Some(y) = self.secili.and_then(|i| self.komsu(i, t)) { self.sec(Some(y), p) } } else { self.odak_ara() },
            VK_BACK if bizde => { if self.sorgu.pop().is_some() { self.sorgu_degisti() } self.odak_ara() }
            VK_F2 if matches!(self.sayfa, Sayfa::Grup(_)) && !listede => if let Sayfa::Grup(i) = self.sayfa { self.adla(AdNe::Grup(i)) },
            VK_F2 => if let Some(Hedef::Grup(i)) = self.secili.and_then(|i| self.yer.get(i)).map(|y| y.h.clone()) { self.adla(AdNe::Grup(i)) },
            VK_V if ctrl && !yazida => { self.odak_ara(); let s = p.posta::<P>(); pano::yazi_iste(move |y| if let Some(y) = y { s.gonder(move |v, _| { v.i.sorgu.push_str(y.lines().next().unwrap_or("")); v.i.sorgu_degisti(); v.i.odak_ara() }) }) }
            VK_APPS | VK_F10 if t == VK_APPS || shift => if let Some(y) = self.secili.and_then(|i| self.yer.get(i)) { self.menu(&y.h).ac_altinda(p, y.k.kay(self.liste.0.x, self.liste.0.y - self.liste.1)) },
            _ => return false,
        }
        true
    }

    // ---------- sürükleme
    fn tasima_iptal(&mut self) { if self.tasinan.take().is_some_and(|t| t.disarida) { kabuk::komut(Komut::SurukleIptal) } }
}
/// Bara sabitler / kaldırır; komut bu olaydan sonra işlenir, sayfa ondan sonra yenilenir.
fn sabitle(u: Uyg, p: &Pencere) { kabuk::komut(Komut::SabitDegis(u)); let p = p.clone(); sonra(30, move || p.yenile()); }

impl Icerik for BaslaticiIcerik {
    const AD: &'static str = "Başlatıcı";
    /// 600 × 640; alçak ekranda (ya da büyük ölçekte) bar ile ekran kenarı arasına sığar.
    fn boyut(&self) -> (f32, f32) {
        #[cfg(test)] if let Some(s) = self.sinir { return (s.0.min(600.0), s.1.min(640.0)) }
        let Some(p) = self.p.as_ref().filter(|_| !sinamada()) else { return (600.0, 640.0) };
        let ((_, _, w, _), (_, _, _, h)) = (p.ekran_px(), p.calisma_px());
        ((w as f32 / p.olcek() - 40.0).clamp(360.0, 600.0), (h as f32 / p.olcek() - 84.0).clamp(320.0, 640.0))
    }
    fn acildi(&mut self, p: &Pencere) {
        self.sabit = kabuk::sabitler();
        self.acilis += 1;
        // alınamayan simgeler bu açılışta yeniden denenir
        self.istenen.retain(|y| self.simgeler.contains_key(y));
        (self.adlama, self.tasinan, self.bekleyen) = (None, None, None);
        if self.ileti.as_ref().is_some_and(|i| i.an.is_some()) { self.ileti = None }
        p.girdi(|g| for a in [false, true] { g.kaydir_kur(sayfa_no(&Sayfa::Ev, a), 0.0) });
        self.sayfa_ac(Sayfa::Ev);
        self.simge_iste();
        let s = p.posta::<P>();
        self.dis.son_dosyalar(Box::new(move |l| s.gonder(move |v, _| if v.i.son != l { v.i.son = l; if v.i.sorgu.is_empty() { v.i.kirli = true; v.i.secili = None } })));
        self.dis.tazele();
    }
    fn kapandi(&mut self, p: &Pencere) {
        self.ara_no += 1; dizin::vazgec(); self.tasima_iptal();
        let (p, no) = (p.clone(), self.acilis);
        sonra(120_000, move || { p.ile::<P, _>(|v, _| if v.i.acilis == no { v.i.birak() }); });
    }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) { self.sayfayi_ciz(c, k) }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Odak(false) => { self.tasima_iptal(); false }
            // odak satırdayken yazmaya başlanınca arama sürer
            Olay::Yazi(k) if !k.is_control() && self.adlama.is_none() && !(*k == ' ' && self.sorgu.is_empty()) => { self.sorgu.push(*k); self.sorgu_degisti(); self.odak_ara(); true }
            Olay::Tus { tus, ctrl, shift, alt: false, .. } => self.tus(VIRTUAL_KEY(*tus), *ctrl, *shift, p),
            _ => false,
        }
    }
}
