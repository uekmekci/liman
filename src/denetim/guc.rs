//! Pil ve kalan süre, güç modu, gece ışığı. Pil olayla (`SistemOlay::Guc`) ve panel açılınca okunur.
use super::{durum::*, isci::*};
use crate::sistem::olcum;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{Win32::{Foundation::*, System::{LibraryLoader::*, Power::*, Registry::*}}, core::*};

// ---------- pil
/// Kalan dakika: boşalırken Windows'un tahmini, dolarken dolma hızından. Uçuk değer gösterilmez.
fn kalan(b: &SYSTEM_BATTERY_STATE) -> Option<u32> {
    let dk = if b.Charging != 0 { let hiz = b.Rate as i32; if hiz <= 0 { return None } b.MaxCapacity.saturating_sub(b.RemainingCapacity) as u64 * 60 / hiz as u64 } else if b.Discharging != 0 && b.EstimatedTime != u32::MAX { b.EstimatedTime as u64 / 60 } else { return None };
    (1..=48 * 60).contains(&dk).then_some(dk as u32)
}
fn pil() -> Option<Pil> {
    let p = olcum::pil()?;
    let mut b = SYSTEM_BATTERY_STATE::default();
    let _ = unsafe { CallNtPowerInformation(SystemBatteryState, None, 0, Some(&mut b as *mut _ as _), size_of_val(&b) as u32) };
    Some(Pil { yuzde: p.yuzde, fiste: p.fiste, sarj: b.Charging != 0, kalan: kalan(&b) })
}

// ---------- güç modu (Windows'un "güç modu" kaydırıcısı; belgelenmemiş ama 1709'dan beri aynı iki işlev)
const TASARRUF: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const BASARIM: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);
const DENGELI_PLAN: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
fn islev(ad: PCSTR) -> Option<unsafe extern "system" fn() -> isize> { unsafe { GetProcAddress(GetModuleHandleW(w!("powrprof.dll")).or_else(|_| LoadLibraryW(w!("powrprof.dll"))).ok()?, ad) } }
fn guc_modu() -> Option<GucModu> {
    unsafe {
        // mod yalnız "Dengeli" planın üstünde işler; başka plan seçiliyse gösterilmez
        let mut p = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p) != ERROR_SUCCESS || p.is_null() { return None }
        let plan = *p;
        let _ = LocalFree(Some(HLOCAL(p as _)));
        if plan != DENGELI_PLAN { return None }
        let f: unsafe extern "system" fn(*mut GUID) -> u32 = std::mem::transmute(islev(s!("PowerGetEffectiveOverlayScheme"))?);
        let mut g = GUID::zeroed();
        (f(&mut g) == 0).then_some(match g { TASARRUF => GucModu::Tasarruf, BASARIM => GucModu::Basarim, _ => GucModu::Dengeli })
    }
}
fn guc_modu_kur(m: GucModu) { if let Some(f) = islev(s!("PowerSetActiveOverlayScheme")) { let f: unsafe extern "system" fn(GUID) -> u32 = unsafe { std::mem::transmute(f) }; unsafe { f(match m { GucModu::Tasarruf => TASARRUF, GucModu::Dengeli => GUID::zeroed(), GucModu::Basarim => BASARIM }); } } }

