//! Barın çizimi ve etkileşimi.
//!
//! Tek çizgi, tek ışık: barın üst kenarı ufuk çizgisidir. Üstündeki ışık gerçek güneşin (gece ayın) yolunu soldan sağa izler ve camın
//! kenarını aydınlatır. Çizgi imlecin altında hafifçe kabarır; paneller bu çizginin yükselmesiyle açılır (`panel.rs`). Bar gizlenince
//! çizgi ekranın kenarında kalır. Işık tutulup çekilirse bütün masa o saate gider.
//! Yerleşim yönden bağımsız "u, v" ile yapılır: u çizgi boyunca, v çizgiden içeri; `Yon` ekrana çevirir.
use super::{model::{self, *}, panel, tasinan};
pub use crate::sistem::medya::MedyaDurum;
use crate::{ayarlar, cekirdek::*, gok, klasor};
use windows_numerics::Vector2;

/// Bardaki bir öğe ve o anki durumu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Oge {
    pub u: Uyg, pub sabitli: bool,
    /// Açık pencereleri (en son kullanılan önce).
    pub pencereler: Vec<isize>,
    pub etkin: bool,
    /// Dikkat istedi (başlama anı): üç kez atar, sonra sabit renkte bekler.
    pub dikkat: Option<f64>,
    /// Tıklandı, penceresi bekleniyor (başlama anı).
    pub aciliyor: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Gosterge { pub yuzde: u8, pub renk: Renk, /** "Pil: %62, şarj oluyor" */ pub ipucu: String }

#[derive(Clone, Debug, PartialEq)]
pub enum Eylem {
    /// Panel açan düğmeler: çizgideki yerleri (u).
    Baslatici(f32), Denetim(f32), Klasor(usize, f32),
    Ayarlar, Cik,
    /// Uygulamayı aç (kapalıysa) ya da penceresini getir / küçült.
    Ac(usize), YeniPencere(Uyg),
    PencereyiKapat(isize), Medya(i8),
    /// Bardan masaüstüne çıkar.
    Masaustune(Uyg), /** sabitli öğe sürüklenmeye başladı */ Tasiniyor(Uyg),
    /// Sabitlenenler değişti: kaydet ve öğeleri yeniden kur.
    Sabitler(String),
    /// İmleç açık bir uygulamada durdu / ayrıldı.
    Onizle(usize, f32), OnizleBirak,
    GorevCubugu, Acilis, KlasorAdi(String), MasaustuGoster, BildirimMerkezi,
    /// Gizli görev çubuğunu (saatin yanındaki simgeler) bir kullanımlık getir.
    BildirimSimgeleri,
    /// Gizliyken kenara dokunuldu / bar üstünden çıkıldı.
    Belir, Cekil,
    /// İmleç göstergede: en çok tüketenler sorulsun.
    GostergeSor,
}

/// 0 alt, 1 üst, 2 sol, 3 sağ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Yon { pub konum: u8, /** çizginin pencere içinde başladığı yer */ pub bas: f32 }
/// Çizginin dışında (kabarma, sürüklenen simge), ekran kenarında ve barın iki ucunda bırakılan pay.
pub const PAY: f32 = 34.0;
pub const KENAR: f32 = 8.0;
pub const UC: f32 = 22.0;
pub const KALIN: f32 = 58.0;
/// Gövde köşesi.
pub const KOSE: f32 = 20.0;
const HUCRE: f32 = 50.0;
const SIMGE: f32 = 34.0;

impl Yon {
    pub fn yeni(konum: u8) -> Yon { Yon { konum, bas: UC } }
    pub fn dikey(self) -> bool { self.konum >= 2 }
    /// Pencere boyutu: bar uzunluğu ve kalınlığından.
    #[cfg(test)]
    pub fn pencere(self, l: f32, t: f32) -> (f32, f32) { let (a, b) = (l + 2.0 * UC, t + PAY + KENAR); if self.dikey() { (b, a) } else { (a, b) } }
    pub fn xy(self, t: f32, u: f32, v: f32) -> Vector2 {
        let u = u + self.bas;
        match self.konum { 0 => n(u, PAY + v), 1 => n(u, KENAR + t - v), 2 => n(KENAR + t - v, u), _ => n(PAY + v, u) }
    }
    fn kutu(self, t: f32, u: f32, v: f32, du: f32, dv: f32) -> Kutu { let (a, b) = (self.xy(t, u, v), self.xy(t, u + du, v + dv)); kutu(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs()) }
    /// Pencere noktasından (u, v).
    fn uv(self, t: f32, p: Vector2) -> (f32, f32) { let b = self.bas; match self.konum { 0 => (p.x - b, p.y - PAY), 1 => (p.x - b, KENAR + t - p.y), 2 => (p.y - b, KENAR + t - p.x), _ => (p.y - b, p.x - PAY) } }
    /// Çizgiden dışarı doğru birim yön.
    fn disari(self) -> (f32, f32) { match self.konum { 0 => (0.0, -1.0), 1 => (0.0, 1.0), 2 => (1.0, 0.0), _ => (-1.0, 0.0) } }
}

/// Işığın aydınlattığı ufuk çizgisi.
pub fn isikli_cizgi(c: &Ciz, y: &Yol, m: Vector2, g: &gok::Gok) { c.yol_isik_ciz(y, 1.5, m, 460.0, 460.0, &[(0.0, g.isik), (0.12, g.isik.alfa(0.80)), (0.45, Renk::BEYAZ.alfa(0.30)), (1.0, Renk::BEYAZ.alfa(0.16))]) }
/// Çizginin üstünde yatan ışık: ufukta kısa ve sıcak, tepede uzun ve solgun.
pub fn isik_huzmesi(c: &Ciz, a: Vector2, b: Vector2, m: Vector2, yaricap: f32, g: &gok::Gok) {
    let y = Yol::kur(|k| { k.git(a.x, a.y); k.cizgi(b.x, b.y) });
    c.yol_isik_ciz(&y, 3.0, m, yaricap, yaricap, &[(0.0, g.isik.karis(Renk::BEYAZ, 0.35)), (0.35, g.isik.alfa(0.85)), (1.0, g.isik.alfa(0.0))]);
}

struct Surukle { u: Uyg, kaynak: Option<usize>, yer: Vector2, /** araya girilecek yer */ ara: usize, /** üstüne bırakılınca klasör olacak öğe ve başlama anı */ birles: Option<(usize, f64)> }

pub struct BarGorunum {
    pub ogeler: Vec<Oge>, pub medya: Option<MedyaDurum>, pub gosterge: Option<Gosterge>,
    pub yon: Yon,
    /// 0 cam, 1 tam şeffaf, 2 buzlu cam (duvar kâğıdının bulanığı `buzlu`dan).
    pub kip: u8, pub saydam: f32, pub buzlu: Option<Resim>,
    /// Barın arkasındaki duvar kâğıdının parlaklığı (0-1): açık kâğıtta gövde, yazı okunacak kadar koyulaşır.
    pub zemin: [f32; 64],
    pub wifi: Simge, pub ses: Simge,
    /// Masaüstü saati örtülüyken barda saat gösterilir.
    pub saat: bool,
    pub cubuk_gizli: bool, pub acilis: bool, pub baslatici_acik: bool,
    /// Yalnız çizgi görünür: kaplanmış pencerede bar çekilir. `cizgi`: çekilince çizgi kenarda kalsın.
    pub cekili: bool, pub cizgi: bool,
    /// Barın sığabileceği en uzun ölçü (DIP).
    pub en_uzun: f32,
    /// Açık panelin istediği en az uzunluk: kısa bar panel açılınca uzar, boşluk ortada kalır.
    pub en_az: f32,
    pub eylem: Box<dyn FnMut(Eylem, &Pencere)>,
    halkalar: Vec<(f32, f64)>,
    surukle: Option<Surukle>, /** önceki karede çizilen öğeler: yenisi belirerek gelir */ gorulen: Vec<u64>,
    bekleyen: Option<(usize, f64)>, onizlenen: Option<usize>, /** tıklandı, imleç hâlâ üstünde */ tiklanan: Option<usize>,
    /// Güneş çekiliyor: başladığı andaki masa saati farkı.
    cekiliyor: bool, /** bırakıldı, yaylanıp dönüyor (başkasının çekişine karışmasın) */ donuyor: bool, icerde: bool, dalga: f32, soruldu: f64, /** göstergenin son hedefi */ seviye: f32,
}

/// Bar üzerindeki parçaların u konumları.
struct Yerlesim { o: f32, uzun: f32, /** içeriğin kendi uzunluğu */ ic: f32, ogeler: f32, medya: f32, medya_en: f32, gosterge: f32, saat: f32, denetim: f32 }

impl BarGorunum {
    pub fn yeni(eylem: impl FnMut(Eylem, &Pencere) + 'static) -> BarGorunum {
        BarGorunum { ogeler: vec![], medya: None, gosterge: None, yon: Yon::yeni(0), kip: 0, saydam: 0.10, buzlu: None, zemin: [0.0; 64], wifi: simge::WIFI, ses: simge::SES, saat: false, cubuk_gizli: true, acilis: false, baslatici_acik: false, cekili: false, cizgi: true, en_uzun: 1600.0, en_az: 0.0, eylem: Box::new(eylem), halkalar: vec![], surukle: None, gorulen: vec![], bekleyen: None, onizlenen: None, tiklanan: None, cekiliyor: false, donuyor: false, icerde: false, dalga: 0.0, soruldu: -9.0, seviye: 0.0 }
    }
    fn yerlesim(&self) -> Yerlesim {
        let dik = self.yon.dikey();
        let g = if self.gosterge.is_some() { HUCRE } else { 0.0 };
        let st = if self.saat { if dik { 40.0 } else { 58.0 } } else { 0.0 };
        let d = 66.0;
        let bosluk = 13.0;
        let gerisi = 8.0 + HUCRE + bosluk + self.ogeler.len() as f32 * HUCRE + if self.ogeler.is_empty() { 0.0 } else { bosluk } + g + st + d + 8.0;
        // yer darsa (1366×768'de çok program) her şey küçülmeden önce çalan parça yalnız kapağına iner
        let m = self.medya.as_ref().map_or(0.0, |_| if dik || gerisi + 250.0 + bosluk > self.en_uzun { HUCRE } else { 250.0 });
        let ham = gerisi + if m > 0.0 { m + bosluk } else { 0.0 };
        let o = (self.en_uzun / ham).min(1.0);
        let ogeler = (8.0 + HUCRE + bosluk) * o;
        let uzun = (ham * o).max(self.en_az.min(self.en_uzun));
        let medya = ogeler + (self.ogeler.len() as f32 * HUCRE + if self.ogeler.is_empty() { 0.0 } else { bosluk }) * o;
        let gosterge = medya + if m > 0.0 { (m + bosluk) * o } else { 0.0 };
        Yerlesim { o, uzun, ic: ham * o, ogeler, medya, medya_en: m * o, gosterge, saat: gosterge + g * o, denetim: gosterge + (g + st) * o }
    }
    /// Konumlar içeriğin başına göredir; bar içerikten uzunsa (panel için uzadı) içerik ortada durur: `kay` kadar içeride başlar.
    fn kaydir(y: Yerlesim, kay: f32) -> Yerlesim { Yerlesim { ogeler: y.ogeler + kay, medya: y.medya + kay, gosterge: y.gosterge + kay, saat: y.saat + kay, denetim: y.denetim + kay, ..y } }
    /// İçeriğe göre pencere boyutu (DIP): sınama sahnesi barı tam boyunda açar.
    #[cfg(test)]
    pub fn boyut(&self) -> (f32, f32) { let y = self.yerlesim(); self.yon.pencere(y.uzun, KALIN * y.o) }
    /// Çizginin başlangıcı (`uz` uzunluğundaki pencerede) ve uzunluğu: paneller buna bağlanır.
    pub fn cizgi_yeri(&self, pencere_uz: f32) -> (Vector2, f32) { let y = self.yerlesim(); (Yon { bas: (pencere_uz - y.uzun) / 2.0, ..self.yon }.xy(KALIN * y.o, 0.0, 0.0), y.uzun) }

