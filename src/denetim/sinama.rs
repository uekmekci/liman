//! Sahte aygıtlarla arayüz sınamaları: gerçek ağ, ses, parlaklık ya da radyoya dokunulmaz; istekler listede birikir.
use super::{durum::*, gorunum::*, sayfa::Liste, yan::{self, Yan}};
use crate::{ayarlar, bar::{gorunum::sinama::saatte, panel::{self, Panel, sinama::bar_kur}}, cekirdek::{menu::MenuGorunum, sahne::*, *}, gok, kabuk::{self, Komut}, sistem::medya::MedyaDurum};
use std::{cell::RefCell, path::Path, rc::Rc};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn resim(n: u32, f: impl Fn(f32, f32) -> Renk) -> Resim { let mut v = Vec::with_capacity((n * n * 4) as usize); for y in 0..n { for x in 0..n { let r = f(x as f32 / n as f32, y as f32 / n as f32); v.extend([r.b, r.g, r.r, 1.0].map(|k| (k * 255.0) as u8)) } } Resim::yeni(n, n, v) }
fn kapak() -> Resim { resim(96, |x, y| { let d = ((x - 0.62).powi(2) + (y - 0.42).powi(2)).sqrt(); if d < 0.2 { Renk::h(0xF7C59F) } else { Renk::h(0x26375E).karis(Renk::h(0xC8553D), (y * 1.1 - 0.15 + 0.08 * (x * 9.0).sin()).clamp(0.0, 1.0)) } }) }
fn ag(ad: &str, profil: bool, sinyal: u8, guvenlik: Guvenlik, bagli: bool) -> AgOge { AgOge { ad: ad.into(), profil: profil.then(|| ad.into()), sinyal, guvenlik, bagli } }
fn cihaz(id: &str, ad: &str, tur: CihazTuru, bagli: bool, pil: Option<u8>, baglanir: bool) -> Cihaz { Cihaz { id: id.into(), ad: ad.into(), tur, bagli, pil, baglanir } }
fn uyg(ad: &str, r: u32, duzey: f32, sessiz: bool) -> UygSes { UygSes { id: ad.into(), ad: ad.into(), yol: String::new(), simge: Some(resim(32, move |x, y| Renk::h(r).karis(Renk::BEYAZ, 0.25 * (1.0 - (x + y) / 2.0)))), duzey, sessiz } }
fn dolu() -> Durum {
    let cikis = |id: &str, ad: &str, aygit: &str, tur, secili| Cikis { id: id.into(), ad: ad.into(), aygit: aygit.into(), tur, secili };
    Durum {
        ses: Ses { var: Some(true), duzey: 0.42, sessiz: false, cikislar: vec![cikis("h", "Hoparlör", "Realtek Audio", CikisTuru::Hoparlor, true), cikis("k", "Kulaklık", "WH-1000XM4", CikisTuru::Bluetooth, false), cikis("m", "DELL U2720Q", "Intel Display Audio", CikisTuru::Ekran, false)], uygulamalar: vec![uyg("Spotify", 0x1DB954, 0.8, false), uyg("Chrome", 0x4285F4, 0.55, false), uyg("Sistem sesleri", 0x8A93A6, 0.3, true)] },
        ag: Ag { radyo: Radyo::Acik, bagli: Some("Bahçe Katı".into()), sinyal: 82, internet: true, liste: vec![ag("Bahçe Katı", true, 82, Guvenlik::Parola, true), ag("Komşu 5G", false, 74, Guvenlik::Parola, false), ag("Ofis", true, 55, Guvenlik::Parola, false), ag("Kafe Misafir", false, 48, Guvenlik::Acik, false), ag("Üniversite Kampüs Ağı – Merkez Kütüphane", false, 31, Guvenlik::Kurumsal, false), ag("TurkTelekom_T8F2", false, 22, Guvenlik::Parola, false)], ..Default::default() },
        mavi: Mavi { radyo: Radyo::Acik, liste: Some(vec![cihaz("1", "WH-1000XM4", CihazTuru::Kulaklik, true, Some(80), true), cihaz("2", "MX Master 3", CihazTuru::Fare, true, Some(55), false), cihaz("3", "Mutfak hoparlörü", CihazTuru::Hoparlor, false, Some(20), true), cihaz("4", "Ayşe'nin telefonu", CihazTuru::Telefon, false, None, false)]), ..Default::default() },
        parlaklik: Parlaklik { ic: Some(0.7), dis: vec![DisEkran { id: "d1".into(), ad: "DELL U2720Q".into(), hal: DisHal::Hazir, deger: 0.35 }] },
        pil: Some(Pil { yuzde: 62, fiste: false, sarj: false, kalan: Some(200) }), guc: Some(GucModu::Dengeli), gece: Some(false),
        medya: Some(MedyaDurum { baslik: "Kıyıda akşam".into(), sanatci: "Örnek Topluluk".into(), kapak: Some(kapak()), caliyor: true, konum: 83.0, sure: 241.0, an: zaman() }),
    }
}
struct Kur { s: Sahne, b: Sahne, komutlar: Rc<RefCell<Vec<Komut>>> }
/// Sınama ekranı (`pencere::ekran`) ile aynı.
const M: (i32, i32) = (1920, 1080);
/// Paneli sahte masada açar.
fn ac(d: Durum, saat: f64, duvar: u32, konum: u8) -> Kur {
    sinama_baslat();
    for p in pencereler() { p.kapat() }
    ayarlar::degistir(|a| *a = ayarlar::Ayarlar { konum, duvar: Renk::h(duvar), ..Default::default() });
    saatte(saat, duvar);
    degistir(|x| *x = d);
    istekler();
    let komutlar: Rc<RefCell<Vec<Komut>>> = Default::default();
    let k = komutlar.clone();
    kabuk::isleyen(move |x| k.borrow_mut().push(x));
    let (b, yer) = bar_kur(M, konum);
    let p = super::kur();
    panel::ac::<DenetimIcerik>(&p, yer, yer.uzun - 30.0, 1.0);
    b.durul();
    let s = Sahne { p }; s.durul();
    assert_eq!(istekler(), [Istek::Acildi]);
    Kur { s, b, komutlar }
}
impl Kur {
    fn png(&self, ad: &str) { self.s.durul(); self.b.durul(); let g = gok::simdi(); let mut m = Masa::yeni(M.0 as u32, M.1 as u32, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440)); m.koy(&self.b.p).koy(&self.s.p);
        // yalnız panelin (ve yan listenin) çevresi
        let (y, b) = (self.s.p.yer(), self.s.p.boyut_px());
        let (mut x0, mut y0, mut x1, mut y1) = (y.0 - 40, y.1 - 30, y.0 + b.0 + 40, y.1 + b.1 + 110);
        if let Some(l) = yan::pencere().filter(|l| l.gorunur()) { Sahne { p: l.clone() }.durul(); m.koy(&l); let (y, b) = (l.yer(), l.boyut_px()); (x0, y0, x1, y1) = (x0.min(y.0 - 10), y0.min(y.1 - 10), x1.max(y.0 + b.0 + 10), y1.max(y.1 + b.1 + 10)) }
        if let Some(x) = bul_tur::<MenuGorunum>() { m.koy(&x); }
        let g = m.goruntu();
        let (x0, y0) = (x0.max(0) as u32, y0.max(0) as u32);
        let (w, h) = ((x1 as u32).min(g.en) - x0, (y1 as u32).min(g.boy) - y0);
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for i in y0..y0 + h { let a = ((i * g.en + x0) * 4) as usize; v.extend_from_slice(&g.veri[a..a + (w * 4) as usize]) }
        std::fs::create_dir_all("target/denetim").unwrap();
        crate::cekirdek::resim::png_yaz(&Resim::yeni(w, h, v), Path::new(&format!("target/denetim/{ad}.png"))).unwrap()
    }
    /// Açık yan listenin sahnesi.
    #[track_caller] fn yan(&self) -> Sahne { self.s.durul(); let s = Sahne { p: yan::pencere().filter(|y| y.gorunur() && yan::acik().is_some()).expect("yan liste açık değil") }; s.durul(); s }
    fn l<R>(&self, f: impl FnOnce(&mut Liste) -> R) -> R { yan::pencere().unwrap().ile::<Yan, _>(|v, _| f(&mut v.l)).unwrap() }
    fn v<R>(&self, f: impl FnOnce(&mut DenetimIcerik) -> R) -> R { self.s.p.ile::<Panel<DenetimIcerik>, _>(|v, _| f(&mut v.i)).unwrap() }
    fn sayfa(&self) -> Sayfa { self.v(|v| v.sayfa) }
}
impl Drop for Kur { fn drop(&mut self) { for p in pencereler() { p.kapat() } self.b.durul(); gok::ani_sabitle(None); } }

