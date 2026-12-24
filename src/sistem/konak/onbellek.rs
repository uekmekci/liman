//! Simge önbellekleri: bellekte en son kullanılanlar, diskte tek dosyalık paket. Paket yalnız sona eklenir; bozuk kayıt atlanır, dosya
//! büyüyünce en eskiler atılır. Birkaç sürecimiz aynı dosyayı kullanabilir: en kötü sonuç bir simgenin yeniden çıkarılmasıdır.
use crate::cekirdek::{Resim, kilit, resim};
use std::{collections::HashMap, fs::{self, File, OpenOptions}, hash::Hash, io::{Seek, SeekFrom, Write}, os::windows::fs::FileExt, path::{Path, PathBuf}, sync::Mutex};

/// Süreçten sürece aynı kalan özet (FNV-1a); standart kitaplığınki sürümle değişebilir.
pub fn ozet(b: &[u8]) -> u64 { b.iter().fold(0xCBF2_9CE4_8422_2325, |h, k| (h ^ *k as u64).wrapping_mul(0x100_0000_01B3)) }

/// Bayt bütçeli bellek önbelleği: dolunca en uzun süredir kullanılmayanlar gider.
pub struct Bellek<K> { l: HashMap<K, (Resim, usize, u64)>, sira: u64, bayt: usize, butce: usize }
impl<K: Hash + Eq + Clone> Bellek<K> {
    pub fn yeni(butce: usize) -> Self { Bellek { l: HashMap::new(), sira: 0, bayt: 0, butce } }
    pub fn al(&mut self, k: &K) -> Option<Resim> { self.sira += 1; let s = self.sira; self.l.get_mut(k).map(|v| { v.2 = s; v.0.clone() }) }
    /// `takma`: aynı resim başka anahtarda da duruyor (bütün .txt dosyaları): baytı bir kez sayılır.
    pub fn koy(&mut self, k: K, r: Resim, takma: bool) {
        self.sira += 1;
        let n = 200 + if takma { 0 } else { r.veri.len() };
        self.bayt += n;
        if let Some(e) = self.l.insert(k, (r, n, self.sira)) { self.bayt -= e.1 }
        if self.bayt <= self.butce { return }
        // toplu temizlik: bütçenin 4/5'ine kadar
        let mut s: Vec<(u64, K)> = self.l.iter().map(|(k, v)| (v.2, k.clone())).collect();
        s.sort_unstable_by_key(|x| x.0);
        for (_, k) in s { if self.bayt <= self.butce / 5 * 4 { break } if let Some(e) = self.l.remove(&k) { self.bayt -= e.1 } }
    }
    pub fn at(&mut self, f: impl Fn(&K) -> bool) { let b = &mut self.bayt; self.l.retain(|k, v| { let s = f(k); if s { *b -= v.1 } !s }) }
}

const IM: u32 = u32::from_le_bytes(*b"WBS1");
/// im, özet (sonrasının), anahtar, mühür, uzunluk; ardından PNG
const BAS: usize = 4 + 8 + 8 + 8 + 4;
const TAVAN: u64 = 24 << 20;
#[derive(Clone, Copy)]
struct Yer { bas: u64, boy: u32, muhur: u64 }
struct Acik { d: File, dizin: HashMap<u64, Yer> }
/// Diskteki paket. Anahtar yol + boyut, mühür dosyanın değişme vakti + boyu: mühür tutmazsa kayıt eskidir.
pub struct Paket { yol: PathBuf, tavan: u64, ic: Mutex<Option<Acik>> }

