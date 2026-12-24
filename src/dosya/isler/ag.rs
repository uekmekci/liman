//! Ağ yerleri: bilinen sunucular (`ag.txt`), ağ sürücüleri, Windows'un ağ konumları, bilgisayar keşfi, paylaşımlar, sürücü bağlama.
//! Ölü bir bilgisayar Windows'u 20+ saniye bekletir: her çağrı kendi iş parçacığında, süresi dolunca sonucu beklenmez.
use super::{ftp, ftp_is, ortak::*, *};
use crate::cekirdek::ayar;
use std::{collections::HashMap, net::{TcpStream, ToSocketAddrs}, sync::{Mutex, mpsc::{Receiver, RecvTimeoutError, channel}}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, NetworkManagement::{NetManagement::NetApiBufferFree, WNet::*}, Storage::FileSystem::*,
        System::{Com::*, Environment::ExpandEnvironmentStringsW}, UI::{Input::KeyboardAndMouse::GetActiveWindow, Shell::*},
    },
    core::*,
};

/// Bu bilgisayar (sürücüler) ve Ağ.
pub const PC: &str = "wbd:pc";
pub const AG: &str = "wbd:ag";
const DOSYA: &str = "ag.txt";

// ---------- adresler
/// `\\pc` (paylaşımsız sunucu) mu?
pub fn sunucu_mu(y: &str) -> bool { y.starts_with(r"\\") && { let s = y.trim_matches('\\'); !s.is_empty() && !s.contains('\\') } }
fn ozel(y: &str) -> bool { y == PC || y == AG || y.is_empty() }
pub fn ust(y: &str) -> String {
    if ozel(y) { return PC.into() }
    if ftp::ftp_mu(y) { let (k, p) = ftp::bol(y); return if p.is_empty() { AG.into() } else { format!("{k}{}", &p[..p.rfind('/').unwrap_or(0)]) } }
    let t = y.trim_end_matches('\\');
    if t.starts_with(r"\\") { return if sunucu_mu(t) { AG.into() } else { t[..t.rfind('\\').unwrap_or(0)].into() } }
    match ust_klasor(y) { "" => PC.into(), u => u.into() }
}
/// Yol parçaları: "Bu bilgisayar"dan klasörün kendisine.
pub fn zincir(y: &str) -> Vec<String> { let mut l = vec![if y.is_empty() { PC.into() } else { y.to_string() }]; while l.last().unwrap() != PC && l.len() < 200 { l.push(ust(l.last().unwrap())) } l.reverse(); l }
pub fn gorunen_ad(y: &str) -> String {
    match y { PC | "" => return "Bu bilgisayar".into(), AG => return "Ağ".into(), _ => {} }
    if ftp::ftp_mu(y) { let (k, p) = ftp::bol(y); return if p.is_empty() { k[k.find("://").unwrap_or(0) + 3..].into() } else { p.rsplit('/').next().unwrap_or("").into() } }
    if ust_klasor(y).is_empty() && !y.starts_with(r"\\") { return y.into() }
    y.trim_end_matches('\\').rsplit('\\').next().unwrap_or(y).into()
}
/// Adres kutusuna yazılan metinden yol.
pub fn adres_coz(m: &str) -> String {
    let m = m.trim().trim_matches('"').trim();
    let mut t = vec![0u16; 4096];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(m), Some(&mut t)) } as usize;
    let m = if n > 1 && n <= t.len() { String::from_utf16_lossy(&t[..n - 1]) } else { m.to_string() };
    let m = if m.get(..4).is_some_and(|b| b.eq_ignore_ascii_case("ftp.")) { format!("ftp://{m}") } else { m };
    if ftp::ftp_mu(&m) { return ftp::duzelt(&m) }
    if m.starts_with(r"\\") || m.starts_with("//") { let y = m.replace('/', "\\"); let y = y.trim_end_matches('\\'); return if y.len() <= 2 { AG.into() } else { y.into() } }
    if m.is_empty() { return PC.into() }
    if arama::katla(&m) == "ağ" { return AG.into() }
    if m.len() == 2 && m.ends_with(':') { return format!("{m}\\") } // "C:" sürücünün kökü demek
    if m.get(1..3).is_some_and(|k| k == ":\\" || k == ":/") { return std::path::absolute(&m).map_or(m, |y| y.to_string_lossy().into()) } // "..", "/" çözülsün
    m
}

