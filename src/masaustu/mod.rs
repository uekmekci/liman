//! Masaüstü araçları: ufuk saati, hava kartı, 14 günlük tahmin, çalan parça barı.
//!
//! Hepsi tek çizgi, tek ışık dilindedir: saatin rakamları ufuk çizgisinin üstünde durur, güneş (gece ay) arkalarından geçer; kartın
//! göğü aynı çizgiyle biter; kartın gölgesi güneşten uzağa düşer. Güneş tutulup çekilince bütün masa o saate gider.
mod json; mod kart; mod parca; mod saat; mod sira; mod tahmin; mod veri;
use crate::{ayarlar, cekirdek::*, gok, sistem::{duvar::{self, Duvar}, medya, pencereler::{Masa, OnDurum}}};
use kart::Kart; use parca::Parca; use saat::{Saat, Tutamak}; use tahmin::Tahmin;
use std::{cell::{Cell, RefCell}, sync::Arc};
use windows::Win32::Foundation::HWND;

#[derive(Clone)]
struct Pencereler { saat: Pencere, tutamak: Pencere, golge: Pencere, kart: Pencere, tahmin: Pencere, parca: Pencere }
thread_local! {
    static P: RefCell<Option<Pencereler>> = const { RefCell::new(None) };
    static DUVAR: RefCell<Option<Arc<Duvar>>> = const { RefCell::new(None) };
    /// (ön durum, Win+D)
    static MASA: Cell<(OnDurum, bool)> = const { Cell::new((OnDurum::Masaustu, false)) };
    static BEKLEYEN: Cell<usize> = const { Cell::new(0) };
}
fn pencereler() -> Option<Pencereler> { P.with(|p| p.borrow().clone()) }
/// Masaüstü kaplanmış ya da tam ekran bir pencerenin altında: hiçbir şey kendiliğinden çizilmez.
fn ortulu() -> bool { let (d, g) = MASA.get(); !g && matches!(d, OnDurum::Kapli | OnDurum::TamEkran) }
/// Süs hareketi yapılabilir mi: pil tasarrufunda, uzak masaüstünde, örtülüyken ve Windows'un animasyonları kapalıyken yok.
fn kipirdar(c: &Ciz) -> bool { use windows::Win32::UI::WindowsAndMessaging::*; !c.gi.sakin && ayarlar::al().canli && !dongu::pil_tasarrufu() && !ortulu() && (sinamada() || unsafe { GetSystemMetrics(SM_REMOTESESSION) } == 0) }

/// Pencereleri kurar ve gösterir; ayarları ve duvar kâğıdını kendisi izler.
pub fn kur() {
    let ac = |a: Ayar| Ayar { yer: Some((0, 0)), ..a };
    let masa = |ad: &str, gecirgen: bool| Ayar { gecirgen, ..ac(Ayar::yeni(Tur::Masaustu, ad, 100.0, 100.0)) };
    let p = || -> windows::core::Result<Pencereler> { Ok(Pencereler {
        saat: Pencere::ac(masa("Saat", true), Saat::default())?, tutamak: Pencere::ac(masa("Güneş", false), Tutamak::default())?, golge: Pencere::ac(masa("Gölge", true), Golge::default())?,
        kart: Pencere::ac(masa("Hava", false), Kart::default())?, tahmin: Pencere::ac(ac(Ayar::yeni(Tur::Panel, "14 günlük tahmin", 100.0, 100.0)), Tahmin::default())?, parca: Pencere::ac(ac(Ayar::yeni(Tur::Katman, "Çalan parça", 100.0, 100.0)), Parca::default())?,
    }) };
    match p() { Ok(p) => { for x in [&p.saat, &p.tutamak, &p.golge, &p.kart] { sira::bagla(x) } P.with(|x| *x.borrow_mut() = Some(p)) } Err(h) => return ayar::kaydet_satir("hata.txt", &format!("masaüstü araçları açılamadı: {h}")) }
    yerlestir();
    ayarlar::dinle(|_| birazdan(yerlestir));
    duvar::izle(|d| { DUVAR.with(|x| *x.borrow_mut() = Some(d)); murekkep() });
    medya::izle(|m| if let Some(p) = pencereler() { p.parca.ile::<Parca, _>(|v, _| v.kur(m)); parca::denetle() });
    // ekran düzeni art arda değişir: durulunca bir kez yerleş, geç oturan sürücüler için bir kez daha bak
    sistem_dinle(|o| match o { SistemOlay::Ekran | SistemOlay::Uyandi | SistemOlay::GorevCubugu => yerlesim_iste(), SistemOlay::Gorunurluk => parca::denetle(), _ => {} });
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
    if yeni.0 == OnDurum::TamEkran && !yeni.1 { p.tahmin.gizle() }
    parca::denetle();
}
fn sirala() { if let Some(p) = pencereler() { sira::uygula(MASA.get().1, [&p.tutamak, &p.saat, &p.kart, &p.golge].iter().filter(|x| x.gorunur()).map(|x| x.no()).collect()) } }

