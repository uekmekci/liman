//! Yazılan şehrin bulunması (open-meteo, anahtarsız): hava da aynı adı aynı yerden çözer, burada görünen yer orada kullanılacak yerdir.
use crate::sistem::ag;

#[derive(Clone, Debug, PartialEq)]
pub struct Yer { pub ad: String, /** "Marmara, Türkiye" */ pub bolge: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hata { Yok, Ag }

fn al_esz(sunucu: &str, yol: &str) -> Option<String> { ag::al_esz(sunucu, yol, 64 << 10, std::time::Duration::from_secs(10), |_| {}).ok().map(|v| String::from_utf8_lossy(&v).into_owned()) }
fn kacir(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Düz JSON'da `"ad":` değerinin başı.
fn deger<'a>(j: &'a str, ad: &str) -> Option<&'a str> { j.split_once(&format!("\"{ad}\":")).map(|x| x.1.trim_start()) }
fn metin(j: &str, ad: &str) -> Option<String> {
    let mut k = deger(j, ad)?.strip_prefix('"')?.chars();
    let mut s = String::new();
    loop { match k.next()? { '"' => return Some(s), '\\' => match k.next()? { 'u' => s.extend(u32::from_str_radix(&k.by_ref().take(4).collect::<String>(), 16).ok().and_then(char::from_u32)), 'n' | 't' | 'r' => s.push(' '), c => s.push(c) }, c => s.push(c) } }
}
/// Yanıtın ilk yeri. Adı ya da koordinatı yoksa bulunamadı sayılır (hava onu da kullanamaz).
fn coz(j: &str) -> Option<Yer> {
    let i = &j[j.find("\"results\":")?..];
    let ad = metin(i, "name")?;
    let koordinat = |k: &str| deger(i, k).is_some_and(|d| d.starts_with(|c: char| c.is_ascii_digit() || c == '-'));
    if !koordinat("latitude") || !koordinat("longitude") { return None }
    let bolge = ["admin1", "country"].iter().filter_map(|k| metin(i, k)).filter(|b| *b != ad).collect::<Vec<_>>().join(", ");
    Some(Yer { ad, bolge })
}
pub fn ara_esz(ad: &str) -> std::result::Result<Yer, Hata> { sonuc(al_esz("geocoding-api.open-meteo.com", &format!("/v1/search?count=1&language=tr&name={}", kacir(ad)))) }
/// JSON olmayan 200 yanıtı (otel / kafe ağının giriş sayfası) "böyle bir yer yok" değil, bağlantı sorunudur.
fn sonuc(govde: Option<String>) -> std::result::Result<Yer, Hata> { let g = govde.filter(|g| g.trim_start_matches('\u{feff}').trim_start().starts_with('{')).ok_or(Hata::Ag)?; coz(&g).ok_or(Hata::Yok) }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn yanit() {
        let j = r#"{"results":[{"id":1,"name":"Kadıköy","latitude":40.99,"longitude":-29.03,"elevation":7.0,"country_code":"TR","country":"T\u00fcrkiye","admin1":"\"İstanbul\""}],"generationtime_ms":0.6}"#;
        assert_eq!(coz(j).unwrap(), Yer { ad: "Kadıköy".into(), bolge: "\"İstanbul\", Türkiye".into() });
        assert!(coz(r#"{"generationtime_ms":0.3}"#).is_none()); assert!(coz(r#"{"results":[{"name":"x"#).is_none()); assert!(coz("").is_none());
        assert_eq!(kacir("Çan 1&"), "%C3%87an%201%26");
        assert_eq!(sonuc(Some(j.into())).map(|y| y.ad).as_deref(), Ok("Kadıköy")); assert_eq!(sonuc(Some(r#"{"generationtime_ms":0.3}"#.into())), Err(Hata::Yok));
        for g in [None, Some("<html><body>Oturum açın: \"results\":[{\"name\":\"x\",\"latitude\":1,\"longitude\":1}]</body></html>"), Some(""), Some("\0\0")] { assert_eq!(sonuc(g.map(String::from)), Err(Hata::Ag)) }
        // bozuk yanıt çökertmez
        for g in [r#"{"results":[{"name":"\u"#, r#"{"results":[{"name":"\ud83d","latitude":1,"longitude":2}]}"#, r#"{"results":[{"name":"a\"#, r#"{"results":[{"name":"ğ","latitude":"#, r#"{"results":"name":"latitude":"longitude":"#] { let _ = sonuc(Some(g.into())); for i in (0..g.len()).filter(|i| g.is_char_boundary(*i)) { let _ = coz(&g[..i]); let _ = coz(&g[i..]); } }
    }
    /// Elle: `cargo test ag_uzerinden -- --ignored`
    #[test] #[ignore] fn ag_uzerinden() { let y = ara_esz("Ankara").unwrap(); assert_eq!(y.ad, "Ankara"); assert_eq!(y.bolge, "Türkiye"); assert_eq!(ara_esz("qqzzxx"), Err(Hata::Yok)); }
}