fn kayit(anahtar: u64, muhur: u64, png: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(BAS + png.len());
    v.extend(IM.to_le_bytes()); v.extend([0; 8]); v.extend(anahtar.to_le_bytes()); v.extend(muhur.to_le_bytes()); v.extend((png.len() as u32).to_le_bytes()); v.extend(png);
    let o = ozet(&v[12..]);
    v[4..12].copy_from_slice(&o.to_le_bytes());
    v
}
/// Sağlam kayıtlar: (anahtar, yer). Bozuk yerde bir sonraki ime kadar atlar.
fn tara(v: &[u8]) -> Vec<(u64, Yer)> {
    let (mut l, mut i) = (Vec::new(), 0);
    let s8 = |i: usize| u64::from_le_bytes(v[i..i + 8].try_into().unwrap_or_default());
    while i + BAS <= v.len() {
        if v[i..i + 4] != IM.to_le_bytes() { i += 1; continue }
        let boy = u32::from_le_bytes(v[i + 28..i + 32].try_into().unwrap_or_default());
        let son = i + BAS + boy as usize;
        if son > v.len() || ozet(&v[i + 12..son]) != s8(i + 4) { i += 1; continue }
        l.push((s8(i + 12), Yer { bas: (i + BAS) as u64, boy, muhur: s8(i + 20) }));
        i = son;
    }
    l
}
impl Paket {
    pub fn yeni(yol: PathBuf) -> Paket { Paket { yol, tavan: TAVAN, ic: Mutex::new(None) } }
    fn ac(&self) -> Option<Acik> {
        if let Some(k) = self.yol.parent() { let _ = fs::create_dir_all(k); }
        let v = fs::read(&self.yol).unwrap_or_default();
        let hepsi = tara(&v);
        let mut dizin: HashMap<u64, Yer> = hepsi.iter().copied().collect(); // sonraki kayıt öncekini ezer
        let gecerli: u64 = dizin.values().map(|y| y.boy as u64 + BAS as u64).sum();
        let boy = v.len() as u64;
        if boy > self.tavan || boy > (1 << 20) && gecerli * 2 < boy || boy > 0 && dizin.is_empty() {
            // yeniden yaz: en yeniler, tavanın 3/5'ine kadar
            let (mut kalan, mut l) = (self.tavan / 5 * 3, Vec::new());
            for (a, y) in hepsi.iter().rev() {
                if dizin.get(a).is_none_or(|d| d.bas != y.bas) { continue }
                let n = y.boy as u64 + BAS as u64;
                if n > kalan { break }
                kalan -= n; l.push(y);
            }
            let y: Vec<u8> = l.iter().rev().flat_map(|y| &v[y.bas as usize - BAS..(y.bas + y.boy as u64) as usize]).copied().collect();
            if yaz(&self.yol, &y) { dizin = tara(&y).into_iter().collect() }
        }
        Some(Acik { d: OpenOptions::new().read(true).append(true).create(true).open(&self.yol).ok()?, dizin })
    }
    fn ile<R>(&self, f: impl FnOnce(&mut Acik) -> Option<R>) -> Option<R> { let mut i = kilit(&self.ic); if i.is_none() { *i = self.ac() } f(i.as_mut()?) }
    #[cfg(test)] pub fn kapat(&self) { *kilit(&self.ic) = None }
    pub fn al(&self, anahtar: u64, muhur: u64) -> Option<Resim> {
        let v = self.ile(|a| {
            let y = *a.dizin.get(&anahtar).filter(|y| y.muhur == muhur)?;
            let mut v = vec![0; y.boy as usize];
            (a.d.seek_read(&mut v, y.bas).ok()? == v.len()).then_some(v)
        })?;
        resim::coz_bellek(&v, 4096).ok().map(|r| r.0)
    }
    pub fn koy(&self, anahtar: u64, muhur: u64, r: &Resim) {
        let Ok(png) = resim::png(r) else { return };
        let k = kayit(anahtar, muhur, &png);
        self.ile(|a| {
            // derleme yalnız açılışta yapılır: tek oturumda dosya sınırsız büyümesin
            if a.d.metadata().is_ok_and(|m| m.len() > self.tavan * 2) { return None }
            a.d.write_all(&k).ok()?; // tek yazma: aynı anda ekleyen öbür sürecimizle karışmaz
            let son = a.d.seek(SeekFrom::Current(0)).ok()?;
            a.dizin.insert(anahtar, Yer { bas: son - png.len() as u64, boy: png.len() as u32, muhur })
        });
    }
}
/// Yarım dosya bırakmadan yazar.
pub fn yaz(yol: &Path, v: &[u8]) -> bool {
    let g = yol.with_extension(format!("{}.yeni", std::process::id()));
    let t = || -> std::io::Result<()> { if let Some(k) = yol.parent() { fs::create_dir_all(k)? } let mut f = File::create(&g)?; f.write_all(v)?; drop(f); fs::rename(&g, yol) };
    let s = t().is_ok();
    if !s { let _ = fs::remove_file(&g); }
    s
}
/// Özetiyle birlikte yazılan küçük dosya (uygulama listesi): bozuksa yok sayılır.
pub fn ozetli_yaz(yol: &Path, v: &[u8]) -> bool { let mut y = ozet(v).to_le_bytes().to_vec(); y.extend(v); yaz(yol, &y) }
pub fn ozetli_oku(yol: &Path) -> Option<Vec<u8>> { let v = fs::read(yol).ok()?; let (o, b) = v.split_first_chunk::<8>()?; (u64::from_le_bytes(*o) == ozet(b)).then(|| b.to_vec()) }

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::sinama_baslat;
    fn klasor(ad: &str) -> PathBuf { let k = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sinama/onbellek").join(ad); let _ = fs::remove_dir_all(&k); fs::create_dir_all(&k).unwrap(); k }
    fn r(t: u8) -> Resim { Resim::yeni(16, 16, (0..256u32).flat_map(|i| [t, (i / 2) as u8, 0, 255]).collect()) }
    #[test] fn bellek() {
        let mut b = Bellek::yeni(3 * (1024 + 200));
        for i in 0..3 { b.koy(i, r(i as u8), false) }
        assert!(b.al(&0).is_some()); b.koy(3, r(3), false); // en eski kullanılan 1 gider
        assert!(b.al(&1).is_none()); assert!(b.al(&0).is_some() && b.al(&3).is_some());
        for i in 10..14 { b.koy(i, r(3), true) } assert!(b.al(&10).is_some() && b.al(&3).is_some());
        b.at(|_| true); assert_eq!(b.bayt, 0); assert!(b.al(&0).is_none());
    }
    #[test] fn paket() {
        sinama_baslat();
        let y = klasor("a").join("simge.pak");
        { let p = Paket::yeni(y.clone()); assert!(p.al(1, 1).is_none()); for i in 0..20 { p.koy(i, 5, &r(i as u8)) } p.koy(3, 6, &r(200)); assert!(p.al(3, 5).is_none()); assert_eq!(*p.al(3, 6).unwrap().veri, *r(200).veri); }
        let p = Paket::yeni(y.clone()); // yeniden açılış
        for i in 0..20 { if i != 3 { assert_eq!(*p.al(i, 5).unwrap().veri, *r(i as u8).veri) } } assert_eq!(*p.al(3, 6).unwrap().veri, *r(200).veri); assert!(p.al(4, 9).is_none());
        drop(p);
        // bozulma: baş, orta ve son; yalnız dokunulan kayıtlar gider, gerisi okunur
        let sag = fs::read(&y).unwrap();
        for (i, kes) in [(2, 0), (sag.len() / 2, 0), (sag.len() - 3, 0), (0, 37), (0, sag.len() - 5)] {
            let mut v = sag.clone(); if kes > 0 { v.truncate(sag.len() - kes) } else { v[i] ^= 0x55 }
            fs::write(&y, &v).unwrap();
            let p = Paket::yeni(y.clone()); let n = (0..20).filter(|i| p.al(*i, if *i == 3 { 6 } else { 5 }).is_some()).count();
            assert!(if kes > 1000 { n == 0 } else { n >= 18 }, "{i} {kes}: {n}");
            p.koy(77, 1, &r(7)); drop(p); assert!(Paket::yeni(y.clone()).al(77, 1).is_some());
        }
        fs::write(&y, vec![0xAB; 5000]).unwrap(); let p = Paket::yeni(y.clone()); assert!(p.al(1, 5).is_none()); p.koy(1, 5, &r(1)); assert!(p.al(1, 5).is_some()); drop(p); assert!(fs::metadata(&y).unwrap().len() < 5000);
    }
    #[test] fn paket_tavani() {
        sinama_baslat();
        let y = klasor("b").join("simge.pak");
        let ac = || Paket { tavan: 20_000, ..Paket::yeni(y.clone()) };
        let p = ac(); let mut n = 0u64; while fs::metadata(&y).map_or(0, |m| m.len()) <= 20_000 { p.koy(n, 1, &r(n as u8)); n += 1 } drop(p);
        let p = ac(); p.al(0, 1); assert!(fs::metadata(&y).unwrap().len() <= 12_000);
        assert!(p.al(0, 1).is_none() && p.al(n - 1, 1).is_some(), "en yeniler kalmalı");
        // aynı oturumda tavanın iki katında durur
        for i in 0..2000 { p.koy(10_000 + i, 1, &r(i as u8)) } let boy = fs::metadata(&y).unwrap().len(); assert!((40_000..42_000).contains(&boy), "{boy}"); drop(p);
        assert!(ozetli_yaz(&y, b"abc")); assert_eq!(ozetli_oku(&y).unwrap(), b"abc"); fs::write(&y, b"12345678abc").unwrap(); assert!(ozetli_oku(&y).is_none());
    }
}
