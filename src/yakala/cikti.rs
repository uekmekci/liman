//! Seçimin sonuca dönüşmesi: birleştirme (katman gizlendikten sonra), kodlama, pano, dosya ve metin tanıma (arka planda).
use super::{ekran::*, isaret, oturum::*};
use crate::cekirdek::{aygit::*, *};
use std::{io::Write, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};
use windows::{
    Foundation::{AsyncStatus, IAsyncOperation},
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::{OcrEngine, OcrResult},
    Storage::Streams::DataWriter,
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        System::{Com::{StructuredStorage::*, *}, DataExchange::*, LibraryLoader::GetModuleHandleW, Ole::CF_DIB, SystemInformation::GetLocalTime, Threading::*},
        UI::{Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*},
    },
    core::*,
};

/// Dışarı verilecek resim (önçarpılmış BGRA). Ekranlar arasındaki boşluk saydamdır.
pub struct Kirpik { pub r: Resim, pub olcek: f32 }

/// Birleştirmenin girdisi: arayüzde alınır (çizimler burada kaydedilir), işin kendisi arka planda yapılır.
pub struct Hazir { s: Px, ekranlar: Vec<Ekran>, cizim: Option<ciz::Kayit>, olcek: f32 }
/// `cizimli` ise çizimler çıktıya tam boyutta eklenir.
pub fn hazirla(o: &Oturum, cizimli: bool) -> Result<Hazir> {
    let s = o.secim.ok_or_else(Error::empty)?;
    let cizim = (cizimli && !o.l.is_empty()).then(|| { let k = ciz::Kayit::yeni(1.0); isaret::ciz(&k, &o.l.iter().map(|i| &**i).collect::<Vec<_>>()); k });
    Ok(Hazir { s, ekranlar: o.ekranlar.clone(), cizim, olcek: o.ekranlar[o.ekran_no((s.x + s.w / 2, s.y + s.h / 2))].olcek })
}
/// Seçimi dondurulmuş ekranlardan keser, çizimleri üstüne çizer. Çiziciyi bekler: arka planda çağrılır.
pub fn birlestir(h: Hazir) -> Result<Kirpik> {
    let s = h.s;
    let mut v = vec![0u8; s.w as usize * s.h as usize * 4];
    for e in &h.ekranlar {
        let k = s.kesisim(&e.yer);
        for y in k.y..k.alt() {
            let (a, b) = ((((y - e.yer.y) * e.yer.w + k.x - e.yer.x) * 4) as usize, ((y - s.y) as usize * s.w as usize + (k.x - s.x) as usize) * 4);
            let hedef = &mut v[b..b + k.w as usize * 4];
            hedef.copy_from_slice(&e.resim.veri()[a..a + k.w as usize * 4]);
            for p in hedef.chunks_exact_mut(4) { p[3] = 255 }
        }
    }
    if let Some(k) = h.cizim { v = resme_ciz(v, s.w as u32, s.h as u32, (s.x as f32, s.y as f32), k)? }
    Ok(Kirpik { r: Resim::yeni(s.w as u32, s.h as u32, v), olcek: h.olcek })
}

