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
fn ornek() -> PathBuf { sinama_baslat(); let k = klasor("gezgin"); ornek_koy(&k); k }
fn ornek_koy(k: &Path) {
    for a in ["Tatil 2026", "Faturalar", "Çizimler", "Müşteriler", "Arşiv"] { std::fs::create_dir(k.join(a)).unwrap() }
    for (a, n) in [("Teklif 2.docx", 48_230), ("Teklif 10.docx", 51_002), ("Bütçe.xlsx", 23_456), ("Sözleşme (imzalı).pdf", 1_204_331), ("Sunum.pptx", 8_430_112), ("notlar.txt", 0), ("arşiv 2025.zip", 73_400_320), ("kayıt.wav", 0)] { std::fs::File::create(k.join(a)).unwrap().set_len(n).unwrap() }
    std::fs::write(k.join("notlar.txt"), (1..60).map(|i| format!("{i}. satır: ışık, çizgi ve ufuk üstüne notlar\r\n")).collect::<String>()).unwrap();
    std::fs::write(k.join("kayıt.wav"), oynatici::sinama::wav(3)).unwrap();
    manzara(&k.join("Kapadokya.png"), 1200, 800, 0.4); manzara(&k.join("Sahil.png"), 800, 1100, 1.7); manzara(&k.join("Yayla.png"), 1000, 560, 2.6);
    std::fs::write(k.join("Faturalar").join("Aralık.txt"), "x").unwrap();
    // tarihleri dağıt
    for (i, d) in std::fs::read_dir(k).unwrap().flatten().enumerate() { if d.path().is_file() { let _ = std::fs::File::options().write(true).open(d.path()).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs((G + 40_000 - i as i64 * 151_300) as u64)); } }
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
/// Klasör görünümü: liste, karo ve önizleme aynı çizimi kullanır; bilinen klasör işaretlenir, kendi simgesi olan korunur.
#[test] fn klasor_gorunumu() {
    let k = ornek(); let y = yazi(&k); saatte(17.2, 0x5B4A7A);
    // salt okunur işaretli ama kendi simgesi olmayan klasör sıradandır; desktop.ini ile simge verilen değildir
    let salt = |a: &str| { let mut i = std::fs::metadata(k.join(a)).unwrap().permissions(); i.set_readonly(true); std::fs::set_permissions(k.join(a), i).unwrap() };
    std::fs::write(k.join("Müşteriler").join("desktop.ini"), "[.ShellClassInfo]\r\nIconResource=C:\\Windows\\System32\\shell32.dll,43\r\n").unwrap();
    salt("Arşiv"); salt("Müşteriler");
    ayarlar::degistir(|a| a.klasor = 1);
    let s = ac(&[y.clone()], 1340.0, 780.0);
    s.g(|g| g.yerler.hizli[1].1 = format!(r"{y}\Faturalar"));
    s.tikla("Çizimler"); s.dur(150); s.bekle(); s.foto("klasor-liste");
    let sor = |a: &str| s.g(|g| { let r = g.yer().gor.iter().find(|r| r.ad == a).unwrap().clone(); let yer = g.yer().yol.clone(); g.simgeler.siradan_klasor(&r, &yer, 32) });
    assert!(sor("Arşiv") && sor("Tatil 2026"), "sıradan klasör bizim çizimimizle"); assert!(s.0.bekle(5000, || !sor("Müşteriler")), "kendi simgesi olan klasör onu korur"); assert!(!sor("notlar.txt"));
    assert!(s.g(|g| matches!(g.oniz.icerik, Icerik::Klasor(_, true))));
    s.tikla("Müşteriler"); s.dur(150); s.bekle(); s.0.bekle(3000, || s.g(|g| matches!(g.oniz.icerik, Icerik::Klasor(..)))); assert!(s.g(|g| matches!(g.oniz.icerik, Icerik::Klasor(_, false))));
    s.tikla("Karo görünümü: küçük resimler (Ctrl+Shift+2)"); s.dur(300); s.foto("klasor-karo");
    ayarlar::degistir(|a| a.klasor = 2); s.durul(); s.foto("klasor-kagitli"); ayarlar::degistir(|a| a.klasor = 0); s.durul(); s.foto("klasor-windows");
    for a in ["Arşiv", "Müşteriler"] { let mut i = std::fs::metadata(k.join(a)).unwrap().permissions(); #[allow(clippy::permissions_set_readonly_false)] i.set_readonly(false); std::fs::set_permissions(k.join(a), i).unwrap() }
}
/// README görüntüsü: yolu temiz bir klasörde, iş bitince silinir.
#[test] #[ignore] fn tanitim() {
    sinama_baslat();
    let k = PathBuf::from(std::env::var_os("WBD_TANITIM").expect("WBD_TANITIM=boş ve kısa bir klasör yolu")).join("Kıyı evi"); assert!(!k.exists()); std::fs::create_dir_all(&k).unwrap();
    ornek_koy(&k); let y = yazi(&k);
    saatte(17.2, 0x5B4A7A);
    let s = ac(&[format!(r"{y}\Faturalar"), y.clone(), format!(r"{y}\Tatil 2026")], 1340.0, 780.0);
    s.tikla("Sekme: Kıyı evi"); s.bekle(); s.tikla("Kapadokya.png"); s.dur(150); s.bekle(); s.p.ile::<Gezgin, _>(|g, _| g.yer_mut().bos_alan = Some(1_288_490_188_800)); s.foto("tanitim");
    drop(s); std::fs::remove_dir_all(k).unwrap();
}
#[test] fn goruntuler_durumlar() {
    let k = ornek();
    let y = yazi(&k);
    saatte(22.5, 0x3E5C46);
    let s = ac(&[y.clone()], 1340.0, 780.0);
    // iki bölme
    s.t(VK_F6); s.bekle();
    s.ek(false, false); s.tikla("Bütçe.xlsx"); s.ek(true, false); s.tikla("kayıt.wav"); s.tikla("notlar.txt"); s.ek(false, false);
    s.foto("cift-gece");
    s.t(VK_F6);
    // sürücüler
    s.tikla("Bu bilgisayar"); s.bekle(); s.t(VK_HOME); s.foto("pc");
    s.tus(VK_LEFT, false, false, true); s.bekle();
    // adres ve öneriler
    s.ctrl(VK_L); s.yaz(&format!("{y}\\")); s.dur(120); s.t(VK_DOWN); s.foto("adres"); s.t(VK_ESCAPE);
    // süzme
    s.ctrl(VK_F); s.yaz("te"); s.dur(30); s.foto("suzme"); s.yaz("xyz"); s.dur(30); s.foto("suzme-bos"); s.t(VK_ESCAPE);
    // satırda ad
    s.tikla("Teklif 10.docx"); s.t(VK_F2); s.foto("adlandirma"); s.t(VK_ESCAPE);
    // bildirim ve süren iş
    s.p.ile::<Gezgin, _>(|g, p| { g.bildir("3 öğe geri dönüşüm kutusuna taşındı".into(), false, p); g.bildirim.as_mut().unwrap().geri = true; });
    s.foto("bildirim");
}
#[test] fn goruntuler_sorular() {
    use depo::*; use isler::*;
    let k = ornek();
    let y = yazi(&k);
    saatte(8.7, 0x7A4A3A);
    let s = ac(&[y.clone()], 1120.0, 720.0);
    let kapat = || { s.t(VK_ESCAPE); s.dur(20) };
    s.ctrl(VK_A); s.t(VK_F2); s.foto("toplu"); kapat();
    s.tikla("Teklif 2.docx"); s.tus(VK_DELETE, false, true, false); s.foto("onay"); kapat();
    let o = |ad: &str, b, t: i64| Oge { ad: ad.into(), yol: format!(r"{y}\{ad}"), klasor: false, boyut: b, tarih: (G + t + 11_644_473_600) * 10_000_000, oznitelik: 0 };
    let c = Cakisma { kaynak: o("Sunum.pptx", 8_430_112, 30_000), hedef: o("Sunum.pptx", 7_902_331, -400_000), kalan: 4 };
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::cakisma(c, Box::new(|_, _| {})), p)); s.foto("cakisma"); kapat();
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::giris("ftp://ali@ftp.ornek.org".into(), Some("Sunucu bu kullanıcı adını ya da parolayı kabul etmedi.".into()), Box::new(|_| {})), p)); s.yaz("gizli"); s.foto("giris"); kapat();
    s.tikla("Kapadokya.png"); s.tus(VK_RETURN, false, false, true); s.dur(150); s.foto("ozellik"); kapat();
    s.p.ile::<Gezgin, _>(|g, p| g.sunucuya_baglan(p)); s.foto("sunucu"); kapat();
    s.sag_tikla("Kapadokya.png"); let m = sahne::sahne_bul::<menu::MenuGorunum>().unwrap(); m.kaydet(Path::new("target/dosya-menu.png"), Some((Renk::h(0x20242C), Renk::h(0x20242C))));
}
#[test] fn goruntuler_dar() {
    let k = ornek();
    let y = yazi(&k);
    saatte(6.9, 0x2A4A7B);
    let l: Vec<String> = (0..12).map(|i| if i % 3 == 0 { y.clone() } else { format!(r"{y}\{}", ["Tatil 2026", "Faturalar", "Arşiv"][i % 3]) }).collect();
    let s = ac(&l, 860.0, 460.0);
    s.tikla("kayıt.wav"); s.dur(500); s.foto("dar");
    s.g(|g| g.oniz_acik = false); s.t(VK_F6); s.bekle(); s.foto("dar-cift"); s.t(VK_F6);
    s.cift_tikla("Arşiv"); s.bekle(); s.foto("bos");
    s.p.ile::<Gezgin, _>(|g, p| g.sekme_ac(format!(r"{y}\yok\yok"), p)); s.bekle(); s.foto("hata");
    s.boyutla(1500.0, 900.0);
    s.p.ile::<Gezgin, _>(|g, p| { g.yan_acik = false; g.oniz_acik = true; g.git(y.clone(), p) }); s.bekle(); s.tikla("kayıt.wav"); s.dur(600);
    s.p.ile::<Gezgin, _>(|g, p| { g.is_yap(p, false, |_| Default::default(), |_, _, _| {}); let n = g.isler.last_mut().unwrap(); n.durum = depo::Ilerleme { ne: "24 öğe kopyalanıyor".into(), oran: 0.62, ayrinti: "Kapadokya.png".into() } });
    s.foto("islem");
}

