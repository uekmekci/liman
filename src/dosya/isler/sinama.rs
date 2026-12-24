//! Dosya işlerinin uçtan uca sınaması: yalnız `target/sinama` içinde; kutuya atılan her öğe geri konur ya da tek tek silinir.
use super::{ortak::sinama::*, *};
use std::{collections::BTreeMap, os::windows::fs::OpenOptionsExt, sync::{Mutex, MutexGuard}, time::{Duration, Instant}};

/// Geri alma yığını ve çakışma soranı süreçte tek: bu sınamalar sırayla koşar, artık kutu öğesi bırakmaz.
pub struct Tek(#[allow(dead_code)] MutexGuard<'static, ()>);
pub fn tek() -> Tek { static T: Mutex<()> = Mutex::new(()); let t = Tek(kilit(&T)); geri::bosalt(); kutu::sinama::temizle(); yanitla(vec![]); t }
impl Drop for Tek { fn drop(&mut self) { geri::bosalt(); let n = kutu::sinama::temizle(); if n > 0 { eprintln!("kutuda {n} sınama öğesi kaldı") } } }
static SORULAR: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
/// Çakışma sorularına sırayla bu yanıtları verir.
pub fn yanitla(y: Vec<(CakismaYanit, bool)>) { kilit(&SORULAR).clear(); let y = Mutex::new(y.into_iter()); cakisma_soran(Arc::new(move |c, f| { kilit(&SORULAR).push((c.kaynak.ad, c.kalan)); let (a, h) = kilit(&y).next().expect("beklenmeyen soru"); f(a, h) })) }
pub fn sorular() -> Vec<(String, usize)> { kilit(&SORULAR).clone() }
/// Ağacın tamamı: göreli yol → içerik (klasörde None).
pub fn agac(k: &str) -> BTreeMap<String, Option<Vec<u8>>> {
    let (mut t, mut y) = (BTreeMap::new(), vec![k.to_string()]);
    while let Some(d) = y.pop() { listele(&d, &mut |x| { t.insert(x.oge.yol[k.len() + 1..].to_string(), if x.oge.klasor { if !x.baglanti { y.push(x.oge.yol) } None } else { Some(oku(&x.oge.yol)) }); true }).unwrap() }
    t
}
/// Klasörde sonunda `n` öğe kalır. (Virüs tarayıcısı, silinen dosyayı kısa süre başka adla tutabiliyor.)
pub fn adet_olur(k: &str, n: usize) { let mut m = 0; assert!(dongu::bekle(5000, || { m = 0; listele(k, &mut |_| { m += 1; true }).unwrap(); m == n }), "yarım dosya kaldı: {m}") }
fn kur(ad: &str) -> (String, String) {
    let k = alan(ad);
    yaz(&format!(r"{k}\a\bir.txt"), "bir"); yaz(&format!(r"{k}\a\alt\iki.bin"), vec![7u8; 3_000_000]); yaz(&format!(r"{k}\a\alt\derin\çğş #1.txt"), "üç"); std::fs::create_dir_all(uzun(&format!(r"{k}\a\boş"))).unwrap(); yaz(&format!(r"{k}\tek.txt"), "tek");
    std::fs::create_dir_all(uzun(&format!(r"{k}\hedef"))).unwrap();
    let h = format!(r"{k}\hedef");
    (k, h)
}
fn y(k: &str, l: &[&str]) -> Vec<String> { l.iter().map(|a| birlestir(k, a)).collect() }
fn salt_okunur(yol: &str) { let r = uzun(yol); let mut p = std::fs::metadata(&r).unwrap().permissions(); p.set_readonly(true); std::fs::set_permissions(&r, p).unwrap() }

#[test] fn kopyala_geri_al_yinele() {
    let _t = tek();
    let (k, h) = kur("kopya");
    let once = agac(&birlestir(&k, "a"));
    let (s, _) = bekle(|b| kopyala(y(&k, &["a", "tek.txt"]), h.clone(), false, b));
    assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "2 öğe kopyalandı"); assert_eq!(s.yeni, y(&h, &["a", "tek.txt"])); assert_eq!(agac(&birlestir(&h, "a")), once); assert_eq!(agac(&birlestir(&k, "a")), once);
    let t = |p: &str| std::fs::metadata(uzun(p)).unwrap().modified().unwrap();
    assert_eq!(t(&format!(r"{h}\a\boş")), t(&format!(r"{k}\a\boş"))); assert_eq!(t(&format!(r"{h}\a\bir.txt")), t(&format!(r"{k}\a\bir.txt")));
    assert_eq!(geri_adi().as_deref(), Some("kopyalama (2 öğe)"));
    let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "Geri alındı: kopyalama (2 öğe)"); assert!(agac(&h).is_empty()); assert_eq!(yinele_adi().as_deref(), Some("kopyalama (2 öğe)")); assert!(geri_adi().is_none());
    let (s, _) = bekle(yinele); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&birlestir(&h, "a")), once);
    // dünya değişti: kopyanın içine bir dosya eklendi → geri alma dokunmaz
    yaz(&format!(r"{h}\a\yeni.txt"), "x");
    let (s, _) = bekle(geri_al); assert!(!s.tamam && s.ileti.contains("sonradan değişmiş"), "{s:?}"); assert!(klasor_mu(&birlestir(&h, "a"))); assert!(geri_adi().is_none());
    // aynı klasöre: "- Kopya"
    let (s, _) = bekle(|b| kopyala(y(&k, &["tek.txt", "a"]), k.clone(), false, b)); assert_eq!(s.yeni, y(&k, &["tek - Kopya.txt", "a - Kopya"]));
    let (s, _) = bekle(|b| kopyala(y(&k, &["tek.txt"]), k.clone(), false, b)); assert_eq!(s.yeni, y(&k, &["tek - Kopya (2).txt"])); assert!(sorular().is_empty());
}
#[test] fn tasi_geri_al() {
    let _t = tek();
    for ayri in [false, true] {
        let (k, h) = kur(if ayri { "tasi-ayri" } else { "tasi" });
        let once = agac(&birlestir(&k, "a"));
        salt_okunur(&format!(r"{k}\a\bir.txt"));
        let (k2, h2) = (k.clone(), h.clone());
        let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: ayri, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["a", "tek.txt"]), &h2, true)));
        assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "2 öğe taşındı"); assert_eq!(agac(&birlestir(&h, "a")), once); assert!(!var(&birlestir(&k, "a")) && !var(&birlestir(&k, "tek.txt")));
        // yerine başka bir şey gelmişse geri alma hiçbir şeyi taşımaz
        yaz(&birlestir(&k, "tek.txt"), "başkası"); let (s, _) = bekle(geri_al); assert!(s.ileti.contains("zaten var"), "{s:?}"); assert!(!var(&birlestir(&k, "a"))); std::fs::remove_file(uzun(&birlestir(&k, "tek.txt"))).unwrap();
        geri::ekle("taşıma (1 öğe)".into(), geri::Adim::Tasi(vec![(birlestir(&k, "a"), birlestir(&h, "a"))]));
        let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&birlestir(&k, "a")), once); let (s, _) = bekle(yinele); assert!(s.tamam); assert_eq!(agac(&birlestir(&h, "a")), once);
        assert!(bekle(geri_al).0.tamam); kopya::kalici_sil(&Is::default(), &[k]);
    }
}
#[test] fn cakismalar() {
    use CakismaYanit::*;
    let _t = tek();
    let kurulum = |ad: &str| { let k = alan(ad); for (a, v) in [(r"k\d\1.txt", "yeni1"), (r"k\d\2.txt", "yeni2"), (r"k\d\3.txt", "yeni3"), (r"k\d\ek\4.txt", "4"), (r"h\d\1.txt", "eski1"), (r"h\d\2.txt", "eski2"), (r"h\d\kalan.txt", "kalan")] { yaz(&birlestir(&k, a), v) } (birlestir(&k, "k"), birlestir(&k, "h")) };
    let ic = |h: &str, a: &str| String::from_utf8(oku(&format!(r"{h}\d\{a}"))).unwrap();
    // tek tek: üzerine yaz, ikisini de tut; klasörler birleşir
    let (k, h) = kurulum("cakisma1"); yanitla(vec![(UzerineYaz, false), (IkisiniDeTut, false)]);
    let (s, _) = bekle(|b| kopyala(y(&k, &["d"]), h.clone(), false, b)); assert!(s.tamam, "{s:?}"); assert_eq!(sorular(), [("1.txt".to_string(), 1), ("2.txt".to_string(), 0)]);
    assert_eq!([ic(&h, "1.txt"), ic(&h, "2.txt"), ic(&h, "2 (2).txt"), ic(&h, "3.txt"), ic(&h, r"ek\4.txt"), ic(&h, "kalan.txt")], ["yeni1", "eski2", "yeni2", "yeni3", "4", "kalan"]);
    // geri alma yalnız yeni oluşanları kaldırır; eskilere ve üzerine yazılana dokunmaz
    assert_eq!(geri_adi().as_deref(), Some("kopyalama (3 öğe)")); let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&h).keys().cloned().collect::<Vec<_>>(), [r"d", r"d\1.txt", r"d\2.txt", r"d\kalan.txt"]);
    // taşımada "hepsini atla": atlananlar kaynakta kalır, gerisi taşınır
    let (k, h) = kurulum("cakisma2"); yanitla(vec![(Atla, true)]);
    let (s, _) = bekle(|b| kopyala(y(&k, &["d"]), h.clone(), true, b)); assert_eq!(s.ileti, "Hiçbir öğe taşınmadı"); assert_eq!(agac(&k).keys().cloned().collect::<Vec<_>>(), ["d", r"d\1.txt", r"d\2.txt"]); assert_eq!(ic(&h, "1.txt"), "eski1"); assert_eq!(ic(&h, "3.txt"), "yeni3");
    // taşımada üzerine yaz (salt okunur hedefe de): kaynak klasör de gider
    let (k, h) = kurulum("cakisma3"); salt_okunur(&format!(r"{h}\d\1.txt")); yanitla(vec![(UzerineYaz, true)]);
    let (s, _) = bekle(|b| kopyala(y(&k, &["d"]), h.clone(), true, b)); assert!(s.tamam, "{s:?}"); assert!(!var(&birlestir(&k, "d"))); assert_eq!(ic(&h, "1.txt"), "yeni1");
    // vazgeç: hiçbir bayt yazılmaz
    let (k, h) = kurulum("cakisma4"); let once = agac(&h); yanitla(vec![(Vazgec, false)]);
    let (s, _) = bekle(|b| kopyala(y(&k, &["d"]), h.clone(), false, b)); assert_eq!((s.tamam, s.ileti.as_str()), (false, "Durduruldu")); assert_eq!(agac(&h), once);
    // dosya / klasör aynı adda; farklı klasörlerden aynı ad; kendi içine
    yaz(&birlestir(&k, "d2"), "dosya"); std::fs::create_dir(uzun(&birlestir(&h, "d2"))).unwrap(); yaz(&format!(r"{k}\1.txt"), "öbür");
    let (s, _) = bekle(|b| kopyala(y(&k, &["d2"]), h.clone(), false, b)); assert_eq!(s.ileti, "d2: hedefte bu adda bir klasör var");
    let (s, _) = bekle(|b| kopyala(y(&k, &["1.txt", r"d\1.txt"]), h.clone(), true, b)); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, y(&h, &["1.txt", "1 (2).txt"]));
    for tasi in [false, true] { let (s, _) = bekle(|b| kopyala(y(&k, &["d"]), format!(r"{k}\d\ek"), tasi, b)); assert!(!s.tamam && s.ileti.contains("kendi içine"), "{s:?}"); }
    let (s, _) = bekle(|b| kopyala(y(&k, &["d2"]), k.clone(), true, b)); assert_eq!(s.ileti, "d2: zaten bu klasörde");
}
#[test] fn arizalar() {
    let _t = tek();
    let (k, h) = kur("ariza");
    // hedef dolu: hiçbir şey yazılmaz, kaynak durur
    for tasi in [false, true] {
        let (k2, h2) = (k.clone(), h.clone());
        let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: Some(1000) }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["a"]), &h2, tasi)));
        assert!(s.ileti.starts_with("Yer yetmiyor: 2,9 MB gerekli"), "{s:?}"); assert!(agac(&h).is_empty() && var(&format!(r"{k}\a\bir.txt")));
    }
    // kaynak kilitli: öbürleri kopyalanır, taşımada kilitli olan kaynakta kalır
    let kilitli = format!(r"{k}\a\bir.txt");
    let f = std::fs::OpenOptions::new().read(true).share_mode(0).open(uzun(&kilitli)).unwrap();
    let (k2, h2) = (k.clone(), h.clone());
    let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["a", "tek.txt"]), &h2, true)));
    drop(f);
    assert!(!s.tamam && s.ileti.starts_with("2 öğeden 1'i taşındı. bir.txt: "), "{s:?}"); assert_eq!(son_hatalar().len(), 1);
    assert!(var(&kilitli) && !var(&format!(r"{h}\a\bir.txt")) && !var(&format!(r"{k}\a\alt")) && var(&format!(r"{h}\a\alt\iki.bin")));
    // yol yok, ağ yolu yok
    let (s, _) = bekle(|b| kopyala(vec![format!(r"{k}\yok.txt")], h.clone(), false, b)); assert_eq!(s.ileti, "yok.txt: bulunamadı");
    let b0 = Instant::now(); let (s, _) = bekle(|b| kopyala(y(&k, &["a"]), r"\\127.0.0.1\wbd-yok-boyle-paylasim".into(), false, b)); assert!(!s.tamam && !s.ileti.is_empty()); assert!(b0.elapsed() < Duration::from_secs(30));
}
#[test] fn ortasinda_durdur() {
    let _t = tek();
    let k = alan("durdur"); let h = birlestir(&k, "h"); std::fs::create_dir(uzun(&h)).unwrap();
    let f = std::fs::File::create(uzun(&birlestir(&k, "dev.bin"))).unwrap(); f.set_len(3 << 30).unwrap(); drop(f); // yalnız yer ayırır: kurması anlık, kopyası uzun
    let mut ara = 0;
    let (s, l) = bekle_iken(|b| kopyala(y(&k, &["dev.bin"]), h.clone(), false, b), |d, i| { if d.oran > 0.0 { ara += 1; i.et() } });
    assert!(!s.tamam && s.ileti.starts_with("Durduruldu"), "{s:?} {l:?}"); assert!(ara > 0); adet_olur(&h, 0); assert!(geri_adi().is_none()); assert!(var(&birlestir(&k, "dev.bin")));
    std::fs::remove_file(uzun(&birlestir(&k, "dev.bin"))).unwrap();
}
#[test] fn silme_ve_kutu() {
    let _t = tek();
    let (k, _) = kur("sil");
    let once = agac(&k);
    let (s, _) = bekle(|b| sil(y(&k, &["a", "tek.txt"]), false, b)); assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "2 öğe geri dönüşüm kutusuna taşındı"); assert_eq!(agac(&k).len(), 1);
    let l = geri::kutudakiler(); assert_eq!(l.len(), 2); for x in &l { let (a, b) = (x.yer.clone().unwrap(), kutu::bul(&x.yol).expect("kayıttan da bulunur")); assert!(ayni(&a, &b), "{a} {b}") }
    let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "Geri alındı: silme (2 öğe)"); assert_eq!(agac(&k), once); assert!(kutu::bul(&birlestir(&k, "a")).is_none());
    let (s, _) = bekle(yinele); assert!(s.tamam); assert_eq!(agac(&k).len(), 1);
    // yerine başkası gelmişse geri koyma ezmez
    yaz(&birlestir(&k, "tek.txt"), "başkası"); let l = geri::kutudakiler(); let h = kutu::geri_koy(&l); assert_eq!(h.len(), 1); assert!(h[0].starts_with("zaten var")); assert_eq!(oku(&birlestir(&k, "tek.txt")), "başkası".as_bytes()); assert!(var(&format!(r"{k}\a\bir.txt")));
    // kalıcı: salt okunur, kavşak (hedefinin içi durur), bozuk adlar
    let dis = birlestir(&k, "dis"); yaz(&birlestir(&dis, "koru.txt"), "koru"); yaz(&format!(r"{k}\s\nokta."), "x"); yaz(&format!(r"{k}\s\nul"), "x");
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &format!(r"{k}\s\kavsak"), &dis]).output().unwrap().status.success());
    yaz(&format!(r"{k}\s\so.txt"), "x"); salt_okunur(&format!(r"{k}\s\so.txt"));
    // kavşak kopyada da kavşak kalır, içi kopyalanmaz
    let (s, _) = bekle(|b| kopyala(y(&k, &["s"]), birlestir(&k, "hedef"), false, b)); assert!(s.tamam, "{s:?}"); assert!(bilgi(&format!(r"{k}\hedef\s\kavsak")).unwrap().baglanti);
    let (s, _) = bekle(|b| sil(vec![birlestir(&k, "s"), format!(r"{k}\hedef\s")], true, b)); assert!(s.tamam, "{s:?}"); assert!(!var(&birlestir(&k, "s"))); assert_eq!(oku(&birlestir(&dis, "koru.txt")), b"koru"); assert_ne!(geri_adi().as_deref(), Some("silme (2 öğe)"));
}
#[test] fn adlar_ve_yeniler() {
    let _t = tek();
    let k = alan("ad"); for a in ["a.txt", "b.txt", "c.txt"] { yaz(&birlestir(&k, a), a) }
    let ad = |l: &[(&str, &str)]| bekle(|b| toplu_adlandir(l.iter().map(|(e, y)| (birlestir(&k, e), y.to_string())).collect(), b)).0;
    assert!(ad(&[("a.txt", "A.TXT")]).tamam); assert!(agac(&k).contains_key("A.TXT")); assert!(bekle(geri_al).0.tamam); assert!(agac(&k).contains_key("a.txt"), "yalnız harf değişimi de geri alınır");
    assert!(ad(&[("a.txt", "b.txt"), ("b.txt", "a.txt")]).tamam); assert_eq!(oku(&birlestir(&k, "a.txt")), b"b.txt"); assert_eq!(geri_adi().as_deref(), Some("yeniden adlandırma (2 öğe)")); assert!(bekle(geri_al).0.tamam); assert_eq!(oku(&birlestir(&k, "a.txt")), b"a.txt");
    assert_eq!(ad(&[("a.txt", "c.txt")]).ileti, "Bu adda bir öğe zaten var: c.txt"); assert!(ad(&[("a.txt", "x"), ("b.txt", "X")]).ileti.contains("aynı ad")); assert!(ad(&[("a.txt", r"..\x")]).ileti.contains("içeremez")); assert!(ad(&[("yok", "x")]).ileti.contains("bulunamadı")); assert_eq!(agac(&k).len(), 3);
    assert_eq!((1..=3).map(|i| toplu_ad("Tatil #", i, 3, ["x.JPG", "y.png", "k"][i - 1], i == 3)).collect::<Vec<_>>(), ["Tatil 01.JPG", "Tatil 02.png", "Tatil 03"]); assert_eq!(toplu_ad("Ad", 1, 1, "a.txt", false), "Ad 01.txt"); assert_eq!(toplu_ad("#-#", 7, 1000, "a", false), "0007-0007");
    // yeni klasör: içi doluysa geri alma silmez
    let (s, _) = bekle(|b| klasor_yap(k.clone(), "Yeni klasör".into(), b)); assert!(s.tamam); assert_eq!(s.yeni, y(&k, &["Yeni klasör"])); assert_eq!(bekle(|b| klasor_yap(k.clone(), "yeni KLASÖR".into(), b)).0.ileti, "Bu adda bir öğe zaten var"); assert_eq!(geri_adi().as_deref(), Some("yeni klasör"));
    yaz(&format!(r"{k}\Yeni klasör\iş.txt"), "x"); assert!(!bekle(geri_al).0.tamam); assert!(var(&format!(r"{k}\Yeni klasör\iş.txt")));
    assert!(bekle(|b| dosya_yap(k.clone(), "Yeni metin belgesi.txt".into(), b)).0.tamam); assert!(oku(&birlestir(&k, "Yeni metin belgesi.txt")).is_empty()); assert!(bekle(geri_al).0.tamam); assert!(!var(&birlestir(&k, "Yeni metin belgesi.txt"))); assert!(bekle(|b| dosya_yap(k.clone(), "a?".into(), b)).0.ileti.contains("içeremez"));
    let (s, _) = bekle(|b| kisayol_yap(birlestir(&k, "a.txt"), k.clone(), b)); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, y(&k, &["a - Kısayol.lnk"])); assert!(oku(&s.yeni[0]).len() > 100);
}
#[test] fn uzun_yol() {
    let _t = tek();
    let k = alan("uzun"); let d = format!(r"{k}\kök\{}", vec!["çok uzun bir klasör adı 0123456789"; 12].join("\\")); yaz(&format!(r"{d}\son.txt"), "son"); std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap();
    let (s, _) = bekle(|b| kopyala(y(&k, &["kök"]), birlestir(&k, "h"), false, b)); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&format!("{}\\son.txt", d.replace(r"\kök\", r"\h\kök\"))), b"son");
    let (s, _) = bekle(|b| sil(vec![format!(r"{d}\son.txt")], false, b)); assert!(s.ileti.contains("Shift+Del"), "{s:?}");
    let (s, _) = bekle(|b| sil(y(&k, &["kök", "h"]), true, b)); assert!(s.tamam, "{s:?}"); assert!(agac(&k).is_empty());
}
#[test] fn cok_kucuk_dosya() {
    let _t = tek();
    let k = alan("cok"); for d in 0..10 { for f in 0..100 { yaz(&format!(r"{k}\k\{d}\{f}.txt"), format!("{d}/{f}")) } } std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap();
    let b0 = Instant::now(); let (s, _) = bekle(|b| kopyala(y(&k, &["k"]), birlestir(&k, "h"), false, b)); let ms = b0.elapsed().as_millis();
    assert!(s.tamam); assert_eq!(agac(&birlestir(&k, "k")), agac(&format!(r"{k}\h\k"))); eprintln!("1000 küçük dosya: {ms} ms");
    assert_eq!(kopya::kalici_sil(&Is::default(), &[k]).0, 1);
}
