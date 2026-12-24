//! Harici ekranların parlaklığı (DDC/CI). Bu yol ekran kartı sürücüsünden geçer: bazı ekranlarda saniyelerce, bazen sonsuza dek takılır.
//! Kurallar: kullanıcı Ekran sayfasını açmadan hiçbir ekrana sorulmaz; konuşma ayrı süreçtedir (`--ekran`), tek tek ve süreli yapılır;
//! ekran kapalıyken, kilitliyken, uykudan yeni dönmüşken dokunulmaz; takılan ekran bir daha ancak kullanıcı isterse denenir.
use super::{durum::*, isci::*};
use crate::cekirdek::{ayar, dongu};
use std::{
    collections::{HashMap, HashSet}, io::{BufRead, BufReader, Write}, os::windows::process::CommandExt, process::{Child, ChildStdin, Command, Stdio},
    sync::{Mutex, mpsc::{Receiver, channel}}, time::{Duration, Instant},
};
use windows::{Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*}, core::*};

/// Son konuşulan ekran: süreç o sırada bilgisayarla birlikte düştüyse bir dahaki sefere o ekrana kendiliğinden dokunulmaz.
/// Bu bilgisayara özeldir: exe'nin yanında değil yerel klasörde durur (yazılamayan klasörde nöbetçi hiç tutulmazdı).
const NOBETCI: &str = "ekran-deneme.txt";
const PARLAKLIK: u8 = 0x10;

// ---------- bağlı ekranlar (ekranla konuşmadan, Windows'un bildiği)
#[derive(Clone, Debug, PartialEq)]
struct Bagli { id: String, ad: String, gdi: String, /** aynı görüntüyü paylaşanlar içindeki sırası */ sira: usize, dahili: bool, hdr: bool }
fn genis(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }
fn bagli_ekranlar() -> Vec<Bagli> {
    unsafe {
        let (mut p, mut m) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m) != ERROR_SUCCESS { return vec![] }
        let (mut yol, mut kip) = (vec![DISPLAYCONFIG_PATH_INFO::default(); p as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, yol.as_mut_ptr(), &mut m, kip.as_mut_ptr(), None) != ERROR_SUCCESS { return vec![] }
        let mut c: Vec<Bagli> = vec![];
        for y in &yol[..p as usize] {
            let bas = |tur, boy: usize, h: LUID, id| DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: tur, size: boy as u32, adapterId: h, id };
            let (h, kim) = (y.targetInfo.adapterId, y.targetInfo.id);
            let mut a = DISPLAYCONFIG_TARGET_DEVICE_NAME { header: bas(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(), h, kim), ..Default::default() };
            let mut k = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header: bas(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(), y.sourceInfo.adapterId, y.sourceInfo.id), ..Default::default() };
            let mut r = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: bas(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(), h, kim), ..Default::default() };
            if DisplayConfigGetDeviceInfo(&mut a.header) != 0 || DisplayConfigGetDeviceInfo(&mut k.header) != 0 { continue }
            let hdr = DisplayConfigGetDeviceInfo(&mut r.header) == 0 && r.Anonymous.value & 2 != 0;
            let gdi = genis(&k.viewGdiDeviceName);
            let dahili = matches!(a.outputTechnology, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED);
            let ad = genis(&a.monitorFriendlyDeviceName).trim().to_string();
            c.push(Bagli { sira: c.iter().filter(|b| b.gdi == gdi).count(), id: genis(&a.monitorDevicePath), ad: if ad.is_empty() { "Harici ekran".into() } else { ad }, gdi, dahili, hdr });
        }
        c
    }
}

