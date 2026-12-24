//! Geri dönüşüm kutusu: atma (yalnız burada Windows'un `IFileOperation` motoru, çünkü kutunun biçimi onun), geri koyma, `$I` kayıtları.
//!
//! Windows'un motoru sığmayan öğeyi sessizce KALICI siler: önce kutunun yeri ve büyüklüğü denetlenir (`engel`), sonra her öğenin
//! gerçekten kutuya gideceği motorun kendisinden doğrulanır (`PreDeleteItem`), gitmeyecekse iş durdurulur.
use super::{ortak::*, *};
use std::{collections::{HashMap, HashSet}, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::Duration};
use windows::{Win32::{Foundation::*, Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser}, Storage::FileSystem::*, System::{Com::*, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::{EnumThreadWindows, GetClassNameW, GetShellWindow, PostMessageW, WM_CLOSE}}}, core::*};

/// Kutudaki öğe: özgün yolu ve (biliniyorsa) kutudaki `$R…` yolu.
#[derive(Clone, Debug, PartialEq)]
pub struct Kutuda { pub yol: String, pub yer: Option<String> }

fn sayi(kok: HKEY, yol: &str, ad: PCWSTR) -> Option<u32> { let (mut v, mut n) = (0u32, 4u32); (unsafe { RegGetValueW(kok, &HSTRING::from(yol), ad, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) } == ERROR_SUCCESS).then_some(v) }
/// Birimin kutusunun aldığı en çok bayt; kutusu yoksa ya da kapalıysa neden.
fn kapasite(kok: &str) -> std::result::Result<u64, String> {
    let k = HSTRING::from(kok);
    if kok.starts_with(r"\\") || unsafe { GetDriveTypeW(&k) } != 3 { return Err("Bu sürücüde geri dönüşüm kutusu yok".into()) }
    const ILKE: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    let ilke = |ad| [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().filter_map(|k| sayi(k, ILKE, ad)).min();
    let mut g = [0u16; 64];
    let guid = unsafe { GetVolumeNameForVolumeMountPointW(&k, &mut g) }.is_ok().then(|| String::from_utf16_lossy(&g)).and_then(|s| Some(s[s.find('{')?..=s.find('}')?].to_string()));
    let yol = guid.map(|g| format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{g}"));
    if ilke(w!("NoRecycleFiles")).is_some_and(|v| v != 0) || yol.as_ref().and_then(|y| sayi(HKEY_CURRENT_USER, y, w!("NukeOnDelete"))).is_some_and(|v| v != 0) { return Err("Geri dönüşüm kutusu bu sürücüde kapalı".into()) }
    let mut toplam = 0u64;
    let _ = unsafe { GetDiskFreeSpaceExW(&k, None, Some(&mut toplam), None) };
    if let Some(y) = ilke(w!("RecycleBinSize")).filter(|y| *y <= 100) { return Ok(toplam / 100 * y as u64) }
    Ok(yol.and_then(|y| sayi(HKEY_CURRENT_USER, &y, w!("MaxCapacity"))).map_or(toplam / 20, |m| (m as u64) << 20))
}
pub fn var_mi(yol: &str) -> bool { kapasite(&birim_koku(yol)).is_ok() }
/// Seçim kutuya gidemeyecekse nedeni ve kalıcı silmenin yine de olup olmayacağı (silmeden ÖNCE, seçimin tamamı için).
pub fn engel(i: &Is, yollar: &[String]) -> Option<(String, bool)> {
    let son = |s: String| Some((s, true));
    let mut birimler: HashMap<String, u64> = HashMap::new();
    i.yaz("Siliniyor", -1.0, "hazırlanıyor");
    for y in yollar {
        if ftp::ftp_mu(y) { return son("Sunucuda geri dönüşüm kutusu yok".into()) }
        if ust_klasor(y).is_empty() { return Some(("Bir sürücü ya da paylaşım silinemez".into(), false)) }
        // kabuk bu adları (üst klasörünkini de) "düzeltir" ve başka bir dosyayı silebilir
        if y.split('\\').skip(1).any(|a| !a.is_empty() && ad_kusuru(a).is_some()) || y.encode_utf16().count() > 258 { return son(format!("“{}” adı ya da yolu geri dönüşüm kutusuna uygun değil", son_ad(y))) }
        let kok = birim_koku(y);
        let sinir = match kapasite(&kok) { Ok(s) => s, Err(e) => return son(e) };
        let t = birimler.entry(kok).or_default();
        *t += iz(y, sinir, &i.iptal).map_or(0, |z| z.boyut);
        if i.dur() { return Some(("Durduruldu".into(), false)) }
        if *t > sinir { return son(format!("Seçilenler geri dönüşüm kutusuna sığmıyor (en çok {})", boyut_yaz(sinir))) }
    }
    None
}

windows::core::link!("shell32.dll" "system" fn SHUpdateRecycleBinIcon());
#[derive(Default)]
struct Olanlar { atilan: Vec<Kutuda>, hatalar: Vec<(String, u32)> }
#[implement(IFileOperationProgressSink)]
struct Izleyici { iptal: Iptal, toplam: usize, durum: Arc<Mutex<Ilerleme>>, o: Arc<Mutex<Olanlar>> }
fn yolu(o: Ref<IShellItem>) -> Option<String> { unsafe { let p = o.as_ref()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s } }
impl IFileOperationProgressSink_Impl for Izleyici_Impl {
    fn PreDeleteItem(&self, bayrak: u32, _: Ref<IShellItem>) -> Result<()> { if self.iptal.edildi() || bayrak & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { Err(E_ABORT.into()) } else { Ok(()) } }
    fn PostDeleteItem(&self, _: u32, o: Ref<IShellItem>, h: HRESULT, yeni: Ref<IShellItem>) -> Result<()> {
        let mut s = kilit(&self.o);
        let yol = yolu(o).unwrap_or_default();
        // kutuya giden öğenin yeni yeri gelir; gelmediyse kabuk onu kalıcı silmiştir: "kutuya taşındı" denmez
        match (h.is_ok(), yolu(yeni)) { (true, Some(r)) => s.atilan.push(Kutuda { yol: yol.clone(), yer: Some(r) }), (true, None) => s.hatalar.push((yol.clone(), KALICI)), _ => s.hatalar.push((yol.clone(), hr(h))) }
        *kilit(&self.durum) = Ilerleme { ne: "Siliniyor".into(), oran: s.atilan.len() as f32 / self.toplam as f32, ayrinti: son_ad(&yol).into() };
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { if self.iptal.edildi() { Err(E_ABORT.into()) } else { Ok(()) } }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}

/// Kendi kodumuz: kabuk öğeyi kutuya koymadan sildi.
const KALICI: u32 = 0xE000_0002;
/// Kabuk, kutuya sığmayan öğe için "kalıcı silinsin mi?" penceresini GİZLİ açar (FOF_NO_UI) ve yanıtını sonsuza dek bekler: iş hiç bitmez.
/// İş sürerken o iş parçacığının iletişim pencereleri kapatılır (= hayır): hiçbir şey silinmez, öğeler hata olarak döner.
unsafe extern "system" fn soruyu_kapat(h: HWND, kapandi: LPARAM) -> BOOL {
    unsafe {
        let mut c = [0u16; 16];
        let n = GetClassNameW(h, &mut c) as usize;
        if c[..n] == [35, 51, 50, 55, 55, 48] { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); (*(kapandi.0 as *const AtomicBool)).store(true, Relaxed) } // "#32770"
    }
    true.into()
}
/// Kutuya atar. Önce `engel` sorulmuş olmalı. Tek iş parçacıklı COM ister (`yurut` böyledir).
pub fn at(i: &Is, yollar: &[String]) -> (Vec<Kutuda>, Vec<String>) {
    #[cfg(test)] assert!(yollar.iter().all(|y| y.contains(r"\target\sinama\")), "sınama kendi alanının dışında silemez");
    // kabuk penceresi yokken motor hiç bitmeyebilir; Explorer yeniden başlıyorsa kısa bir süre bekle
    let kabuk = || !unsafe { GetShellWindow() }.is_invalid();
    for _ in 0..30 { if kabuk() || i.dur() { break } std::thread::sleep(Duration::from_millis(100)) }
    if !kabuk() { return (vec![], vec!["Windows kabuğu çalışmıyor; geri dönüşüm kutusu şimdi kullanılamıyor".into()]) }
    let o = Arc::new(Mutex::new(Olanlar::default()));
    let mut hatalar = Vec::new();
    let (bitti, kapandi, bu) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), unsafe { GetCurrentThreadId() });
    let (b2, k2) = (bitti.clone(), kapandi.clone());
    let _ = std::thread::Builder::new().name("kutu bekçisi".into()).stack_size(1 << 16).spawn(move || while !b2.load(Relaxed) { std::thread::sleep(Duration::from_millis(150)); if !b2.load(Relaxed) { unsafe { let _ = EnumThreadWindows(bu, Some(soruyu_kapat), LPARAM(Arc::as_ptr(&k2) as isize)); } } });
    let mut calis = || -> Result<()> { unsafe {
        let f: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        f.SetOperationFlags(FOF_ALLOWUNDO | FOF_NO_UI | FOF_NO_CONNECTED_ELEMENTS | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE)?;
        let iz: IFileOperationProgressSink = Izleyici { iptal: i.iptal.clone(), toplam: yollar.len(), durum: i.durum.clone(), o: o.clone() }.into();
        f.Advise(&iz)?;
        let mut n = 0;
        for y in yollar { match SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(&**y), None) { Ok(s) => { f.DeleteItem(&s, None)?; n += 1 } Err(e) => hatalar.push(hata_satiri(y, kod(&e))) } }
        if n == 0 { return Ok(()) }
        f.PerformOperations()
    } };
    let r = calis();
    bitti.store(true, Relaxed);
    let s = std::mem::take(&mut *kilit(&o));
    // kabuk yolu kendi yazımıyla döndürür; geri alma bizim yolumuzla eşleşsin
    let bizimki: HashMap<String, &String> = yollar.iter().map(|y| (anahtar(y.trim_end_matches('\\')), y)).collect();
    let atilan: Vec<Kutuda> = s.atilan.into_iter().map(|k| match bizimki.get(&anahtar(&k.yol)).copied() { Some(y) => Kutuda { yol: y.clone(), ..k }, None => k }).collect();
    let bizim = |k: u32| if k == KALICI { "geri dönüşüm kutusuna alınamadı, kalıcı olarak silindi".to_string() } else if k == 0x80004004 || k == 0x80270000 { "geri dönüşüm kutusuna alınamadı".to_string() } else { hata_metni(k) };
    if !i.dur() {
        if kapandi.load(Relaxed) { hatalar.push("Seçilenler geri dönüşüm kutusuna sığmıyor".into()) }
        hatalar.extend(s.hatalar.into_iter().map(|(y, k)| if matches!(k, 32 | 0x80270024 | 0x80270027) { hata_satiri(&y, 32) } else { format!("{}: {}", son_ad(&y), bizim(k)) }));
        if let (Err(e), true) = (r, atilan.len() < yollar.len() && hatalar.is_empty()) { hatalar.push(bas(bizim(kod(&e)))) }
        let giden: HashSet<&String> = atilan.iter().map(|k| &k.yol).collect();
        if hatalar.is_empty() && let Some(y) = yollar.iter().find(|y| !giden.contains(y) && var(y)) { hatalar.push(format!("{}: geri dönüşüm kutusuna alınamadı", son_ad(y))) }
    }
    (atilan, hatalar)
}
fn bas(s: String) -> String { let mut c = s.chars(); c.next().map(|k| k.to_uppercase().chain(c).collect()).unwrap_or_default() }

