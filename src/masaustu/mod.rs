//! Masaüstü araçları: ufuk saati, hava kartı, 14 günlük tahmin, çalan parça barı.
//!
//! Hepsi tek çizgi, tek ışık dilindedir: saatin rakamları ufuk çizgisinin üstünde durur, güneş (gece ay) arkalarından geçer; kartın
//! göğü aynı çizgiyle biter; kartın gölgesi güneşten uzağa düşer. Güneş tutulup çekilince bütün masa o saate gider.
pub mod json; mod kart; mod parca; mod saat; mod sira; mod tahmin; mod veri;
pub use veri::{konum_iste, sakli_gok, yer};
use crate::{ayarlar, cekirdek::*, gok, sistem::{duvar::{self, Duvar}, medya, pencereler::{Masa, OnDurum}}};
use kart::Kart; use parca::Parca; use saat::{Saat, Tutamak}; use tahmin::Tahmin;
use std::{cell::{Cell, RefCell}, sync::Arc};
use windows::Win32::Foundation::HWND;

#[derive(Clone)]
struct Pencereler { saat: Pencere, tutamak: Pencere, golge: Pencere, kart: Pencere, tahmin: Pencere, tahmin_golge: Pencere, parca: Pencere }
thread_local! {
    static P: RefCell<Option<Pencereler>> = const { RefCell::new(None) };
    static DUVAR: RefCell<Option<Arc<Duvar>>> = const { RefCell::new(None) };
    /// (ön durum, Win+D)
    static MASA: Cell<(OnDurum, bool)> = const { Cell::new((OnDurum::Masaustu, false)) };
    static BEKLEYEN: Cell<usize> = const { Cell::new(0) };
    /// Son yerleşimin ölçeği.
    static OLCEK: Cell<f32> = const { Cell::new(0.0) };
}
/// Masaüstünde duran pencerelerimizden biri mi (saat, hava kartı)?
pub fn bizim(h: isize) -> bool { pencereler().is_some_and(|p| [&p.saat, &p.tutamak, &p.golge, &p.kart].iter().any(|x| x.no() == h)) }
fn pencereler() -> Option<Pencereler> { P.with(|p| p.borrow().clone()) }
/// Masaüstü kaplanmış ya da tam ekran bir pencerenin altında ya da oturum kilitli: hiçbir şey kendiliğinden çizilmez.
fn ortulu() -> bool { let (d, g) = MASA.get(); dongu::oturum_kilitli() || !g && matches!(d, OnDurum::Kapli | OnDurum::TamEkran) }
/// Süs hareketi yapılabilir mi: pil tasarrufunda, uzak masaüstünde, örtülüyken ve Windows'un animasyonları kapalıyken yok.
fn kipirdar(c: &Ciz) -> bool { use windows::Win32::UI::WindowsAndMessaging::*; !c.gi.sakin && ayarlar::al().canli && !dongu::pil_tasarrufu() && !ortulu() && (sinamada() || unsafe { GetSystemMetrics(SM_REMOTESESSION) } == 0) }

/// Pencereleri kurar ve gösterir; ayarları ve duvar kâğıdını kendisi izler.
pub fn kur() {
    let ac = |a: Ayar| Ayar { yer: Some((0, 0)), ..a };
    let masa = |ad: &str, gecirgen: bool| Ayar { gecirgen, ..ac(Ayar::yeni(Tur::Masaustu, ad, 100.0, 100.0)) };
    let p = || -> windows::core::Result<Pencereler> { Ok(Pencereler {
        saat: Pencere::ac(masa("Saat", true), Saat::default())?, tutamak: Pencere::ac(masa("Güneş", false), Tutamak::default())?, golge: Pencere::ac(masa("Gölge", true), Golge::default())?,
        kart: Pencere::ac(masa("Hava", false), Kart::default())?, tahmin: Pencere::ac(ac(Ayar::yeni(Tur::Panel, "14 günlük tahmin", 100.0, 100.0)), Tahmin::default())?, tahmin_golge: Pencere::ac(Ayar { gecirgen: true, ..ac(Ayar::yeni(Tur::Katman, "Gölge", 100.0, 100.0)) }, Golge { dx: 0.0, dy: 6.0, alfa: 0.36 })?, parca: Pencere::ac(ac(Ayar::yeni(Tur::Katman, "Çalan parça", 100.0, 100.0)), Parca::default())?,
    }) };
    match p() { Ok(p) => { for x in [&p.saat, &p.tutamak, &p.golge, &p.kart] { sira::bagla(x) } sira::sahiplen(&p.tahmin, &p.tahmin_golge); P.with(|x| *x.borrow_mut() = Some(p)) } Err(h) => return ayar::kaydet_satir("hata.txt", &format!("masaüstü araçları açılamadı: {h}")) }
    yerlestir();
    ayarlar::dinle(|_| birazdan(yerlestir));
    duvar::izle(|d| { DUVAR.with(|x| *x.borrow_mut() = Some(d)); murekkep() });
    medya::izle(|m| if let Some(p) = pencereler() { p.parca.ile::<Parca, _>(|v, _| v.kur(m)); parca::denetle() });
    // ekran düzeni art arda değişir: durulunca bir kez yerleş, geç oturan sürücüler için bir kez daha bak
    // Windows'un metin boyutu değişince ekran olayı gelmez, yalnız `Ayar`: pencereler eski boyunda kalıp büyüyen yazıyı kesmesin
    sistem_dinle(|o| match o { SistemOlay::Ekran | SistemOlay::Uyandi | SistemOlay::GorevCubugu => { if o == SistemOlay::Ekran { if let Some(p) = pencereler() { tahmin::kapat(&p.tahmin) } } yerlesim_iste() } SistemOlay::Ayar => { sonra(300, || if pencereler().is_some_and(|p| p.saat.olcek() != OLCEK.get()) { yerlestir() }); } SistemOlay::Gorunurluk => parca::denetle(), _ => {} });
    veri::basla();
}
/// Yerleşimi durulunca yeniler (ekran olayları yığınla gelir; bekleyen iş yenilenmez, yoksa fırtınada hiç sıra gelmez).
fn yerlesim_iste() { if BEKLEYEN.get() == 0 { BEKLEYEN.set(sonra(300, || { BEKLEYEN.set(0); yerlestir(); sonra(1500, yerlestir); })) } }

