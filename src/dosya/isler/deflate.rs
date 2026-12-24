//! DEFLATE (RFC 1951) ve CRC-32. Neden kendimiz: Windows'un sunduğu `Compression API` yalnız MSZIP kabı üretir (32 KB'lık kapalı bloklar, zip'e
//! konamaz), kabuğun zip klasörü ilerleme ve iptal vermez, `tar.exe` Türkçe adları bozar. Sıkıştırma parçalıdır: her parça öncekinin son 32 KB'ını
//! sözlük alır ve bayt sınırında biter, böylece parçalar ayrı iş parçacıklarında sıkışıp uç uca eklenir.
use std::io::{Error, ErrorKind, Read, Result};

pub const PENCERE: usize = 32768;
const UZUNLUK: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const SIRA: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
/// Uzaklık kodunun (tabanı, ek biti). 30 ve 31 yalnız Deflate64'te.
fn uzaklik(k: usize) -> (u32, u8) { if k < 4 { (k as u32 + 1, 0) } else { let e = k / 2 - 1; (((2 + (k as u32 & 1)) << e) + 1, e as u8) } }
fn uzaklik_kodu(d: u32) -> usize { let d = d - 1; if d < 4 { d as usize } else { let e = 30 - d.leading_zeros(); (e as usize + 1) * 2 + (d >> e & 1) as usize } }
fn uzunluk_kodu(u: usize) -> usize { UZUNLUK.partition_point(|x| x.0 as usize <= u) - 1 }

// ---------- CRC-32
const CRC: [[u32; 256]; 8] = {
    let (mut t, mut i) = ([[0u32; 256]; 8], 0);
    while i < 256 { let (mut c, mut j) = (i as u32, 0); while j < 8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; j += 1 } t[0][i] = c; i += 1 }
    let mut k = 1;
    while k < 8 { let mut i = 0; while i < 256 { let p = t[k - 1][i]; t[k][i] = t[0][(p & 255) as usize] ^ (p >> 8); i += 1 } k += 1 }
    t
};
/// `c`: önceki parçanın sonucu (ilk parçada 0).
pub fn crc32(c: u32, v: &[u8]) -> u32 {
    let mut c = !c;
    let mut p = v.chunks_exact(8);
    for b in &mut p { let a = c ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]); c = CRC[7][(a & 255) as usize] ^ CRC[6][(a >> 8 & 255) as usize] ^ CRC[5][(a >> 16 & 255) as usize] ^ CRC[4][(a >> 24) as usize] ^ CRC[3][b[4] as usize] ^ CRC[2][b[5] as usize] ^ CRC[1][b[6] as usize] ^ CRC[0][b[7] as usize] }
    for b in p.remainder() { c = CRC[0][((c ^ *b as u32) & 255) as usize] ^ (c >> 8) }
    !c
}

