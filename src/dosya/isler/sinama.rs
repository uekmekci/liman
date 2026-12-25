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
/// Ağacın tamamı: göreli yol → içerik (klasörde None). `.tmp`: virüs tarayıcısının adı değişen dosyadan kısa süre tuttuğu kopya; bizim değil.
pub fn agac(k: &str) -> BTreeMap<String, Option<Vec<u8>>> {
    let (mut t, mut y) = (BTreeMap::new(), vec![k.to_string()]);
    while let Some(d) = y.pop() { listele(&d, &mut |x| { if x.oge.yol.ends_with(".tmp") { return true } t.insert(x.oge.yol[k.len() + 1..].to_string(), if x.oge.klasor { if !x.baglanti { y.push(x.oge.yol) } None } else { Some(oku(&x.oge.yol)) }); true }).unwrap() }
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
/// Hedefte de bulunan boş alt klasör: geri alınca kaynakta yeniden belirir, yinelenince yine gider.
#[test] fn bos_klasor_geri_al() {
    let _t = tek(); let (k, h) = kur("tasi-bos"); let kay = birlestir(&k, "K"); let hed = birlestir(&h, "K");
    for y in [birlestir(&kay, "alt"), birlestir(&hed, "alt")] { std::fs::create_dir_all(uzun(&y)).unwrap() } yaz(&birlestir(&kay, "x.txt"), "x");
    let bak = || (var(&kay).then(|| agac(&kay)), agac(&hed)); let once = bak();
    yanitla(vec![(CakismaYanit::UzerineYaz, true)]); let (s, _) = bekle(|b| kopyala(vec![kay.clone()], h.clone(), true, b)); assert!(s.tamam, "{s:?}"); let sonra = bak(); assert!(sonra.0.is_none());
    let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(bak(), once); let (s, _) = bekle(yinele); assert!(s.tamam, "{s:?}"); assert_eq!(bak(), sonra); kopya::kalici_sil(&Is::default(), &[k]);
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
        geri::ekle("taşıma (1 öğe)".into(), geri::Adim::Tasi(vec![(birlestir(&k, "a"), birlestir(&h, "a"))], vec![]));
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
    // oturum kapanıyor: ileti döngüsü dönmeden de iş durur ve yarım dosyasını siler
    let kac = || std::fs::read_dir(uzun(&h)).unwrap().count();
    for deneme in 0.. {
        let i = kopyala(y(&k, &["dev.bin"]), h.clone(), false, Arc::new(|_| {})); let b = Instant::now(); while kac() == 0 { assert!(b.elapsed().as_secs() < 60, "kopya başlamadı"); std::thread::sleep(Duration::from_millis(2)) }
        // yüklü bilgisayarda bu iş parçacığı uyurken kopya bitmiş olabilir: geri alınıp yeniden denenir
        if bitsin_esz(Duration::from_millis(20)) { assert!(deneme < 9, "iş sürerken bitti denmez"); assert!(bekle(geri_al).0.tamam); continue }
        i.et(); assert!(bitsin_esz(Duration::from_secs(5))); assert_eq!(kac(), 0); break
    }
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
/// Kimlik karşılaştırması dosya sisteminin kurallarıyla: ı / I, i / İ, ß / SS ayrı adlardır ve birbirinin yerine geçmez.
#[test] fn harf_kurallari() {
    let _t = tek();
    for (a, b, ayni_ad) in [("ı", "I", false), ("i", "İ", false), ("ß", "SS", false), ("ǆ", "ǅ", false), ("ſ", "S", false), ("i", "I", true), ("ş", "Ş", true), ("ǆ", "Ǆ", true), ("çğö", "ÇĞÖ", true), ("", "", true)] { assert_eq!(anahtar(a) == anahtar(b), ayni_ad, "{a} {b}"); assert_eq!(ayni(&format!(r"C:\{a}"), &format!(r"C:\{b}\")), ayni_ad) }
    let k = alan("harf"); yaz(&format!(r"{k}\1\ısı.txt"), "noktasız"); yaz(&format!(r"{k}\2\ISI.txt"), "büyük"); yaz(&format!(r"{k}\h\isi.txt"), "noktalı"); let h = birlestir(&k, "h");
    // "ısı" ayrı dosyadır: soru sorulmaz, "isi"nin üzerine yazılmaz. "ISI" ise "isi" ile aynı addır: sorulur
    let (s, _) = bekle(|b| kopyala(vec![format!(r"{k}\1\ısı.txt")], h.clone(), false, b)); assert!(s.tamam, "{s:?}"); assert!(sorular().is_empty());
    let a = agac(&h); assert_eq!(a.len(), 2, "{:?}", a.keys()); assert_eq!(a.get("ısı.txt"), Some(&Some("noktasız".as_bytes().to_vec()))); assert_eq!(a.get("isi.txt"), Some(&Some("noktalı".as_bytes().to_vec())));
    yanitla(vec![(CakismaYanit::Atla, false)]); let (s, _) = bekle(|b| kopyala(vec![format!(r"{k}\2\ISI.txt")], h.clone(), false, b)); assert_eq!(s.ileti, "Hiçbir öğe kopyalanmadı"); assert_eq!(sorular().len(), 1); assert_eq!(agac(&h), a);
    // toplu adlandırma: "ı" ile "I" iki ayrı ad
    for a in ["x", "y"] { yaz(&birlestir(&k, a), a) }
    let (s, _) = bekle(|b| toplu_adlandir(vec![(birlestir(&k, "x"), "ı".into()), (birlestir(&k, "y"), "I".into())], b)); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&birlestir(&k, "ı")), b"x"); assert_eq!(oku(&birlestir(&k, "I")), b"y");
    // kutuya giden iki dosya geri alınınca kendi adına döner
    let (s, _) = bekle(|b| sil(y(&k, &["ı", "I"]), false, b)); assert!(s.tamam, "{s:?}"); let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&birlestir(&k, "ı")), b"x"); assert_eq!(oku(&birlestir(&k, "I")), b"y");
    assert_eq!(ad_temizle(&format!("{}.. ", "ç".repeat(300))).encode_utf16().count(), 255); assert_eq!(ad_temizle(&format!("{}. ç", "a".repeat(253))), format!("{}__", "a".repeat(253))); let b0 = Instant::now(); assert_eq!(ad_temizle(&"x".repeat(4 << 20)).len(), 255); assert!(b0.elapsed() < Duration::from_millis(500), "megabaytlık ad takılmaz");
}
/// Kutuya sığmayan öğe: kabuk gizli bir soru penceresinde sonsuza dek beklerdi. İş biter, hiçbir şey kalıcı silinmez, neden söylenir.
#[test] fn kutuya_sigmayan() {
    use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*, System::{IO::DeviceIoControl, Ioctl::FSCTL_SET_SPARSE}}; use std::os::windows::io::AsRawHandle;
    let _t = tek(); sinama_baslat();
    let k = alan("sigmayan"); let dev = birlestir(&k, "dev.bin"); let kucuk = birlestir(&k, "küçük.txt"); yaz(&kucuk, "x");
    // seyrek dosya: diskte yer tutmaz, boyu diskin tamamından büyük
    let f = std::fs::File::create(uzun(&dev)).unwrap(); let (mut n, mut top) = (0u32, 0u64);
    if unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), FSCTL_SET_SPARSE, None, 0, None, 0, Some(&mut n), None) }.is_err() { return } // NTFS değil
    unsafe { GetDiskFreeSpaceExW(&windows::core::HSTRING::from(birim_koku(&k)), None, Some(&mut top), None).unwrap() }; f.set_len(top + (1 << 30)).unwrap(); drop(f);
    let (s, _) = bekle(|b| sil(vec![kucuk.clone(), dev.clone()], false, b)); assert!(!s.tamam && s.ileti.contains("sığmıyor") && s.ileti.contains("Shift+Del"), "{s:?}"); assert!(var(&dev) && var(&kucuk));
    // ön denetim atlansa bile (boy yanlış hesaplandı, dosya bu arada büyüdü): kabuğun gizli sorusu kapatılır
    let b0 = Instant::now(); let (d2, k2) = (dev.clone(), kucuk.clone());
    let (s, _) = bekle(move |b| yurut(b, move |i| { let (a, h) = kutu::at(i, &[k2, d2]); Sonuc { tamam: h.is_empty(), ileti: h.join("|"), yeni: a.into_iter().map(|k| k.yol).collect() } }));
    assert!(b0.elapsed() < Duration::from_secs(20), "iş takıldı"); assert!(s.ileti.contains("sığmıyor"), "{s:?}"); assert!(var(&dev), "kalıcı silinmedi"); assert!(s.yeni.iter().all(|y| !var(y)) && (var(&kucuk) || s.yeni == [kucuk.clone()]), "{s:?}");
    std::fs::remove_file(uzun(&dev)).unwrap();
    // okunamayan alt klasör toplamı sıfırlamaz: geri kalanı sayılır (kutu denetimi ve "klasör boyutu" buna dayanır)
    yaz(&format!(r"{k}\ağaç\a.bin"), vec![1u8; 5000]); yaz(&format!(r"{k}\ağaç\kilitli\b.bin"), vec![1u8; 700]); yaz(&format!(r"{k}\ağaç\alt\c.bin"), vec![1u8; 30]);
    let kilit_ = std::fs::OpenOptions::new().read(true).share_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(uzun(&format!(r"{k}\ağaç\kilitli"))).unwrap();
    assert!(listele(&format!(r"{k}\ağaç\kilitli"), &mut |_| true).is_err(), "sınamanın varsayımı: klasör okunamıyor");
    let z = iz(&birlestir(&k, "ağaç"), u64::MAX, &Iptal::default()).unwrap(); assert_eq!((z.adet, z.boyut), (5, 5030));
    drop(kilit_); assert!(iz(&format!(r"{k}\yok"), u64::MAX, &Iptal::default()).is_err());
}
/// Sürücüler arası klasör taşıması yarıda kaldı (bir dosya kilitliydi): geri alma, gidenleri geri getirir; kaynakta kalan durur, hiçbir şey kaybolmaz.
#[test] fn yarim_tasima_geri_alinir() {
    let _t = tek();
    let k = alan("yarim"); for a in ["a.txt", "b.txt", r"alt\c.txt"] { yaz(&format!(r"{k}\F\{a}"), a) } std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap(); let h = birlestir(&k, "h"); let once = agac(&birlestir(&k, "F"));
    let f = std::fs::OpenOptions::new().read(true).share_mode(0).open(uzun(&format!(r"{k}\F\b.txt"))).unwrap();
    let (k2, h2) = (k.clone(), h.clone());
    let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["F"]), &h2, true)));
    drop(f);
    assert!(!s.tamam && s.ileti.contains("b.txt"), "{s:?}"); assert_eq!(agac(&birlestir(&k, "F")).keys().cloned().collect::<Vec<_>>(), ["b.txt"]); assert_eq!(agac(&birlestir(&h, "F")).len(), 3);
    assert_eq!(geri_adi().as_deref(), Some("taşıma (1 öğe)")); let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&birlestir(&k, "F")), once); assert!(!var(&birlestir(&h, "F")));
    // yinele bu kez hepsini taşır; ortasında durdurulan taşıma da aynı yoldan geri alınır
    let (s, _) = bekle(yinele); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&birlestir(&h, "F")), once); assert!(!var(&birlestir(&k, "F"))); assert!(bekle(geri_al).0.tamam); assert_eq!(agac(&birlestir(&k, "F")), once);
    // yerinde dosya varsa (klasör değil) yine dokunulmaz
    yaz(&birlestir(&k, "tek"), "1"); let (s, _) = bekle(|b| kopyala(y(&k, &["tek"]), h.clone(), true, b)); assert!(s.tamam); yaz(&birlestir(&k, "tek"), "2"); let (s, _) = bekle(geri_al); assert!(s.ileti.contains("zaten var"), "{s:?}"); assert_eq!(oku(&birlestir(&k, "tek")), b"2"); assert_eq!(oku(&birlestir(&h, "tek")), b"1");
}
/// Sürücüler arası taşımada kavşak: bağlantının kendisi taşınır, hedefinin içine hiç dokunulmaz.
#[test] fn kavsak_tasinirken_hedefi_durur() {
    let _t = tek();
    let k = alan("kavsak"); let dis = birlestir(&k, "dış"); yaz(&birlestir(&dis, "koru.txt"), "koru"); yaz(&format!(r"{k}\F\a.txt"), "a"); std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap(); let h = birlestir(&k, "h");
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &format!(r"{k}\F\kavşak"), &dis]).output().unwrap().status.success());
    for ayri in [true, false] {
        let (k2, h2) = (k.clone(), h.clone());
        let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: ayri, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["F"]), &h2, true)));
        assert!(s.tamam, "{ayri}: {s:?}"); assert!(!var(&birlestir(&k, "F"))); assert!(bilgi(&format!(r"{h}\F\kavşak")).unwrap().baglanti); assert_eq!(oku(&birlestir(&dis, "koru.txt")), b"koru"); assert_eq!(oku(&format!(r"{h}\F\kavşak\koru.txt")), b"koru");
        let (s, _) = bekle(geri_al); assert!(s.tamam, "{ayri}: {s:?}"); assert!(bilgi(&format!(r"{k}\F\kavşak")).unwrap().baglanti && !var(&birlestir(&h, "F"))); assert_eq!(oku(&birlestir(&dis, "koru.txt")), b"koru");
    }
    // kutuya giden kavşak da hedefini götürmez; geri gelince yine kavşaktır
    let (s, _) = bekle(|b| sil(y(&k, &["F"]), false, b)); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&birlestir(&dis, "koru.txt")), b"koru"); assert!(bekle(geri_al).0.tamam); assert!(bilgi(&format!(r"{k}\F\kavşak")).unwrap().baglanti);
    let (s, _) = bekle(|b| sil(y(&k, &["F"]), true, b)); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&birlestir(&dis, "koru.txt")), b"koru");
}
/// Pencerenin henüz çağırmadığı sözleşme işlevleri de çalışır durumda.
#[test] fn sozlesmenin_geri_kalani() {
    let _t = tek(); sinama_baslat();
    let k = alan("sozlesme"); yaz(&birlestir(&k, "a.txt"), "a");
    let sor = |l: Vec<String>| { let t = Arc::new(Mutex::new(None)); let t2 = t.clone(); silme_engeli(l, move |e| *kilit(&t2) = Some(e)); assert!(dongu::bekle(10_000, || kilit(&t).is_some())); kilit(&t).take().unwrap() };
    assert_eq!(sor(y(&k, &["a.txt"])), None); assert!(sor(vec!["ftp://s/a".into()]).unwrap().contains("Sunucuda")); assert!(sor(vec![r"\\yok-boyle-pc\pay\a".into()]).unwrap().contains("kutusu yok")); assert!(sor(vec![format!(r"{k}\nokta.")]).unwrap().contains("uygun değil")); assert_eq!(sor(vec!["C:\\".into()]), None, "silinemeyeni sil() kendisi söyler");
    // sunucu listesi: hatırla → bilgi → unut
    let _ = std::fs::remove_file(ayar::yol("ag.txt")); ag_hatirla(r"\\UĞUR-pc\ortak\alt".into()); assert!(dongu::bekle(10_000, || ayar::oku("ag.txt").is_some_and(|m| m.contains("UĞUR-pc")))); ag_hatirla(r"\\uğur-PC".into());
    let bilgi_ = |yol: &str| { let t = Arc::new(Mutex::new(None)); let t2 = t.clone(); ag_bilgisi(yol.into(), move |r| *kilit(&t2) = Some(r)); assert!(dongu::bekle(10_000, || kilit(&t).is_some())); kilit(&t).take().unwrap() };
    assert_eq!(bilgi_(r"\\UĞUR-pc"), (true, None)); assert_eq!(bilgi_(r"\\uğur-PC\"), (true, None)); assert_eq!(bilgi_(r"\\UĞUR-pc\ortak"), (false, None)); assert_eq!(bilgi_(r"\\baska"), (false, None)); assert_eq!(ayar::oku("ag.txt").unwrap().lines().count(), 1, "Türkçe harfli ad da bir kez yazılır");
    let t = Arc::new(Mutex::new(false)); let t2 = t.clone(); ag_unut(r"\\uğur-pc".into(), move || *kilit(&t2) = true); assert!(dongu::bekle(10_000, || *kilit(&t))); assert_eq!(ayar::oku("ag.txt").as_deref(), Some("")); let _ = std::fs::remove_file(ayar::yol("ag.txt"));
    // geçici kopyalar
    let g = pano::gecici_klasor().unwrap(); yaz(&birlestir(&g, "x"), "x"); gecici_temizle(); assert!(dongu::bekle(10_000, || !var(&pano::gecici_kok())));
    // başka bir çalışan süreç (burada: bizi başlatan) o klasörü kullanıyor olabilir; bitmiş sürecinki gider
    let olu = birlestir(&pano::gecici_kok(), "fffffff0-1-0");
    let baskasi = birlestir(&pano::gecici_kok(), "4-1-0"); for y in [&baskasi, &olu] { yaz(&birlestir(y, "x"), "x") } gecici_temizle(); assert!(dongu::bekle(10_000, || !var(&olu))); assert!(var(&baskasi)); let _ = std::fs::remove_dir_all(pano::gecici_kok());
    assert_eq!(ara_taranan(), arama::taranan()); assert!(son_hatalar().len() < 1000);
}
/// Aynı klasöre iki yoldan bakılıyor (yerel yol ile kendi paylaşımımız): "taşı, üzerine yaz" tek kopyayı silerdi.
#[test] fn ayni_dosya_iki_yoldan() {
    let _t = tek();
    let k = alan("iki-yol"); let u = format!(r"\\localhost\{}${}", &k[..1], &k[2..]);
    yaz(&format!(r"{k}\F\a.txt"), "tek kopya"); std::fs::create_dir(uzun(&format!(r"{k}\F\alt"))).unwrap();
    if !var(&birlestir(&u, "F")) { return eprintln!("yönetim paylaşımı kapalı: sınanamadı") }
    for (kay, hedef) in [(format!(r"{k}\F\a.txt"), birlestir(&u, "F")), (format!(r"{u}\F\a.txt"), birlestir(&k, "F")), (birlestir(&k, "F"), u.clone())] {
        yanitla(vec![(CakismaYanit::UzerineYaz, true)]);
        let (s, _) = bekle(|b| kopyala(vec![kay.clone()], hedef.clone(), true, b)); assert!(s.ileti.contains("zaten bu klasörde"), "{s:?}"); assert_eq!(oku(&format!(r"{k}\F\a.txt")), b"tek kopya");
    }
    let (s, _) = bekle(|b| kopyala(vec![birlestir(&k, "F")], format!(r"{u}\F\alt"), true, b)); assert!(s.ileti.contains("kendi içine"), "{s:?}"); assert_eq!(oku(&format!(r"{k}\F\a.txt")), b"tek kopya");
    // son güvence: denetimi aşan bir plan bile dosyayı kendi üzerine taşıyıp silemez
    yanitla(vec![(CakismaYanit::UzerineYaz, true)]);
    let (a, b2) = (format!(r"{k}\F\a.txt"), format!(r"{u}\F\a.txt")); bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| { let o = kopya::kos(i, vec![(a, b2)], true); oldu("", o.hatalar) }));
    assert_eq!(oku(&format!(r"{k}\F\a.txt")), b"tek kopya"); adet_olur(&birlestir(&k, "F"), 2);
    // kopya: aynı klasör sayılır, " - Kopya" adını alır
    let (s, _) = bekle(|b| kopyala(vec![format!(r"{k}\F\a.txt")], birlestir(&u, "F"), false, b)); assert!(s.tamam, "{s:?}"); assert!(var(&format!(r"{k}\F\a - Kopya.txt")));
}
/// Birbirine dolaşan adlandırma ortasında bozulursa hepsi eski adına döner: hiçbiri gizli geçici adla kalmaz.
#[test] fn dolasik_adlandirma_geri_doner() {
    let k = alan("dolasik"); for a in ["a", "b", "c"] { yaz(&birlestir(&k, a), a) } let once = agac(&k); let p = |a: &str| birlestir(&k, a);
    let r = kopya::adlandir(&[(p("a"), p("b")), (p("b"), p("c")), (p("c"), p(r"yok\d"))]); let (b, s) = r.unwrap_err(); assert!(b.is_empty() && s.starts_with("c: "), "{b:?} {s}"); assert_eq!(agac(&k), once);
    kopya::adlandir(&[(p("a"), p("b")), (p("b"), p("c")), (p("c"), p("a"))]).unwrap(); assert_eq!(["a", "b", "c"].map(|a| oku(&p(a))), [b"c", b"a", b"b"]);
    // yalnız harf büyüklüğü
    kopya::adlandir(&[(p("a"), p("A"))]).unwrap(); assert!(agac(&k).contains_key("A"));
}
/// Simgesi değiştirilmiş (salt okunur) klasör de sürücüler arası taşınır, özelliğini korur, kaynağı kalmaz.
#[test] fn salt_okunur_klasor_tasinir() {
    let _t = tek();
    let k = alan("saltklasor"); yaz(&format!(r"{k}\F\alt\a.txt"), "a"); yaz(&format!(r"{k}\F\b.txt"), "b"); for a in ["F", r"F\alt"] { salt_okunur(&birlestir(&k, a)) }
    std::fs::create_dir_all(uzun(&format!(r"{k}\h\F\alt"))).unwrap(); let once = agac(&birlestir(&k, "F")); let h = birlestir(&k, "h");
    let (s, _) = bekle(|b| kopyala(y(&k, &["F"]), h.clone(), true, b)); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&birlestir(&h, "F")), once); assert!(!var(&birlestir(&k, "F")), "birleşen klasör boşaldı ama kaldı");
    salt_okunur(&birlestir(&h, "F")); std::fs::create_dir(uzun(&birlestir(&k, "h2"))).unwrap(); let (k2, h2) = (k.clone(), birlestir(&k, "h2"));
    let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &[format!(r"{k2}\h\F")], &h2, true)));
    assert!(s.tamam, "{s:?}"); assert!(!var(&format!(r"{k}\h\F"))); assert_eq!(oznitelik(&format!(r"{k}\h2\F")).unwrap() & 1, 1); assert_eq!(agac(&format!(r"{k}\h2\F")), once);
    // boşalmayan salt okunur klasör özelliğini yitirmez
    let y2 = format!(r"{k}\h2\F"); kopya::bosu_sil(&y2).unwrap_err(); assert_eq!(oznitelik(&y2).unwrap() & 1, 1);
}
/// Silinen dosyanın adını bu arada yeni bir dosya aldı: geri alınca ikisi de durur, hangisinin hangisi olduğu söylenir.
#[test] fn adi_dolu_geri_alma() {
    let _t = tek();
    let k = alan("adi-dolu"); let d = birlestir(&k, "a.txt"); yaz(&d, "eski"); assert!(bekle(|b| sil(vec![d.clone()], false, b)).0.tamam);
    yaz(&d, "yeni"); let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert_eq!(s.ileti, "Geri alındı: silme (1 öğe). “a.txt” adı dolu olduğundan “a (2).txt” adını aldı"); assert_eq!(s.yeni, [birlestir(&k, "a (2).txt")]);
    assert_eq!((oku(&d), oku(&birlestir(&k, "a (2).txt"))), (b"yeni".to_vec(), b"eski".to_vec()));
    // yinele, geri gelen dosyayı siler; öbürüne dokunmaz
    let (s, _) = bekle(yinele); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&k).keys().cloned().collect::<Vec<_>>(), ["a.txt"]); assert_eq!(oku(&d), b"yeni"); assert!(bekle(geri_al).0.tamam); assert_eq!(oku(&birlestir(&k, "a (2).txt")), b"eski");
}
/// Üst üste iki Ctrl+Z: ikinci, birincinin bitmesini bekler (yeni klasörün içine kopya: ters sırayla geri alınabilir).
#[test] fn ust_uste_geri_al() {
    let _t = tek();
    let k = alan("ustuste"); let h = birlestir(&k, "yeni"); for n in 0..60 { yaz(&format!(r"{k}\F\{n}.txt"), "x") }
    for _ in 0..3 {
        assert!(bekle(|b| klasor_yap(k.clone(), "yeni".into(), b)).0.tamam); assert!(bekle(|b| kopyala(y(&k, &["F"]), h.clone(), false, b)).0.tamam);
        let l = Arc::new(Mutex::new(Vec::new())); for _ in 0..2 { let l2 = l.clone(); geri_al(Arc::new(move |d| if let IsDurum::Bitti(s) = d { kilit(&l2).push(s) })); }
        assert!(dongu::bekle(30_000, || kilit(&l).len() == 2)); assert!(kilit(&l).iter().all(|s| s.tamam), "{:?}", kilit(&l)); assert!(!var(&h));
    }
}
/// Durdurulan geri alma yığından düşmez: kalanı yeniden Ctrl+Z ile geri alınır.
#[test] fn durdurulan_geri_alma_surer() {
    let _t = tek();
    let k = alan("durgeri"); let l: Vec<(String, String)> = (0..300).map(|n| (format!(r"{k}\{n}.txt"), format!(r"{k}\h\{n}.txt"))).collect(); for x in &l { yaz(&x.1, "x") } geri::ekle("taşıma (300 öğe)".into(), geri::Adim::Tasi(l.clone(), vec![]));
    let (s, _) = bekle(|b| { let i = geri_al(b); i.et(); i }); assert!(!s.tamam, "{s:?}"); assert_eq!(geri_adi().as_deref(), Some("taşıma (300 öğe)"));
    let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert!(l.iter().all(|x| var(&x.0) && !var(&x.1)));
}
/// İçinde dosya açık olan klasör: neden doğru söylenir, hiçbir şey taşınmaz.
#[test] fn acik_dosyali_klasor() {
    let _t = tek();
    let k = alan("acik"); yaz(&format!(r"{k}\F\a.txt"), "a"); std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap(); let f = std::fs::OpenOptions::new().read(true).share_mode(3).open(uzun(&format!(r"{k}\F\a.txt"))).unwrap();
    let (s, _) = bekle(|b| adlandir(birlestir(&k, "F"), "G".into(), b)); assert_eq!(s.ileti, "F: içinde açık bir dosya var; kullanan programı kapatıp yeniden dene"); let (s, _) = bekle(|b| kopyala(y(&k, &["F"]), birlestir(&k, "h"), true, b)); assert!(s.ileti.contains("açık bir dosya"), "{s:?}");
    drop(f); assert_eq!(oku(&format!(r"{k}\F\a.txt")), b"a"); assert!(bekle(|b| adlandir(birlestir(&k, "F"), "G".into(), b)).0.tamam);
}
/// Soru açıkken (ilk bayttan önce) kaynak değişir, silinir, çoğalır: değişen dosyanın özgünü silinmez, yeni gelen yerinde kalır.
#[test] fn kaynak_bu_arada_degisir() {
    let _t = tek();
    let k = alan("degisen"); for a in ["1.txt", "2.txt", "3.txt", "soru.txt"] { yaz(&format!(r"{k}\F\{a}"), a) } yaz(&format!(r"{k}\h\F\soru.txt"), "eski");
    let k2 = k.clone(); cakisma_soran(Arc::new(move |_, f| { yaz(&format!(r"{k2}\F\1.txt"), "bu arada değişti"); std::fs::remove_file(uzun(&format!(r"{k2}\F\2.txt"))).unwrap(); yaz(&format!(r"{k2}\F\yeni.txt"), "yeni"); f(CakismaYanit::UzerineYaz, true) }));
    let k2 = k.clone(); let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["F"]), &birlestir(&k2, "h"), true)));
    assert!(!s.tamam, "{s:?}"); let h = son_hatalar(); assert!(h.iter().any(|x| x.starts_with("1.txt: kopyalanırken değişti")) && h.iter().any(|x| x.starts_with("2.txt: bulunamadı")), "{h:?}");
    assert_eq!(agac(&birlestir(&k, "F")).into_iter().map(|(a, v)| (a, String::from_utf8(v.unwrap()).unwrap())).collect::<Vec<_>>(), [("1.txt".to_string(), "bu arada değişti".to_string()), ("yeni.txt".into(), "yeni".into())]);
    assert_eq!(oku(&format!(r"{k}\h\F\soru.txt")), b"soru.txt"); assert_eq!(oku(&format!(r"{k}\h\F\3.txt")), b"3.txt"); assert!(!var(&format!(r"{k}\h\F\2.txt")));
}
/// Dosyanın ortası okunamıyor (disk hatası yerine kilitli bölge): yarım kopya kalmaz, taşımada özgün durur, üzerine yazılacak dosya bozulmaz.
#[test] fn ortasi_okunamayan_dosya() {
    use std::os::windows::io::AsRawHandle; use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*, System::IO::OVERLAPPED};
    let _t = tek();
    let k = alan("okunamaz"); let h = birlestir(&k, "h"); std::fs::create_dir(uzun(&h)).unwrap(); let v: Vec<u8> = (0..4_000_000u32).map(|i| (i / 9) as u8).collect(); for a in ["buyuk.bin", "kucuk.bin"] { yaz(&birlestir(&k, a), &v[..if a == "buyuk.bin" { v.len() } else { 300_000 }]) } yaz(&birlestir(&h, "kucuk.bin"), "eski");
    let f = ["buyuk.bin", "kucuk.bin"].map(|a| std::fs::File::options().read(true).write(true).open(uzun(&birlestir(&k, a))).unwrap()); for f in &f { let mut o = OVERLAPPED::default(); o.Anonymous.Anonymous.Offset = 200_000; unsafe { LockFileEx(HANDLE(f.as_raw_handle()), LOCKFILE_EXCLUSIVE_LOCK, None, 10, 0, &mut o) }.unwrap() }
    for tasi in [false, true] {
        yanitla(vec![(CakismaYanit::UzerineYaz, true)]); let (k2, h2) = (k.clone(), h.clone());
        let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["buyuk.bin", "kucuk.bin"]), &h2, tasi)));
        assert!(!s.tamam && s.ileti.starts_with("Hiçbir öğe"), "{s:?}"); assert_eq!(son_hatalar().len(), 2); adet_olur(&h, 1); assert_eq!(oku(&birlestir(&h, "kucuk.bin")), b"eski"); assert!(geri_adi().is_none());
    }
    drop(f); assert_eq!(oku(&birlestir(&k, "buyuk.bin")), v);
}
/// Gizli / sistem özelliği, ek akış (indirilen dosyanın işareti) ve tarih sürücüler arası taşımada korunur.
#[test] fn ozellikler_tasinir() {
    use windows::Win32::Storage::FileSystem::*;
    let _t = tek();
    let k = alan("ozellik"); let a = format!(r"{k}\F\a.exe"); yaz(&a, vec![3u8; 2_000_000]); yaz(&format!("{a}:Zone.Identifier"), "ZoneId=3"); yaz(&format!(r"{k}\F\küçük. "), "k"); std::fs::create_dir(uzun(&birlestir(&k, "h"))).unwrap();
    let t = |y: &str| bilgi(y).unwrap().oge.tarih; let once = t(&a); unsafe { for (y, o) in [(&a, FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_READONLY), (&birlestir(&k, "F"), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)] { SetFileAttributesW(&w(y), o).unwrap() } }
    let k2 = k.clone(); let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: true, bos_yer: None }, b, move |i| kopya::kopyala_is(i, &y(&k2, &["F"]), &birlestir(&k2, "h"), true))); assert!(s.tamam, "{s:?}");
    let y2 = format!(r"{k}\h\F\a.exe"); assert_eq!(oznitelik(&y2).unwrap() & 7, 3); assert_eq!(oznitelik(&format!(r"{k}\h\F")).unwrap() & 7, 6); assert_eq!(t(&y2), once); assert_eq!(oku(&format!("{y2}:Zone.Identifier")), b"ZoneId=3"); assert_eq!(oku(&format!(r"{k}\h\F\küçük. ")), b"k"); assert!(!var(&birlestir(&k, "F")));
}
/// Pencere soru açıkken kapanır (yanıt hiç gelmez): iş durur, hiçbir bayt yazılmaz. İki iş aynı hedefe yazarsa dosyalar bozulmaz.
#[test] fn yanitsiz_soru_ve_iki_is() {
    let _t = tek();
    let k = alan("ikiis"); for n in 0..200 { yaz(&format!(r"{k}\F\{n}.txt"), format!("{n}").repeat(500)) } yaz(&format!(r"{k}\h\F\0.txt"), "eski"); let h = birlestir(&k, "h");
    cakisma_soran(Arc::new(|_, f| drop(f))); let (s, _) = bekle(|b| kopyala(y(&k, &["F"]), h.clone(), false, b)); assert_eq!(s.ileti, "Durduruldu"); assert_eq!(agac(&h).len(), 2); std::fs::remove_dir_all(uzun(&birlestir(&h, "F"))).unwrap();
    cakisma_soran(Arc::new(|_, f| f(CakismaYanit::Atla, true)));
    let l = Arc::new(Mutex::new(Vec::new())); for _ in 0..3 { let l2 = l.clone(); kopyala(y(&k, &["F"]), h.clone(), false, Arc::new(move |d| if let IsDurum::Bitti(s) = d { kilit(&l2).push(s) })); }
    assert!(dongu::bekle(60_000, || kilit(&l).len() == 3)); adet_olur(&birlestir(&h, "F"), 200); assert_eq!(agac(&birlestir(&h, "F")), agac(&birlestir(&k, "F")), "{:?}", kilit(&l));
}
/// Kalıcı silme: açık dosya kalır ve söylenir, gerisi gider; durdurulunca hemen biter.
#[test] fn kalici_silme_arizalari() {
    let _t = tek();
    let k = alan("kalici"); for n in 0..400 { yaz(&format!(r"{k}\F\{}\{n}.txt", n % 7), "x") } let f = std::fs::OpenOptions::new().read(true).share_mode(1).open(uzun(&format!(r"{k}\F\3\3.txt"))).unwrap();
    let (s, _) = bekle_iken(|b| sil(y(&k, &["F"]), true, b), |_, i| i.et()); assert!(s.ileti.starts_with("Durduruldu"), "{s:?}");
    let (s, _) = bekle(|b| sil(y(&k, &["F"]), true, b)); assert!(!s.tamam && s.ileti.starts_with("3.txt: "), "{s:?}"); assert_eq!(agac(&birlestir(&k, "F")).keys().cloned().collect::<Vec<_>>(), ["3", r"3\3.txt"]); drop(f);
    assert!(bekle(|b| sil(y(&k, &["F"]), true, b)).0.tamam); assert!(!var(&birlestir(&k, "F")));
}
/// Adı nokta ya da boşlukla biten klasörün içindeki dosya silinirken kabuk yolu "düzeltir": yandaki klasörün aynı adlı dosyası gitmesin.
#[test] fn yanlis_dosya_silinmez() {
    let _t = tek(); let k = alan("yanlis-sil"); for (y, v) in [(r"k.\a.txt", "seçilen"), (r"k\a.txt", "başkası"), (r"b \a.txt", "seçilen"), (r"b\a.txt", "başkası")] { yaz(&birlestir(&k, y), v) }
    for d in ["k.", "b "] { let (s, _) = bekle(|b| sil(vec![format!(r"{k}\{d}\a.txt")], false, b)); assert_eq!(oku(&format!(r"{k}\{}\a.txt", d.trim_end_matches(['.', ' ']))), "başkası".as_bytes(), "{d:?}: {s:?}"); assert!(!s.tamam && s.ileti.contains("Shift+Del"), "{s:?}"); assert!(var(&format!(r"{k}\{d}\a.txt"))) }
}
/// Yerine yazılamayan ya da silinemeyen salt okunur dosya salt okunur kalır.
#[test] fn salt_okunurluk_geri_gelir() {
    let _t = tek(); let k = alan("salt-geri"); let (a, h) = (birlestir(&k, "a.txt"), birlestir(&k, r"h\a.txt")); yaz(&a, "yeni"); yaz(&h, "eski"); salt_okunur(&h);
    let acik = std::fs::File::options().read(true).share_mode(1).open(uzun(&h)).unwrap();
    yanitla(vec![(CakismaYanit::UzerineYaz, true)]); let (s, _) = bekle(|b| kopyala(vec![a.clone()], birlestir(&k, "h"), false, b)); assert!(!s.tamam, "{s:?}"); assert_eq!(oku(&h), b"eski"); assert!(std::fs::metadata(uzun(&h)).unwrap().permissions().readonly(), "üzerine yazılamadı ama korumasız kaldı");
    let (s, _) = bekle(|b| sil(vec![h.clone()], true, b)); assert!(!s.tamam, "{s:?}"); assert!(std::fs::metadata(uzun(&h)).unwrap().permissions().readonly(), "silinemedi ama korumasız kaldı");
    drop(acik); let (s, _) = bekle(|b| sil(vec![h.clone()], true, b)); assert!(s.tamam && !var(&h), "{s:?}");
}
/// Harfe duyarlı klasörden (WSL) gelen `a.txt` ile `A.txt` aynı hedefe düşer: ikisine de "üzerine yaz" denince ikincisi az önce taşınan birinciyi ezmez.
#[test] fn ayni_hedefe_iki_kaynak() {
    let _t = tek();
    for ayri in [false, true] {
        let k = alan("harf-duyarli"); let l = [(r"1\a.txt", "bir"), (r"2\A.txt", "iki"), (r"h\a.txt", "eski")].map(|(y, v)| { let y = birlestir(&k, y); yaz(&y, v); y });
        yanitla(vec![(CakismaYanit::UzerineYaz, true)]); let c = vec![(l[0].clone(), l[2].clone()), (l[1].clone(), birlestir(&k, r"h\A.txt"))];
        let (s, _) = bekle(move |b| yurut_ile(Deneme { ayri_birim: ayri, bos_yer: None }, b, move |i| oldu("", kopya::kos(i, c, true).hatalar))); assert!(s.yeni.is_empty(), "{s:?}");
        let kalan: Vec<_> = agac(&birlestir(&k, "h")).into_iter().map(|x| (x.0.to_lowercase(), x.1.unwrap())).collect(); assert_eq!(kalan, [("a (2).txt".into(), b"iki".to_vec()), ("a.txt".into(), b"bir".to_vec())], "ayrı {ayri}");
    }
}
#[test] fn masaustune_cikarma() {
    let _t = tek();
    let k = alan("masaustune"); let (m, ortak, baska) = (birlestir(&k, "Masa"), birlestir(&k, "Ortak"), birlestir(&k, "Belgeler"));
    for d in [&m, &ortak, &baska] { std::fs::create_dir_all(uzun(d)).unwrap() }
    let masa = [m.clone(), ortak.clone()];
    let cikar = |yol: String, ad: &str| { let (masa, ad) = (masa.clone(), ad.to_string()); bekle(move |b| yurut(b, move |_| kopya::masaustune_is(&yol, &ad, &masa))).0 };
    // zaten masaüstünde: dokunulmaz
    let a = birlestir(&m, "a.txt"); yaz(&a, "a"); let s = cikar(a.clone(), "a"); assert!(s.tamam, "{s:?}"); assert_eq!((s.yeni, agac(&m).len()), (vec![a.clone()], 1));
    // silinmişse kutudan özgün yerine, içeriğiyle
    let a2 = a.clone(); assert!(bekle(|b| sil(vec![a2], false, b)).0.tamam); assert!(!var(&a));
    let s = cikar(a.clone(), "a"); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&a), b"a");
    // hiçbir yerde yoksa başarısız, bir şey oluşmaz
    let s = cikar(birlestir(&m, "yok.txt"), "yok"); assert!(!s.tamam && s.ileti.contains("Geri Dönüşüm"), "{s:?}"); assert_eq!(agac(&m).len(), 1);
    // başka klasördeki dosya yerinde kalır, kısayolu gelir; aynı ad doluysa üstüne yazılmaz
    let r = birlestir(&baska, "Rapor.pdf"); yaz(&r, "r");
    for ad in ["Rapor.lnk", "Rapor (2).lnk"] { let s = cikar(r.clone(), "Rapor"); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, y(&m, &[ad])); assert!(oku(&s.yeni[0]).len() > 100) }
    assert_eq!(oku(&r), b"r");
    // yolu olmayan mağaza / Windows uygulaması
    let s = cikar(r"shell:AppsFolder\Microsoft.Windows.Explorer".into(), "Dosya: Gezgini"); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, y(&m, &["Dosya_ Gezgini.lnk"])); assert!(oku(&s.yeni[0]).len() > 100);
    // kısayolun kendisi kopyalanır
    let l = birlestir(&baska, "Oyun.LNK"); yaz(&l, "kısayol"); let s = cikar(l.clone(), "Oyun"); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&birlestir(&m, "Oyun.LNK")), oku(&l));
}
