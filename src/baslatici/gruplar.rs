//! Uygulama grupları (gruplar.txt): satır başına `Ad=yol|yol|…`. Listede bulunmayan yollar da saklanır: bir kerelik okuma hatası grupları boşaltmasın.
pub const DOSYA: &str = "gruplar.txt";
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grup { pub ad: String, pub yollar: Vec<String> }
fn temiz(ad: &str) -> String { ad.replace('=', "").replace(['\r', '\n'], " ").trim().to_string() }

pub fn oku(m: &str) -> Vec<Grup> { m.lines().filter_map(|s| s.split_once('=')).map(|(a, y)| Grup { ad: a.trim().into(), yollar: y.split('|').map(str::trim).filter(|y| !y.is_empty()).map(Into::into).collect() }).collect() }
/// Boş gruplar yazılmaz.
pub fn yaz(l: &[Grup]) -> String { l.iter().filter(|g| !g.yollar.is_empty()).map(|g| format!("{}={}\r\n", temiz(&g.ad), g.yollar.join("|"))).collect() }
/// Dosya hiç yoksa: tanınan programlardan hazır gruplar.
pub fn varsayilan<'a>(uygulamalar: impl Iterator<Item = (&'a str, &'a str)> + Clone) -> Vec<Grup> {
    const L: &[(&str, &[&str])] = &[
        ("Yapay zekâ", &["ChatGPT", "Claude", "Copilot", "Ollama", "Gemini"]),
        ("Geliştirici", &["Visual Studio", "Android Studio", "Unity", "Git ", "Docker", "PowerShell", "Terminal", "Python", "Node.js", "Blender"]),
        ("İnternet", &["Chrome", "Edge", "Firefox", "WhatsApp", "Telegram", "Zoom", "Teams", "Outlook", "Drive"]),
        ("Ofis", &["Word", "Excel", "PowerPoint", "OneNote", "PDF", "Not Defteri", "Notepad", "Yapışkan"]),
        ("Medya", &["Spotify", "VLC", "Medya", "Media", "Fotoğraflar", "Photos", "Paint", "Kamera", "Ses Kaydedici", "Ekran Alıntısı"]),
        ("Oyun", &["Steam", "Xbox", "Solitaire", "Play Games", "Epic"]),
        ("Araçlar", &["Ayarlar", "Hesap Makinesi", "Denetim Masası", "Dosya Gezgini", "Görev Yöneticisi", "Saat", "Büyüteç"]),
    ];
    L.iter().map(|(ad, k)| Grup { ad: (*ad).into(), yollar: uygulamalar.clone().filter(|(a, _)| { let a = a.to_lowercase(); k.iter().any(|k| a.contains(&k.to_lowercase())) }).map(|(_, y)| y.to_string()).collect() }).filter(|g| !g.yollar.is_empty()).collect()
}
pub fn ekle(l: &mut [Grup], i: usize, yol: &str) { if let Some(g) = l.get_mut(i) { if !g.yollar.iter().any(|y| y == yol) { g.yollar.push(yol.into()) } } }
/// Yeni grubun sırası; ad boşsa kurulmaz.
pub fn olustur(l: &mut Vec<Grup>, ad: &str, yol: &str) -> Option<usize> { let ad = temiz(ad); if ad.is_empty() { return None } l.push(Grup { ad, yollar: vec![yol.into()] }); Some(l.len() - 1) }
pub fn adlandir(l: &mut [Grup], i: usize, ad: &str) { let ad = temiz(ad); if let Some(g) = l.get_mut(i) { if !ad.is_empty() { g.ad = ad } } }
/// Çıkarır; grup boşaldıysa kalkar ve true döner.
pub fn cikar(l: &mut Vec<Grup>, i: usize, yol: &str) -> bool { let Some(g) = l.get_mut(i) else { return false }; g.yollar.retain(|y| y != yol); let bos = g.yollar.is_empty(); if bos { l.remove(i); } bos }
/// `ne`yi `ara` aralığına koyar (0: en başa, len: en sona).
pub fn tasi<T>(l: &mut Vec<T>, ne: usize, ara: usize) { if ne < l.len() && ara <= l.len() && ara != ne && ara != ne + 1 { let x = l.remove(ne); l.insert(if ara > ne { ara - 1 } else { ara }, x) } }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn bicim() {
        let m = "Oyun=shell:AppsFolder\\A|wbd:hesap\r\nİş=C:\\x=y.lnk\r\n";
        let l = oku(m); assert_eq!((l.len(), l[0].yollar.len(), l[1].yollar[0].as_str()), (2, 2, "C:\\x=y.lnk")); assert_eq!(yaz(&l), m);
        assert_eq!(oku("eşitsiz satır\n\nA=\n").len(), 1); assert_eq!(yaz(&oku("A=\n")), ""); assert!(oku("").is_empty());
    }
    #[test] fn islemler() {
        let mut l = oku("A=1|2\r\nB=3");
        assert_eq!(olustur(&mut l, " C=c ", "9"), Some(2)); assert_eq!(l[2].ad, "Cc"); assert_eq!(olustur(&mut l, " = ", "9"), None);
        ekle(&mut l, 0, "2"); ekle(&mut l, 0, "5"); assert_eq!(l[0].yollar, ["1", "2", "5"]);
        adlandir(&mut l, 1, "  "); adlandir(&mut l, 0, "Yeni"); assert_eq!((l[0].ad.as_str(), l[1].ad.as_str()), ("Yeni", "B"));
        assert!(!cikar(&mut l, 0, "1")); assert!(cikar(&mut l, 1, "3")); assert_eq!(l.len(), 2);
        let mut s = vec!['a', 'b', 'c', 'd'];
        tasi(&mut s, 0, 3); assert_eq!(s, ['b', 'c', 'a', 'd']); tasi(&mut s, 3, 0); assert_eq!(s, ['d', 'b', 'c', 'a']); tasi(&mut s, 1, 2); assert_eq!(s, ['d', 'b', 'c', 'a']); tasi(&mut s, 0, 4); assert_eq!(s, ['b', 'c', 'a', 'd']);
    }
    #[test] fn hazir_gruplar() {
        let u = [("Google Chrome", "c"), ("Microsoft Edge", "e"), ("Git Bash", "g"), ("GitHub", "h"), ("Dosyalar", "wbd:dosya")];
        let l = varsayilan(u.iter().copied());
        assert_eq!(l.iter().map(|g| (g.ad.as_str(), g.yollar.len())).collect::<Vec<_>>(), [("Geliştirici", 1), ("İnternet", 2)]);
    }
}
