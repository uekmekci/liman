//! Yardımcı süreç ("konak"): üçüncü taraf kabuk eklentilerini yükleyebilen her iş orada yapılır. Takılırsa öldürülür, kabuk etkilenmez.
//! Buradaki her işlev hemen döner; sonuç arayüz iş parçacığında gelir ve her isteğe er geç bir yanıt vardır.
mod isci; mod istemci; mod kabuk_is; mod onbellek; mod protokol;
use crate::cekirdek::*;
use istemci::{Anahtar, BELLEK, Ileti, gonder};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}};
use windows::{Win32::UI::{Shell::*, WindowsAndMessaging::AllowSetForegroundWindow}, core::*};

/// "Tüm uygulamalar" klasöründeki öğelerin yol başı.
pub const UYGULAMALAR: &str = "shell:AppsFolder\\";

/// Kabuk `/` ayracını tanımaz.
fn duz(yol: &str) -> String { if yol.starts_with("shell:") { yol.into() } else { yol.replace('/', "\\") } }

// ---------- simge
fn anahtar(yol: &str, piksel: u32, kucuk: bool) -> Anahtar { Anahtar { yol: duz(yol), piksel: piksel.clamp(16, if kucuk { 1024 } else { 256 }), kucuk } }
fn iste(a: Anahtar, f: impl FnOnce(Option<Resim>) + Send + 'static) { gonder(Ileti::Resim(a, Box::new(f))) }
/// Simge (piksel boyutunda, ok işaretsiz). Bellekten, diskteki önbellekten ya da konaktan; sonuç arayüz iş parçacığında. Aynı istek birleşir, en son istenen önce gelir.
/// Dosya, klasör, sürücü, `shell:AppsFolder\…` ya da `tur_simgesi` adı verilir. Simgesi çıkarılamayan dosyada türün genel simgesi, o da yoksa None.
pub fn simge(yol: &str, piksel: u32, f: impl FnOnce(Option<Resim>) + Send + 'static) { iste(anahtar(yol, piksel, false), f) }
/// Bellekte hazırsa hemen verir (ilk karede yer tutucu görünmesin). Bellek dolunca eskiler gider: None ise yeniden `simge` istenir.
pub fn simge_hazir(yol: &str, piksel: u32) -> Option<Resim> { kilit(&BELLEK).al(&anahtar(yol, piksel, false)) }
/// Dosyanın küçük resmi (resim, video, PDF…); yoksa None.
pub fn kucuk_resim(yol: &str, piksel: u32, f: impl FnOnce(Option<Resim>) + Send + 'static) { iste(anahtar(yol, piksel, true), f) }
pub fn kucuk_resim_hazir(yol: &str, piksel: u32) -> Option<Resim> { kilit(&BELLEK).al(&anahtar(yol, piksel, true)) }
/// Dosya değişti: simgesi ve küçük resmi yeniden çıkarılsın.
pub fn simge_unut(yol: &str) { let y = duz(yol); kilit(&BELLEK).at(|a| a.yol == y); gonder(Ileti::Unut(y)) }
/// Klasörden çıkıldı: o klasörün öğeleri için henüz yardımcıya gitmemiş istekler bırakılır; sonuç işlevleri hemen None ile çağrılır.
/// Yalnız anahtarı başkasıyla paylaşılmayan isteklerde (dosya gezgininin klasör öğeleri): aynı öğeyi bekleyen herkes None alır.
pub fn vazgec(klasor: &str) { gonder(Ileti::Vazgec(format!("{}\\", duz(klasor).trim_end_matches('\\')))) }

fn uzanti(yol: &str) -> Option<String> { let ad = yol.rsplit(['\\', '/']).next()?; let i = ad.rfind('.')?; (i + 1 < ad.len()).then(|| ad[i + 1..].to_lowercase()) }
/// Simgesi türünden değil kendisinden gelen dosya.
fn kendi_simgeli(yol: &str) -> bool { yol.starts_with("shell:") || matches!(uzanti(yol).as_deref(), Some("exe" | "lnk" | "ico" | "url" | "cur" | "ani" | "scr" | "msc" | "cpl" | "appref-ms" | "library-ms" | "website")) }
/// Dosya türünün (ya da sıradan klasörün) genel simgesinin adı: `*.pdf`, `*`, `*\`. Asıl simge gelene kadar gösterilir, bütün türe bir kez çıkarılır.
pub fn tur_simgesi(ad: &str, klasor: bool) -> String { if klasor { "*\\".into() } else { uzanti(ad).map_or("*".into(), |u| format!("*.{u}")) } }
/// Diske bakmadan bilinen en ucuz istek: `ozel`: klasörün salt okunur ya da sistem özniteliği var (kendi simgesi olabilir).
pub fn simge_yolu(yol: &str, klasor: bool, ozel: bool) -> String { if klasor && ozel || !klasor && kendi_simgeli(yol) { yol.into() } else { tur_simgesi(yol, klasor) } }
/// Sıradan belgenin genel simge adı; kendi simgesi olabilecek ya da türü belirsiz yolda None.
pub(super) fn tur_yolu(yol: &str) -> Option<String> { if yol.starts_with('*') || kendi_simgeli(yol) { None } else { uzanti(yol).map(|u| format!("*.{u}")) } }

// ---------- dosya türü
/// Kayıt defterindeki tür bilgisi (`*.pdf`, `*`, `*\` için). Eklenti yüklemez ama arayüzden çağrılmaz.
pub(super) fn iliskili(tur: &str, ne: ASSOCSTR) -> String {
    let t = match tur.trim_start_matches('*') { "\\" => "Directory", "" => ".", u => u };
    let (mut b, mut n) = ([0u16; 1024], 1024);
    if unsafe { AssocQueryStringW(ASSOCF_NOTRUNCATE, ne, &HSTRING::from(t), None, Some(PWSTR(b.as_mut_ptr())), &mut n) } == windows::Win32::Foundation::S_OK { super::simge_cikar::metin(&b) } else { String::new() }
}
static TUR_ADI: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// Dosya türünün adı ("Metin Belgesi", "Dosya klasörü"); daha önce sorulduysa hemen.
pub fn tur_adi_hazir(ad: &str, klasor: bool) -> Option<String> { kilit(&TUR_ADI).as_ref()?.get(&tur_simgesi(ad, klasor)).cloned() }
pub fn tur_adi(ad: &str, klasor: bool, f: impl FnOnce(String) + Send + 'static) {
    let t = tur_simgesi(ad, klasor);
    is_sonra(move || {
        let s = Some(iliskili(&t, ASSOCSTR_FRIENDLYDOCNAME)).filter(|s| !s.is_empty()).unwrap_or_else(|| if klasor { "Dosya klasörü".into() } else { t.strip_prefix("*.").map_or("Dosya".into(), |u| format!("{} dosyası", u.to_uppercase())) });
        kilit(&TUR_ADI).get_or_insert_default().insert(t, s.clone());
        s
    }, f)
}

// ---------- uygulamalar
/// Yüklü bir uygulama ("Tüm uygulamalar").
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Uygulama { pub ad: String, /** `shell:AppsFolder\…`; başı atılınca uygulama kimliği (AppUserModelID) */ pub yol: String, /** programın tam yolu, biliniyorsa */ pub exe: String }
/// Yüklü uygulamaları izler: son bilinen liste hemen, sonra her değişiklikte (kurma / kaldırma) yenisi. Ada göre sıralı; boş liste: okunamadı, yeniden denenecek.
pub fn uygulamalari_izle(f: impl Fn(Arc<Vec<Uygulama>>) + Send + Sync + 'static) { gonder(Ileti::Izle(Arc::new(f))) }
/// Başlatıcı açılırken: bildirimi olmayan değişiklikleri (bazı web uygulamaları) yakalar. İki dakikada birden sık taramaz.
pub fn uygulamalari_tazele() { gonder(Ileti::Tazele) }

/// Bir kısayolun / uygulama kimliğinin çözümü.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cozum { pub exe: String, /** AppUserModelID */ pub kimlik: String, /** dosyanın görünen adı (FileDescription) */ pub ad: String }
/// .lnk, `shell:AppsFolder\…` ya da exe yolunu çözer. Program diskte yoksa `exe` boştur.
pub fn coz(yol: &str, f: impl FnOnce(Cozum) + Send + 'static) { gonder(Ileti::Coz(duz(yol), Box::new(f))) }

/// Son açılan belge. `yol` kısayolun kendisidir: açmak için `calistir::ac`, simgesi için `simge` (belge türünün simgesi gelir).
#[derive(Clone, Debug, PartialEq)]
pub struct SonDosya { pub ad: String, pub yol: String, /** son açılış, unix saniyesi */ pub zaman: i64 }
/// Windows'un "son kullanılanlar" klasöründeki en yeni `adet` belge.
pub fn son_dosyalar(adet: usize, f: impl FnOnce(Vec<SonDosya>) + Send + 'static) {
    is_sonra(move || {
        let k = unsafe { SHGetKnownFolderPath(&FOLDERID_Recent, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); s }) };
        k.map(|k| son_belgeler(&PathBuf::from(k), adet)).unwrap_or_default()
    }, f)
}
fn son_belgeler(k: &std::path::Path, adet: usize) -> Vec<SonDosya> {
    let mut l: Vec<SonDosya> = std::fs::read_dir(k).into_iter().flatten().flatten().filter_map(|d| {
        let dosya = d.file_name().into_string().ok()?;
        let ad = dosya.get(..dosya.len().checked_sub(4)?).filter(|_| dosya.to_ascii_lowercase().ends_with(".lnk"))?;
        uzanti(ad)?; // uzantısız ad: klasör kısayolu
        let zaman = d.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        Some(SonDosya { ad: ad.into(), yol: d.path().to_string_lossy().into_owned(), zaman })
    }).collect();
    l.sort_by(|a, b| b.zaman.cmp(&a.zaman).then_with(|| a.ad.cmp(&b.ad)));
    l.truncate(adet);
    l
}

// ---------- sağ tık menüsü
/// Kabuk sağ tık menüsünün bir öğesi.
#[derive(Clone, Debug, Default)]
pub struct MenuOge { pub ad: String, pub simge: Option<Resim>, pub komut: u32, pub etkin: bool, pub isaretli: bool, pub ayrac: bool, pub alt: Vec<MenuOge> }
/// Dosyaların kabuk menüsünü (WinRAR, antivirüs, Gönder…) yükler. Dönen numara `menu_calistir` ister. Zaman aşımında (10 sn) boş liste.
pub fn kabuk_menusu(yollar: Vec<PathBuf>, f: impl FnOnce(u64, Vec<MenuOge>) + Send + 'static) { kabuk_menusu_genis(yollar, false, false, f) }
/// `zemin`: `yollar[0]` klasörünün boş alanının menüsü ("Yeni", "Git Bash Here"…). `genis`: sağ tıkta Shift basılıydı, ek komutlar da gelsin.
pub fn kabuk_menusu_genis(yollar: Vec<PathBuf>, zemin: bool, genis: bool, f: impl FnOnce(u64, Vec<MenuOge>) + Send + 'static) {
    gonder(Ileti::Menu(yollar.iter().map(|y| duz(&y.to_string_lossy())).collect(), zemin, genis, Box::new(move |(n, l)| f(n, l))))
}
/// Seçilen komutu yardımcıda çalıştırır; süren iş kabuk kapansa da biter. Son dört menünün numarası geçerlidir.
pub fn menu_calistir(menu: u64, komut: u32) {
    if menu == 0 { return }
    unsafe { let _ = AllowSetForegroundWindow((menu >> 32) as u32); } // eklentinin penceresi bizimkinin arkasında açılmasın
    gonder(Ileti::Calistir(menu, komut))
}

/// `--konak`: yardımcı sürecin kendisi.
pub fn calistir() -> ! { isci::calistir() }

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{dongu::bekle, resim::png_yaz, sinama_baslat};
    use istemci::{PAKET, SAYILAR};
    use std::{path::Path, time::{Duration, Instant}};

    /// Yardımcı süreç olarak çalıştırılır (istemci.rs); kendi başına sınama değildir.
    #[test] #[ignore] fn konak_sureci() { if unsafe { windows::Win32::System::Console::GetStdHandle(windows::Win32::System::Console::STD_INPUT_HANDLE) }.is_ok_and(|h| unsafe { windows::Win32::Storage::FileSystem::GetFileType(h) } == windows::Win32::Storage::FileSystem::FILE_TYPE_PIPE) { calistir() } }

    fn klasor(ad: &str) -> PathBuf { let k = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/sinama").join(ad); let _ = std::fs::remove_dir_all(&k); std::fs::create_dir_all(&k).unwrap(); k }
    fn al<T: Send + 'static>(ms: u64, f: impl FnOnce(Box<dyn FnOnce(T) + Send>)) -> Option<T> {
        let s = Arc::new(Mutex::new(None)); let s2 = s.clone();
        f(Box::new(move |v| *kilit(&s2) = Some(v)));
        bekle(ms, || kilit(&s).is_some()); let v = kilit(&s).take(); v
    }
    fn sim(yol: &str, b: u32) -> Option<Resim> { al(15000, |f| simge(yol, b, f)).expect("yanıt gelmedi") }
    /// Programı yeniden açmışız gibi: süreçler ve bellek gider, diskteki kalır.
    fn yeniden() { let (g, a) = std::sync::mpsc::channel(); gonder(Ileti::Kapat(g)); a.recv().unwrap(); kilit(&BELLEK).at(|_| true); PAKET.kapat(); }
    fn sayi() -> (u32, u32, u32) { *kilit(&SAYILAR) }
    fn yasiyor(pid: u32) -> bool {
        use windows::Win32::{Foundation::*, System::Threading::*};
        unsafe { let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return false }; let y = WaitForSingleObject(h, 0) == WAIT_TIMEOUT; let _ = CloseHandle(h); y }
    }
    fn oldu() { assert!(bekle(3000, || !yasiyor(sayi().2)), "yardımcı yaşıyor") }
    const EXE: &str = r"C:\Windows\System32\notepad.exe";

    #[test] fn adlar() {
        assert_eq!(tur_simgesi(r"C:\a.b\Rapor.PDF", false), "*.pdf"); assert_eq!(tur_simgesi(r"C:\a.b\oku", false), "*"); assert_eq!(tur_simgesi("x.", false), "*"); assert_eq!(tur_simgesi("a.b", true), "*\\");
        assert_eq!(simge_yolu(r"C:\p.EXE", false, false), r"C:\p.EXE"); assert_eq!(simge_yolu(r"C:\p.txt", false, false), "*.txt"); assert_eq!(simge_yolu(r"C:\p", true, false), "*\\"); assert_eq!(simge_yolu(r"C:\p", true, true), r"C:\p");
        assert_eq!(tur_yolu(r"\\s\p\a.docx").unwrap(), "*.docx"); assert!(tur_yolu(r"C:\klasor").is_none() && tur_yolu(r"C:\a.lnk").is_none());
        for (a, k) in [("a.txt", false), ("klasör", true), ("a.bilinmeyentur", false), ("uzantısız", false)] { sinama_baslat(); let s = al(3000, |f| tur_adi(a, k, f)).unwrap(); assert!(!s.is_empty() && !s.contains('@'), "{a}: {s}"); assert_eq!(tur_adi_hazir(a, k), Some(s)); }
    }
    #[test] fn son_belge_listesi() {
        let k = klasor("son");
        for (i, a) in ["a.txt.lnk", "Klasör.lnk", "b.pdf.LNK", "c.docx.lnk", "desktop.ini"].iter().enumerate() { let d = std::fs::File::create(k.join(a)).unwrap(); d.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1000 + i as u64)).unwrap(); }
        assert_eq!(son_belgeler(&k, 2).iter().map(|s| (s.ad.as_str(), s.zaman)).collect::<Vec<_>>(), [("c.docx", 1003), ("b.pdf", 1002)]);
        assert_eq!(son_belgeler(&k, 9).len(), 3); assert!(son_belgeler(&k.join("yok"), 4).is_empty());
    }
    #[test] fn simgeler_ve_onbellek() {
        sinama_baslat(); yeniden();
        let k = klasor("simgeler"); for a in ["a.txt", "b.txt", "uzantısız"] { std::fs::write(k.join(a), "x").unwrap(); }
        let (a, b, d) = (k.join("a.txt"), k.join("b.txt"), k.join("v1.2")); std::fs::create_dir(&d).unwrap();
        let y = |p: &PathBuf| p.to_str().unwrap().to_string();
        assert!(simge_hazir(EXE, 96).is_none());
        // aynı anda aynı istek: bir kez sorulur, hepsi yanıtlanır
        let n = Arc::new(Mutex::new(0)); let ilk = sayi().1;
        for _ in 0..8 { let n = n.clone(); simge(EXE, 96, move |r| { assert!(r.is_some()); *kilit(&n) += 1 }) }
        assert!(bekle(15000, || *kilit(&n) == 8)); assert!(sayi().1 - ilk <= 1); assert_eq!(simge_hazir(EXE, 96).unwrap().en, 96);
        let (ra, ilk) = (sim(&y(&a), 32).unwrap(), sayi().1);
        assert!(sim(&y(&b), 32).unwrap() == ra, "aynı tür aynı simge"); assert_eq!(sayi().1, ilk); assert!(simge_hazir(&y(&b), 32).unwrap() == ra); assert!(simge_hazir("*.txt", 32).unwrap() == ra);
        assert!(sim(&y(&d), 32).unwrap() == sim("*\\", 32).unwrap(), "noktalı klasör"); assert!(sim(&y(&k.join("uzantısız")), 32).unwrap() == sim("*", 32).unwrap());
        assert!(sim(&y(&k.join("yok.exe")), 32).unwrap() == sim("*.exe", 32).unwrap(), "olmayan program: genel simge"); assert!(sim("shell:AppsFolder\\yok.boyle.bir.sey", 48).is_none());
        // ikinci açılış: aynı simgeler için kabuğa hiç sorulmaz
        std::thread::sleep(Duration::from_millis(300)); // diske yazma arka planda
        yeniden(); let ilk = sayi();
        assert!(sim(&y(&a), 32).unwrap().veri.iter().zip(&*ra.veri).all(|(a, b)| a.abs_diff(*b) <= 2)); assert!(sim(EXE, 96).is_some() && sim("*\\", 32).is_some()); assert_eq!((sayi().0, sayi().1), (ilk.0, ilk.1), "ikinci açılışta yardımcı çalıştı");
        // değişen dosya: mühür tutmaz, yeniden çıkarılır
        let e = y(&k.join("p.exe")); std::fs::copy(EXE, &e).unwrap(); let r1 = sim(&e, 48).unwrap(); std::fs::copy(r"C:\Windows\explorer.exe", &e).unwrap(); simge_unut(&e); assert!(sim(&e, 48).unwrap().veri != r1.veri);
        yeniden(); oldu();
    }
    #[test] fn kucuk_resimler() {
        sinama_baslat(); yeniden();
        let k = klasor("kucuk"); let p = k.join("r.png"); png_yaz(&Resim::yeni(200, 100, [20, 90, 200, 255].repeat(20000)), &p).unwrap(); std::fs::write(k.join("m.txt"), "x").unwrap();
        let r = al(15000, |f| kucuk_resim(p.to_str().unwrap(), 96, f)).unwrap().expect("küçük resim"); assert_eq!((r.en, r.boy), (96, 48));
        assert!(kucuk_resim_hazir(p.to_str().unwrap(), 96).is_some()); assert!(al(15000, |f| kucuk_resim(k.join("m.txt").to_str().unwrap(), 96, f)).unwrap().is_none());
        yeniden();
    }
    /// Takılan ve çöken eklenti: öğe genel simgeye düşer, öbürleri gelir, yardımcı yenilenir.
    #[test] fn takilma_ve_cokme() {
        sinama_baslat(); yeniden();
        let k = klasor("tuzak");
        for a in ["TAKIL.exe", "COK.exe", "iyi1.exe", "iyi2.exe", "iyi3.exe"] { std::fs::copy(EXE, k.join(a)).unwrap(); }
        let y = |a: &str| k.join(a).to_str().unwrap().to_string();
        let genel = sim("*.exe", 48).unwrap(); let ilk = sayi().0;
        let l: Arc<Mutex<Vec<(String, bool)>>> = Default::default(); let b = Instant::now();
        for a in ["TAKIL.exe", "iyi1.exe", "COK.exe", "iyi2.exe", "iyi3.exe"] { let (l, g) = (l.clone(), genel.clone()); simge(&y(a), 48, move |r| kilit(&l).push((a.into(), r.unwrap() == g))) }
        assert!(bekle(40000, || kilit(&l).len() == 5), "{:?}", kilit(&l));
        for (a, g) in kilit(&l).iter() { assert_eq!(*g, !a.starts_with("iyi"), "{a}") }
        assert!(sayi().0 - ilk >= 2); eprintln!("takılma + çökme: {} ms, {} yeni süreç", b.elapsed().as_millis(), sayi().0 - ilk);
        let (ilk, b) = (sayi(), Instant::now()); assert!(sim(&y("TAKIL.exe"), 48).unwrap() == genel); assert_eq!(sayi().0, ilk.0); assert!(b.elapsed().as_millis() < 500, "zehirli öğe yeniden denendi");
        yeniden(); oldu();
    }
    /// Yavaş ama sağlam öğe (yüklü bilgisayar): ilk süre aşımında suçlanmaz; tek başına bir kez daha denenir ve kendi simgesi gelir.
    #[test] fn yavas_oge_zehirlenmez() {
        sinama_baslat(); yeniden();
        let k = klasor("yavas"); for a in ["YAVAS.exe", "iyi.exe"] { std::fs::copy(EXE, k.join(a)).unwrap(); }
        let y = |a: &str| k.join(a).to_str().unwrap().to_string();
        let (genel, iyi) = (sim("*.exe", 48).unwrap(), sim(&y("iyi.exe"), 48).unwrap()); assert!(iyi != genel);
        let r = al(60000, |f| simge(&y("YAVAS.exe"), 48, f)).expect("yanıt gelmedi").unwrap();
        assert!(r != genel, "yavaş öğe ilk aşımda zehirlendi"); assert!(r.veri.iter().zip(&*iyi.veri).all(|(a, b)| a.abs_diff(*b) <= 2)); // diskteki önbellekten gelen 1-2 basamak oynar
        yeniden(); oldu();
    }
    /// Simgesi kapalı sunucuda duran kısayollar (192.0.2.1: örnek için ayrılmış, kimsenin olmayan adres; dokunan ~20 sn bekler):
    /// yardımcı takılmaz, sağlam simgeler beklemez, genel simge gelir.
    #[test] fn olu_sunucu() {
        sinama_baslat(); yeniden(); unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let k = klasor("olu"); let iyi = k.join("iyi.exe"); std::fs::copy(EXE, &iyi).unwrap(); let iyi = iyi.to_str().unwrap();
        let l: Vec<String> = (0..5).map(|i| { let y = k.join(format!("olu{i}.lnk")); crate::sistem::simge_cikar::sinama::kisayol(&y, EXE, Some(&format!(r"\\192.0.2.1\pay\p{i}.exe"))); y.to_str().unwrap().into() }).collect();
        let genel = sim("*.lnk", 96).unwrap(); al(15000, |f| coz(EXE, f)).expect("yardımcı açılmadı"); let (ilk, b) = (sayi().0, Instant::now());
        let n = Arc::new(Mutex::new(0));
        for y in &l { let (n, g) = (n.clone(), genel.clone()); simge(y, 96, move |r| { assert!(r.unwrap() == g); *kilit(&n) += 1 }) }
        assert!(sim(iyi, 96).is_some()); assert!(bekle(60000, || *kilit(&n) == 5));
        assert_eq!(sayi().0, ilk, "yardımcı yenilendi"); assert!(b.elapsed().as_secs() < 8, "{} ms", b.elapsed().as_millis());
        yeniden(); oldu();
    }
    /// Bellekteki ortak kopyalar son istekten bir süre sonra bırakılır (isteyen kendi kopyasını tutar); yeniden istenince yine gelir.
    #[test] fn bellek_bosta_birakilir() {
        sinama_baslat(); yeniden();
        gonder(Ileti::BellekSuresi(Duration::from_millis(300)));
        assert!(sim(EXE, 64).is_some()); assert!(bekle(20000, || simge_hazir(EXE, 64).is_none()), "bellek bırakılmadı");
        assert!(sim(EXE, 64).is_some());
        yeniden();
    }
    /// Vazgeçilen klasörün başlamamış istekleri yardımcıya gitmez ama yanıtsız da kalmaz; alt klasördekiler ve başka klasörler etkilenmez.
    #[test] fn vazgecilen_yanitlanir() {
        sinama_baslat(); yeniden();
        let k = klasor("vazgec"); std::fs::create_dir(k.join("alt")).unwrap();
        for i in 0..12 { std::fs::copy(EXE, k.join(format!("p{i}.exe"))).unwrap(); } std::fs::copy(EXE, k.join("alt/q.exe")).unwrap();
        // okuma sırasını tut: istekler vazgeçilene dek başlamamış kalsın
        let tut = Arc::new(Mutex::new(false));
        for _ in 0..4 { let t = tut.clone(); is_yolda(&k, move || { let b = Instant::now(); while !*kilit(&t) && b.elapsed() < Duration::from_secs(30) { std::thread::sleep(Duration::from_millis(10)) } }) }
        let (l, ilk): (Arc<Mutex<Vec<(usize, bool)>>>, _) = (Default::default(), sayi().1);
        for i in 0..13 { let l = l.clone(); simge(k.join(if i == 12 { "alt/q.exe".to_string() } else { format!("p{i}.exe") }).to_str().unwrap(), 48, move |r| kilit(&l).push((i, r.is_some()))) }
        vazgec(k.to_str().unwrap());
        assert!(bekle(5000, || kilit(&l).len() == 12), "vazgeçilen istek yanıtsız kaldı: {}", kilit(&l).len()); assert!(kilit(&l).iter().all(|x| x.0 < 12 && !x.1)); assert_eq!(sayi().1, ilk);
        *kilit(&tut) = true;
        assert!(bekle(20000, || kilit(&l).len() == 13)); assert!(kilit(&l).contains(&(12, true)));
        assert!(sim(k.join("p3.exe").to_str().unwrap(), 48).is_some(), "vazgeçilen yeniden istenebilir");
        yeniden(); oldu();
    }
    #[test] fn uygulama_listesi() {
        sinama_baslat(); yeniden(); let _ = std::fs::remove_file(ayar::klasor().join("onbellek/uygulamalar.bin"));
        let l: Arc<Mutex<Vec<Arc<Vec<Uygulama>>>>> = Default::default();
        let izle = |l: &Arc<Mutex<Vec<Arc<Vec<Uygulama>>>>>| { let l = l.clone(); uygulamalari_izle(move |u| kilit(&l).push(u)) };
        let b = Instant::now(); izle(&l); assert!(bekle(25000, || !kilit(&l).is_empty()));
        let u = kilit(&l)[0].clone(); eprintln!("uygulama listesi, soğuk: {} ms, {} uygulama, {} programı bilinen", b.elapsed().as_millis(), u.len(), u.iter().filter(|u| !u.exe.is_empty()).count());
        assert!(u.len() > 20 && u.iter().all(|u| !u.ad.is_empty() && u.yol.starts_with(UYGULAMALAR)));
        std::thread::sleep(Duration::from_millis(300)); yeniden(); kilit(&l).clear();
        let b = Instant::now(); izle(&l); assert!(bekle(3000, || !kilit(&l).is_empty())); eprintln!("uygulama listesi, önbellekten: {:.1} ms", b.elapsed().as_secs_f64() * 1e3);
        assert!(*kilit(&l)[0] == *u); bekle(4500, || false); assert_eq!(kilit(&l).len(), 1, "değişmeyen liste yeniden duyuruldu");
        // simgeler: soğuk, sonra yeni açılış
        yeniden(); let _ = std::fs::remove_file(ayar::klasor().join("onbellek/simge.pak"));
        for ad in ["soğuk", "ikinci açılış"] {
            let (n, bos, ilk, b) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0)), sayi().1, Instant::now()); let m = u.len().min(100);
            for u in u.iter().take(m) { let (n, bos) = (n.clone(), bos.clone()); simge(&u.yol, 96, move |r| { if r.is_none() { *kilit(&bos) += 1 } *kilit(&n) += 1; }) }
            let gonderme = b.elapsed(); assert!(bekle(60000, || *kilit(&n) == m));
            eprintln!("{m} simge, {ad}: {} ms (istek {:.2} ms), kabuğa sorulan {}, simgesiz {}", b.elapsed().as_millis(), gonderme.as_secs_f64() * 1e3, sayi().1 - ilk, *kilit(&bos));
            std::thread::sleep(Duration::from_millis(800)); if ad == "soğuk" { yeniden(); assert!(bekle(100, || true)); }
        }
        eprintln!("paket: {} KB", std::fs::metadata(ayar::klasor().join("onbellek/simge.pak")).unwrap().len() / 1024);
        yeniden(); oldu();
    }
    #[test] fn cozme() {
        sinama_baslat();
        let k = klasor("coz"); let l = k.join("Defter.lnk"); super::super::simge_cikar::sinama::kisayol(&l, EXE, None);
        let c = |y: &str| al(15000, |f| coz(y, f)).unwrap();
        let a = c(l.to_str().unwrap()); assert!(a.exe.eq_ignore_ascii_case(EXE)); assert_eq!(a.ad, "Defter");
        let e = c(r"C:\Windows\explorer.exe"); assert!(!e.exe.is_empty() && !e.ad.is_empty() && e.kimlik.is_empty());
        let d = c("shell:AppsFolder\\Microsoft.Windows.Explorer"); assert!(d.exe.to_lowercase().ends_with("explorer.exe")); assert_eq!(d.kimlik, "Microsoft.Windows.Explorer"); assert!(!d.ad.is_empty());
        assert_eq!(c(r"C:\yok\x.exe"), Cozum { ad: "x".into(), ..Default::default() }); let o = k.join("olu.lnk"); super::super::simge_cikar::sinama::kisayol(&o, r"C:\yok\y.exe", None); assert!(c(o.to_str().unwrap()).exe.is_empty());
        yeniden();
    }
    #[test] fn menu() {
        sinama_baslat(); yeniden();
        let k = klasor("menü ığş"); std::fs::write(k.join("belge.txt"), "x").unwrap(); std::fs::create_dir(k.join("alt")).unwrap(); std::fs::write(k.join("alt/b.txt"), "x").unwrap();
        let m = |y: Vec<PathBuf>, zemin: bool, genis: bool| { let b = Instant::now(); let r = al(30000, |f| kabuk_menusu_genis(y, zemin, genis, move |n, l| f((n, l)))).unwrap(); (r.0, r.1, b.elapsed().as_millis()) };
        let (n, l, t) = m(vec![k.join("belge.txt")], false, false);
        assert!(n != 0 && l.len() > 2); assert!(!l[0].ayrac && !l.last().unwrap().ayrac && l.windows(2).all(|x| !(x[0].ayrac && x[1].ayrac)));
        assert!(l.iter().any(|o| o.alt.len() > 1), "Gönder alt menüsü"); assert!(l.iter().all(|o| !o.ad.contains('&') && !o.ad.contains('\t')));
        let (n2, l2, t2) = m(vec![k.join("belge.txt")], false, false); assert!(n2 != n && l2.len() == l.len());
        let g = m(vec![k.join("belge.txt")], false, true); assert!(g.1.len() >= l.len());
        let z = m(vec![k.clone()], true, false); let c = m(vec![k.join("belge.txt"), k.join("alt/b.txt")], false, false); let s = m(vec![PathBuf::from("C:\\")], false, false);
        eprintln!("menü: soğuk {t} ms, ılık {t2} ms; öğe {} (simgeli {}), geniş {}, zemin {}, iki klasörden {}, sürücü {}", l.len(), l.iter().filter(|o| o.simge.is_some()).count(), g.1.len(), z.1.len(), c.1.len(), s.1.len());
        assert!(!z.1.is_empty() && !c.1.is_empty() && !s.1.is_empty()); assert_eq!(m(vec![k.join("yok.txt")], false, false).0, 0);
        // gerçek komut: "Kısayol oluştur" yalnız bu klasöre .lnk yazar, pencere açmaz. Süreç işini bitirip kendi çıkar.
        let o = m(vec![k.join("belge.txt")], false, false); let pid = (o.0 >> 32) as u32;
        let e = o.1.iter().find(|o| o.ad.to_lowercase().contains("kısayol oluştur") || o.ad.to_lowercase().contains("create shortcut")).expect("kısayol komutu");
        let lnk = || std::fs::read_dir(&k).unwrap().flatten().filter(|d| d.file_name().to_string_lossy().ends_with(".lnk")).count();
        assert_eq!(lnk(), 0); menu_calistir(o.0, e.komut); assert!(bekle(15000, || lnk() == 1), "komut çalışmadı");
        yeniden(); assert!(bekle(15000, || !yasiyor(pid)), "menü yardımcısı kapanmadı");
        // takılan eklenti: o menü süresi dolunca boş döner, bu arada istenen başka menü beklemez
        std::fs::write(k.join("TAKIL.txt"), "x").unwrap();
        let (s, b) = (Arc::new(Mutex::new(None)), Instant::now()); let s2 = s.clone(); kabuk_menusu(vec![k.join("TAKIL.txt")], move |n, l| *kilit(&s2) = Some((n, l.len())));
        assert!(m(vec![k.join("belge.txt")], false, false).0 != 0); assert!(kilit(&s).is_none());
        assert!(bekle(27000, || kilit(&s).is_some())); assert_eq!(*kilit(&s), Some((0, 0))); assert!((9..20).contains(&b.elapsed().as_secs()), "{:?}", b.elapsed());
        yeniden(); oldu();
    }
}
