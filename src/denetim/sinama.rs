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