/// PNG ya da JPEG; çözünürlük bilgisi ekran ölçeğiyle (96 × ölçek) yazılır.
pub fn kodla_esz(k: &Kirpik, jpeg: bool) -> Result<Vec<u8>> {
    let r = &k.r;
    unsafe {
        let w = wic()?;
        let a = CreateStreamOnHGlobal(Default::default(), true)?;
        let kd = w.CreateEncoder(if jpeg { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())?;
        kd.Initialize(&a, WICBitmapEncoderNoCache)?;
        let mut kare = None;
        kd.CreateNewFrame(&mut kare, std::ptr::null_mut())?;
        let kare = kare.ok_or_else(Error::empty)?;
        kare.Initialize(None::<&IPropertyBag2>)?;
        kare.SetSize(r.en, r.boy)?;
        kare.SetResolution((96.0 * k.olcek).into(), (96.0 * k.olcek).into())?;
        let mut f = if jpeg { GUID_WICPixelFormat24bppBGR } else { GUID_WICPixelFormat32bppBGRA };
        kare.SetPixelFormat(&mut f)?;
        kare.WriteSource(&w.CreateBitmapFromMemory(r.en, r.boy, &GUID_WICPixelFormat32bppPBGRA, r.en * 4, &r.veri)?, std::ptr::null())?;
        kare.Commit()?;
        kd.Commit()?;
        let mut st = Default::default();
        a.Stat(&mut st, STATFLAG_NONAME)?;
        a.Seek(0, STREAM_SEEK_SET, None)?;
        let mut v = vec![0u8; st.cbSize as usize];
        let mut n = 0;
        a.Read(v.as_mut_ptr() as _, v.len() as u32, Some(&mut n)).ok()?;
        v.truncate(n as usize);
        Ok(v)
    }
}

/// Panonun ortak dili: 40 baytlık başlık, alttan üste 24 bit, beyaz üstüne opak. Üstten alta ya da saydam DIB'i Office ve pano geçmişi yanlış çizer.
fn dib24(r: &Resim) -> Vec<u8> {
    let satir = (r.en as usize * 3).next_multiple_of(4);
    let boy = 40 + satir * r.boy as usize;
    // GlobalAlloc'un eklediği dolgu da sıfır olsun
    let mut v = Vec::with_capacity(boy.next_multiple_of(16));
    for x in [40u32, r.en, r.boy, 1 | 24 << 16, 0, (satir * r.boy as usize) as u32, 0, 0, 0, 0] { v.extend(x.to_le_bytes()) }
    for s in r.veri.chunks_exact(r.en as usize * 4).rev() {
        for p in s.chunks_exact(4) { let b = 255 - p[3]; v.extend([p[0].saturating_add(b), p[1].saturating_add(b), p[2].saturating_add(b)]) }
        v.resize(v.len().next_multiple_of(4), 0);
    }
    v.resize(boy.next_multiple_of(16), 0);
    v
}

/// Resmi panoya koyar: önce "PNG" (tam piksel), sonra DIB (Windows bundan CF_BITMAP ve CF_DIBV5 üretir). Pano doluysa ~2,5 sn uğraşır.
pub fn panoya_esz(k: &Kirpik, png: &[u8]) -> std::result::Result<(), String> {
    if sinamada() { return Ok(()) } // kullanıcının panosuna dokunulmaz
    let dib = dib24(&k.r);
    unsafe {
        // sahipsiz açılan panoya veri konamaz
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, GetModuleHandleW(None).ok().map(Into::into), None).map_err(|e| e.message())?;
        let s = (|| {
            let bas = GetClipboardSequenceNumber();
            for ms in [0, 10, 25, 60, 100, 200, 400, 800, 1000] {
                std::thread::sleep(Duration::from_millis(ms));
                if GetClipboardSequenceNumber() != bas { return Err("Bu sırada başka bir şey kopyalandı.".into()) }
                if OpenClipboard(Some(h)).is_err() { continue }
                let _ = EmptyClipboard();
                let tamam = pano::koy(RegisterClipboardFormatW(w!("PNG")), png) & pano::koy(CF_DIB.0 as u32, &dib);
                if !tamam { let _ = EmptyClipboard(); }
                let _ = CloseClipboard();
                return if tamam { Ok(()) } else { Err("Bellek yetmedi. Daha küçük bir alan seç.".into()) };
            }
            Err(match tutan() { Some(p) => format!("Panoyu {p} kullanıyor. Biraz sonra yeniden dene."), None => "Panoyu başka bir program kullanıyor. Biraz sonra yeniden dene.".into() })
        })();
        let _ = DestroyWindow(h);
        s
    }
}
/// Panoyu açık tutan programın adı.
fn tutan() -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetOpenClipboardWindow().ok()?, Some(&mut pid));
        let s = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 520], 520u32);
        let r = QueryFullProcessImageNameW(s, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(s);
        r.ok()?;
        Path::new(&String::from_utf16_lossy(&b[..n as usize])).file_stem().map(|s| s.to_string_lossy().into_owned())
    }
}