/// Pencere durumu değişti: Win+D'de öne gel, örtülünce canlandırmayı durdur, tam ekranda gizlen.
pub fn durum(m: &Masa) {
    let (eski, yeni) = (MASA.get(), (m.durum, m.masaustu));
    if eski == yeni { return }
    let once = ortulu();
    MASA.set(yeni);
    let Some(p) = pencereler() else { return };
    if eski.1 != yeni.1 {
        sirala();
        // Explorer simge penceresini biraz geç yükseltebilir
        if yeni.1 { for ms in [80, 400] { sonra(ms, || if MASA.get().1 { sirala() }); } }
    }
    if once && !ortulu() { for x in [&p.saat, &p.tutamak, &p.kart] { x.yenile() } }
    if yeni.0 == OnDurum::TamEkran && !yeni.1 { tahmin::kapat(&p.tahmin) }
    parca::denetle();
}
fn sirala() { if let Some(p) = pencereler() { sira::uygula(MASA.get().1, [&p.tutamak, &p.saat, &p.kart, &p.golge].iter().filter(|x| x.gorunur()).map(|x| x.no()).collect()) } }

/// Birincil ekrandaki yerler (DIP): saatin çizgisinin sol ucu, kartın sol üst köşesi.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Yer { cizgi: (f32, f32), kart: (f32, f32) }
fn yerler(ekran: (f32, f32), cizgi: f32, boy: f32, saat_var: bool, bar: u8) -> Yer {
    // yandaki bar dar ekranda saatin hizasına kadar uzar
    let sol = if bar == 2 { 88.0 } else { 24.0 };
    let kart_x = (ekran.0 - kart::EN - if bar == 3 { 120.0 } else { 60.0 }).max(16.0);
    let ust = 116.0;
    let y = ust + boy;
    let orta = (ekran.0 - cizgi) / 2.0;
    // geniş saat karta değmesin: sola kayar; oraya da sığmıyorsa kart alta iner
    let x = orta.min(kart_x - 32.0 - cizgi);
    if !saat_var || x >= sol { Yer { cizgi: (x.max(sol).min(orta.max(0.0)), y), kart: (kart_x, 110.0) } } else { Yer { cizgi: (orta.max(sol - 16.0), y), kart: (((ekran.0 - kart::EN) / 2.0).max(sol - 16.0), y + 72.0) } }
}
/// `ekran`: görünüyorsa Windows görev çubuğu çıkarılmış; bar onun üstünde durur. Saatin boyu: seçilen; dar ve kısa ekranda (1366×768 %150) hava kartını ekranın altına itiyorsa sığan en büyüğü.
fn sigan_boyut(ekran: (f32, f32), a: &ayarlar::Ayarlar, kart_boy: f32) -> u8 {
    let alt = ekran.1 - if a.konum == 0 { 76.0 } else { 16.0 };
    if !a.hava || a.saat_stil == 2 { return a.saat_boyut }
    (1..=a.saat_boyut).rev().find(|b| { let s = saat::olcu(a.saat_stil, *b); yerler(ekran, s.cizgi, s.boy, true, a.konum).kart.1 + kart_boy <= alt }).unwrap_or(0)
}
/// Pencereleri ayarlara ve ekrana göre yerleştirir, gösterir, gizler.
fn yerlestir() {
    let Some(p) = pencereler() else { return };
    let (a, ((ex, ey, ew, eh), c)) = (ayarlar::al(), pencere::ekran(HWND::default()));
    let o = p.saat.olcek();
    let kh = kart::boy(a.hava_dar);
    let bos = if crate::sistem::cubuk::gizli() { eh } else { c.1 + c.3 - ey };
    saat::BOYUT.set(sigan_boyut((ew as f32 / o, bos as f32 / o), &a, kh));
    let s = Saat::olcu();
    let saat_var = a.saat_stil != 2;
    let y = yerler((ew as f32 / o, eh as f32 / o), s.cizgi, s.boy, saat_var, a.konum);
    OLCEK.set(o);
    let px = |v: f32| (v * o).round() as i32;
    let koy = |p: &Pencere, x: f32, y: f32, w: f32, h: f32| p.yerlestir(ex + px(x), ey + px(y), px(w), px(h));
    if saat_var { koy(&p.saat, y.cizgi.0 - s.kenar, y.cizgi.1 - s.ust, s.cizgi + 2.0 * s.kenar, s.ust + s.alt) }
    koy(&p.kart, y.kart.0, y.kart.1, kart::EN, kh);
    koy(&p.golge, y.kart.0 - GOLGE_PAY, y.kart.1 - GOLGE_PAY, kart::EN + 2.0 * GOLGE_PAY, kh + 2.0 * GOLGE_PAY);
    murekkep();
    let l = [(&p.golge, a.hava), (&p.kart, a.hava), (&p.saat, saat_var), (&p.tutamak, saat_var)];
    for (p, v) in l { if !v { p.gizle() } else if !p.gorunur() { sira::alta(p); p.goster() } p.yenile() }
    if !a.hava { tahmin::kapat(&p.tahmin) }
    gunes_yeri();
    parca::denetle();
    sirala();
}
/// Yazı rengi: saatin arkasındaki duvar kâğıdı aydınlıksa koyu.
fn murekkep() {
    let (Some(p), Some(d)) = (pencereler(), DUVAR.with(|d| d.borrow().clone())) else { return };
    let ((x, y), o, (ex, ey, ew, eh)) = (p.saat.yer(), p.saat.olcek(), pencere::ekran(HWND::default()).0);
    let (s, ew, eh) = (Saat::olcu(), ew as f32, eh as f32);
    let bolge = |ust: f32, boy: f32| d.parlaklik(kutu(((x - ex) as f32 + s.kenar * o) / ew, ((y - ey) as f32 + ust * o) / eh, s.cizgi * o / ew, boy * o / eh));
    let (ust, alt) = (bolge(s.ust - s.boy, s.boy), bolge(s.ust + 9.0, s.yazi * 1.5));
    p.saat.ile::<Saat, _>(|v, _| { v.zemin(ust, alt, d.renk); v.arka = Some((d, [(x - ex) as f32 / ew, (y - ey) as f32 / eh, o / ew, o / eh])) });
    p.saat.yenile();
}
/// Güneş yer değiştirdi: tutamağı üstüne koy, kartın gölgesini ondan uzağa düşür.
fn gunes_yeri() {
    let Some(p) = pencereler() else { return };
    let o = p.saat.olcek();
    let g = gok::simdi();
    let (sx, sy) = p.saat.yer();
    let var = p.saat.gorunur();
    let (m, r) = p.saat.ile::<Saat, _>(|v, _| v.gunes(&g)).unwrap_or_default();
    let (gx, gy) = (sx as f32 + m.0 * o, sy as f32 + m.1 * o);
    if var && !p.tutamak.ile::<Tutamak, _>(|v, _| v.cekiyor).unwrap_or(false) { let b = (r + 10.0).max(22.0) * o; let (x, y, w) = ((gx - b).round() as i32, (gy - b).round() as i32, (2.0 * b) as i32); if (p.tutamak.yer(), p.tutamak.boyut_px()) != ((x, y), (w, w)) { p.tutamak.yerlestir(x, y, w, w) } }
    let ((kx, ky), (kw, kh)) = (p.kart.yer(), p.kart.boyut_px());
    // saat gizliyse ışık bardaki yolundadır
    let e = pencere::ekran(HWND::default()).0;
    let (ix, iy) = if var { (gx, gy) } else { (e.0 as f32 + e.2 as f32 * g.yol, e.1 as f32 + e.3 as f32 * (0.7 - 0.7 * g.tirmanis)) };
    let (dx, dy) = (kx as f32 + kw as f32 / 2.0 - ix, ky as f32 + kh as f32 / 2.0 - iy);
    let (u, n) = ((dx * dx + dy * dy).sqrt().max(1.0), 4.0 + 10.0 * (1.0 - g.tirmanis));
    let bulut = veri::al().0.and_then(|h| h.anlik(gok::unix())).map_or(0.0, |s| s.bulut);
    let y = Golge { dx: dx / u * n, dy: dy / u * n, alfa: 0.36 * (1.0 - 0.6 * bulut) };
    if p.golge.ile::<Golge, _>(|v, _| std::mem::replace(v, y) != y) == Some(true) { p.golge.yenile() }
}
/// Zaman ilerledi: bulut, güneş, gölge.
fn isik_ilerledi() { veri::goge_ver(); gunes_yeri(); }
/// Masanın saati elle kaydı: vurgu rengi de o saatin ışığından gelsin.
fn masa_kaydi() { ayarlar::uygula(); isik_ilerledi(); }

