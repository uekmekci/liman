//! Sahte aygıtlarla arayüz sınamaları: gerçek ağ, ses, parlaklık ya da radyoya dokunulmaz; istekler listede birikir.
use super::{durum::*, gorunum::*};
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
        medya: Some(MedyaDurum { baslik: "Gülümse".into(), sanatci: "Sezen Aksu".into(), kapak: Some(kapak()), caliyor: true, konum: 83.0, sure: 241.0, an: zaman() }),
    }
}
struct Kur { s: Sahne, b: Sahne, komutlar: Rc<RefCell<Vec<Komut>>> }
const M: (i32, i32) = (2100, 1200);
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
    fn png(&self, ad: &str) { self.s.durul(); self.b.durul(); let g = gok::simdi(); let mut m = Masa::yeni(M.0 as u32, M.1 as u32, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440)); m.koy(&self.b.p).koy(&self.s.p); if let Some(x) = bul_tur::<MenuGorunum>() { m.koy(&x); } 
        // yalnız panelin çevresi
        let (g, y, b) = (m.goruntu(), self.s.p.yer(), self.s.p.boyut_px());
        let (x0, y0) = ((y.0 - 40).max(0) as u32, (y.1 - 30).max(0) as u32);
        let (w, h) = ((b.0 as u32 + 80).min(g.en - x0), (b.1 as u32 + 140).min(g.boy - y0));
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for i in y0..y0 + h { let a = ((i * g.en + x0) * 4) as usize; v.extend_from_slice(&g.veri[a..a + (w * 4) as usize]) }
        std::fs::create_dir_all("target/denetim").unwrap();
        crate::cekirdek::resim::png_yaz(&Resim::yeni(w, h, v), Path::new(&format!("target/denetim/{ad}.png"))).unwrap()
    }
    fn v<R>(&self, f: impl FnOnce(&mut DenetimIcerik) -> R) -> R { self.s.p.ile::<Panel<DenetimIcerik>, _>(|v, _| f(&mut v.i)).unwrap() }
    fn sayfa(&self) -> Sayfa { self.v(|v| v.sayfa) }
}
impl Drop for Kur { fn drop(&mut self) { for p in pencereler() { p.kapat() } self.b.durul(); gok::ani_sabitle(None); } }

