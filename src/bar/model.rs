//! Bardaki öğeler: sabitlenenler, bar klasörleri, `wbd:` kısayolları. Dosya biçimi eski sürümle aynı (sabit.txt).
use crate::cekirdek::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uyg {
    pub ad: String,
    /// `wbd:klasor:<no>`, `wbd:<kimlik>`, .lnk, program dosyası ya da `shell:AppsFolder\…`
    pub yol: String,
    /// Programın tam yolu; bilinmiyorsa boş. Açık pencereler bununla eşleşir.
    pub exe: String,
    /// AppUserModelID; bilinmiyorsa boş.
    pub kimlik: String,
    pub simge: Option<Resim>,
    /// Klasörün içindekiler.
    pub uyeler: Vec<Uyg>,
}
const KLASOR: &str = "wbd:klasor:";

/// Yerleşik kısayollar: (kimlik, ad, simge, karo rengi).
pub const KISAYOLLAR: [(&str, &str, Simge, u32); 8] = [
    ("wbd:kilit", "Kilitle", simge::KILIT, 0x5E6B7D), ("wbd:ekran", "Ekran görüntüsü", simge::KAMERA, 0x0A84FF), ("wbd:hesap", "Hesap Makinesi", simge::HESAP, 0xF2700F), ("wbd:yansit", "Yansıt", simge::EKRAN, 0x2A9D8F),
    ("wbd:gece", "Gece ışığı", simge::AY, 0x7B5BD6), ("wbd:ayar", "Ayarlar", simge::AYAR, 0x6C757D), ("wbd:tekrar", "Son komutu tekrarla", simge::TEKRAR, 0x34A853), ("wbd:dosya", "Dosyalar", simge::KLASOR, 0xE0A32E),
];
pub fn kisayol(yol: &str) -> Option<&'static (&'static str, &'static str, Simge, u32)> { KISAYOLLAR.iter().find(|k| k.0 == yol) }

impl Uyg {
    pub fn yeni(ad: &str, yol: &str) -> Uyg { Uyg { ad: kisayol(yol).map_or(ad, |k| k.1).to_string(), yol: yol.into(), ..Default::default() } }
    pub fn klasor(&self) -> bool { self.yol.starts_with(KLASOR) }
    /// Masaüstüne çıkarılabilir mi: dosyası, klasörü ya da programı olan öğe (kendi kısayollarımız, bar klasörü ve yolu bilinmeyen pencere değil).
    pub fn masaya_cikar(&self) -> bool { !self.yol.is_empty() && !["wbd:", "pencere:", "\""].iter().any(|b| self.yol.starts_with(b)) }
    /// Aynı uygulama mı: yol aynıysa, kimlik aynıysa ya da programı aynıysa. Tarayıcıya kurulan web uygulamaları (`_crx_`) tarayıcıya karışmaz.
    pub fn ayni(&self, o: &Uyg) -> bool {
        if self.yol == o.yol { return true }
        let (a, b) = (self.kimlik.to_lowercase(), o.kimlik.to_lowercase());
        if !a.is_empty() && a == b { return true }
        !self.exe.is_empty() && self.exe.to_lowercase() == o.exe.to_lowercase() && !a.contains("_crx_") && !b.contains("_crx_")
    }
}

/// sabit.txt → öğeler. Bilinmeyen / bozuk satır atlanır; üyesiz klasör düşer.
pub fn oku(m: &str) -> Vec<Uyg> {
    let mut l: Vec<Uyg> = Vec::new();
    for s in m.lines() {
        let s = s.replace("liman:", "wbd:");
        let uye = s.starts_with('>');
        let Some((ad, yol)) = s.trim_start_matches('>').split_once('|') else { continue };
        if yol.trim().is_empty() { continue }
        let u = Uyg::yeni(ad, yol.trim());
        if !uye { l.push(u) } else if let Some(k) = l.last_mut().filter(|k| k.klasor()) { k.uyeler.push(u) }
    }
    l.retain(|u| !u.klasor() || !u.uyeler.is_empty());
    l
}
pub fn yaz(l: &[Uyg]) -> String {
    let s = |u: &Uyg| format!("{}|{}\r\n", u.ad.replace(['|', '\r', '\n'], " "), u.yol);
    l.iter().map(|u| s(u) + &u.uyeler.iter().map(|x| format!(">{}", s(x))).collect::<String>()).collect()
}

