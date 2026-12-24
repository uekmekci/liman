//! Modele karşı rastgele sınama: rastgele bir ağaçta rastgele işler koşar, her adımdan sonra disk sade bir modelle karşılaştırılır.
//! Kopya, taşıma, silme, adlandırma, geri alma: içerik, ek akış, tarih, öznitelik. İptal ve kilitte: hiçbir içerik yitmez, yarım dosya kalmaz.
//! Uzun av: `WBD_MODEL="ilk tohum,kaç tohum,adım" cargo test --profile hizli model_sinama -- --nocapture`.
use super::{ortak::{sinama::*, *}, sinama::tek, *};
use std::{collections::{BTreeMap, BTreeSet, HashSet}, hash::{DefaultHasher, Hash, Hasher}, os::windows::fs::OpenOptionsExt, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tur { Klasor, Baglanti, Dosya }
#[derive(Clone, Debug, PartialEq)]
struct Dugum { ad: String, tur: Tur, /** içerik ve ek akış */ v: u64, tarih: i64, oz: u32 }
/// Kökten göreli, harf katlanmış yol → düğüm.
type Agac = BTreeMap<String, Dugum>;
fn alt(k: &str, ad: &str) -> String { if k.is_empty() { anahtar(ad) } else { format!("{k}\\{}", anahtar(ad)) } }
fn ustu(k: &str) -> &str { k.rfind('\\').map_or("", |i| &k[..i]) }
fn altinda(k: &str, u: &str) -> bool { k.len() > u.len() && k.starts_with(u) && k.as_bytes()[u.len()] == b'\\' }
/// Adın kendisiyle (harf katlanmadan) göreli yol.
fn yolu(m: &Agac, k: &str) -> String { let mut y = String::new(); for (i, _) in k.match_indices('\\').chain([(k.len(), "")]) { if !y.is_empty() { y.push('\\') } y += &m[&k[..i]].ad } y }
fn cek(kok: &str) -> Agac {
    let (mut m, mut y) = (Agac::new(), vec![(kok.to_string(), String::new())]);
    while let Some((d, k)) = y.pop() {
        listele(&d, &mut |x| {
            if x.oge.ad.ends_with(".tmp") { return true } // virüs tarayıcısının kısa ömürlü kopyası; bizim değil
            let (o, a) = (x.oge, alt(&k, ""));
            let k = if k.is_empty() { anahtar(&o.ad) } else { format!("{a}{}", anahtar(&o.ad)) };
            let tur = if x.baglanti { Tur::Baglanti } else if o.klasor { Tur::Klasor } else { Tur::Dosya };
            if tur == Tur::Klasor { y.push((o.yol.clone(), k.clone())) }
            let v = if tur == Tur::Dosya { let mut h = DefaultHasher::new(); oku(&o.yol).hash(&mut h); std::fs::read(format!("{}:ek", uzun(&o.yol).display())).ok().hash(&mut h); h.finish() } else { 0 };
            m.insert(k, Dugum { ad: o.ad, tur, v, tarih: if tur == Tur::Dosya { std::fs::metadata(uzun(&o.yol)).map(|m| m.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as i64).unwrap() } else { 0 }, oz: o.oznitelik & 7 });
            true
        }).unwrap()
    }
    m
}
fn fark(a: &Agac, b: &Agac) -> String {
    let mut s = String::new();
    for k in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() { if a.get(k) != b.get(k) { s += &format!("\n  {:?}\n    beklenen {:?}\n    diskte   {:?}", k, a.get(k), b.get(k)) } }
    s
}
struct Zar(u64);
impl Zar {
    fn n(&mut self, n: usize) -> usize { let t = &mut self.0; *t ^= *t << 13; *t ^= *t >> 7; *t ^= *t << 17; (*t >> 20) as usize % n.max(1) }
    fn sec<'a, T>(&mut self, l: &'a [T]) -> &'a T { &l[self.n(l.len())] }
    fn olsun(&mut self, yuzde: usize) -> bool { self.n(100) < yuzde }
}
fn adlar() -> Vec<String> { ["a.txt", "a (2).txt", "A - Kopya.txt", "çğş İı.txt", "😀.bin", "son.", "boş ", "nul", "alt", "Alt.1", ".gizli", "x.y.z", "K", "Kısa"].iter().map(|s| s.to_string()).chain([format!("uzun {}", "ö".repeat(170))]).collect() }

