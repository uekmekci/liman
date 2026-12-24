//! Kabuktan simge ve küçük resim çıkarma. Üçüncü taraf kabuk eklentisi yükleyebilir: yalnız yardımcı süreçte (konak) ya da sınamada çağrılır.
use crate::cekirdek::{Resim, kilit, resim};
use std::{io::Read, sync::Mutex, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, Storage::FileSystem::*,
        System::{Com::*, Environment::ExpandEnvironmentStringsW, LibraryLoader::*},
        UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*},
    },
    core::*,
};

/// `boyut` piksellik simge ya da (`kucuk_resim`) dosyanın içeriğinden küçük resim; o dosya için yoksa None.
/// `*.pdf` dosya türünün, `*` uzantısız dosyanın, `*\` klasörün genel simgesidir (diske bakılmaz). Kısayollarda ok işareti yoktur.
pub fn cikar(yol: &str, boyut: i32, kucuk_resim: bool) -> Option<Resim> {
    if kucuk_resim { return unsafe { kabuktan(&oge(yol)?, boyut, SIIGBF_THUMBNAILONLY) } }
    let uzanti = yol.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if uzanti == "lnk" && let Some(r) = kisayoldan(yol, boyut) { return r }
    // doğrudan dosyadan: kabuk değişen programın eski simgesini önbelleğinden verir
    if matches!(uzanti.as_str(), "exe" | "scr" | "ico") && !yol.starts_with('*') && let Some(r) = dosyadan(yol, 0, boyut) { return Some(r) }
    // küçük boylarda kabuk 48'i küçültür (bulanık); kaynakta o boy ayrıca çizilmiştir
    if boyut < 48 && let Some(r) = turden(yol, boyut) { return Some(r) }
    simge(&oge(yol)?, boyut)
}
/// Dosya türünün kayıt defterindeki simge kaynağından ("dosya,sıra").
fn turden(tur: &str, boyut: i32) -> Option<Resim> {
    if !tur.starts_with('*') { return None }
    let k = super::konak::iliskili(tur, ASSOCSTR_DEFAULTICON);
    let (yol, no) = k.rsplit_once(',')?;
    dosyadan(&genislet(&HSTRING::from(yol.trim().trim_matches('"'))), no.trim().parse().ok()?, boyut)
}
unsafe fn kabuktan(f: &IShellItemImageFactory, b: i32, bayrak: SIIGBF) -> Option<Resim> {
    unsafe { let h = f.GetImage(SIZE { cx: b, cy: b }, bayrak).ok()?; let r = bitmap(h); let _ = DeleteObject(h.into()); r }
}
fn simge(f: &IShellItemImageFactory, boyut: i32) -> Option<Resim> {
    let r = unsafe { kabuktan(f, boyut, SIIGBF_ICONONLY)? };
    // büyük simgesi olmayan programda kabuk, küçük simgeyi büyük boş (ya da çerçeveli) kutuya koyar: küçüğünü iste
    if boyut > 48 && kucuk_kalmis(&r) { return unsafe { kabuktan(f, 48, SIIGBF_ICONONLY) }.or(Some(r)) }
    Some(r)
}
fn kucuk_kalmis(r: &Resim) -> bool {
    if r.en <= 16 || r.boy <= 16 { return false }
    let a = |x: u32, y: u32| r.veri[((y * r.en + x) * 4 + 3) as usize];
    let (o, y) = (r.en / 2, r.boy / 2);
    if a(o, 0) > 0 && a(0, y) > 0 && a(o, 4) == 0 && a(4, y) == 0 { return true }
    let (mut sx, mut sy, mut bx, mut by) = (r.en, r.boy, 0, 0);
    for y in 0..r.boy { for x in 0..r.en { if a(x, y) > 0 { sx = sx.min(x); sy = sy.min(y); bx = bx.max(x + 1); by = by.max(y + 1) } } }
    bx > sx && (bx - sx) * 100 <= r.en * 52 && (by - sy) * 100 <= r.boy * 52
}

