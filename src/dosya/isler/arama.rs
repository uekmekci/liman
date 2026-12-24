//! Alt klasörlerde arama: ad (joker, Türkçe harf) ve içerik. Klasörler birkaç iş parçacığında enine gezilir, sonuçlar bulundukça gelir.
//! Yanıt vermeyen bir ağ yolu yalnız kendi iş parçacığını bekletir: iptal ve bildirim ona bağlı değildir.
use super::{ortak::*, zip_is::sayfadan, *};
use std::{collections::{HashMap, VecDeque}, io::Read, panic::{AssertUnwindSafe, catch_unwind}, sync::{Condvar, Mutex, atomic::{AtomicUsize, Ordering::*}}, time::{Duration, Instant}};

const EN_COK: usize = 20_000;
const ICERIK_SINIRI: u64 = 20 << 20;
/// Aramada büyük / küçük ve noktalı / noktasız i ayrılmaz: "ISTANBUL", "İstanbul", "ıstanbul" hepsi bulunur.
pub fn katla(s: &str) -> String {
    let mut c = String::with_capacity(s.len());
    for k in s.chars() { match k { 'I' | 'İ' | 'ı' => c.push('i'), '\u{307}' => {} k if k.is_ascii() => c.push(k.to_ascii_lowercase()), k => c.extend(k.to_lowercase()) } }
    c
}
/// `*` ve `?`: adın tamamına uymalı.
fn joker(d: &[char], s: &[char]) -> bool {
    let (mut i, mut j, mut yildiz) = (0, 0, None);
    while j < s.len() {
        if i < d.len() && d[i] == '*' { yildiz = Some((i, j)); i += 1 } else if i < d.len() && (d[i] == '?' || d[i] == s[j]) { i += 1; j += 1 } else if let Some((a, b)) = yildiz { i = a + 1; j = b + 1; yildiz = Some((a, b + 1)) } else { return false }
    }
    d[i..].iter().all(|c| *c == '*')
}
/// Ad süzgeci: jokersiz metin adın içinde geçmeli.
pub struct Desen { k: String, joker: Option<Vec<char>> }
impl Desen {
    pub fn yeni(m: &str) -> Desen { let k = katla(m.trim()); let j = k.contains(['*', '?']).then(|| k.chars().collect()); Desen { k, joker: j } }
    pub fn uyar(&self, ad: &str) -> bool { let a = katla(ad); match &self.joker { None => a.contains(&self.k), Some(d) => joker(d, &a.chars().collect::<Vec<_>>()) } }
}
/// Baytlardan yazı: BOM'a göre UTF-8 / UTF-16; BOM yoksa geçerli UTF-8, değilse Windows-1254. İkili dosyada None.
pub fn yaziya(v: &[u8]) -> Option<String> {
    let on = |b: fn([u8; 2]) -> u16| String::from_utf16_lossy(&v[2..].chunks_exact(2).map(|x| b([x[0], x[1]])).collect::<Vec<_>>());
    if v.starts_with(&[0xFF, 0xFE]) { return Some(on(u16::from_le_bytes)) }
    if v.starts_with(&[0xFE, 0xFF]) { return Some(on(u16::from_be_bytes)) }
    if v[..v.len().min(4096)].contains(&0) { return None }
    let v = v.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(v);
    Some(match std::str::from_utf8(v) { Ok(s) => s.into(), Err(e) if e.error_len().is_none() => String::from_utf8_lossy(v).into(), Err(_) => sayfadan(1254, v) })
}
/// İlk geçtiği satır: "12: satırın kendisi" (en çok 90 harf).
fn satir_bul(v: &[u8], aranan: &str) -> Option<String> {
    let s = yaziya(v)?;
    let (n, l) = s.lines().enumerate().find(|(_, l)| katla(l).contains(aranan))?;
    let l = l.trim();
    Some(format!("{}: {}{}", n + 1, l.chars().take(90).collect::<String>(), if l.chars().count() > 90 { "…" } else { "" }))
}

static SATIRLAR: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
pub fn satir(yol: &str) -> Option<String> { kilit(&SATIRLAR).as_ref()?.get(yol).cloned() }
static TARANAN: AtomicUsize = AtomicUsize::new(0);
/// Son başlayan içerik aramasında bakılan dosya sayısı (durum çubuğu için).
pub fn taranan() -> usize { TARANAN.load(Relaxed) }