#[test] fn goruntuler() {
    for (ad, saat, duvar) in [("gunduz", 12.0, 0x3E6A8Au32), ("aksam", 17.3, 0x5B3A6E), ("gece", 23.0, 0x1E2A3A)] { let k = ac(dolu(), saat, duvar, 0); k.png(&format!("ana-{ad}")); }
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    for (d, ad) in [("Ağları göster", "wifi"), ("Aygıtları göster", "mavi"), ("Ses çıkışları ve uygulamalar", "ses"), ("Ekranları göster", "ekran"), ("Görünüm", "gorunum")] { k.s.tikla(d); if ad == "wifi" { degistir(|d| d.ag.araniyor = false) } k.png(ad); k.s.tikla("Geri"); }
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
    let c = s.bul("Parçanın neresi").unwrap();
    s.surukle((c.x + 60.0, c.my()), (c.x + c.w * 0.5, c.my())); assert!(matches!(istekler()[..], [Istek::MedyaGit(v)] if (v - 120.0).abs() < 6.0));
    degistir(|d| d.medya.as_mut().unwrap().konum = 83.0); assert!((durum().medya.as_ref().unwrap().konum - 120.0).abs() < 6.0, "oynatıcının geç gelen eski yeri geri sıçratmaz");
    // güç modu menüsü
    s.tikla("Güç modu: Dengeli"); let m = sahne_bul::<MenuGorunum>().unwrap(); k.png("ana-guc-menu"); m.tikla("Tasarruflu"); s.durul(); assert_eq!(istekler(), [Istek::GucModu(GucModu::Tasarruf)]); assert!(s.var("Güç modu: Tasarruflu"));
}
#[test] fn kisayollar() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let s = &k.s;
    s.tikla("Gece ışığı"); assert_eq!(istekler(), [Istek::Gece(true)]); assert!(s.var("Gece ışığı, açık") && k.komutlar.borrow().is_empty(), "panel açık kalır");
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
    s.tikla("Ağları göster"); assert_eq!((k.sayfa(), istekler()), (Sayfa::Wifi, vec![Istek::AglariTara])); k.png("wifi-taraniyor");
    // yanıt gelmezse ışık kendiliğinden söner
    assert!(durum().ag.araniyor); s.zaman_ileri(12_100.0); assert!(!durum().ag.araniyor);
    s.tikla("Ağları yenile"); assert_eq!(istekler(), [Istek::AglariTara]); degistir(|d| d.ag.araniyor = false); s.durul();
    // yeni ağ: satır açılır, parola sorulur
    s.tikla("Komşu 5G"); s.yaz("1234"); s.t(VK_RETURN); s.durul(); assert!(istekler().is_empty()); k.png("wifi-kisa-parola");
    s.yaz("56789"); k.png("wifi-parola"); s.tikla("Parolayı göster"); assert!(k.v(|v| v.parola_acik));
    s.tikla("Ağ parolası"); s.t(VK_RETURN); s.durul();
    let l = istekler(); assert!(matches!(&l[..], [Istek::AgaBaglan(o, Some(p))] if o.ad == "Komşu 5G" && p.0 == "123456789"), "{l:?}");
    assert!(k.v(|v| v.parola.is_empty() && v.acilan.is_none()) && s.var("Komşu 5G, Bağlanıyor")); k.png("wifi-baglaniyor");
    // yanlış parola: satır yeniden açılır
    degistir(|d| { d.ag.deneniyor = None; d.ag.hata = Some(("Komşu 5G".into(), AgHata::Parola)) }); s.durul(); assert!(s.var("Ağ parolası")); k.png("wifi-yanlis-parola");
    s.t(VK_ESCAPE); s.durul(); assert!(!s.var("Ağ parolası") && durum().ag.hata.is_none() && k.sayfa() == Sayfa::Wifi, "Esc önce satırı kapatır");
    // kayıtlı ağ tek tıkla; yanıtsız kalırsa süre dolar
    s.tikla("Ofis, Kayıtlı"); assert!(matches!(&istekler()[..], [Istek::AgaBaglan(o, None)] if o.ad == "Ofis"));
    s.zaman_ileri(25_100.0); assert_eq!(durum().ag.hata, Some(("Ofis".into(), AgHata::Olmadi))); assert!(durum().ag.deneniyor.is_none()); k.png("wifi-olmadi");
    // açık ağ önce uyarır; kurumsal ağ Windows'a devredilir
    s.tikla("Kafe Misafir, Şifresiz"); assert!(istekler().is_empty()); k.png("wifi-acik-ag"); s.tikla("Bağlan"); assert!(matches!(&istekler()[..], [Istek::AgaBaglan(o, None)] if o.ad == "Kafe Misafir")); degistir(|d| d.ag.deneniyor = None);
    s.tikla("Üniversite"); assert_eq!(istekler(), [Istek::Ac("ms-availablenetworks:".into())]); assert_eq!(k.komutlar.take(), [Komut::PanelKapat]);
    // bağlı ağ: menüden kes; kayıtlı ağ: unut
    s.tikla("Bahçe Katı, Bağlı"); k.png("wifi-menu"); sahne_bul::<MenuGorunum>().unwrap().tikla("Bağlantıyı kes"); s.durul(); assert_eq!(istekler(), [Istek::AgiKes]);
    s.tikla("Ofis seçenekleri"); sahne_bul::<MenuGorunum>().unwrap().tikla("Ağı unut"); s.durul(); assert_eq!(istekler(), [Istek::AgiUnut("Ofis".into())]); assert!(!s.var("Ofis seçenekleri"));
    // klavye: oklar satırlarda gezer, Enter seçer, F5 yeniler
    s.t(VK_DOWN); s.t(VK_DOWN); s.t(VK_UP); k.png("wifi-klavye"); s.t(VK_RETURN); s.durul(); istekler(); s.t(VK_F5); assert_eq!(istekler(), [Istek::AglariTara]);
    s.tikla("Uçak modu"); assert_eq!(istekler(), [Istek::Ucak(true)]);
    s.t(VK_ESCAPE); assert_eq!(k.sayfa(), Sayfa::Ana);
    s.t(VK_ESCAPE); s.durul(); s.zaman_ileri(500.0); assert!(!s.p.gorunur()); assert_eq!(istekler(), [Istek::Kapandi]);
}
#[test] fn bluetooth_akisi() {
    let k = ac(dolu(), 23.0, 0x1E2A3A, 0);
    let s = &k.s;
    s.tikla("Aygıtları göster"); assert_eq!(istekler(), [Istek::CihazlariIzle(true)]);
    s.tikla("Mutfak hoparlörü"); assert_eq!(istekler(), [Istek::CihazBagla("3".into(), true)]); k.png("mavi-baglaniyor");
    s.zaman_ileri(18_100.0); assert!(durum().mavi.deneniyor.is_none() && durum().mavi.hata.as_deref() == Some("3")); k.png("mavi-olmadi");
    s.tikla("WH-1000XM4"); assert_eq!(istekler(), [Istek::CihazBagla("1".into(), false)]);
    s.tikla("Ayşe'nin telefonu"); s.tikla("Yeni aygıt ekle"); assert_eq!(istekler(), [Istek::Ac("ms-settings:bluetooth".into()), Istek::Ac("ms-settings:bluetooth".into())]);
    s.tikla("Bluetooth açık"); assert_eq!(istekler(), [Istek::Bluetooth(false)]); k.png("mavi-kapali");
    s.tikla("Bluetooth'u aç"); assert_eq!(istekler(), [Istek::Bluetooth(true)]);
    degistir(|d| d.mavi.liste = Some(vec![])); k.png("mavi-bos");
    s.t(VK_BACK); assert_eq!((k.sayfa(), istekler()), (Sayfa::Ana, vec![Istek::CihazlariIzle(false)]));
}
#[test] fn ses_ekran_gorunum() {
    let k = ac(dolu(), 12.0, 0x3E6A8A, 0);
    let s = &k.s;
    s.tikla("Ses çıkışları"); assert_eq!(istekler(), [Istek::SesSayfasi(true)]);
    s.tikla("Kulaklık, WH-1000XM4"); assert_eq!(istekler(), [Istek::Cikis("k".into())]); assert!(durum().ses.cikislar[1].secili);
    s.tikla("Chrome: sesi kapat"); assert_eq!(istekler(), [Istek::UygSessiz("Chrome".into(), true)]);
    let c = s.bul("Spotify sesi").unwrap(); s.tikla_yer(c.x + c.w * 0.5, c.my()); assert!(matches!(&istekler()[..], [Istek::UygSes(a, v)] if a == "Spotify" && yakin(*v, 0.5))); k.png("ses-gunduz");
    // elde tutulan değeri aygıtın eski değeri geri çekmez
    degistir(|d| d.ses.uygulamalar[0].duzey = 0.8); assert!(yakin(durum().ses.uygulamalar[0].duzey, 0.5));
    degistir(|d| d.ses.uygulamalar.clear()); k.png("ses-sessizlik"); s.tikla("Geri"); istekler();
    degistir(|d| d.parlaklik.dis = [("a", DisHal::Bilinmiyor), ("b", DisHal::Yanitsiz), ("c", DisHal::Desteklemiyor)].map(|(i, hal)| DisEkran { id: i.into(), ad: format!("Ekran {i}"), hal, deger: 0.0 }).into()); s.durul();
    s.tikla("Ekranları göster"); assert_eq!(istekler(), [Istek::EkranlariYokla(false)]); assert_eq!(durum().parlaklik.dis[0].hal, DisHal::Soruluyor); k.png("ekran-haller");
    s.tikla("Yanıt vermedi, yeniden sor"); assert_eq!(istekler(), [Istek::EkranlariYokla(true)]);
    s.zaman_ileri(40_100.0); assert!(durum().parlaklik.dis[..2].iter().all(|e| e.hal == DisHal::Yanitsiz));
    s.tikla("Gece ışığı"); assert_eq!(istekler(), [Istek::Gece(true)]); s.tikla("Geri");
    s.tikla("Görünüm"); s.tikla("Çam"); assert_eq!(ayarlar::al().renk, Some(Renk::h(0x1B3F2F))); k.png("gorunum-cam");
    s.tikla("Duvar kâğıdından"); assert_eq!(ayarlar::al().renk, None);
    let c = s.bul("Barın saydamlığı").unwrap(); s.tikla_yer(c.x + c.w * 0.5, c.my()); assert!(yakin(ayarlar::al().saydam, 0.45));
    s.tikla("Bar: Buzlu"); s.tikla("Gösterge: Bellek"); s.tikla("Saat: Kalın"); s.tikla("Saat boyu: Büyük"); let a = ayarlar::al(); assert_eq!((a.bar, a.gosterge, a.saat_stil, a.saat_boyut), (2, 1, 1, 2)); assert!(k.komutlar.take().is_empty());
    s.tikla("Konum: Üst"); assert_eq!((ayarlar::al().konum, k.komutlar.take()), (1, vec![Komut::PanelKapat]));
}
#[test] fn haller() {
    // masaüstü PC: Wi-Fi, Bluetooth, parlaklık, pil yok
    let az = Durum { ses: Ses { var: Some(true), duzey: 0.3, cikislar: vec![Cikis { id: "h".into(), ad: "Hoparlör".into(), aygit: "Realtek".into(), tur: CikisTuru::Hoparlor, secili: true }], ..Default::default() }, ag: Ag { radyo: Radyo::Yok, kablo: Kablo::Internet, ..Default::default() }, mavi: Mavi { radyo: Radyo::Yok, ..Default::default() }, ..Default::default() };
    { let k = ac(az.clone(), 12.0, 0x3E6A8A, 0); k.png("ana-masaustu"); k.s.tikla("Ses çıkışları"); k.png("ses-az"); }
    { let k = ac(Durum { ses: Ses { var: Some(false), ..Default::default() }, ag: Ag { radyo: Radyo::Kapali, ucak: true, ..Default::default() }, mavi: Mavi { radyo: Radyo::Kapali, ..Default::default() }, pil: Some(Pil { yuzde: 12, fiste: false, sarj: false, kalan: Some(25) }), ..Default::default() }, 23.0, 0x1E2A3A, 0); k.png("ana-ses-yok"); k.s.tikla("Ses çıkışları"); k.png("ses-yok"); k.s.tikla("Geri"); k.s.tikla("Ağları göster"); k.png("wifi-kapali"); istekler(); k.s.tikla("Wi-Fi'ı aç"); assert_eq!(istekler(), [Istek::Wifi(true), Istek::AglariTara]); }
    { let k = ac(Durum::default(), 12.0, 0x3E6A8A, 0); k.png("ana-ilk-an"); }
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    k.s.tikla("Ağları göster");
    for (hal, bosalt, ad) in [(AgListe::Izin, false, "wifi-izin"), (AgListe::Okunamadi, true, "wifi-okunamadi"), (AgListe::Var, true, "wifi-bos")] { degistir(|d| { d.ag.liste_hali = hal; d.ag.araniyor = false; if bosalt { d.ag.liste.clear() } }); k.png(ad); }
    degistir(|d| { d.ag.radyo = Radyo::Engelli }); k.png("wifi-engelli");
}
/// Barın her kenarında ve küçük ekranda.
#[test] fn yerler() {
    for konum in 1..4u8 { let k = ac(dolu(), 17.3, 0x5B3A6E, konum); k.png(&format!("konum{konum}")); k.s.tikla("Ağları göster"); degistir(|d| d.ag.araniyor = false); k.png(&format!("konum{konum}-wifi")); }
    let k = ac(dolu(), 12.0, 0x3E6A8A, 0);
    k.v(|v| v.tavan_kur(400.0)); degistir(|_| {}); k.s.durul(); assert_eq!(k.s.p.ile::<Panel<DenetimIcerik>, _>(|v, _| panel::Icerik::boyut(&v.i).1), Some(400.0)); k.png("kucuk-ekran");
    k.s.tekerle(k.s.p.boyut().0 / 2.0, 60.0, -3.0); k.s.tikla("Tüm ayarlar"); k.png("kucuk-ekran-alt");
}
/// Geçiş: çizgi bardan yükselir, üstünden geçtiği yer yeni sayfadır; hareket durulur. Klavye odağı görünür.
#[test] fn gecis_ve_odak() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    k.s.p.girdi(|g| g.sakin = false);
    k.s.tikla("Ağları göster"); degistir(|d| d.ag.araniyor = false);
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
/// Bekleyen durum sabit durur: tarama, bağlanma, ekrana sorma sürerken kare çizilmez.
#[test] fn av_bekleyis_durulur() {
    let k = ac(dolu(), 17.3, 0x5B3A6E, 0);
    let dur = |ne: &str| assert!(k.s.durulma().is_some_and(|s| s < 1.5), "{ne}");
    dur("ana sayfa");
    k.s.tikla("Ağları göster"); assert!(durum().ag.araniyor); dur("tarama sürerken");
    k.s.tikla("Ofis, Kayıtlı"); assert!(durum().ag.deneniyor.is_some()); dur("ağa bağlanırken");
    degistir(|d| { d.ag.liste.clear(); d.ag.deneniyor = None }); dur("ağlar aranıyor yazısı");
    k.s.tikla("Geri"); k.s.tikla("Aygıtları göster"); k.s.tikla("Mutfak hoparlörü"); assert!(durum().mavi.deneniyor.is_some()); dur("aygıt bağlanırken");
    degistir(|d| d.mavi.liste = None); dur("aygıtlar okunurken");
    k.s.tikla("Geri"); degistir(|d| d.parlaklik.dis[0].hal = DisHal::Bilinmiyor); k.s.tikla("Ekranları göster"); assert_eq!(durum().parlaklik.dis[0].hal, DisHal::Soruluyor); dur("ekrana sorulurken");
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