/// Kartın gölgesi: kendi geçirgen penceresinde, çünkü kartın penceresi kartın kendisi kadardır (yanına tıklayan masaüstüne tıklar).
const GOLGE_PAY: f32 = 34.0;
#[derive(Clone, Copy, Default, PartialEq)]
struct Golge { dx: f32, dy: f32, alfa: f32 }
impl Gorunum for Golge {
    fn ciz(&mut self, c: &mut Ciz) {
        // çekirdeğin gölge dokusunun altı boştur (gövde hep üstündedir); burada gölge gövdeden kaydığı için içi dolu olmalı
        let (k, y) = (c.alan.ic(GOLGE_PAY).kay(self.dx, self.dy), 18.0);
        let (mut once, adim) = (0.0, 18);
        for i in 1..=adim { let q = i as f32 / adim as f32; let a = self.alfa * q * q * (3.0 - 2.0 * q); c.dolgu(k.ic(-y + 2.0 * y * (q - 0.5 / adim as f32)), kart::KOSE + y * (1.0 - 1.4 * q), Renk::SIYAH.alfa(1.0 - (1.0 - a) / (1.0 - once))); once = a }
    }
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    use crate::cekirdek::{sahne::{self, Sahne}, sinama_baslat};
    use std::path::Path;
    use veri::Hava;
    // 2026-12-23 00:00 UTC; İstanbul +3
    const G: i64 = 1_797_984_000;
    pub const EKRAN: (u32, u32) = (1920, 1080);

    /// 14 günlük örnek veri: saat başı değerler gün içinde inip çıkar.
    pub fn ornek(kod: u16, bulut: u32, derece: f32) -> Hava {
        let gun = |i: i64| { let (g, a) = if 22 + i <= 31 { (22 + i, 12) } else { (22 + i - 31, 1) }; format!("{}-{a:02}-{g:02}", if a == 12 { 2026 } else { 2027 }) };
        let kodlar = [2u16, kod, 61, 80, 3, 1, 0, 0, 2, 71, 73, 3, 95, 45, 1];
        let en_cok = [11.0, 13.6, 10.2, 8.4, 7.9, 9.5, 12.8, 14.1, 11.7, 3.6, 1.2, 4.9, 8.8, 9.1, 10.4];
        let (mut s, mut d, mut k, mut b, mut y) = (vec![], vec![], vec![], vec![], vec![]);
        for i in 0..15 { for h in 0..24 { s.push(format!("\"{}T{h:02}:00\"", gun(i))); let (e, a): (f32, f32) = (en_cok[i as usize], (5 + i % 4) as f32 / 1.9); d.push(format!("{:.1}", e - a + a * ((h as f32 - 9.0) / 24.0 * std::f32::consts::TAU).sin().max(-0.9))); let kk = if i == 1 && h >= 20 { 61 } else { kodlar[i as usize] }; k.push(kk.to_string()); b.push(if kk == 0 { "5".into() } else if i == 1 { bulut.to_string() } else { "70".into() }); y.push(if kk >= 51 { "80" } else { "10" }.to_string()) } }
        let l = |f: &dyn Fn(usize) -> String| (0..15).map(f).collect::<Vec<_>>().join(",");
        let j = format!(r#"{{"utc_offset_seconds":10800,"current":{{"time":"2026-12-23T15:00","temperature_2m":{derece},"weather_code":{kod},"cloud_cover":{bulut}}},"hourly":{{"time":[{}],"temperature_2m":[{}],"weather_code":[{}],"cloud_cover":[{}],"precipitation_probability":[{}]}},"daily":{{"time":[{}],"weather_code":[{}],"temperature_2m_max":[{}],"temperature_2m_min":[{}],"precipitation_probability_max":[{}],"precipitation_sum":[{}],"wind_speed_10m_max":[{}],"wind_direction_10m_dominant":[{}],"sunrise":[{}],"sunset":[{}]}}}}"#,
            s.join(","), d.join(","), k.join(","), b.join(","), y.join(","), l(&|i| format!("\"{}\"", gun(i as i64))), l(&|i| kodlar[i].to_string()), l(&|i| en_cok[i].to_string()), l(&|i| (en_cok[i] - 5.0 - (i % 4) as f32).to_string()),
            l(&|i| [10, 85, 90, 75, 20, 5, 0, 0, 15, 60, 80, 25, 95, 10, 0][i].to_string()), l(&|i| [0.0, 6.4, 12.8, 5.1, 0.0, 0.0, 0.0, 0.0, 0.0, 3.2, 8.0, 0.1, 21.0, 0.0, 0.0][i].to_string()), l(&|i| (8 + (i * 7) % 31).to_string()), l(&|i| ((i * 47) % 360).to_string()), l(&|i| format!("\"{}T08:25\"", gun(i as i64))), l(&|i| format!("\"{}T17:39\"", gun(i as i64))));
        let mut h = Hava::coz(&j).expect("örnek");
        h.yer.ad = "İstanbul".into(); h.yer.enlem = 41.01; h.yer.boylam = 28.98;
        h
    }
    /// Masanın saatini, havayı ve ayarları kurar; duvar kâğıdı `gok` renklerinden çizilir.
    pub fn kur_(saat: f64, hava: Option<Hava>, duvar: ([u32; 3], u32), f: impl FnOnce(&mut ayarlar::Ayarlar)) -> sahne::Masa {
        sinama_baslat();
        gok::kaydir(0);
        let t = G + ((saat - 3.0) * 3600.0) as i64;
        gok::ani_sabitle(Some(t));
        if pencereler().is_none() { kur() }
        ayarlar::degistir(|a| { *a = Default::default(); a.duvar = Renk::h(duvar.0[1]); f(a) });
        let m = sahne::Masa::yeni(EKRAN.0, EKRAN.1, duvar.0.map(Renk::h), Renk::h(duvar.1));
        if let Some(mut h) = hava { h.an = t; veri::koy(Ok(h)) } else { veri::sifirla() }
        DUVAR.with(|d| *d.borrow_mut() = Some(Arc::new(Duvar::yeni(resim::kucult(&m.goruntu(), 320, 180).unwrap()))));
        durum(&Masa::default());
        ayarlar::uygula();
        yerlestir(); dongu::pompala(5); yerlestir(); dongu::pompala(5);
        m
    }
    pub const AYDINLIK: ([u32; 3], u32) = ([0x88B7DA, 0xB9D5E6, 0xDDE9EE], 0x4F7B79);
    pub const KOYU: ([u32; 3], u32) = ([0x2A2E5E, 0x7A5573, 0xB87468], 0x2A2340);
    pub const GECE: ([u32; 3], u32) = ([0x070916, 0x0E1330, 0x141B40], 0x0A0F22);
    /// Bütün masaüstü pencerelerini duvar kâğıdının üstünde birleştirir.
    pub fn koy(m: &mut sahne::Masa) { let p = pencereler().unwrap(); for x in [&p.golge, &p.kart, &p.saat, &p.tutamak, &p.tahmin_golge, &p.tahmin, &p.parca] { if x.gorunur() { for _ in 0..3 { x.ciz_kare() } m.koy(x); } } }
    pub fn resimle(mut m: sahne::Masa, ad: &str) { koy(&mut m); m.kaydet(Path::new(&format!("target/masaustu/{ad}.png"))) }