struct Dunya { kok: String, m: Agac, z: Zar, no: u32 }
impl Dunya {
    fn y(&self, k: &str) -> String { if k.is_empty() { self.kok.clone() } else { birlestir(&self.kok, &yolu(&self.m, k)) } }
    fn ham_yaz(&mut self, yol: &str) {
        self.no += 1;
        let boy = *self.z.sec(&[0, 10, 300, 5000, 1_500_000]);
        let mut v = format!("dosya {}", self.no).into_bytes(); v.resize(v.len() + boy, self.no as u8); yaz(yol, &v);
        if self.z.olsun(30) { std::fs::write(format!("{}:ek", uzun(yol).display()), format!("ek {}", self.no)).unwrap() }
        std::fs::File::options().write(true).open(uzun(yol)).unwrap().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000 + self.no as u64 * 7919)).unwrap();
        if self.z.olsun(25) { let a = 1 + self.z.n(7) as u32; unsafe { windows::Win32::Storage::FileSystem::SetFileAttributesW(&w(yol), windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(a)).unwrap() } }
    }
    fn kur(tohum: u64) -> Dunya {
        let ust = alan(&format!("model-{tohum}")); let kok = birlestir(&ust, "k"); std::fs::create_dir(uzun(&kok)).unwrap();
        yaz(&format!(r"{ust}\dış\koru.txt"), "koru");
        let mut d = Dunya { kok, m: Agac::new(), z: Zar(tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1), no: 0 };
        for _ in 0..22 {
            let (k, ad) = (d.klasor(), d.z.sec(&adlar()).clone());
            let a = alt(&k, &ad);
            if d.m.contains_key(&a) { continue }
            let y = birlestir(&d.y(&k), &ad);
            match d.z.n(10) {
                0..=3 => std::fs::create_dir(uzun(&y)).unwrap(),
                4 if ad_kusuru(&ad).is_none() && y.len() < 200 => drop(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &y, &format!(r"{ust}\dış")]).output().unwrap()),
                _ => d.ham_yaz(&y),
            }
            d.m = cek(&d.kok);
        }
        d
    }
    fn klasor(&mut self) -> String { let l: Vec<String> = [String::new()].into_iter().chain(self.m.iter().filter(|x| x.1.tur == Tur::Klasor).map(|x| x.0.clone())).collect(); self.z.sec(&l).clone() }
    fn cocuk(m: &Agac, k: &str) -> Vec<String> { m.keys().filter(|a| ustu(a) == k && !a.is_empty()).cloned().collect() }
    /// Bir klasörden 1–4 öğe; bazen ikinci bir klasörden de.
    fn secim(&mut self) -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        for _ in 0..if self.z.olsun(15) { 2 } else { 1 } { for _ in 0..8 { let k = self.klasor(); let c = Self::cocuk(&self.m, &k); if c.is_empty() { continue } for _ in 0..1 + self.z.n(4) { let a = self.z.sec(&c).clone(); if !l.iter().any(|x| *x == a || altinda(&a, x) || altinda(x, &a)) { l.push(a) } } break } }
        l
    }
}
fn yanit(tohum: u64, kaynak: &str) -> CakismaYanit { let mut h = DefaultHasher::new(); (tohum, anahtar(kaynak)).hash(&mut h); match h.finish() % 20 { 0 => CakismaYanit::Vazgec, 1..=6 => CakismaYanit::Atla, 7..=13 => CakismaYanit::UzerineYaz, _ => CakismaYanit::IkisiniDeTut } }

