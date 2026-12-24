//! Yardımcı sürecin kabuk işleri: yüklü uygulamalar, kısayol çözme, sağ tık menüsü. Hepsi tek iş parçacıklı COM dairesinde çağrılır.
use super::{Cozum, MenuOge, UYGULAMALAR, Uygulama, protokol::Kurulu};
use crate::sistem::simge_cikar::{Pidl, bitmap, metin, ulasilir, uzakta};
use windows::{
    Win32::{
        Foundation::*, Globalization::*, Graphics::Gdi::HBITMAP,
        Storage::{EnhancedStorage::*, FileSystem::*},
        System::Com::CoTaskMemFree,
        UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*},
    },
    core::*,
};

const PAKET_KLASORU: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 15 };

fn yazi(p: Result<PWSTR>) -> Option<String> { unsafe { let p = p.ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.filter(|s| !s.is_empty()) } }
fn ozellik(o: &IShellItem2, k: &PROPERTYKEY) -> String { yazi(unsafe { o.GetString(k) }).unwrap_or_default() }
fn govde(yol: &str) -> &str { let d = yol.rsplit(['\\', '/']).next().unwrap_or(yol); d.rfind('.').filter(|i| *i > 0).map_or(d, |i| &d[..i]) }
fn diskte(yol: &str) -> bool { matches!(yol.as_bytes(), [h, b':', b'\\', ..] if h.is_ascii_alphabetic()) }

/// Uygulama öğesinin programı; başka programı aracı kullananlarda (cmd /k …) boş: yoksa her komut penceresi o uygulama sanılır.
fn programi(o: &IShellItem2) -> String {
    let h = ozellik(o, &PKEY_Link_TargetParsingPath);
    if h.eq_ignore_ascii_case("::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}") { return std::env::var("SystemRoot").map(|w| format!(r"{w}\explorer.exe")).unwrap_or_default() } // Dosya Gezgini
    const ARACI: [&str; 13] = ["cmd", "powershell", "pwsh", "control", "mmc", "rundll32", "explorer", "msiexec", "wscript", "cscript", "java", "javaw", "pythonw"];
    if !diskte(&h) || !h.to_ascii_lowercase().ends_with(".exe") || ARACI.contains(&govde(&h).to_ascii_lowercase().as_str()) && !ozellik(o, &PKEY_Link_Arguments).is_empty() { String::new() } else { h }
}
/// "Tüm uygulamalar" (`shell:AppsFolder`), ada göre sıralı. Sayım yarıda kesilirse None: eksik liste "kaldırıldı" sanılmasın.
/// Tek tek okunamayan öğe (bozuk kayıt, boş ad) atlanır: biri yüzünden bütün liste sonsuza dek "okunamadı" kalmasın.
pub fn uygulamalar() -> Option<Vec<Kurulu>> {
    unsafe {
        let k: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).ok()?;
        let e: IEnumShellItems = k.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut l = Vec::new();
        loop {
            let (mut b, mut n) = ([const { None }; 64], 0);
            e.Next(&mut b, Some(&mut n)).ok()?;
            if n == 0 { break }
            for o in b.into_iter().take(n as usize) {
                let Some(o) = o.and_then(|o| o.cast::<IShellItem2>().ok()) else { continue };
                let (Some(ad), Some(no)) = (yazi(o.GetDisplayName(SIGDN_NORMALDISPLAY)), yazi(o.GetDisplayName(SIGDN_PARENTRELATIVEPARSING))) else { continue };
                let (paket, hedef) = (ozellik(&o, &PAKET_KLASORU), ozellik(&o, &PKEY_Link_TargetParsingPath));
                l.push(Kurulu { u: Uygulama { ad, yol: format!("{UYGULAMALAR}{no}"), exe: programi(&o) }, iz: if hedef.is_empty() { paket } else { hedef } });
            }
        }
        l.sort_by(|a, b| sirala(&a.u.ad, &b.u.ad).then_with(|| a.u.yol.cmp(&b.u.yol)));
        (!l.is_empty()).then_some(l)
    }
}
/// Kullanıcının dilinde alfabetik sıra (ç, ğ, ı, ö, ş, ü yerinde).
fn sirala(a: &str, b: &str) -> std::cmp::Ordering {
    let u = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    // eşit ya da karşılaştırılamadı (0): sıra yine tutarlı olsun, tutarsız sıralamada `sort` paniğe girer
    match unsafe { CompareStringEx(PCWSTR::null(), LINGUISTIC_IGNORECASE | NORM_LINGUISTIC_CASING, &u(a), &u(b), None, None, None) } { CSTR_LESS_THAN => std::cmp::Ordering::Less, CSTR_GREATER_THAN => std::cmp::Ordering::Greater, _ => a.cmp(b) }
}

