//! Hesap makinesi (kendi süreci). Sonuç ufuk çizgisinin üstünde durur; üstü yapılan hesapların şeridi, altı tuşlar.
//! Birimli hesap ve çevirme ("12 km kaç mil"), yüzde, bilimsel işlevler aynı satıra yazılır; ayrı kip yoktur.
use crate::{ayarlar, bar::gorunum::{isik_huzmesi, isikli_cizgi}, cekirdek::*, gok, sistem::tek};
use motor::{Baglam, Deger, Hata};
use std::sync::Mutex;
use windows::Win32::{Foundation::POINT, Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint}, UI::Input::KeyboardAndMouse::*};
mod birim; pub mod motor; mod ondalik; mod yazim;
pub use birim::kucuk;

const GECMIS: &str = "hesap-gecmis.txt";
const AYAR: &str = "hesap.txt";
const EN_COK: usize = 50;
const SERIT: f32 = 34.0;
/// Ufku kesen tek dalga: bilimsel tuşlar.
const SINUS: Simge = simge::Simge("M2 12h20M3 12C6 1 9 1 12 12s6 11 9 0");

#[derive(Clone, Copy)]
enum Is { Yaz(&'static str), Sil, Temizle, Isaret, Esittir }
use Is::*;
/// (görünen, ekran okuyucu adı, iş)
type Tus = (&'static str, &'static str, Is);
const ANA: [Tus; 20] = [
    ("C", "Temizle", Temizle), ("±", "İşareti değiştir", Isaret), ("%", "Yüzde", Yaz("%")), ("÷", "Bölü", Yaz("÷")),
    ("7", "7", Yaz("7")), ("8", "8", Yaz("8")), ("9", "9", Yaz("9")), ("×", "Çarpı", Yaz("×")),
    ("4", "4", Yaz("4")), ("5", "5", Yaz("5")), ("6", "6", Yaz("6")), ("−", "Eksi", Yaz("−")),
    ("1", "1", Yaz("1")), ("2", "2", Yaz("2")), ("3", "3", Yaz("3")), ("+", "Artı", Yaz("+")),
    ("0", "0", Yaz("0")), (",", "Virgül", Yaz(",")), ("", "Son karakteri sil", Sil), ("=", "Eşittir", Esittir),
];
const YARDIMCI: [Tus; 6] = [("(", "Ayraç aç", Yaz("(")), (")", "Ayraç kapat", Yaz(")")), ("√", "Karekök", Yaz("√")), ("x²", "Karesi", Yaz("^2")), ("xʸ", "Üssü", Yaz("^")), ("π", "Pi", Yaz("π"))];
const BILIM: [Tus; 12] = [
    ("sin", "Sinüs", Yaz("sin(")), ("cos", "Kosinüs", Yaz("cos(")), ("tan", "Tanjant", Yaz("tan(")), ("ln", "Doğal logaritma", Yaz("ln(")), ("log", "Logaritma", Yaz("log(")), ("n!", "Faktöriyel", Yaz("!")),
    ("sin⁻¹", "Ters sinüs", Yaz("asin(")), ("cos⁻¹", "Ters kosinüs", Yaz("acos(")), ("tan⁻¹", "Ters tanjant", Yaz("atan(")), ("e", "Euler sayısı", Yaz("e")), ("x⁻¹", "Bire bölümü", Yaz("^−1")), ("yanıt", "Son yanıt", Yaz("yanıt")),
];

struct Hesap {
    ifade: String,
    baglam: Baglam,
    /// Yeniden eskiye: (ifade, sonuç).
    gecmis: Vec<(String, String)>, silinen: Vec<(String, String)>,
    bilim: bool, serit: bool,
    /// Eşittir'e yeni basıldı: rakam yeni ifade başlatır, işleç sonuçla sürdürür.
    taze: bool,
    /// ↑ ↓ ile gezilen geçmiş satırı.
    gez: Option<usize>,
    esit_an: f64,
    /// Son kopyalamanın anı ve sonucu.
    kopya: (f64, bool),
    /// Şerit ilk kez çizildi (en yeni satır görünür başlar).
    acildi: bool,
    /// Son yazma anı ve o ana dek gösterilen son geçerli sonuç: hata, yazma durunca söylenir.
    yazi_an: f64, son: Option<Deger>,
    /// Pencerenin hatırlanan yeri (piksel) ve boyutu (DIP).
    yer: Option<[i32; 4]>,
    #[cfg(test)] kare: u32,
}

static SON: Mutex<Option<String>> = Mutex::new(None);
static AYAR_SON: Mutex<Option<String>> = Mutex::new(None);
static YAZ: Mutex<()> = Mutex::new(());
fn ayar_yaz_esz() { let _k = kilit(&YAZ); let m = kilit(&AYAR_SON).take(); if let Some(m) = m { ayar::yaz(AYAR, &m); } }
/// Bekleyen son geçmişi yazar; art arda gelen yazmalar sırayı bozamaz.
fn gecmis_yaz_esz() { let _k = kilit(&YAZ); let m = kilit(&SON).take(); if let Some(m) = m { if !ayar::yaz(GECMIS, &m) { ayar::kaydet_satir("hata.txt", "hesap geçmişi yazılamadı") } } }
fn oku_gecmis(m: &str) -> Vec<(String, String)> { m.lines().filter(|s| s.len() <= 1024).filter_map(|s| { let mut p = s.split('\t'); match (p.next(), p.next(), p.next()) { (Some(a), Some(b), None) => Some((a.to_string(), b.to_string())), _ => None } }).take(EN_COK).collect() }

fn kutu_no() -> u64 { kimlik("ifade") }
fn zemin_alti(t: &Tema) -> Renk { Renk::SIYAH.alfa(0.16).ustune(t.panel) }

impl Hesap {
    fn yeni(gecmis: Vec<(String, String)>, ayar: &str) -> Hesap {
        let a = |k: &str, y: bool| ayar.lines().filter_map(|s| s.split_once('=')).find(|x| x.0 == k).map_or(y, |x| x.1.trim() == "1");
        let yer = ayar.lines().find_map(|s| s.strip_prefix("yer=")).and_then(|d| { let l: Vec<i32> = d.split(',').filter_map(|x| x.trim().parse().ok()).collect(); (l.len() == 4 && l[0].unsigned_abs() < 100_000 && l[1].unsigned_abs() < 100_000).then(|| [l[0], l[1], l[2].clamp(320, 4000), l[3].clamp(440, 4000)]) });
        Hesap { ifade: String::new(), baglam: Baglam { radyan: a("radyan", false), yanit: None }, gecmis, silinen: Vec::new(), bilim: a("bilim", false), serit: a("gecmis", true), taze: false, gez: None, esit_an: -9.0, kopya: (-9.0, true), acildi: false, yazi_an: -9.0, son: None, yer, #[cfg(test)] kare: 0 }
    }
    /// Bekleyen son ayarı yazar; kapanışta süreç bitmeden eşzamanlı boşaltılır (`ayar_yaz_esz`).
    fn ayar_yaz(&self) {
        let (b, yer) = (|v: bool| v as u8, self.yer.map_or(String::new(), |y| format!("yer={},{},{},{}\r\n", y[0], y[1], y[2], y[3])));
        *kilit(&AYAR_SON) = Some(format!("bilim={}\r\ngecmis={}\r\nradyan={}\r\n{yer}", b(self.bilim), b(self.serit), b(self.baglam.radyan)));
        if !sinamada() { is(ayar_yaz_esz) }
    }
    /// Ekranı kaplamış ya da simge durumundaki pencerenin yeri hatırlanmaz: önceki kalır.
    fn yer_al(&mut self, p: &Pencere) { let ((x, y), (w, h)) = (p.yer(), p.boyut()); if !p.kaplandi() && x > -30_000 { self.yer = Some([x, y, w.round() as i32, h.round() as i32]) } }
    fn kapanis(&mut self, p: &Pencere) { self.yer_al(p); self.ayar_yaz(); kapat(p) }
    fn gecmis_kaydet(&self) { *kilit(&SON) = Some(self.gecmis.iter().map(|(a, b)| format!("{a}\t{b}\r\n")).collect()); if !sinamada() { is(gecmis_yaz_esz) } }
    fn kur(&mut self, g: &mut Girdi, s: String) { let n = s.len(); self.ifade = s; self.taze = false; g.metin_araligi(kutu_no(), n, n) }
    /// Sonucu pano söyler: başka program panoyu tutuyorsa "Kopyalandı" denmez.
    fn kopyala(&self, s: String) { pano::yazi_koy_sonra(&s, |oldu| if let Some(p) = bul_tur::<Hesap>() { p.ile::<Hesap, _>(|v, p| v.kopyalandi(oldu, p)); }) }
    fn kopyalandi(&mut self, oldu: bool, p: &Pencere) { self.kopya = (zaman(), oldu); p.yenile() }

    fn esittir(&mut self, g: &mut Girdi, z: f64) {
        let mut ifade = self.ifade.trim().to_string();
        let mut s = motor::coz(&ifade, &self.baglam);
        if matches!(s, Err(Hata::Eksik)) { let t = motor::tamamla(&ifade); if t.starts_with(&ifade) { s = motor::coz(&t, &self.baglam); ifade = t } } // yalnız kapanmamış ayraç
        let Ok(d) = s else { self.yazi_an = -9.0; return }; // hata varsa beklemeden söylensin
        let (yazi, yalin) = (d.yaz(), d.yalin());
        if yalin != ifade {
            self.gecmis.insert(0, (ifade, yazi));
            self.gecmis.truncate(EN_COK);
            self.silinen.clear();
            self.gecmis_kaydet();
            self.acildi = false;
        }
        self.baglam.yanit = Some(d);
        self.kur(g, yalin);
        (self.taze, self.gez, self.esit_an) = (true, None, z);
    }
    fn bas(&mut self, g: &mut Girdi, i: Is, z: f64) {
        let no = kutu_no();
        let imlec = g.metin_secimi(no).0.min(self.ifade.len());
        match i {
            Yaz(s) => { let s = if self.taze { s.to_string() } else { yazim::eklenecek(self.ifade.get(..imlec).unwrap_or(""), s) }; g.metin_yazdir(no, &s) }
            Sil => g.metin_tusla(no, VK_BACK),
            Temizle => self.kur(g, String::new()),
            Isaret => { let (s, i) = yazim::isaret(&self.ifade, imlec.max(g.metin_secimi(no).1.min(self.ifade.len()))); self.ifade = s; self.taze = false; g.metin_araligi(no, i, i) }
            Esittir => self.esittir(g, z),
        }
    }
    /// Metin kutusundan gelen değişikliği düzeltir.
    fn yazildi(&mut self, g: &mut Girdi, eski: &str, z: f64) {
        let no = kutu_no();
        self.gez = None;
        // yanlışlıkla yapıştırılan dev metin: 256 karakterden uzunu zaten hesaplanmaz, gerisi her karede boşuna işlenmesin
        if let Some((k, _)) = self.ifade.char_indices().nth(1000) { self.ifade.truncate(k); let i = g.metin_secimi(no).1.min(k); g.metin_araligi(no, i, i) }
        if std::mem::take(&mut self.taze) && !eski.is_empty() {
            if let Some(ek) = self.ifade.strip_prefix(eski) { if ek.chars().next().is_some_and(|c| c.is_alphanumeric() && c != 'x' || "(√π,.".contains(c)) { let y = ek.to_string(); self.kur(g, y) } }
        }
        let esit = self.ifade.contains('=');
        if esit {
            let y = self.ifade.replacen('=', "", 1);
            // "2+2=4" yapıştırıldıysa eşittirden sonrası atılır
            let y = if y == eski { y } else { self.ifade.split('=').next().unwrap_or("").to_string() };
            self.kur(g, y)
        }
        let (s, i) = yazim::duzelt(&self.ifade, g.metin_secimi(no).1.min(self.ifade.len()));
        if s != self.ifade { self.ifade = s; g.metin_araligi(no, i, i) }
        if esit { self.esittir(g, z) }
    }

    // ---------- çizim
    fn gecmis_ciz(&mut self, c: &mut Ciz, k: Kutu, yeni_ustte: bool) {
        let t = t();
        let mut a = k;
        let mut b = a.ust(32.0);
        if !self.gecmis.is_empty() && c.simge_dugme(b.sag(28.0).ortala(28.0, 28.0), simge::COP, "Geçmişi temizle").tik { self.silinen = std::mem::take(&mut self.gecmis); self.gecmis_kaydet() }
        c.yazi(b.ic2(8.0, 0.0), "Geçmiş", yz(12.0).kalin(500).renk(t.soluk));
        a.ust(4.0);
        if self.gecmis.is_empty() {
            let geri = !self.silinen.is_empty();
            if a.h > 110.0 { let m = a.ortala(a.w, 100.0); c.simge_kalin(kutu(m.mx() - 16.0, m.y, 32.0, 32.0), simge::GECMIS, t.yazi.alfa(0.35), 1.6) }
            let m = a.ortala(a.w, if a.h > 110.0 { 100.0 } else { 56.0 });
            let mut m = Kutu { y: if a.h > 110.0 { m.y + 42.0 } else { m.y }, ..m };
            c.yazi(m.ust(20.0), if geri { "Geçmiş temizlendi" } else { "Hesapların burada birikir" }, yz(13.0).orta().renk(t.soluk));
            if geri { m.ust(8.0); let d = m.ust(30.0).ortala(96.0, 30.0); if a.h > 80.0 && c.dugme(d, Some(simge::GERI_AL), "Geri al", false).tik { self.gecmis = std::mem::take(&mut self.silinen); self.gecmis_kaydet() } }
            return;
        }
        let n = self.gecmis.len();
        let boy = n as f32 * SERIT;
        if !yeni_ustte { a.alt(8.0); if boy > a.h { a.alt(a.h % SERIT); } } // yarım satır kalmasın
        let bosluk = if yeni_ustte { 0.0 } else { (a.h - boy).max(0.0) };
        if !std::mem::replace(&mut self.acildi, true) && !yeni_ustte { c.gi.kaydir_kur(kimlik("gecmis"), 1e6) }
        #[derive(Clone, Copy)] enum E { Sonuc, Ifade, Menu }
        let mut eylem = None;
        c.kaydir(kimlik("gecmis"), a, boy, |c, o| {
            for (s, r) in (0..n).map(|s| (s, kutu(a.x, a.y + bosluk + s as f32 * SERIT - o, a.w - 8.0, SERIT))) {
                if r.alt_y() < a.y + 1.0 || r.y > a.alt_y() - 1.0 { continue }
                let i = if yeni_ustte { s } else { n - 1 - s };
                let (ifade, sonuc) = &self.gecmis[i];
                let ys = yz(15.0).kalin(500).sona().esit().renk(t.yazi);
                let mut m = r.ic2(0.0, 1.0);
                let sk = m.sag((olc(sonuc, ys).0 + 18.0).min(r.w * 0.62));
                for (k, e, ad) in [(m, E::Ifade, format!("İfadeyi geri getir: {ifade}")), (sk, E::Sonuc, format!("Sonucu ekle: {sonuc}"))] {
                    let x = c.bolge_ayrinti(kimlik(("g", i, matches!(e, E::Sonuc))), k, Imlec::El, true, &ad, Rol::Dugme);
                    let g = c.gec(kimlik((x.kimlik, "g")), x.uzerinde);
                    c.dolgu(k, 8.0, t.uzeri.alfa(g));
                    bilesen::halka(c, &x, 8.0);
                    c.ipucu(&x, if matches!(e, E::Ifade) { "İfadeyi geri getir" } else { "Sonucu ifadeye ekle" });
                    if x.tik { eylem = Some((i, e)) } else if x.sag { eylem = Some((i, E::Menu)) }
                }
                c.yazi(m.ic2(8.0, 0.0), ifade, yz(13.0).renk(t.soluk));
                c.yazi(sk.ic2(8.0, 0.0), sonuc, ys);
            }
        });
        let Some((i, e)) = eylem else { return };
        let (ifade, sonuc) = self.gecmis[i].clone();
        let yalin = sonuc.replace('.', "").replace('-', "−");
        match e {
            E::Ifade => self.kur(c.gi, ifade),
            E::Sonuc => { if self.taze { self.kur(c.gi, String::new()) } let i = c.gi.metin_secimi(kutu_no()).0; let y = yazim::eklenecek(self.ifade.get(..i).unwrap_or(&self.ifade), &yalin); c.gi.metin_yazdir(kutu_no(), &y); c.gi.odakla(kutu_no()) }
            E::Menu => {
                let (p, s, f) = (c.p.clone(), sonuc, ifade.clone());
                birazdan(move || Menu::<Hesap>::yeni()
                    .oge("İfadeyi geri getir", simge::GERI_AL, "", move |v, p| { p.girdi(|g| v.kur(g, ifade)); })
                    .oge("Sonucu kopyala", simge::KOPYALA, "", move |v, _| v.kopyala(s))
                    .oge("İfadeyi kopyala", simge::KOPYALA, "", move |v, _| v.kopyala(f)).ayrac()
                    .oge("Satırı sil", simge::COP, "", move |v, _| if i < v.gecmis.len() { v.gecmis.remove(i); v.gecmis_kaydet() }).ac_farede(&p));
            }
        }
    }
    /// İfade satırı ve çizginin üstünde duran sonuç.
    fn sonuc_ciz(&mut self, c: &mut Ciz, k: Kutu) -> Option<Deger> {
        let t = t();
        let no = kutu_no();
        let mut a = k;
        // kutunun almadığı anlamlar: seçim yokken Ctrl+C sonucu kopyalar, sondayken Delete temizler
        let (b, s) = c.gi.metin_secimi(no);
        let kopya = b == s && c.gi.metin_bekleyen(no, VK_C, true);
        let temizle = b == s && s >= self.ifade.len() && c.gi.metin_bekleyen(no, VK_DELETE, false);
        let eski = self.ifade.clone();
        let y = yz(20.0).renk(t.yazi.alfa(0.86));
        if c.metin_kutusu(no, a.ust(34.0).ic2(2.0, 0.0), &mut self.ifade, "Örn. 12 km kaç mil", y).degisti { let z = c.zaman; self.yazi_an = z; self.yazildi(c.gi, &eski, z); c.surdur() }
        if temizle { self.kur(c.gi, String::new()) }
        let s = motor::coz(&self.ifade, &self.baglam);
        // yazılırken son geçerli hal soluk durur, sonuç yanıp sönmez; hata da ancak yazma durunca söylenir ("1÷0,5" yazılırken "1÷0" hata değildir)
        let bekle = 0.7 - (c.zaman - self.yazi_an);
        let erken = bekle > 0.0 && matches!(s, Err(Hata::Soz(_)));
        if erken { c.sonra((bekle * 1000.0) as u32 + 10) }
        let (d, opak) = match &s { Ok(d) => (Some(*d), 1.0), Err(Hata::Eksik) => (motor::coz(&motor::tamamla(&self.ifade), &self.baglam).ok(), 0.42), _ if erken => (self.son, 0.42), _ => (None, 0.42) };
        if !erken { self.son = d }
        if kopya && !erken { if let Some(d) = d { self.kopyala(d.yaz()) } }
        // sonuç ekran okuyucuya da söylenir
        if let (Err(Hata::Soz(m)), false) = (&s, erken) { c.bolge_ayrinti(kimlik("sonuc"), a, Imlec::Ok, false, &format!("Sonuç yok: {m}"), Rol::Bilgi); c.yazi(Kutu { h: a.h - 12.0, ..a }, m, yz(16.0).sona().altta().renk(t.uyari.karis(t.yazi, 0.35))); return None }
        let (sayi, ek) = match &d { None => ("0".to_string(), ""), Some(d) => { let y = d.yaz(); (d.b.map_or(y.clone(), |b| y.trim_end_matches(b.ad).trim_end().to_string()), d.b.map_or("", |b| b.ad)) } };
        c.bolge_ayrinti(kimlik("sonuc"), a, Imlec::Ok, false, format!("Sonuç: {sayi} {ek}").trim_end(), Rol::Bilgi);
        // taban çizgisi ufkun hemen üstünde: rakamlar çizgide durur, virgül kesilmez
        let buyuk = |f: f32| yz(f).baslik().kalin(300).sona().altta().esit();
        let ek_w = if ek.is_empty() { 0.0 } else { olc(ek, yz(20.0)).0 + 8.0 };
        let f = (48.0 * ((a.w - ek_w) / olc(&sayi, buyuk(48.0)).0).min(1.0)).max(13.0);
        let taban = a.alt_y() - 11.0;
        let r = t.yazi.alfa(opak);
        if !ek.is_empty() { c.yazi(kutu(a.x, a.y, a.w, taban + 20.0 * 0.265 - a.y), ek, yz(20.0).sona().altta().renk(t.soluk.alfa(opak))); }
        c.yazi(kutu(a.x, a.y - 8.0, a.w - ek_w, taban + f * 0.26 - a.y + 8.0), &sayi, buyuk(f).renk(r));
        d.filter(|_| !erken)
    }
    /// Çizginin hemen altı: birim, açı birimi, sonucun öbür birimlerdeki karşılığı, kopyala.
    fn arac_ciz(&mut self, c: &mut Ciz, k: Kutu, d: Option<Deger>) {
        let t = t();
        let mut a = k;
        let gecen = c.zaman - self.kopya.0;
        let kopyalandi = self.kopya.1 && gecen < 1.4;
        if gecen < 4.0 { c.sonra(((if kopyalandi { 1.4 } else { 4.0 } - gecen) * 1000.0) as u32 + 10) }
        if let Some(d) = d { let e = c.simge_dugme(a.sag(32.0).ortala(30.0, 30.0), if kopyalandi { simge::ONAY } else { simge::KOPYALA }, if kopyalandi { "Kopyalandı" } else { "Sonucu kopyala" }); if e.tik { self.kopyala(d.yaz()) } }
        if !self.kopya.1 && gecen < 4.0 { let m = "Kopyalanamadı, pano meşgul"; let y = yz(13.0).kalin(500).renk(t.uyari); let b = a.sag(olc(m, y).0 + 12.0); c.bolge_ayrinti(kimlik("kopya-hata"), b, Imlec::Ok, false, m, Rol::Bilgi); c.yazi(b, m, y); a.sag(8.0); }
        fn yazili(c: &mut Ciz, a: &mut Kutu, id: u64, m: &str, ad: &str, r: Renk) -> Option<Etki> {
            let y = yz(13.0).kalin(500).renk(r);
            let ok = id == kimlik("birim");
            let w = olc(m, y).0 + if ok { 36.0 } else { 20.0 };
            if w > a.w { return None }
            let b = a.sol(w).ortala(w, 28.0);
            let e = c.bolge_ayrinti(id, b, Imlec::El, true, ad, Rol::Dugme);
            let g = c.gec(kimlik((id, "g")), e.uzerinde);
            c.dolgu(b, 8.0, tema::t().uzeri.alfa(g));
            c.yazi(b.kay(10.0, 0.0), m, y);
            if ok { c.simge(kutu(b.sag_x() - 22.0, b.my() - 6.0, 13.0, 13.0), simge::ALT, r.alfa(0.7)) }
            bilesen::halka(c, &e, 8.0);
            a.sol(2.0);
            Some(e)
        }
        if let Some(e) = yazili(c, &mut a, kimlik("birim"), "Birim", "Birim seç", t.yazi) { if e.tik { let (p, k) = (c.p.clone(), e.kutu); birazdan(move || birim_menusu().ac_altinda(&p, k)) } }
        if self.bilim || motor::aci_var(&self.ifade) {
            let m = if self.baglam.radyan { "Radyan" } else { "Derece" };
            if let Some(e) = yazili(c, &mut a, kimlik("aci"), m, &format!("Açı birimi: {m}"), t.soluk) { c.ipucu(&e, "Açı birimini değiştir"); if e.tik { self.baglam.radyan ^= true; self.ayar_yaz() } }
        }
        let Some(Deger { d, b: Some(b) }) = d else { return };
        if a.w > 40.0 { a.sol(6.0); c.ayrac_d(a.x - 5.0, a.my() - 8.0, 16.0, t.cizgi) }
        for (d, x) in birim::oneriler(d, b).into_iter().take(4) {
            let y = Deger { d, b: Some(x) }.yaz();
            let Some(e) = yazili(c, &mut a, kimlik(("cevir", x.ad)), &y, &format!("Çevir: {y}"), t.soluk) else { break };
            if e.tik { let s = yazim::birim_ekle(&self.ifade, x.ad); self.kur(c.gi, s) }
        }
    }
    fn tuslar_ciz(&mut self, c: &mut Ciz, l: &[Tus], sutun: usize, k: Kutu, boy: f32, ana: bool) {
        let t = t();
        let z = c.zaman;
        for (i, (m, ad, is)) in l.iter().enumerate() {
            let s = c.px_kutu(Kutu { h: boy, y: k.y + (i / sutun) as f32 * (boy + 6.0), ..k }.sutun(i % sutun, sutun, 6.0));
            let e = c.bolge_ayrinti(kimlik(("t", ad)), s, Imlec::El, true, ad, Rol::Dugme);
            let g = c.gec(kimlik((e.kimlik, "g")), e.uzerinde);
            let (esit, rakam) = (matches!(is, Esittir), ana && (m.is_empty() || m.starts_with(|c: char| c.is_ascii_digit() || c == ',')));
            let r = if ana { 12.0 } else { 8.0 };
            // rakamlar levha, işleçler çıplak: gözün aradığı alan kendini belli eder
            if esit { c.dolgu(s, r, t.vurgu.karis(Renk::BEYAZ, 0.14 * g)) } else if rakam { c.dolgu(s, r, t.kart.karis(t.secili, g)) } else { c.dolgu(s, r, t.uzeri.alfa(g)) }
            if e.basili { c.dolgu(s, r, if esit { Renk::SIYAH.alfa(0.14) } else { t.uzeri }) }
            let yr = if esit { Tema::VURGU_YAZI } else if matches!(is, Temizle) { t.uyari } else if rakam || ana { t.yazi } else { t.soluk };
            if m.is_empty() { c.simge(s.ortala(20.0, 20.0), simge::SILGI, t.yazi.alfa(0.86)) }
            else if rakam { c.yazi(s, m, yz(22.0).baslik().orta().esit().renk(yr)); }
            else { c.yazi(s, m, yz(if !ana { 14.0 } else if matches!(is, Temizle) { 18.0 } else { 24.0 }).kalin(if ana && !esit { 400 } else { 500 }).orta().renk(yr)); }
            bilesen::halka(c, &e, r);
            if !ana && self.bilim { c.ipucu(&e, ad) }
            if e.tik { self.bas(c.gi, *is, z); if !e.halka { c.gi.odakla(kutu_no()) } c.surdur() }
        }
    }
}

fn birim_menusu() -> Menu<Hesap> {
    let mut turler: Vec<&str> = Vec::new();
    for b in birim::BIRIMLER { if !turler.contains(&b.tur) { turler.push(b.tur) } }
    turler.into_iter().fold(Menu::yeni(), |m, tur| m.alt(tur, menu::Isaret::Yok, birim::BIRIMLER.iter().filter(|b| b.tur == tur).fold(Menu::yeni(), |a, b| a.oge(b.ad, menu::Isaret::Yok, b.uzun_ad(), |v, p| { p.girdi(|g| { let s = yazim::birim_ekle(&v.ifade, b.ad); v.kur(g, s) }); }))))
}

impl Gorunum for Hesap {
    fn ciz(&mut self, c: &mut Ciz) {
        let (t, gk) = (t(), gok::simdi());
        let mut a = c.alan;
        #[cfg(test)] { self.kare += 1; }
        c.dolgu(a, 0.0, t.panel);
        if c.gi.odak() == 0 { c.gi.odakla(kutu_no()) }
        // başlık
        let mut b = c.baslik_cubugu(a.ust(40.0), true);
        for (s, ad, acik) in [(simge::GECMIS, "Geçmiş şeridi", self.serit), (SINUS, "Bilimsel tuşlar", self.bilim)] {
            let e = c.simge_dugme_ayrinti(kimlik(("ust", ad)), b.sag(32.0).ortala(28.0, 28.0), s, ad, acik, true);
            b.sag(2.0);
            if e.tik { if ad == "Bilimsel tuşlar" { self.bilim ^= true } else { self.serit ^= true } self.ayar_yaz(); if !e.halka { c.gi.odakla(kutu_no()) } }
        }
        b.sol(20.0);
        c.yazi(b, "Hesap makinesi", yz(13.0).kalin(500).renk(t.yazi.alfa(if c.onde() { 0.74 } else { 0.45 })));
        // geniş pencerede geçmiş sağda ayrı sütun, dar pencerede çizginin üstünde
        let genis = self.serit && a.w >= 640.0;
        if genis {
            let w = a.w - (a.w * 0.58).clamp(380.0, 560.0);
            let k = a.sag(w);
            c.dolgu(k, 0.0, zemin_alti(&t));
            let mut g = Kutu { w: k.w.min(680.0), ..k }.ic2(12.0, 0.0);
            g.alt(8.0);
            self.gecmis_ciz(c, g, true);
        }
        let satir = 2.0 * (self.bilim as u8 as f32) + 1.0;
        let sabit = 34.0 + 72.0 + 40.0 + 14.0; // ifade, sonuç, araçlar, alt boşluk
        // kısa pencerede küçük tuşlar da büyüklerle birlikte kısalır
        let ks = ((a.h - sabit) / (satir + 5.0)).clamp(28.0, 40.0);
        let sabit = sabit + satir * ks;
        let bos = a.h - sabit;
        // şerit en az iki satır gösteremiyorsa yerini tuşlara bırakır
        let serit = self.serit && !genis && bos >= 5.0 * 40.0 + 100.0;
        let tus = if serit { ((bos - 150.0) / 5.0).clamp(40.0, 58.0) } else { (bos / 5.0).min(78.0) } - 6.0;
        let mut alt = a.alt(40.0 + satir * ks + 5.0 * (tus + 6.0) + 8.0);
        let cizgi = c.px(alt.y);
        c.dolgu(alt, 0.0, zemin_alti(&t));
        let mut sonuc = a.alt(34.0 + 72.0).ic2(20.0, 0.0);
        sonuc.h = cizgi - sonuc.y;
        if serit { let k = a.ic2(12.0, 0.0); self.gecmis_ciz(c, k, false) }
        // ışık: güneşin o andaki yerinde çizginin üstünde; eşittirde bir kez baştan sona geçer
        let ge = if c.gi.sakin { 1.0 } else { ((c.zaman - self.esit_an) / 0.55).clamp(0.0, 1.0) as f32 };
        if ge < 1.0 { c.surdur() }
        let (x0, x1) = (alt.x, alt.sag_x());
        let hedef = x0 + 20.0 + (x1 - x0 - 40.0) * gk.yol;
        let e = 1.0 - (1.0 - ge).powi(3);
        let m = n(x0 + (hedef - x0) * e, cizgi);
        c.isik(kutu(x0, cizgi - 90.0, x1 - x0, 90.0), 0.0, m, 220.0, 90.0, &[(0.0, gk.isik.alfa(0.13)), (0.45, gk.isik.alfa(0.04)), (1.0, gk.isik.alfa(0.0))]);
        let y = Yol::kur(|k| { k.git(x0, cizgi); k.cizgi(x1, cizgi) });
        isikli_cizgi(c, &y, m, &gk);
        let yr = 22.0 + 50.0 * gk.tirmanis;
        isik_huzmesi(c, n((m.x - yr).max(x0), cizgi), n((m.x + yr).min(x1), cizgi), m, yr, &gk);
        c.sonra(60_000);
        let d = self.sonuc_ciz(c, sonuc);
        alt.ust(6.0);
        let k = alt.ust(34.0);
        self.arac_ciz(c, k.ic2(10.0, 0.0), d);
        let mut alt = alt.ic2(12.0, 0.0);
        if self.bilim { let k = alt.ust(2.0 * ks); self.tuslar_ciz(c, &BILIM, 6, k, ks - 6.0, false) }
        let k = alt.ust(ks); self.tuslar_ciz(c, &YARDIMCI, 6, k, ks - 6.0, false);
        self.tuslar_ciz(c, &ANA, 4, alt, tus, true);
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Tus { tus, ctrl: false, alt: false, .. } => {
                let yazida = p.girdi(|g| { let o = g.odak(); o == 0 || o == kutu_no() }).unwrap_or(true);
                match VIRTUAL_KEY(*tus) {
                    VK_RETURN if yazida => { p.girdi(|g| self.esittir(g, zaman())); true }
                    VK_ESCAPE => { if self.ifade.is_empty() { self.kapanis(p) } else { p.girdi(|g| self.kur(g, String::new())); } true }
                    VK_DELETE if !yazida => { p.girdi(|g| self.kur(g, String::new())); true }
                    VK_BACK if !yazida => { p.girdi(|g| g.metin_tusla(kutu_no(), VK_BACK)); true }
                    k @ (VK_UP | VK_DOWN) if yazida => {
                        let i = match (self.gez, k == VK_UP) { (None, true) => Some(0), (Some(i), true) => Some((i + 1).min(self.gecmis.len().max(1) - 1)), (Some(i), false) => i.checked_sub(1), (None, false) => return true };
                        let s = i.and_then(|i| self.gecmis.get(i)).map(|x| x.0.clone()).unwrap_or_default();
                        p.girdi(|g| self.kur(g, s)); self.gez = i; true
                    }
                    _ => false,
                }
            }
            // odak bir tuştayken yazılan da ifadeye gider
            Olay::Yazi(k) if *k != ' ' => { p.girdi(|g| { g.odakla(kutu_no()); g.metin_yazdir(kutu_no(), &k.to_string()) }); true }
            Olay::Kapat => { self.kapanis(p); true }
            // Windows kapanıyor: süreç birazdan öldürülür, yazma beklenir
            Olay::Sistem(SistemOlay::Kapaniyor) => { self.yer_al(p); self.ayar_yaz(); gecmis_yaz_esz(); ayar_yaz_esz(); true }
            _ => false,
        }
    }
}
/// Pencere hemen kaybolur, süreç döngüden çıkınca biter.
fn kapat(p: &Pencere) { if sinamada() { p.kapat() } else { let p = p.clone(); birazdan(move || { p.gizle(); dongu::cik() }) } }

/// `--hesap`
pub fn calistir() -> ! {
    // öbür kopya daha açılıyor olabilir (yavaş disk, dolu işlemci): kilidi vardır, yanıtı yoktur. Birkaç kez sorulur; o arada kapanırsa kilit bize geçer
    for _ in 0..8 { if tek::ilk_mi("hesap") { break } if tek::gonder_esz("hesap", &["goster".into()]) { dongu::bitir(0) } }
    // pencereden önce: açılırken gelen ikinci başlatma da bizi bulsun
    tek::dinle("hesap", |_| if let Some(p) = bul_tur::<Hesap>() { p.one_getir() });
    dongu::baslat();
    ayarlar::yukle();
    let v = Hesap::yeni(oku_gecmis(&ayar::oku(GECMIS).unwrap_or_default()), &ayar::oku(AYAR).unwrap_or_default());
    // hatırlanan yer artık bir ekranda değilse (ekran çıkarılmış) ortada açılır
    let yer = v.yer.filter(|y| unsafe { !MonitorFromPoint(POINT { x: y[0] + 60, y: y[1] + 20 }, MONITOR_DEFAULTTONULL).is_invalid() });
    let a = Ayar { en_az: (320.0, 440.0), yer: yer.map(|y| (y[0], y[1])), ..Ayar::yeni(Tur::Normal, "Hesap makinesi", yer.map_or(392.0, |y| y[2] as f32), yer.map_or(680.0, |y| y[3] as f32)) };
    let Ok(p) = Pencere::ac(a, v) else { ayar::kaydet_satir("hata.txt", "hesap penceresi açılamadı"); dongu::bitir(1) };
    baslik::sigdir(&p);
    p.goster();
    p.one_getir();
    sistem_dinle(|o| match o { SistemOlay::BizimAyar => ayarlar::yenile(), SistemOlay::Saat => ayarlar::uygula(), _ => {} });
    is(|| pano::calistir(|| {})); // pano iş parçacığı ilk kopyalamada arayüzde kurulmasın
    dongu::calistir();
    ayar_yaz_esz();
    gecmis_yaz_esz();
    dongu::bitir(0)
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::{bar::gorunum::sinama::saatte, cekirdek::sahne::*};
    use std::path::Path;
    fn ac(v: Hesap, w: f32, h: f32) -> Sahne { let s = Sahne::yeni(v, w, h); s.p.girdi(|g| g.odakla(0)); s.durul(); s }
    fn ornek() -> Vec<(String, String)> { oku_gecmis("1250×18%\t225\n√144+2^5\t44\n(36+48)÷7\t12\n2×π\t6,28318530718\n5 km + 300 m\t5,3 km\n1000000÷3\t333.333,333333333333\n") }
    fn al(s: &Sahne) -> String { s.p.ile::<Hesap, _>(|v, _| v.ifade.clone()).unwrap() }
    fn sil(s: &Sahne) { s.t(VK_ESCAPE); assert_eq!(al(s), "") }
    #[test] fn tuslarla() {
        sinama_baslat();
        let s = ac(Hesap::yeni(Vec::new(), ""), 392.0, 860.0);
        for t in ["2", "Artı", "3", "Çarpı", "4"] { s.tikla(t) } assert_eq!(al(&s), "2+3×4");
        s.tikla("Eşittir"); assert_eq!(al(&s), "14"); assert!(s.var("Sonucu ekle: 14"));
        s.tikla("Eksi"); s.tikla("4"); assert_eq!(al(&s), "14−4"); s.tikla("Eşittir");
        s.tikla("7"); assert_eq!(al(&s), "7", "eşittirden sonra rakam yeni ifade");
        s.tikla("Pi"); assert_eq!(al(&s), "7×π"); s.tikla("Son karakteri sil"); s.tikla("Son karakteri sil"); assert_eq!(al(&s), "7");
        s.tikla("İşareti değiştir"); assert_eq!(al(&s), "−7"); s.tikla("İşareti değiştir"); assert_eq!(al(&s), "7");
        s.tikla("Karesi"); assert_eq!(al(&s), "7^2"); s.tikla("Eşittir"); assert_eq!(al(&s), "49"); s.tikla("Temizle"); assert_eq!(al(&s), "");
        s.tikla("Ayraç aç"); s.tikla("2"); s.tikla("Artı"); s.tikla("3"); s.tikla("Eşittir"); assert_eq!(al(&s), "5", "açık ayraç kapanır");
        // geçmiş: sonucu ekle, ifadeyi geri getir, temizle, geri al
        s.tikla("Temizle"); s.tikla("1"); s.tikla("Artı"); s.tikla("Sonucu ekle: 49"); assert_eq!(al(&s), "1+49");
        s.tikla("İfadeyi geri getir: 2+3×4"); assert_eq!(al(&s), "2+3×4");
        s.tikla("Geçmişi temizle"); assert!(!s.var("Sonucu ekle")); s.tikla("Geri al"); assert!(s.var("Sonucu ekle: 14"));
        s.sag_tikla("Sonucu ekle: 14"); let m = sahne_bul::<menu::MenuGorunum>().unwrap(); m.tikla("Satırı sil"); s.durul(); assert!(!s.var("Sonucu ekle: 14"));
        s.p.kapat(); s.durul();
    }
    #[test] fn klavyeyle() {
        sinama_baslat();
        let s = ac(Hesap::yeni(ornek(), ""), 392.0, 680.0);
        s.yaz("0.1+0.2"); assert_eq!(al(&s), "0,1+0,2"); s.t(VK_RETURN); assert_eq!(al(&s), "0,3");
        s.yaz("*p"); assert_eq!(al(&s), "0,3×π"); sil(&s);
        s.yaz("6/4="); assert_eq!(al(&s), "1,5"); s.yaz("5"); assert_eq!(al(&s), "5"); sil(&s);
        s.yaz("1234567,5"); s.tus(VK_C, true, false, false); assert_eq!(pano::yazi_al().unwrap(), "1.234.567,5"); sil(&s);
        s.tus(VK_V, true, false, false); assert_eq!(al(&s), "1234567,5", "kendi kopyamız geri yapışır"); s.t(VK_DELETE); assert_eq!(al(&s), "", "sonda Delete temizler");
        s.yaz("23"); s.t(VK_LEFT); s.yaz("+"); assert_eq!(al(&s), "2+3", "imleç ortada"); s.t(VK_DELETE); assert_eq!(al(&s), "2+");
        s.t(VK_RETURN); assert_eq!(al(&s), "2+", "eksik ifadede eşittir bir şey yapmaz"); sil(&s);
        s.t(VK_UP); assert_eq!(al(&s), "6÷4"); s.t(VK_UP); s.t(VK_UP); assert_eq!(al(&s), "1250×18%"); s.t(VK_DOWN); s.t(VK_DOWN); s.t(VK_DOWN); assert_eq!(al(&s), "");
        s.yaz("12 km"); assert!(s.var("Çevir: 7,456454 mil")); s.tikla("Çevir: 7,456454 mil"); assert_eq!(al(&s), "12 km kaç mil"); sil(&s);
        s.yaz("1/3"); s.t(VK_RETURN); s.yaz("*3"); s.t(VK_RETURN); assert_eq!(al(&s), "0,999999999999"); sil(&s); s.yaz("1/3="); s.yaz("yanıt*3="); assert_eq!(al(&s), "1", "yanıt tam duyarlık taşır");
        // sekmeyle tuşa gidip Enter: tuş basılır; yazı yine ifadeye gider
        sil(&s); s.t(VK_TAB); s.t(VK_TAB); s.yaz("8"); assert_eq!(al(&s), "8");
        s.t(VK_ESCAPE); s.t(VK_ESCAPE); s.durul(); assert!(!s.p.acik(), "boşken Esc kapatır");
    }
    #[test] fn birim_ve_bilim() {
        sinama_baslat();
        let s = ac(Hesap::yeni(ornek(), "bilim=1\r\ngecmis=1"), 392.0, 680.0);
        s.tikla("Sinüs"); s.yaz("30"); assert_eq!(al(&s), "sin(30"); s.tikla("Eşittir"); assert_eq!(al(&s), "0,5"); s.tikla("Açı birimi: Derece"); assert!(s.var("Açı birimi: Radyan")); sil(&s);
        s.yaz("12"); s.tikla("Birim seç"); let m = sahne_bul::<menu::MenuGorunum>().unwrap(); m.kaydet(Path::new("target/hesap-birim-menu.png"), Some((Renk::h(0x33384A), Renk::h(0x33384A)))); m.tikla("Uzunluk");
        let alt = pencereler().into_iter().map(Sahne::al).find(|m| m.adlar().iter().any(|a| a == "km")).unwrap(); alt.kaydet(Path::new("target/hesap-birim-alt.png"), Some((Renk::h(0x33384A), Renk::h(0x33384A)))); alt.tikla("km"); s.durul(); assert_eq!(al(&s), "12 km");
        s.tikla("Bilimsel tuşlar"); assert!(!s.var("Sinüs"));
        s.tikla("Geçmiş şeridi"); assert!(!s.var("Sonucu ekle"));
        s.p.kapat(); s.durul();
    }
    #[test] fn gecmis_dosyasi() {
        assert_eq!(oku_gecmis("a\tb\nbozuk\nx\ty\tz\n\t\n1+1\t2\r\n"), [("a".to_string(), "b".to_string()), (String::new(), String::new()), ("1+1".into(), "2".into())]);
        sinama_baslat();
        let mut v = Hesap::yeni((0..60).map(|i| (format!("{i}+0"), i.to_string())).collect(), ""); v.gecmis.truncate(49); v.gecmis_kaydet(); gecmis_yaz_esz();
        assert_eq!(oku_gecmis(&ayar::oku(GECMIS).unwrap()).len(), 49);
        // başka bir sürümün ya da elle bozulmuş dosyanın sınırı yoktur: 5.000 satır da, 1 MB'lık satır da arayüzü yormaz
        let buyuk: String = (0..5000).map(|i| format!("{i}+1\t{}\r\n", i + 1)).collect();
        assert_eq!(oku_gecmis(&buyuk).len(), EN_COK); assert_eq!(oku_gecmis(&format!("{}\t1\n2+2\t4\n", "9".repeat(1 << 20))), [("2+2".to_string(), "4".to_string())]);
    }
    /// Her durumda canlandırma biter; girdi yokken tek kare bile çizilmez (imleç zamanlayıcısı dışında).
    #[test] fn durulur_ve_bosta_cizmez() {
        sinama_baslat();
        let kare = |s: &Sahne| s.p.ile::<Hesap, _>(|v, _| v.kare).unwrap();
        let bak = |s: &Sahne, ne: &str| {
            let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.0), "{ne}: durulmuyor ({d:?})");
            s.durul(); let n = kare(s);
            for _ in 0..60 { dongu::zaman_ileri(1000.0 / 60.0); dongu::pompala(1) }
            assert_eq!(kare(s), n, "{ne}: boştayken çiziyor");
        };
        for (w, h, ayar) in [(392.0, 680.0, ""), (392.0, 680.0, "bilim=1"), (860.0, 620.0, "bilim=1"), (320.0, 440.0, "gecmis=0")] {
            let s = ac(Hesap::yeni(ornek(), ayar), w, h);
            bak(&s, "boş");
            s.yaz("12+3"); bak(&s, "yazınca");
            s.t(VK_RETURN); bak(&s, "sonuç");
            s.yaz("÷0"); bak(&s, "hata bekliyor"); s.zaman_ileri(900.0); assert!(s.var("Sıfıra bölünmez")); bak(&s, "hata");
            sil(&s); s.yaz("12 km"); bak(&s, "birim");
            let k = s.bul("8").unwrap(); s.fare(k.mx(), k.my()); bak(&s, "üzerinde");
            s.tikla("Birim seç"); let m = sahne_bul::<menu::MenuGorunum>().unwrap(); assert!(m.durulma().is_some_and(|d| d < 1.0), "birim menüsü"); m.t(VK_ESCAPE); s.durul();
            s.tikla("Geçmiş şeridi"); bak(&s, "şerit değişince"); s.tikla("Bilimsel tuşlar"); bak(&s, "bilim değişince");
            s.p.kapat(); s.durul();
        }
    }
    /// "1÷0,5" yazılırken "1÷0" hata diye parlamaz: son geçerli sonuç soluk durur, hata yazma durunca söylenir.
    #[test] fn hata_yazarken_parlamaz() {
        sinama_baslat();
        let s = ac(Hesap::yeni(Vec::new(), ""), 392.0, 680.0);
        s.yaz("1"); assert!(s.var("Sonuç: 1")); s.yaz("÷"); assert!(s.var("Sonuç: 1"), "yarım ifade");
        s.yaz("0"); assert!(s.var("Sonuç: 1") && !s.var("Sıfıra bölünmez"), "{:?}", s.adlar());
        s.yaz(",5"); assert!(s.var("Sonuç: 2")); s.t(VK_BACK); s.t(VK_BACK);
        s.zaman_ileri(900.0); assert!(s.var("Sonuç yok: Sıfıra bölünmez") && !s.var("Sonuç: 1"));
        // Enter beklemeden söyler; hata varken Ctrl+C eski sonucu kopyalamaz
        sil(&s); s.yaz("7"); s.tus(VK_C, true, false, false); s.yaz("÷0"); s.tus(VK_C, true, false, false); assert_eq!(pano::yazi_al().unwrap(), "7");
        s.t(VK_RETURN); assert!(s.var("Sıfıra bölünmez"), "Enter hatayı hemen gösterir");
        sil(&s); s.yaz("5 km + 3"); assert!(!s.var("toplanmaz")); s.yaz(" m"); assert!(s.var("Sonuç: 5,003 km"));
        s.p.kapat(); s.durul();
    }
    /// Yanlışlıkla yapıştırılan dev metin hesap makinesini de başlatıcıyı da dondurmaz (düzeltme uzun rakam dizisinde kareyle büyüyordu).
    #[test] fn dev_yapistirma() {
        sinama_baslat();
        let s = ac(Hesap::yeni(Vec::new(), ""), 392.0, 680.0);
        for m in ["1".repeat(400_000), "1,".repeat(200_000), "ş1".repeat(150_000)] {
            pano::yazi_koy(&m);
            let b = std::time::Instant::now(); s.tus(VK_V, true, false, false); assert!(b.elapsed().as_secs() < 5, "yapıştırma {:?}", b.elapsed());
            assert!(al(&s).len() < 4096, "{}", al(&s).len()); s.zaman_ileri(900.0); assert!(s.var("İfade çok uzun")); sil(&s);
            let b = std::time::Instant::now(); assert_eq!(motor::hesapla(&m), None); assert!(b.elapsed().as_millis() < 500, "başlatıcı {:?}", b.elapsed());
        }
        s.p.kapat(); s.durul();
    }
    /// En küçük pencerede de bilimsel ve ana tuşlar tıklanacak boydadır.
    #[test] fn kucuk_pencerede_tuslar() {
        sinama_baslat();
        for (w, h) in [(320.0, 440.0), (392.0, 480.0), (392.0, 680.0)] {
            let s = ac(Hesap::yeni(Vec::new(), "bilim=1"), w, h);
            for l in [&BILIM[..], &YARDIMCI[..], &ANA[..]] { for (_, ad, _) in l { let k = s.bul(ad).unwrap(); assert!(k.h >= 22.0 && k.alt_y() <= h, "{w}x{h} {ad}: {k:?}") } }
            s.p.kapat(); s.durul();
        }
    }
    #[test] fn kopyalanamadi_denir() {
        sinama_baslat();
        let s = ac(Hesap::yeni(ornek(), ""), 320.0, 560.0);
        s.yaz("12 km"); s.tikla("Sonucu kopyala"); assert!(s.var("Kopyalandı")); s.zaman_ileri(1500.0); assert!(!s.var("Kopyalandı"));
        s.p.ile::<Hesap, _>(|v, p| v.kopyalandi(false, p)); s.durul(); assert!(s.var("Kopyalanamadı, pano meşgul") && !s.var("Kopyalandı")); s.kaydet(Path::new("target/hesap-kopya-hata.png"), None);
        assert!(s.durulma().is_some_and(|d| d < 1.0)); s.zaman_ileri(4100.0); assert!(!s.var("pano meşgul"));
        s.p.kapat(); s.durul();
    }
    /// Geçmişteki sonuç imlecin yerine girer: çarpı, ifadenin sonuna değil imlecin soluna bakılarak konur.
    #[test] fn gecmisten_ortaya() {
        sinama_baslat();
        let s = ac(Hesap::yeni(ornek(), ""), 392.0, 680.0);
        s.yaz("2+(3)"); s.t(VK_LEFT); s.t(VK_LEFT); s.t(VK_LEFT); s.tikla("Sonucu ekle: 44"); assert_eq!(al(&s), "2+44(3)"); sil(&s);
        s.yaz("(3)+2"); s.t(VK_LEFT); s.t(VK_LEFT); s.tikla("Sonucu ekle: 44"); assert_eq!(al(&s), "(3)×44+2");
        s.p.kapat(); s.durul();
    }
    #[test] fn yer_hatirlanir() {
        sinama_baslat();
        let v = Hesap::yeni(Vec::new(), "bilim=1\r\nyer=-1200,80,500,700\r\n"); assert_eq!(v.yer, Some([-1200, 80, 500, 700])); assert!(v.bilim);
        for bozuk in ["yer=1,2,3", "yer=a,b,c,d", "yer=2147483647,0,400,600", "yer=-2147483648,0,400,600", "yer="] { assert_eq!(Hesap::yeni(Vec::new(), bozuk).yer, None, "{bozuk}") }
        assert_eq!(Hesap::yeni(Vec::new(), "yer=10,20,5,999999").yer, Some([10, 20, 320, 4000]), "boyut sınırlanır");
        let s = ac(v, 500.0, 700.0);
        *kilit(&AYAR_SON) = None;
        s.t(VK_ESCAPE); s.durul(); assert!(!s.p.acik());
        assert_eq!(kilit(&AYAR_SON).take().as_deref(), Some("bilim=1\r\ngecmis=1\r\nradyan=0\r\nyer=0,0,500,700\r\n"), "kapanırken yer ve boyut yazılır");
    }
    #[test] fn goruntuler() {
        sinama_baslat();
        for (ad, saat, duvar, w, h, ayar, bos, ifade) in [
            ("dolu", 17.2, 0x5B3A6E, 392.0, 680.0, "", false, "128×12+64"), ("bos", 13.0, 0x78A9D8, 392.0, 680.0, "", true, ""), ("birim", 9.2, 0xE8A58C, 392.0, 680.0, "", false, "12 km"),
            ("bilim", 23.5, 0x0C1230, 392.0, 680.0, "bilim=1", false, "sin(30)×2^10"), ("genis", 11.0, 0x2F5D43, 860.0, 620.0, "bilim=1", false, "99,99^2"), ("dar", 16.4, 0x808080, 320.0, 440.0, "", false, "1÷0"),
            ("en-dar", 16.4, 0x808080, 320.0, 440.0, "bilim=1", false, "sin(30)+5 km"), ("bilim-kisa", 9.0, 0x2F5D43, 392.0, 560.0, "bilim=1", false, "128×12"), ("buyuk", 20.0, 0x1565C0, 392.0, 680.0, "gecmis=0", false, "10^28+0,123456789"), ("yarim", 7.0, 0xB71C1C, 392.0, 560.0, "", false, "(1250+80)×"),
        ] {
            saatte(saat, duvar);
            let s = ac(Hesap::yeni(if bos { Vec::new() } else { ornek() }, ayar), w, h);
            s.yaz(ifade); s.zaman_ileri(900.0);
            if ad == "dolu" { let k = s.bul("8").unwrap(); s.fare(k.mx(), k.my()) }
            s.kaydet(Path::new(&format!("target/hesap-{ad}.png")), None);
            s.p.kapat(); s.durul();
        }
        gok::ani_sabitle(None);
    }
    #[test] fn olay_firtinasi() {
        sinama_baslat();
        for t in 1..=6 { let s = ac(Hesap::yeni(ornek(), ""), 392.0, 860.0); firtina_ile(t, 500, |ad, o| t % 2 == 0 || ad != "Kapat" && !matches!(o, Olay::Tus { tus: 27, .. })); for p in pencereler() { p.kapat() } s.durul(); }
    }
}
