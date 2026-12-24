//! Windows görev çubuğunu gizleme ve HER DURUMDA geri getirme (çıkış, çökme, zorla kapatma, takılma, oturum sonu).
//!
//! Güvence üç katlıdır: (1) ilk değişiklikten ÖNCE diske yazılan kayıt kullanıcının asıl ayarını tutar; (2) ayrı süreçteki bekçi, ana süreç
//! düşünce ya da donunca çubuğu geri getirir; (3) `--geri` ve bir sonraki açılış kayıttan geri yükler. Kayıt ya da bekçi yoksa çubuk hiç gizlenmez.
//! Explorer'a yalnız bu dosyadaki iş parçacığı dokunur: Explorer donarsa bekleyen odur, arayüz değil.
use super::{kural::Dikd, ortak::*, tek};
use crate::cekirdek::{ayar, dongu, is, kilit, sinamada, sistem_dinle, ui, SistemOlay};
use std::{
    cell::Cell, collections::VecDeque, os::windows::{io::AsRawHandle, process::CommandExt}, process::{Child, Command}, time::{Duration, Instant},
    sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc},
};
use windows::{
    Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::Threading::*, UI::{Accessibility::HWINEVENTHOOK, Shell::*, WindowsAndMessaging::*}},
    core::*,
};

/// Kullanıcının asıl görev çubuğu durumu ve çubuğu kimin gizlediği.
#[derive(Clone, Debug, PartialEq, Default)]
struct Kayit { durum: u32, pid: u32, bas: u64, /** başka biri çubuğu geri getiriyor (ana süreç donunca bekçi, ya da `--geri`): gizleme */ takildi: bool }
impl Kayit {
    fn yaz(&self) -> String { format!("durum={}\npid={}\nbas={}\ntakildi={}\n", self.durum, self.pid, self.bas, self.takildi as u8) }
    /// Bozuk satır atlanır: okunamayan durum "kendiliğinden gizlenme kapalı" sayılır, yani çubuk görünür kalır.
    fn coz(m: &str) -> Kayit { let d = |a: &str| m.lines().find_map(|s| s.strip_prefix(a)?.strip_prefix('=')?.trim().parse::<u64>().ok()).unwrap_or(0); Kayit { durum: d("durum") as u32, pid: d("pid") as u32, bas: d("bas"), takildi: d("takildi") == 1 } }
}

/// Kayıt var ama okunamıyor (virüs koruması tutuyor): "yok" sayılmaz, üstüne de yazılmaz; birazdan yeniden bakılır.
const OKUNAMADI: Kayit = Kayit { durum: 0, pid: 0, bas: u64::MAX, takildi: true };
/// Sahibi okunamayan kayıt da bizimdir: bekçi "başkasının" deyip çekilirse kullanıcı görev çubuksuz kalır.
fn bizimki(k: &Kayit, pid: u32) -> bool { k.pid == pid || k.pid == 0 }