/// Kısayol, uygulama kimliği ya da program yolu → program, kimlik, görünen ad.
pub fn coz(yol: &str) -> Cozum {
    let kucuk = yol.to_lowercase();
    let var = |p: &str| uzakta(p) || std::path::Path::new(p).is_file(); // ağdaki hedef yoklanmaz: kapalı sunucu saniyelerce bekletir
    let exe = if kucuk.starts_with("shell:") || kucuk.ends_with(".lnk") {
        let Ok(o) = (unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(yol), None) }) else { return Cozum { ad: govde(yol).into(), ..Default::default() } };
        let kisayol = kucuk.ends_with(".lnk");
        let h = if kisayol { ozellik(&o, &PKEY_Link_TargetParsingPath) } else { programi(&o) };
        let kimlik = if kisayol { ozellik(&o, &PKEY_AppUserModel_ID) } else { yol.split_once('\\').map_or("", |k| k.1).to_string() };
        let ad = if kisayol { govde(yol).to_string() } else { yazi(unsafe { o.GetDisplayName(SIGDN_NORMALDISPLAY) }).unwrap_or_default() };
        return Cozum { exe: if !h.is_empty() && var(&h) { h } else { String::new() }, kimlik, ad };
    } else { yol };
    Cozum { exe: if var(exe) { exe.into() } else { String::new() }, kimlik: String::new(), ad: Some(exe).filter(|e| ulasilir(e)).and_then(aciklama).unwrap_or_else(|| govde(exe).into()) }
}
/// Programın sürüm bilgisindeki açıklaması ("Microsoft Edge").
fn aciklama(exe: &str) -> Option<String> {
    unsafe {
        let y = HSTRING::from(exe);
        let mut v = vec![0u8; GetFileVersionInfoSizeW(&y, None) as usize];
        if v.is_empty() { return None }
        GetFileVersionInfoW(&y, None, v.len() as u32, v.as_mut_ptr() as _).ok()?;
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        let mut dil = [0x0409u16, 0x04B0];
        if VerQueryValueW(v.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut p, &mut n).as_bool() && n >= 4 { dil = std::ptr::read_unaligned(p as *const [u16; 2]) }
        let k = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", dil[0], dil[1]));
        if !VerQueryValueW(v.as_ptr() as _, &k, &mut p, &mut n).as_bool() || n == 0 { return None }
        Some(metin(std::slice::from_raw_parts(p as *const u16, n as usize)).trim().to_string()).filter(|s| !s.is_empty())
    }
}

// ---------- sağ tık menüsü
/// Dosya gezgininin kendi çizdiği (ya da Explorer görünümü olmadan çalışmayan) komutlar: iki kez görünmesin.
const ATLA: [&str; 15] = ["open", "cut", "copy", "paste", "delete", "rename", "properties", "copyaspath", "openas", "view", "arrange", "groupby", "refresh", "undo", "redo"];

