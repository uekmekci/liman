//! Ad eşleme: Türkçe katlama ve kademeli puan (tam ad > ad başı > kelime başı / baş harfler > içinde > dağınık).
//! Her tuşta bütün liste baştan puanlanır; önceki sonucun içinde aranmaz (aynı yazı her zaman aynı sırayı verir).

const LATIN: &[u8; 192] = b"aaaaaaaceeeeiiiidnoooooxouuuuytsaaaaaaaceeeeiiiidnoooooxouuuuyty\
aaaaaaccccccccddddeeeeeeeeeegggggggghhhhiiiiiiiiiiiijjkkkllllllllllnnnnnnnnnoooooooorrrrrrssssssssttttttuuuuuuuuuuuuwwyyyzzzzzzs";
/// Büyük / küçük ve aksan farkını kaldırır: ı İ I → i, ş → s. Birleşen işaretler düşer.
pub fn harf(c: char) -> Option<char> {
    Some(match c as u32 {
        0..=0x7F => c.to_ascii_lowercase(),
        0x300..=0x36F => return None,
        k @ 0xC0..=0x17F => LATIN[k as usize - 0xC0] as char,
        _ => c.to_lowercase().next()?,
    })
}
pub fn katla(s: &str) -> String { s.chars().filter_map(harf).collect() }

/// Eşlemeye hazırlanmış ad: katlanmış harfler, her birinin asıl metindeki baytları, kelimeler.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ad { k: Vec<char>, yer: Vec<(u32, u32)>, kelime: Vec<(usize, usize)> }
impl Ad {
    pub fn yeni(s: &str) -> Ad {
        let mut a = Ad::default();
        let (mut once, mut acik) = (' ', false);
        for (i, c) in s.char_indices() {
            let Some(h) = harf(c) else { continue };
            let p = a.k.len();
            a.k.push(h);
            a.yer.push((i as u32, (i + c.len_utf8()) as u32));
            // kelime başı: ayraçtan sonra, küçükten BÜYÜĞE, harf ↔ rakam geçişinde
            if !h.is_alphanumeric() { acik = false } else if !acik || once.is_lowercase() && c.is_uppercase() || once.is_ascii_digit() != c.is_ascii_digit() { a.kelime.push((p, p + 1)); acik = true } else if let Some(k) = a.kelime.last_mut() { k.1 = p + 1 }
            once = c;
        }
        a
    }
    pub fn boy(&self) -> usize { self.k.len() }
    /// Harf aralıklarını asıl metnin bayt aralıklarına çevirir.
    fn izler(&self, mut l: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
        l.sort_unstable();
        let mut s: Vec<(usize, usize)> = Vec::new();
        for (a, b) in l { let (a, b) = (self.yer[a].0 as usize, self.yer[b - 1].1 as usize); match s.last_mut() { Some(k) if k.1 >= a => k.1 = k.1.max(b), _ => s.push((a, b)) } }
        s
    }
}

/// Kademe (5 tam … 1 dağınık), kademe içi puan, eşleşen harf aralıkları.
type Bulgu = (i32, i32, Vec<(usize, usize)>);

/// `q`yu kelime başlarına dağıtır: her parça bir kelimeyi başlatır. `bitisik`: kelimeler art arda. Rakam dizisi bölünmez, kelimenin sonu da olabilir (19 ~ 2019).
fn parcala(q: &[char], a: &Ad, i: usize, bitisik: bool, butce: &mut u32, iz: &mut Vec<(usize, usize)>) -> bool {
    if q.is_empty() { return true }
    if *butce == 0 { return false }
    *butce -= 1;
    let son = if bitisik { (i + 1).min(a.kelime.len()) } else { a.kelime.len() };
    for j in i..son {
        let (b, s) = a.kelime[j];
        let k = &a.k[b..s];
        let rakam = q.iter().take_while(|c| c.is_ascii_digit()).count();
        if rakam > 0 {
            let r = &q[..rakam];
            let yer = if k.starts_with(r) { b } else if k.ends_with(r) { s - rakam } else { continue };
            iz.push((yer, yer + rakam));
            if parcala(&q[rakam..], a, j + 1, bitisik, butce, iz) { return true }
            iz.pop();
            continue;
        }
        let ortak = k.iter().zip(q).take_while(|(x, y)| x == y).count();
        for n in (1..=ortak).rev() {
            iz.push((b, b + n));
            if parcala(&q[n..], a, j + 1, bitisik, butce, iz) { return true }
            iz.pop();
        }
    }
    false
}