/// Dosya var mı diye bakmadan yol çözdürür: genel tür simgesi böyle istenir.
#[implement(IFileSystemBindData)]
struct Hayali(WIN32_FIND_DATAW);
impl IFileSystemBindData_Impl for Hayali_Impl {
    fn SetFindData(&self, _v: *const WIN32_FIND_DATAW) -> Result<()> { Ok(()) }
    fn GetFindData(&self, v: *mut WIN32_FIND_DATAW) -> Result<()> { unsafe { *v = self.0 } Ok(()) }
}
fn oge(yol: &str) -> Option<IShellItemImageFactory> {
    unsafe {
        let Some(tur) = yol.strip_prefix('*') else { return SHCreateItemFromParsingName(&HSTRING::from(yol), None).ok() };
        let klasor = tur == "\\";
        let b = CreateBindCtx(0).ok()?;
        b.SetBindOptions(&BIND_OPTS { cbStruct: size_of::<BIND_OPTS>() as u32, grfMode: STGM_CREATE.0, ..Default::default() }).ok()?;
        let v: IFileSystemBindData = Hayali(WIN32_FIND_DATAW { dwFileAttributes: if klasor { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 }, ..Default::default() }).into();
        b.RegisterObjectParam(STR_FILE_SYS_BIND_DATA, &v).ok()?;
        SHCreateItemFromParsingName(&HSTRING::from(if klasor { r"C:\x".into() } else { format!(r"C:\x{tur}") }), &b).ok()
    }
}

