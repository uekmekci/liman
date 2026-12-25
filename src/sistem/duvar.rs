//! Duvar kâğıdı: baskın renk, bulanık küçük kopya, bir bölgenin parlaklığı. Arka planda okunur, değişince yenilenir.
//!
//! Resim, slayt gösterisi, düz renk, ekran başına ayrı kâğıt ve Spotlight aynı yoldan okunur: kabuğa (IDesktopWallpaper) sorulur, cevap
//! gelmezse kayıt defterine bakılır; dosya silinmiş ya da ağdaysa Windows'un kendi yerel kopyası (TranscodedWallpaper) kullanılır.
//! Değişiklik olayla gelir: kayıt defteri, Temalar klasörü, ekran düzeni.
use crate::cekirdek::*;
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicIsize, Ordering::*}, mpsc}, time::{Duration, SystemTime}};
use windows::{
    Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, Registry::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}},
    core::*,
};

#[derive(Clone, Debug)]
pub struct Duvar { /** baskın renk */ pub renk: Renk, /** ekranı dolduran, bulanıklaştırılmış küçük kopya (kısa kenarı ~128 px) */ pub bulanik: Resim, /** ekranla aynı orandaki küçük, keskin kopya: `parlaklik` buradan okur */ pub kucuk: Resim }
impl Duvar {
    /// Ekranın [0,1] oranlı bölgesinin pikselleri (BGRA); ekrandan taşan bölgede kenardakiler.
    fn pikseller(&self, k: Kutu) -> impl Iterator<Item = &[u8]> {
        let r = &self.kucuk;
        let ara = |b: f32, s: f32, en: u32| { let a = ((b * en as f32) as i32).clamp(0, en as i32 - 1); a as usize..((s * en as f32).ceil() as i32).clamp(a + 1, en as i32) as usize };
        let xler = ara(k.x, k.sag_x(), r.en);
        ara(k.y, k.alt_y(), r.boy).flat_map(move |y| xler.clone().map(move |x| &r.veri[(y * r.en as usize + x) * 4..][..4]))
    }
    /// Bölgenin ortalama parlaklığı (0-1) ve sapması: üstüne koyu mu açık mı yazılacağı.
    pub fn parlaklik(&self, k: Kutu) -> (f32, f32) {
        let (mut t, mut t2, mut n) = (0.0f64, 0.0f64, 0.0f64);
        for p in self.pikseller(k) {
            let l = (0.0722 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.2126 * p[2] as f64) / 255.0;
            (t, t2, n) = (t + l, t2 + l * l, n + 1.0);
        }
        ((t / n) as f32, (t2 / n - (t / n) * (t / n)).max(0.0).sqrt() as f32)
    }
    /// Barın serildiği kenar boyunca parça parça parlaklık: bar kısadır, altındaki yerin parlaklığı bütün kenarınki değildir.
    pub fn serit(&self, k: Kutu, dikey: bool) -> [f32; 64] {
        std::array::from_fn(|i| { let i = i as f32 / 64.0; self.parlaklik(if dikey { kutu(k.x, k.y + k.h * i, k.w, k.h / 64.0) } else { kutu(k.x + k.w * i, k.y, k.w / 64.0, k.h) }).0 })
    }
    /// Bölgenin ortalama rengi.
    pub fn ortalama(&self, k: Kutu) -> Renk {
        let (mut t, mut n) = ([0u64; 3], 0);
        for p in self.pikseller(k) { for (t, p) in t.iter_mut().zip(p) { *t += *p as u64 } n += 1 }
        let [b, g, r] = t.map(|t| t as f32 / (n as f32 * 255.0));
        Renk { r, g, b, a: 1.0 }
    }
    /// Ekrana yerleşmiş küçük kopyadan kurar.
    pub fn yeni(kucuk: Resim) -> Duvar {
        let o = 128.0 / kucuk.en.min(kucuk.boy) as f32;
        let (w, h) = ((kucuk.en as f32 * o) as u32, (kucuk.boy as f32 * o) as u32);
        let b = ornekle(w, h, |x, y| Some((x / o, y / o)), &kucuk, Renk::SIYAH);
        // renk ayarlara "#RRGGBB" olarak yazılır: aynı kâğıt her açılışta aynı (yuvarlanmış) rengi versin, yoksa değişmiş sayılır
        Duvar { renk: Renk::coz(&baskin(&kucuk).yaz()).unwrap_or(Renk::SIYAH), bulanik: bulaniklastir(b, 7), kucuk }
    }
}