    #[test] fn gorunumler() {
        for (ad, saat, w, h) in [("sabah", 8.85, KOYU, ornek(2, 40, 7.4)), ("ogle", 13.0, AYDINLIK, ornek(1, 25, 12.6)), ("aksam", 17.2, KOYU, ornek(3, 80, 9.8)), ("gece", 22.0, GECE, ornek(0, 5, 6.1))] { resimle(kur_(saat, Some(h), w, |_| {}), ad) }
    }
    /// Günün her saati, dar ve geniş rakamlarla: güneş ve ay rakamların arkasından geçerken hiçbir rakam okunmaz olmamalı (gözle bakılır).
    #[test] fn saat_gun_boyu() {
        let (w, h) = (640, 290);
        for (ad, stil) in [("ufuk", 0u8), ("kalin", 1), ("saniyeli", 3)] {
            let mut m = sahne::Masa::yeni(4 * w, 6 * h, [Renk::h(0x2A2E5E), Renk::h(0x7A5573), Renk::h(0x7A5573)], Renk::h(0x7A5573));
            for i in 0..24u32 {
                // 11:11 dar, 20:00 geniş; ay ve güneş yolun her yerinde
                let dk = [11.0, 0.0, 47.0, 28.0][i as usize % 4];
                kur_(i as f64 + dk / 60.0 + 0.002, None, KOYU, |a| { a.saat_stil = stil; a.saat_boyut = 0; a.hava = false });
                kosede(&pencereler().unwrap().saat, &mut m, (i % 4) as i32 * w as i32 + 2, (i / 4) as i32 * h as i32 + 4);
            }
            m.kaydet(Path::new(&format!("target/masaustu/gun-{ad}.png")));
        }
    }
    /// Ayın çizilen parlak yanı, hesaplanan eğimin yönündedir (dikey saatte ay rakamların solunda, açıkta).
    #[test] fn ay_egimiyle_cizilir() {
        for (gun, saat) in [(18.0, 20.5), (23.0, 20.5), (26.0, 20.5), (42.0, 20.5)] {
            let _m = kur_(saat + 24.0 * gun, None, GECE, |a| { a.saat_stil = 5; a.saat_boyut = 1; a.hava = false });
            gok::kur((41.01, 28.98), 0.0); ayarlar::uygula();
            let p = pencereler().unwrap(); for _ in 0..3 { p.saat.ciz_kare() }
            let (((mx, my), r), im) = (p.saat.ile::<saat::Saat, _>(|v, _| v.gunes(&gok::simdi())).unwrap(), p.saat.goruntu().unwrap());
            let o = saat::Saat::olcu(); let q = im.en as f32 / (o.cizgi + 2.0 * o.kenar); let (mx, my, r) = (mx * q, my * q, r * q); // pencere ekran ölçeğinde
            let (mut x, mut y) = (0.0f32, 0.0f32);
            for j in 0..im.boy { for i in 0..im.en { let (dx, dy) = (i as f32 + 0.5 - mx, j as f32 + 0.5 - my); if dx * dx + dy * dy < r * r * 0.9 { let k = im.veri[((j * im.en + i) * 4) as usize] as f32; x += dx * k; y += dy * k } } }
            let (cizilen, hesap) = (y.atan2(x).to_degrees(), gok::ay_egimi(41.01, 28.98, gok::unix()));
            assert!(((cizilen - hesap + 540.0).rem_euclid(360.0) - 180.0).abs() < 15.0, "{gun}: çizilen {cizilen}, hesap {hesap}");
        }
    }
    /// Işık rakamın arkasındayken rakam mürekkebini yitirmez: aynı an, güneşi / ayı başka yerde olan bir konumla aynı sayıda mürekkep pikseli verir
    /// (eskiden diskin önündeki parça koyu siluet oluyor, 22:00'de ikinci "2" kırık görünüyordu).
    #[test] fn isik_rakami_bozmaz() {
        for (saat, stil) in [(22.0, 0u8), (22.0, 1), (3.47, 0), (10.78, 0), (15.47, 3), (17.0, 3)] {
            let murekkep = |boylam: f64| {
                let _m = kur_(saat, None, KOYU, |a| { a.saat_stil = stil; a.saat_boyut = 0; a.hava = false });
                gok::kur((41.0, boylam), 0.0); ayarlar::uygula();
                let p = pencereler().unwrap(); for _ in 0..3 { p.saat.ciz_kare() }
                let r = p.saat.goruntu().unwrap();
                // saniye sayılmaz: ışık arkasındayken bilerek beyazlar
                let sag = if stil == 3 { r.en as usize * 5 / 7 } else { r.en as usize };
                r.veri.chunks_exact(4).take((r.en * (r.boy * 2 / 3)) as usize).enumerate().filter(|(i, p)| i % (r.en as usize) < sag && p.iter().all(|k| *k >= 250)).count()
            };
            let (burada, l) = (murekkep(29.0), [60.0, 90.0, 120.0, -30.0, -90.0].map(murekkep));
            let en = *l.iter().max().unwrap();
            assert!(en > 2000 && burada * 1000 >= en * 995, "saat {saat} biçim {stil}: {burada} / {en}");
        }
        gok::kur(gok::VARSAYILAN, 0.0);
    }
    #[test] fn sahneler() {
        // kartın bütün gökleri tek resimde: açık, parçalı, bulutlu, sis, çiseleme, yağmur, kar, fırtına x öğle, akşam, gece
        let mut m = sahne::Masa::yeni(8 * 510, 4 * 420, [Renk::h(0x3A4250); 3], Renk::h(0x3A4250));
        for (j, saat) in [8.7, 13.0, 17.4, 23.0].into_iter().enumerate() { for (i, (kod, b)) in [(0u16, 0u32), (2, 40), (3, 95), (45, 90), (53, 80), (63, 90), (73, 90), (95, 100)].into_iter().enumerate() {
            kur_(saat, Some(ornek(kod, b, 9.0)), KOYU, |a| a.saat_stil = if j == 1 { 2 } else { 0 });
            let p = pencereler().unwrap(); p.kart.ciz_kare(); m.resim(&p.kart.goruntu().unwrap(), i as i32 * 510 + 15, j as i32 * 420 + 15);
        } }
        m.kaydet(Path::new("target/masaustu/gokler.png"));
    }
    fn kosede(x: &Pencere, m: &mut sahne::Masa, i: i32, j: i32) { x.ciz_kare(); m.resim(&x.goruntu().unwrap(), i, j) }
    #[test] fn bicimler() {
        for (ad, saat, w) in [("aydinlik", 10.16, AYDINLIK), ("koyu", 16.9, KOYU), ("gece", 1.63, GECE)] {
            let mut m = sahne::Masa::yeni(3 * 1060, 2 * 620, [Renk::h(w.0[0]), Renk::h(w.0[1]), Renk::h(w.0[1])], Renk::h(w.0[1]));
            for (i, stil) in [0u8, 1, 3, 4, 5, 6].into_iter().enumerate() { kur_(saat, Some(ornek(2, 30, 9.0)), w, |a| { a.saat_stil = stil; a.hava = i % 2 == 0 }); kosede(&pencereler().unwrap().saat, &mut m, (i % 3) as i32 * 1060 + 60, (i / 3) as i32 * 620 + 60) }
            m.kaydet(Path::new(&format!("target/masaustu/bicim-{ad}.png")));
        }
    }
    #[test] fn boyutlar() {
        for b in [0u8, 2] { resimle(kur_(9.7, Some(ornek(3, 70, 9.0)), KOYU, |a| { a.saat_boyut = b; a.hava_dar = b == 0; a.saat_stil = if b == 0 { 0 } else { 3 } }), &format!("boyut-{b}")) }
        // gizli: ne saat ne tutamak; kart güneşi kendisi gösterir
        let m = kur_(13.0, Some(ornek(0, 0, 9.0)), KOYU, |a| a.saat_stil = 2); let p = pencereler().unwrap(); assert!(!p.saat.gorunur() && !p.tutamak.gorunur() && p.kart.gorunur()); resimle(m, "gizli");
        kur_(13.0, None, KOYU, |a| a.hava = false); assert!(p.saat.gorunur() && !p.kart.gorunur() && !p.golge.gorunur());
        // karanlık duvarda ak, aydınlıkta koyu yazı; arada kalınca değişmez
        let mut s = Saat::default(); for (l, k) in [(0.7, true), (0.5, true), (0.4, false), (0.5, false)] { s.zemin((l, 0.1), (1.0 - l, 0.1), Renk::BEYAZ); assert_eq!(s.koyu_mu().0, k) }
        s.zemin((0.8, 0.1), (0.3, 0.1), Renk::BEYAZ); assert_eq!(s.koyu_mu(), (true, false)); // açık gökyüzünün altında koyu kaya
    }
    #[test] fn tahmin_paneli() {
        for (ad, saat, w) in [("ogle", 13.0, AYDINLIK), ("gece", 22.0, GECE)] {
            let m = kur_(saat, Some(ornek(2, 40, 12.6)), w, |_| {});
            let p = pencereler().unwrap();
            let s = Sahne { p: p.kart.clone() };
            s.tikla("Hava: 13°"); assert!(p.tahmin.gorunur(), "karta tıklayınca açılır");
            s.tikla("Hava: 13°"); assert!(p.tahmin.gorunur(), "çift tıklama açıp kapatmaz"); dongu::zaman_ileri(600.0);
            let t = Sahne { p: p.tahmin.clone() }; t.durul();
            assert!(p.tahmin.yer().0 + p.tahmin.boyut_px().0 < p.kart.yer().0, "kartın solunda");
            if ad == "ogle" { t.tikla("Pazartesi, 28 Aralık"); t.fare(5.0, 5.0) }
            resimle(m, &format!("tahmin-{ad}"));
            t.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT); t.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_END); t.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_LEFT);
            assert_eq!(p.tahmin.ile::<Tahmin, _>(|v, _| v.secili()), Some(12));
            if ad == "ogle" { t.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE) } else { s.tikla("Hava: 13°") }
            t.durul(); assert!(!p.tahmin.gorunur(), "Esc ya da ikinci tıklama kapatır");
        }
        // veri yokken
        let m = kur_(13.0, None, KOYU, |_| {}); let p = pencereler().unwrap(); veri::koy(Err(veri::Hata::Baglanti));
        tahmin::degistir(); dongu::pompala(5); assert!(Sahne { p: p.tahmin.clone() }.var("Yeniden dene")); resimle(m, "tahmin-yok"); tahmin::kapat(&p.tahmin);
    }
    #[test] fn kart_halleri() {
        let mut m = sahne::Masa::yeni(3 * 510, 2 * 420, [Renk::h(0x7A5573); 3], Renk::h(0x7A5573));
        let p = || pencereler().unwrap();
        let ad = || { let s = Sahne { p: p().kart.clone() }; s.durul(); s.adlar() };
        kur_(13.0, None, KOYU, |_| {}); assert!(ad().iter().any(|a| a.contains("alınıyor"))); kosede(&p().kart, &mut m, 15, 15);
        veri::koy(Err(veri::Hata::Baglanti)); assert!(ad().iter().any(|a| a.contains("Yeniden dene"))); kosede(&p().kart, &mut m, 525, 15);
        kur_(13.0, None, KOYU, |a| a.sehir = "Atlantis".into()); veri::koy(Err(veri::Hata::SehirYok)); kosede(&p().kart, &mut m, 1035, 15);
        let istenen = std::rc::Rc::new(RefCell::new(vec![])); let i2 = istenen.clone(); crate::kabuk::isleyen(move |k| i2.borrow_mut().push(k));
        Sahne { p: p().kart.clone() }.tikla("Şehir bulunamadı"); assert_eq!(*istenen.borrow(), [crate::kabuk::Komut::Ayarlar]);
        // eski veri: kart o saatin tahminini gösterir, ne kadar eski olduğunu söyler
        kur_(20.5, Some(ornek(2, 40, 12.6)), KOYU, |_| {}); let mut h = ornek(2, 40, 12.6); h.an = G + 9 * 3600; veri::koy(Ok(h)); veri::koy(Err(veri::Hata::Baglanti)); kosede(&p().kart, &mut m, 15, 435);
        kur_(9.0, Some(ornek(61, 90, -12.0)), KOYU, |a| a.hava_dar = true); kosede(&p().kart, &mut m, 525, 435);
        // daralt / genişlet: tahmini açmaz, ayara yazılır
        Sahne { p: p().kart.clone() }.tikla("Genişlet"); assert!(!ayarlar::al().hava_dar && !p().tahmin.gorunur() && p().kart.boyut().1 == kart::boy(false));
        Sahne { p: p().kart.clone() }.tikla("Daralt"); assert!(ayarlar::al().hava_dar); assert!((p().kart.boyut().1 - kart::boy(true)).abs() < 1.0);
        // günlerce çevrimdışı: son saat de geçince kart boş gövdeyle kalmaz, daralır
        kur_(13.0, Some(ornek(2, 40, 12.6)), KOYU, |_| {}); assert!(p().kart.boyut().1 > 200.0); gok::ani_sabitle(Some(G + 40 * 86_400)); p().kart.ciz_kare(); dongu::pompala(5); assert!(p().kart.boyut().1 < 120.0);
        kur_(9.0, None, KOYU, |a| a.hava_dar = true); veri::koy(Err(veri::Hata::Sunucu)); kosede(&p().kart, &mut m, 1035, 435);
        m.kaydet(Path::new("target/masaustu/kart-halleri.png"));
    }
    #[test] fn gunesi_cek() {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let m = kur_(13.0, Some(ornek(2, 40, 12.6)), KOYU, |_| {});
        let p = pencereler().unwrap();
        let t = Sahne { p: p.tutamak.clone() };
        let (b, o) = (p.tutamak.boyut().0 / 2.0, p.tutamak.olcek());
        // tutamak güneşin üstünde
        let ((x, y), _) = p.saat.ile::<Saat, _>(|v, _| v.gunes(&gok::simdi())).unwrap();
        let ((tx, ty), (sx, sy)) = (p.tutamak.yer(), p.saat.yer());
        assert!((tx as f32 + b * o - sx as f32 - x * o).abs() < 2.0 && (ty as f32 + b * o - sy as f32 - y * o).abs() < 2.0);
        // sağa çek: masa ileri gider, tutamak yerinde kalır, hava o saatin havası olur
        t.bas(Dugme::Sol, b, b);
        for i in 1..=10 { t.fare(b + 16.0 * i as f32, b + 4.0) }
        let k = gok::kayma(); assert!((7200..18000).contains(&k), "{k}"); assert_eq!(p.tutamak.yer(), (tx, ty));
        dongu::pompala(5); resimle(m, "cekilen-gunes");
        t.birak(Dugme::Sol, b + 160.0, b + 4.0); dongu::pompala(10); for _ in 0..3 { p.saat.ciz_kare(); dongu::pompala(3) }
        assert_eq!(gok::kayma(), 0, "bırakınca döner");
        // hareketliyken yaylanarak döner ve durulur
        p.saat.girdi(|g| g.sakin = false);
        t.bas(Dugme::Sol, b, b); for i in 1..=4 { t.fare(b - 16.0 * i as f32, b) } assert!(gok::kayma() < -3000);
        t.olay(Olay::Birak { d: Dugme::Sol, x: b - 64.0, y: b }); // `t.birak` yüklü bilgisayarda bütün dönüşü saymadan çizip bitirir
        // `pompala` değil: yüklü bilgisayarda dönüşün hepsini tek çağrıda, gerçek zamanda oynatır
        let mut kare = 0; while gok::kayma() != 0 && kare < 400 { let e = gok::kayma().abs(); dongu::zaman_ileri(16.0); p.saat.ciz_kare(); dongu::isle(); assert!(gok::kayma().abs() <= e, "taşmaz"); kare += 1 }
        assert!((2..160).contains(&kare), "{kare} kare"); p.saat.girdi(|g| g.sakin = true);
        // klavye ve teker: 15 dakikalık adımlar; Esc döndürür
        for _ in 0..4 { t.t(VK_RIGHT) } t.t(VK_LEFT); assert_eq!(gok::kayma(), 45 * 60); t.t(VK_ESCAPE); p.saat.ciz_kare(); dongu::pompala(5); assert_eq!(gok::kayma(), 0);
        t.tekerle(b, b, -1.0); assert_eq!(gok::kayma(), -15 * 60); p.tutamak.ile::<Tutamak, _>(|v, p| { v.olay(&Olay::FareCikti, p) }); dongu::pompala(5); p.saat.ciz_kare(); dongu::pompala(5); assert_eq!(gok::kayma(), 0);
    }
    #[test] fn parca_seridi() {
        let kapak = { let mut v = vec![]; for y in 0..96u32 { for x in 0..96u32 { let d = ((x as f32 - 60.0).powi(2) + (y as f32 - 36.0).powi(2)).sqrt(); let r = if d < 22.0 { Renk::h(0xF6C667) } else { Renk::h(0x3B2C6B).karis(Renk::h(0xD96C5F), y as f32 / 96.0) }; v.extend([(r.b * 255.0) as u8, (r.g * 255.0) as u8, (r.r * 255.0) as u8, 255]) } } Resim::yeni(96, 96, v) };
        let md = |b: &str, s: &str, cal: bool, k: bool| Some(medya::MedyaDurum { baslik: b.into(), sanatci: s.into(), kapak: k.then(|| kapak.clone()), caliyor: cal, konum: 84.0, sure: 241.0, an: zaman() });
        let m = kur_(17.2, Some(ornek(2, 40, 12.6)), KOYU, |_| {});
        let p = pencereler().unwrap();
        let ver = |m| { p.parca.ile::<Parca, _>(|v, _| v.kur(m)); parca::denetle(); dongu::pompala(5) };
        ver(None); assert!(!p.parca.gorunur(), "bir şey çalmıyorken yok");
        p.parca.ile::<Parca, _>(|v, _| *v = Parca::default()); ver(md("Dünden kalan sekme", "", false, false)); assert!(!p.parca.gorunur(), "açılışta zaten duraklatılmış olan gösterilmez");
        ver(md("Uzun İnce Bir Yoldayım", "Âşık Veysel", true, true)); assert!(p.parca.gorunur()); resimle(m, "parca");
        let mut g = sahne::Masa::yeni(1300, 560, [Renk::h(0xDDE9EE); 3], Renk::h(0xDDE9EE));
        let mut koy = |i: i32, j: i32| kosede(&p.parca, &mut g, i * 640 + 20, j * 60 + 20);
        koy(0, 0); ver(md("Bir", "", true, false)); koy(1, 0);
        ver(md("Çok uzun adı olan bir konser kaydı, ikinci bölüm (yeniden düzenlenmiş)", "Senfoni Orkestrası ve Korosu", true, false)); koy(0, 1);
        let s = Sahne { p: p.parca.clone() };
        s.fare(200.0, 12.0); s.durul(); koy(0, 2);
        for a in ["Önceki parça", "Duraklat", "Sonraki parça", "Parçanın yeri"] { assert!(s.var(a), "{a}") }
        ver(md("Uzun İnce Bir Yoldayım", "Âşık Veysel", false, true)); assert!(s.var("Oynat")); koy(1, 2);
        let mut c = md("Radyo", "", true, false); if let Some(c) = &mut c { c.sure = 0.0 } ver(c); assert!(!s.var("Parçanın yeri"), "canlı yayında sarma yok"); koy(0, 5);
        g.kaydet(Path::new("target/masaustu/parca-halleri.png"));
        // imleç çekilince kısa süre sonra kapanır
        s.fare(-50.0, -50.0); s.zaman_ileri(400.0); s.durul(); assert!(!s.var("Oynat") && !s.var("Duraklat"));
        // tam ekranda, kaplanmış pencerede ve ayardan kapatılınca gizlenir; Win+D'de görünür
        let d = |d, g| { durum(&Masa { durum: d, masaustu: g, ..Default::default() }); dongu::pompala(3); p.parca.gorunur() };
        assert!(d(OnDurum::Normal, false) && !d(OnDurum::Kapli, false) && d(OnDurum::Kapli, true) && !d(OnDurum::TamEkran, false) && d(OnDurum::Masaustu, false));
        ayarlar::degistir(|a| a.parca = false); dongu::pompala(5); assert!(!p.parca.gorunur()); ayarlar::degistir(|a| a.parca = true); dongu::pompala(5); assert!(p.parca.gorunur());
        // duraklatılan bir dakika sonra çekilir
        ver(md("Radyo", "", false, false)); assert!(p.parca.gorunur()); dongu::zaman_ileri(61_000.0); dongu::pompala(5); assert!(!p.parca.gorunur()); ver(None);
    }
    /// Masaüstünün her penceresi, her durumda (veri var / yok / hata, imleç üstünde, panel açık, parça çalarken) kısa sürede durulur: boşta kare çizilmez.
    #[test] fn her_hal_durulur() {
        let dur = |p: &Pencere, ne: &str| { let d = Sahne { p: p.clone() }.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ne}: {d:?}") };
        let hepsi = |ne: &str| { let p = pencereler().unwrap(); for (x, ad) in [(&p.saat, "saat"), (&p.tutamak, "tutamak"), (&p.golge, "gölge"), (&p.kart, "kart"), (&p.tahmin_golge, "tahmin gölgesi"), (&p.tahmin, "tahmin"), (&p.parca, "parça")] { if x.gorunur() { dur(x, &format!("{ne}: {ad}")); let s = Sahne { p: x.clone() }; s.fare(40.0, 30.0); dur(x, &format!("{ne}: {ad}, imleç üstünde")); s.fare(-9.0, -9.0); x.ile::<Kart, _>(|v, p| v.olay(&Olay::FareCikti, p)); dur(x, &format!("{ne}: {ad}, imleç çekilince")) } } };
        for stil in 0..=6u8 { for saat in [13.0, 22.0] { kur_(saat, Some(ornek(95, 90, 12.6)), KOYU, |a| a.saat_stil = stil); hepsi(&format!("biçim {stil}, saat {saat}")) } }
        // hava: alınıyor, hata, şehir yok, eski veri, kısa kart
        kur_(13.0, None, KOYU, |_| {}); hepsi("veri yok");
        for h in [veri::Hata::Baglanti, veri::Hata::Sunucu, veri::Hata::SehirYok] { veri::koy(Err(h)); dongu::pompala(3); hepsi(&format!("{h:?}")) }
        kur_(20.5, Some(ornek(2, 40, 12.6)), KOYU, |a| a.hava_dar = true); let mut h = ornek(2, 40, 12.6); h.an = G + 9 * 3600; veri::koy(Ok(h)); veri::koy(Err(veri::Hata::Baglanti)); dongu::pompala(3); hepsi("eski veri, kısa kart");
        // tahmin paneli: açık, gün seçilince, veri yokken
        kur_(13.0, Some(ornek(2, 40, 12.6)), AYDINLIK, |_| {}); let p = pencereler().unwrap();
        tahmin::degistir(); dongu::pompala(5); assert!(p.tahmin.gorunur()); hepsi("tahmin açık");
        let t = Sahne { p: p.tahmin.clone() }; t.tikla("Pazartesi, 28 Aralık"); dur(&p.tahmin, "gün seçilince"); t.t(windows::Win32::UI::Input::KeyboardAndMouse::VK_END); dur(&p.tahmin, "son gün");
        veri::koy(Err(veri::Hata::Baglanti)); veri::sifirla(); dongu::pompala(3); hepsi("tahmin, veri yok"); tahmin::kapat(&p.tahmin); dongu::pompala(5);
        // çalan parça: ince, açık, duraklatılmış
        let md = |cal: bool| Some(medya::MedyaDurum { baslik: "Uzun İnce Bir Yoldayım".into(), sanatci: "Âşık Veysel".into(), kapak: None, caliyor: cal, konum: 84.0, sure: 241.0, an: zaman() });
        kur_(17.2, Some(ornek(2, 40, 12.6)), KOYU, |_| {}); let p = pencereler().unwrap();
        for cal in [true, false] { p.parca.ile::<Parca, _>(|v, _| v.kur(md(cal))); parca::denetle(); dongu::pompala(5); assert!(p.parca.gorunur()); dur(&p.parca, "parça ince"); let s = Sahne { p: p.parca.clone() }; s.fare(200.0, 12.0); dur(&p.parca, "parça açık"); s.fare(-50.0, -50.0); s.zaman_ileri(400.0); dur(&p.parca, "parça kapanınca") }
        p.parca.ile::<Parca, _>(|v, _| v.kur(None)); parca::denetle(); dongu::pompala(5);
    }
    #[test] fn sahne_kipirdar_ve_durulur() {
        kur_(13.0, Some(ornek(95, 90, 12.6)), KOYU, |_| {});
        let k = pencereler().unwrap().kart;
        let s = Sahne { p: k.clone() };
        let hal = || k.ile::<Kart, _>(|v, _| v.hali()).unwrap();
        s.fare(100.0, 120.0); assert!(!hal().0, "Windows'un animasyonları kapalıyken kıpırdamaz");
        s.fare(-9.0, -9.0); k.ile::<Kart, _>(|v, p| v.olay(&Olay::FareCikti, p)); k.girdi(|g| g.sakin = false);
        s.fare(100.0, 120.0); assert!(hal().0);
        for _ in 0..130 { dongu::zaman_ileri(40.0); k.ciz_kare() }
        let (surer, yol) = hal(); assert!(!surer && (yol - 5.0).abs() < 0.3, "beş saniyede durulur: {yol}");
        k.girdi(|g| g.sakin = true); s.fare(-9.0, -9.0);
    }
    #[test] fn ortulunce_durur() {
        kur_(13.0, Some(ornek(2, 40, 12.6)), KOYU, |_| {});
        for (d, g, o) in [(OnDurum::Normal, false, false), (OnDurum::Kapli, false, true), (OnDurum::TamEkran, false, true), (OnDurum::Kapli, true, false)] { durum(&Masa { durum: d, masaustu: g, ..Default::default() }); assert_eq!(ortulu(), o) }
        durum(&Masa::default());
    }
    /// Kart hiçbir ekranda alttan taşmaz: 1366×768 %150'de büyük saat onu ekranın dışına itiyordu.
    #[test] fn kart_ekranda() {
        // son ikisi: Windows görev çubuğu da görünür (48 DIP)
        for ekran in [(1366.0, 768.0), (1093.0, 614.0), (911.0, 512.0), (960.0, 540.0), (1097.0, 617.0), (1024.0, 640.0), (1080.0, 1920.0), (911.0, 464.0), (1093.0, 566.0)] { for stil in [0, 1, 3, 4, 5, 6] { for boyut in 0..3 { for (konum, kh) in [(0, 88.0), (0, 256.0), (2, 256.0)] {
            let a = ayarlar::Ayarlar { saat_stil: stil, saat_boyut: boyut, konum, ..Default::default() };
            let s = saat::olcu(stil, sigan_boyut(ekran, &a, kh)); let y = yerler(ekran, s.cizgi, s.boy, true, konum);
            assert!(y.kart.1 + kh <= ekran.1 - if konum == 0 { 76.0 } else { 16.0 }, "{ekran:?} stil {stil} boy {boyut} konum {konum} kart {kh}: {y:?}");
        } } } }
        assert_eq!(sigan_boyut((1280.0, 720.0), &ayarlar::Ayarlar { saat_boyut: 2, ..Default::default() }, 256.0), 2, "sığan saat küçülmez");
    }
    #[test] fn yerlesim() {
        let o = saat::olcu(0, 1);
        let y = yerler((1536.0, 864.0), o.cizgi, o.boy, true, 0);
        assert!((y.cizgi.0 + o.cizgi / 2.0 - 768.0).abs() < 1.0 && y.kart == (1536.0 - kart::EN - 60.0, 110.0), "geniş ekranda saat ortada: {y:?}");
        assert_eq!(yerler((1280.0, 720.0), o.cizgi, o.boy, true, 3).kart.0, 1280.0 - kart::EN - 120.0, "sağdaki bara yer bırakır");
        for en in [640.0, 768.0, 1024.0, 1093.0, 1366.0, 1920.0, 3840.0] { for b in 0..3 { for s in [0, 3, 4, 5, 6] {
            let o = saat::olcu(s, b);
            let y = yerler((en, 700.0), o.cizgi, o.boy, true, 0);
            let yanyana = y.cizgi.0 + o.cizgi + 24.0 <= y.kart.0; let altalta = y.kart.1 >= y.cizgi.1 + 40.0;
            assert!(y.cizgi.0 >= 0.0 && (yanyana || altalta), "{en} {b} {s}: {y:?}");
            // soldaki bar (8 + 58 DIP) dar ekranda saatin hizasına kadar uzar: saat onun altında başlamaz
            let y = yerler((en, 700.0), o.cizgi, o.boy, true, 2); assert!(y.cizgi.0 >= 72.0 && y.kart.0 >= 72.0, "sol bar {en} {b} {s}: {y:?}");
        } } }
    }
    #[test] fn olay_firtinasi() {
        for t in 1..=3 { kur_(17.2, Some(ornek(3, 80, 9.8)), KOYU, |a| a.saat_stil = t as u8); sahne::firtina(t, 300); }
        ayarlar::degistir(|a| *a = Default::default()); gok::kaydir(0); gok::ani_sabitle(None);
    }
}
