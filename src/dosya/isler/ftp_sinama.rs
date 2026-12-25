//! FTP sınaması: 127.0.0.1'de, bellekteki dosya sistemiyle küçük bir FTP sunucusu (iş parçacıkları, geçici kapı).
use super::{ftp::*, ortak::sinama::*, sinama::{adet_olur, agac, sorular, tek, yanitla}, *};
use std::{collections::BTreeMap, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, sync::{Mutex, atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::*}}, time::{Duration, Instant}};

type Dosyalar = BTreeMap<String, Option<Vec<u8>>>;
#[derive(Default)]
struct Ortak { d: Mutex<Dosyalar>, /** MLSD, REST, UTF8 yok; adlar Windows-1254 */ eski: AtomicBool, epsv: AtomicBool, /** bu kadar bayttan sonra veri ve kontrol bağlantısı bir kez kopar (0: kapalı) */ kop: AtomicI64, dolu: AtomicBool, /** hiç yanıt verme */ sus: AtomicBool, /** veri 16 KB'ta bir beklesin */ agir: AtomicBool, komutlar: Mutex<Vec<String>>, baglanti: AtomicUsize, rest_yok: AtomicBool, /** RNTO var olanın üzerine yazar (Unix sunucuları böyledir) */ ezer: AtomicBool, /** STOR'u reddet, ama o anda dosyayı başkası oluşturmuş olsun */ kapti: AtomicBool, /** 1: selamlama hiç bitmeyen çok satırlı yanıt, 2: satır sonu olmayan dev satır, 3: liste hiç bitmez */ dusman: AtomicUsize, /** LIST / MLSD yerine bu baytlar */ ham_liste: Mutex<Option<Vec<u8>>>, /** bu komut bir kez işlenir ama "tamam" demeden bağlantı kopar */ yanitsiz: Mutex<String>, /** veri bir kez bu kadar bayttan sonra biter, sunucu yine "tamam" der (0: kapalı) */ kisa: AtomicUsize, /** bir RETR biterken sunucuda beliren dosya */ giren: Mutex<Option<(String, Vec<u8>)>>, /** STOR geçici ada yazar, kopunca eski dosya durur */ sakli: AtomicBool, /** `yanitsiz` komuttan sonra sunucu bir daha bağlantı almaz */ kapanir: AtomicBool, kapali: AtomicBool, /** bu kadarıncı adlandırma işlenince kullanıcı "Durdur" der */ durdur: Mutex<Option<(usize, Iptal)>> }
pub struct Sunucu { o: Arc<Ortak>, kapi: u16 }
impl Sunucu {
    fn ac(d: &[(&str, Option<&[u8]>)]) -> Sunucu {
        let o = Arc::new(Ortak { d: Mutex::new([("/ev".to_string(), None)].into_iter().chain(d.iter().map(|(a, v)| (format!("/ev/{a}"), v.map(|v| v.to_vec())))).collect()), ..Default::default() });
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let kapi = l.local_addr().unwrap().port(); let o2 = o.clone();
        std::thread::spawn(move || for s in l.incoming().flatten() { let o = o2.clone(); std::thread::spawn(move || { o.baglanti.fetch_add(1, SeqCst); let _ = oturum(s, &o); }); });
        Sunucu { o, kapi }
    }
    fn kok(&self) -> String { format!("ftp://ali@127.0.0.1:{}", self.kapi) }
    fn y(&self, a: &str) -> String { format!("{}/{a}", self.kok()) }
    fn al(&self, a: &str) -> Option<Vec<u8>> { kilit(&self.o.d).get(&format!("/ev/{a}")).cloned().flatten() }
    fn var(&self, a: &str) -> bool { kilit(&self.o.d).contains_key(&format!("/ev/{a}")) }
    fn say(&self, k: &str) -> usize { kilit(&self.o.komutlar).iter().filter(|x| x.starts_with(k)).count() }
}
fn oturum(s: TcpStream, o: &Ortak) -> std::io::Result<()> {
    if o.kapali.load(SeqCst) { return Ok(()) }
    if o.sus.load(SeqCst) { std::thread::sleep(Duration::from_secs(20)); return Ok(()) }
    let eski = o.eski.load(SeqCst);
    let kod = |s: &str| if eski { s.chars().map(|c| match c { 'ş' => 0xFE, 'ğ' => 0xF0, 'ı' => 0xFD, 'İ' => 0xDD, c => c as u32 as u8 }).collect() } else { s.as_bytes().to_vec() };
    let coz = |v: &[u8]| if eski { v.iter().map(|b| match b { 0xFE => 'ş', 0xF0 => 'ğ', 0xFD => 'ı', 0xDD => 'İ', b => *b as char }).collect() } else { String::from_utf8_lossy(v).to_string() };
    let (mut w, mut r) = (s.try_clone()?, BufReader::new(s));
    let (mut kim, mut giris, mut yer, mut nereden, mut kl, mut veri) = (String::new(), false, 0usize, String::new(), "/ev".to_string(), None::<TcpListener>);
    match o.dusman.load(SeqCst) { 1 => loop { w.write_all(b"220-daha var\r\n")? }, 2 => loop { w.write_all(&[b'x'; 4096])? }, _ => {} }
    w.write_all(b"220-Merhaba\r\n220 hazir\r\n")?;
    loop {
        let mut v = Vec::new();
        if r.read_until(b'\n', &mut v)? == 0 { return Ok(()) }
        let l = coz(&v); let l = l.trim_end(); let (k, a) = l.split_once(' ').unwrap_or((l, ""));
        kilit(&o.komutlar).push(l.to_string());
        let yol = if a.starts_with('/') { a.to_string() } else { format!("{kl}/{a}") }.replace("/bagdizin/", "/");
        let yanitsiz = { let mut t = kilit(&o.yanitsiz); let e = !t.is_empty() && l.starts_with(t.as_str()); if e { t.clear(); o.kapali.store(o.kapanir.load(SeqCst), SeqCst) } e };
        let mut y = |s: &str| if yanitsiz && s.starts_with('2') { Err(std::io::ErrorKind::ConnectionReset.into()) } else { w.write_all(&[kod(s), b"\r\n".to_vec()].concat()) };
        if !giris && !matches!(k, "USER" | "PASS" | "QUIT") { y("530 Once giris")?; continue }
        let ver = |veri: &mut Option<TcpListener>| veri.take().and_then(|l| l.accept().ok()).map(|x| x.0);
        match k {
            "USER" => { kim = a.into(); y("331 parola")? }
            "PASS" => { giris = kim == "ali" && a == "gizli ş" || kim == "veli"; if kim == "veli" { kl = "/veli".into() } if eski { giris = kim == "ali" } y(if giris { "230 tamam" } else { "530 Login incorrect" })? }
            "FEAT" => y(if eski { "211 yok" } else { "211-Ozellikler\r\n MLST type*;size*;modify*;\r\n UTF8\r\n REST STREAM\r\n211 son" })?,
            "OPTS" => y(if eski { "502 yok" } else { "200 olur" })?, "TYPE" | "NOOP" => y("200 olur")?, "PWD" => y(&format!("257 \"{}\" burasi", if kim == "veli" { "/veli" } else { "/ev" }))?, "QUIT" => { y("221 gule gule")?; return Ok(()) }
            "CWD" => { let y2 = yol.trim_end_matches('/').to_string(); if y2.is_empty() || matches!(kilit(&o.d).get(&y2), Some(None)) { if y2.is_empty() { kl = "/".into() } else { kl = y2 } y("250 tamam")? } else if y2.ends_with("bagdizin") { kl = "/ev/a".into(); y("250 tamam")? } else { y("550 Klasor yok")? } }
            "PASV" => if o.epsv.load(SeqCst) { y("502 PASV yok")? } else { let l = TcpListener::bind("127.0.0.1:0")?; let p = l.local_addr()?.port(); veri = Some(l); y(&format!("227 Entering Passive Mode (10,9,8,7,{},{})", p >> 8, p & 255))? },
            "EPSV" => { let l = TcpListener::bind("127.0.0.1:0")?; let p = l.local_addr()?.port(); veri = Some(l); y(&format!("229 Entering Extended Passive Mode (|||{p}|)"))? }
            "MLSD" | "LIST" => {
                if eski && k == "MLSD" { y("500 bilinmiyor")?; continue }
                y("150 liste")?; let on = format!("{kl}/"); let mut c = Vec::new(); if k == "MLSD" { c.extend(b"type=cdir; .\r\n") }
                if o.dusman.load(SeqCst) == 3 { if let Some(mut s) = ver(&mut veri) { let t = vec![b'a'; 1 << 16]; while s.write_all(&t).is_ok() {} } continue }
                if let Some(h) = kilit(&o.ham_liste).clone() { if let Some(mut s) = ver(&mut veri) { s.write_all(&h)?; } y("226 tamam")?; continue }
                for (ad, v) in kilit(&o.d).iter().filter_map(|(y, v)| y.strip_prefix(&on).filter(|a| !a.contains('/')).map(|a| (a, v))) { let n = v.as_ref().map_or(0, |v| v.len()); let bag = ad.starts_with("bag"); c.extend(kod(&if k == "MLSD" { format!("type={};size={n};modify=20240309081507; {ad}\r\n", if bag { "OS.unix=slink:/ev/a" } else if v.is_none() { "dir" } else { "file" }) } else { format!("{}rw-r--r-- 1 ali grup {n} Mar 09 2024 {ad}\r\n", if v.is_none() { 'd' } else { '-' }) })) }
                if let Some(mut s) = ver(&mut veri) { s.write_all(&c)?; } y("226 tamam")?
            }
            "REST" => if o.rest_yok.load(SeqCst) || eski { y("502 yok")? } else { yer = a.parse().unwrap_or(0); y("350 olur")? },
            "RETR" => {
                let v = kilit(&o.d).get(&yol).cloned().flatten(); let Some(v) = v else { y("550 Dosya yok")?; continue };
                y("150 geliyor")?; let Some(mut s) = ver(&mut veri) else { continue };
                let mut kalan = &v[std::mem::take(&mut yer).min(v.len())..]; let kisa = o.kisa.swap(0, SeqCst); if kisa > 0 { kalan = &kalan[..kisa.min(kalan.len())] }
                while !kalan.is_empty() { let n = kalan.len().min(16384).min(usize::try_from(o.kop.load(SeqCst)).ok().filter(|k| *k > 0).unwrap_or(16384)); if s.write_all(&kalan[..n]).is_err() { break } kalan = &kalan[n..]; if o.agir.load(SeqCst) { std::thread::sleep(Duration::from_millis(20)) } let k = o.kop.load(SeqCst); if k > 0 && o.kop.fetch_sub(n as i64, SeqCst) <= n as i64 { o.kop.store(0, SeqCst); return Ok(()) } }
                drop(s); if let Some((a, v)) = kilit(&o.giren).take() { kilit(&o.d).insert(a, Some(v)); } y("226 tamam")?
            }
            "STOR" | "APPE" => {
                if o.kapti.load(SeqCst) { kilit(&o.d).insert(yol, Some(b"baskasinin".to_vec())); y("553 Izin yok")?; continue }
                if o.dolu.load(SeqCst) { y("552 Disk full")?; continue }
                y("150 yolla")?; let Some(mut s) = ver(&mut veri) else { continue };
                let eskisi = o.sakli.load(SeqCst).then(|| kilit(&o.d).get(&yol).cloned()).flatten(); let mut alinan = o.kisa.swap(0, SeqCst); let sinir = alinan > 0;
                if k == "STOR" { kilit(&o.d).insert(yol.clone(), Some(vec![])); }
                let mut t = [0; 16384]; loop { let en = usize::try_from(o.kop.load(SeqCst)).ok().filter(|k| *k > 0).unwrap_or(16384).min(16384); let n = s.read(&mut t[..en])?; if n == 0 { break } let m = if sinir { n.min(alinan) } else { n }; alinan = alinan.saturating_sub(n); if let Some(Some(v)) = kilit(&o.d).get_mut(&yol) { v.extend(&t[..m]) } if o.agir.load(SeqCst) { std::thread::sleep(Duration::from_millis(20)) } let k = o.kop.load(SeqCst); if k > 0 && o.kop.fetch_sub(n as i64, SeqCst) <= n as i64 { o.kop.store(0, SeqCst); if eskisi.is_some() { kilit(&o.d).insert(yol, eskisi.unwrap()); } return Ok(()) } }
                y("226 tamam")?
            }
            "SIZE" => match kilit(&o.d).get(&yol) { Some(Some(v)) => y(&format!("213 {}", v.len()))?, _ => y("550 yok")? }, "MDTM" => y(if kilit(&o.d).contains_key(&yol) { "213 20240309081507" } else { "550 yok" })?,
            "MKD" => { let mut d = kilit(&o.d); if d.contains_key(&yol) { y("550 Zaten var")? } else { d.insert(yol, None); y("257 tamam")? } }
            "DELE" => { let mut d = kilit(&o.d); if matches!(d.get(&yol), Some(Some(_))) || yol.contains("/bag") { d.remove(&yol); y("250 silindi")? } else { y("550 Silinemedi")? } }
            "RMD" => { let mut d = kilit(&o.d); let on = format!("{yol}/"); if d.keys().any(|k| k.starts_with(&on)) { y("550 Bos degil")? } else { d.remove(&yol); y("250 silindi")? } }
            "RNFR" => { nereden = yol.clone(); if kilit(&o.d).contains_key(&yol) { y("350 nereye")? } else { y("550 yok")? } }
            "RNTO" => { let mut d = kilit(&o.d); if d.contains_key(&yol) && !o.ezer.load(SeqCst) { y("553 Var olan ad")? } else if yol.ends_with("yasak") || yol.ends_with("kilitli") && !nereden.contains("wbd-ad-") { y("553 Bu ad olmaz")? } else { let l: Vec<String> = d.keys().filter(|k| **k == nereden || k.starts_with(&format!("{nereden}/"))).cloned().collect(); for e in l { let v = d.remove(&e).unwrap(); d.insert(e.replacen(&nereden, &yol, 1), v); } if let Some((n, i)) = kilit(&o.durdur).as_mut() { *n = n.wrapping_sub(1); if *n == 0 { i.et(); } } y("250 tamam")? } }
            _ => y("500 bilinmiyor")?,
        }
    }
}
/// Listeyi bekler: (adlar, hata).
fn liste(yol: &str) -> std::result::Result<Vec<Oge>, String> {
    sinama_baslat(); let l = Arc::new(Mutex::new((Vec::new(), None))); let l2 = l.clone();
    uzak_listele(yol.into(), Iptal::default(), Arc::new(move |p| { let mut l = kilit(&l2); match p { Parca::Ogeler(o) => l.0.extend(o), Parca::Bitti => l.1 = Some(None), Parca::Hata(h) => l.1 = Some(Some(h)) } }));
    assert!(dongu::bekle(30_000, || kilit(&l).1.is_some())); let mut l = kilit(&l); match l.1.take().unwrap() { None => Ok(std::mem::take(&mut l.0)), Some(h) => Err(h) }
}
type Yanitlar = Vec<Option<(&'static str, &'static str, bool)>>;
fn giris(y: Yanitlar) -> Arc<Mutex<Vec<(String, Option<String>)>>> { let s = Arc::new(Mutex::new(Vec::new())); let (s2, y) = (s.clone(), Mutex::new(y.into_iter())); giris_soran(Arc::new(move |a, h, f| { kilit(&s2).push((a, h)); f(kilit(&y).next().expect("beklenmeyen oturum sorusu").map(|(k, p, h)| FtpGiris { kullanici: k.into(), parola: p.into(), hatirla: h })) })); s }
const BIR_MB: usize = 1 << 20;

