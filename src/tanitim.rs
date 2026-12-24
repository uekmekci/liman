//! README görüntüleri: örnek verili sahte masada çizilir, gerçek masaüstünden hiçbir şey girmez.
//! `cargo test --profile hizli tanitim -- --ignored` → `target/masaustu/masa.png` ve `target/tanitim/*.png` (ışığın çekilişi, kare kare).
//! Öbür görüntüler kendi modüllerinin görüntü sınamalarından gelir.
use crate::{bar::{gorunum::{BarGorunum, sinama::saatte}, panel::sinama::bar_kur}, cekirdek::{Renk, dongu, resim, sahne::{Masa, Sahne}}, gok, masaustu::sinama::*};
use std::path::Path;

const SAAT: f64 = 16.54; // güneş rakamın arkasından geçerken
fn kur() -> (Masa, Sahne) {
    let m = kur_(SAAT, Some(ornek(2, 40, 12.6)), KOYU, |_| {});
    saatte(SAAT, KOYU.0[1]);
    let (bar, _) = bar_kur((EKRAN.0 as i32, EKRAN.1 as i32), 0);
    bar.p.ile::<BarGorunum, _>(|v, _| { let p = v.medya.as_mut().unwrap(); (p.baslik, p.sanatci) = ("Kıyıda akşam".into(), "Örnek Topluluk".into()); p.kapak = Some(Masa::yeni(96, 96, [0x26375E, 0xC8553D, 0xF7C59F].map(Renk::h), Renk::h(0x1B2440)).goruntu()) });
    (m, bar)
}
#[test] #[ignore] fn masa() {
    let (mut m, bar) = kur();
    bar.durul(); m.koy(&bar.p);
    resimle(m, "masa");
    bar.p.kapat(); bar.durul(); gok::ani_sabitle(None);
}
/// Işık akşamdan geceye, oradan sabaha çekilir, bırakılınca şimdiye döner.
#[test] #[ignore] fn cekilis() {
    let (mut m, bar) = kur();
    let zemin = m.goruntu();
    let _ = std::fs::remove_dir_all("target/tanitim"); std::fs::create_dir_all("target/tanitim").unwrap();
    let yumusak = |t: f64| t * t * (3.0 - 2.0 * t);
    // (kare sayısı, saat başı, saat sonu)
    let mut n = 0;
    for (kare, a, b) in [(14, 0.0, 0.0), (70, 0.0, 7.0), (12, 7.0, 7.0), (70, 7.0, 17.5), (12, 17.5, 17.5), (12, 17.5, 24.0 - 24.0)] {
        for i in 1..=kare {
            gok::kaydir(((a + (b - a) * yumusak(i as f64 / kare as f64)) * 3600.0) as i64);
            dongu::zaman_ileri(50.0); dongu::pompala(1); bar.p.ciz_kare();
            m.resim(&zemin, 0, 0); m.koy(&bar.p); koy(&mut m);
            resim::png_yaz(&resim::kucult(&m.goruntu(), EKRAN.0 / 2, EKRAN.1 / 2).unwrap(), Path::new(&format!("target/tanitim/{n:03}.png"))).unwrap();
            n += 1;
        }
    }
    gok::kaydir(0); bar.p.kapat(); bar.durul(); gok::ani_sabitle(None);
}