// ---------- bilinen sunucular
fn bilinen() -> Vec<String> { ayar::oku(DOSYA).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect() }
fn degistir(f: impl FnOnce(&mut Vec<String>) -> bool) { static TEK: Mutex<()> = Mutex::new(()); let _t = kilit(&TEK); let mut l = bilinen(); if f(&mut l) && !ayar::yaz(DOSYA, &l.iter().map(|s| format!("{s}\r\n")).collect::<String>()) { static BIR: std::sync::Once = std::sync::Once::new(); BIR.call_once(|| ayar::kaydet_satir("hata.txt", "ag.txt yazılamadı: sunucu listesi güncellenemedi")) } }
fn koku(y: &str) -> Option<String> { if ftp::ftp_mu(y) { Some(ftp::bol(y).0.into()) } else { y.strip_prefix(r"\\").and_then(|s| s.split('\\').next()).filter(|s| !s.is_empty() && !matches!(*s, "?" | ".")).map(|s| format!(r"\\{s}")) } }
/// Başarıyla açılan sunucu listeye girer (bir kez).
pub fn hatirla(y: &str) { if let Some(k) = koku(y) { degistir(|l| { let yeni = !l.iter().any(|x| anahtar(x) == anahtar(&k)); if yeni { l.push(k) } yeni }) } }
pub fn unut(y: &str) { if let Some(k) = koku(y) { degistir(|l| { let n = l.len(); l.retain(|x| anahtar(x) != anahtar(&k)); l.len() < n }); if ftp::ftp_mu(&k) { ftp::unut(&k) } } }
pub fn hatirlaniyor(y: &str) -> bool { koku(y).is_some_and(|k| bilinen().iter().any(|x| x.eq_ignore_ascii_case(&k) && x.trim_end_matches('/').eq_ignore_ascii_case(y.trim_end_matches(['/', '\\'])))) }