    fn yap(&mut self, e: Eylem, p: &Pencere) { let mut f = std::mem::replace(&mut self.eylem, Box::new(|_, _| {})); f(e, p); self.eylem = f }
    pub fn sabitler(&self) -> Vec<Uyg> { self.ogeler.iter().filter(|o| o.sabitli).map(|o| o.u.clone()).collect() }
    /// Sabitlenenleri değiştirir, öğeleri hemen günceller, kaydı ister.
    fn sabit_degis(&mut self, p: &Pencere, f: impl FnOnce(&mut Vec<Uyg>)) {
        let mut l = self.sabitler();
        f(&mut l);
        // programı bilinmeyen pencerenin sabitlenecek bir yolu yoktur
        let olur = |u: &Uyg| !u.yol.starts_with("pencere:");
        for k in &mut l { k.uyeler.retain(olur) }
        l.retain(|u| olur(u) && (!u.klasor() || !u.uyeler.is_empty()));
        let m = model::yaz(&l);
        // öğeler yeniden kurulana kadar yerel sıra geçerli
        let eski = std::mem::take(&mut self.ogeler);
        let bul = |u: &Uyg| eski.iter().find(|o| o.u.ayni(u)).cloned();
        let mut y: Vec<Oge> = l.into_iter().map(|u| { let o = bul(&u).unwrap_or_default(); Oge { u, sabitli: true, ..o } }).collect();
        for o in eski { if !o.pencereler.is_empty() && !y.iter().any(|x| x.u.ayni(&o.u)) { y.push(Oge { sabitli: false, ..o }) } }
        self.ogeler = y;
        self.yap(Eylem::Sabitler(m), p);
    }

    /// Başka pencereden sürüklenen (denetim merkezi, başlatıcı; Gezgin'den dosya: `u` boş, resmini Windows çizer) barın üstünde mi?
    /// Yer pencere koordinatında; None: ayrıldı. Dönen: bir şey değişti mi.
    pub fn disaridan(&mut self, u: &Uyg, yer: Option<Vector2>) -> bool {
        match (&mut self.surukle, yer) {
            (Some(s), _) if s.kaynak.is_some() => false, // bardaki kendi sürüklemesine karışmaz
            (None, None) => false,
            (s, None) => { *s = None; true }
            (Some(s), Some(y)) => { let d = s.yer != y || s.u.yol != u.yol; s.yer = y; if s.u.yol != u.yol { s.u = u.clone() } d }
            (s, Some(y)) => { *s = Some(Surukle { u: u.clone(), kaynak: None, yer: y, ara: self.ogeler.len(), birles: None }); true }
        }
    }
    /// Bir öğe tutulmuş sürükleniyor.
    pub fn surukluyor(&self) -> bool { self.surukle.is_some() }
    /// Başka panelden sürüklenmekte olan.
    pub fn disaridan_gelen(&self) -> Option<Uyg> { self.surukle.as_ref().filter(|s| s.kaynak.is_none()).map(|s| s.u.clone()) }
    /// Dışarıdan sürüklenen bırakıldı.
    pub fn disaridan_birak(&mut self, p: &Pencere) { if let Some(s) = self.surukle.take() { self.birak(s, p) } }
    /// Gezgin'den bırakılan dosya, program ve klasörler: hepsi bırakılan yere, kendi sıralarıyla.
    pub fn dosya_birak(&mut self, l: Vec<Uyg>, yer: Vector2, p: &Pencere) {
        self.disaridan(&Uyg::default(), Some(yer));
        let y = self.yerlesim();
        self.yeri_bul(y.ogeler + (y.uzun - y.ic) / 2.0, y.o, zaman());
        if let Some(s) = self.surukle.take_if(|s| s.kaynak.is_none()) { for u in l.into_iter().rev() { self.birak(Surukle { u, kaynak: None, ..s }, p) } }
    }
    /// Sürüklenenin altındaki yer: araya mı girecek, hangi öğeyle birleşecek? `ogeler`: ilk hücrenin başı (u).
    fn yeri_bul(&mut self, ogeler: f32, o: f32, z: f64) {
        let Some(s) = &mut self.surukle else { return };
        let h = (self.yon.uv(KALIN * o, s.yer).0 - ogeler) / (HUCRE * o);
        let hedef = (h.max(0.0) as usize).min(self.ogeler.len().saturating_sub(1));
        // hücrenin orta bölümünde: birleştir (klasör); kenarlarında: araya gir
        let birles = (h >= 0.0 && h < self.ogeler.len() as f32 && (0.30..0.70).contains(&(h - hedef as f32)) && Some(hedef) != s.kaynak && !s.u.klasor() && self.ogeler[hedef].sabitli).then_some(hedef);
        s.birles = match (birles, s.birles) { (Some(a), Some((b, t0))) if a == b => Some((b, t0)), (Some(a), _) => Some((a, z)), _ => None };
        s.ara = ((h + 0.5).max(0.0) as usize).min(self.ogeler.len());
    }
    fn birak(&mut self, s: Surukle, p: &Pencere) {
        // klasör olmayan bir öğeyle birleşme için yarım saniye beklemek gerekir; o ana kadar araya girme sayılır
        if let Some((i, _)) = s.birles.filter(|(i, t0)| self.ogeler.get(*i).is_some_and(|o| o.u.klasor() || zaman() - t0 >= 0.5)) {
            let h = self.ogeler[i].u.clone();
            if h.klasor() { self.sabit_degis(p, |l| klasore(l, &s.u, Some(&h.yol))) }
            else { self.sabit_degis(p, |l| { if !sabitli(l, &h) { l.push(h.clone()) } klasore(l, &h, None); let k = l.iter().find(|x| x.klasor() && sabitli(&x.uyeler, &h)).map(|k| k.yol.clone()); if let Some(k) = k { klasore(l, &s.u, Some(&k)) } }) }
            return;
        }
        // araya bırakma: sıradaki öğenin yerine
        let sira: Vec<Uyg> = self.ogeler.iter().enumerate().filter(|(i, o)| o.sabitli && Some(*i) != s.kaynak).map(|(_, o)| o.u.clone()).collect();
        let once = self.ogeler.iter().enumerate().filter(|(i, o)| o.sabitli && Some(*i) != s.kaynak && *i < s.ara).count();
        // sabitli öğe sırasından zaten çıkarıldı: aynı programın öbür kısayolu (ikinci tarayıcı profili) onunla birlikte silinmesin
        let yerinde = s.kaynak.is_some_and(|k| self.ogeler[k].sabitli);
        self.sabit_degis(p, |l| { *l = sira; if !yerinde { l.retain(|x| !x.ayni(&s.u)); for k in l.iter_mut() { k.uyeler.retain(|x| !x.ayni(&s.u)) } } let i = once.min(l.len()); l.insert(i, s.u); l.retain(|x| !x.klasor() || !x.uyeler.is_empty()) });
    }

    fn oge_menusu(&self, i: usize) -> Menu<BarGorunum> {
        let o = &self.ogeler[i];
        let u = o.u.clone();
        if u.klasor() {
            let (a, b) = (u.yol.clone(), u.yol);
            return Menu::yeni().baslik(&u.ad).oge("Ad ver…", simge::KALEM, "", move |v: &mut BarGorunum, p| v.yap(Eylem::KlasorAdi(a), p)).oge("Klasörü dağıt", simge::KLASOR_ACIK, "", move |v, p| v.sabit_degis(p, |l| klasorden(l, &b, None)));
        }
        let mut m = Menu::<BarGorunum>::yeni().baslik(&u.ad);
        if u.yol.starts_with("pencere:") { let l = o.pencereler.clone(); return m.oge("Pencereyi kapat", simge::KAPAT, "", move |v, p| for h in l { v.yap(Eylem::PencereyiKapat(h), p) }).tehlikeli() }
        if !o.pencereler.is_empty() && !u.yol.starts_with("wbd:") { let x = u.clone(); m = m.oge("Yeni pencere", simge::YENI_PENCERE, "Orta tık", move |v, p| v.yap(Eylem::YeniPencere(x), p)).ayrac() }
        let x = u.clone();
        m = m.oge(if o.sabitli { "Sabitlemeyi kaldır" } else { "Bara sabitle" }, if o.sabitli { simge::IGNE_KALDIR } else { simge::IGNE }, "", move |v, p| v.sabit_degis(p, |l| degistir(l, &x)));
        if o.sabitli && u.masaya_cikar() { let x = u.clone(); m = m.oge("Masaüstüne çıkar", simge::MASAUSTU, "", move |v, p| v.yap(Eylem::Masaustune(x), p)) }
        let mut alt = Menu::<BarGorunum>::yeni();
        for k in self.ogeler.iter().filter(|o| o.u.klasor()) { let (x, y) = (u.clone(), k.u.yol.clone()); alt = alt.oge(&format!("“{}”", k.u.ad), simge::KLASOR, "", move |v, p| v.sabit_degis(p, |l| klasore(l, &x, Some(&y)))) }
        let x = u.clone();
        m = m.alt("Klasöre koy", simge::KLASOR, alt.ayrac().oge("Yeni klasör", simge::KLASOR_EKLE, "", move |v, p| v.sabit_degis(p, |l| klasore(l, &x, None))));
        if !o.pencereler.is_empty() {
            let l = o.pencereler.clone();
            m = m.ayrac().oge(if l.len() > 1 { "Bütün pencereleri kapat" } else { "Pencereyi kapat" }, simge::KAPAT, "", move |v, p| for h in l { v.yap(Eylem::PencereyiKapat(h), p) }).tehlikeli();
        }
        m
    }
    fn bar_menusu(&self) -> Menu<BarGorunum> {
        Menu::yeni().oge("Masaüstünü göster", simge::MASAUSTU, "Win+D", |v: &mut BarGorunum, p| v.yap(Eylem::MasaustuGoster, p)).oge("Bildirim merkezi", simge::ZIL, "", |v, p| v.yap(Eylem::BildirimMerkezi, p))
            .oge_ise(self.cubuk_gizli, "Bildirim simgeleri", simge::UST, "", |v, p| v.yap(Eylem::BildirimSimgeleri, p)).ayrac()
            .oge("Ayarlar…", simge::AYAR, "", |v, p| v.yap(Eylem::Ayarlar, p))
            .oge(if self.cubuk_gizli { "Windows görev çubuğunu göster" } else { "Windows görev çubuğunu gizle" }, simge::PENCERE, "", |v, p| v.yap(Eylem::GorevCubugu, p))
            .oge_ise(self.acilis || !ayar::gecici_kopya(), "Windows ile başlat", self.acilis, "", |v, p| v.yap(Eylem::Acilis, p)).ayrac()
            .oge("Çıkış", simge::CIKIS, "", |v, p| v.yap(Eylem::Cik, p))
    }
}

