//! Ses: ana düzey, çıkış aygıtları, uygulama düzeyleri. Bütün Core Audio nesneleri bu işçide yaşar. Geri çağrılar yalnız haber verir;
//! aygıt değişince (kulaklık, HDMI, uyku) her şey bırakılıp baştan kurulur: bayat nesneyle kalmak bu alanın bilinen kusurudur.
#![allow(non_upper_case_globals)] // Windows'un değişmez adları desende geçiyor
use super::{durum::*, isci::*};
use crate::{cekirdek::*, sistem::konak};
use std::{cell::RefCell, collections::HashMap, sync::atomic::{AtomicU64, Ordering::*}, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::*, Media::Audio::{Endpoints::*, *}, System::{Com::*, Com::StructuredStorage::PropVariantToStringAlloc, Threading::*}, UI::Shell::PropertiesSystem::IPropertyStore},
    core::*,
};

/// Bizim değişikliklerimizin imzası: yankısı geri gelince yok sayılır.
const BIZ: GUID = GUID::from_u128(0x5a1f6c0e_7f2b_4b0e_9d53_0c9b7e1a44d2);
const AYGIT: u64 = 10;
const OTURUM: u64 = 11;

#[implement(IAudioEndpointVolumeCallback)]
struct DuzeyHaber(AtomicU64);
impl IAudioEndpointVolumeCallback_Impl for DuzeyHaber_Impl {
    fn OnNotify(&self, b: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let b = unsafe { &*b };
        let (v, s) = (b.fMasterVolume, b.bMuted.as_bool());
        // karıştırıcı aynı değeri art arda yazar: binde birden küçük değişiklik haber değildir
        let y = (v * 1000.0).round() as u64 * 2 + s as u64;
        if self.0.swap(y, Relaxed) != y && b.guidEventContext != BIZ { yayinla(move |d| (d.ses.duzey, d.ses.sessiz) = (v, s)) }
        Ok(())
    }
}
#[implement(IMMNotificationClient)]
struct AygitHaber;
impl IMMNotificationClient_Impl for AygitHaber_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { SES.koy(Mesaj::Olay(AYGIT)); MAVI.koy(Mesaj::Olay(TAZELE)); Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { SES.koy(Mesaj::Olay(AYGIT)); Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { SES.koy(Mesaj::Olay(AYGIT)); Ok(()) }
    fn OnDefaultDeviceChanged(&self, a: EDataFlow, r: ERole, _: &PCWSTR) -> Result<()> { if a == eRender && r == eMultimedia { SES.koy(Mesaj::Olay(AYGIT)) } Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}
#[implement(IAudioSessionNotification, IAudioSessionEvents)]
struct OturumHaber;
impl IAudioSessionNotification_Impl for OturumHaber_Impl { fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> { SES.koy(Mesaj::Olay(OTURUM)); Ok(()) } }
impl IAudioSessionEvents_Impl for OturumHaber_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, k: *const GUID) -> Result<()> { if k.is_null() || unsafe { *k } != BIZ { SES.koy(Mesaj::Olay(OTURUM)) } Ok(()) }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> { Ok(()) }
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> { SES.koy(Mesaj::Olay(OTURUM)); Ok(()) }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> { SES.koy(Mesaj::Olay(OTURUM)); Ok(()) }
}

