//! Hava verisi: konum, Open-Meteo tahmini, diskteki son kopya. Ağ arka planda; arayüz yalnız hazır veriyi okur.
//! Dışarıya giden tek bilgi ~1 km'ye yuvarlanmış konum ya da kullanıcının yazdığı şehir adıdır. Konum izni yoksa yer adı servisi
//! şehri isteğin geldiği internet adresinden söyler; ona ayrıca bir bilgi gönderilmez.
use super::json::J;
use crate::{ayarlar, cekirdek::*, gok, sistem::medya::sinirli};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};
use windows::{Devices::Geolocation::*, Security::Authorization::AppCapabilityAccess::*, Win32::Networking::WinHttp::*, core::*};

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
        let fark = j.al("utc_offset_seconds").sayi().unwrap_or(0.0).clamp(-64_800.0, 64_800.0) as i64;
        let s = j.al("current");
        let mut simdi = Saatlik { sicaklik: s.al("temperature_2m").sayi()? as f32, kod: s.al("weather_code").sayi()? as u16, yagis: 0, bulut: (s.al("cloud_cover").sayi().unwrap_or(0.0) as f32 / 100.0).clamp(0.0, 1.0) };
        if let Some(k) = std::env::var("KABUK_HAVA").ok().and_then(|k| k.parse().ok()) { simdi.kod = k }
        let suan = tarih(s.al("time").yazi()?)?;
        let h = j.al("hourly");
        let say = |o: &J, ad: &str, i: usize| o.al(ad).ogesi(i).sayi().map(|v| v as f32);
        let bas = h.al("time").ogesi(0).yazi().and_then(tarih).unwrap_or(0) - fark;
        let saatler = (0..h.al("time").boy()).map(|i| Some(Saatlik { sicaklik: say(h, "temperature_2m", i)?, kod: say(h, "weather_code", i).unwrap_or(simdi.kod as f32) as u16, yagis: say(h, "precipitation_probability", i).unwrap_or(0.0) as u8, bulut: (say(h, "cloud_cover", i).unwrap_or(0.0) / 100.0).clamp(0.0, 1.0) })).collect();
        let g = j.al("daily");
        let an = |ad: &str, i: usize| g.al(ad).ogesi(i).yazi().and_then(tarih).map(|t| t - fark);
        let gunler = (0..g.al("time").boy()).filter_map(|i| {
            let t = tarih(g.al("time").ogesi(i).yazi()?)? / 86_400;
            Some(Gun { tarih: t, kod: say(g, "weather_code", i)? as u16, en_az: say(g, "temperature_2m_min", i)?, en_cok: say(g, "temperature_2m_max", i)?, yagis: say(g, "precipitation_probability_max", i).unwrap_or(0.0) as u8, miktar: say(g, "precipitation_sum", i).unwrap_or(0.0), ruzgar: say(g, "wind_speed_10m_max", i).unwrap_or(0.0), yon: say(g, "wind_direction_10m_dominant", i), dogus: an("sunrise", i), batis: an("sunset", i) })
        }).filter(|g| g.tarih >= suan / 86_400).take(16).collect();
        Some(Hava { yer: Yer::default(), an: suan - fark, fark, simdi, bas, saatler, gunler })
    }
    pub fn saat(&self, u: i64) -> Option<Saatlik> { usize::try_from((u - self.bas).div_euclid(3600)).ok().and_then(|i| *self.saatler.get(i)?) }
    /// O andaki hava: ölçüm tazeyse ölçüm, değilse o saatin tahmini.
    pub fn anlik(&self, u: i64) -> Option<Saatlik> { if (-900..4500).contains(&(u - self.an)) { Some(self.simdi) } else { self.saat(u) } }
    /// Konumun yerel saati (0-23) ve günü.
    pub fn yerel_saat(&self, u: i64) -> i64 { (u + self.fark).div_euclid(3600).rem_euclid(24) }
    /// `u` anının gününden başlayan günler: gece yarısından sonra, yeni veri gelmeden de dün "Bugün" diye gösterilmez.
    pub fn gunler_den(&self, u: i64) -> &[Gun] { let t = (u + self.fark).div_euclid(86_400); &self.gunler[self.gunler.iter().position(|g| g.tarih >= t).unwrap_or(self.gunler.len())..] }
    pub fn gun(&self, u: i64) -> Option<&Gun> { let t = (u + self.fark).div_euclid(86_400); self.gunler.iter().find(|g| g.tarih == t) }
    /// Şimdiden başlayarak n saat: ("Şimdi" / "18", değer).
    pub fn sirada(&self, u: i64, n: usize) -> Vec<(String, Saatlik)> { (0..n as i64).filter_map(|i| Some((if i == 0 && gok::kayma() == 0 { "Şimdi".into() } else { format!("{:02}", self.yerel_saat(u + i * 3600)) }, if i == 0 { self.anlik(u)? } else { self.saat(u + i * 3600)? }))).collect() }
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
fn yer_adi_esz(ek: &str) -> Option<String> { indir_esz("api.bigdatacloud.net", &format!("/data/reverse-geocode-client?localityLanguage=tr{ek}")).ok() }
fn yuvarla(v: f64) -> f64 { (v * 100.0).round() / 100.0 }
/// Koordinatsız sorulan yer: servis, isteğin geldiği internet adresinin şehrini söyler.
fn ag_yeri_coz(m: &str) -> Option<(String, f64, f64)> { let j = J::coz(m)?; Some((yer_adi_coz(m)?, yuvarla(j.al("latitude").sayi()?), yuvarla(j.al("longitude").sayi()?))) }
/// Konum izni verilmiş mi; soru açtırmaz.
fn izinli() -> bool { AppCapability::Create(h!("location")).and_then(|k| k.CheckAccess()).is_ok_and(|d| d == AppCapabilityAccessStatus::Allowed) }
/// Windows konum servisi; ~1 km'ye yuvarlanır. İzin yoksa Ok(None): burada istenmez, çünkü Windows 11'in izin sorusu bütün ekranı karartıp
/// ilk açılıştaki görev çubuğu sorusunu örtüyor. İzni `konum_iste` ister.
fn cihaz_esz() -> Sonuc<Option<(f64, f64)>> {
    if !izinli() { return Ok(None) }
    let g = Geolocator::new().map_err(|_| Hata::Baglanti)?;
    let p = sinirli(g.GetGeopositionAsync(), 10_000).ok_or(Hata::Baglanti)?;
    let p = p.Coordinate().and_then(|c| c.Point()).and_then(|p| p.Position()).map_err(|_| Hata::Baglanti)?;
    Ok(Some((yuvarla(p.Latitude), yuvarla(p.Longitude))))
}
fn simdi() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// Bilinen yer hâlâ geçerliyse o; taşınan dizüstü için konum altı saatte bir, izin yeni verildiyse hemen tazelenir.
fn yer_bul_esz(sehir: &str, eski: Option<Yer>) -> Sonuc<Yer> {
    let t = simdi();
    let eski = eski.filter(|y| y.kaynak == sehir);
    if let Some(y) = eski.as_ref().filter(|y| !sehir.is_empty() || y.ad != ADSIZ && (0..6 * 3600).contains(&(t - y.an)) && (y.cihaz || !izinli())) { return Ok(y.clone()) }
    let kur = |(ad, enlem, boylam), cihaz| Yer { ad, enlem, boylam, kaynak: sehir.into(), cihaz, an: t };
    if !sehir.is_empty() { return Ok(kur(sehir_ara_esz(sehir)?, false)) }
    match cihaz_esz() {
        Ok(Some((e, b))) => {
            let ad = yer_adi_esz(&format!("&latitude={e:.2}&longitude={b:.2}")).and_then(|m| yer_adi_coz(&m)).unwrap_or(ADSIZ.into());
            Ok(kur((ad, e, b), true))
        }
        // servis o an yanıt vermedi: bilinen son yer İstanbul'dan iyidir
        Err(_) if eski.as_ref().is_some_and(|y| y.cihaz) => Ok(eski.unwrap()),
        _ => match (yer_adi_esz("").and_then(|m| ag_yeri_coz(&m)), eski) {
            (Some(y), _) => Ok(kur(y, false)),
            (None, Some(y)) if !y.cihaz => Ok(y),
            _ => Ok(Yer { an: 0, ..kur(sehir_ara_esz("Istanbul")?, false) }), // an 0: sıradaki yenilemede yeniden denenir
        },
    }
}
const ADSIZ: &str = "Konumum";
fn tahmin_yolu(y: &Yer) -> String { format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,cloud_cover&hourly=temperature_2m,weather_code,precipitation_probability,cloud_cover&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,precipitation_sum,wind_speed_10m_max,wind_direction_10m_dominant,sunrise,sunset&timezone=auto&past_days=1&forecast_days=14", y.enlem, y.boylam) }
fn getir_esz(sehir: &str, eski: Option<Yer>) -> Sonuc<Hava> {
    let yer = yer_bul_esz(sehir, eski)?;
    let m = indir_esz("api.open-meteo.com", &tahmin_yolu(&yer))?;
    let h = Hava::coz(&m).ok_or(Hata::Sunucu)?;
    ayar::yaz_dosya(&ayar::yerel_yol(DOSYA), format!("{};{};{};{};{};{}\n{m}", yer.enlem, yer.boylam, yer.cihaz as u8, yer.an, yuzde_kodla(sehir), yuzde_kodla(&yer.ad)).as_bytes());
    Ok(Hava { yer, ..h })
}
const DOSYA: &str = "hava.txt";
/// Son indirilen tahmin: açılışta ağ gelmeden, çevrimdışıyken de gösterilir.
fn sakla_oku(m: &str) -> Option<Hava> {
    let (b, j) = m.split_once('\n')?;
    let p: Vec<&str> = b.trim().split(';').collect();
    let [e, by, c, an, k, ad] = p[..] else { return None };
    let sayi = |m: &str, en: f64| m.parse::<f64>().ok().filter(|v| v.abs() <= en);
    Some(Hava { yer: Yer { ad: yuzde_coz(ad), enlem: sayi(e, 90.0)?, boylam: sayi(by, 180.0)?, kaynak: yuzde_coz(k), cihaz: c == "1", an: an.parse().ok()? }, ..Hava::coz(j)? })
}

/// Kayıtlı tahminden (konum, şu anki bulut): öbür süreçlerin ışığı da masanınkiyle aynı olsun.
/// Kabuk sürecinde okunan veri de saklanır (ayarlar bu çağrıdan önce yüklenmiştir): hava kartı ilk karesinde doludur, sonradan büyümez.
pub fn sakli_gok() -> Option<((f64, f64), f32)> { sakli().map(sakliyi_al) }
fn sakliyi_al(h: Hava) -> ((f64, f64), f32) {
    let s = ((h.yer.enlem, h.yer.boylam), h.anlik(gok::unix()).map_or(0.0, |s| s.bulut));
    if h.yer.kaynak == ayarlar::al().sehir.trim() { ile(|d| if d.hava.is_none() { (d.hava, d.gok) = (Some(Rc::new(h)), Some(s)) }) }
    s
}
fn sakli() -> Option<Hava> { match ayar::oku_dosya(&ayar::yerel_yol(DOSYA)) { ayar::Okuma::Metin(m) => sakla_oku(&m), _ => None } }

// ---------- arayüz tarafı
#[derive(Default)]
struct Durum { hava: Option<Rc<Hava>>, hata: Option<Hata>, suruyor: bool, /** şehir değişti: süren isteğin sonucu geçersiz */ eskidi: bool, kez: usize, zamanlayici: usize, /** sıradaki yenilemenin vakti (Unix sn) */ vade: i64, sehir: String, /** göğe en son verilen konum ve bulut; süren geçişin numarası */ gok: Option<((f64, f64), f32)>, gok_no: u32 }
thread_local! { static D: RefCell<Durum> = RefCell::default(); }
fn ile<R>(f: impl FnOnce(&mut Durum) -> R) -> R { D.with(|d| f(&mut d.borrow_mut())) }
/// Elde ne varsa: (veri, son hata, şu an indiriliyor mu).
pub fn al() -> (Option<Rc<Hava>>, Option<Hata>, bool) { ile(|d| (d.hava.clone(), d.hata, d.suruyor)) }
/// Şehir yazılmamışken gösterilen yer ve onu Windows'un bildirip bildirmediği (bildirmiyorsa İstanbul). Ayarlar penceresi için.
pub fn yer() -> Option<(String, bool)> { al().0.filter(|h| h.yer.kaynak.is_empty()).map(|h| (h.yer.ad.clone(), h.yer.cihaz)) }
/// Göğe masanın saatindeki bulutu verir; değiştiyse ışık yeniden hesaplanır.
pub fn goge_ver() { goge(!pencere::canlandirma_kapali()) }
/// Yer değişince (ilk açılışta konum sonradan gelir) güneş ve vurgu rengi oraya sıçramaz: 400 ms'de, aradaki yerlerden geçerek varır.
fn goge(canli: bool) {
    let Some(h) = al().0 else { return };
    let (k, b) = ((h.yer.enlem, h.yer.boylam), h.anlik(gok::unix()).map_or(0.0, |s| s.bulut));
    if ile(|d| d.gok.replace((k, b))) == Some((k, b)) { return }
    let (e, no) = (gok::konum(), ile(|d| { d.gok_no += 1; d.gok_no }));
    fn adim(i: u32, no: u32, e: (f64, f64), k: (f64, f64), b: f32) {
        if ile(|d| d.gok_no) != no { return }
        let t = i as f64 / 8.0;
        gok::kur(if i >= 8 { k } else { (e.0 + (k.0 - e.0) * t, e.1 + (k.1 - e.1) * t) }, b);
        ayarlar::uygula();
        if i < 8 { sonra(50, move || adim(i + 1, no, e, k, b)); }
    }
    adim(if canli && e != k { 1 } else { 8 }, no, e, k, b)
}
pub fn koy(s: Sonuc<Hava>) {
    ile(|d| match s { Ok(h) => (d.hava, d.hata, d.gok) = (Some(Rc::new(h)), None, None), Err(e) => d.hata = Some(e) });
    goge_ver();
    birazdan(super::yerlestir);
    hepsini_yenile();
}
#[cfg(test)] pub fn sifirla() { ile(|d| *d = Durum::default()) }
pub fn basla() {
    if sinamada() { return }
    // çoğu zaman `sakli_gok` açılışta okumuştur
    if al().0.is_some() { yenile() } else { is_sonra(sakli, |h| { if let Some(h) = h.filter(|h| h.yer.kaynak == ayarlar::al().sehir.trim()) { if al().0.is_none() { koy(Ok(h)) } } yenile() }) }
    ayarlar::dinle(|_| birazdan(sehir_denetle));
    // ekran kapalıyken ya da kilitliyken atlanan yenileme (hatadan sonraki erken deneme de) dönüşte yapılır; ağ birkaç saniyede gelir
    sistem_dinle(|o| if matches!(o, SistemOlay::Uyandi | SistemOlay::Gorunurluk) && gecikti() { sonra(5000, || if gecikti() { yenile() }); });
}
/// Ayardaki şehir en son sorulan değilse yeniden sor.
fn sehir_denetle() { let s = ayarlar::al().sehir.trim().to_string(); if ile(|d| { let y = d.sehir != s; if y { (d.eskidi, d.kez) = (d.suruyor, 0) } y }) { yenile() } }
fn gecikti() -> bool { dongu::ekran_acik() && !dongu::oturum_kilitli() && ile(|d| !d.suruyor && d.vade != 0 && simdi() >= d.vade) }
/// Hatadan sonraki bekleme (sn): oturum açılırken ağ birkaç saniye geç gelir; servis "yavaşla" dediyse ilk adım atlanır; bulunamayan şehir yeniden sorulmaz.
fn ara(kez: usize, h: Hata) -> u32 { if h == Hata::SehirYok { 1800 } else { [15, 60, 300, 900, 1800][(kez - 1 + (h == Hata::Sunucu) as usize).min(4)] } }
/// Konum iznini ister (yalnız ayarlardaki düğme çağırır). Daha önce reddedildiyse Windows yeniden sormaz: ayar sayfası açılır.
pub fn konum_iste() {
    if sinamada() { return }
    is_sonra(|| sinirli(Geolocator::RequestAccessAsync(), 120_000) == Some(GeolocationAccessStatus::Allowed), |o| if o { yenile() } else { crate::sistem::calistir::ac("ms-settings:privacy-location", |_| {}) });
}
/// Şimdi indir; sonra kendini zamanlar: başarıda 30 dk, hatada artan aralarla.
pub fn yenile() {
    if sinamada() || ile(|d| std::mem::replace(&mut d.suruyor, true)) { return }
    let (s, y) = (ayarlar::al().sehir.trim().to_string(), al().0.map(|h| h.yer.clone()));
    ile(|d| { d.eskidi = false; d.sehir.clone_from(&s) });
    // işçi çökerse sonuç hiç gelmez, `suruyor` açık kalır ve hava bir daha yenilenmezdi
    is_sonra(move || std::panic::catch_unwind(move || getir_esz(&s, y)).unwrap_or(Err(Hata::Sunucu)), |r| {
        let (eskidi, eski) = ile(|d| { d.suruyor = false; let e = std::mem::take(&mut d.eskidi); (e, d.zamanlayici) });
        sonra_iptal(eski);
        if eskidi { return yenile() }
        let sn = match &r { Ok(_) => { ile(|d| d.kez = 0); 1800 } Err(h) => ile(|d| { d.kez += 1; ara(d.kez, *h) }) };
        koy(r);
        // kapalı ekranda sorulmaz; ekran açılınca `Gorunurluk` yakalar
        let no = sonra(sn * 1000, || if dongu::ekran_acik() && !dongu::oturum_kilitli() { yenile() });
        ile(|d| (d.zamanlayici, d.vade) = (no, simdi() + sn as i64));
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
        let l = h.sirada(u, 5); assert_eq!(l.iter().map(|x| (x.0.as_str(), x.1.sicaklik)).collect::<Vec<_>>(), [("Şimdi", 12.4), ("16", 11.0), ("17", 10.0)]);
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
        assert_eq!(ag_yeri_coz(r#"{"latitude":38.4189,"lookupSource":"ip geolocation","longitude":27.1287,"city":"İzmir"}"#), Some(("İzmir".into(), 38.42, 27.13))); assert_eq!(ag_yeri_coz(r#"{"city":"İzmir"}"#), None);
        // bilinen şehir yeniden aranmaz (ağa çıkılmaz)
        assert_eq!(yer_bul_esz("izmir", Some(y.clone())), Ok(y));
    }
    #[test] fn yagis_cumlesi() {
        let kur = |kodlar: &[u16]| { let s = |k| Saatlik { kod: k, ..Default::default() }; Hava { an: 0, bas: 0, simdi: s(kodlar[0]), saatler: kodlar.iter().map(|k| Some(s(*k))).collect(), ..Default::default() } };
        assert_eq!(kur(&[1; 14]).yagis_sozu(0), "Yağış beklenmiyor"); assert_eq!(kur(&[1, 2, 61, 61, 3]).yagis_sozu(0), "02:00 sularında yağmur"); assert_eq!(kur(&[1, 71]).yagis_sozu(0), "01:00 sularında kar");
        assert_eq!(kur(&[63, 61, 3, 3]).yagis_sozu(0), "02:00 sularında diniyor"); assert_eq!(kur(&[63; 14]).yagis_sozu(0), "Yağış sürecek");
    }
    #[test] fn dusman_veri() {
        // saat farkı, bulut, gün sayısı sınırlanır; sonsuz sıcaklık veri sayılmaz; hiçbiri çökertmez
        let gunler: Vec<String> = (1..=28).map(|g| format!("\"2026-02-{g:02}\"")).collect();
        let m = format!(r#"{{"utc_offset_seconds":-1e300,"current":{{"time":"2026-02-01T00:00","temperature_2m":5,"weather_code":99999,"cloud_cover":900}},"hourly":{{"time":["2026-02-01T00:00"],"temperature_2m":[1],"cloud_cover":[-50]}},"daily":{{"time":[{}],"weather_code":[{}],"temperature_2m_max":[{}],"temperature_2m_min":[{}]}}}}"#, gunler.join(","), ["1"; 28].join(","), ["9"; 28].join(","), ["1"; 28].join(","));
        let h = Hava::coz(&m).unwrap();
        assert_eq!((h.fark, h.simdi.bulut, h.saat(h.bas).unwrap().bulut, h.gunler.len(), h.simdi.kod), (-64_800, 1.0, 0.0, 16, u16::MAX));
        assert!(Hava::coz(&m.replace("\"temperature_2m\":5", "\"temperature_2m\":1e999")).is_none());
        for u in [i64::MIN / 4, -1, 0, h.an, i64::MAX / 4] { let _ = (h.anlik(u), h.sirada(u, 6), h.yagis_sozu(u), h.gun(u), h.gunler_den(u).len(), h.yerel_saat(u)); }
        for m in ["2026", "2026-13-99T99:99", "ğğğğ-ğğ-ğğ", "9999-99-99", "-999-01-01"] { let _ = tarih(m); }
        // bozuk önbellek: konumu sayı olmayan (NaN gökte bitmeyen yenilemeye yol açardı), alanı eksik, ikili çöp
        for b in ["NaN;28;0;5;;x", "41;inf;0;5;;x", "91;28;0;5;;x", "41;28;0", "41;28;0;5;;x;fazla", ";;;;;", "\0\0\0"] { assert!(sakla_oku(&format!("{b}\n{ORNEK}")).is_none(), "{b}") }
        assert!(sakla_oku(&format!("41;28;1;5;;x\n{}", &ORNEK[..ORNEK.len() / 2])).is_none(), "yarım yazılmış dosya");
    }
    #[test] fn simdi_tek_deger() {
        // büyük sıcaklık ölçümdür; yanındaki "Şimdi" sütunu saatlik tahmini gösterip onunla çelişmesin (6° / Şimdi 7°)
        let mut h = Hava::coz(ORNEK).unwrap(); h.simdi.sicaklik += 0.9;
        assert_eq!(h.sirada(h.an, 6).first().map(|x| x.1.sicaklik), h.anlik(h.an).map(|s| s.sicaklik)); assert_ne!(h.saat(h.an).map(|s| s.sicaklik), Some(h.simdi.sicaklik));
    }
    #[test] fn gece_yarisi() {
        // veri 19 Aralık 15:15'te alındı; gece yarısından sonra ilk gün 20 Aralık'tır, günler tükenince liste boşalır
        let h = Hava::coz(ORNEK).unwrap();
        let gun = |u: i64| h.gunler_den(u).first().map(|g| gunden(g.tarih).2);
        assert_eq!((gun(h.an), gun(h.an + 8 * 3600), gun(h.an + 9 * 3600), gun(h.an + 40 * 3600)), (Some(19), Some(19), Some(20), None));
    }
    #[test] fn yenileme_araligi() {
        // oturum açılırken ağ geç gelir: ilk denemeler sık, sonra seyrek; servis hatasında daha sabırlı; olmayan şehir yeniden sorulmaz
        assert_eq!([1, 2, 3, 4, 5, 9].map(|k| ara(k, Hata::Baglanti)), [15, 60, 300, 900, 1800, 1800]);
        assert_eq!((ara(1, Hata::Sunucu), ara(7, Hata::Sunucu), ara(1, Hata::SehirYok)), (60, 1800, 1800));
        // ekran kapalıyken atlanan deneme: vakti geçtiyse dönüşte yapılır, süren istek varken ya da vakti gelmemişken yapılmaz
        sifirla(); assert!(!gecikti(), "ilk istek daha bitmedi");
        ile(|d| d.vade = simdi() - 1); assert!(gecikti());
        ile(|d| d.suruyor = true); assert!(!gecikti());
        ile(|d| (d.suruyor, d.vade) = (false, simdi() + 60)); assert!(!gecikti());
        sifirla();
    }
    #[test] fn konum_gecisi() {
        crate::cekirdek::sinama_baslat();
        let ver = |e: f64, b: f64, canli: bool| { let mut h = Hava::coz(ORNEK).unwrap(); (h.yer.enlem, h.yer.boylam) = (e, b); ile(|d| (d.hava, d.gok) = (Some(Rc::new(h)), None)); goge(canli) };
        sifirla(); gok::kur((41.0, 29.0), 0.0);
        // konum sonradan gelince gök oraya sıçramaz: sekiz adımda varır ve durur
        ver(39.0, 43.0, true); let ilk = gok::konum(); assert!((ilk.1 - 29.0).abs() < 2.0 && ilk != (41.0, 29.0), "{ilk:?}");
        let mut once = ilk.1; for _ in 0..7 { dongu::zaman_ileri(50.0); dongu::pompala(0); let y = gok::konum().1; assert!(y > once && y - once < 2.0); once = y }
        assert_eq!(gok::konum(), (39.0, 43.0)); goge(true); dongu::zaman_ileri(200.0); dongu::pompala(0); assert_eq!(gok::konum(), (39.0, 43.0));
        // geçiş sürerken yeni yer: eskisi bırakılır; canlandırma kapalıyken tek adım
        ver(41.0, 29.0, true); dongu::zaman_ileri(120.0); dongu::pompala(0); ver(38.0, 27.0, false); assert_eq!(gok::konum(), (38.0, 27.0));
        dongu::zaman_ileri(600.0); dongu::pompala(0); assert_eq!(gok::konum(), (38.0, 27.0));
        sifirla(); gok::kur(gok::VARSAYILAN, 0.0); ayarlar::uygula();
    }
    #[test] fn sakli_veri_ilk_karede() {
        crate::cekirdek::sinama_baslat();
        let oku = |sehir: &str| sakla_oku(&format!("38.41;27.14;0;5;{};x\n{ORNEK}", yuzde_kodla(sehir))).unwrap();
        // ayardaki şehrin verisi hemen kullanılır; başka şehrinki yalnız göğe konum verir
        sifirla(); ayarlar::degistir(|a| a.sehir = " İzmir ".into());
        assert_eq!(sakliyi_al(oku("Ankara")).0, (38.41, 27.14)); assert!(al().0.is_none());
        sakliyi_al(oku("İzmir")); assert_eq!(al().0.map(|h| h.yer.ad.clone()).as_deref(), Some("x"));
        sifirla(); ayarlar::degistir(|a| a.sehir = String::new());
    }
    /// Tek canlı sınama: ağ gerekir, konum sorulmaz.
    #[test] #[ignore] fn canli() { let y = sehir_ara_esz("Istanbul").unwrap(); let y = Yer { ad: y.0, enlem: y.1, boylam: y.2, ..Default::default() }; let m = indir_esz("api.open-meteo.com", &tahmin_yolu(&y)).unwrap(); let h = Hava::coz(&m).unwrap(); println!("{} gün, {} saat, {} bayt", h.gunler.len(), h.saatler.iter().flatten().count(), m.len()); assert_eq!(h.gunler.len(), 14); assert!(h.saat(simdi()).is_some() && h.gunler.iter().all(|g| g.dogus.is_some() && g.yon.is_some())); assert_eq!(indir_esz("api.open-meteo.com", "/v1/yok"), Err(Hata::Sunucu)); assert_eq!(sehir_ara_esz("qqxxzzqq"), Err(Hata::SehirYok)); }
}
