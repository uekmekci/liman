//! Dizüstünün kendi ekranının parlaklığı: WMI (`root\WMI`). Tuşlarla değişince güç bildirimi gelir, yoklanmaz.
use super::{durum::*, isci::*};
use std::{sync::Once, time::Duration};
use windows::{
    Win32::{Foundation::*, System::{Com::*, Ole::*, Power::*, SystemServices::GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS, Variant::*, Wmi::*}, UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK},
    core::*,
};

fn baglan() -> Result<IWbemServices> {
    unsafe {
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let b = BSTR::new();
        let s = l.ConnectServer(&BSTR::from("ROOT\\WMI"), &b, &b, &b, WBEM_FLAG_CONNECT_USE_MAX_WAIT.0, &b, None)?;
        CoSetProxyBlanket(&s, 10, 0, PCWSTR::null(), RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?; // 10: Windows kimliği
        Ok(s)
    }
}
/// Süresi dolan sorgu başarı kodu döner ve boştur: "böyle bir ekran yok" sanılmasın (kaydırıcı uykuya kadar kaybolurdu).
fn sonuc(h: HRESULT) -> Result<()> { if h.0 == WBEM_S_TIMEDOUT.0 { Err(Error::from_hresult(ERROR_TIMEOUT.to_hresult())) } else { h.ok() } }
fn sorgu(s: &IWbemServices, q: &str) -> Result<Vec<IWbemClassObject>> {
    unsafe {
        let e = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
        let mut c = vec![];
        for _ in 0..8 { let (mut o, mut n) = ([None], 0); sonuc(e.Next(4_000, &mut o, &mut n))?; match o[0].take() { Some(o) if n == 1 => c.push(o), _ => break } }
        Ok(c)
    }
}
fn deger(o: &IWbemClassObject, ad: PCWSTR) -> Result<VARIANT> { let mut v = VARIANT::default(); unsafe { o.Get(ad, 0, &mut v, None, None)? } Ok(v) }
/// uint8 dizisi (ekranın kabul ettiği basamaklar).
fn baytlar(v: &VARIANT) -> Vec<u8> {
    unsafe {
        let u = &v.Anonymous.Anonymous;
        if u.vt != VARENUM(VT_ARRAY.0 | VT_UI1.0) { return vec![] }
        let a = u.Anonymous.parray;
        let (Ok(son), mut p) = (SafeArrayGetUBound(a, 1), std::ptr::null_mut()) else { return vec![] };
        if SafeArrayAccessData(a, &mut p).is_err() { return vec![] }
        let c = std::slice::from_raw_parts(p as *const u8, (son + 1).max(0) as usize).to_vec();
        let _ = SafeArrayUnaccessData(a);
        c
    }
}
/// Ekranın kabul ettiği en yakın basamak.
fn en_yakin(basamak: &[u8], v: u8) -> u8 { basamak.iter().copied().filter(|b| *b <= 100).min_by_key(|b| b.abs_diff(v)).unwrap_or(v) }
/// İlk ekranın parlaklığı ve basamakları; ekran yoksa None.
fn oku(s: &IWbemServices) -> Result<Option<(u8, Vec<u8>)>> {
    let l = sorgu(s, "SELECT CurrentBrightness, Level FROM WmiMonitorBrightness")?;
    let Some(o) = l.first() else { return Ok(None) };
    Ok(Some((u8::try_from(u32::try_from(&deger(o, w!("CurrentBrightness"))?)?.min(100)).unwrap_or(100), deger(o, w!("Level")).map(|v| baytlar(&v)).unwrap_or_default())))
}
/// Bütün dahili ekranlara yazar.
fn yaz(s: &IWbemServices, v: u8) -> Result<()> {
    unsafe {
        let ad = BSTR::from("WmiSetBrightness");
        let (mut sinif, mut g) = (None, None);
        s.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut sinif), None)?;
        sinif.ok_or(E_FAIL)?.GetMethod(&ad, 0, &mut g, &mut None)?;
        let g = g.ok_or(E_FAIL)?.SpawnInstance(0)?;
        g.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0)?;
        g.Put(w!("Brightness"), 0, &VARIANT::from(v), 0)?;
        for o in sorgu(s, "SELECT * FROM WmiMonitorBrightnessMethods")? { s.ExecMethod(&BSTR::try_from(&deger(&o, w!("__PATH"))?)?, &ad, WBEM_GENERIC_FLAG_TYPE(0), None, &g, None, None)? }
        Ok(())
    }
}
/// Bu makinede böyle bir ekran yok (geçici arıza değil).
fn yok_mu(e: &Error) -> bool { [WBEM_E_NOT_SUPPORTED, WBEM_E_NOT_FOUND, WBEM_E_INVALID_CLASS, WBEM_E_INVALID_NAMESPACE].iter().any(|x| x.0 == e.code().0) }

