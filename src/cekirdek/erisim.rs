//! Ekran okuyucu desteği (UI Automation): her pencerenin adlandırılmış öğeleri düz bir liste olarak görünür; okunur, odaklanır, tıklanır.
//! Çağrılar arayüz iş parçacığına ileti olarak gelir (UseComThreading); her yanıt o anki kareden okunur, durum tutulmaz.
use super::{dongu::{birazdan, is_sonra}, girdi::Rol, pencere::{Pencere, bul}, tur::Kutu};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::{Acquire, Relaxed, Release}};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::ClientToScreen, System::{Com::SAFEARRAY, Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::*}, UI::Accessibility::*},
    core::*,
};

struct Oge { kimlik: u64, kutu: Kutu, ad: String, rol: Rol, odaklanir: bool, /** anahtarsa: açık mı */ acik: Option<bool> }
fn ogeler(h: isize) -> Vec<Oge> {
    let Some(p) = bul(h) else { return vec![] };
    p.girdi(|g| { let (mut l, mut var): (Vec<Oge>, _) = (Vec::new(), std::collections::HashSet::new()); for b in &g.bolgeler { if !b.ad.is_empty() && !b.kutu.bos() && var.insert(b.kimlik) { l.push(Oge { kimlik: b.kimlik, kutu: b.kutu, ad: match (b.durum, b.rol) { (None, _) | (_, Rol::Anahtar) | (Some(0), Rol::Sekme) => b.ad.clone(), (Some(_), Rol::Sekme) => format!("{}, seçili", b.ad), (Some(v), Rol::Kaydirici) => format!("{}, %{v}", b.ad), (Some(v), _) => format!("{}, {}", b.ad, if v > 0 { "açık" } else { "kapalı" }) }, rol: b.rol, odaklanir: b.odaklanir, acik: (b.rol == Rol::Anahtar).then_some(b.durum.unwrap_or(0) > 0) }) } } l }).unwrap_or_default()
}
fn yok<T>() -> Result<T> { Err(Error::empty()) } // boş işaretçi, S_OK
fn gitti<T>() -> Result<T> { Err(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()) }
fn numara(l: &[i32]) -> Result<*mut SAFEARRAY> { unsafe { let d = SafeArrayCreateVector(VT_I4, 0, l.len() as u32); if d.is_null() { return Err(E_OUTOFMEMORY.into()) } for (i, v) in l.iter().enumerate() { SafeArrayPutElement(d, &(i as i32), v as *const i32 as _)? } Ok(d) } }
fn ekranda(h: isize, k: Kutu) -> UiaRect {
    let Some(p) = bul(h) else { return UiaRect::default() };
    let (o, mut n) = (p.olcek(), POINT::default());
    unsafe { let _ = ClientToScreen(HWND(h as _), &mut n); }
    UiaRect { left: (n.x as f32 + k.x * o) as f64, top: (n.y as f32 + k.y * o) as f64, width: (k.w * o) as f64, height: (k.h * o) as f64 }
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Kok { h: isize }
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider)]
struct Dugum { h: isize, kimlik: u64 }
impl Dugum { fn oge(&self) -> Result<Oge> { ogeler(self.h).into_iter().find(|o| o.kimlik == self.kimlik).map_or_else(gitti, Ok) } }
fn dugum(h: isize, o: Option<&Oge>) -> Result<IRawElementProviderFragment> { match o { Some(o) => Ok(Dugum { h, kimlik: o.kimlik }.into()), None => yok() } }
const SECENEK: ProviderOptions = ProviderOptions(ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0);

