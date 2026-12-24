//! İletişim kutuları: ufuk çizgisinden aşağı sarkan tek yaprak. Arkadaki pencere görünür ama etkileşmez.
use super::{bicim, depo::*, gezgin::Gezgin, isler::*, komut::{icerik_topla_esz, toplu_ad}, tara::Satir, ust::{CIZGI, yaprak}, yol};
use crate::cekirdek::*;
use std::{os::windows::fs::MetadataExt, sync::Arc};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

type Yap<A> = Option<Box<dyn FnOnce(&mut Gezgin, &Pencere, A)>>;
type Yanit<A> = Option<Box<dyn FnOnce(A) + Send>>;
pub enum Soru {
    Onay { baslik: String, metin: String, dugme: String, tehlikeli: bool, yap: Yap<()> },
    Bilgi { baslik: String, metin: String },
    Metin { baslik: String, aciklama: String, deger: String, dugme: String, yap: Yap<String> },
    Toplu(Toplu),
    Cakisma { c: Cakisma, hepsi: bool, yanit: Yanit<(CakismaYanit, bool)> },
    Giris { sunucu: String, hata: Option<String>, kullanici: String, parola: String, hatirla: bool, yanit: Yanit<Option<FtpGiris>> },
    Ozellik(Box<Ozellik>),
}
#[derive(PartialEq, Clone, Copy)]
enum Karar { Surdur, Tamam, Vazgec, Cakisma(CakismaYanit), Windows }

