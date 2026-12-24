//! Yazılan şehrin bulunması (open-meteo, anahtarsız): hava da aynı adı aynı yerden çözer, burada görünen yer orada kullanılacak yerdir.
use windows::{Win32::Networking::WinHttp::*, core::*};

#[derive(Clone, Debug, PartialEq)]
pub struct Yer { pub ad: String, /** "Marmara, Türkiye" */ pub bolge: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hata { Yok, Ag }

struct Tutamac(*mut core::ffi::c_void);
impl Drop for Tutamac { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
fn tut(h: *mut core::ffi::c_void) -> Option<Tutamac> { (!h.is_null()).then_some(Tutamac(h)) }

/// HTTPS GET; en çok 64 KB. Bekletir (en kötü ~16 sn): arka planda çağrılır.
fn al_esz(sunucu: &str, yol: &str) -> Option<String> {
    unsafe {
        let o = tut(WinHttpOpen(w!("WinBarDesktop"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(o.0, 4000, 4000, 4000, 4000).ok()?;
        let b = tut(WinHttpConnect(o.0, &HSTRING::from(sunucu), 443, 0))?;
        let i = tut(WinHttpOpenRequest(b.0, w!("GET"), &HSTRING::from(yol), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(i.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(i.0, std::ptr::null_mut()).ok()?;
        let (mut kod, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(i.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut kod as *mut _ as _), &mut n, std::ptr::null_mut()).ok()?;
        if kod != 200 { return None }
        let (mut v, mut t) = (Vec::new(), [0u8; 4096]);
        let bas = std::time::Instant::now();
        // damla damla gelen yanıt aramayı dakikalarca "Aranıyor"da tutmasın
        while v.len() < 65_536 && bas.elapsed().as_secs() < 10 { let mut n = 0; WinHttpReadData(i.0, t.as_mut_ptr() as _, t.len() as u32, &mut n).ok()?; if n == 0 { break } v.extend_from_slice(&t[..n as usize]) }
        Some(String::from_utf8_lossy(&v).into_owned())
    }
}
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