fn tek(q: &[char], a: &Ad) -> Option<Bulgu> {
    let n = q.len();
    if n == 0 || a.k.is_empty() { return None }
    if a.k.starts_with(q) { return Some((if n == a.k.len() { 5 } else { 4 }, 0, vec![(0, n)])) }
    let kelime_basi = a.kelime.iter().skip(1).find(|w| a.k[w.0..].starts_with(q)).map(|w| w.0);
    if n >= 2 {
        let dene = |i: usize| { let mut iz = Vec::new(); parcala(q, a, i, true, &mut 300, &mut iz).then_some(iz) };
        if let Some(iz) = dene(0) { return Some((3, 1, iz)) }
        if let Some(p) = kelime_basi { return Some((3, -(p as i32), vec![(p, p + n)])) }
        if let Some(iz) = (1..a.kelime.len().min(12)).find_map(dene) { return Some((3, -50, iz)) }
    } else if let Some(p) = kelime_basi { return Some((3, -(p as i32), vec![(p, p + n)])) }
    if n < 3 { return None }
    if let Some(p) = a.k.windows(n).position(|w| w == q) { return Some((2, -(p as i32), vec![(p, p + n)])) }
    let mut iz = Vec::new();
    if parcala(q, a, 0, false, &mut 600, &mut iz) { return Some((1, 1 - iz.len() as i32, iz)) }
    // tek kelimeye dağılmış: ilk harf tutar, kelimenin en az üçte biri yazılmış (chrm → Chrome)
    a.kelime.iter().find_map(|&(b, s)| {
        if a.k[b] != q[0] || n * 100 < (s - b) * 35 { return None }
        let (mut p, mut iz) = (b, Vec::new());
        for c in q { p += a.k[p..s].iter().position(|x| x == c)?; iz.push((p, p + 1)); p += 1 }
        Some((1, -10 - (s - b - n) as i32, iz))
    })
}

/// Aranan yazı.
#[derive(Clone, Debug, Default)]
pub struct Sorgu { tam: Vec<char>, kelime: Vec<Vec<char>> }
impl Sorgu {
    pub fn yeni(s: &str) -> Sorgu {
        let kelime: Vec<Vec<char>> = s.split_whitespace().map(|k| k.chars().filter_map(harf).take(64).collect::<Vec<_>>()).filter(|k| !k.is_empty()).take(8).collect();
        Sorgu { tam: kelime.join(&' '), kelime }
    }
    pub fn bos(&self) -> bool { self.tam.is_empty() }
    pub fn boy(&self) -> usize { self.tam.len() }
    pub fn kelimeler(&self) -> impl Iterator<Item = String> + '_ { self.kelime.iter().map(|k| k.iter().collect()) }
    /// (kademe, puan, asıl metinde parlatılacak bayt aralıkları)
    pub fn bul(&self, a: &Ad) -> Option<Bulgu> {
        let b = tek(&self.tam, a).or_else(|| {
            if self.kelime.len() < 2 { return None }
            // kelimeler tek tek, hangi sırayla olursa; sonuç en zayıfınki
            let mut s: Bulgu = (3, 0, Vec::new());
            for k in &self.kelime { let (t, p, iz) = tek(k, a)?; if (t, p) < (s.0, s.1) { (s.0, s.1) = (t, p) } s.2.extend(iz) }
            Some(s)
        })?;
        Some((b.0, b.1, a.izler(b.2)))
    }
    /// Ek adlarla (program dosyasının adı, paket kelimeleri, ayar anahtar kelimeleri): tam (5, -1), başlangıç (3, -60). `zayif`: ayar sayfası bir alt basamakta.
    /// Çok kelimede her kelime adda ya da ek adlarda bulunmalı; ayar sayfasında "ayar…" kelimesi sayılmaz ("ses ayarları").
    pub fn ek(&self, a: &Ad, l: &[Vec<char>], zayif: bool) -> Option<(i32, i32)> {
        if self.tam.len() < 2 { return None }
        if self.kelime.len() > 1 {
            let k: Vec<_> = self.kelime.iter().filter(|k| !(zayif && k.starts_with(&['a', 'y', 'a', 'r']))).collect();
            return (!k.is_empty() && k.iter().all(|k| l.iter().any(|e| e.starts_with(k)) || tek(k, a).is_some_and(|b| b.0 >= 3))).then_some((3, -60));
        }
        l.iter().filter_map(|e| if *e == self.tam { Some(if zayif { (4, -20) } else { (5, -1) }) } else { e.starts_with(&self.tam).then_some((3, -60)) }).max()
    }
}
/// Ek ad için katlanmış harfler.
pub fn harfler(s: &str) -> Vec<char> { s.chars().filter_map(harf).collect() }