/// (ad, yol, ayrıntı)
type Yer = (String, String, String);
static AYRINTI: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
pub fn ayrinti(y: &str) -> Option<String> { kilit(&AYRINTI).as_ref()?.get(y).cloned() }
fn ogeler(l: &[Yer]) -> Vec<Oge> { let mut a = kilit(&AYRINTI); l.iter().map(|(ad, yol, d)| { a.get_or_insert_default().insert(yol.clone(), d.clone()); Oge { ad: ad.clone(), yol: yol.clone(), klasor: true, oznitelik: FILE_ATTRIBUTE_DIRECTORY.0, ..Default::default() } }).collect() }
/// `Z:` → `\\pc\pay`
pub fn unc(surucu: &str) -> Option<String> { let mut t = [0u16; 1024]; let mut n = t.len() as u32; let h = HSTRING::from(surucu.trim_end_matches('\\')); (unsafe { WNetGetConnectionW(&h, Some(PWSTR(t.as_mut_ptr())), &mut n) } == NO_ERROR).then(|| String::from_utf16_lossy(&t).trim_end_matches('\0').to_string()) }
fn suruculer() -> Vec<Yer> {
    let m = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| m & 1 << i != 0).map(|i| format!("{}:\\", (b'A' + i as u8) as char)).filter(|k| unsafe { GetDriveTypeW(&HSTRING::from(&**k)) } == 4).map(|k| { let h = &k[..2]; (match unc(h) { Some(u) => format!("{u} ({h})"), None => format!("Ağ sürücüsü ({h})") }, k.clone(), "Ağ sürücüsü".into()) }).collect()
}
/// Süreli iş: sonucu kanaldan; süresi dolunca beklenmez.
fn ayri<T: Send + 'static>(ad: &str, f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (g, a) = channel();
    let _ = std::thread::Builder::new().name(ad.into()).spawn(move || unsafe { dongu::arka_oncelik(); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); let s = f(); let _ = g.send(s); CoUninitialize() });
    a
}
/// Windows'ta "ağ konumu ekle" ile yapılmış kısayollar.
fn konumlar() -> Vec<Yer> {
    let Some(k) = std::env::var_os("APPDATA").map(|a| format!(r"{}\Microsoft\Windows\Network Shortcuts", a.to_string_lossy())) else { return vec![] };
    let mut l = Vec::new();
    let _ = listele(&k, &mut |x| { if x.oge.klasor && let Some(h) = kisayol_hedefi(&format!(r"{}\target.lnk", x.oge.yol)) { let y = adres_coz(&h); if ftp::ftp_mu(&y) || (y.starts_with(r"\\") && y.len() > 2) { l.push((x.oge.ad, y, "Ağ konumu".into())) } } true });
    l
}
fn kisayol_hedefi(y: &str) -> Option<String> {
    if !var(y) { return None }
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(y), STGM_READ).ok()?;
        let (mut t, mut d) = ([0u16; 1024], WIN32_FIND_DATAW::default());
        let _ = l.GetPath(&mut t, &mut d, SLGP_RAWPATH.0 as u32);
        let s = String::from_utf16_lossy(&t).trim_end_matches('\0').to_string();
        if !s.is_empty() { return Some(s) }
        // FTP konumunun dosya yolu yok; adresi kimlik listesindedir
        let p = l.GetIDList().ok()?;
        let s = SHGetNameFromIDList(p, SIGDN_DESKTOPABSOLUTEPARSING);
        CoTaskMemFree(Some(p as _));
        let s = s.ok()?;
        let r = s.to_string().ok();
        CoTaskMemFree(Some(s.0 as _));
        r
    }
}
/// Bilinen yerler; aynı yol bir kez. Bekletebilir (en çok 3 sn).
pub fn yerler_esz() -> Vec<Yer> {
    let k = ayri("ağ konumları", konumlar);
    let mut l: Vec<Yer> = bilinen().into_iter().map(|y| if ftp::ftp_mu(&y) { (y[y.find("://").unwrap_or(0) + 3..].to_string(), y, "FTP sunucusu".into()) } else { (y.trim_matches('\\').into(), y, "Sunucu".into()) }).collect();
    l.extend(suruculer());
    l.extend(k.recv_timeout(Duration::from_secs(3)).unwrap_or_default());
    tekil(l, &[])
}
fn tekil(l: Vec<Yer>, once: &[Yer]) -> Vec<Yer> { let mut g: std::collections::HashSet<String> = once.iter().map(|x| anahtar(&x.1)).collect(); l.into_iter().filter(|x| g.insert(anahtar(&x.1))).collect() }

