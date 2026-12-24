//! Dosyalar. Tercihler exe'nin yanında (taşınabilir; yazılamıyorsa kullanıcının yerel klasöründe); makineye özel durum (önbellek, kayıt,
//! görev çubuğu bilgisi) her zaman kullanıcının yerel klasöründe: aynı exe'yi iki kullanıcı kullanabilir.
use super::dongu::kilit;
use std::{collections::HashSet, fs, io::{self, Write}, path::{Path, PathBuf}, sync::{Mutex, OnceLock, mpsc}, time::Duration};

/// Tercih klasörü. `WBD_KLASOR` ortam değişkeniyle değiştirilebilir (sınama).
pub fn klasor() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| {
        if let Some(k) = std::env::var_os("WBD_KLASOR") { let k = PathBuf::from(k); let _ = fs::create_dir_all(&k); return k }
        let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let dene = exe.join(format!(".yaz{}", std::process::id()));
        if fs::write(&dene, b"").is_ok() { let _ = fs::remove_file(&dene); return exe }
        yerel().clone()
    })
}
/// Makineye ve kullanıcıya özel klasör: %LOCALAPPDATA%\\Win Bar Desktop.
pub fn yerel() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| { let k = match std::env::var_os("WBD_KLASOR") { Some(k) => PathBuf::from(k).join("yerel"), None => PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Win Bar Desktop") }; let _ = fs::create_dir_all(&k); k })
}
/// `WBD_KLASOR` ile açılmış deneme kopyasının eki, normalde boş. Kilidi ve borusu ayrıdır, genel kısayolları almaz, bilgisayardaki kayıtlara dokunmaz.
pub fn deneme() -> &'static str { static E: OnceLock<String> = OnceLock::new(); E.get_or_init(|| std::env::var_os("WBD_KLASOR").map_or(String::new(), |k| format!(".{:x}", super::kimlik(k)))) }
pub fn yol(ad: &str) -> PathBuf { klasor().join(ad) }
pub fn yerel_yol(ad: &str) -> PathBuf { yerel().join(ad) }

/// Bu çalışmada okunamamış dosyalar: üzerlerine yazılmaz, içindeki veri kaybolmasın.
static OKUNAMAYAN: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
/// Dosya yok / içeriği / var ama okunamadı (başka program tutuyor, ağ koptu).
#[derive(Clone, Debug, PartialEq)]
pub enum Okuma { Yok, Metin(String), Okunamadi }
pub fn oku_dosya(y: &Path) -> Okuma {
    for d in 0..6 {
        match fs::read(y) {
            Ok(b) => return Okuma::Metin(match String::from_utf8(b) {
                Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
                Err(h) => { let _ = fs::copy(y, y.with_extension("bozuk")); String::from_utf8_lossy(h.as_bytes()).into_owned() } // bozuk bayt yüzünden dosya atılmaz
            }),
            Err(h) if matches!(h.kind(), io::ErrorKind::NotFound) => return Okuma::Yok,
            Err(_) if d < 5 => std::thread::sleep(Duration::from_millis(20 << d)), // OneDrive, antivirüs: birazdan bırakır (toplam ~0,6 sn)
            Err(_) => {}
        }
    }
    kilit(&OKUNAMAYAN).get_or_insert_default().insert(y.to_path_buf());
    Okuma::Okunamadi
}
/// Tercih dosyasını okur; yoksa ya da okunamıyorsa None (okunamayan dosyanın üzerine bu çalışmada yazılmaz).
pub fn oku(ad: &str) -> Option<String> { match oku_dosya(&yol(ad)) { Okuma::Metin(m) => Some(m), _ => None } }
/// Yarım kalmış dosya bırakmadan yazar: önce geçici dosya, sonra yerine taşı. Arka planda çağır.
pub fn yaz(ad: &str, icerik: &str) -> bool { yaz_dosya(&yol(ad), icerik.as_bytes()) }
pub fn yaz_dosya(h: &Path, icerik: &[u8]) -> bool {
    if kilit(&OKUNAMAYAN).as_ref().is_some_and(|o| o.contains(h)) { return false }
    let g = PathBuf::from(format!("{}.{}.yeni", h.display(), std::process::id())); // süreçlerimiz birbirinin geçici dosyasına yazmasın
    let t = || -> io::Result<()> {
        let mut f = fs::File::create(&g)?;
        f.write_all(icerik)?;
        f.sync_data()?;
        drop(f);
        for d in 0.. { match fs::rename(&g, h) { Err(h) if d < 5 && matches!(h.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(Duration::from_millis(20 << d)), s => return s } }
        Ok(())
    };
    let s = t().is_ok();
    if !s { let _ = fs::remove_file(&g); }
    s
}
// yerel küçük durum dosyaları: diske boşaltma beklenmez (süreç çökmesine dayanması yeter)
pub fn yerel_oku(ad: &str) -> Option<String> { fs::read_to_string(yerel_yol(ad)).ok() }
pub fn yerel_yaz(ad: &str, m: &str) -> bool { fs::write(yerel_yol(ad), m).is_ok() }
pub fn yerel_sil(ad: &str) { let _ = fs::remove_file(yerel_yol(ad)); }

// ---------- kayıt: tek iş parçacığından yazılır, dolu diskte bile çağıranı bekletmez
type Satir = (String, String);
fn yazici() -> &'static mpsc::Sender<Satir> {
    static G: OnceLock<mpsc::Sender<Satir>> = OnceLock::new();
    G.get_or_init(|| {
        let (g, a) = mpsc::channel::<Satir>();
        let _ = std::thread::Builder::new().name("kayit".into()).stack_size(1 << 17).spawn(move || for (ad, s) in a { satir_yaz(&ad, &s); BEKLEYEN.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); });
        g
    })
}
static BEKLEYEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn satir_yaz(ad: &str, s: &str) {
    let y = yerel_yol(ad);
    if fs::metadata(&y).is_ok_and(|m| m.len() > 200_000) { let _ = fs::rename(&y, y.with_extension("eski.txt")); } // kanıt silinmez, bir önceki dosya durur
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(y) { let _ = f.write_all(format!("{s}\r\n").as_bytes()); }
}
/// Kayıt dosyasına tarihli satır ekler (yerel klasörde). Hemen döner.
pub fn kaydet_satir(ad: &str, s: &str) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    BEKLEYEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let _ = yazici().send((ad.to_string(), format!("{:02}.{:02}.{} {:02}:{:02}:{:02}  {s}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond)));
}
/// Süreç bitmeden: bekleyen satırlar yazılsın (en çok ~300 ms).
pub fn kayit_bosalt() { for _ in 0..30 { if BEKLEYEN.load(std::sync::atomic::Ordering::SeqCst) == 0 { return } std::thread::sleep(Duration::from_millis(10)) } }

#[cfg(test)]
mod sinama {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    #[test] fn okuma_yazma() {
        crate::cekirdek::sinama_baslat();
        let y = yerel_yol("sinama-ayar.txt");
        let _ = fs::remove_file(&y);
        assert_eq!(oku_dosya(&y), Okuma::Yok);
        assert!(yaz_dosya(&y, "\u{feff}ğüş=1".as_bytes())); assert_eq!(oku_dosya(&y), Okuma::Metin("ğüş=1".into()));
        fs::write(&y, b"a=\xFE1").unwrap(); assert!(matches!(oku_dosya(&y), Okuma::Metin(m) if m.starts_with("a="))); assert!(y.with_extension("bozuk").exists());
        // başka program dosyayı tutuyor: "yok" sanılmaz, üzerine yazılmaz
        let k = fs::OpenOptions::new().read(true).share_mode(0).open(&y).unwrap();
        assert_eq!(oku_dosya(&y), Okuma::Okunamadi);
        drop(k);
        assert!(!yaz_dosya(&y, b"bos")); assert_eq!(fs::read(&y).unwrap(), b"a=\xFE1");
        let _ = fs::remove_file(&y);
    }
}
