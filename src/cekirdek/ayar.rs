//! Dosyalar. Tercihler exe'nin yanında (taşınabilir; yazılamıyorsa ya da geçiciyse kullanıcının yerel klasöründe); makineye özel durum (önbellek, kayıt,
//! görev çubuğu bilgisi) her zaman kullanıcının yerel klasöründe: aynı exe'yi iki kullanıcı kullanabilir.
use super::dongu::kilit;
use std::{collections::HashSet, fs, io::{self, Write}, path::{Path, PathBuf}, sync::{Mutex, OnceLock, mpsc}, time::Duration};

/// Tercih klasörü. `WBD_KLASOR` ortam değişkeniyle değiştirilebilir (sınama).
pub fn klasor() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| {
        if let Some(k) = std::env::var_os("WBD_KLASOR") { let k = PathBuf::from(k); let _ = fs::create_dir_all(&k); return k }
        let exe = exe_klasoru();
        if yazilir(&exe) { exe } else { yerel().clone() }
    })
}
/// Geçici klasördeki exe (zip'in içinden, tarayıcının "Aç"ından): klasörü birkaç gün içinde silinir.
pub fn gecici(exe: &Path) -> bool { let k = |y: &Path| fs::canonicalize(y).unwrap_or_else(|_| y.into()); k(exe).starts_with(k(&std::env::temp_dir())) }
/// Bu çalışan kopya geçici mi (ilk çağrı diske bakar, kabuk açılırken yapılır).
pub fn gecici_kopya() -> bool { static G: OnceLock<bool> = OnceLock::new(); *G.get_or_init(|| gecici(&exe_klasoru())) }
fn yazilir(k: &Path) -> bool { if gecici(k) { return false } let dene = k.join(format!(".yaz{}", std::process::id())); let v = fs::write(&dene, b"").is_ok(); if v { let _ = fs::remove_file(&dene); } v }
fn exe_klasoru() -> PathBuf { std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
/// Makineye ve kullanıcıya özel klasör: %LOCALAPPDATA%\\Win Bar Desktop.
pub fn yerel() -> &'static PathBuf {
    static K: OnceLock<PathBuf> = OnceLock::new();
    K.get_or_init(|| { let k = match std::env::var_os("WBD_KLASOR") { Some(k) => PathBuf::from(k).join("yerel"), None => PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Win Bar Desktop") }; let _ = fs::create_dir_all(&k); k })
}
/// `WBD_KLASOR` ile açılmış deneme kopyasının eki, normalde boş. Kilidi ve borusu ayrıdır, genel kısayolları almaz, bilgisayardaki kayıtlara dokunmaz.
pub fn deneme() -> &'static str { static E: OnceLock<String> = OnceLock::new(); E.get_or_init(|| std::env::var_os("WBD_KLASOR").map_or(String::new(), |k| format!(".{:x}", super::kimlik(k)))) }
pub fn yol(ad: &str) -> PathBuf { klasor().join(ad) }
/// Tercih klasöründe durabilen her dosya (tema ve sehir 2.x'indir).
const TERCIHLER: [&str; 14] = ["ayarlar.txt", "tema.txt", "sehir.txt", "sabit.txt", "gruplar.txt", "kullanim.txt", "son.txt", "dosya.txt", "sik.txt", "ag.txt", "ftp.txt", "hesap.txt", "hesap-gecmis.txt", "yakala.txt"];
/// Süren taşımanın kaynağı burada yazılıdır: yarıda kalırsa (elektrik, tutulan dosya) sonraki açılış tamamlar.
const TASINAN: &str = "tasinan.txt";
/// Bu klasörden ilk kez mi çalışıyoruz (ya da ilk açılışın taşıması yarıda mı kaldı)?
pub fn bos() -> bool { bos_mu(klasor()) }
fn bos_mu(k: &Path) -> bool { k.join(TASINAN).exists() || !TERCIHLER.iter().any(|a| k.join(a).exists()) }
/// Yeni sürüm başka klasöre indirilmiş: önceki kopyanın yanındaki ayarlar, sabitlenenler ve geçmiş buraya da alınır (oradakilere dokunulmaz).
pub fn tasin_esz(eski_exe: &str) { tasin_notla(eski_exe, yerel(), klasor(), gecici_kopya()) }
/// `ez`: geçici kopya. Yerel klasördeki ayarlar aylar önceki bir denemeden kalmış olabilir, kurulu kopyanınki her açılışta üstüne yazılır.
fn tasin_notla(eski_exe: &str, yerel: &Path, yeni: &Path, ez: bool) {
    let (not, once) = (yeni.join(TASINAN), fs::read_to_string(yeni.join(TASINAN)).ok());
    if once.is_none() { let _ = fs::write(&not, eski_exe); }
    let mut s = once.as_deref().unwrap_or_default().lines();
    let exe = s.next().filter(|e| !e.is_empty()).unwrap_or(eski_exe);
    let kalan = tasin_ic(exe, yerel, yeni, ez, &s.collect::<Vec<_>>());
    // ikinci seferde de okunamayan dosya beklenmez: her açılış onun için gecikmesin
    if kalan.is_empty() || once.is_some() { let _ = fs::remove_file(not); } else { let _ = fs::write(&not, format!("{exe}\n{}", kalan.join("\n"))); }
}
/// Dönen: o an okunamadığı için gelmeyenler. `eksik`: önceki açılışta gelmeyenler (o açılış yerlerine varsayılanları yazdı).
fn tasin_ic(eski_exe: &str, yerel: &Path, yeni: &Path, ez: bool, eksik: &[&str]) -> Vec<&'static str> {
    let k = Path::new(eski_exe).parent().filter(|k| *k != yeni);
    let kendinde = k.is_some_and(yazilir);
    let mut l = if kendinde { vec![] } else { tasin(yerel, yeni, false, eksik) }; // önceki kopya yanına yazamıyordu (Program Files, zip'in içi) ya da silinmiş: ayarları yerel klasördedir
    if let Some(k) = k { l.extend(tasin(k, yeni, ez && kendinde, eksik)) }
    l
}
fn tasin(eski: &Path, yeni: &Path, ez: bool, eksik: &[&str]) -> Vec<&'static str> {
    // yalnız içeriği: salt okunurluk da gelse burada bir daha kaydedilemezdi. Beklenen yalnız o an tutulan dosyadır (32, 33; silinirken 5), hepsi için toplam 1,5 sn:
    // boş kart okuyucu, OneDrive'ın veremediği dosya beklemekle açılmaz ve ilk kare bunu bekliyor
    let bas = std::time::Instant::now();
    let al = |a: &str| loop {
        match fs::read(eski.join(a)) {
            Ok(b) => { let h = yeni.join(a); if eksik.contains(&a) && h.exists() { let _ = fs::copy(&h, h.with_extension("onceki")); } return yaz_dosya(&h, &b) }
            Err(h) if h.kind() == io::ErrorKind::NotFound => return true,
            Err(h) if matches!(h.raw_os_error(), Some(5 | 32 | 33)) && bas.elapsed() < Duration::from_millis(1500) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => return false,
        }
    };
    TERCIHLER.into_iter().filter(|a| ez || eksik.contains(a) || !yeni.join(a).exists()).filter(|a| !al(a)).collect()
}
pub fn yerel_yol(ad: &str) -> PathBuf { yerel().join(ad) }

/// Bu çalışmada okunamamış dosyalar: üzerlerine yazılmaz, içindeki veri kaybolmasın.
static OKUNAMAYAN: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
/// Dosya yok / içeriği / var ama okunamadı (başka program tutuyor, ağ koptu).
#[derive(Clone, Debug, PartialEq)]
pub enum Okuma { Yok, Metin(String), Okunamadi }
pub fn oku_dosya(y: &Path) -> Okuma {
    for d in 0..6 {
        match fs::read(y) {
            Ok(b) => {
                if let Some(o) = kilit(&OKUNAMAYAN).as_mut() { o.remove(y); } // daha önce tutuluyordu, artık içeriği elimizde: yeniden yazılabilir
                return Okuma::Metin(match String::from_utf8(b) {
                    Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
                    Err(h) => { let _ = fs::copy(y, y.with_extension("bozuk")); eski_kodlama(h.as_bytes()) } // bozuk bayt yüzünden dosya atılmaz
                })
            }
            Err(h) if matches!(h.kind(), io::ErrorKind::NotFound) => return Okuma::Yok,
            Err(_) if d < 5 => std::thread::sleep(Duration::from_millis(20 << d)), // OneDrive, antivirüs: birazdan bırakır (toplam ~0,6 sn)
            Err(_) => {}
        }
    }
    kilit(&OKUNAMAYAN).get_or_insert_default().insert(y.to_path_buf());
    Okuma::Okunamadi
}
/// UTF-8 olmayan dosya: elle düzenlenip Not Defteri'nin "Unicode" (UTF-16) ya da "ANSI" kaydıyla kaydedilmiş. Türkçe harfler kaybolmaz.
fn eski_kodlama(b: &[u8]) -> String {
    let u16lar = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    if b.starts_with(&[0xFF, 0xFE]) { return u16lar(u16::from_le_bytes) }
    if b.starts_with(&[0xFE, 0xFF]) { return u16lar(u16::from_be_bytes) }
    use windows::Win32::Globalization::*;
    unsafe {
        let sayfa = match GetACP() { CP_UTF8 => 1254, s => s };
        let n = MultiByteToWideChar(sayfa, Default::default(), b, None);
        let mut u = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(sayfa, Default::default(), b, Some(&mut u));
        if u.is_empty() { String::from_utf8_lossy(b).into_owned() } else { String::from_utf16_lossy(&u) }
    }
}
/// Tercih dosyasını okur; yoksa ya da okunamıyorsa None (okunamayan dosyanın üzerine bu çalışmada yazılmaz).
pub fn oku(ad: &str) -> Option<String> { match oku_hali(ad) { Okuma::Metin(m) => Some(m), _ => None } }
pub fn oku_hali(ad: &str) -> Okuma {
    match oku_dosya(&yol(ad)) {
        // exe'nin klasörüne yazılamıyor ama ayarlar orada duruyor (salt okunur paylaşım, sonradan kısıtlanan klasör): oradakiyle başla
        Okuma::Yok if klasor() == yerel() => oku_dosya(&exe_klasoru().join(ad)),
        o => o,
    }
}
/// Yarım kalmış dosya bırakmadan yazar: önce geçici dosya, sonra yerine taşı. Arka planda çağır.
pub fn yaz(ad: &str, icerik: &str) -> bool { yaz_dosya(&yol(ad), icerik.as_bytes()) }
pub fn yaz_dosya(h: &Path, icerik: &[u8]) -> bool {
    if kilit(&OKUNAMAYAN).as_ref().is_some_and(|o| o.contains(h)) { return hata_yaz(h, Some("dosya okunamadığı için üzerine yazılmadı".into())) }
    static SIRA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    // süreçlerimiz ve iş parçacıklarımız birbirinin geçici dosyasına yazmasın; ad, yol gösterilebilir olmasa da bozulmaz
    let mut g = h.as_os_str().to_owned();
    g.push(format!(".{}.{}.yeni", std::process::id(), SIRA.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let g = PathBuf::from(g);
    let t = || -> io::Result<()> {
        let mut f = fs::File::create(&g)?;
        f.write_all(icerik)?;
        f.sync_data()?;
        drop(f);
        for d in 0.. { match fs::rename(&g, h) { Err(h) if d < 5 && matches!(h.raw_os_error(), Some(5 | 32 | 33)) => std::thread::sleep(Duration::from_millis(20 << d)), s => return s } }
        Ok(())
    };
    let s = t();
    if s.is_err() { let _ = fs::remove_file(&g); }
    hata_yaz(h, s.err().map(|h| match h.kind() { io::ErrorKind::PermissionDenied => "yazma izni yok ya da başka bir program tutuyor".into(), io::ErrorKind::StorageFull => "disk dolu".into(), io::ErrorKind::NotFound => "klasör yok".into(), _ => h.to_string() }))
}
static KAYIT_HATASI: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);
/// Son yazmanın sonucunu saklar; yeni bir hata bir kez kayda geçer. Dönen: yazıldı mı.
fn hata_yaz(h: &Path, neden: Option<String>) -> bool {
    let mut k = kilit(&KAYIT_HATASI);
    let Some(n) = neden else { if k.as_ref().is_some_and(|k| k.0 == h) { *k = None } return true };
    let yeni = Some((h.to_path_buf(), n));
    if *k != yeni { let ad = h.file_name().unwrap_or_default().to_string_lossy(); kaydet_satir("hata.txt", &format!("{ad} kaydedilemedi: {}", yeni.as_ref().unwrap().1)); *k = yeni }
    false
}
/// Kaydedilemeyen son dosya ve nedeni ("ayarlar.txt kaydedilemedi: disk dolu"); sonraki başarılı yazmada kalkar. Ayarlar neden kalıcı olmuyor, kullanıcı bilsin.
pub fn kayit_hatasi() -> Option<String> { kilit(&KAYIT_HATASI).as_ref().map(|(y, n)| format!("{} kaydedilemedi: {n}", y.file_name().unwrap_or_default().to_string_lossy())) }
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
        super::dongu::ac("kayit", 1 << 17, false, move || for (ad, s) in a { satir_yaz(&ad, &s); BEKLEYEN.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); });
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
        assert!(kayit_hatasi().unwrap().contains("okunamadığı"));
        // artık okunabiliyor: içeriği elde, yeniden yazılır
        assert!(matches!(oku_dosya(&y), Okuma::Metin(_))); assert!(yaz_dosya(&y, b"a=2")); assert_eq!(kayit_hatasi(), None);
        let _ = fs::remove_file(&y);
    }
    #[test] fn baska_klasorden() {
        let k = Path::new("target/sinama/tasin"); let _ = fs::remove_dir_all(k); let (e, y) = (k.join("eski"), k.join("yeni")); for d in [&e, &y] { fs::create_dir_all(d).unwrap() }
        for (a, m) in [("tema.txt", "1;2"), ("sabit.txt", "eski"), ("ftp.txt", "x"), ("tani.txt", "t"), ("mektup.txt", "özel")] { fs::write(e.join(a), m).unwrap() } fs::write(y.join("sabit.txt"), "yeni").unwrap();
        tasin(&e, &y, false, &[]); tasin(&k.join("yok"), &y, false, &[]);
        let mut l: Vec<_> = fs::read_dir(&y).unwrap().flatten().map(|d| (d.file_name().into_string().unwrap(), fs::read_to_string(d.path()).unwrap())).collect(); l.sort();
        assert_eq!(l, [("ftp.txt", "x"), ("sabit.txt", "yeni"), ("tema.txt", "1;2")].map(|(a, m)| (a.to_string(), m.to_string())), "yalnız bizim dosyalarımız gelir, var olanın üstüne yazılmaz"); assert!(e.join("tema.txt").exists());
    }
    /// Program Files'tan ya da zip'in içinden kullanılmış kopyanın ayarları yerel klasördedir: exe yazılabilen bir yere konunca oradan da gelir.
    #[test] fn yerelden() {
        let k = Path::new("target/sinama/yerelden"); let _ = fs::remove_dir_all(k); let (e, l, y) = (k.join("eski"), k.join("yerel"), k.join("yeni")); for d in [&e, &l, &y] { fs::create_dir_all(d).unwrap() }
        fs::write(e.join("sabit.txt"), "ilk").unwrap(); for a in ["sabit.txt", "ayarlar.txt"] { fs::write(l.join(a), "son").unwrap() }
        let dene = |eski: &Path| { for a in ["sabit.txt", "ayarlar.txt"] { let _ = fs::remove_file(y.join(a)); } tasin_ic(&eski.to_string_lossy(), &l, &y, false, &[]); ["sabit.txt", "ayarlar.txt"].map(|a| fs::read_to_string(y.join(a)).unwrap_or_default()) };
        for eski in [k.join("silinmis/a.exe"), "".into(), y.join("a.exe")] { assert_eq!(dene(&eski), ["son", "son"], "{eski:?}") }
        assert_eq!(dene(&e.join("a.exe")), ["ilk", ""], "yanına yazabilen kopyanın ayarları kendi klasöründedir");
        // zip'in içinden açılan yeni sürüm (ayarları yerel klasörde): kurulu kopyanın bugünkü sabitlediklerini gösterir, aylar önceki denemeninkini değil
        fs::write(l.join("sabit.txt"), "aylar önce").unwrap(); tasin_ic(&e.join("a.exe").to_string_lossy(), &l, &l, true, &[]); assert_eq!(["sabit.txt", "ayarlar.txt"].map(|a| fs::read_to_string(l.join(a)).unwrap()), ["ilk", "son"]);
        tasin_ic("", &l, &l, true, &[]); assert_eq!(fs::read_to_string(l.join("sabit.txt")).unwrap(), "ilk", "kurulu kopya yoksa kendi ayarı durur");
        let g = std::env::temp_dir().join(format!("wbd-yazilir-{}", std::process::id())); fs::create_dir_all(&g).unwrap(); let v = yazilir(&g); let _ = fs::remove_dir_all(&g); assert!(!v && yazilir(&y), "zip'in içinden açılan kopyanın ayarları geçici klasörle silinirdi");
    }
    /// Önceki kopyanın ayarı salt okunursa ya da o an tutuluyorsa da gelir ve burada değiştirilebilir.
    #[test] fn tasinan_ayar_yazilabilir() {
        let k = Path::new("target/sinama/tasin-kilit"); let _ = fs::remove_dir_all(k); let (e, y) = (k.join("eski"), k.join("yeni")); for d in [&e, &y] { fs::create_dir_all(d).unwrap() }
        for a in ["ayarlar.txt", "sabit.txt"] { fs::write(e.join(a), a).unwrap() }
        let koru = |s| { let mut p = fs::metadata(e.join("ayarlar.txt")).unwrap().permissions(); p.set_readonly(s); fs::set_permissions(e.join("ayarlar.txt"), p).unwrap() }; koru(true);
        let tutan = fs::OpenOptions::new().read(true).share_mode(0).open(e.join("sabit.txt")).unwrap();
        std::thread::scope(|s| { s.spawn(move || { std::thread::sleep(Duration::from_millis(150)); drop(tutan) }); tasin(&e, &y, false, &[]) });
        assert_eq!(fs::read(y.join("sabit.txt")).ok().as_deref(), Some(&b"sabit.txt"[..]), "o an tutulan dosya bir daha hiç gelmezdi"); assert_eq!(fs::read(y.join("ayarlar.txt")).unwrap(), b"ayarlar.txt");
        assert!(yaz_dosya(&y.join("ayarlar.txt"), b"a=1"), "taşınan ayar bir daha kaydedilemezdi"); assert_eq!(fs::read_dir(&y).unwrap().count(), 2); koru(false); let _ = fs::remove_dir_all(k);
    }
    /// Taşıma yarıda kesildi (elektrik gitti) ya da bir dosya hiç okunamadı: sonraki açılış gerisini getirir, ama sonsuza dek denemez.
    #[test] fn yarim_kalan_tasima() {
        let k = Path::new("target/sinama/tasin-yarim"); let _ = fs::remove_dir_all(k); let (e, l, y) = (k.join("eski"), k.join("yerel"), k.join("yeni")); for d in [&e, &l, &y] { fs::create_dir_all(d).unwrap() }
        for a in ["ayarlar.txt", "sabit.txt"] { fs::write(e.join(a), a).unwrap() } let exe = e.join("a.exe").to_string_lossy().into_owned();
        assert!(bos_mu(&y)); fs::write(y.join(TASINAN), &exe).unwrap(); fs::write(y.join("ayarlar.txt"), "gelmişti").unwrap(); assert!(bos_mu(&y), "yarım taşıma bitmiş sayılırdı");
        tasin_notla("", &l, &y, false); assert_eq!(["ayarlar.txt", "sabit.txt"].map(|a| fs::read_to_string(y.join(a)).unwrap()), ["gelmişti", "sabit.txt"]); assert!(!bos_mu(&y) && !y.join(TASINAN).exists());
        fs::remove_file(y.join("sabit.txt")).unwrap(); let tutan = fs::OpenOptions::new().read(true).share_mode(0).open(e.join("sabit.txt")).unwrap();
        tasin_notla(&exe, &l, &y, false); assert!(bos_mu(&y) && !y.join("sabit.txt").exists(), "okunamayan dosya unutulurdu");
        let not = fs::read_to_string(y.join(TASINAN)).unwrap(); fs::write(y.join("sabit.txt"), "varsayılan").unwrap(); fs::write(y.join("ayarlar.txt"), "seçilen").unwrap();
        tasin_notla("", &l, &y, false); assert!(!y.join(TASINAN).exists(), "her açılış beklerdi"); drop(tutan);
        // tutulan dosyanın yerine bu arada varsayılanlar yazıldı: sonraki açılış yalnız onu getirir
        fs::write(y.join(TASINAN), not).unwrap(); tasin_notla("", &l, &y, false); assert_eq!(["ayarlar.txt", "sabit.txt", "sabit.onceki"].map(|a| fs::read_to_string(y.join(a)).unwrap()), ["seçilen", "sabit.txt", "varsayılan"]); assert!(!y.join(TASINAN).exists()); let _ = fs::remove_dir_all(k);
    }
    #[test] fn kodlamalar() {
        crate::cekirdek::sinama_baslat();
        let y = yerel_yol("sinama-kodlama-ğş.txt");
        let m = "sehir=İstanbul Ağrı\r\n";
        for b in [[&[0xFF, 0xFE][..], &m.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat(), [&[0xFE, 0xFF][..], &m.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>()].concat()] {
            fs::write(&y, &b).unwrap(); assert_eq!(oku_dosya(&y), Okuma::Metin(m.into()), "UTF-16 kaydedilen ayar dosyası bozuk okunurdu");
        }
        if matches!(unsafe { windows::Win32::Globalization::GetACP() }, 1254 | 65001) { fs::write(&y, b"\xDDzmir \xF0\xFE").unwrap(); assert_eq!(oku_dosya(&y), Okuma::Metin("İzmir ğş".into())); }
        for b in [&[0xFF, 0xFE][..], &[0xFF, 0xFE, 1], &[0xFF], &[0x81]] { fs::write(&y, b).unwrap(); assert!(matches!(oku_dosya(&y), Okuma::Metin(_))) }
        for u in ["txt", "bozuk"] { let _ = fs::remove_file(y.with_extension(u)); }
    }
    /// Aynı dosyaya aynı anda yazan iki iş: sonuç birinin tam içeriğidir, geçici dosya kalmaz. Yazılamayan yerde neden söylenir.
    #[test] fn ayni_anda_yazma() {
        crate::cekirdek::sinama_baslat();
        let k = yerel_yol("sinama-yaz"); let _ = fs::remove_dir_all(&k); fs::create_dir_all(&k).unwrap();
        let y = k.join("a.txt");
        std::thread::scope(|s| for i in 0..4u8 { let y = &y; s.spawn(move || for _ in 0..15 { yaz_dosya(y, &vec![b'a' + i; 20_000 + i as usize]); }); });
        let b = fs::read(&y).unwrap();
        assert!(b.iter().all(|x| *x == b[0]) && b.len() == 20_000 + (b[0] - b'a') as usize, "iki yazma karıştı: {} bayt", b.len());
        assert_eq!(fs::read_dir(&k).unwrap().count(), 1, "geçici dosya kaldı");
        assert!(!yaz_dosya(&k.join("yok").join("b.txt"), b"x")); assert_eq!(kayit_hatasi().as_deref(), Some("b.txt kaydedilemedi: klasör yok"));
        fs::create_dir(k.join("yok")).unwrap(); assert!(yaz_dosya(&k.join("yok").join("b.txt"), b"x")); assert_eq!(kayit_hatasi(), None);
        let _ = fs::remove_dir_all(&k);
    }
}