// ---------- keşif
fn yazi(p: PWSTR) -> String { if p.is_null() { String::new() } else { unsafe { p.to_string() }.unwrap_or_default() } }
fn wnet() -> Vec<Yer> {
    let mut l = Vec::new();
    unsafe {
        let mut h = HANDLE::default();
        if WNetOpenEnumW(RESOURCE_CONTEXT, RESOURCETYPE_ANY, Default::default(), None, &mut h) != NO_ERROR { return l }
        let mut t = vec![0u64; 4096];
        loop {
            let (mut n, mut b) = (u32::MAX, 32768u32);
            if WNetEnumResourceW(h, &mut n, t.as_mut_ptr() as _, &mut b) != NO_ERROR { break }
            for r in std::slice::from_raw_parts(t.as_ptr() as *const NETRESOURCEW, n as usize) {
                let (y, a) = (yazi(r.lpRemoteName), yazi(r.lpComment));
                if r.dwDisplayType == 2 && sunucu_mu(&y) { l.push((y.trim_matches('\\').into(), y, if a.is_empty() { "Bilgisayar".into() } else { a })) }
            }
        }
        let _ = WNetCloseEnum(h);
    }
    l
}
/// Windows'un Ağ klasörü (WS-Discovery): eski `WNet` listesi yeni bilgisayarlarda çoğunlukla boştur.
fn ag_klasoru() -> Vec<Yer> {
    let t = || -> Result<Vec<Yer>> { unsafe {
        let k: IShellItem = SHGetKnownFolderItem(&FOLDERID_NetworkFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = k.BindToHandler(None, &BHID_EnumItems)?;
        let mut l = Vec::new();
        loop {
            let mut o = [None];
            let mut n = 0;
            if e.Next(&mut o, Some(&mut n)).is_err() || n == 0 { return Ok(l) }
            let Some(o) = o[0].take() else { return Ok(l) };
            let ad = |s| { let p: PWSTR = o.GetDisplayName(s).ok()?; let r = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); r };
            if let Some(y) = ad(SIGDN_DESKTOPABSOLUTEPARSING) && sunucu_mu(&y) { l.push((ad(SIGDN_NORMALDISPLAY).unwrap_or_else(|| y.trim_matches('\\').into()), y, "Bilgisayar".into())) }
        }
    } };
    t().unwrap_or_default()
}
/// Son keşif 1 dakika geçerlidir; süren keşfe ikinci istek de katılır. En çok 10 sn.
fn kesfet_esz(iptal: &Iptal) -> Vec<Yer> {
    static SON: Mutex<Option<(Instant, Vec<Yer>)>> = Mutex::new(None);
    static TEK: Mutex<()> = Mutex::new(());
    let _t = loop { if let Ok(t) = TEK.try_lock() { break t } if iptal.edildi() { return vec![] } std::thread::sleep(Duration::from_millis(100)) };
    if let Some((z, l)) = kilit(&SON).as_ref() && z.elapsed() < Duration::from_secs(60) { return l.clone() }
    let (b, a) = (Instant::now(), [ayri("ağ keşfi", wnet), ayri("ağ klasörü", ag_klasoru)]);
    let mut l = Vec::new();
    for a in a { loop { match a.recv_timeout(Duration::from_millis(100)) { Ok(x) => { l.extend(x); break } Err(RecvTimeoutError::Timeout) if b.elapsed() < Duration::from_secs(10) => {}, _ => break } } }
    // iptal beklemeyi kesmez: yarıda bırakılan keşfin iş parçacıkları 40 sn yaşar, her yeni ziyaret iki tane daha açardı. Sonuç saklanır, sıradaki onu kullanır
    let l = tekil(l, &[]);
    *kilit(&SON) = Some((Instant::now(), l.clone()));
    l
}