/// Windows'un varsayılan çıkışı değiştiren arayüzü (belgelenmemiştir; Windows 7'den beri aynı, bütün ses araçları bunu kullanır).
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait ICikisKurali: IUnknown {
    unsafe fn a0(&self) -> HRESULT; unsafe fn a1(&self) -> HRESULT; unsafe fn a2(&self) -> HRESULT; unsafe fn a3(&self) -> HRESULT; unsafe fn a4(&self) -> HRESULT;
    unsafe fn a5(&self) -> HRESULT; unsafe fn a6(&self) -> HRESULT; unsafe fn a7(&self) -> HRESULT; unsafe fn a8(&self) -> HRESULT; unsafe fn a9(&self) -> HRESULT;
    unsafe fn varsayilan(&self, id: PCWSTR, rol: ERole) -> HRESULT;
}
const CIKIS_KURALI: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// CoTaskMem dizgisini alıp serbest bırakır.
pub(super) fn al_dizgi(p: PWSTR) -> String { if p.is_null() { return String::new() } unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }
const fn anahtar(g: u128, pid: u32) -> PROPERTYKEY { PROPERTYKEY { fmtid: GUID::from_u128(g), pid } }
const BICIM: PROPERTYKEY = anahtar(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e, 0);
const ADI: PROPERTYKEY = anahtar(0xa45c254e_df1c_4efd_8020_67d146a850e0, 2);
const YOLU: PROPERTYKEY = anahtar(0xa45c254e_df1c_4efd_8020_67d146a850e0, 24);
const AYGIT_ADI: PROPERTYKEY = anahtar(0x026e516e_b814_414b_83cd_856d6fef4822, 2);
fn ozellik(s: &IPropertyStore, k: &PROPERTYKEY) -> String { unsafe { s.GetValue(k).and_then(|v| PropVariantToStringAlloc(&v)).map(al_dizgi).unwrap_or_default() } }
/// Çıkışın türü: bağlandığı yol ve ucun biçimi (EndpointFormFactor).
fn cikis_turu(yol: &str, bicim: u32) -> CikisTuru { if yol.starts_with("BTH") { CikisTuru::Bluetooth } else { match EndpointFormFactor(bicim as i32) { Headphones | Headset => CikisTuru::Kulaklik, DigitalAudioDisplayDevice => CikisTuru::Ekran, _ => CikisTuru::Hoparlor } } }
/// "2- USB Audio Device" gibi sürücü adlarının başındaki sıra numarası gösterilmez.
fn sade_ad(s: &str) -> &str { match s.split_once("- ") { Some((n, a)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => a, _ => s } }

struct Oturum { id: String, yol: String, k: IAudioSessionControl2, v: ISimpleAudioVolume, haber: IAudioSessionEvents }
impl Drop for Oturum { fn drop(&mut self) { unsafe { let _ = self.k.UnregisterAudioSessionNotification(&self.haber); } } }
struct Aygit { id: String, d: IMMDevice, v: IAudioEndpointVolume, haber: IAudioEndpointVolumeCallback, yonetici: Option<(IAudioSessionManager2, IAudioSessionNotification)>, oturumlar: Vec<Oturum> }
impl Drop for Aygit { fn drop(&mut self) { unsafe { let _ = self.v.UnregisterControlChangeNotify(&self.haber); if let Some((y, h)) = &self.yonetici { let _ = y.UnregisterSessionNotification(h); } } } }

impl Aygit {
    fn bagla(e: &IMMDeviceEnumerator) -> Result<Aygit> {
        unsafe {
            let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
            let haber: IAudioEndpointVolumeCallback = DuzeyHaber(AtomicU64::new(u64::MAX)).into();
            let id = al_dizgi(d.GetId()?);
            v.RegisterControlChangeNotify(&haber)?; // en son: bundan sonra düşen adım haberi kayıtlı bırakırdı
            Ok(Aygit { id, d, v, haber, yonetici: None, oturumlar: vec![] })
        }
    }
    fn oku(&self) -> Result<(f32, bool)> { unsafe { Ok((self.v.GetMasterVolumeLevelScalar()?, self.v.GetMute()?.as_bool())) } }
    fn yaz(&self, v: f32) -> Result<()> { unsafe { self.v.SetMasterVolumeLevelScalar(v, &BIZ)?; let s = v < 0.005; if self.v.GetMute()?.as_bool() != s { self.v.SetMute(s, &BIZ)? } } Ok(()) }
    /// Ses çıkaran programlar; aynı programın oturumları tek satır.
    fn oturumlari_oku(&mut self) -> Result<Vec<UygSes>> {
        self.oturumlar.clear();
        unsafe {
            if self.yonetici.is_none() { let y: IAudioSessionManager2 = self.d.Activate(CLSCTX_ALL, None)?; let h: IAudioSessionNotification = OturumHaber.into(); y.RegisterSessionNotification(&h)?; self.yonetici = Some((y, h)) } // haber önce, okuma sonra: arada açılan kaçmasın
            let l = self.yonetici.as_ref().unwrap().0.GetSessionEnumerator()?;
            for i in 0..l.GetCount()? {
                let Ok(k) = l.GetSession(i).and_then(|k| k.cast::<IAudioSessionControl2>()) else { continue };
                if k.GetState().map_or(true, |s| s == AudioSessionStateExpired) { continue }
                let yol = if k.IsSystemSoundsSession() == S_OK { String::new() } else { match k.GetProcessId().ok().filter(|p| *p != 0).map(program_yolu) { Some(y) if !y.is_empty() => y, _ => continue } };
                let Ok(v) = k.cast::<ISimpleAudioVolume>() else { continue }; // o an biten oturum yüzünden bütün aygıt baştan kurulmasın
                let haber: IAudioSessionEvents = OturumHaber.into();
                let _ = k.RegisterAudioSessionNotification(&haber);
                self.oturumlar.push(Oturum { id: if yol.is_empty() { "sistem".into() } else { yol.to_lowercase() }, yol, k, v, haber });
            }
            let mut c: Vec<UygSes> = vec![];
            for o in &self.oturumlar {
                let (Ok(v), Ok(s)) = (o.v.GetMasterVolume(), o.v.GetMute()) else { continue };
                match c.iter_mut().find(|u| u.id == o.id) { Some(u) => { u.duzey = u.duzey.max(v); u.sessiz &= s.as_bool() } None => c.push(UygSes { id: o.id.clone(), ad: if o.yol.is_empty() { "Sistem sesleri".into() } else { dosya_adi(&o.yol) }, yol: o.yol.clone(), simge: None, duzey: v, sessiz: s.as_bool() }) }
            }
            c.sort_by_key(|u| (u.yol.is_empty(), u.ad.to_lowercase()));
            Ok(c)
        }
    }
}
fn dosya_adi(y: &str) -> String { let a = y.rsplit('\\').next().unwrap_or(y); let a = a.strip_suffix(".exe").or_else(|| a.strip_suffix(".EXE")).unwrap_or(a); let mut k = a.chars(); k.next().map_or(String::new(), |b| b.to_uppercase().chain(k).collect()) }
fn program_yolu(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
fn cikislari_oku(e: &IMMDeviceEnumerator, secili: &str) -> Result<Vec<Cikis>> {
    unsafe {
        let l = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut c: Vec<Cikis> = (0..l.GetCount()?).filter_map(|i| { // arada çıkarılan aygıt atlanır
            let d = l.Item(i).ok()?;
            let id = al_dizgi(d.GetId().ok()?);
            let s = d.OpenPropertyStore(STGM_READ).ok()?;
            let bicim = s.GetValue(&BICIM).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            Some(Cikis { secili: id == secili, id, ad: ozellik(&s, &ADI), aygit: sade_ad(&ozellik(&s, &AYGIT_ADI)).to_string(), tur: cikis_turu(&ozellik(&s, &YOLU), bicim) })
        }).collect();
        c.sort_by(|a, b| (&a.ad, &a.aygit).cmp(&(&b.ad, &b.aygit)));
        Ok(c)
    }
}
fn varsayilan_yap(id: &str) -> Result<()> { unsafe { let k: ICikisKurali = CoCreateInstance(&CIKIS_KURALI, None, CLSCTX_ALL)?; let id = HSTRING::from(id); for r in [eConsole, eMultimedia, eCommunications] { k.varsayilan(PCWSTR(id.as_ptr()), r).ok()? } } Ok(()) }

thread_local! {
    /// Programın görünen adı ve simgesi (arayüz iş parçacığında; konaktan bir kez istenir).
    static KIMLIK: RefCell<HashMap<String, (Option<String>, Option<Resim>)>> = Default::default();
}
/// Uygulama listesini yayınlar, bilinen ad ve simgeleri koyar, bilinmeyenleri ister.
fn uygulamalari_yay(mut l: Vec<UygSes>) {
    ui(move || {
        let mut yeni = vec![];
        KIMLIK.with(|k| { let mut k = k.borrow_mut(); for u in l.iter_mut().filter(|u| !u.yol.is_empty()) { match k.get(&u.yol) { Some((a, s)) => { if let Some(a) = a { u.ad = a.clone() } u.simge = s.clone() } None => { k.insert(u.yol.clone(), (None, konak::simge_hazir(&u.yol, 32))); yeni.push(u.yol.clone()) } } } });
        degistir(|d| d.ses.uygulamalar = l);
        for y in yeni {
            let (y1, y2) = (y.clone(), y.clone());
            konak::coz(&y, move |c| if !c.ad.is_empty() { KIMLIK.with(|k| k.borrow_mut().entry(y1.clone()).or_default().0 = Some(c.ad.clone())); degistir(|d| for u in &mut d.ses.uygulamalar { if u.yol == y1 { u.ad = c.ad.clone() } }) });
            konak::simge(&y, 32, move |r| if let Some(r) = r { KIMLIK.with(|k| k.borrow_mut().entry(y2.clone()).or_default().1 = Some(r.clone())); degistir(|d| for u in &mut d.ses.uygulamalar { if u.yol == y2 { u.simge = Some(r.clone()) } }) });
        }
    });
}

pub fn calis(k: &'static Isci) {
    let e: IMMDeviceEnumerator = match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } { Ok(e) => e, Err(h) => { hata("ses", &h); yayinla(|d| d.ses.var = Some(false)); std::thread::sleep(Duration::from_secs(30)); return } };
    let haber: IMMNotificationClient = AygitHaber.into();
    unsafe { let _ = e.RegisterEndpointNotificationCallback(&haber); }
    let (mut sayfa, mut kurulus, mut bos) = (false, [None::<Instant>; 3], 0);
    let mut a: Option<Aygit>;
    'kur: loop {
        // çok sık kurulum (gelip giden kulaklık): soluklan
        if kurulus[0].is_some_and(|b| b.elapsed() < Duration::from_secs(10)) { std::thread::sleep(Duration::from_secs(5)) }
        kurulus = [kurulus[1], kurulus[2], Some(Instant::now())];
        a = Aygit::bagla(&e).ok();
        let id = a.as_ref().map(|a| a.id.clone()).unwrap_or_default();
        let (var, (v, s), l) = (a.is_some(), a.as_ref().and_then(|a| a.oku().ok()).unwrap_or_default(), cikislari_oku(&e, &id).unwrap_or_default());
        yayinla(move |d| { (d.ses.var, d.ses.duzey, d.ses.sessiz, d.ses.cikislar) = (Some(var), v, s, l); if !var { d.ses.uygulamalar.clear() } });
        if sayfa { k.koy(Mesaj::Olay(OTURUM)) }
        bos = if a.is_some() { 0 } else { bos + 1 };
        loop {
            // açılışta ses hizmeti geç gelebilir: birkaç kez daha bak
            let Some(m) = k.al((a.is_none() && bos <= 6).then_some(5_000)) else { continue 'kur };
            let r: Result<()> = match (m, a.as_mut()) {
                (Mesaj::Olay(AYGIT | YENIDEN), _) => { std::thread::sleep(Duration::from_millis(300)); k.at(|m| matches!(m, Mesaj::Olay(AYGIT | YENIDEN))); continue 'kur }
                (Mesaj::Istek(Istek::Cikis(id)), _) => { if let Err(h) = varsayilan_yap(&id) { hata("ses çıkışı", &h); k.koy(Mesaj::Olay(AYGIT)) } Ok(()) } // olmadıysa seçim ekranda geri dönsün
                (Mesaj::Istek(Istek::SesSayfasi(b)), Some(a)) => { sayfa = b; if b { a.oturumlari_oku().map(uygulamalari_yay) } else { a.oturumlar.clear(); Ok(()) } }
                (Mesaj::Istek(Istek::SesSayfasi(b)), None) => { sayfa = b; Ok(()) }
                (Mesaj::Istek(Istek::Kapandi), Some(a)) => { sayfa = false; a.oturumlar.clear(); Ok(()) }
                (Mesaj::Istek(Istek::Acildi) | Mesaj::Olay(TAZELE), Some(a)) => a.oku().map(|(v, s)| yayinla(move |d| (d.ses.duzey, d.ses.sessiz) = (v, s))),
                (Mesaj::Istek(Istek::Acildi), None) => continue 'kur,
                (Mesaj::Olay(OTURUM), Some(a)) if sayfa => { std::thread::sleep(Duration::from_millis(60)); k.at(|m| *m == Mesaj::Olay(OTURUM)); a.oturumlari_oku().map(uygulamalari_yay) }
                (Mesaj::Istek(Istek::Ses(v)), Some(a)) => a.yaz(v),
                (Mesaj::Istek(Istek::Sessiz(s)), Some(a)) => unsafe { a.v.SetMute(s, &BIZ) },
                (Mesaj::Istek(Istek::UygSes(id, v)), Some(a)) => { for o in a.oturumlar.iter().filter(|o| o.id == id) { unsafe { let _ = o.v.SetMasterVolume(v, &BIZ); let _ = o.v.SetMute(false, &BIZ); } } Ok(()) }
                (Mesaj::Istek(Istek::UygSessiz(id, s)), Some(a)) => { for o in a.oturumlar.iter().filter(|o| o.id == id) { unsafe { let _ = o.v.SetMute(s, &BIZ); } } Ok(()) }
                _ => Ok(()),
            };
            if r.is_err() { continue 'kur } // aygıt elden gitti (0x88890004…): baştan
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn adlar() {
        assert_eq!([sade_ad("2- USB Audio Device"), sade_ad("Realtek- Audio"), sade_ad("Realtek(R) Audio")], ["USB Audio Device", "Realtek- Audio", "Realtek(R) Audio"]);
        assert_eq!([dosya_adi(r"C:\Program Files\Spotify\spotify.exe"), dosya_adi("a.EXE"), dosya_adi("")], ["Spotify", "A", ""]);
        assert_eq!([cikis_turu("BTHENUM", 1), cikis_turu("INTELAUDIO", 3), cikis_turu("HDAUDIO", 9), cikis_turu("USB", 1)], [CikisTuru::Bluetooth, CikisTuru::Kulaklik, CikisTuru::Ekran, CikisTuru::Hoparlor]);
    }
    /// Yalnız okur: gerçek aygıtın düzeyi ve listesi alınabiliyor mu (değer değiştirilmez, ad yazılmaz).
    #[test] fn okuma() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let Ok(e) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else { return };
        let Ok(a) = Aygit::bagla(&e) else { return };
        let (v, _) = a.oku().unwrap(); assert!((0.0..=1.0).contains(&v));
        let l = cikislari_oku(&e, &a.id).unwrap(); assert_eq!(l.iter().filter(|c| c.secili).count(), 1); assert!(l.iter().all(|c| !c.ad.is_empty()));
        eprintln!("çıkış: {}", l.len());
        assert!(unsafe { CoCreateInstance::<_, ICikisKurali>(&CIKIS_KURALI, None, CLSCTX_ALL) }.is_ok(), "çıkış seçme arayüzü yok");
    }
}