/// `$I` kaydı: (özgün yol, silinme zamanı). Sürüm 2 (Windows 10+) ve 1.
pub fn kayit_coz(v: &[u8]) -> Option<(String, i64)> {
    if v.len() < 28 { return None }
    let s64 = |i: usize| i64::from_le_bytes(v[i..i + 8].try_into().unwrap());
    let u: Vec<u16> = if s64(0) == 2 {
        let n = i32::from_le_bytes(v[24..28].try_into().unwrap());
        if n <= 0 || 28 + n as usize * 2 > v.len() { return None }
        v[28..28 + n as usize * 2].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()
    } else { v[24..].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect() };
    let s = String::from_utf16_lossy(&u).split('\0').next()?.to_string();
    (!s.is_empty()).then_some((s, s64(16)))
}
fn kullanici_sid() -> Option<String> {
    unsafe {
        let mut j = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).ok()?;
        let (mut t, mut n) = ([0u64; 32], 0);
        let r = GetTokenInformation(j, TokenUser, Some(t.as_mut_ptr() as _), size_of_val(&t) as u32, &mut n);
        let _ = CloseHandle(j);
        r.ok()?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(t.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?;
        let y = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        y
    }
}
/// Yeri bilinmeyen öğeyi kendi biriminin kutusunda özgün yoluyla arar; birden çoksa en yenisi.
pub fn bul(yol: &str) -> Option<String> {
    let mut k = ust_klasor(yol);
    while !k.is_empty() && !var(k) { k = ust_klasor(k) }
    let kok = birim_koku(if k.is_empty() { yol } else { k });
    let mut en: Option<(i64, String)> = None;
    for d in [format!("{kok}$Recycle.Bin\\{}", kullanici_sid()?), format!("{kok}$Recycle.Bin")] {
        let _ = listele(&d, &mut |x| {
            if x.oge.ad.starts_with("$I") && let Some((y, t)) = std::fs::read(uzun(&x.oge.yol)).ok().and_then(|v| kayit_coz(&v)) && ayni(&y, yol) && en.as_ref().is_none_or(|e| t > e.0) {
                let r = birlestir(&d, &format!("$R{}", &x.oge.ad[2..]));
                if var(&r) { en = Some((t, r)) }
            }
            true
        });
    }
    en.map(|e| e.1)
}
/// Kutudakileri özgün yerlerine koyar; dönen: hatalar (öbürleri sürer).
pub fn geri_koy(l: &[Kutuda]) -> Vec<String> {
    let mut h = Vec::new();
    for k in l {
        if var(&k.yol) { h.push(format!("zaten var: {}", k.yol)); continue }
        let Some(r) = k.yer.clone().filter(|r| var(r)).or_else(|| bul(&k.yol)) else { h.push(format!("geri dönüşüm kutusunda bulunamadı: {}", son_ad(&k.yol))); continue };
        let _ = std::fs::create_dir_all(uzun(ust_klasor(&k.yol)));
        match unsafe { MoveFileExW(&w(&r), &w(&k.yol), Default::default()) } {
            Ok(()) => { let _ = std::fs::remove_file(uzun(&birlestir(ust_klasor(&r), &format!("$I{}", son_ad(&r).get(2..).unwrap_or(""))))); duyur(ust_klasor(&k.yol)) }
            Err(e) => h.push(hata_satiri(&k.yol, kod(&e))),
        }
    }
    if !sinamada() { unsafe { SHUpdateRecycleBinIcon() } }
    h
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    /// Kutuda özgün yolu bu çalışma kopyasının `target\sinama\` klasöründe olanları tek tek siler; başka hiçbir öğeye dokunmaz. Dönen: kalan.
    pub fn temizle() -> usize {
        let bizim = anahtar(&format!(r"{}\target\sinama\", env!("CARGO_MANIFEST_DIR").replace('/', "\\")));
        let d = format!("{}$Recycle.Bin\\{}", birim_koku(env!("CARGO_MANIFEST_DIR")), kullanici_sid().unwrap());
        let (mut l, mut kalan) = (Vec::new(), 0);
        let _ = listele(&d, &mut |x| { if x.oge.ad.starts_with("$I") && let Some((y, _)) = std::fs::read(uzun(&x.oge.yol)).ok().and_then(|v| kayit_coz(&v)) && anahtar(&y).starts_with(&bizim) { l.push(x.oge.yol) } true });
        for i in l {
            let r = uzun(&birlestir(&d, &format!("$R{}", &son_ad(&i)[2..])));
            let _ = if r.is_dir() { std::fs::remove_dir_all(&r) } else { std::fs::remove_file(&r) };
            if r.exists() || std::fs::remove_file(uzun(&i)).is_err() { kalan += 1 }
        }
        kalan
    }
    #[test] fn kayitlar() {
        let y: Vec<u8> = "C:\\a\\b\0".encode_utf16().flat_map(|x| x.to_le_bytes()).collect();
        let on = |s: i64| [s.to_le_bytes(), 5i64.to_le_bytes(), 99i64.to_le_bytes()].concat();
        assert_eq!(kayit_coz(&[on(2), 7i32.to_le_bytes().to_vec(), y.clone()].concat()), Some(("C:\\a\\b".into(), 99)));
        assert_eq!(kayit_coz(&[on(1), y.clone(), vec![0; 20]].concat()), Some(("C:\\a\\b".into(), 99)));
        assert_eq!(kayit_coz(&[on(2), 70i32.to_le_bytes().to_vec(), y].concat()), None); assert_eq!(kayit_coz(&[1, 2, 3, 4]), None);
    }
    #[test] fn engeller() {
        let i = Is::default();
        assert!(engel(&i, &[r"\\yok\pay\a".into()]).unwrap().0.contains("kutusu yok")); assert!(engel(&i, &["ftp://s/a".into()]).unwrap().0.contains("Sunucuda")); assert!(engel(&i, &["C:\\".into()]).unwrap().0.contains("sürücü"));
        assert!(engel(&i, &[format!("{}\\nokta.", super::super::ortak::sinama::alan("engel"))]).unwrap().0.contains("uygun değil"));
    }
}