/// Kopya / taşımanın modeli. Bağlantının içine birleşiyorsa None. Dönen: (sonuç, üzerine yazılan ya da bilerek yitenler, tam geri alınabilir mi).
fn aktar_model(d: &Dunya, kaynaklar: &[String], hedef: &str, tasi: bool, tohum: u64) -> Option<(Agac, HashSet<u64>, bool)> {
    let m0 = &d.m;
    let (mut cift, mut alinan, mut temiz) = (Vec::new(), HashSet::new(), true);
    for s in kaynaklar {
        let n = &m0[s]; let ayni_yer = ustu(s) == hedef;
        if n.tur == Tur::Klasor && (hedef == s || altinda(hedef, s)) || ayni_yer && tasi { temiz = false; continue }
        let dolu = |a: &str| alinan.contains(&anahtar(a)) || m0.contains_key(&alt(hedef, a));
        let kl = n.tur != Tur::Dosya;
        let ad = if ayni_yer { kopya_adi(&n.ad, kl, dolu) } else if alinan.contains(&anahtar(&n.ad)) { bos_ad(&n.ad, kl, dolu) } else { n.ad.clone() };
        alinan.insert(anahtar(&ad)); cift.push((s.clone(), hedef.to_string(), ad));
    }
    // plan: (kaynak, hedef klasör, ad, çakışıyor mu)
    let (mut plan, mut birlesen, mut y) = (Vec::new(), Vec::new(), cift.into_iter().rev().collect::<Vec<_>>());
    while let Some((s, h, ad)) = y.pop() {
        let (n, t) = (&m0[&s], alt(&h, &ad));
        match m0.get(&t) {
            Some(e) if n.tur == Tur::Klasor && e.tur != Tur::Dosya => { birlesen.push(s.clone()); if e.tur == Tur::Baglanti { return None } for c in Dunya::cocuk(m0, &s).into_iter().rev() { let a = m0[&c].ad.clone(); y.push((c, t.clone(), a)) } }
            Some(e) if n.tur != Tur::Dosya || e.tur != Tur::Dosya => temiz = false,
            Some(_) => plan.push((s, h, ad, true)),
            None => plan.push((s, h, ad, false)),
        }
    }
    let mut dolu: HashSet<String> = plan.iter().map(|p| alt(&p.1, &p.2)).collect();
    let mut yeni = m0.clone(); let mut giden = HashSet::new(); let mut isler = Vec::new();
    if !tasi { for p in plan.iter().filter(|p| !p.3) { for k in m0.keys().filter(|k| altinda(k, &p.0)) { dolu.insert(format!("{}{}", alt(&p.1, &p.2), &k[p.0.len()..])); } } }
    for (s, h, mut ad, cakisan) in plan {
        if cakisan { match yanit(tohum, &d.y(&s)) {
            CakismaYanit::Vazgec => return Some((m0.clone(), HashSet::new(), false)),
            CakismaYanit::Atla => { temiz = false; continue }
            CakismaYanit::UzerineYaz => { temiz = false; giden.insert(m0[&alt(&h, &ad)].v); }
            CakismaYanit::IkisiniDeTut => { ad = bos_ad(&ad, false, |a| dolu.contains(&alt(&h, a)) || m0.contains_key(&alt(&h, a))); dolu.insert(alt(&h, &ad)); }
        } }
        isler.push((s, alt(&h, &ad), ad));
    }
    for (s, t, ad) in isler {
        let l: Vec<String> = m0.keys().filter(|k| **k == s || altinda(k, &s)).cloned().collect();
        for k in l { let mut n = m0[&k].clone(); if tasi { yeni.remove(&k); } if k == s { n.ad = ad.clone() } yeni.insert(format!("{t}{}", &k[s.len()..]), n); }
    }
    if tasi { for b in birlesen.iter().rev() { if Dunya::cocuk(&yeni, b).is_empty() { yeni.remove(b); } } }
    Some((yeni, giden, temiz))
}
fn icerikler(m: &Agac) -> HashSet<u64> { m.values().filter(|d| d.tur == Tur::Dosya).map(|d| d.v).collect() }