type Dinleyen = Arc<dyn Fn(Arc<Duvar>) + Send + Sync>;
struct Yayin { son: Option<Arc<Duvar>>, dinleyen: Vec<Dinleyen>, basladi: bool }
static YAYIN: Mutex<Yayin> = Mutex::new(Yayin { son: None, dinleyen: Vec::new(), basladi: false });
/// Birincil ekranın duvar kâğıdı; ilk hali ve her değişiklik arayüz iş parçacığında.
pub fn izle(f: impl Fn(Arc<Duvar>) + Send + Sync + 'static) {
    let f: Dinleyen = Arc::new(f);
    let (son, basla) = { let mut y = kilit(&YAYIN); y.dinleyen.push(f.clone()); (y.son.clone(), !std::mem::replace(&mut y.basladi, true)) };
    if let Some(d) = son { ui(move || f(d)) }
    if !basla || sinamada() { return }
    static ZIL: AtomicIsize = AtomicIsize::new(0);
    ZIL.store(unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as isize), Relaxed);
    sistem_dinle(|o| if matches!(o, SistemOlay::Ekran | SistemOlay::Ayar | SistemOlay::Uyandi) { unsafe { let _ = SetEvent(HANDLE(ZIL.load(Relaxed) as _)); } });
    // iş parçacığı açmak dolu bilgisayarda 100 ms'yi aşabiliyor: arayüzde değil, işçide
    is(|| if std::thread::Builder::new().name("duvar".into()).spawn(|| gozle(HANDLE(ZIL.load(Relaxed) as _))).is_err() { ayar::kaydet_satir("hata.txt", "duvar kâğıdı izlenemiyor") });
}
fn yay(d: Duvar) {
    let (d, l) = { let mut y = kilit(&YAYIN); let d = Arc::new(d); y.son = Some(d.clone()); (d, y.dinleyen.clone()) };
    ui(move || gecis(d, l, !pencere::canlandirma_kapali()));
}
thread_local! { /** dinleyenlere en son verilen renk ve süren geçişin numarası */ static GOSTERILEN: std::cell::Cell<(Option<Renk>, u32)> = const { std::cell::Cell::new((None, 0)) }; }
const ADIM: u32 = 8;
/// Renk değiştiyse yenisine sıçramadan, 400 ms'de varılır (gövde rengi bundan türer). Araya yeni kâğıt girerse eski geçiş bırakılır, yenisi o anki renkten başlar.
fn gecis(d: Arc<Duvar>, l: Vec<Dinleyen>, canli: bool) {
    let (eski, no) = GOSTERILEN.get();
    let eski = eski.unwrap_or_else(|| crate::ayarlar::al().duvar);
    let no = no.wrapping_add(1);
    fn adim(i: u32, no: u32, eski: Renk, d: Arc<Duvar>, l: Vec<Dinleyen>) {
        if GOSTERILEN.get().1 != no { return }
        let y = if i >= ADIM { d.clone() } else { Arc::new(Duvar { renk: eski.karis(d.renk, i as f32 / ADIM as f32), ..(*d).clone() }) };
        GOSTERILEN.set((Some(y.renk), no));
        for f in &l { f(y.clone()) }
        if i < ADIM { sonra(50, move || adim(i + 1, no, eski, d, l)); }
    }
    GOSTERILEN.set((Some(eski), no));
    adim(if canli && eski.yaz() != d.renk.yaz() { 1 } else { ADIM }, no, eski, d, l)
}

