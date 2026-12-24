//! Geri al / yinele: her iş gerçekten yaptığını kaydeder (önce / sonra karşılaştırmasıyla tahmin edilmez).
//! Dünya bu arada değiştiyse dokunmaz, nedenini söyler. Başarısız adım yığından düşer: aynı hataya takılıp kalınmaz.
use super::{kopya, kutu::{self, Kutuda}, ortak::*, *};
use std::sync::Mutex;
use windows::Win32::Storage::FileSystem::{FILE_FLAGS_AND_ATTRIBUTES, SetFileAttributesW};

const EN_COK: usize = 100;
/// Oluşan öğe: kaynağı (kopyaysa), yeri, oluştuğu andaki parmak izi, kutudaysa yeri.
#[derive(Clone, Debug)]
pub struct Olusan { kaynak: String, k: Kutuda, iz: Option<Iz> }
#[derive(Clone, Debug)]
pub enum Adim { /** kutuya atılanlar */ Sil(Vec<Kutuda>), /** kopya, yeni klasör, zip… */ Yeni(Vec<Olusan>), /** (eski, yeni); birleşince silinen boş klasörler */ Tasi(Vec<(String, String)>, Vec<(String, u32)>), Ad(Vec<(String, String)>) }
#[derive(Clone, Debug)]
struct Kayit { ad: String, adim: Adim }
#[derive(Default)]
struct Yigin { geri: Vec<Kayit>, ileri: Vec<Kayit> }
static YIGIN: Mutex<Yigin> = Mutex::new(Yigin { geri: Vec::new(), ileri: Vec::new() });

pub fn izle(l: &[(String, String)]) -> Vec<Olusan> { l.iter().map(|(k, h)| Olusan { kaynak: k.clone(), k: Kutuda { yol: h.clone(), yer: None }, iz: iz(h, u64::MAX, &Iptal::default()).ok() }).collect() }
/// Yeni iş: yinelenecekler düşer, en eski adım 100'den sonra unutulur.
pub fn ekle(ad: String, adim: Adim) { let mut y = kilit(&YIGIN); y.ileri.clear(); y.geri.push(Kayit { ad, adim }); if y.geri.len() > EN_COK { y.geri.remove(0); } }
pub fn geri_adi() -> Option<String> { kilit(&YIGIN).geri.last().map(|k| k.ad.clone()) }
pub fn yinele_adi() -> Option<String> { kilit(&YIGIN).ileri.last().map(|k| k.ad.clone()) }

