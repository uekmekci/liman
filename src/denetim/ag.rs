//! Ağ: bağlantının hali (WinRT, konum izni istemez) ve Wi-Fi listesi / bağlanma (WLAN hizmeti). Konum izni isteyen işlevler yalnız
//! kullanıcı Wi-Fi sayfasını açınca çağrılır; Windows her çağrıyı kaydeder, bu yüzden hiçbiri yoklanmaz.
#![allow(non_upper_case_globals)] // Windows'un değişmez adları desende geçiyor
use super::{durum::*, isci::*};
use crate::cekirdek::kilit;
use std::{sync::{Mutex, Once}, time::Duration};
use windows::{
    Networking::Connectivity::*, Security::Authorization::AppCapabilityAccess::AppCapability, Foundation::TypedEventHandler,
    Win32::{Foundation::*, NetworkManagement::WiFi::*},
    core::*,
};

// ---------- WLAN hizmetinin haberleri: Olay(kod | neden << 32)
/// Bağlanmakta olduğumuz profil: başka ağların sonuçları karışmasın.
static BEKLENEN: Mutex<Option<String>> = Mutex::new(None);
unsafe extern "system" fn haber(b: *mut L2_NOTIFICATION_DATA, _: *mut core::ffi::c_void) {
    let b = unsafe { &*b };
    if b.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM { return }
    let kod = WLAN_NOTIFICATION_ACM(b.NotificationCode as i32);
    match kod {
        wlan_notification_acm_scan_complete | wlan_notification_acm_scan_fail | wlan_notification_acm_disconnected | wlan_notification_acm_interface_arrival | wlan_notification_acm_interface_removal => AG.koy(Mesaj::Olay(1000 + b.NotificationCode as u64)),
        wlan_notification_acm_connection_complete | wlan_notification_acm_connection_attempt_fail if b.dwDataSize as usize >= size_of::<WLAN_CONNECTION_NOTIFICATION_DATA>() && !b.pData.is_null() => {
            let v = unsafe { &*(b.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA) };
            if kilit(&BEKLENEN).as_ref().is_some_and(|p| *p == genis(&v.strProfileName)) { AG.koy(Mesaj::Olay(1000 + b.NotificationCode as u64 | (v.wlanReasonCode as u64) << 32)) }
            AG.koy(Mesaj::Olay(TAZELE));
        }
        _ => {}
    }
}
fn olay(m: &Mesaj, k: WLAN_NOTIFICATION_ACM) -> Option<u32> { match m { Mesaj::Olay(o) if *o & 0xFFFF_FFFF == 1000 + k.0 as u64 => Some((o >> 32) as u32), _ => None } }
fn genis(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

struct Wlan(HANDLE);
impl Wlan {
    fn ac() -> Option<Wlan> {
        let (mut s, mut h) = (0, HANDLE::default());
        unsafe {
            if WlanOpenHandle(2, None, &mut s, &mut h) != 0 { return None } // hizmet durmuş (Wi-Fi'sız masaüstü)
            WlanRegisterNotification(h, WLAN_NOTIFICATION_SOURCE_ACM, true, Some(haber), None, None, None);
        }
        Some(Wlan(h))
    }
    fn yasiyor(&self) -> bool { unsafe { let mut l = std::ptr::null_mut(); let e = WlanEnumInterfaces(self.0, None, &mut l); if !l.is_null() { WlanFreeMemory(l as _) } e == 0 } }
    /// Bağlı bağdaştırıcı; yoksa ilki. (kimlik, bağlı mı)
    fn kart(&self) -> Option<(GUID, bool)> {
        unsafe {
            let mut l = std::ptr::null_mut();
            if WlanEnumInterfaces(self.0, None, &mut l) != 0 || l.is_null() { return None }
            let d = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let k = d.iter().find(|i| i.isState == wlan_interface_state_connected).or(d.first()).map(|i| (i.InterfaceGuid, i.isState == wlan_interface_state_connected));
            WlanFreeMemory(l as _);
            k
        }
    }
    fn aglar(&self) -> std::result::Result<Vec<HamAg>, u32> {
        unsafe {
            let (k, _) = self.kart().ok_or(ERROR_NOT_FOUND.0)?;
            let mut l = std::ptr::null_mut();
            let e = WlanGetAvailableNetworkList(self.0, &k, 0, None, &mut l);
            if e != 0 || l.is_null() { return Err(e) }
            let d = std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize);
            let c = d.iter().filter(|a| a.bNetworkConnectable.as_bool()).map(|a| HamAg {
                ssid: a.dot11Ssid.ucSSID[..(a.dot11Ssid.uSSIDLength as usize).min(32)].to_vec(), profil: Some(genis(&a.strProfileName)).filter(|p| a.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0 && !p.is_empty()),
                sinyal: a.wlanSignalQuality.min(100) as u8, kilitli: a.bSecurityEnabled.as_bool(), kimlik: a.dot11DefaultAuthAlgorithm, sifre: a.dot11DefaultCipherAlgorithm, bagli: a.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
            }).collect();
            WlanFreeMemory(l as _);
            Ok(c)
        }
    }
}
impl Drop for Wlan { fn drop(&mut self) { unsafe { WlanCloseHandle(self.0, None); } } }