enum Gorev { Klasor(String), Dosyalar(Vec<Oge>) }
struct Ortak { a: Arama, desen: Desen, iptal: Iptal, kuyruk: Mutex<(VecDeque<Gorev>, usize)>, zil: Condvar, bulunan: Mutex<Vec<Oge>>, sayi: AtomicUsize, kok_hatasi: Mutex<Option<u32>> }
impl Ortak {
    fn dur(&self) -> bool { self.iptal.edildi() || self.sayi.load(Relaxed) >= EN_COK }
    fn ekle(&self, o: Oge) { if self.sayi.fetch_add(1, Relaxed) < EN_COK { kilit(&self.bulunan).push(o) } }
    fn calis(&self, kok: &str) {
        let mut k = kilit(&self.kuyruk);
        loop {
            if self.dur() { break }
            let Some(g) = k.0.pop_front() else { if k.1 == 0 { break } k = self.zil.wait(k).unwrap_or_else(|z| z.into_inner()); continue };
            k.1 += 1;
            drop(k);
            // çöken iş de bitmiş sayılır: yoksa öbürleri onu sonsuza dek beklerdi
            let yeni = catch_unwind(AssertUnwindSafe(|| match g { Gorev::Klasor(d) => self.klasor(&d, d == kok), Gorev::Dosyalar(l) => { self.icerik(l); vec![] } })).unwrap_or_default();
            k = kilit(&self.kuyruk);
            k.1 -= 1;
            // dosyalar öne: bekleyen liste büyümesin
            for g in yeni { if matches!(g, Gorev::Dosyalar(_)) { k.0.push_front(g) } else { k.0.push_back(g) } }
            self.zil.notify_all();
        }
        self.zil.notify_all();
    }
    fn klasor(&self, d: &str, kok: bool) -> Vec<Gorev> {
        let (mut yeni, mut dosya) = (Vec::new(), Vec::new());
        let r = listele(d, &mut |x| {
            let o = x.oge;
            if !self.a.gizli && o.oznitelik & 6 != 0 { return !self.dur() }
            if o.klasor && !x.baglanti { yeni.push(Gorev::Klasor(o.yol.clone())) }
            if self.desen.uyar(&o.ad) { self.ekle(o) } else if self.a.icerik && !o.klasor && o.boyut > 0 && o.boyut <= ICERIK_SINIRI && !bulutta(o.oznitelik) { dosya.push(o); if dosya.len() == 32 { yeni.push(Gorev::Dosyalar(std::mem::take(&mut dosya))) } }
            !self.dur()
        });
        if !dosya.is_empty() { yeni.push(Gorev::Dosyalar(dosya)) }
        if let (Err(k), true) = (r, kok) { *kilit(&self.kok_hatasi) = Some(k) }
        yeni
    }
    fn icerik(&self, l: Vec<Oge>) {
        let mut v = Vec::new();
        for o in l {
            if self.dur() { return }
            TARANAN.fetch_add(1, Relaxed);
            v.clear();
            // önce ilk 4 KB: ikili dosyanın gerisi okunmaz
            let oku = |v: &mut Vec<u8>| -> std::io::Result<bool> { let mut f = std::fs::File::open(uzun(&o.yol))?; f.by_ref().take(4096).read_to_end(v)?; if v.contains(&0) && !v.starts_with(&[0xFF, 0xFE]) && !v.starts_with(&[0xFE, 0xFF]) { return Ok(false) } f.take(ICERIK_SINIRI).read_to_end(v)?; Ok(true) };
            if !matches!(oku(&mut v), Ok(true)) { continue }
            if let Some(s) = satir_bul(&v, &self.desen.k) { kilit(&SATIRLAR).get_or_insert_default().insert(o.yol.clone(), s); self.ekle(o) }
        }
    }
}
pub fn ara(kok: String, a: Arama, iptal: Iptal, f: Arc<dyn Fn(Parca) + Send + Sync>) {
    let i2 = iptal.clone();
    let ver = move |p: Parca| { let (f, i) = (f.clone(), i2.clone()); ui(move || if !i.edildi() { f(p) }) };
    if a.metin.trim().is_empty() { return ver(Parca::Bitti) }
    if super::ftp::ftp_mu(&kok) || kok.starts_with("wbd:") || yol::sunucu(&kok) { return ver(Parca::Hata("Alt klasör araması yalnız yerel ve ağ klasörlerinde yapılır; burada yazdıkça süzebilirsin".into())) }
    if a.icerik { *kilit(&SATIRLAR) = None; TARANAN.store(0, Relaxed) }
    let v2 = ver.clone();
    let yonet = move || {
        let d = disk(&kok);
        let iplik = if a.icerik { d.iplik } else { d.iplik.max(2) };
        let o = Arc::new(Ortak { desen: Desen::yeni(&a.metin), a, iptal, kuyruk: Mutex::new((VecDeque::from([Gorev::Klasor(kok.clone())]), 0)), zil: Condvar::new(), bulunan: Default::default(), sayi: 0.into(), kok_hatasi: Default::default() });
        let bosalt = || { let l = std::mem::take(&mut *kilit(&o.bulunan)); if !l.is_empty() { ver(Parca::Ogeler(l)) } };
        let isciler: Vec<_> = (0..iplik).filter_map(|_| { let (o, k) = (o.clone(), kok.clone()); std::thread::Builder::new().name("arama".into()).spawn(move || { dongu::arka_oncelik(); o.calis(&k) }).ok() }).collect();
        if isciler.is_empty() { return ver(Parca::Hata(hata_metni(8))) }
        let bas = Instant::now();
        while !isciler.iter().all(|h| h.is_finished()) {
            if o.iptal.edildi() { o.zil.notify_all(); return }
            // ilk sonuçlar hemen, sonrası 100 ms'de bir
            std::thread::sleep(Duration::from_millis(if bas.elapsed() < Duration::from_millis(100) { 10 } else { 100 }));
            bosalt();
        }
        bosalt();
        if let Some(k) = *kilit(&o.kok_hatasi) { return ver(Parca::Hata(format!("Aranamadı: {}", hata_metni(k)))) }
        if o.sayi.load(Relaxed) >= EN_COK { return ver(Parca::Hata("Çok fazla sonuç var; ilk 20.000'i gösteriliyor. Aramayı daralt".into())) }
        ver(Parca::Bitti)
    };
    // iş parçacığını arayüz açmaz (yüklü bilgisayarda 100 ms'yi aşabiliyor): işçi açar
    is(move || if std::thread::Builder::new().name("arama yöneticisi".into()).stack_size(1 << 18).spawn(yonet).is_err() { v2(Parca::Hata(hata_metni(8))) });
}

