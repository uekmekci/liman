//! Radyo anahtarları: Wi-Fi, Bluetooth, uçak modu. Windows.Devices.Radios; değişince Windows haber verir.
use super::{durum::*, isci::*};
use std::time::Duration;
use windows::{Devices::Radios::*, Foundation::TypedEventHandler, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*}, core::*};

struct R { r: Radio, tur: RadioKind, abone: i64 }
impl Drop for R { fn drop(&mut self) { let _ = self.r.RemoveStateChanged(self.abone); } }

fn listele() -> Result<Vec<R>> {
    let l = sinirli!(Radio::GetRadiosAsync(), 15_000)?;
    let mut c = vec![];
    for r in &l {
        let Ok(tur) = r.Kind() else { continue };
        if tur != RadioKind::WiFi && tur != RadioKind::Bluetooth { continue }
        let abone = r.StateChanged(&TypedEventHandler::new(|_, _| { RADYO.koy(Mesaj::Olay(TAZELE)); Ok(()) }))?;
        c.push(R { r, tur, abone });
    }
    Ok(c)
}
/// Aynı türden birden çok radyo olabilir (dahili + USB): biri açıksa açıktır.
fn birlesik(l: impl Iterator<Item = RadioState>) -> Radyo { l.map(|s| match s { RadioState::On => Radyo::Acik, RadioState::Off | RadioState::Unknown => Radyo::Kapali, _ => Radyo::Engelli }).min_by_key(|r| match r { Radyo::Acik => 0, Radyo::Kapali => 1, _ => 2 }).unwrap_or(Radyo::Yok) }
fn hal(l: &[R], tur: RadioKind) -> Radyo { birlesik(l.iter().filter(|r| r.tur == tur).filter_map(|r| r.r.State().ok())) }
/// Windows'un kendi uçak modu.
fn sistem_ucak() -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Control\\RadioManagement\\SystemRadioState"), None, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) == ERROR_SUCCESS && v == 1 }
}
fn ayarla(l: &[R], tur: RadioKind, acik: bool) {
    let _ = sinirli!(Radio::RequestAccessAsync(), 3_000); // yalnız değiştirmek için gerekir; masaüstü programına sormadan verilir
    for r in l.iter().filter(|r| r.tur == tur) { if let Err(e) = sinirli!(r.r.SetStateAsync(if acik { RadioState::On } else { RadioState::Off }), 8_000) { hata("radyo", &e) } }
}
pub fn calis(k: &'static Isci) {
    let mut l: Vec<R> = vec![];
    // uçak modunu biz açtıysak: kapattığımız radyolar
    let mut kapatilan: Option<Vec<RadioKind>> = None;
    let (mut deneme, mut son) = (0, None);
    loop {
        let m = k.al((l.is_empty() && deneme > 0 && deneme < 4).then_some(10_000));
        // radyolar henüz okunamadan istek geldi: boş listeyle "radyo yok" denirdi
        if l.is_empty() && matches!(m, Some(Mesaj::Istek(Istek::Wifi(_) | Istek::Bluetooth(_) | Istek::Ucak(_)))) { l = listele().unwrap_or_default(); if l.is_empty() { deneme = 1; continue } }
        match m {
            Some(Mesaj::Istek(Istek::Wifi(b))) => { kapatilan = None; ayarla(&l, RadioKind::WiFi, b) }
            Some(Mesaj::Istek(Istek::Bluetooth(b))) => { kapatilan = None; ayarla(&l, RadioKind::Bluetooth, b) }
            Some(Mesaj::Istek(Istek::Ucak(true))) => { let a: Vec<RadioKind> = [RadioKind::WiFi, RadioKind::Bluetooth].into_iter().filter(|t| hal(&l, *t) == Radyo::Acik).collect(); for t in &a { ayarla(&l, *t, false) } kapatilan = Some(a) }
            Some(Mesaj::Istek(Istek::Ucak(false))) => for t in kapatilan.take().filter(|a| !a.is_empty()).unwrap_or(vec![RadioKind::WiFi, RadioKind::Bluetooth]) { ayarla(&l, t, true) },
            Some(Mesaj::Istek(Istek::Kapandi)) => continue,
            Some(Mesaj::Olay(TAZELE)) if !l.is_empty() => { std::thread::sleep(Duration::from_millis(80)); k.at(|m| *m == Mesaj::Olay(TAZELE)) }
            // açılış, panelin açılması, uyku sonrası: takılıp çıkarılan radyolar için baştan listele
            // okunamadıysa (yük altında süresi doldu) "radyo yok" denmez: son bilinen kalır, birazdan yeniden denenir
            _ => match listele() { Ok(y) => { l = y; deneme = 0 } Err(e) => { deneme += 1; if deneme == 1 { hata("radyolar", &e) } if l.is_empty() { continue } } },
        }
        let (w, b) = (hal(&l, RadioKind::WiFi), hal(&l, RadioKind::Bluetooth));
        if kapatilan.is_some() && (w == Radyo::Acik || b == Radyo::Acik) { kapatilan = None }
        let u = kapatilan.is_some() || sistem_ucak();
        yayinla(move |d| { d.ag.radyo = w; d.ag.ucak = u; if w != Radyo::Acik { d.ag.bagli = None; d.ag.liste.clear(); d.ag.araniyor = false } d.mavi.radyo = b });
        // açılan radyonun ağları ve aygıtları birazdan gelir; değişen yoksa onlar boşuna uyanmaz
        if son.replace((w, b)) == Some((w, b)) { continue }
        AG.koy(Mesaj::Olay(TAZELE)); MAVI.koy(Mesaj::Olay(TAZELE));
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn birlesme() {
        let b = |l: &[RadioState]| birlesik(l.iter().copied());
        assert_eq!([b(&[]), b(&[RadioState::Off, RadioState::On]), b(&[RadioState::Disabled, RadioState::Off]), b(&[RadioState::Disabled])], [Radyo::Yok, Radyo::Acik, Radyo::Kapali, Radyo::Engelli]);
    }
}