// ---------- yardımcı süreç: satır satır "oku<sekme>kimlik", "yaz<sekme>kimlik<sekme>0-1"; açılınca "hazir", sonra her satıra "tamam<sekme>değer" | "yok" | "hata"
/// Ana süreç ölürse (boru kapanırsa) kendini bitirir; o sırada bir ekranda takılı olsa bile.
pub fn calistir() -> ! {
    let (g, a) = channel::<String>();
    std::thread::spawn(move || { for s in std::io::stdin().lock().lines() { let Ok(s) = s else { break }; if g.send(s).is_err() { break } } dongu::bitir(0) });
    println!("hazir");
    let _ = std::io::stdout().flush();
    let mut en_cok: HashMap<String, u32> = HashMap::new();
    while let Ok(s) = a.recv() {
        let mut p = s.split('\t');
        let (ne, id, v) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().and_then(|v| v.parse::<f32>().ok()));
        let r = match (ne, v) { ("yaz", Some(v)) => ddc_yaz(id, v.clamp(0.0, 1.0), &mut en_cok), _ => ddc_oku(id).map(|(s, c)| { en_cok.insert(id.into(), c); s as f32 / c as f32 }) };
        println!("{}", match r { Ok(v) => format!("tamam\t{v:.4}"), Err(true) => "yok".into(), Err(false) => "hata".into() });
        let _ = std::io::stdout().flush();
    }
    dongu::bitir(0)
}
/// Ekranın fiziksel tutamacıyla iş yapar, bırakır.
fn ekranla<T>(id: &str, f: impl FnOnce(HANDLE) -> std::result::Result<T, bool>) -> std::result::Result<T, bool> {
    let b = bagli_ekranlar().into_iter().find(|b| b.id == id).ok_or(false)?;
    unsafe extern "system" fn gez(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(h) } true.into() }
    let mut l: Vec<HMONITOR> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(gez), LPARAM(&mut l as *mut _ as isize));
        let h = l.into_iter().find(|h| { let mut m = MONITORINFOEXW::default(); m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32; GetMonitorInfoW(*h, &mut m as *mut _ as _).as_bool() && genis(&m.szDevice) == b.gdi }).ok_or(false)?;
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n).map_err(|_| false)?;
        let mut p = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(h, &mut p).map_err(|_| false)?;
        let r = p.get(b.sira).ok_or(false).and_then(|m| f(m.hPhysicalMonitor));
        for m in &p { let _ = DestroyPhysicalMonitor(m.hPhysicalMonitor); }
        r
    }
}
/// Hat gürültüsünde üç kez dener. Hata: true = ekran bunu desteklemiyor.
fn uc_kez<T>(mut f: impl FnMut() -> Option<T>) -> std::result::Result<T, bool> {
    for i in 0..3 {
        if let Some(v) = f() { return Ok(v) }
        let e = unsafe { GetLastError() }.0;
        if matches!(e & 0xFFFF, 0x2580 | 0x2581 | 0x2584) && e >> 16 == 0xC026 { return Err(true) } // hat yok, ekran yok, komut yok
        if i < 2 { std::thread::sleep(Duration::from_millis(50)) }
    }
    Err(false)
}
fn vcp(h: HANDLE) -> std::result::Result<(u32, u32), bool> { uc_kez(|| { let (mut s, mut c) = (0, 0); (unsafe { GetVCPFeatureAndVCPFeatureReply(h, PARLAKLIK, None, &mut s, Some(&mut c)) } != 0).then_some((s, c)) }).and_then(|(s, c)| if c == 0 { Err(true) } else { Ok((s.min(c), c)) }) }
fn ddc_oku(id: &str) -> std::result::Result<(u32, u32), bool> { ekranla(id, vcp) }
fn ddc_yaz(id: &str, v: f32, en_cok: &mut HashMap<String, u32>) -> std::result::Result<f32, bool> {
    ekranla(id, |h| {
        let ilk = !en_cok.contains_key(&format!("{id}*"));
        let (eski, c) = match en_cok.get(id) { Some(c) if !ilk => (0, *c), _ => vcp(h)? };
        en_cok.insert(id.into(), c);
        let y = (v * c as f32).round() as u32;
        uc_kez(|| (unsafe { SetVCPFeature(h, PARLAKLIK, y) } != 0).then_some(()))?;
        if ilk && y.abs_diff(eski) * 20 > c {
            // bazı ekranlar "oldu" deyip değişmez: ilk yazmadan sonra bir kez bakılır
            std::thread::sleep(Duration::from_millis(120));
            if vcp(h)?.0 == eski { return Err(true) }
            en_cok.insert(format!("{id}*"), 1);
        }
        Ok(v)
    })
}