impl Soru {
    pub fn bilgi(baslik: &str, metin: &str) -> Soru { Soru::Bilgi { baslik: baslik.into(), metin: metin.into() } }
    pub fn onay(baslik: &str, metin: &str, dugme: &str, tehlikeli: bool, f: impl FnOnce(&mut Gezgin, &Pencere) + 'static) -> Soru { Soru::Onay { baslik: baslik.into(), metin: metin.into(), dugme: dugme.into(), tehlikeli, yap: Some(Box::new(move |g, p, _| f(g, p))) } }
    pub fn metin(baslik: &str, aciklama: &str, deger: &str, dugme: &str, f: impl FnOnce(&mut Gezgin, &Pencere, String) + 'static) -> Soru { Soru::Metin { baslik: baslik.into(), aciklama: aciklama.into(), deger: deger.into(), dugme: dugme.into(), yap: Some(Box::new(f)) } }
    pub fn cakisma(c: Cakisma, y: Box<dyn FnOnce(CakismaYanit, bool) + Send>) -> Soru { Soru::Cakisma { c, hepsi: false, yanit: Some(Box::new(move |(a, b)| y(a, b))) } }
    pub fn giris(sunucu: String, hata: Option<String>, y: Box<dyn FnOnce(Option<FtpGiris>) + Send>) -> Soru { let k = yol::ad(&sunucu); let kullanici = k.rfind('@').map_or(String::new(), |i| coz_yuzde(&k[..i])); Soru::Giris { kullanici, sunucu, hata, parola: String::new(), hatirla: false, yanit: Some(y) } }
    fn gecerli(&mut self) -> bool { match self { Soru::Toplu(t) => { t.guncelle(); t.hazir.2.is_none() } Soru::Metin { deger, .. } => !deger.trim().is_empty(), _ => true } }
    fn en(&self) -> f32 { match self { Soru::Toplu(_) => 640.0, Soru::Cakisma { .. } => 520.0, Soru::Ozellik(_) => 460.0, _ => 420.0 } }
}
fn coz_yuzde(s: &str) -> String { let b = s.as_bytes(); let (mut v, mut i) = (Vec::new(), 0); while i < b.len() { if let Some(x) = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(x); i += 3 } else { v.push(b[i]); i += 1 } } String::from_utf8_lossy(&v).into() }
fn metin_kimlik(i: u8) -> u64 { kimlik(("soru-metin", i)) }

/// Toplu yeniden adlandırma.
pub struct Toplu { pub metin: String, pub yollar: Vec<String>, pub l: Vec<Arc<Satir>>, /** klasördeki öbür adlar (küçük harfle) */ pub var: std::collections::HashSet<String>, /** `metin` için hesaplanan adlar ve hata */ pub hazir: (String, Vec<String>, Option<String>) }
impl Toplu {
    pub fn adlar(&self) -> Vec<String> { self.l.iter().enumerate().map(|(i, s)| toplu_ad(&self.metin, i + 1, self.l.len(), yol::ad(&s.ad), s.klasor)).collect() }
    /// Yazı değiştiyse adları ve hatayı yeniden hesaplar.
    fn guncelle(&mut self) { if self.hazir.1.is_empty() || self.hazir.0 != self.metin { let l = self.adlar(); let h = self.hata(&l); self.hazir = (self.metin.clone(), l, h) } }
    fn hata(&self, l: &[String]) -> Option<String> {
        if self.metin.trim().is_empty() { return Some("Ad boş olamaz".into()) }
        if let Some(h) = l.first().and_then(|a| yol::ad_hatasi(a)) { return Some(h.into()) }
        l.iter().find(|a| self.var.contains(&a.to_lowercase())).map(|a| format!("“{a}” adında bir öğe zaten var"))
    }
}

/// Özellikler: bilgiler arka planda toplanır; kutu kapanınca sayma durur.
pub struct Ozellik { yollar: Vec<String>, satirlar: Vec<(&'static str, String)>, icerik: Option<(u64, u64, u64)>, suruyor: bool, iptal: Iptal }
impl Drop for Ozellik { fn drop(&mut self) { self.iptal.et() } }
impl Ozellik {
    #[cfg(test)] pub fn ornek(y: String, satirlar: Vec<(&'static str, String)>) -> Ozellik { Ozellik { yollar: vec![y], satirlar, icerik: Some((0, 0, 0)), suruyor: false, iptal: Iptal::default() } }
    #[cfg(test)] pub fn bitti(&self) -> Option<(u64, u64, u64)> { self.icerik.filter(|_| !self.suruyor) }
    pub fn yeni(yollar: Vec<String>, p: &Pencere) -> Ozellik {
        let (iptal, posta) = (Iptal::default(), p.posta::<Gezgin>());
        let (i2, l) = (iptal.clone(), yollar.clone());
        is_yolda(std::path::Path::new(&yollar[0]), move || {
            let koy = |f: Box<dyn FnOnce(&mut Ozellik) + Send>| { let i = i2.clone(); posta.gonder(move |g, _| if !i.edildi() { if let Some(o) = g.sorular.iter_mut().find_map(|s| if let Soru::Ozellik(o) = s { Some(o) } else { None }) { f(o) } }) };
            let mut s: Vec<(&'static str, String)> = Vec::new();
            if let [y] = &l[..] {
                if let Ok(m) = std::fs::metadata(yol::genis(y).to_os_string()) {
                    let oz = m.file_attributes();
                    s.push(("Tür", if yol::kok(y) { "Sürücü".into() } else if m.is_dir() { "Klasör".into() } else { bicim::tur(yol::uzanti(y)) }));
                    if !yol::kok(y) { s.push(("Konum", yol::ust(y))) }
                    for (ad, t) in [("Oluşturulma", m.creation_time()), ("Değiştirilme", m.last_write_time()), ("Son erişim", m.last_access_time())] { if t > 0 { s.push((ad, bicim::tarih(t as i64))) } }
                    let n: Vec<&str> = [(1, "salt okunur"), (2, "gizli"), (4, "sistem"), (0x800, "sıkıştırılmış"), (0x4000, "şifreli"), (0x400, "bağlantı")].into_iter().filter(|(b, _)| oz & b != 0).map(|x| x.1).collect();
                    if !n.is_empty() { s.push(("Öznitelik", n.join(", "))) }
                }
            } else { s.push(("Konum", yol::ust(&l[0]))) }
            koy(Box::new(move |o| o.satirlar = s));
            let (mut t, mut d, mut k, mut son) = (0, 0, 0, std::time::Instant::now());
            for y in &l {
                match std::fs::metadata(yol::genis(y).to_os_string()) { Ok(m) if m.is_dir() => { let x = icerik_topla_esz(y, &i2); t += x.0; d += x.1; k += x.2 + (l.len() > 1) as u64 } Ok(m) => { t += m.len(); d += 1 } _ => {} }
                if i2.edildi() { return }
                if son.elapsed().as_millis() > 100 { son = std::time::Instant::now(); koy(Box::new(move |o| o.icerik = Some((t, d, k)))) }
            }
            koy(Box::new(move |o| (o.icerik, o.suruyor) = (Some((t, d, k)), false)));
        });
        Ozellik { yollar, satirlar: vec![], icerik: None, suruyor: true, iptal }
    }
}
/// Windows'un kendi özellikler penceresi (güvenlik, sürüm, paylaşım sekmeleri orada).
fn windows_ozellikleri(y: String) {
    use windows::{Win32::UI::Shell::*, core::*};
    if sinamada() { return }
    static K: std::sync::OnceLock<Sta> = std::sync::OnceLock::new();
    // daire ilk kullanımda işçide kurulur: iş parçacığı açmak arayüzü bekletmesin
    is(move || K.get_or_init(|| Sta::yeni("ozellikler")).calistir(move || unsafe {
        let y = HSTRING::from(y);
        let mut b = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_INVOKEIDLIST, lpVerb: w!("properties"), lpFile: PCWSTR(y.as_ptr()), nShow: 5, ..Default::default() };
        let _ = ShellExecuteExW(&mut b);
    }));
}

/// Yazılı işaret kutusu.
fn isaret(c: &mut Ciz, k: Kutu, ad: &str, v: &mut bool) {
    let t = t();
    let e = c.bolge_ayrinti(kimlik(("isaret", ad)), k, Imlec::El, true, ad, Rol::Anahtar);
    if e.tik { *v = !*v }
    c.isaretli(*v);
    let mut a = k;
    let b = a.sol(18.0).ortala(18.0, 18.0);
    c.dolgu(b, 5.0, if *v { t.vurgu } else if e.uzerinde { t.secili } else { t.uzeri });
    if *v { c.simge_kalin(b.ortala(12.0, 12.0), simge::ONAY, Tema::VURGU_YAZI, 2.2) } else { c.cerceve(b, 5.0, t.cizgi.alfa(2.0), c.ince()) }
    a.sol(10.0);
    c.yazi(a, ad, yz(13.0).renk(t.yazi));
    bilesen::halka(c, &e, 6.0);
}
fn kutu_ciz(c: &mut Ciz, id: u64, k: Kutu, s: &mut String, ipucu: &str, parola: bool) -> bool {
    c.dolgu(k, 8.0, Renk::SIYAH.alfa(0.18));
    let o = c.gi.odakta(id);
    c.dolgu(kutu(k.x + 8.0, k.alt_y() - 1.5, k.w - 16.0, 1.5), 0.75, if o { t().vurgu } else { t().cizgi });
    c.metin_kutusu_ayrinti(id, k.ic2(12.0, 0.0), s, ipucu, yz(14.0).renk(t().yazi), parola).degisti
}

impl Gezgin {
    /// Açılan sorunun ilk kutusunu odaklar.
    pub fn soru_odakla(&mut self, p: &Pencere) {
        let f = match self.sorular.front() { Some(Soru::Metin { deger, .. }) => Some((0, deger.starts_with("ftp://").then_some(deger.len()))), Some(Soru::Toplu(_)) => Some((0, None)), Some(Soru::Giris { kullanici, .. }) => Some((if kullanici.is_empty() { 0 } else { 1 }, None)), _ => None };
        self.soru_no += 1;
        let no = self.soru_no;
        self.odakla(p, move |g| { g.yay_kur(kimlik(("soru", no)), 0.0); match f { Some((i, None)) => g.metin_sec(metin_kimlik(i)), Some((i, Some(u))) => g.metin_araligi(metin_kimlik(i), u, u), None => g.odakla(0) } });
    }
    fn soru_bitir(&mut self, k: Karar, p: &Pencere) {
        let Some(s) = self.sorular.pop_front() else { return };
        let tamam = k == Karar::Tamam;
        match s {
            Soru::Onay { yap: Some(f), .. } if tamam => f(self, p, ()),
            Soru::Metin { yap: Some(f), deger, .. } if tamam => f(self, p, deger),
            Soru::Toplu(t) if tamam => self.toplu_uygula(t, p),
            Soru::Cakisma { yanit: Some(f), hepsi, .. } => f((match k { Karar::Cakisma(y) => y, Karar::Tamam => CakismaYanit::IkisiniDeTut, _ => CakismaYanit::Vazgec }, hepsi)),
            Soru::Giris { yanit: Some(f), kullanici, parola, hatirla, .. } => f(tamam.then(|| FtpGiris { kullanici: kullanici.trim().into(), parola, hatirla })),
            Soru::Ozellik(o) if k == Karar::Windows => windows_ozellikleri(o.yollar[0].clone()),
            _ => {}
        }
        if self.sorular.is_empty() { let s = self.sagda; self.bolme_sec(s, p) } else { self.soru_odakla(p) }
        p.yenile();
    }
    pub fn soru_tus(&mut self, v: VIRTUAL_KEY, p: &Pencere) -> bool {
        match v {
            VK_ESCAPE => self.soru_bitir(Karar::Vazgec, p),
            VK_RETURN => {
                let (o, yaziyor) = p.girdi(|g| (g.odak(), g.yaziliyor())).unwrap_or_default();
                if o != 0 && !yaziyor { return false } // odaktaki düğme
                if self.sorular.front_mut().is_some_and(Soru::gecerli) { self.soru_bitir(Karar::Tamam, p) }
            }
            VK_TAB | VK_SPACE => return false,
            _ => {}
        }
        true
    }
    pub fn soru_ciz(&mut self, c: &mut Ciz) {
        let Some(mut s) = self.sorular.pop_front() else { return };
        let tm = t();
        let (yb, ym) = (yz(20.0).baslik().kalin(500).renk(tm.yazi).sar(26.0).ustte(), yz(13.0).renk(tm.soluk).sar(19.0).ustte());
        let en = s.en().min(c.alan.w - 80.0);
        let ic = en - 48.0;
        let (baslik, metin) = match &s {
            Soru::Onay { baslik, metin, .. } | Soru::Bilgi { baslik, metin } | Soru::Metin { baslik, aciklama: metin, .. } => (baslik.clone(), metin.clone()),
            Soru::Toplu(t) => (format!("{} yeniden adlandır", super::gezgin::ogeyi(t.l.len())), "# sıra numarasıdır; uzantılar olduğu gibi kalır.".into()),
            Soru::Cakisma { c, .. } => (format!("Burada “{}” zaten var", c.hedef.ad), if c.hedef.klasor { "Üzerine yazarsan iki klasör birleşir; aynı adlı dosyalar değişir.".into() } else { "Hangisi kalsın?".into() }),
            Soru::Giris { sunucu, hata, .. } => (yol::ad(sunucu).rsplit('@').next().unwrap_or("").to_string(), hata.clone().unwrap_or_else(|| "Bu sunucu oturum açmayı istiyor.".into())),
            Soru::Ozellik(o) => (if o.yollar.len() == 1 { yol::ad(&o.yollar[0]).to_string() } else { super::gezgin::oge(o.yollar.len()) }, String::new()),
        };
        let bh = olc_sarili(&baslik, yb, ic).min(78.0);
        let mh = if metin.is_empty() { 0.0 } else { olc_sarili(&metin, ym, ic).min(c.alan.h * 0.45) + 8.0 };
        let oz_s = if let Soru::Ozellik(o) = &s { ozellik_satirlari(o) } else { vec![] };
        let deger = yz(13.0).renk(tm.yazi).sar(18.0).ustte();
        let oz_h: Vec<f32> = oz_s.iter().map(|(_, d)| olc_sarili(d, deger, ic - 112.0).clamp(18.0, 72.0)).collect();
        let oz_boy = oz_h.iter().map(|h| h + 8.0).sum::<f32>() - 8.0;
        let govde = match &s { Soru::Metin { .. } => 38.0, Soru::Toplu(t) => 38.0 + 12.0 + (t.l.len() as f32 * 30.0).min((c.alan.h - 360.0).clamp(90.0, 300.0)) + 26.0, Soru::Cakisma { c, .. } => 128.0 + if c.kalan > 0 { 40.0 } else { 0.0 }, Soru::Giris { .. } => 38.0 * 2.0 + 12.0 + 40.0, Soru::Ozellik(_) => oz_boy.min(c.alan.h - CIZGI - 16.0 - 120.0 - bh), _ => 0.0 };
        let boy = 24.0 + bh + mh + if govde > 0.0 { govde + 16.0 } else { 0.0 } + 20.0 + 36.0 + 24.0;
        // arka plan söner, yaprak çizgiden iner
        let g = c.yaylan(kimlik(("soru", self.soru_no)), 1.0, 420.0);
        c.dolgu(kutu(0.0, CIZGI, c.alan.w, c.alan.h - CIZGI), 0.0, Renk::SIYAH.alfa(0.42 * g.min(1.0)));
        let k = c.px_kutu(kutu((c.alan.w - en) / 2.0, CIZGI, en, boy.min(c.alan.h - CIZGI - 16.0)));
        yaprak(c, Kutu { h: k.h * g, ..k });
        let mut karar = Karar::Surdur;
        let mut a = kutu(k.x + 24.0, k.y + 24.0 - (1.0 - g) * 24.0, ic, k.h - 48.0);
        c.icinde(Kutu { h: k.h * g, ..k }, |c| {
            c.yazi(a.ust(bh), &baslik, yb);
            if mh > 0.0 { a.ust(8.0); c.yazi(a.ust(mh - 8.0), &metin, if matches!(&s, Soru::Giris { hata: Some(_), .. }) { ym.renk(tm.uyari) } else { ym }); }
            if govde > 0.0 { a.ust(16.0); }
            let mut b = a.ust(govde);
            match &mut s {
                Soru::Metin { deger, .. } => { kutu_ciz(c, metin_kimlik(0), b, deger, "", false); }
                Soru::Toplu(t) => {
                    kutu_ciz(c, metin_kimlik(0), b.ust(38.0), &mut t.metin, "Ad #", false);
                    b.ust(12.0);
                    let alt = b.alt(26.0);
                    t.guncelle();
                    let l = &t.hazir.1;
                    let (x, bw) = (b.x, b.w);
                    c.kaydir(kimlik("toplu"), b, l.len() as f32 * 30.0, |c, o| for i in (o / 30.0) as usize..(((o + b.h) / 30.0).ceil() as usize).min(l.len()) {
                        let mut r = kutu(x, b.y + i as f32 * 30.0 - o, bw - 12.0, 30.0);
                        let ok = r.w / 2.0;
                        c.yazi(r.sol(ok - 16.0), yol::ad(&t.l[i].ad), yz(13.0).renk(tm.soluk));
                        c.simge(r.sol(32.0).ortala(14.0, 14.0), simge::OK_SAG, tm.soluk.alfa(0.7));
                        c.yazi(r, &l[i], yz(13.0).kalin(500).renk(if t.var.contains(&l[i].to_lowercase()) { tm.uyari } else { tm.yazi }));
                    });
                    if let Some(h) = &t.hazir.2 { c.yazi(alt, h, yz(12.0).altta().renk(tm.uyari)); }
                }
                Soru::Cakisma { c: x, hepsi, .. } => {
                    let mut iki = b.ust(128.0);
                    for (i, (o, ad)) in [(&x.kaynak, "Gelen"), (&x.hedef, "Buradaki")].into_iter().enumerate() {
                        let mut r = iki.ust(60.0); if i == 0 { iki.ust(8.0); }
                        c.dolgu(r, 8.0, tm.kart);
                        r = r.ic2(14.0, 0.0);
                        c.simge(r.sol(24.0).ortala(20.0, 20.0), if o.klasor { simge::KLASOR } else { simge::DOSYA }, tm.soluk);
                        r.sol(12.0);
                        let yeni = o.tarih > 0 && o.tarih > if i == 0 { x.hedef.tarih } else { x.kaynak.tarih };
                        if yeni { c.yazi(r.sag(80.0), "Daha yeni", yz(12.0).kalin(600).sona().renk(tm.vurgu)); }
                        c.yazi(kutu(r.x, r.y + 10.0, r.w, 20.0), ad, yz(13.0).kalin(600).renk(tm.yazi));
                        c.yazi(kutu(r.x, r.y + 30.0, r.w, 20.0), &[if o.klasor { String::new() } else { bicim::boyut(o.boyut) }, bicim::tarih(o.tarih)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  "), yz(12.0).esit().renk(tm.soluk));
                    }
                    if x.kalan > 0 { b.ust(12.0); isaret(c, b.ust(28.0), &format!("Kalan {} çakışmada da böyle yap", x.kalan), hepsi) }
                }
                Soru::Giris { kullanici, parola, hatirla, .. } => {
                    kutu_ciz(c, metin_kimlik(0), b.ust(38.0), kullanici, "Kullanıcı adı", false); b.ust(12.0);
                    kutu_ciz(c, metin_kimlik(1), b.ust(38.0), parola, "Parola", true); b.ust(12.0);
                    isaret(c, b.ust(28.0), "Parolayı bu bilgisayarda hatırla", hatirla);
                }
                Soru::Ozellik(_) => { let g = b; b.h = oz_boy; c.kaydir(kimlik("ozellik"), g, oz_boy, |c, o| for ((e, d), h) in oz_s.iter().zip(&oz_h) { let mut r = b.ust(*h).kay(0.0, -o); b.ust(8.0); c.yazi(r.sol(112.0), e, yz(12.0).renk(tm.soluk).sar(18.0).ustte()); c.yazi(r, d, deger); }) }
                _ => {}
            }
            a.ust(20.0);
            let mut d = a.ust(36.0);
            let dg = |c: &mut Ciz, d: &mut Kutu, sagda: bool, ad: &str, ana: bool| { let w = olc(ad, yz(13.0).kalin(600)).0 + 36.0; let k = if sagda { d.sag(w) } else { d.sol(w) }; if sagda { d.sag(8.0); } else { d.sol(8.0); } c.dugme(k, None, ad, ana).tik };
            match &mut s {
                Soru::Onay { dugme, tehlikeli, .. } => {
                    let w = olc(dugme, yz(13.0).kalin(600)).0 + 36.0;
                    let k = d.sag(w); d.sag(8.0);
                    if if *tehlikeli { tehlikeli_dugme(c, k, dugme) } else { c.dugme(k, None, dugme, true).tik } { karar = Karar::Tamam }
                    if dg(c, &mut d, true, "Vazgeç", false) { karar = Karar::Vazgec }
                }
                Soru::Bilgi { .. } => if dg(c, &mut d, true, "Tamam", true) { karar = Karar::Tamam },
                Soru::Ozellik(o) => { if dg(c, &mut d, true, "Kapat", true) { karar = Karar::Vazgec } if o.yollar.len() == 1 && dg(c, &mut d, false, "Windows özellikleri…", false) { karar = Karar::Windows } }
                Soru::Cakisma { .. } => {
                    for (ad, y, ana) in [("İkisini de tut", CakismaYanit::IkisiniDeTut, true), ("Atla", CakismaYanit::Atla, false), ("Üzerine yaz", CakismaYanit::UzerineYaz, false)] { if dg(c, &mut d, true, ad, ana) { karar = Karar::Cakisma(y) } }
                    if dg(c, &mut d, false, "Durdur", false) { karar = Karar::Vazgec }
                }
                _ => {
                    let g = s.gecerli();
                    let ad = match &s { Soru::Metin { dugme, .. } => dugme.clone(), Soru::Giris { .. } => "Bağlan".into(), _ => "Yeniden adlandır".into() };
                    if if g { dg(c, &mut d, true, &ad, true) } else { let w = olc(&ad, yz(13.0).kalin(600)).0 + 36.0; let k = d.sag(w); d.sag(8.0); c.dolgu(k, 10.0, tm.kart); c.yazi(k, &ad, yz(13.0).kalin(600).orta().renk(tm.yazi.alfa(0.35))); false } { karar = Karar::Tamam }
                    if dg(c, &mut d, true, "Vazgeç", false) { karar = Karar::Vazgec }
                }
            }
        });
        self.sorular.push_front(s);
        if karar != Karar::Surdur { let p = c.p.clone(); let posta = p.posta::<Gezgin>(); posta.gonder(move |g, p| g.soru_bitir(karar, p)) }
    }
}
fn tehlikeli_dugme(c: &mut Ciz, k: Kutu, ad: &str) -> bool {
    let t = t();
    let e = c.bolge_ayrinti(kimlik(("d", ad)), k, Imlec::El, true, ad, Rol::Dugme);
    let g = c.gec(kimlik((e.kimlik, "g")), e.uzerinde);
    c.dolgu(k, 10.0, t.uyari.karis(Renk::BEYAZ, 0.14 * g));
    c.yazi(k, ad, yz(13.0).kalin(600).orta().renk(Tema::VURGU_YAZI));
    bilesen::halka(c, &e, 10.0);
    e.tik
}
fn ozellik_satirlari(o: &Ozellik) -> Vec<(&'static str, String)> {
    let mut l = o.satirlar.clone();
    let (t, d, k) = o.icerik.unwrap_or_default();
    let boyut = match o.icerik { None => "Hesaplanıyor…".into(), Some(_) => { let b = bicim::boyut(t); let tam = if t >= 1024 { format!("  ({} bayt)", bicim::sayi(t)) } else { String::new() }; format!("{b}{tam}{}", if o.suruyor { " ve artıyor…" } else { "" }) } };
    let yer = l.iter().position(|x| x.0 == "Konum").map_or(l.len(), |i| i + 1);
    l.insert(yer, ("Boyut", boyut));
    if l.iter().any(|x| x.1 == "Klasör" || x.1 == "Sürücü") || o.yollar.len() > 1 { l.insert(yer + 1, ("İçerik", format!("{} dosya, {} klasör", bicim::sayi(d), bicim::sayi(k)))) }
    l
}