#[test] fn adresler() {
    assert!(ftp_mu("FTP://x") && ftp_mu("ftps://x") && !ftp_mu("http://x") && !ftp_mu("C:\\ftp://") && !ftp_mu("ftp"));
    assert_eq!(bol("ftp://ali@s:21/a/b"), ("ftp://ali@s:21", "/a/b")); assert_eq!(bol("ftp://s"), ("ftp://s", "")); assert_eq!(bol("ftp://s/a/"), ("ftp://s", "/a"));
    assert_eq!(duzelt("FTP://Ali:gizli@Sunucu.Com:2121/a/b/"), "ftp://Ali@sunucu.com:2121/a/b"); assert_eq!(duzelt("ftp://s//etc"), "ftp://s//etc"); assert_eq!(duzelt("ftp://s/%20 #?;x"), "ftp://s/%20 #?;x"); assert_eq!(sunucu_adi("ftp://a@b@s:21"), "s:21");
}
#[test] fn liste_bicimleri() {
    let simdi = (2026, 6, 1, 0, 0);
    let d = |s: &str| { let l = liste_coz(s, simdi); l.iter().map(|o| { let t = o.tarih(); let g = unsafe { let (f, mut u, mut y) = (windows::Win32::Foundation::FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, Default::default(), Default::default()); let _ = windows::Win32::System::Time::FileTimeToSystemTime(&f, &mut u); let _ = windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime(None, &u, &mut y); y }; format!("{}{} {} {}", if o.klasor { "d" } else if o.baglanti { "l" } else { "-" }, o.ad, o.boyut.map_or("?".into(), |b| b.to_string()), if t == 0 { "-".into() } else { format!("{:04}-{:02}-{:02} {:02}:{:02}", g.wYear, g.wMonth, g.wDay, g.wHour, g.wMinute) }) }).collect::<Vec<_>>().join("|") };
    for (s, b) in [
        ("total 12", ""), ("Total 0", ""), ("drwxr-xr-x    2 ftp      ftp          4096 Jan 05  2023 pub", "dpub 4096 2023-01-05 00:00"), ("-rw-r--r--    1 0        0         1048576 Feb 19 12:34 1 MB dosya.zip", "-1 MB dosya.zip 1048576 2026-02-19 12:34"),
        ("lrwxrwxrwx    1 0 0 8 Aug 20 2004 hosgeldin -> README", "lhosgeldin 8 2004-08-20 00:00"), ("-rw-r--r-- 1 kim grup 42 2024-03-09 08:15 iso.txt", "-iso.txt 42 2024-03-09 08:15"), ("01-05-23  12:34PM       <DIR>          Belgeler", "dBelgeler ? 2023-01-05 12:34"),
        ("12-31-2023  09:05AM                12345 rapor son.pdf", "-rapor son.pdf 12345 2023-12-31 09:05"), ("-rw-r--r-- 1 a b 5 Dec 30 10:00 gecen yil.txt", "-gecen yil.txt 5 2025-12-30 10:00"), ("anlasilmaz satir", "-anlasilmaz satir ? -"),
        ("-rw-r--r--+ 1 kim Domain Users 42 Mar 09 2024 acl.txt", "-acl.txt 42 2024-03-09 00:00"), ("-rw-r--r-- 1 kim 42 Mar 09 2024 grupsuz.txt", "-grupsuz.txt 42 2024-03-09 00:00"), ("crw-r--r-- 1 root root 1, 3 Jan 05 2023 null", "-null 3 2023-01-05 00:00"), ("-rw-r--r-- 1 kim grup 42 Oca 09 2024 ay.txt", "-ay.txt 42 -"),
        ("-rw-r--r-- 1 kim grup 42 2024-03-09 08:15:07 saniye.txt", "-saniye.txt 42 2024-03-09 08:15"), ("-rw-r--r-- 1 kim grup 42 Feb 29 10:00 artik.txt", "-artik.txt 42 2026-02-28 10:00"), ("-rw-r--r-- 1 kim grup 42 Jan 05 2023  onbosluk.txt", "- onbosluk.txt 42 2023-01-05 00:00"),
        ("-rw-r--r-- 1 kim grup 42 Jun 02 00:00 yarin.txt", "-yarin.txt 42 2026-06-02 00:00"), ("-rw-r--r-- 1 kim grup 42 Jun 02 00:01 yarindan sonra.txt", "-yarindan sonra.txt 42 2025-06-02 00:01"), ("01-05-23  13:34       <DIR>          yirmidort", "dyirmidort ? 2023-01-05 13:34"), ("01-05-99  12:00AM  7 gece.txt", "-gece.txt 7 1999-01-05 00:00"),
        ("drwxr-xr-x 2 a b 4096 Jan 05  2023 .", ""), ("drwxr-xr-x 2 a b 4096 Jan 05  2023 a -> b", "da -> b 4096 2023-01-05 00:00"), ("-rw-r--r-- 1 4096 Mar  3 2020 sahipsiz.txt", "-sahipsiz.txt 4096 2020-03-03 00:00"), ("-rw-r--r-- 1 domain users grup 4096 Mar  3 2020 uc sutun.txt", "-uc sutun.txt 4096 2020-03-03 00:00"),
        ("-rw-r--r--. 1 a b 10 Mar  3 2020 selinux.txt", "-selinux.txt 10 2020-03-03 00:00"), ("prw-r--r-- 1 a b 0 Mar  3 2020 boru", "-boru 0 2020-03-03 00:00"), ("-rw-r--r-- 1 a b 5 Jun 01 23:00 bugun.txt", "-bugun.txt 5 2026-06-01 23:00"), ("-rw-r--r-- 1 a b 5 Jun 03 10:00 iki gun sonra.txt", "-iki gun sonra.txt 5 2025-06-03 10:00"),
        ("01-05-23  12:04AM       <DIR>          gece yarisi", "dgece yarisi ? 2023-01-05 00:04"), ("05-01-71  01:00PM  7 yetmisbir.txt", "-yetmisbir.txt 7 1971-05-01 13:00"),
    ] { assert_eq!(d(s), b, "{s}") }
    for s in ["-rw-r--r-- 1 kim grup 42 Mär 09 2024 ay.txt", "-rw-r--r-- 1 kim grup 42 2024-03-09 08:15:07.000000000 +0300 tamiso.txt", "-rw-r--r-- 1 kim grup 42 Feb 30 2024 yok.txt", "01-05-23  12:34PM  <JUNCTION>  bag", "toplam 12", "-rw-r--r-- 1 a b c d 4096 Mar  3 2020 dort sutun.txt", "-rw-r--r-- 1 a b 10 3 Mar 2020 gun once.txt", "-rw-r--r-- 1 a b 10 Mar 3 25:00 saat.txt", "-rw-r--r-- 1 a b 99999999999999999999 Mar 3 2020 tasan.txt", "01-05-2023  09:05AM  12,345 binlik.txt", "type=file;size=10;modify=20200303000000; mlsd.txt"] {
        assert_eq!(d(s), format!("-{s} ? -"), "tanınmayan tek satır dosya adı sayılır"); assert_eq!(d(&format!("{s}\r\n-rw-r--r-- 1 a b 5 Mar 3 2020 x")), "-x 5 2020-03-03 00:00", "{s}");
    }
}
#[test] fn oturum_ve_liste() {
    let _t = tek(); sinama_baslat(); let _ = std::fs::remove_file(ayar::yol("ftp.txt")); ayar::yaz("ftp.txt", "ftp://baska@x\tAAAA\r\nbozuk satır\r\n");
    let s = Sunucu::ac(&[("b.txt", Some(b"beta")), ("a", None), ("a/çğş #1 %20;.txt", Some(b"1")), (".gizli", Some(b""))]);
    // yanlış parola, sonra doğru; "hatırla" → dosyaya şifreli
    let g = giris(vec![Some(("ali", "yanlış", false)), Some((" ali ", "gizli ş", true))]);
    let l = liste(&s.kok()).unwrap(); assert_eq!(l.iter().map(|o| (o.ad.as_str(), o.klasor, o.boyut)).collect::<Vec<_>>(), [(".gizli", false, 0), ("a", true, 0), ("b.txt", false, 4)]); assert_eq!(l[0].oznitelik & 2, 2); assert_eq!(l[2].yol, s.y("b.txt")); assert!(l[2].tarih > 0);
    let sor = kilit(&g).clone(); assert_eq!(sor.len(), 2); assert_eq!(sor[0], (format!("ali@127.0.0.1:{}", s.kapi), None)); assert!(sor[1].1.as_ref().unwrap().contains("kabul etmedi"));
    let d = ayar::oku("ftp.txt").unwrap(); assert!(d.starts_with("ftp://baska@x\tAAAA\r\nbozuk satır\r\n") && d.contains(&format!("{}\t", s.kok())) && !d.contains("gizli")); assert!(d.ends_with("\r\n"));
    assert_eq!(liste(&s.y("a")).unwrap()[0].yol, s.y("a/çğş #1 %20;.txt")); assert_eq!(s.o.baglanti.load(SeqCst), 2, "bağlantı yeniden kullanılır");
    // süreç yeniden başlamış gibi: parola dosyadan; adsız adres de kayıtlı oturumu bulur
    oturumlari_unut(); giris(vec![]); assert_eq!(liste(&s.y("a")).unwrap().len(), 1); oturumlari_unut(); assert_eq!(liste(&format!("ftp://127.0.0.1:{}/a", s.kapi)).unwrap().len(), 1);
    assert!(liste(&s.y("yok")).unwrap_err().contains("550 Klasor yok")); unut(&s.kok()); assert!(!ayar::oku("ftp.txt").unwrap().contains(&s.kok())); assert!(ayar::oku("ftp.txt").unwrap().contains("AAAA"));
    // vazgeç; adresteki parola yalnız bellekte
    oturumlari_unut(); giris(vec![None]); assert_eq!(liste(&s.kok()).unwrap_err(), format!("Oturum açılmadı: 127.0.0.1:{}", s.kapi)); assert_eq!(liste(&format!("FTP://ali:gizli%20%C5%9F@127.0.0.1:{}", s.kapi)).unwrap().len(), 3); assert!(!ayar::oku("ftp.txt").unwrap().contains(&s.kok()));
    // UTF-8 bilmeyen sunucu, PASV'siz sunucu
    s.o.eski.store(true, SeqCst); s.o.epsv.store(true, SeqCst); havuzu_bosalt(&s.kok()); assert_eq!(liste(&s.y("a")).unwrap()[0].ad, "çğş #1 %20;.txt"); let (r, _) = bekle(|b| uzak_indir(s.y("a/çğş #1 %20;.txt"), b)); assert!(r.tamam, "{r:?}"); assert_eq!(oku(&r.yeni[0]), b"1");
    assert!(std::fs::write(&r.yeni[0], b"2").is_err(), "geçici kopyaya kaydedilen emek sessizce silinirdi"); std::fs::remove_dir_all(ust_klasor(&r.yeni[0])).unwrap();
    for (a, h) in [("ftp://127.0.0.1:1", "bağlantı kabul etmiyor"), ("ftp://ali@", "Oturum açılmadı"), ("ftp://a b/", "geçerli değil"), ("ftp://s:99999/", "kapı numarası"), ("ftp://yok-boyle-bir-sunucu.invalid/", "bulunamadı")] { giris(vec![None]); let e = liste(a).unwrap_err(); assert!(e.contains(h), "{a}: {e}") }
    let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