/// Okunmuş kabuk menüsü. Komut çalıştırılabilsin diye menü nesnesi bırakılana kadar yaşar.
pub struct KabukMenu { menu: IContextMenu, hmenu: HMENU, _pidller: Vec<Pidl>, dizin: Option<String>, pub ogeler: Vec<MenuOge> }
impl Drop for KabukMenu { fn drop(&mut self) { unsafe { let _ = DestroyMenu(self.hmenu); } } }
fn ust_klasor(y: &str) -> Option<String> { std::path::Path::new(y).parent().map(|p| p.to_string_lossy().to_lowercase()) }
impl KabukMenu {
    /// `zemin`: `yollar[0]` klasörünün boş alanının menüsü. `genis`: Shift ile gelen ek komutlar.
    pub fn ac(sahip: HWND, yollar: &[String], zemin: bool, genis: bool) -> Result<KabukMenu> {
        unsafe {
            let pidl = |y: &String| { let mut p = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(y), None, &mut p, 0, None).ok().filter(|_| !p.is_null()).map(|_| Pidl(p)) };
            let ilk = yollar.first().ok_or_else(Error::empty)?;
            let pidller: Vec<Pidl> = yollar.iter().filter_map(pidl).collect();
            let p0 = pidller.first().ok_or_else(Error::empty)?;
            let menu: IContextMenu = if zemin {
                SHBindToObject::<_, _, IShellFolder>(None, p0.0, None)?.CreateViewObject(sahip)?
            } else if yollar.iter().all(|y| ust_klasor(y) == ust_klasor(ilk)) {
                let ust: IShellFolder = SHBindToParent(p0.0, None)?;
                ust.GetUIObjectOf(sahip, &pidller.iter().map(|p| ILFindLastID(p.0) as *const ITEMIDLIST).collect::<Vec<_>>(), None)?
            } else {
                // arama sonucu: farklı klasörlerin öğeleri masaüstüne göre tam kimlikleriyle verilir
                SHGetDesktopFolder()?.GetUIObjectOf(sahip, &pidller.iter().map(|p| p.0 as *const ITEMIDLIST).collect::<Vec<_>>(), None)?
            };
            let dizin = if zemin { Some(ilk.clone()) } else { std::path::Path::new(ilk).parent().map(|p| p.to_string_lossy().into_owned()) };
            let mut m = KabukMenu { menu, hmenu: CreatePopupMenu()?, _pidller: pidller, dizin, ogeler: Vec::new() };
            m.menu.QueryContextMenu(m.hmenu, 0, 1, 0x7FFF, CMF_EXPLORE | CMF_SYNCCASCADEMENU | if genis { CMF_EXTENDEDVERBS } else { 0 }).ok()?;
            m.ogeler = m.oku(m.hmenu, 0);
            Ok(m)
        }
    }
    fn oku(&self, h: HMENU, derinlik: u32) -> Vec<MenuOge> {
        let mut l = Vec::new();
        for i in 0..unsafe { GetMenuItemCount(Some(h)) }.max(0) as u32 {
            let mut b = [0u16; 520];
            let mut m = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP | MIIM_FTYPE, dwTypeData: PWSTR(b.as_mut_ptr()), cch: 519, ..Default::default() };
            if unsafe { GetMenuItemInfoW(h, i, true, &mut m) }.is_err() { continue }
            if m.fType.0 & MFT_SEPARATOR.0 != 0 { l.push(MenuOge { ayrac: true, ..Default::default() }); continue }
            let ad = temiz_ad(&metin(&b));
            if ad.is_empty() { continue } // eklentinin kendi çizdiği satır: yazısı yok
            let mut alt = Vec::new();
            if !m.hSubMenu.is_invalid() {
                if derinlik >= 3 { continue }
                self.doldur(m.hSubMenu, i);
                alt = self.oku(m.hSubMenu, derinlik + 1);
                if alt.is_empty() { continue }
            } else if derinlik == 0 && ATLA.contains(&self.fiil(m.wID).to_lowercase().as_str()) { continue }
            // -1 ve 1-11 Windows'un yer tutucularıdır, resim değil
            let resim = m.hbmpItem.0 as isize;
            let simge = if (-1..=11).contains(&resim) { None } else { bitmap(HBITMAP(resim as _)).filter(|r| r.en <= 256 && r.boy <= 256) };
            l.push(MenuOge { ad, simge, komut: m.wID, etkin: m.fState.0 & 3 == 0, isaretli: m.fState.0 & MFS_CHECKED.0 != 0, ayrac: false, alt });
        }
        derle(l)
    }
    /// "Gönder", "Birlikte aç" gibi alt menüler ancak açılıyormuş gibi haber verilince dolar.
    fn doldur(&self, alt: HMENU, sira: u32) {
        let (w, l) = (WPARAM(alt.0 as usize), LPARAM(sira as isize));
        unsafe {
            if let Ok(m) = self.menu.cast::<IContextMenu3>() { let _ = m.HandleMenuMsg2(WM_INITMENUPOPUP, w, l, Some(&mut LRESULT(0))); }
            else if let Ok(m) = self.menu.cast::<IContextMenu2>() { let _ = m.HandleMenuMsg(WM_INITMENUPOPUP, w, l); }
        }
    }
    fn fiil(&self, komut: u32) -> String {
        if !(1..=5000).contains(&komut) { return String::new() } // büyük numarada NVIDIA eklentisi çöker
        let mut b = [0u16; 260];
        match unsafe { self.menu.GetCommandString(komut as usize - 1, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), 260) } { Ok(()) => metin(&b), _ => String::new() }
    }
    pub fn calistir(&self, sahip: HWND, komut: u32) -> Result<()> {
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let (genis, dar) = (self.dizin.as_deref().map(HSTRING::from), self.dizin.as_deref().and_then(ansi));
            let f = komut.checked_sub(1).ok_or_else(Error::empty)? as usize;
            let b = CMINVOKECOMMANDINFOEX {
                cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE | SEE_MASK_ASYNCOK, hwnd: sahip, lpVerb: PCSTR(f as _), lpVerbW: PCWSTR(f as _), nShow: SW_SHOWNORMAL.0, ptInvoke: p,
                // bazı eklentiler (Git Bash) yalnız ANSI klasörü okur
                lpDirectory: dar.as_ref().map_or(PCSTR::null(), |d| PCSTR(d.as_ptr())), lpDirectoryW: genis.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())), ..Default::default()
            };
            self.menu.InvokeCommand(&b as *const _ as *const CMINVOKECOMMANDINFO)
        }
    }
}
/// ANSI'ye çevrilemeyen klasör adı bozuk verilmez, hiç verilmez.
fn ansi(s: &str) -> Option<Vec<u8>> {
    let g: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut b = vec![0u8; g.len() * 4];
    let mut kayip = BOOL(0);
    let n = unsafe { WideCharToMultiByte(CP_ACP, WC_NO_BEST_FIT_CHARS, &g, Some(&mut b), PCSTR::null(), Some(&mut kayip)) };
    (n > 0 && !kayip.as_bool()).then(|| { b.truncate(n as usize); b })
}
/// Menü yazısı: sekmeden sonrası (kısayol) ve erişim tuşu işareti atılır. "&&" gerçek "&"dir; "(&N)" bütünüyle gider.
fn temiz_ad(s: &str) -> String {
    let s: Vec<char> = s.split('\t').next().unwrap_or("").chars().collect();
    let (mut y, mut i) = (String::new(), 0);
    while i < s.len() {
        match s[i] {
            '(' if s.get(i + 1) == Some(&'&') && s.get(i + 3) == Some(&')') => i += 4,
            '&' => { if s.get(i + 1) == Some(&'&') { y.push('&'); i += 1 } i += 1 }
            k => { y.push(k); i += 1 }
        }
    }
    y.trim().to_string()
}
/// Süzülen komutlardan artakalan ayraçları atar: baştaki, sondaki, art arda gelenler.
fn derle(l: Vec<MenuOge>) -> Vec<MenuOge> {
    let mut s: Vec<MenuOge> = Vec::new();
    for o in l { if !o.ayrac || s.last().is_some_and(|x| !x.ayrac) { s.push(o) } }
    if s.last().is_some_and(|x| x.ayrac) { s.pop(); }
    s
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn yazilar() {
        for (a, b) in [("&Aç\tEnter", "Aç"), ("Sıkıştı&r", "Sıkıştır"), ("Ar && Ge", "Ar & Ge"), ("送る(&N)", "送る"), ("  &7-Zip ", "7-Zip"), ("a(b)", "a(b)"), ("son&", "son"), ("\tx", "")] { assert_eq!(temiz_ad(a), b, "{a}") }
        assert_eq!(govde(r"C:\a.b\not.pad.exe"), "not.pad"); assert_eq!(govde(r"C:\a\.git"), ".git"); assert_eq!(govde(""), "");
        assert!(diskte(r"C:\x")); assert!(!diskte("https://x")); assert!(!diskte(r"\\s\p"));
        assert!(ansi(r"C:\Klasör").is_some() && ansi(r"C:\送る").is_none()); // "ö" 1252'de de 1254'te de var
    }
    #[test] fn ayraclar() {
        let k = |s: &str| derle(s.chars().map(|c| MenuOge { ad: c.to_string(), ayrac: c == '-', ..Default::default() }).collect()).iter().map(|o| o.ad.clone()).collect::<String>();
        assert_eq!(k("-a--b-"), "a-b"); assert_eq!(k("---"), ""); assert_eq!(k(""), ""); assert_eq!(k("ab"), "ab");
    }
    #[test] fn alfabe() {
        let mut l = ["Zil", "çizim", "Şef", "ırmak", "İncir", "Cam", "Dal", "ığdır", "Izgara", "sel"].to_vec(); l.sort_by(|a, b| sirala(a, b));
        let y = |a: &str| l.iter().position(|x| *x == a).unwrap();
        assert!(sirala("Izgara", "ızgara").is_ne() && sirala("a", "a").is_eq()); // büyük-küçük farkı bile kararlı sıra verir
        assert!(y("Cam") < y("çizim") && y("çizim") < y("Dal") && y("Şef") < y("Zil"));
        // "ş", "s"den ayrı harf yalnız Türkçe sıralamada
        let mut b = [0u16; 85]; let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) } as usize;
        if String::from_utf16_lossy(&b[..n]).starts_with("tr") { assert!(y("sel") < y("Şef")) }
    }
}