struct Anahtar(HKEY);
impl Drop for Anahtar { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }
fn gozle(zil: HANDLE) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        dongu::arka_oncelik(); // normalin altına inilmez: dolu bilgisayarda renkler hiç gelmezdi
        let ac = |yol: PCWSTR| { let mut k = HKEY::default(); RegOpenKeyExW(HKEY_CURRENT_USER, yol, None, KEY_NOTIFY, &mut k).is_ok().then_some(Anahtar(k)) };
        let kayit: Vec<(Anahtar, HANDLE)> = [w!(r"Control Panel\Desktop"), w!(r"Control Panel\Colors")].into_iter().filter_map(|y| ac(y).zip(CreateEventW(None, false, false, None).ok())).collect();
        let klasor = FindFirstChangeNotificationW(&HSTRING::from(temalar().as_path()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE).ok();
        let bekle: Vec<HANDLE> = std::iter::once(zil).chain(kayit.iter().map(|k| k.1)).chain(klasor).collect();
        let mut son = None;
        loop {
            // önce kayıt, sonra okuma: arada olan değişiklik kaçmasın
            for (k, e) in &kayit { let _ = RegNotifyChangeKeyValue(k.0, false, REG_NOTIFY_CHANGE_LAST_SET, Some(*e), true); }
            if let Some(k) = klasor { let _ = FindNextChangeNotification(k); }
            let k = kaynak();
            let imza = Some((k.dosyalar.iter().map(|y| std::fs::metadata(y).ok().map(|m| (y.clone(), m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))).collect::<Vec<_>>(), k.konum, k.zemin.yaz(), k.ekran, k.sanal));
            if imza != son { son = imza; yay(Duvar::yeni(oku_esz(&k))) }
            let bas = std::time::Instant::now();
            // tutamaçlardan biri bozulduysa (izlenen klasör silindi) bekleme hemen döner: dönüp durmak yerine izlemeyi bırak, eldeki renkler kalır
            if WaitForMultipleObjects(&bekle, false, INFINITE) == WAIT_FAILED { return ayar::kaydet_satir("hata.txt", "duvar kâğıdı artık izlenemiyor") }
            // değişiklikler yığınla gelir (sanal masaüstü geçişi, slayt): durulsun
            let mut n = 0;
            while n < 8 { if let Some(k) = klasor { let _ = FindNextChangeNotification(k); } if WaitForMultipleObjects(&bekle, false, 350) == WAIT_TIMEOUT { break } n += 1 }
            // hep imli kalan tutamaç (silinen klasör) saniyede yüzlerce tur attırmasın
            if n == 8 && bas.elapsed() < Duration::from_millis(200) { std::thread::sleep(Duration::from_secs(5)) }
        }
    }
}

