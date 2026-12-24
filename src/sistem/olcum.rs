//! Pil, bellek, işlemci ve en çok tüketenler. Ucuz sistem çağrıları (başlık sayaçları); süreç listesi arka planda, tek çağrıyla.
use super::ortak::yazi;
use crate::cekirdek::{ayar, is_sonra, kilit, sonra};
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{Foundation::{FILETIME, STATUS_INFO_LENGTH_MISMATCH}, System::{Power::*, ProcessStatus::*, SystemInformation::*, Threading::*}},
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pil { pub yuzde: u8, pub fiste: bool }
fn guc() -> Option<SYSTEM_POWER_STATUS> { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut s).ok()? }; (s.BatteryLifePercent <= 100 && s.BatteryFlag & 128 == 0).then_some(s) }
/// Pil yoksa None.
pub fn pil() -> Option<Pil> { guc().map(|s| Pil { yuzde: s.BatteryLifePercent, fiste: s.ACLineStatus == 1 }) }
/// Pilin tahmini kalan süresi (dakika). Fişteyken ya da Windows daha bilmiyorsa None.
pub fn pil_kalan() -> Option<u32> { guc().and_then(|s| kalan_dk(s.ACLineStatus, s.BatteryLifeTime)) }
fn kalan_dk(fis: u8, sn: u32) -> Option<u32> { (fis != 1 && sn != u32::MAX && sn < 48 * 3600).then_some(sn / 60) }
/// "2 sa 5 dk", "3 sa", "40 dk".
pub fn sure_yazi(dk: u32) -> String { match (dk / 60, dk % 60) { (0, d) => format!("{d} dk"), (s, 0) => format!("{s} sa"), (s, d) => format!("{s} sa {d} dk") } }
/// (yüzde, kullanılan GB, toplam GB)
pub fn bellek() -> (u8, f32, f32) { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; unsafe { let _ = GlobalMemoryStatusEx(&mut m); } let g = |b: u64| b as f32 / (1u64 << 30) as f32; (m.dwMemoryLoad as u8, g(m.ullTotalPhys - m.ullAvailPhys), g(m.ullTotalPhys)) }
/// Son çağrıdan bu yana işlemci kullanımı (yüzde).
pub fn islemci() -> u8 {
    thread_local! { static SON: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) }; }
    let (mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { let _ = GetSystemTimes(Some(&mut b), Some(&mut k), Some(&mut u)); }
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let (bos, top) = (t(b), t(k) + t(u)); // çekirdek süresi boştakini içerir
    let (b0, t0) = SON.replace((bos, top));
    if top <= t0 { 0 } else { (100.0 - 100.0 * bos.saturating_sub(b0) as f64 / (top - t0) as f64).round().clamp(0.0, 100.0) as u8 }
}

// ---------- en çok tüketenler
#[derive(Clone, Debug, PartialEq)]
struct Surec { ad: String, pid: u64, dogum: i64, /** çekirdek + kullanıcı, 100 ns */ sure: u64, /** özel çalışma kümesi: Görev Yöneticisi'nin gösterdiği */ bellek: u64 }
/// Sürecin numarası yeniden kullanılır; kimliği numara + doğum anıdır.
type Ornek = (Instant, HashMap<(u64, i64), u64>);

