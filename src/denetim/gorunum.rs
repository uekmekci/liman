//! Denetim merkezinin ana sayfası, sayfalar arası geçiş, klavye ve teker. Bölümler çizgiyle ayrılmaz: her bölüm kendi çizgisinin
//! üstünde durur. Alt sayfa da panel gibi açılır: çizgi yükselir, üstünden geçtiği yer yeni sayfadır. Wi-Fi ağları ve Bluetooth
//! aygıtları panelin içinde değil yanında açılır (`yan`).
use super::{cizgi::{self, Kaydir}, durum::*, sayfa::{self, Liste}, yan};
use crate::{ayarlar, bar::{gorunum::{isikli_cizgi, oge_ciz}, model::{KISAYOLLAR, Uyg}, panel::{self, Icerik, Panel}}, cekirdek::{menu::Isaret, *}, gok, kabuk::{self, Komut}};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Sayfa { #[default] Ana, Wifi, Bluetooth, Ses, Ekran, Gorunum }

pub const EN: f32 = 380.0;
/// İçerik payı; üzerine gelinen levhalar bunun 8 dışına taşar.
pub const PAY: f32 = 20.0;
const PAY_BAR: f32 = 10.0;

#[derive(Clone, Copy)]
enum Bolum { Medya, Radyo, Parlaklik, Ses, Pil, Kisayol, Alt }
/// Ana sayfadaki bölümler: (bölüm, boyu, altındaki boşluk). Donanımda olmayan bölüm yoktur.
fn bolumler(d: &Durum) -> Vec<(Bolum, f32, f32)> {
    let mut l = Vec::with_capacity(7);
    if d.medya.is_some() { l.push((Bolum::Medya, 86.0, 16.0)) }
    l.push((Bolum::Radyo, 56.0, 18.0));
    if d.parlaklik.ic.is_some() || !d.parlaklik.dis.is_empty() { l.push((Bolum::Parlaklik, 44.0, 14.0)) }
    l.push((Bolum::Ses, 44.0, 20.0));
    if d.pil.is_some() { l.push((Bolum::Pil, 36.0, 14.0)) }
    l.push((Bolum::Kisayol, 44.0, 4.0));
    l.push((Bolum::Alt, 34.0, 0.0));
    l
}

pub struct DenetimIcerik {
    pub sayfa: Sayfa,
    /// Son açılan alt sayfa: çizgi inerken de çizilir.
    alt: Sayfa,
    acik: bool, boy: f32, tavan: f32,
    /// Bu karedeki kaydırıcılar: teker ve ok tuşları için (pencere koordinatı).
    kaydiricilar: Vec<(Kutu, u64, Ayarlanan)>,
    /// Alt sayfadaki satırlar: ok tuşları bunlar arasında gezer.
    pub l: Liste,
    surukle: Option<Uyg>,
    /// Tekerin henüz tam yüzdeye varmamış dönüşü.
    teker: f32,
}

impl DenetimIcerik {
    pub fn yeni() -> DenetimIcerik { let mut v = DenetimIcerik { sayfa: Sayfa::Ana, alt: Sayfa::Ana, acik: false, boy: 0.0, tavan: 700.0, kaydiricilar: vec![], l: Liste::default(), surukle: None, teker: 0.0 }; v.boy = v.istenen_boy(); v }
    fn dogal_boy(&self) -> f32 { PAY + PAY_BAR + bolumler(&durum()).iter().map(|b| b.1 + b.2).sum::<f32>() }
    /// Az donanımlı PC'de de listeler rahat sığsın.
    fn istenen_boy(&self) -> f32 { self.dogal_boy().max(if self.sayfa == Sayfa::Ana { 0.0 } else { 400.0 }).min(self.tavan) }
    /// Panelin sığabileceği boy: ekrandan bar düşülünce kalan.
    fn olc_tavan(&mut self, p: &Pencere) { let e = pencere::ekran(p.hwnd()).0; self.tavan = (e.3 as f32 / p.olcek() - if ayarlar::al().konum < 2 { 84.0 } else { 40.0 }).max(240.0); }
    #[cfg(test)] pub fn tavan_kur(&mut self, t: f32) { self.tavan = t }
    /// Boy değiştiyse: kapalıyken hemen, açıkken pencereyle birlikte.
    fn boyla(&mut self, p: &Pencere) {
        if (self.istenen_boy() - self.boy).abs() < 0.5 { return }
        if !self.acik { self.boy = self.istenen_boy(); return }
        let p = p.clone();
        birazdan(move || { if p.ile::<Panel<DenetimIcerik>, _>(|v, _| { let b = v.i.istenen_boy(); v.i.acik && std::mem::replace(&mut v.i.boy, b) != b }) == Some(true) { panel::boyut_degisti::<DenetimIcerik>(&p, 1.0) } });
    }

    // ---------- sayfalar
    pub fn git(&mut self, s: Sayfa, p: &Pencere) {
        if self.sayfa == s { return }
        if self.sayfa == Sayfa::Ses { iste(Istek::SesSayfasi(false)) }
        self.sayfa = s;
        if s != Sayfa::Ana { self.alt = s }
        match s { Sayfa::Ses => iste(Istek::SesSayfasi(true)), Sayfa::Ekran => sayfa::ekranlari_sor(false), _ => {} }
        p.girdi(|g| { g.odakla(0); g.kaydir_kur(kimlik("alt-liste"), 0.0) });
        // panel büyüyecekse çizgi yükselmeden, küçülecekse çizgi indikten sonra
        if s != Sayfa::Ana || !self.acik || c_sakin(p) { return self.boyla(p) }
        let p = p.clone();
        sonra(190, move || { p.ile::<Panel<DenetimIcerik>, _>(|v, p| v.i.boyla(p)); });
    }

    // ---------- ayarlanan değerler
    /// Değeri uygular: önce ekranda, sonra aygıtta.
    pub fn ayarla(&mut self, a: &Ayarlanan, v: f32, p: &Pencere) {
        let v = Self::sinirla(a, v);
        tut(a.clone());
        let a2 = a.clone();
        let d = move |d: &mut Durum| match a2 {
            Ayarlanan::Ses => { d.ses.duzey = v; d.ses.sessiz = v < 0.005 }
            Ayarlanan::Parlaklik => { if d.parlaklik.ic.is_some() { d.parlaklik.ic = Some(v) } else { for e in &mut d.parlaklik.dis { e.deger = v } } }
            Ayarlanan::Uyg(id) => if let Some(u) = d.ses.uygulamalar.iter_mut().find(|u| u.id == id) { u.duzey = v; u.sessiz = false },
            Ayarlanan::Dis(id) => if let Some(e) = d.parlaklik.dis.iter_mut().find(|e| e.id == id) { e.deger = v },
            Ayarlanan::Medya => if let Some(m) = &mut d.medya { m.konum = v * m.sure; m.an = zaman() },
            Ayarlanan::Saydam => {}
        };
        yerinde_degistir(d);
        match a {
            Ayarlanan::Ses => iste(Istek::Ses(v)), Ayarlanan::Uyg(id) => iste(Istek::UygSes(id.clone(), v)),
            Ayarlanan::Parlaklik => if durum().parlaklik.ic.is_some() { iste(Istek::Parlaklik(v)) } else { for e in durum().parlaklik.dis.iter().filter(|e| e.hal == DisHal::Hazir) { iste(Istek::DisParlaklik(e.id.clone(), v)) } },
            Ayarlanan::Dis(id) => iste(Istek::DisParlaklik(id.clone(), v)),
            Ayarlanan::Saydam => ayarlar::degistir(|a| a.saydam = (v * 0.9 * 100.0).round() / 100.0),
            Ayarlanan::Medya => if let Some(m) = &durum().medya { iste(Istek::MedyaGit(v * m.sure)) },
        }
        p.yenile();
    }
    /// Dizüstü ekranı en altta tamamen kararabilir: 5'in altına inmez.
    fn sinirla(a: &Ayarlanan, v: f32) -> f32 { v.clamp(if *a == Ayarlanan::Parlaklik { 0.05 } else { 0.0 }, 1.0) }
    fn deger(a: &Ayarlanan) -> f32 {
        let d = durum();
        match a {
            Ayarlanan::Ses => d.ses.duzey, Ayarlanan::Uyg(id) => d.ses.uygulamalar.iter().find(|u| u.id == *id).map_or(0.0, |u| u.duzey),
            Ayarlanan::Parlaklik => ana_parlaklik(&d.parlaklik).unwrap_or(0.0), Ayarlanan::Dis(id) => d.parlaklik.dis.iter().find(|u| u.id == *id).map_or(0.0, |u| u.deger),
            Ayarlanan::Saydam => ayarlar::al().saydam / 0.9, Ayarlanan::Medya => d.medya.as_ref().map_or(0.0, |m| if m.sure > 0.0 { m.simdi(zaman()) / m.sure } else { 0.0 }),
        }
    }
    /// Kaydırıcıyı çizer, değiştiyse uygular. Parça süresi yalnız bırakılınca uygulanır (her adımda atlamasın).
    pub fn cizgili(&mut self, c: &mut Ciz, a: Ayarlanan, k: Kutu, y: f32, ad: &str, dolu: Renk) -> Kaydir {
        let id = kimlik(("cizgi", format!("{a:?}")));
        let medya = a == Ayarlanan::Medya;
        let mut v = Self::deger(&a);
        let s = cizgi::kaydirici(c, id, k, y, ad, &mut v, dolu, medya);
        self.kaydiricilar.push((s.etki.kutu, id, a.clone())); // görünen kadarı: listede kayıp başlığın altına giren tekeri almasın
        if medya { let e = &s.etki; if s.tutuluyor { yerinde_degistir(|d| if let Some(m) = &mut d.medya { m.konum = v * m.sure; m.an = zaman() }) } if e.birakti || e.tik { let p = c.p.clone(); self.ayarla(&a, v, &p) } }
        else if s.degisti && Self::sinirla(&a, v) != Self::deger(&a) { let p = c.p.clone(); self.ayarla(&a, v, &p) } else if s.tutuluyor { tut(a) }
        s
    }

    // ---------- ana sayfa
    fn ana(&mut self, c: &mut Ciz, k: Kutu) {
        let d = durum();
        let l = bolumler(&d);
        let boy = self.dogal_boy();
        // panel alt sayfa için uzunken bölümler bara yakın yerlerinde kalır
        let y0 = if ayarlar::al().konum == 1 { k.y } else { k.y + (k.h - boy).max(0.0) };
        let ciz = |c: &mut Ciz, of: f32| {
            let mut a = kutu(k.x + PAY, y0 + self.ust_pay() - of, k.w - 2.0 * PAY, boy);
            for (b, h, bosluk) in l {
                let k = a.ust(h);
                a.ust(bosluk);
                match b { Bolum::Medya => self.medya(c, k, &d), Bolum::Radyo => self.radyolar(c, k, &d), Bolum::Parlaklik => self.parlaklik(c, k, &d), Bolum::Ses => self.ses(c, k, &d), Bolum::Pil => self.pil(c, k, &d), Bolum::Kisayol => self.kisayollar(c, k, &d), Bolum::Alt => self.altlik(c, k) }
            }
        };
        if boy > k.h + 0.5 { c.kaydir(kimlik("ana-liste"), kutu(k.x, k.y + 10.0, k.w - 6.0, k.h - 20.0), boy - 20.0, |c, o| ciz(c, o)) } // çubuk yuvarlak köşeye girmesin
        else { ciz(c, 0.0) }
    }
    /// Bara bakan yanda boşluk azdır: panel oradan bara akar.
    pub fn ust_pay(&self) -> f32 { if ayarlar::al().konum == 1 { PAY_BAR + 4.0 } else { PAY } }

    fn medya(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let Some(m) = &d.medya else { return };
        let t = t();
        let kp = c.px_kutu(kutu(k.x, k.y, 52.0, 52.0));
        c.dolgu(kp, 12.0, t.kart);
        match &m.kapak { Some(r) => c.resim_kapla(kp, 12.0, r, 1.0), None => c.simge(kp.ortala(22.0, 22.0), simge::MUZIK, t.soluk) }
        let mut a = kutu(kp.sag_x() + 14.0, k.y, k.sag_x() - kp.sag_x() - 14.0, 52.0);
        let mut dg = a.sag(112.0).kay(9.0, 0.0);
        a.sag(10.0);
        c.bolge_ayrinti(kimlik("parca"), a, Imlec::Ok, false, &format!("Çalan: {} – {}", m.baslik, m.sanatci), Rol::Bilgi);
        if m.sanatci.is_empty() { c.yazi(a, &m.baslik, yz(15.0).kalin(600).renk(t.yazi)); } else {
            c.yazi(kutu(a.x, a.my() - 21.0, a.w, 22.0), &m.baslik, yz(15.0).kalin(600).renk(t.yazi));
            c.yazi(kutu(a.x, a.my() + 1.0, a.w, 19.0), &m.sanatci, yz(13.0).renk(t.soluk));
        }
        for (s, ad, x) in [(simge::ONCEKI, "Önceki parça", -1), (if m.caliyor { simge::DURAKLAT } else { simge::OYNAT }, if m.caliyor { "Duraklat" } else { "Oynat" }, 0), (simge::SONRAKI, "Sonraki parça", 1)] {
            let h = dg.sol(36.0).ortala(36.0, 36.0); dg.sol(2.0);
            if simgecik(c, kimlik(("medya", x)), h, s, ad, if x == 0 { 22.0 } else { 18.0 }, t.yazi).tik { iste(Istek::Medya(x)); if x == 0 { yerinde_degistir(|d| if let Some(m) = &mut d.medya { (m.konum, m.an, m.caliyor) = (m.simdi(zaman()), zaman(), !m.caliyor) }) } }
        }
        let y = k.y + 66.0;
        if m.sure > 0.0 {
            let s = self.cizgili(c, Ayarlanan::Medya, kutu(k.x, y - 12.0, k.w, 24.0), y, "Parçanın yeri", t.vurgu);
            let kn = durum().medya.as_ref().map_or(0.0, |m| m.simdi(c.zaman));
            let r = if s.tutuluyor { t.yazi } else { t.soluk };
            c.yazi(kutu(k.x, y + 5.0, 80.0, 16.0), &sure(kn), yz(12.0).esit().renk(r));
            c.yazi(kutu(k.sag_x() - 80.0, y + 5.0, 80.0, 16.0), &sure(m.sure), yz(12.0).esit().sona().renk(t.soluk));
            if m.caliyor { c.sonra(1000 - (kn.fract() * 1000.0) as u32 + 20) }
        } else { cizgi::olcek(c, k.x, y, k.w, 0.0, Renk::YOK) }
    }

    fn radyolar(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let p = c.p.clone();
        let wifi = !matches!(d.ag.radyo, Radyo::Yok);
        let mavi = !matches!(d.mavi.radyo, Radyo::Yok);
        let (a, b) = if mavi { (k.sutun(0, 2, 20.0), k.sutun(1, 2, 20.0)) } else { (k, k) };
        if wifi {
            let s = if matches!(d.ag.radyo, Radyo::Acik | Radyo::Bilinmiyor) { if d.ag.bagli.is_some() { sinyal_simgesi(d.ag.sinyal) } else { simge::WIFI } } else if d.ag.ucak { simge::UCAK } else { simge::WIFI_KAPALI };
            match karo(c, a, s, "Wi-Fi", &wifi_yazisi(&d.ag), d.ag.radyo, "Ağları göster", yan::acik() == Some(Sayfa::Wifi)) {
                KaroEtki::Tik => sayfa::radyo_degis(true, d.ag.radyo != Radyo::Acik),
                KaroEtki::Ok => yan::ac(&p, Sayfa::Wifi), KaroEtki::Yok => {}
            }
        } else {
            // Wi-Fi donanımı yok: kablolu bağlantının hali
            let (bagli, y) = match d.ag.kablo { Kablo::Internet => (true, "Bağlı"), Kablo::Takili => (true, "Bağlı, internet yok"), Kablo::Yok => (false, "Kablo takılı değil") };
            if karo(c, a, simge::AG, "Kablolu ağ", y, if bagli { Radyo::Acik } else { Radyo::Kapali }, "", false) == KaroEtki::Tik { windows_ayari("ms-settings:network-status") }
        }
        if mavi {
            match karo(c, b, if matches!(d.mavi.radyo, Radyo::Acik | Radyo::Bilinmiyor) { simge::BLUETOOTH } else { simge::BLUETOOTH_KAPALI }, "Bluetooth", &mavi_yazisi(&d.mavi), d.mavi.radyo, "Aygıtları göster", yan::acik() == Some(Sayfa::Bluetooth)) {
                KaroEtki::Tik => sayfa::radyo_degis(false, d.mavi.radyo != Radyo::Acik),
                KaroEtki::Ok => yan::ac(&p, Sayfa::Bluetooth), KaroEtki::Yok => {}
            }
        }
    }

    fn parlaklik(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let t = t();
        let v = ana_parlaklik(&d.parlaklik);
        c.simge(kutu(k.x, k.y, 20.0, 24.0), simge::GUNES, t.yazi);
        let cok = d.parlaklik.dis.len() + d.parlaklik.ic.is_some() as usize > 1 || v.is_none();
        let ek = if v.is_none() { "harici ekran" } else { "" };
        if satir_basi(c, k, "Parlaklık", ek, cok.then_some("Ekranları göster")) { let p = c.p.clone(); self.git(Sayfa::Ekran, &p) }
        match v {
            Some(v) => { rakam(c, k, &yuzde(v), t.yazi); self.cizgili(c, Ayarlanan::Parlaklik, kutu(k.x, k.y + 22.0, k.w, 28.0), k.y + 37.0, &format!("Parlaklık, yüzde {}", yuzde(v)), t.vurgu); }
            None => cizgi::olcek(c, k.x, k.y + 37.0, k.w, 0.0, Renk::YOK),
        }
    }
    fn ses(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let t = t();
        let s = &d.ses;
        if s.var == Some(false) {
            c.simge(kutu(k.x, k.y, 20.0, 24.0), simge::SES_KAPALI, t.soluk.alfa(0.7));
            if satir_basi(c, k, "Ses", "çıkış aygıtı yok", Some("Ses çıkışlarını göster")) { let p = c.p.clone(); self.git(Sayfa::Ses, &p) }
            return cizgi::olcek(c, k.x, k.y + 37.0, k.w, 0.0, Renk::YOK);
        }
        let cikis = s.cikislar.iter().find(|x| x.secili).map_or("", |x| if x.tur == CikisTuru::Bluetooth { &x.aygit } else { &x.ad });
        if satir_basi(c, k, "Ses", cikis, Some("Ses çıkışları ve uygulamalar")) { let p = c.p.clone(); self.git(Sayfa::Ses, &p) }
        if simgecik(c, kimlik("sessiz"), kutu(k.x - 6.0, k.y - 4.0, 32.0, 32.0), ses_simgesi(s), if s.sessiz { "Sesi aç" } else { "Sesi kapat" }, 20.0, if s.sessiz { t.soluk } else { t.yazi }).tik { let y = !s.sessiz; yerinde_degistir(|d| d.ses.sessiz = y); iste(Istek::Sessiz(y)) }
        if s.var.is_none() { return cizgi::olcek(c, k.x, k.y + 37.0, k.w, 0.0, Renk::YOK) } // ilk okuma bitmedi
        if s.sessiz { c.yazi(kutu(k.sag_x() - 90.0, k.y, 90.0, 26.0), "Sessiz", yz(13.0).sona().renk(t.soluk)); } else { rakam(c, k, &yuzde(s.duzey), t.yazi) }
        self.cizgili(c, Ayarlanan::Ses, kutu(k.x, k.y + 22.0, k.w, 28.0), k.y + 37.0, &format!("Ses düzeyi, yüzde {}{}", yuzde(s.duzey), if s.sessiz { ", sessiz" } else { "" }), if s.sessiz { cizgi::sonuk() } else { t.vurgu });
    }

    fn pil(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let (Some(b), t) = (d.pil, t()) else { return };
        let az = b.yuzde <= 20 && !b.fiste;
        let s = if b.fiste { simge::PIL_SARJ } else if az { simge::PIL_AZ } else if b.yuzde >= 90 { simge::PIL_DOLU } else { simge::PIL };
        c.simge(kutu(k.x, k.y, 20.0, 24.0), s, if az { t.uyari } else { t.yazi });
        let y = pil_yazisi(&b);
        c.bolge_ayrinti(kimlik("pil"), kutu(k.x, k.y, k.w, 24.0), Imlec::Ok, false, &format!("Pil yüzde {}, {y}", b.yuzde), Rol::Bilgi);
        let w = c.yazi(kutu(k.x + 32.0, k.y, 60.0, 24.0), "Pil", yz(14.0).kalin(500).renk(t.yazi));
        if let Some(g) = d.guc {
            let w = olc(g.ad(), yz(13.0)).0 + 36.0;
            let h = kutu(k.sag_x() - w + 10.0 - 52.0, k.y - 2.0, w, 28.0);
            let e = c.bolge_ayrinti(kimlik("guc"), h, Imlec::El, true, &format!("Güç modu: {}", g.ad()), Rol::Menu);
            let q = c.gec(kimlik("guc-g"), e.uzerinde);
            c.dolgu(h, 8.0, t.uzeri.alfa(q));
            c.yazi(kutu(h.x + 10.0, h.y, h.w - 30.0, h.h), g.ad(), yz(13.0).renk(t.soluk.karis(t.yazi, q)));
            c.simge(kutu(h.sag_x() - 24.0, h.y, 16.0, h.h).ortala(14.0, 14.0), simge::ALT, t.soluk);
            bilesen::halka(c, &e, 8.0);
            if e.tik { let mut m = Menu::<Panel<DenetimIcerik>>::yeni().baslik("Güç modu"); for x in GucModu::HEPSI { m = m.oge(x.ad(), x == g, "", move |_, _| { yerinde_degistir(|d| d.guc = Some(x)); iste(Istek::GucModu(x)) }) } m.ac_altinda(c.p, h) }
        }
        c.yazi(kutu(k.x + 32.0 + w + 8.0, k.y, 130.0, 24.0), &y, yz(13.0).renk(if az { t.uyari } else { t.soluk }));
        rakam(c, k, &b.yuzde.to_string(), if az { t.uyari } else { t.yazi });
        cizgi::olcek(c, k.x, k.y + 33.0, k.w, b.yuzde as f32 / 100.0, if az { t.uyari } else { Renk::BEYAZ.alfa(0.62) });
    }

    fn kisayollar(&mut self, c: &mut Ciz, k: Kutu, d: &Durum) {
        let (t, p) = (t(), c.p.clone());
        let n = KISAYOLLAR.len() - 1; // Dosyalar'ın düğmesi başlatıcıdadır
        let mut suren = None;
        for (i, (yol, ad, s, _)) in KISAYOLLAR[..n].iter().enumerate() {
            let m = k.x + 10.0 + (k.w - 20.0) * i as f32 / (n - 1) as f32;
            let h = kutu(m - 22.0, k.y, 44.0, 44.0);
            let gece = *yol == "wbd:gece";
            let acik = gece && d.gece == Some(true);
            let not = match *yol { "wbd:ekran" => "Ekran görüntüsü (PrtScn)", "wbd:tekrar" => "Son komutu tekrarla (Ctrl+Alt+R)", "wbd:ayar" => "Windows ayarları", _ => ad };
            let e = c.bolge_ayrinti(kimlik(("kisayol", *yol)), h, Imlec::El, true, not, if gece { Rol::Anahtar } else { Rol::Dugme });
            if gece { c.isaretli(acik) }
            let q = c.gec(kimlik(("kisayol-g", *yol)), e.uzerinde);
            c.dolgu(h, 12.0, t.uzeri.alfa(q));
            if e.basili { c.dolgu(h, 12.0, t.uzeri) }
            c.simge(h.ortala(20.0, 20.0), *s, t.soluk.karis(t.yazi, q.max(acik as u8 as f32)));
            if acik { c.dolgu(kutu(m - 8.0, h.alt_y() - 7.0, 16.0, 2.0), 1.0, t.vurgu) }
            c.ipucu(&e, &format!("{not}\nBara sürükle ya da sağ tıkla"));
            bilesen::halka(c, &e, 12.0);
            let u = Uyg::yeni(ad, yol);
            if let Some((x, y)) = e.surukle.filter(|_| self.acik) { if self.surukle.is_some() || x * x + y * y > 100.0 { let f = c.fare().unwrap_or_default(); let q = p.ekranda(kutu(f.x, f.y, 0.0, 0.0)); kabuk::komut(Komut::Surukle(u.clone(), (q.0, q.1))); suren = Some((u.clone(), f)) } }
            if e.birakti && self.surukle.take().is_some() { kabuk::komut(Komut::SurukleBirak) }
            if e.sag {
                let x = u.clone();
                let m = Menu::<Panel<DenetimIcerik>>::yeni().oge(if kabuk::sabitli(&u) { "Bardan kaldır" } else { "Bara sabitle" }, if kabuk::sabitli(&u) { simge::IGNE_KALDIR } else { simge::IGNE }, "", move |_, _| kabuk::komut(Komut::SabitDegis(x)));
                m.ayrac().oge_ise(gece, "Gece ışığı ayarları…", Isaret::Yok, "", |_, _| windows_ayari("ms-settings:nightlight")).ac_farede(&p);
            }
            // kapanmakta olan panelde ikinci tıklama (çift tıklama alışkanlığı) programı bir daha başlatmasın
            if e.tik && self.acik {
                // Gece ışığı panel açıkken değişir; öbürleri paneli kapatıp çalışır
                if let (true, Some(g)) = (gece, d.gece) { yerinde_degistir(|d| d.gece = Some(!g)); iste(Istek::Gece(!g)) } else { kabuk::komut(Komut::PanelKapat); iste(Istek::Ac(yol.to_string())) }
            }
        }
        match suren {
            Some((u, f)) => { let k = kutu(f.x - 19.0, f.y - 19.0, 38.0, 38.0); c.golge(k, 10.0, 8.0, Renk::SIYAH.alfa(0.45)); oge_ciz(c, k, &u, 0.95); self.surukle = Some(u) }
            None => if self.surukle.take().is_some() { kabuk::komut(Komut::SurukleIptal) }
        }
    }

    fn altlik(&mut self, c: &mut Ciz, k: Kutu) {
        let p = c.p.clone();
        if yazi_dugme(c, k, "Görünüm", Some(simge::PALET), false).tik { self.git(Sayfa::Gorunum, &p) }
        if yazi_dugme(c, k, "Tüm ayarlar", Some(simge::SURGU), true).tik { kabuk::komut(Komut::PanelKapat); kabuk::komut(Komut::Ayarlar) }
    }
}
/// Windows'un ayar sayfasını açar; panel kapanır.
pub fn windows_ayari(s: &str) { kabuk::komut(Komut::PanelKapat); iste(Istek::Ac(s.to_string())) }

/// Ana sayfadaki parlaklık: dizüstünün ekranı; yoksa yanıt veren ilk harici ekran.
pub fn ana_parlaklik(p: &Parlaklik) -> Option<f32> { p.ic.or_else(|| p.dis.iter().find(|e| e.hal == DisHal::Hazir).map(|e| e.deger)) }
/// Aygıttan yeni durum geldi.
pub fn durum_degisti(p: &Pencere) {
    p.ile::<Panel<DenetimIcerik>, _>(|v, p| {
        // sayfa açıkken takılan ekran: ona da sorulsun (sorulmayan sonsuza dek "bekliyor" görünür)
        if v.i.sayfa == Sayfa::Ekran && durum().parlaklik.dis.iter().any(|e| e.hal == DisHal::Bilinmiyor) { sayfa::ekranlari_sor(false) }
        v.i.boyla(p)
    });
    p.yenile()
}

// ---------- ortak parçalar
#[derive(Clone, Copy, PartialEq, Eq)]
enum KaroEtki { Yok, Tik, Ok }
/// Açılıp kapanan bağlantı: adı ve hali çizgisinin üstünde durur, açıkken çizgi yanar. Karonun kendisi bağlantıyı açıp kapar; sağdaki
/// ok listesini panelin yanında açar (`liste`: o liste şu an açık).
fn karo(c: &mut Ciz, k: Kutu, s: Simge, ad: &str, hal: &str, r: Radyo, ok: &str, liste: bool) -> KaroEtki {
    let t = t();
    let acik = r == Radyo::Acik;
    let etkin = !matches!(r, Radyo::Engelli | Radyo::Bilinmiyor);
    let lv = kutu(k.x - 8.0, k.y - 6.0, k.w + 16.0, 52.0);
    let e = c.bolge_ayrinti(kimlik(("karo", ad)), lv, if etkin { Imlec::El } else { Imlec::Ok }, etkin, &format!("{ad}, {hal}"), Rol::Anahtar);
    c.isaretli(acik);
    let g = c.gec(kimlik(("karo-g", ad)), e.uzerinde && etkin);
    c.dolgu(lv, 12.0, t.uzeri.alfa(g));
    let q = c.gec(kimlik(("karo-a", ad)), acik);
    let r1 = t.soluk.karis(t.yazi, q);
    c.simge(kutu(k.x, k.y, 22.0, 40.0), s, r1);
    let mut a = kutu(k.x + 34.0, k.y, k.w - 34.0, 40.0);
    let mut sonuc = if e.tik { KaroEtki::Tik } else { KaroEtki::Yok };
    if !ok.is_empty() {
        let o = a.sag(24.0);
        let h = kutu(o.x - 4.0, k.y - 2.0, 32.0, 44.0);
        if liste { c.dolgu(h, 9.6, t.uzeri) }
        if simgecik(c, kimlik(("karo-ok", ad)), h, simge::SAG, ok, 16.0, if liste { t.yazi } else { t.soluk }).tik { sonuc = KaroEtki::Ok }
    }
    c.yazi(kutu(a.x, a.y + 1.0, a.w, 20.0), ad, yz(14.0).kalin(600).renk(r1));
    c.yazi(kutu(a.x, a.y + 21.0, a.w, 17.0), hal, yz(12.0).renk(t.soluk));
    let y = k.y + 52.0;
    cizgi::olcek(c, k.x, y, k.w, 1.0, Renk::BEYAZ.alfa(0.17).karis(t.vurgu, q));
    bilesen::halka(c, &e, 12.0);
    sonuc
}
/// Kaydırıcı satırının adı ve ayrıntısı. `sayfa`: tıklanınca açılan sayfanın adı (varsa ok görünür).
fn satir_basi(c: &mut Ciz, k: Kutu, ad: &str, ayrinti: &str, sayfa: Option<&str>) -> bool {
    let t = t();
    let a = kutu(k.x + 32.0, k.y, k.w - 32.0 - 56.0, 24.0);
    let w1 = olc(ad, yz(14.0).kalin(500)).0;
    let w2 = if ayrinti.is_empty() { 0.0 } else { (olc(ayrinti, yz(13.0)).0 + 8.0).min(a.w - w1 - 26.0) };
    let mut tik = false;
    let mut q = 0.0;
    if let Some(s) = sayfa {
        let h = kutu(a.x - 8.0, a.y - 2.0, w1 + w2 + 34.0, 28.0);
        let e = c.bolge_ayrinti(kimlik(("satir", ad)), h, Imlec::El, true, s, Rol::Dugme);
        q = c.gec(kimlik(("satir-g", ad)), e.uzerinde);
        c.dolgu(h, 8.0, t.uzeri.alfa(q));
        c.simge(kutu(h.sag_x() - 23.0, h.y, 16.0, h.h).ortala(15.0, 15.0), simge::SAG, t.soluk.karis(t.yazi, q));
        bilesen::halka(c, &e, 8.0);
        tik = e.tik;
    }
    c.yazi(kutu(a.x, a.y, w1 + 1.0, a.h), ad, yz(14.0).kalin(500).renk(t.yazi));
    if w2 > 0.0 { c.yazi(kutu(a.x + w1 + 8.0, a.y, w2 - 8.0 + 1.0, a.h), ayrinti, yz(13.0).renk(t.soluk.karis(t.yazi, q))); }
    tik
}
/// Çizginin sağ ucunda duran sayı.
pub fn rakam(c: &Ciz, k: Kutu, s: &str, r: Renk) { c.yazi(kutu(k.sag_x() - 60.0, k.y - 1.0, 60.0, 28.0), s, yz(20.0).baslik().kalin(500).esit().sona().renk(r)); }
/// Yalnız simge; üzerine gelince levhası görünür.
pub fn simgecik(c: &mut Ciz, id: u64, k: Kutu, s: Simge, ad: &str, boyut: f32, renk: Renk) -> Etki {
    let t = t();
    let e = c.bolge_ayrinti(id, k, Imlec::El, true, ad, Rol::Dugme);
    let g = c.gec(kimlik((id, "g")), e.uzerinde);
    let r = (k.w.min(k.h) * 0.3).min(10.0);
    c.dolgu(k, r, t.uzeri.alfa(g));
    if e.basili { c.dolgu(k, r, t.uzeri) }
    c.simge(k.ortala(boyut, boyut), s, renk.karis(t.yazi, g));
    c.ipucu(&e, ad);
    bilesen::halka(c, &e, r);
    e
}
/// Satırın başına ya da sonuna yaslı yazılı düğme.
pub fn yazi_dugme(c: &mut Ciz, k: Kutu, ad: &str, s: Option<Simge>, sonda: bool) -> Etki {
    let t = t();
    let w = olc(ad, yz(13.0)).0 + 16.0 + if s.is_some() { 26.0 } else { 0.0 };
    let h = kutu(if sonda { k.sag_x() - w + 8.0 } else { k.x - 8.0 }, k.my() - 15.0, w, 30.0);
    let e = c.bolge_ayrinti(kimlik(("yd", ad)), h, Imlec::El, true, ad, Rol::Dugme);
    let q = c.gec(kimlik(("yd-g", ad)), e.uzerinde);
    c.dolgu(h, 8.0, t.uzeri.alfa(q));
    let r = t.soluk.karis(t.yazi, q);
    let mut a = h.ic2(8.0, 0.0);
    if let Some(s) = s { c.simge(a.sol(18.0).ortala(18.0, 18.0), s, r); a.sol(8.0); }
    c.yazi(kutu(a.x, a.y, a.w + 2.0, a.h), ad, yz(13.0).renk(r));
    bilesen::halka(c, &e, 8.0);
    e
}

/// Kenara `d` uzaklıktaki yatay çizgi, köşe yayının içinde kalmak için iki uçtan ne kadar kısalır.
pub fn kose_payi(d: f32) -> f32 { let r = panel::KOSE; let q = (r - d).clamp(0.0, r); r - (r * r - q * q).sqrt() }

impl Icerik for DenetimIcerik {
    const AD: &'static str = "Denetim merkezi";
    fn boyut(&self) -> (f32, f32) { (EN, self.boy) }
    fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        cizgi::kare(c);
        self.kaydiricilar.clear();
        self.l.satirlar.clear();
        let s = c.yaylan(kimlik("sayfa-s"), (self.sayfa != Sayfa::Ana) as u8 as f32, if self.sayfa == Sayfa::Ana { 1600.0 } else { 900.0 }).clamp(0.0, 1.0);
        // çizgi bardan uzaklaşarak yükselir
        let ustten = ayarlar::al().konum == 1;
        let y = c.px(if ustten { k.y + k.h * s } else { k.alt_y() - k.h * s });
        let (ana, alt) = if ustten { (kutu(k.x, y, k.w, k.alt_y() - y), kutu(k.x, k.y, k.w, y - k.y)) } else { (kutu(k.x, k.y, k.w, y - k.y), kutu(k.x, y, k.w, k.alt_y() - y)) };
        if s < 1.0 { c.icinde(ana, |c| self.ana(c, k)) }
        if s > 0.0 { let a = self.alt; c.icinde(alt, |c| sayfa::ciz(self, a, c, k)) }
        // çizgi panelin yuvarlak köşesinden dışarı taşmasın
        let ice = kose_payi((y - k.y).min(k.alt_y() - y));
        if s > 0.0 && s < 1.0 { isikli_cizgi(c, &Yol::kur(|p| { p.git(k.x + ice, y); p.cizgi(k.sag_x() - ice, y) }), n(k.x + k.w * gok::simdi().yol, y), &gok::simdi()) }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Sistem(SistemOlay::Ekran) => { self.olc_tavan(p); self.boyla(p); false }
            // öndelik yan listeye geçtiyse panel kapanmaz
            Olay::Etkin(false) if self.acik && yan::acik().is_some() => { yan::aile(p.clone(), p.clone()); true }
            Olay::Bas { d: Dugme::Geri, .. } if self.sayfa != Sayfa::Ana => { self.git(Sayfa::Ana, p); p.yenile(); true }
            Olay::Teker { x, y, dikey, .. } if *dikey != 0.0 => {
                let Some(a) = self.kaydiricilar.iter().find(|(k, ..)| k.icinde(*x, *y)).map(|k| k.2.clone()) else { return false };
                // dokunmatik yüzey çentiğin küçük parçalarını yollar: tam yüzdeler uygulanır, artanı bekler
                self.teker += dikey * 2.0;
                let adim = self.teker.trunc();
                self.teker -= adim;
                if adim != 0.0 { self.ayarla(&a, Self::deger(&a) + adim * 0.01, p) }
                true
            }
            Olay::Tus { tus, ctrl: false, alt: false, .. } => {
                let v = VIRTUAL_KEY(*tus);
                if (v == VK_ESCAPE || v == VK_BACK) && self.sayfa != Sayfa::Ana { self.git(Sayfa::Ana, p); return true }
                let odak = p.girdi(|g| g.odak()).unwrap_or(0);
                let Some(a) = self.kaydiricilar.iter().find(|k| k.1 == odak).map(|k| k.2.clone()) else { return sayfa::tus(&mut self.l, self.sayfa, v, p) };
                let e = Self::deger(&a);
                let y = match v { VK_RIGHT | VK_UP => e + 0.02, VK_LEFT | VK_DOWN => e - 0.02, VK_PRIOR => e + 0.1, VK_NEXT => e - 0.1, VK_HOME => 0.0, VK_END => 1.0, _ => return false };
                self.ayarla(&a, y, p);
                true
            }
            _ => false,
        }
    }
    fn acildi(&mut self, p: &Pencere) {
        if self.acik { return birazdan(yan::yerlestir) } // yalnız yeniden yerleşti: liste de yanına gelsin
        self.git(Sayfa::Ana, p);
        p.girdi(|g| g.yay_kur(kimlik("sayfa-s"), 0.0));
        self.acik = true;
        self.olc_tavan(p);
        iste(Istek::Acildi);
        self.boyla(p);
    }
    fn tasindi(&mut self) { birazdan(yan::yerlestir) }
    fn kapandi(&mut self, p: &Pencere) {
        yan::kapat(false);
        self.acik = false;
        // panel inerken sayfa değişmesin; indikten sonra bir dahaki açılışa hazırlanır
        let q = p.clone();
        sonra(400, move || { q.ile::<Panel<DenetimIcerik>, _>(|v, p| if !v.i.acik { v.i.git(Sayfa::Ana, p); v.i.boyla(p) }); });
        if self.surukle.take().is_some() { kabuk::komut(Komut::SurukleIptal) } // bar yer açmış bekliyor
        p.girdi(|g| g.odakla(0));
        iste(Istek::Kapandi);
    }
}
fn c_sakin(p: &Pencere) -> bool { p.girdi(|g| g.sakin).unwrap_or(true) }