#[derive(Clone, Debug, PartialEq)]
struct HamAg { ssid: Vec<u8>, profil: Option<String>, sinyal: u8, kilitli: bool, kimlik: DOT11_AUTH_ALGORITHM, sifre: DOT11_CIPHER_ALGORITHM, bagli: bool }
fn guvenlik(a: &HamAg) -> Guvenlik {
    match a.kimlik {
        DOT11_AUTH_ALGO_OWE => Guvenlik::Acik, DOT11_AUTH_ALGO_80211_OPEN if !a.kilitli => Guvenlik::Acik,
        DOT11_AUTH_ALGO_RSNA_PSK | DOT11_AUTH_ALGO_WPA_PSK | DOT11_AUTH_ALGO_WPA3_SAE => Guvenlik::Parola,
        _ => Guvenlik::Kurumsal,
    }
}
/// Görünen liste: gizli ağlar düşer, aynı ad tek satır (kayıtlı olan ve güçlü olan yeğlenir), bağlı olan başta, sonra güçlüden zayıfa.
fn birlestir(l: &[HamAg]) -> Vec<AgOge> {
    let mut c: Vec<AgOge> = vec![];
    for a in l {
        let ad = String::from_utf8_lossy(&a.ssid).trim_matches('\0').to_string();
        if ad.trim().is_empty() { continue }
        match c.iter_mut().find(|o| o.ad == ad) {
            Some(o) => { o.sinyal = o.sinyal.max(a.sinyal); o.bagli |= a.bagli; if o.profil.is_none() && a.profil.is_some() { (o.profil, o.guvenlik) = (a.profil.clone(), guvenlik(a)) } }
            None => c.push(AgOge { ad, profil: a.profil.clone(), sinyal: a.sinyal, guvenlik: guvenlik(a), bagli: a.bagli }),
        }
    }
    c.sort_by(|a, b| b.bagli.cmp(&a.bagli).then(b.sinyal.cmp(&a.sinyal)).then_with(|| a.ad.cmp(&b.ad)));
    c
}
/// Ağın profili (`profil`: adı; kayıtlı ağınki ağın adından başka olabilir). Parolasız ağa kendiliğinden bağlanılmaz.
fn profil_xml(profil: &str, ssid: &[u8], kimlik: DOT11_AUTH_ALGORITHM, sifre: DOT11_CIPHER_ALGORITHM, parola: Option<&str>) -> Option<Parola> {
    let k = |s: &str| s.chars().filter(|c| !c.is_control()).fold(String::new(), |mut y, c| { match c { '&' => y += "&amp;", '<' => y += "&lt;", '>' => y += "&gt;", '"' => y += "&quot;", '\'' => y += "&apos;", c => y.push(c) } y });
    let (ad, profil) = (k(&String::from_utf8_lossy(ssid)), k(profil));
    let onalti: String = ssid.iter().map(|b| format!("{b:02X}")).collect();
    let (kim, sif) = match kimlik {
        DOT11_AUTH_ALGO_80211_OPEN => ("open", "none"), DOT11_AUTH_ALGO_OWE => ("OWE", "AES"), DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES"),
        DOT11_AUTH_ALGO_RSNA_PSK => ("WPA2PSK", if sifre == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" }), DOT11_AUTH_ALGO_WPA_PSK => ("WPAPSK", if sifre == DOT11_CIPHER_ALGO_CCMP { "AES" } else { "TKIP" }),
        _ => return None,
    };
    let mut x = String::with_capacity(1600); // büyürken parolanın kopyası bellekte kalmasın
    x += &format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{profil}</name><SSIDConfig><SSID><hex>{onalti}</hex><name>{ad}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{}</connectionMode><MSM><security><authEncryption><authentication>{kim}</authentication><encryption>{sif}</encryption><useOneX>false</useOneX></authEncryption>", if parola.is_some() { "auto" } else { "manual" });
    if let Some(p) = parola { x += "<sharedKey><keyType>"; x += if p.len() == 64 { "networkKey" } else { "passPhrase" }; x += "</keyType><protected>false</protected><keyMaterial>"; let p = Parola(k(p)); x += &p.0; x += "</keyMaterial></sharedKey>" }
    x += "</security></MSM></WLANProfile>";
    Some(Parola(x))
}
/// Windows'un bağlanamama nedeni.
fn neden(k: u32) -> AgHata { match k { WLAN_REASON_CODE_MSMSEC_BASE..=WLAN_REASON_CODE_MSMSEC_MAX | WLAN_REASON_CODE_KEY_MISMATCH => AgHata::Parola, WLAN_REASON_CODE_NETWORK_NOT_AVAILABLE | WLAN_REASON_CODE_NO_VISIBLE_AP => AgHata::Kapsam, _ => AgHata::Olmadi } }

impl Wlan {
    fn baglan(&self, k: &Isci, o: &AgOge, ham: &[HamAg], parola: Option<&Parola>) -> std::result::Result<(), AgHata> {
        let (kart, _) = self.kart().ok_or(AgHata::Olmadi)?;
        let yeni = parola.is_some() || o.profil.is_none();
        let profil = o.profil.clone().unwrap_or_else(|| o.ad.chars().filter(|c| !c.is_control()).collect());
        if yeni {
            let h = ham.iter().find(|h| String::from_utf8_lossy(&h.ssid).trim_matches('\0') == o.ad).ok_or(AgHata::Kapsam)?;
            let x = profil_xml(&profil, &h.ssid, h.kimlik, h.sifre, parola.map(|p| p.0.as_str())).ok_or(AgHata::Olmadi)?;
            let mut g: Vec<u16> = x.0.encode_utf16().chain([0]).collect();
            let mut nd = 0;
            let kur = |b: u32, nd: &mut u32| unsafe { WlanSetProfile(self.0, &kart, b, PCWSTR(g.as_ptr()), PCWSTR::null(), true, None, nd) };
            let mut e = kur(0, &mut nd);
            if e == ERROR_ACCESS_DENIED.0 { e = kur(WLAN_PROFILE_USER, &mut nd) } // kurum bütün kullanıcılar için kaydı kapatmış
            for c in &mut g { unsafe { std::ptr::write_volatile(c, 0) } }
            if e != 0 { return Err(if e == ERROR_BAD_PROFILE.0 && parola.is_some() { AgHata::Parola } else { AgHata::Olmadi }) }
        }
        let p = HSTRING::from(&profil);
        *kilit(&BEKLENEN) = Some(profil);
        k.at(|m| olay(m, wlan_notification_acm_connection_complete).or(olay(m, wlan_notification_acm_connection_attempt_fail)).is_some());
        let e = unsafe { WlanConnect(self.0, &kart, &WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(p.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() }, None) };
        // ara başarısızlıklar başarıdan önce birkaç kez gelebilir; yalnız parola hatası beklenmeden bildirilir
        let mut son = 0;
        let r = if e != 0 { Err(AgHata::Olmadi) } else {
            let bit = std::time::Instant::now() + Duration::from_secs(20);
            loop {
                let kalan = bit.saturating_duration_since(std::time::Instant::now()).as_millis() as u64;
                match k.bekle(kalan, |m| olay(m, wlan_notification_acm_connection_complete).map(|n| (true, n)).or(olay(m, wlan_notification_acm_connection_attempt_fail).map(|n| (false, n)))) {
                    Some((true, 0)) => break Ok(()),
                    Some((true, n)) => break Err(neden(if n == 0 { son } else { n })),
                    Some((false, n)) => { if neden(n) == AgHata::Parola { break Err(AgHata::Parola) } son = n }
                    None => break if self.kart().is_some_and(|k| k.1) && son == 0 { Ok(()) } else { Err(neden(son)) },
                }
            }
        };
        *kilit(&BEKLENEN) = None;
        // tutmayan parolayla kayıt bırakma: Windows durmadan denerdi
        if r.is_err() && o.profil.is_none() { unsafe { WlanDeleteProfile(self.0, &kart, &p, None); } }
        r
    }
}

/// Bağlantının hali: internete nereden bağlıyız. Konum izni istemez.
struct Hal { bagli: Option<String>, sinyal: u8, internet: bool, kablo: Kablo }
fn hal(w: &Option<Wlan>) -> Hal {
    let mut h = Hal { bagli: None, sinyal: 0, internet: false, kablo: Kablo::Yok };
    let wifi = w.as_ref().and_then(Wlan::kart).is_some_and(|k| k.1);
    let mut en_iyi = -1;
    let Ok(l) = NetworkInformation::GetConnectionProfiles() else { return h };
    for p in &l {
        let d = p.GetNetworkConnectivityLevel().unwrap_or(NetworkConnectivityLevel::None);
        if p.IsWlanConnectionProfile() == Ok(true) {
            if !wifi || d.0 <= en_iyi { continue }
            en_iyi = d.0;
            let ad = p.WlanConnectionProfileDetails().and_then(|x| x.GetConnectedSsid()).map(|s| s.to_string_lossy()).ok().filter(|s| !s.is_empty()).or_else(|| p.ProfileName().ok().map(|s| s.to_string_lossy()));
            (h.bagli, h.internet) = (ad, d == NetworkConnectivityLevel::InternetAccess);
            h.sinyal = p.GetSignalBars().and_then(|b| b.Value()).map_or(60, |b| (b * 20).min(100));
        } else if d != NetworkConnectivityLevel::None && p.NetworkAdapter().and_then(|a| a.IanaInterfaceType()) == Ok(6) {
            if d == NetworkConnectivityLevel::InternetAccess { h.kablo = Kablo::Internet } else if h.kablo == Kablo::Yok { h.kablo = Kablo::Takili }
        }
    }
    h
}
/// Konum izni sonradan verilirse liste kendiliğinden gelsin.
fn izni_izle() {
    static BIR: Once = Once::new();
    BIR.call_once(|| if let Ok(k) = AppCapability::Create(&HSTRING::from("wiFiControl")) { if k.AccessChanged(&TypedEventHandler::new(|_, _| { AG.koy(Mesaj::Istek(Istek::AglariTara)); Ok(()) })).is_ok() { std::mem::forget(k) } }) // süreç boyunca dinlenir
}

pub fn calis(k: &'static Isci) {
    let mut w: Option<Wlan> = None;
    let mut ham: Vec<HamAg> = vec![];
    // panel açık mı (sinyal tazelenir); Wi-Fi sayfası bu açılışta görüldü mü (liste yalnız o zaman okunur)
    let (mut acik, mut sayfa) = (false, false);
    let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(|_| { AG.koy(Mesaj::Olay(TAZELE)); Ok(()) })).inspect_err(|e| hata("ağ", e));
    let listele = |w: &Option<Wlan>, bitti: bool| -> Vec<HamAg> {
        let r = w.as_ref().map_or(Err(0), Wlan::aglar);
        let l = r.clone().unwrap_or_default();
        let g = birlestir(&l);
        let hal = match r { Ok(_) => AgListe::Var, Err(e) if e == ERROR_ACCESS_DENIED.0 => { izni_izle(); AgListe::Izin } Err(_) => AgListe::Okunamadi };
        yayinla(move |d| { if hal == AgListe::Var && (bitti || !g.is_empty()) { d.ag.liste = g } d.ag.liste_hali = hal; if bitti || hal == AgListe::Izin { d.ag.araniyor = false } });
        l
    };
    loop {
        let m = k.al(acik.then_some(10_000));
        if !w.as_ref().is_some_and(Wlan::yasiyor) { w = Wlan::ac() } // WLAN hizmeti yeniden başladıysa eski tutamaç ölüdür
        match m {
            Some(Mesaj::Istek(Istek::Acildi)) => acik = true,
            Some(Mesaj::Istek(Istek::Kapandi)) => { (acik, sayfa) = (false, false); continue }
            Some(Mesaj::Istek(Istek::AglariBirak)) => { sayfa = false; continue }
            Some(Mesaj::Istek(Istek::AglariTara)) if !acik => continue, // izin panel kapandıktan sonra verildi
            Some(Mesaj::Istek(Istek::AglariTara)) => {
                sayfa = true;
                ham = listele(&w, false); // bilinenler hemen
                if let Some((x, (kart, _))) = w.as_ref().and_then(|x| x.kart().map(|k| (x, k))) {
                    k.at(|m| olay(m, wlan_notification_acm_scan_complete).or(olay(m, wlan_notification_acm_scan_fail)).is_some());
                    // radyo yeni açıldıysa kart birkaç saniye hazır değildir
                    let tarandi = (0..5).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(800)) } unsafe { WlanScan(x.0, &kart, None, None, None) == 0 } });
                    if tarandi { k.bekle(4_500, |m| olay(m, wlan_notification_acm_scan_complete).or(olay(m, wlan_notification_acm_scan_fail))); ham = listele(&w, true) } else { listele(&w, true); }
                } else { listele(&w, true); }
            }
            Some(Mesaj::Istek(Istek::AgaBaglan(o, p))) => {
                let r = w.as_ref().map_or(Err(AgHata::Olmadi), |w| w.baglan(k, &o, &ham, p.as_ref()));
                let ad = o.ad;
                yayinla(move |d| { if d.ag.deneniyor.as_ref() == Some(&ad) { d.ag.deneniyor = None } d.ag.hata = r.err().map(|h| (ad, h)) });
            }
            Some(Mesaj::Istek(Istek::AgiKes)) => if let Some((w, (kart, _))) = w.as_ref().and_then(|w| w.kart().map(|k| (w, k))) { unsafe { WlanDisconnect(w.0, &kart, None); } },
            Some(Mesaj::Istek(Istek::AgiUnut(p))) => if let Some((w, (kart, _))) = w.as_ref().and_then(|w| w.kart().map(|k| (w, k))) { let e = unsafe { WlanDeleteProfile(w.0, &kart, &HSTRING::from(p), None) }; if e != 0 { hata("ağı unut", &Error::from(WIN32_ERROR(e).to_hresult())) } },
            Some(Mesaj::Olay(YENIDEN)) => w = Wlan::ac(),
            _ => {}
        }
        // birkaç haber art arda gelir
        std::thread::sleep(Duration::from_millis(120));
        k.at(|m| matches!(m, Mesaj::Olay(_)));
        let h = hal(&w);
        yayinla(move |d| { (d.ag.sinyal, d.ag.internet, d.ag.kablo) = (h.sinyal, h.internet, h.kablo); if let Some(b) = &h.bagli { for o in &mut d.ag.liste { o.bagli = o.ad == *b } d.ag.liste.sort_by_key(|o| !o.bagli) } else { for o in &mut d.ag.liste { o.bagli = false } } d.ag.bagli = h.bagli });
        if sayfa && acik { ham = listele(&w, true) }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn h(ad: &str, profil: bool, sinyal: u8, kimlik: DOT11_AUTH_ALGORITHM, bagli: bool) -> HamAg { HamAg { ssid: ad.into(), profil: profil.then(|| ad.into()), sinyal, kilitli: kimlik != DOT11_AUTH_ALGO_80211_OPEN, kimlik, sifre: DOT11_CIPHER_ALGO_CCMP, bagli } }
    #[test] fn liste_birlesir() {
        let l = birlestir(&[h("Uzak", false, 20, DOT11_AUTH_ALGO_RSNA_PSK, false), h("Ev", false, 90, DOT11_AUTH_ALGO_WPA3_SAE, false), h("Ev", true, 70, DOT11_AUTH_ALGO_RSNA_PSK, false), h("", false, 99, DOT11_AUTH_ALGO_RSNA_PSK, false), h("Kafe", false, 50, DOT11_AUTH_ALGO_80211_OPEN, false), h("Okul", false, 60, DOT11_AUTH_ALGO_RSNA, false), h("Bağlı", true, 10, DOT11_AUTH_ALGO_RSNA_PSK, true)]);
        assert_eq!(l.iter().map(|o| (o.ad.as_str(), o.profil.is_some(), o.sinyal, o.guvenlik)).collect::<Vec<_>>(), [("Bağlı", true, 10, Guvenlik::Parola), ("Ev", true, 90, Guvenlik::Parola), ("Okul", false, 60, Guvenlik::Kurumsal), ("Kafe", false, 50, Guvenlik::Acik), ("Uzak", false, 20, Guvenlik::Parola)]);
    }
    #[test] fn profil() {
        let p = |ad: &str, k, pr| profil_xml(ad, ad.as_bytes(), k, DOT11_CIPHER_ALGO_CCMP, pr).map(|p| p.0.clone());
        let x = p("A&B <ş>", DOT11_AUTH_ALGO_RSNA_PSK, Some("gizli\"&12")).unwrap();
        assert!(x.contains("<name>A&amp;B &lt;ş&gt;</name>") && x.contains("<hex>412642203CC59F3E</hex>") && x.contains("<keyMaterial>gizli&quot;&amp;12</keyMaterial>") && x.contains("WPA2PSK</authentication><encryption>AES") && x.contains("passPhrase") && x.contains(">auto<"));
        let u = "a".repeat(64); assert!(p("x", DOT11_AUTH_ALGO_WPA3_SAE, Some(&u)).unwrap().contains("networkKey"));
        let a = p("x", DOT11_AUTH_ALGO_80211_OPEN, None).unwrap(); assert!(!a.contains("sharedKey") && a.contains(">manual<") && a.contains("open</authentication><encryption>none"));
        assert!(p("x", DOT11_AUTH_ALGO_RSNA, None).is_none());
        // kayıtlı ağın yeni parolası kendi kaydına yazılır; yoksa Windows eski parolayla bağlanmayı denerdi
        let y = profil_xml("Ev 2", b"Ev", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP, Some("12345678")).unwrap(); assert!(y.0.contains("<name>Ev 2</name><SSIDConfig><SSID><hex>4576</hex><name>Ev</name>"));
        assert_eq!([neden(WLAN_REASON_CODE_MSMSEC_PSK_MISMATCH_SUSPECTED), neden(WLAN_REASON_CODE_KEY_MISMATCH), neden(WLAN_REASON_CODE_NO_VISIBLE_AP), neden(5)], [AgHata::Parola, AgHata::Parola, AgHata::Kapsam, AgHata::Olmadi]);
    }
    #[test] fn olu_tutamac() { assert!(!std::mem::ManuallyDrop::new(Wlan(HANDLE(std::ptr::null_mut()))).yasiyor()); if let Some(w) = Wlan::ac() { assert!(w.yasiyor()) } }
    /// Yalnız okur, taramaz, konum izni isteyen işlev çağırmaz.
    #[test] fn okuma() { let w = Wlan::ac(); let h = hal(&w); eprintln!("wlan: {}, bağlı: {}, internet: {}, kablo: {:?}, sinyal: {}", w.is_some(), h.bagli.is_some(), h.internet, h.kablo, h.sinyal); }
}