/// Birincil ekrandaki yerler (DIP): saatin çizgisinin sol ucu, kartın sol üst köşesi.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Yer { cizgi: (f32, f32), kart: (f32, f32) }
fn yerler(ekran: (f32, f32), cizgi: f32, boy: f32, saat_var: bool, bar_sagda: bool) -> Yer {
    let kart_x = (ekran.0 - kart::EN - if bar_sagda { 120.0 } else { 60.0 }).max(16.0);
    let ust = 116.0;
    let y = ust + boy;
    let orta = (ekran.0 - cizgi) / 2.0;
    // geniş saat karta değmesin: sola kayar; oraya da sığmıyorsa kart alta iner
    let x = orta.min(kart_x - 48.0 - cizgi);
    if !saat_var || x >= 24.0 { Yer { cizgi: (x.max(24.0).min(orta.max(0.0)), y), kart: (kart_x, 110.0) } } else { Yer { cizgi: (orta.max(8.0), y), kart: (((ekran.0 - kart::EN) / 2.0).max(8.0), y + 72.0) } }
}
/// Pencereleri ayarlara ve ekrana göre yerleştirir, gösterir, gizler.
fn yerlestir() {
    let Some(p) = pencereler() else { return };
    let (a, (ex, ey, ew, eh)) = (ayarlar::al(), pencere::ekran(HWND::default()).0);
    let o = p.saat.olcek();
    let s = saat::olcu(a.saat_stil, a.saat_boyut);
    let saat_var = a.saat_stil != 2;
    let y = yerler((ew as f32 / o, eh as f32 / o), s.cizgi, s.boy, saat_var, a.konum == 3);
    let px = |v: f32| (v * o).round() as i32;
    let koy = |p: &Pencere, x: f32, y: f32, w: f32, h: f32| p.yerlestir(ex + px(x), ey + px(y), px(w), px(h));
    if saat_var { koy(&p.saat, y.cizgi.0 - s.kenar, y.cizgi.1 - s.ust, s.cizgi + 2.0 * s.kenar, s.ust + s.alt) }
    let kh = kart::boy(a.hava_dar);
    koy(&p.kart, y.kart.0, y.kart.1, kart::EN, kh);
    koy(&p.golge, y.kart.0 - GOLGE_PAY, y.kart.1 - GOLGE_PAY, kart::EN + 2.0 * GOLGE_PAY, kh + 2.0 * GOLGE_PAY);
    murekkep();
    // önce sıra, sonra görünme: açık bir pencerenin önünde bir an bile belirmesin
    let l = [(&p.golge, a.hava), (&p.kart, a.hava), (&p.saat, saat_var), (&p.tutamak, saat_var)];
    if l.iter().any(|(p, v)| *v && !p.gorunur()) { sira::uygula(MASA.get().1, l.iter().rev().filter(|x| x.1).map(|x| x.0.no()).collect()) }
    for (p, v) in l { if v { p.goster() } else { p.gizle() } p.yenile() }
    if !a.hava { p.tahmin.gizle() }
    gunes_yeri();
    parca::denetle();
    sirala();
}
/// Yazı rengi: saatin arkasındaki duvar kâğıdı aydınlıksa koyu.
fn murekkep() {
    let (Some(p), Some(d)) = (pencereler(), DUVAR.with(|d| d.borrow().clone())) else { return };
    let (x, y) = p.saat.yer(); let (w, h) = p.saat.boyut_px(); let (ex, ey, ew, eh) = pencere::ekran(HWND::default()).0;
    let k = kutu((x - ex) as f32 / ew as f32, (y - ey) as f32 / eh as f32, w as f32 / ew as f32, h as f32 / eh as f32);
    let (l, s) = d.parlaklik(k);
    p.saat.ile::<Saat, _>(|v, _| v.zemin(l, s, d.renk));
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
    if var && !p.tutamak.ile::<Tutamak, _>(|v, _| v.cekiyor).unwrap_or(false) { let b = (r + 10.0).max(22.0) * o; p.tutamak.yerlestir((gx - b).round() as i32, (gy - b).round() as i32, (2.0 * b) as i32, (2.0 * b) as i32) }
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
/// Masanın saati kaydı ya da dakika ilerledi.
fn zaman_ilerledi() { veri::goge_ver(); gunes_yeri(); }

/// Kartın gölgesi: kendi geçirgen penceresinde, çünkü kartın penceresi kartın kendisi kadardır (yanına tıklayan masaüstüne tıklar).
const GOLGE_PAY: f32 = 34.0;
#[derive(Clone, Copy, Default, PartialEq)]
struct Golge { dx: f32, dy: f32, alfa: f32 }
impl Gorunum for Golge { fn ciz(&mut self, c: &mut Ciz) { c.golge(c.alan.ic(GOLGE_PAY).kay(self.dx, self.dy), kart::KOSE, 16.0, Renk::SIYAH.alfa((self.alfa * 50.0).round() / 50.0)) } }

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
        for i in 0..15 { for h in 0..24 { s.push(format!("\"{}T{h:02}:00\"", gun(i))); let e: f32 = en_cok[i as usize]; d.push(format!("{:.1}", e - 5.5 + 5.5 * ((h as f32 - 9.0) / 24.0 * std::f32::consts::TAU).sin().max(-0.9))); let kk = if i == 1 && h >= 20 { 61 } else { kodlar[i as usize] }; k.push(kk.to_string()); b.push(if kk == 0 { "5".into() } else if i == 1 { bulut.to_string() } else { "70".into() }); y.push(if kk >= 51 { "80" } else { "10" }.to_string()) } }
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
    pub fn resimle(mut m: sahne::Masa, ad: &str) { let p = pencereler().unwrap(); for x in [&p.golge, &p.kart, &p.saat, &p.tutamak, &p.tahmin, &p.parca] { if x.gorunur() { for _ in 0..3 { x.ciz_kare() } m.koy(x); } } m.kaydet(Path::new(&format!("target/masaustu/{ad}.png"))) }

    #[test] fn gorunumler() {
        for (ad, saat, w, h) in [("sabah", 8.85, KOYU, ornek(2, 40, 7.4)), ("ogle", 13.0, AYDINLIK, ornek(1, 25, 12.6)), ("aksam", 17.2, KOYU, ornek(3, 80, 9.8)), ("gece", 22.0, GECE, ornek(0, 5, 6.1))] { resimle(kur_(saat, Some(h), w, |_| {}), ad) }
    }
    #[test] fn yerlesim() {
        let o = saat::olcu(0, 1);
        let y = yerler((1280.0, 720.0), o.cizgi, o.boy, true, false);
        assert!((y.cizgi.0 + o.cizgi / 2.0 - 640.0).abs() < 1.0 && y.kart == (1280.0 - kart::EN - 60.0, 110.0), "geniş ekranda saat ortada: {y:?}");
        assert_eq!(yerler((1280.0, 720.0), o.cizgi, o.boy, true, true).kart.0, 1280.0 - kart::EN - 120.0, "sağdaki bara yer bırakır");
        for en in [640.0, 768.0, 1024.0, 1093.0, 1366.0, 1920.0, 3840.0] { for b in 0..3 { for s in [0, 3, 4, 5, 6] {
            let o = saat::olcu(s, b);
            let y = yerler((en, 700.0), o.cizgi, o.boy, true, false);
            let yanyana = y.cizgi.0 + o.cizgi + 24.0 <= y.kart.0; let altalta = y.kart.1 >= y.cizgi.1 + 40.0;
            assert!(y.cizgi.0 >= 0.0 && (yanyana || altalta), "{en} {b} {s}: {y:?}");
        } } }
    }
}