#[cfg(test)]
mod sinama {
    use super::*;
    const L: &[&str] = &["Illustrator 2026", "Microsoft Edge", "Çizim", "Güç Seçenekleri", "Visual Studio Code", "Visual Studio 2019", "İSTANBUL Kart", "ISPARTA Rehberi", "Yıldız Kanat", "Internet Download Manager", "Start Input Method", "Event Log", "Firefox Developer Edition", "Hesap Makinesi", "Not Defteri", "Komut İstemi", "cmd", "CMake Documentation", "Windows Terminal", "IntelliJ IDEA", "FileZilla", "Keyboard", "Google Chrome", "Notepad++", "Microsoft Word", "Windows Recorder"];
    fn ilk(q: &str) -> &'static str {
        let s = Sorgu::yeni(q);
        let mut l: Vec<_> = L.iter().filter_map(|a| { let h = Ad::yeni(a); s.bul(&h).map(|(t, p, _)| (-t, -p, h.boy(), *a)) }).collect();
        l.sort();
        l.first().map_or("", |x| x.3)
    }
    #[test] fn beklenen_ilk_sonuc() {
        for (q, a) in [("illustrator", "Illustrator 2026"), ("ıllustrator", "Illustrator 2026"), ("MIC", "Microsoft Edge"), ("mıc", "Microsoft Edge"), ("me", "Microsoft Edge"), ("cizim", "Çizim"), ("CIZIM", "Çizim"), ("guc", "Güç Seçenekleri"), ("GÜÇ", "Güç Seçenekleri"),
            ("vsc", "Visual Studio Code"), ("code", "Visual Studio Code"), ("code visual", "Visual Studio Code"), ("vs19", "Visual Studio 2019"), ("studio 19", "Visual Studio 2019"), ("istanbul", "İSTANBUL Kart"), ("ısparta", "ISPARTA Rehberi"), ("yildiz", "Yıldız Kanat"),
            ("idm", "Internet Download Manager"), ("İDM", "Internet Download Manager"), ("ıdm", "Internet Download Manager"), ("I\u{307}DM", "Internet Download Manager"), ("sim", "Start Input Method"), ("evlog", "Event Log"), ("fdev", "Firefox Developer Edition"), ("time", ""),
            ("hesap", "Hesap Makinesi"), ("defter", "Not Defteri"), ("not def", "Not Defteri"), ("t d", "Not Defteri"), ("ko", "Komut İstemi"), ("cmd", "cmd"), ("wt", "Windows Terminal"), ("intellij", "IntelliJ IDEA"), ("zilla", "FileZilla"), ("board", "Keyboard"), ("kbd", "Keyboard"),
            ("chrm", "Google Chrome"), ("ntpd", "Notepad++"), ("wrd", "Microsoft Word"), ("rcd", "Windows Recorder"), ("xyz", ""), ("", "")] { assert_eq!(ilk(q), a, "{q}") }
    }
    #[test] fn parlatma_asil_metinde() {
        let b = |q: &str, a: &'static str| Sorgu::yeni(q).bul(&Ad::yeni(a)).unwrap().2.iter().map(|r| &a[r.0..r.1]).collect::<Vec<_>>();
        assert_eq!(b("guc", "Güç Seçenekleri"), ["Güç"]); assert_eq!(b("vsc", "Visual Studio Code"), ["V", "S", "C"]); assert_eq!(b("vs19", "Visual Studio 2019"), ["V", "S", "19"]); assert_eq!(b("defter not", "Not Defteri"), ["Not", "Defter"]);
    }
    #[test] fn katlama_tablosu() { assert_eq!(katla("ŞĞÜÖÇİIı ÂÎÛ ßñÿ Œž"), "sguociii aiu sny oz"); assert_eq!(LATIN.len(), 192); assert_eq!(katla("Ёлка"), "ёлка"); }
    #[test] fn patlamaz() {
        // bütçe: birbirine benzeyen kelimelerde üstel arama yok
        let (a, q) = (Ad::yeni(&"aaaaaaaaaa ".repeat(20)), Sorgu::yeni(&format!("{}b", "a".repeat(60))));
        let t = std::time::Instant::now();
        assert!(q.bul(&a).is_none()); assert!(t.elapsed().as_millis() < 50);
    }
}
