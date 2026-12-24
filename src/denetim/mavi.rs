//! Eşleşmiş Bluetooth aygıtları: ad, tür, bağlı mı, pil. Windows'un zaten bildikleri aygıt ağacından okunur; aygıta sorulmaz (soru
//! klavyeyi uyandırır, oyunda takılma yapar). Ses aygıtları buradan bağlanıp kesilir, öbürleri için Windows'un sayfası açılır.
use super::{durum::*, isci::*, ses::al_dizgi};
use std::{collections::HashMap, time::{Duration, Instant}};
use windows::{
    Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::*}, Foundation::*, Media::{Audio::*, KernelStreaming::*}, System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ, StructuredStorage::PropVariantToStringAlloc}},
    core::*,
};

const fn anahtar(g: u128, pid: u32) -> DEVPROPKEY { DEVPROPKEY { fmtid: GUID::from_u128(g), pid } }
const PIL: DEVPROPKEY = anahtar(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5, 2);
const BAGLI: DEVPROPKEY = anahtar(0x83da6326_97a6_4088_9453_a1923f573b29, 15);
const SINIF: DEVPROPKEY = anahtar(0x2bd67d8b_8beb_48d5_87e0_6cda3428040a, 10);

/// Aygıt ağacından bir düğüm.
#[derive(Clone, Debug, Default, PartialEq)]
struct Dugum { kap: String, /** aygıtın kendisi (servis düğümü değil) */ kok: bool, ad: String, bagli: bool, pil: Option<u8>, sinif: Option<u32> }