impl IRawElementProviderSimple_Impl for Kok_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(SECENEK) }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> { yok() }
    fn GetPropertyValue(&self, _: UIA_PROPERTY_ID) -> Result<VARIANT> { Ok(VARIANT::default()) } // ad ve tür pencereden gelir
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { unsafe { UiaHostProviderFromHwnd(HWND(self.h as _)) } }
}
impl IRawElementProviderFragment_Impl for Kok_Impl {
    fn Navigate(&self, y: NavigateDirection) -> Result<IRawElementProviderFragment> { let l = ogeler(self.h); match y { NavigateDirection_FirstChild => dugum(self.h, l.first()), NavigateDirection_LastChild => dugum(self.h, l.last()), _ => yok() } }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { yok() }
    fn BoundingRectangle(&self) -> Result<UiaRect> { let b = bul(self.h).map_or((0.0, 0.0), |p| p.boyut()); Ok(ekranda(self.h, super::tur::kutu(0.0, 0.0, b.0, b.1))) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { yok() }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Kok { h: self.h }.into()) }
}
impl IRawElementProviderFragmentRoot_Impl for Kok_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> { let s = ekranda(self.h, Kutu::default()); let o = bul(self.h).map_or(1.0, |p| p.olcek()) as f64; let (x, y) = (((x - s.left) / o) as f32, ((y - s.top) / o) as f32); dugum(self.h, ogeler(self.h).iter().rev().find(|o| o.kutu.icinde(x, y))) }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { let f = bul(self.h).and_then(|p| p.girdi(|g| g.odak())).unwrap_or(0); dugum(self.h, ogeler(self.h).iter().find(|o| o.kimlik == f)) }
}
impl IRawElementProviderSimple_Impl for Dugum_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(SECENEK) }
    fn GetPatternProvider(&self, d: UIA_PATTERN_ID) -> Result<IUnknown> {
        let (o, yeni) = (self.oge()?, || Dugum { h: self.h, kimlik: self.kimlik });
        match d { UIA_TogglePatternId if o.acik.is_some() => Ok(IToggleProvider::from(yeni()).into()), UIA_InvokePatternId if o.acik.is_none() && o.rol != Rol::Bilgi => Ok(IInvokeProvider::from(yeni()).into()), _ => yok() }
    }
    fn GetPropertyValue(&self, o: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let g = self.oge()?;
        Ok(match o {
            UIA_NamePropertyId => VARIANT::from(g.ad.as_str()),
            UIA_ControlTypePropertyId => VARIANT::from(match g.rol { Rol::Dugme => UIA_ButtonControlTypeId, Rol::Anahtar => UIA_CheckBoxControlTypeId, Rol::Kaydirici => UIA_SliderControlTypeId, Rol::Metin => UIA_EditControlTypeId, Rol::Liste => UIA_ListItemControlTypeId, Rol::Sekme => UIA_TabItemControlTypeId, Rol::Menu => UIA_MenuItemControlTypeId, Rol::Bilgi => UIA_TextControlTypeId }.0),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(g.odaklanir),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(bul(self.h).and_then(|p| p.girdi(|g| g.odakta(self.kimlik))).unwrap_or(false)),
            UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => VARIANT::from(true),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { yok() }
}
impl IRawElementProviderFragment_Impl for Dugum_Impl {
    fn Navigate(&self, y: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if y == NavigateDirection_Parent { return Ok(Kok { h: self.h }.into()) }
        let l = ogeler(self.h);
        let Some(i) = l.iter().position(|o| o.kimlik == self.kimlik) else { return gitti() };
        match y { NavigateDirection_NextSibling => dugum(self.h, l.get(i + 1)), NavigateDirection_PreviousSibling => dugum(self.h, i.checked_sub(1).and_then(|i| l.get(i))), _ => yok() }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { numara(&[UiaAppendRuntimeId as i32, self.kimlik as i32, (self.kimlik >> 32) as i32]) }
    fn BoundingRectangle(&self) -> Result<UiaRect> { Ok(ekranda(self.h, self.oge()?.kutu)) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { yok() }
    fn SetFocus(&self) -> Result<()> { let (h, k) = (self.h, self.kimlik); birazdan(move || if let Some(p) = bul(h) { p.girdi(|g| g.odakla(k)); p.yenile() }); Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Kok { h: self.h }.into()) }
}
impl IInvokeProvider_Impl for Dugum_Impl { fn Invoke(&self) -> Result<()> { let (h, k) = (self.h, self.kimlik); birazdan(move || if let Some(p) = bul(h) { p.girdi(|g| g.tikla(k)); p.ciz_kare(); p.yenile() }); Ok(()) } }

impl IToggleProvider_Impl for Dugum_Impl {
    fn Toggle(&self) -> Result<()> { self.Invoke() }
    fn ToggleState(&self) -> Result<ToggleState> { Ok(if self.oge()?.acik == Some(true) { ToggleState_On } else { ToggleState_Off }) }
}

/// UIA kitaplığı yüklendi mi? İlk çağrısı kitaplığı yükler ve hizmetlerine bağlanır: yeni açılmış bir Windows 11 ARM makinede 0,5-5 sn sürdü.
/// Bu yüzden arayüzde hiç yapılmaz: ilk soru yüklemeyi arka planda başlatır; kimse sormazsa (ekran okuyucu yoksa) kitaplık bu sürece hiç girmez.
static HAZIR: AtomicBool = AtomicBool::new(false);
/// Kitaplık yüklenirken öğelerini soran son pencere (0: soran yok).
static SORAN: AtomicIsize = AtomicIsize::new(0);
fn dinleyen_var() -> bool { !super::sinamada() && HAZIR.load(Acquire) && unsafe { UiaClientsAreListening() }.as_bool() }
/// WM_GETOBJECT yanıtı. None: kitaplık daha yükleniyor, soran şimdilik pencereyi öğesiz görür; yüklenince odaktaki öğe duyurulur, okuyucu yeniden sorar.
pub(super) fn yanitla(h: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if HAZIR.load(Acquire) { return Some(unsafe { UiaReturnRawElementProvider(h, w, l, &IRawElementProviderSimple::from(Kok { h: h.0 as isize })) }) }
    if SORAN.swap(h.0 as isize, Relaxed) == 0 { is_sonra(yukle, |_| if let Some(p) = bul(SORAN.load(Relaxed)) { odak_degisti(&p) }) }
    None
}
fn yukle() { unsafe { UiaReturnRawElementProvider(HWND::default(), WPARAM(0), LPARAM(0), None::<&IRawElementProviderSimple>); } HAZIR.store(true, Release) }
/// Klavye odağı değişti: ekran okuyucu yeni öğeyi okusun.
pub(super) fn odak_degisti(p: &Pencere) { if dinleyen_var() { if let Some(k) = p.girdi(|g| g.odak()).filter(|k| *k != 0) { unsafe { let _ = UiaRaiseAutomationEvent(&IRawElementProviderSimple::from(Dugum { h: p.no(), kimlik: k }), UIA_AutomationFocusChangedEventId); } } } }
/// Odaktaki öğe klavyeyle değişti (anahtar, kaydırıcı, seçenek): yeni değeri adında, ekran okuyucu yeniden okusun.
pub(super) fn deger_degisti(p: &Pencere) {
    if !dinleyen_var() { return }
    let k = p.girdi(|g| g.odak()).unwrap_or(0);
    if let Some(o) = ogeler(p.no()).into_iter().find(|o| o.kimlik == k) {
        let (ne, deger) = o.acik.map_or_else(|| (UIA_NamePropertyId, VARIANT::from(o.ad.as_str())), |a| (UIA_ToggleToggleStatePropertyId, VARIANT::from(a as i32)));
        unsafe { let _ = UiaRaiseAutomationPropertyChangedEvent(&IRawElementProviderSimple::from(Dugum { h: p.no(), kimlik: k }), ne, &VARIANT::default(), &deger); }
    }
}
/// Pencere yok edilmeden: UIA'nın tuttuğu başvurular bırakılır.
pub(super) fn birak(h: HWND) { if HAZIR.load(Acquire) { unsafe { UiaReturnRawElementProvider(h, WPARAM(0), LPARAM(0), None::<&IRawElementProviderSimple>); } } }

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{Ciz, Gorunum, yz, sahne::Sahne, sinama_baslat};
    /// Kitaplığı arayüz yüklemez: ilk soru öğesiz yanıtlanır, yükleme arka planda sürer. İşçi ileti işlemez: yükleme ona pencere açarsa
    /// herkese gönderilen iletiler (tema, saat) bütün bilgisayarı bekletirdi.
    #[test] fn arkada_yuklenir() {
        use windows::Win32::{System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId}, UI::WindowsAndMessaging::EnumThreadWindows};
        unsafe extern "system" fn var(_: HWND, l: LPARAM) -> BOOL { unsafe { *(l.0 as *mut u32) += 1 } true.into() }
        let yuklu = || unsafe { GetModuleHandleW(w!("uiautomationcore.dll")) }.is_ok();
        sinama_baslat();
        let (once, sor) = (yuklu(), || yanitla(HWND::default(), WPARAM(0), LPARAM(UiaRootObjectId as isize)));
        birak(HWND::default()); assert_eq!(yuklu(), once, "arayüzde yüklendi"); assert!(sor().is_none()); // sonrasını arka plan yükler, hemen bitebilir
        assert!(crate::cekirdek::dongu::bekle(60_000, || HAZIR.load(Acquire)) && yuklu() && sor().is_some());
        let n = std::thread::spawn(|| unsafe { yukle(); let mut n = 0u32; let _ = EnumThreadWindows(GetCurrentThreadId(), Some(var), LPARAM(&mut n as *mut u32 as isize)); n }).join().unwrap();
        assert_eq!(n, 0);
    }
    struct S(u32);
    impl Gorunum for S { fn ciz(&mut self, c: &mut Ciz) { let mut a = c.alan.ic(8.0); if c.dugme(a.ust(30.0), None, "Kaydet", true).tik { self.0 += 1 } let mut b = true; c.anahtar(a.ust(30.0), "Wi-Fi", &mut b); c.kaydirici(a.ust(20.0), "Ses", &mut 0.4); c.secim(a.ust(20.0), "Yer", &["Alt", "Üst"], &mut 1); c.metin_kutusu_ayrinti(9, a.ust(20.0), &mut "gizli şifre".to_string(), "Parola", yz(13.0), true); } }
    #[test] fn agac() {
        sinama_baslat();
        let s = Sahne::yeni(S(0), 200.0, 160.0);
        let k = IRawElementProviderFragment::from(Kok { h: s.p.no() });
        unsafe {
            let a = k.Navigate(NavigateDirection_FirstChild).unwrap();
            let ad = |x: &IRawElementProviderFragment| x.cast::<IRawElementProviderSimple>().unwrap().GetPropertyValue(UIA_NamePropertyId).unwrap().to_string();
            assert_eq!(ad(&a), "Kaydet");
            let b = a.Navigate(NavigateDirection_NextSibling).unwrap(); assert_eq!(ad(&b), "Wi-Fi");
            let y = b.cast::<IRawElementProviderSimple>().unwrap(); assert!(y.GetPatternProvider(UIA_InvokePatternId).is_err()); assert_eq!(y.GetPatternProvider(UIA_TogglePatternId).unwrap().cast::<IToggleProvider>().unwrap().ToggleState().unwrap(), ToggleState_On, "yoksa ekran okuyucu her anahtara \"işaretli değil\" der");
            let (mut l, mut x) = (vec![], b); while let Ok(y) = x.Navigate(NavigateDirection_NextSibling) { l.push(ad(&y)); x = y }
            assert_eq!(l, ["Ses, %40", "Alt", "Üst, seçili", "Parola"], "durum okunur, parola okunmaz");
            a.cast::<IRawElementProviderSimple>().unwrap().GetPatternProvider(UIA_InvokePatternId).unwrap().cast::<IInvokeProvider>().unwrap().Invoke().unwrap();
        }
        s.durul();
        assert_eq!(s.p.ile::<S, _>(|v, _| v.0), Some(1));
    }
}