/// Duvar kâğıdının tarifi. `ekran`: birincil ekranın boyutu; `sanal`: bütün ekranları saran dikdörtgen (birincilin köşesine göre).
struct Kaynak { dosyalar: Vec<PathBuf>, konum: i32, zemin: Renk, ekran: (i32, i32), sanal: (i32, i32, i32, i32) }
fn temalar() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes") }
fn kayit_yazi(alt: PCWSTR, ad: PCWSTR) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, alt, ad, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
/// Dosya bu bilgisayarda mı? Kopmuş bir ağ sürücüsü beklemeye almasın diye ağ yolları hiç açılmaz.
fn yerel(y: &Path) -> bool {
    let s = y.to_string_lossy();
    s.get(1..2) == Some(":") && s.get(..3).is_some_and(|k| unsafe { GetDriveTypeW(&HSTRING::from(k)) } != 4) // DRIVE_REMOTE
}
fn renk(c: u32) -> Renk { Renk::h((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF) }
fn kaynak() -> Kaynak {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let mut k = Kaynak { dosyalar: vec![], konum: DWPOS_FILL.0, zemin: Renk::SIYAH, ekran: (m(SM_CXSCREEN).max(1), m(SM_CYSCREEN).max(1)), sanal: (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN).max(1), m(SM_CYVIRTUALSCREEN).max(1)) };
    let (yol, sira);
    if let Some((y, s, konum, zemin)) = kabuga_sor() { (yol, sira, k.konum, k.zemin) = (Some(y), s, konum, renk(zemin)) } else {
        sira = 0;
        let d = w!(r"Control Panel\Desktop");
        yol = kayit_yazi(d, w!("WallPaper"));
        k.konum = match (kayit_yazi(d, w!("WallpaperStyle")).as_deref(), kayit_yazi(d, w!("TileWallpaper")).as_deref()) { (_, Some("1")) => DWPOS_TILE, (Some("0"), _) => DWPOS_CENTER, (Some("2"), _) => DWPOS_STRETCH, (Some("6"), _) => DWPOS_FIT, (Some("22"), _) => DWPOS_SPAN, _ => DWPOS_FILL }.0;
        if let Some(r) = kayit_yazi(w!(r"Control Panel\Colors"), w!("Background")) { let v: Vec<u32> = r.split(' ').filter_map(|x| x.parse().ok()).collect(); if let [r, g, b] = v[..] { k.zemin = Renk::h((r & 255) << 16 | (g & 255) << 8 | b & 255) } }
    }
    // boş yol: düz renk
    if let Some(y) = yol.filter(|y| !y.is_empty()) {
        let y = PathBuf::from(y);
        if yerel(&y) { k.dosyalar.push(y) }
        k.dosyalar.extend([temalar().join(format!("Transcoded_{sira:03}")), temalar().join("TranscodedWallpaper")]);
    }
    k
}
/// Birincil ekranın kâğıdı, ekranın sırası, yerleşim, zemin rengi. Kabuk yanıt vermiyorsa en çok 4 sn beklenir.
fn kabuga_sor() -> Option<(String, u32, i32, u32)> {
    static SORULUYOR: AtomicBool = AtomicBool::new(false);
    if SORULUYOR.swap(true, AcqRel) { return None }
    let (g, a) = mpsc::channel();
    is(move || {
        let s = || -> Result<_> { unsafe {
            let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            let al = |p: PWSTR| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s };
            let (konum, zemin) = (d.GetPosition()?.0, d.GetBackgroundColor()?.0);
            for i in 0..d.GetMonitorDevicePathCount()? {
                let e = d.GetMonitorDevicePathAt(i)?;
                let birincil = d.GetMonitorRECT(PCWSTR(e.0)).is_ok_and(|r| (r.left, r.top) == (0, 0) && r.right > 0);
                let y = if birincil { Some(al(d.GetWallpaper(PCWSTR(e.0))?)) } else { None };
                CoTaskMemFree(Some(e.0 as _));
                if let Some(y) = y { return Ok((y, i, konum, zemin)) }
            }
            Err(Error::empty())
        } }();
        SORULUYOR.store(false, Release);
        let _ = g.send(s.ok());
    });
    a.recv_timeout(Duration::from_secs(4)).ok().flatten()
}
fn oku_esz(k: &Kaynak) -> Resim {
    let r = k.dosyalar.iter().find_map(|y| resim::coz(y, 768).ok());
    yerlestir(r.as_ref().map(|(r, w, h)| (r, *w as f32, *h as f32)), k)
}
/// Resmi Windows'un yaptığı gibi ekrana yerleştirir; sonuç ekran oranında, uzun kenarı 320 px.
fn yerlestir(r: Option<(&Resim, f32, f32)>, k: &Kaynak) -> Resim {
    let (ew, eh) = (k.ekran.0 as f32, k.ekran.1 as f32);
    let o = 320.0 / ew.max(eh);
    let (w, h) = (((ew * o) as u32).max(1), ((eh * o) as u32).max(1));
    let Some((r, rw, rh)) = r else { return ornekle(w, h, |_, _| None, &Resim::yeni(1, 1, vec![0; 4]), k.zemin) };
    let (tw, th, dx, dy) = if k.konum == DWPOS_SPAN.0 { (k.sanal.2 as f32, k.sanal.3 as f32, -k.sanal.0 as f32, -k.sanal.1 as f32) } else { (ew, eh, 0.0, 0.0) };
    let (sx, sy) = match DESKTOP_WALLPAPER_POSITION(k.konum) { DWPOS_CENTER | DWPOS_TILE => (1.0, 1.0), DWPOS_STRETCH => (tw / rw, th / rh), DWPOS_FIT => { let s = (tw / rw).min(th / rh); (s, s) } _ => { let s = (tw / rw).max(th / rh); (s, s) } };
    let doseme = k.konum == DWPOS_TILE.0;
    ornekle(w, h, |x, y| {
        let (x, y) = (x / o + dx, y / o + dy);
        let (u, v) = if doseme { (x.rem_euclid(rw), y.rem_euclid(rh)) } else { ((x - tw / 2.0) / sx + rw / 2.0, (y - th / 2.0) / sy + rh / 2.0) };
        ((0.0..=rw).contains(&u) && (0.0..=rh).contains(&v)).then_some((u * r.en as f32 / rw, v * r.boy as f32 / rh))
    }, r, k.zemin)
}
/// Çift doğrusal örnekleme: `f` hedef pikselinin ortasını kaynak koordinatına çevirir; kaynağın dışı ve saydamı zemin rengidir.
fn ornekle(w: u32, h: u32, f: impl Fn(f32, f32) -> Option<(f32, f32)>, r: &Resim, zemin: Renk) -> Resim {
    let z = [zemin.b, zemin.g, zemin.r].map(|v| v * 255.0);
    let al = |x: i32, y: i32| { let i = ((y.clamp(0, r.boy as i32 - 1) as u32 * r.en + x.clamp(0, r.en as i32 - 1) as u32) * 4) as usize; &r.veri[i..i + 4] };
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w {
        let mut c = z;
        if let Some((u, t)) = f(x as f32 + 0.5, y as f32 + 0.5) {
            let (u, t) = (u - 0.5, t - 0.5);
            let (x0, y0) = (u.floor(), t.floor());
            let (fx, fy) = (u - x0, t - y0);
            let mut p = [0.0f32; 4];
            for (dx, dy, a) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] { for (p, q) in p.iter_mut().zip(al(x0 as i32 + dx, y0 as i32 + dy)) { *p += *q as f32 * a } }
            for i in 0..3 { c[i] = p[i] + z[i] * (1.0 - p[3] / 255.0) }
        }
        v.extend(c.map(|k| k.min(255.0) as u8)); v.push(255);
    } }
    Resim::yeni(w, h, v)
}
/// Üç geçişli kutu bulanıklığı (Gauss'a yakın).
fn bulaniklastir(r: Resim, y: i32) -> Resim {
    let (w, h) = (r.en as i32, r.boy as i32);
    let mut a = r.veri.as_ref().clone();
    let mut b = a.clone();
    for _ in 0..3 { for (dis, ic, adim, satir) in [(h, w, 4, w * 4), (w, h, w * 4, 4)] {
        for i in 0..dis { for k in 0..3 {
            let al = |j: i32| a[(i * satir + j.clamp(0, ic - 1) * adim + k) as usize] as i32;
            let mut t: i32 = (-y..=y).map(al).sum();
            for j in 0..ic { b[(i * satir + j * adim + k) as usize] = (t / (2 * y + 1)) as u8; t += al(j + y + 1) - al(j - y) }
        } }
        std::mem::swap(&mut a, &mut b);
    } }
    Resim::yeni(r.en, r.boy, a)
}
/// En yaygın tonun rengi; açıklık bütün resmin ortalaması. Renksiz resimde gri.
fn baskin(r: &Resim) -> Renk {
    const N: usize = 24;
    let (mut kova, mut lt, mut n) = ([(0.0f32, 0.0f32, 0.0f32); N], 0.0, 0.0);
    for p in r.veri.chunks_exact(4).step_by(7) {
        let (l, c, h) = Renk::h((p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32).oklch();
        (lt, n) = (lt + l, n + 1.0);
        if c < 0.02 { continue }
        let k = &mut kova[(h / 360.0 * N as f32) as usize % N];
        (k.0, k.1, k.2) = (k.0 + c, k.1 + c * h.to_radians().cos(), k.2 + c * h.to_radians().sin());
    }
    let l = lt / n;
    let komsu = |i: usize| kova[i].0 + 0.5 * (kova[(i + 1) % N].0 + kova[(i + N - 1) % N].0);
    let i = (0..N).max_by(|a, b| komsu(*a).total_cmp(&komsu(*b))).unwrap_or(0);
    let c = kova.iter().map(|k| k.0).sum::<f32>() / n;
    if c < 0.012 { return Renk::oklch_den(l, 0.0, 0.0) }
    Renk::oklch_den(l, c.max(0.03), kova[i].2.atan2(kova[i].1).to_degrees().rem_euclid(360.0))
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn duz(w: u32, h: u32, f: impl Fn(u32, u32) -> u32) -> Resim { let mut v = vec![]; for y in 0..h { for x in 0..w { let c = f(x, y); v.extend([c as u8, (c >> 8) as u8, (c >> 16) as u8, 255]) } } Resim::yeni(w, h, v) }
    fn k(konum: DESKTOP_WALLPAPER_POSITION) -> Kaynak { Kaynak { dosyalar: vec![], konum: konum.0, zemin: Renk::h(0x00FF00), ekran: (1920, 1080), sanal: (-1920, 0, 3840, 1080) } }
    fn p(r: &Resim, x: f32, y: f32) -> u32 { let i = (((y * r.boy as f32) as u32 * r.en + (x * r.en as f32) as u32) * 4) as usize; (r.veri[i + 2] as u32) << 16 | (r.veri[i + 1] as u32) << 8 | r.veri[i] as u32 }
    #[test] fn yerlesimler() {
        // sol yarısı kırmızı, sağ yarısı mavi, 400x400
        let r = duz(400, 400, |x, _| if x < 200 { 0xFF0000 } else { 0x0000FF });
        let y = |d| yerlestir(Some((&r, 400.0, 400.0)), &k(d));
        let (dolu, sigan, orta, dose, yay) = (y(DWPOS_FILL), y(DWPOS_FIT), y(DWPOS_CENTER), y(DWPOS_TILE), y(DWPOS_SPAN));
        assert_eq!((dolu.en, dolu.boy), (320, 180));
        assert_eq!((p(&dolu, 0.02, 0.5), p(&dolu, 0.98, 0.5)), (0xFF0000, 0x0000FF));
        assert_eq!((p(&sigan, 0.05, 0.5), p(&sigan, 0.3, 0.5), p(&sigan, 0.7, 0.5)), (0x00FF00, 0xFF0000, 0x0000FF), "sığdırınca yanlar zemin");
        assert_eq!((p(&orta, 0.3, 0.5), p(&orta, 0.45, 0.5), p(&orta, 0.5, 0.05)), (0x00FF00, 0xFF0000, 0x00FF00));
        assert_eq!((p(&dose, 0.05, 0.05), p(&dose, 0.15, 0.05), p(&dose, 0.25, 0.9)), (0xFF0000, 0x0000FF, 0xFF0000));
        assert_eq!((p(&yay, 0.05, 0.5), p(&yay, 0.95, 0.5)), (0x0000FF, 0x0000FF), "iki ekrana yayılınca birincilde sağ yarı görünür");
        let bos = yerlestir(None, &k(DWPOS_FILL)); assert_eq!(p(&bos, 0.5, 0.5), 0x00FF00, "düz renk");
    }
    #[test] fn parlaklik_ve_renk() {
        let d = Duvar::yeni(duz(320, 180, |x, _| if x < 160 { 0xF0F0F0 } else { 0x202020 }));
        assert!(d.parlaklik(kutu(0.0, 0.0, 0.4, 1.0)).0 > 0.9 && d.parlaklik(kutu(0.6, 0.2, 0.4, 0.3)).0 < 0.15);
        let (o, s) = d.parlaklik(kutu(0.0, 0.0, 1.0, 1.0)); assert!((o - 0.53).abs() < 0.02 && s > 0.35, "{o} {s}");
        assert!(d.parlaklik(kutu(2.0, -3.0, 0.0, 0.0)).0.is_finite());
        let s = d.serit(kutu(0.0, 0.9, 1.0, 0.1), false); assert!(s[..31].iter().all(|l| *l > 0.9) && s[33..].iter().all(|l| *l < 0.15), "{s:?}"); assert!(d.serit(kutu(0.0, 0.0, 0.1, 1.0), true).iter().all(|l| *l > 0.9));
        assert!(d.ortalama(kutu(0.0, 0.0, 0.4, 1.0)).parlaklik() > 0.9 && d.ortalama(kutu(0.6, 0.2, 0.4, 0.3)).parlaklik() < 0.15);
        assert!(d.renk.oklch().1 < 0.01, "gri");
        assert_eq!(d.bulanik.en.min(d.bulanik.boy), 128);
        // yeşil orman, küçük kırmızı çiçekler: baskın renk yeşil
        let y = Duvar::yeni(duz(320, 180, |x, y| if x % 40 < 4 && y % 40 < 4 { 0xE03020 } else { 0x2F6B3A })).renk.oklch();
        assert!((130.0..165.0).contains(&y.2) && y.1 > 0.03, "{y:?}");
    }
    #[test] fn renk_gecisi() {
        sinama_baslat();
        let d = |r: u32| Arc::new(Duvar::yeni(duz(32, 18, |_, _| r)));
        let gelen = Arc::new(Mutex::new(Vec::<Renk>::new()));
        let dinle = || -> Vec<Dinleyen> { let g = gelen.clone(); vec![Arc::new(move |d: Arc<Duvar>| kilit(&g).push(d.renk))] };
        let al = || std::mem::take(&mut *kilit(&gelen));
        // aynı kâğıt, ayara yazılıp okunan renkle birebir aynı rengi verir: açılışta "değişti" sayılmaz
        let a = d(0x7A5573); assert_eq!(crate::ayarlar::Ayarlar::coz(&crate::ayarlar::Ayarlar { duvar: a.renk, ..Default::default() }.yaz()).duvar, a.renk);
        // ilk renk kayıtlı renkten başlar; aynıysa tek bildirim
        crate::ayarlar::degistir(|x| x.duvar = a.renk); GOSTERILEN.set((None, 0));
        gecis(a.clone(), dinle(), true); assert_eq!(al(), [a.renk]);
        // değişince sıçramaz: adım adım, her adım bir öncekine yakın, sonu tam yeni renk; sonra durur
        let b = d(0x1F6FB0);
        gecis(b.clone(), dinle(), true);
        for _ in 0..12 { dongu::zaman_ileri(50.0); dongu::pompala(0) }
        let l = al(); assert_eq!((l.len(), l.last()), (ADIM as usize, Some(&b.renk)));
        let fark = |x: Renk, y: Renk| (x.r - y.r).abs().max((x.g - y.g).abs()).max((x.b - y.b).abs());
        let tam = fark(a.renk, b.renk); let mut once = a.renk; for r in &l { assert!(fark(once, *r) < tam / 4.0, "sıçrama"); once = *r }
        dongu::zaman_ileri(500.0); dongu::pompala(0); assert!(al().is_empty(), "geçiş biter");
        // geçiş sürerken yeni kâğıt: eskisi bırakılır, o anki renkten yenisine gidilir
        gecis(a.clone(), dinle(), true); dongu::zaman_ileri(120.0); dongu::pompala(0); let ara = *al().last().unwrap(); assert!(ara != a.renk && ara != b.renk);
        gecis(b.clone(), dinle(), true); let ilk = al()[0]; assert!(fark(ara, ilk) < tam / 4.0);
        for _ in 0..12 { dongu::zaman_ileri(50.0); dongu::pompala(0) } let l = al(); assert_eq!(l.last(), Some(&b.renk)); assert!(l.len() < ADIM as usize + 1, "eski geçişin adımları gelmez: {}", l.len());
        // canlandırma kapalıyken tek adım
        gecis(a.clone(), dinle(), false); assert_eq!(al(), [a.renk]); dongu::zaman_ileri(500.0); dongu::pompala(0); assert!(al().is_empty());
        GOSTERILEN.set((None, 0));
    }
    #[test] fn bulanik() {
        let b = bulaniklastir(duz(100, 100, |x, _| if x < 50 { 0 } else { 0xFFFFFF }), 7);
        let a = |x: u32| b.veri[((50 * 100 + x) * 4) as usize];
        assert!(a(2) < 5 && a(97) > 245 && (90..170).contains(&a(50)) && (0..99).all(|x| a(x) <= a(x + 1)));
    }
    #[test] fn yerel_yollar() { assert!(!yerel(Path::new(r"\\sunucu\pay\a.jpg")) && !yerel(Path::new("")) && yerel(Path::new(r"C:\a.jpg"))); for y in ["C:ğ.jpg", "ğ:a", "C:", "C", "ığ"] { let _ = yerel(Path::new(y)); } }
    /// Salt okuma: bu bilgisayarın kâğıdı gerçekten okunuyor mu (yalnız boyut yazılır).
    #[test] #[ignore] fn canli() { sinama_baslat(); let t = std::time::Instant::now(); let k = kaynak(); let d = Duvar::yeni(oku_esz(&k)); println!("aday {} yerleşim {} küçük {}x{} parlaklık {:.2} süre {:?}", k.dosyalar.len(), k.konum, d.kucuk.en, d.kucuk.boy, d.parlaklik(kutu(0.0, 0.0, 1.0, 1.0)).0, t.elapsed()); }
}