// ---------- gece ışığı (Windows'un bulut deposundaki kayıt; işlevi yoktur). Biçimi birebir tanınmazsa dokunulmaz, ayar sayfası açılır.
const GECE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate");
const BAS: [u8; 10] = [0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06];
const ORTA: [u8; 3] = [0x2A, 0x2B, 0x0E];
const IC: [u8; 4] = [0x43, 0x42, 0x01, 0x00];
/// Kayıttan: açık mı. [10..15) değişiklik anı, [18] iç gövdenin boyu; açıkken gövdenin başında 10 00 vardır.
fn gece_acik(v: &[u8]) -> Option<bool> {
    if v.len() < 28 || v[..10] != BAS || v[15..18] != ORTA || v[19..23] != IC || v.len() != 22 + v[18] as usize { return None }
    if v[23..25] == [0x10, 0x00] { Some(true) } else if v[23..25] == [0xD0, 0x0A] { Some(false) } else { None }
}
/// Açık / kapalı halini çevirir; anı yenilenmezse Windows değişikliği görmez.
fn gece_cevir(v: &[u8], acik: bool, simdi: u64) -> Option<Vec<u8>> {
    let mut y = v.to_vec();
    if gece_acik(v)? != acik { if acik { y.splice(23..23, [0x10, 0x00]); y[18] += 2 } else { y.drain(23..25); y[18] -= 2 } }
    let eski = (0..5).fold(0u64, |a, i| a | ((v[10 + i] & 0x7F) as u64) << (7 * i));
    let an = simdi.max(eski + 1);
    for i in 0..5 { y[10 + i] = ((an >> (7 * i)) & 0x7F) as u8 | if i < 4 { 0x80 } else { 0 } }
    Some(y)
}
fn gece_oku() -> Option<Vec<u8>> {
    let (mut b, mut n) = ([0u8; 256], 256u32);
    (unsafe { RegGetValueW(HKEY_CURRENT_USER, GECE, w!("Data"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) } == ERROR_SUCCESS).then(|| b[..n as usize].to_vec())
}
fn gece_yaz(acik: bool) {
    let an = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Some(y) = gece_oku().and_then(|v| gece_cevir(&v, acik, an)) { let e = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, GECE, w!("Data"), REG_BINARY.0, Some(y.as_ptr() as _), y.len() as u32) }; if e != ERROR_SUCCESS { hata("gece ışığı", &Error::from(e.to_hresult())) } }
}

pub fn calis(k: &'static Isci) {
    loop {
        match k.al(None) {
            Some(Mesaj::Istek(Istek::Gece(b))) => gece_yaz(b),
            Some(Mesaj::Istek(Istek::GucModu(m))) => guc_modu_kur(m),
            Some(Mesaj::Istek(Istek::Kapandi)) | None => continue,
            _ => {}
        }
        let (p, g, m) = (pil(), gece_oku().and_then(|v| gece_acik(&v)), guc_modu());
        yayinla(move |d| (d.pil, d.gece, d.guc) = (p, g, m));
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn gece_kaydi() {
        let kapali: Vec<u8> = "43 42 01 00 0A 02 01 00 2A 06 D6 93 89 D9 06 2A 2B 0E 13 43 42 01 00 D0 0A 02 C6 14 F4 C6 9F AA E5 A6 E3 EE 01 00 00 00 00".split(' ').map(|x| u8::from_str_radix(x, 16).unwrap()).collect();
        assert_eq!(gece_acik(&kapali), Some(false));
        let acik = gece_cevir(&kapali, true, 0).unwrap();
        assert_eq!((acik.len(), acik[18], &acik[23..25], gece_acik(&acik)), (43, 0x15, &[0x10, 0][..], Some(true)));
        assert_eq!(acik[10..15], [0xD7, 0x93, 0x89, 0xD9, 0x06], "saat geri olsa da an ilerler");
        let geri = gece_cevir(&acik, false, 1_800_000_000).unwrap();
        assert_eq!((geri.len(), gece_acik(&geri)), (41, Some(false))); assert_eq!((&geri[..10], &geri[15..]), (&kapali[..10], &kapali[15..]));
        assert_eq!(gece_acik(&kapali[..30]), None); assert!(gece_cevir(&[0; 41], true, 1).is_none(), "tanınmayan kayda dokunulmaz");
    }
    #[test] fn kalan_sure() {
        let b = |c, d, max, kalan_, hiz: i32, t| kalan(&SYSTEM_BATTERY_STATE { Charging: c, Discharging: d, MaxCapacity: max, RemainingCapacity: kalan_, Rate: hiz as u32, EstimatedTime: t, ..Default::default() });
        assert_eq!([b(0, 1, 50_000, 25_000, -10_000, 9_000), b(1, 0, 50_000, 25_000, 25_000, u32::MAX), b(1, 0, 50_000, 25_000, 0, 0), b(0, 1, 1, 1, 0, u32::MAX), b(0, 1, 1, 1, 0, 4_000_000)], [Some(150), Some(60), None, None, None]);
    }
    #[test] fn okuma() { let _ = pil(); eprintln!("güç modu okunuyor: {}, gece kaydı tanınıyor: {:?}", guc_modu().is_some(), gece_oku().map(|v| gece_acik(&v).is_some())); }
}