// ---------- ana süreçteki işçi
static SESSIZ: Mutex<Option<Instant>> = Mutex::new(None);
/// Uyanma ve ekran değişikliğinden sonra `sn` saniye hiçbir ekrana dokunulmaz.
pub fn sus(sn: u64) { let mut s = crate::cekirdek::kilit(&SESSIZ); let y = Instant::now() + Duration::from_secs(sn); if s.is_none_or(|e| e < y) { *s = Some(y) } }
struct Yardimci { cocuk: Child, yaz: Option<ChildStdin>, oku: Receiver<String> }
impl Yardimci {
    fn baslat() -> std::io::Result<Yardimci> {
        let mut cocuk = Command::new(std::env::current_exe()?).arg("--ekran").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn()?; // CREATE_NO_WINDOW
        let (g, oku) = channel();
        let c = cocuk.stdout.take().unwrap();
        std::thread::Builder::new().name("ekran-oku".into()).stack_size(1 << 18).spawn(move || { dongu::arka_oncelik(); for s in BufReader::new(c).lines().map_while(|s| s.ok()) { if g.send(s).is_err() { break } } })?;
        let mut y = Yardimci { yaz: cocuk.stdin.take(), cocuk, oku };
        // sürecin açılışı (yavaş disk, virüs taraması) ekranın yanıt süresinden sayılmaz: ekran haksız yere kara listeye girerdi
        if y.oku.recv_timeout(Duration::from_secs(30)).is_err() { y.bitir(); return Err(std::io::ErrorKind::TimedOut.into()) }
        Ok(y)
    }
    fn sor(&mut self, s: &str) -> Yanit {
        if self.yaz.as_mut().is_none_or(|y| writeln!(y, "{s}").and_then(|_| y.flush()).is_err()) { return Yanit::Sustu }
        match self.oku.recv_timeout(Duration::from_secs(8)) { Ok(r) => coz(&r), Err(_) => Yanit::Sustu }
    }
    /// Bitti mi? Takılan süreç öldürülemeyebilir; o bitmeden ikincisi başlatılmaz (aynı kilide takılırdı).
    fn bitir(&mut self) -> bool { self.yaz = None; if self.cocuk.try_wait().ok().flatten().is_some() { return true } let _ = self.cocuk.kill(); std::thread::sleep(Duration::from_millis(100)); self.cocuk.try_wait().ok().flatten().is_some() }
}
#[derive(Debug, PartialEq)]
enum Yanit { Tamam(f32), Yok, Hata, Sustu }
fn coz(s: &str) -> Yanit { match s.trim().split_once('\t') { Some(("tamam", v)) => v.parse().ok().filter(|v| (0.0..=1.0).contains(v)).map_or(Yanit::Hata, Yanit::Tamam), _ if s.trim() == "yok" => Yanit::Yok, _ => Yanit::Hata } }