/// Kutuyla ilgili adımın bugünkü yolları.
fn yollari(a: &Adim) -> Vec<String> { match a { Adim::Sil(l) => l.iter().map(|k| k.yol.clone()).collect(), Adim::Yeni(l) => l.iter().map(|o| o.k.yol.clone()).collect(), _ => vec![] } }
pub fn uygula(i: &Is, geri: bool) -> Sonuc {
    // üst üste basılan Ctrl+Z'ler sırayla: ikisi aynı anda yürüse sonraki adım öncekinin bitmemiş işine dokunurdu
    let Some(_sira) = Sira::al(i, vec!["geri al".into()]) else { return olmadi("Durduruldu") };
    let k = { let mut y = kilit(&YIGIN); if geri { y.geri.pop() } else { y.ileri.pop() } };
    let Some(mut k) = k else { return olmadi(if geri { "Geri alınacak işlem yok" } else { "Yinelenecek işlem yok" }) };
    i.yaz(if geri { "Geri alınıyor" } else { "Yineleniyor" }, -1.0, k.ad.clone());
    let once = yollari(&k.adim);
    let r = if geri { geri_adim(i, &mut k.adim) } else { ileri_adim(i, &mut k.adim) };
    match r {
        Ok(yeni) => { let ek = once.iter().zip(yollari(&k.adim)).find(|(a, b)| *a != b).map_or(String::new(), |(a, b)| format!(". “{}” adı dolu olduğundan “{}” adını aldı", son_ad(a), son_ad(&b))); let s = oldu(format!("{}: {}{ek}", if geri { "Geri alındı" } else { "Yinelendi" }, k.ad), yeni); let mut y = kilit(&YIGIN); if geri { y.ileri.push(k) } else { y.geri.push(k) } s }
        Err(e) => {
            // durdurulan adım yerinde kalır, kalanı yeniden denenebilir; yarım kalan yeniden silmenin kutuya gidenleri geri alınabilir
            if let Adim::Tasi(l, _) = &mut k.adim { l.retain(|(e, y)| var(if geri { y } else { e })) }
            let mut y = kilit(&YIGIN);
            match &k.adim { Adim::Sil(l) => if !geri && !l.is_empty() && l.iter().all(|k| k.yer.as_ref().is_some_and(|y| var(y))) { y.geri.push(k) }, _ if i.dur() => if geri { y.geri.push(k) } else { y.ileri.push(k) }, _ => {} }
            drop(y);
            olmadi(format!("{}: {e}", if geri { "Geri alınamadı" } else { "Yinelenemedi" }))
        }
    }
}
type Sonucu = std::result::Result<Vec<String>, String>;
fn geri_adim(i: &Is, a: &mut Adim) -> Sonucu {
    match a {
        Adim::Sil(l) => koy(l),
        Adim::Yeni(l) => at(i, l).map(|_| vec![]),
        Adim::Tasi(l, b) => {
            let r = tasi(i, &l.iter().map(|(e, y)| (y.clone(), e.clone())).collect::<Vec<_>>())?;
            for (y, a) in b.iter().rev() { if std::fs::create_dir_all(uzun(y)).is_ok() { unsafe { let _ = SetFileAttributesW(&w(y), FILE_FLAGS_AND_ATTRIBUTES(*a & 0x27)); } } }
            Ok(r)
        }
        Adim::Ad(l) => ad(&l.iter().rev().map(|(e, y)| (y.clone(), e.clone())).collect::<Vec<_>>()),
    }
}
fn ileri_adim(i: &Is, a: &mut Adim) -> Sonucu {
    match a {
        Adim::Sil(l) => { let y: Vec<String> = l.iter().map(|k| k.yol.clone()).collect(); if let Some(y) = y.iter().find(|y| !var(y)) { return Err(format!("bulunamadı: {}", son_ad(y))) } if let Some((e, _)) = kutu::engel(i, &y) { return Err(e) } let (a, h) = kutu::at(i, &y); *l = a; h.into_iter().next().map_or(Ok(vec![]), Err) }
        Adim::Yeni(l) => { let mut k: Vec<Kutuda> = l.iter().map(|o| o.k.clone()).collect(); let r = koy(&mut k); for (o, k) in l.iter_mut().zip(k) { o.k = k } r }
        Adim::Tasi(l, b) => { let r = tasi(i, l)?; for (y, _) in b { let _ = kopya::bosu_sil(y); } Ok(r) }
        Adim::Ad(l) => ad(l),
    }
}
/// Kutudakileri yerine koyar. Adını bu arada başkası aldıysa ikisi de durur: dönen öğe ` (2)` ekli ad alır.
fn koy(l: &mut [Kutuda]) -> Sonucu {
    for k in l.iter_mut().filter(|k| var(&k.yol)) {
        let Some(r) = k.yer.clone().filter(|r| var(r)).or_else(|| kutu::bul(&k.yol)) else { continue };
        let u = ust_klasor(&k.yol).to_string();
        k.yol = birlestir(&u, &bos_ad(son_ad(&k.yol), klasor_mu(&r), |a| var(&birlestir(&u, a))));
        k.yer = Some(r);
    }
    match kutu::geri_koy(l).into_iter().next() { Some(h) => Err(h), None => Ok(l.iter().map(|k| k.yol.clone()).collect()) }
}
fn ad(l: &[(String, String)]) -> Sonucu { kopya::adlandir(l).map(|_| l.iter().map(|x| x.1.clone()).collect()).map_err(|e| e.1) }
/// Önce bütün çiftler denetlenir: biri bile olmuyorsa hiçbiri taşınmaz.
fn tasi(i: &Is, l: &[(String, String)]) -> Sonucu {
    // yarıda kalan klasör taşımasında kaynak klasör de yerinde durur: iki gerçek klasör birleşir (aynı adlı dosyalar sorulur), başka her dolu ad reddedilir
    let klasor = |p: &str| bilgi(p).is_ok_and(|k| k.oge.klasor && !k.baglanti);
    for (e, y) in l { if !var(e) { return Err(format!("bulunamadı: {e}")) } if var(y) && !(klasor(e) && klasor(y)) { return Err(format!("zaten var: {y}")) } let _ = std::fs::create_dir_all(uzun(ust_klasor(y))); }
    let o = kopya::kos(i, l.to_vec(), true);
    if o.vazgecti { return Err("durduruldu".into()) }
    match o.hatalar.into_iter().next() { Some(h) => Err(h), None => { for u in l.iter().flat_map(|(e, y)| [ust_klasor(e), ust_klasor(y)]).collect::<std::collections::HashSet<_>>() { duyur(u) } Ok(l.iter().map(|x| x.1.clone()).collect()) } }
}
/// Bizim oluşturduklarımızı kutuya atar; ancak oluştuğu günkü gibi duruyorsa. Kutusuz sürücüde yalnız özgünü duran kopya silinir.
fn at(i: &Is, l: &mut [Olusan]) -> Sonucu {
    let var: Vec<usize> = (0..l.len()).filter(|n| ortak::var(&l[*n].k.yol)).collect();
    let Some(ilk) = l.first().map(|o| o.k.yol.clone()) else { return Ok(vec![]) };
    if var.is_empty() { return Err(format!("bulunamadı: {}", son_ad(&ilk))) }
    let ayni_mi = |y: &str, b: &Option<Iz>| b.is_some() && iz(y, u64::MAX, &i.iptal).ok() == *b;
    for n in &var { let o = &l[*n]; if !ayni_mi(&o.k.yol, &o.iz) { return Err(if i.dur() { "durduruldu".into() } else { format!("“{}” sonradan değişmiş, yerinde bırakıldı", son_ad(&o.k.yol)) }) } }
    let yollar: Vec<String> = var.iter().map(|n| l[*n].k.yol.clone()).collect();
    let hata = if kutu::var_mi(&ilk) {
        if let Some((e, _)) = kutu::engel(i, &yollar) { return Err(e) }
        let (a, h) = kutu::at(i, &yollar);
        let mut a: std::collections::HashMap<String, Kutuda> = a.into_iter().map(|k| (k.yol.clone(), k)).collect();
        for o in l.iter_mut() { if let Some(k) = a.remove(&o.k.yol) { o.k = k } }
        h
    } else {
        for n in &var { let o = &l[*n]; if o.iz.is_some_and(|z| z.boyut > 0 || z.adet > 1) && !ayni_mi(&o.kaynak, &o.iz) { return Err(format!("“{}” bu sürücüde ancak kalıcı silinebilir ve özgünü yerinde değil", son_ad(&o.k.yol))) } }
        kopya::kalici_sil(i, &yollar).1
    };
    for u in yollar.iter().map(|y| ust_klasor(y)).collect::<std::collections::HashSet<_>>() { duyur(u) }
    hata.into_iter().next().map_or(Ok(vec![]), Err)
}
#[cfg(test)] pub fn bosalt() { *kilit(&YIGIN) = Yigin::default() }
#[cfg(test)] pub fn kutudakiler() -> Vec<Kutuda> { let y = kilit(&YIGIN); y.ileri.iter().chain(&y.geri).flat_map(|k| match &k.adim { Adim::Sil(l) => l.clone(), Adim::Yeni(l) => l.iter().map(|o| o.k.clone()).collect(), _ => vec![] }).filter(|k| k.yer.as_ref().is_some_and(|y| var(y))).collect() }