// ---------- akışlar
fn uc_satir(ad: &str) -> (PathBuf, String) { sinama_baslat(); let k = klasor(ad); for a in ["b klasör", "a klasör"] { std::fs::create_dir(k.join(a)).unwrap() } for i in [1, 2, 10, 3] { std::fs::write(k.join(format!("dosya {i}.txt")), "x".repeat(i * 10)).unwrap() } std::fs::write(k.join("a klasör").join("iç.md"), "alfa\nBeta gamma\n").unwrap(); let y = yazi(&k); (k, y) }

#[test] fn gezinme() {
    let (_k, y) = uc_satir("gezinme");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    assert_eq!(s.adlar(), ["a klasör", "b klasör", "dosya 1.txt", "dosya 2.txt", "dosya 3.txt", "dosya 10.txt"]);
    s.cift_tikla("a klasör"); s.bekle(); assert_eq!((s.adlar(), s.y(|y| y.geri.len())), (vec!["iç.md".to_string()], 1));
    s.t(VK_BACK); s.bekle(); assert_eq!((s.y(|x| x.yol.clone()), s.secili()), (y.clone(), vec!["a klasör".to_string()]), "yukarı çıkınca gelinen klasör seçili");
    s.tus(VK_LEFT, false, false, true); s.bekle(); assert!(s.y(|x| x.yol.ends_with("a klasör")));
    s.tus(VK_RIGHT, false, false, true); s.bekle(); assert_eq!(s.y(|x| (x.yol == y, x.ileri.len(), x.geri.len())), (true, 0, 2));
    s.p.ile::<Gezgin, _>(|g, p| g.olay(&Olay::Bas { d: Dugme::Geri, x: 5.0, y: 5.0, adet: 1 }, p)); s.bekle(); assert!(s.y(|x| x.yol.ends_with("a klasör")));
    // adres: dosya yazılırsa klasörü açılır, dosya seçilir; Tab öneriyi tamamlar
    s.ctrl(VK_L); assert!(s.g(|g| g.adres.as_ref().unwrap().metin.ends_with("a klasör")));
    s.yaz(&format!("{y}\\dosya 3.txt")); s.t(VK_RETURN); s.bekle(); s.bekle(); assert_eq!(s.secili(), ["dosya 3.txt"]);
    s.ctrl(VK_L); s.yaz(&format!("{y}\\b")); s.dur(100); assert_eq!(s.g(|g| g.adres.as_ref().unwrap().oneriler.len()), 1); s.t(VK_TAB); assert!(s.g(|g| g.adres.as_ref().unwrap().metin.ends_with("b klasör\\"))); s.t(VK_RETURN); s.bekle(); assert!(s.adlar().is_empty()); assert!(s.bul("Dosya listesi").is_some());
    // bulunamayan: eski liste durur, neden yazar
    s.ctrl(VK_L); s.yaz(&format!("{y}\\yok")); s.t(VK_RETURN); s.bekle(); assert!(s.y(|x| x.yol.ends_with("b klasör"))); assert!(s.g(|g| g.bildirim.as_ref().unwrap().yazi.contains("bulunamadı")));
    s.ctrl(VK_L); s.yaz("x"); s.t(VK_ESCAPE); assert!(s.g(|g| g.adres.is_none()));
    // yol parçası ve boş yere çift tık
    s.tikla("gezinme"); s.bekle(); assert_eq!(s.adlar().len(), 6);
    let k = s.bul("Dosya listesi").unwrap(); s.cift_tikla_yer(k.mx(), k.alt_y() - 20.0); s.bekle(); assert!(s.y(|x| x.yol.ends_with("b klasör")), "boş yere çift tık geri götürür");
}
#[test] fn secim_ve_klavye() {
    let (_k, y) = uc_satir("secim");
    let s = ac(&[y], 1200.0, 700.0);
    s.tikla("dosya 1.txt"); s.ek(false, true); s.tikla("dosya 3.txt"); assert_eq!(s.secili(), ["dosya 1.txt", "dosya 2.txt", "dosya 3.txt"]);
    s.ek(true, false); s.tikla("dosya 2.txt"); s.ek(false, false); assert_eq!(s.secili(), ["dosya 1.txt", "dosya 3.txt"]); assert_eq!(s.y(|y| y.ozet), (2, 40));
    // seçili gruptaki öğeye basınca seçim, bırakılınca teke iner; sürükleyince grup kalır
    s.tikla("dosya 1.txt"); assert_eq!(s.secili(), ["dosya 1.txt"]);
    s.t(VK_DOWN); assert_eq!(s.secili(), ["dosya 2.txt"]); s.tus(VK_END, false, true, false); assert_eq!(s.secili().len(), 3); s.t(VK_HOME); assert_eq!(s.secili(), ["a klasör"]);
    s.ctrl(VK_A); s.ctrl(VK_I); assert!(s.secili().is_empty()); s.ctrl(VK_A); assert_eq!(s.y(|y| y.secim.adet()), 6);
    let k = s.bul("Dosya listesi").unwrap(); s.tikla_yer(k.mx(), k.alt_y() - 10.0); assert!(s.secili().is_empty(), "boş yere tık seçimi bırakır");
    s.yaz("do"); assert_eq!(s.secili(), ["dosya 1.txt"]); s.yaz("sya 1"); assert_eq!(s.secili(), ["dosya 1.txt"]); s.yaz("0"); assert_eq!(s.secili(), ["dosya 10.txt"]);
    s.zaman_ileri(1500.0); s.yaz("b"); assert_eq!(s.secili(), ["b klasör"]);
    // seçim çerçevesi
    let r = s.bul("dosya 10.txt").unwrap(); s.surukle((r.x + 40.0, r.alt_y() + 60.0), (r.x + 90.0, r.y - 20.0)); assert_eq!(s.secili(), ["dosya 3.txt", "dosya 10.txt"]); assert!(s.g(|g| g.kement.is_none()));
    // çizim sırasında gelen odak istekleri: satıra tıklayınca klavye listeye geçer
    s.ctrl(VK_F); s.tikla("dosya 1.txt"); s.t(VK_DOWN); assert_eq!(s.secili(), ["dosya 2.txt"]); s.tikla("Yeniden adlandır (F2)"); s.dur(20); s.yaz("Q"); assert_eq!(s.y(|y| y.adlanan.as_ref().unwrap().metin.clone()), "Q.txt"); s.t(VK_ESCAPE);
    let r = s.bul("dosya 10.txt").unwrap(); s.surukle((r.x + 40.0, r.alt_y() + 60.0), (r.x + 90.0, r.y - 20.0));
    // sıralama seçimi korur
    s.tikla("Sırala: Boyut"); s.tikla("Sırala: Boyut"); assert_eq!(s.adlar()[..4], ["a klasör", "b klasör", "dosya 10.txt", "dosya 3.txt"]); assert_eq!(s.secili().len(), 2);
}
#[test] fn sekmeler() {
    let (_k, y) = uc_satir("sekmeler");
    let a = format!(r"{y}\a klasör");
    let s = ac(&[y.clone(), a.clone()], 1200.0, 700.0);
    let l = |s: &Sahne2| s.g(|g| (g.sekmeler.iter().map(|y| yol::ad(y.hedef()).to_string()).collect::<Vec<_>>().join(" "), g.aktif));
    assert!(!s.g(|g| g.sekmeler[1].hazir), "görünmeyen sekme okunmaz");
    s.ctrl(VK_T); s.bekle(); assert_eq!(l(&s), ("sekmeler a klasör sekmeler".into(), 2));
    s.ctrl(VK_TAB); s.bekle(); assert_eq!(s.g(|g| g.aktif), 0); s.tus(VK_TAB, true, true, false); assert_eq!(s.g(|g| g.aktif), 2);
    s.tikla("Sekme: a klasör"); s.bekle(); assert_eq!(s.adlar(), ["iç.md"]);
    let k = s.bul("Sekme: a klasör").unwrap(); s.surukle((k.mx(), k.my()), (k.mx() + 140.0, k.my())); assert_eq!(l(&s), ("sekmeler sekmeler a klasör".into(), 2)); assert!(s.g(|g| g.sekme_surukle.is_none()));
    let k = s.bul("Sekme: a klasör").unwrap(); s.bas(Dugme::Orta, k.mx(), k.my()); s.birak(Dugme::Orta, k.mx(), k.my()); s.dur(20); assert_eq!(l(&s), ("sekmeler sekmeler".into(), 1));
    s.tus(VK_T, true, true, false); s.bekle(); assert_eq!(l(&s), ("sekmeler sekmeler a klasör".into(), 2));
    s.ctrl(VK_W); s.ctrl(VK_W); assert_eq!(l(&s).1, 0);
    s.p.ile::<Gezgin, _>(|g, p| g.disaridan(Some(a.clone()), p)); s.bekle(); assert_eq!(s.g(|g| (g.sekmeler.len(), g.yer().yol == a)), (2, true));
    // klasöre orta tık arkada açar
    s.tikla("Sekme: sekmeler"); s.bekle(); let k = s.bul("b klasör").unwrap(); s.bas(Dugme::Orta, k.mx(), k.my()); s.birak(Dugme::Orta, k.mx(), k.my()); s.dur(20); assert_eq!(s.g(|g| (g.sekmeler.len(), g.aktif)), (3, 0));
}
#[test] fn canli_degisiklik() {
    let (k, y) = uc_satir("canli");
    let s = ac(&[y], 1200.0, 700.0);
    s.tikla("dosya 2.txt"); s.dur(200);
    std::fs::write(k.join("0 yeni.txt"), "1").unwrap(); std::fs::remove_file(k.join("dosya 1.txt")).unwrap();
    assert!(s.0.bekle(3000, || s.adlar().first().is_some_and(|_| s.adlar().contains(&"0 yeni.txt".to_string()) && !s.adlar().contains(&"dosya 1.txt".to_string()))), "{:?}", s.adlar());
    assert_eq!(s.secili(), ["dosya 2.txt"]);
    std::fs::rename(k.join("dosya 2.txt"), k.join("zz.txt")).unwrap(); assert!(s.0.bekle(3000, || s.secili() == ["zz.txt"]), "adı değişen seçili kalır: {:?}", s.secili());
    // ad yazılırken satırlar kaymaz; bitince işlenir
    s.t(VK_F2); assert!(s.y(|y| y.adlanan.is_some())); std::fs::write(k.join("1.txt"), "1").unwrap(); s.dur(400); assert!(!s.adlar().contains(&"1.txt".to_string())); s.t(VK_ESCAPE); s.dur(50); assert!(s.adlar().contains(&"1.txt".to_string()));
    // önizlenen dosya değişince önizleme yenilenir, değişmeyince yerinde kalır
    s.tikla("dosya 3.txt"); s.dur(150); s.bekle(); assert!(matches!(s.g(|g| std::mem::take(&mut g.oniz.icerik)), Icerik::Metin(_))); s.t(VK_F5); s.bekle(); s.dur(100); assert!(matches!(s.g(|g| std::mem::take(&mut g.oniz.icerik)), Icerik::Bos), "tazeleme değişmeyen önizlemeyi yeniden yüklemez");
    std::fs::write(k.join("dosya 3.txt"), "yeni içerik").unwrap(); assert!(s.0.bekle(3000, || s.g(|g| matches!(&g.oniz.icerik, Icerik::Metin(m) if m.satirlar[0] == "yeni içerik"))));
    // sel gibi değişiklik: izleyici taşar, liste yine eksiksiz olur
    for i in 0..1500 { std::fs::write(k.join(format!("sel {i}.bin")), "").unwrap() } assert!(s.0.bekle(8000, || s.adlar().iter().filter(|a| a.starts_with("sel ")).count() == 1500), "{}", s.adlar().len());
    for i in 0..1500 { std::fs::remove_file(k.join(format!("sel {i}.bin"))).unwrap() } assert!(s.0.bekle(8000, || !s.adlar().iter().any(|a| a.starts_with("sel ")))); s.bekle();
    // açık klasör silinirse üstüne çıkar
    s.cift_tikla("b klasör"); s.bekle(); s.dur(150); std::fs::remove_dir(k.join("b klasör")).unwrap(); assert!(s.0.bekle(4000, || s.y(|y| y.yol.ends_with("canli")) ), "{}", s.y(|y| y.yol.ends_with("b klasör")));
}
#[test] fn suzme_arama_gizli() {
    let (k, y) = uc_satir("suzme");
    std::fs::write(k.join("gizli.txt"), "").unwrap(); let _ = std::process::Command::new("attrib").arg("+h").arg(k.join("gizli.txt")).status();
    let s = ac(&[y], 1200.0, 700.0);
    assert!(!s.adlar().contains(&"gizli.txt".to_string())); s.ctrl(VK_H); s.bekle(); assert!(s.adlar().contains(&"gizli.txt".to_string())); s.ctrl(VK_H); s.bekle(); assert_eq!(s.adlar().len(), 6);
    s.ctrl(VK_F); s.yaz("KLASOR"); assert_eq!(s.adlar(), ["a klasör", "b klasör"]); s.t(VK_DOWN); assert_eq!(s.secili(), ["a klasör"]);
    s.t(VK_ESCAPE); assert_eq!((s.adlar().len(), s.y(|y| y.suz.clone())), (6, String::new()));
    // sekmeye bağlı süzme: başka sekmede görünmez
    s.ctrl(VK_F); s.yaz("10"); s.ctrl(VK_T); s.bekle(); assert_eq!(s.adlar().len(), 6); s.tus(VK_TAB, true, true, false); assert_eq!(s.adlar(), ["dosya 10.txt"]);
    // arama kipi: sonuçlar parça parça gelir (arayüz sınaması, sonuçları elle verir)
    s.ctrl(VK_F); s.t(VK_RETURN); assert!(s.0.bekle(8000, || s.y(|y| y.arama.as_ref().is_some_and(|a| a.bitti))));
    s.t(VK_ESCAPE); s.bekle(); assert_eq!((s.adlar().len(), s.y(|y| y.arama.is_none())), (6, true));
}
#[test] fn birakma_hedefleri() {
    use isler::BirakOlay::*;
    let (_k, y) = uc_satir("birakma");
    let s = ac(&[y.clone(), format!(r"{y}\a klasör")], 1200.0, 700.0);
    let u = |s: &Sahne2, ad: &str| { let k = s.bul(ad).unwrap(); s.p.ile::<Gezgin, _>(|g, p| g.birakma(Uzerinde(k.x + 30.0, k.my()), p)).unwrap() };
    assert_eq!(u(&s, "b klasör"), Some(format!(r"{y}\b klasör"))); s.durul(); assert!(s.g(|g| g.ustunde.is_some()));
    assert_eq!(u(&s, "dosya 1.txt"), Some(y.clone()), "dosyanın üstü, açık klasördür");
    assert_eq!(u(&s, "Bu bilgisayar"), None); assert_eq!(u(&s, "Yerel Disk (C:)").as_deref(), Some(r"C:\"));
    assert_eq!(u(&s, "Sekme: a klasör"), Some(format!(r"{y}\a klasör"))); s.zaman_ileri(800.0); s.bekle(); assert_eq!(s.g(|g| g.aktif), 1, "sekmenin üstünde beklenince açılır");
    // yan panelin boş yerine bırakılan klasör sık kullanılanlara eklenir, dosya eklenmez
    s.boyutla(1200.0, 900.0); let k = s.bul("Ayarlar").unwrap(); let yer = (k.mx(), k.y - 12.0);
    s.p.ile::<Gezgin, _>(|g, p| g.birakma(Birakildi(vec![format!(r"{y}\b klasör"), format!(r"{y}\dosya 1.txt")], false, yer.0, yer.1), p));
    assert!(s.0.bekle(2000, || s.g(|g| g.yerler.sik.len() == 3))); assert_eq!(s.g(|g| g.yerler.sik[2].clone()), format!(r"{y}\b klasör"));
    // kendi içine ya da bulunduğu yere bırakma iş başlatmaz
    s.tikla("Sekme: birakma"); s.bekle(); let k = s.bul("b klasör").unwrap();
    s.p.ile::<Gezgin, _>(|g, p| { g.birakma(Birakildi(vec![format!(r"{y}\b klasör")], true, k.mx(), k.my()), p); g.birakma(Birakildi(vec![format!(r"{y}\dosya 1.txt")], true, k.mx(), k.alt_y() + 60.0), p); }); assert!(s.g(|g| g.isler.is_empty()));
}
#[test] fn sorular_ve_isler() {
    let (_k, y) = uc_satir("sorular");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    s.tikla("dosya 1.txt"); s.tus(VK_DELETE, false, true, false); assert!(s.bul("dosya 1.txt").is_none(), "arkadaki liste etkileşimsiz"); assert!(s.bul("Kalıcı olarak sil").is_some());
    s.t(VK_ESCAPE); s.dur(10); assert!(s.g(|g| g.sorular.is_empty() && g.isler.is_empty())); assert!(s.bul("dosya 1.txt").is_some());
    s.ctrl(VK_A); s.t(VK_F2); s.yaz("a/b"); assert!(s.bul("Yeniden adlandır").is_none(), "geçersiz ad kabul edilmez"); s.t(VK_RETURN); assert_eq!(s.g(|g| g.sorular.len()), 1); s.tikla("Vazgeç"); s.dur(20); assert!(s.g(|g| g.sorular.is_empty()));
    // çakışma ve oturum soruları yanıtını işe geri verir
    let r = Arc::new(std::sync::Mutex::new(None)); let r2 = r.clone();
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::cakisma(isler::Cakisma { kaynak: Default::default(), hedef: Default::default(), kalan: 2 }, Box::new(move |a, b| *kilit(&r2) = Some((a, b)))), p)); s.durul();
    s.tikla("Kalan 2 çakışmada da böyle yap"); s.tikla("Atla"); s.dur(20); assert_eq!(*kilit(&r), Some((isler::CakismaYanit::Atla, true)));
    let r = Arc::new(std::sync::Mutex::new(None)); let r2 = r.clone();
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::giris("ftp://s:21".into(), None, Box::new(move |f| *kilit(&r2) = Some(f.map(|f| (f.kullanici, f.parola, f.hatirla))))), p)); s.durul();
    s.yaz("ali"); s.t(VK_TAB); s.yaz("p1"); s.tikla("Parolayı bu bilgisayarda hatırla"); s.tikla("Bağlan"); s.dur(20); assert_eq!(*kilit(&r), Some(Some(("ali".into(), "p1".into(), true))));
    // süren iş: Esc durdurur, kapatırken sorulur
    let i = depo::Iptal::default(); let i2 = i.clone();
    s.p.ile::<Gezgin, _>(|g, p| g.is_yap(p, true, move |_| i2, |_, _, _| {})); s.durul(); s.t(VK_ESCAPE); assert!(i.edildi());
    s.p.ile::<Gezgin, _>(|g, p| g.kapanis(p)); s.durul(); assert!(s.bul("Durdur ve kapat").is_some()); s.t(VK_ESCAPE); s.dur(10); assert!(s.p.acik());
    // özellikler sayar
    s.tikla("a klasör"); s.tus(VK_RETURN, false, false, true); s.dur(200); assert!(s.g(|g| matches!(g.sorular.front(), Some(Soru::Ozellik(_))))); s.t(VK_RETURN); s.dur(10); assert!(s.g(|g| g.sorular.is_empty()));
    s.sag_tikla("dosya 1.txt"); let m = sahne::sahne_bul::<menu::MenuGorunum>().unwrap(); assert_eq!(m.adlar()[..4], ["Aç", "Birlikte aç…", "Kes", "Kopyala"]); m.t(VK_ESCAPE); s.dur(10);
    s.ctrl(VK_C); s.tus(VK_C, true, true, false); assert_eq!(pano::yazi_al().as_deref(), Some(format!(r"{y}\dosya 1.txt").as_str()));
}
#[test] fn medya_onizleme() {
    let (k, y) = uc_satir("medya");
    std::fs::write(k.join("s.wav"), oynatici::sinama::wav(2)).unwrap();
    let s = ac(&[y], 1200.0, 700.0);
    s.tikla("s.wav"); let hazir = s.0.bekle(5000, || s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if kilit(&m.durum).hazir || kilit(&m.durum).hata)));
    assert!(hazir); let d = s.g(|g| if let Icerik::Medya(m) = &g.oniz.icerik { kilit(&m.durum).clone() } else { unreachable!() });
    if d.hata { return } // Windows "N": Media Foundation yok
    assert!((d.sure - 2.0).abs() < 0.1, "{}", d.sure);
    s.g(|g| if let Icerik::Medya(m) = &g.oniz.icerik { m.git(1.5) }); assert!(s.0.bekle(2000, || s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if (kilit(&m.durum).konum - 1.5).abs() < 0.1))));
    // silinecek dosyayı bırakır
    s.g(|g| g.oniz.birak_yollar(&[yazi(&k.join("s.wav"))])); assert!(s.0.bekle(2000, || s.g(|g| g.oniz.serbest()))); std::fs::remove_file(k.join("s.wav")).unwrap();
}
/// Süren iş çalan dosyayı bekliyorken önizleme onu yeniden açmaz (açarsa kendi tuttuğumuz dosya taşınamaz); iş bitince geri gelir.
#[test] fn medya_iste_yeniden_acilmaz() {
    let (k, y) = uc_satir("medyais");
    std::fs::write(k.join("s.wav"), oynatici::sinama::wav(2)).unwrap();
    let s = ac(&[y], 1200.0, 700.0);
    let medya = || s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if kilit(&m.durum).hazir || kilit(&m.durum).hata));
    s.tikla("s.wav"); assert!(s.0.bekle(5000, medya));
    let b = Arc::new(std::sync::Mutex::new(None::<isler::Bildir>)); let b2 = b.clone(); let d = yazi(&k.join("s.wav"));
    s.p.ile::<Gezgin, _>(|g, p| { g.oniz.birak_yollar(&[d]); g.is_yap(p, false, move |h| { *kilit(&b2) = Some(h); depo::Iptal::default() }, |_, _, _| {}) });
    assert!(s.0.bekle(3000, || kilit(&b).is_some())); s.dur(300); assert!(!s.g(|g| matches!(g.oniz.icerik, Icerik::Medya(_))), "iş sürerken yeniden açıldı");
    let h = kilit(&b).take().unwrap(); h(isler::IsDurum::Bitti(depo::Sonuc { tamam: true, ..Default::default() })); assert!(s.0.bekle(5000, medya), "iş bitince önizleme döner");
    // önizlenen dosyayı başka program silebilir, adını değiştirebilir
    std::fs::rename(k.join("s.wav"), k.join("t.wav")).unwrap(); std::fs::remove_file(k.join("t.wav")).unwrap();
}
/// Binlerce öğenin toplu adı her karede baştan hesaplanmaz.
#[test] fn toplu_ad_hizli() {
    let (_k, y) = uc_satir("topluhiz");
    let s = ac(&[y], 1200.0, 700.0);
    let l: Vec<Arc<tara::Satir>> = (0..30_000).map(|i| Arc::new(tara::Satir::yeni(format!("a{i}.txt"), false, 0, 0, 0))).collect();
    let t = soru::Toplu { metin: "yeni #".into(), yollar: vec![], l, var: (0..30_000).map(|i| format!("b{i}.txt")).collect(), hazir: Default::default() };
    let b = std::time::Instant::now();
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::Toplu(t), p)); s.durul(); s.durul(); assert!(b.elapsed().as_secs() < 4, "{:?}", b.elapsed());
    s.yaz("b#"); assert!(s.bul("Yeniden adlandır").is_none(), "b12345.txt var"); s.t(VK_ESCAPE);
}
/// Klasör boyutları birikerek gelir, hepsi yerini bulur.
#[test] fn klasor_boyutlari() {
    let (k, y) = uc_satir("boyutlar");
    for i in 0..300 { let d = k.join(format!("k{i}")); std::fs::create_dir(&d).unwrap(); std::fs::write(d.join("x"), "x".repeat(i + 1)).unwrap() }
    let s = ac(&[y], 1200.0, 700.0);
    s.ctrl(VK_A); s.p.ile::<Gezgin, _>(|g, p| g.boyut_hesapla(p)); assert!(s.0.bekle(20_000, || s.g(|g| g.isler.is_empty())));
    assert_eq!(s.y(|y| (y.boyutlar.len(), y.ozet)), (302, (306, 160 + 16 + 300 * 301 / 2)));
    s.p.ile::<Gezgin, _>(|g, p| g.ozellikler(p)); assert!(s.0.bekle(20_000, || s.g(|g| matches!(g.sorular.front(), Some(Soru::Ozellik(o)) if o.bitti() == Some((160 + 16 + 300 * 301 / 2, 305, 302)))))); s.t(VK_ESCAPE);
}
/// Elle (Windows'un kendi videolarından biriyle): `cargo test --profile hizli video_karesi -- --ignored`
#[test] #[ignore] fn video_karesi() {
    fn ara(k: &Path, d: u8) -> Option<PathBuf> { std::fs::read_dir(k).ok()?.flatten().find_map(|e| { let y = e.path(); if y.is_dir() { (d > 0).then(|| ara(&y, d - 1)).flatten() } else { simgeler::uzantisi(&e.file_name().to_string_lossy(), &[".mp4", ".wmv"]).then_some(y) } }) }
    let (k, y) = uc_satir("video");
    let Some(v) = ara(Path::new(r"C:\Windows"), 4) else { return println!("video yok") };
    let ad = format!("film.{}", v.extension().unwrap().to_string_lossy()); std::fs::copy(&v, k.join(&ad)).unwrap();
    let s = ac(&[y], 1200.0, 700.0);
    s.tikla(&ad); assert!(s.0.bekle(8000, || s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if kilit(&m.durum).kare.is_some())))); s.tikla("Oynat"); s.dur(700);
    s.g(|g| if let Icerik::Medya(m) = &g.oniz.icerik { m.git(2.0) }); s.dur(500); s.foto("video");
    s.g(|g| if let Icerik::Medya(m) = &g.oniz.icerik { let d = kilit(&m.durum); let k = d.kare.as_ref().unwrap(); println!("{}x{} kare, {} ayrı renk", k.en, k.boy, k.veri.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect::<std::collections::HashSet<_>>().len()) });
    assert!(s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if kilit(&m.durum).konum > 0.2)));
}
/// Elle: `cargo test --profile hizli arayuz_yuz_bin -- --ignored --nocapture`
#[test] #[ignore] fn arayuz_yuz_bin() {
    let k = concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama/yuzbin").replace('/', "\\");
    if !Path::new(&k).exists() { return println!("önce yuz_bin") }
    let (_b, y) = uc_satir("bos");
    let s = ac(&[y], 1200.0, 700.0);
    let b = std::time::Instant::now();
    s.p.ile::<Gezgin, _>(|g, p| g.git(k, p));
    let (mut ilk, mut en_uzun) = (None, 0.0f64);
    while s.y(|y| y.yukleme.is_some()) { let t = std::time::Instant::now(); dongu::pompala(0); en_uzun = en_uzun.max(t.elapsed().as_secs_f64() * 1e3); if s.y(|y| y.gor.len() > 100) { ilk.get_or_insert(b.elapsed()); } }
    println!("ilk satırlar {:?}, hepsi {:?}, en uzun arayüz turu {en_uzun:.1} ms", ilk.unwrap(), b.elapsed());
    for (ad, f) in [("hepsini seç", (&|s: &Sahne2| s.tus(VK_A, true, false, false)) as &dyn Fn(&Sahne2)), ("sona git", &|s| s.t(VK_END)), ("süz", &|s| { s.ctrl(VK_F); s.yaz("ça"); }), ("çiz", &|s| s.p.ciz_kare())] { let t = std::time::Instant::now(); f(&s); println!("{ad}: {:?}", t.elapsed()); }
}
/// Gerçek işlerle uçtan uca (isler/ iskeletken atlanır). Silme yok: kullanıcının geri dönüşüm kutusuna dokunulmaz.
/// Birden çok öğe olmadıysa hangileri olduğu ve nedeni pencerede söylenir.
#[test] fn olmayan_ogeler() {
    let h: Vec<String> = (1..=11).map(|i| format!("{i}.txt: açık")).collect(); let m = gezgin::hata_listesi(&h); assert_eq!((m.lines().count(), m.lines().last()), (9, Some("… ve 3 hata daha"))); assert_eq!(gezgin::hata_listesi(&h[..2]), "1.txt: açık\n2.txt: açık");
    let (k, y) = uc_satir("olmayan");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    let l = ["dosya 1.txt", "dosya 2.txt", "dosya 3.txt"].map(|a| yol::birlestir(&y, a)).to_vec();
    let acik = ["dosya 1.txt", "dosya 2.txt"].map(|a| std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::File::options().read(true), 0).open(k.join(a)).unwrap());
    let hedef = yol::birlestir(&y, "b klasör");
    s.p.ile::<Gezgin, _>(|g, p| g.is_yap(p, true, move |b| isler::kopyala(l, hedef, false, b), |_, _, _| {}));
    assert!(s.0.bekle(8000, || s.g(|g| !g.sorular.is_empty()))); drop(acik);
    s.g(|g| match g.sorular.front() { Some(Soru::Bilgi { baslik, metin }) => { assert_eq!(metin.lines().count(), 2, "{metin}"); assert!(metin.contains("dosya 1.txt") && metin.contains("dosya 2.txt") && !baslik.contains("dosya 1.txt"), "{baslik} / {metin}") } _ => panic!("liste penceresi yok") });
    s.foto("olmayanlar"); s.t(VK_RETURN); s.dur(20); assert!(s.g(|g| g.sorular.is_empty())); assert!(k.join("b klasör").join("dosya 3.txt").exists());
}
#[test] fn gercek_islerle() {
    let (k, y) = uc_satir("isler");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    let bitti = || { assert!(s.0.bekle(8000, || s.g(|g| g.isler.is_empty())), "iş bitmedi"); s.bekle(); };
    s.tus(VK_N, true, true, false); bitti(); s.dur(50);
    if s.g(|g| g.bildirim.as_ref().is_some_and(|b| b.yazi.contains("hazır değil"))) { return }
    assert_eq!(s.y(|y| y.adlanan.as_ref().map(|a| a.metin.clone())).as_deref(), Some("Yeni klasör"), "yeni klasörün adı hemen yazılır: {:?}", s.adlar());
    s.yaz("Projeler"); s.t(VK_RETURN); bitti(); assert_eq!(s.secili(), ["Projeler"]); assert!(k.join("Projeler").is_dir() && !k.join("Yeni klasör").exists());
    // aynı ad: hata bildirilir, dosya durur
    s.tikla("dosya 1.txt"); s.t(VK_F2); s.yaz("dosya 2"); s.t(VK_RETURN); bitti(); assert!(k.join("dosya 1.txt").exists()); assert!(s.g(|g| g.bildirim.as_ref().is_some_and(|b| b.hata) || !g.sorular.is_empty())); s.t(VK_ESCAPE); s.dur(20);
    // toplu ad ve geri alma
    s.tikla("dosya 1.txt"); s.ek(false, true); s.tikla("dosya 10.txt"); s.ek(false, false); s.t(VK_F2); s.yaz("rapor #"); s.t(VK_RETURN); s.dur(20); bitti(); assert!(s.adlar().contains(&"rapor 04.txt".to_string()), "{:?}", s.adlar());
    s.ctrl(VK_Z); bitti(); assert!(s.adlar().contains(&"dosya 10.txt".to_string()), "{:?}", s.adlar());
    // öbür bölmeye kopyala, çakışmada sor
    s.t(VK_F6); s.bekle(); s.cift_tikla("b klasör"); s.bekle(); s.t(VK_TAB); s.tikla("dosya 1.txt");
    s.p.ile::<Gezgin, _>(|g, p| { assert!(!g.sagda); g.diger_bolmeye(false, p) }); bitti(); assert!(k.join("b klasör").join("dosya 1.txt").exists());
    s.p.ile::<Gezgin, _>(|g, p| g.diger_bolmeye(false, p)); assert!(s.0.bekle(4000, || s.g(|g| matches!(g.sorular.front(), Some(Soru::Cakisma { .. }))))); s.tikla("İkisini de tut"); s.dur(20); bitti(); assert_eq!(std::fs::read_dir(k.join("b klasör")).unwrap().count(), 2);
    s.t(VK_F6);
    // arama: ad ve içerik
    s.ctrl(VK_F); s.yaz("iç"); s.t(VK_RETURN); assert!(s.0.bekle(4000, || s.y(|y| y.arama.as_ref().is_some_and(|a| a.bitti)))); assert_eq!(s.adlar(), ["iç.md"]); s.foto("arama");
    s.t(VK_ESCAPE); s.bekle(); s.tikla("Dosya içeriğinde ara"); s.yaz("GAMMA"); s.t(VK_RETURN); assert!(s.0.bekle(4000, || s.y(|y| y.arama.as_ref().is_some_and(|a| a.bitti)))); assert_eq!(s.adlar(), ["iç.md"]); s.dur(100);
    assert_eq!(s.y(|y| y.alinti.values().flatten().next().cloned()).as_deref(), Some("2: Beta gamma")); s.foto("arama-icerik"); s.t(VK_ESCAPE); s.bekle();
    // zip
    s.tikla("a klasör"); s.p.ile::<Gezgin, _>(|g, p| g.zip(false, p)); assert!(s.0.bekle(5000, || k.join("a klasör.zip").exists())); bitti(); assert_eq!(s.secili(), ["a klasör.zip"]);
    s.p.ile::<Gezgin, _>(|g, p| g.zip(true, p)); assert!(s.0.bekle(5000, || k.join("a klasör (2)").join("a klasör").join("iç.md").exists() || k.join("a klasör (2)").join("iç.md").exists()));
}