/// SYSTEM_PROCESS_INFORMATION zinciri (64 bit yerleşimi; `windows` paketi süre alanlarını gizliyor).
fn surecler(b: &[u8]) -> Vec<Surec> {
    let mut l = Vec::new();
    let mut i = 0;
    let al = |i: usize, n: usize| b.get(i..i + n);
    let u64a = |i: usize| al(i, 8).map_or(0, |x| u64::from_le_bytes(x.try_into().unwrap()));
    let u32a = |i: usize| al(i, 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()));
    while al(i, 0x58).is_some() {
        let (ad_boy, ad_yer) = ((u32a(i + 0x38) & 0xFFFF) as usize, u64a(i + 0x40) as usize);
        // ad işaretçisi aynı tamponun içini gösterir
        let ad = ad_yer.checked_sub(b.as_ptr() as usize).and_then(|y| al(y, ad_boy)).map(|x| yazi(&x.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())).unwrap_or_default();
        let pid = u64a(i + 0x50);
        if pid != 0 { l.push(Surec { ad: ad.strip_suffix(".exe").or(ad.strip_suffix(".EXE")).unwrap_or(&ad).to_string(), pid, dogum: u64a(i + 0x20) as i64, sure: u64a(i + 0x28).saturating_add(u64a(i + 0x30)), bellek: u64a(i + 0x08) }) }
        match u32a(i) as usize { 0 => break, n => i += n }
    }
    l
}
fn oku_esz() -> Vec<Surec> {
    static BOY: Mutex<usize> = Mutex::new(256 * 1024);
    let mut boy = *kilit(&BOY);
    for _ in 0..6 {
        let mut b = vec![0u64; boy / 8]; // 8 bayt hizalı
        let mut n = 0u32;
        let d = unsafe { NtQuerySystemInformation(SystemProcessInformation, b.as_mut_ptr() as _, boy as u32, &mut n) };
        if d == STATUS_INFO_LENGTH_MISMATCH { boy = (n as usize).max(boy) + 64 * 1024; boy -= boy % 8; continue }
        if d.is_err() { break }
        *kilit(&BOY) = boy;
        return surecler(unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) });
    }
    Vec::new()
}
fn ornek(l: &[Surec]) -> Ornek { (Instant::now(), l.iter().map(|s| ((s.pid, s.dogum), s.sure)).collect()) }
/// Program adına göre toplar (bir tarayıcının bütün süreçleri tek satır), büyükten küçüğe ilk beş.
fn ilk_bes(l: impl Iterator<Item = (String, f64)>) -> Vec<(String, f64)> {
    let mut t: HashMap<String, (String, f64)> = HashMap::new();
    for (ad, d) in l { t.entry(ad.to_lowercase()).or_insert((ad, 0.0)).1 += d }
    let mut v: Vec<_> = t.into_values().filter(|x| x.1 > 0.0).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(5);
    v
}
/// Bütün işlemci gruplarındaki mantıksal işlemciler: `available_parallelism` yalnız kendi grubumuzu (en çok 64) sayar.
fn islemciler() -> usize { unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1) as usize }
fn islemci_payi(once: &Ornek, l: &[Surec], sn: f64, cekirdek: usize) -> Vec<(String, f64)> {
    let tam = sn * 1e7 * cekirdek as f64;
    if tam <= 0.0 { return Vec::new() }
    // iki bakış arasında başlayanın bütün süresi sayılır
    ilk_bes(l.iter().map(|s| (s.ad.clone(), s.sure.saturating_sub(once.1.get(&(s.pid, s.dogum)).copied().unwrap_or(0)) as f64 / tam * 100.0))).into_iter().map(|(a, y)| (a, y.min(100.0))).collect()
}
fn yuzde_yazi(y: f64) -> String { format!("%{y:.1}").replace('.', ",") }
fn bellek_yazi(b: f64) -> String { let m = b / 1048576.0; if m >= 1000.0 { format!("{:.1} GB", m / 1024.0).replace('.', ",") } else { format!("{m:.0} MB") } }
fn en_cok_esz(islemci: bool) -> Vec<(String, String)> {
    static SON: Mutex<Option<Ornek>> = Mutex::new(None);
    if !islemci { return ilk_bes(oku_esz().into_iter().filter(|s| s.ad != "Memory Compression").map(|s| (s.ad, s.bellek as f64))).into_iter().map(|(a, b)| (a, bellek_yazi(b))).collect() }
    // eski örnek uzun bir ortalama verirdi (araya uyku da girmiş olabilir): yarım saniyelik taze bir ölçüm yap
    let once = kilit(&SON).take().filter(|o| (Duration::from_millis(400)..Duration::from_secs(5)).contains(&o.0.elapsed())).unwrap_or_else(|| { let o = ornek(&oku_esz()); std::thread::sleep(Duration::from_millis(500)); o });
    let l = oku_esz();
    let yeni = ornek(&l);
    let p = islemci_payi(&once, &l, (yeni.0 - once.0).as_secs_f64(), std::thread::available_parallelism().map_or(1, |n| n.get()));
    *kilit(&SON) = Some(yeni);
    p.into_iter().map(|(a, y)| (a, yuzde_yazi(y))).filter(|x| x.1 != "%0,0").collect()
}
/// En çok tüketen beş program: (ad, "%12,3" / "1,2 GB"). `islemci`: işlemciye göre, değilse belleğe göre.
pub fn en_cok(islemci: bool, f: impl FnOnce(Vec<(String, String)>) + Send + 'static) { is_sonra(move || en_cok_esz(islemci), f) }

/// Kendi sürecimizin tüketimi: "ozel=… calisma=… tanitici=… gdi=… user=…" (MB).
pub fn kendimiz() -> String {
    let (mut b, mut t) = (PROCESS_MEMORY_COUNTERS_EX::default(), 0);
    unsafe {
        let s = GetCurrentProcess();
        let _ = GetProcessMemoryInfo(s, &mut b as *mut _ as _, size_of_val(&b) as u32);
        let _ = GetProcessHandleCount(s, &mut t);
        format!("ozel={} calisma={} tanitici={t} gdi={} user={}", b.PrivateUsage >> 20, b.WorkingSetSize >> 20, GetGuiResources(s, GR_GDIOBJECTS), GetGuiResources(s, GR_USEROBJECTS))
    }
}
/// `--bellek`: 30 saniyede bir bellek.txt'ye bir satır (sızıntı araması).
pub fn bellek_izle() { sonra(30_000, || { let s = kendimiz(); crate::cekirdek::is(move || ayar::kaydet_satir("bellek.txt", &s)); bellek_izle() }); }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn olcumler() { let (y, k, t) = bellek(); assert!((1..=100).contains(&y) && k > 0.0 && k < t); islemci(); std::thread::sleep(Duration::from_millis(60)); assert!(islemci() <= 100); let _ = pil(); assert!(kendimiz().starts_with("ozel=")); }
    #[test] fn pil_suresi() {
        assert_eq!((kalan_dk(1, 3600), kalan_dk(0, u32::MAX), kalan_dk(0, 7500)), (None, None, Some(125)));
        assert_eq!((sure_yazi(125), sure_yazi(180), sure_yazi(40)), ("2 sa 5 dk".into(), "3 sa".into(), "40 dk".into()));
    }
    fn s(ad: &str, pid: u64, dogum: i64, sure: u64, mb: u64) -> Surec { Surec { ad: ad.into(), pid, dogum, sure, bellek: mb << 20 } }
    #[test] fn toplama() {
        let l = [s("chrome", 1, 1, 0, 300), s("Code", 2, 1, 0, 500), s("Chrome", 3, 1, 0, 900), s("a", 4, 1, 0, 0), s("b", 5, 1, 0, 1), s("c", 6, 1, 0, 2), s("d", 7, 1, 0, 3), s("e", 8, 1, 0, 4)];
        let v = ilk_bes(l.iter().map(|s| (s.ad.clone(), s.bellek as f64)));
        assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["chrome", "Code", "e", "d", "c"]);
        assert_eq!((bellek_yazi(v[0].1), bellek_yazi(v[1].1), yuzde_yazi(12.34)), ("1,2 GB".into(), "500 MB".into(), "%12,3".into()));
    }
    #[test] fn islemci_paylari() {
        let once = ornek(&[s("a", 1, 1, 100, 0), s("b", 2, 1, 50, 0)]);
        // 2 çekirdek, 1 sn: a yarım çekirdek; 2 numarası başka sürece geçmiş, onun bütün süresi sayılır
        let v = islemci_payi(&once, &[s("a", 1, 1, 100 + 5_000_000, 0), s("yeni", 2, 9, 2_000_000, 0)], 1.0, 2);
        assert_eq!(v, [("a".to_string(), 25.0), ("yeni".into(), 10.0)]);
        assert!(islemci_payi(&once, &[], 0.0, 2).is_empty());
        // iki bakış arasında doğan ama süresi ölçüm aralığını aşan (araya uyku girdi, saat ince ayarı): yüzden fazlası yazılmaz
        assert_eq!(islemci_payi(&once, &[s("c", 3, 1, 90_000_000, 0), s("C", 4, 1, 90_000_000, 0)], 1.0, 2), [("c".to_string(), 100.0)]);
        assert!(islemciler() >= std::thread::available_parallelism().unwrap().get(), "64'ten çok işlemcide bütün gruplar sayılır");
    }
    #[test] fn bozuk_zincir() { assert!(surecler(&[]).is_empty()); let mut b = vec![0u8; 0x58]; b[0] = 0xFF; b[0x50] = 7; assert_eq!(surecler(&b).len(), 1, "taşan bağ izlenmez"); }
    #[test] fn gercek_liste() {
        let l = oku_esz();
        assert!(l.len() > 10 && l.iter().any(|s| s.pid == std::process::id() as u64 && s.bellek > 0 && !s.ad.is_empty()));
        let b = en_cok_esz(false); assert_eq!(b.len(), 5);
        let i = en_cok_esz(true); assert!(i.len() <= 5 && i.iter().all(|x| x.1.starts_with('%')));
    }
}