#[test] fn goruntuler() {
    for (ad, saat, duvar) in [("gunduz", 12.0, 0x3E6A8Au32), ("aksam", 17.3, 0x5B3A6E), ("gece", 23.0, 0x1E2A3A)] { let k = ac(dolu(), saat, duvar, 0); k.png(&format!("ana-{ad}")); }
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    for (d, ad) in [("Ağları göster", "wifi"), ("Aygıtları göster", "mavi")] { k.s.tikla(d); k.yan(); degistir(|d| d.ag.araniyor = false); k.png(ad); }
    k.yan().tikla("Kapat"); assert!(yan::acik().is_none());
    for (d, ad) in [("Ses çıkışları ve uygulamalar", "ses"), ("Ekranları göster", "ekran"), ("Görünüm", "gorunum")] { k.s.tikla(d); k.png(ad); k.s.tikla("Geri"); }
}

fn yakin(a: f32, b: f32) -> bool { (a - b).abs() < 0.03 }
#[test] fn ana_sayfa() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.tikla("Wi-Fi, Bahçe Katı"); assert_eq!(istekler(), [Istek::Wifi(false)]); assert!(s.var("Wi-Fi, Kapalı"));
    s.tikla("Wi-Fi, Kapalı"); assert_eq!(istekler(), [Istek::Wifi(true)]);
    s.tikla("Bluetooth, 2 aygıt bağlı"); assert_eq!(istekler(), [Istek::Bluetooth(false)]);
    // ses: sürükle, teker, ok tuşu, sessiz
    let c = s.bul("Ses düzeyi").unwrap();
    s.surukle((c.x + 40.0, c.my()), (c.x + c.w * 0.8, c.my()));
    let l = istekler(); assert!(l.len() > 2 && matches!(l.last(), Some(Istek::Ses(v)) if yakin(*v, 0.82)), "{l:?}");
    s.tekerle(c.mx(), c.my(), 1.0); assert!(matches!(istekler()[..], [Istek::Ses(v)] if yakin(v, 0.84)));
    s.t(VK_LEFT); s.t(VK_HOME); assert!(matches!(istekler()[..], [Istek::Ses(a), Istek::Ses(b)] if yakin(a, 0.82) && b == 0.0));
    assert!(durum().ses.sessiz); s.t(VK_NEXT); s.t(VK_END); assert!(!durum().ses.sessiz && durum().ses.duzey == 1.0); istekler();
    s.tikla("Sesi kapat"); assert_eq!(istekler(), [Istek::Sessiz(true)]); assert!(s.var("Ses düzeyi, yüzde 100, sessiz")); k.png("ana-sessiz");
    // parlaklık en az 5
    let c = s.bul("Parlaklık, yüzde").unwrap(); s.tikla_yer(c.x + 2.0, c.my()); assert_eq!(istekler(), [Istek::Parlaklik(0.05)]);
    // parça: her adımda atlamaz, bırakınca bir kez
    s.tikla("Duraklat"); s.tikla("Sonraki parça"); s.tikla("Önceki parça"); assert_eq!(istekler(), [Istek::Medya(0), Istek::Medya(1), Istek::Medya(-1)]); assert!(s.var("Oynat"));
    let c = s.bul("Parçanın yeri").unwrap();
    s.surukle((c.x + 60.0, c.my()), (c.x + c.w * 0.5, c.my())); assert!(matches!(istekler()[..], [Istek::MedyaGit(v)] if (v - 120.0).abs() < 6.0));
    degistir(|d| d.medya.as_mut().unwrap().konum = 83.0); assert!((durum().medya.as_ref().unwrap().konum - 120.0).abs() < 6.0, "oynatıcının geç gelen eski yeri geri sıçratmaz");
    // güç modu menüsü
    s.tikla("Güç modu: Dengeli"); let m = sahne_bul::<MenuGorunum>().unwrap(); k.png("ana-guc-menu"); m.tikla("Tasarruflu"); s.durul(); assert_eq!(istekler(), [Istek::GucModu(GucModu::Tasarruf)]); assert!(s.var("Güç modu: Tasarruflu"));
}
#[test] fn kisayollar() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.tikla("Gece ışığı"); assert_eq!(istekler(), [Istek::Gece(true)]); assert!(s.isaretli("Gece ışığı") == Some(true) && k.komutlar.borrow().is_empty(), "panel açık kalır");
    s.tikla("Hesap Makinesi"); assert_eq!(istekler(), [Istek::Ac("wbd:hesap".into())]); assert_eq!(k.komutlar.take(), [Komut::PanelKapat]);
    degistir(|d| d.gece = None); s.durul(); s.tikla("Gece ışığı"); assert_eq!(istekler(), [Istek::Ac("wbd:gece".into())]); k.komutlar.take();
    for (ad, yol) in [("Kilitle", "wbd:kilit"), ("Ekran görüntüsü", "wbd:ekran"), ("Yansıt", "wbd:yansit"), ("Windows ayarları", "wbd:ayar"), ("Son komutu tekrarla", "wbd:tekrar")] { s.tikla(ad); assert_eq!(istekler(), [Istek::Ac(yol.into())]); }
    k.komutlar.take();
    // sağ tık: sabitle; sürükle: bara bırak
    s.sag_tikla("Kilitle"); sahne_bul::<MenuGorunum>().unwrap().tikla("Bara sabitle"); s.durul();
    assert!(matches!(&k.komutlar.take()[..], [Komut::SabitDegis(u)] if u.yol == "wbd:kilit"));
    let c = s.bul("Yansıt").unwrap();
    s.surukle((c.mx(), c.my()), (c.mx() + 30.0, c.alt_y() + 90.0));
    let l = k.komutlar.take(); assert!(l.iter().any(|x| matches!(x, Komut::Surukle(u, _) if u.yol == "wbd:yansit")) && l.last() == Some(&Komut::SurukleBirak), "{l:?}"); assert!(istekler().is_empty(), "sürükleme tıklama sayılmaz");
    s.tikla("Tüm ayarlar"); assert_eq!(k.komutlar.take(), [Komut::PanelKapat, Komut::Ayarlar]);
}
#[test] fn wifi_akisi() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.tikla("Ağları göster"); let y = &k.yan(); assert_eq!((yan::acik(), k.sayfa(), istekler()), (Some(Sayfa::Wifi), Sayfa::Ana, vec![Istek::AglariTara])); k.png("wifi-taraniyor");
    // yanıt gelmezse ışık kendiliğinden söner
    assert!(durum().ag.araniyor); y.zaman_ileri(20_100.0); assert!(!durum().ag.araniyor);
    y.tikla("Ağları yenile"); assert_eq!(istekler(), [Istek::AglariTara]); degistir(|d| d.ag.araniyor = false); y.durul();
    // yeni ağ: satır açılır, parola sorulur
    y.tikla("Komşu 5G"); y.yaz("1234"); y.t(VK_RETURN); y.durul(); assert!(istekler().is_empty()); k.png("wifi-kisa-parola");
    y.yaz("56789"); k.png("wifi-parola"); y.tikla("Parolayı göster"); assert!(k.l(|v| v.parola_acik));
    y.tikla("Ağ parolası"); y.t(VK_RETURN); y.durul();
    let l = istekler(); assert!(matches!(&l[..], [Istek::AgaBaglan(o, Some(p))] if o.ad == "Komşu 5G" && p.0 == "123456789"), "{l:?}");
    assert!(k.l(|v| v.parola.is_empty() && v.acilan.is_none()) && y.var("Komşu 5G, Bağlanıyor")); k.png("wifi-baglaniyor");
    // yanlış parola: satır yeniden açılır
    degistir(|d| { d.ag.deneniyor = None; d.ag.hata = Some(("Komşu 5G".into(), AgHata::Parola)) }); y.durul(); assert!(y.var("Ağ parolası")); k.png("wifi-yanlis-parola");
    y.t(VK_ESCAPE); y.durul(); assert!(!y.var("Ağ parolası") && durum().ag.hata.is_none() && yan::acik() == Some(Sayfa::Wifi), "Esc önce satırı kapatır");
    // kayıtlı ağ tek tıkla; yanıtsız kalırsa süre dolar
    y.tikla("Ofis, Kayıtlı"); assert!(matches!(&istekler()[..], [Istek::AgaBaglan(o, None)] if o.ad == "Ofis"));
    y.zaman_ileri(35_100.0); assert_eq!(durum().ag.hata, Some(("Ofis".into(), AgHata::Olmadi))); assert!(durum().ag.deneniyor.is_none()); k.png("wifi-olmadi");
    // açık ağ önce uyarır; kurumsal ağ Windows'a devredilir
    y.tikla("Kafe Misafir, Şifresiz"); assert!(istekler().is_empty()); k.png("wifi-acik-ag"); y.tikla("Bağlan"); assert!(matches!(&istekler()[..], [Istek::AgaBaglan(o, None)] if o.ad == "Kafe Misafir")); degistir(|d| d.ag.deneniyor = None);
    y.tikla("Üniversite"); assert_eq!(istekler(), [Istek::Ac("ms-availablenetworks:".into())]); assert_eq!(k.komutlar.take(), [Komut::PanelKapat]);
    // bağlı ağ: menüden kes; kayıtlı ağ: unut
    y.tikla("Bahçe Katı, Bağlı"); k.png("wifi-menu"); sahne_bul::<MenuGorunum>().unwrap().tikla("Bağlantıyı kes"); y.durul(); assert_eq!(istekler(), [Istek::AgiKes]);
    y.tikla("Ofis seçenekleri"); sahne_bul::<MenuGorunum>().unwrap().tikla("Ağı unut"); y.durul(); assert_eq!(istekler(), [Istek::AgiUnut("Ofis".into())]); assert!(!y.var("Ofis seçenekleri"));
    // klavye: oklar satırlarda gezer, Enter seçer, F5 yeniler
    y.t(VK_DOWN); y.t(VK_DOWN); y.t(VK_UP); k.png("wifi-klavye"); y.t(VK_RETURN); y.durul(); istekler(); y.t(VK_F5); assert_eq!(istekler(), [Istek::AglariTara]);
    y.tikla("Uçak modu"); assert_eq!(istekler(), [Istek::Ucak(true)]);
    // Esc listeyi kapatır, panel kalır; ikinci Esc paneli kapatır
    y.t(VK_ESCAPE); y.durul(); assert!(yan::acik().is_none() && !y.p.gorunur() && s.p.gorunur());
    s.t(VK_ESCAPE); s.durul(); s.zaman_ileri(500.0); assert!(!s.p.gorunur()); assert_eq!(istekler(), [Istek::AglariBirak, Istek::Kapandi]);
}
/// Kullanıcının kuralı: liste panelin yanında, ayrı açılır; karodaki okla (üzerine gelince değil); karonun kendisi radyoyu açıp kapar.
#[test] fn yan_liste() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    let govde = |p: &Pencere, pay: f32| { let ((x, y), (w, h), m) = (p.yer(), p.boyut_px(), (pay * p.olcek()).round() as i32); (x + m, y + m, x + w - m, y + h - m) };
    // üzerine gelmek açmaz; karo listeyi açmaz
    let c = s.bul("Ağları göster").unwrap(); s.fare(c.mx(), c.my()); s.zaman_ileri(1_500.0); assert!(yan::acik().is_none());
    s.tikla("Wi-Fi, Bahçe Katı"); assert_eq!((yan::acik(), istekler()), (None, vec![Istek::Wifi(false)])); s.tikla("Wi-Fi, Kapalı"); istekler();
    degistir(|d| d.ag = dolu().ag);
    // ok açar: ayrı pencere, panelin solunda, arada boşluk, üstler hizalı, ekranın içinde
    s.tikla("Ağları göster"); let y = k.yan(); assert_eq!((yan::acik(), istekler()), (Some(Sayfa::Wifi), vec![Istek::AglariTara]));
    assert!(y.p.no() != s.p.no() && y.p.tur() == Tur::Panel, "klavye alan ayrı pencere");
    let (g, l) = (govde(&s.p, 0.0), govde(&y.p, 12.0));
    let pg = (g.0 + (panel::PAY * 1.5) as i32, g.1 + (panel::PAY * 1.5) as i32, g.2 - (panel::PAY * 1.5) as i32, g.3);
    assert_eq!((pg.0 - l.2, l.1), (12, pg.1), "8 DIP solunda, üstler hizalı: {pg:?} {l:?}"); assert!(l.0 >= 12 && l.3 <= pg.3);
    // listedeki anahtar paneldeki karoyu da değiştirir (iki pencere aynı durumu gösterir)
    y.tikla("Wi-Fi açık"); assert_eq!(istekler(), [Istek::Wifi(false)]); s.durul(); assert!(s.var("Wi-Fi, Kapalı")); k.png("yan-wifi-kapali");
    degistir(|d| d.ag = dolu().ag); istekler();
    // öbür ok listeyi değiştirir, aynı ok kapatır
    s.tikla("Aygıtları göster"); let y = k.yan(); assert_eq!((yan::acik(), istekler()), (Some(Sayfa::Bluetooth), vec![Istek::AglariBirak, Istek::CihazlariIzle(true)])); assert!(y.var("WH-1000XM4") && !y.var("Ofis"));
    s.tikla("Aygıtları göster"); s.durul(); assert_eq!((yan::acik(), y.p.gorunur(), istekler()), (None, false, vec![Istek::CihazlariIzle(false)])); assert!(s.p.gorunur());
    // boyu içeriği kadardır; çok ağ sığmaz: kayar, satırlar klavyeyle gezilir
    s.tikla("Ağları göster"); let y = k.yan(); assert_eq!(istekler(), [Istek::AglariTara]); degistir(|d| d.ag.araniyor = false); y.durul(); let az = y.p.boyut().1;
    degistir(|d| d.ag.liste = (0..100).map(|i| ag(&format!("Ağ {i}"), false, 90 - i as u8 / 2, Guvenlik::Parola, false)).collect()); y.durul(); y.durul();
    assert!(az < 420.0 && (y.p.boyut().1 - 564.0).abs() < 1.0, "{az} {}", y.p.boyut().1); assert!(y.var("Ağ 3") && !y.var("Ağ 60")); k.png("yan-cok-ag");
    for _ in 0..40 { y.t(VK_DOWN) } assert!(y.var("Ağ 39") && !y.var("Ağ 1"), "ok tuşları görünenlerin ötesine geçer"); assert!(y.durulma().is_some_and(|x| x < 1.0));
    // yazılan parola liste kapanınca bellekte kalmaz; panel kapanınca liste de kapanır
    y.tikla("Ağ 39"); y.yaz("gizli parola"); assert!(k.l(|v| v.parola == "gizli parola"));
    panel::kapat::<DenetimIcerik>(&s.p); s.durul(); assert!(yan::acik().is_none() && !y.p.gorunur() && k.l(|v| v.parola.is_empty() && v.acilan.is_none()));
    assert_eq!(istekler(), [Istek::AglariBirak, Istek::Kapandi]);
    // kapandıktan sonra gelen yanıt bir şey açmaz
    degistir(|d| d.ag.hata = Some(("Ağ 39".into(), AgHata::Parola))); s.durul(); assert!(yan::acik().is_none() && !y.p.gorunur() && k.l(|v| v.acilan.is_none()));
}
/// Panel çizgiye inerken gelen tıklama (hızlı çift tık, Esc'in hemen ardından): radyo ikinci kez çevrilmez, sahipsiz bir liste açılıp ekranda kalmaz.
#[test] fn kapanirken_tiklama() {
    for ad in ["Ağları göster", "Wi-Fi, Bahçe Katı"] {
        let k = ac(dolu(), 23.0, 0x1E2A3A, 0); let s = &k.s;
        let r = s.bul(ad).unwrap(); s.p.girdi(|g| g.sakin = false);
        panel::kapat::<DenetimIcerik>(&s.p); assert!(s.p.gorunur());
        s.tikla_yer(r.mx(), r.my()); for _ in 0..60 { dongu::zaman_ileri(12.0); s.p.ciz_kare(); s.durul() }
        assert!(!s.p.gorunur()); assert_eq!((yan::acik(), istekler()), (None, vec![Istek::Kapandi]), "{ad}");
    }
}
#[test] fn bluetooth_akisi() {
    let k = ac(dolu(), 23.0, 0x1E2A3A, 0);
    let s = &k.s;
    s.tikla("Aygıtları göster"); let y = &k.yan(); assert_eq!(istekler(), [Istek::CihazlariIzle(true)]);
    y.tikla("Mutfak hoparlörü"); assert_eq!(istekler(), [Istek::CihazBagla("3".into(), true)]); k.png("mavi-baglaniyor");
    y.zaman_ileri(30_100.0); assert!(durum().mavi.deneniyor.is_none() && durum().mavi.hata.as_deref() == Some("3")); k.png("mavi-olmadi");
    y.tikla("WH-1000XM4"); assert_eq!(istekler(), [Istek::CihazBagla("1".into(), false)]);
    y.tikla("Ayşe'nin telefonu"); y.tikla("Yeni aygıt ekle"); assert_eq!(istekler(), [Istek::Ac("ms-settings:bluetooth".into()), Istek::Ac("ms-settings:bluetooth".into())]);
    y.tikla("Bluetooth açık"); assert_eq!(istekler(), [Istek::Bluetooth(false)]); k.png("mavi-kapali");
    y.tikla("Bluetooth'u aç"); assert_eq!(istekler(), [Istek::Bluetooth(true)]);
    degistir(|d| d.mavi.liste = Some(vec![])); k.png("mavi-bos");
    degistir(|d| d.mavi.liste = None); y.durul(); assert!(!y.var("Yeni aygıt ekle")); y.zaman_ileri(400.0); k.png("mavi-okunuyor");
    y.tikla("Kapat"); y.durul(); assert_eq!((yan::acik(), k.sayfa(), istekler()), (None, Sayfa::Ana, vec![Istek::CihazlariIzle(false)]));
}
#[test] fn ses_ekran_gorunum() {
    let k = ac(dolu(), 12.0, 0x3E6A8A, 0);
    let s = &k.s;
    s.tikla("Ses çıkışları"); assert_eq!(istekler(), [Istek::SesSayfasi(true)]);
    s.tikla("Kulaklık, WH-1000XM4"); assert_eq!(istekler(), [Istek::Cikis("k".into())]); assert!(durum().ses.cikislar[1].secili);
    s.tikla("Chrome: sesi kapat"); assert_eq!(istekler(), [Istek::UygSessiz("Chrome".into(), true)]);
    let c = s.bul("Spotify sesi").unwrap(); s.tikla_yer(c.x + c.w * 0.5, c.my()); assert!(matches!(&istekler()[..], [Istek::UygSes(a, v)] if a == "Spotify" && yakin(*v, 0.5)));
    // elde tutulan değeri aygıtın eski değeri geri çekmez (tutma süresi gerçek saatle ölçülür: resimden önce bakılır)
    degistir(|d| d.ses.uygulamalar[0].duzey = 0.8); assert!(yakin(durum().ses.uygulamalar[0].duzey, 0.5)); k.png("ses-gunduz");
    degistir(|d| d.ses.uygulamalar.clear()); k.png("ses-sessizlik"); s.tikla("Geri"); istekler();
    degistir(|d| d.parlaklik.dis = [("a", DisHal::Bilinmiyor), ("b", DisHal::Yanitsiz), ("c", DisHal::Desteklemiyor)].map(|(i, hal)| DisEkran { id: i.into(), ad: format!("Ekran {i}"), hal, deger: 0.0 }).into()); s.durul();
    s.tikla("Ekranları göster"); assert_eq!(istekler(), [Istek::EkranlariYokla(false)]); assert_eq!(durum().parlaklik.dis[0].hal, DisHal::Soruluyor); k.png("ekran-haller");
    s.tikla("Yanıt vermedi, yeniden sor"); assert_eq!(istekler(), [Istek::EkranlariYokla(true)]);
    s.zaman_ileri(60_100.0); assert!(durum().parlaklik.dis[..2].iter().all(|e| e.hal == DisHal::Yanitsiz));
    s.tikla("Gece ışığı"); assert_eq!(istekler(), [Istek::Gece(true)]); s.tikla("Geri");
    s.tikla("Görünüm"); s.tikla("Çam"); assert_eq!(ayarlar::al().renk, Some(Renk::h(0x1B3F2F))); k.png("gorunum-cam");
    s.tikla("Duvar kâğıdından"); assert_eq!(ayarlar::al().renk, None);
    let c = s.bul("Barın saydamlığı").unwrap(); s.tikla_yer(c.x + c.w * 0.5, c.my()); assert!(yakin(ayarlar::al().saydam, 0.45));
    s.tikla("Bar: Buzlu"); s.tikla("Gösterge: Bellek"); s.tikla("Saat: Kalın"); s.tikla("Saat boyu: Büyük"); let a = ayarlar::al(); assert_eq!((a.bar, a.gosterge, a.saat_stil, a.saat_boyut), (2, 1, 1, 2)); assert!(k.komutlar.take().is_empty());
    // Ayarlar'da seçilen öbür saat biçimi burada adıyla ve seçili durur; oradan çıkınca kalkar
    assert!(!s.adlar().iter().any(|a| a.contains("Halka"))); ayarlar::degistir(|a| a.saat_stil = 6); k.png("gorunum-halka"); assert!(s.var("Saat: Halka, seçili")); s.tikla("Saat: Ufuk"); assert_eq!(ayarlar::al().saat_stil, 0);
    s.tikla("Konum: Üst"); assert_eq!((ayarlar::al().konum, k.komutlar.take()), (1, vec![Komut::PanelKapat]));
}
#[test] fn sayfa_cizgisi_kosede_kisalir() { assert_eq!([kose_payi(0.0), kose_payi(panel::KOSE), kose_payi(300.0)], [panel::KOSE, 0.0, 0.0]); assert!((kose_payi(6.0) - 8.13).abs() < 0.05);
    // çizimde: çizgi panelin altından kalkarken yuvarlak köşenin dışındaki piksel hiç yanmaz
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let kose = |k: &Kur| { let (r, o) = (k.s.p.goruntu().unwrap(), k.s.p.olcek()); (1..12).map(|d| r.veri[(((panel::PAY + d as f32 * 0.5) * o) as u32 * r.en + ((panel::PAY + 0.6) * o) as u32) as usize * 4 + 3]).max().unwrap() };
    let dingin = kose(&k); k.s.p.girdi(|g| g.sakin = false); k.v(|v| v.sayfa = Sayfa::Gorunum); k.s.p.yenile();
    for _ in 0..90 { dongu::zaman_ileri(5.0); k.s.p.ciz_kare(); let y = kose(&k); assert!(y <= dingin.saturating_add(12), "köşede {y}, dinginken {dingin}") }
}
#[test] fn haller() {
    // masaüstü PC: Wi-Fi, Bluetooth, parlaklık, pil yok
    let az = Durum { ses: Ses { var: Some(true), duzey: 0.3, cikislar: vec![Cikis { id: "h".into(), ad: "Hoparlör".into(), aygit: "Realtek".into(), tur: CikisTuru::Hoparlor, secili: true }], ..Default::default() }, ag: Ag { radyo: Radyo::Yok, kablo: Kablo::Internet, ..Default::default() }, mavi: Mavi { radyo: Radyo::Yok, ..Default::default() }, ..Default::default() };
    { let k = ac(az.clone(), 12.0, 0x3E6A8A, 0); k.png("ana-masaustu"); k.s.tikla("Ses çıkışları"); k.png("ses-az"); }
    { let k = ac(Durum { ses: Ses { var: Some(false), ..Default::default() }, ag: Ag { radyo: Radyo::Kapali, ucak: true, ..Default::default() }, mavi: Mavi { radyo: Radyo::Kapali, ..Default::default() }, pil: Some(Pil { yuzde: 12, fiste: false, sarj: false, kalan: Some(25) }), ..Default::default() }, 23.0, 0x1E2A3A, 0); k.png("ana-ses-yok"); k.s.tikla("Ses çıkışları"); k.png("ses-yok"); k.s.tikla("Geri"); k.s.tikla("Ağları göster"); k.png("wifi-kapali"); istekler(); k.yan().tikla("Wi-Fi'ı aç"); assert_eq!(istekler(), [Istek::Wifi(true), Istek::AglariTara]); }
    { let k = ac(Durum::default(), 12.0, 0x3E6A8A, 0); k.png("ana-ilk-an"); }
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    k.s.tikla("Ağları göster"); k.yan();
    for (hal, bosalt, ad) in [(AgListe::Izin, false, "wifi-izin"), (AgListe::Okunamadi, true, "wifi-okunamadi"), (AgListe::Var, true, "wifi-bos")] { degistir(|d| { d.ag.liste_hali = hal; d.ag.araniyor = false; if bosalt { d.ag.liste.clear() } }); k.png(ad); }
    degistir(|d| { d.ag.radyo = Radyo::Engelli }); k.png("wifi-engelli");
    degistir(|d| { d.ag.radyo = Radyo::Yok }); k.png("wifi-yok");
    k.s.tikla("Aygıtları göster"); k.yan(); degistir(|d| d.mavi.radyo = Radyo::Engelli); k.png("mavi-engelli");
}
/// Barın her kenarında ve küçük ekranda. Yan liste panelin gövdesine binmez, ekranda kalır.
#[test] fn yerler() {
    for konum in 0..4u8 {
        let k = ac(dolu(), 17.3, 0x5B3A6E, konum); if konum > 0 { k.png(&format!("konum{konum}")) }
        k.s.tikla("Ağları göster"); let y = k.yan(); degistir(|d| d.ag.araniyor = false); k.png(&format!("konum{konum}-wifi"));
        let m = (panel::PAY * 1.5) as i32;
        let ((px, py), (pw, ph), (lx, ly), (lw, lh)) = (k.s.p.yer(), k.s.p.boyut_px(), y.p.yer(), y.p.boyut_px());
        // gövdeler (gölge payları düşülmüş): panelinki bara bakan kenarda paysızdır
        let g = match konum { 0 => (px + m, py + m, px + pw - m, py + ph), 1 => (px + m, py, px + pw - m, py + ph - m), 2 => (px, py + m, px + pw - m, py + ph - m), _ => (px + m, py + m, px + pw, py + ph - m) };
        let l = (lx + 18, ly + 18, lx + lw - 18, ly + lh - 18);
        assert!(l.2 <= g.0 - 12 || l.0 >= g.2 + 12, "konum {konum}: liste panele biniyor {g:?} {l:?}");
        assert!(l.0 >= 12 && l.1 >= 12 && l.2 <= M.0 - 12 && l.3 <= M.1 - 12, "konum {konum}: ekrandan taşıyor {l:?}");
        assert_eq!(konum == 2, l.0 > g.0, "sol barda sağda, öbürlerinde solda");
        k.s.tikla("Aygıtları göster"); k.yan(); k.png(&format!("konum{konum}-mavi"));
    }
    let k = ac(dolu(), 12.0, 0x3E6A8A, 0);
    k.v(|v| v.tavan_kur(400.0)); degistir(|d| d.ses.duzey = 0.5); k.s.durul(); assert_eq!(k.s.p.ile::<Panel<DenetimIcerik>, _>(|v, _| panel::Icerik::boyut(&v.i).1), Some(400.0)); k.png("kucuk-ekran");
    k.s.tekerle(k.s.p.boyut().0 / 2.0, 60.0, -3.0); k.s.tikla("Tüm ayarlar"); k.png("kucuk-ekran-alt");
}
/// Geçiş: çizgi bardan yükselir, üstünden geçtiği yer yeni sayfadır; hareket durulur. Klavye odağı görünür.
#[test] fn gecis_ve_odak() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    k.s.p.girdi(|g| g.sakin = false);
    k.s.tikla("Ekranları göster");
    for i in 0..40 { dongu::zaman_ileri(12.0); k.s.p.ciz_kare(); if i == 4 { k.png("gecis") } }
    k.s.t(VK_ESCAPE); for i in 0..60 { dongu::zaman_ileri(12.0); k.s.p.ciz_kare(); if i == 3 { k.png("gecis-geri") } }
    k.s.durul(); assert!(!k.s.var("Geri") && k.s.var("Sesi kapat"));
    k.s.p.girdi(|g| g.sakin = true);
    for _ in 0..4 { k.s.t(VK_TAB) } k.png("ana-odak-karo"); k.s.t(VK_SPACE); assert!(matches!(istekler().last(), Some(Istek::Wifi(false) | Istek::MedyaGit(_) | Istek::Medya(_) | Istek::Wifi(true))));
    k.s.tikla("Ses çıkışları"); k.s.t(VK_ESCAPE); for _ in 0..12 { k.s.t(VK_TAB) } k.png("ana-odak");
}
/// Gerçek işçiler yalnız okur (en son koşar: aygıt haberleri sahte durumu bozmasın). Ağ listesi istenmez, ekranlara sorulmaz.
#[test] fn zz_gercek_aygitlar() {
    use super::isci::*;
    sinama_baslat();
    degistir(|d| *d = Durum::default());
    for x in [&SES, &AG, &RADYO, &MAVI, &PARLAKLIK, &EKRAN, &GUC] { x.gonder(Mesaj::Olay(TAZELE)) }
    let b = std::time::Instant::now();
    assert!(dongu::bekle(15_000, || { let d = durum(); d.ses.var.is_some() && d.mavi.liste.is_some() && d.ag.radyo != Radyo::Bilinmiyor && (d.pil.is_some() || crate::sistem::olcum::pil().is_none()) }), "işçiler yanıt vermedi");
    dongu::bekle(2_500, || durum().parlaklik.ic.is_some());
    let d = durum();
    eprintln!("{} ms; ses {:?}, çıkış {}, wifi {:?}, bağlı {}, bluetooth {:?}, parlaklık {}, harici {}, pil {}, güç {}, gece {}", b.elapsed().as_millis(), d.ses.var, d.ses.cikislar.len(), d.ag.radyo, d.ag.bagli.is_some(), d.mavi.radyo, d.parlaklik.ic.is_some(), d.parlaklik.dis.len(), d.pil.is_some(), d.guc.is_some(), d.gece.is_some());
    assert!(d.ag.liste.is_empty() && !d.ag.araniyor);
}
/// Hiçbir durumda bitmeyen canlandırma yok: açıkken, fare üzerindeyken, yazarken, hata gösterirken, beklerken kare çizilmez.
#[test] fn av_durulur() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let dur = |s: &Sahne, ne: &str| assert!(s.durulma().is_some_and(|x| x < 1.5), "{ne}: {:?}", s.durulma());
    dur(&k.s, "ana sayfa (parça çalarken)");
    let c = k.s.bul("Wi-Fi, Bahçe Katı").unwrap(); k.s.fare(c.mx(), c.my()); dur(&k.s, "karonun üzerinde");
    let c = k.s.bul("Ses düzeyi").unwrap(); k.s.bas(Dugme::Sol, c.mx(), c.my()); dur(&k.s, "kaydırıcı tutulurken"); k.s.birak(Dugme::Sol, c.mx(), c.my()); dur(&k.s, "kaydırıcı bırakılınca");
    k.s.tikla("Ağları göster"); let y = k.yan(); assert!(durum().ag.araniyor); dur(&y, "tarama sürerken"); dur(&k.s, "liste açıkken panel");
    y.tikla("Ofis, Kayıtlı"); assert!(durum().ag.deneniyor.is_some()); dur(&y, "ağa bağlanırken");
    degistir(|d| { d.ag.deneniyor = None; d.ag.hata = Some(("Ofis".into(), AgHata::Olmadi)) }); dur(&y, "bağlanılamadı yazısı");
    y.tikla("Komşu 5G"); y.yaz("123"); dur(&y, "parola yazarken"); y.t(VK_RETURN); dur(&y, "kısa parola uyarısı");
    degistir(|d| { d.ag.liste.clear(); d.ag.araniyor = true }); dur(&y, "ağlar aranıyor yazısı");
    degistir(|d| d.ag.liste_hali = AgListe::Izin); dur(&y, "konum izni yok");
    k.s.tikla("Aygıtları göster"); let y = k.yan(); y.tikla("Mutfak hoparlörü"); assert!(durum().mavi.deneniyor.is_some()); dur(&y, "aygıt bağlanırken");
    degistir(|d| { d.mavi.deneniyor = None; d.mavi.hata = Some("3".into()) }); dur(&y, "aygıt bağlanamadı");
    degistir(|d| d.mavi.liste = None); dur(&y, "aygıtlar okunurken");
    y.tikla("Kapat"); dur(&k.s, "liste kapanınca");
    k.s.tikla("Ses çıkışları"); dur(&k.s, "ses sayfası"); k.s.tikla("Geri"); k.s.tikla("Görünüm"); dur(&k.s, "görünüm sayfası"); k.s.tikla("Geri");
    degistir(|d| d.parlaklik.dis[0].hal = DisHal::Bilinmiyor); k.s.tikla("Ekranları göster"); assert_eq!(durum().parlaklik.dis[0].hal, DisHal::Soruluyor); dur(&k.s, "ekrana sorulurken");
    k.s.zaman_ileri(60_100.0); assert_eq!(durum().parlaklik.dis[0].hal, DisHal::Yanitsiz); dur(&k.s, "ekran yanıt vermedi");
    let k = ac(Durum::default(), 12.0, 0x3E6A8A, 0); dur(&k.s, "ilk an (hiçbir şey okunmadı)");
}
/// Ekran sayfası açıkken takılan ekrana da sorulur; sonsuza dek "bilinmiyor" kalmaz.
#[test] fn av_ekran_sonradan() {
    let k = ac(dolu(), 12.0, 0x3E6A8A, 0);
    k.s.tikla("Ekranları göster"); istekler();
    degistir(|d| d.parlaklik.dis.push(DisEkran { id: "yeni".into(), ad: "Yeni ekran".into(), hal: DisHal::Bilinmiyor, deger: 0.0 })); k.s.durul();
    assert_eq!(istekler(), [Istek::EkranlariYokla(false)]); assert_eq!(durum().parlaklik.dis[1].hal, DisHal::Soruluyor);
}
/// Kapanmakta olan panelde ikinci tıklama (çift tıklama alışkanlığı) kısayolu bir daha çalıştırmaz; yarım kalan sürükleme barda asılı kalmaz.
#[test] fn av_kapanirken() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.p.girdi(|g| g.sakin = false);
    let c = s.bul("Yansıt").unwrap();
    s.bas(Dugme::Sol, c.mx(), c.my()); for i in 1..=4 { kuyruga_git(s, c.mx() + 8.0 * i as f32, c.my() + 20.0 * i as f32) }
    assert!(k.komutlar.take().iter().any(|x| matches!(x, Komut::Surukle(..))));
    panel::kapat::<DenetimIcerik>(&s.p); dongu::pompala(2);
    assert!(k.komutlar.take().contains(&Komut::SurukleIptal), "sürükleme iptal edilmedi");
    s.birak(Dugme::Sol, c.mx() + 32.0, c.my() + 80.0); k.komutlar.take(); istekler();
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.p.girdi(|g| g.sakin = false);
    let c = s.bul("Hesap Makinesi").unwrap();
    s.tikla_yer(c.mx(), c.my()); assert_eq!(istekler(), [Istek::Ac("wbd:hesap".into())]);
    panel::kapat::<DenetimIcerik>(&s.p); istekler();
    s.tikla_yer(c.mx(), c.my()); assert_eq!(istekler(), [], "kapanırken ikinci kez çalıştı");
}
fn kuyruga_git(s: &Sahne, x: f32, y: f32) { s.fare(x, y) }
/// Panel açılınca her aygıt son değerini yineler: değişen yoksa kare çizilmez.
#[test] fn av_ayni_deger_cizdirmez() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let kare = || { dongu::bekle(60, || false); k.s.p.girdi(|g| *g.hafiza::<u64>(kimlik("denetim-kare"))).unwrap() };
    let b = kare();
    let d = (*durum()).clone(); degistir(move |x| *x = d); assert_eq!(kare(), b, "değişmeyen değer paneli çizdirdi");
    degistir(|d| d.ses.duzey = 0.9); assert!(kare() > b);
}
/// Eski aramanın ve denemenin süresi yenisini bitirmez.
#[test] fn av_eski_sure() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    k.s.tikla("Ağları göster"); let y = k.yan();
    y.zaman_ileri(15_000.0); degistir(|d| d.ag.araniyor = false); y.durul(); y.tikla("Ağları yenile"); y.zaman_ileri(6_000.0); assert!(durum().ag.araniyor, "ilk aramanın süresi ikincisini bitirdi");
    y.tikla("Ofis, Kayıtlı"); y.zaman_ileri(30_000.0); degistir(|d| (d.ag.deneniyor, d.ag.hata) = (None, Some(("Ofis".into(), AgHata::Olmadi)))); y.durul();
    y.tikla("Ofis, Kayıtlı"); y.zaman_ileri(6_000.0); assert_eq!(durum().ag.deneniyor.as_deref(), Some("Ofis"), "ilk denemenin süresi ikincisini bitirdi");
    istekler();
}
/// Dokunmatik yüzeyin küçük adımları birikir; listede kaymış kaydırıcı başlığın üstündeki tekeri almaz.
#[test] fn av_teker() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0); let s = &k.s;
    let c = s.bul("Ses düzeyi").unwrap(); let b = durum().ses.duzey;
    for _ in 0..10 { s.tekerle(c.mx(), c.my(), 0.1) } assert!((durum().ses.duzey - b - 0.02).abs() < 0.011, "bir çentiklik kaydırma: {b} -> {}", durum().ses.duzey);
    degistir(|d| d.ses.uygulamalar = (0..9).map(|i| uyg(&format!("Uygulama {i}"), 0x4285F4, 0.5, false)).collect());
    s.tikla("Ses çıkışları ve uygulamalar"); let g = s.bul("Uygulama 0 sesi").unwrap();
    for _ in 0..20 { s.tekerle(s.bul("Hoparlör").map_or(g.x - 40.0, |k| k.x + 4.0), g.y - 40.0, -1.0) } istekler();
    let ust = s.bul("Geri").unwrap(); for x in [ust.sag_x() + 60.0, ust.sag_x() + 120.0] { for y in 0..6 { s.tekerle(x, ust.y + y as f32 * 7.0, 1.0) } }
    assert!(!istekler().iter().any(|i| matches!(i, Istek::UygSes(..))), "görünmeyen kaydırıcı tekeri aldı");
}
#[test] fn olay_firtinasi() {
    for t in 1..=4 { let k = ac(dolu(), 13.0, 0x78A9D8, t as u8 - 1); firtina(t, 400); for p in pencereler() { p.kapat() } k.s.durul(); }
    ayarlar::degistir(|a| *a = Default::default());
}
