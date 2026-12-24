//! Zip oluşturma ve açma (zip64, UTF-8 adlar, eski kod sayfaları, Deflate64). Açarken: klasörden kaçan yol reddedilir, bildirilen boydan
//! fazlası yazılmaz (zip bombası), CRC denetlenir, internetten inen zip'in güvenlik işareti çıkan dosyalara geçer.
use super::{deflate, geri, ortak::*, *};
use std::{collections::{HashMap, HashSet}, fs::File, io::{BufReader, BufWriter, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write}, os::windows::io::AsRawHandle, sync::atomic::Ordering::Relaxed};
use windows::Win32::{Foundation::*, Globalization::*, Storage::FileSystem::*, System::Time::*};

const PARCA: usize = 1 << 20;
/// Bu sınırdan büyük alanlar zip64 ekine yazılır.
const SINIR: u64 = 0xFFFF_FFFF;
const KLASOR: u32 = FILE_ATTRIBUTE_DIRECTORY.0;

// ---------- DOS zamanı (yerel saat, 2 sn duyarlı)
fn dos_zamani(t: i64) -> u32 {
    let (f, mut u, mut y) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    if unsafe { FileTimeToSystemTime(&f, &mut u).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &u, &mut y)) }.is_err() || y.wYear < 1980 || y.wYear > 2107 { return 0x21 << 16 }
    ((y.wYear as u32 - 1980) << 9 | (y.wMonth as u32) << 5 | y.wDay as u32) << 16 | (y.wHour as u32) << 11 | (y.wMinute as u32) << 5 | y.wSecond as u32 / 2
}
/// Yerel saatten FILETIME (UTC); geçersizse 0.
pub fn yerelden(yil: u16, ay: u16, gun: u16, saat: u16, dk: u16, sn: u16) -> i64 {
    let (y, mut u, mut f) = (SYSTEMTIME { wYear: yil, wMonth: ay, wDay: gun, wHour: saat, wMinute: dk, wSecond: sn, ..Default::default() }, SYSTEMTIME::default(), FILETIME::default());
    if unsafe { TzSpecificLocalTimeToSystemTime(None, &y, &mut u).and_then(|_| SystemTimeToFileTime(&u, &mut f)) }.is_ok() { ft(f) } else { 0 }
}
fn dosdan(d: u32) -> i64 { let (t, s) = ((d >> 16) as u16, d as u16); yerelden((t >> 9) + 1980, t >> 5 & 15, t & 31, s >> 11, s >> 5 & 63, (s & 31) * 2) }
pub fn tarih_ver(f: &File, t: i64) { if t > 0 { let z = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }; unsafe { let _ = SetFileTime(HANDLE(f.as_raw_handle()), None, None, Some(&z)); } } }