fn yeri(l: &[Uyg], u: &Uyg) -> Option<usize> { l.iter().position(|x| x.ayni(u)) }
pub fn sabitli(l: &[Uyg], u: &Uyg) -> bool { yeri(l, u).is_some() }
/// Sabitle / kaldır. Programı bilinmeyen pencerenin (`pencere:<no>`) sabitlenecek bir yolu yoktur.
/// Kaldırırken yolu aynı olan varsa yalnız o gider: aynı programın başka kısayolu yerinde kalır.
pub fn degistir(l: &mut Vec<Uyg>, u: &Uyg) { if u.yol.starts_with("pencere:") { return } if l.iter().any(|x| x.yol == u.yol) { l.retain(|x| x.yol != u.yol) } else if sabitli(l, u) { l.retain(|x| !x.ayni(u)) } else { l.push(u.clone()) } }
/// Klasöre koyar. `klasor` yoksa öğenin yerinde yeni klasör açılır.
pub fn klasore(l: &mut Vec<Uyg>, u: &Uyg, klasor: Option<&str>) {
    if u.klasor() { return }
    let i = yeri(l, u);
    let u = i.map_or_else(|| u.clone(), |i| l.remove(i));
    match klasor {
        Some(k) => if let Some(k) = l.iter_mut().find(|x| x.yol == k) { if !sabitli(&k.uyeler, &u) { k.uyeler.push(u) } } else { l.insert(i.unwrap_or(l.len()), u) },
        None => {
            let n = (1..).find(|n| !l.iter().any(|x| x.yol == format!("{KLASOR}{n}"))).unwrap_or(1);
            l.insert(i.unwrap_or(l.len()), Uyg { ad: format!("Klasör {n}"), yol: format!("{KLASOR}{n}"), uyeler: vec![u], ..Default::default() });
        }
    }
}
/// Klasörden çıkarır (`u` yoksa klasörü dağıtır); çıkanlar klasörün sağına dizilir. Boşalan klasör kalkar.
pub fn klasorden(l: &mut Vec<Uyg>, klasor: &str, u: Option<&Uyg>) {
    let Some(i) = l.iter().position(|x| x.yol == klasor) else { return };
    let cikan: Vec<Uyg> = match u { None => std::mem::take(&mut l[i].uyeler), Some(u) => { let k = &mut l[i].uyeler; yeri(k, u).map(|j| k.remove(j)).into_iter().collect() } };
    let bos = l[i].uyeler.is_empty();
    for (j, c) in cikan.into_iter().enumerate() { l.insert(i + 1 + j, c) }
    if bos { l.remove(i); }
}
/// Yalnız verilen yerdeki (bir klasörün içi ya da barın kendisi) sabitlemeyi kaldırır; boşalan klasör kalkar.
pub fn kaldir(l: &mut Vec<Uyg>, klasor: Option<&str>, yol: &str) {
    match klasor { None => l.retain(|x| x.yol != yol), Some(k) => { if let Some(k) = l.iter_mut().find(|x| x.yol == k) { k.uyeler.retain(|x| x.yol != yol) } l.retain(|x| !x.klasor() || !x.uyeler.is_empty()) } }
}
pub fn klasor_adi(l: &mut [Uyg], klasor: &str, ad: &str) { if let Some(k) = l.iter_mut().find(|x| x.yol == klasor) { k.ad = ad.replace('|', " ").trim().to_string() } }