unsafe extern "system" fn haber(_: *const core::ffi::c_void, tur: u32, b: *const core::ffi::c_void) -> u32 {
    if tur == windows::Win32::UI::WindowsAndMessaging::PBT_POWERSETTINGCHANGE && !b.is_null() {
        let b = unsafe { &*(b as *const POWERBROADCAST_SETTING) };
        if b.DataLength >= 4 { let v = unsafe { (b.Data.as_ptr() as *const u32).read_unaligned() }; if v <= 100 { yayinla(move |d| if d.parlaklik.ic.is_some() { d.parlaklik.ic = Some(v as f32 / 100.0) }) } }
    }
    0
}
fn izle() {
    static BIR: Once = Once::new();
    BIR.call_once(|| unsafe {
        let p = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(haber), Context: std::ptr::null_mut() })); // süreç boyunca
        let _ = PowerSettingRegisterNotification(&GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS, DEVICE_NOTIFY_CALLBACK, HANDLE(p as *mut _ as _), &mut std::ptr::null_mut());
    })
}

pub fn calis(k: &'static Isci) {
    let mut s: Option<IWbemServices> = None;
    let mut basamak: Vec<u8> = vec![];
    let (mut ariza, mut yok) = (0, false);
    loop {
        // uykudan dönüşte WMI geç hazırlanır: birkaç kez daha dene
        let m = k.al((ariza > 0 && ariza < 3).then_some(5_000));
        if matches!(m, Some(Mesaj::Istek(Istek::Kapandi))) { continue }
        if m == Some(Mesaj::Olay(YENIDEN)) { (s, ariza, yok) = (None, 0, false); std::thread::sleep(Duration::from_secs(3)) }
        if yok { continue }
        let yazilan = if let Some(Mesaj::Istek(Istek::Parlaklik(v))) = m { Some(en_yakin(&basamak, (v * 100.0).round() as u8)) } else { None };
        let mut dene = || -> Result<()> {
            if s.is_none() { s = Some(baglan()?) }
            let w = s.as_ref().unwrap();
            if let Some(v) = yazilan { yaz(w, v)?; std::thread::sleep(Duration::from_millis(40)); return Ok(()) } // sırada bekleyen son değer hemen ardından
            let o = oku(w)?;
            yok = o.is_none();
            let v = o.map(|(v, b)| { basamak = b; v });
            if v.is_some() { izle() }
            yayinla(move |d| d.parlaklik.ic = v.map(|v| v as f32 / 100.0));
            Ok(())
        };
        match dene() {
            Ok(()) => ariza = 0,
            Err(e) if yok_mu(&e) => { yok = true; yayinla(|d| d.parlaklik.ic = None) }
            Err(e) => { ariza += 1; s = None; if ariza == 3 { hata("parlaklık", &e); if yazilan.is_none() { yayinla(|d| d.parlaklik.ic = None) } } }
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn basamaklar() { assert_eq!([en_yakin(&[], 43), en_yakin(&[0, 10, 20, 100], 14), en_yakin(&[0, 10, 20, 100], 16), en_yakin(&[0, 255], 90)], [43, 10, 20, 0]); }
    #[test] fn yavas_wmi() { assert!(sonuc(HRESULT(WBEM_S_TIMEDOUT.0)).is_err_and(|e| !yok_mu(&e)) && sonuc(S_OK).is_ok() && sonuc(S_FALSE).is_ok() && sonuc(E_FAIL).is_err()); }
    /// Yalnız okur.
    #[test] fn okuma() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        match baglan().and_then(|s| oku(&s)) { Ok(Some((v, b))) => { assert!(v <= 100); eprintln!("parlaklık okunuyor, {} basamak", b.len()) } Ok(None) => eprintln!("ayarlanan ekran yok"), Err(e) => { eprintln!("WMI: 0x{:08X}", e.code().0); assert!(yok_mu(&e)) } }
    }
}
