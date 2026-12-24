//! Hava verisi: konum, Open-Meteo tahmini, diskteki son kopya. Ağ arka planda; arayüz yalnız hazır veriyi okur.
//! Dışarıya giden tek bilgi ~1 km'ye yuvarlanmış konum ya da kullanıcının yazdığı şehir adıdır.
use super::json::J;
use crate::{ayarlar, cekirdek::*, gok, sistem::medya::sinirli};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};
use windows::{Devices::Geolocation::*, Win32::Networking::WinHttp::*, core::*};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Saatlik { pub sicaklik: f32, pub kod: u16, /** olasılık % */ pub yagis: u8, /** 0-1 */ pub bulut: f32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Gun { /** 1970'ten gün */ pub tarih: i64, pub kod: u16, pub en_az: f32, pub en_cok: f32, pub yagis: u8, /** mm */ pub miktar: f32, /** km/sa ve estiği yön (derece) */ pub ruzgar: f32, pub yon: Option<f32>, /** Unix sn */ pub dogus: Option<i64>, pub batis: Option<i64> }
#[derive(Clone, Debug, Default)]
pub struct Hava {
    pub yer: Yer,
    /// Verinin alındığı an (Unix sn) ve konumun UTC farkı (sn).
    pub an: i64, pub fark: i64,
    pub simdi: Saatlik,
    /// `bas`tan (Unix sn) başlayan saatlik değerler; eksik saat None.
    bas: i64, saatler: Vec<Option<Saatlik>>,
    /// Bugünden başlayarak.
    pub gunler: Vec<Gun>,
}
/// `kaynak`: ayardaki şehir (boş: cihazın konumu). `an`: çözüldüğü an.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Yer { pub ad: String, pub enlem: f64, pub boylam: f64, kaynak: String, cihaz: bool, an: i64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hata { Baglanti, Sunucu, SehirYok }

/// 1970'ten gün → (yıl, ay, gün) ve tersi.
fn gunden(g: i64) -> (i64, u32, u32) { let z = g + 719_468; let e = z.div_euclid(146_097); let d = z.rem_euclid(146_097); let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365; let g = d - (365 * y + y / 4 - y / 100); let m = (5 * g + 2) / 153; let ay = if m < 10 { m + 3 } else { m - 9 }; (y + e * 400 + (ay <= 2) as i64, ay as u32, (g - (153 * m + 2) / 5 + 1) as u32) }
fn gune(y: i64, m: i64, g: i64) -> i64 { let y = y - (m <= 2) as i64; let e = y.div_euclid(400); let yy = y.rem_euclid(400); let d = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + g - 1; e * 146_097 + yy * 365 + yy / 4 - yy / 100 + d - 719_468 }
/// "2026-12-19T15:15" ya da "2026-12-19" → yerel saniye.
fn tarih(s: &str) -> Option<i64> {
    let al = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let g = gune(al(0, 4)?, al(5, 7)?, al(8, 10)?);
    Some(g * 86_400 + al(11, 13).unwrap_or(0) * 3600 + al(14, 16).unwrap_or(0) * 60)
}
const GUNLER: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
const GUN_KISA: [&str; 7] = ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"];
const AYLAR: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
fn hafta(g: i64) -> usize { (g + 4).rem_euclid(7) as usize }
/// "Pazartesi, 21 Aralık"
pub fn tarih_yazisi(g: i64) -> String { let (_, a, d) = gunden(g); format!("{}, {d} {}", GUNLER[hafta(g)], AYLAR[a as usize - 1]) }
pub fn gun_kisa(g: i64) -> &'static str { GUN_KISA[hafta(g)] }
pub fn ayin_gunu(g: i64) -> u32 { gunden(g).2 }
/// Bilgisayarın yerel gününün numarası.
pub fn yerel_gun(u: i64) -> i64 { let t = gok::yerel(u); gune(t.0 as i64, t.1 as i64, t.2 as i64) }

/// Tam sayıya yuvarlar (yarımlar çifte), "-0°" yazmaz.
pub fn derece(v: f32) -> String { format!("{}°", v.round_ties_even() as i32) }
/// Dünya Meteoroloji Örgütü hava kodunun adı.
pub fn durum_adi(k: u16) -> &'static str { match k { 0 => "Açık", 1 | 2 => "Parçalı bulutlu", 3 => "Bulutlu", 45 | 48 => "Sisli", 51..=57 => "Çiseleme", 61..=67 => "Yağmurlu", 71..=77 => "Karlı", 80..=82 => "Sağanak", 85 | 86 => "Kar sağanağı", 95.. => "Fırtına", _ => "" } }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sahne { Acik, Bulut, Sis, Yagmur, Kar, Firtina }
pub fn sahne(k: u16) -> Sahne { match k { 95.. => Sahne::Firtina, 71..=77 | 85 | 86 => Sahne::Kar, 51.. => Sahne::Yagmur, 45 | 48 => Sahne::Sis, 2.. => Sahne::Bulut, _ => Sahne::Acik } }
pub fn hava_simgesi(k: u16, gunduz: bool) -> Simge { match (sahne(k), k) { (Sahne::Acik, 0) => if gunduz { simge::GUNES } else { simge::AY }, (Sahne::Acik, _) | (Sahne::Bulut, 2) => if gunduz { simge::PARCALI } else { simge::GECE_BULUT }, (Sahne::Bulut, _) => simge::BULUT, (Sahne::Sis, _) => simge::SIS, (Sahne::Yagmur, 80..) => simge::SAGANAK, (Sahne::Yagmur, _) => simge::YAGMUR, (Sahne::Kar, _) => simge::KAR, (Sahne::Firtina, _) => simge::FIRTINA } }
/// Rüzgârın estiği yön: "kuzeybatıdan".
pub fn yon_adi(d: f32) -> &'static str { ["kuzeyden", "kuzeydoğudan", "doğudan", "güneydoğudan", "güneyden", "güneybatıdan", "batıdan", "kuzeybatıdan"][((d / 45.0).round() as i64).rem_euclid(8) as usize] }

impl Hava {
    pub fn coz(m: &str) -> Option<Hava> {
        let j = J::coz(m)?;
        let fark = j.al("utc_offset_seconds").sayi().unwrap_or(0.0) as i64;
        let s = j.al("current");
        let mut simdi = Saatlik { sicaklik: s.al("temperature_2m").sayi()? as f32, kod: s.al("weather_code").sayi()? as u16, yagis: 0, bulut: s.al("cloud_cover").sayi().unwrap_or(0.0) as f32 / 100.0 };
        if let Some(k) = std::env::var("KABUK_HAVA").ok().and_then(|k| k.parse().ok()) { simdi.kod = k }
        let suan = tarih(s.al("time").yazi()?)?;
        let h = j.al("hourly");
        let say = |o: &J, ad: &str, i: usize| o.al(ad).ogesi(i).sayi().map(|v| v as f32);
        let bas = h.al("time").ogesi(0).yazi().and_then(tarih).unwrap_or(0) - fark;
        let saatler = (0..h.al("time").boy()).map(|i| Some(Saatlik { sicaklik: say(h, "temperature_2m", i)?, kod: say(h, "weather_code", i).unwrap_or(simdi.kod as f32) as u16, yagis: say(h, "precipitation_probability", i).unwrap_or(0.0) as u8, bulut: say(h, "cloud_cover", i).unwrap_or(0.0) / 100.0 })).collect();
        let g = j.al("daily");
        let an = |ad: &str, i: usize| g.al(ad).ogesi(i).yazi().and_then(tarih).map(|t| t - fark);
        let gunler = (0..g.al("time").boy()).filter_map(|i| {
            let t = tarih(g.al("time").ogesi(i).yazi()?)? / 86_400;
            Some(Gun { tarih: t, kod: say(g, "weather_code", i)? as u16, en_az: say(g, "temperature_2m_min", i)?, en_cok: say(g, "temperature_2m_max", i)?, yagis: say(g, "precipitation_probability_max", i).unwrap_or(0.0) as u8, miktar: say(g, "precipitation_sum", i).unwrap_or(0.0), ruzgar: say(g, "wind_speed_10m_max", i).unwrap_or(0.0), yon: say(g, "wind_direction_10m_dominant", i), dogus: an("sunrise", i), batis: an("sunset", i) })
        }).filter(|g| g.tarih >= suan / 86_400).collect();
        Some(Hava { yer: Yer::default(), an: suan - fark, fark, simdi, bas, saatler, gunler })
    }
    pub fn saat(&self, u: i64) -> Option<Saatlik> { usize::try_from((u - self.bas).div_euclid(3600)).ok().and_then(|i| *self.saatler.get(i)?) }
    /// O andaki hava: ölçüm tazeyse ölçüm, değilse o saatin tahmini.
    pub fn anlik(&self, u: i64) -> Option<Saatlik> { if (-900..4500).contains(&(u - self.an)) { Some(self.simdi) } else { self.saat(u) } }
    /// Konumun yerel saati (0-23) ve günü.
    pub fn yerel_saat(&self, u: i64) -> i64 { (u + self.fark).div_euclid(3600).rem_euclid(24) }
    pub fn gun(&self, u: i64) -> Option<&Gun> { let t = (u + self.fark).div_euclid(86_400); self.gunler.iter().find(|g| g.tarih == t) }
    /// Şimdiden başlayarak n saat: ("Şimdi" / "18", değer).
    pub fn sirada(&self, u: i64, n: usize) -> Vec<(String, Saatlik)> { (0..n as i64).filter_map(|i| Some((if i == 0 && gok::kayma() == 0 { "Şimdi".into() } else { format!("{:02}", self.yerel_saat(u + i * 3600)) }, self.saat(u + i * 3600)?))).collect() }
    /// Önündeki 12 saatin yağışı, tek cümle.
    pub fn yagis_sozu(&self, u: i64) -> String {
        let l: Vec<(i64, Saatlik)> = (0..12).filter_map(|i| Some((self.yerel_saat(u + i * 3600), if i == 0 { self.anlik(u)? } else { self.saat(u + i * 3600)? }))).collect();
        let yagar = |s: &Saatlik| s.kod >= 51;
        let ne = |k: u16| match sahne(k) { Sahne::Kar => "kar", Sahne::Firtina => "fırtına", _ => "yağmur" };
        match l.first() {
            None => String::new(),
            Some((_, s)) if yagar(s) => l.iter().find(|x| !yagar(&x.1)).map_or("Yağış sürecek".into(), |x| format!("{:02}:00 sularında diniyor", x.0)),
            _ => l.iter().find(|x| yagar(&x.1)).map_or("Yağış beklenmiyor".into(), |x| format!("{:02}:00 sularında {}", x.0, ne(x.1.kod))),
        }
    }
}

// ---------- ağ (arka planda)
type Sonuc<T> = std::result::Result<T, Hata>;
struct Tutamac(*mut std::ffi::c_void);
impl Drop for Tutamac { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
/// HTTPS GET; bütünü en çok ~10 sn (Windows'un vekil sunucu ayarıyla).
fn indir_esz(sunucu: &str, yol: &str) -> Sonuc<String> {
    let bas = Instant::now();
    let t = |h: *mut std::ffi::c_void| if h.is_null() { Err(Hata::Baglanti) } else { Ok(Tutamac(h)) };
    let k = |_| Hata::Baglanti;
    unsafe {
        let o = t(WinHttpOpen(w!("Mozilla/5.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(o.0, 5000, 5000, 5000, 8000).map_err(k)?;
        let b = t(WinHttpConnect(o.0, &HSTRING::from(sunucu), 443, 0))?;
        let r = t(WinHttpOpenRequest(b.0, w!("GET"), &HSTRING::from(yol), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(k)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(k)?;
        let (mut kod, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut kod as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(k)?;
        if !(200..300).contains(&kod) { return Err(Hata::Sunucu) }
        let (mut v, mut p) = (Vec::new(), vec![0u8; 16 << 10]);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, p.as_mut_ptr() as _, p.len() as u32, &mut n).map_err(k)?;
            if n == 0 { return String::from_utf8(v).map_err(|_| Hata::Sunucu) }
            v.extend_from_slice(&p[..n as usize]);
            if v.len() > 4 << 20 || bas.elapsed() > Duration::from_secs(12) { return Err(Hata::Baglanti) }
        }
    }
}
fn yuzde_kodla(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn yuzde_coz(s: &str) -> String { let b = s.as_bytes(); let (mut v, mut i) = (vec![], 0); while i < b.len() { match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(k)) => { v.push(k); i += 3 } (k, _) => { v.push(k); i += 1 } } } String::from_utf8_lossy(&v).into_owned() }

fn sehir_coz(m: &str) -> Sonuc<(String, f64, f64)> { let j = J::coz(m).ok_or(Hata::Sunucu)?; let r = j.al("results").ogesi(0); let s = || Some((r.al("name").yazi()?.to_string(), r.al("latitude").sayi()?, r.al("longitude").sayi()?)); s().ok_or(Hata::SehirYok) }
fn sehir_ara_esz(ad: &str) -> Sonuc<(String, f64, f64)> { sehir_coz(&indir_esz("geocoding-api.open-meteo.com", &format!("/v1/search?count=1&language=tr&name={}", yuzde_kodla(ad)))?) }
fn yer_adi_coz(m: &str) -> Option<String> { let j = J::coz(m)?; ["city", "locality", "principalSubdivision"].iter().find_map(|a| j.al(a).yazi().filter(|s| !s.is_empty()).map(str::to_string)) }
/// Windows konum servisi; ~1 km'ye yuvarlanır. İzin yoksa Ok(None).
fn cihaz_esz() -> Sonuc<Option<(f64, f64)>> {
    if sinirli(Geolocator::RequestAccessAsync(), 15_000) != Some(GeolocationAccessStatus::Allowed) { return Ok(None) }
    let g = Geolocator::new().map_err(|_| Hata::Baglanti)?;
    let p = sinirli(g.GetGeopositionAsync(), 10_000).ok_or(Hata::Baglanti)?;
    let p = p.Coordinate().and_then(|c| c.Point()).and_then(|p| p.Position()).map_err(|_| Hata::Baglanti)?;
    let y = |v: f64| (v * 100.0).round() / 100.0;
    Ok(Some((y(p.Latitude), y(p.Longitude))))
}
fn simdi() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// Bilinen yer hâlâ geçerliyse o; taşınan dizüstü için cihaz konumu altı saatte bir tazelenir.
fn yer_bul_esz(sehir: &str, eski: Option<Yer>) -> Sonuc<Yer> {
    let t = simdi();
    let eski = eski.filter(|y| y.kaynak == sehir);
    if let Some(y) = eski.as_ref().filter(|y| if sehir.is_empty() { y.cihaz && y.ad != ADSIZ && (0..6 * 3600).contains(&(t - y.an)) } else { true }) { return Ok(y.clone()) }
    let kur = |(ad, enlem, boylam), cihaz| Yer { ad, enlem, boylam, kaynak: sehir.into(), cihaz, an: t };
    if !sehir.is_empty() { return Ok(kur(sehir_ara_esz(sehir)?, false)) }
    match cihaz_esz() {
        Ok(Some((e, b))) => {
            let ad = indir_esz("api.bigdatacloud.net", &format!("/data/reverse-geocode-client?localityLanguage=tr&latitude={e:.2}&longitude={b:.2}")).ok().and_then(|m| yer_adi_coz(&m)).unwrap_or(ADSIZ.into());
            Ok(kur((ad, e, b), true))
        }
        // servis o an yanıt vermedi: bilinen son yer İstanbul'dan iyidir
        Err(_) if eski.as_ref().is_some_and(|y| y.cihaz) => Ok(eski.unwrap()),
        _ => match eski { Some(y) if !y.cihaz => Ok(y), _ => Ok(kur(sehir_ara_esz("Istanbul")?, false)) },
    }
}
const ADSIZ: &str = "Konumum";
fn tahmin_yolu(y: &Yer) -> String { format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,cloud_cover&hourly=temperature_2m,weather_code,precipitation_probability,cloud_cover&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,wind_speed_10m_max,wind_direction_10m_dominant,sunrise,sunset&timezone=auto&past_days=1&forecast_days=14", y.enlem, y.boylam) }
fn getir_esz(sehir: &str, eski: Option<Yer>) -> Sonuc<Hava> {
    let yer = yer_bul_esz(sehir, eski)?;
    let m = indir_esz("api.open-meteo.com", &tahmin_yolu(&yer))?;
    let h = Hava::coz(&m).ok_or(Hata::Sunucu)?;
    ayar::yaz(DOSYA, &format!("{};{};{};{};{};{}\n{m}", yer.enlem, yer.boylam, yer.cihaz as u8, yer.an, yuzde_kodla(sehir), yuzde_kodla(&yer.ad)));
    Ok(Hava { yer, ..h })
}
const DOSYA: &str = "hava.txt";
/// Son indirilen tahmin: açılışta ağ gelmeden, çevrimdışıyken de gösterilir.
fn sakla_oku(m: &str) -> Option<Hava> {
    let (b, j) = m.split_once('\n')?;
    let p: Vec<&str> = b.trim().split(';').collect();
    let [e, by, c, an, k, ad] = p[..] else { return None };
    Some(Hava { yer: Yer { ad: yuzde_coz(ad), enlem: e.parse().ok()?, boylam: by.parse().ok()?, kaynak: yuzde_coz(k), cihaz: c == "1", an: an.parse().ok()? }, ..Hava::coz(j)? })
}

/// Kayıtlı tahminden (konum, şu anki bulut): öbür süreçlerin ışığı da masanınkiyle aynı olsun.
pub fn sakli_gok() -> Option<((f64, f64), f32)> { let h = sakla_oku(&ayar::oku(DOSYA)?)?; Some(((h.yer.enlem, h.yer.boylam), h.anlik(gok::unix()).map_or(0.0, |s| s.bulut))) }

// ---------- arayüz tarafı
#[derive(Default)]
struct Durum { hava: Option<Rc<Hava>>, hata: Option<Hata>, suruyor: bool, /** şehir değişti: süren isteğin sonucu geçersiz */ eskidi: bool, kez: usize, zamanlayici: usize, son: i64, sehir: String, bulut: Option<f32> }
thread_local! { static D: RefCell<Durum> = RefCell::default(); }
fn ile<R>(f: impl FnOnce(&mut Durum) -> R) -> R { D.with(|d| f(&mut d.borrow_mut())) }
/// Elde ne varsa: (veri, son hata, şu an indiriliyor mu).
pub fn al() -> (Option<Rc<Hava>>, Option<Hata>, bool) { ile(|d| (d.hava.clone(), d.hata, d.suruyor)) }
/// Göğe masanın saatindeki bulutu verir; değiştiyse ışık yeniden hesaplanır.
pub fn goge_ver() {
    let Some(h) = al().0 else { return };
    let b = h.anlik(gok::unix()).map_or(0.0, |s| s.bulut);
    let k = (h.yer.enlem, h.yer.boylam);
    if ile(|d| d.bulut.replace(b)) != Some(b) || gok::konum() != k { gok::kur(k, b); ayarlar::uygula() }
}
pub fn koy(s: Sonuc<Hava>) {
    ile(|d| match s { Ok(h) => (d.hava, d.hata, d.bulut) = (Some(Rc::new(h)), None, None), Err(e) => d.hata = Some(e) });
    goge_ver();
    birazdan(super::yerlestir);
    hepsini_yenile();
}
#[cfg(test)] pub fn sifirla() { ile(|d| *d = Durum::default()) }
pub fn basla() {
    if sinamada() { return }
    is_sonra(|| ayar::oku(DOSYA).and_then(|m| sakla_oku(&m)), |h| { if let Some(h) = h.filter(|h| h.yer.kaynak == ayarlar::al().sehir.trim()) { if al().0.is_none() { koy(Ok(h)) } } yenile() });
    ayarlar::dinle(|_| birazdan(sehir_denetle));
    sistem_dinle(|o| if matches!(o, SistemOlay::Uyandi | SistemOlay::Gorunurluk) { sonra(5000, || if simdi() - ile(|d| d.son) > 1800 { yenile() }); });
}
/// Ayardaki şehir en son sorulan değilse yeniden sor.
fn sehir_denetle() { let s = ayarlar::al().sehir.trim().to_string(); if ile(|d| { let y = d.sehir != s; if y { (d.eskidi, d.kez) = (d.suruyor, 0) } y }) { yenile() } }
/// Şimdi indir; sonra kendini zamanlar: başarıda 30 dk, hatada artan aralarla.
pub fn yenile() {
    if sinamada() || ile(|d| std::mem::replace(&mut d.suruyor, true)) { return }
    let (s, y) = (ayarlar::al().sehir.trim().to_string(), al().0.map(|h| h.yer.clone()));
    ile(|d| { (d.son, d.eskidi) = (simdi(), false); d.sehir.clone_from(&s) });
    is_sonra(move || getir_esz(&s, y), |r| {
        let (eskidi, eski) = ile(|d| { d.suruyor = false; let e = std::mem::take(&mut d.eskidi); (e, d.zamanlayici) });
        sonra_iptal(eski);
        if eskidi { return yenile() }
        let dk = match &r { Ok(_) => { ile(|d| d.kez = 0); 30 } Err(_) => ile(|d| { d.kez += 1; [1, 2, 5, 15, 30][(d.kez - 1).min(4)] }) };
        koy(r);
        // kapalı ekranda sorulmaz; ekran açılınca `Gorunurluk` yakalar
        let no = sonra(dk * 60_000, || if dongu::ekran_acik() && !dongu::oturum_kilitli() { yenile() });
        ile(|d| d.zamanlayici = no);
    });
}

#[cfg(test)]
pub mod sinama {
    use super::*;
    pub const ORNEK: &str = r#"{"current":{"time":"2026-12-19T15:15","temperature_2m":12.4,"weather_code":61},"hourly":{"time":["2026-12-19T14:00","2026-12-19T15:00","2026-12-19T16:00","2026-12-19T17:00"],"temperature_2m":[13.0,12.0,11.0,10.0]},"daily":{"time":["2026-12-19","2026-12-20"],"weather_code":[61,3],"temperature_2m_max":[14.2,10.0],"temperature_2m_min":[8.1,4.5],"precipitation_probability_max":[80,null]}}"#;
    #[test] fn eski_ornek() {
        let h = Hava::coz(ORNEK).unwrap();
        let u = h.an;
        assert_eq!((h.simdi.sicaklik, h.gunler[0].en_cok, h.gunler[0].en_az, h.gunler[0].yagis), (12.4, 14.2, 8.1, 80));
        let l = h.sirada(u, 5); assert_eq!(l.iter().map(|x| (x.0.as_str(), x.1.sicaklik)).collect::<Vec<_>>(), [("Şimdi", 12.0), ("16", 11.0), ("17", 10.0)]);
        let g = &h.gunler[1]; assert_eq!((h.gunler.len(), gunden(g.tarih), g.kod, g.en_az, g.en_cok, g.yagis), (2, (2026, 12, 20), 3, 4.5, 10.0, 0));
        assert_eq!((durum_adi(61), durum_adi(0)), ("Yağmurlu", "Açık"));
    }
    #[test] fn bozuk_veri() {
        for m in ["", "{}", "[]", "{\"current\":null}", "<html>", r#"{"current":{"time":"x","temperature_2m":1,"weather_code":1}}"#] { assert!(Hava::coz(m).is_none(), "{m}") }
        // eksik saat ve gün atlanır, gerisi okunur; geçmiş gün listeye girmez
        let h = Hava::coz(r#"{"utc_offset_seconds":10800,"current":{"time":"2026-12-19T15:15","temperature_2m":-0.4,"weather_code":3,"cloud_cover":80},"hourly":{"time":["2026-12-19T15:00","2026-12-19T16:00"],"temperature_2m":[null,3]},"daily":{"time":["2026-12-18","2026-12-19","2026-12-20"],"weather_code":[1,2,3],"temperature_2m_max":[1,2,null],"temperature_2m_min":[0,1,2],"sunrise":["2026-12-18T08:22","2026-12-19T08:23","2026-12-20T08:23"]}}"#).unwrap();
        assert_eq!((h.gunler.len(), h.gunler[0].kod, h.saat(h.an), h.saat(h.an + 3600).map(|s| s.sicaklik)), (1, 2, None, Some(3.0)));
        assert_eq!(gok::saat_yaz(0).len(), 5); assert_eq!((h.gunler[0].dogus.unwrap() + h.fark) % 86_400, 8 * 3600 + 23 * 60);
        assert_eq!((h.yerel_saat(h.an), derece(h.simdi.sicaklik)), (15, "0°".into()));
    }
    #[test] fn yazilar() {
        assert_eq!([12.5, 13.5, 1.5, 0.5, -0.4, -3.6].map(derece), ["12°", "14°", "2°", "0°", "0°", "-4°"]);
        assert_eq!(tarih_yazisi(gune(2026, 12, 21)), "Pazartesi, 21 Aralık");
        for (y, m, g) in [(1970, 1, 1), (2000, 2, 29), (2024, 12, 31), (2026, 3, 1)] { let d = gune(y, m, g); assert_eq!(gunden(d), (y, m as u32, g as u32)) }
        assert_eq!(gune(1970, 1, 1), 0);
        assert_eq!((yon_adi(0.0), yon_adi(350.0), yon_adi(225.0)), ("kuzeyden", "kuzeyden", "güneybatıdan"));
        assert_eq!((yuzde_kodla("İzmir "), yuzde_coz("%C4%B0zmir%20")), ("%C4%B0zmir%20".into(), "İzmir ".into())); assert_eq!(yuzde_coz("%C4%B0%zz%"), "İ%zz%");
        for k in 0..=99 { let _ = (durum_adi(k), sahne(k), hava_simgesi(k, true), hava_simgesi(k, false)); }
        assert_eq!([sahne(1), sahne(3), sahne(45), sahne(53), sahne(75), sahne(86), sahne(82), sahne(99)], [Sahne::Acik, Sahne::Bulut, Sahne::Sis, Sahne::Yagmur, Sahne::Kar, Sahne::Kar, Sahne::Yagmur, Sahne::Firtina]);
    }
    #[test] fn yerler() {
        assert_eq!(sehir_coz(r#"{"results":[{"name":"İzmir","latitude":38.41273,"longitude":27.13838}]}"#), Ok(("İzmir".into(), 38.41273, 27.13838)));
        assert_eq!(sehir_coz(r#"{"generationtime_ms":0.5}"#), Err(Hata::SehirYok)); assert_eq!(sehir_coz("bozuk"), Err(Hata::Sunucu));
        assert_eq!(yer_adi_coz(r#"{"city":"","locality":"Kadıköy"}"#).as_deref(), Some("Kadıköy")); assert_eq!(yer_adi_coz("{}"), None);
        let y = Yer { ad: "İzmir; Konak".into(), enlem: 38.41, boylam: 27.14, kaynak: "izmir".into(), cihaz: false, an: 5 };
        let m = format!("{};{};{};{};{};{}\n{ORNEK}", y.enlem, y.boylam, 0, y.an, yuzde_kodla(&y.kaynak), yuzde_kodla(&y.ad));
        assert_eq!(sakla_oku(&m).unwrap().yer, y); assert!(sakla_oku("bozuk\n{}").is_none() && sakla_oku("").is_none());
        // bilinen şehir yeniden aranmaz (ağa çıkılmaz)
        assert_eq!(yer_bul_esz("izmir", Some(y.clone())), Ok(y));
    }
    #[test] fn yagis_cumlesi() {
        let kur = |kodlar: &[u16]| { let s = |k| Saatlik { kod: k, ..Default::default() }; Hava { an: 0, bas: 0, simdi: s(kodlar[0]), saatler: kodlar.iter().map(|k| Some(s(*k))).collect(), ..Default::default() } };
        assert_eq!(kur(&[1; 14]).yagis_sozu(0), "Yağış beklenmiyor"); assert_eq!(kur(&[1, 2, 61, 61, 3]).yagis_sozu(0), "02:00 sularında yağmur"); assert_eq!(kur(&[1, 71]).yagis_sozu(0), "01:00 sularında kar");
        assert_eq!(kur(&[63, 61, 3, 3]).yagis_sozu(0), "02:00 sularında diniyor"); assert_eq!(kur(&[63; 14]).yagis_sozu(0), "Yağış sürecek");
    }
    /// Tek canlı sınama: ağ gerekir, konum sorulmaz.
    #[test] #[ignore] fn canli() { let y = sehir_ara_esz("Istanbul").unwrap(); let y = Yer { ad: y.0, enlem: y.1, boylam: y.2, ..Default::default() }; let m = indir_esz("api.open-meteo.com", &tahmin_yolu(&y)).unwrap(); let h = Hava::coz(&m).unwrap(); println!("{} gün, {} saat, {} bayt", h.gunler.len(), h.saatler.iter().flatten().count(), m.len()); assert_eq!(h.gunler.len(), 14); assert!(h.saat(simdi()).is_some() && h.gunler.iter().all(|g| g.dogus.is_some() && g.yon.is_some())); assert_eq!(indir_esz("api.open-meteo.com", "/v1/yok"), Err(Hata::Sunucu)); assert_eq!(sehir_ara_esz("qqxxzzqq"), Err(Hata::SehirYok)); }
}