fn ozellik(d: u32, k: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut t, mut b, mut n) = (DEVPROPTYPE(0), [0u8; 512], 512u32);
    (unsafe { CM_Get_DevNode_PropertyW(d, k, &mut t, Some(b.as_mut_ptr()), &mut n, 0) } == CR_SUCCESS).then(|| b[..(n as usize).min(512)].to_vec())
}
fn yazi(v: Vec<u8>) -> String { String::from_utf16_lossy(&v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).trim_end_matches('\0').to_string() }
fn kimlikler(sayici: &str) -> Vec<String> {
    unsafe {
        let (s, bayrak) = (HSTRING::from(sayici), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, &s, bayrak) != CR_SUCCESS || n == 0 { return vec![] }
        let mut b = vec![0u16; n as usize + 256]; // arada yenisi eklenmiş olabilir
        if CM_Get_Device_ID_ListW(&s, &mut b, bayrak) != CR_SUCCESS { return vec![] }
        b.split(|c| *c == 0).filter(|k| !k.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
fn dugumler() -> Vec<Dugum> {
    ["BTHENUM", "BTHLE", "BTHLEDEVICE"].into_iter().flat_map(kimlikler).filter_map(|k| {
        let mut d = 0;
        if unsafe { CM_Locate_DevNodeW(&mut d, &HSTRING::from(&k), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS { return None }
        let kok = k.to_uppercase().contains("\\DEV_");
        let kap = ozellik(d, &DEVPKEY_Device_ContainerId).filter(|v| v.len() == 16).map(|v| guid_yaz(&v))?;
        Some(Dugum { kap, kok, ad: if kok { ozellik(d, &DEVPKEY_NAME).map(yazi).unwrap_or_default() } else { String::new() }, bagli: kok && ozellik(d, &BAGLI).is_some_and(|v| v.first().is_some_and(|b| *b != 0)), pil: ozellik(d, &PIL).and_then(|v| v.first().copied()).filter(|p| *p <= 100), sinif: if kok { ozellik(d, &SINIF).filter(|v| v.len() == 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]])) } else { None } })
    }).collect()
}
fn guid_yaz(v: &[u8]) -> String { let u = |i: usize| u16::from_le_bytes([v[i], v[i + 1]]); format!("{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}}}", u32::from_le_bytes([v[0], v[1], v[2], v[3]]), u(4), u(6), v[8], v[9], v[10..16].iter().map(|b| format!("{b:02x}")).collect::<String>()) }

/// Bluetooth sınıf numarasından (yoksa adından) tür. Bit 8-12 ana sınıf, 2-7 alt sınıf.
fn tur(sinif: Option<u32>, ad: &str) -> CihazTuru {
    let a = ad.to_lowercase();
    let var = |l: &[&str]| l.iter().any(|x| a.contains(x));
    let addan = if var(&["mouse", "fare", "mx master", "trackball"]) { CihazTuru::Fare } else if var(&["keyboard", "klavye", "keys"]) { CihazTuru::Klavye } else if var(&["xbox", "controller", "dualsense", "dualshock", "gamepad", "joy-con"]) { CihazTuru::Oyun } else if var(&["buds", "airpods", "headphone", "headset", "kulaklık", "earphone"]) { CihazTuru::Kulaklik } else { CihazTuru::Diger };
    let Some(s) = sinif.filter(|s| *s != 0) else { return addan };
    match (s >> 8 & 0x1F, s >> 2 & 0x3F) {
        (1, _) => CihazTuru::Bilgisayar, (2, _) => CihazTuru::Telefon,
        (4, 1 | 2 | 6) => CihazTuru::Kulaklik, (4, _) => if addan == CihazTuru::Kulaklik { addan } else { CihazTuru::Hoparlor },
        (5, m) => match (m >> 4, m & 0xF) { (_, 1 | 2) => CihazTuru::Oyun, (1 | 3, _) => CihazTuru::Klavye, (2, _) => CihazTuru::Fare, _ => addan },
        _ => addan,
    }
}
/// Aynı aygıtın klasik ve düşük güç düğümleri, servisleri tek satırda toplanır. Bağlı olanlar başta.
fn birlestir(l: &[Dugum]) -> Vec<Cihaz> {
    let mut c: Vec<Cihaz> = vec![];
    for d in l.iter().filter(|d| d.kok && !d.ad.is_empty()) {
        let t = tur(d.sinif, &d.ad);
        match c.iter_mut().find(|c| c.id == d.kap) {
            Some(c) => { c.bagli |= d.bagli; if c.tur == CihazTuru::Diger { c.tur = t } }
            None => c.push(Cihaz { id: d.kap.clone(), ad: d.ad.clone(), tur: t, bagli: d.bagli, pil: None, baglanir: false }),
        }
    }
    let mut pil: HashMap<&str, u8> = HashMap::new();
    for d in l { if let Some(p) = d.pil { pil.insert(&d.kap, p); } }
    for c in &mut c { c.pil = pil.get(c.id.as_str()).copied(); c.baglanir = matches!(c.tur, CihazTuru::Kulaklik | CihazTuru::Hoparlor) }
    c.sort_by_key(|c| (!c.bagli, c.ad.to_lowercase()));
    c
}
/// Ses aygıtına "bağlan" / "kes" der. Windows'un Bluetooth ses sürücüsü her ses ucu için ayrı ister; mikrofon da (eAll) unutulmamalı.
fn ses_bagla(kap: &str, bagla: bool) -> Result<u32> {
    const KAP: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let l = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?;
        let mut n = 0;
        for i in 0..l.GetCount()? {
            let Ok(d) = l.Item(i) else { continue };
            let k = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&KAP)).and_then(|v| PropVariantToStringAlloc(&v)).map(al_dizgi).unwrap_or_default();
            if !k.eq_ignore_ascii_case(kap) { continue }
            let Ok(t) = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None) else { continue };
            for j in 0..t.GetConnectorCount().unwrap_or(0) {
                let Ok(suzgec) = t.GetConnector(j).and_then(|c| c.GetConnectedTo()).and_then(|c| c.cast::<IPart>()).and_then(|p| p.GetTopologyObject()).and_then(|t| t.GetDeviceId()).map(al_dizgi) else { continue };
                if !suzgec.to_lowercase().contains("\\\\?\\bth") { continue }
                let Ok(ks) = e.GetDevice(&HSTRING::from(&suzgec)).and_then(|d| d.Activate::<IKsControl>(CLSCTX_ALL, None)) else { continue };
                let mut p = KSIDENTIFIER::default();
                p.Anonymous.Anonymous = KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: if bagla { KSPROPERTY_ONESHOT_RECONNECT.0 } else { KSPROPERTY_ONESHOT_DISCONNECT.0 } as u32, Flags: KSPROPERTY_TYPE_GET };
                let mut donen = 0;
                if ks.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut donen).is_ok() { n += 1 }
            }
        }
        Ok(n)
    }
}