#[test] fn aktarmalar() {
    let _t = tek(); let k = alan("ftp"); let buyuk: Vec<u8> = (0..3 * BIR_MB).map(|i| (i * 7 / 3) as u8).collect();
    let s = Sunucu::ac(&[("a", None), ("a/bir.txt", Some(b"bir")), ("a/alt", None), ("a/alt/iki:?.bin", Some(&buyuk)), ("a/bagdizin", Some(b"")), ("dolu", None)]); oturum_koy(&s.kok(), "ali", "gizli ş"); giris(vec![]);
    yaz(&format!(r"{k}\yerel\üç.txt"), "üç"); yaz(&format!(r"{k}\yerel\ic\dört.bin"), &buyuk); std::fs::create_dir_all(uzun(&format!(r"{k}\yerel\boş"))).unwrap(); std::fs::create_dir(uzun(&birlestir(&k, "in"))).unwrap();
    // indir: klasör, yasak adlar, bağlantı bir kez izlenir; tarih korunur
    let (r, _) = bekle(|b| kopyala(vec![s.y("a")], birlestir(&k, "in"), false, b)); assert!(r.tamam, "{r:?}"); assert_eq!(r.ileti, "1 öğe indirildi"); let a = agac(&birlestir(&k, "in")); assert_eq!(a.get(r"a\alt\iki__.bin"), Some(&Some(buyuk.clone())), "{:?}", a.keys()); assert!(a.contains_key(r"a\bagdizin\bir.txt")); assert!(!a.keys().any(|k| k.contains(r"bagdizin\bagdizin\"))); assert!(geri_adi().is_none());
    // yükle; sonra çakışma: ikisini de tut, atla, vazgeç
    let (r, _) = bekle(|b| kopyala(vec![birlestir(&k, "yerel")], s.y("dolu"), false, b)); assert!(r.tamam, "{r:?}"); assert_eq!(r.ileti, "1 öğe yüklendi"); assert_eq!(s.al("dolu/yerel/ic/dört.bin").as_deref(), Some(&buyuk[..])); assert_eq!(s.al("dolu/yerel/üç.txt").unwrap(), "üç".as_bytes()); assert!(s.var("dolu/yerel/boş"));
    yanitla(vec![(CakismaYanit::IkisiniDeTut, false)]); let (r, _) = bekle(|b| kopyala(vec![format!(r"{k}\yerel\üç.txt")], s.y("dolu/yerel"), false, b)); assert_eq!(r.yeni, [s.y("dolu/yerel/üç (2).txt")]); assert_eq!(sorular().len(), 1);
    yanitla(vec![(CakismaYanit::UzerineYaz, true)]); yaz(&format!(r"{k}\yerel\üç.txt"), "yeni"); let (r, _) = bekle(|b| kopyala(vec![format!(r"{k}\yerel\üç.txt")], s.y("dolu/yerel"), false, b)); assert!(r.tamam); assert_eq!(s.al("dolu/yerel/üç.txt").unwrap(), b"yeni"); yanitla(vec![(CakismaYanit::Vazgec, true)]); let (r, _) = bekle(|b| kopyala(vec![format!(r"{k}\yerel\üç.txt")], s.y("dolu/yerel"), false, b)); assert_eq!(r.ileti, "Durduruldu");
    // sunucuda taşı, sunucudan sunucuya kopyala, sunucudan taşıyarak indir, taşıyarak yükle (özgün kutuya)
    let (r, _) = bekle(|b| kopyala(vec![s.y("a/bir.txt")], s.y("dolu"), true, b)); assert!(r.tamam, "{r:?}"); assert!(s.var("dolu/bir.txt") && !s.var("a/bir.txt")); assert_eq!(s.say("RNTO /ev/dolu/bir.txt"), 1);
    let s2 = Sunucu::ac(&[]); oturum_koy(&s2.kok(), "ali", "gizli ş"); let (r, _) = bekle(|b| kopyala(vec![s.y("dolu/yerel"), s.y("dolu/bir.txt")], s2.kok(), false, b)); assert!(r.tamam, "{r:?}"); assert_eq!(s2.al("yerel/ic/dört.bin").as_deref(), Some(&buyuk[..])); assert_eq!(s2.al("bir.txt").unwrap(), b"bir");
    let (r, _) = bekle(|b| kopyala(vec![s2.y("bir.txt")], s2.kok(), false, b)); assert_eq!(r.yeni, [s2.y("bir - Kopya.txt")]); let (r, _) = bekle(|b| kopyala(vec![s2.y("bir.txt")], s2.kok(), true, b)); assert_eq!(r.ileti, "bir.txt: zaten bu klasörde");
    let (r, _) = bekle(|b| kopyala(vec![s2.y("yerel")], birlestir(&k, "in"), true, b)); assert!(r.tamam, "{r:?}"); assert_eq!(r.ileti, "1 öğe taşındı"); assert!(!s2.var("yerel") && !s2.var("yerel/ic")); assert!(var(&format!(r"{k}\in\yerel\ic\dört.bin")));
    let t = format!(r"{k}\in\yerel\üç.txt"); let (r, _) = bekle(|b| kopyala(vec![t.clone()], s2.kok(), true, b)); assert!(r.tamam, "{r:?}"); assert!(!var(&t)); assert!(s2.var("üç.txt")); let kt = kutu::Kutuda { yol: t.clone(), yer: None }; assert!(kutu::geri_koy(&[kt]).is_empty(), "özgün kutudan geri gelir"); assert_eq!(oku(&t), b"yeni");
    // sil, adlandır, klasör
    let (r, _) = bekle(|b| sil(vec![s.y("dolu/yerel")], true, b)); assert!(r.tamam, "{r:?}"); assert!(!s.var("dolu/yerel")); let (r, _) = bekle(|b| sil(vec![s.y("dolu/bir.txt")], false, b)); assert!(r.ileti.contains("geri dönüşüm kutusu yok")); assert!(s.var("dolu/bir.txt")); let (r, _) = bekle(|b| sil(vec![s.y("dolu/yok")], true, b)); assert_eq!(r.ileti, "yok: sunucuda bulunamadı");
    let (r, _) = bekle(|b| adlandir(s.y("dolu/bir.txt"), "çift \" #.txt".into(), b)); assert!(r.tamam, "{r:?}"); assert!(s.var("dolu/çift \" #.txt")); let (r, _) = bekle(|b| klasor_yap(s.y("dolu"), "yeni".into(), b)); assert!(r.tamam && s.var("dolu/yeni")); assert!(!bekle(|b| klasor_yap(s.y("dolu"), "yeni".into(), b)).0.tamam); assert!(!bekle(|b| klasor_yap(s.y("dolu"), "a\r\nDELE x".into(), b)).0.tamam);
    let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
#[test] fn ftp_arizalari() {
    let _t = tek(); let k = alan("ftp-ariza"); let v: Vec<u8> = (0..2 * BIR_MB).map(|i| (i / 5) as u8).collect();
    let s = Sunucu::ac(&[("b.bin", Some(&v))]); oturum_koy(&s.kok(), "ali", "gizli ş"); giris(vec![]); yaz(&birlestir(&k, "y.bin"), &v); std::fs::create_dir(uzun(&birlestir(&k, "in"))).unwrap(); let h = birlestir(&k, "in"); let ind = |_: ()| bekle(|b| kopyala(vec![s.y("b.bin")], h.clone(), false, b)).0; let yuk = |a: &str| bekle(|b| { yaz(&birlestir(&k, a), &v); kopyala(vec![birlestir(&k, a)], s.kok(), false, b) }).0;
    // ortasında kopar: kaldığı yerden
    s.o.kop.store(700_000, SeqCst); let r = ind(()); assert!(r.tamam, "{r:?}"); assert_eq!(oku(&format!(r"{h}\b.bin")), v); assert_eq!(s.say("REST"), 1); std::fs::remove_file(uzun(&format!(r"{h}\b.bin"))).unwrap();
    s.o.rest_yok.store(true, SeqCst); s.o.kop.store(700_000, SeqCst); let r = ind(()); assert!(r.tamam, "{r:?}"); assert_eq!(oku(&format!(r"{h}\b.bin")), v, "REST yoksa baştan");
    s.o.kop.store(700_000, SeqCst); let r = yuk("y1.bin"); assert!(r.tamam, "{r:?}"); assert_eq!(s.al("y1.bin"), Some(v.clone())); assert_eq!(s.say("APPE"), 1);
    // sunucu dolu; ortasında durdur: iki tarafta da yarım dosya kalmaz, var olan dosya durur
    s.o.dolu.store(true, SeqCst); let r = yuk("y2.bin"); assert!(r.ileti.contains("sunucuda yer kalmadı (552"), "{r:?}"); s.o.dolu.store(false, SeqCst);
    s.o.agir.store(true, SeqCst); let b0 = Instant::now(); yaz(&birlestir(&k, "y3.bin"), &v); let (r, _) = bekle_iken(|b| kopyala(vec![birlestir(&k, "y3.bin")], s.kok(), false, b), |d, i| if d.oran > 0.05 { i.et() }); assert!(r.ileti.starts_with("Durduruldu"), "{r:?}"); assert!(dongu::bekle(3000, || !s.var("y3.bin")));
    yaz(&format!(r"{h}\b.bin"), "eski"); yanitla(vec![(CakismaYanit::UzerineYaz, true)]); let (r, _) = bekle_iken(|b| kopyala(vec![s.y("b.bin")], h.clone(), false, b), |d, i| if d.oran > 0.05 { i.et() }); assert!(r.ileti.starts_with("Durduruldu"), "{r:?}"); adet_olur(&h, 1); assert_eq!(oku(&format!(r"{h}\b.bin")), b"eski"); assert!(b0.elapsed() < Duration::from_secs(8)); s.o.agir.store(false, SeqCst);
    // sunucu susuyor: iptal beklemeyi keser
    s.o.sus.store(true, SeqCst); havuzu_bosalt(&s.kok()); let b0 = Instant::now(); let (r, _) = bekle_iken(|b| uzak_indir(s.y("b.bin"), b), |_, i| i.et()); assert_eq!(r.ileti, "Durduruldu"); assert!(b0.elapsed() < Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
/// Gerçek TLS'li deneme sunucusu elle başlatılır: `WBD_FTPS="kapı" cargo test ftps -- --ignored` (kendi imzalı sertifika, kullanıcı ali / gizli).
#[test] #[ignore] fn ftps() {
    let _t = tek(); sinama_baslat(); giris(vec![]); let Ok(k) = std::env::var("WBD_FTPS") else { return };
    let kok = format!("ftps://ali@127.0.0.1:{k}"); oturum_koy(&kok, "ali", "gizli");
    let e = liste(&kok).unwrap_err(); assert!(e.contains("sertifika") && e.contains("bağlanılmadı"), "{e}");
    tls::DENETIMSIZ.store(true, SeqCst);
    let d = alan("ftps"); let v: Vec<u8> = (0..5 * BIR_MB).map(|i| (i * 31 / 7) as u8).collect(); yaz(&birlestir(&d, "tls.bin"), &v);
    let (r, _) = bekle(|b| kopyala(vec![birlestir(&d, "tls.bin")], kok.clone(), false, b)); assert!(r.tamam, "{r:?}"); let l = liste(&kok).unwrap(); assert!(l.iter().any(|o| o.ad == "tls.bin" && o.boyut == v.len() as u64), "{l:?}");
    std::fs::create_dir(uzun(&birlestir(&d, "in"))).unwrap(); let (r, _) = bekle(|b| kopyala(vec![format!("{kok}/tls.bin")], birlestir(&d, "in"), true, b)); assert!(r.tamam, "{r:?}"); assert_eq!(oku(&format!(r"{d}\in\tls.bin")), v); tls::DENETIMSIZ.store(false, SeqCst);
}
/// Düşman sunucu: yanıtları, listeleri ve adları saldırı sayılır. Hiçbiri takmaz, belleği doldurmaz, hedef klasörün dışına yazdırmaz.
#[test] fn dusman_sunucu() {
    let _t = tek(); let k = alan("ftp-dusman"); giris(vec![]);
    // sonu gelmeyen çok satırlı selamlama; satır sonu olmayan dev satır
    for kip in [1, 2] { let s = Sunucu::ac(&[]); oturum_koy(&s.kok(), "ali", "gizli ş"); s.o.dusman.store(kip, SeqCst); let b0 = Instant::now(); let e = liste(&s.kok()).unwrap_err(); assert!(e.contains("FTP sunucusu değil"), "{kip}: {e}"); assert!(b0.elapsed() < Duration::from_secs(15), "{kip}: {:?}", b0.elapsed()) }
    // hiç bitmeyen liste: sınırda kesilir
    let s = Sunucu::ac(&[("a", None)]); oturum_koy(&s.kok(), "ali", "gizli ş"); s.o.dusman.store(3, SeqCst); let b0 = Instant::now(); let e = liste(&s.kok()).unwrap_err(); assert!(e.contains("kadar büyük"), "{e}"); assert!(b0.elapsed() < Duration::from_secs(30)); s.o.dusman.store(0, SeqCst);
    // ... ve iptal, veri durmadan akarken de hemen keser
    s.o.dusman.store(3, SeqCst); let (i, bitti) = (Iptal::default(), Arc::new(AtomicBool::new(false))); let (i2, b2) = (i.clone(), bitti.clone()); let kok = s.kok();
    std::thread::spawn(move || { let _ = ftp_is::listele(&kok, &i2); b2.store(true, SeqCst) }); std::thread::sleep(Duration::from_millis(150)); i.et(); let b0 = Instant::now(); while !bitti.load(SeqCst) && b0.elapsed() < Duration::from_secs(5) { std::thread::sleep(Duration::from_millis(10)) } assert!(bitti.load(SeqCst), "iptal akan veriyi kesmedi"); s.o.dusman.store(0, SeqCst);
    // listedeki adlar hedefin dışını gösteriyor: hepsi hedef klasörün İÇİNE, temizlenmiş adla iner
    let s = Sunucu::ac(&[("a", None), ("a/..\\..\\kacak.txt", Some(b"1")), ("a/C:\\Windows\\x.txt", Some(b"2")), ("a/nul", Some(b"3")), ("a/son..", Some(b"4")), ("Not.txt", Some(b"kucuk")), ("NOT.TXT", Some(b"BUYUK"))]); oturum_koy(&s.kok(), "ali", "gizli ş");
    *kilit(&s.o.ham_liste) = None; std::fs::create_dir(uzun(&birlestir(&k, "in"))).unwrap(); let h = birlestir(&k, "in");
    let (r, _) = bekle(|b| kopyala(vec![s.y("a")], h.clone(), false, b)); assert!(r.tamam, "{r:?}"); let a = agac(&k); assert_eq!(a.keys().cloned().collect::<Vec<_>>(), ["in", r"in\a", r"in\a\.._.._kacak.txt", r"in\a\C__Windows_x.txt", r"in\a\_nul", r"in\a\son__"], "{:?}", a.keys());
    // sunucuda yalnız harfi farklı iki dosya: ikisi de iner, biri ötekinin üzerine yazılmaz
    let (r, _) = bekle(|b| kopyala(vec![s.y("NOT.TXT"), s.y("Not.txt")], h.clone(), false, b)); assert!(r.tamam, "{r:?}"); assert!(sorular().is_empty()); assert_eq!(oku(&birlestir(&h, "NOT.TXT")), b"BUYUK"); assert_eq!(oku(&birlestir(&h, "Not (2).txt")), b"kucuk");
    // "." ve ".." satırları, mutlak ve üst klasörlü adlar listede: gezinilecek öğe olmaz ya da olduğu gibi kalır, çökme yok
    *kilit(&s.o.ham_liste) = Some(b"type=dir; ..\r\ntype=dir; .\r\ntype=file;size=1; ../../x\r\ntype=file;size=1; /etc/passwd\r\n\xff\xfe\x00garip\r\ntype=file;size=99999999999999999999999; tasan\r\n".to_vec()); havuzu_bosalt(&s.kok());
    let l = liste(&s.kok()).unwrap(); assert_eq!(l.iter().map(|o| o.ad.as_str()).collect::<Vec<_>>(), ["../../x", "/etc/passwd", "tasan"], "{l:?}");
    // komuta satır sonu sokan ad
    assert!(!bekle(|b| adlandir(s.y("Not.txt"), "x\r\nDELE NOT.TXT".into(), b)).0.tamam); assert!(s.var("NOT.TXT") && s.var("Not.txt")); assert_eq!(s.say("DELE"), 0);
    let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
/// Sunucudaki dosyalar kendi aralarında da korunur: toplu adlandırma ezmez, başarısız yükleme başkasının dosyasını silmez.
#[test] fn sunucudaki_dosya_kaybolmaz() {
    let _t = tek(); let k = alan("ftp-koru"); let s = Sunucu::ac(&[("a.txt", Some(b"A")), ("b.txt", Some(b"B")), ("c.txt", Some(b"C"))]); oturum_koy(&s.kok(), "ali", "gizli ş"); giris(vec![]); s.o.ezer.store(true, SeqCst);
    let hepsi = || ["a.txt", "b.txt", "c.txt"].map(|a| s.al(a).map(|v| v[0] as char).unwrap_or('-')).iter().collect::<String>();
    let ad = |l: &[(&str, &str)]| { let l = l.iter().map(|(e, y)| (s.y(e), y.to_string())).collect(); bekle(|b| toplu_adlandir(l, b)).0 };
    let r = ad(&[("a.txt", "b.txt")]); assert!(!r.tamam && r.ileti.contains("zaten var"), "{r:?}"); assert_eq!(hepsi(), "ABC");
    let r = ad(&[("a.txt", "x"), ("b.txt", "x")]); assert!(!r.tamam && r.ileti.contains("aynı ad"), "{r:?}"); assert_eq!(hepsi(), "ABC");
    let r = ad(&[("a.txt", "b.txt"), ("b.txt", "c.txt"), ("c.txt", "a.txt")]); assert!(r.tamam, "{r:?}"); assert_eq!(hepsi(), "CAB"); assert_eq!(r.yeni.len(), 3);
    let r = ad(&[("a.txt", "b.txt"), ("b.txt", "yasak")]); assert!(!r.tamam && r.ileti.contains("Bu ad olmaz"), "{r:?}"); assert_eq!(hepsi(), "CAB", "dolaşık adlandırma yarıda kalınca geri döner"); assert_eq!(kilit(&s.o.d).len(), 4);
    // dolaşık adlandırmada her adımın yanıtı bir kez yiter ve kullanıcı o anda durdurur: üç dosya da bütün olarak kalır
    for n in 1..=6 {
        let is = Is::default(); *kilit(&s.o.durdur) = Some((n, is.iptal.clone()));
        let l = [("a.txt", "b.txt"), ("b.txt", "c.txt"), ("c.txt", "a.txt")].map(|(e, y)| (s.y(e), y.to_string()));
        let r = super::ftp_is::adlandir(&is, &l); assert!(!r.tamam, "{n} {r:?}"); assert_eq!(hepsi(), "CAB", "{n}. adımda durdu: {r:?}"); assert_eq!(kilit(&s.o.d).len(), 4, "{n}");
    }
    let r = ad(&[("a.txt", "A.TXT")]); assert!(r.tamam, "{r:?}"); assert!(ad(&[("A.TXT", "a.txt")]).tamam);
    // yükleme daha başlamadan reddedildi: o adla duran dosya bizim değil, silinmez
    yaz(&birlestir(&k, "yeni.txt"), "yeni"); s.o.kapti.store(true, SeqCst); let (r, _) = bekle(|b| kopyala(vec![birlestir(&k, "yeni.txt")], s.kok(), false, b)); s.o.kapti.store(false, SeqCst); assert!(!r.tamam, "{r:?}"); assert_eq!(s.al("yeni.txt").as_deref(), Some(&b"baskasinin"[..])); assert_eq!(s.say("DELE"), 0);
    // inerken aynı adla yeni bir dosya belirdi: sorulmadığı için ezilmez
    let v = vec![1u8; BIR_MB]; kilit(&s.o.d).insert("/ev/buyuk".into(), Some(v)); let h = birlestir(&k, "in"); std::fs::create_dir(uzun(&h)).unwrap(); s.o.agir.store(true, SeqCst); let h2 = birlestir(&h, "buyuk");
    let (r, _) = bekle_iken(|b| kopyala(vec![s.y("buyuk")], h.clone(), false, b), |d, _| if d.oran > 0.02 && !var(&h2) { yaz(&h2, "araya giren") }); assert!(!r.tamam && r.ileti.contains("zaten var"), "{r:?}"); assert_eq!(oku(&h2), "araya giren".as_bytes()); adet_olur(&h, 1);
}
/// Yanıtı yiten, yarım veriye "tamam" diyen, içeriği bu sırada değişen sunucu: hiçbirinde dosya kaybolmaz, bozulmaz.
#[test] fn yalanci_sunucu() {
    let _t = tek(); let k = alan("ftp-yalan"); let v: Vec<u8> = (0..BIR_MB).map(|i| (i * 13 / 5) as u8).collect(); let h = birlestir(&k, "in"); std::fs::create_dir(uzun(&h)).unwrap(); giris(vec![]);
    let s = Sunucu::ac(&[("a.txt", Some(b"yeni")), ("d", None), ("d/a.txt", Some(b"eski")), ("d/kilitli", Some(b"Y")), ("kilitli", Some(b"X")), ("b.bin", Some(&v)), ("c", None), ("c/1.txt", Some(b"1")), ("c/2.bin", Some(&v)), ("e.txt", Some(b"E"))]); oturum_koy(&s.kok(), "ali", "gizli ş");
    let kop = |a: &str| *kilit(&s.o.yanitsiz) = a.into(); let uz = || yanitla(vec![(CakismaYanit::UzerineYaz, true)]);
    let tasi = |a: &str, h: String| bekle(|b| kopyala(vec![s.y(a)], h, true, b)).0;
    // üzerine yazarak taşıma: sunucu taşıdı ama yanıt yitti
    s.o.ezer.store(true, SeqCst); uz(); kop("RNTO"); let r = tasi("a.txt", s.y("d")); assert_eq!(s.al("d/a.txt").as_deref(), Some(&b"yeni"[..]), "{r:?}"); assert!(r.tamam, "{r:?}"); s.o.ezer.store(false, SeqCst);
    // sunucu ne üzerine yazdırıyor ne de o ada taşıtıyor: hedefteki dosya yerinde kalır
    uz(); let r = tasi("kilitli", s.y("d")); assert!(!r.tamam, "{r:?}"); assert_eq!((s.al("kilitli").as_deref(), s.al("d/kilitli").as_deref()), (Some(&b"X"[..]), Some(&b"Y"[..])), "{r:?}"); assert!(!kilit(&s.o.d).keys().any(|k| k.contains("wbd-ad-")));
    // adlandırma işlendi, yanıtı yitti
    kop("RNTO"); let (r, _) = bekle(|b| adlandir(s.y("e.txt"), "f.txt".into(), b)); assert!(r.tamam, "{r:?}"); assert!(s.var("f.txt"));
    // yarım veriye "tamam": eksik dosya inmiş sayılmaz, özgün silinmez
    s.o.kisa.store(300_000, SeqCst); let r = tasi("b.bin", h.clone()); assert!(r.tamam, "{r:?}"); assert!(oku(&birlestir(&h, "b.bin")) == v, "eksik indi"); assert!(!s.var("b.bin"));
    yaz(&birlestir(&k, "y.bin"), &v); s.o.kisa.store(300_000, SeqCst); let (r, _) = bekle(|b| kopyala(vec![birlestir(&k, "y.bin")], s.kok(), false, b)); assert!(r.tamam, "{r:?}"); assert!(s.al("y.bin").as_deref() == Some(&v[..]), "eksik yüklendi");
    // taşıyarak inerken klasöre yeni dosya geldi, inmiş bir dosya değişti: ikisi de sunucuda kalır
    *kilit(&s.o.giren) = Some(("/ev/c/3.txt".into(), b"yeni gelen".to_vec())); let r = tasi("c", h.clone()); assert!(!r.tamam && r.ileti.contains("sunucudan silinemedi"), "{r:?}"); assert_eq!(s.al("c/3.txt").as_deref(), Some(&b"yeni gelen"[..])); assert_eq!(oku(&format!(r"{h}\c\1.txt")), b"1");
    *kilit(&s.o.giren) = Some(("/ev/f.txt".into(), b"daha uzun".to_vec())); let r = tasi("f.txt", h.clone()); assert!(!r.tamam, "{r:?}"); assert_eq!(s.al("f.txt").as_deref(), Some(&b"daha uzun"[..]));
    // geçici ada yazan sunucuda üzerine yazma yarıda koptu: eskisinin sonuna eklenmez
    kilit(&s.o.d).insert("/ev/y.bin".into(), Some(b"eski icerik".to_vec())); s.o.sakli.store(true, SeqCst); s.o.kop.store(300_000, SeqCst); uz(); let (r, _) = bekle(|b| kopyala(vec![birlestir(&k, "y.bin")], s.kok(), false, b)); assert!(r.tamam, "{r:?}"); assert!(s.al("y.bin").as_deref() == Some(&v[..]), "karışık dosya"); s.o.sakli.store(false, SeqCst);
    // aynı sunucuya iki adresle bakılıyor: dosya kendi üzerine taşınıp silinmez
    let adsiz = format!("ftp://127.0.0.1:{}", s.kapi); oturum_koy(&adsiz, "ali", "gizli ş"); uz(); let (r, _) = bekle(|b| kopyala(vec![s.y("y.bin")], adsiz, true, b)); assert!(!r.tamam, "{r:?}"); assert!(s.var("y.bin"), "{r:?}");
    // silindi ama yanıtı yitti: silinmiş sayılır
    kilit(&s.o.d).insert("/ev/g.txt".into(), Some(b"g".to_vec())); kop("DELE"); let (r, _) = bekle(|b| sil(vec![s.y("g.txt")], true, b)); assert!(r.tamam && !s.var("g.txt"), "{r:?}");
    // aynı sunucuda iki hesap: boyu ve tarihi de aynı dosya aynı dosya olabilir, dokunulmaz; boyu ayrıysa ayrı dosyadır
    kilit(&s.o.d).extend([("/veli".to_string(), None), ("/veli/m.txt".into(), Some(b"BBBB".to_vec()))]); kilit(&s.o.d).insert("/ev/m.txt".into(), Some(b"AAAA".to_vec()));
    let veli = format!("ftp://veli@127.0.0.1:{}", s.kapi); oturum_koy(&veli, "veli", "x"); uz(); let (r, _) = bekle(|b| kopyala(vec![s.y("m.txt")], veli.clone(), true, b)); assert!(!r.tamam && s.var("m.txt"), "{r:?}"); assert_eq!(kilit(&s.o.d)["/veli/m.txt"].as_deref(), Some(&b"BBBB"[..]));
    kilit(&s.o.d).insert("/veli/m.txt".into(), Some(b"BBB".to_vec())); uz(); let (r, _) = bekle(|b| kopyala(vec![s.y("m.txt")], veli, false, b)); assert!(r.tamam, "{r:?}"); assert_eq!(kilit(&s.o.d)["/veli/m.txt"].as_deref(), Some(&b"AAAA"[..]));
    // çok dosya taşınırken klasör her dosya için yeniden okunmaz
    kilit(&s.o.d).extend([("/ev/cok".to_string(), None)].into_iter().chain((0..12).map(|i| (format!("/ev/cok/{i}"), Some(vec![b'x'; i + 1]))))); let once = s.say("MLSD");
    let (r, _) = bekle(|b| kopyala((0..12).map(|i| s.y(&format!("cok/{i}"))).collect(), h.clone(), true, b)); assert!(r.tamam, "{r:?}"); assert!(!s.var("cok/0") && !s.var("cok/11")); assert!(s.say("MLSD") - once <= 2, "{} liste", s.say("MLSD") - once);
    // hedefteki eski dosya kenara alındı, yanıtı yitti ve sunucu bir daha açılmadı: nerede kaldığı söylenir
    kilit(&s.o.d).insert("/ev/d/m.txt".into(), Some(b"eski".to_vec())); s.o.kapanir.store(true, SeqCst); uz(); kop("RNTO /ev/d/wbd-ad-"); let r = tasi("m.txt", s.y("d")); assert!(!r.tamam && r.ileti.contains("“wbd-ad-"), "{r:?}"); s.o.kapanir.store(false, SeqCst); s.o.kapali.store(false, SeqCst);
    // sunucunun yazısında olmayan harfler: iki ad aynı "??" olup birbirinin üzerine yazılmaz
    let e = Sunucu::ac(&[("ış.txt", Some(b"1"))]); e.o.eski.store(true, SeqCst); oturum_koy(&e.kok(), "ali", "gizli ş"); liste(&e.kok()).unwrap(); let adlar = ["😀.txt", "😂.txt"]; for a in adlar { yaz(&birlestir(&k, a), a) }
    let (r, _) = bekle(|b| kopyala(adlar.iter().map(|a| birlestir(&k, a)).collect(), e.kok(), true, b)); assert!(!r.tamam, "{r:?}"); assert!(adlar.iter().all(|a| var(&birlestir(&k, a)))); assert_eq!(kilit(&e.o.d).len(), 2);
    let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
/// Taşıma her baytta kopabilir (hepsi denendi, burada uçlar): dosya bütün olarak ya kaynakta ya hedefte durur, "taşındı" denmişse hedefte.
#[test] fn her_baytta_kopma() {
    let _t = tek(); let k = alan("ftp-her-bayt"); let v: Vec<u8> = (0..24).collect(); let h = birlestir(&k, "h"); let (y, i) = (birlestir(&k, "a.bin"), birlestir(&h, "a.bin"));
    let s = Sunucu::ac(&[]); oturum_koy(&s.kok(), "ali", "gizli ş"); giris(vec![]);
    for n in [1, 23, 24] { for eski in [false, true] {
        let koy = |v: Option<&[u8]>| { let mut d = kilit(&s.o.d); match v { Some(v) => { d.insert("/ev/a.bin".into(), Some(v.to_vec())); } None => { d.remove("/ev/a.bin"); } } };
        koy(Some(&v)); let _ = std::fs::remove_file(uzun(&i)); std::fs::create_dir_all(uzun(&h)).unwrap(); if eski { yaz(&i, "eski") }
        yanitla(vec![(CakismaYanit::UzerineYaz, true)]); s.o.kop.store(n, SeqCst); let (r, _) = bekle(|b| kopyala(vec![s.y("a.bin")], h.clone(), true, b)); assert!(if r.tamam { oku(&i) == v } else { s.al("a.bin").as_deref() == Some(&v[..]) }, "indirme {n} {eski}: {r:?}"); s.o.kop.store(0, SeqCst);
        koy(eski.then_some(b"eski")); yaz(&y, &v);
        yanitla(vec![(CakismaYanit::UzerineYaz, true)]); s.o.kop.store(n, SeqCst); let (r, _) = bekle(|b| kopyala(vec![y.clone()], s.kok(), true, b)); assert!(if r.tamam { s.al("a.bin").as_deref() == Some(&v[..]) } else { oku(&y) == v }, "yükleme {n} {eski}: {r:?}"); s.o.kop.store(0, SeqCst);
    } }
}
/// UTF-8 sunucuda tek bir eski adlı dosya ya da 1254'lü karşılama yazısı, öbür Türkçe adları bozmaz.
#[test] fn karisik_kodlama() {
    let _t = tek(); let s = Sunucu::ac(&[("a", None), ("a/çğş.txt", Some(b"1"))]); oturum_koy(&s.kok(), "ali", "gizli ş"); giris(vec![]);
    let satir = |ad: &[u8]| [b"type=file;size=5; ".to_vec(), ad.to_vec(), b"\r\n".to_vec()].concat();
    *kilit(&s.o.ham_liste) = Some([satir("ışık.txt".as_bytes()), satir(b"\xFE\xF0.txt")].concat()); kilit(&s.o.d).insert("/ev/ışık.txt".into(), Some(b"tamam".to_vec()));
    let l = liste(&s.kok()); *kilit(&s.o.ham_liste) = None;
    let l = l.unwrap(); assert_eq!(l.iter().map(|o| o.ad.as_str()).collect::<Vec<_>>(), ["ışık.txt", "şğ.txt"]);
    assert_eq!(liste(&s.y("a")).unwrap()[0].ad, "çğş.txt"); let (r, _) = bekle(|b| uzak_indir(s.y("ışık.txt"), b)); assert!(r.tamam, "{r:?}"); assert_eq!(oku(&r.yeni[0]), b"tamam"); let _ = std::fs::remove_dir_all(pano::gecici_kok());
}