/// Explorer'a ve diske dokunan bütün çağrılar; sınamada sahtesi geçer.
trait Dunya {
    /// Explorer'ın süreç numarası; çalışmıyorsa 0.
    fn kabuk(&self) -> u32;
    fn kabuk_yasi(&self) -> u64;
    /// Bütün ekranlardaki Windows görev çubukları; ilki birincil ekranınki. Yalnız o gizlenir: barımız öbür ekranlarda yok, oralarda çubuk kendiliğinden gizlenen olarak kalır.
    fn cubuklar(&self) -> Vec<isize>;
    fn yanitli(&self) -> bool;
    fn gorunur(&self, h: isize) -> bool;
    /// Kullanıcı şu an çubuğu (ya da ondan açılan bir yüzeyi) kullanıyor.
    fn odakta(&self, h: isize) -> bool;
    /// Kendiliğinden gizlenen çubuk kenara kaymış: ekranda en çok ince bir çizgisi var.
    fn kaydi(&self, h: isize) -> bool;
    fn goster(&mut self, h: isize);
    fn gizle(&mut self, h: isize);
    fn durum(&self) -> u32;
    fn durum_kur(&mut self, d: u32);
    fn kayit(&self) -> Option<Kayit>;
    fn kayit_yaz(&mut self, k: &Kayit) -> bool;
    fn kayit_sil(&mut self);
    /// Kaplanmış pencereleri boşalan alana uzatır.
    fn ger(&mut self);
    fn uyu(&mut self, ms: u32);
}
/// Dönen: şimdi kuruldu mu. Zaten kuruluyken yinelemek Explorer'ı döngüye sokuyor.
fn otomatik_kur(d: &mut impl Dunya) -> bool { let x = d.durum(); let yeni = x & ABS_AUTOHIDE == 0; if yeni { d.durum_kur(x | ABS_AUTOHIDE) } yeni }
/// Kendiliğinden gizlenme kurulunca Explorer çubuğu bir kez daha gösterip kenara kaydırır (ölçülen: ~200 ms sonra). O bitmeden gizlenen çubuk
/// geri gelip parlıyordu: ilk gizleme çubuk kenara kayana kadar, kaymıyorsa (fare üstünde) en çok bu kadar (ms) bekler. Kaymış çubuk zaten
/// ekranın dışındadır: ondan sonraki bir gösterme göze görünmez, "gösterildi" kancası toplar.
const KAYMA: u64 = 500;
/// Kaydıktan sonra Explorer'ın son yer değiştirmesi için bırakılan pay (ms).
const SINDIR: u64 = 100;
/// Çubukları gösterir, asıl ayarı geri koyar. Kaç kez, hangi süreçten çağrılırsa çağrılsın zararsız. false: Explorer yok ya da direniyor (kayıt durur).
fn geri(d: &mut impl Dunya, hatira: Option<u32>, sil: bool) -> bool {
    let mut k = d.kayit();
    if k == Some(OKUNAMADI) && hatira.is_none() { for h in d.cubuklar() { d.goster(h) } return false } // asıl ayar bilinmiyor: yalnız göster, sonra yeniden dene
    let Some(mut asil) = k.as_ref().filter(|k| k.pid != 0).map(|k| k.durum).or(hatira).or(k.as_ref().map(|k| k.durum)) else { return true };
    for ms in [200, 400, 800] {
        if let Some(k) = k.as_ref().filter(|k| !k.takildi) { d.kayit_yaz(&Kayit { takildi: true, ..k.clone() }); } // çalışan koruyucu gösterileni geri gizlemesin
        let l = d.cubuklar();
        for h in &l { d.goster(*h) }
        if !l.is_empty() && d.durum() != asil { d.durum_kur(asil) }
        d.uyu(ms); // yolda kalmış bir gizleme isteği sonradan yetişebilir
        if let Some(y) = d.kayit().filter(|y| y.pid != 0) {
            // virüs koruması kaydı ancak şimdi bıraktı: sahibi de asıl ayar da yeni öğrenildi, başa dönülür
            if k == Some(OKUNAMADI) { asil = y.durum; k = Some(y); continue }
            if k.as_ref().is_none_or(|k| (k.pid, k.bas) != (y.pid, y.bas)) { return true } // o arada açılan yeni kopya kaydı üstlendi: çubuk da ayar da artık onun
        }
        let l = d.cubuklar();
        if !l.is_empty() && l.iter().all(|h| d.gorunur(*h)) { if sil { d.kayit_sil() } return true }
    }
    false
}
/// `--geri` / `--kaldir` kayıt bulamazsa: gizli çubuk bizden (ya da 2.x'ten) kalmıştır, kendiliğinden gizlenmesi de. Görünür çubuğun ayarı ise kullanıcınındır, dokunulmaz.
fn zorla_hatira(d: &impl Dunya) -> u32 { if d.cubuklar().first().is_some_and(|h| d.gorunur(*h)) { d.durum() } else { 0 } }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Evre { Bosta, /** Explorer'ın hazır olması bekleniyor */ Bekle, Gizli, /** geri getiriliyor; olana kadar denenir */ Geri }
/// Gizli tutma makinesi. Olay gelince ya da söylediği vakitte `adim` çağrılır; kendi kendine dönmez.
struct Cubuk {
    pid: u32, bas: u64, evre: Evre, iste: bool, hatira: Option<u32>,
    imza: (u32, Vec<isize>), imza_an: u64, bekle_bas: u64, haber: Option<u64>, degisim: Option<u64>,
    gosterme: VecDeque<u64>, dinlen: u64, dinlen_sure: u64, son: u64,
    onar: usize, onar_vakti: u64, geri_ara: u64,
    /// İlk gizleme Explorer'ın kaydırmasını bekliyor: çubuk daha ekranda.
    kayiyor: bool,
}
const DINLEN: u64 = 5000;
/// Gizledikten sonra otomatik gizlenmenin yerinde durduğuna bakılan anlar (ms): oturum açılışında Explorer ayarı kaybedebiliyor.
const ONAR: [u64; 5] = [500, 6000, 12_000, 30_000, 60_000];
impl Cubuk {
    fn yeni(pid: u32, bas: u64) -> Cubuk { Cubuk { pid, bas, evre: Evre::Bosta, iste: false, hatira: None, imza: Default::default(), imza_an: 0, bekle_bas: 0, haber: None, degisim: None, gosterme: VecDeque::new(), dinlen: 0, dinlen_sure: DINLEN, son: 0, onar: 0, onar_vakti: 0, geri_ara: 0, kayiyor: false } }
    fn gizli(&self) -> bool { self.evre == Evre::Gizli && !self.kayiyor }
    fn gizle(&mut self, z: u64) { self.iste = true; self.degisim = None; if self.evre != Evre::Gizli { self.bekle(z) } }
    fn goster(&mut self) { self.iste = false; if self.evre != Evre::Bosta { self.evre = Evre::Geri; self.geri_ara = 1000 } }
    fn bekle(&mut self, z: u64) { self.evre = Evre::Bekle; (self.bekle_bas, self.imza_an) = (z, z); self.imza = Default::default() }
    /// Explorer yeniden başlamış olabilir. Haber her pencereye ayrı gelir, başka araçlar da yollar: sessizliği bekle, sonra karşılaştır.
    fn haber(&mut self, z: u64) { self.haber = Some(z + 500) }
    /// Dönen: olay gelmezse ne zaman yeniden bakılsın.
    fn adim(&mut self, d: &mut impl Dunya, z: u64) -> Option<u64> {
        if self.haber.is_some_and(|h| z >= h) { self.haber = None; if self.iste && self.evre == Evre::Bosta { self.bekle(z) } }
        let v = match self.evre { Evre::Bosta => None, Evre::Bekle => self.hazirlan(d, z), Evre::Gizli => self.koru(d, z), Evre::Geri => self.birak(d, z) };
        [v, self.haber].into_iter().flatten().min()
    }
    fn birak(&mut self, d: &mut impl Dunya, z: u64) -> Option<u64> {
        if geri(d, self.hatira, true) { self.hatira = None; self.evre = Evre::Bosta; return self.iste.then(|| { self.bekle(z); z }) }
        self.geri_ara = (self.geri_ara * 2).min(30_000);
        Some(z + self.geri_ara)
    }
    fn hazirlan(&mut self, d: &mut impl Dunya, z: u64) -> Option<u64> {
        let imza = (d.kabuk(), d.cubuklar());
        let hazir = imza.0 != 0 && !imza.1.is_empty();
        if imza != self.imza { self.imza = imza; self.imza_an = z }
        if !hazir && z > self.bekle_bas + 60_000 { self.evre = Evre::Bosta; return None } // Explorer yok: çubuk zaten yok; dönerse haberi gelir
        // yeni açılan Explorer'a hemen dokunmak onu çökertiyor: 1 sn değişmeden dursun, 3 sn dinlensin
        let dinlen = if d.kabuk_yasi() < 15_000 { 4000 } else { 0 };
        if !hazir || z < self.imza_an + dinlen { return Some(z + 250) }
        if !d.yanitli() { return Some(z + 1000) }
        // var olan kayıt doğrudur: şimdiki durum, ölen kopyamızın kurduğu olabilir. Kayıtsız gizli çubuk da kullanıcının ayarı değildir.
        let ilk = self.imza.1[0];
        let k = d.kayit();
        if k == Some(OKUNAMADI) { if z < self.bekle_bas + 60_000 { return Some(z + 2000) } self.iste = false; self.evre = Evre::Bosta; return None }
        let asil = k.map_or_else(|| if d.gorunur(ilk) { d.durum() } else { 0 }, |k| k.durum);
        if !d.kayit_yaz(&Kayit { durum: asil, pid: self.pid, bas: self.bas, takildi: false }) { self.iste = false; self.evre = Evre::Bosta; return None }
        self.hatira = Some(asil);
        self.kayiyor = otomatik_kur(d);
        if self.kayiyor { self.dinlen = z + KAYMA } else if d.gorunur(ilk) { d.gizle(ilk) }
        self.evre = Evre::Gizli;
        (self.onar, self.onar_vakti, self.son) = (0, z + ONAR[0], z);
        Some(if self.kayiyor { z + 50 } else { self.onar_vakti })
    }
    fn koru(&mut self, d: &mut impl Dunya, z: u64) -> Option<u64> {
        let l = d.cubuklar();
        let k = d.kabuk();
        if k != self.imza.0 {
            // Explorer öldü ya da değişti. 30 sn içinde ikinci kez: onu biz de rahatsız ediyor olabiliriz, bırak
            if self.degisim.is_some_and(|t| z < t + 30_000) { self.goster(); return Some(z) }
            self.degisim = Some(z);
            self.bekle(z);
            return Some(z + 250);
        }
        self.imza.1 = l.clone();
        let mut sonraki = None;
        if let Some(h) = l.first().copied().filter(|h| d.gorunur(*h)) {
            match d.kayit() {
                Some(y) if y.takildi && bizimki(&y, self.pid) => return Some(z + 2000),
                Some(y) if bizimki(&y, self.pid) => if y.pid == 0 { d.kayit_yaz(&Kayit { durum: self.hatira.unwrap_or(0), pid: self.pid, bas: self.bas, takildi: false }); }, // içi bozulmuş
                _ => { self.iste = false; self.hatira = None; self.evre = Evre::Bosta; return None } // kullanıcı `--geri` ile geri aldı
            }
            if self.kayiyor && self.dinlen > z + SINDIR && d.kaydi(h) { self.dinlen = z + SINDIR }
            if z < self.dinlen { return Some(if self.kayiyor { self.dinlen.min(z + 50) } else { self.dinlen }) }
            // odaktaysa kullanıcı klavyeyle içindedir: ön pencere değişince yeniden bakılır
            if !d.odakta(h) {
                d.gizle(h);
                self.kayiyor = false;
                if z > self.son.max(self.dinlen) + 60_000 { self.dinlen_sure = DINLEN }
                self.son = z;
                self.gosterme.push_back(z);
                self.gosterme.retain(|t| *t + 2000 > z);
                // biri çubuğu ısrarla gösteriyor: kavga etme, giderek uzayan aralarla dinlen
                if self.gosterme.len() >= if self.dinlen_sure == DINLEN { 8 } else { 2 } { self.gosterme.clear(); self.dinlen = z + self.dinlen_sure; self.dinlen_sure = (self.dinlen_sure * 2).min(300_000); sonraki = Some(self.dinlen) }
                else { sonraki = Some(z + 250) } // eşzamansız istek tuttu mu
            }
        } else { self.kayiyor = false }
        if self.onar < ONAR.len() {
            if z >= self.onar_vakti { if otomatik_kur(d) { self.dinlen = self.dinlen.max(z + KAYMA) } if self.onar == 0 { d.ger() } self.onar += 1; if self.onar < ONAR.len() { self.onar_vakti = z + ONAR[self.onar] } }
            if self.onar < ONAR.len() { sonraki = Some(sonraki.map_or(self.onar_vakti, |s: u64| s.min(self.onar_vakti))) }
        }
        sonraki
    }
}