// ---------- oluşturma
/// Zaten sıkışık türler yeniden sıkıştırılmaz: süre harcanır, yer kazanılmaz.
fn sikisik(ad: &str) -> bool { matches!(govde_uzanti(ad).1.to_ascii_lowercase().as_str(), ".jpg" | ".jpeg" | ".png" | ".gif" | ".webp" | ".heic" | ".mp4" | ".mkv" | ".mov" | ".avi" | ".webm" | ".mp3" | ".m4a" | ".aac" | ".ogg" | ".flac" | ".zip" | ".7z" | ".rar" | ".gz" | ".xz" | ".zst" | ".cab" | ".msix" | ".apk" | ".aab" | ".jar" | ".docx" | ".xlsx" | ".pptx" | ".epub") }
struct Girdi { ad: Vec<u8>, yontem: u16, zaman: u32, crc: u32, sikisik: u64, boyut: u64, yer: u64, oznitelik: u32 }
/// Yerel başlık. Zip64 eki yalnız gerekebilecekse; boyutlar dosya yazılınca yerinde düzeltilir.
fn yerel(g: &Girdi, z64: bool) -> Vec<u8> {
    let mut v = Vec::with_capacity(64 + g.ad.len());
    v.extend(b"PK\x03\x04"); v.extend((if z64 { 45u16 } else { 20 }).to_le_bytes()); v.extend(0x800u16.to_le_bytes()); v.extend(g.yontem.to_le_bytes()); v.extend(g.zaman.to_le_bytes()); v.extend(g.crc.to_le_bytes());
    for b in [g.sikisik, g.boyut] { v.extend((if z64 { SINIR } else { b } as u32).to_le_bytes()) }
    v.extend((g.ad.len() as u16).to_le_bytes()); v.extend((if z64 { 20u16 } else { 0 }).to_le_bytes()); v.extend(&g.ad);
    if z64 { v.extend([1, 0, 16, 0]); v.extend(g.boyut.to_le_bytes()); v.extend(g.sikisik.to_le_bytes()) }
    v
}
/// Merkez dizin ve kapanış kaydı.
fn merkez(l: &[Girdi], bas: u64, sinir: u64) -> Vec<u8> {
    let mut v = Vec::new();
    for g in l {
        let mut ek = Vec::new();
        for b in [g.boyut, g.sikisik, g.yer] { if b >= sinir { ek.extend(b.to_le_bytes()) } }
        let kis = |b: u64| (if b >= sinir { SINIR } else { b } as u32).to_le_bytes();
        v.extend(b"PK\x01\x02"); v.extend((if ek.is_empty() { 20u16 } else { 45 }).to_le_bytes()); v.extend((if ek.is_empty() { 20u16 } else { 45 }).to_le_bytes()); v.extend(0x800u16.to_le_bytes()); v.extend(g.yontem.to_le_bytes()); v.extend(g.zaman.to_le_bytes()); v.extend(g.crc.to_le_bytes());
        v.extend(kis(g.sikisik)); v.extend(kis(g.boyut)); v.extend((g.ad.len() as u16).to_le_bytes()); v.extend((if ek.is_empty() { 0 } else { ek.len() as u16 + 4 }).to_le_bytes()); v.extend([0; 6]); v.extend(g.oznitelik.to_le_bytes()); v.extend(kis(g.yer)); v.extend(&g.ad);
        if !ek.is_empty() { v.extend([1, 0]); v.extend((ek.len() as u16).to_le_bytes()); v.extend(ek) }
    }
    let (n, b) = (l.len() as u64, v.len() as u64);
    if n >= sinir.min(0xFFFF) || b >= sinir || bas >= sinir {
        v.extend(b"PK\x06\x06"); v.extend(44u64.to_le_bytes()); v.extend([45, 0, 45, 0]); v.extend([0; 8]);
        for x in [n, n, b, bas] { v.extend(x.to_le_bytes()) }
        v.extend(b"PK\x06\x07"); v.extend([0; 4]); v.extend((bas + b).to_le_bytes()); v.extend(1u32.to_le_bytes());
    }
    v.extend(b"PK\x05\x06"); v.extend([0; 4]);
    for _ in 0..2 { v.extend((if n >= sinir.min(0xFFFF) { 0xFFFF } else { n as u16 }).to_le_bytes()) }
    for x in [b, bas] { v.extend((if x >= sinir { SINIR } else { x } as u32).to_le_bytes()) }
    v.extend([0; 2]);
    v
}
fn durdu() -> Error { Error::from_raw_os_error(ERROR_CANCELLED.0 as i32) }
/// Zip'i yazar. Okunamayan dosya atlanıp `hatalar`a eklenir; `sinir` yalnız sınamada küçültülür.
fn yaz_zip(i: &Is, yollar: &[String], hedef: &str, sinir: u64, hatalar: &mut Vec<String>) -> Result<()> {
    let mut l = Vec::new(); // (öğe, zip içindeki ad)
    let mut alinan = HashSet::new();
    for y in yollar {
        let Kayit { oge, baglanti } = match bilgi(y) { Ok(b) => b, Err(k) => { hatalar.push(hata_satiri(y, k)); continue } };
        let ad = bos_ad(&oge.ad, oge.klasor, |a| alinan.contains(&anahtar(a)));
        alinan.insert(anahtar(&ad));
        let mut y = vec![(oge, ad, baglanti)];
        while let Some((o, ad, b)) = y.pop() {
            if i.dur() { return Err(durdu()) }
            if o.klasor { if b { hatalar.push(format!("{}: klasör bağlantısı; zip'e konmadı", o.ad)); continue } if let Err(k) = listele(&o.yol, &mut |x| { if !ayni(&x.oge.yol, hedef) { let a = format!("{ad}/{}", x.oge.ad); y.push((x.oge, a, x.baglanti)) } true }) { hatalar.push(hata_satiri(&o.yol, k)) } }
            l.push((o, ad));
        }
        i.yaz("Sıkıştırılıyor", -1.0, format!("hazırlanıyor  ·  {} öğe", l.len()));
    }
    let s = Sayac::yeni("Sıkıştırılıyor", l.iter().map(|x| x.0.boyut).sum(), l.iter().filter(|x| !x.0.klasor).count() as u64);
    let mut f = BufWriter::with_capacity(1 << 18, File::options().write(true).create_new(true).open(uzun(hedef))?);
    let (mut yer, mut girdiler) = (0u64, Vec::new());
    let iplik = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    for (o, ad) in l {
        if i.dur() { return Err(durdu()) }
        let mut g = Girdi { ad: if o.klasor { format!("{ad}/") } else { ad }.into_bytes(), yontem: 0, zaman: dos_zamani(o.tarih), crc: 0, sikisik: 0, boyut: 0, yer, oznitelik: o.oznitelik & 0x37 };
        if g.ad.len() > 0xFFFF { hatalar.push(hata_satiri(&o.yol, 206)); continue }
        if o.klasor { g.oznitelik |= KLASOR; let b = yerel(&g, false); f.write_all(&b)?; yer += b.len() as u64; girdiler.push(g); continue }
        let mut k = match File::open(uzun(&o.yol)) { Ok(k) => k, Err(e) => { hatalar.push(hata_satiri(&o.yol, iok(&e))); continue } };
        let boy = k.metadata()?.len(); // açıldığı andaki boy: bu arada büyürse fazlası alınmaz
        let z64 = boy + boy / 1000 + 1024 >= sinir;
        if boy > 0 && !sikisik(&o.ad) { g.yontem = 8 }
        f.write_all(&yerel(&g, z64))?;
        let (mut kalan, mut sozluk) = (boy, 0usize);
        let mut t: Vec<u8> = Vec::new(); // [sözlük | okunan parçalar]
        let r: std::result::Result<(), u32> = loop {
            if i.dur() { return Err(durdu()) }
            s.yaz(i, &o.ad);
            t.drain(..t.len() - sozluk);
            let n = kalan.min((PARCA * iplik) as u64) as usize;
            t.resize(sozluk + n, 0);
            if let Err(e) = k.read_exact(&mut t[sozluk..]) { break Err(if e.kind() == ErrorKind::UnexpectedEof { DEGISTI } else { iok(&e) }) }
            kalan -= n as u64; g.boyut += n as u64; g.crc = deflate::crc32(g.crc, &t[sozluk..]); s.bayt.fetch_add(n as u64, Relaxed);
            if g.yontem == 0 { f.write_all(&t[sozluk..])?; g.sikisik += n as u64 } else {
                let p = n.div_ceil(PARCA);
                let sik = |j: usize| { let (b, e) = (sozluk + j * PARCA, sozluk + n.min((j + 1) * PARCA)); let d = b.saturating_sub(deflate::PENCERE); deflate::sikistir(&t[d..e], b - d, kalan == 0 && j + 1 == p) };
                let c: Vec<Vec<u8>> = if p == 1 { vec![sik(0)] } else { std::thread::scope(|s| { let h: Vec<_> = (0..p).map(|j| s.spawn({ let sik = &sik; move || { dongu::arka_oncelik(); sik(j) } })).collect(); h.into_iter().map(|h| h.join().unwrap_or_default()).collect() }) };
                for c in c { if c.is_empty() { return Err(ErrorKind::OutOfMemory.into()) } f.write_all(&c)?; g.sikisik += c.len() as u64 }
            }
            if kalan == 0 { break Ok(()) }
            sozluk = deflate::PENCERE.min(t.len());
        };
        s.dosya.fetch_add(1, Relaxed);
        f.seek(SeekFrom::Start(yer))?;
        if let Err(e) = r { hatalar.push(hata_satiri(&o.yol, e)); f.flush()?; f.get_ref().set_len(yer)?; continue } // yarım girdi zip'te kalmaz
        let b = yerel(&g, z64);
        f.write_all(&b)?;
        yer += b.len() as u64 + g.sikisik;
        f.seek(SeekFrom::Start(yer))?;
        girdiler.push(g);
    }
    if girdiler.is_empty() { return Err(ErrorKind::NotFound.into()) }
    f.write_all(&merkez(&girdiler, yer, sinir))?;
    f.flush()?;
    f.get_ref().sync_data()
}
pub fn yap_is(i: &Is, yollar: &[String], hedef: &str) -> Sonuc {
    let Some(ilk) = yollar.first() else { return olmadi("Sıkıştırılacak öğe yok") };
    let h = if hedef.is_empty() { birlestir(ust_klasor(ilk), &format!("{}.zip", if klasor_mu(ilk) { son_ad(ilk) } else { govde_uzanti(son_ad(ilk)).0 })) } else { hedef.to_string() };
    let k = ust_klasor(&h).to_string();
    let h = birlestir(&k, &bos_ad(son_ad(&h), false, |a| var(&birlestir(&k, a))));
    let mut hatalar = Vec::new();
    if let Err(e) = yaz_zip(i, yollar, &h, SINIR, &mut hatalar) {
        let _ = std::fs::remove_file(uzun(&h));
        return olmadi(if i.dur() { "Durduruldu".into() } else { format!("Sıkıştırılamadı: {}", hatalar.into_iter().next().filter(|_| e.raw_os_error().is_none()).unwrap_or_else(|| hata_metni(iok(&e)))) }); // asıl neden: dolu diskte, önce atlanan bir dosyanınki söylenmesin
    }
    geri::ekle("zip".into(), geri::Adim::Yeni(geri::izle(&[(String::new(), h.clone())])));
    let n = hatalar.len();
    if n == 0 { return oldu(format!("Sıkıştırıldı: {}", son_ad(&h)), vec![h]) }
    Sonuc { tamam: false, yeni: vec![h.clone()], ileti: { let s = format!("Sıkıştırıldı: {}; {n} öğe alınamadı. {}", son_ad(&h), hatalar[0]); hatalari_koy(hatalar); s } }
}