struct Is { y: Option<Yardimci>, /** yanıt vermeyen, desteklemeyen, en az bir kez yanıt vermiş ekranlar */ kara: HashSet<String>, yok: HashSet<String>, iyi: HashSet<String> }
impl Is {
    /// Ekrana dokunmak şu an güvenli olana kadar bekler; olmayacaksa false.
    fn uygun(&self) -> bool {
        // kilit uykudan önce bırakılır (`while let` onu gövdenin sonuna dek tutar): `sus`u arayüz çağırıyor
        while let Some(k) = { let s = *crate::cekirdek::kilit(&SESSIZ); s.and_then(|s| s.checked_duration_since(Instant::now())) } { std::thread::sleep(k.min(Duration::from_millis(500))) }
        dongu::ekran_acik() && !dongu::oturum_kilitli()
    }
    fn sor(&mut self, s: &str, id: &str) -> Yanit {
        if !self.uygun() { return Yanit::Hata }
        if self.y.is_none() { match Yardimci::baslat() { Ok(y) => self.y = Some(y), Err(e) => { hata("ekran yardımcısı", &Error::from(e)); return Yanit::Hata } } }
        let ilk = !self.iyi.contains(id);
        if ilk { ayar::yerel_yaz(NOBETCI, id); }
        let r = self.y.as_mut().unwrap().sor(s);
        if r == Yanit::Sustu { self.kara.insert(id.into()); } // nöbetçi dosyası kalır: süreç yeniden başlarsa da bilinsin
        else if ilk { ayar::yerel_sil(NOBETCI) }
        match r { Yanit::Tamam(_) => { self.iyi.insert(id.into()); } Yanit::Yok => { self.yok.insert(id.into()); } _ => {} }
        if r == Yanit::Sustu && self.y.as_mut().unwrap().bitir() { self.y = None }
        r
    }
}
fn isle(id: &str, r: Yanit) {
    let id = id.to_string();
    yayinla(move |d| if let Some(e) = d.parlaklik.dis.iter_mut().find(|e| e.id == id) { match r { Yanit::Tamam(v) => (e.hal, e.deger) = (DisHal::Hazir, v), Yanit::Yok => e.hal = DisHal::Desteklemiyor, _ => e.hal = DisHal::Yanitsiz } });
}
pub fn calis(k: &'static Isci) {
    let mut i = Is { y: None, kara: ayar::yerel_oku(NOBETCI).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).into_iter().collect(), yok: HashSet::new(), iyi: HashSet::new() };
    let mut l: Vec<Bagli> = vec![];
    let mut son_yazma = Instant::now();
    loop {
        // iş bitince yardımcı kapanır: belleği ve sürücü tutamaçları kalmasın
        let Some(m) = k.al(i.y.is_some().then_some(20_000)) else { if i.y.as_mut().is_some_and(Yardimci::bitir) { i.y = None } continue };
        if i.y.as_mut().is_some_and(|y| y.yaz.is_none() && y.bitir()) { i.y = None } // takılmıştı, sonunda bitti
        let takili = i.y.as_ref().is_some_and(|y| y.yaz.is_none());
        match m {
            Mesaj::Istek(Istek::DisParlaklik(id, v)) => {
                if takili || i.kara.contains(&id) { isle(&id, Yanit::Sustu); continue }
                std::thread::sleep(Duration::from_millis(250).saturating_sub(son_yazma.elapsed())); // ekranın hattı yavaş: arada bekleyenin yalnız sonuncusu gider
                let v = k.bekle(0, |m| match m { Mesaj::Istek(Istek::DisParlaklik(i, v)) if *i == id => Some(*v), _ => None }).unwrap_or(v);
                match i.sor(&format!("yaz\t{id}\t{v:.4}"), &id) { Yanit::Tamam(_) => {} r => isle(&id, r) }
                son_yazma = Instant::now();
            }
            Mesaj::Istek(Istek::EkranlariYokla(yeniden)) => {
                if yeniden { i.kara.clear(); i.yok.clear() }
                for b in l.clone().iter().filter(|b| !b.dahili) {
                    if b.hdr || i.yok.contains(&b.id) { isle(&b.id, Yanit::Yok); continue } // HDR'de parlaklığı Windows yönetir
                    if takili || i.kara.contains(&b.id) { isle(&b.id, Yanit::Sustu); continue }
                    let r = i.sor(&format!("oku\t{}", b.id), &b.id);
                    isle(&b.id, r);
                }
            }
            Mesaj::Istek(Istek::Kapandi) => {}
            _ => {
                let y = bagli_ekranlar();
                if y == l && m != Mesaj::Olay(YENIDEN) { continue }
                l = y;
                let dis: Vec<(String, String)> = l.iter().filter(|b| !b.dahili).map(|b| (b.id.clone(), b.ad.clone())).collect();
                yayinla(move |d| { let eski = std::mem::take(&mut d.parlaklik.dis); d.parlaklik.dis = dis.into_iter().map(|(id, ad)| eski.iter().find(|e| e.id == id).cloned().unwrap_or(DisEkran { id, ad, ..Default::default() })).collect() });
            }
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn yanitlar() { assert_eq!([coz("tamam\t0.3500"), coz("tamam\t7"), coz("tamam\tx"), coz("yok\r"), coz("hata"), coz("")], [Yanit::Tamam(0.35), Yanit::Hata, Yanit::Hata, Yanit::Yok, Yanit::Hata, Yanit::Hata]); }
    #[test] fn susma_uzar() { sus(1); let a = *crate::cekirdek::kilit(&SESSIZ); sus(0); assert_eq!(a, *crate::cekirdek::kilit(&SESSIZ)); }
    /// İşçi susma süresini beklerken arayüz yeni bir ekran değişikliğini söyleyebilir: kilitte uyuyan işçi onu yarım saniye bekletirdi.
    #[test] fn susarken_arayuz_beklemez() {
        sus(2);
        let i = std::thread::spawn(|| { Is { y: None, kara: HashSet::new(), yok: HashSet::new(), iyi: HashSet::new() }.uygun(); });
        let mut en = Duration::ZERO;
        while !i.is_finished() { let b = Instant::now(); sus(0); en = en.max(b.elapsed()); std::thread::sleep(Duration::from_millis(5)) }
        assert!(en < Duration::from_millis(250), "arayüz {en:?} bekledi");
    }
    /// Yalnız Windows'un bildiği listeyi okur; ekranlarla konuşmaz.
    #[test] fn liste() { let l = bagli_ekranlar(); assert!(l.iter().all(|b| !b.id.is_empty())); eprintln!("ekran: {} (dahili {})", l.len(), l.iter().filter(|b| b.dahili).count()); }
}
