//! Açık klasörü izler: değişen öğelerin yeni satırlarını hazırlayıp toplu verir. Sürücü çıkarılırken tutamacını hemen bırakır.
use super::tara::*;
use std::{cell::{Cell, RefCell}, collections::HashSet, sync::{Arc, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, Storage::FileSystem::*, System::{IO::*, LibraryLoader::GetModuleHandleW, Threading::*}, UI::WindowsAndMessaging::*},
    core::*,
};

pub enum Haber {
    Degisti(Vec<Degisim>),
    /// Çok değişiklik oldu ya da bir kısmı kaçtı.
    BastanOku,
    /// Klasör silindi, taşındı ya da ağ koptu.
    Yitti,
    /// Windows sürücüyü çıkarıyor: izleme bitti. Gönderici düşünce (önizleme dosyasını bırakınca) ya da 500 ms sonra izin verilir.
    Cikariliyor(#[allow(dead_code)] mpsc::Sender<()>),
}
type Ver = Box<dyn Fn(Haber) + Send>;
/// Yaşadığı sürece izler.
pub struct Izleyici(Arc<Zil>);
/// (dur, hazır) olayları.
struct Zil(isize, isize);
impl Drop for Zil { fn drop(&mut self) { unsafe { let _ = CloseHandle(HANDLE(self.0 as _)); let _ = CloseHandle(HANDLE(self.1 as _)); } } }
/// İzleme başlayana (ya da başlayamayacağı anlaşılana) kadar bekletir: klasör ondan sonra okunursa arada değişen öğe kaçmaz.
pub struct Hazir(Arc<Zil>);
impl Hazir { pub fn bekle_esz(&self) { unsafe { WaitForSingleObject(HANDLE(self.0.1 as _), 2000); } } }
impl Drop for Izleyici { fn drop(&mut self) { unsafe { let _ = SetEvent(HANDLE(self.0.0 as _)); } } }

const TAMPON: usize = 16_384; // 64 KB: ağda daha büyüğü reddedilir
thread_local! {
    static H: Cell<isize> = const { Cell::new(0) };
    static VER: RefCell<Option<Ver>> = const { RefCell::new(None) };
}
fn ver(h: Haber) { VER.with(|v| if let Some(v) = &*v.borrow() { v(h) }) }
fn kapat() { let h = H.replace(0); if h != 0 { unsafe { let _ = CancelIoEx(HANDLE(h as _), None); let _ = CloseHandle(HANDLE(h as _)); } } }

extern "system" fn islem(p: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m != WM_DEVICECHANGE || l.0 == 0 { return unsafe { DefWindowProcW(p, m, w, l) } }
    let ozel = |g: &[GUID]| w.0 as u32 == DBT_CUSTOMEVENT && unsafe { let b = &*(l.0 as *const DEV_BROADCAST_HANDLE); b.dbch_devicetype == DBT_DEVTYP_HANDLE.0 && g.contains(&b.dbch_eventguid) };
    if w.0 as u32 == DBT_DEVICEQUERYREMOVE || ozel(&[GUID_IO_VOLUME_LOCK, GUID_IO_VOLUME_DISMOUNT]) {
        kapat();
        let (g, a) = mpsc::channel();
        ver(Haber::Cikariliyor(g));
        let _ = a.recv_timeout(Duration::from_millis(500)); // önizleme de dosyasını bıraksın
    }
    LRESULT(1)
}

/// Kayıt tamponunu çözer: (eylem, ad). Bozuk kayıt (bazı ağ sürücüleri) None.
fn kayitlar(b: &[u8]) -> Option<Vec<(u32, String)>> {
    let (mut l, mut i) = (Vec::new(), 0usize);
    loop {
        let s = |k: usize| Some(u32::from_le_bytes(b.get(i + k..i + k + 4)?.try_into().ok()?));
        let (sonraki, eylem, uz) = (s(0)? as usize, s(4)?, s(8)? as usize);
        let ad: Vec<u16> = b.get(i + 12..i + 12 + uz)?.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
        if !(1..=5).contains(&eylem) || ad.is_empty() { return None }
        l.push((eylem, String::from_utf16_lossy(&ad)));
        if sonraki == 0 { return Some(l) }
        if sonraki < 12 { return None }
        i += sonraki;
    }
}
/// Windows öğeyi 8.3 adıyla (`UZUNAD~1.TXT`) bildirmiş olabilir: artık yoksa hangi satır olduğu bilinemez.
fn kisa(ad: &str) -> bool { ad.len() <= 12 && ad.find('~').is_some_and(|i| i > 0 && ad[i + 1..].starts_with(|c: char| c.is_ascii_digit())) && !ad.contains(|c: char| c.is_lowercase() || c == ' ') }
/// Kayıtlar → (eski ad, ad): ardışık "eski ad" + "yeni ad" tek değişikliktir; aynı ad bir kez.
fn topla(l: Vec<(u32, String)>) -> Vec<(Option<String>, String)> {
    let (mut s, mut gorulen, mut eski): (Vec<(Option<String>, String)>, HashSet<String>, Option<String>) = Default::default();
    for (e, ad) in l {
        match e { 4 => { if let Some(x) = eski.replace(ad) { s.push((None, x)) } continue } 5 if eski.is_some() => { gorulen.remove(&ad); s.push((eski.take(), ad)); continue } _ => {} }
        if gorulen.insert(ad.clone()) { s.push((None, ad)) }
    }
    s.extend(eski.map(|x| (None, x)));
    s
}

impl Izleyici {
    /// `v`, izleyicinin kendi iş parçacığında çağrılır.
    pub fn yeni(klasor: &str, gizli: bool, v: impl Fn(Haber) + Send + 'static) -> Izleyici {
        let olay = || unsafe { CreateEventW(None, true, false, None) }.map_or(0, |h| h.0 as isize);
        let z = Arc::new(Zil(olay(), olay()));
        let (z2, z3, k) = (z.clone(), z.clone(), klasor.to_string());
        let hazir = |z: &Zil| unsafe { let _ = SetEvent(HANDLE(z.1 as _)); };
        // iş parçacığı açmak yüklü bilgisayarda onlarca ms sürebiliyor: arayüzde değil, işçide açılır
        crate::cekirdek::is(move || {
            let r = std::thread::Builder::new().name("izleyici".into()).stack_size(1 << 18).spawn(move || { crate::cekirdek::dongu::arka_oncelik(); VER.with(|x| *x.borrow_mut() = Some(Box::new(v))); unsafe { dongu(&k, gizli, HANDLE(z2.0 as _), HANDLE(z2.1 as _)) }; hazir(&z2); kapat(); });
            if r.is_err() { hazir(&z3) }
        });
        Izleyici(z)
    }
    pub fn hazir(&self) -> Hazir { Hazir(self.0.clone()) }
}
fn ac(k: &str) -> Result<HANDLE> {
    unsafe { let h = CreateFileW(&super::yol::genis(k), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED, None)?; H.set(h.0 as isize); Ok(h) }
}
unsafe fn dongu(klasor: &str, gizli: bool, dur: HANDLE, hazir: HANDLE) {
    unsafe {
        isci_hazirla();
        if ac(klasor).is_err() { return } // izlenemeyen yer: F5 ve pencereye dönüş tazeler
        static BIR: std::sync::Once = std::sync::Once::new();
        let (i, ad): (HINSTANCE, _) = (GetModuleHandleW(None).unwrap_or_default().into(), w!("WinBarDesktop.Izleyici"));
        BIR.call_once(|| { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(islem), hInstance: i, lpszClassName: ad, ..Default::default() }); });
        let p = CreateWindowExW(WINDOW_EX_STYLE(0), ad, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(i), None).unwrap_or_default();
        let bildirim = RegisterDeviceNotificationW(HANDLE(p.0), &DEV_BROADCAST_HANDLE { dbch_size: size_of::<DEV_BROADCAST_HANDLE>() as u32, dbch_devicetype: DBT_DEVTYP_HANDLE.0, dbch_handle: HANDLE(H.get() as _), ..Default::default() } as *const _ as _, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
        let Ok(io) = CreateEventW(None, false, false, None) else { return };
        let mut t = vec![0u32; TAMPON];
        let mut ov = OVERLAPPED { hEvent: io, ..Default::default() };
        let oku = |t: &mut Vec<u32>, ov: &mut OVERLAPPED| ReadDirectoryChangesW(HANDLE(H.get() as _), t.as_mut_ptr() as _, (TAMPON * 4) as u32, false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES, None, Some(ov), None);
        let mut suruyor = oku(&mut t, &mut ov).is_ok();
        let _ = SetEvent(hazir);
        let (mut bekleyen, mut ilk, mut son, mut kacti) = (Vec::new(), Instant::now(), Instant::now(), false);
        loop {
            let ver_vakti = (son + Duration::from_millis(120)).min(ilk + Duration::from_millis(500));
            let ms = if bekleyen.is_empty() && !kacti { INFINITE } else { ver_vakti.saturating_duration_since(Instant::now()).as_millis() as u32 + 1 };
            let s = MsgWaitForMultipleObjectsEx(Some(&[dur, io]), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if s == WAIT_OBJECT_0 { break }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
            if H.get() == 0 { break }
            if s.0 == WAIT_OBJECT_0.0 + 1 {
                suruyor = false;
                let mut n = 0;
                let r = GetOverlappedResult(HANDLE(H.get() as _), &ov, &mut n, false);
                if bekleyen.is_empty() && !kacti { ilk = Instant::now() }
                son = Instant::now();
                match r {
                    Ok(()) => match (n > 0).then(|| kayitlar(std::slice::from_raw_parts(t.as_ptr() as *const u8, n as usize))).flatten() { Some(l) => bekleyen.extend(l), None => kacti = true },
                    Err(e) if e.code() == ERROR_NOTIFY_ENUM_DIR.to_hresult() => kacti = true,
                    Err(_) => { ver(Haber::Yitti); break }
                }
                suruyor = oku(&mut t, &mut ov).is_ok();
                if !suruyor { ver(Haber::Yitti); break }
                if bekleyen.len() > 512 { kacti = true }
            }
            if (kacti || !bekleyen.is_empty()) && Instant::now() >= ver_vakti {
                let l = std::mem::take(&mut bekleyen);
                kacti |= l.iter().any(|(e, a)| matches!(e, 2 | 4) && kisa(a));
                if std::mem::take(&mut kacti) { ver(Haber::BastanOku) }
                else { ver(Haber::Degisti(topla(l).into_iter().map(|(eski, ad)| { let s = tek_esz(klasor, &ad); Degisim { ad: s.as_ref().map_or(ad, |s| s.ad.clone()), satir: s.filter(|s| gizli || s.oz & GIZLI == 0), eski } }).collect())) }
            }
        }
        kapat();
        if suruyor { let _ = WaitForSingleObject(io, 2000); } // tampon, okuma bitmeden bırakılmaz
        if let Some(b) = bildirim { let _ = UnregisterDeviceNotification(b); }
        let _ = DestroyWindow(p);
        let _ = CloseHandle(io);
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::dosya::tara::sinama::{klasor, yazi};
    use crate::cekirdek::kilit;
    use std::sync::Mutex;
    fn k(e: u32, a: &str) -> (u32, String) { (e, a.into()) }
    #[test] fn kayit_cozme() {
        let mut b = Vec::new();
        for (son, e, a) in [(false, 4u32, "eski.txt"), (true, 5, "yeni.txt")] { let u: Vec<u8> = a.encode_utf16().flat_map(u16::to_le_bytes).collect(); b.extend((if son { 0 } else { 12 + u.len() as u32 }).to_le_bytes()); b.extend(e.to_le_bytes()); b.extend((u.len() as u32).to_le_bytes()); b.extend(u); }
        assert_eq!(kayitlar(&b), Some(vec![k(4, "eski.txt"), k(5, "yeni.txt")]));
        assert_eq!(kayitlar(&b[..20]), None); assert_eq!(kayitlar(&[]), None); assert_eq!(kayitlar(&[9; 64]), None);
        assert_eq!(topla(vec![k(1, "a"), k(3, "a"), k(4, "a"), k(5, "b"), k(3, "a"), k(4, "c")]), [(None, "a".into()), (Some("a".into()), "b".into()), (None, "c".into())]);
    }
    #[test] fn kisa_adlar() { assert_eq!(["UZUNAD~1.TXT", "~$RAPOR.DOC", "a~1.txt", "UZUN AD~1.T", "A.TXT"].map(kisa), [true, false, false, false, false]); }
    #[test] fn canli_izleme() {
        let d = klasor("izle");
        let l = Arc::new(Mutex::new(Vec::new()));
        let l2 = l.clone();
        let i = Izleyici::yeni(&yazi(&d), false, move |h| kilit(&l2).push(match h { Haber::Degisti(d) => d.into_iter().map(|x| format!("{}{}{}", x.eski.map_or(String::new(), |e| e + ">"), x.ad, x.satir.map_or("-".into(), |s| s.boyut.to_string()))).collect::<Vec<_>>().join(" "), _ => "başka".into() }));
        // hazır dendikten sonraki tek değişiklik kaçmaz
        i.hazir().bekle_esz(); std::fs::write(d.join("a.txt"), b"abc").unwrap();
        let bekle = |s: &str| { for _ in 0..1500 {
            if kilit(&l).iter().any(|x| x.contains(s) || x == "başka") { return true } /* yük altında Windows "baştan oku" diyebilir: o da doğru yanıt */ std::thread::sleep(Duration::from_millis(10));
        } false };
        assert!(bekle("a.txt3"), "{:?}", kilit(&l));
        std::fs::rename(d.join("a.txt"), d.join("b.txt")).unwrap(); assert!(bekle("a.txt>b.txt3"), "{:?}", kilit(&l));
        std::fs::remove_file(d.join("b.txt")).unwrap(); assert!(bekle("b.txt-"), "{:?}", kilit(&l));
        drop(i);
        for _ in 0..500 { if std::fs::remove_dir(&d).is_ok() { break } std::thread::sleep(Duration::from_millis(10)) } // tutamaç bırakıldı
        assert!(!d.exists());
    }
}
