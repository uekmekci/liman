//! Hava kartı: çizginin üstü gökyüzü, altı söz. Gökte yazı yoktur, sözün arkasında resim yoktur.
//! Sahne durur; yalnız imleç kartın üstüne gelince yağmur, kar ve bulut birkaç saniye kıpırdar, sonra yine durulur.
use super::{kipirdar, veri::{self, Hata, Saatlik, Sahne}};
use crate::{ayarlar, cekirdek::*, gok::{self, Gok}, kabuk::{self, Komut}};

pub const EN: f32 = 320.0;
pub const KOSE: f32 = 20.0;
const GOK: f32 = 92.0;
/// Gösterecek veri yoksa kart boş gövdesiyle durmaz, dar biçimindedir.
pub fn boy(dar: bool) -> f32 { if dar || veri::al().0.and_then(|h| h.anlik(gok::unix())).is_none() { 88.0 } else { 256.0 } }

#[derive(Default)]
pub struct Kart { /** hareketin başlama anı ve o ana kadar birikmiş yol (sn) */ hareket: Option<f64>, yol: f32, icerde: bool }
/// Hareketin süresi: hızlanarak başlar, yavaşlayarak durur.
const SURE: f32 = 5.0;
fn faz(t: f32) -> f32 { let p = (t / SURE).min(1.0); SURE * (p - (p * std::f32::consts::TAU).sin() / std::f32::consts::TAU) }

/// Belirleyici dağılım: aynı kart hep aynı yıldızları, damlaları gösterir.
fn rast(i: u32, j: u32) -> f32 { let mut x = i.wrapping_mul(0x9E37_79B9) ^ j.wrapping_mul(0x85EB_CA6B) ^ 0x5bd1_e995; x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A_2D39); x ^= x >> 15; x as f32 / u32::MAX as f32 }