#[cfg(test)]
mod sinama {
    use super::*;
    fn u(a: &str) -> Uyg { Uyg { ad: a.into(), yol: a.into(), ..Default::default() } }
    fn d(l: &[Uyg]) -> String { l.iter().map(|x| x.ad.as_str()).collect() }
    #[test] fn sabitleme() {
        let mut l = vec![u("b"), u("d"), u("c"), u("a")];
        degistir(&mut l, &u("d")); assert_eq!(d(&l), "bca"); degistir(&mut l, &u("d")); assert_eq!(d(&l), "bcad");
        // yolu aynı olan varsa yalnız o kalkar; yoksa aynı program (başlatıcıdan gelen başka yol) kalkar
        let e = |a: &str| Uyg { exe: "x.exe".into(), ..u(a) };
        let mut l = vec![e("1"), e("2")];
        degistir(&mut l, &e("2")); assert_eq!(d(&l), "1"); degistir(&mut l, &e("3")); assert_eq!(d(&l), "");
    }
    #[test] fn dosya_bicimi() {
        let m = "Kilitle|wbd:kilit\r\nKlasör|wbd:klasor:sinama\r\n>Ekran görüntüsü|wbd:ekran\r\n>Hesap Makinesi|wbd:hesap\r\nAyarlar|wbd:ayar\r\n";
        let l = oku(m);
        assert_eq!((l.len(), l[1].uyeler.len()), (3, 2)); assert_eq!(yaz(&l), m);
        assert_eq!(oku("Boş|wbd:klasor:sinama\nAyarlar|liman:ayar\nbozuk satır\n>sahipsiz|x\n").len(), 1);
        assert_eq!(oku("Eski ad|wbd:kilit")[0].ad, "Kilitle");
    }
    #[test] fn klasorler() {
        let mut l = vec![u("a"), u("b"), u("c")];
        klasore(&mut l, &u("b"), None); assert_eq!(l[1].ad, "Klasör 1");
        let k = l[1].yol.clone();
        klasore(&mut l, &u("c"), Some(&k)); klasore(&mut l, &u("c"), Some(&k)); assert_eq!((l.len(), l[1].uyeler.len()), (2, 2));
        klasorden(&mut l, &k, Some(&u("b"))); assert_eq!(d(&l), "aKlasör 1b");
        klasore(&mut l, &u("a"), None); assert_eq!(l[0].ad, "Klasör 2");
        klasorden(&mut l, &k, None); assert_eq!(d(&l), "Klasör 2cb");
        klasore(&mut l, &u("z"), Some("wbd:klasor:yok")); assert_eq!(d(&l), "Klasör 2cbz"); // kaybolmaz
    }
    #[test] fn kaldirma() {
        let mut l = vec![u("a"), Uyg { uyeler: vec![u("a"), u("b")], ..u("wbd:klasor:1") }];
        kaldir(&mut l, Some("wbd:klasor:1"), "a"); assert_eq!((l.len(), l[1].uyeler.len()), (2, 1), "bardaki aynı öğe kalır");
        kaldir(&mut l, None, "a"); kaldir(&mut l, Some("wbd:klasor:1"), "b"); assert!(l.is_empty(), "boşalan klasör kalkar");
        assert!(u(r"C:\a.txt").masaya_cikar() && u(r"shell:AppsFolder\x").masaya_cikar()); assert!(!u("wbd:kilit").masaya_cikar() && !u("pencere:5").masaya_cikar() && !u("").masaya_cikar() && !u("\"C:\\x.exe\" -y").masaya_cikar());
    }
    #[test] fn web_uygulamasi() { let e = |k: &str| Uyg { yol: k.into(), exe: r"C:\chrome.exe".into(), kimlik: k.into(), ..Default::default() }; assert!(!e("Chrome").ayni(&e("Chrome._crx_abc"))); assert!(e("Chrome").ayni(&Uyg { yol: "x.lnk".into(), ..e("") })); }
    #[test] fn ayni_uygulama() { let e = |y: &str, x: &str| Uyg { yol: y.into(), exe: x.into(), ..Default::default() }; assert!(e("a.lnk", r"C:\X.exe").ayni(&e("b.lnk", r"c:\x.EXE"))); assert!(!e("a", "").ayni(&e("b", ""))); }
}
