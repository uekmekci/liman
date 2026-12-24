//! Kalıcı durum: dosya.txt (pencere, sekmeler) ve sik.txt (sık kullanılanlar). Eski sürümün dosyaları aynen okunur.
use super::{tara::Sutun, yol};

#[derive(Clone, Debug, PartialEq)]
pub struct Durum {
    pub en: f32, pub boy: f32, pub kapli: bool, pub karo: bool, pub onizleme: bool, pub yan: bool,
    pub ikinci: Option<String>, pub sekmeler: Vec<String>, pub secili: usize,
    pub oniz_en: f32, pub sutunlar: Vec<(Sutun, f32)>,
}
pub const SUTUNLAR: [(Sutun, f32); 3] = [(Sutun::Tarih, 152.0), (Sutun::Tur, 124.0), (Sutun::Boyut, 92.0)];
pub const EN_AZ: (f32, f32) = (860.0, 460.0);
impl Default for Durum { fn default() -> Durum { Durum { en: 1340.0, boy: 780.0, kapli: false, karo: false, onizleme: true, yan: true, ikinci: None, sekmeler: vec![], secili: 0, oniz_en: 320.0, sutunlar: SUTUNLAR.to_vec() } } }
/// Parola sorabilecek ya da yalnız gezilen yerler kaydedilmez.
fn kaydedilir(y: &str) -> bool { !(y == yol::PC || y == yol::AG || yol::ftp(y)) }

impl Durum {
    pub fn coz(m: &str) -> Durum {
        let (mut d, v) = (Durum::default(), Durum::default());
        for (k, x) in m.lines().filter_map(|s| s.trim_end_matches('\r').split_once('=')) {
            let say = || x.trim().parse::<f32>().ok().filter(|v| v.is_finite());
            match k {
                "en" => d.en = say().unwrap_or(0.0), "boy" => d.boy = say().unwrap_or(0.0),
                "kapli" => d.kapli = true, "karo" => d.karo = true, "onizkapali" => d.onizleme = false, "yankapali" => d.yan = false,
                "cift" => d.ikinci = Some(x.into()), "sekme" => d.sekmeler.push(x.into()), "secili" => d.secili = x.trim().parse().unwrap_or(0),
                "onizen" => if let Some(v) = say() { d.oniz_en = v.clamp(240.0, 720.0) },
                "sutun" => {
                    let l: Vec<(Sutun, f32)> = x.split(';').filter_map(|s| { let (a, e) = s.split_once(':')?; Some((match a { "tarih" => Sutun::Tarih, "tur" => Sutun::Tur, "boyut" => Sutun::Boyut, _ => return None }, e.parse::<f32>().ok()?.clamp(56.0, 480.0))) }).collect();
                    if SUTUNLAR.iter().all(|s| l.iter().filter(|x| x.0 == s.0).count() == 1) { d.sutunlar = l }
                }
                _ => {}
            }
        }
        // 2.x pencereyi kapanırken ölçtüğü için eksi değer yazabiliyordu
        if d.en < EN_AZ.0 || d.boy < EN_AZ.1 { (d.en, d.boy) = (v.en, v.boy) }
        if !d.sekmeler.is_empty() { d.secili = d.secili.min(d.sekmeler.len() - 1) }
        d
    }
    pub fn yaz(&self) -> String {
        let mut s = format!("en={}\r\nboy={}\r\n", self.en.round(), self.boy.round());
        for (v, k) in [(self.kapli, "kapli"), (self.karo, "karo"), (!self.onizleme, "onizkapali"), (!self.yan, "yankapali")] { if v { s += &format!("{k}=1\r\n") } }
        if let Some(y) = self.ikinci.as_ref().filter(|y| kaydedilir(y)) { s += &format!("cift={y}\r\n") }
        let l: Vec<(usize, &String)> = self.sekmeler.iter().enumerate().filter(|(_, y)| kaydedilir(y)).collect();
        for (_, y) in &l { s += &format!("sekme={y}\r\n") }
        s += &format!("secili={}\r\nonizen={}\r\nsutun={}\r\n", l.iter().rposition(|(i, _)| *i <= self.secili).unwrap_or(0), self.oniz_en.round(), self.sutunlar.iter().map(|(a, e)| format!("{}:{}", match a { Sutun::Tarih => "tarih", Sutun::Tur => "tur", _ => "boyut" }, e.round())).collect::<Vec<_>>().join(";"));
        s
    }
}
pub fn sik_coz(m: &str) -> Vec<String> { m.lines().map(|s| s.trim_end_matches('\r')).filter(|s| !s.is_empty()).map(|s| match s { "::ag" => yol::AG.into(), s => s.to_string() }).collect() }
pub fn sik_yaz(l: &[String]) -> String { l.iter().map(|y| format!("{}\r\n", if y == yol::AG { "::ag" } else { y })).collect() }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn eski_dosya() {
        let d = Durum::coz("en=-2147483648\r\nboy=-2147483648\r\nkaro=1\r\ncift=C:\\a=b\r\nsekme=C:\\x\r\nsekme=\\\\pc\\o\r\nbozuk\r\nbilinmeyen=3\r\n");
        assert_eq!((d.en, d.boy, d.karo, d.onizleme, d.yan), (1340.0, 780.0, true, true, true));
        assert_eq!((d.ikinci.as_deref(), d.sekmeler.len()), (Some(r"C:\a=b"), 2));
    }
    #[test] fn gidis_donus() {
        let d = Durum { en: 1000.0, boy: 700.0, kapli: true, karo: true, onizleme: false, yan: false, ikinci: Some(r"D:\".into()), sekmeler: vec![r"C:\a".into(), r"C:\b".into()], secili: 1, oniz_en: 400.0, sutunlar: vec![(Sutun::Boyut, 100.0), (Sutun::Tarih, 150.0), (Sutun::Tur, 120.0)] };
        assert_eq!(Durum::coz(&d.yaz()), d);
        // kaydedilmeyen sekmeler (Bu bilgisayar, FTP) seçili sırasını bozmaz
        let y = Durum { sekmeler: vec![yol::PC.into(), r"C:\a".into(), "ftp://s".into(), r"C:\b".into()], secili: 3, ..d.clone() };
        assert_eq!((Durum::coz(&y.yaz()).sekmeler.len(), Durum::coz(&y.yaz()).secili), (2, 1));
        assert_eq!(Durum::coz("sutun=tarih:5;tur:9999;boyut:80").sutunlar, [(Sutun::Tarih, 56.0), (Sutun::Tur, 480.0), (Sutun::Boyut, 80.0)]); assert_eq!(Durum::coz("sutun=tarih:5").sutunlar, SUTUNLAR);
    }
    #[test] fn sik() { let l = sik_coz("C:\\a\r\n\r\n::ag\r\nftp://s/x\r\n"); assert_eq!(l, [r"C:\a", yol::AG, "ftp://s/x"]); assert_eq!(sik_yaz(&l), "C:\\a\r\n::ag\r\nftp://s/x\r\n"); }
}
