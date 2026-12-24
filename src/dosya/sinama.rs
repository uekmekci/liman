//! Gezgin penceresinin uçtan uca sınamaları ve görüntüleri. Yalnız target/sinama içindeki üretilmiş dosyalarla.
use super::{durum::Durum, onizleme::Icerik, sekme::Yer, tara::sinama::{klasor, yazi}, yerler::*, *};
use crate::gok;
use std::path::Path;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const G: i64 = 1_797_984_000; // 2026-12-23 00:00 UTC
fn saatte(s: f64, duvar: u32) { gok::ani_sabitle(Some(G + ((s - 3.0) * 3600.0) as i64)); tema::kur(gok::simdi().tema(gok::govde_rengi(Renk::h(duvar)))) }
fn png(y: &Path, en: u32, boy: u32, f: impl Fn(f32, f32) -> Renk) { let mut v = Vec::with_capacity((en * boy * 4) as usize); for j in 0..boy { for i in 0..en { let r = f(i as f32 / en as f32, j as f32 / boy as f32); v.extend([r.b, r.g, r.r, 1.0].map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8)) } } resim::png_yaz(&Resim::yeni(en, boy, v), y).unwrap() }
/// Manzara: gök geçişi ve iki tepe.
fn manzara(y: &Path, en: u32, boy: u32, tohum: f32) { png(y, en, boy, |x, y| { let g = Renk::oklch_den(0.45 + 0.35 * y, 0.10, 230.0 + tohum * 97.0).karis(Renk::h(0xFFC27A), (y - 0.45).clamp(0.0, 0.4)); let t = |y0: f32, k: f32| y > y0 + 0.06 * (x * (6.0 + tohum) + k).sin(); if t(0.80, 1.0) { Renk::h(0x18202C) } else if t(0.66, tohum * 3.0) { g.karis(Renk::h(0x18202C), 0.55) } else { g } }) }
fn ornek() -> PathBuf {
    let k = klasor("gezgin");
    for a in ["Tatil 2026", "Faturalar", "Çizimler", "Müşteriler", "Arşiv"] { std::fs::create_dir(k.join(a)).unwrap() }
    for (a, n) in [("Teklif 2.docx", 48_230), ("Teklif 10.docx", 51_002), ("Bütçe.xlsx", 23_456), ("Sözleşme (imzalı).pdf", 1_204_331), ("Sunum.pptx", 8_430_112), ("notlar.txt", 0), ("arşiv 2025.zip", 73_400_320), ("kayıt.wav", 0)] { std::fs::File::create(k.join(a)).unwrap().set_len(n).unwrap() }
    std::fs::write(k.join("notlar.txt"), (1..60).map(|i| format!("{i}. satır: ışık, çizgi ve ufuk üstüne notlar\r\n")).collect::<String>()).unwrap();
    std::fs::write(k.join("kayıt.wav"), oynatici::sinama::wav(3)).unwrap();
    manzara(&k.join("Kapadokya.png"), 1200, 800, 0.4); manzara(&k.join("Sahil.png"), 800, 1100, 1.7); manzara(&k.join("Yayla.png"), 1000, 560, 2.6);
    std::fs::write(k.join("Faturalar").join("Aralık.txt"), "x").unwrap();
    // tarihleri dağıt
    for (i, d) in std::fs::read_dir(&k).unwrap().flatten().enumerate() { if d.path().is_file() { let _ = std::fs::File::options().write(true).open(d.path()).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs((G + 40_000 - i as i64 * 151_300) as u64)); } }
    k
}
fn ac(l: &[String], en: f32, boy: f32) -> Sahne2 {
    sinama_baslat();
    let d = Durum { en, boy, sekmeler: l.to_vec(), ..Default::default() };
    let mut g = Gezgin::olustur(d.clone(), vec![], None);
    let k = |a: &str| yol::birlestir(&l[0], a);
    g.yerler.hizli = [("Masaüstü", simge::MASAUSTU), ("İndirilenler", simge::INDIR), ("Belgeler", simge::BELGE), ("Resimler", simge::RESIM), ("Müzik", simge::MUZIK), ("Videolar", simge::FILM)].map(|(a, s)| (a.to_string(), format!(r"C:\Örnek\{a}"), s)).to_vec();
    g.yerler.suruculer = [(r"C:\", "", 88_080_000_000u64, 511_000_000_000u64, false), (r"D:\", "Depo", 1_288_490_188_800, 2_000_000_000_000, false), (r"E:\", "Yedek", 21_000_000_000, 1_000_000_000_000, false), (r"Z:\", "Ortak", 402_000_000_000, 960_000_000_000, true)].map(|(y, e, b, t, ag)| Surucu { yol: y.into(), etiket: e.into(), bos: b, toplam: t, ag, hazir: true }).to_vec();
    g.yerler.ag = vec![("nas".into(), r"\\nas".into(), String::new())];
    g.yerler.sik = vec![k("Müşteriler"), k("Çizimler")];
    let p = pencere(g, &d).unwrap();
    p.goster();
    p.ile::<Gezgin, _>(|g, p| g.basla(p));
    let s = Sahne2(sahne::Sahne { p });
    s.bekle();
    s
}
struct Sahne2(sahne::Sahne);
impl std::ops::Deref for Sahne2 { type Target = sahne::Sahne; fn deref(&self) -> &sahne::Sahne { &self.0 } }
impl Drop for Sahne2 { fn drop(&mut self) { SAHTE_EK.set((false, false)); self.0.p.ile::<Gezgin, _>(|g, _| g.isler.clear()); self.0.p.kapat(); dongu::pompala(5); gok::ani_sabitle(None) } }
impl Sahne2 {
    fn g<R>(&self, f: impl FnOnce(&mut Gezgin) -> R) -> R { self.p.ile::<Gezgin, _>(|g, _| f(g)).unwrap() }
    fn y<R>(&self, f: impl FnOnce(&Yer) -> R) -> R { self.g(|g| f(g.yer())) }
    /// Okuma, simge ve önizleme işleri bitsin.
    fn bekle(&self) { self.0.bekle(3000, || self.g(|g| g.yerler_acik().all(|y| y.yukleme.is_none()) && !matches!(g.oniz.icerik, Icerik::Bekliyor))); self.durul(); }
    fn dur(&self, ms: u64) { dongu::pompala(ms); self.durul() }
    fn adlar(&self) -> Vec<String> { self.y(|y| y.gor.iter().map(|s| s.ad.clone()).collect()) }
    fn secili(&self) -> Vec<String> { self.y(|y| y.secililer().iter().map(|s| s.ad.clone()).collect()) }
    fn ek(&self, ctrl: bool, shift: bool) { SAHTE_EK.set((ctrl, shift)) }
    fn ctrl(&self, v: VIRTUAL_KEY) { self.tus(v, true, false, false); self.dur(20) }
    fn foto(&self, ad: &str) { self.0.bekle(2500, || self.g(|g| g.simgeler.bosta())); self.kaydet(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target")).join(format!("dosya-{ad}.png")).as_path(), None) }
}

#[test] fn goruntuler() {
    let k = ornek();
    let y = yazi(&k);
    saatte(17.2, 0x5B4A7A);
    let s = ac(&[format!(r"{y}\Faturalar"), y.clone(), format!(r"{y}\Tatil 2026")], 1340.0, 780.0);
    s.tikla("Sekme: gezgin"); s.bekle();
    s.tikla("Kapadokya.png"); s.dur(150); s.bekle();
    s.foto("aksam");
    saatte(12.5, 0x9FB8CC); s.tikla("notlar.txt"); s.dur(150); s.bekle(); s.foto("gun-metin");
    s.tikla("Karo görünümü: küçük resimler (Ctrl+Shift+2)"); s.dur(300); s.foto("karo");
}
