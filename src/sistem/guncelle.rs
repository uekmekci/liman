//! Yeni sürüm: GitHub'daki son yayına bakar, exe'yi indirir, doğrular, yerinde değiştirir ve yeni sürümü açar.
//!
//! Kullanıcı hiçbir adımda programsız kalmaz: inen dosya özeti tutmadan ve bu bilgisayarda açılıp çizebildiği görülmeden eskisine dokunulmaz;
//! çalışan exe silinmez, adı değişir; yeni kabuk yerimizi almazsa eski exe geri konur ve biz çalışmayı sürdürürüz.
use super::{ag::{self, AgHata}, ortak::dosya_adi};
use crate::{cekirdek::*, masaustu::json::J};
use std::{cell::RefCell, io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::Win32::Security::Cryptography::*;

pub const DEPO: &str = env!("CARGO_PKG_REPOSITORY");
const EXE: &str = "WinBarDesktop.exe";
/// Bu süreç kabuk mu (yalnız o kendini güncelleyebilir).
pub static KABUKTA: AtomicBool = AtomicBool::new(false);
const GIZLI: u32 = 0x0800_0000; // CREATE_NO_WINDOW

#[derive(Clone, Debug, PartialEq)]
pub struct Surum { /** "3.1.0" */ pub ad: String, pub boyut: u64, /** `https://github.com` sonrası */ yol: String, /** SHA-256, küçük harf onaltılık */ ozet: String }
#[derive(Clone, Debug, PartialEq)]
pub enum Durum { Bilinmiyor, Bakiliyor, Guncel, Var(Surum), /** 0-1 */ Iniyor(Surum, f32), Kuruluyor(Surum), Olmadi(Option<Surum>, String) }

thread_local! { static D: RefCell<Durum> = const { RefCell::new(Durum::Bilinmiyor) }; }
pub fn durum() -> Durum { D.with_borrow(Clone::clone) }
pub fn koy(d: Durum) { D.set(d); hepsini_yenile() }

/// Bu kopyanın sürümü. Deneme kopyası `WBD_SURUM` ile eski sürüm gibi davranabilir: güncelleme yayımdan önce uçtan uca denenir.
pub fn bizim() -> String { if ayar::deneme().is_empty() { None } else { std::env::var("WBD_SURUM").ok() }.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()) }
/// "3.0.1" > "3.0.0"
pub fn yeni_mi(a: &str, b: &str) -> bool { let c = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(); c(a) > c(b) }
pub fn boyut_yazi(b: u64) -> String { format!("{:.1} MB", b as f64 / 1_048_576.0).replace('.', ",") }
/// Kendiliğinden bakılır mı: deneme kopyası ve zip'in içinden açılan kopya bakmaz.
pub fn kendiliginden() -> bool { !sinamada() && !ayar::gecici_kopya() && (ayar::deneme().is_empty() || std::env::var_os("WBD_SURUM").is_some()) }