// ---------- sıkıştırma
struct Yazan<'a> { v: &'a mut Vec<u8>, b: u64, n: u32 }
impl Yazan<'_> {
    fn yaz(&mut self, d: u32, n: u32) { self.b |= (d as u64) << self.n; self.n += n; while self.n >= 8 { self.v.push(self.b as u8); self.b >>= 8; self.n -= 8 } }
    fn hizala(&mut self) { if self.n > 0 { self.v.push(self.b as u8); self.b = 0; self.n = 0 } }
}
/// Sıklıklardan en çok `sinir` bitlik önek kodu uzunlukları.
fn uzunluklar(sik: &[u32], sinir: usize) -> Vec<u8> {
    let mut u = vec![0u8; sik.len()];
    let mut l: Vec<(u32, usize)> = sik.iter().copied().enumerate().filter(|x| x.1 > 0).map(|(i, f)| (f, i)).collect();
    l.sort_unstable();
    if l.len() < 2 { for (_, i) in l { u[i] = 1 } return u }
    // iki kuyruklu Huffman: yapraklar sıralı, düğümler oluş sırasıyla zaten sıralı
    let n = l.len();
    let (mut agir, mut ust): (Vec<u64>, Vec<usize>) = (l.iter().map(|x| x.0 as u64).collect(), vec![0; 2 * n - 1]);
    let (mut y, mut d) = (0, n);
    for yeni in n..2 * n - 1 { let mut sec = || if y < n && (d >= yeni || agir[y] <= agir[d]) { y += 1; y - 1 } else { d += 1; d - 1 }; let (a, b) = (sec(), sec()); agir.push(agir[a] + agir[b]); ust[a] = yeni; ust[b] = yeni }
    let mut derin = vec![0usize; 2 * n - 1];
    for i in (0..2 * n - 2).rev() { derin[i] = derin[ust[i]] + 1 }
    let mut say = vec![0i64; sinir + 1];
    for i in 0..n { say[derin[i].min(sinir)] += 1 }
    // sınırı aşanlar kesildi: Kraft toplamı 1'e inene kadar kısa kodlardan birini uzat
    let mut top: i64 = (1..=sinir).map(|i| say[i] << (sinir - i)).sum();
    while top > 1 << sinir { say[sinir] -= 1; let i = (1..sinir).rev().find(|i| say[*i] > 0).unwrap(); say[i] -= 1; say[i + 1] += 2; top -= 1 }
    let mut k = 0;
    for b in (1..=sinir).rev() { for _ in 0..say[b] { u[l[k].1] = b as u8; k += 1 } }
    u
}
/// Uzunluklardan (bit sırası ters çevrilmiş) kodlar.
fn kodlar(u: &[u8]) -> Vec<u16> {
    let mut say = [0u16; 16];
    for x in u { say[*x as usize] += 1 }
    say[0] = 0;
    let (mut ilk, mut k) = ([0u16; 16], 0u16);
    for i in 1..16 { k = (k + say[i - 1]) << 1; ilk[i] = k }
    u.iter().map(|x| if *x == 0 { 0 } else { let k = ilk[*x as usize]; ilk[*x as usize] += 1; k.reverse_bits() >> (16 - *x) }).collect()
}
fn sabit() -> (Vec<u8>, Vec<u8>) { ((0..288).map(|i| match i { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect(), vec![5; 30]) }
const ESLESME: u32 = 1 << 31;
/// Bir bloğu en kısa biçimde yazar: ham, sabit ya da kendi kodlarıyla.
fn blok(y: &mut Yazan, l: &[u32], ham: &[u8], son: bool) {
    let (mut fu, mut fd) = ([0u32; 286], [0u32; 30]);
    fu[256] = 1;
    let mut ek = 0u64;
    for s in l { if s & ESLESME == 0 { fu[*s as usize] += 1 } else { let (u, d) = (uzunluk_kodu((s >> 15 & 255) as usize + 3), uzaklik_kodu((s & 32767) + 1)); fu[257 + u] += 1; fd[d] += 1; ek += (UZUNLUK[u].1 + uzaklik(d).1) as u64 } }
    let (mut uu, mut ud) = (uzunluklar(&fu, 15), uzunluklar(&fd, 15));
    if fd.iter().all(|x| *x == 0) { ud[0] = 1 }
    let tut = |a: &[u8], f: &[u32]| a.iter().zip(f).map(|(a, b)| *a as u64 * *b as u64).sum::<u64>();
    // kod uzunlukları: 16 öncekini 3-6, 17 sıfırı 3-10, 18 sıfırı 11-138 kez yineler
    let (nu, nd) = (uu.iter().rposition(|x| *x > 0).unwrap() + 1, ud.iter().rposition(|x| *x > 0).unwrap() + 1);
    let hep: Vec<u8> = uu[..nu.max(257)].iter().chain(&ud[..nd]).copied().collect();
    let (mut dizi, mut i) = (Vec::<(u8, u8, u8)>::new(), 0);
    while i < hep.len() {
        let n = hep[i..].iter().take_while(|x| **x == hep[i]).count();
        if hep[i] == 0 && n >= 3 { let n = n.min(138); dizi.push(if n < 11 { (17, n as u8 - 3, 3) } else { (18, n as u8 - 11, 7) }); i += n }
        else if hep[i] != 0 && n >= 4 { dizi.push((hep[i], 0, 0)); let n = (n - 1).min(6); dizi.push((16, n as u8 - 3, 2)); i += n + 1 }
        else { dizi.push((hep[i], 0, 0)); i += 1 }
    }
    let mut fk = [0u32; 19];
    for d in &dizi { fk[d.0 as usize] += 1 }
    let uk = uzunluklar(&fk, 7);
    let nk = SIRA.iter().rposition(|s| uk[*s] > 0).unwrap().max(3) + 1;
    let kendi = 14 + nk as u64 * 3 + dizi.iter().map(|d| (uk[d.0 as usize] + d.2) as u64).sum::<u64>() + tut(&uu, &fu) + tut(&ud, &fd) + ek;
    let (su, sd) = sabit();
    let duz = tut(&su, &fu) + tut(&sd, &fd) + ek;
    if (ham.len() as u64 + 5 * (ham.len() as u64 / 65535 + 1)) * 8 <= kendi.min(duz) {
        let n = ham.chunks(65535).count().max(1);
        for i in 0..n { let p = &ham[i * 65535..ham.len().min((i + 1) * 65535)]; y.yaz((son && i + 1 == n) as u32, 3); y.hizala(); y.v.extend((p.len() as u16).to_le_bytes()); y.v.extend((!(p.len() as u16)).to_le_bytes()); y.v.extend(p) }
        return
    }
    if duz <= kendi { y.yaz(son as u32 | 2, 3); (uu, ud) = (su, sd) } else {
        y.yaz(son as u32 | 4, 3);
        y.yaz(nu.max(257) as u32 - 257, 5); y.yaz(nd as u32 - 1, 5); y.yaz(nk as u32 - 4, 4);
        for s in &SIRA[..nk] { y.yaz(uk[*s] as u32, 3) }
        let kk = kodlar(&uk);
        for d in &dizi { y.yaz(kk[d.0 as usize] as u32, uk[d.0 as usize] as u32); y.yaz(d.1 as u32, d.2 as u32) }
    }
    let (ku, kd) = (kodlar(&uu), kodlar(&ud));
    for s in l {
        if s & ESLESME == 0 { y.yaz(ku[*s as usize] as u32, uu[*s as usize] as u32); continue }
        let (u, d) = ((s >> 15 & 255) + 3, (s & 32767) + 1);
        let (a, b) = (uzunluk_kodu(u as usize), uzaklik_kodu(d));
        y.yaz(ku[257 + a] as u32, uu[257 + a] as u32); y.yaz(u - UZUNLUK[a].0 as u32, UZUNLUK[a].1 as u32);
        y.yaz(kd[b] as u32, ud[b] as u32); y.yaz(d - uzaklik(b).0, uzaklik(b).1 as u32);
    }
    y.yaz(ku[256] as u32, uu[256] as u32);
}
/// Üç baytlık özetin zincirine `i`yi ekler; önceki aday (yer + 1, yoksa 0).
fn kaydet(v: &[u8], ilk: &mut [u32], once: &mut [u32], i: usize) -> u32 { if i + 2 >= v.len() { return 0 } let o = (u32::from_le_bytes([v[i], v[i + 1], v[i + 2], 0]).wrapping_mul(0x9E37_79B1) >> 17) as usize; let e = ilk[o]; once[i] = e; ilk[o] = i as u32 + 1; e }
/// `v[bas..]` sıkışır, `v[..bas]` (en çok 32 KB) sözlüktür. `son` değilse çıktı bayt sınırında, sürdürülebilir biter.
pub fn sikistir(v: &[u8], bas: usize, son: bool) -> Vec<u8> {
    const ZINCIR: usize = 48; // bakılan en çok aday: hız ile oran arasında orta yol
    const IYI: usize = 64; // bu uzunlukta eşleşme varsa daha iyisi aranmaz
    let mut c = Vec::with_capacity((v.len() - bas) / 2 + 64);
    let mut y = Yazan { v: &mut c, b: 0, n: 0 };
    let (mut ilk, mut once) = (vec![0u32; 1 << 15], vec![0u32; v.len()]);
    for i in 0..bas { kaydet(v, &mut ilk, &mut once, i); }
    let (mut l, mut blok_bas, mut i) = (Vec::with_capacity(1 << 16), bas, bas);
    let mut bekleyen: Option<(usize, usize)> = None; // (uzunluk, uzaklık): bir önceki yerin eşleşmesi
    let ara = |once: &[u32], mut a: u32, i: usize, en_az: usize| {
        let (mut en, mut uz) = (en_az, 0);
        let sinir = (v.len() - i).min(258);
        if en >= sinir { return (0, 0) }
        for _ in 0..ZINCIR {
            if a == 0 { break }
            let p = a as usize - 1;
            if i - p > PENCERE { break }
            if v[p + en] == v[i + en] && v[p] == v[i] { let n = v[p..].iter().zip(&v[i..i + sinir]).take_while(|(x, y)| x == y).count(); if n > en { en = n; uz = i - p; if n >= IYI || n == sinir { break } } }
            a = once[p];
        }
        if uz == 0 || (en == 3 && uz > 4096) { (0, 0) } else { (en, uz) }
    };
    while i < v.len() {
        let e = kaydet(v, &mut ilk, &mut once, i);
        let b = bekleyen.take();
        let (n, d) = if b.is_some_and(|b| b.0 >= IYI) { (0, 0) } else { ara(&once, e, i, b.map_or(2, |b| b.0)) };
        match b {
            Some((bn, bd)) if n == 0 => { // önceki yer daha iyiydi: onu yaz, kapladığı yerleri kaydet
                l.push(ESLESME | (bn as u32 - 3) << 15 | (bd as u32 - 1));
                let bit = i - 1 + bn;
                i += 1;
                while i < bit { kaydet(v, &mut ilk, &mut once, i); i += 1 }
            }
            _ => { if b.is_some() { l.push(v[i - 1] as u32) } if n > 0 { bekleyen = Some((n, d)) } else { l.push(v[i] as u32) } i += 1 }
        }
        if l.len() >= 48 << 10 && bekleyen.is_none() { blok(&mut y, &l, &v[blok_bas..i], son && i == v.len()); l.clear(); blok_bas = i; if i == v.len() && son { y.hizala(); return c } }
    }
    if let Some((n, d)) = bekleyen { l.push(ESLESME | (n as u32 - 3) << 15 | (d as u32 - 1)) }
    if son || !l.is_empty() { blok(&mut y, &l, &v[blok_bas..], son) }
    if !son { y.yaz(0, 3); y.hizala(); y.v.extend([0, 0, 0xFF, 0xFF]) }
    y.hizala();
    c
}

// ---------- açma
fn bozuk<T>() -> Result<T> { Err(Error::new(ErrorKind::InvalidData, "sıkıştırılmış veri bozuk")) }
const HIZLI: u32 = 10;
/// Kod çözme tablosu: 10 bite kadar tek bakış, uzunlar kanonik sırayla.
struct Tablo { hizli: Vec<u16>, say: [u16; 16], sirali: Vec<u16> }
impl Tablo {
    fn yeni(u: &[u8]) -> Result<Tablo> {
        let mut say = [0u16; 16];
        for x in u { say[*x as usize] += 1 }
        say[0] = 0;
        let mut kalan = 1i32;
        for s in &say[1..] { kalan = (kalan << 1) - *s as i32; if kalan < 0 { return bozuk() } }
        let mut yer = [0u16; 16];
        for i in 1..15 { yer[i + 1] = yer[i] + say[i] }
        let mut sirali = vec![0; u.len()];
        for (i, x) in u.iter().enumerate().filter(|x| *x.1 > 0) { sirali[yer[*x as usize] as usize] = i as u16; yer[*x as usize] += 1 }
        let mut hizli = vec![0; 1 << HIZLI];
        for (i, (k, x)) in kodlar(u).into_iter().zip(u).enumerate() { if *x > 0 && *x as u32 <= HIZLI { let mut j = k as usize; while j < 1 << HIZLI { hizli[j] = (i as u16) << 4 | *x as u16; j += 1 << x } } }
        Ok(Tablo { hizli, say, sirali })
    }
}
struct Okuyan<R> { r: R, t: Vec<u8>, i: usize, n: usize, b: u64, bn: u32 }
impl<R: Read> Okuyan<R> {
    fn doldur(&mut self) -> Result<()> {
        while self.bn <= 56 {
            if self.i == self.n { self.n = self.r.read(&mut self.t)?; self.i = 0; if self.n == 0 { return Ok(()) } }
            self.b |= (self.t[self.i] as u64) << self.bn; self.i += 1; self.bn += 8;
        }
        Ok(())
    }
    fn al(&mut self, n: u32) -> Result<u32> { if self.bn < n { self.doldur()?; if self.bn < n { return bozuk() } } let d = (self.b & ((1 << n) - 1)) as u32; self.b >>= n; self.bn -= n; Ok(d) }
    fn simge(&mut self, t: &Tablo) -> Result<usize> {
        if self.bn < 15 { self.doldur()? }
        let h = t.hizli[(self.b & ((1 << HIZLI) - 1)) as usize];
        if h != 0 { let n = h as u32 & 15; if n > self.bn { return bozuk() } self.b >>= n; self.bn -= n; return Ok((h >> 4) as usize) }
        let (mut kod, mut ilk, mut yer) = (0i32, 0i32, 0i32);
        for n in 1..16 { if n as u32 > self.bn { return bozuk() } kod |= (self.b >> (n - 1) & 1) as i32; let s = t.say[n] as i32; if kod - s < ilk { self.b >>= n; self.bn -= n as u32; return Ok(t.sirali[(yer + kod - ilk) as usize] as usize) } yer += s; ilk = (ilk + s) << 1; kod <<= 1 }
        bozuk()
    }
}
/// Akışı açar, parçaları `f`ye verir; dönen: açılan bayt. `d64`: Deflate64 (Windows Gezgini 2 GB'tan büyük dosyada kullanır).
pub fn ac(r: impl Read, d64: bool, f: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<u64> {
    let pencere = if d64 { 65536 } else { PENCERE };
    let mut g = Okuyan { r, t: vec![0; 65536], i: 0, n: 0, b: 0, bn: 0 };
    let mut c: Vec<u8> = Vec::with_capacity(pencere * 4 + 70000);
    let (mut verilen, mut toplam) = (0usize, 0u64);
    loop {
        let son = g.al(1)? == 1;
        let tablolar = match g.al(2)? {
            0 => {
                let at = g.bn % 8; g.al(at)?;
                let (n, t) = (g.al(16)?, g.al(16)?);
                if n != !t & 0xFFFF { return bozuk() }
                for _ in 0..n { let b = g.al(8)? as u8; c.push(b) }
                None
            }
            1 => { let (a, b) = sabit(); Some((Tablo::yeni(&a)?, Tablo::yeni(&b)?)) }
            2 => {
                let (nu, nd, nk) = (g.al(5)? as usize + 257, g.al(5)? as usize + 1, g.al(4)? as usize + 4);
                let mut uk = [0u8; 19];
                for s in &SIRA[..nk] { uk[*s] = g.al(3)? as u8 }
                let tk = Tablo::yeni(&uk)?;
                let mut u: Vec<u8> = Vec::with_capacity(320);
                while u.len() < nu + nd {
                    let (d, n) = match g.simge(&tk)? { 16 => (*u.last().ok_or(ErrorKind::InvalidData)?, 3 + g.al(2)?), 17 => (0, 3 + g.al(3)?), 18 => (0, 11 + g.al(7)?), k => (k as u8, 1) };
                    u.extend(std::iter::repeat_n(d, n as usize));
                }
                if u.len() > nu + nd || u[256] == 0 { return bozuk() }
                Some((Tablo::yeni(&u[..nu])?, Tablo::yeni(&u[nu..])?))
            }
            _ => return bozuk(),
        };
        let mut bosalt = |c: &mut Vec<u8>, hepsi: bool| -> Result<()> {
            if !hepsi && c.len() < pencere * 4 { return Ok(()) }
            f(&c[verilen..])?; toplam += (c.len() - verilen) as u64;
            if c.len() > pencere { c.drain(..c.len() - pencere); }
            verilen = c.len();
            Ok(())
        };
        if let Some((tu, td)) = tablolar { loop {
            let s = g.simge(&tu)?;
            if s < 256 { c.push(s as u8) } else if s == 256 { break } else {
                let (taban, e) = match s - 257 { 28 if d64 => (3, 16), k if k < 29 => UZUNLUK[k], _ => return bozuk() };
                let n = taban as usize + g.al(e as u32)? as usize;
                let k = g.simge(&td)?;
                if k >= if d64 { 32 } else { 30 } { return bozuk() }
                let (taban, e) = uzaklik(k);
                let d = taban as usize + g.al(e as u32)? as usize;
                if d > c.len() { return bozuk() }
                let p = c.len() - d;
                if d >= n { c.extend_from_within(p..p + n) } else { for j in 0..n { c.push(c[p + j]) } }
            }
            bosalt(&mut c, false)?;
        } }
        bosalt(&mut c, son)?;
        if son { return Ok(toplam) }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn acik(v: &[u8]) -> Result<Vec<u8>> { let mut c = Vec::new(); let n = ac(v, false, &mut |p| { c.extend(p); Ok(()) })?; assert_eq!(n as usize, c.len()); Ok(c) }
    fn onalti(s: &str) -> Vec<u8> { (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect() }
    /// Yinelenebilir sözde rastgele sayı.
    pub fn zar(t: &mut u64) -> u32 { *t ^= *t << 13; *t ^= *t >> 7; *t ^= *t << 17; (*t >> 16) as u32 }
    #[test] fn crc() { assert_eq!(crc32(0, b"123456789"), 0xCBF4_3926); assert_eq!(crc32(crc32(0, b"12345"), b"6789"), 0xCBF4_3926); assert_eq!(crc32(0, b""), 0); assert_eq!(crc32(0, b"The quick brown fox jumps over the lazy dog"), 0x414F_A339) }
    #[test] fn bilinen_akislar() {
        // ham ve boş blok; zlib'in ürettiği sabit kodlu ve kendi kodlu (dinamik) akış
        assert_eq!(acik(&[1, 1, 0, 0xFE, 0xFF, b'a']).unwrap(), b"a"); assert_eq!(acik(&onalti("0300")).unwrap(), b""); assert_eq!(acik(&onalti("cb4d2dca484c4a54c885d000")).unwrap(), b"merhaba merhaba");
        let elma: String = (0..40).map(|i| format!("{} elma, ", i * i)).collect();
        let v = acik(&onalti("4590bb11043108435b710117180cd82ee782cb6efb4f37b19e23188dd087de7effe7fb6976669cb985d7593ccf32848438a5a32515eb5d9b8345a089fa461e7d4fb025def0c09da47844802df1d2759b537a8547814d7893db85dec663d7ed4618eb243423b6dd2ee614b4715bc77d45f29f17")).unwrap();
        assert_eq!(v, elma.as_bytes()); assert_eq!(crc32(0, &v), 1_869_394_669);
        for k in ["", "05", "ff", "0100", "010100feff", "4b", "edc1010000"] { assert!(acik(&onalti(k)).is_err(), "{k}") }
    }
    #[test] fn gidis_donus() {
        let mut t = 0x1234_5678_9ABC_DEFu64;
        let metin: Vec<u8> = (0..60_000).flat_map(|i| format!("satır {} değer {}\r\n", i % 977, i * 7 % 131).into_bytes()).collect();
        let rast: Vec<u8> = (0..300_000).map(|_| zar(&mut t) as u8).collect();
        let egri: Vec<u8> = (0..400_000).map(|_| (zar(&mut t) as u8).leading_zeros() as u8 * 3).collect();
        for v in [vec![], b"a".to_vec(), b"aaa".to_vec(), vec![0; 1_000_000], metin.clone(), rast.clone(), egri, (0..=255).collect(), [metin.clone(), rast, metin.clone()].concat()] {
            let c = sikistir(&v, 0, true); assert_eq!(acik(&c).unwrap(), v, "{}", v.len()); assert!(c.len() <= v.len() + v.len() / 1000 + 16);
            // parçalı: her parça öncekinin son 32 KB'ını sözlük alır
            let mut p = Vec::new(); let b = 100_003; let n = v.len().div_ceil(b).max(1);
            for i in 0..n { let (s, e) = (i * b, v.len().min((i + 1) * b)); let d = s.saturating_sub(PENCERE); p.extend(sikistir(&v[d..e], s - d, i + 1 == n)) }
            assert_eq!(acik(&p).unwrap(), v);
        }
        let c = sikistir(&metin, 0, true); assert!(c.len() * 5 < metin.len(), "{} / {}", c.len(), metin.len());
        // bozuk veri: çökmez, sonsuz dönmez
        for _ in 0..400 { let mut b = c[..20_000].to_vec(); let i = zar(&mut t) as usize % b.len(); b[i] ^= 1 << (zar(&mut t) % 8); let _ = acik(&b); }
        for _ in 0..2000 { let b: Vec<u8> = (0..60).map(|_| zar(&mut t) as u8).collect(); let _ = acik(&b); }
    }
    #[test] fn onek_kodu() { let mut f = vec![1u32; 286]; let (mut a, mut b) = (1u32, 1u32); for x in f.iter_mut().take(40) { *x = a; (a, b) = (b, a.saturating_add(b)) } for s in [9, 15] { let u = uzunluklar(&f, s); assert!(u.iter().all(|x| *x as usize <= s && *x > 0)); assert!((u.iter().map(|x| 1u64 << (s - *x as usize)).sum::<u64>()) <= 1 << s) } }
}
