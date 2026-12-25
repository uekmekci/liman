//! Yan paneldeki yerler: hızlı erişim klasörleri, sürücüler, ağ, sık kullanılanlar. Yavaş sürücü öbürlerini bekletmez.
use super::{gezgin::Gezgin, tara::{Satir, isci_hazirla}, yol};
use crate::cekirdek::*;

use windows::{Win32::{Storage::FileSystem::*, System::{Com::CoTaskMemFree, WindowsProgramming::*}, UI::Shell::*}, core::*};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Surucu { /** `C:\` */ pub yol: String, pub etiket: String, pub bos: u64, pub toplam: u64, pub ag: bool, /** bilgisi geldi */ pub hazir: bool }
impl Surucu {
    pub fn ad(&self) -> String { format!("{} ({})", if self.etiket.is_empty() { if self.ag { "Ağ sürücüsü" } else { "Yerel Disk" } } else { &self.etiket }, &self.yol[..2]) }
    /// Dolu bölüm (0-1).
    pub fn dolu(&self) -> Option<f32> { (self.toplam > 0).then(|| 1.0 - (self.bos as f64 / self.toplam as f64).min(1.0) as f32) }
}
#[derive(Default)]
pub struct Yerler { pub hizli: Vec<(String, String, Simge)>, pub suruculer: Vec<Surucu>, /** (ad, yol, ayrıntı) */ pub ag: Vec<(String, String, String)>, pub sik: Vec<String>, /** klasörü şu an yok: gösterilmez, dosyada kalır */ pub sik_yok: Vec<String>, pub(super) bilet: u64 }