// ---------- paylaşımlar
/// Bilgisayar SMB kapısında yanıt veriyor mu? Ad çözülemediyse None (susuyor sayılmaz).
fn sonda(ad: &str) -> Option<bool> {
    static BILINEN: Mutex<Option<HashMap<String, (Instant, bool)>>> = Mutex::new(None);
    if let Some((z, v)) = kilit(&BILINEN).get_or_insert_default().get(ad) && z.elapsed() < Duration::from_secs(if *v { 60 } else { 5 }) { return Some(*v) }
    let l: Vec<_> = (ad, 445).to_socket_addrs().ok()?.take(3).collect();
    let v = l.iter().any(|a| match TcpStream::connect_timeout(a, Duration::from_secs(2)) { Ok(_) => true, Err(e) => e.kind() == std::io::ErrorKind::ConnectionRefused });
    kilit(&BILINEN).get_or_insert_default().insert(ad.into(), (Instant::now(), v));
    Some(v)
}
fn paylasim_oku(ad: &str) -> std::result::Result<Vec<(Yer, bool)>, u32> {
    unsafe {
        let (mut p, mut n, mut t) = (std::ptr::null_mut(), 0, 0);
        let r = NetShareEnum(&HSTRING::from(ad), 1, &mut p, u32::MAX, &mut n, &mut t, None);
        let mut l = Vec::new();
        if (r == 0 || r == 234) && !p.is_null() { for s in std::slice::from_raw_parts(p as *const SHARE_INFO_1, n as usize) { if s.shi1_type.0 & 0xFF == 0 { let (a, d) = (yazi(s.shi1_netname), yazi(s.shi1_remark)); l.push(((a.clone(), format!(r"\\{ad}\{a}"), if d.is_empty() { "Paylaşım".into() } else { d }), s.shi1_type.0 & 0x8000_0000 != 0)) } } }
        if !p.is_null() { NetApiBufferFree(Some(p as _)); }
        if r == 0 || r == 234 { Ok(l) } else { Err(r) }
    }
}
/// Disk paylaşımları; yönetim paylaşımları (`C$`) gizli işaretlidir. Sonuç 10 sn geçerli.
fn paylasimlar_esz(sunucu: &str, iptal: &Iptal) -> std::result::Result<Vec<Oge>, u32> {
    static SON: Mutex<Option<HashMap<String, (Instant, Vec<Oge>)>>> = Mutex::new(None);
    let ad = sunucu.trim_matches('\\').to_string();
    if let Some((z, l)) = kilit(&SON).get_or_insert_default().get(&anahtar(&ad)) && z.elapsed() < Duration::from_secs(10) { return Ok(l.clone()) }
    let (a1, a2) = (ad.clone(), ad.clone());
    let (p, s) = (ayri("paylaşımlar", move || paylasim_oku(&a1)), ayri("ağ sondası", move || sonda(&a2)));
    let (b, mut sessiz) = (Instant::now(), None::<Instant>);
    loop {
        match p.recv_timeout(Duration::from_millis(80)) {
            Ok(r) => { let r = r?; let mut o = ogeler(&r.iter().map(|x| x.0.clone()).collect::<Vec<_>>()); for (o, x) in o.iter_mut().zip(&r) { if x.1 { o.oznitelik |= FILE_ATTRIBUTE_HIDDEN.0 } } kilit(&SON).get_or_insert_default().insert(anahtar(&ad), (Instant::now(), o.clone())); return Ok(o) }
            Err(RecvTimeoutError::Disconnected) => return Err(ERROR_BAD_NETPATH.0),
            Err(_) => {}
        }
        if let Ok(Some(false)) = s.try_recv() { sessiz = Some(Instant::now()) }
        if iptal.edildi() { return Err(ERROR_CANCELLED.0) }
        // sonda sustu dese de listeye 1,5 sn daha tanınır
        if sessiz.is_some_and(|z| z.elapsed() > Duration::from_millis(1500)) || b.elapsed() > Duration::from_secs(25) { return Err(ERROR_BAD_NETPATH.0) }
    }
}
/// Bu hata oturum açınca düzelebilir.
pub fn giris_hatasi(k: u32) -> bool { matches!(k, 5 | 86 | 1326 | 1327 | 1330 | 1331 | 1907 | 2202) }
/// Windows'un kendi oturum penceresi (parolayı biz görmeyiz). Bekletir: kendi iş parçacığında.
fn oturum_esz(yol: &str, pencere: isize) -> u32 {
    if sinamada() { return ERROR_CANCELLED.0 }
    let (y, tur) = if sunucu_mu(yol) { (format!(r"{}\IPC$", yol.trim_end_matches('\\')), RESOURCETYPE_ANY) } else { (yol.split('\\').take(4).collect::<Vec<_>>().join("\\"), RESOURCETYPE_DISK) };
    let mut u: Vec<u16> = y.encode_utf16().chain([0]).collect();
    let r = NETRESOURCEW { dwType: tur, lpRemoteName: PWSTR(u.as_mut_ptr()), ..Default::default() };
    unsafe { WNetAddConnection3W(Some(HWND(pencere as _)), &r, None, None, CONNECT_INTERACTIVE).0 }
}
fn pencere() -> isize { unsafe { GetActiveWindow().0 as isize } }
/// `\\pc\pay` için oturum açtırır; `f(true)`: yeniden denenebilir.
pub fn oturum_ac(yol: String, f: impl FnOnce(bool) + Send + 'static) { let p = pencere(); is(move || { let _ = ayri("ağ oturumu", move || { let r = oturum_esz(&yol, p) == 0; ui(move || f(r)) }); }) }

/// `ftp://…`, `wbd:ag`, `\\bilgisayar`.
pub fn uzak_listele(yol: String, iptal: Iptal, f: Arc<dyn Fn(Parca) + Send + Sync>) {
    let (p, i2) = (pencere(), iptal.clone());
    let ver = move |p: Parca| { let (f, i) = (f.clone(), i2.clone()); ui(move || if !i.edildi() { f(p) }) };
    let v2 = ver.clone();
    // kendi iş parçacığında (ölü sunucu işçi havuzunu tutmasın); onu da arayüz değil işçi açar. Açılamazsa pencere "yükleniyor"da kalmasın
    is(move || if matches!(ayri("uzak liste", move || {
        if yol == AG {
            let l = yerler_esz();
            ver(Parca::Ogeler(ogeler(&l)));
            let k = tekil(kesfet_esz(&iptal), &l);
            if !k.is_empty() { ver(Parca::Ogeler(ogeler(&k))) }
            return ver(Parca::Bitti);
        }
        let r = if ftp::ftp_mu(&yol) { ftp_is::listele(&yol, &iptal) } else if sunucu_mu(&yol) {
            let mut r = paylasimlar_esz(&yol, &iptal);
            if let Err(k) = r && giris_hatasi(k) && oturum_esz(&yol, p) == 0 { r = paylasimlar_esz(&yol, &iptal) }
            if r.is_ok() { hatirla(&yol) }
            r.map_err(|k| format!("{}: {}", yol.trim_matches('\\'), hata_metni(k)))
        } else { Err("Bu yer açılamıyor".into()) };
        match r { Ok(l) => { ver(Parca::Ogeler(l)); ver(Parca::Bitti) } Err(e) => ver(Parca::Hata(e)) }
    }).try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected)) { v2(Parca::Hata(hata_metni(8))) });
}