// ---------- bekçinin kararları
#[derive(Debug, PartialEq)]
enum NabizIs { Yok, Goster, Gizle, /** bir dakikadan uzun süredir donuk: bitir, yeniden başlat */ Bitir }
#[derive(Default)]
struct Nabiz { kayip: u8, gosterildi: bool, /** son yanıtına kadar geçen ömrü */ sag: Duration }
impl Nabiz {
    fn vur(&mut self, yanit: bool) -> NabizIs {
        if yanit { self.kayip = 0; return if std::mem::take(&mut self.gosterildi) { NabizIs::Gizle } else { NabizIs::Yok } }
        self.kayip = self.kayip.saturating_add(1);
        if self.kayip == 20 { return NabizIs::Bitir }
        if self.kayip >= 4 && !self.gosterildi { self.gosterildi = true; NabizIs::Goster } else { NabizIs::Yok }
    }
    /// Çöküş sayacı için ömür. Takılan süreç bir dakikadan sonra bitirilir: o bekleyiş "bir dakika yaşadı" sayılsaydı her açılışta takılan program sonsuza dek yeniden başlatılırdı.
    fn yasam(&self, gecen: Duration) -> Duration { if self.kayip >= 20 { self.sag } else { gecen } }
}
fn nabiz_isle(d: &mut impl Dunya, is: NabizIs, pid: u32) {
    let Some(k) = d.kayit().filter(|k| bizimki(k, pid)) else { return };
    match is {
        NabizIs::Yok | NabizIs::Bitir => {}
        NabizIs::Goster => { geri(d, None, false); }
        // kayıt "takıldı" derken koruyucu karışmaz: Explorer'ın kaydırması bitsin, sonra bir kez gizle
        NabizIs::Gizle => { if otomatik_kur(d) { d.uyu(KAYMA as u32) } d.kayit_yaz(&Kayit { takildi: false, ..k }); if let Some(h) = d.cubuklar().first().copied().filter(|h| d.gorunur(*h)) { d.gizle(h) } }
    }
}
/// Kendiliğinden mi düştü; 0, 1 ve -1 birinin bilerek kapattığını söyler. 101: Rust'ın kendi hatası (panik).
fn cokme(kod: u32) -> bool { kod == 101 || kod >= 0x8000_0000 && kod != u32::MAX }
/// Kaçıncı üst üste çöküş: kaç sn sonra yeniden başlatılsın. Bir dakika yaşayan kopya sayacı sıfırlar.
fn yeniden(n: u32, yasam: Duration) -> Option<(u32, u64)> { let n = if yasam > Duration::from_secs(60) { 0 } else { n }; [1, 5, 15].get(n as usize).map(|b| (n + 1, *b)) }
/// Art arda üçüncü çöküşten sonra çubuk görünür kalır: kullanıcı masasız kalmasın. Kopya bir dakika yaşadıysa isteğine uyulur.
fn gizlenebilir(n: u32, z: u64) -> bool { n < 3 || z > 60_000 }