pub fn bilinen(k: &GUID) -> Option<String> { unsafe { let p = SHGetKnownFolderPath(k, KF_FLAG_DONT_VERIFY, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s } }
/// Kullanıcının ev klasörü (kayıtlı sekme yokken açılır).
/// Kabuğa sorulmaz: ilk kareden önce, arayüzde çağrılır.
pub fn ev() -> String { std::env::var("USERPROFILE").ok().filter(|y| y.len() > 2).unwrap_or_else(|| yol::PC.into()) }
pub fn indirilenler_esz() -> String { bilinen(&FOLDERID_Downloads).unwrap_or_else(ev) }
fn var_esz(y: &str) -> bool { unsafe { GetFileAttributesW(&yol::genis(y)) != INVALID_FILE_ATTRIBUTES } }
/// Sürücüye sorar: yalnız arka planda. Arayüz `Gezgin::ag_mi` kullanır.
pub fn ag_surucusu(y: &str) -> bool { y.starts_with(r"\\") || yol::surucu(y).is_some_and(|k| unsafe { GetDriveTypeW(&HSTRING::from(k)) } == DRIVE_REMOTE) }
/// BitLocker ile kilitli sürücü (FVE_E_LOCKED_VOLUME): listede kalır, kilidi sağ tıktaki Windows komutuyla açılır.
pub const KILITLI: u32 = 0x8031_0000;
fn surucu_esz(y: &str) -> Option<Surucu> {
    isci_hazirla();
    unsafe {
        let (k, mut ad, mut bos, mut top) = (HSTRING::from(y), [0u16; 261], 0u64, 0u64);
        let ag = GetDriveTypeW(&k) == DRIVE_REMOTE;
        let _ = GetVolumeInformationW(&k, Some(&mut ad), None, None, None, None);
        if let Err(e) = GetDiskFreeSpaceExW(&k, Some(&mut bos), Some(&mut top), None) { return (e.code().0 as u32 == KILITLI).then(|| Surucu { yol: y.into(), etiket: "Kilitli sürücü".into(), ..Default::default() }) }
        Some(Surucu { yol: y.into(), etiket: String::from_utf16_lossy(&ad[..ad.iter().position(|x| *x == 0).unwrap_or(0)]), bos, toplam: top, ag, hazir: true })
    }
}

impl Gezgin {
    /// Yan paneli arka planda tazeler. Harfler hemen gelir, her sürücünün bilgisi kendi işinden.
    pub fn yerleri_yenile(&mut self, p: &Pencere) {
        if sinamada() { return self.pc_yenile(p) } // sınama kullanıcının sürücülerine bakmaz
        self.yerler.bilet += 1;
        let (b, posta, sik) = (self.yerler.bilet, p.posta::<Gezgin>(), self.yerler.sik.clone());
        is(move || {
            use simge::*;
            let hizli: Vec<_> = [("Masaüstü", &FOLDERID_Desktop, MASAUSTU), ("İndirilenler", &FOLDERID_Downloads, INDIR), ("Belgeler", &FOLDERID_Documents, BELGE), ("Resimler", &FOLDERID_Pictures, RESIM), ("Müzik", &FOLDERID_Music, MUZIK), ("Videolar", &FOLDERID_Videos, FILM)].into_iter().filter_map(|(a, k, s)| Some((a.to_string(), bilinen(k).filter(|y| ag_surucusu(y) || var_esz(y))?, s))).collect();
            // ağdaki ya da takılı olmayan yerin varlığı sorulmaz: bekletebilir
            let yok: Vec<String> = sik.into_iter().filter(|y| !yol::sanal(y) && !ag_surucusu(y) && !var_esz(y)).collect();
            let m = unsafe { GetLogicalDrives() };
            let l: Vec<(String, u32)> = (0..26).filter(|i| m >> i & 1 == 1).map(|i| { let y = format!("{}:\\", (b'A' + i) as char); let t = unsafe { GetDriveTypeW(&HSTRING::from(&y)) }; (y, t) }).collect();
            posta.gonder(move |g, p| {
                if g.yerler.bilet != b { return }
                (g.yerler.hizli, g.yerler.sik_yok) = (hizli, yok);
                let eski = std::mem::take(&mut g.yerler.suruculer);
                g.yerler.suruculer = l.iter().filter_map(|(y, t)| eski.iter().find(|s| s.yol == *y).cloned().or_else(|| matches!(*t, DRIVE_FIXED | DRIVE_REMOTE).then(|| Surucu { yol: y.clone(), ag: *t == DRIVE_REMOTE, ..Default::default() }))).collect();
                g.pc_yenile(p);
                for (y, _) in l { is_yolda(std::path::Path::new(&y.clone()), move || {
                    let s = surucu_esz(&y);
                    posta.gonder(move |g, p| {
                        if g.yerler.bilet != b { return }
                        let l = &mut g.yerler.suruculer;
                        match (l.iter().position(|x| x.yol == y), s) {
                            (Some(i), Some(s)) => l[i] = s,
                            (None, Some(s)) => { let i = l.partition_point(|x| x.yol < s.yol); l.insert(i, s) }
                            (Some(i), None) if !l[i].ag => { l.remove(i); }
                            _ => {}
                        }
                        g.pc_yenile(p);
                    });
                }) }
            });
        });
        super::isler::ag_yerleri(move |l| posta.gonder(move |g, _| if g.yerler.bilet == b { g.yerler.ag = l }));
    }
    /// "Bu bilgisayar" açıksa satırlarını sürücülerden kurar.
    pub fn pc_yenile(&mut self, p: &Pencere) {
        let l: Vec<u64> = self.yerler_acik().filter(|y| y.hazir && y.yol == yol::PC || y.yukleme.as_ref().is_some_and(|x| x.hedef == yol::PC)).map(|y| y.no).collect();
        for no in l { let s = self.pc_satirlari(); self.geldi_hepsi(no, s, p) }
    }
    pub fn pc_satirlari(&self) -> Vec<Satir> { self.yerler.suruculer.iter().map(|s| Satir { yol: Some(s.yol.clone()), ek: Some(if s.hazir { format!("{} boş", super::bicim::boyut(s.bos)) } else { String::new() }), ..Satir::yeni(s.ad(), true, s.toplam, 0, 0).anahtarla(&s.yol) }).collect() }
    /// Ağ sürücüsü ya da paylaşım mı: diske sormadan, yan panelin bildiği sürücülerden. Henüz tanınmayan harf için `bilinmeyen`.
    pub fn ag_mi(&self, y: &str, bilinmeyen: bool) -> bool { y.starts_with(r"\\") || yol::surucu(y).is_some_and(|k| self.yerler.suruculer.iter().find(|s| s.yol.eq_ignore_ascii_case(k)).map_or(bilinmeyen, |s| s.ag)) }
    pub fn sik_mi(&self, y: &str) -> bool { self.yerler.sik.iter().any(|s| s == y) }
    pub fn sik_degis(&mut self, y: String, ekle: bool, p: &Pencere) {
        if ekle == self.sik_mi(&y) { return }
        if ekle { self.yerler.sik.push(y) } else { self.yerler.sik.retain(|s| *s != y) }
        let m = super::durum::sik_yaz(&self.yerler.sik);
        crate::ayarlar::sirali_yaz("sik.txt", m);
        p.yenile();
    }
    pub fn boslugu_oku(&self, no: u64, y: &str, p: &Pencere) {
        let Some(k) = yol::surucu(y).map(str::to_string) else { return };
        let posta = p.posta::<Gezgin>();
        is_yolda(std::path::Path::new(&k.clone()), move || { let mut b = 0; if unsafe { GetDiskFreeSpaceExW(&HSTRING::from(&k), Some(&mut b), None, None) }.is_ok() { posta.gonder(move |g, _| if let Some(y) = g.bul(no) { y.bos_alan = Some(b) }) } });
    }
}