/// Çizginin o noktadaki yükselmesi (DIP, dışarı artı).
struct Dalga<'a> { m: f32, boy: f32, halkalar: &'a [(f32, f64)], z: f64, uzun: f32 }
impl Dalga<'_> {
    fn kabarma(&self, u: f32) -> f32 { let d = (u - self.m) / 44.0; self.boy * (-0.5 * d * d).exp() }
    fn halka(&self, u: f32) -> f32 {
        self.halkalar.iter().map(|(u0, t0)| {
            let (t, d) = ((self.z - t0) as f32, (u - u0).abs());
            if d > t * 420.0 + 6.0 { return 0.0 }
            3.0 * (-t * 7.5).exp() * (d * 0.10 - t * 21.0).sin() * (-d * 0.012).exp()
        }).sum()
    }
    /// Uçlarda söner: köşe yayları bozulmaz.
    fn y(&self, u: f32) -> f32 { let k = ((u - KOSE).min(self.uzun - KOSE - u) / 26.0).clamp(0.0, 1.0); (self.kabarma(u) + self.halka(u)) * k * k * (3.0 - 2.0 * k) }
    fn durgun(&self) -> bool { self.boy < 0.05 && self.halkalar.is_empty() }
}

/// Uygulamanın işareti: ufuk çizgisi ve üstünde boş yay; başlatıcı açılınca yay dolar.
pub fn ufuk_isareti(c: &Ciz, k: Kutu, dolu: f32, renk: Renk) {
    let b = k.w.min(k.h);
    let (x, y, r) = (k.mx(), c.px(k.my() + b * 0.14), b * 0.25);
    let kal = (b * 0.062).max(1.6);
    let yarim = Yol::kur(|p| { p.git(x - r, y); p.yay(r, r, 0.0, false, true, x + r, y) });
    c.yol_ciz(&yarim, renk, kal);
    if dolu > 0.01 { let q = r * dolu; let d = Yol::kur(|p| { p.git(x - q, y); p.yay(q, q, 0.0, false, true, x + q, y); p.kapat() }); c.yol_doldur(&d, renk) }
    c.cizgi(n(x - b * 0.42, y), n(x + b * 0.42, y), renk, kal);
}

/// Yerleşik kısayol simgesi: renkli yuvarlak karo.
pub fn karo(c: &Ciz, k: Kutu, s: Simge, renk: Renk, opak: f32) {
    let r = k.w * 0.27;
    c.gecis_dikey(k, r, &[(0.0, renk.karis(Renk::BEYAZ, 0.12).alfa(opak)), (1.0, renk.karis(Renk::SIYAH, 0.12).alfa(opak))]);
    c.simge(k.ic(k.w * 0.24), s, Renk::BEYAZ.alfa(opak));
}
/// Öğenin simgesini çizer: program simgesi, yerleşik karo, klasör (ilk dört üye) ya da baş harf.
pub fn oge_ciz(c: &Ciz, k: Kutu, u: &Uyg, opak: f32) {
    if u.klasor() && ayarlar::klasor() > 0 {
        let f = klasor::ciz(c, k, ayarlar::klasor(), true, None, opak);
        for (x, y) in u.uyeler.iter().zip(klasor::yuvalar(c, f)) { oge_ciz(c, y, x, opak) }
    } else if u.klasor() {
        c.dolgu(k, k.w * 0.27, Renk::BEYAZ.alfa(0.17 * opak));
        let (b, p) = (k.w * 0.34, k.w * 0.12);
        for (i, x) in u.uyeler.iter().take(4).enumerate() { oge_ciz(c, c.px_kutu(kutu(k.x + p + (i % 2) as f32 * (b + k.w * 0.08), k.y + p + (i / 2) as f32 * (b + k.w * 0.08), b, b)), x, opak) }
    } else if let Some((_, _, s, r)) = kisayol(&u.yol) { karo(c, k, *s, Renk::h(*r), opak) }
    else if let Some(r) = &u.simge { c.resim(k, r, opak) }
    else { c.dolgu(k, k.w * 0.27, t().secili.alfa(opak)); c.yazi(k, &match u.ad.chars().next().unwrap_or('?') { 'i' => "İ".to_string(), h => h.to_uppercase().to_string() }, yz(k.h * 0.5).kalin(600).orta().renk(t().yazi.alfa(opak))); }
}

/// Beyaz yazının (4,5:1) bu parlaklıktaki duvar kâğıdında okunması için gövdenin en az opaklığı; koyu kâğıtta 0.
/// Şeffaf stilde gövde ancak simgeler de seçilmez olunca (3:1 altı) gelir: orta tonlu kâğıtta seçilen görünüm bozulmaz.
pub fn govde_tabani(zemin: f32, panel: Renk, seffaf: bool) -> f32 {
    let z = Renk { r: zemin, g: zemin, b: zemin, a: 1.0 };
    if seffaf && Renk::BEYAZ.karsitlik(z) >= 3.0 { return 0.0 }
    (0..20).map(|i| i as f32 * 0.05).find(|a| Renk::BEYAZ.karsitlik(z.karis(panel, *a)) >= 4.5).unwrap_or(1.0)
}
/// Kenarın (`Duvar::serit`) barın altında kalan bölümündeki en açık yer; `a`, `b`: barın uçları (0-1).
fn en_acik(z: &[f32; 64], a: f32, b: f32) -> f32 { let i = |v: f32| (v * 64.0).clamp(0.0, 63.0) as usize; z[i(a)..=i(b).max(i(a))].iter().fold(0.0, |m, l| m.max(*l)) }
/// Üstündeki beyaz sayı okunacak kadar koyu su: barın gövdesi ne kadar saydam olursa olsun.
fn sivi(mut r: Renk) -> Renk { while Renk::BEYAZ.karsitlik(r) < 5.0 { r = r.karis(Renk::SIYAH, 0.05) } r.alfa(0.92) }

/// Cam küre içinde su seviyesi: pil, bellek, işlemci.
fn kure(c: &mut Ciz, m: Vector2, r: f32, g: &Gosterge, id: u64, son: &mut f32) {
    let h = g.yuzde as f32 / 100.0;
    let fark = (h - std::mem::replace(son, h)).abs();
    if fark > 0.0 && fark < 0.1 { c.gi.yay_kur(id, h) } // işlemci iki saniyede bir değişir: küçük oynama için canlandırma yok
    let v = c.yaylan(id, h, 200.0).clamp(0.0, 1.0);
    c.daire(m, r, Renk::BEYAZ.alfa(0.08));
    let su_renk = sivi(g.renk);
    let ic = r - 1.5;
    if v > 0.02 {
        let y = ic * (1.0 - 2.0 * v);
        let x = (ic * ic - y * y).max(0.0).sqrt();
        if v >= 0.985 { c.daire(m, ic, su_renk) } else {
            let a = (x * 0.14).min(1.6);
            let su = Yol::kur(|p| { p.git(m.x - x, m.y + y); p.egri(m.x - x * 0.45, m.y + y - a * 2.2, m.x + x * 0.35, m.y + y + a * 2.2, m.x + x, m.y + y); p.yay(ic, ic, 0.0, v > 0.5, true, m.x - x, m.y + y); p.kapat() });
            c.yol_doldur(&su, su_renk);
        }
    }
    c.yazi(kutu(m.x - r, m.y - r, 2.0 * r, 2.0 * r), &g.yuzde.to_string(), yz(r * 0.80).baslik().kalin(600).orta());
}

fn sure(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }

impl Gorunum for BarGorunum {
    fn ciz(&mut self, c: &mut Ciz) {
        let y = self.yerlesim();
        // bar pencerenin ortasındadır; program açılıp kapandıkça iki yana yumuşakça uzar, kısalır (pencere boyutu değişmez)
        let uz = c.yaylan(kimlik("uzun"), y.uzun, 420.0);
        // uzayan bar iki ucundan uzar: içerik (az önce tıklanan düğme de) ekranda yerinden oynamaz, kümelerin arası açılmaz
        // içerik değişince (program açıldı, parça bitti) simgeler sıçramaz: sol küme sol uçla, sağ küme sağ uçla birlikte yürür
        let ort = (uz - c.yaylan(kimlik("ic"), y.ic, 420.0)) / 2.0;
        let sag_kay = c.yaylan(kimlik("sag-u"), y.gosterge, 420.0) - y.gosterge;
        let medya_kay = c.yaylan(kimlik("medya-x"), y.medya, 420.0) - y.medya;
        let y = Self::kaydir(y, ort);
        let y = Yerlesim { medya: y.medya + medya_kay, gosterge: y.gosterge + sag_kay, saat: y.saat + sag_kay, denetim: y.denetim + sag_kay, ..y };
        self.yon.bas = c.px((if self.yon.dikey() { c.alan.h } else { c.alan.w } - uz) / 2.0);
        let yon = self.yon;
        let (o, tk) = (y.o, KALIN * y.o);
        let p = c.p.clone();
        let z = c.zaman;
        if !self.cekili { c.fareyi_izle() } // yalnız çizgi görünürken dalga yok
        let b = |x: f32| x * o;
        let dr = b(KOSE);

        // ---------- güneşi çekme: bırakınca yaylanıp yerine döner
        let geri = c.yaylan(kimlik("cekim"), if self.cekiliyor { gok::kayma() as f32 } else { 0.0 }, 90.0);
        if self.donuyor { gok::kaydir(geri as i64); if geri as i64 == 0 { self.donuyor = false } }
        let g = gok::simdi();

        // ---------- çekilme: bar iner, çizgi ekran kenarında kalır
        let cek = c.yaylan(kimlik("cek"), self.cekili as u8 as f32, if self.cekili { 420.0 } else { 700.0 }).clamp(0.0, 1.0);
        let (dx, dy) = yon.disari();
        let in_ = cek * (tk + KENAR - 1.5);
        let kay = n(-dx * in_, -dy * in_);

        // ---------- dalga
        let govde = yon.kutu(tk, 0.0, 0.0, uz, tk + KENAR); // ekran kenarına kadar: imleç kenara yapışınca da tıklasın
        let yer = c.fare().map(|f| yon.uv(tk, f));
        let icerde = yer.is_some_and(|(u, v)| u > 0.0 && u < uz && v > -10.0) && self.surukle.is_none() && !self.cekili;
        let (hu, _) = yer.unwrap_or((uz / 2.0, 0.0));
        if icerde && !self.icerde { c.gi.yay_kur(kimlik("dalga-m"), hu) }
        self.icerde = icerde;
        if icerde { self.dalga = c.yaylan(kimlik("dalga-m"), hu, 680.0) } // imleç çıkınca dalga olduğu yerde söner
        let m = self.dalga.clamp(0.0, uz);
        let boy = 25.0 * c.yaylan_sonum(kimlik("dalga-b"), if icerde { b(6.0) } else { 0.0 } / 25.0, 256.0, 0.75).max(0.0); // 1/25: yay 0,1 DIP'in altında biter, görünmeyen sonu çizilmez
        self.halkalar.retain(|(_, t0)| z - t0 < 0.45); // sonrası 0,1 DIP'ten az
        if !self.halkalar.is_empty() { c.surdur() }
        let halkalar = if c.gi.sakin { vec![] } else { self.halkalar.clone() };
        let d = Dalga { m, boy, halkalar: &halkalar, z, uzun: uz };

        // ---------- gövde
        let xy = |u: f32, v: f32| { let q = yon.xy(tk, u, v); n(q.x + kay.x, q.y + kay.y) };
        let kut = |u: f32, v: f32, du: f32, dv: f32| yon.kutu(tk, u, v, du, dv).kay(kay.x, kay.y);
        let saat = matches!(yon.konum, 0 | 3) != yon.dikey();
        let ust = |k: &mut ciz::YolKurucu, a: f32, e: f32| { // çizginin [a, e) parçası
            if d.durgun() { let q = xy(e, 0.0); k.cizgi(q.x, q.y); return }
            let mut u = a + 4.0;
            while u < e { let q = xy(u, -d.y(u)); k.cizgi(q.x, q.y); u += 4.0 }
            let q = xy(e, -d.y(e)); k.cizgi(q.x, q.y);
        };
        let yay = |k: &mut ciz::YolKurucu, u: f32, v: f32| { let q = xy(u, v); k.yay(dr, dr, 0.0, false, saat, q.x, q.y) };
        let bicim = Yol::kur(|k| { let a = xy(0.0, dr); k.git(a.x, a.y); yay(k, dr, 0.0); ust(k, dr, uz - dr); yay(k, uz, dr); let e = xy(uz, tk - dr); k.cizgi(e.x, e.y); yay(k, uz - dr, tk); let e = xy(dr, tk); k.cizgi(e.x, e.y); yay(k, 0.0, tk - dr); k.kapat() });
        // açık panelin altında çizgi yoktur: panelin kenarı odur
        let acik = panel::acik().filter(|a| a.2 > 0.02);
        let kenar = Yol::kur(|k| {
            let bas = xy(0.0, dr);
            match acik {
                None => { k.git(bas.x, bas.y); yay(k, dr, 0.0); ust(k, dr, uz - dr); yay(k, uz, dr) }
                Some((a, e, _)) => {
                    if a - 16.0 > dr - 1.0 { k.git(bas.x, bas.y); yay(k, dr, 0.0); ust(k, dr, (a - 16.0).max(dr)) }
                    if e + 16.0 < uz - dr + 1.0 { let q = xy((e + 16.0).min(uz - dr), 0.0); k.git(q.x, q.y); ust(k, (e + 16.0).min(uz - dr), uz - dr); yay(k, uz, dr) }
                }
            }
        });
        let gunes_u = dr + (uz - 2.0 * dr) * g.yol;
        let gn = xy(gunes_u, -d.y(gunes_u));
        let tm = t();
        let acilma = acik.map_or(0.0, |a| a.2.min(1.0));
        let altinda = acik.is_some_and(|a| gunes_u > a.0 && gunes_u < a.1); // ışık panelin altında kaldıysa panelin üst kenarındadır
        let pencere_uz = if yon.dikey() { c.alan.h } else { c.alan.w };
        let taban = c.yaylan(kimlik("taban"), govde_tabani(en_acik(&self.zemin, yon.bas / pencere_uz, (yon.bas + uz) / pencere_uz), tm.panel, self.kip == 1), 200.0);
        if (self.kip != 1 || taban > 0.001) && cek < 0.999 {
            c.golge(kut(0.0, 0.0, uz, tk), dr, 8.0, Renk::SIYAH.alfa(0.34));
            if let (2, Some(r)) = (self.kip, &self.buzlu) { c.resim_kapla(kut(0.0, 0.0, uz, tk), dr, r, 1.0) }
            c.yol_doldur(&bicim, tm.panel.alfa((if self.kip == 1 { 0.0 } else { 1.0 - self.saydam * (1.0 - acilma) }).max(taban)));
            if !altinda { c.yol_isik(&bicim, gn, if yon.dikey() { b(70.0) } else { b(210.0) }, if yon.dikey() { b(210.0) } else { b(70.0) }, &[(0.0, g.isik.alfa(0.12)), (0.4, g.isik.alfa(0.04)), (1.0, g.isik.alfa(0.0))]) }
        }
        if cek < 0.999 || self.cizgi {
            isikli_cizgi(c, &kenar, gn, &g);
            if !altinda {
                let yr = b(26.0 + 70.0 * g.tirmanis);
                let (a, e) = ((gunes_u - yr).max(dr), (gunes_u + yr).min(uz - dr));
                let iz = Yol::kur(|k| { let q = xy(a, -d.y(a)); k.git(q.x, q.y); ust(k, a, e) });
                c.yol_isik_ciz(&iz, 3.0, gn, yr, yr, &[(0.0, g.isik.karis(Renk::BEYAZ, 0.35)), (0.35, g.isik.alfa(0.85)), (1.0, g.isik.alfa(0.0))]);
            }
        }

        // ---------- yalnız çizgi görünürken: kenara dokununca bar yükselir
        if cek > 0.999 {
            let serit = kut(0.0, -3.0, uz, 12.0);
            let e = c.bolge_ayrinti(kimlik("serit"), serit, Imlec::Ok, false, "", Rol::Bilgi);
            if e.uzerinde { self.yap(Eylem::Belir, &p) }
            p.govde(&[(serit, 0.0)]);
            return;
        }

        // ---------- zemin (sağ tık: bar menüsü); öğeler bunun üstüne kaydolur
        let ze = c.bolge_ayrinti(kimlik("zemin"), govde, Imlec::Ok, false, "", Rol::Bilgi);
        let ge = c.bolge_ayrinti(kimlik("gunes"), kut(gunes_u - 16.0, -9.0, 32.0, 15.0), Imlec::El, false, "", Rol::Bilgi);
        if ge.uzerinde && !self.cekiliyor { c.ipucu(&ge, &format!("{}\nTutup çek: masanın gününü gör", gok::gunes_yazisi())) }
        if ge.surukle.is_some() {
            (self.cekiliyor, self.donuyor) = (true, false);
            let an = gok::unix();
            let hedef = gok::yoldaki_an(&g, an, (hu - dr) / (uz - 2.0 * dr));
            gok::kaydir(gok::kayma() + hedef - an);
            c.gi.yay_kur(kimlik("cekim"), gok::kayma() as f32);
        }
        if ge.birakti || (self.cekiliyor && ge.surukle.is_none()) { (self.cekiliyor, self.donuyor) = (false, true); c.surdur() }

        // hücre: u başlangıcı, eni
        let hucre = |u: f32, en: f32| yon.kutu(tk, u, 0.0, en, tk + KENAR);
        let simge_yeri = |c: &Ciz, u: f32, boy: f32| { let k = d.kabarma(u) * 0.9; let m = xy(u, tk * 0.46); c.px_kutu(kutu(m.x - boy / 2.0 + dx * k, m.y - boy / 2.0 + dy * k, boy, boy)) };
        let ayrac = |c: &Ciz, u: f32| { let k = kut(u, tk * 0.30, 0.0, tk * 0.40); if yon.dikey() { c.ayrac_y(k.x, k.y, k.w, Renk::BEYAZ.alfa(0.16)) } else { c.ayrac_d(k.x, k.y, k.h, Renk::BEYAZ.alfa(0.16)) } };

        // ---------- başlatıcı
        let u0 = ort + b(8.0 + HUCRE / 2.0);
        let e = c.bolge_ayrinti(kimlik("baslat"), hucre(ort + b(8.0), b(HUCRE)), Imlec::El, true, "Uygulamalar", Rol::Dugme);
        let q = c.gec(kimlik("baslat-g"), self.baslatici_acik);
        ufuk_isareti(c, simge_yeri(c, u0, b(SIMGE)), q, tm.yazi);
        c.ipucu(&e, "Uygulamalar");
        bilesen::halka(c, &e, 10.0);
        if e.basti { self.halkala(u0, z); c.surdur() }
        if e.tik { self.yap(Eylem::Baslatici(u0), &p) }
        ayrac(c, ort + b(8.0 + HUCRE + 6.5));

        // ---------- uygulamalar
        let mut sag: Option<usize> = None;
        let mut bar_sag = ze.sag || ge.sag || e.sag; // simge dışında her yer
        let mut uzerinde: Option<(usize, f32)> = None;
        let mut baslayan: Option<Surukle> = None;
        let (mut birakilan, mut tutuluyor) = (false, false);
        let kaynak = self.surukle.as_ref().and_then(|s| s.kaynak);
        let mut gorulen = Vec::with_capacity(self.ogeler.len());
        for i in 0..self.ogeler.len() {
            // sürüklenen öğe çıkmış, ara açılmış gibi yerleş
            let mut sira = i as f32;
            if let Some(s) = &self.surukle {
                if s.kaynak.is_some_and(|k| i > k) { sira -= 1.0 }
                if s.birles.is_none() { let a = s.ara - s.kaynak.is_some_and(|k| k < s.ara) as usize; if sira >= a as f32 { sira += 1.0 } } else if s.kaynak.is_some_and(|k| i > k) { sira += 1.0 }
            }
            let u = ort + c.yaylan(kimlik(("oge-u", &self.ogeler[i].u.yol, &self.ogeler[i].u.exe)), y.ogeler - ort + b(HUCRE) * (sira + 0.5), 420.0);
            let og = &self.ogeler[i];
            // yeni açılan program, bar ona yer açtıkça belirir: sağındakinin üstüne binmez
            let gid = kimlik(("oge-g", &og.u.yol, &og.u.exe));
            if !self.gorulen.is_empty() && !self.gorulen.contains(&gid) { c.gi.yay_kur(gid, 0.0) }
            gorulen.push(gid);
            let gor = c.yaylan(gid, 1.0, 420.0).clamp(0.0, 1.0).powi(2);
            let k = hucre(u - b(HUCRE / 2.0), b(HUCRE));
            let ad = if og.pencereler.is_empty() { og.u.ad.clone() } else { format!("{}, açık", og.u.ad) };
            let e = c.bolge_ayrinti(kimlik(("oge", i)), k, Imlec::El, true, &ad, Rol::Dugme);
            if let Some((sx, sy)) = e.surukle { let f = c.fare().unwrap_or_default(); if self.surukle.is_none() && sx * sx + sy * sy > 100.0 { baslayan = Some(Surukle { u: og.u.clone(), kaynak: Some(i), yer: f, ara: i, birles: None }) } }
            birakilan |= e.birakti;
            if kaynak == Some(i) { tutuluyor = e.surukle.is_some() || e.birakti; continue } // imleçle birlikte en son çizilir
            let mut s = simge_yeri(c, u, b(SIMGE));
            // açılıyor: iki sekme, sonra işareti nefes alır; 10 sn'de vazgeçer
            let mut nefes = 0.0;
            if let Some(t0) = og.aciliyor {
                let a = (z - t0) as f32;
                if a < 0.78 { let h = if c.gi.sakin { 0.0 } else if a < 0.45 { 10.0 * (std::f32::consts::PI * a / 0.45).sin() } else { 4.0 * (std::f32::consts::PI * (a - 0.45) / 0.33).sin() }; s = c.px_kutu(s.kay(dx * h, dy * h)); c.surdur() } else if a < 10.0 { nefes = 0.45 + 0.35 * ((a - 0.78) * 7.0).sin(); c.sonra(90) }
            }
            let sik = c.yaylan(kimlik(("basili", i)), if e.basili { 0.92 } else { 1.0 }, 1400.0);
            if sik < 0.999 { c.donustur(0.0, 0.0, sik, s.orta(), |c| oge_ciz(c, s, &og.u, gor)) } else { oge_ciz(c, s, &og.u, gor) }
            bilesen::halka(c, &e, 10.0);
            // birleşme önizlemesi: hedefin çevresinde halka
            if let Some((h, t0)) = self.surukle.as_ref().and_then(|s| s.birles) { if h == i { let q = ((z - t0) / 0.25).min(1.0) as f32; c.cerceve(s.ic(-5.0 * q), s.w * 0.32, tm.vurgu.alfa(q), 2.0); } }
            // işaretler: etkin uzun, açık kısa; en çok üç
            let adet = og.pencereler.len().min(3);
            let mut renk = Renk::BEYAZ;
            let mut op = if og.etkin { 0.95 } else { 0.55 };
            if let Some(t0) = og.dikkat { renk = tm.vurgu; let a = (z - t0) as f32; op = if a < 2.4 && !c.gi.sakin { c.surdur(); 0.55 + 0.45 * (a / 0.8 * std::f32::consts::TAU - 1.6).sin() } else { 1.0 } }
            if adet > 0 || nefes > 0.0 {
                let genis = c.yaylan(kimlik(("isaret", &og.u.yol, &og.u.exe)), if og.etkin { b(16.0) } else { b(5.0) }, 700.0);
                let (kis, ara, n_) = (b(5.0), b(3.0), adet.max(1));
                let top = genis + (n_ - 1) as f32 * (kis + ara);
                let mut x = u - top / 2.0;
                for j in 0..n_ { let w = if j == 0 { genis } else { kis }; c.dolgu(kut(x, tk - b(7.0), w, b(3.0)), b(1.5), renk.alfa(if nefes > 0.0 { nefes } else if j == 0 { op } else { op.min(0.55) })); x += w + ara }
            }
            if e.uzerinde { if og.pencereler.is_empty() { let ad = og.u.ad.clone(); c.ipucu(&e, &ad) } uzerinde = Some((i, u)) }
            if e.basti { self.halkala(u, z); c.surdur() }
            if e.sag { sag = Some(i) }
            if e.orta && !self.ogeler[i].u.klasor() { self.yap(Eylem::YeniPencere(self.ogeler[i].u.clone()), &p) }
            // 5-10 DIP kıpırdayan basış sürükleme başlatmadı: tıktır, titreyen elde ve dokunmatikte kaybolmasın
            if e.tik || e.birakti && self.surukle.is_none() {
                self.onizlenen = None; self.bekleyen = None; self.tiklanan = Some(i);
                self.yap(Eylem::OnizleBirak, &p);
                if self.ogeler[i].u.klasor() { self.yap(Eylem::Klasor(i, u), &p) }
                else if self.ogeler[i].pencereler.is_empty() && self.ogeler[i].aciliyor.is_some_and(|t| z - t < 10.0) {} // hâlâ açılıyor: sabırsız ikinci tık ikinci kez açmasın
                else {
                    self.ogeler[i].dikkat = None;
                    if self.ogeler[i].pencereler.is_empty() && !self.ogeler[i].u.yol.starts_with("wbd:") { self.ogeler[i].aciliyor = Some(z); c.surdur() }
                    self.yap(Eylem::Ac(i), &p)
                }
            }
        }
        self.gorulen = gorulen;
        if !self.ogeler.is_empty() { ayrac(c, y.medya - b(6.5)) }

        // ---------- çalan parça
        if let Some(md) = self.medya.clone() { c.icinde(kut(y.medya - 8.0, -PAY, (y.gosterge - y.medya + 8.0).max(0.0), tk + PAY + KENAR), |c| { // sağ küme yer açarken altından taşmasın
            let dar = y.medya_en < b(250.0) - 1.0;
            let k = yon.kutu(tk, y.medya, 0.0, y.medya_en, tk).kay(kay.x, kay.y);
            let e = c.bolge_ayrinti(kimlik("medya"), k, Imlec::Ok, false, &format!("Çalan: {} – {}", md.baslik, md.sanatci), Rol::Bilgi);
            bar_sag |= e.sag;
            let kp = c.px_kutu(if dar { k.ortala(b(36.0), b(36.0)) } else { kutu(k.x, k.y + (k.h - b(38.0)) / 2.0, b(38.0), b(38.0)) });
            c.dolgu(kp, b(10.0), tm.kart);
            if let Some(r) = &md.kapak { c.resim_kapla(kp, b(10.0), r, 1.0) } else if !dar { c.simge(kp.ic(b(10.0)), simge::MUZIK, tm.soluk) } // dar kartta düğme kapağın üstündedir: iki simge üst üste binmesin
            if dar {
                let q = c.gec(kimlik("medya-u"), e.uzerinde);
                if q > 0.01 { c.dolgu(kp, b(10.0), Renk::SIYAH.alfa(0.5 * q)) }
                let e = c.simge_dugme(kp, if md.caliyor { simge::DURAKLAT } else { simge::OYNAT }, if md.caliyor { "Duraklat" } else { "Oynat" });
                bar_sag |= e.sag;
                c.ipucu(&e, &format!("{} – {}", md.baslik, md.sanatci)); // parçanın adı başka yerde görünmüyor
                if e.tik { self.yap(Eylem::Medya(0), &p) }
            } else {
                let mut a = kutu(kp.sag_x() + b(10.0), k.y, k.sag_x() - kp.sag_x() - b(10.0), k.h);
                let mut dg = a.sag(b(84.0));
                let (yz1, yz2) = (kutu(a.x, a.my() - b(19.0), a.w - 6.0, b(18.0)), kutu(a.x, a.my() - b(2.0), a.w - 6.0, b(15.0)));
                c.yazi(yz1, &md.baslik, yz(b(12.5)).kalin(600));
                let kn = md.simdi(z);
                let alt = if e.uzerinde && md.sure > 0.0 { format!("{} / {}", sure(kn), sure(md.sure)) } else { md.sanatci.clone() };
                c.yazi(yz2, &alt, yz(b(11.0)).renk(tm.soluk));
                if md.sure > 0.0 {
                    let r = kutu(a.x, c.px(a.my() + b(16.0)), a.w - 8.0, 2.0);
                    c.dolgu(r, 1.0, Renk::BEYAZ.alfa(0.18)); c.dolgu(Kutu { w: (r.w * kn / md.sure).max(2.0).min(r.w.max(2.0)), ..r }, 1.0, Renk::BEYAZ.alfa(0.85));
                    if md.caliyor && !dongu::oturum_kilitli() { c.sonra(if e.uzerinde { 1000 } else { (md.sure * 1000.0 / (r.w * c.olcek).max(1.0)).clamp(1000.0, 10_000.0) as u32 }) } // çubuk bir piksel ilerleyince (imleç üstündeyken süre yazar: saniyede bir); kilit ekranının ardında çizilmez; kilit açılınca her pencere yenilenir
                }
                for (s, ad, x) in [(simge::ONCEKI, "Önceki", -1), (if md.caliyor { simge::DURAKLAT } else { simge::OYNAT }, if md.caliyor { "Duraklat" } else { "Oynat" }, 0), (simge::SONRAKI, "Sonraki", 1)] { let h = dg.sol(b(28.0)).ortala(b(28.0), b(28.0)); let e = c.simge_dugme(h, s, ad); bar_sag |= e.sag; if e.tik { self.yap(Eylem::Medya(x), &p) } }
            }
            ayrac(c, y.medya + y.medya_en + b(6.5));
        }) }

        // ---------- gösterge, saat, denetim merkezi
        if let Some(gs) = self.gosterge.clone() {
            let e = c.bolge_ayrinti(kimlik("gosterge"), hucre(y.gosterge, b(HUCRE)), Imlec::Ok, false, &gs.ipucu, Rol::Bilgi);
            bar_sag |= e.sag;
            let m = simge_yeri(c, y.gosterge + b(HUCRE / 2.0), b(36.0));
            kure(c, m.orta(), m.w / 2.0, &gs, kimlik("kure"), &mut self.seviye);
            c.ipucu(&e, &gs.ipucu);
            if e.uzerinde { c.sonra(2000); if z - self.soruldu > 1.9 { self.soruldu = z; self.yap(Eylem::GostergeSor, &p) } }
        }
        if self.saat {
            let k = kut(y.saat, 0.0, y.denetim - y.saat, tk);
            let e = c.bolge_ayrinti(kimlik("saat"), k, Imlec::Ok, false, "Saat", Rol::Bilgi);
            bar_sag |= e.sag;
            c.ipucu(&e, &gok::tarih_yaz(gok::unix()));
            c.yazi(k, &gok::saat_yaz(gok::unix()), yz(b(if yon.dikey() { 13.0 } else { 16.0 })).baslik().kalin(500).esit().orta());
            if !dongu::oturum_kilitli() { c.sonra(1000 * (60 - gok::unix().rem_euclid(60)) as u32 + 50) }
        }
        let en = uz - ort - b(8.0) - y.denetim;
        let e = c.bolge_ayrinti(kimlik("denetim"), hucre(y.denetim, en), Imlec::El, true, "Denetim merkezi", Rol::Dugme);
        let q = c.gec(kimlik("denetim-g"), e.uzerinde);
        let ic = kut(y.denetim + b(2.0), tk * 0.5 - b(19.0), en - b(4.0), b(38.0));
        c.dolgu(ic, b(12.0), tm.uzeri.alfa(q));
        let (a1, a2) = if yon.dikey() { (kutu(ic.x, ic.y + b(8.0), ic.w, b(18.0)), kutu(ic.x, ic.alt_y() - b(26.0), ic.w, b(18.0))) } else { (kutu(ic.x + b(8.0), ic.y, b(18.0), ic.h), kutu(ic.sag_x() - b(26.0), ic.y, b(18.0), ic.h)) };
        for (a, s) in [(a1, self.wifi), (a2, self.ses)] { c.simge(c.px_kutu(a.ortala(b(18.0), b(18.0))), s, tm.yazi) }
        c.ipucu(&e, "Denetim merkezi");
        bilesen::halka(c, &e, 10.0);
        if e.basti { self.halkala(y.denetim + en / 2.0, z); c.surdur() }
        if e.tik { self.yap(Eylem::Denetim(y.denetim + en / 2.0), &p) }

        // ---------- menüler
        if let Some(i) = sag { self.onizlenen = None; self.bekleyen = None; self.yap(Eylem::OnizleBirak, &p); self.oge_menusu(i).ac_farede(&p) } else if bar_sag || e.sag { self.bar_menusu().ac_farede(&p) }

        // ---------- önizleme: açık uygulamada 350 ms durunca. Tıklanan simgede imleç ayrılıp dönene kadar çıkmaz: az önce öne gelen pencereyi örterdi
        if self.surukle.is_none() {
            if uzerinde.map(|x| x.0) != self.tiklanan { self.tiklanan = None }
            let menu = bul_tur::<menu::MenuGorunum>().is_some(); // açık menünün önüne geçmesin; kapanınca yeniden sayılır
            match uzerinde.filter(|(i, _)| !menu && self.tiklanan.is_none() && self.ogeler.get(*i).is_some_and(|o| !o.pencereler.is_empty())) {
                Some((i, u)) => if self.onizlenen != Some(i) { match self.bekleyen { Some((j, t0)) if j == i => if z - t0 >= 0.35 { self.bekleyen = None; self.onizlenen = Some(i); self.yap(Eylem::Onizle(i, u), &p) } else { c.sonra(((0.36 - (z - t0)) * 1000.0) as u32) }, _ => { self.bekleyen = Some((i, z)); c.sonra(360) } } },
                None => { self.bekleyen = None; if self.onizlenen.take().is_some() { self.yap(Eylem::OnizleBirak, &p) } }
            }
        }

        // ---------- sürükleme
        // fare yakalaması başkasına geçti (Alt+Tab, sistem penceresi): bırakma gelmeyecek, simge imlece yapışık kalmasın
        if kaynak.is_some() && !tutuluyor { self.surukle = None; tasinan::bitir(); c.surdur() }
        let cikabilir = |v: &Self, s: &Surukle| s.u.masaya_cikar() && s.kaynak.and_then(|k| v.ogeler.get(k)).is_some_and(|o| o.sabitli);
        if let Some(s) = baslayan { self.yap(Eylem::OnizleBirak, &p); if cikabilir(self, &s) { self.yap(Eylem::Tasiniyor(s.u.clone()), &p) } self.surukle = Some(s) }
        if let Some(s) = &mut self.surukle { if s.kaynak.is_some() { if let Some(f) = c.fare() { s.yer = f } } }
        self.yeri_bul(y.ogeler, o, z);
        if let Some(s) = &self.surukle {
            if let Some((a, t0)) = s.birles { if !self.ogeler[a].u.klasor() && z - t0 < 0.5 { c.sonra(520) } }
            if !s.u.yol.is_empty() {
                let bu = b(SIMGE * 1.12);
                let k = kutu(s.yer.x - bu / 2.0, s.yer.y - bu / 2.0, bu, bu);
                c.golge(k, bu * 0.27, 8.0, Renk::SIYAH.alfa(0.45));
                oge_ciz(c, k, &s.u, 0.95);
            }
        }
        if birakilan { if let Some(s) = self.surukle.take() { if cikabilir(self, &s) && tasinan::masaustunde() { self.yap(Eylem::Masaustune(s.u), &p) } else if yon.uv(tk, s.yer).1 > -60.0 { self.birak(s, &p) } } }

        // ---------- tıklama geçirgenliği: gövde + gölge payı; simge sıçrarken, sürüklenirken üstünde de yer bırak (şeridin tamamı hiç kapanmaz)
        let ust = if self.surukle.is_some() || self.ogeler.iter().any(|o| o.aciliyor.is_some_and(|t| z - t < 0.8)) || cek > 0.001 { PAY } else { 10.0 };
        p.govde(&[(yon.kutu(tk, -10.0, -ust, y.uzun.max(uz) + 20.0, tk + KENAR + ust), 18.0)]);
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        if let Olay::FareCikti = o { self.bekleyen = None; self.yap(Eylem::Cekil, p) }
        false
    }
}
impl BarGorunum {
    /// Öğenin çizgideki yeri (paneli oradan yükseltmek için).
    pub fn oge_yeri(&self, i: usize) -> f32 { let y = self.yerlesim(); (y.uzun - y.ic) / 2.0 + y.ogeler + HUCRE * y.o * (i as f32 + 0.5) }
    /// Başlatıcı düğmesinin çizgideki yeri (kısayolla açılan panel de oradan yükselir).
    pub fn baslatici_yeri(&self) -> f32 { let y = self.yerlesim(); (y.uzun - y.ic) / 2.0 + (8.0 + HUCRE / 2.0) * y.o }
    /// İmleç önizlenen simgenin üstünde mi?
    pub fn onizleniyor(&self) -> bool { self.onizlenen.is_some() }
    fn halkala(&mut self, u: f32, z: f64) { if self.halkalar.len() >= 2 { self.halkalar.remove(0); } self.halkalar.push((u, z)) }
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    use crate::{cekirdek::{menu::MenuGorunum, sahne::*, sinama_baslat}, sistem::simge_cikar::cikar};
    use std::{cell::RefCell, path::Path, rc::Rc};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