// ---------- dosya
/// "Ekran 2026-12-24 09.05.03"
pub fn dosya_adi() -> String { let t = unsafe { GetLocalTime() }; format!("Ekran {:04}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
/// Var olanın üzerine yazmaz: " (2)", " (3)"…
fn yeni_dosya(k: &Path, ad: &str, v: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(k)?;
    for i in 1..1000 {
        let y = k.join(if i == 1 { format!("{ad}.png") } else { format!("{ad} ({i}).png") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&y) {
            Ok(mut f) => { if let Err(h) = f.write_all(v) { drop(f); let _ = std::fs::remove_file(&y); return Err(h) } return Ok(y) }
            Err(h) if h.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(h) => return Err(h),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}
/// Kullanıcının seçtiği dosyaya yazar. Yarım dosya eskisinin yerine geçmez; geçici ad, orada duran hiçbir dosyayla çakışmaz.
pub fn yerine_yaz(y: &Path, v: &[u8]) -> std::io::Result<()> {
    let g = yeni_dosya(y.parent().unwrap_or(y), &format!("{}.{}", y.file_name().unwrap_or_default().to_string_lossy(), std::process::id()), v)?;
    std::fs::rename(&g, y).inspect_err(|_| { let _ = std::fs::remove_file(&g); })
}
/// İşi en çok `ms` bekler; dolarsa o iş arkada bırakılır.
fn sureli<T: Send + 'static>(ms: u64, f: impl FnOnce() -> T + Send + 'static) -> Option<T> { let (g, a) = mpsc::channel(); is(move || { let _ = g.send(f()); }); a.recv_timeout(Duration::from_millis(ms)).ok() }
/// Süresi dolan yazma sonradan biterse dosyası silinir: görüntü bir sonraki klasöre yazılmıştır.
fn yaz_sureli(ms: u64, f: impl FnOnce() -> std::io::Result<PathBuf> + Send + 'static) -> Option<std::io::Result<PathBuf>> {
    let (g, a) = mpsc::channel();
    is(move || if let Err(mpsc::SendError(Ok(y))) = g.send(f()) { let _ = std::fs::remove_file(y); });
    a.recv_timeout(Duration::from_millis(ms)).or_else(|_| a.try_recv()).ok()
}
fn resimler() -> Option<PathBuf> { if sinamada() { return Some(ayar::klasor().clone()) } unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s.map(PathBuf::from) } }
/// Resimler\Ekran Görüntüleri'ne yazar. Orası yanıt vermiyorsa (kopuk ağ, OneDrive) yereldeki Resimler'e, o da olmazsa Masaüstü'ne.
pub fn kaydet_esz(png: std::sync::Arc<Vec<u8>>, ad: String) -> std::result::Result<PathBuf, String> {
    let ev = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let mut son = "Klasör yanıt vermiyor.".to_string();
    let mut denenen: Vec<PathBuf> = Vec::new();
    // sınamada yalnız sınama klasörü: yük altında süre dolsa da kullanıcının Resimler'ine, Masaüstü'ne düşülmez
    for k in [sureli(3000, resimler).flatten().map(|k| k.join("Ekran Görüntüleri")), Some(ev.join("Pictures").join("Ekran Görüntüleri")), Some(ev.join("Desktop"))].into_iter().take(if sinamada() { 1 } else { 3 }).flatten() {
        if denenen.contains(&k) { continue }
        denenen.push(k.clone());
        let (p, a) = (png.clone(), ad.clone());
        match yaz_sureli(8000, move || yeni_dosya(&k, &a, &p)) { Some(Ok(y)) => return Ok(y), Some(Err(h)) => son = hata_yazisi(&h), None => son = "Klasör yanıt vermiyor.".into() }
    }
    Err(son)
}
pub fn hata_yazisi(h: &std::io::Error) -> String {
    match h.kind() { std::io::ErrorKind::PermissionDenied => "Bu klasöre yazma izni yok.".into(), std::io::ErrorKind::StorageFull => "Disk dolu.".into(), std::io::ErrorKind::NotFound => "Klasör bulunamadı.".into(), _ => "Dosya yazılamadı.".into() }
}
/// Windows'un kaydetme penceresi. Kendi iş parçacığında çağrılır; vazgeçilirse None.
pub fn yer_sor_esz(ad: &str) -> Option<PathBuf> {
    if sinamada() { return None }
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PNG resmi"), pszSpec: w!("*.png") }, COMDLG_FILTERSPEC { pszName: w!("JPEG resmi"), pszSpec: w!("*.jpg;*.jpeg") }]).ok()?;
        let _ = d.SetDefaultExtension(w!("png"));
        let _ = d.SetFileName(&HSTRING::from(format!("{ad}.png")));
        d.Show(None).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
/// Klasörü açıp dosyayı seçili gösterir.
pub fn klasorde_goster(y: PathBuf) {
    if sinamada() { return }
    super::tek_is("goster", move || unsafe {
        let p = ILCreateFromPathW(&HSTRING::from(y.as_path()));
        if !p.is_null() { let _ = SHOpenFolderAndSelectItems(p, None, 0); ILFree(Some(p)) }
    });
}

// ---------- metin tanıma
#[derive(Debug, PartialEq)]
pub enum OkuHata { /** Windows'ta tanıma dili yüklü değil */ DilYok, Olmadi }
/// Windows'un kendi tanıyıcısı; hiçbir şey indirilmez, resim bilgisayardan çıkmaz.
pub fn oku_esz(r: &Resim) -> std::result::Result<String, OkuHata> {
    let m = OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(|| OcrEngine::AvailableRecognizerLanguages().ok()?.GetAt(0).ok().and_then(|d| OcrEngine::TryCreateFromLanguage(&d).ok())).ok_or(OkuHata::DilYok)?;
    let sinir = OcrEngine::MaxImageDimension().unwrap_or(2600);
    // küçük yazı büyütülünce daha iyi okunur; sınırı aşan resim küçültülür
    let o = (sinir as f32 / r.en.max(r.boy) as f32).min(if r.en.max(r.boy) < 1200 { 2.0 } else { 1.5 });
    (|| -> Result<String> {
        let b = resim::kucult(r, ((r.en as f32 * o) as u32).max(1), ((r.boy as f32 * o) as u32).max(1))?;
        let b = kenarli(b, 64);
        let y = DataWriter::new()?;
        y.WriteBytes(&b.veri)?;
        let i: IAsyncOperation<OcrResult> = m.RecognizeAsync(&SoftwareBitmap::CreateCopyFromBuffer(&y.DetachBuffer()?, BitmapPixelFormat::Bgra8, b.en as i32, b.boy as i32)?)?;
        let bas = Instant::now();
        while i.Status()? == AsyncStatus::Started { if bas.elapsed() > Duration::from_secs(20) { let _ = i.Cancel(); return Err(Error::empty()) } std::thread::sleep(Duration::from_millis(8)) }
        Ok(i.GetResults()?.Lines()?.into_iter().filter_map(|l| Some(l.Text().ok()?.to_string_lossy())).collect::<Vec<_>>().join("\r\n"))
    })().map_err(|_| OkuHata::Olmadi)
}
/// Tanıyıcı çok küçük resmi reddeder: kenarları sol üst pikselin rengiyle doldurulur.
fn kenarli(r: Resim, en_az: u32) -> Resim {
    if r.en >= en_az && r.boy >= en_az { return r }
    let (w, h) = (r.en.max(en_az), r.boy.max(en_az));
    let (x0, y0) = ((w - r.en) / 2, (h - r.boy) / 2);
    let mut v: Vec<u8> = r.veri[..4].iter().copied().cycle().take((w * h * 4) as usize).collect();
    for y in 0..r.boy { let (a, b) = ((y * r.en * 4) as usize, (((y + y0) * w + x0) * 4) as usize); let n = r.en as usize * 4; v[b..b + n].copy_from_slice(&r.veri[a..a + n]) }
    Resim::yeni(w, h, v)
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{sinama_baslat, sahne::Sahne};
    use super::super::{isaret::*, oturum::sinama::duz};
    #[test] fn dib_ve_png() {
        sinama_baslat();
        // 2 × 2: üst satır kırmızı + yarı saydam siyah, alt satır mavi + saydam
        let r = Resim::yeni(2, 2, vec![0, 0, 255, 255, 0, 0, 0, 128, 255, 0, 0, 255, 0, 0, 0, 0]);
        let d = dib24(&r);
        assert_eq!((d.len() % 16, d[14], &d[40..48], &d[48..54]), (0, 24, &[255, 0, 0, 255, 255, 255, 0, 0][..], &[0, 0, 255, 127, 127, 127][..]));
        let k = Kirpik { r, olcek: 1.5 };
        let p = kodla_esz(&k, false).unwrap();
        // pHYs: 144 dpi = 5669 piksel/metre
        let i = p.windows(4).position(|x| x == b"pHYs").unwrap();
        assert!((u32::from_be_bytes(p[i + 4..i + 8].try_into().unwrap()) as i32 - 5669).abs() <= 1);
        assert_eq!(resim::coz_bellek(&p, 10).unwrap().0.veri[..4], [0, 0, 255, 255]);
        assert_eq!(kodla_esz(&k, true).unwrap()[..2], [0xFF, 0xD8]);
    }
    #[test] fn dosya() {
        let k = Path::new("target/sinama/yakala"); let _ = std::fs::remove_dir_all(k);
        let ad = dosya_adi(); assert_eq!((ad.len(), &ad[..6], &ad[16..17]), (25, "Ekran ", " "));
        let l: Vec<_> = (0..3).map(|i| yeni_dosya(k, "Ekran 1", &[i]).unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(l, ["Ekran 1.png", "Ekran 1 (2).png", "Ekran 1 (3).png"]);
        assert_eq!(std::fs::read(k.join("Ekran 1.png")).unwrap(), [0], "ilk dosyanın üzerine yazılmaz");
        assert!(yeni_dosya(&k.join("Ekran 1.png"), "x", &[1]).is_err());
        // farklı kaydet: üzerine yazar, yanındaki "foto.yeni" gibi bir dosyaya dokunmaz, artık bırakmaz
        for (a, v) in [("foto.png", 1u8), ("foto.yeni", 2), ("foto.jpg", 3)] { std::fs::write(k.join(a), [v]).unwrap() }
        let say = || std::fs::read_dir(k).unwrap().count(); let n = say();
        yerine_yaz(&k.join("foto.png"), &[9, 9]).unwrap(); assert_eq!((std::fs::read(k.join("foto.png")).unwrap(), std::fs::read(k.join("foto.yeni")).unwrap(), say()), (vec![9, 9], vec![2], n));
        std::fs::create_dir(k.join("kl.png")).unwrap(); assert!(yerine_yaz(&k.join("kl.png"), &[1]).is_err()); assert_eq!(say(), n + 1, "başarısız kayıt artık bıraktı");
        assert_eq!(sureli(30, || { std::thread::sleep(Duration::from_millis(300)); 1 }), None); assert_eq!(sureli(60_000, || 2), Some(2));
        // süresi dolan kayıt sonradan biterse dosyası silinir: aynı görüntü iki klasörde kalmasın
        let (k2, y) = (k.to_path_buf(), k.join("geç.png"));
        assert!(yaz_sureli(20, move || { std::thread::sleep(Duration::from_millis(200)); yeni_dosya(&k2, "geç", &[1]) }).is_none());
        std::thread::sleep(Duration::from_millis(250)); let bas = Instant::now(); while y.exists() && bas.elapsed().as_secs() < 20 { std::thread::sleep(Duration::from_millis(20)) } assert!(!y.exists(), "geç biten kayıt ikinci dosyayı bıraktı");
        let _ = std::fs::remove_dir_all(k);
    }
    #[test] fn birlesim() {
        sinama_baslat();
        let mut o = Oturum::yeni(vec![duz(px(0, 0, 300, 200), 1.5), duz(px(-100, 50, 100, 100), 1.0)], vec![], Tercih::default(), (0, 0));
        o.secim = Some(px(-20, 30, 220, 140));
        let mut k = Isaret::yeni(Tip::Kapat, windows_numerics::Vector2 { x: 10.0, y: 40.0 }, Renk::h(0xFF0000), 1.0); k.n.push(windows_numerics::Vector2 { x: 60.0, y: 90.0 });
        o.ekle(k);
        let b = birlestir(hazirla(&o, true).unwrap()).unwrap();
        let p = |x: u32, y: u32| { let i = ((y * b.r.en + x) * 4) as usize; b.r.veri[i..i + 4].to_vec() };
        assert_eq!((b.r.en, b.r.boy, b.olcek), (220, 140, 1.5));
        assert_eq!(p(0, 0), [0, 0, 0, 0], "ekranların dışı saydam"); assert_eq!(p(0, 30), [128, 128, 128, 255]); assert_eq!(p(25, 5), [128, 128, 128, 255]);
        assert_eq!(p(40, 30), [0, 0, 255, 255], "çizim tam pikselde");
    }
    struct Yazi; impl Gorunum for Yazi { fn ciz(&mut self, c: &mut Ciz) { c.dolgu(c.alan, 0.0, Renk::BEYAZ); c.yazi(c.alan.ic(16.0), "Yarın saat 14.30 toplantı", yz(20.0).renk(Renk::SIYAH)); } }
    #[test] fn metin_tanima() {
        sinama_baslat();
        let s = Sahne::yeni(Yazi, 360.0, 60.0);
        let r = s.p.goruntu().unwrap(); s.p.kapat(); s.durul();
        // sınama iş parçacığı tek daireli: tanıma gerçekte olduğu gibi arka planda
        match sureli(25_000, move || oku_esz(&r)).unwrap() { Ok(m) => assert!(m.contains("14.30") && m.contains("saat"), "{m}"), Err(h) => assert_eq!(h, OkuHata::DilYok) }
        assert_eq!((kenarli(Resim::yeni(10, 100, vec![7; 4000]), 64).en, kenarli(Resim::yeni(10, 100, vec![7; 4000]), 64).boy), (64, 100));
    }
}