// ---------- okuma
#[derive(Clone, Debug)]
pub struct Oku { pub ad: String, bayrak: u16, yontem: u16, zaman: u32, crc: u32, sikisik: u64, pub boyut: u64, yer: u64, pub klasor: bool }
fn bozuk<T>(s: &str) -> Result<T> { Err(Error::new(ErrorKind::InvalidData, s)) }
fn u16_(v: &[u8], i: usize) -> u16 { u16::from_le_bytes([v[i], v[i + 1]]) }
fn u32_(v: &[u8], i: usize) -> u32 { u32::from_le_bytes(v[i..i + 4].try_into().unwrap()) }
fn u64_(v: &[u8], i: usize) -> u64 { u64::from_le_bytes(v[i..i + 8].try_into().unwrap()) }
/// Verilen kod sayfasından yazı.
pub fn sayfadan(sayfa: u32, v: &[u8]) -> String {
    if v.is_empty() { return String::new() }
    unsafe { let n = MultiByteToWideChar(sayfa, Default::default(), v, None); let mut u = vec![0u16; n.max(0) as usize]; MultiByteToWideChar(sayfa, Default::default(), v, Some(&mut u)); String::from_utf16_lossy(&u) }
}
/// UTF-8 işaretli ya da geçerli UTF-8 ise öyle; değilse eski programların kullandığı OEM sayfası (Türkçe Windows'ta 857).
fn ad_coz(v: &[u8], bayrak: u16, ek: &[u8]) -> String {
    if let Some(u) = ek_bul(ek, 0x7075).filter(|e| e.len() > 5 && u32_(e, 1) == deflate::crc32(0, v)) { return String::from_utf8_lossy(&u[5..]).into() }
    match std::str::from_utf8(v) { Ok(s) => s.into(), Err(_) if bayrak & 0x800 != 0 => String::from_utf8_lossy(v).into(), _ => sayfadan(CP_OEMCP, v) }
}
fn ek_bul(mut e: &[u8], no: u16) -> Option<&[u8]> { while e.len() >= 4 { let n = u16_(e, 2) as usize; if e.len() < 4 + n { return None } if u16_(e, 0) == no { return Some(&e[4..4 + n]) } e = &e[4 + n..] } None }
pub fn dizin(f: &mut (impl Read + Seek)) -> Result<Vec<Oku>> {
    let boy = f.seek(SeekFrom::End(0))?;
    let n = boy.min(65535 + 22 + 20);
    let mut v = vec![0; n as usize];
    f.seek(SeekFrom::Start(boy - n))?; f.read_exact(&mut v)?;
    let Some(e) = (0..v.len().saturating_sub(21)).rev().find(|i| v[*i..].starts_with(b"PK\x05\x06") && *i + 22 + u16_(&v, *i + 20) as usize <= v.len()) else { return bozuk("zip dosyası değil ya da eksik inmiş") };
    if u16_(&v, e + 4) != 0 && u16_(&v, e + 4) != 0xFFFF { return bozuk("parçalı zip desteklenmiyor") }
    let (mut adet, mut dboy, mut dyer) = (u16_(&v, e + 10) as u64, u32_(&v, e + 12) as u64, u32_(&v, e + 16) as u64);
    let mut son = boy - n + e as u64;
    if (adet == 0xFFFF || dboy == SINIR || dyer == SINIR) && e >= 20 && v[e - 20..].starts_with(b"PK\x06\x07") {
        let y = u64_(&v, e - 20 + 8);
        let mut z = [0; 56];
        f.seek(SeekFrom::Start(y))?; f.read_exact(&mut z)?;
        if !z.starts_with(b"PK\x06\x06") { return bozuk("zip dosyası bozuk") }
        (adet, dboy, dyer) = (u64_(&z, 32), u64_(&z, 40), u64_(&z, 48)); son = y;
    }
    if dboy > son || dboy > 1 << 30 { return bozuk("zip dosyası bozuk") }
    // başına başka veri eklenmiş zip (kendi açılan exe): yerler o kadar kayar
    let kay = son.checked_sub(dboy).and_then(|s| s.checked_sub(dyer)).unwrap_or(0);
    let mut d = vec![0; dboy as usize];
    f.seek(SeekFrom::Start(dyer + kay))?; f.read_exact(&mut d)?;
    let (mut l, mut i) = (Vec::with_capacity(adet.min(1 << 16) as usize), 0);
    while i + 46 <= d.len() && d[i..].starts_with(b"PK\x01\x02") {
        let (an, en, yn) = (u16_(&d, i + 28) as usize, u16_(&d, i + 30) as usize, u16_(&d, i + 32) as usize);
        if i + 46 + an + en + yn > d.len() { break }
        let (h, ad, ek) = (&d[i..i + 46], &d[i + 46..i + 46 + an], &d[i + 46 + an..i + 46 + an + en]);
        let mut o = Oku { ad: ad_coz(ad, u16_(h, 8), ek), bayrak: u16_(h, 8), yontem: u16_(h, 10), zaman: u32_(h, 12), crc: u32_(h, 16), sikisik: u32_(h, 20) as u64, boyut: u32_(h, 24) as u64, yer: u32_(h, 42) as u64, klasor: false };
        if let Some(z) = ek_bul(ek, 1) { let mut j = 0; for a in [&mut o.boyut, &mut o.sikisik, &mut o.yer] { if *a == SINIR && j + 8 <= z.len() { *a = u64_(z, j); j += 8 } } }
        o.yer = o.yer.saturating_add(kay);
        o.klasor = o.ad.ends_with(['/', '\\']) || (h[5] == 0 && u32_(h, 38) & KLASOR != 0 && o.boyut == 0);
        l.push(o);
        i += 46 + an + en + yn;
    }
    if (l.len() as u64 ^ adet) & 0xFFFF != 0 { return bozuk("zip dosyasının içindekiler listesi bozuk") } // eski araçlar 65.535'ten çok öğenin sayısını kırparak yazar
    Ok(l)
}
/// Zip içindeki adın güvenli göreli yolu; klasörün dışına çıkmaya çalışıyorsa None.
pub fn guvenli_yol(ad: &str) -> Option<String> {
    let a = ad.replace('\\', "/");
    if a.starts_with('/') || a.as_bytes().get(1) == Some(&b':') || a.split('/').any(|p| p == "..") { return None }
    let p: Vec<String> = a.split('/').filter(|p| !p.is_empty() && *p != ".").map(ad_temizle).collect();
    (!p.is_empty()).then(|| p.join("\\"))
}
/// Tek girdiyi yazar; boy ve CRC tutmazsa hata.
fn cikar(z: &mut BufReader<File>, o: &Oku, c: &mut File, mut ilerle: impl FnMut(u64) -> bool) -> Result<()> {
    if o.bayrak & 1 != 0 { return bozuk("parola korumalı; bunu açacak bir arşiv programı gerekiyor") }
    let mut h = [0; 30];
    z.seek(SeekFrom::Start(o.yer))?; z.read_exact(&mut h)?;
    if !h.starts_with(b"PK\x03\x04") { return bozuk("zip'in bu bölümü bozuk") }
    z.seek_relative(u16_(&h, 26) as i64 + u16_(&h, 28) as i64)?;
    let (mut crc, mut top) = (0, 0u64);
    let mut al = |v: &[u8]| -> Result<()> { top += v.len() as u64; if top > o.boyut { return bozuk("bildirilenden büyük; güvenilmez zip") } crc = deflate::crc32(crc, v); c.write_all(v)?; if ilerle(v.len() as u64) { Ok(()) } else { Err(durdu()) } };
    let mut g = z.take(o.sikisik);
    match o.yontem {
        0 => { let mut t = vec![0; 1 << 17]; loop { let n = g.read(&mut t)?; if n == 0 { break } al(&t[..n])? } }
        8 | 9 => { deflate::ac(g, o.yontem == 9, &mut al)?; }
        k => return bozuk(&format!("desteklenmeyen sıkıştırma türü ({k})")),
    }
    if top != o.boyut || crc != o.crc { return bozuk("içeriği bozuk (denetim toplamı tutmuyor)") }
    Ok(())
}
fn neden(e: &Error) -> String { match e.raw_os_error() { Some(k) => hata_metni(k as u32), None if e.kind() == ErrorKind::UnexpectedEof => "zip dosyası eksik".into(), None => e.to_string() } }
pub fn ac_is(i: &Is, zip: &str, hedef: &str) -> Sonuc {
    let kotu = |e: &Error| olmadi(format!("Çıkarılamadı: {}", neden(e)));
    i.yaz("Çıkarılıyor", -1.0, son_ad(zip));
    let mut z = match File::open(uzun(zip)) { Ok(f) => BufReader::with_capacity(1 << 17, f), Err(e) => return kotu(&e) };
    let l = match dizin(&mut z) { Ok(l) => l, Err(e) => return kotu(&e) };
    let h = if hedef.is_empty() { birlestir(ust_klasor(zip), govde_uzanti(son_ad(zip)).0) } else { hedef.trim_end_matches('\\').to_string() };
    let u = ust_klasor(&h).to_string();
    let h = birlestir(&u, &bos_ad(son_ad(&h), true, |a| var(&birlestir(&u, a))));
    let toplam: u64 = l.iter().map(|o| o.boyut).fold(0, u64::saturating_add);
    let mut bos = 0u64;
    if unsafe { GetDiskFreeSpaceExW(&windows::core::HSTRING::from(birim_koku(&u)), Some(&mut bos), None, None) }.is_ok() && toplam > bos { return olmadi(format!("Çıkarılamadı: yer yetmiyor; {} gerekli, {} boş", boyut_yaz(toplam), boyut_yaz(bos))) }
    if let Err(e) = std::fs::create_dir(uzun(&h)) { return kotu(&e) }
    let isaret = std::fs::read(uzun(&format!("{zip}:Zone.Identifier"))).ok();
    let s = Sayac::yeni("Çıkarılıyor", toplam, l.iter().filter(|o| !o.klasor).count() as u64);
    let (mut hatalar, mut klasorler, mut acik) = (Vec::new(), HashMap::new(), HashSet::new());
    for o in &l {
        if i.dur() { break }
        let Some(y) = guvenli_yol(&o.ad) else { hatalar.push(format!("{}: klasörün dışına çıkmaya çalışan yol; atlandı", o.ad)); continue };
        let mut y = birlestir(&h, &y);
        if y.encode_utf16().count() > 32_000 || y.matches('\\').count() > 1000 { hatalar.push(format!("{}…: yol çok uzun; atlandı", o.ad.chars().take(60).collect::<String>())); continue } // on binlerce iç içe klasör yığını taşırırdı
        if o.klasor { match std::fs::create_dir_all(uzun(&y)) { Ok(()) => { klasorler.insert(y, o.zaman); } Err(e) => hatalar.push(format!("{}: {}", o.ad, neden(&e))) } continue }
        let k = ust_klasor(&y).to_string();
        if acik.insert(k.clone()) { if let Err(e) = std::fs::create_dir_all(uzun(&k)) { hatalar.push(format!("{}: {}", o.ad, neden(&e))); continue } }
        if var(&y) { y = birlestir(&k, &bos_ad(son_ad(&y), false, |a| var(&birlestir(&k, a)))) } // yalnız harf büyüklüğü farklı iki ad
        let ad = son_ad(&y).to_string();
        let mut f = match File::options().write(true).create_new(true).open(uzun(&y)) { Ok(f) => f, Err(e) => { hatalar.push(format!("{ad}: {}", neden(&e))); continue } };
        s.yaz(i, &ad);
        let r = cikar(&mut z, o, &mut f, |n| { s.bayt.fetch_add(n, Relaxed); s.yaz(i, &ad); !i.dur() });
        s.dosya.fetch_add(1, Relaxed);
        if let Err(e) = r { drop(f); let _ = std::fs::remove_file(uzun(&y)); if !i.dur() { hatalar.push(format!("{ad}: {}", neden(&e))) } if matches!(e.raw_os_error(), Some(112 | 39)) { break } continue }
        if let Some(m) = &isaret { let _ = std::fs::write(uzun(&format!("{y}:Zone.Identifier")), m); }
        tarih_ver(&f, dosdan(o.zaman));
    }
    if i.dur() { i.temizlik.store(true, Relaxed); i.yaz("Durduruluyor", -1.0, "çıkarılanlar siliniyor"); let _ = std::fs::remove_dir_all(uzun(&h)); return olmadi("Durduruldu") } // klasörü biz açtık, yarımı bırakma
    for (k, t) in klasorler { if let Ok(f) = { use std::os::windows::fs::OpenOptionsExt; File::options().access_mode(FILE_WRITE_ATTRIBUTES.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(uzun(&k)) } { tarih_ver(&f, dosdan(t)) } }
    geri::ekle("zip çıkarma".into(), geri::Adim::Yeni(geri::izle(&[(String::new(), h.clone())])));
    if hatalar.is_empty() { return oldu(format!("Çıkarıldı: {}", son_ad(&h)), vec![h]) }
    let s = format!("Çıkarıldı: {}; {} öğe çıkarılamadı. {}", son_ad(&h), hatalar.len(), hatalar[0]);
    hatalari_koy(hatalar);
    Sonuc { tamam: false, ileti: s, yeni: vec![h] }
}

#[cfg(test)]
mod sinama {
    use super::{super::{ortak::sinama::*, sinama::{agac, tek}}, *};
    fn kur(ad: &str) -> String {
        let k = alan(ad);
        yaz(&format!(r"{k}\k\büyük dosya.txt"), "satır satır satır\r\n".repeat(200_000)); yaz(&format!(r"{k}\k\alt klasör\çğş İı #1.txt"), "türkçe"); yaz(&format!(r"{k}\k\boş.txt"), ""); yaz(&format!(r"{k}\k\foto.jpg"), vec![9u8; 5000]); std::fs::create_dir_all(uzun(&format!(r"{k}\k\boş klasör"))).unwrap();
        k
    }
    #[test] fn yap_ac_geri_al() {
        let _t = tek();
        let k = kur("zip"); let once = agac(&birlestir(&k, "k"));
        let (s, _) = bekle(|b| super::super::zip(vec![birlestir(&k, "k")], String::new(), b)); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, [birlestir(&k, "k.zip")]); assert_eq!(s.ileti, "Sıkıştırıldı: k.zip"); assert!(oku(&s.yeni[0]).len() < 50_000);
        let (s, _) = bekle(|b| super::super::zip(vec![birlestir(&k, "k")], String::new(), b)); assert_eq!(s.yeni, [birlestir(&k, "k (2).zip")]);
        yaz(&format!(r"{k}\k.zip:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3");
        let (s, _) = bekle(|b| zip_ac(birlestir(&k, "k.zip"), String::new(), b)); assert!(s.tamam, "{s:?}"); assert_eq!(s.yeni, [birlestir(&k, "k (2)")]); assert_eq!(agac(&format!(r"{k}\k (2)\k")), once);
        assert!(oku(&format!(r"{k}\k (2)\k\foto.jpg:Zone.Identifier")).ends_with(b"ZoneId=3")); let t = |y: String| bilgi(&y).unwrap().oge.tarih; assert!((t(format!(r"{k}\k (2)\k\foto.jpg")) - t(format!(r"{k}\k\foto.jpg"))).abs() <= 20_000_000);
        assert_eq!(geri_adi().as_deref(), Some("zip çıkarma")); let (s, _) = bekle(geri_al); assert!(s.tamam, "{s:?}"); assert!(!var(&birlestir(&k, "k (2)")));
        // Windows'un kendi aracı da açabiliyor, onun yaptığını biz de
        let tar = |a: &[&str]| std::process::Command::new(r"C:\Windows\System32\tar.exe").current_dir(&k).args(a).status().unwrap().success();
        std::fs::create_dir(uzun(&birlestir(&k, "t"))).unwrap(); assert!(tar(&["-xf", "k.zip", "-C", "t"])); assert_eq!(oku(&format!(r"{k}\t\k\büyük dosya.txt")), oku(&format!(r"{k}\k\büyük dosya.txt"))); assert!(tar(&["-a", "-cf", "w.zip", "k/foto.jpg", "k/bo*"]) || true);
        assert!(tar(&["-a", "-cf", "w.zip", "-C", "t", "k"])); let (s, _) = bekle(|b| zip_ac(birlestir(&k, "w.zip"), birlestir(&k, "w"), b)); assert!(s.tamam, "{s:?}"); assert_eq!(oku(&format!(r"{k}\w\k\büyük dosya.txt")), oku(&format!(r"{k}\k\büyük dosya.txt")));
    }
    #[test] fn zip64_ve_bozuklar() {
        let _t = tek();
        let k = kur("zip64"); let y = birlestir(&k, "z.zip"); let mut h = vec![];
        yaz_zip(&Is::default(), &[birlestir(&k, "k")], &y, 100, &mut h).unwrap(); assert!(h.is_empty()); let v = oku(&y); assert!(v.windows(4).any(|x| x == b"PK\x06\x06"));
        let (s, _) = bekle(|b| zip_ac(y.clone(), birlestir(&k, "c"), b)); assert!(s.tamam, "{s:?}"); assert_eq!(agac(&format!(r"{k}\c\k")), agac(&birlestir(&k, "k")));
        assert!(std::process::Command::new(r"C:\Windows\System32\tar.exe").current_dir(&k).args(["-tf", "z.zip"]).output().unwrap().status.success());
        // kendi açılan exe: başına veri eklenmiş
        yaz(&birlestir(&k, "sfx.zip"), [vec![1u8; 777], v.clone()].concat()); 
        let dene = |ad: &str, v: Vec<u8>| { let y = birlestir(&k, ad); yaz(&y, v); bekle(|b| zip_ac(y, birlestir(&k, &format!("{ad}-c")), b)).0 };
        yaz_zip(&Is::default(), &[birlestir(&k, "k")], &birlestir(&k, "n.zip"), SINIR, &mut h).unwrap(); let n = oku(&birlestir(&k, "n.zip")); assert!(!n.windows(4).any(|x| x == b"PK\x06\x06")); assert!(dene("sfx2.zip", [vec![1u8; 777], n.clone()].concat()).tamam);
        assert!(dene("kes.zip", n[..n.len() / 2].to_vec()).ileti.contains("eksik inmiş")); assert!(dene("bos.zip", vec![]).ileti.contains("Çıkarılamadı")); assert!(dene("yazi.zip", b"merhaba".to_vec()).ileti.contains("zip dosyası değil"));
        let mut b = n.clone(); let i = b.windows(5).position(|x| x == [9u8; 5]).unwrap(); b[i] = 8; let s = dene("crc.zip", b); assert!(s.ileti.contains("foto.jpg: içeriği bozuk"), "{s:?}"); assert!(!var(&format!(r"{k}\crc.zip-c\k\foto.jpg")));
    }
    /// Elle kurulmuş zip: adı ve boyu istediğimiz gibi.
    fn elle(l: &[(&[u8], u16, &[u8], u32)]) -> Vec<u8> {
        let (mut v, mut g) = (vec![], vec![]);
        for (ad, bayrak, ic, boy) in l { let mut o = Girdi { ad: ad.to_vec(), yontem: 0, zaman: 0x5821_0000, crc: deflate::crc32(0, ic), sikisik: ic.len() as u64, boyut: *boy as u64, yer: v.len() as u64, oznitelik: 0 }; let mut y = yerel(&o, false); y[6..8].copy_from_slice(&bayrak.to_le_bytes()); v.extend(y); v.extend(*ic); o.yontem = 0; g.push(o) }
        let mut m = merkez(&g, v.len() as u64, SINIR); let mut i = 0; for (ad, bayrak, ..) in l { m[i + 8..i + 10].copy_from_slice(&bayrak.to_le_bytes()); i += 46 + ad.len() } v.extend(m); v
    }
    /// Bozulmuş, kırpılmış, uydurma zip: çökmez, belleği doldurmaz; ya hata verir ya girdileri.
    #[test] fn bozuk_zip_cokmez() {
        let v = elle(&[(b"a.txt", 0, b"icerik", 6), (b"k/b.txt", 0x800, b"x", 1), (b"\x9f.txt", 0, b"", 0)]); let mut t = 0x9E37_79B9_7F4A_7C15u64; let mut zar = || { t ^= t << 13; t ^= t >> 7; t ^= t << 17; (t >> 16) as usize };
        assert_eq!(dizin(&mut std::io::Cursor::new(v.clone())).unwrap().len(), 3);
        for _ in 0..20_000 { let mut b = v.clone(); for _ in 0..1 + zar() % 4 { let i = zar() % b.len(); b[i] = if zar() % 3 == 0 { 0xFF } else { zar() as u8 } } let _ = dizin(&mut std::io::Cursor::new(b)); }
        for n in 0..v.len() { assert!(dizin(&mut std::io::Cursor::new(v[..n].to_vec())).is_err(), "{n}") }
        // zip64 kayıtları uydurma: dev sayılar, dosyanın dışını gösteren yerler
        let mut z = vec![]; yaz_zip_bellek(&mut z); for _ in 0..20_000 { let mut b = z.clone(); let n = b.len(); for _ in 0..1 + zar() % 6 { let i = n - 1 - zar() % 200.min(n); b[i] = if zar() % 2 == 0 { 0xFF } else { zar() as u8 } } let _ = dizin(&mut std::io::Cursor::new(b)); }
    }
    fn yaz_zip_bellek(z: &mut Vec<u8>) { let g = Girdi { ad: b"a".to_vec(), yontem: 0, zaman: 0, crc: 0, sikisik: 0, boyut: 0, yer: 0, oznitelik: 0 }; z.extend(yerel(&g, false)); let m = merkez(&[g], z.len() as u64, 0); z.extend(m) }
    #[test] fn guvenlik() {
        let _t = tek();
        assert_eq!(guvenli_yol("a/b.txt").as_deref(), Some(r"a\b.txt")); assert_eq!(guvenli_yol("./a//con/x:y.").as_deref(), Some(r"a\_con\x_y_")); for k in ["../a", "a/../../b", "/etc/x", r"\\pc\x", "C:/x", r"a\..\b", "", "/"] { assert!(guvenli_yol(k).is_none(), "{k}") }
        let k = alan("zip-kotu"); let y = birlestir(&k, "k.zip");
        yaz(&y, elle(&[(b"../kacak.txt", 0, b"x", 1), (b"iyi.txt", 0, b"iyi", 3), (b"IYI.TXT", 0, b"iki", 3), (b"bomba.bin", 0, b"0123456789", 2), (b"parola.txt", 1, b"xx", 2), (b"\x9f\xa7\x87.txt", 0, b"oem", 3)]));
        let (s, _) = bekle(|b| zip_ac(y, String::new(), b)); assert!(!s.tamam && s.ileti.contains("3 öğe çıkarılamadı"), "{s:?}"); let h = son_hatalar(); assert!(h[0].contains("dışına") && h[1].contains("bildirilenden") && h[2].contains("parola"), "{h:?}");
        assert!(!var(&birlestir(&k, "kacak.txt"))); let a = agac(&birlestir(&k, "k")); assert_eq!(a.len(), 3); assert_eq!(oku(&format!(r"{k}\k\IYI (2).TXT")), b"iki"); assert_eq!(sayfadan(857, b"\x9f\xa7\x87.txt"), "şğç.txt");
    }
    /// Boş dosyalarla dolu zip de ilerler, durdurulunca yarım klasör kalmaz.
    #[test] fn durdurulunca_temizler() {
        let _t = tek();
        let k = alan("zip-temiz"); let y = birlestir(&k, "k.zip"); let adlar: Vec<String> = (0..6000).map(|n| format!("{}/{n}.txt", n % 40)).collect(); yaz(&y, elle(&adlar.iter().map(|a| (a.as_bytes(), 0, &b""[..], 0)).collect::<Vec<_>>()));
        let (s, _) = bekle_iken(|b| zip_ac(y.clone(), String::new(), b), |d, i| if d.oran > 0.0 { i.et() }); assert_eq!(s.ileti, "Durduruldu"); assert!(!var(&birlestir(&k, "k")));
    }
    /// On binlerce iç içe klasör, kırpılmış öğe sayısı, bağlantı: hiçbiri çökertmez, sessiz de kalmaz.
    #[test] fn asiri_ic_ice() {
        let _t = tek();
        let k = alan("zip-derin"); let y = birlestir(&k, "k.zip"); let derin = [b"a/".repeat(15_900), b"x.txt".to_vec()].concat(); let dk = b"b/".repeat(16_000);
        yaz(&y, elle(&[(&derin, 0, b"x", 1), (&dk, 0, b"", 0), (b"iyi.txt", 0, b"iyi", 3), (b"iyi.txt/alt/", 0, b"", 0)])); let (s, _) = bekle(|b| zip_ac(y, String::new(), b)); assert!(s.ileti.contains("3 öğe çıkarılamadı") && s.ileti.contains("yol çok uzun"), "{s:?} {:?}", son_hatalar()); assert_eq!(agac(&birlestir(&k, "k")).len(), 1);
        // 65.536 + 2 öğe, sayı alanı zip64'süz: 2
        let g: Vec<Girdi> = (0..65_538).map(|n| Girdi { ad: n.to_string().into_bytes(), yontem: 0, zaman: 0, crc: 0, sikisik: 0, boyut: 0, yer: 0, oznitelik: 0 }).collect(); let mut m = merkez(&g, 0, SINIR); let n = m.len(); m.drain(n - 98..n - 22); let n = m.len(); m[n - 14..n - 10].copy_from_slice(&[2, 0, 2, 0]); assert_eq!(dizin(&mut std::io::Cursor::new(m)).unwrap().len(), 65_538);
        // bağlantının içi zip'e girmez ama söylenir
        yaz(&format!(r"{k}\dış\a.txt"), "a"); yaz(&format!(r"{k}\F\b.txt"), "b"); assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J", &format!(r"{k}\F\kavşak"), &birlestir(&k, "dış")]).output().unwrap().status.success());
        let (s, _) = bekle(|b| super::super::zip(vec![birlestir(&k, "F")], String::new(), b)); assert!(!s.tamam && s.ileti.contains("kavşak: klasör bağlantısı"), "{s:?}"); assert_eq!(oku(&format!(r"{k}\dış\a.txt")), b"a");
    }
    #[test] fn durdur_ve_hiz() {
        let _t = tek();
        let k = alan("zip-hiz"); let mut t = 77u64; let v: Vec<u8> = (0..(64 << 20) / 8).flat_map(|i: u32| { t ^= t << 13; t ^= t >> 7; t ^= t << 17; [(t as u8 & 15) + b'a', b' ', (i >> 8) as u8, (i >> 16) as u8, b'e', b'r', (t >> 9) as u8 & 7, b'\n'] }).collect(); yaz(&birlestir(&k, "a.txt"), &v);
        let b0 = std::time::Instant::now(); let (s, _) = bekle(|b| super::super::zip(vec![birlestir(&k, "a.txt")], String::new(), b)); assert!(s.tamam); let a = b0.elapsed(); let z = oku(&s.yeni[0]).len(); let b1 = std::time::Instant::now(); let (c, _) = bekle(|b| zip_ac(s.yeni[0].clone(), String::new(), b)); assert!(c.tamam, "{c:?}"); eprintln!("64 MB zip: {} ms, aç: {} ms, oran %{}", a.as_millis(), b1.elapsed().as_millis(), z * 100 / v.len()); assert_eq!(oku(&format!(r"{k}\a\a.txt")), v);
        std::fs::remove_dir_all(uzun(&birlestir(&k, "a"))).unwrap(); geri::bosalt();
        for ac in [false, true] { let (s, _) = bekle_iken(|b| if ac { zip_ac(birlestir(&k, "a.zip"), String::new(), b) } else { super::super::zip(vec![birlestir(&k, "a.txt")], birlestir(&k, "b.zip"), b) }, |_, i| i.et()); if !s.tamam { assert_eq!(s.ileti, "Durduruldu"); assert!(!var(&birlestir(&k, "b.zip")) && !var(&birlestir(&k, "a"))) } }
        kopya::kalici_sil(&Is::default(), &[k]); geri::bosalt();
    }
}
