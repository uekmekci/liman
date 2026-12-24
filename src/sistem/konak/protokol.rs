//! Kabuk ile yardımcı süreç arasındaki ikili dil: önce selam, sonra çerçeveler: [uzunluk u32][iş numarası u32][içerik]; sayılar küçük uçlu.
use super::{Cozum, MenuOge, Uygulama};
use crate::cekirdek::Resim;
use std::io::{self, Read};

/// Yardımcı hazır olunca bunu yazar; öncesinde gelen her şey (başka bir kitaplığın yazdıkları) atılır.
pub const SELAM: [u8; 16] = *b"\x01WBD-KONAK-3.0\r\n";
const EN_UZUN: u32 = 64 << 20;

/// Yazılıp okunabilen değer. Okuma eksik ya da bozuk veride None verir, çökmez.
pub trait Veri: Sized { fn yaz(&self, y: &mut Vec<u8>); fn oku(o: &mut &[u8]) -> Option<Self>; }
fn al<'a>(o: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, b) = o.split_at_checked(n)?; *o = b; Some(a) }
macro_rules! sayi { ($($t:ty)*) => { $(impl Veri for $t {
    fn yaz(&self, y: &mut Vec<u8>) { y.extend_from_slice(&self.to_le_bytes()) }
    fn oku(o: &mut &[u8]) -> Option<Self> { Some(<$t>::from_le_bytes(al(o, size_of::<$t>())?.try_into().ok()?)) }
})* } }
sayi!(u8 u32 u64);
impl Veri for bool { fn yaz(&self, y: &mut Vec<u8>) { y.push(*self as u8) } fn oku(o: &mut &[u8]) -> Option<Self> { Some(u8::oku(o)? != 0) } }
impl Veri for String {
    fn yaz(&self, y: &mut Vec<u8>) { (self.len() as u32).yaz(y); y.extend_from_slice(self.as_bytes()) }
    fn oku(o: &mut &[u8]) -> Option<Self> { let n = u32::oku(o)?; String::from_utf8(al(o, n as usize)?.to_vec()).ok() }
}
impl<T: Veri> Veri for Option<T> {
    fn yaz(&self, y: &mut Vec<u8>) { self.is_some().yaz(y); if let Some(v) = self { v.yaz(y) } }
    fn oku(o: &mut &[u8]) -> Option<Self> { Some(if bool::oku(o)? { Some(T::oku(o)?) } else { None }) }
}
thread_local! { static DERINLIK: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
impl<T: Veri> Veri for Vec<T> {
    fn yaz(&self, y: &mut Vec<u8>) { (self.len() as u32).yaz(y); for v in self { v.yaz(y) } }
    fn oku(o: &mut &[u8]) -> Option<Self> {
        // iç içe liste (alt menü) sınırlı: bozuk çerçeve okuyanın yığınını taşırmasın
        struct Cik; impl Drop for Cik { fn drop(&mut self) { DERINLIK.set(DERINLIK.get() - 1) } }
        if DERINLIK.get() >= 16 { return None }
        DERINLIK.set(DERINLIK.get() + 1);
        let _c = Cik;
        let n = u32::oku(o)?; let mut l = Vec::new(); for _ in 0..n { l.push(T::oku(o)?) } Some(l)
    }
}
impl Veri for Resim {
    fn yaz(&self, y: &mut Vec<u8>) { self.en.yaz(y); self.boy.yaz(y); y.extend_from_slice(&self.veri) }
    fn oku(o: &mut &[u8]) -> Option<Self> { let (en, boy) = (u32::oku(o)?, u32::oku(o)?); let v = al(o, (en as usize).checked_mul(boy as usize)?.checked_mul(4)?)?; (en > 0 && boy > 0).then(|| Resim::yeni(en, boy, v.to_vec())) }
}
macro_rules! kayit { ($t:ident { $($a:ident),* }) => { impl Veri for $t {
    fn yaz(&self, y: &mut Vec<u8>) { $(self.$a.yaz(y);)* }
    fn oku(o: &mut &[u8]) -> Option<Self> { $(let $a = Veri::oku(o)?;)* Some($t { $($a),* }) }
} } }
kayit!(Uygulama { ad, yol, exe });
kayit!(Cozum { exe, kimlik, ad });
kayit!(MenuOge { ad, simge, komut, etkin, isaretli, ayrac, alt });
/// Uygulama ve güncellenince değişen izi (hedef dosya ya da paket klasörü): simge önbelleğinin mührü bundan çıkar.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Kurulu { pub u: Uygulama, pub iz: String }
kayit!(Kurulu { u, iz });

macro_rules! ileti { ($(#[$n:meta])* $t:ident { $($no:literal $v:ident($($a:ident: $tip:ty),*)),* $(,)? }) => {
    $(#[$n])* pub enum $t { $($v($($tip),*)),* }
    impl Veri for $t {
        fn yaz(&self, y: &mut Vec<u8>) { match self { $($t::$v($($a),*) => { y.push($no); $($a.yaz(y);)* })* } }
        fn oku(o: &mut &[u8]) -> Option<Self> { Some(match u8::oku(o)? { $($no => { $(let $a = Veri::oku(o)?;)* $t::$v($($a),*) })* _ => return None }) }
    }
} }
ileti!(#[derive(Clone, Debug)] Istek {
    1 Simge(yol: String, piksel: u32), 2 Kucuk(yol: String, piksel: u32), 3 Uygulamalar(), 4 Izle(), 5 Coz(yol: String),
    6 Menu(yollar: Vec<String>, zemin: bool, genis: bool), 7 Calistir(menu: u32, komut: u32), 8 Dinlen(),
});
ileti!(#[derive(Clone, Debug)] Yanit {
    1 Resim(r: Option<Resim>), 2 Uygulamalar(l: Vec<Kurulu>), 3 Cozum(c: Cozum), 4 Menu(l: Vec<MenuOge>),
    // olaylar (iş numarası 0)
    20 UygulamaDegisti(), 21 IliskiDegisti(),
    // iş numarasıyla: yardımcı o işe şimdi başladı (süre buradan sayılır)
    22 Basladi(),
});

/// Tek parça çerçeve (borudan tek yazmayla geçer).
pub fn cerceve(no: u32, v: &impl Veri) -> Vec<u8> {
    let mut y = vec![0; 4];
    no.yaz(&mut y);
    v.yaz(&mut y);
    let n = (y.len() - 4) as u32;
    y[..4].copy_from_slice(&n.to_le_bytes());
    y
}
/// Sıradaki çerçeve. Uzunluğu saçma ya da içeriği bozuksa hata: karşı taraf güvenilmezdir, bağlantı kapatılır.
pub fn cerceve_oku<T: Veri>(o: &mut impl Read) -> io::Result<(u32, T)> {
    let mut b = [0; 4];
    o.read_exact(&mut b)?;
    let n = u32::from_le_bytes(b);
    if n > EN_UZUN { return Err(io::ErrorKind::InvalidData.into()) }
    let mut v = Vec::new();
    o.take(n as u64).read_to_end(&mut v)?;
    let mut d = &v[..];
    let s = (|| { let no = u32::oku(&mut d)?; Some((no, T::oku(&mut d)?)) })();
    s.filter(|_| v.len() == n as usize && d.is_empty()).ok_or_else(|| io::ErrorKind::InvalidData.into())
}
/// Selama kadar olan baytları atar.
pub fn selam_bekle(o: &mut impl Read) -> io::Result<()> {
    let (mut n, mut b) = (0, [0; 1]);
    while n < SELAM.len() { o.read_exact(&mut b)?; n = if b[0] == SELAM[n] { n + 1 } else { (b[0] == SELAM[0]) as usize }; }
    Ok(())
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn gidis_donus<T: Veri + std::fmt::Debug>(v: T) {
        let c = cerceve(7, &v);
        let (no, d) = cerceve_oku::<T>(&mut &c[..]).unwrap();
        assert_eq!(no, 7); assert_eq!(cerceve(7, &d), c); assert_eq!(format!("{d:?}"), format!("{v:?}"));
        // her yerinden kesilmiş ve her baytı bozulmuş çerçeve çökmeden geri çevrilir (ya da başka bir değer olur)
        for i in 0..c.len() { assert!(cerceve_oku::<T>(&mut &c[..i]).is_err()); let mut b = c.clone(); b[i] ^= 0xFF; let _ = cerceve_oku::<T>(&mut &b[..]); }
    }
    #[test] fn cerceveler() {
        let r = Resim::yeni(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        gidis_donus(Istek::Menu(vec![r"C:\Çalışma\ığüş.txt".into(), String::new()], true, false));
        gidis_donus(Yanit::Resim(None)); gidis_donus(Yanit::Resim(Some(r.clone())));
        gidis_donus(Yanit::Uygulamalar(vec![Kurulu { u: Uygulama { ad: "a".into(), yol: "b".into(), exe: "".into() }, iz: "ç".into() }]));
        gidis_donus(Yanit::Menu(vec![MenuOge { ad: "Gönder".into(), simge: Some(r), komut: 9, etkin: true, alt: vec![MenuOge { ayrac: true, ..Default::default() }], ..Default::default() }]));
        gidis_donus(Yanit::UygulamaDegisti()); gidis_donus(Yanit::Basladi());
    }
    /// Yüz bin kat iç içe alt menü: çökmeden geri çevrilir.
    #[test] fn derin_cerceve() {
        let kat = [0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]; // ad "", simge yok, komut 0, üç bayrak, alt: 1 öğe
        let mut v = vec![4u8, 1, 0, 0, 0]; for _ in 0..100_000 { v.extend(kat) }
        let mut c = ((v.len() + 4) as u32).to_le_bytes().to_vec(); c.extend(7u32.to_le_bytes()); c.extend(v);
        assert!(cerceve_oku::<Yanit>(&mut &c[..]).is_err());
        gidis_donus(Yanit::Menu(vec![MenuOge { alt: vec![MenuOge { alt: vec![MenuOge { alt: vec![MenuOge::default()], ..Default::default() }], ..Default::default() }], ..Default::default() }]));
    }
    #[test] fn selam() {
        let mut v = b"running 1 test\n\x01\x01WBD-KO".to_vec(); v.extend(SELAM); v.push(42);
        let mut o = &v[..]; selam_bekle(&mut o).unwrap(); assert_eq!(o, [42]);
        assert!(selam_bekle(&mut &b"yok"[..]).is_err());
    }
}