// ---------- gerçek süreçte görülen hata sınıfları
#[track_caller] fn durulur(s: &Sahne2, ne: &str) { let d = s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ne}: {d:?}");
    // kendini postalayan kare: canlandırma yok ama her kare bir yenisini ister
    // (yüklü bilgisayarda simgeler geç gelir, onların kareleri sayılmasın diye birkaç kez bakılır; döngü hiç durulmaz)
    let kac = || { let k = s.g(|g| g.simgeler.kare()); dongu::pompala(200); s.g(|g| g.simgeler.kare()) - k };
    assert!((0..25).any(|_| kac() < 6), "{ne}: girdi yokken durmadan çiziliyor") }
/// Her durumda çizim durulur: boşta işlemci kullanılmaz.
#[test] fn bosta_durulur() {
    let k = ornek();
    let y = yazi(&k);
    {
        let s = ac(&[y.clone()], 1280.0, 760.0);
        durulur(&s, "açık");
        let r = s.bul("Bütçe.xlsx").unwrap(); s.fare(r.mx(), r.my()); durulur(&s, "satırın üstünde");
        s.tikla("notlar.txt"); s.bekle(); durulur(&s, "metin önizlemesi");
        s.tikla("Kapadokya.png"); s.bekle(); durulur(&s, "resim önizlemesi");
        s.tikla("kayıt.wav"); s.0.bekle(5000, || s.g(|g| matches!(&g.oniz.icerik, Icerik::Medya(m) if kilit(&m.durum).hazir || kilit(&m.durum).hata))); durulur(&s, "duran ses önizlemesi");
        s.tikla("Arşiv"); s.bekle(); durulur(&s, "klasör önizlemesi");
        s.ctrl(VK_F); s.yaz("tek"); durulur(&s, "süzülmüş liste");
        s.t(VK_RETURN); s.0.bekle(4000, || s.y(|y| y.arama.as_ref().is_some_and(|a| a.bitti))); durulur(&s, "arama sonucu");
        s.t(VK_ESCAPE); s.bekle();
        s.ctrl(VK_L); s.yaz(&format!("{y}\\yok")); durulur(&s, "adres yazılırken"); s.t(VK_RETURN); s.bekle(); assert!(s.g(|g| g.bildirim.is_some())); durulur(&s, "hata bildirimi");
        s.tikla("notlar.txt"); s.t(VK_F2); durulur(&s, "ad kutusu"); s.t(VK_ESCAPE);
        s.tus(VK_DELETE, false, true, false); assert!(s.bul("Kalıcı olarak sil").is_some()); durulur(&s, "soru"); s.t(VK_ESCAPE); s.dur(10);
        s.tus(VK_2, true, true, false); s.bekle(); durulur(&s, "karo görünümü");
        s.t(VK_F6); s.bekle(); durulur(&s, "çift bölme");
        s.p.ile::<Gezgin, _>(|g, p| g.is_yap(p, true, |_| depo::Iptal::default(), |_, _, _| {})); s.durul(); durulur(&s, "süren iş");
        s.g(|g| { g.isler.clear(); let y = g.yer_mut(); y.hazir = false; y.yukleme = Some(sekme::Yukleme { hedef: r"Z:\uzak".into(), nasil: sekme::Nasil::Ilk, bas: dongu::zaman(), izleyici: None, bekleyen: vec![] }) }); s.durul(); durulur(&s, "açılıyor");
        assert!(s.g(|g| g.yer().yukleme.is_some()), "bekleyen okuma kendiliğinden düşmez");
    }
    // açılamayan ilk klasör: hata sayfası
    let s = ac(&[format!("{y}\\yok")], 1000.0, 600.0);
    assert!(s.y(|y| y.hata.is_some())); durulur(&s, "hata sayfası");
}
/// Yavaş ama yanıt veren ağ klasörü 12 saniyede kesilmez; hiç yanıt vermeyen kesilir. Sürücünün türü diske sorulmaz.
#[test] fn yavas_ag_kesilmez() {
    let (_k, y) = uc_satir("yavasag");
    let s = ac(&[y], 1200.0, 700.0);
    let (no, bilet) = s.g(|g| { let y = g.yer_mut(); y.bilet += 1; y.yukleme = Some(sekme::Yukleme { hedef: r"Z:\büyük".into(), nasil: sekme::Nasil::Yeni, bas: 0.0, izleyici: None, bekleyen: vec![] }); (y.no, y.bilet) });
    s.p.ile::<Gezgin, _>(|g, p| g.sure_doldu(no, bilet, r"Z:\büyük", true, p)); assert!(s.y(|y| y.yukleme.is_some()) && s.g(|g| g.bildirim.is_none()), "satır gelmeye başladıysa beklenir");
    s.p.ile::<Gezgin, _>(|g, p| g.sure_doldu(no, bilet, r"D:\yerel", false, p)); assert!(s.y(|y| y.yukleme.is_some()), "yerel disk süreyle kesilmez");
    s.p.ile::<Gezgin, _>(|g, p| g.sure_doldu(no, bilet, r"Z:\büyük", false, p)); assert!(s.y(|y| y.yukleme.is_none()) && s.g(|g| g.bildirim.as_ref().is_some_and(|b| b.yazi.contains("yanıt vermiyor"))));
    assert!(s.g(|g| g.ag_mi(r"\\nas\ortak", false) && g.ag_mi(r"z:\x", false) && !g.ag_mi(r"C:\x", true) && g.ag_mi(r"Q:\x", true) && !g.ag_mi(r"Q:\x", false)));
}
/// Basılı tutulan tuş işi yinelemez; ikinci Del aynı öğeleri yeniden silmez; adres önerisinde eski tarama bırakılır.
#[test] fn tekrar_ve_iptal() {
    let (k, y) = uc_satir("tekrar");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    let bas = |v: VIRTUAL_KEY, ctrl: bool, shift: bool, tekrar: bool| { s.p.ile::<Gezgin, _>(|g, p| g.olay(&Olay::Tus { tus: v.0, ctrl, shift, alt: false, tekrar }, p)); s.dur(20) };
    s.tikla("a klasör");
    bas(VK_RETURN, false, false, true); s.bekle(); assert_eq!(s.adlar().len(), 6, "basılı tutulan Enter klasöre girmez");
    bas(VK_DOWN, false, false, true); assert_eq!(s.secili(), ["b klasör"], "ok tuşu yinelenir");
    bas(VK_T, true, false, true); assert_eq!(s.g(|g| g.sekmeler.len()), 1);
    bas(VK_DELETE, false, true, true); assert!(s.g(|g| g.sorular.is_empty()), "yinelenen Shift+Del soru açmaz");
    bas(VK_DELETE, false, true, false); assert!(s.bul("Kalıcı olarak sil").is_some()); s.t(VK_ESCAPE); s.dur(10);
    // silinmekte olan öğe için ikinci istek yok sayılır
    s.g(|g| { g.silinen.insert(format!(r"{y}\b klasör")); });
    bas(VK_DELETE, false, true, false); assert!(s.g(|g| g.sorular.is_empty() && g.isler.is_empty()) && k.join("b klasör").exists());
    s.g(|g| g.silinen.clear());
    // yazı kutusunda yineleme yazıya gider
    s.t(VK_F2); assert!(!s.p.ile::<Gezgin, _>(|g, p| g.tekrarsiz(VK_DELETE.0, p)).unwrap()); s.t(VK_ESCAPE);
    assert!(s.p.ile::<Gezgin, _>(|g, p| g.tekrarsiz(VK_DELETE.0, p)).unwrap());
    // adres önerisi
    s.ctrl(VK_L); s.yaz(&format!("{y}\\a")); let i = s.g(|g| g.adres.as_ref().unwrap().iptal.clone()); s.yaz(" "); assert!(i.edildi() && !s.g(|g| g.adres.as_ref().unwrap().iptal.edildi()));
    assert_eq!(tara::tara_esz(&format!("{y}\\a klasör"), false, &i, |_| {}), Err(1223), "vazgeçilen tarama diske gitmez");
    s.dur(100); assert_eq!(s.g(|g| g.adres.as_ref().unwrap().oneriler.len()), 1); s.t(VK_ESCAPE);
}
/// Adı boşlukla biten dosyada (Linux, NAS) F2 + Enter: kullanıcı bir şey yazmadı, ad kendiliğinden değişmez.
#[test] fn ad_kutusu_degismeyen_ad() {
    let (k, y) = uc_satir("adkutusu-bosluk"); let t = format!(r"\\?\{}\not ", k.display().to_string().replace('/', "\\")); std::fs::write(&t, "1").unwrap();
    let s = ac(&[y], 1200.0, 700.0); s.p.ile::<Gezgin, _>(|g, p| { let i = g.yer().gor.iter().position(|s| s.ad == "not ").unwrap(); g.yer_mut().yalniz(i); g.adlandir(p) }); s.dur(20); s.t(VK_RETURN); s.dur(30); s.0.bekle(4000, || s.g(|g| g.isler.is_empty())); s.bekle();
    assert!(s.adlar().contains(&"not ".to_string()), "{:?}", s.adlar()); std::fs::remove_file(&t).unwrap();
}
/// Sık kullanılanlar art arda değişince dosyada en son liste kalır: yavaş yazılan eskisi yenisinin üstüne düşmez.
#[test] fn sik_en_son_liste() {
    let (_, y) = uc_satir("sik-sirali"); let s = ac(&[y], 1200.0, 700.0);
    for t in 0..10 { let once = s.g(|g| g.yerler.sik.clone()); s.p.ile::<Gezgin, _>(|g, p| for i in 0..12 { g.sik_degis(format!(r"C:\sık {t} {i}"), true, p) }); let son = super::durum::sik_yaz(&s.g(|g| g.yerler.sik.clone()));
        s.0.bekle(400, || false); assert!(s.0.bekle(4000, || ayar::oku("sik.txt").as_deref() == Some(&son)), "tur {t}"); s.p.ile::<Gezgin, _>(|g, _| g.yerler.sik = once); }
}
/// Ad kutusu odağı yitirince: geçerli ad işlenir, geçersiz ad kutuda kalır; kare kare yeniden denenmez, odak çalınmaz.
#[test] fn ad_kutusu_odagi() {
    let (k, y) = uc_satir("adkutusu");
    let s = ac(&[y.clone()], 1200.0, 700.0);
    let ad = || s.y(|y| y.adlanan.as_ref().map(|a| a.metin.clone()));
    s.tikla("dosya 1.txt"); s.t(VK_F2); s.ctrl(VK_A); s.yaz("a:b"); s.tikla("dosya 3.txt"); s.dur(30);
    assert_eq!(ad().as_deref(), Some("a:b"), "geçersiz ad yitmez"); assert!(s.g(|g| g.bildirim.as_ref().is_some_and(|b| b.hata))); durulur(&s, "geçersiz ad");
    s.ctrl(VK_A); s.yaz("c.txt"); assert_eq!(ad().as_deref(), Some("c.txt"), "yazmaya devam edilir"); s.t(VK_ESCAPE); assert_eq!(ad(), None);
    // ad yazılırken soru açıldı
    s.t(VK_F2); s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::bilgi("Bir iş", "bitti"), p)); durulur(&s, "ad kutusu açıkken soru"); s.t(VK_ESCAPE); s.dur(20); s.t(VK_ESCAPE);
    // öbür bölmeye geçildi: orada kalan ad işlenir
    s.t(VK_F6); s.bekle(); s.t(VK_TAB); s.p.ile::<Gezgin, _>(|g, p| { let i = g.yer().gor.iter().position(|s| s.ad == "dosya 1.txt").unwrap(); g.yer_mut().yalniz(i); g.adlandir(p) }); s.dur(20); s.ctrl(VK_A); s.yaz("a.txt"); assert!(!s.g(|g| g.sagda));
    s.p.ile::<Gezgin, _>(|g, p| g.bolme_sec(true, p)); s.dur(30); assert!(s.g(|g| g.sagda && g.sekmeler[0].adlanan.is_none())); assert!(s.0.bekle(4000, || k.join("a.txt").exists())); s.bekle(); durulur(&s, "öbür bölme");
    s.t(VK_F6);
    // süzme kutusuna geçilince odak orada kalır
    s.tikla("dosya 2.txt"); s.t(VK_F2); s.ctrl(VK_A); s.yaz("b.txt"); s.ctrl(VK_F); s.dur(30); assert_eq!(ad(), None); assert_eq!(s.p.girdi(|g| g.odak()), Some(kimlik("ara-kutusu"))); assert!(s.0.bekle(4000, || k.join("b.txt").exists()));
    s.0.bekle(4000, || s.g(|g| g.isler.is_empty())); s.bekle(); s.t(VK_ESCAPE);
    // sekme değişince yazılan ad işlenir; arkadaki iş bitince yazılan ad silinmez
    s.tikla("dosya 3.txt"); s.t(VK_F2); s.ctrl(VK_A); s.yaz("c.txt"); s.p.ile::<Gezgin, _>(|g, p| g.is_yap(p, true, |b| { b(isler::IsDurum::Bitti(depo::Sonuc { tamam: true, ..Default::default() })); depo::Iptal::default() }, |_, _, _| {})); s.dur(50); assert_eq!(ad().as_deref(), Some("c.txt"));
    s.ctrl(VK_T); s.dur(30); assert!(s.0.bekle(4000, || k.join("c.txt").exists()), "sekme değişince ad yitmez");
    s.0.bekle(4000, || s.g(|g| g.isler.is_empty()));
}
/// "Durdur ve kapat": iş durup yarım dosyasını silene kadar süreç yaşar; hiç durmazsa 5 saniyede kapanır.
/// Kapanırken gelen klasör isteği pencereyi geri getirir; kapanma sorusu, açık sorunun arkasında kalmaz.
#[test] fn kapanirken_yeni_klasor() {
    let (k, y) = uc_satir("kapanis3");
    let s = ac(&[y], 1200.0, 700.0);
    let b = Arc::new(std::sync::Mutex::new(None::<isler::Bildir>)); let b2 = b.clone();
    s.p.ile::<Gezgin, _>(|g, p| { g.is_yap(p, true, move |h| { *kilit(&b2) = Some(h); depo::Iptal::default() }, |_, _, _| {}); g.sor(Soru::bilgi("Önceki", "soru"), p); g.kapanis(p) }); s.durul();
    s.tikla("Durdur ve kapat"); s.dur(20); assert!(s.g(|g| g.kapaniyor && g.sorular.is_empty()));
    s.p.ile::<Gezgin, _>(|g, p| g.disaridan(Some(yazi(&k.join("a klasör"))), p)); s.bekle();
    let h = kilit(&b).take().unwrap(); h(isler::IsDurum::Bitti(depo::Sonuc::default())); s.dur(20); s.0.zaman_ileri(5100.0); s.dur(20);
    assert!(s.p.acik(), "istenen klasör kapanan pencereye gitmez"); assert_eq!(s.g(|g| g.sekmeler.len()), 2);
}
/// Uzak liste arayüzde kurulmaz; tazeleme, parçalar gelirken seçimi ve listeyi bozmaz.
#[test] fn uzak_parcalar() {
    let (_k, y) = uc_satir("uzakparca"); let s = ac(&[y], 1200.0, 700.0);
    let oge = |a: String| depo::Oge { yol: format!("ftp://s/{a}"), ad: a, ..Default::default() };
    let basla = |nasil| s.p.ile::<Gezgin, _>(|g, p| { let y = g.yer_mut(); let no = y.no; y.bilet += 1; let ayni = nasil == sekme::Nasil::Yenile; y.yukleme = Some(sekme::Yukleme { hedef: "ftp://s".into(), nasil, bas: dongu::zaman(), izleyici: None, bekleyen: vec![] }); g.uzak_parcalar(no, ayni, p) }).unwrap();
    let f = basla(sekme::Nasil::Yeni); let b = std::time::Instant::now();
    f(depo::Parca::Ogeler((0..50_000).map(|i| oge(format!("dosya {i}"))).collect())); f(depo::Parca::Ogeler(vec![oge("aaa".into())])); f(depo::Parca::Bitti);
    println!("arayüz: {:?}", b.elapsed());
    assert!(s.0.bekle(20_000, || s.y(|y| y.yukleme.is_none()))); assert_eq!(s.y(|y| (y.yol.clone(), y.hepsi.len(), y.hepsi[0].ad.clone())), ("ftp://s".into(), 50_001, "aaa".into()));
    s.p.ile::<Gezgin, _>(|g, _| g.yer_mut().yollari_sec(&["ftp://s/dosya 7".into()]));
    let f = basla(sekme::Nasil::Yenile); f(depo::Parca::Ogeler(vec![oge("aaa".into())])); s.dur(300); assert_eq!(s.y(|y| y.hepsi.len()), 50_001, "eski liste bitene kadar durur");
    f(depo::Parca::Ogeler(vec![oge("dosya 7".into())])); f(depo::Parca::Bitti); assert!(s.0.bekle(20_000, || s.y(|y| y.yukleme.is_none())));
    assert_eq!(s.y(|y| (y.hepsi.len(), y.secili_yollar())), (2, vec!["ftp://s/dosya 7".to_string()]));
}
/// En küçük pencerede de soruların düğmeleri görünür.
#[test] fn sorular_dar() {
    use isler::*;
    let (k, _) = uc_satir("soru-dar"); let u = k.join(format!("{} uzun adlı", "çok ".repeat(28))); std::fs::create_dir_all(&u).unwrap(); let ad = format!("{}rapor.txt", "uzun ".repeat(20)); std::fs::write(u.join(&ad), "x").unwrap();
    let s = ac(&[yazi(&u)], 860.0, 460.0);
    let gor = |foto: &str, l: &[&str]| { s.dur(300); s.foto(foto); for a in l { let k = s.bul(a).unwrap_or_else(|| panic!("{foto}: {a} yok")); assert!(k.h >= 30.0 && k.alt_y() < 450.0, "{foto}: {a} {k:?}") } s.t(VK_ESCAPE); s.dur(20) };
    s.tikla(&ad); s.tus(VK_RETURN, false, false, true); gor("dar-ozellik", &["Windows özellikleri…"]);
    s.p.ile::<Gezgin, _>(|g, p| { let o = soru::Ozellik::ornek(yazi(&u), [("Tür", "Klasör"), ("Konum", &*"çok uzun ".repeat(40)), ("Oluşturulma", "a"), ("Değiştirilme", "b"), ("Son erişim", "c"), ("Öznitelik", "gizli")].map(|(a, b)| (a, b.to_string())).to_vec()); g.sor(Soru::Ozellik(Box::new(o)), p) }); gor("dar-ozellik2", &["Kapat"]);
    let o = depo::Oge { ad: ad.clone(), yol: yazi(&u.join(&ad)), boyut: 5, tarih: 133_000_000_000_000_000, ..Default::default() };
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::cakisma(Cakisma { kaynak: o.clone(), hedef: o, kalan: 3 }, Box::new(|_, _| {})), p)); gor("dar-cakisma", &["İkisini de tut", "Durdur"]);
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::giris("ftp://ali@ftp.ornek.org".into(), Some("Sunucu bu kullanıcı adını ya da parolayı kabul etmedi.".into()), Box::new(|_| {})), p)); gor("dar-giris", &["Bağlan", "Vazgeç"]);
    let l = (0..40).map(|i| Arc::new(tara::Satir::yeni(format!("a{i}.txt"), false, 0, 0, 0))).collect();
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::Toplu(soru::Toplu { metin: "yeni #".into(), yollar: vec![], l, var: Default::default(), hazir: Default::default() }), p)); gor("dar-toplu", &["Yeniden adlandır", "Vazgeç"]);
    s.p.ile::<Gezgin, _>(|g, p| g.sor(Soru::bilgi("Bazı öğeler kopyalanamadı", &"C:\\bir\\dosya.txt: başka bir program kullanıyor\n".repeat(30)), p)); gor("dar-bilgi", &["Tamam"]);
}
/// Dağınık arama sonuçlarında Windows menüsü yanlış (eksik) öğelere uygulanmaz.
#[test] fn diger_secenekler_tek_klasor() {
    let (k, y) = uc_satir("digermenu"); let s = ac(&[y.clone()], 1200.0, 700.0);
    let l = Arc::new(vec![Arc::new(tara::Satir { yol: Some(format!(r"{y}\dosya 1.txt")), ..tara::Satir::yeni("dosya 1.txt".into(), false, 0, 0, 0) }), Arc::new(tara::Satir { no: 1, yol: Some(yazi(&k.join("a klasör").join("iç.md"))), ..tara::Satir::yeni("iç.md".into(), false, 0, 0, 0) })]);
    s.p.ile::<Gezgin, _>(|g, _| { let y = g.yer_mut(); y.kur(l.clone(), l.to_vec()) }); s.durul();
    let var = |ad: &str| { s.sag_tikla(ad); let m = sahne::sahne_bul::<menu::MenuGorunum>().unwrap(); let v = m.adlar().iter().any(|a| a == "Diğer seçenekler"); m.t(VK_ESCAPE); s.dur(10); v };
    assert!(var("iç.md")); s.ctrl(VK_A); assert!(!var("iç.md"));
}
#[test] fn bos_metin() {
    let (k, y) = uc_satir("bosmetin"); std::fs::write(k.join("0.txt"), "").unwrap();
    let s = ac(&[y], 1200.0, 700.0); s.tikla("0.txt");
    assert!(s.0.bekle(5000, || s.g(|g| matches!(g.oniz.icerik, Icerik::Simge(_)) && g.oniz.ek.as_ref().is_some_and(|e| e.1 == "Dosya boş"))));
}
/// Sekme kapandıktan sonra, yeni kare çizilmeden gelen sürükleme eski yerlere göre çalışmaz.
#[test] fn birakma_eski_kare() {
    let (k, y) = uc_satir("birakeski");
    let s = ac(&[y, yazi(&k.join("a klasör"))], 1200.0, 700.0);
    let r = s.bul("Sekme: a klasör").unwrap();
    for o in [isler::BirakOlay::Uzerinde(r.mx(), r.my()), isler::BirakOlay::Birakildi(vec![r"C:\x".into()], false, r.mx(), r.my())] { s.p.ile::<Gezgin, _>(|g, p| { while g.sekmeler.len() > 1 { g.sekmeler.pop(); g.aktif = 0 } assert!(g.birakma(o, p).is_none()) }).unwrap() }
}
#[test] fn kapanirken_is_beklenir() {
    for bitecek in [true, false] {
        let (_k, y) = uc_satir(if bitecek { "kapanis" } else { "kapanis2" });
        let s = ac(&[y], 1200.0, 700.0);
        let (i, b) = (depo::Iptal::default(), Arc::new(std::sync::Mutex::new(None::<isler::Bildir>)));
        let (i2, b2) = (i.clone(), b.clone());
        s.p.ile::<Gezgin, _>(|g, p| g.is_yap(p, true, move |h| { *kilit(&b2) = Some(h); i2 }, |_, _, _| {})); s.durul();
        s.p.ile::<Gezgin, _>(|g, p| g.kapanis(p)); s.durul(); s.tikla("Durdur ve kapat"); s.dur(20);
        assert!(i.edildi() && s.p.acik(), "iş durmadan kapanmaz");
        s.p.ile::<Gezgin, _>(|g, p| g.kapanis(p)); s.durul(); assert!(s.g(|g| g.sorular.is_empty()), "ikinci kapatma yeniden sormaz");
        if bitecek { let h = kilit(&b).take().unwrap(); h(isler::IsDurum::Bitti(depo::Sonuc { tamam: false, ileti: String::new(), yeni: vec![] })); s.dur(20) } else { s.0.zaman_ileri(5100.0); s.dur(20) }
        assert!(!s.p.acik());
    }
}
#[test] fn sekme_soldan_saga() {
    // sekme tuşu alt satırın düğmelerini göründükleri sırada gezer
    let k = ornek(); let s = ac(&[yazi(&k)], 1100.0, 700.0);
    let l: Vec<String> = s.0.adlar().into_iter().filter(|a| a == "Sırala" || ["Gizli dosyaları", "Karo görünümü", "Çift bölme", "Önizleme bölmesi"].iter().any(|b| a.starts_with(b))).collect();
    assert_eq!(l.len(), 5); assert!(l.is_sorted_by_key(|a| s.bul(a).unwrap().x as i32), "{l:?}");
}
/// Yalnız gezinme: silen, taşıyan, program açan ya da klasörün dışına çıkan hiçbir olay gönderilmez.
#[test] fn olay_firtinasi() {
    let y = yazi(&ornek());
    for t in 1..=3 {
        let s = ac(&[y.clone(), format!(r"{y}\Faturalar")], 1340.0, 780.0);
        sahne::firtina_ile(t, 300, |ad, o| match o {
            Olay::Bas { d: Dugme::Sol, .. } | Olay::Birak { .. } => ["Teklif", "Bütçe", "Sunum", "notlar", "kayıt", "Kapadokya", "Sahil", "Yayla", "Faturalar", "Arşiv", "Aralık", "Sekme: ", "Karo görünümü", "Liste görünümü"].iter().any(|a| ad.starts_with(a)),
            Olay::Bas { .. } | Olay::Yazi(_) => false,
            Olay::Tus { tus, ctrl, alt, .. } => !ctrl && !alt && [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_ESCAPE, VK_F5].iter().any(|v| v.0 == *tus),
            _ => true,
        });
        drop(s);
    }
}