/// `k`: gökyüzü; alt kenarı ufuk. `disk`: güneşi de çiz (masaüstünde saat yoksa).
pub fn gokyuzu(c: &mut Ciz, k: Kutu, g: &Gok, s: Option<Saatlik>, disk: bool, z: f32, simsek: f32) {
    let s = s.unwrap_or_default();
    let (sh, b) = (veri::sahne(s.kod), if veri::sahne(s.kod) == Sahne::Acik { s.bulut.min(0.4) } else { s.bulut.max(0.45) });
    c.icinde(k, |c| {
        c.gecis_dikey(k, 0.0, &[(0.0, g.ust), (0.55, g.orta), (1.0, g.ufuk)]);
        let m = n(k.x + 24.0 + (k.w - 48.0) * g.yol, k.alt_y() - g.tirmanis * k.h * 0.74);
        if !g.gunduz && b < 0.75 { for i in 0..22 { let (x, y) = (rast(i, 1), rast(i, 2) * 0.72); c.daire(n(k.x + x * k.w, k.y + 5.0 + y * k.h), 0.45 + 0.55 * rast(i, 3), Renk::BEYAZ.alfa((0.30 + 0.5 * rast(i, 4)) * (1.0 - b) * (-g.yukseklik / 9.0).clamp(0.0, 1.0))) } }
        // güneş saattedir; kartta yalnız ufka vuran ışığı görünür
        let (o, rx, ry) = if disk { (m, 120.0, 120.0) } else { (n(m.x, k.alt_y()), 170.0, k.h * 0.95) };
        c.isik(kutu(o.x - rx, o.y - ry, 2.0 * rx, 2.0 * ry), 0.0, o, rx, ry, &super::saat::sonen(g.isik, if g.gunduz { 0.62 } else { 0.42 } * (1.0 - 0.6 * b)));
        if disk { c.daire(m, 10.0, g.isik.alfa(1.0 - 0.5 * b)) }
        // bulutlar: ufuk renginde geniş, yumuşak kümeler; tabanları düz, sayıları ve koyulukları bulutluluktan
        let buz = if g.gunduz { g.ufuk.karis(Renk::BEYAZ, 0.45) } else { g.ufuk.karis(Renk::h(0x8C9AC8), 0.40) };
        let agir = matches!(sh, Sahne::Yagmur | Sahne::Firtina);
        let buz = if agir { buz.karis(g.ust, if sh == Sahne::Firtina { 0.55 } else { 0.32 }) } else { buz };
        if b > 0.55 { c.gecis_dikey(k, 0.0, &[(0.0, buz.alfa(0.55 * b)), (1.0, buz.alfa(0.10))]) }
        let adet = (b * 6.5).round() as u32;
        for i in 0..adet {
            let r = 34.0 + 30.0 * rast(i, 5);
            let tur = k.w + 4.0 * r;
            let x = k.x - 2.0 * r + (((i as f32 + 0.5 * rast(i, 6)) * 0.618_034 + 0.30).fract() * tur + z * (3.0 + 2.5 * rast(i, 7))) % tur;
            let y = k.y + k.h * if agir { 0.12 + 0.22 * rast(i, 8) } else { 0.24 + 0.46 * rast(i, 8) };
            // küme: geniş yatık taban, üstünde üç kabarma
            for (dx, dy, qx, qy, al) in [(0.0, 0.20, 1.9, 0.26, 0.50), (-0.62, 0.02, 0.72, 0.34, 0.46), (0.10, -0.12, 0.92, 0.46, 0.52), (0.88, 0.04, 0.66, 0.30, 0.42)] {
                let (rx, ry, o) = (r * qx, r * qy, n(x + dx * r, y + dy * r));
                c.isik(kutu(o.x - rx, o.y - ry, 2.0 * rx, 2.0 * ry), 0.0, o, rx, ry, &[(0.0, buz.alfa(al)), (0.35, buz.alfa(al * 0.80)), (0.70, buz.alfa(al * 0.28)), (1.0, buz.alfa(0.0))]);
            }
        }
        match sh {
            Sahne::Yagmur | Sahne::Firtina => for i in 0..if s.kod < 60 { 16 } else { 34 } {
                let (h, uz) = (k.h + 16.0, 7.0 + 5.0 * rast(i, 9));
                let y = k.y - 12.0 + (rast(i, 10) * h + z * (95.0 + 40.0 * rast(i, 11))) % h;
                let x = k.x + rast(i, 12) * (k.w + 20.0) - (y - k.y) * 0.16;
                c.cizgi(n(x, y), n(x - uz * 0.16, y + uz), Renk::h(0xDCE9FF).alfa(0.20 + 0.28 * rast(i, 13)), 1.0);
            },
            Sahne::Kar => for i in 0..30 {
                let h = k.h + 8.0;
                let y = k.y - 4.0 + (rast(i, 10) * h + z * (11.0 + 9.0 * rast(i, 11))) % h;
                c.daire(n(k.x + rast(i, 12) * k.w + 3.0 * (z * 1.4 + i as f32).sin(), y), 0.8 + 1.0 * rast(i, 13), Renk::BEYAZ.alfa(0.45 + 0.45 * rast(i, 14)));
            },
            Sahne::Sis => for i in 0..4 { let o = n(k.mx() + (rast(i, 5) - 0.5) * 150.0 + z * 4.0, k.y + k.h * (0.42 + 0.17 * i as f32)); let r = buz.karis(Renk::BEYAZ, if g.gunduz { 0.35 } else { 0.10 }); c.isik(kutu(k.x, o.y - 19.0, k.w, 38.0), 0.0, o, 210.0, 19.0, &super::saat::sonen(r, 0.62)) },
            _ => {}
        }
        if simsek > 0.0 { c.dolgu(k, 0.0, Renk::h(0xE8EAFF).alfa(simsek)) }
    });
    // ufuk: ışık çizginin üstünde, güneşin altında yatar
    let (y, mx) = (c.px(k.alt_y()), k.x + 24.0 + (k.w - 48.0) * g.yol);
    let cz = Yol::kur(|p| { p.git(k.x, y); p.cizgi(k.sag_x(), y) });
    c.yol_isik_ciz(&cz, 1.5, n(mx, y), k.w * 0.8, k.w * 0.8, &[(0.0, g.isik), (0.14, g.isik.alfa(0.85)), (0.5, Renk::BEYAZ.alfa(0.34)), (1.0, Renk::BEYAZ.alfa(0.22))]);
}