pub fn calis(k: &'static Isci) {
    let mut sayfa = false;
    let mut son: Option<Vec<Cihaz>> = None;
    loop {
        // bağlanma haberini Windows yollamaz: yalnız sayfa açıkken 3 sn'de bir bakılır (aygıta değil, aygıt ağacına)
        let mut hata_: Option<Option<String>> = None;
        match k.al(sayfa.then_some(3_000)) {
            Some(Mesaj::Istek(Istek::CihazlariIzle(b))) => sayfa = b,
            Some(Mesaj::Istek(Istek::Kapandi)) => { sayfa = false; continue }
            Some(Mesaj::Istek(Istek::CihazBagla(id, bagla))) => {
                let mut oldu = false;
                match ses_bagla(&id, bagla) {
                    Ok(0) => {}
                    Ok(_) => { let bit = Instant::now() + Duration::from_secs(15); while !oldu && Instant::now() < bit { std::thread::sleep(Duration::from_millis(400)); oldu = birlestir(&dugumler()).iter().any(|c| c.id == id && c.bagli == bagla) } }
                    Err(e) => hata("bluetooth", &e),
                }
                hata_ = Some((!oldu && bagla).then_some(id));
            }
            Some(Mesaj::Olay(_)) => { std::thread::sleep(Duration::from_millis(400)); k.at(|m| matches!(m, Mesaj::Olay(_))) } // aygıt düğümleri birazdan güncellenir
            _ => {}
        }
        let l = birlestir(&dugumler());
        if hata_.is_none() && son.as_ref() == Some(&l) { continue }
        son = Some(l.clone());
        yayinla(move |d| { d.mavi.liste = Some(l); if let Some(h) = hata_ { (d.mavi.deneniyor, d.mavi.hata) = (None, h) } });
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn turler() {
        let t = |s| tur(Some(s), "x");
        assert_eq!([t(0x240404), t(0x240418), t(0x240414), t(0x5A020C), t(0x2A010C), t(0x002540), t(0x002580), t(0x002508)], [CihazTuru::Kulaklik, CihazTuru::Kulaklik, CihazTuru::Hoparlor, CihazTuru::Telefon, CihazTuru::Bilgisayar, CihazTuru::Klavye, CihazTuru::Fare, CihazTuru::Oyun]);
        assert_eq!([tur(None, "MX Master 3"), tur(None, "Xbox Wireless Controller"), tur(Some(0), "Bir şey")], [CihazTuru::Fare, CihazTuru::Oyun, CihazTuru::Diger]);
    }
    #[test] fn tek_satir() {
        let d = |kap: &str, kok, ad: &str, bagli, pil, sinif| Dugum { kap: kap.into(), kok, ad: ad.into(), bagli, pil, sinif };
        let l = birlestir(&[d("1", true, "Kulaklık", false, None, Some(0x240418)), d("1", true, "LE Kulaklık", true, None, None), d("1", false, "", false, Some(70), None), d("2", true, "Ayşe", false, None, Some(0x5A020C)), d("3", false, "", true, Some(9), None)]);
        assert_eq!(l, [Cihaz { id: "1".into(), ad: "Kulaklık".into(), tur: CihazTuru::Kulaklik, bagli: true, pil: Some(70), baglanir: true }, Cihaz { id: "2".into(), ad: "Ayşe".into(), tur: CihazTuru::Telefon, bagli: false, pil: None, baglanir: false }]);
        assert_eq!(guid_yaz(&[0x06, 0xd2, 0x7e, 0x8c, 0x8a, 0x3f, 0x27, 0x48, 0xb3, 0xab, 0xae, 0x9e, 0x1f, 0xae, 0xfc, 0x6c]), "{8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c}");
    }
    /// Yalnız Windows'un aygıt ağacını okur.
    #[test] fn okuma() { let l = birlestir(&dugumler()); eprintln!("eşleşmiş: {}, bağlı: {}, pilli: {}", l.len(), l.iter().filter(|c| c.bagli).count(), l.iter().filter(|c| c.pil.is_some()).count()); }
}