/// Ağ sürücüsü ya da paylaşım (sorusu yerel, beklemez).
pub(super) fn uzakta(yol: &str) -> bool { yol.starts_with(r"\\") || yol.get(..2).is_some_and(|h| h.ends_with(':') && unsafe { GetDriveTypeW(&HSTRING::from(format!(r"{h}\"))) } == 4) }
/// Kapalı sunucuya her dokunuş ~20 sn bekletir ve yardımcıyı öldürtür: paylaşımın kökü ayrı iş parçacığında, kısa süreyle, dakikada bir yoklanır.
pub(super) fn ulasilir(yol: &str) -> bool {
    if !uzakta(yol) { return true }
    static SON: Mutex<Vec<(String, bool, Instant)>> = Mutex::new(Vec::new());
    let kok = std::path::Path::new(yol).components().next().map(|k| format!("{}\\", k.as_os_str().to_string_lossy().to_lowercase())).unwrap_or_default();
    let mut l = kilit(&SON);
    l.retain(|x| x.2.elapsed() < Duration::from_secs(60));
    if let Some(x) = l.iter().find(|x| x.0 == kok) { return x.1 }
    let ((g, a), k) = (std::sync::mpsc::channel(), kok.clone());
    let _ = std::thread::Builder::new().name("ulas".into()).stack_size(1 << 18).spawn(move || { let _ = g.send(std::fs::metadata(k).is_ok()); });
    let var = a.recv_timeout(Duration::from_millis(1000)).unwrap_or(false);
    l.push((kok, var, Instant::now()));
    var
}
/// Kısayolun gösterdiği simge, ok işaretsiz: kendi simgesi, yoksa hedefinki. Hedef aranmaz (`Resolve` diskleri tarar, pencere açar).
/// Some(None): simge şu an ulaşılamayan bir sunucuda; başka yoldan da denenmez.
fn kisayoldan(yol: &str, boyut: i32) -> Option<Option<Resim>> {
    unsafe {
        let k: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        k.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(yol), STGM_READ).ok()?;
        let (mut b, mut no) = ([0u16; 1024], 0);
        if k.GetIconLocation(&mut b, &mut no).is_ok() && b[0] != 0 {
            let y = genislet(&HSTRING::from_wide(&b[..b.iter().position(|k| *k == 0).unwrap_or(0)]));
            if !ulasilir(&y) { return Some(None) }
            if let Some(r) = dosyadan(&y, no, boyut) { return Some(Some(r)) }
        }
        let mut b = [0u16; 1024];
        let mut bilgi = WIN32_FIND_DATAW::default();
        let _ = k.GetPath(&mut b, &mut bilgi, 0);
        let hedef = metin(&b);
        // sıradan belgede türün simgesi yeter: kopmuş ağ sürücüsündeki hedefe dokunulmaz
        if bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 && let Some(t) = super::konak::tur_yolu(&hedef) { return cikar(&t, boyut, false).map(Some) }
        if !ulasilir(&hedef) { return Some(None) }
        if !hedef.is_empty() && !hedef.to_ascii_lowercase().ends_with(".lnk") && let Some(r) = cikar(&hedef, boyut, false) { return Some(Some(r)) }
        let p = Pidl(k.GetIDList().ok()?);
        simge(&SHCreateItemFromIDList::<IShellItemImageFactory>(p.0).ok()?, boyut).map(Some)
    }
}
/// Kendiliğinden bırakılan kabuk kimliği.
pub(super) struct Pidl(pub *mut ITEMIDLIST);
impl Drop for Pidl { fn drop(&mut self) { unsafe { ILFree(Some(self.0)) } } }
pub(super) fn metin(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|k| *k == 0).unwrap_or(b.len())]) }
fn genislet(b: &HSTRING) -> String { let mut c = [0u16; 1024]; unsafe { ExpandEnvironmentStringsW(b, Some(&mut c)); } metin(&c) }

/// exe / dll / ico içindeki `no` sıralı (eksi ise kaynak numaralı) simgenin boyları.
fn boylar(yol: &str, no: i32) -> Option<Vec<u32>> {
    // simge dizini: 6 bayt baş (sonu adet), sonra dosyada 16, kaynakta 14 baytlık girdiler; ilk bayt en (0: 256)
    let oku = |v: &[u8], adim: usize| { let n = u16::from_le_bytes([*v.get(4)?, *v.get(5)?]) as usize; let l: Vec<u32> = v[6..].chunks_exact(adim).take(n).map(|g| if g[0] == 0 { 256 } else { g[0] as u32 }).collect(); (!l.is_empty()).then_some(l) };
    if yol.to_ascii_lowercase().ends_with(".ico") { let mut v = Vec::new(); std::fs::File::open(yol).ok()?.take(4096).read_to_end(&mut v).ok()?; return oku(v.strip_prefix(&[0, 0, 1, 0]).map(|_| &v[..])?, 16) }
    unsafe extern "system" fn sirada(m: HMODULE, _: PCWSTR, ad: PCWSTR, l: isize) -> BOOL {
        let (kalan, k) = unsafe { &mut *(l as *mut (i32, Option<HRSRC>)) };
        if *kalan > 0 { *kalan -= 1; return true.into() }
        *k = Some(unsafe { FindResourceW(Some(m), ad, RT_GROUP_ICON) });
        false.into()
    }
    unsafe {
        let m = LoadLibraryExW(&HSTRING::from(yol), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).ok()?;
        let mut d = (no.max(0), None);
        if no < 0 { d.1 = Some(FindResourceW(Some(m), PCWSTR(no.unsigned_abs() as usize as _), RT_GROUP_ICON)) } else { let _ = EnumResourceNamesW(Some(m), RT_GROUP_ICON, Some(sirada), &mut d as *mut _ as isize); }
        let l = d.1.filter(|k| !k.is_invalid()).and_then(|k| { let p = LockResource(LoadResource(Some(m), k).ok()?); (!p.is_null()).then(|| oku(std::slice::from_raw_parts(p as *const u8, SizeofResource(Some(m), k) as usize), 14))? });
        let _ = FreeLibrary(m);
        l
    }
}
/// Dosyadaki simge: tam boyu, yoksa bir büyüğünden küçültülmüşü; hepsi küçükse en büyüğü (bulanık büyütme yok).
fn dosyadan(yol: &str, no: i32, boyut: i32) -> Option<Resim> {
    let l = boylar(yol, no)?;
    let b = boyut as u32;
    let en_yakin = l.iter().copied().filter(|x| *x >= b).min().or(l.iter().copied().max())?;
    let mut h = HICON::default();
    let r = unsafe {
        if SHDefExtractIconW(&HSTRING::from(yol), no, 0, Some(&mut h), None, en_yakin) != S_OK || h.is_invalid() { return None }
        let r = hicon(h);
        let _ = DestroyIcon(h);
        r?
    };
    if r.en > b { resim::kucult(&r, b, b).ok() } else { Some(r) }
}
fn hicon(h: HICON) -> Option<Resim> {
    unsafe {
        let mut b = ICONINFO::default();
        GetIconInfo(h, &mut b).ok()?;
        let r = pikseller(b.hbmColor).zip(pikseller(b.hbmMask)).map(|((en, boy, mut v), (_, _, m))| {
            // eski simge: saydamlık ayrı maskede (siyah: görünür)
            if v.chunks_exact(4).all(|p| p[3] == 0) { for (p, m) in v.chunks_exact_mut(4).zip(m.chunks_exact(4)) { if m[0] == 0 { p[3] = 255 } else { p.fill(0) } } }
            alfa(&mut v);
            Resim::yeni(en, boy, v)
        });
        let _ = DeleteObject(b.hbmColor.into());
        let _ = DeleteObject(b.hbmMask.into());
        r
    }
}
/// HBITMAP → üstten alta 32 bit BGRA, olduğu gibi.
fn pikseller(h: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 || !(1..=4096).contains(&b.bmWidth) || !(1..=4096).contains(&b.bmHeight.abs()) { return None }
        let (w, hh) = (b.bmWidth, b.bmHeight.abs());
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut v = vec![0u8; (w * hh * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, h, 0, hh as u32, Some(v.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        (n != 0).then_some((w as u32, hh as u32, v))
    }
}
/// Alfayı düzeltir: hepsi 0 ise alfa yoktur (opak); bir kanal alfadan büyükse düz alfadır, önçarpılır.
fn alfa(v: &mut [u8]) {
    if v.chunks_exact(4).all(|p| p[3] == 0) { for p in v.chunks_exact_mut(4) { p[3] = 255 } }
    else if v.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]) { for p in v.chunks_exact_mut(4) { let a = p[3] as u16; for k in &mut p[..3] { *k = ((*k as u16 * a + 127) / 255) as u8 } } }
}
/// HBITMAP → önçarpılmış BGRA. Kabuk bazen düz, bazen önçarpılmış alfa verir.
pub fn bitmap(h: HBITMAP) -> Option<Resim> { let (w, hh, mut v) = pikseller(h)?; alfa(&mut v); Some(Resim::yeni(w, hh, v)) }

#[cfg(test)]
pub(super) mod sinama {
    use super::*;
    use crate::cekirdek::{resim::png_yaz, sinama_baslat};
    fn klasor() -> std::path::PathBuf { let k = std::path::Path::new(&env!("CARGO_MANIFEST_DIR").replace('/', "\\")).join(r"target\sinama\simge"); std::fs::create_dir_all(&k).unwrap(); k }
    /// Sınama için gerçek bir .lnk yazar.
    pub fn kisayol(yol: &std::path::Path, hedef: &str, simge: Option<&str>) {
        unsafe {
            let k: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            k.SetPath(&HSTRING::from(hedef)).unwrap();
            if let Some(s) = simge { k.SetIconLocation(&HSTRING::from(s), 0).unwrap() }
            k.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(yol), true).unwrap();
        }
    }
    #[test] fn alfalar() {
        let mut v = vec![9, 9, 9, 0, 1, 2, 3, 0]; alfa(&mut v); assert_eq!(v, [9, 9, 9, 255, 1, 2, 3, 255]);
        let mut v = vec![200, 100, 0, 128, 0, 0, 0, 0]; alfa(&mut v); assert_eq!(v, [100, 50, 0, 128, 0, 0, 0, 0]); // düz
        let mut v = vec![100, 50, 0, 128, 0, 0, 0, 0]; let k = v.clone(); alfa(&mut v); assert_eq!(v, k); // önçarpılmış
    }
    #[test] fn kucuk_kalanlar() {
        let kur = |f: &dyn Fn(u32, u32) -> bool| Resim::yeni(96, 96, (0..96 * 96).flat_map(|i| [0, 0, 0, if f(i % 96, i / 96) { 255 } else { 0 }]).collect());
        assert!(kucuk_kalmis(&kur(&|x, y| x == 0 || y == 0 || x == 95 || y == 95 || (30..66).contains(&x) && (30..66).contains(&y)))); // çerçeveli
        assert!(kucuk_kalmis(&kur(&|x, y| x < 48 && y < 48)));
        assert!(!kucuk_kalmis(&kur(&|x, y| x > 5 && y > 5 && x < 90))); assert!(!kucuk_kalmis(&kur(&|_, y| (40..56).contains(&y))));
        assert!(!kucuk_kalmis(&kur(&|_, _| false)));
    }
    #[test] fn turler() {
        sinama_baslat();
        let (k, exe) = (klasor(), r"C:\Windows\System32\notepad.exe");
        let (a, b, c) = (k.join("a.lnk"), k.join("b.lnk"), k.join("c.lnk"));
        kisayol(&a, exe, None); kisayol(&b, exe, Some(r"C:\Windows\explorer.exe")); kisayol(&c, r"\\yok.invalid\pay\belge.txt", None);
        let al = |y: &str| { let r = cikar(y, 96, false).unwrap_or_else(|| panic!("simge yok: {y}")); assert_eq!((r.en, r.boy), (96, 96), "{y}"); r };
        let l = [al(exe), al(a.to_str().unwrap()), al(b.to_str().unwrap()), al(r"C:\Windows\explorer.exe"), al("*.txt"), al("*.exe"), al("*"), al("*\\"), al("C:\\")];
        assert!(l[0].veri == l[1].veri, "kısayolda ok işareti kalmış"); assert!(l[2].veri != l[1].veri);
        assert!(l[4].veri != l[5].veri && l[5].veri != l[6].veri && l[6].veri != l[7].veri);
        let b = std::time::Instant::now(); assert!(al(c.to_str().unwrap()).veri == l[4].veri); assert!(b.elapsed().as_millis() < 500, "ağ hedefine dokunuldu");
        // doğrudan okuma kabuğunkiyle aynı simgeyi verir; dosya değişince yenisini
        let fark = |a: &Resim, b: &Resim| a.veri.iter().zip(&*b.veri).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() / a.veri.len() as u64;
        for y in [exe, r"C:\Windows\regedit.exe", r"C:\Windows\explorer.exe"] { for b in [48, 72, 96, 256] { let (d, s) = (cikar(y, b, false).unwrap(), simge(&oge(y).unwrap(), b).unwrap()); assert!(d.en == s.en && fark(&d, &s) < 8, "{y} {b}: {} {} {}", d.en, s.en, fark(&d, &s)); } }
        // tür simgesinin kayıttaki kaynağı kabuğun gösterdiğiyle aynı resimdir
        let (mut bakilan, mut ayri) = (0, 0);
        for t in ["*\\", "*.txt", "*.jpg", "*.png", "*.mp4", "*.mp3", "*.zip", "*.html", "*.dll", "*.bat", "*.ini", "*.reg", "*.rtf", "*.pdf", "*.ttf", "*.xml", "*.js", "*.log", "*.iso", "*.msi"] {
            if let (Some(d), Some(s)) = (turden(t, 48), oge(t).and_then(|o| simge(&o, 48))) { bakilan += 1; if d.en != s.en || fark(&d, &s) >= 8 { ayri += 1 } }
        }
        assert!(bakilan > 10 && ayri <= 2, "tür simgesi: {bakilan} bakıldı, {ayri} farklı");
        assert_eq!(boylar(r"C:\Windows\System32\imageres.dll", -3).map(|l| l.is_empty()), Some(false)); assert!(boylar(k.join("a.lnk").to_str().unwrap(), 0).is_none());
        // görüntü: yan yana
        let mut v = vec![40u8; 96 * 96 * 4 * l.len()];
        for (i, r) in l.iter().enumerate() { for y in 0..96 { for x in 0..96 { let (s, h) = ((y * 96 + x) * 4, (y * 96 * l.len() + i * 96 + x) * 4); let a = r.veri[s + 3] as u32; for c in 0..3 { v[h + c] = (r.veri[s + c] as u32 + 60 * (255 - a) / 255).min(255) as u8 } v[h + 3] = 255; } } }
        png_yaz(&Resim::yeni(96 * l.len() as u32, 96, v), std::path::Path::new("target/simge-turler.png")).unwrap();
        // küçük resim: resim dosyasında var, metinde yok
        let p = k.join("r.png"); png_yaz(&Resim::yeni(300, 150, [20, 90, 200, 255].repeat(300 * 150)), &p).unwrap(); std::fs::write(k.join("m.txt"), "metin").unwrap();
        let r = cikar(p.to_str().unwrap(), 128, true).expect("küçük resim"); assert_eq!((r.en, r.boy), (128, 64)); assert!(r.veri[..4].iter().zip([20, 90, 200, 255]).all(|(a, b)| a.abs_diff(b) < 4));
        assert!(cikar(k.join("m.txt").to_str().unwrap(), 128, true).is_none());
    }
}