// ---------- gerçek Windows
#[derive(Default)]
struct Win { explorer: Cell<(u32, bool)> }
fn w(h: isize) -> HWND { HWND(h as _) }
fn kayit_yolu() -> &'static str {
    // exe'nin yanı değil: çıkarılabilir diskte olabilir ya da iki kullanıcı paylaşabilir. Bu kayıt kullanıcıya ve bilgisayara aittir.
    static Y: OnceLock<String> = OnceLock::new();
    Y.get_or_init(|| {
        let k = match (std::env::var_os("WBD_KLASOR"), std::env::var_os("LOCALAPPDATA")) { (None, Some(y)) => std::path::PathBuf::from(y).join("Win Bar Desktop"), _ => ayar::klasor().clone() };
        let _ = std::fs::create_dir_all(&k);
        k.join("cubuk.txt").to_string_lossy().into_owned()
    })
}
fn sirayla(sinif: PCWSTR) -> impl Iterator<Item = HWND> { let mut o = None; std::iter::from_fn(move || { o = Some(unsafe { FindWindowExW(None, o, sinif, None) }.ok()?); o }).take(64) }
fn yanit(h: HWND, ms: u32) -> bool { unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, ms, None).0 != 0 } }
fn ileti(ne: u32, h: isize, l: isize) -> usize { let mut v = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: w(h), lParam: LPARAM(l), ..Default::default() }; unsafe { SHAppBarMessage(ne, &mut v) } }
impl Dunya for Win {
    fn kabuk(&self) -> u32 {
        let p = pencere_pid(unsafe { GetShellWindow() });
        if self.explorer.get().0 != p { self.explorer.set((p, dosya_adi(&exe(p)).eq_ignore_ascii_case("explorer.exe") || !ayar::deneme().is_empty())) } // deneme masaüstünde kabuk sahtedir
        if self.explorer.get().1 { p } else { 0 }
    }
    fn kabuk_yasi(&self) -> u64 { let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64).saturating_sub(baslangic(self.kabuk())) / 10_000 }
    fn cubuklar(&self) -> Vec<isize> { let p = self.kabuk(); if p == 0 { return Vec::new() } sirayla(w!("Shell_TrayWnd")).chain(sirayla(w!("Shell_SecondaryTrayWnd"))).filter(|h| pencere_pid(*h) == p).map(|h| h.0 as isize).collect() }
    fn yanitli(&self) -> bool { yanit(unsafe { GetShellWindow() }, 1000) && self.cubuklar().iter().all(|h| yanit(w(*h), 1000)) }
    fn gorunur(&self, h: isize) -> bool { unsafe { IsWindowVisible(w(h)).as_bool() } }
    fn odakta(&self, _: isize) -> bool { let o = unsafe { GetForegroundWindow() }; !o.is_invalid() && pencere_pid(o) == self.kabuk() && !matches!(sinif(o).as_str(), "CabinetWClass" | "ExploreWClass" | "Progman" | "WorkerW") }
    fn kaydi(&self, h: isize) -> bool {
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        unsafe { GetWindowRect(w(h), &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(w(h), MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && kaymis((r.left, r.top, r.right, r.bottom), (m.rcMonitor.left, m.rcMonitor.top, m.rcMonitor.right, m.rcMonitor.bottom)) }
    }
    fn goster(&mut self, h: isize) { unsafe { let _ = ShowWindow(w(h), SW_SHOWNA); } }
    fn gizle(&mut self, h: isize) { unsafe { let _ = ShowWindowAsync(w(h), SW_HIDE); } }
    fn durum(&self) -> u32 { ileti(ABM_GETSTATE, 0, 0) as u32 }
    fn durum_kur(&mut self, d: u32) { ileti(ABM_SETSTATE, self.cubuklar().first().copied().unwrap_or(0), d as isize); }
    fn kayit(&self) -> Option<Kayit> {
        for _ in 0..10 {
            match std::fs::read(kayit_yolu()) { Ok(b) => return Some(Kayit::coz(&String::from_utf8_lossy(&b))), Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None, Err(_) => std::thread::sleep(Duration::from_millis(50)) }
        }
        Some(OKUNAMADI)
    }
    fn kayit_yaz(&mut self, k: &Kayit) -> bool { ayar::yaz(kayit_yolu(), &k.yaz()) }
    fn kayit_sil(&mut self) { let _ = std::fs::remove_file(kayit_yolu()); }
    fn ger(&mut self) {
        extern "system" fn her(h: HWND, _: LPARAM) -> BOOL {
            unsafe {
                if !IsWindowVisible(h).as_bool() || !IsZoomed(h).as_bool() || IsHungAppWindow(h).as_bool() { return true.into() }
                let (mut r, mut g, mut m) = (RECT::default(), RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
                if GetWindowRect(h, &mut r).is_err() || DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut g as *mut _ as _, size_of::<RECT>() as u32).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return true.into() }
                let d = |r: RECT| (r.left, r.top, r.right, r.bottom);
                if let Some((x, y, en, boy)) = gerilen(d(r), d(g), d(m.rcWork)) { let _ = SetWindowPos(h, None, x, y, en, boy, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
            }
            true.into()
        }
        unsafe { let _ = EnumWindows(Some(her), LPARAM(0)); }
    }
    fn uyu(&mut self, ms: u32) { std::thread::sleep(Duration::from_millis(ms as u64)) }
}
/// Çubuğun (`r`) ekranda (`m`) kalan parçası, kalınlığının dörtte birinden ince mi.
fn kaymis(r: Dikd, m: Dikd) -> bool { let (en, boy) = (r.2.min(m.2) - r.0.max(m.0), r.3.min(m.3) - r.1.max(m.1)); en.min(boy) * 4 <= (r.2 - r.0).min(r.3 - r.1) }
/// Kaplanmış pencerenin görünen çerçevesi (`g`) çalışma alanına yetişmiyorsa yeni yeri (x, y, en, boy); görünmeyen kenar payı korunur.
fn gerilen(r: Dikd, g: Dikd, a: Dikd) -> Option<(i32, i32, i32, i32)> {
    if g.0 <= a.0 + 2 && g.1 <= a.1 + 2 && g.2 >= a.2 - 2 && g.3 >= a.3 - 2 { return None }
    let (x, y) = (a.0 + r.0 - g.0, a.1 + r.1 - g.1);
    Some((x, y, a.2 + r.2 - g.2 - x, a.3 + r.3 - g.3 - y))
}

// ---------- koruyucu iş parçacığı
#[derive(Clone, Copy, PartialEq)]
enum Emir { Gizle, Goster, Kullan, Bekci, Haber, Bak }
static EMIRLER: Mutex<Vec<Emir>> = Mutex::new(Vec::new());
static GIZLI: AtomicBool = AtomicBool::new(false);
static BITTI: AtomicBool = AtomicBool::new(false);
/// Gizleme sırada (Explorer'ın hazır olması bekleniyor): önceki kopyanın kaydını koruyucu devralacak, artık diye silinmesin.
static SIRADA: AtomicBool = AtomicBool::new(false);
/// Kayıt silinmişse bile doğru geri yükleme için asıl durum; `u32::MAX`: gizlemedik.
static HATIRA: AtomicU32 = AtomicU32::new(u32::MAX);
type Dinleyen = Arc<dyn Fn(bool) + Send + Sync>;
static DINLEYEN: Mutex<Option<Dinleyen>> = Mutex::new(None);
thread_local! { static OLAY: Cell<bool> = const { Cell::new(false) }; }

fn emret(e: Emir) {
    static ZIL: OnceLock<isize> = OnceLock::new();
    if sinamada() || BITTI.load(SeqCst) { return }
    let mut ilk = false;
    let z = *ZIL.get_or_init(|| { ilk = true; unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as isize) });
    kilit(&EMIRLER).push(e);
    if ilk {
        // iş parçacığı açmak yüklü bilgisayarda 100 ms'yi bulabiliyor: arayüzde değil, işçide
        is(move || { let _ = std::thread::Builder::new().name("cubuk".into()).stack_size(1 << 18).spawn(move || { dongu::arka_oncelik(); koru_dongu(HANDLE(z as _)) }); });
        sistem_dinle(|o| match o { SistemOlay::GorevCubugu => emret(Emir::Haber), SistemOlay::Ekran | SistemOlay::Uyandi | SistemOlay::Gorunurluk => emret(Emir::Bak), _ => {} });
    }
    unsafe { let _ = SetEvent(HANDLE(z as _)); }
}
/// Gizler (Explorer hazır olunca, bekçi ayaktaysa). Arayüz iş parçacığında çağrılır.
pub fn gizle() { emret(Emir::Gizle) }
/// Gizleme daha sıradaysa onu da iptal eder.
pub fn goster() { emret(Emir::Goster) }
/// Gizliyken Windows görev çubuğunu kullanılsın diye çağırır (bildirim simgeleri): kullanıcı başka yere geçince yeniden gizlenir.
pub fn kullan() { emret(Emir::Kullan) }
/// Şu an gerçekten gizli mi (istenmiş olsa da Explorer hazır değilse false).
pub fn gizli() -> bool { GIZLI.load(SeqCst) }
/// `gizli()` değiştikçe (ve gizleme isteği reddedilince false ile) arayüz iş parçacığında: Explorer art arda çöküp vazgeçildiğinde ya da kullanıcı `--geri` dediğinde de haber verir.
pub fn izle(f: impl Fn(bool) + Send + Sync + 'static) { *kilit(&DINLEYEN) = Some(Arc::new(f)) }
/// Bekçi, gizlemese de çalışır: kabuk çökerse yeniden başlatır.
pub fn bekciyi_baslat() { emret(Emir::Bekci) }
/// Önceki kopya zorla kapatılıp çubuk gizli kaldıysa geri getirir. Bu kopya gizlemişse bir şey yapmaz.
pub fn artigi_temizle_esz() { if !sinamada() && !gizli() && !SIRADA.load(SeqCst) && HATIRA.load(SeqCst) == u32::MAX { let mut d = Win::default(); if d.kayit().is_some_and(|k| k.pid == 0 || baslangic(k.pid) != k.bas) { geri(&mut d, None, true); } } }

fn bildir(g: bool, reddedildi: bool) { if GIZLI.swap(g, SeqCst) != g || reddedildi { if let Some(f) = kilit(&DINLEYEN).clone() { ui(move || f(g)) } } }
fn deneme_no() -> u32 { let a: Vec<_> = std::env::args_os().collect(); a.iter().position(|x| x == "--yeniden").and_then(|i| a.get(i + 1)?.to_str()?.parse().ok()).unwrap_or(0) }
unsafe extern "system" fn olay(_: HWINEVENTHOOK, ne: u32, h: HWND, nesne: i32, cocuk: i32, _: u32, _: u32) { if nesne == OBJID_WINDOW.0 && cocuk == 0 && (ne == EVENT_SYSTEM_FOREGROUND || matches!(sinif(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")) { OLAY.set(true) } }
fn surec_baslat(k: &[String]) -> std::io::Result<Child> {
    let exe = std::env::current_exe()?;
    let dene = |bayrak| Command::new(&exe).args(k).creation_flags(bayrak).spawn();
    // başlatanın iş nesnesinden ayrıl: ana süreçle birlikte öldürülmesin
    dene(DETACHED_PROCESS.0 | CREATE_BREAKAWAY_FROM_JOB.0).or_else(|_| dene(DETACHED_PROCESS.0))
}
fn koru_dongu(zil: HANDLE) {
    let (bas, pid) = (Instant::now(), std::process::id());
    let (mut c, mut d) = (Cubuk::yeni(pid, baslangic(pid)), Win::default());
    let mut bekci: Option<Child> = None;
    let (mut kalan_bekci, mut vakit, mut kancalar) = (4, None::<u64>, (0, Vec::new()));
    loop {
        let z = bas.elapsed().as_millis() as u64;
        let tutamaclar: Vec<HANDLE> = std::iter::once(zil).chain(bekci.as_ref().map(|b| HANDLE(b.as_raw_handle()))).collect();
        let r = unsafe { MsgWaitForMultipleObjectsEx(Some(&tutamaclar), vakit.map_or(INFINITE, |v| v.saturating_sub(z).min(86_400_000) as u32), QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        if BITTI.load(SeqCst) { return }
        let z = bas.elapsed().as_millis() as u64;
        let mut ayakta = |b: &mut Option<Child>| {
            if b.is_none() && kalan_bekci > 0 {
                kalan_bekci -= 1;
                *b = surec_baslat(&["--bekci".into(), pid.to_string(), "--yeniden".into(), deneme_no().to_string()]).map_err(|e| ayar::kaydet_satir("hata.txt", &format!("bekçi başlatılamadı: {e}"))).ok();
            }
            b.is_some()
        };
        if r.0 == WAIT_OBJECT_0.0 + 1 && bekci.is_some() {
            // bekçi öldürülmüş: yenisini başlat; olmuyorsa çubuk bekçisiz gizli kalmasın
            bekci = None;
            if !ayakta(&mut bekci) { c.goster(); vakit = Some(z) }
        }
        let mut red = false;
        for e in std::mem::take(&mut *kilit(&EMIRLER)) {
            vakit = Some(z);
            match e {
                Emir::Bekci => { ayakta(&mut bekci); }
                Emir::Gizle => if gizlenebilir(deneme_no(), z) && ayakta(&mut bekci) { c.gizle(z) } else { red = true; ayar::kaydet_satir("hata.txt", "görev çubuğu güvenlik için gizlenmedi") },
                Emir::Goster => c.goster(),
                Emir::Kullan => if let Some(h) = d.cubuklar().first().copied().filter(|_| c.evre == Evre::Gizli) { d.goster(h); c.dinlen = z + 1500; unsafe { let _ = SetForegroundWindow(w(h)); } }
                Emir::Haber => c.haber(z),
                Emir::Bak => {}
            }
        }
        if OLAY.take() { vakit = Some(z) }
        if vakit.is_some_and(|v| v <= z) {
            let once = c.evre;
            vakit = c.adim(&mut d, z);
            if once == Evre::Bekle && c.evre == Evre::Bosta && !c.iste { red = true; ayar::kaydet_satir("hata.txt", "görev çubuğu kaydı yazılamadı; çubuk gizlenmedi") }
        }
        HATIRA.store(c.hatira.unwrap_or(u32::MAX), SeqCst);
        SIRADA.store(c.evre == Evre::Bekle, SeqCst);
        bildir(c.gizli(), red);
        let hedef = if c.evre == Evre::Gizli { c.imza.0 } else { 0 };
        if kancalar.0 != hedef {
            let e = if hedef == 0 { None } else { Kanca::kur(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, hedef, 0, olay) };
            let o = if hedef == 0 { None } else { Kanca::kur(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, 0, olay) };
            kancalar = (hedef, [e, o].into_iter().flatten().collect());
            vakit = vakit.or(Some(z)); // kanca kurulurken gösterilmiş olabilir
        }
    }
}

/// Oturum açılışında Explorer'ın hazır olmasını bekler (en çok 60 sn); hazırsa hemen döner. Pencere açmadan önce çağrılır.
pub fn kabuk_bekle_esz() -> bool {
    let (d, b) = (Win::default(), Instant::now());
    if d.kabuk() == 0 && !unsafe { GetShellWindow() }.is_invalid() { return false } // masaüstü başka bir kabuğun: beklenecek Explorer yok
    let mut imza = ((0, Vec::new()), Instant::now());
    while b.elapsed() < Duration::from_secs(60) {
        let i = (d.kabuk(), d.cubuklar());
        if i != imza.0 { imza = (i, Instant::now()) }
        if !imza.0.1.is_empty() && (d.kabuk_yasi() > 15_000 || imza.1.elapsed() > Duration::from_secs(1)) && d.yanitli() { return true }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}
/// 2.x kopyası zorla kapatıldı: gizlediği çubuğu gösterir, kendiliğinden gizlenmeyi kapatır.
pub fn eskiden_kalani_goster_esz() { if !sinamada() { geri(&mut Win::default(), Some(0), true); } }
/// Eşzamanlı geri yükleme: `--geri`, çöküş ve çıkış yolu. Explorer donmuşsa en çok 3 sn bekletir (`--geri` 15 sn); kalanını bekçi tamamlar. false: çubuk daha gelmedi, kaydı duruyor.
pub fn geri_yukle_esz() -> bool {
    if sinamada() { return true }
    BITTI.store(true, SeqCst);
    let zorla = std::env::args_os().any(|a| a == "--geri" || a == "--kaldir");
    let hatira = Some(HATIRA.swap(u32::MAX, SeqCst)).filter(|h| *h != u32::MAX);
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new().name("geri".into()).spawn(move || {
        let (mut d, b) = (Win::default(), Instant::now());
        // kayıt varsa ama okunamıyorsa asıl ayar tahmin edilmez: yalnız gösterilir, kayıt açılınca yeniden denenir
        loop {
            let h = hatira.or_else(|| (zorla && d.kayit().is_none()).then(|| zorla_hatira(&d)));
            if geri(&mut d, h, true) { break }
            if b.elapsed() > Duration::from_secs(12) { return }
            d.uyu(500);
        }
        let _ = tx.send(());
    });
    let oldu = rx.recv_timeout(Duration::from_secs(if zorla { 15 } else { 3 })).is_ok();
    GIZLI.store(false, SeqCst);
    oldu || Win::default().kayit().is_none()
}
/// Yanıt gelmeyen yoklamalar arası (ms). Takılı pencerede yoklama beklemeden döner: 4 kayıp ≈ 15 sn (çubuk gösterilir), 20 kayıp ≈ 1 dk (yeniden başlatılır).
const KAYIP_ARA: u32 = 3000;
fn kapaniyor() -> bool { unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 } }
/// `--bekci <pid>`: ana süreci izler; düşerse ya da donarsa görev çubuğunu geri getirir, çöktüyse programı yeniden başlatır.
pub fn bekci(pid: u32) -> ! {
    const ARA: Duration = Duration::from_secs(5);
    let (dogum, mut d, mut nabiz) = (Instant::now(), Win::default(), Nabiz::default());
    let s = surec(pid, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION);
    let (mut kod, mut dondu) = (0, false);
    if let Some(s) = &s {
        let mut son = Instant::now();
        while unsafe { WaitForSingleObject(s.0, if nabiz.kayip > 0 { KAYIP_ARA } else { ARA.as_millis() as u32 }) } != WAIT_OBJECT_0 {
            let uyudu = son.elapsed() > ARA * 3;
            son = Instant::now();
            if uyudu { nabiz.kayip = 0; continue }
            let y = sirayla(w!("WinBarDesktop.Dongu")).find(|h| pencere_pid(*h) == pid).is_none_or(|h| !unsafe { IsHungAppWindow(h) }.as_bool() || yanit(h, 3000)); // boştaki süreci uyandırmadan sorar
            if y { nabiz.sag = dogum.elapsed() }
            let i = nabiz.vur(y);
            if i == NabizIs::Bitir { dondu = tek::bitir_esz(pid); if dondu { ayar::kaydet_satir("hata.txt", "program bir dakikadan uzun süre yanıt vermedi; kapatılıp yeniden başlatılıyor") } }
            nabiz_isle(&mut d, i, pid);
        }
        unsafe { let _ = GetExitCodeProcess(s.0, &mut kod); }
    }
    // oturum kapanıyorsa gösterecek çubuk yok; kayıt durur, sonraki açılış kullanır. Yeni bir kopya kaydı üstlendiyse ona karışma.
    let bizim = |d: &Win| !kapaniyor() && d.kayit().is_some_and(|k| bizimki(&k, pid));
    for _ in 0..300 { if !bizim(&d) || geri(&mut d, None, true) { break } std::thread::sleep(Duration::from_secs(2)); }
    if (dondu || cokme(kod)) && !kapaniyor() {
        if let Some((n, bekle)) = yeniden(deneme_no(), nabiz.yasam(dogum.elapsed())) {
            std::thread::sleep(Duration::from_secs(bekle));
            if !tek::var_mi("kabuk") && !kapaniyor() { let _ = surec_baslat(&["--yeniden".into(), n.to_string()]); }
        } else if !tek::var_mi("kabuk") {
            ayar::kaydet_satir("hata.txt", "program art arda dört kez düştü ya da takıldı; yeniden başlatılmadı, görev çubuğu görünür bırakıldı");
            ayar::kayit_bosalt();
            crate::kabuk::soyle(&format!("Win Bar Desktop art arda dört kez beklenmedik biçimde kapandı ve yeniden başlatılmadı. Windows görev çubuğu yerinde.\n\nYeniden denemek için programı aç. Yine olursa nedeni şu dosyada yazar:\n{}", ayar::yerel_yol("hata.txt").display()));
        }
    }
    dongu::bitir(0)
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Sahte Explorer. `inat`: gizlenen çubuğu hemen yeniden gösterir. Gizleme eşzamansızdır: bir sonraki `uyu` / `gec` ile işler.
    struct Sahte { kabuk: u32, yas: u64, l: Vec<(isize, bool)>, durum: u32, kayit: Option<Kayit>, yazilmaz: bool, yanitsiz: bool, odak: isize, inat: bool, yolda: Vec<isize>, koruyucu: Option<Box<Cubuk>>, gizleme: usize, kurma: usize, gerdi: usize, /** kendiliğinden gizlenme kurulunca Explorer'ın çubuğu yeniden göstereceği an */ kayma: Option<u64>, /** virüs koruması kaydı ilk `uyu`da bırakır */ tutulan: Option<Kayit>, /** çubuk kenara kaydı mı; `kaymaz`: fare üstünde, yerinde kalıyor */ kaydi: bool, kaymaz: bool, /** birincil çubuğun ilk gizlendiği an */ ilk_gizleme: u64, parlama: usize, gosterdi: bool }
    impl Sahte { fn yeni(durum: u32) -> Sahte { Sahte { kabuk: 50, yas: 1_000_000, l: vec![(1, true), (2, true)], durum, kayit: None, yazilmaz: false, yanitsiz: false, odak: 0, inat: false, yolda: vec![], koruyucu: None, gizleme: 0, kurma: 0, gerdi: 0, kayma: None, tutulan: None, kaydi: false, kaymaz: false, ilk_gizleme: 0, parlama: 0, gosterdi: false } }
        fn gec(&mut self) {
            if self.kayma.is_some_and(|k| self.yas >= k) { self.kayma = None; self.kaydi = !self.kaymaz; if self.l.first().is_some_and(|x| !x.1) { self.parlama += 1; self.gosterdi = true } self.l.iter_mut().for_each(|x| x.1 = true) }
            for h in std::mem::take(&mut self.yolda) { if let Some(x) = self.l.iter_mut().find(|x| x.0 == h) { x.1 = self.inat } }
        }
        /// Görünür: hepsi. Gizli: birincil ekranınki (öbürlerine dokunulmaz).
        fn hepsi(&self, g: bool) -> bool { !self.l.is_empty() && if g { self.l.iter().all(|x| x.1) } else { !self.l[0].1 && self.l[1..].iter().all(|x| x.1) } }
        fn explorer(&mut self, pid: u32) { self.kabuk = pid; self.yas = 0; self.l = if pid == 0 { vec![] } else { vec![(pid as isize * 10, true), (pid as isize * 10 + 1, true)] }; self.yolda.clear(); self.kayma = None; self.kaydi = false } }
    impl Dunya for Sahte {
        fn kabuk(&self) -> u32 { self.kabuk } fn kabuk_yasi(&self) -> u64 { self.yas }
        fn cubuklar(&self) -> Vec<isize> { self.l.iter().map(|x| x.0).collect() }
        fn yanitli(&self) -> bool { !self.yanitsiz }
        fn gorunur(&self, h: isize) -> bool { self.l.iter().any(|x| x.0 == h && x.1) }
        fn odakta(&self, h: isize) -> bool { self.odak == h }
        fn goster(&mut self, h: isize) { if let Some(x) = self.l.iter_mut().find(|x| x.0 == h) { x.1 = true } }
        fn kaydi(&self, _: isize) -> bool { self.kaydi }
        fn gizle(&mut self, h: isize) { assert!(self.kayit.is_some(), "kayıtsız gizleme"); if self.gizleme == 0 { self.ilk_gizleme = self.yas } self.gizleme += 1; self.yolda.push(h) }
        fn durum(&self) -> u32 { self.durum }
        fn durum_kur(&mut self, d: u32) { assert_ne!(d, self.durum, "aynı durum yeniden kurulmaz"); assert!(self.kayit.is_some() || d & 1 == 0, "kayıtsız değişiklik"); self.kurma += 1; self.kayma = (d & 1 == 1 && self.durum & 1 == 0).then_some(self.yas + 200); self.durum = d }
        fn kayit(&self) -> Option<Kayit> { self.kayit.clone() }
        fn kayit_yaz(&mut self, k: &Kayit) -> bool { if !self.yazilmaz { self.kayit = Some(Kayit::coz(&k.yaz())) } !self.yazilmaz }
        fn kayit_sil(&mut self) { self.kayit = None }
        fn ger(&mut self) { self.gerdi += 1 }
        fn uyu(&mut self, ms: u32) { if self.tutulan.is_some() { self.kayit = self.tutulan.take() } if let Some(mut c) = self.koruyucu.take() { c.adim(self, 500_000); self.koruyucu = Some(c) } self.gec(); self.yas += ms as u64 }
    }
    /// Makineyi `bas`tan `son`a kadar yalnız istediği vakitlerde (ve çubuk görünürse olayla) yürütür; adım sayısı döner.
    fn kos(c: &mut Cubuk, d: &mut Sahte, bas: u64, son: u64) -> usize {
        let (mut z, mut n) = (bas, 0);
        loop {
            n += 1; assert!(n < 100_000, "dönüp duruyor");
            let v = c.adim(d, z);
            let gorunen = d.hepsi(true); d.gec();
            let olay = c.evre == Evre::Gizli && (d.inat && gorunen && z >= c.dinlen || std::mem::take(&mut d.gosterdi)); // Explorer "gösterdim" haberi yollar
            let s = match (v, olay) { (_, true) => z + 20, (Some(v), _) => v.max(z + 1), (None, _) => return n };
            if s > son { return n }
            d.yas += s - z; z = s;
        }
    }
    fn gizlenmis(durum: u32) -> (Cubuk, Sahte) { let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte::yeni(durum)); c.gizle(0); kos(&mut c, &mut d, 0, 200_000); assert_eq!(c.evre, Evre::Gizli); assert!(d.hepsi(false)); (c, d) }

    #[test] fn gizle_ve_geri_ver() {
        for asil in [0, 1, 2, 3] {
            let (mut c, mut d) = gizlenmis(asil);
            assert_eq!((d.durum & 1, d.gerdi, d.kurma), (1, 1, (asil & 1 == 0) as usize));
            assert_eq!(d.kayit, Some(Kayit { durum: asil, pid: 7, bas: 70, takildi: false }));
            c.goster(); kos(&mut c, &mut d, 300_000, 400_000);
            assert!(d.hepsi(true)); assert_eq!((d.durum, d.kayit.clone(), c.evre, c.hatira), (asil, None, Evre::Bosta, None));
            assert!(geri(&mut d, None, true)); assert_eq!(d.durum, asil, "yinelemek zararsız");
        }
    }
    #[test] fn bir_kez_gizlenir() {
        // kendiliğinden gizlenmeyi kurmak Explorer'a çubuğu bir kez daha göstertir: o geçmeden gizlenen çubuk geri gelip parlıyordu
        let (_, d) = gizlenmis(0); assert_eq!((d.gizleme, d.parlama), (1, 0));
        let (_, d) = gizlenmis(1); assert_eq!((d.gizleme, d.parlama), (1, 0), "ayar zaten kuruluysa beklenmez");
    }
    #[test] fn ilk_gizleme_gecikmez() {
        // çubuk kenara kayar kaymaz gizlenir; kaymıyorsa (fare üstünde) en çok KAYMA beklenir. O ana dek "gizli" denmez: bar görünen çubuğun üstüne binmesin
        let (_, d) = gizlenmis(0); assert!((200..=400).contains(&(d.ilk_gizleme - 1_000_000)), "{}", d.ilk_gizleme - 1_000_000);
        let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte { kaymaz: true, ..Sahte::yeni(0) }); c.gizle(0);
        c.adim(&mut d, 0); c.adim(&mut d, 250); assert!(c.evre == Evre::Gizli && !c.gizli() && d.gizleme == 0);
        kos(&mut c, &mut d, 300, 200_000); assert!(c.gizli() && d.hepsi(false)); assert_eq!(d.gizleme, 1); assert!(d.ilk_gizleme - 1_000_000 <= KAYMA + 300);
    }
    #[test] fn beklerken_vazgecilince() {
        // gizleme daha sıradayken (Explorer hazırlanıyor) kullanıcı "göster" dedi: sonradan gizlenmez
        let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte { yas: 0, ..Sahte::yeni(2) }); c.gizle(0); kos(&mut c, &mut d, 0, 1000); assert_eq!(c.evre, Evre::Bekle);
        c.goster(); kos(&mut c, &mut d, 1000, 100_000); assert_eq!((d.gizleme, d.kurma, d.durum, c.evre), (0, 0, 2, Evre::Bosta));
    }
    #[test] fn okunamayan_kayit() {
        // kaydı virüs koruması tutuyor ya da içi bozulmuş: bekçi bizimdir sayar ve çubuğu geri getirir; koruyucu gizlemeyi bırakmaz, kaydı onarır
        assert!(bizimki(&Kayit::default(), 7) && bizimki(&Kayit { pid: 7, ..Default::default() }, 7) && !bizimki(&Kayit { pid: 8, ..Default::default() }, 7));
        let (mut c, mut d) = gizlenmis(2); d.kayit = Some(Kayit::default()); d.goster(1); kos(&mut c, &mut d, 300_000, 310_000);
        assert!(d.hepsi(false) && c.evre == Evre::Gizli); assert_eq!(d.kayit, Some(Kayit { durum: 2, pid: 7, bas: 70, takildi: false }));
        d.kayit = Some(OKUNAMADI); c.goster(); kos(&mut c, &mut d, 320_000, 330_000); assert!(d.hepsi(true)); assert_eq!(d.durum, 2, "asıl ayar bellektendir");
    }
    #[test] fn okunamayan_kayitla_gizlenmez() {
        // önceki kopyanın kaydı o an okunamıyor: üstüne yazılsaydı kullanıcının asıl ayarı kaybolurdu. Okununca sürer, hiç okunmazsa çubuk görünür kalır
        let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte { kayit: Some(OKUNAMADI), ..Sahte::yeni(1) }); c.gizle(0); kos(&mut c, &mut d, 0, 10_000);
        assert_eq!((c.evre, d.gizleme, d.kayit.clone()), (Evre::Bekle, 0, Some(OKUNAMADI)));
        d.kayit = Some(Kayit { durum: 2, pid: 5, bas: 50, takildi: false }); kos(&mut c, &mut d, 10_000, 20_000); assert!(d.hepsi(false)); assert_eq!(d.kayit.as_ref().unwrap().durum, 2);
        let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte { kayit: Some(OKUNAMADI), ..Sahte::yeni(1) }); c.gizle(0); kos(&mut c, &mut d, 0, 100_000);
        assert_eq!((c.evre, c.iste, d.gizleme, c.adim(&mut d, 100_000)), (Evre::Bosta, false, 0, None));
    }
    #[test] fn bosta_uyur() { let (mut c, mut d) = gizlenmis(0); assert_eq!(c.adim(&mut d, 500_000), None, "işi yokken vakit istemez"); }
    #[test] fn zorla_kapatilinca() {
        // ana süreç öldürüldü: bekçi geri getirir
        let (_, mut d) = gizlenmis(0); assert!(geri(&mut d, None, true)); assert!(d.hepsi(true) && d.durum == 0 && d.kayit.is_none());
        // bekçi de öldürüldü: yeni kopya kullanıcının asıl ayarını kayıttan bilir, çubuk parlamaz
        let (_, mut d) = gizlenmis(0); let once = d.gizleme;
        let mut c = Cubuk::yeni(8, 80); c.gizle(0); kos(&mut c, &mut d, 0, 200_000);
        assert_eq!((d.kayit.clone().unwrap(), d.gizleme), (Kayit { durum: 0, pid: 8, bas: 80, takildi: false }, once));
        c.goster(); kos(&mut c, &mut d, 0, 9000); assert!(d.hepsi(true) && d.durum == 0);
    }
    #[test] fn yeni_kopya_kaydi_silinmez() {
        // bekçi (ya da `--geri`) çubuğu geri getirirken kullanıcı programı yeniden açtı: kaydı artık yeni kopyanındır. Silinseydi yeni kopya kendini
        // "geri alındı" sanıp bırakır, kullanıcının asıl ayarı kaybolur, kendiliğinden gizlenme açık kalırdı
        let (_, mut d) = gizlenmis(0); let mut c = Cubuk::yeni(8, 80); c.gizle(400_000); d.koruyucu = Some(Box::new(c));
        assert!(geri(&mut d, None, true)); assert_eq!(d.kayit, Some(Kayit { durum: 0, pid: 8, bas: 80, takildi: false }));
        let mut c = *d.koruyucu.take().unwrap(); kos(&mut c, &mut d, 600_000, 700_000); assert!(d.hepsi(false) && c.evre == Evre::Gizli, "yeni kopya gizli tutar");
        c.goster(); kos(&mut c, &mut d, 700_001, 800_000); assert!(d.hepsi(true) && d.durum == 0 && d.kayit.is_none());
    }
    #[test] fn okunamayan_kayitla_ayar_degismez() {
        // zorla kapatılmış kopyanın kaydını virüs koruması tutuyor: kullanıcının kendi "otomatik gizle" ayarı kapatılmaz, kayıt durur, sonra yeniden denenir
        let (_, mut d) = gizlenmis(1); let k = d.kayit.replace(OKUNAMADI);
        assert!(!geri(&mut d, None, true)); assert!(d.hepsi(true), "çubuk yine de hemen görünür"); assert_eq!((d.durum, d.kayit.clone()), (1, Some(OKUNAMADI)));
        d.kayit = k; assert!(geri(&mut d, None, true)); assert_eq!((d.durum, d.kayit), (1, None));
    }
    #[test] fn gec_okunan_kayit() {
        // ilk bakışta tutulan kayıt az sonra okunur: bizimkidir, "yeni kopya üstlendi" sanılıp diskte bırakılmaz. Kalsaydı kullanıcı sonra ayarı değiştirince eskisi geri yazılırdı
        let (mut c, mut d) = gizlenmis(2); d.tutulan = d.kayit.replace(OKUNAMADI); c.goster(); kos(&mut c, &mut d, 300_000, 400_000);
        assert!(d.hepsi(true)); assert_eq!((c.evre, d.durum, d.kayit.clone()), (Evre::Bosta, 2, None));
        // `--geri`nin tahmini tutmadı: asıl ayar kayıttan öğrenilir, çalışan koruyucu da bırakır
        let (c, mut d) = gizlenmis(1); d.tutulan = d.kayit.replace(OKUNAMADI); d.koruyucu = Some(Box::new(c));
        assert!(geri(&mut d, Some(0), true)); assert!(d.hepsi(true)); assert_eq!((d.durum, d.kayit.clone()), (1, None));
    }
    #[test] fn eski_surumden_kalan() {
        // 2.x zorla kapatılmış: kayıt yok, çubuk gizli, otomatik gizlenme açık. Bu, kullanıcının ayarı sayılmaz
        let mut d = Sahte { l: vec![(1, false)], ..Sahte::yeni(1) };
        let mut c = Cubuk::yeni(7, 70); c.gizle(0); kos(&mut c, &mut d, 0, 200_000); c.goster(); kos(&mut c, &mut d, 0, 9000);
        assert!(d.hepsi(true) && d.durum == 0);
    }
    #[test] fn kayit_yazilamazsa_gizlenmez() { let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte { yazilmaz: true, ..Sahte::yeni(0) }); c.gizle(0); kos(&mut c, &mut d, 0, 90_000); assert!(d.hepsi(true) && d.durum == 0 && c.evre == Evre::Bosta && !c.iste); }
    #[test] fn bozuk_kayit() {
        assert_eq!(Kayit::coz("çöp\0\ndurum=x"), Kayit::default());
        let k = Kayit { durum: 3, pid: 9, bas: u64::MAX, takildi: true }; assert_eq!(Kayit::coz(&k.yaz()), k);
        let mut d = Sahte { l: vec![(1, false)], kayit: Some(Kayit::default()), ..Sahte::yeni(1) }; assert!(geri(&mut d, None, true)); assert!(d.hepsi(true) && d.durum == 0);
    }
    #[test] fn kavga_etmez() {
        let (mut c, mut d) = gizlenmis(0); (d.gizleme, d.kurma) = (0, 0);
        d.inat = true; d.l.iter_mut().for_each(|x| x.1 = true);
        kos(&mut c, &mut d, 1_000_000, 1_000_000 + 3_600_000);
        assert!(d.gizleme < 100, "bir saatte {} gizleme", d.gizleme); assert_eq!(d.kurma, 0, "ayar yeniden kurulmaz");
        d.inat = false; kos(&mut c, &mut d, 5_000_000, 5_400_000); assert!(d.hepsi(false), "inat bitince yeniden gizlenir");
    }
    #[test] fn arada_gosterilince() {
        let (mut c, mut d) = gizlenmis(0);
        d.goster(1); kos(&mut c, &mut d, 300_000, 310_000); assert!(d.hepsi(false));
        d.goster(1); d.odak = 1; kos(&mut c, &mut d, 320_000, 330_000); assert!(d.gorunur(1), "kullanıcı klavyeyle içindeyken durur");
        d.odak = 0; kos(&mut c, &mut d, 340_000, 350_000); assert!(d.hepsi(false));
    }
    #[test] fn explorer_yeniden() {
        let (mut c, mut d) = gizlenmis(0);
        // aynı Explorer'dan gelen haber hiçbir şey yapmaz
        let n = d.gizleme; c.haber(300_000); kos(&mut c, &mut d, 300_000, 310_000); assert_eq!((d.gizleme, c.evre), (n, Evre::Gizli));
        // çöktü, geri geldi: 4 sn dokunulmaz, sonra yine gizlenir; asıl ayar unutulmaz
        d.explorer(0); c.haber(400_000); kos(&mut c, &mut d, 400_000, 402_000); assert_eq!(c.evre, Evre::Bekle);
        d.explorer(60); let n = d.gizleme; c.haber(402_000); kos(&mut c, &mut d, 402_000, 405_000); assert_eq!(d.gizleme, n); assert!(d.hepsi(true));
        kos(&mut c, &mut d, 405_000, 500_000); assert!(d.hepsi(false)); assert_eq!(d.kayit.as_ref().unwrap().durum, 0);
        // bir dakika sonra yine: sorun değil. Hemen ardından bir daha: bırak
        d.explorer(61); c.haber(600_000); kos(&mut c, &mut d, 600_000, 610_000); assert!(d.hepsi(false));
        d.explorer(62); c.haber(611_000); kos(&mut c, &mut d, 611_000, 700_000);
        assert!(d.hepsi(true) && d.durum == 0 && d.kayit.is_none() && c.evre == Evre::Bosta && !c.iste);
        // kullanıcı yeniden isterse gizlenir
        c.gizle(800_000); kos(&mut c, &mut d, 800_000, 900_000); assert!(d.hepsi(false));
    }
    #[test] fn explorer_hic_gelmezse() {
        let (mut c, mut d) = (Cubuk::yeni(7, 70), Sahte::yeni(0)); d.explorer(0);
        c.gizle(0); assert!(kos(&mut c, &mut d, 0, 10_000_000) < 300); assert_eq!((c.evre, d.kayit.clone()), (Evre::Bosta, None));
        d.explorer(9); c.haber(20_000_000); kos(&mut c, &mut d, 20_000_000, 20_100_000); assert!(d.hepsi(false), "geç gelen Explorer'da istek sürer");
        // geri getirirken Explorer yoksa kayıt silinmez, gelince tamamlanır
        d.explorer(0); c.goster(); kos(&mut c, &mut d, 30_000_000, 30_010_000); assert!(d.kayit.is_some()); assert_eq!(c.evre, Evre::Geri);
        d.explorer(10); kos(&mut c, &mut d, 30_020_000, 30_100_000); assert!(d.hepsi(true) && d.durum == 0 && d.kayit.is_none());
    }
    #[test] fn disaridan_geri() {
        // çalışırken başka süreçten `--geri`: koruyucu arada "gösterildi" haberini alır ama çekişmez
        let (c, mut d) = gizlenmis(0); let n = d.gizleme; d.koruyucu = Some(Box::new(c)); assert!(geri(&mut d, Some(0), true)); assert_eq!(d.gizleme, n);
        let mut c = *d.koruyucu.take().unwrap();
        kos(&mut c, &mut d, 300_000, 400_000); assert!(d.hepsi(true) && c.evre == Evre::Bosta && !c.iste);
        let mut d = Sahte { l: vec![(1, false)], ..Sahte::yeni(3) }; assert!(geri(&mut d, None, true)); assert!(!d.l[0].1, "biz gizlemediysek başkasının çubuğuna karışma");
        assert!(geri(&mut d, Some(0), true)); assert!(d.l[0].1 && d.durum == 0, "`--geri` kayıtsız da gösterir");
    }
    #[test] fn zorla_geri_ayari_bozmaz() {
        // kayıt yok, çubuk görünür: kendiliğinden gizlenme kullanıcının kendi ayarıdır; `--geri` / `--kaldir` onu kapatmaz
        let mut d = Sahte::yeni(3); let h = zorla_hatira(&d); assert!(geri(&mut d, Some(h), true)); assert_eq!((d.durum, d.kurma), (3, 0));
        // kayıt yok, çubuk gizli: 2.x'ten ya da silinmiş kayıttan kalmıştır
        let mut d = Sahte { l: vec![(1, false)], ..Sahte::yeni(3) }; let h = zorla_hatira(&d); assert!(geri(&mut d, Some(h), true)); assert!(d.l[0].1 && d.durum == 0);
    }
    #[test] fn donma() {
        let mut n = Nabiz::default();
        assert_eq!([n.vur(false), n.vur(false), n.vur(true), n.vur(false), n.vur(false), n.vur(false)], [const { NabizIs::Yok }; 6]);
        assert_eq!(n.vur(false), NabizIs::Goster); assert_eq!(n.vur(false), NabizIs::Yok); assert_eq!(n.vur(true), NabizIs::Gizle); assert_eq!(n.vur(true), NabizIs::Yok);
        let (mut c, mut d) = gizlenmis(0);
        nabiz_isle(&mut d, NabizIs::Goster, 7); assert!(d.hepsi(true) && d.durum == 0 && d.kayit.as_ref().unwrap().takildi);
        kos(&mut c, &mut d, 300_000, 330_000); assert!(d.hepsi(true), "koruyucu bekçiyle çekişmez");
        nabiz_isle(&mut d, NabizIs::Gizle, 7); d.gec(); assert!(d.hepsi(false) && d.durum == 1 && !d.kayit.as_ref().unwrap().takildi);
        nabiz_isle(&mut d, NabizIs::Goster, 99); assert!(d.hepsi(false), "başkasının kaydı");
    }
    #[test] fn yeniden_baslatma() {
        let mut n = Nabiz::default(); let l: Vec<_> = (0..25).map(|_| n.vur(false)).collect(); assert_eq!((l.iter().position(|x| *x == NabizIs::Goster), l.iter().filter(|x| **x == NabizIs::Bitir).count(), &l[19]), (Some(3), 1, &NabizIs::Bitir));
        assert!(cokme(101) && cokme(0xC0000005) && cokme(0xC0000409) && cokme(0xCFFFFFFF) && !cokme(0) && !cokme(1) && !cokme(u32::MAX));
        // her açılışta takılan kopya: ömrü son yanıtına kadardır, dördüncüde vazgeçilir. Bir saat çalışıp takılan ise yeniden başlatılır
        n.sag = Duration::from_secs(5); assert_eq!(yeniden(3, n.yasam(Duration::from_secs(80))), None, "takılıp duran program sonsuza dek yeniden başlatılıyor");
        n.sag = Duration::from_secs(3600); assert_eq!(yeniden(3, n.yasam(Duration::from_secs(3700))), Some((1, 1)));
        assert_eq!(yeniden(3, Nabiz::default().yasam(Duration::from_secs(80))), Some((1, 1)), "takılmadan düşenin ömrü bütündür");
        assert!(gizlenebilir(2, 0) && !gizlenebilir(3, 5000) && gizlenebilir(3, 61_000), "dört dakika sağlam çalışan kopyada düğme işler");
        assert!(KAYIP_ARA as u64 * 20 >= 60_000, "takılan program bir dakika dolmadan öldürülmez");
        let s = Duration::from_secs;
        assert_eq!([yeniden(0, s(3)), yeniden(1, s(3)), yeniden(2, s(3)), yeniden(3, s(3)), yeniden(3, s(90))], [Some((1, 1)), Some((2, 5)), Some((3, 15)), None, Some((1, 1))]);
    }
    #[test] fn germe() {
        let a = (0, 0, 1920, 1080);
        assert_eq!(gerilen((-8, -8, 1928, 1048), (0, 0, 1920, 1040), a), Some((-8, -8, 1936, 1096)));
        assert_eq!(gerilen((-8, -8, 1928, 1088), (0, 0, 1920, 1080), a), None);
        // çubuk: yerinde, kayarken, kaymış (altta, solda, solundaki ekranın üstünde)
        assert!(!kaymis((0, 1032, 1920, 1080), a) && !kaymis((0, 1056, 1920, 1104), a) && kaymis((0, 1078, 1920, 1126), a) && kaymis((-60, 0, 2, 1080), a) && kaymis((-1920, -46, 0, 2), (-1920, 0, 0, 1080)));
    }
    /// Rastgele olaylar; herhangi bir anda ölürsek bekçi (ya da sonraki açılış) her zaman asıl hale döndürür.
    #[test] fn asla_cubuksuz_kalmaz() {
        let mut t = 12345u64;
        let mut rasgele = move |n: u64| { t = t.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (t >> 33) % n };
        for _ in 0..3000 {
            let asil = rasgele(4) as u32;
            let (mut c, mut d, mut z, mut pid) = (Cubuk::yeni(7, 70), Sahte::yeni(asil), 0u64, 100);
            for _ in 0..rasgele(12) {
                match rasgele(9) {
                    0 | 1 => c.gizle(z), 2 => c.goster(), 3 => { pid += 1; d.explorer(pid); c.haber(z) } 4 => { d.explorer(0); c.haber(z) } 5 => d.inat = !d.inat,
                    6 => { let i = if rasgele(2) == 0 { NabizIs::Goster } else { NabizIs::Gizle }; nabiz_isle(&mut d, i, 7) }
                    7 => { let s = d.kayit.clone(); c = Cubuk::yeni(7, 70); d.kayit = s; } // öldü, yeniden açıldı
                    _ => d.yanitsiz = !d.yanitsiz,
                }
                let s = z + rasgele(40_000); kos(&mut c, &mut d, z, s); z = s + 1;
            }
            if d.kabuk == 0 { pid += 1; d.explorer(pid) }
            d.inat = false;
            assert!(geri(&mut d, None, true));
            assert!(d.hepsi(true), "çubuk gizli kaldı"); assert_eq!(d.durum & 1, asil & 1); assert!(d.kayit.is_none());
        }
    }
    /// Yalnız okur: `cargo test --profile hizli gercek_cubuk -- --ignored --nocapture`
    #[test] #[ignore] fn gercek_cubuk() { let d = Win::default(); println!("Explorer var {} · çubuk {} · görünür {} · yanıt {} · durum {} · kayıt {}", d.kabuk() != 0, d.cubuklar().len(), d.cubuklar().iter().filter(|h| d.gorunur(**h)).count(), d.yanitli(), d.durum(), d.kayit().is_some()); }
}