#[cfg(test)]
impl Kart { pub fn hali(&self) -> (bool, f32) { (self.hareket.is_some(), self.yol) } }
impl Gorunum for Kart {
    fn ciz(&mut self, c: &mut Ciz) {
        let (a, u, g, t) = (ayarlar::al(), gok::unix(), gok::simdi(), t());
        let (hava, hata, _) = veri::al();
        let an = hava.as_ref().and_then(|h| h.anlik(u));
        let dar = c.alan.h < 120.0;
        if an.is_none() && !dar { birazdan(super::yerlestir) } // günlerce çevrimdışı: tahmin tükendi, kart boş gövdeyle kalmaz
        let k = c.alan;
        c.p.govde(&[(k, KOSE - 2.0)]); // bölge köşeyi biraz dışından keser: kenar yumuşaklığı kalır

        let soz = match (&hava, an, hata) {
            (Some(h), Some(s), _) => format!("Hava: {}, {}, {}. 14 günlük tahmini aç", veri::derece(s.sicaklik), veri::durum_adi(s.kod), h.yer.ad),
            (_, _, Some(Hata::SehirYok)) => "Şehir bulunamadı. Ayarları aç".into(), (_, _, Some(_)) => "Hava alınamadı. Yeniden dene".into(), _ => "Hava durumu alınıyor".into(),
        };
        let e = c.bolge_ayrinti(kimlik("kart"), k, Imlec::El, true, &soz, Rol::Dugme);
        if e.tik { if an.is_some() { birazdan(super::tahmin::degistir) } else if hata == Some(Hata::SehirYok) { kabuk::komut(Komut::Ayarlar) } else { veri::yenile() } }
        if an.is_some() { c.ipucu(&e, "14 günlük tahmin") }

        // ---------- imleç girince sahne kısa bir süre kıpırdar
        let girdi = e.uzerinde && !std::mem::replace(&mut self.icerde, e.uzerinde);
        if girdi && self.hareket.is_none() && kipirdar(c) && an.is_some_and(|s| veri::sahne(s.kod) != Sahne::Acik || s.bulut > 0.1) { self.hareket = Some(c.zaman) }
        let mut simsek = 0.0;
        let gecen = self.hareket.map_or(0.0, |t0| (c.zaman - t0) as f32);
        let z = self.yol + if self.hareket.is_some() { faz(gecen) } else { 0.0 };
        if self.hareket.is_some() {
            if an.is_some_and(|s| veri::sahne(s.kod) == Sahne::Firtina) { let p = (gecen - 1.6).max(0.0); if gecen > 1.6 && p < 0.9 { simsek = 0.42 * (-p * 7.0).exp() } }
            if gecen >= SURE { self.yol = z; self.hareket = None } else { c.sonra(40) } // 24 kare/sn yeter
        }

        // gök ağır ağır değişir; saat başında "Şimdi" kayar
        if !super::ortulu() { c.sonra(((3601 - u.rem_euclid(3600)) as u32).min(300) * 1000) }
        if a.saat_stil == 2 { birazdan(super::isik_ilerledi) }

        // ---------- gövde ve gök
        c.dolgu(k, KOSE, t.panel);
        let mut ic = k;
        let gk = ic.ust(if dar { 26.0 } else { GOK });
        c.katman(k, KOSE, 1.0, |c| gokyuzu(c, gk, &g, an, a.saat_stil == 2, z, simsek));
        let mut ic = ic.ic2(20.0, 0.0);
        ic.ust(if dar { 7.0 } else { 14.0 });
        let mut r = ic.ust(48.0);
        let d = r.sag(28.0).ortala(28.0, 28.0);
        if an.is_some() && c.simge_dugme(d.kay(6.0, 0.0), if dar { simge::ALT } else { simge::UST }, if dar { "Genişlet" } else { "Daralt" }).tik { birazdan(|| ayarlar::degistir(|a| a.hava_dar = !a.hava_dar)) }
        r.sag(4.0);
        let iki = |c: &mut Ciz, mut r: Kutu, a: &str, b: &str| { let mut r = r.ust(48.0).ortala(r.w, 40.0); c.yazi(r.ust(21.0), a, yz(15.0).kalin(600).renk(t.yazi)); c.yazi(r, b, yz(13.0).renk(t.soluk)); };
        let Some((h, s)) = hava.as_ref().zip(an) else {
            let sehir = format!("“{}” bulunamadı", a.sehir.trim());
            let (s, m1, m2) = match hata { None => (simge::BULUT, "Hava durumu alınıyor…", ""), Some(Hata::Baglanti) => (simge::BULUT, "Hava alınamadı", "Bağlantı kurulamadı. Yeniden dene"), Some(Hata::Sunucu) => (simge::BULUT, "Hava alınamadı", "Servis yanıt vermiyor. Yeniden dene"), Some(Hata::SehirYok) => (simge::KONUM, sehir.as_str(), "Şehri ayarlardan düzelt") };
            c.simge(r.sol(32.0).ortala(28.0, 28.0), s, t.soluk); r.sol(12.0);
            if m2.is_empty() { c.yazi(r, m1, yz(15.0).kalin(600).renk(t.yazi)); } else { iki(c, r, m1, m2) }
            return;
        };
        let der = veri::derece(s.sicaklik);
        let y40 = yz(40.0).baslik().kalin(400).renk(t.yazi);
        let w = olc(&der, y40).0;
        c.yazi(r.sol(w + 2.0), &der, y40); r.sol(12.0);
        iki(c, r, veri::durum_adi(s.kod), &h.yagis_sozu(u));
        if dar { bilesen::halka(c, &Etki { kutu: k.ic(4.0), ..e }, KOSE - 4.0); return }

        // ---------- saatler
        ic.ust(12.0);
        let sr = ic.ust(42.0);
        let l = h.sirada(u, 6);
        for (i, (ad, s)) in l.iter().enumerate() {
            let mut x = kutu(sr.x + i as f32 * (sr.w - 24.0) / 5.0, sr.y, 44.0, sr.h);
            c.yazi(x.ust(18.0), ad, yz(12.0).renk(t.soluk));
            c.yazi(x, &veri::derece(s.sicaklik), yz(15.0).kalin(600).renk(t.yazi));
        }
        ic.ust(12.0);
        // ---------- yer ve günün aralığı
        let alt = ic.ust(18.0);
        let yas = gok::unix() - gok::kayma() - h.an;
        let yer = if hata == Some(Hata::SehirYok) { format!("“{}” bulunamadı", a.sehir.trim()) } else if hata.is_some() && yas > 3 * 3600 { format!("{} · {} sa önceki veri", h.yer.ad, yas / 3600) } else { h.yer.ad.clone() };
        let ar = h.gun(u).map(|x| format!("En az {}, en çok {}", veri::derece(x.en_az), veri::derece(x.en_cok))).unwrap_or_default();
        let w = olc(&ar, yz(13.0)).0;
        c.yazi(alt, &ar, yz(13.0).sona().renk(t.soluk));
        c.yazi(kutu(alt.x, alt.y, alt.w - w - 12.0, alt.h), &yer, yz(13.0).renk(t.soluk));
        bilesen::halka(c, &Etki { kutu: k.ic(4.0), ..e }, KOSE - 4.0);
    }
    fn olay(&mut self, o: &Olay, _p: &Pencere) -> bool { if matches!(o, Olay::FareCikti) { self.icerde = false } false }
}
