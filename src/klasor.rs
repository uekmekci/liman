//! Klasör görünümleri. 0: Windows'un kendi simgesi (çizen onu kullanır); 1-5 burada çizilir: her boyda keskin, dosya sisteminden bağımsız.
//! Dosyalar, başlatıcı ve bardaki klasörler aynı çizimi kullanır.
use crate::{cekirdek::*, gok};

pub const STILLER: [(&str, u8); 6] = [("Windows", 0), ("Ufuk", 1), ("Kâğıtlı", 2), ("Mavi", 3), ("Cam", 4), ("Çizgi", 5)];

/// Kulaklı arka yaprak.
fn arka(x0: f32, x1: f32, y0: f32, y1: f32, w: f32, r: f32) -> Yol {
    let (k, e) = (x0 + w * 0.34, w * 0.09); // kulağın bittiği yer, inişin eni ve boyu
    Yol::kur(|p| {
        p.git(x0, y1 - r); p.cizgi(x0, y0 + r); p.yay(r, r, 0.0, false, true, x0 + r, y0);
        p.cizgi(k, y0); p.egri(k + e * 0.5, y0, k + e * 0.5, y0 + e, k + e, y0 + e);
        p.cizgi(x1 - r, y0 + e); p.yay(r, r, 0.0, false, true, x1, y0 + e + r);
        p.cizgi(x1, y1 - r); p.yay(r, r, 0.0, false, true, x1 - r, y1); p.cizgi(x0 + r, y1); p.yay(r, r, 0.0, false, true, x0, y1 - r); p.kapat()
    })
}
/// Klasörü kareye çizer; dönen: ön yüzü. `dolu`: içine küçük simgeler konacak, ön yüz büyük tutulur. `isaret`: ön yüzdeki simge (İndirilenler, Müzik…).
pub fn ciz(c: &Ciz, k: Kutu, stil: u8, dolu: bool, isaret: Option<Simge>, opak: f32) -> Kutu {
    let w = k.w.min(k.h);
    let k = k.ortala(w, w);
    let r = w * 0.085;
    let (x0, x1) = (c.px(k.x + w * 0.05), c.px(k.sag_x() - w * 0.05));
    let (y0, on, y1) = if dolu { (0.05, 0.21, 0.95) } else { (0.13, 0.35, 0.87) };
    let (y0, on, y1) = (c.px(k.y + w * y0), c.px(k.y + w * on), c.px(k.y + w * y1));
    let f = kutu(x0, on, x1 - x0, y1 - on);
    let ar = arka(x0, x1, y0, y1, w, r);
    let ince = (w * 0.022).max(c.ince());
    let gecis = |ust: Renk, alt: Renk| c.gecis_dikey(f, r, &[(0.0, ust.alfa(opak)), (1.0, alt.alfa(opak))]);
    // ön yüzün üst kenarına değen ışık
    let isik = |renk: Renk| c.gecis_yatay(kutu(f.x + r, f.y, f.w - 2.0 * r, ince), 0.0, &[(0.0, renk.alfa(0.0)), (0.3, renk.alfa(opak * renk.a)), (0.7, renk.alfa(opak * renk.a)), (1.0, renk.alfa(0.0))]);
    let mut yazi = Renk::BEYAZ.alfa(0.92);
    match stil {
        1 => { // günün göğü: tonu saatle değişir, açıklığı değişmez ki gece de seçilsin
            let g = gok::simdi();
            let (ton, ufuk) = ((g.orta.oklch().2, g.orta.oklch().1), (g.ufuk.oklch().2, g.ufuk.oklch().1));
            let renk = |l: f32, x: (f32, f32)| Renk::oklch_den(l, x.1.clamp(0.05, 0.11), x.0);
            c.yol_doldur(&ar, renk(0.46, ton).alfa(opak)); gecis(renk(0.60, ton), renk(0.76, ufuk)); isik(g.isik);
        }
        2 => {
            c.yol_doldur(&ar, Renk::h(0xD6962B).alfa(opak));
            let h = (on - y0) * 0.55; // kapağın üstünden görünen kâğıt
            c.dolgu(kutu(x0 + w * 0.09, on - h, f.w - w * 0.18, h + r), w * 0.03, Renk::h(0xF7F3EA).alfa(opak));
            gecis(Renk::h(0xFFD97A), Renk::h(0xF2B742)); isik(Renk::BEYAZ.alfa(0.7)); yazi = Renk::h(0x7A4E0A);
        }
        3 => { c.yol_doldur(&ar, Renk::h(0x2F69B0).alfa(opak)); c.dolgu(f, r, Renk::h(0x5B9DE8).alfa(opak)) }
        4 => {
            c.yol_doldur(&ar, Renk::BEYAZ.alfa(0.20 * opak)); gecis(Renk::BEYAZ.alfa(0.36), Renk::BEYAZ.alfa(0.16));
            c.cerceve(f.ic(ince / 2.0), r, Renk::BEYAZ.alfa(0.34 * opak), ince);
        }
        _ => {
            let (kal, y) = ((w * 0.045).max(1.2), t().yazi.alfa(opak * 0.9));
            c.yol_ciz(&ar, y, kal); c.cizgi(n(x0, f.y + w * 0.03), n(x1, f.y + w * 0.03), y, kal); yazi = t().yazi;
        }
    }
    if let Some(s) = isaret.filter(|_| w >= 26.0) { let b = w * 0.30; c.simge_kalin(f.ortala(b, b), s, yazi.alfa(opak), (b / 10.0).max(1.2)) }
    f
}
/// En çok dört küçük simgenin ön yüzdeki yerleri (bardaki klasör, başlatıcı grubu).
pub fn yuvalar(c: &Ciz, f: Kutu) -> [Kutu; 4] { let b = (f.h * 0.41).min(f.w * 0.41); let ara = f.h * 0.06; let k = f.ortala(b * 2.0 + ara, b * 2.0 + ara); std::array::from_fn(|i| c.px_kutu(kutu(k.x + (i % 2) as f32 * (b + ara), k.y + (i / 2) as f32 * (b + ara), b, b))) }

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::{ayarlar, bar::{gorunum::{oge_ciz, sinama::saatte}, model::Uyg}, cekirdek::sahne::*};
    struct Tablo;
    impl Gorunum for Tablo {
        fn ciz(&mut self, c: &mut Ciz) {
            c.dolgu(c.alan, 0.0, t().panel);
            for (i, (ad, stil)) in STILLER.iter().skip(1).enumerate() {
                let y = 14.0 + i as f32 * 116.0;
                c.yazi(kutu(14.0, y, 60.0, 100.0), ad, yz(13.0).renk(t().yazi));
                let mut x = 80.0;
                for (b, s) in [(16.0, None), (20.0, None), (32.0, Some(simge::INDIR)), (48.0, Some(simge::MUZIK)), (80.0, None), (96.0, Some(simge::RESIM))] { let f = ciz(c, kutu(x, y + (100.0 - b) / 2.0, b, b), *stil, false, s, 1.0); assert!(f.w > b * 0.8 && f.h > b * 0.4); x += b + 18.0 }
                ciz(c, kutu(x, y + 26.0, 48.0, 48.0), *stil, false, None, 0.5); x += 66.0;
                // barda: yerleşik kısayollarla dolu
                let u = Uyg { yol: "wbd:klasor:1".into(), uyeler: ["wbd:hesap", "wbd:ekran", "wbd:ayar", "wbd:dosya"].map(|y| Uyg::yeni("", y)).to_vec(), ..Default::default() };
                for b in [34.0, 40.0, 64.0] { let k = kutu(x, y + (100.0 - b) / 2.0, b, b); let f = ciz(c, k, *stil, true, None, 1.0); for (y, u) in yuvalar(c, f).iter().zip(&u.uyeler) { assert!(y.x >= f.x && y.sag_x() <= f.sag_x() && y.y >= f.y && y.alt_y() <= f.alt_y(), "simge klasörün içinde"); oge_ciz(c, *y, u, 1.0) } x += b + 18.0 }
            }
        }
    }
    #[test] fn klasor_tablosu() {
        sinama_baslat();
        for (ad, saat, duvar) in [("gun", 12.5, 0x9CC8EA), ("aksam", 18.0, 0xA8557A), ("gece", 1.0, 0x121A3C)] { saatte(saat, duvar); let s = Sahne::yeni(Tablo, 720.0, 604.0); s.kaydet(std::path::Path::new(&format!("target/klasor-{ad}.png")), None); s.p.kapat() }
        gok::ani_sabitle(None);
        // seçim her stilde ve Windows'unkinde barın klasörünü çizer
        for (_, n) in STILLER { ayarlar::degistir(|a| a.klasor = n); assert_eq!(ayarlar::klasor(), n) }
        ayarlar::degistir(|a| a.klasor = 0);
    }
}