/// GitHub'ın "latest" yanıtı. None: bizimki en yenisi.
fn coz(m: &str, bizim: &str) -> Result<Option<Surum>, String> {
    let anlamadi = || "GitHub beklenmeyen bir yanıt verdi. Biraz sonra yeniden dene.".to_string();
    let j = J::coz(m).ok_or_else(anlamadi)?;
    let ad = j.al("tag_name").yazi().ok_or_else(anlamadi)?.trim_start_matches('v').to_string();
    if ad.len() > 20 || ad.split('.').count() != 3 || !ad.split('.').all(|x| x.parse::<u16>().is_ok()) { return Err(anlamadi()) }
    if !yeni_mi(&ad, bizim) { return Ok(None) }
    let l = j.al("assets");
    let hazirlaniyor = || format!("{ad} sürümü yayımlanıyor. Biraz sonra yeniden dene.");
    let d = (0..l.boy()).map(|i| l.ogesi(i)).find(|d| d.al("name").yazi() == Some(EXE)).ok_or_else(hazirlaniyor)?;
    // adres ve özet yanıttan gelir: yalnız kendi depomuzun dosyası ve doğrulanabilen dosya indirilir
    let yol = d.al("browser_download_url").yazi().and_then(|y| y.strip_prefix(DEPO)).filter(|y| y.starts_with("/releases/download/") && !y.contains("..")).ok_or_else(anlamadi)?;
    let ozet = d.al("digest").yazi().and_then(|o| o.strip_prefix("sha256:")).filter(|o| o.len() == 64 && o.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(hazirlaniyor)?.to_lowercase();
    let boyut = d.al("size").sayi().filter(|b| (1.0..=(128 << 20) as f64).contains(b)).ok_or_else(anlamadi)? as u64;
    Ok(Some(Surum { yol: format!("{}{yol}", DEPO.trim_start_matches("https://github.com")), ad: ad.clone(), boyut, ozet }))
}
/// Deneme kopyasında `WBD_GUNCELLE` klasöründeki `surum.json` ve exe GitHub'ın yerine geçer.
fn yerel_kaynak() -> Option<PathBuf> { if ayar::deneme().is_empty() { None } else { std::env::var_os("WBD_GUNCELLE").map(PathBuf::from) } }
fn bak_esz() -> Result<Option<Surum>, (bool, String)> {
    let m = match yerel_kaynak() { Some(k) => std::fs::read(k.join("surum.json")).map_err(|_| AgHata::Baglanti), None => ag::al_esz("api.github.com", &format!("/repos{}/releases/latest", DEPO.trim_start_matches("https://github.com")), 1 << 20, Duration::from_secs(12), |_| {}) };
    let m = m.map_err(|h| if h == AgHata::Baglanti { (false, "İnternete ulaşılamadı.".to_string()) } else { (true, "GitHub şu an yanıt vermiyor. Biraz sonra yeniden dene.".into()) })?;
    coz(&String::from_utf8_lossy(&m), &bizim()).map_err(|h| (true, h))
}
/// Yeni sürüm var mı. `elle`: kullanıcı sordu, sonuç ne olursa olsun görünür; kendiliğinden bakışta yalnız yeni sürüm söylenir. `bitti`: GitHub'a ulaşıldı mı.
pub fn denetle(elle: bool, bitti: impl FnOnce(bool) + Send + 'static) {
    if matches!(durum(), Durum::Bakiliyor | Durum::Iniyor(..) | Durum::Kuruluyor(_)) { return bitti(true) }
    if elle { koy(Durum::Bakiliyor) }
    if sinamada() { return }
    is_sonra(|| std::panic::catch_unwind(bak_esz).unwrap_or_else(|_| Err((true, "Yanıt okunamadı.".into()))), move |s| {
        let mesgul = matches!(durum(), Durum::Iniyor(..) | Durum::Kuruluyor(_)); // arada indirme başladı
        let ulasti = !matches!(s, Err((false, _)));
        match s { _ if mesgul => {} Ok(Some(s)) => koy(Durum::Var(s)), Ok(None) => koy(Durum::Guncel), Err((_, h)) => if elle { koy(Durum::Olmadi(None, h)) } }
        bitti(ulasti)
    })
}

const HATIRLAT: &str = "guncelleme.txt";
fn sorulur(kayit: Option<&str>, ad: &str, simdi: i64) -> bool { kayit.and_then(|k| k.trim().split_once('|')).is_none_or(|(a, t)| a != ad || t.parse::<i64>().is_ok_and(|t| simdi >= t)) }
/// Bu sürüm için kart gösterilsin mi (kullanıcı "Sonra" dediyse bir süre gösterilmez).
pub fn sorulur_esz(s: &Surum) -> bool { sorulur(ayar::yerel_oku(HATIRLAT).as_deref(), &s.ad, crate::gok::unix()) }
pub fn ertele(s: &Surum, gun: i64) { let m = format!("{}|{}", s.ad, crate::gok::unix() + gun * 86_400); is(move || { ayar::yerel_yaz(HATIRLAT, &m); }) }

const YENI: &str = "guncellendi.txt";
/// Az önce bu sürüme mi güncellendik? Bir kez doğru döner.
pub fn guncellendi_esz() -> bool { let e = ayar::yerel_oku(YENI).is_some_and(|y| y.trim() == bizim()); ayar::yerel_sil(YENI); e }

/// İndirir ve kurar. Başarırsa yeni kabuk yerimizi alır ve bu süreç kapanır; olmazsa `olmadi` nedeniyle çağrılır.
pub fn kur(olmadi: impl FnOnce(String) + Send + 'static) {
    let s = match durum() { Durum::Var(s) | Durum::Olmadi(Some(s), _) => s, _ => return };
    // Ayarlar, bar kapalıyken Dosyalar'ın sürecinde açılır; yeni kabuk o süreci kapatmaz, devir olmaz
    if !sinamada() && !KABUKTA.load(Relaxed) { return koy(Durum::Olmadi(Some(s), "Güncelleme bar çalışırken kurulur. Win Bar Desktop'u açıp yeniden dene.".into())) }
    koy(Durum::Iniyor(s.clone(), 0.0));
    if sinamada() { return }
    dongu::parcacik("guncelle", move || {
        let s2 = s.clone();
        let h = std::panic::catch_unwind(move || kur_esz(&s2)).unwrap_or_else(|_| "Güncelleme beklenmedik bir hatayla durdu. Eski sürüm yerinde.".into());
        ayar::kaydet_satir("hata.txt", &format!("güncelleme {}: {h}", s.ad));
        ui(move || { koy(Durum::Olmadi(Some(s), h.clone())); olmadi(h) })
    })
}
/// Yalnız olmayınca döner (nedeni): olunca yeni kabuk bizi kapatır.
fn kur_esz(s: &Surum) -> String {
    if ayar::gecici_kopya() { return "Program geçici bir klasörden (zip'in içinden) çalışıyor. Önce kalıcı bir klasöre çıkarıp oradan aç.".into() }
    let Ok(exe) = std::env::current_exe() else { return "Programın yeri bulunamadı.".into() };
    let yeni = yan(&exe, "yeni.exe");
    // yazılamayacaksa boşuna indirilmesin
    if std::fs::write(&yeni, b"").is_err() { return "Programın klasörüne yazılamıyor. Yeni sürümü sayfasından indirip kendin değiştirebilirsin.".into() }
    let r = (|| {
        let mut son = 0;
        let veri = match yerel_kaynak() {
            Some(k) => std::fs::read(k.join(EXE)).map_err(|_| AgHata::Baglanti),
            None => ag::al_esz("github.com", &s.yol, s.boyut as usize, Duration::from_secs(900), |n| { let y = (n as u64 * 100 / s.boyut) as u32; if y > son { son = y; let s = s.clone(); ui(move || koy(Durum::Iniyor(s, y as f32 / 100.0))) } }),
        }.map_err(|h| if h == AgHata::Baglanti { "İndirme yarıda kaldı. İnternet bağlantını denetleyip yeniden dene." } else { "Yeni sürüm indirilemedi. Biraz sonra yeniden dene." }.to_string())?;
        if veri.len() as u64 != s.boyut || ozet(&veri) != s.ozet { return Err("İnen dosya doğrulanamadı, kurulmadı. Yeniden dene.".to_string()) }
        let s2 = s.clone(); ui(move || koy(Durum::Kuruluyor(s2)));
        if !ayar::yaz_dosya(&yeni, &veri) { return Err("Yeni sürüm diske yazılamadı. Boş yer kalmamış olabilir.".into()) }
        drop(veri);
        if dene_esz(&yeni).as_deref() != Some(&s.ad) { return Err("Yeni sürüm bu bilgisayarda açılamadı; antivirüs ya da kurum kuralı engellemiş olabilir. Eski sürüm yerinde.".into()) }
        let eski = degistir_esz(&exe, &yeni)?;
        ayar::yerel_yaz(YENI, &s.ad);
        if !devret_esz(|| Command::new(&exe).env_remove("WBD_SURUM").spawn(), Duration::from_secs(45)) { // dönerse yeni kabuk gelmedi
            ayar::yerel_sil(YENI);
            return Err(if geri_al_esz(&exe, &eski) { "Yeni sürüm açılamadı, eskisine dönüldü.".into() } else { eski_kaldi("Yeni sürüm açılamadı.", &eski) })
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&yeni);
    r.err().unwrap_or_default()
}
fn yan(exe: &Path, ek: &str) -> PathBuf { let mut a = exe.as_os_str().to_owned(); a.push(format!(".{}.{ek}", std::process::id())); a.into() }
fn ozet(v: &[u8]) -> String { let mut o = [0u8; 32]; if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, v, &mut o) }.is_err() { return String::new() } o.iter().map(|b| format!("{b:02x}")).collect() }
/// İnen exe'yi `--surum` ile çalıştırır: açılıyor ve çizebiliyorsa sürümünü yazar.
fn dene_esz(y: &Path) -> Option<String> {
    let mut c = Command::new(y).arg("--surum").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(GIZLI).spawn().ok()?;
    let bas = Instant::now();
    while c.try_wait().ok()?.is_none() { if bas.elapsed().as_secs() >= 60 { let _ = c.kill(); return None } std::thread::sleep(Duration::from_millis(50)) } // antivirüs yeni dosyayı ilk açılışta uzun tarayabilir
    let mut m = String::new(); c.stdout.take()?.take(100).read_to_string(&mut m).ok()?;
    Some(m.trim().into())
}
/// Antivirüs, dizinleyici ya da OneDrive dosyayı bir an tutabilir.
fn tasi_esz(a: &Path, b: &Path) -> std::io::Result<()> { for d in 0.. { match std::fs::rename(a, b) { Err(h) if d < 8 && matches!(h.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(Duration::from_millis(20 << d)), s => return s } } Ok(()) }
/// Çalışan exe'nin adı değişir (Windows buna izin verir, silmeye vermez), yenisi onun adını alır. Dönen: eskisinin yeni yeri.
fn degistir_esz(exe: &Path, yeni: &Path) -> Result<PathBuf, String> {
    let _k = kilit(&dongu::YARIDA);
    let (eski, olmadi) = (yan(exe, "eski"), "Programın dosyası değiştirilemedi; başka bir program tutuyor olabilir.");
    tasi_esz(exe, &eski).map_err(|_| format!("{olmadi} Eski sürüm yerinde."))?;
    if tasi_esz(yeni, exe).is_err() { return Err(if tasi_esz(&eski, exe).is_ok() { format!("{olmadi} Eski sürüm yerinde.") } else { eski_kaldi(olmadi, &eski) }) }
    Ok(eski)
}
fn eski_kaldi(neden: &str, eski: &Path) -> String { format!("{neden} Eski sürüm “{}” adıyla aynı klasörde; adını “{EXE}” yaparsan açılır.", dosya_adi(&eski.to_string_lossy())) }
fn geri_al_esz(exe: &Path, eski: &Path) -> bool {
    let _k = kilit(&dongu::YARIDA);
    let olmaz = yan(exe, "yeni.exe");
    if tasi_esz(exe, &olmaz).is_err() { return false }
    if tasi_esz(eski, exe).is_err() { let _ = tasi_esz(&olmaz, exe); return false }
    let _ = std::fs::remove_file(olmaz);
    true
}
/// Yeni kabuğu açar; o bizi kapatana kadar bekler. O an meşgulsek yeni kopya "çalışan kalıyor" deyip çıkar: üç kez denenir. False: yer değiştirme olmadı.
fn devret_esz(ac: impl Fn() -> std::io::Result<Child>, sure: Duration) -> bool {
    let bas = Instant::now();
    for _ in 0..3 {
        let Ok(mut c) = ac() else { return false };
        while matches!(c.try_wait(), Ok(None)) { if bas.elapsed() > sure { let _ = c.kill(); let _ = c.wait(); return false } std::thread::sleep(Duration::from_millis(100)) }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}
/// Önceki güncellemeden kalanlar: kapanmış eski exe, yarım kalmış indirme. Hâlâ çalışan (açık bir Dosyalar penceresi) silinemez, sonraki açılışta gider.
pub fn temizle_esz() { if let Ok(e) = std::env::current_exe() { temizle(&e) } }
fn temizle(exe: &Path) {
    let (Some(k), Some(ad)) = (exe.parent(), exe.file_name().map(|a| format!("{}.", a.to_string_lossy()))) else { return };
    for d in std::fs::read_dir(k).into_iter().flatten().flatten() {
        let a = d.file_name().to_string_lossy().into_owned();
        let Some((no, ek)) = a.strip_prefix(&ad).and_then(|a| a.split_once('.')) else { continue };
        // aynı klasörü paylaşan başka bilgisayar şu an indiriyor olabilir
        let eskidi = || d.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|g| g.as_secs() > 7200));
        if no.parse::<u32>().is_ok() && (ek == "eski" || ek == "yeni.exe" && eskidi()) { let _ = std::fs::remove_file(d.path()); }
    }
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    pub fn ornek() -> Surum { coz(&yanit("v9.1.0"), "3.0.0").unwrap().unwrap() }
    fn yanit(e: &str) -> String { format!(r#"{{"tag_name":"{e}","assets":[{{"name":"baska.zip"}},{{"name":"WinBarDesktop.exe","size":8587264,"digest":"sha256:{}","browser_download_url":"{DEPO}/releases/download/{e}/WinBarDesktop.exe"}}]}}"#, "7D".repeat(32)) }
    #[test] fn yanitlar() {
        let s = ornek();
        assert_eq!((s.ad.as_str(), s.boyut, s.yol.as_str(), s.ozet), ("9.1.0", 8587264, "/uekmekci/win-bar-desktop/releases/download/v9.1.0/WinBarDesktop.exe", "7d".repeat(32)));
        for b in ["9.1.0", "9.2.0", "10.0.0"] { assert_eq!(coz(&yanit("v9.1.0"), b), Ok(None)) }
        // yabancı adres, özetsiz ya da dosyasız yayın, bozuk yanıt: indirilmez
        let y = yanit("v9.1.0");
        for k in [y.replace("https://github.com/uekmekci", "https://github.com/baskasi"), y.replace("https://", "http://"), y.replace("/releases/download/v9", "/releases/download/../../x/v9"), y.replace("sha256:", "md5:"), y.replace("7D7D", "7D"), y.replace("8587264", "0"), y.replace("8587264", "9e12"), y.replace("WinBarDesktop.exe\",", "Baska.exe\","), y.replace("v9.1.0", "v9.1"), y.replace("v9.1.0", "v9.1.0-deneme"), y[..60].into(), "<html>".into(), "{}".into(), String::new()] { assert!(coz(&k, "3.0.0").is_err(), "{k}") }
        assert!(yeni_mi("3.0.1", "3.0.0") && yeni_mi("3.10.0", "3.9.9") && !yeni_mi("3.0.0", "3.0.0") && !yeni_mi("2.2.0", "3.0.0"));
    }
    #[test] fn hatirlatma() {
        assert!(sorulur(None, "3.1.0", 100) && !sorulur(Some("3.1.0|200"), "3.1.0", 100) && sorulur(Some("3.1.0|200\r\n"), "3.1.0", 200));
        assert!(sorulur(Some("3.1.0|200"), "3.2.0", 100), "daha yenisi beklemez"); assert!(sorulur(Some("bozuk"), "3.1.0", 100));
    }
    #[test] fn ozet_tutar() { assert_eq!(ozet(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") }
    #[test] fn yer_degistirme() {
        let k = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama/guncelle")); let _ = std::fs::remove_dir_all(k); std::fs::create_dir_all(k).unwrap();
        let (exe, yeni) = (k.join("Win Bar.exe"), yan(&k.join("Win Bar.exe"), "yeni.exe")); let oku = || std::fs::read_to_string(&exe).unwrap_or_default();
        // gerçekten çalışan bir exe'nin üstüne: adı değişir, yenisi yerini alır, istenince geri döner
        std::fs::copy(r"C:\Windows\System32\timeout.exe", &exe).unwrap(); let asil = std::fs::read(&exe).unwrap();
        let mut c = Command::new(&exe).args(["/t", "30", "/nobreak"]).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(GIZLI).spawn().unwrap();
        std::fs::write(&yeni, "yeni").unwrap();
        let eski = degistir_esz(&exe, &yeni).unwrap(); assert_eq!(oku(), "yeni"); assert!(eski.exists() && !yeni.exists());
        assert!(geri_al_esz(&exe, &eski)); assert_eq!(std::fs::read(&exe).unwrap(), asil); assert_eq!(std::fs::read_dir(k).unwrap().flatten().filter(|d| !d.file_name().to_string_lossy().ends_with(".tmp")).count(), 1, "iz kalmaz");
        // yenisi yerine konamazsa eskisi yerinde
        assert!(degistir_esz(&exe, &k.join("yok.exe")).is_err()); assert_eq!(std::fs::read(&exe).unwrap(), asil);
        let _ = c.kill(); let _ = c.wait();
        // temizlik yalnız kendi artıklarımıza dokunur
        for a in ["Win Bar.exe.12.eski", "Win Bar.exe.13.yeni.exe", "Win Bar.exe.txt", "Win Bar.exe.a.eski", "Başka.exe.12.eski"] { std::fs::write(k.join(a), "").unwrap() }
        temizle(&exe); let mut l: Vec<_> = std::fs::read_dir(k).unwrap().flatten().map(|d| d.file_name().to_string_lossy().into_owned()).filter(|a| !a.ends_with(".tmp")).collect(); l.sort(); // .tmp: exe'ye bakan başka programların geçicisi
        assert_eq!(l, ["Başka.exe.12.eski", "Win Bar.exe", "Win Bar.exe.13.yeni.exe", "Win Bar.exe.a.eski", "Win Bar.exe.txt"]);
        let _ = std::fs::remove_dir_all(k);
    }
    #[test] fn devir_olmayinca_doner() {
        let say = std::cell::Cell::new(0);
        assert!(!devret_esz(|| { say.set(say.get() + 1); Command::new("cmd").args(["/c", "exit"]).creation_flags(GIZLI).spawn() }, Duration::from_secs(20))); assert_eq!(say.get(), 3, "hemen çıkan kopya yeniden denenir");
        let b = Instant::now(); assert!(!devret_esz(|| Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(GIZLI).spawn(), Duration::from_millis(500))); assert!(b.elapsed().as_secs() < 5, "gelmeyen kopya beklenmez");
        assert!(!devret_esz(|| Err(std::io::ErrorKind::PermissionDenied.into()), Duration::from_secs(5)));
    }
    /// Elle: gerçek GitHub yanıtı ve indirme. `cargo test --profile hizli guncelle -- --ignored`
    #[test] #[ignore] fn canli() {
        let m = ag::al_esz("api.github.com", "/repos/uekmekci/win-bar-desktop/releases/latest", 1 << 20, Duration::from_secs(12), |_| {}).unwrap();
        let s = coz(&String::from_utf8_lossy(&m), "1.0.0").unwrap().unwrap(); let mut son = 0;
        let v = ag::al_esz("github.com", &s.yol, s.boyut as usize, Duration::from_secs(300), |n| { assert!(n > son); son = n }).unwrap();
        assert_eq!((v.len() as u64, ozet(&v)), (s.boyut, s.ozet)); eprintln!("{} {}", s.ad, s.boyut);
    }
}