#[cfg(test)]
mod sinama {
    use super::{super::ortak::sinama::*, *};
    /// Aramayı bitene kadar yürütür: (bulunan göreli yollar, hata).
    fn bul(k: &str, m: &str, icerik: bool, gizli: bool) -> (Vec<String>, Option<String>) {
        sinama_baslat();
        let l = Arc::new(Mutex::new((Vec::new(), None::<Option<String>>)));
        let l2 = l.clone();
        super::super::ara(k.into(), Arama { metin: m.into(), icerik, gizli }, Iptal::default(), Arc::new(move |p| { let mut l = kilit(&l2); assert!(l.1.is_none()); match p { Parca::Ogeler(o) => l.0.extend(o.into_iter().map(|o| o.yol)), Parca::Bitti => l.1 = Some(None), Parca::Hata(h) => l.1 = Some(Some(h)) } }));
        assert!(dongu::bekle(20_000, || kilit(&l).1.is_some()));
        let (mut a, h) = std::mem::take(&mut *kilit(&l)); a.iter_mut().for_each(|y| *y = y[k.len() + 1..].to_string()); a.sort(); (a, h.unwrap())
    }
    #[test] fn desenler() {
        let u = |d: &str, a: &str| Desen::yeni(d).uyar(a);
        for (d, a) in [("istanbul", "İSTANBUL.txt"), ("ISTANBUL", "ıstanbul"), ("*.TXT", "a.txt"), ("a?c*", "aXc"), ("*", ""), ("*b*b", "abcb"), ("şarkı", "ŞARKI listesi"), ("i\u{307}z", "İZ"), (" rapor ", "Rapor.docx"), ("**a**", "xay")] { assert!(u(d, a), "{d} {a}") }
        for (d, a) in [("*.*", "README"), ("?", "ab"), ("*.txt", "a.txt.bak"), ("sarki", "ŞARKI")] { assert!(!u(d, a), "{d} {a}") }
    }
    #[test] fn yazilar() {
        assert_eq!(satir_bul("alfa\nBeta gamma\n".as_bytes(), &katla("GAMMA")).as_deref(), Some("2: Beta gamma")); assert!(satir_bul(b"alfa", "delta").is_none()); assert!(satir_bul(b"a\0gamma", "gamma").is_none());
        let u16l = |s: &str, bom: &[u8], b: fn(u16) -> [u8; 2]| [bom.to_vec(), s.encode_utf16().flat_map(b).collect()].concat();
        assert_eq!(satir_bul(&u16l("bir\r\n  İki üç", &[0xFF, 0xFE], u16::to_le_bytes), "iki").as_deref(), Some("2: İki üç")); assert!(satir_bul(&u16l("çğş", &[0xFE, 0xFF], u16::to_be_bytes), "çğş").is_some());
        assert_eq!(yaziya(b"\xfeeker \xd6\xf0le \xdd").as_deref(), Some("şeker Öğle İ")); assert_eq!(yaziya(b"\xEF\xBB\xBFa").as_deref(), Some("a")); assert_eq!(satir_bul("x".repeat(200).as_bytes(), "xx").unwrap().chars().count(), 3 + 90 + 1);
    }
    #[test] fn agacta() {
        let k = alan("ara"); for (a, v) in [(r"Rapor.txt", "gamma"), (r"alt\rapor eski.TXT", "x"), (r"alt\derin\not.md", "satır\nBuluşma İSTANBUL'da"), (r"alt\resim.bin", "a\0istanbul"), (r"gizli\rapor.txt", "istanbul"), (r"alt\1254.txt", "")] { yaz(&birlestir(&k, a), v) } std::fs::write(uzun(&format!(r"{k}\alt\1254.txt")), b"g\xfcne\xfe").unwrap();
        unsafe { windows::Win32::Storage::FileSystem::SetFileAttributesW(&w(&birlestir(&k, "gizli")), windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN).unwrap() }
        assert_eq!(bul(&k, "rapor", false, false).0, [r"Rapor.txt", r"alt\rapor eski.TXT"]); assert_eq!(bul(&k, "rapor", false, true).0.len(), 3); assert_eq!(bul(&k, "*.txt", false, false).0.len(), 3); assert_eq!(bul(&k, "derin", false, false).0, [r"alt\derin"]); assert!(bul(&k, "", false, false).0.is_empty());
        assert_eq!(bul(&k, "istanbul", true, false).0, [r"alt\derin\not.md"]); assert_eq!(super::super::ek_bilgi(&format!(r"{k}\alt\derin\not.md")).as_deref(), Some("2: Buluşma İSTANBUL'da")); assert!(taranan() >= 4); assert_eq!(bul(&k, "GÜNEŞ", true, false).0, [r"alt\1254.txt"]);
        assert_eq!(bul(&format!("{k}\\yok"), "a", false, false).1.as_deref(), Some("Aranamadı: bulunamadı")); assert!(bul("ftp://s/a", "x", false, false).1.unwrap().starts_with("Alt klasör araması"));
    }
    /// Kendine dönen kavşakta dönüp durmaz; okunamayan klasör ve paylaşıma kapalı dosya aramayı bozmaz, gerisi bulunur.
    #[test] fn dongu_ve_kilit() {
        use std::os::windows::fs::OpenOptionsExt;
        let k = alan("ara-dongu"); for a in [r"alt\bul.txt", r"kilitli\bul.txt", "bul.txt", "kapalı.txt"] { yaz(&birlestir(&k, a), "aranan söz") } assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &format!(r"{k}\alt\bul kavşak"), &k]).output().unwrap().status.success());
        let ac = |y: &str| std::fs::OpenOptions::new().read(true).share_mode(0).custom_flags(0x0200_0000).open(uzun(&birlestir(&k, y))).unwrap(); let _t = (ac("kilitli"), ac("kapalı.txt"));
        assert_eq!(bul(&k, "bul", false, false), (vec![r"alt\bul kavşak".into(), r"alt\bul.txt".into(), "bul.txt".into()], None)); assert_eq!(bul(&k, "SÖZ", true, false), (vec![r"alt\bul.txt".into(), "bul.txt".into()], None));
    }
    #[test] fn durdur() {
        sinama_baslat();
        let (n, i) = (Arc::new(AtomicUsize::new(0)), Iptal::default()); let (n2, i2) = (n.clone(), i.clone());
        super::super::ara(r"C:\Windows".into(), Arama { metin: "a".into(), icerik: false, gizli: false }, i.clone(), Arc::new(move |_| { n2.fetch_add(1, Relaxed); i2.et() }));
        assert!(dongu::bekle(10_000, || n.load(Relaxed) > 0)); let b = Instant::now(); dongu::pompala(300); assert_eq!(n.load(Relaxed), 1, "iptalden sonra sonuç gelmez"); assert!(b.elapsed() < Duration::from_secs(1));
    }
}
