//! Ayar dosyaları exe'nin yanında durur (taşınabilir). Orası yazılamıyorsa kullanıcının yerel klasörü.
use std::{fs, io::Write, path::PathBuf, sync::OnceLock};

/// Ayar klasörü. `WBD_KLASOR` ortam değişkeniyle değiştirilebilir (sınama).
pub fn klasor() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| {
        if let Some(k) = std::env::var_os("WBD_KLASOR") { let k = PathBuf::from(k); let _ = fs::create_dir_all(&k); return k }
        let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let dene = exe.join(format!(".yaz{}", std::process::id()));
        if fs::write(&dene, b"").is_ok() { let _ = fs::remove_file(&dene); return exe }
        let y = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Win Bar Desktop");
        let _ = fs::create_dir_all(&y);
        y
    })
}
pub fn yol(ad: &str) -> PathBuf { klasor().join(ad) }
/// UTF-8 okur (BOM varsa atar). Yoksa None.
pub fn oku(ad: &str) -> Option<String> { fs::read_to_string(yol(ad)).ok().map(|s| s.trim_start_matches('\u{feff}').to_string()) }
/// Yarım kalmış dosya bırakmadan yazar: önce geçici dosya, sonra yerine taşı.
pub fn yaz(ad: &str, icerik: &str) -> bool {
    let (h, g) = (yol(ad), yol(&format!("{ad}.yeni")));
    let t = || -> std::io::Result<()> { let mut f = fs::File::create(&g)?; f.write_all(icerik.as_bytes())?; f.sync_data()?; drop(f); fs::rename(&g, &h) };
    t().is_ok()
}
/// Kayıt dosyasına tarihli satır ekler; dosya 200 KB'ı geçerse baştan başlar.
pub fn kaydet_satir(ad: &str, s: &str) {
    let y = yol(ad);
    if fs::metadata(&y).is_ok_and(|m| m.len() > 200_000) { let _ = fs::remove_file(&y); }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(y) { let _ = writeln!(f, "{:02}.{:02}.{} {:02}:{:02}:{:02}  {s}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute, t.wSecond); }
}