    pub fn ornek(eylem: impl FnMut(Eylem, &Pencere) + 'static) -> BarGorunum {
        let mut v = BarGorunum::yeni(eylem);
        let e = |ad: &str, yol: &str, pencere: usize| Oge { u: Uyg { simge: if yol.starts_with("wbd:") { None } else { cikar(yol, 96, false) }, exe: yol.into(), ..Uyg::yeni(ad, yol) }, sabitli: true, pencereler: (0..pencere as isize).collect(), ..Default::default() };
        v.ogeler = vec![e("Dosyalar", "wbd:dosya", 0), e("Hesap Makinesi", "wbd:hesap", 0), e("Gezgin", r"C:\Windows\explorer.exe", 1), e("Not Defteri", r"C:\Windows\System32\notepad.exe", 0), e("Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", 3), e("Paint", r"C:\Windows\System32\mspaint.exe", 0), e("Kayıt Defteri", r"C:\Windows\regedit.exe", 0), e("Ekran görüntüsü", "wbd:ekran", 0)];
        v.ogeler[4].etkin = true;
        v.ogeler.insert(3, Oge { u: Uyg { ad: "Araçlar".into(), yol: "wbd:klasor:1".into(), uyeler: v.ogeler[2..7].iter().map(|o| o.u.clone()).collect(), ..Default::default() }, sabitli: true, ..Default::default() });
        v.gosterge = Some(Gosterge { yuzde: 62, renk: Renk::h(0x5EE07A), ipucu: "Pil: %62".into() });
        v.medya = Some(MedyaDurum { baslik: "Örnek parça adı".into(), sanatci: "Sanatçı".into(), kapak: None, caliyor: true, konum: 63.0, sure: 200.0, an: zaman() });
        v
    }
    pub fn ac(v: BarGorunum) -> Sahne { let (w, h) = v.boyut(); Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", w, h), v).unwrap()) }
    // 2026-12-23 00:00 UTC; İstanbul +3
    const G: i64 = 1_797_984_000;
    pub fn saatte(s: f64, duvar: u32) { gok::ani_sabitle(Some(G + ((s - 3.0) * 3600.0) as i64)); tema::kur(gok::simdi().tema(gok::govde_rengi(Renk::h(duvar)))) }

    #[test] fn goruntu() {
        sinama_baslat();
        for (ad, s, a, b) in [("sabah", 8.8, 0xE8A58C, 0x4F6E9E), ("ogle", 13.0, 0x78A9D8, 0xDCE8F2), ("aksam", 17.2, 0x5B3A6E, 0xE58A52), ("gece", 23.5, 0x0C1230, 0x26305C), ("orman", 11.0, 0x2F5D43, 0x8FB58A)] {
            saatte(s, a);
            let mut v = ornek(|_, _| {}); v.saat = ad == "gece"; v.kip = 0; v.baslatici_acik = ad == "ogle";
            let sh = ac(v);
            if ad == "aksam" { let k = sh.bul("Paint").unwrap(); sh.p.girdi(|g| g.sakin = false); sh.fare(k.mx(), k.my()); for _ in 0..90 { sh.zaman_ileri(16.0) } }
            sh.kaydet(Path::new(&format!("target/bar-{ad}.png")), Some((Renk::h(a), Renk::h(b))));
            sh.p.kapat(); sh.durul();
        }
        for (ad, konum, kip, cekili) in [("sag", 3, 0, false), ("ust", 1, 0, false), ("seffaf", 0, 1, false), ("cizgi", 0, 0, true)] {
            saatte(16.2, 0x5B3A6E);
            let mut v = ornek(|_, _| {}); v.yon = Yon::yeni(konum); v.kip = kip; v.cekili = cekili;
            let sh = ac(v);
            sh.kaydet(Path::new(&format!("target/bar-{ad}.png")), Some((Renk::h(0x5B3A6E), Renk::h(0xE58A52))));
            sh.p.kapat(); sh.durul();
        }
        gok::ani_sabitle(None);
    }
    #[test] fn beyaz_okunur() {
        // açık duvar kâğıdında şeffaf bar: yazılar ve simgeler kaybolmasın; koyu ve orta tonlu kâğıtta şeffaf bar gövdesiz kalsın
        let p = gok::govde_rengi(Renk::BEYAZ);
        for z in [0.0f32, 0.3, 0.46, 0.55, 0.6, 0.8, 1.0] { let a = govde_tabani(z, p, false); let k = Renk::BEYAZ.karsitlik(Renk { r: z, g: z, b: z, a: 1.0 }.karis(p, a)); assert!(k >= 4.5 && a < 0.8, "{z} {a} {k}"); assert!(z > 0.46 || a == 0.0, "{z} {a}"); assert_eq!(govde_tabani(z, p, true), if z < 0.58 { 0.0 } else { a }) }
        for r in [0x5EE07A, 0x6FB6FF, 0xFFB454, 0xF2777A] { let s = sivi(Renk::h(r)); for z in [Renk::SIYAH, p] { let k = Renk::BEYAZ.karsitlik(s.ustune(z)); assert!(k >= 4.5, "{r:06X} {k}") } }
    }
    #[test] fn yeni_oge_belirir() {
        // yeni program belirerek gelir; dışarıdan sürükleme bitince duran son simge sönüp yeniden belirmez
        sinama_baslat(); saatte(13.0, 0x2C5F7C); let mut v = ornek(|_, _| {}); (v.medya, v.gosterge, v.en_az) = (None, None, 1200.0); let s = ac(v); s.p.girdi(|g| g.sakin = false);
        let son = || s.p.ile::<BarGorunum, _>(|v, _| v.ogeler.last().unwrap().u.ad.clone()).unwrap();
        // simgenin sağ üçte birinde gövdeden ayrılan pikseller (soluna, daha kaymakta olan komşusu binebilir)
        let doluluk = |ad: &str| { s.p.ciz_kare(); let (k, r, o) = (s.bul(ad).unwrap(), s.p.goruntu().unwrap(), s.p.olcek()); let px = |x: f32, y: f32| { let i = ((y * o) as u32 * r.en + (x * o) as u32) as usize * 4; r.veri[i] as i32 + r.veri[i + 1] as i32 + r.veri[i + 2] as i32 }; let z = px(k.sag_x() - 1.0, k.my()); (0..400).filter(|i| (px(k.mx() + 5.0 + (i % 20) as f32 * 0.4, k.my() - 12.0 + (i / 20) as f32 * 1.2) - z).abs() > 90).count() };
        let eski = son(); let dolu = doluluk(&eski); assert!(dolu > 80, "{dolu}");
        s.p.ile::<BarGorunum, _>(|v, _| v.surukle = Some(Surukle { u: Uyg::yeni("Dış", "wbd:dis"), kaynak: None, yer: Vector2::default(), ara: 1, birles: None })); s.p.yenile(); for _ in 0..40 { dongu::zaman_ileri(20.0); s.p.ciz_kare(); }
        s.p.ile::<BarGorunum, _>(|v, _| v.surukle = None); s.p.yenile(); for _ in 0..6 { dongu::zaman_ileri(15.0); let d = doluluk(&eski); assert!(d * 10 > dolu * 7, "sürüklemeden sonra söndü: {d} / {dolu}") }
        for _ in 0..40 { dongu::zaman_ileri(20.0); s.p.ciz_kare(); }
        s.p.ile::<BarGorunum, _>(|v, _| { let o = v.ogeler.last().unwrap().clone(); v.ogeler.push(Oge { u: Uyg { ad: "Yeni".into(), yol: "wbd:yeni".into(), ..o.u.clone() }, ..o }) }); s.p.yenile(); dongu::zaman_ileri(5.0);
        let ilk = doluluk("Yeni"); for _ in 0..60 { dongu::zaman_ileri(20.0); s.p.ciz_kare(); } let sonra = doluluk("Yeni"); assert!(ilk * 3 < sonra && sonra > 80, "{ilk} {sonra}");
        gok::ani_sabitle(None);
    }
    #[test] fn acik_kagitta_govde() {
        // kâğıdın yalnız barın arkası beyaz: şeffaf bar gövde alır; barın dışındaki beyaz onu ilgilendirmez. Kürenin suyu saydam değildir
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let dene = |acik: std::ops::Range<usize>| {
            let mut v = ornek(|_, _| {}); v.kip = 1; for z in &mut v.zemin[acik] { *z = 1.0 }
            let w = v.boyut().0 * 2.0; let s = Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", w, 100.0), v).unwrap());
            let (r, o) = (s.p.goruntu().unwrap(), s.p.olcek()); let al = |x: f32, y: f32| r.veri[((y * o) as u32 * r.en + (x * o) as u32) as usize * 4 + 3];
            let (a, b, g) = (s.bul("Dosyalar").unwrap(), s.bul("Hesap Makinesi").unwrap(), s.bul("Pil: %62").unwrap());
            let c = (al((a.sag_x() + b.x) / 2.0, a.my()), al(g.mx(), g.y + g.h * 0.6)); s.p.kapat(); s.durul(); c
        };
        let (yan, orta) = (dene(0..14), dene(20..44));
        assert!(yan.0 < 40 && orta.0 > 120, "gövde {yan:?} {orta:?}"); assert!(yan.1 > 220, "su {yan:?}");
        gok::ani_sabitle(None);
    }
    #[test] fn durulur() {
        // fare girip çıkınca bar kısa sürede durulur: durmadan çizilen bar zayıf bilgisayarı yorar, sıcak tutar
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let s = ac(ornek(|_, _| {}));
        let k = s.bul("Paint").unwrap();
        for (x, y) in [(k.mx(), k.my()), (k.mx() + 200.0, k.my()), (-200.0, -200.0)] { s.p.girdi(|g| g.sakin = false); s.fare(x, y); let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{d:?}") }
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn her_durumda_durulur() {
        // barın her hali kısa sürede durulur: çekili (yalnız çizgi), saatli, dikey, açılan ve dikkat isteyen program, uzamış, şeffaf
        sinama_baslat(); saatte(21.0, 0x2C5F7C);
        let z = zaman();
        let haller: [(&str, fn(&mut BarGorunum, f64)); 7] = [
            ("çekili", |v, _| v.cekili = true), ("saatli", |v, _| v.saat = true), ("dikey", |v, _| { v.yon = Yon::yeni(2); v.saat = true }), ("açılıyor", |v, z| v.ogeler[0].aciliyor = Some(z)),
            ("dikkat", |v, z| v.ogeler[5].dikkat = Some(z)), ("uzamış", |v, _| v.en_az = 1500.0), ("şeffaf, parçasız", |v, _| { v.kip = 1; v.medya = None; v.gosterge = None; v.ogeler.clear() }),
        ];
        for (ad, f) in haller {
            let mut v = ornek(|_, _| {}); f(&mut v, z);
            let s = Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", 1700.0, 1100.0), v).unwrap());
            let d = s.durulma(); assert!(d.is_some_and(|d| d < 3.0), "{ad}: {d:?}");
            s.fare(300.0, 60.0); let d = s.durulma(); assert!(d.is_some_and(|d| d < 3.0), "{ad}, imleç üstünde: {d:?}");
            s.p.kapat(); s.durul();
        }
        gok::ani_sabitle(None);
    }
    #[test] fn sag_tik_her_yerde() {
        // bar.md 14: program simgesi dışında barın her yerinde sağ tık bar menüsünü açar
        sinama_baslat(); saatte(9.0, 0x5B3A6E);
        for konum in [0u8, 2] {
            let mut v = ornek(|_, _| {}); v.saat = true; v.yon = Yon::yeni(konum);
            let s = ac(v);
            let mut yerler: Vec<(String, f32, f32)> = s.adlar().into_iter().filter(|a| ["Uygulamalar", "Çalan", "Önceki", "Duraklat", "Sonraki", "Pil", "Saat", "Denetim merkezi"].iter().any(|b| a.starts_with(b))).map(|a| { let k = s.bul(&a).unwrap(); (a, k.x + 3.0, k.y + 6.0) }).collect();
            assert_eq!(yerler.len(), if konum == 0 { 8 } else { 6 }, "{yerler:?}");
            // ayraç, baş ve son boşluk, güneş
            s.p.ile::<BarGorunum, _>(|v, _| { let (y, t) = (v.yerlesim(), KALIN * v.yerlesim().o); for (ad, u, w) in [("ayraç", y.ogeler - 6.0, 30.0), ("baş", 3.0, 30.0), ("son", y.uzun - 3.0, 30.0), ("güneş", KOSE + (y.uzun - 2.0 * KOSE) * gok::simdi().yol, -2.0)] { let q = v.yon.xy(t, u, w); yerler.push((ad.into(), q.x, q.y)) } });
            for (ad, x, y) in yerler { s.sag_tikla_yer(x, y); let m = sahne_bul::<MenuGorunum>().unwrap_or_else(|| panic!("{ad}: menü açılmadı")); assert!(m.adlar().iter().any(|a| a == "Ayarlar…"), "{ad}"); m.t(VK_ESCAPE); s.durul() }
            s.p.kapat(); s.durul();
        }
        gok::ani_sabitle(None);
    }
    /// Menü açıkken bardan bir program kapanırsa sıra kayar: "Yeni pencere" yine menüsü açılan programı açar, o programın kendisi kapansa da.
    #[test] fn menu_acikken_kayan_sira() {
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let l = Rc::new(RefCell::new(Vec::new())); let l2 = l.clone();
        let s = ac(ornek(move |e, _| l2.borrow_mut().push(e)));
        for giden in ["Dosyalar", "Edge"] {
            s.sag_tikla("Edge"); s.p.ile::<BarGorunum, _>(|v, _| { let i = v.ogeler.iter().position(|o| o.u.ad == giden).unwrap(); v.ogeler.remove(i); }); s.durul();
            l.borrow_mut().clear(); sahne_bul::<MenuGorunum>().unwrap().tikla("Yeni pencere"); s.durul();
            assert!(matches!(&l.borrow()[..], [Eylem::YeniPencere(u)] if u.ad == "Edge"));
        }
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn az_kare() {
        // tıklama halkası, sönen dalga, küçük gösterge değişimi: gözle görülmeyen sonu için çizim sürmez
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let mut v = ornek(|_, _| {}); v.saat = true;
        let s = ac(v);
        let k = s.bul("Uygulamalar").unwrap();
        s.p.girdi(|g| g.sakin = false);
        s.tikla_yer(k.mx(), k.my()); let d = s.durulma().unwrap(); assert!(d < 0.5, "tık: {d}");
        s.p.girdi(|g| g.sakin = false);
        s.fare(-300.0, -300.0); let d = s.durulma().unwrap(); assert!(d < 0.42, "imleç çıktı: {d}");
        s.p.ile::<BarGorunum, _>(|v, _| v.gosterge.as_mut().unwrap().yuzde = 57); s.p.yenile(); let d = s.durulma().unwrap(); assert!(d < 0.05, "gösterge %5: {d}");
        s.p.ile::<BarGorunum, _>(|v, _| v.gosterge.as_mut().unwrap().yuzde = 12); s.p.yenile(); let d = s.durulma().unwrap(); assert!(d < 0.6, "gösterge %45: {d}");
        // çizim komutlarını kurmak ucuz: arayüz iş parçacığını kare başına en çok birkaç ms tutar
        let b = std::time::Instant::now(); for _ in 0..50 { s.p.yenile(); s.p.ciz_kare() } eprintln!("bar karesi: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn uzayan_bar() {
        // panel için uzayan barda içerik yerinden oynamaz (tıklanan düğme imlecin altında kalır), kümelerin arasında boşluk açılmaz
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let mut v = ornek(|_, _| {}); v.ogeler.truncate(2); v.medya = None;
        let s = Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", 1200.0, 100.0), v).unwrap());
        let yer = |s: &Sahne| ["Uygulamalar", "Hesap Makinesi", "Pil: %62", "Denetim merkezi"].map(|a| s.bul(a).unwrap().x);
        let once = yer(&s);
        let u = s.p.ile::<BarGorunum, _>(|v, _| { v.en_az = 700.0; (v.baslatici_yeri(), v.oge_yeri(1), v.cizgi_yeri(1200.0)) }).unwrap(); s.durul();
        for (a, b) in once.iter().zip(yer(&s)) { assert!((a - b).abs() < 0.6, "{once:?} {:?}", yer(&s)) }
        // panelin bağlandığı yerler de düğmelerin ortasıdır
        let (k, uz) = u.2; assert!((uz - 700.0).abs() < 0.5);
        for (ad, u) in [("Uygulamalar", u.0), ("Hesap Makinesi", u.1)] { let d = s.bul(ad).unwrap(); assert!((k.x + u - d.mx()).abs() < 1.0, "{ad}: {} {}", k.x + u, d.mx()) }
        s.kaydet(Path::new("target/bar-uzamis.png"), Some((Renk::h(0x2C5F7C), Renk::h(0x9CC4E0))));
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn icerik_sicramaz() {
        // program açılınca ya da parça bitince bar yumuşakça uzar, kısalır; simgeler de bir karede sıçramadan onunla yürür
        sinama_baslat(); saatte(13.0, 0x2C5F7C);
        let s = Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", 1700.0, 100.0), ornek(|_, _| {})).unwrap());
        let yer = |s: &Sahne| ["Uygulamalar", "Dosyalar", "Pil: %62", "Denetim merkezi", "Çalan: Örnek"].iter().filter_map(|a| s.bul(a)).map(|k| k.x).collect::<Vec<_>>();
        assert_eq!(yer(&s).len(), 5);
        let degis: [fn(&mut BarGorunum); 2] = [|v| { let o = v.ogeler[4].clone(); v.ogeler.push(Oge { u: Uyg::yeni("Yeni", "wbd:yeni"), ..o }) }, |v| v.medya = None];
        for f in degis {
            let mut once = yer(&s); let bas = once.clone();
            s.p.girdi(|g| g.sakin = false); s.p.ile::<BarGorunum, _>(|v, _| f(v)); s.p.yenile();
            for _ in 0..60 { dongu::zaman_ileri(16.0); s.p.ciz_kare(); let y = yer(&s); for (a, b) in once.iter().zip(&y) { assert!((a - b).abs() < 30.0, "{once:?} {y:?}") } once = y }
            assert!((bas[0] - once[0]).abs() > 20.0); s.p.girdi(|g| g.sakin = true); s.durul(); for (a, b) in once.iter().zip(yer(&s)) { assert!((a - b).abs() < 1.5, "{once:?} {:?}", yer(&s)) }
        }
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn ayni_programin_iki_kisayolu() {
        // aynı exe'ye giden iki kısayol (iki tarayıcı profili): birini sürüklemek ya da kaldırmak öbürünü silmez
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        let mut v = ornek(|_, _| {});
        let e = |ad: &str, yol: &str| Oge { u: Uyg { exe: r"C:\tarayici.exe".into(), ..Uyg::yeni(ad, yol) }, sabitli: true, ..Default::default() };
        v.ogeler = vec![e("İş", r"C:\is.lnk"), e("Ev", r"C:\ev.lnk"), Oge { u: Uyg::yeni("", "wbd:hesap"), sabitli: true, ..Default::default() }];
        let s = ac(v);
        let sira = |s: &Sahne| s.p.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().map(|o| o.u.ad.clone()).collect::<Vec<_>>()).unwrap();
        let (a, b) = (s.bul("İş").unwrap(), s.bul("Hesap Makinesi").unwrap());
        s.surukle((a.mx(), a.my()), (b.sag_x() - 3.0, b.my()));
        assert_eq!(sira(&s), ["Ev", "Hesap Makinesi", "İş"]);
        s.sag_tikla("Ev"); sahne_bul::<MenuGorunum>().unwrap().tikla("Sabitlemeyi kaldır"); s.durul();
        assert_eq!(sira(&s), ["Hesap Makinesi", "İş"]);
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn dar_ekran() {
        // 1366×768'de (ve %125'te 1093 DIP) çok program: önce çalan parça kapağına iner, simgeler okunur kalır; hepsi ekrana sığar
        sinama_baslat(); saatte(16.0, 0x5B3A6E);
        for (en, adet, en_kucuk) in [(1366.0, 18, 0.99), (1093.0, 18, 0.80), (911.0, 24, 0.55)] {
            let mut v = ornek(|_, _| {}); v.en_uzun = en - 2.0 * UC; v.saat = true;
            while v.ogeler.len() < adet { let i = v.ogeler.len(); v.ogeler.push(Oge { u: Uyg::yeni(&format!("Program {i}"), &format!("p{i}")), pencereler: vec![99], ..Default::default() }) }
            let y = v.yerlesim(); assert!(y.o >= en_kucuk && y.uzun <= v.en_uzun + 0.01, "{en}: {} {}", y.o, y.uzun);
            let s = Sahne::al(Pencere::ac(Ayar::yeni(Tur::Katman, "bar", en, 100.0), v).unwrap());
            for a in ["Uygulamalar", "Program 17", "Duraklat", "Pil: %62", "Denetim merkezi"] { let k = s.bul(a).unwrap_or_else(|| panic!("{en}: {a}")); assert!(k.x >= 0.0 && k.sag_x() <= en, "{en}: {a} {k:?}") }
            s.kaydet(Path::new(&format!("target/bar-dar-{en}.png")), Some((Renk::h(0x5B3A6E), Renk::h(0xE58A52))));
            s.p.kapat(); s.durul();
        }
        gok::ani_sabitle(None);
    }
    #[test] fn disaridan_birakilan() {
        // Gezgin'den bırakılan dosyalar bırakılan yere kendi sıralarıyla girer; klasör karosunun üstüne bırakılan içine girer;
        // denetim merkezinden sürüklenen araç bir programın ortasına hemen bırakılırsa klasör açılmaz, araya girer
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        let s = ac(ornek(|_, _| {}));
        let sira = |s: &Sahne| s.p.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().map(|o| o.u.ad.clone()).collect::<Vec<_>>()).unwrap();
        let k = s.bul("Hesap Makinesi").unwrap();
        s.p.ile::<BarGorunum, _>(|v, p| {
            assert!(v.disaridan(&Uyg::default(), Some(n(k.x + 2.0, k.my()))) && !v.disaridan(&Uyg::default(), Some(n(k.x + 2.0, k.my()))), "kıpırdamayan imleç barı çizdirmez");
            assert!(v.disaridan(&Uyg::default(), None));
            v.dosya_birak(vec![Uyg::yeni("Tatil", r"D:\Tatil"), Uyg::yeni("Oyun", r"D:\oyun.exe")], n(k.x + 2.0, k.my()), p)
        }); s.p.yenile(); s.durul();
        assert_eq!(sira(&s)[..4], ["Dosyalar", "Tatil", "Oyun", "Hesap Makinesi"]);
        let k = s.bul("Araçlar").unwrap();
        s.p.ile::<BarGorunum, _>(|v, p| v.dosya_birak(vec![Uyg::yeni("Belge", r"D:\b.docx")], n(k.mx(), k.my()), p)); s.p.yenile(); s.durul();
        assert!(s.p.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().any(|o| o.u.klasor() && o.u.uyeler.iter().any(|x| x.ad == "Belge"))).unwrap());
        let (k, kac) = (s.bul("Paint").unwrap(), sira(&s).len());
        s.p.ile::<BarGorunum, _>(|v, _| v.disaridan(&Uyg::yeni("", "wbd:kilit"), Some(n(k.mx(), k.my())))); s.p.yenile(); s.durul();
        s.kaydet(Path::new("target/bar-disaridan.png"), Some((Renk::h(0x5B3A6E), Renk::h(0xE58A52))));
        // üstüne yeni gelmiş say: yüklü bilgisayarda resim almak yarım saniyeyi aşabilir
        s.p.ile::<BarGorunum, _>(|v, p| { v.surukle.as_mut().unwrap().birles.as_mut().unwrap().1 = zaman(); v.disaridan_birak(p) }); s.p.yenile(); s.durul();
        assert_eq!(sira(&s).len(), kac + 1); assert!(sira(&s).contains(&"Kilitle".to_string()));
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn yarim_kalan_surukleme() {
        // sürüklerken fare yakalaması başkasına geçerse (Alt+Tab, sistem penceresi) bırakma hiç gelmez: simge imlece yapışık kalmasın
        sinama_baslat(); saatte(12.0, 0x5B3A6E);
        let s = ac(ornek(|_, _| {}));
        let (a, b) = (s.bul("Paint").unwrap(), s.bul("Dosyalar").unwrap());
        s.bas(Dugme::Sol, a.mx(), a.my()); s.fare(a.mx() - 40.0, a.my()); s.fare(b.mx() + 30.0, b.my());
        assert!(s.p.ile::<BarGorunum, _>(|v, _| v.surukle.is_some()).unwrap());
        s.p.girdi(|g| g.basmayi_birak()); s.fare(b.mx() + 31.0, b.my());
        assert!(s.p.ile::<BarGorunum, _>(|v, _| v.surukle.is_none()).unwrap(), "vazgeçilen sürükleme temizlenir");
        assert_eq!(s.p.ile::<BarGorunum, _>(|v, _| v.ogeler[0].u.ad.clone()).unwrap(), "Dosyalar", "sıra değişmez");
        // panelden gelen sürükleme: panel bırakmadan kapanırsa kabuk temizler; bardaki kendi sürüklemesine dokunmaz
        s.p.ile::<BarGorunum, _>(|v, _| { v.disaridan(&Uyg::yeni("", "wbd:kilit"), Some(n(300.0, 40.0))); v.disaridan(&Uyg::default(), None) });
        assert!(s.p.ile::<BarGorunum, _>(|v, _| v.surukle.is_none()).unwrap());
        assert!(s.durulma().is_some_and(|d| d < 1.5));
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn etkilesim() {
        sinama_baslat();
        saatte(12.0, 0x5B3A6E);
        let l: Rc<RefCell<Vec<Eylem>>> = Default::default();
        let l2 = l.clone();
        let s = ac(ornek(move |e, _| l2.borrow_mut().push(e)));
        let al = || std::mem::take(&mut *l.borrow_mut()).into_iter().filter(|e| *e != Eylem::OnizleBirak).collect::<Vec<_>>();
        s.tikla("Uygulamalar"); s.tikla("Denetim merkezi"); s.tikla("Duraklat"); s.tikla("Paint");
        assert!(matches!(al()[..], [Eylem::Baslatici(_), Eylem::Denetim(_), Eylem::Medya(0), Eylem::Ac(6)]));
        s.tikla("Araçlar"); assert!(matches!(al()[..], [Eylem::Klasor(3, _)]));
        // basarken 7 DIP kayan el: yine tık
        let a = s.bul("Kayıt Defteri").unwrap();
        s.bas(Dugme::Sol, a.mx(), a.my()); s.fare(a.mx() + 7.0, a.my()); s.birak(Dugme::Sol, a.mx() + 7.0, a.my());
        assert!(matches!(al()[..], [Eylem::Ac(7)]));
        // sürükle: Paint'i başa al
        let (a, b) = (s.bul("Paint").unwrap(), s.bul("Dosyalar").unwrap());
        s.surukle((a.mx(), a.my()), (b.x + 3.0, b.my()));
        let sira = |s: &Sahne| s.p.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().map(|o| o.u.ad.clone()).collect::<Vec<_>>()).unwrap();
        assert_eq!(sira(&s)[..2], ["Paint", "Dosyalar"]);
        assert!(matches!(&al()[..], [Eylem::Tasiniyor(u), Eylem::Sabitler(m)] if u.ad == "Paint" && m.starts_with("Paint|")));
        // masaüstüne bırak: çıkması istenir, öğe o ana kadar yerinde kalır; başka pencerenin üstüne bırakmak bir şey yapmaz
        for masada in [true, false] {
            tasinan::MASADA.set(masada); let (a, once) = (s.bul("Not Defteri").unwrap(), sira(&s));
            s.surukle((a.mx(), a.my()), (a.mx(), a.my() - 300.0)); let l = al();
            assert!(matches!(&l[..], [Eylem::Tasiniyor(_), Eylem::Masaustune(u)] if masada && u.ad == "Not Defteri") || !masada && matches!(l[..], [Eylem::Tasiniyor(_)]), "{l:?}"); assert_eq!(sira(&s), once);
        }
        // klasörün ortasına bırak: içine girer
        let (a, b) = (s.bul("Paint").unwrap(), s.bul("Araçlar").unwrap());
        s.surukle((a.mx(), a.my()), (b.mx(), b.my()));
        assert!(!sira(&s).contains(&"Paint".to_string()), "{:?}", sira(&s));
        al();
        s.sag_tikla("Not Defteri");
        let m = sahne_bul::<MenuGorunum>().unwrap();
        assert_eq!(m.adlar(), ["Sabitlemeyi kaldır", "Masaüstüne çıkar", "Klasöre koy"]);
        m.tikla("Sabitlemeyi kaldır"); s.durul();
        assert!(!sira(&s).contains(&"Not Defteri".to_string()));
        // önizleme: açık uygulamada durunca
        al();
        let k = s.bul("Edge").unwrap();
        s.fare(k.mx(), k.my()); s.zaman_ileri(400.0);
        let l = al(); assert!(matches!(l[..], [Eylem::Onizle(_, _)]), "{l:?}");
        // tıklanınca kapanır, imleç ayrılıp dönmeden bir daha çıkmaz
        s.tikla("Edge"); s.zaman_ileri(400.0); s.zaman_ileri(400.0); assert!(matches!(al()[..], [Eylem::Ac(_)]));
        let u = s.bul("Uygulamalar").unwrap(); s.fare(u.mx(), u.my()); s.fare(k.mx(), k.my()); s.zaman_ileri(400.0); assert!(matches!(al()[..], [Eylem::Onizle(_, _)]));
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn gunesi_cek() {
        sinama_baslat();
        saatte(12.0, 0x5B3A6E);
        let s = ac(ornek(|_, _| {}));
        let (k, uz) = s.p.ile::<BarGorunum, _>(|v, p| v.cizgi_yeri(p.boyut().0)).unwrap();
        let x = k.x + 20.0 + (uz - 40.0) * gok::simdi().yol;
        s.bas(Dugme::Sol, x, k.y - 1.0);
        s.fare(x + 40.0, k.y); s.fare(x + 200.0, k.y);
        assert!(gok::kayma() > 1800, "sağa çekince saat ilerler: {}", gok::kayma());
        s.birak(Dugme::Sol, x + 200.0, k.y);
        for _ in 0..200 { s.zaman_ileri(16.0) }
        assert_eq!(gok::kayma(), 0, "bırakınca şimdiye döner");
        s.p.kapat(); s.durul(); gok::ani_sabitle(None);
    }
    #[test] fn olay_firtinasi() {
        sinama_baslat(); saatte(17.2, 0x5B3A6E);
        for t in 1..=4 { let mut v = ornek(|_, _| {}); v.kip = t as u8 % 3; let s = ac(v); firtina(t, 400); for p in pencereler() { p.kapat() } s.durul(); }
        gok::ani_sabitle(None);
    }
}