fn kos(tohum: u64, adim: usize) {
    let mut d = Dunya::kur(tohum);
    for a in 0..adim {
        geri::bosalt();
        let once = d.m.clone();
        let (mut giden, mut beklenen, mut tam) = (HashSet::new(), None, false);
        let ayri = d.z.olsun(40); let op = d.z.n(11); let ts = d.z.0;
        // iptal ve kilit: sonuç kestirilmez, yalnız "hiçbir şey yitmedi" denetlenir
        let iptal = d.z.olsun(12).then(|| d.z.n(25) as u64);
        let kilitli = if d.z.olsun(12) { let l: Vec<String> = d.m.iter().filter(|x| x.1.tur == Tur::Dosya && x.1.oz & 1 == 0).map(|x| x.0.clone()).collect(); if l.is_empty() { None } else { let k = d.z.sec(&l).clone(); let pay = d.z.n(4) as u32; std::fs::File::options().append(true).share_mode(pay).open(uzun(&d.y(&k))).ok() } } else { None };
        cakisma_soran(Arc::new(move |c, f| f(yanit(ts, &c.kaynak.yol), false)));
        let dn = Deneme { ayri_birim: ayri, bos_yer: None };
        let kos = |f: Box<dyn FnOnce(&Is) -> Sonuc + Send>| bekle(|b| { let i = yurut_ile(dn, b, f); if let Some(ms) = iptal { std::thread::sleep(Duration::from_millis(ms)); i.et() } i }).0;
        let (ne, r) = match op {
            0..=5 => {
                let (s, h, tasi) = (d.secim(), d.klasor(), op > 2); if s.is_empty() { continue }
                let Some((m, g, t)) = aktar_model(&d, &s, &h, tasi, ts) else { continue }; // kabuğun okuyamadığı ad olan kopya kutuya gitmez: geri alma kalıcı siler ya da vazgeçer
                let ici_kotu = !tasi && (d.m.iter().any(|(k, v)| ad_kusuru(&v.ad).is_some() && s.iter().any(|s| k == s || altinda(k, s))) || h.split('\\').any(|a| !h.is_empty() && ad_kusuru(a).is_some()));
                (beklenen, giden, tam) = (Some(m), g, t && !ici_kotu);
                let (k, hy) = (s.iter().map(|k| d.y(k)).collect::<Vec<_>>(), d.y(&h));
                (format!("{} {s:?} → {h:?} ayrı {ayri}", if tasi { "taşı" } else { "kopyala" }), kos(Box::new(move |i| kopya::kopyala_is(i, &k, &hy, tasi))))
            }
            6 | 7 => {
                let s = d.secim(); if s.is_empty() { continue }
                let kalici = op == 7; let k: Vec<String> = s.iter().map(|k| d.y(k)).collect();
                let l: Vec<String> = d.m.keys().filter(|k| s.iter().any(|s| *k == s || altinda(k, s))).cloned().collect(); giden = l.iter().map(|k| d.m[k].v).collect();
                let olmaz = !kalici && k.iter().any(|y| y.encode_utf16().count() > 258 || y[d.kok.len() + 1..].split('\\').any(|a| ad_kusuru(a).is_some()));
                let mut m = d.m.clone(); if !olmaz { for k in &l { m.remove(k); } } // içinde kabuğun okuyamadığı ad olan klasör kutuya gitmeyebilir
                if kalici || olmaz || l.iter().all(|k| ad_kusuru(&d.m[k].ad).is_none()) { beklenen = Some(m) } tam = beklenen.is_some() && !kalici && !olmaz;
                (format!("sil {s:?} kalıcı {kalici}"), kos(Box::new(move |i| kopya::sil_is(i, &k, kalici))))
            }
            8 | 9 => {
                let mut s = d.secim(); if s.is_empty() { continue } if op == 8 { s.truncate(1) } let u = ustu(&s[0]).to_string(); s.retain(|k| ustu(k) == u);
                let havuz = adlar(); let mut y: Vec<String> = s.iter().map(|_| d.z.sec(&havuz).clone()).collect(); if d.z.olsun(60) { y = s.iter().map(|k| d.m[k].ad.clone()).collect(); y.rotate_left(1) }
                let hed: Vec<String> = y.iter().map(|a| alt(ustu(&s[0]), a)).collect();
                let c: Vec<usize> = (0..s.len()).filter(|n| d.m[&s[*n]].ad != y[*n]).collect();
                let olmaz = y.iter().any(|a| ad_kusuru(a).is_some()) || c.iter().map(|n| &hed[*n]).collect::<HashSet<_>>().len() != c.len() || c.iter().any(|n| d.m.contains_key(&hed[*n]) && !c.iter().any(|j| s[*j] == hed[*n]));
                let mut m = d.m.clone();
                if !olmaz { for n in &c { m.retain(|k, _| *k != s[*n] && !altinda(k, &s[*n])) } for n in &c { for (k, v) in d.m.iter().filter(|(k, _)| **k == s[*n] || altinda(k, &s[*n])) { let mut v = v.clone(); if *k == s[*n] { v.ad = y[*n].clone() } m.insert(format!("{}{}", hed[*n], &k[s[*n].len()..]), v); } } }
                beklenen = Some(m); tam = !olmaz && !c.is_empty();
                let l: Vec<(String, String)> = s.iter().map(|k| d.y(k)).zip(y.clone()).collect();
                (format!("adlandır {s:?} → {y:?}"), kos(Box::new(move |_| kopya::adlandir_is(l))))
            }
            _ => { let (h, ad) = (d.klasor(), d.z.sec(&adlar()).clone()); let hy = d.y(&h); let v = d.m.contains_key(&alt(&h, &ad)) || ad_kusuru(&ad).is_some(); if v { beklenen = Some(d.m.clone()) } (format!("yeni {ad:?} → {h:?}"), kos(Box::new(move |_| kopya::yeni_is(&hy, &ad, true)))) }
        };
        let bozuk = iptal.is_some() || kilitli.is_some(); drop(kilitli);
        let baslik = format!("tohum {tohum} adım {a}: {ne}\n  {r:?} iptal {iptal:?}");
        let m = cek(&d.kok);
        assert!(!m.values().any(|x| x.ad.contains(".wbd-")), "{baslik}\n  geçici ad kaldı{}", fark(&once, &m));
        let (e, s) = (icerikler(&once), icerikler(&m));
        assert!(e.difference(&s).all(|v| giden.contains(v)), "{baslik}\n  İÇERİK YİTTİ{}", fark(&once, &m)); assert!(op > 9 || s.is_subset(&e), "{baslik}\n  yarım ya da yabancı içerik{}", fark(&once, &m));
        if !bozuk && let Some(b) = &beklenen { assert!(*b == m, "{baslik}{}", fark(b, &m)); }
        assert_eq!(oku(&birlestir(ust_klasor(&d.kok), r"dış\koru.txt")), b"koru", "{baslik}"); assert_eq!(cek(&birlestir(ust_klasor(&d.kok), "dış")).len(), 1, "{baslik}");
        d.m = m;
        // geri al, yinele
        if geri_adi().is_some() && d.z.olsun(60) {
            let g = bekle(geri_al).0; let m = cek(&d.kok);
            if tam && !bozuk && g.tamam { assert!(once == m, "{baslik}\n  geri al: {g:?}{}", fark(&once, &m)); let g = bekle(yinele).0; let m = cek(&d.kok); assert!(g.tamam && d.m == m, "{baslik}\n  yinele: {g:?}{}", fark(&d.m, &m)); if d.z.olsun(50) { bekle(geri_al); } }
            else { let (e, s) = (icerikler(&d.m), icerikler(&m)); let y: Vec<_> = e.difference(&s).filter(|v| !icerikler(&once).contains(v)).collect(); assert!(y.is_empty() && icerikler(&once).iter().all(|v| s.contains(v) || !e.contains(v)), "{baslik}\n  geri alırken İÇERİK YİTTİ: {g:?}{}", fark(&d.m, &m)); if !g.tamam && tam && !bozuk { assert!(m == d.m, "{baslik}\n  geri alınamadı ama değişti: {g:?}{}", fark(&d.m, &m)) } }
            d.m = cek(&d.kok);
        }
    }
    geri::bosalt(); kutu::sinama::temizle(); let _ = std::fs::remove_dir_all(uzun(ust_klasor(&d.kok)));
}
#[test] fn rastgele_isler() {
    let _t = tek();
    let v: Vec<u64> = std::env::var("WBD_MODEL").unwrap_or("1,6,25".into()).split(',').filter_map(|x| x.parse().ok()).collect();
    for t in v[0]..v[0] + v[1] { kos(t, v[2] as usize) }
}