// ---------- ağ sürücüsü
/// Windows'un "ağ sürücüsü bağla" penceresi; `yol` doluysa adres hazır gelir. Pencerenin sahibi `pencere_`.
pub fn surucu_bagla_is(yol: &str, pencere_: isize) -> Sonuc {
    if sinamada() { return olmadi("Durduruldu") }
    let mut u: Vec<u16> = yol.encode_utf16().chain([0]).collect();
    let mut r = NETRESOURCEW { dwType: RESOURCETYPE_DISK, lpRemoteName: if yol.is_empty() { PWSTR::null() } else { PWSTR(u.as_mut_ptr()) }, ..Default::default() };
    let mut c = CONNECTDLGSTRUCTW { cbStructure: size_of::<CONNECTDLGSTRUCTW>() as u32, hwndOwner: HWND(pencere_ as _), lpConnRes: &mut r, dwFlags: if yol.is_empty() { CONNDLG_USE_MRU } else { Default::default() }, dwDevNum: 0 };
    match unsafe { WNetConnectionDialog1W(&mut c) }.0 {
        0 if (1..=26).contains(&c.dwDevNum) => { let y = format!("{}:\\", (b'A' + c.dwDevNum as u8 - 1) as char); oldu(format!("Bağlandı: {}", &y[..2]), vec![y]) }
        0 => oldu("Bağlandı", vec![]), u32::MAX => olmadi("Durduruldu"), k => olmadi(format!("Bağlanamadı: {}", hata_metni(k))),
    }
}
pub fn surucu_kes_is(yol: &str) -> Sonuc {
    let h = yol.trim_end_matches('\\');
    if h.len() != 2 || !h.ends_with(':') { return olmadi("Bu bir ağ sürücüsü değil") }
    if sinamada() { return olmadi("Durduruldu") }
    match unsafe { WNetCancelConnection2W(&HSTRING::from(h), CONNECT_UPDATE_PROFILE, false) }.0 { 0 => oldu(format!("Bağlantı kesildi: {h}"), vec![]), k => olmadi(format!("Bağlantı kesilemedi: {}", hata_metni(k))) }
}
pub fn etkin_pencere() -> isize { pencere() }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn yollar() {
        for (y, u) in [(PC, PC), (AG, PC), ("ftp://s/a/b", "ftp://s/a"), ("ftp://s/a", "ftp://s"), ("ftp://s", AG), (r"\\pc", AG), (r"\\pc\ortak", r"\\pc"), (r"\\pc\ortak\x", r"\\pc\ortak"), (r"C:\a", r"C:\"), (r"C:\", PC), (r"Z:\", PC)] { assert_eq!(ust(y), u, "{y}") }
        assert_eq!(zincir("ftp://s/a/b"), [PC, AG, "ftp://s", "ftp://s/a", "ftp://s/a/b"]); assert_eq!(zincir(r"\\pc\ortak\x"), [PC, AG, r"\\pc", r"\\pc\ortak", r"\\pc\ortak\x"]); assert_eq!(zincir(r"C:\a\b"), [PC, r"C:\", r"C:\a", r"C:\a\b"]); assert_eq!(zincir(""), [PC]);
        for (y, a) in [(PC, "Bu bilgisayar"), (AG, "Ağ"), ("ftp://ali@s:2121", "ali@s:2121"), ("ftp://s/a/ç d", "ç d"), (r"\\pc", "pc"), (r"\\pc\ortak", "ortak"), (r"C:\a\b", "b"), (r"C:\", r"C:\")] { assert_eq!(gorunen_ad(y), a) }
        for (m, y) in [(r"\\pc\", r"\\pc"), ("//pc/ortak/", r"\\pc\ortak"), ("ftp.ornek.org/pub/", "ftp://ftp.ornek.org/pub"), (r"\\", AG), ("AĞ", AG), (" \"C:\\a b\" ", r"C:\a b"), ("C:", r"C:\"), (r"C:\a\..\b/c", r"C:\b\c"), ("", PC), ("FTP://S/A/", "ftp://s/A")] { assert_eq!(adres_coz(m), y, "{m}") } assert!(adres_coz("%SystemRoot%\\x").to_lowercase().ends_with(r"windows\x"));
        assert!(sunucu_mu(r"\\pc") && sunucu_mu(r"\\pc\") && !sunucu_mu(r"\\pc\ortak") && !sunucu_mu(r"C:\") && !sunucu_mu(r"\\"));
    }
    #[test] fn bilinenler() {
        let _t = super::super::sinama::tek(); sinama_baslat(); let _ = std::fs::remove_file(ayar::yol(DOSYA)); hatirla(r"\\pc\pay\x"); hatirla(r"\\PC"); hatirla("ftp://ali@s:21/a"); hatirla(r"C:\x"); hatirla(r"\\?\C:\x");
        assert_eq!(ayar::oku(DOSYA).as_deref(), Some("\\\\pc\r\nftp://ali@s:21\r\n")); assert!(hatirlaniyor(r"\\PC") && hatirlaniyor("ftp://ali@s:21") && !hatirlaniyor(r"\\pc\pay"));
        let l = yerler_esz(); assert_eq!(&l[..2], [("pc".to_string(), r"\\pc".to_string(), "Sunucu".to_string()), ("ali@s:21".into(), "ftp://ali@s:21".into(), "FTP sunucusu".into())]); ogeler(&l); assert_eq!(super::super::ek_bilgi(r"\\pc").as_deref(), Some("Sunucu"));
        unut("ftp://ali@s:21"); assert_eq!(bilinen(), [r"\\pc"]); let _ = std::fs::remove_file(ayar::yol(DOSYA));
    }
    /// Yalnız okur, yalnız sayı yazar.
    #[test] fn sureler() {
        sinama_baslat(); let i = Iptal::default();
        let b = Instant::now(); let r = paylasimlar_esz(r"\\192.0.2.1", &i); assert!(r.is_err()); assert!(b.elapsed() < Duration::from_secs(8), "ölü bilgisayar {:?}", b.elapsed()); // TEST-NET: hiçbir yerde yok
        let b = Instant::now(); let r = paylasimlar_esz(r"\\localhost", &i); eprintln!("localhost: {:?} paylaşım, {} ms", r.as_ref().map(|l| l.len()), b.elapsed().as_millis()); if let Ok(l) = r { let b = Instant::now(); assert_eq!(paylasimlar_esz(r"\\LOCALHOST", &i).unwrap().len(), l.len()); assert!(b.elapsed() < Duration::from_millis(50)); }
        let b = Instant::now(); let n = kesfet_esz(&i).len(); eprintln!("keşif: {n} bilgisayar, {} ms", b.elapsed().as_millis()); assert!(b.elapsed() < Duration::from_secs(12)); let b = Instant::now(); assert_eq!(kesfet_esz(&i).len(), n); assert!(b.elapsed() < Duration::from_millis(100));
        assert!(giris_hatasi(1326) && !giris_hatasi(53)); assert!(surucu_kes_is(r"C:\a").ileti.contains("ağ sürücüsü değil"));
    }
}
