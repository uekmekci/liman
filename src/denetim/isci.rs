//! Aygıt işçileri: her aygıtın hiç bitmeyen kendi iş parçacığı vardır (COM nesneleri ömür boyu orada durur). Biri takılırsa yalnız
//! o aygıt eskir; arayüz ve öbürleri sürer. Sırada bekleyen aynı kaydırıcı isteklerinin yalnız sonuncusu kalır.
use super::{ag, durum::Istek, ekran, guc, mavi, parlaklik, radyo, ses};
use crate::{cekirdek::*, sistem::{calistir, medya}};
use std::{collections::VecDeque, panic::{AssertUnwindSafe, catch_unwind}, sync::{Condvar, Mutex, atomic::{AtomicBool, Ordering::*}}, time::{Duration, Instant}};
use windows::{Win32::System::Com::{COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoInitializeEx}, core::*};

#[derive(Clone, Debug, PartialEq)]
pub enum Mesaj { Istek(Istek), /** aygıttan bildirim (kodu işçiye özel) */ Olay(u64) }
pub struct Isci { ad: &'static str, govde: fn(&'static Isci), kuyruk: Mutex<VecDeque<Mesaj>>, zil: Condvar, basladi: AtomicBool }
/// Aynı anahtarlı istekten yalnız sonuncusu bekler.
fn anahtar(m: &Mesaj) -> Option<(u8, &str)> { match m { Mesaj::Istek(Istek::Ses(_)) => Some((0, "")), Mesaj::Istek(Istek::Parlaklik(_)) => Some((1, "")), Mesaj::Istek(Istek::UygSes(i, _)) => Some((2, i)), Mesaj::Istek(Istek::DisParlaklik(i, _)) => Some((3, i)), _ => None } }
impl Isci {
    pub const fn yeni(ad: &'static str, govde: fn(&'static Isci)) -> Isci { Isci { ad, govde, kuyruk: Mutex::new(VecDeque::new()), zil: Condvar::new(), basladi: AtomicBool::new(false) } }
    pub fn koy(&self, m: Mesaj) {
        let mut k = kilit(&self.kuyruk);
        let a = anahtar(&m);
        k.retain(|x| x != &m && (a.is_none() || anahtar(x) != a));
        k.push_back(m);
        drop(k);
        self.zil.notify_one();
    }
    /// İşçiye iletir; ilk iletide iş parçacığı başlar. İş parçacığı kurmak çekirdeği, csrss'i ve virüs tarayıcısını bekletir (yük
    /// altında 100 ms'yi geçti): arayüzde değil, havuzdaki bir işçide kurulur.
    pub fn gonder(&'static self, m: Mesaj) { self.koy(m); if !self.basladi.swap(true, AcqRel) { is(move || self.kur()) } }
    fn kur(&'static self) {
        #[cfg(test)] { *kilit(&sinama::KURAN) = Some(std::thread::current().id()) }
        let r = std::thread::Builder::new().name(self.ad.into()).stack_size(1 << 19).spawn(move || {
            dongu::arka_oncelik();
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE); }
            // gövde dönmez; çökerse (kancaya yazılır) biraz bekleyip baştan kurar
            loop { let _ = catch_unwind(AssertUnwindSafe(|| (self.govde)(self))); std::thread::sleep(Duration::from_secs(5)) }
        });
        if r.is_err() { self.basladi.store(false, Release) }
    }
    /// Sıradaki ileti; `ms` dolarsa None.
    pub fn al(&self, ms: Option<u64>) -> Option<Mesaj> {
        let son = ms.map(|m| Instant::now() + Duration::from_millis(m));
        let mut k = kilit(&self.kuyruk);
        loop {
            if let Some(m) = k.pop_front() { return Some(m) }
            k = match son {
                None => self.zil.wait(k).unwrap_or_else(|z| z.into_inner()),
                Some(s) => { let kalan = s.checked_duration_since(Instant::now()).filter(|k| !k.is_zero())?; self.zil.wait_timeout(k, kalan).unwrap_or_else(|z| z.into_inner()).0 }
            }
        }
    }
    /// Koşula uyan ilk iletiyi sıradan çeker, öbürlerine dokunmaz; `ms` dolarsa None.
    pub fn bekle<T>(&self, ms: u64, f: impl Fn(&Mesaj) -> Option<T>) -> Option<T> {
        let son = Instant::now() + Duration::from_millis(ms);
        let mut k = kilit(&self.kuyruk);
        loop {
            if let Some((i, v)) = k.iter().enumerate().find_map(|(i, m)| f(m).map(|v| (i, v))) { k.remove(i); return Some(v) }
            let kalan = son.checked_duration_since(Instant::now()).filter(|k| !k.is_zero())?;
            k = self.zil.wait_timeout(k, kalan).unwrap_or_else(|z| z.into_inner()).0;
        }
    }
    pub fn at(&self, f: impl Fn(&Mesaj) -> bool) { kilit(&self.kuyruk).retain(|m| !f(m)) }
}
/// Sonuç Windows'un iş parçacığından bizimkine geçer; ikisi de aynı (çok iş parçacıklı) dairededir.
pub struct Tasi<T>(pub T);
unsafe impl<T> Send for Tasi<T> {}
/// WinRT işleminin süreli beklenmesi (`join` sonsuza dek bekler); süresi dolan iptal edilir.
macro_rules! sinirli {
    ($op:expr, $ms:expr) => {
        $op.and_then(|op| {
            let (g, a) = std::sync::mpsc::channel();
            op.when(move |r| { let _ = g.send($crate::denetim::isci::Tasi(r)); })?;
            a.recv_timeout(std::time::Duration::from_millis($ms)).map(|t| t.0).unwrap_or_else(|_| { let _ = op.Cancel(); Err(windows::core::Error::from_hresult(windows::core::HRESULT(0x800705B4u32 as i32))) }) // ERROR_TIMEOUT
        })
    };
}
pub(super) use sinirli;
/// Hata kaydı: kişisel bilgi yazılmaz, yalnız işin adı ve kodu.
pub fn hata(ne: &str, e: &Error) { ayar::kaydet_satir("hata.txt", &format!("denetim: {ne}: 0x{:08X}", e.code().0)) }

