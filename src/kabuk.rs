//! Kabuk süreci: bar, başlatıcı, denetim merkezi ve masaüstü araçlarını birbirine bağlar. Modüller birbirini tanımaz, buradan `komut` verir.
use crate::{bar::model::Uyg, cekirdek::{pencere::sol_basili, *}};
use std::cell::RefCell;

/// Modüllerin kabuktan istedikleri.
#[derive(Clone, Debug, PartialEq)]
pub enum Komut {
    /// Ayarlar penceresini aç / öne getir.
    Ayarlar,
    /// Bara sabitle; sabitliyse kaldır.
    SabitDegis(Uyg),
    /// Bir panelden bara sürükleniyor (imlecin ekran pikseli) / bırakıldı / vazgeçildi.
    Surukle(Uyg, (i32, i32)), SurukleBirak, SurukleIptal,
    /// Sabitlenmiş öğeyi (varsa bu klasörün içinden) masaüstüne çıkar.
    Masaustune(Uyg, Option<String>),
    /// Açık paneli (başlatıcı, denetim merkezi…) kapat.
    PanelKapat,
    GorevCubugu(bool),
    /// Programdan çık (görev çubuğu geri gelir).
    Cik,
}
type Isleyen = std::rc::Rc<RefCell<dyn FnMut(Komut)>>;
thread_local! {
    static ISLEYEN: RefCell<Option<Isleyen>> = const { RefCell::new(None) };
    static SABIT: RefCell<Vec<Uyg>> = const { RefCell::new(Vec::new()) };
}
/// Komut verir; şu anki olay bittikten sonra işlenir.
pub fn komut(k: Komut) { birazdan(move || { let f = ISLEYEN.with(|i| i.borrow().clone()); if let Some(f) = f && let Ok(mut f) = f.try_borrow_mut() { f(k) } }) }
/// Komutları işleyecek olan (kabuk; sınamada sınamanın kendisi).
pub fn isleyen(f: impl FnMut(Komut) + 'static) { ISLEYEN.with(|i| *i.borrow_mut() = Some(std::rc::Rc::new(RefCell::new(f)))) }
/// Bara sabitlenenler (klasörler içindekilerle).
pub fn sabitler() -> Vec<Uyg> { SABIT.with(|s| s.borrow().clone()) }
pub fn sabit_kur(l: Vec<Uyg>) { SABIT.with(|s| *s.borrow_mut() = l) }
pub fn sabitli(u: &Uyg) -> bool { SABIT.with(|s| crate::bar::model::sabitli(&s.borrow(), u)) }

// ---------- kabuk süreci
use crate::{
    ayar_pencere, ayarlar::{self, Ayarlar}, baslatici::{self, BaslaticiIcerik}, denetim::{self, DenetimIcerik}, dosya::{depo, isler::{self, birakma_kur, BirakOlay}}, masaustu,
    bar::{gorunum::{self, BarGorunum, Eylem, Gosterge, Oge, Yon}, klasor::{AdIcerik, KlasorIcerik}, model, onizleme::OnizlemeIcerik, panel::{self, BarYeri}, sekmeler, soru::SoruIcerik, tasinan},
    sistem::{acilis, calistir as calis, cubuk, duvar, guncelle::{self, Durum, Surum}, konak, medya, olcum, pencereler::{self, Masa, OnDurum, PencereBilgi}, prtsc, tek},
};
use std::{collections::HashMap, os::windows::process::CommandExt, time::{Duration, Instant}};
use windows::Win32::{Foundation::{HWND, POINT}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetCursorPos}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelTur { Baslatici, Denetim, Klasor, Ad, Onizleme, Soru }
struct Kabuk {
    bar: Pencere,
    baslatici: Option<Pencere>, denetim: Option<Pencere>, klasor: Pencere, ad: Pencere, onizleme: Pencere, soru: Pencere,
    acik: Option<PanelTur>,
    duvar: Option<std::sync::Arc<duvar::Duvar>>,
    masa: Masa,
    /// Çözülen program bilgisi: yol → (exe, kimlik, görünen ad).
    cozum: HashMap<String, konak::Cozum>,
    simge: HashMap<String, Resim>, /** yardımcıya sorulanlar ve sorulma anı: yanıtsız kalan 20 sn sonra yeniden sorulabilir */ istenen: HashMap<String, f64>,
    /// Çekilmiş bar kenardan çağrıldı.
    cagrildi: bool,
    /// Windows görev çubuğu: şu an gerçekten gizli mi, en son ne istendi.
    cubuk_gizli: bool, cubuk_istek: bool, acilis: bool, gorulen: Option<Ayarlar>,
    /// Bellek / işlemci göstergesinin zamanlayıcısı çalışıyor.
    olcuyor: bool,
    /// Çağrılan barın geri çekilmesini bekleyen bakış zinciri çalışıyor (tek zincir).
    cekil_bakiyor: bool,
}
thread_local! { static K: RefCell<Option<Kabuk>> = const { RefCell::new(None) }; }
fn ile<R>(f: impl FnOnce(&mut Kabuk) -> R) -> Option<R> { K.with(|k| k.try_borrow_mut().ok().and_then(|mut k| k.as_mut().map(f))) }

/// Pencerenin temsil ettiği uygulama. Mağaza uygulaması kimliğiyle, kendi araçlarımız kısayollarıyla, gerisi exe'siyle anılır.
fn penceredeki(p: &PencereBilgi, cozum: &HashMap<String, konak::Cozum>) -> Uyg {
    match p.kimlik.strip_prefix("uekmekci.WinBarDesktop") {
        Some(".Dosyalar") => return Uyg::yeni("", "wbd:dosya"), Some(".Hesap") => return Uyg::yeni("", "wbd:hesap"), Some(".Yakala") => return Uyg::yeni("", "wbd:ekran"),
        _ => {}
    }
    let magaza = p.kimlik.contains('!') || p.kimlik.contains("_crx_");
    // programı okunamayan pencere kendisiyle anılır: bütün böyle pencereler tek simgede toplanmasın
    if p.exe.is_empty() && !magaza { return Uyg { ad: p.baslik.clone(), yol: format!("pencere:{}", p.h), ..Default::default() } }
    let yol = if magaza { format!("shell:AppsFolder\\{}", p.kimlik) } else { p.exe.clone() };
    let ad = cozum.get(&yol).map(|c| c.ad.clone()).filter(|a| !a.is_empty()).unwrap_or_else(|| if magaza { p.baslik.clone() } else { p.exe.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string() });
    Uyg { ad, yol, exe: p.exe.clone(), kimlik: p.kimlik.clone(), ..Default::default() }
}
/// Bardaki öğeler: önce sabitlenenler (kendi sırasıyla), sonra açık programlar ilk görülme sırasıyla. Pencere geçişi sırayı değiştirmez.
fn ogeler(sabit: &[Uyg], m: &Masa, eski: &[Oge], cozum: &HashMap<String, konak::Cozum>) -> Vec<Oge> {
    let mut l: Vec<Oge> = sabit.iter().map(|u| Oge { u: u.clone(), sabitli: true, ..Default::default() }).collect();
    let mut acik: Vec<Oge> = Vec::new();
    for p in &m.pencereler {
        let u = penceredeki(p, cozum);
        let o = match l.iter_mut().find(|o| !o.u.klasor() && o.u.ayni(&u)) { Some(o) => o, None => match acik.iter().position(|o| o.u.ayni(&u)) { Some(i) => &mut acik[i], None => { acik.push(Oge { u, ..Default::default() }); acik.last_mut().unwrap() } } };
        o.pencereler.push(p.h);
        if p.h == m.on { o.etkin = true }
        if m.dikkat.contains(&p.h) && p.h != m.on { o.dikkat = Some(f64::NAN) }
    }
    let sira = |o: &Oge| eski.iter().filter(|e| !e.sabitli).position(|e| e.u.ayni(&o.u)).unwrap_or(usize::MAX);
    acik.sort_by_key(sira); // kararlı sıralama: yeniler sonda, kendi aralarında geldikleri gibi
    l.extend(acik);
    let z = zaman();
    for o in &mut l {
        let e = eski.iter().find(|e| e.u.ayni(&o.u));
        if o.dikkat.is_some() { o.dikkat = Some(e.and_then(|e| e.dikkat).unwrap_or(z)) }
        if o.pencereler.is_empty() { o.aciliyor = e.and_then(|e| e.aciliyor).filter(|t| z - t < 10.0) }
    }
    l
}

/// Panelin eteğiyle oturabilmesi için barın çizgisi ne kadar uzun olmalı.
fn gereken(t: PanelTur, p: &Pencere, yon: Yon) -> f32 { match t { PanelTur::Baslatici => panel::gereken::<BaslaticiIcerik>(p, yon), PanelTur::Denetim => panel::gereken::<DenetimIcerik>(p, yon), PanelTur::Klasor => panel::gereken::<KlasorIcerik>(p, yon), PanelTur::Ad => panel::gereken::<AdIcerik>(p, yon), PanelTur::Onizleme => panel::gereken::<OnizlemeIcerik>(p, yon), PanelTur::Soru => panel::gereken::<SoruIcerik>(p, yon) } }

impl Kabuk {
    fn bar<R>(&self, f: impl FnOnce(&mut BarGorunum) -> R) -> Option<R> { let r = self.bar.ile::<BarGorunum, _>(|v, _| f(v)); self.bar.yenile(); r }
    /// Barı ekranın kenarına serer (pencere kenar boyunca tam uzunlukta; bar ortasında durur).
    fn yerlestir(&self) {
        let a = ayarlar::al();
        let (e, c) = pencere::ekran(HWND::default());
        let (x, y, w, h) = if self.cubuk_gizli { e } else { c };
        let o = self.bar.olcek();
        let kal = ((gorunum::KALIN + gorunum::PAY + gorunum::KENAR) * o).round() as i32;
        self.bar(|v| { v.yon = Yon::yeni(a.konum); v.en_uzun = (if a.konum >= 2 { h } else { w }) as f32 / o - 2.0 * gorunum::UC; });
        match a.konum { 0 => self.bar.yerlestir(x, y + h - kal, w, kal), 1 => self.bar.yerlestir(x, y, w, kal), 2 => self.bar.yerlestir(x, y, kal, h), _ => self.bar.yerlestir(x + w - kal, y, kal, h) }
        self.zemin();
        // açık panel çizgisiyle birlikte gider
        let Some((t, p)) = self.acik.and_then(|t| Some((t, self.pencere(t)?))) else { return };
        self.bar(|v| v.en_az = gereken(t, &p, Yon::yeni(a.konum)));
        let y = self.bar_yeri();
        match t { PanelTur::Baslatici => panel::tasi::<BaslaticiIcerik>(&p, y), PanelTur::Denetim => panel::tasi::<DenetimIcerik>(&p, y), PanelTur::Klasor => panel::tasi::<KlasorIcerik>(&p, y), PanelTur::Ad => panel::tasi::<AdIcerik>(&p, y), PanelTur::Onizleme => panel::tasi::<OnizlemeIcerik>(&p, y), PanelTur::Soru => panel::tasi::<SoruIcerik>(&p, y) }
    }
    /// Barın arkasındaki duvar kâğıdı ne kadar açık? Kâğıt ya da barın yeri değişince ölçülür.
    fn zemin(&self) {
        let Some(d) = &self.duvar else { return };
        let (e, b, o, s) = (pencere::ekran(HWND::default()).0, self.bar.yer(), self.bar.olcek(), self.bar.boyut());
        let (w, h) = (e.2.max(1) as f32, e.3.max(1) as f32);
        self.bar(|v| v.zemin = d.serit(kutu((b.0 - e.0) as f32 / w, (b.1 - e.1) as f32 / h, s.0 * o / w, s.1 * o / h), v.yon.dikey()));
    }
    fn bar_yeri(&self) -> BarYeri {
        let (b, o, y) = (self.bar.boyut(), self.bar.olcek(), self.bar.yer());
        let (yon, kok, uzun) = self.bar.ile::<BarGorunum, _>(|v, _| { let (k, u) = v.cizgi_yeri(if v.yon.dikey() { b.1 } else { b.0 }); (v.yon, k, u) }).unwrap_or((Yon::yeni(0), n(0.0, 0.0), 0.0));
        BarYeri { yon, kok: (y.0 + (kok.x * o).round() as i32, y.1 + (kok.y * o).round() as i32), uzun, olcek: o }
    }
    fn ogeleri_kur(&mut self) {
        let sabit = sabitler();
        let l = ogeler(&sabit, &self.masa, &self.bar.ile::<BarGorunum, _>(|v, _| v.ogeler.clone()).unwrap_or_default(), &self.cozum);
        let l: Vec<Oge> = l.into_iter().map(|mut o| { self.doldur(&mut o.u); for x in &mut o.u.uyeler { self.doldur(x) } o }).collect();
        // pencere listesi başlık değişiminde de gelir (saat gösteren uçbirim, çalan parçayı yazan tarayıcı): bar değişmediyse çizilmez
        if self.bar.ile::<BarGorunum, _>(|v, _| if v.ogeler != l { v.ogeler = l; true } else { false }) == Some(true) { self.bar.yenile() }
    }
    fn istenebilir(&mut self, k: String) -> bool { let z = zaman(); let e = self.istenen.get(&k).is_none_or(|t| z - t > 20.0); if e { self.istenen.insert(k, z); } e }
    /// Bilinen exe, kimlik ve simgeyi koyar; bilinmeyeni ister.
    fn doldur(&mut self, u: &mut Uyg) {
        if u.yol.starts_with("wbd:") || u.yol.starts_with("pencere:") { return }
        if let Some(c) = self.cozum.get(&u.yol) { if u.exe.is_empty() { u.exe = c.exe.clone() } if u.kimlik.is_empty() { u.kimlik = c.kimlik.clone() } }
        else if self.istenebilir(format!("ç{}", u.yol)) { let y = u.yol.clone(); konak::coz(&u.yol, move |c| { ile(|k| { k.cozum.insert(y.clone(), c); k.sabit_tazele(); k.ogeleri_kur() }); }) }
        if u.simge.is_none() { u.simge = self.simge.get(&u.yol).cloned().or_else(|| konak::simge_hazir(&u.yol, 96)) }
        if u.simge.is_none() && self.istenebilir(u.yol.clone()) { let y = u.yol.clone(); konak::simge(&u.yol, 96, move |r| { ile(|k| if let Some(r) = r { k.simge.insert(y, r); k.ogeleri_kur() }); }) }
    }
    /// Çözülen exe ve kimlikler sabitlenenlere işlensin (eşleşme bunlarla yapılır).
    fn sabit_tazele(&self) { let mut l = sabitler(); for u in &mut l { for x in std::iter::once(&mut *u) { if let Some(c) = self.cozum.get(&x.yol) { x.exe = c.exe.clone(); x.kimlik = c.kimlik.clone() } } for x in &mut u.uyeler { if let Some(c) = self.cozum.get(&x.yol) { x.exe = c.exe.clone(); x.kimlik = c.kimlik.clone() } } } sabit_kur(l) }

    // ---------- görünürlük
    fn gorunurluk(&mut self) {
        let a = ayarlar::al();
        if self.masa.durum == OnDurum::TamEkran { if self.bar.gorunur() { self.panel_kapat(true); self.bar.gizle() } return }
        let cek = self.masa.durum == OnDurum::Kapli && self.cubuk_gizli && !self.cagrildi && self.acik.is_none();
        let ortulu = self.masa.durum != OnDurum::Masaustu && !self.masa.masaustu;
        let y = (cek, a.cizgi, match a.bar_saat { 0 => self.masa.durum == OnDurum::Kapli || ortulu && a.saat_stil == 2, 1 => true, _ => false });
        if self.bar.ile::<BarGorunum, _>(|v, _| if (v.cekili, v.cizgi, v.saat) != y { (v.cekili, v.cizgi, v.saat) = y; true } else { false }) == Some(true) { self.bar.yenile() }
        if !self.bar.gorunur() { self.bar.goster() }
        self.olc();
        self.soruyu_getir_sonra();
    }
    fn soru_bekliyor(&self) -> bool { self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.bekliyor()).unwrap_or(false) }
    /// Yanıtlanmamış soru, kartı başka bir panel, tam ekran ya da ekran değişimi yüzünden kapandıysa bar boşalınca geri gelir.
    fn soruyu_getir_sonra(&self) {
        if self.acik == Some(PanelTur::Soru) { birazdan(|| { ile(|k| panel::boyut_degisti::<SoruIcerik>(&k.soru, 0.5)); }) } // açık ilerleme kartı soruya döndü: boyu değişir
        if self.acik.is_none() && self.soru_bekliyor() { birazdan(|| { ile(|k| if k.acik.is_none() && k.bar.gorunur() && k.soru_bekliyor() { k.panel_ac(PanelTur::Soru, 0.0) }); }) } }
    fn surukluyor(&self) -> bool { self.bar.ile::<BarGorunum, _>(|v, _| v.surukluyor()).unwrap_or(false) }
    fn imlec_barda(&self) -> bool {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let (y, b) = (self.bar_yeri(), (self.bar.yer(), self.bar.boyut_px()));
        let (u0, u1) = (y.kok, (y.uzun * y.olcek) as i32);
        let pay = (14.0 * y.olcek) as i32;
        let (x, yy) = (p.x, p.y);
        let boyunca = if y.yon.dikey() { yy >= u0.1 - pay && yy <= u0.1 + u1 + pay } else { x >= u0.0 - pay && x <= u0.0 + u1 + pay };
        boyunca && match y.yon.konum { 0 => yy >= u0.1 - pay, 1 => yy <= u0.1 + pay, 2 => x <= u0.0 + pay, _ => x >= u0.0 - pay } && x >= b.0.0 - 2 && x <= b.0.0 + b.1.0 + 2 && yy >= b.0.1 - 2 && yy <= b.0.1 + b.1.1 + 2
    }

    // ---------- paneller
    fn pencere(&self, t: PanelTur) -> Option<Pencere> { match t { PanelTur::Baslatici => self.baslatici.clone(), PanelTur::Denetim => self.denetim.clone(), PanelTur::Klasor => Some(self.klasor.clone()), PanelTur::Ad => Some(self.ad.clone()), PanelTur::Onizleme => Some(self.onizleme.clone()), PanelTur::Soru => Some(self.soru.clone()) } }
    /// Panelin kendisi de açık olduğunu söylüyor mu? Kendiliğinden kapanıp haberi ulaşmamış panel açık sayılırsa düğmesine ilk tık boşa gider.
    fn gercekten_acik(&self, t: PanelTur) -> bool {
        fn a<I: panel::Icerik>(p: &Pencere) -> bool { p.ile::<panel::Panel<I>, _>(|v, _| v.acik_mi()).unwrap_or(true) }
        let Some(p) = self.pencere(t) else { return false };
        match t { PanelTur::Baslatici => a::<BaslaticiIcerik>(&p), PanelTur::Denetim => a::<DenetimIcerik>(&p), PanelTur::Klasor => a::<KlasorIcerik>(&p), PanelTur::Ad => a::<AdIcerik>(&p), PanelTur::Onizleme => a::<OnizlemeIcerik>(&p), PanelTur::Soru => a::<SoruIcerik>(&p) }
    }
    fn panel_ac(&mut self, t: PanelTur, u: f32) {
        if self.acik == Some(t) && !self.gercekten_acik(t) { self.acik = None }
        if self.acik == Some(t) && !matches!(t, PanelTur::Klasor | PanelTur::Onizleme) { return self.panel_kapat(false) }
        if self.acik.is_some_and(|a| a != t) { self.panel_kapat(true) }
        // ilk açılış, açılıştan hemen sonraysa pencere henüz kurulmamış olabilir
        if t == PanelTur::Baslatici && self.baslatici.is_none() { self.baslatici = Some(bagla::<BaslaticiIcerik>(baslatici::kur(), &self.bar)) }
        if t == PanelTur::Denetim && self.denetim.is_none() { self.denetim = Some(bagla::<DenetimIcerik>(denetim::kur(), &self.bar)) }
        let Some(p) = self.pencere(t) else { return };
        self.acik = Some(t);
        self.gorunurluk();
        let yon = Yon::yeni(ayarlar::al().konum);
        let az = gereken(t, &p, yon);
        let once = self.bar_yeri().uzun;
        self.bar(|v| v.en_az = az);
        let y = self.bar_yeri();
        let u = u + (y.uzun - once) / 2.0; // bar bu panel için uzadıysa iki ucundan uzadı: düğmenin çizgideki yeri o kadar ilerledi
        match t { PanelTur::Baslatici => panel::ac::<BaslaticiIcerik>(&p, y, u, 0.0), PanelTur::Denetim => panel::ac::<DenetimIcerik>(&p, y, u, 1.0), PanelTur::Klasor => panel::ac::<KlasorIcerik>(&p, y, u, 0.5), PanelTur::Ad => panel::ac::<AdIcerik>(&p, y, u, 0.5), PanelTur::Onizleme => panel::ac::<OnizlemeIcerik>(&p, y, u, 0.5), PanelTur::Soru => panel::ac::<SoruIcerik>(&p, y, y.uzun / 2.0, 0.5) }
        self.bar(|v| v.baslatici_acik = t == PanelTur::Baslatici);
    }
    fn panel_kapat(&mut self, hemen: bool) {
        let Some(t) = self.acik.take() else { return };
        let Some(p) = self.pencere(t) else { return };
        fn k<I: panel::Icerik>(p: &Pencere, hemen: bool) { if hemen { panel::hemen_kapat::<I>(p) } else { panel::kapat::<I>(p) } }
        match t { PanelTur::Baslatici => k::<BaslaticiIcerik>(&p, hemen), PanelTur::Denetim => k::<DenetimIcerik>(&p, hemen), PanelTur::Klasor => k::<KlasorIcerik>(&p, hemen), PanelTur::Ad => k::<AdIcerik>(&p, hemen), PanelTur::Onizleme => k::<OnizlemeIcerik>(&p, hemen), PanelTur::Soru => k::<SoruIcerik>(&p, hemen) }
        self.kapandi(t);
    }
    fn kapandi(&mut self, t: PanelTur) {
        if self.acik == Some(t) { self.acik = None }
        if self.acik.is_none() {
            // panel, içinden sürüklenen şey bırakılmadan kapandıysa (Esc, başka pencereye geçiş) bardaki gölgesi kalmasın
            self.bar(|v| { v.baslatici_acik = false; let t = v.disaridan(&Uyg::default(), None); if t { tasinan::bitir() } t });
            sonra(170, || { ile(|k| if k.acik.is_none() { k.bar(|v| v.en_az = 0.0); }); }); // panel çizgiye indikten sonra bar eski boyuna döner
            if self.cagrildi { self.cekil_bekle(); self.soruyu_getir_sonra() } else { self.gorunurluk() } }
    }
    /// Kullanıcı gerçekten başka programa mı geçti? Pencere listesi gecikmeli gelir: panelden panele geçerken kapanan panelin ardından
    /// bir an öne gelen eski pencerenin haberi, yeni açılan paneli kapatmasın. Panel henüz ekrana çıkmadıysa (ilk karesi çiziliyor,
    /// öne gelmeyi sonra isteyecek) ya da ön pencere şu an bizimse geçilmemiştir.
    fn disari_gecildi(&self) -> bool {
        let Some(p) = self.acik.and_then(|t| self.pencere(t)) else { return false };
        unsafe { let on = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow(); !on.is_invalid() && !bizim(on.0 as isize) && windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(p.hwnd()).as_bool() }
    }
    fn u_yeri(&self, i: usize) -> f32 { self.bar.ile::<BarGorunum, _>(|v, _| v.oge_yeri(i)).unwrap_or(0.0) }
    fn baslatici_yeri(&self) -> f32 { self.bar.ile::<BarGorunum, _>(|v, _| v.baslatici_yeri()).unwrap_or(33.0) }

    fn eylem(&mut self, e: Eylem) {
        let oge = |k: &Kabuk, i: usize| k.bar.ile::<BarGorunum, _>(|v, _| v.ogeler.get(i).cloned()).flatten();
        match e {
            Eylem::Baslatici(u) => self.panel_ac(PanelTur::Baslatici, u),
            Eylem::Denetim(u) => self.panel_ac(PanelTur::Denetim, u),
            Eylem::Klasor(i, u) => {
                let Some(o) = oge(self, i) else { return };
                let ayni = self.acik == Some(PanelTur::Klasor) && self.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k.yol == o.u.yol).unwrap_or(false);
                if ayni { return self.panel_kapat(false) }
                self.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k = o.u);
                self.panel_ac(PanelTur::Klasor, u);
            }
            Eylem::KlasorAdi(yol) => {
                let Some((i, ad)) = self.bar.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().position(|o| o.u.yol == yol).map(|i| (i, v.ogeler[i].u.ad.clone()))).flatten() else { return };
                self.ad.ile::<panel::Panel<AdIcerik>, _>(|v, _| v.i.sor(&ad, move |yeni| birazdan(move || { ile(|k| k.sabit_degis(|l| model::klasor_adi(l, &yol, &yeni))); })));
                let u = self.u_yeri(i);
                self.panel_ac(PanelTur::Ad, u);
            }
            Eylem::Ayarlar => ayar_pencere::ac(),
            Eylem::MasaustuGoster => is(|| { let _ = masaustu_goster(); }),
            Eylem::BildirimMerkezi => is(|| unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, None, windows::core::w!("ms-actioncenter:"), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL); }),
            Eylem::Cik => self.komut(Komut::Cik),
            Eylem::Ac(i) => if let Some(o) = oge(self, i) { self.ac(&o) },
            Eylem::YeniPencere(u) => if !u.yol.starts_with("pencere:") { baslat(&u) },
            Eylem::BildirimSimgeleri => cubuk::kullan(),
            Eylem::PencereyiKapat(h) => pencereler::kapat(h, self.pid(h)),
            Eylem::Medya(k) => medya::komut(k),
            Eylem::Tasiniyor(u) => tasinan::basla(&u, &self.bar),
            Eylem::Masaustune(u) => self.masaustune(u, None),
            Eylem::Sabitler(m) => { if let Some(l) = self.bar.ile::<BarGorunum, _>(|v, _| v.sabitler()) { sabit_kur(l) } ayarlar::sirali_yaz("sabit.txt", m); self.ogeleri_kur(); self.klasoru_tazele() }
            Eylem::Onizle(i, u) => {
                let Some(o) = oge(self, i) else { return };
                if self.acik.is_some_and(|a| a != PanelTur::Onizleme) { return }
                let l: Vec<PencereBilgi> = o.pencereler.iter().filter_map(|h| self.masa.pencereler.iter().find(|p| p.h == *h).cloned()).collect();
                if l.is_empty() { return }
                let sekme = l.iter().filter(|p| sekmeler::sekmeli(&p.exe)).map(|p| (p.h, p.baslik.clone())).collect::<Vec<_>>();
                let en = self.bar.boyut();
                self.onizleme.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| v.i.kur(l, en.0.max(en.1).min(1600.0)));
                self.panel_ac(PanelTur::Onizleme, u);
                // sekme adları gelince panel yalnız boy değiştirir: aynı yerinde yeniden yerleşir
                if !sekme.is_empty() { sekmeler::oku(sekme, move |h, l| { ile(|k| if k.acik == Some(PanelTur::Onizleme) { k.onizleme.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| v.i.sekmeler(h, l.clone())); panel::boyut_degisti::<OnizlemeIcerik>(&k.onizleme, 0.5) }); }) }
            }
            Eylem::OnizleBirak => if self.acik == Some(PanelTur::Onizleme) { sonra(140, || { ile(Kabuk::onizleme_denetle); }); },
            Eylem::GorevCubugu => { let g = !self.cubuk_gizli; self.cubuk(g) }
            Eylem::Acilis => acilis::kur(!self.acilis, |a| { ile(|k| { k.acilis = a; k.bar(|v| v.acilis = a) }); }),
            Eylem::Belir => { sonra(110, || { ile(|k| if k.imlec_barda() { k.cagrildi = true; k.gorunurluk(); k.cekil_bekle() }); }); }
            Eylem::Cekil => if self.cagrildi { self.cekil_bekle() },
            Eylem::GostergeSor => { let g = ayarlar::al().gosterge; if matches!(g, 1 | 2) { self.bar(|v| if let Some(x) = &mut v.gosterge { olculuyor(&mut x.ipucu) }); olcum::en_cok(g == 2, move |l| { ile(|k| { let bas = gosterge(g).map(|x| x.ipucu).unwrap_or_default(); let yazi = std::iter::once(bas).chain(l.iter().map(|(a, d)| format!("{a}  {d}"))).collect::<Vec<_>>().join("\n"); k.bar(|v| if let Some(x) = &mut v.gosterge { x.ipucu = yazi }) }); }) } }
        }
    }
    fn cekil_bekle(&mut self) { if !std::mem::replace(&mut self.cekil_bakiyor, true) { cekil_bak(0) } }
    fn pid(&self, h: isize) -> u32 { self.masa.pencereler.iter().find(|p| p.h == h).map_or(0, |p| p.pid) }
    fn ac(&mut self, o: &Oge) {
        match o.pencereler.first() {
            Some(h) if self.masa.on == *h => pencereler::kucult(*h, self.pid(*h)),
            Some(h) => pencereler::one_getir(*h, self.pid(*h)),
            None if o.u.yol.starts_with("pencere:") => {}
            None => baslat(&o.u),
        }
    }
    /// Simge ölü görünmesin: neden açılmadığı söylenir, artık olmayan program buradan bardan çıkarılabilir.
    fn acilamadi(&mut self, u: Uyg) {
        self.bar(|v| for o in &mut v.ogeler { if o.u.yol == u.yol { o.aciliyor = None } });
        if self.soru_bekliyor() || !sabitler().iter().any(|s| s.yol == u.yol) { return }
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor("Açılamadı", &format!("“{}” taşınmış ya da kaldırılmış olabilir.", u.ad), "Bardan kaldır", "Kalsın", None, move |e| if e == Some(true) { ile(|k| k.sabit_degis(|l| l.retain(|s| s.yol != u.yol))); }));
        self.soruyu_getir_sonra();
    }
    fn onizleme_denetle(&mut self) {
        if self.acik != Some(PanelTur::Onizleme) { return }
        let icerde = self.onizleme.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| v.i.icerde).unwrap_or(false);
        let simgede = self.bar.ile::<BarGorunum, _>(|v, _| v.onizleniyor()).unwrap_or(false);
        if !icerde && !simgede { self.panel_kapat(false) }
    }
    /// Kullanıcının isteği: ayara yazılır, görev çubuğundan istenir. Bar, çubuk gerçekten gizlenince ya da dönünce yer değiştirir.
    fn cubuk(&mut self, gizle: bool) {
        self.cubuk_istek = gizle;
        if gizle { cubuk::gizle() } else { cubuk::goster() }
        if ayarlar::al().cubuk_gizle != gizle { ayarlar::degistir(|a| a.cubuk_gizle = gizle) }
    }
    fn cubuk_durumu(&mut self, gizli: bool) {
        self.cubuk_gizli = gizli;
        self.bar(|v| v.cubuk_gizli = gizli);
        self.yerlestir();
        self.gorunurluk();
        // bu bilgisayarda (bu Windows yapısında) ilk kez: bar görünmüyor ya da kullanılamıyorsa kimse görev çubuksuz kalmasın
        if gizli { is_sonra(|| ayar::yerel_oku(ONAY).map_or(Some(true), |y| (y.trim() != surum().to_string()).then_some(false)), |ilk| if let Some(ilk) = ilk { sonra(400, move || { ile(|k| k.cubuk_sor(ilk)); }); }) }
    }
    /// `ilk`: bu bilgisayarda hiç yanıtlanmadı. O zaman "Böyle kalsın" Windows ile birlikte açılmayı da kurar; sonradan kapatılmışsa yeni Windows yapısındaki soru onu geri açmaz.
    fn cubuk_sor(&mut self, ilk: bool) {
        if !self.cubuk_gizli { return }
        // başka bir soru yanıt bekliyorsa onun yanıtını ezme: sırası gelince sor
        if self.soru_bekliyor() { sonra(5000, move || { ile(|k| k.cubuk_sor(ilk)); }); return }
        let m = if ilk { "Yerini bu bar aldı, Windows ile birlikte de açılacak. Böyle kalsın mı? Yanıt vermezsen görev çubuğu kendiliğinden geri gelir." } else { "Yerini bu bar aldı. Böyle kalsın mı? Yanıt vermezsen görev çubuğu kendiliğinden geri gelir." };
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor("Windows görev çubuğu gizlendi", m, "Böyle kalsın", "Geri getir", Some(15.0), move |e| {
            match e { Some(true) => { is(|| { ayar::yerel_yaz(ONAY, &surum().to_string()); }); if ilk { acilis::ilk_kur(|a| { ile(|k| { k.acilis = a; k.bar(|v| v.acilis = a) }); }) } } Some(false) => { ile(|k| k.cubuk(false)); } None => cubuk::goster() }
        }));
        self.soruyu_getir_sonra();
    }
    fn prtsc_sor(&mut self) {
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor("PrtScn tuşu", "Bu tuşu şimdi Windows'un Ekran Alıntısı Aracı kullanıyor. Win Bar Desktop'ın ekran görüntüsü aracını açsın mı?", "Evet, bunu açsın", "Olduğu gibi kalsın", None, |e| {
            if e.is_some() { is(|| { ayar::yerel_yaz(PRTSC_SORULDU, "1"); }) }
            if e == Some(true) { prtsc::devral() }
        }));
        self.soruyu_getir_sonra();
    }
    /// Yeni sürüm kartı: tek tıkla iner ve kurulur.
    fn guncelle_sor(&mut self, s: Surum) {
        let m = format!("Şu an {} kullanıyorsun. {} indirilir, program yeni sürümle kendiliğinden yeniden açılır. Ayarların ve sabitlediklerin yerinde kalır.", guncelle::bizim(), guncelle::boyut_yazi(s.boyut));
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor(&format!("Yeni sürüm hazır: {}", s.ad), &m, "İndir ve kur", "Sonra", Some(60.0), move |e| match e {
            Some(true) => { guncelle::kur(|h| { ile(|k| k.guncelle_olmadi(&h)); }); sonra(250, || { ile(Kabuk::guncelle_izle); }); }
            Some(false) => guncelle::ertele(&s, 7),
            None => guncelle::ertele(&s, 1), // ekranın başında değildi
        }));
        self.soruyu_getir_sonra();
    }
    fn guncelle_izle(&mut self) {
        let Durum::Iniyor(s, _) = guncelle::durum() else { return };
        if self.acik.is_some() || self.soru_bekliyor() || !self.bar.gorunur() { return } // ilerleme Ayarlar'da da görünür
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.izle(&format!("{} sürümü iniyor", s.ad), "Bitince bar bir an kaybolur ve yeni sürümle geri gelir.", || match guncelle::durum() { Durum::Iniyor(_, o) => Some(o), Durum::Kuruluyor(_) => Some(1.0), _ => None }));
        self.panel_ac(PanelTur::Soru, 0.0);
    }
    fn guncelle_olmadi(&mut self, neden: &str) {
        if self.soru_bekliyor() { return } // neden Ayarlar'da da yazılı
        if self.acik == Some(PanelTur::Soru) { self.panel_kapat(true) }
        self.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor("Güncelleme kurulamadı", neden, "İndirme sayfasını aç", "Kapat", None, |e| if e == Some(true) { calis::ac(&format!("{}/releases/latest", guncelle::DEPO), |_| {}) }));
        self.soruyu_getir_sonra();
    }
    /// Açık klasör panelinden bara sürüklenen üye klasörden çıktı: panel eski üyeyi göstermesin; boşalan klasörün paneli kapanır.
    fn klasoru_tazele(&mut self) {
        if self.acik != Some(PanelTur::Klasor) { return }
        let Some(yol) = self.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k.yol.clone()) else { return };
        match self.bar.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().position(|o| o.u.yol == yol).map(|i| (i, v.ogeler[i].u.clone()))).flatten() {
            Some((i, u)) => { self.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k = u); let u = self.u_yeri(i); self.panel_ac(PanelTur::Klasor, u) }
            None => self.panel_kapat(false),
        }
    }
    fn sabit_degis(&mut self, f: impl FnOnce(&mut Vec<Uyg>)) { let mut l = sabitler(); f(&mut l); let m = model::yaz(&l); sabit_kur(l); ayarlar::sirali_yaz("sabit.txt", m); self.ogeleri_kur() }
    /// Dosyası masaüstüne geldikten sonra bardan kalkar; gelemezse yerinde kalır ve nedeni sorulur.
    fn masaustune(&mut self, u: Uyg, klasor: Option<String>) {
        isler::masaustune(u.yol.clone(), u.ad.clone(), std::sync::Arc::new(move |d| if let isler::IsDurum::Bitti(s) = d { let (u, klasor) = (u.clone(), klasor.clone()); birazdan(move || cikti(u, klasor, s)) }));
    }
    fn komut(&mut self, k: Komut) {
        match k {
            Komut::Ayarlar => { self.panel_kapat(false); ayar_pencere::ac() }
            Komut::SabitDegis(u) => self.sabit_degis(|l| model::degistir(l, &u)),
            Komut::Masaustune(u, klasor) => self.masaustune(u, klasor),
            Komut::Surukle(u, (x, y)) => { if self.acik == Some(PanelTur::Klasor) && u.masaya_cikar() { tasinan::basla(&u, &self.bar) } let (b, o) = (self.bar.yer(), self.bar.olcek()); let yer = n((x - b.0) as f32 / o, (y - b.1) as f32 / o); self.bar(|v| v.disaridan(&u, Some(yer))); }
            Komut::SurukleBirak => {
                let i = self.imlec_barda(); let b = self.bar.clone();
                let u = b.ile::<BarGorunum, _>(|v, p| if i { v.disaridan_birak(p); None } else { let u = v.disaridan_gelen(); v.disaridan(&Uyg::default(), None); u }).flatten(); b.yenile();
                // klasör panelinden masaüstüne bırakıldı
                if self.acik == Some(PanelTur::Klasor) && let Some(u) = u.filter(|u| u.masaya_cikar() && tasinan::masaustunde()) { let k = self.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k.yol.clone()); self.masaustune(u, k) }
            }
            Komut::SurukleIptal => { self.bar(|v| v.disaridan(&Uyg::default(), None)); }
            Komut::PanelKapat => self.panel_kapat(false),
            Komut::GorevCubugu(g) => self.cubuk(g),
            Komut::Cik => dongu::cik(),
        }
    }
    fn ayar_degisti(&mut self) {
        // duvar rengi yürürken (400 ms, sekiz adım) yerleşim ve ölçüm değişmez: tema yeter
        let a = Ayarlar { duvar: Renk::SIYAH, ..ayarlar::al() };
        if self.gorulen.as_ref() == Some(&a) { return }
        self.gorulen = Some(a.clone());
        self.bar(|v| { v.kip = a.bar; v.saydam = if aygit::hafif_kip() { 0.0 } else { a.saydam }; });
        if a.cubuk_gizle != self.cubuk_istek { self.cubuk(a.cubuk_gizle) } // ayar başka bir penceremizden değişti
        self.yerlestir();
        self.gosterge_yenile();
        self.gorunurluk();
        self.olc();
    }
    /// Bellek ve işlemci yalnız bar görünürken 2 sn'de bir ölçülür; pil, Windows'un bildirimiyle gelir.
    fn olc(&mut self) {
        if self.olcuyor || !self.olculur() { return }
        self.olcuyor = true;
        sonra(2000, || { ile(|k| { k.olcuyor = false; if k.olculur() { k.gosterge_yenile(); k.olc() } }); });
    }
    fn olculur(&self) -> bool { matches!(ayarlar::al().gosterge, 1 | 2) && self.bar.gorunur() && dongu::ekran_acik() && !dongu::oturum_kilitli() && !self.bar.ile::<BarGorunum, _>(|v, _| v.cekili).unwrap_or(false) }
    /// Yüzde ya da tür değişince bar çizilir; yalnız ipucu değiştiyse (bellek GB'ı, pil süresi, fiş) sessizce güncellenir.
    fn gosterge_yenile(&self) { let g = gosterge(ayarlar::al().gosterge); self.bar.ile::<BarGorunum, _>(|v, _| gosterge_koy(&mut v.gosterge, g)).unwrap_or(false).then(|| self.bar.yenile()); }
}
/// Yeni ölçümü yerine koyar. İmleç göstergedeyken gelen "en çok tüketenler" listesi (ipucunun alt satırları) aynı türde kalır:
/// her ölçümde silinip iki saniye sonra yeniden gelmesin. Dönen: görünen bir şey değişti mi.
fn gosterge_koy(eski: &mut Option<Gosterge>, mut yeni: Option<Gosterge>) -> bool {
    if let (Some(e), Some(y)) = (eski.as_ref(), yeni.as_mut()) { if e.renk == y.renk { if let Some((_, liste)) = e.ipucu.split_once('\n') { y.ipucu = format!("{}\n{liste}", y.ipucu) } } }
    let d = eski.as_ref().map(|x| (x.yuzde, x.renk)) != yeni.as_ref().map(|x| (x.yuzde, x.renk));
    *eski = yeni;
    d
}
fn baslat(u: &Uyg) { let u = u.clone(); calis::ac(&u.yol.clone(), move |tamam| if !tamam { ile(|k| k.acilamadi(u)); }) }
fn pil_yazisi(yuzde: u8, fiste: bool, kalan_dk: Option<u32>) -> String { format!("Pil: %{yuzde}{}", if fiste { ", fişte".to_string() } else { kalan_dk.map_or(String::new(), |d| format!(", {} kaldı", olcum::sure_yazi(d))) }) }
/// Listenin ilk ölçümü yarım saniye sürer: o arada ipucunda tek satır durur.
fn olculuyor(ipucu: &mut String) { if !ipucu.contains('\n') { ipucu.push_str("\nÖlçülüyor…") } }
fn gosterge(tur: u8) -> Option<Gosterge> {
    match tur {
        0 => olcum::pil().map(|p| Gosterge { yuzde: p.yuzde, renk: Renk::h(if p.yuzde <= 15 && !p.fiste { 0xF2777A } else { 0x5EE07A }), ipucu: pil_yazisi(p.yuzde, p.fiste, olcum::pil_kalan()) }),
        1 => { let (y, k, t) = olcum::bellek(); Some(Gosterge { yuzde: y, renk: Renk::h(0x6FB6FF), ipucu: format!("Bellek: {k:.1} / {t:.1} GB").replace('.', ",") }) }
        2 => { let y = olcum::islemci(); Some(Gosterge { yuzde: y, renk: Renk::h(0xFFB454), ipucu: format!("İşlemci: %{y}") }) }
        _ => None,
    }
}
/// Masaüstüne çıkarma bitti. Bir şey sürüklenirken öğe listesi değişmez (sürüklenen, sırasıyla anılır); yanıt bekleyen başka soru da ezilmez.
fn cikti(u: Uyg, klasor: Option<String>, s: depo::Sonuc) {
    let bitti = ile(|k| {
        if sol_basili() || k.surukluyor() || !s.tamam && k.soru_bekliyor() { return false }
        if s.tamam { k.sabit_degis(|l| model::kaldir(l, klasor.as_deref(), &u.yol)); k.klasoru_tazele(); return true }
        k.panel_kapat(false);
        let (yol, klasor) = (u.yol.clone(), klasor.clone());
        k.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor(&format!("“{}” masaüstüne çıkarılamadı", u.ad), &s.ileti, "Bardan kaldır", "Kalsın", None, move |e| if e == Some(true) { ile(|k| k.sabit_degis(|l| model::kaldir(l, klasor.as_deref(), &yol))); }));
        k.soruyu_getir_sonra(); true
    });
    if bitti != Some(true) { sonra(if s.tamam { 100 } else { 1000 }, move || cikti(u, klasor, s)); }
}
/// Bar kenardan çağrıldıysa: imleç uzaklaşınca (iki bakışta üst üste) yeniden çekilir. Aynı anda tek bakış zinciri çalışır:
/// barın üstüne her girip çıkışta yeni bir zincir eklenirse çeyrek saniyelik bakışlar çoğalır.
fn cekil_bak(uzak: u8) {
    sonra(250, move || {
        let surer = ile(|k| {
            if !k.cagrildi || k.acik.is_some() { k.cekil_bakiyor = false; return None } // panel kapanınca yeniden başlatılır
            let menu = bul_tur::<menu::MenuGorunum>().is_some();
            let u = if k.imlec_barda() || menu || k.surukluyor() { 0 } else { uzak + 1 };
            if u >= 2 { (k.cagrildi, k.cekil_bakiyor) = (false, false); k.gorunurluk(); None } else { Some(u) }
        });
        match surer { Some(Some(u)) => cekil_bak(u), Some(None) => {} None => cekil_bak(uzak) }
    });
}
/// Paneli barla eşler: yükselirken bar da çizilsin, kendiliğinden kapanınca kabuk bilsin.
fn bagla<I: panel::Icerik>(p: Pencere, bar: &Pencere) -> Pencere {
    let bar = bar.clone(); // K üstünden gitmez: panel, kabuk ödünçteyken kapatılırsa bar eski halinde kalırdı
    p.ile::<panel::Panel<I>, _>(|v, p| { v.yenilenen = Some(Box::new(move || bar.yenile())); let no = p.no(); v.kapandiginda = Some(std::rc::Rc::new(move || birazdan(move || { ile(|k| for t in [PanelTur::Baslatici, PanelTur::Denetim, PanelTur::Klasor, PanelTur::Ad, PanelTur::Onizleme, PanelTur::Soru] { if k.pencere(t).is_some_and(|p| p.no() == no) { k.kapandi(t) } }); }))); });
    p
}
/// PrtScn'i Windows'un aracı tutuyorsa bir kez sorulur (22H2'den beri bizim kaydımız başarılı görünür ama tuş yine ona gider: karar kayıtla değil
/// Windows'un ayarıyla verilir); başka program (OneDrive, Dropbox) tutuyorsa bir süre arada yeniden denenir.
fn prtsc_bak(kalan: u32) {
    if !ayar::deneme().is_empty() { return } // deneme masaüstünde tuş hiç alınmaz, soru da sorulmaz
    let Some(bizde) = dongu::kisayol_bizde(VK_SNAPSHOT, HOT_KEY_MODIFIERS(0)) else { return };
    is_sonra(|| prtsc::windowsun() && ayar::yerel_oku(PRTSC_SORULDU).is_none(), move |sorulur| {
        if sorulur {
            let soruldu = ile(|k| { let bos = k.acik.is_none() && !k.soru_bekliyor() && k.masa.durum != OnDurum::TamEkran; if bos { k.prtsc_sor() } bos }) == Some(true);
            if !soruldu { sonra(30_000, move || prtsc_bak(kalan)); }
            return
        }
        if bizde { return }
        dongu::kisayol_tazele();
        if kalan > 0 { sonra(10_000, move || prtsc_bak(kalan - 1)); }
    })
}
/// Açılıştan biraz sonra ve altı saatte bir yeni sürüme bakar; ağ yoksa yarım saat sonra yeniden.
fn guncelle_bak(ms: u32) {
    sonra(ms, || {
        if !ayarlar::al().guncelle || !guncelle::kendiliginden() { return guncelle_bak(6 * 3_600_000) }
        guncelle::denetle(false, |ulasti| { guncelle_goster(); guncelle_bak(if ulasti { 6 * 3_600_000 } else { 1_800_000 }) });
    });
}
/// Kart, bar boşken ve kullanıcı ekranın başındayken çıkar.
fn guncelle_goster() {
    thread_local! { static BEKLIYOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    let Durum::Var(s) = guncelle::durum() else { return };
    if BEKLIYOR.get() || !ayarlar::al().guncelle { return }
    let bos = || ile(|k| k.acik.is_none() && !k.soru_bekliyor() && k.masa.durum != OnDurum::TamEkran && dongu::ekran_acik() && !dongu::oturum_kilitli()) == Some(true);
    let sonra_yine = || { BEKLIYOR.set(true); sonra(60_000, || { BEKLIYOR.set(false); guncelle_goster() }); };
    if !bos() { return sonra_yine() }
    is_sonra(move || guncelle::sorulur_esz(&s).then_some(s), move |s| if let Some(s) = s { if !ayarlar::al().guncelle || !matches!(guncelle::durum(), Durum::Var(_)) { return } if bos() { ile(|k| k.guncelle_sor(s)); } else { sonra_yine() } })
}
/// Az önce güncellendiysek söyle.
fn guncellendi() {
    is_sonra(guncelle::guncellendi_esz, |e| if e { ile(|k| if !k.soru_bekliyor() {
        k.soru.ile::<panel::Panel<SoruIcerik>, _>(|v, _| v.i.sor(&format!("{} sürümü kuruldu", guncelle::bizim()), "Ayarların ve sabitlediklerin yerinde.", "Neler değişti", "Tamam", Some(12.0), |e| if e == Some(true) { calis::ac(&format!("{}/releases/latest", guncelle::DEPO), |_| {}) }));
        k.soruyu_getir_sonra()
    }); })
}
/// AltGr, Windows'ta Ctrl+Alt'tır: Türkçe Q'da @ € ₺ yazarken (AltGr basılıyken boşluk, E ile T'nin arasındaki R) genel kısayol çalışmasın.
fn altgr() -> bool { unsafe { GetAsyncKeyState(VK_RMENU.0 as i32) < 0 } }
const PRTSC_SORULDU: &str = "prtsc-sorusu.txt";
/// Windows'un evet / hayır kutusu: kendi penceremiz henüz yokken.
fn sor(m: &str) -> bool { unsafe { windows::Win32::UI::WindowsAndMessaging::MessageBoxW(None, &windows::core::HSTRING::from(m), windows::core::w!("Win Bar Desktop"), windows::Win32::UI::WindowsAndMessaging::MB_YESNO | windows::Win32::UI::WindowsAndMessaging::MB_ICONQUESTION | windows::Win32::UI::WindowsAndMessaging::MB_SETFOREGROUND) == windows::Win32::UI::WindowsAndMessaging::IDYES } }
/// Kendi pencerelerimiz çizilemiyorsa Windows'un ileti kutusu.
pub fn soyle(m: &str) { unsafe { windows::Win32::UI::WindowsAndMessaging::MessageBoxW(None, &windows::core::HSTRING::from(m), windows::core::w!("Win Bar Desktop"), windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION); } }
/// Pencere bu sürecin mi?
fn bizim(h: isize) -> bool { let mut p = 0; unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(HWND(h as _), Some(&mut p)); } p == std::process::id() }
/// 2.x sürümleri her güncellemede %TEMP%\.net altına ~145 MB açardı ve silmezdi; o klasörler yalnız bizimdir.
fn eski_artik() { if let Some(t) = std::env::var_os("TEMP").filter(|_| ayar::deneme().is_empty()) { for a in ["WinBarDesktop", "Kabuk", "Liman"] { let k = std::path::Path::new(&t).join(".net").join(a); if k.is_dir() { let _ = std::fs::remove_dir_all(k); } } } }
/// Windows görev çubuğuna sabitlenenler: kısayollar, sabitlenme (oluşturulma) sırasıyla.
fn gorev_cubugundan(k: &std::path::Path) -> Vec<Uyg> {
    let mut l: Vec<_> = std::fs::read_dir(k).into_iter().flatten().flatten().map(|d| (d.metadata().and_then(|m| m.created()).ok(), d.path())).filter(|(_, y)| y.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    l.sort();
    l.iter().filter_map(|(_, y)| dosya_uyg(&y.to_string_lossy())).collect()
}
/// Diskteki dosya, program ya da klasör bar öğesi olarak; yoksa (ya da posta ekinden alınmış geçici dosyaysa) None.
fn dosya_uyg(y: &str) -> Option<Uyg> {
    let p = std::path::Path::new(y);
    let m = std::fs::metadata(p).ok().filter(|_| !p.starts_with(std::env::temp_dir()))?;
    let ad = if m.is_dir() { p.file_name() } else { p.file_stem() };
    Some(Uyg::yeni(&ad.map_or(y.trim_end_matches('\\').into(), |a| a.to_string_lossy()), y))
}
/// Gezgin'den (ya da Dosyalar'dan) bara sürüklenen dosya, program, klasör: yeri açılır, bırakınca oraya sabitlenir. Dosyanın kendisine
/// dokunulmaz: dönen hedef hiçbir sürücüde olmadığından işlem "kopyala" görünür.
fn dosya_birak(o: BirakOlay) -> Option<String> {
    match o {
        BirakOlay::Uzerinde(x, y) => { ile(|k| {
            if k.bar.ile::<BarGorunum, _>(|v, _| v.cekili) == Some(true) { k.eylem(Eylem::Belir) }
            else if k.bar.ile::<BarGorunum, _>(|v, _| v.disaridan(&Uyg::default(), Some(n(x, y)))) == Some(true) { k.bar.yenile() }
        }); }
        BirakOlay::Ayrildi => { ile(|k| k.bar(|v| v.disaridan(&Uyg::default(), None))); }
        BirakOlay::Birakildi(l, _, x, y) => is_sonra(move || l.iter().filter_map(|y| dosya_uyg(y)).collect::<Vec<_>>(), move |l| { ile(|k| { k.bar.ile::<BarGorunum, _>(|v, p| v.dosya_birak(l, n(x, y), p)); k.bar.yenile() }); }),
    }
    Some("bar:".into())
}
fn medya_ver(m: Option<medya::MedyaDurum>) { ile(|k| k.bar(|v| v.medya = m)); }

const ONAY: &str = "cubuk-onayi.txt";
/// Win+D'nin yaptığı.
fn masaustu_goster() -> windows::core::Result<()> { use windows::Win32::{System::Com::*, UI::Shell::*}; unsafe { CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER)?.ToggleDesktop() } }
/// "Yönetici olarak çalıştır" ile açıldıysak bardan açılan her program da yönetici olurdu: Gezgin üzerinden normal yetkiyle yeniden aç.
fn yetkiyi_birak() -> bool {
    use windows::Win32::{Foundation::HANDLE, Security::*, System::Threading::*};
    let (mut t, mut e, mut n) = (HANDLE::default(), TokenElevationTypeDefault, 0);
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return false }
        let r = GetTokenInformation(t, TokenElevationType, Some(&mut e as *mut _ as _), 4, &mut n);
        let _ = windows::Win32::Foundation::CloseHandle(t);
        if r.is_err() || e != TokenElevationTypeFull { return false } // UAC kapalıysa yapılacak bir şey yok
    }
    let y = ayar::yerel_yol("yetki.txt");
    if std::fs::metadata(&y).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|g| g.as_secs() < 60)) { return false } // az önce denendi: döngüye girme
    let _ = std::fs::write(&y, b"");
    let (Ok(exe), Some(w)) = (std::env::current_exe(), std::env::var_os("SystemRoot")) else { return false };
    std::process::Command::new(std::path::Path::new(&w).join("explorer.exe")).raw_arg(format!("\"{}\"", exe.display())).spawn().is_ok() // tırnaksız yolda virgülü Gezgin ayraç sayar
}
/// Açılışta başka bir program sabit.txt'yi tutuyordu: bar sabitlenensiz kalmasın. O arada sabitlenen de kaybolmaz.
fn sabiti_tamamla() {
    sonra(3000, || is_sonra(|| ayar::oku_hali("sabit.txt"), |m| match m {
        ayar::Okuma::Metin(m) => { ile(|k| k.sabit_degis(|l| *l = birlesik(model::oku(&m), l))); }
        ayar::Okuma::Okunamadi => sabiti_tamamla(),
        ayar::Okuma::Yok => {}
    }));
}
fn birlesik(mut l: Vec<Uyg>, yeni: &[Uyg]) -> Vec<Uyg> { for u in yeni { if !l.iter().any(|x| x.ayni(u)) { l.push(u.clone()) } } l }
/// Kabuk sürecinin tamamı.
pub fn calistir(acilista: &[String]) -> ! {
    if yetkiyi_birak() { dongu::bitir(0) }
    // Başka programlar işlemciyi doldurmuşken de kabuk akıcı kalsın (yazılımsal çizim işlemcide geçer): arayüz ve çizici normalin bir basamak
    // üstünde, arka plan işçileri onların bir basamak altında (dongu::arka_oncelik; ilk iş parçacığından önce ayarlanır).
    // Bardan açılan programlar bunu devralmaz.
    unsafe { use windows::Win32::System::Threading::*; let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS); }
    let gecici = ayar::gecici_kopya();
    let tasinacak = ayar::deneme().is_empty() && (gecici || ayar::bos());
    let mut onceki = None;
    if !tek::ilk_mi("kabuk") {
        if tasinacak { onceki = tek::calisan_exe().filter(|e| !ayar::gecici(e.as_ref())) } // zip'ten denenen kopyanın ayarları yerel klasördedir
        // çalışan daha eskiyse yerini bize bırakır (güncelleme); değilse başlatıcısını açar
        if !tek::gonder_esz("kabuk", &["goster".into(), guncelle::bizim()]) && let Some((p, exe)) = tek::eski_kopya() {
            // 2.x: aynı kilidi tutar ama bizi duymaz
            if !sor("Win Bar Desktop'ın eski sürümü çalışıyor.\n\nKapatılıp yeni sürüm açılsın mı? Ayarların ve bara sabitlediklerin korunur.") { dongu::bitir(0) }
            if tasinacak { onceki = Some(exe) }
            if !tek::bitir_esz(p) { soyle("Eski sürüm kapatılamadı. Görev Yöneticisi'nden kapatıp yeniden dene."); dongu::bitir(0) }
            cubuk::eskiden_kalani_goster_esz();
        }
        // Yerini bırakan kopya görev çubuğunu geri getirmeden kapanmaz, Gezgin takılıyken bu saniyeler sürer: erken vazgeçilirse ikisi de
        // gider, kabuksuz kalınır. İleti döngüsü bittiği için yanıt veremez; yanıt veren kalıyor demektir, beklenmez.
        let b = Instant::now();
        while !tek::ilk_mi("kabuk") {
            std::thread::sleep(Duration::from_millis(300));
            if b.elapsed().as_secs() >= 30 || tek::gonder_esz("kabuk", &["var".into()]) { dongu::bitir(0) }
        }
    }
    if tasinacak { ayar::tasin_esz(&onceki.or_else(acilis::kayitli_exe_esz).filter(|e| !crate::dosya::yerler::ag_surucusu(e)).unwrap_or_default()) } // ölü ağ yeri açılışı bekletmesin
    cubuk::kabuk_bekle_esz(); // oturum açılışında Gezgin hazır olmadan pencere açmak onu çökertebiliyor
    aygit::kabuk_sureci();
    // döngüden önce: çizim aygıtı ilk açılışta 1 sn sürebiliyor (yazılımsal çizimde), o sırada penceremiz olsaydı herkese ileti yollayan programlar da beklerdi
    if let Err(h) = aygit::dene() { soyle(&format!("Win Bar Desktop bu bilgisayarda çizim yapamıyor, bu yüzden açılamadı.\n\n{}\n\nWindows görev çubuğuna dokunulmadı.", h.message())); dongu::bitir(0) }
    dongu::baslat();
    // bir kurulum ya da Windows Update dosyalarımız için bizi kapatırsa sonra yeniden açsın (çökme ve takılma bekçinin işi)
    unsafe { let _ = windows::Win32::System::Recovery::RegisterApplicationRestart(windows::core::w!("--yeniden"), windows::Win32::System::Recovery::RESTART_NO_CRASH | windows::Win32::System::Recovery::RESTART_NO_HANG | windows::Win32::System::Recovery::RESTART_NO_REBOOT); }
    ayarlar::yukle();
    let a = ayarlar::al();
    let sabit = ayar::oku_hali("sabit.txt");
    match &sabit { ayar::Okuma::Metin(m) => sabit_kur(model::oku(m)), ayar::Okuma::Okunamadi => sabiti_tamamla(), ayar::Okuma::Yok => {} }
    let mut v = BarGorunum::yeni(|e, _| birazdan(move || { ile(|k| k.eylem(e)); }));
    (v.kip, v.saydam, v.gosterge) = (a.bar, a.saydam, gosterge(a.gosterge));
    let Ok(bar) = Pencere::ac(Ayar::yeni(Tur::Katman, "Win Bar Desktop", 400.0, 100.0), v) else { soyle("Win Bar Desktop bar penceresini açamadı. Windows görev çubuğuna dokunulmadı."); dongu::bitir(0) };
    let ac = |u: &Uyg| { let u = u.clone(); birazdan(move || { ile(|k| { k.panel_kapat(false); let o = k.bar.ile::<BarGorunum, _>(|v, _| v.ogeler.iter().find(|o| o.u.ayni(&u) && !o.pencereler.is_empty()).cloned()).flatten().unwrap_or(Oge { u, ..Default::default() }); k.ac(&o) }); }) };
    let cikar = |u: &Uyg| { let u = u.clone(); birazdan(move || { ile(|k| { let kl = k.klasor.ile::<panel::Panel<KlasorIcerik>, _>(|v, _| v.i.k.yol.clone()).unwrap_or_default(); k.panel_kapat(false); k.sabit_degis(|l| model::klasorden(l, &kl, Some(&u))) }); }) };
    let k = Kabuk {
        baslatici: None, denetim: None, klasor: bagla::<KlasorIcerik>(panel::pencere(KlasorIcerik::yeni(ac, cikar)), &bar), ad: bagla::<AdIcerik>(panel::pencere(AdIcerik::default()), &bar),
        onizleme: bagla::<OnizlemeIcerik>(panel::pencere(OnizlemeIcerik::yeni(|| { sonra(140, || { ile(Kabuk::onizleme_denetle); }); }, || birazdan(|| { ile(|k| k.panel_kapat(false)); }))), &bar),
        soru: bagla::<SoruIcerik>(panel::pencere(SoruIcerik::default()), &bar), bar,
        acik: None, duvar: None, masa: Masa::default(), cozum: HashMap::new(), simge: HashMap::new(), istenen: HashMap::new(), cagrildi: false, cubuk_gizli: false, cubuk_istek: a.cubuk_gizle, acilis: false, gorulen: None, olcuyor: false, cekil_bakiyor: false,
    };
    K.with(|x| *x.borrow_mut() = Some(k));
    ile(|k| { k.ogeleri_kur(); k.bar(|v| v.cubuk_gizli = false); k.yerlestir(); k.bar.goster(); });
    // Barın ilk karesi şimdi çizicide; ekrana, arayüz sırasını ileti döngüsüne verince çıkar (goster beklemez). Aşağıdaki hizmetlerin
    // her biri iş parçacığı açar: yük altında (oturum açılışı, antivirüs) biri 100 ms'yi aşabiliyor. Hepsi kendi turunda başlar:
    // tur bütçesini aşan olursa döngü araya girer, bar öbürlerini beklemeden görünür. Sıra: görev çubuğu, dinleyiciler, ağır pencereler.
    let gizle = a.cubuk_gizle;
    birazdan(move || { cubuk::izle(|g| birazdan(move || { ile(|k| k.cubuk_durumu(g)); })); cubuk::bekciyi_baslat();
        // ilk kare yavaş makinede saniyeler sürebilir: o arada Windows'un çubuğu yerinde kalır, ekran barsız kalmaz
        if gizle { ile(|k| k.bar.ekranda_yap(|_| cubuk::gizle())); }
    });
    isleyen(|k| { ile(|x| x.komut(k)); });
    ayarlar::dinle(|_| birazdan(|| { ile(Kabuk::ayar_degisti); }));
    ile(Kabuk::ayar_degisti);
    birazdan(|| pencereler::izle(|m| { masaustu::durum(&m); ile(|k| { let d = m.durum != k.masa.durum; let on = m.on != k.masa.on && m.on != 0 && !bizim(m.on); k.masa = m; if on && k.acik.is_some_and(|a| !matches!(a, PanelTur::Onizleme | PanelTur::Soru)) && k.disari_gecildi() { k.panel_kapat(false) } if d { k.cagrildi = false } k.ogeleri_kur(); k.gorunurluk(); if k.acik == Some(PanelTur::Onizleme) { let l: Vec<_> = k.onizleme.ile::<panel::Panel<OnizlemeIcerik>, _>(|v, _| v.i.pencereler().to_vec()).unwrap_or_default(); if !l.iter().any(|p| k.masa.pencereler.iter().any(|q| q.h == p.h)) { k.panel_kapat(false) } } }); }));
    // ilk açılış: Windows görev çubuğuna sabitlenmiş programlar bara gelir (okunamayan dosya "yok" sayılmaz, üstüne yazılmaz)
    if sabit == ayar::Okuma::Yok { is_sonra(|| std::env::var_os("APPDATA").map(|a| gorev_cubugundan(&std::path::Path::new(&a).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"))).unwrap_or_default(), |l| { ile(|k| if sabitler().is_empty() { k.sabit_degis(|s| *s = l) }); }) }
    birazdan(|| if let Some(b) = ile(|k| k.bar.clone()) { birakma_kur(&b, dosya_birak) });
    birazdan(|| medya::izle(medya_ver));
    // durum, kabuk bir işin ortasındayken de değişebilir (denetim merkezi açılırken): sonraki tura bırak, atlanan çağrıda simge eski kalmasın
    birazdan(|| denetim::ozet_izle(|w, s| birazdan(move || { ile(|k| k.bar(|v| (v.wifi, v.ses) = (w, s))); })));
    birazdan(|| duvar::izle(|d| { let r = d.renk; if ayarlar::al().duvar != r { ayarlar::degistir(|a| a.duvar = r) } let b = d.bulanik.clone(); ile(|k| { k.bar(|v| v.buzlu = Some(b)); k.duvar = Some(d); k.zemin() }); }));
    birazdan(|| acilis::oku(|a| { ile(|k| { k.acilis = a; k.bar(|v| v.acilis = a) }); }));
    sistem_dinle(|o| match o {
        SistemOlay::Uyandi => { ayarlar::yenile(); sonra(400, || { ile(|k| { k.yerlestir(); k.panel_kapat(true) }); }); } // açılışta tutulan ayar dosyası çoktan bırakılmıştır
        SistemOlay::Ekran => { sonra(400, || { ile(|k| { k.yerlestir(); k.panel_kapat(true) }); }); }
        SistemOlay::Guc | SistemOlay::Gorunurluk => { ile(|k| { k.gosterge_yenile(); k.olc() }); }
        SistemOlay::Saat => { ayarlar::uygula() }
        SistemOlay::BizimAyar => ayarlar::yenile(),
        SistemOlay::Ayar => { ile(|k| k.yerlestir()); prtsc::bak() } // çalışma alanı ya da tuşun sahibi değişmiş olabilir
        SistemOlay::Kapaniyor => { ayarlar::bosalt_esz(); cubuk::geri_yukle_esz(); }
        _ => {}
    });
    fn gun() { sonra(240_000, || { if dongu::ekran_acik() { ayarlar::uygula() } gun() }); } // gün ilerledikçe ışığın tonu
    gun();
    dongu::kisayol(VK_SNAPSHOT, HOT_KEY_MODIFIERS(0), || calis::arac(calis::Arac::Yakala));
    dongu::kisayol(VK_R, MOD_CONTROL | MOD_ALT, || if !altgr() { calis::tekrarla() });
    dongu::kisayol(VK_SPACE, MOD_CONTROL | MOD_ALT, || if !altgr() { ile(|k| { let u = k.baslatici_yeri(); k.panel_ac(PanelTur::Baslatici, u) }); });
    birazdan(|| tek::dinle("kabuk", |k| match k.first().map(String::as_str) { Some("goster") if k.get(1).is_some_and(|s| guncelle::yeni_mi(s, &guncelle::bizim())) => dongu::cik(), Some("cik") => dongu::cik(), Some("ayarlar") => ayar_pencere::ac(), Some("goster") => { ile(|x| if x.acik != Some(PanelTur::Baslatici) { let u = x.baslatici_yeri(); x.panel_ac(PanelTur::Baslatici, u) }); } _ => {} }));
    sonra(60, || masaustu::kur());
    sonra(600, || { ile(|k| { if k.baslatici.is_none() { k.baslatici = Some(bagla::<BaslaticiIcerik>(baslatici::kur(), &k.bar)) } }); sonra(300, || { ile(|k| if k.denetim.is_none() { k.denetim = Some(bagla::<DenetimIcerik>(denetim::kur(), &k.bar)) }); }); });
    guncelle::KABUKTA.store(true, std::sync::atomic::Ordering::Relaxed);
    sonra(3000, guncellendi);
    sonra(15_000, || { acilis::onar(); is(|| { eski_artik(); guncelle::temizle_esz() }) });
    guncelle_bak(if ayar::deneme().is_empty() { 90_000 } else { 5000 });
    sonra(20_000, || prtsc_bak(12));
    if acilista.iter().any(|x| x == "--bellek") { olcum::bellek_izle() }
    if acilista.iter().any(|x| x == "--sure") { eprintln!("ilk kare: {:.0} ms", dongu::surec_ms()) }
    // tanıtım ve gözle denetim: `--goster baslatici|denetim`
    if let Some(t) = acilista.iter().position(|x| x == "--goster").and_then(|i| acilista.get(i + 1)) { let t = if t == "denetim" { PanelTur::Denetim } else { PanelTur::Baslatici }; sonra(1200, move || { ile(|k| { let u = k.bar_yeri().uzun; k.panel_ac(t, if t == PanelTur::Denetim { u - 41.0 } else { k.baslatici_yeri() }) }); }); }
    dongu::calistir();
    // Gezgin takılıysa çubuk 3 sn beklenir: o arada donmuş bar ve saat ekranda durmasın
    let geri = std::thread::spawn(cubuk::geri_yukle_esz);
    pencere::hepsini_sakla();
    dongu::bitene_kadar(geri);
    ayarlar::bosalt_esz(); // son yarım saniyede değişen ayar, sıradaki sabit.txt yazması kaybolmasın
    dongu::bitir(0)
}

/// `--kaldir`: Windows'ta bıraktığımız her izi eski haline getirir ve ne yaptığını söyler. Programın klasörü (ayarlar, sabitlenenler) kullanıcıya kalır.
pub fn kaldir() {
    let mut l = Vec::new();
    tek::gonder_esz("kabuk", &["cik".into()]); // kabuk kendi yoluyla çıkar
    let kalan = tek::kapat_hepsini_esz(Duration::from_secs(10)); // Gezgin takılıysa kalan, çubuğu geri getirmeye çalışan bekçidir: asıl nedeni sıradaki satır söyler
    // kaydı silersek kullanıcının asıl ayarı da gider
    if !cubuk::geri_yukle_esz() { return soyle("Windows Gezgini yanıt vermediği için Windows görev çubuğu geri getirilemedi.\n\nGörev Yöneticisi'nden Windows Gezgini'ni yeniden başlatıp yeniden dene. Başka bir şey değiştirilmedi.") }
    if kalan && tek::kapat_hepsini_esz(Duration::from_secs(5)) { return soyle("Win Bar Desktop'ın bir penceresi hâlâ açık (ör. süren bir kopyalama).\n\nO iş bitince pencereyi kapatıp yeniden dene. Henüz bir şey değiştirilmedi.") }
    l.push("Windows görev çubuğu yerinde.");
    let (acilis, gezgin) = acilis::kaldir_esz();
    if acilis { l.push("Windows ile birlikte açılmıyor.") }
    if gezgin { l.push("Klasörler yine Windows Gezgini ile açılıyor.") }
    if prtsc::birak() { l.push("PrtScn tuşu Windows'a geri verildi.") }
    let _ = std::fs::remove_dir_all(ayar::yerel().join("onbellek"));
    if ayar::yerel() != ayar::klasor() { let _ = std::fs::remove_dir_all(ayar::yerel()); }
    soyle(&format!("Win Bar Desktop kapatıldı ve Windows eski haline döndü.\n\n{}\n\nProgramı ve ayarlarını da silmek istersen bu klasörü silebilirsin:\n{}", l.iter().map(|m| format!("•  {m}")).collect::<Vec<_>>().join("\n"), ayar::klasor().display()))
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn p(h: isize, exe: &str, kimlik: &str) -> PencereBilgi { PencereBilgi { h, exe: exe.into(), kimlik: kimlik.into(), baslik: format!("p{h}"), ..Default::default() } }
    fn ad(l: &[Oge]) -> Vec<(String, usize, bool)> { l.iter().map(|o| (o.u.yol.clone(), o.pencereler.len(), o.sabitli)).collect() }
    /// Bir komut çökse de sonrakiler çalışır: işleyen yerinden alınıyor, çökünce geri konmuyordu; menüdeki "Çık" bile ölüyordu.
    #[test] fn cokme_komutlari_oldurmez() {
        sinama_baslat();
        let n = std::rc::Rc::new(std::cell::Cell::new(0)); let n2 = n.clone();
        isleyen(move |_| { n2.set(n2.get() + 1); if n2.get() == 1 { panic!("bilerek") } });
        komut(Komut::Cik); komut(Komut::Cik);
        assert!(dongu::bekle(5_000, || n.get() == 2), "çökmeden sonra komut işlenmiyor");
        ISLEYEN.take();
    }
    #[test] fn sonradan_okunan_sabitler() {
        let u = |a: &str| Uyg::yeni(a, &format!(r"C:\{a}.lnk"));
        assert_eq!(birlesik(vec![u("a"), u("b")], &[u("b"), u("c")]).iter().map(|x| x.ad.as_str()).collect::<Vec<_>>(), ["a", "b", "c"], "dosyadakiler yerinde, o arada sabitlenen sonda");
    }
    #[test] fn ogeler_kararli() {
        let c = HashMap::new();
        let sabit = vec![Uyg { exe: r"C:\a.exe".into(), ..Uyg::yeni("A", r"C:\a.lnk") }, Uyg::yeni("", "wbd:dosya")];
        let m = |l: Vec<PencereBilgi>, on| Masa { pencereler: l, on, ..Default::default() };
        let l = ogeler(&sabit, &m(vec![p(1, r"C:\x.exe", ""), p(2, r"C:\A.EXE", ""), p(3, r"C:\y.exe", ""), p(4, r"C:\x.exe", "")], 1), &[], &c);
        assert_eq!(ad(&l), [(r"C:\a.lnk".to_string(), 1, true), ("wbd:dosya".into(), 0, true), (r"C:\x.exe".into(), 2, false), (r"C:\y.exe".into(), 1, false)]);
        assert!(l[2].etkin && !l[3].etkin);
        // pencere geçişi (Z sırası) simgelerin sırasını değiştirmez; yeni program sona eklenir
        let y = ogeler(&sabit, &m(vec![p(3, r"C:\y.exe", ""), p(9, r"C:\z.exe", ""), p(1, r"C:\x.exe", "")], 3), &l, &c);
        assert_eq!(ad(&y).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), [r"C:\a.lnk", "wbd:dosya", r"C:\x.exe", r"C:\y.exe", r"C:\z.exe"]);
    }
    #[test] fn magaza_ve_araclar() {
        let c = HashMap::new();
        let sabit = vec![Uyg { kimlik: "Fotograf_abc!App".into(), ..Uyg::yeni("Fotoğraflar", r"shell:AppsFolder\Fotograf_abc!App") }, Uyg::yeni("", "wbd:dosya")];
        let m = Masa { pencereler: vec![p(1, r"C:\Windows\System32\ApplicationFrameHost.exe", "Fotograf_abc!App"), p(2, r"C:\Windows\System32\ApplicationFrameHost.exe", "Hesap_xyz!App"), p(3, r"C:\WinBarDesktop.exe", "uekmekci.WinBarDesktop.Dosyalar"), p(4, r"C:\chrome.exe", "Chrome"), p(5, r"C:\chrome.exe", "Chrome._crx_posta")], ..Default::default() };
        let l = ogeler(&sabit, &m, &[], &c);
        assert_eq!(ad(&l), [(r"shell:AppsFolder\Fotograf_abc!App".to_string(), 1, true), ("wbd:dosya".into(), 1, true), (r"shell:AppsFolder\Hesap_xyz!App".into(), 1, false), (r"C:\chrome.exe".into(), 1, false), (r"shell:AppsFolder\Chrome._crx_posta".into(), 1, false)]);
    }
    #[test] fn adsiz_pencereler() {
        // programı okunamayan pencereler birbirine karışmaz, sabitlenemez
        let m = Masa { pencereler: vec![p(1, "", ""), p(2, "", "")], ..Default::default() };
        let l = ogeler(&[], &m, &[], &HashMap::new());
        assert_eq!(ad(&l), [("pencere:1".to_string(), 1, false), ("pencere:2".into(), 1, false)]); assert_eq!(l[0].u.ad, "p1");
        let mut s = vec![]; model::degistir(&mut s, &l[0].u); assert!(s.is_empty());
    }
    #[test] fn gorev_cubugu_aktarimi() {
        // ilk açılışta görev çubuğundaki kısayollar gelir; klasör yoksa bar boş açılır, başka dosyalar atlanır
        let k = std::path::Path::new("target/sinama/sabitlenen"); let _ = std::fs::remove_dir_all(k);
        assert!(gorev_cubugundan(k).is_empty());
        std::fs::create_dir_all(k.join("v3.0")).unwrap();
        for a in ["Çizim Işık.LNK", "Not.lnk", "desktop.ini"] { std::fs::write(k.join(a), b"").unwrap(); std::thread::sleep(Duration::from_millis(30)) }
        let l = gorev_cubugundan(k);
        assert_eq!(l.iter().map(|u| u.ad.as_str()).collect::<Vec<_>>(), ["Çizim Işık", "Not"]); assert!(l[0].yol.ends_with(r"Çizim Işık.LNK"));
        assert_eq!(dosya_uyg(&k.join("v3.0").to_string_lossy()).unwrap().ad, "v3.0", "klasör adının noktası uzantı değildir");
        assert_eq!(dosya_uyg("C:\\").unwrap().ad, "C:"); assert!(dosya_uyg("ftp://s/a").is_none());
        let _ = std::fs::remove_dir_all(k);
    }
    #[test] fn gosterge_ipucu() {
        assert_eq!(pil_yazisi(62, false, Some(130)), "Pil: %62, 2 sa 10 dk kaldı"); assert_eq!(pil_yazisi(100, true, Some(5)), "Pil: %100, fişte"); assert_eq!(pil_yazisi(40, false, None), "Pil: %40");
        let g = |y: u8, r: u32, i: &str| Some(Gosterge { yuzde: y, renk: Renk::h(r), ipucu: i.into() });
        let mut e = g(40, 1, "Bellek: 5,0 / 16,0 GB\nchrome  1,2 GB");
        assert!(!gosterge_koy(&mut e, g(40, 1, "Bellek: 5,1 / 16,0 GB")), "yalnız ipucu değişti: bar çizilmez");
        assert_eq!(e.as_ref().unwrap().ipucu, "Bellek: 5,1 / 16,0 GB\nchrome  1,2 GB", "imleç üstündeyken gelen liste ölçümle silinmez");
        assert!(gosterge_koy(&mut e, g(41, 1, "Bellek: 5,3 / 16,0 GB")));
        assert!(gosterge_koy(&mut e, g(7, 2, "İşlemci: %7"))); assert_eq!(e.as_ref().unwrap().ipucu, "İşlemci: %7", "tür değişince eski liste gider");
        let mut m = "İşlemci: %7".to_string(); for _ in 0..2 { olculuyor(&mut m) } assert_eq!(m, "İşlemci: %7\nÖlçülüyor…");
        assert!(gosterge_koy(&mut e, None) && !gosterge_koy(&mut e, None));
    }
    #[test] fn baslik_degisimi() {
        // başlığını durmadan değiştiren program barı yeniden çizdirmez: öğeler aynı kalır
        let m = |b: &str| Masa { pencereler: vec![PencereBilgi { baslik: b.into(), ..p(1, r"C:\x.exe", "") }], on: 1, ..Default::default() };
        let l = ogeler(&[], &m("a"), &[], &HashMap::new());
        assert!(ogeler(&[], &m("a — 12:01"), &l, &HashMap::new()) == l);
    }
    #[test] fn dikkat_ve_acilis() {
        let c = HashMap::new();
        let m = Masa { pencereler: vec![p(1, r"C:\x.exe", "")], dikkat: vec![1], ..Default::default() };
        let l = ogeler(&[], &m, &[], &c);
        let t = l[0].dikkat.unwrap(); assert!(t.is_finite());
        assert_eq!(ogeler(&[], &m, &l, &c)[0].dikkat, Some(t), "nabız baştan başlamaz");
        let s = vec![Uyg::yeni("B", r"C:\b.exe")];
        let e = vec![Oge { u: s[0].clone(), sabitli: true, aciliyor: Some(zaman()), ..Default::default() }];
        assert!(ogeler(&s, &Masa::default(), &e, &c)[0].aciliyor.is_some());
    }
}