pub static SES: Isci = Isci::yeni("ses", ses::calis);
pub static AG: Isci = Isci::yeni("ag", ag::calis);
pub static RADYO: Isci = Isci::yeni("radyo", radyo::calis);
pub static MAVI: Isci = Isci::yeni("mavi", mavi::calis);
pub static PARLAKLIK: Isci = Isci::yeni("parlaklik", parlaklik::calis);
pub static EKRAN: Isci = Isci::yeni("ekran", ekran::calis);
pub static GUC: Isci = Isci::yeni("guc", guc::calis);

/// İsteği ilgili işçiye verir.
pub fn dagit(i: Istek) {
    use Istek::*;
    let l: &[&'static Isci] = match &i {
        Acildi | Kapandi => &[&SES, &AG, &RADYO, &MAVI, &PARLAKLIK, &EKRAN, &GUC],
        Ses(_) | Sessiz(_) | Cikis(_) | SesSayfasi(_) | UygSes(..) | UygSessiz(..) => &[&SES],
        Parlaklik(_) => &[&PARLAKLIK],
        DisParlaklik(..) | EkranlariYokla(_) => &[&EKRAN],
        Wifi(_) | Bluetooth(_) | Ucak(_) => &[&RADYO],
        AglariTara | AglariBirak | AgaBaglan(..) | AgiKes | AgiUnut(_) => &[&AG],
        CihazlariIzle(_) | CihazBagla(..) => &[&MAVI],
        Gece(_) | GucModu(_) => &[&GUC],
        Medya(k) => return medya::komut(*k),
        MedyaGit(sn) => return medya::git(*sn),
        Ac(s) => return ac(s.clone()),
    };
    for x in l { x.gonder(Mesaj::Istek(i.clone())) }
}
fn ac(s: String) {
    if s.starts_with("ms-") {
        // Windows'un ayar sayfası "son komut" sayılmaz
        return is(move || { use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}; unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(s), None, None, SW_SHOWNORMAL); } })
    }
    // ekran görüntüsünde panel kalmasın: önce çizgiye insin
    let bekle = if s == "wbd:ekran" { 220 } else { 0 };
    sonra(bekle, move || if s == "wbd:tekrar" { calistir::tekrarla() } else { calistir::ac(&s, |_| {}) });
}
/// Bardaki simgeler için gerekenleri başlatır; kalanlar panel kurulurken (`isin`) uyanır.
pub fn baslat() {
    tazele(vec![&SES, &AG, &RADYO]);
    medya::izle(|m| super::durum::degistir(|d| d.medya = m));
    sistem_dinle(|o| match o {
        SistemOlay::Uyandi | SistemOlay::Ekran => {
            ekran::sus(if o == SistemOlay::Uyandi { 8 } else { 5 });
            let (ms, l): (u32, Vec<&'static Isci>) = if o == SistemOlay::Uyandi { (1_000, vec![&SES, &AG, &RADYO, &PARLAKLIK, &GUC]) } else { (5_000, vec![&PARLAKLIK, &EKRAN]) };
            sonra(ms, move || for x in l { if x.basladi.load(Acquire) { x.gonder(Mesaj::Olay(YENIDEN)) } });
        }
        SistemOlay::Guc => if GUC.basladi.load(Acquire) { GUC.gonder(Mesaj::Olay(TAZELE)) },
        SistemOlay::Gorunurluk => if dongu::ekran_acik() && !dongu::oturum_kilitli() { AG.gonder(Mesaj::Olay(TAZELE)) },
        _ => {}
    });
}
/// Boşta, panel daha açılmadan: ilk açılış da son bilinen değerlerle olsun.
pub fn isin() { if !sinamada() { tazele(vec![&MAVI, &PARLAKLIK, &EKRAN, &GUC]) } }
/// Birkaç işçiyi tek arka plan işiyle uyandırır: açılışta arayüz yedi iş parçacığının kurulmasını beklemesin.
fn tazele(l: Vec<&'static Isci>) { for x in &l { x.koy(Mesaj::Olay(TAZELE)) } is(move || for x in l { if !x.basladi.swap(true, AcqRel) { x.kur() } }) }
/// Bütün işçilerin anladığı bildirimler: değerleri yeniden oku; nesneleri baştan kur (uyku sonrası).
pub const TAZELE: u64 = 1;
pub const YENIDEN: u64 = 2;

#[cfg(test)]
mod sinama {
    use super::*;
    static DENEME: Isci = Isci::yeni("deneme", |_| {});
    pub static KURAN: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);
    /// İş parçacığını çağıran (arayüz) kurmaz; ileti yine de yerine ulaşır.
    #[test] fn is_parcacigi_cagiranda_kurulmaz() {
        static GORDU: AtomicBool = AtomicBool::new(false);
        static D2: Isci = Isci::yeni("deneme2", |k| loop { if k.al(None) == Some(Mesaj::Olay(7)) { GORDU.store(true, Release) } });
        D2.gonder(Mesaj::Olay(7));
        let b = Instant::now(); while !GORDU.load(Acquire) && b.elapsed() < Duration::from_secs(120) { std::thread::sleep(Duration::from_millis(2)) }
        assert!(GORDU.load(Acquire), "işçi başlamadı");
        assert_ne!(*kilit(&KURAN), Some(std::thread::current().id()));
    }
    #[test] fn son_deger_kazanir() {
        let i = |x| Mesaj::Istek(x);
        for m in [i(Istek::Ses(0.1)), i(Istek::Sessiz(true)), i(Istek::Ses(0.2)), i(Istek::UygSes("a".into(), 0.3)), i(Istek::UygSes("b".into(), 0.4)), i(Istek::UygSes("a".into(), 0.5)), Mesaj::Olay(9), Mesaj::Olay(9), i(Istek::Ses(0.3))] { DENEME.koy(m) }
        assert_eq!(DENEME.bekle(0, |m| (*m == Mesaj::Olay(9)).then_some(1)), Some(1));
        let l: Vec<Mesaj> = std::iter::from_fn(|| DENEME.al(Some(0))).collect();
        assert_eq!(l, [i(Istek::Sessiz(true)), i(Istek::UygSes("b".into(), 0.4)), i(Istek::UygSes("a".into(), 0.5)), i(Istek::Ses(0.3))]);
        let b = Instant::now(); assert!(DENEME.al(Some(40)).is_none() && b.elapsed() >= Duration::from_millis(38) && DENEME.bekle(1, |_| Some(())).is_none());
    }
}
