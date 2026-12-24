//! Aranabilen ve listelenen her şey: yüklü uygulamalar, kendi araçlarımız, Windows ayar sayfaları. Eşleme verisi liste geldiğinde bir kez hazırlanır.
use super::esle::{self, Ad, Sorgu};
use crate::{bar::model::{KISAYOLLAR, Uyg}, cekirdek::*, sistem::konak::Uygulama};
use std::{cmp::Ordering, collections::HashMap};
use windows::{Win32::Globalization::*, core::w};

/// Win Bar Desktop'ın kendi ayarları (`kabuk::Komut::Ayarlar`).
pub const BIZIM_AYAR: &str = "wbd:program-ayarlari";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cins { Uygulama, Arac, Ayar }
#[derive(Clone, Debug)]
pub struct Kayit { pub cins: Cins, pub ad: String, pub yol: String, pub exe: String, pub simge: Option<Simge>, esle: Ad, ek: Vec<Vec<char>>, /** aramada çıkmaz (kaldırıcı, internet kısayolu) */ gizli: bool }
impl Kayit {
    fn yeni(cins: Cins, ad: &str, yol: &str) -> Kayit { Kayit { cins, ad: ad.into(), yol: yol.into(), exe: String::new(), simge: None, esle: Ad::yeni(ad), ek: vec![], gizli: false } }
    pub fn uyg(&self) -> Uyg {
        let kimlik = self.yol.strip_prefix(r"shell:AppsFolder\").filter(|k| !k.contains('\\')).unwrap_or("");
        Uyg { exe: self.exe.clone(), kimlik: kimlik.into(), ..Uyg::yeni(&self.ad, &self.yol) }
    }
}
#[derive(Default)]
pub struct Katalog { pub l: Vec<Kayit>, /** A–Z: baş harf ve kayıtlar */ pub harfler: Vec<(char, Vec<usize>)>, yer: HashMap<String, usize> }

const ALFABE: &str = "#ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ";
/// Aynı harfin içinde Türkçe sözlük sırası.
fn sirala(a: &str, b: &str) -> Ordering {
    let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    match unsafe { CompareStringEx(w!("tr-TR"), SORT_DIGITSASNUMBERS, &u(a), &u(b), None, None, None) } { CSTR_LESS_THAN => Ordering::Less, CSTR_GREATER_THAN => Ordering::Greater, _ => a.cmp(b) }
}
/// Listede altında duracağı harf; rakam ve işaretler "#".
pub fn bas_harf(ad: &str) -> char {
    let Some(c) = ad.chars().find(|c| c.is_alphanumeric()) else { return '#' };
    let b = match c { 'i' => 'İ', 'ı' => 'I', _ => c.to_uppercase().next().unwrap_or(c) };
    if b != '#' && ALFABE.contains(b) { return b }
    esle::harf(c).filter(char::is_ascii_alphabetic).map_or('#', |h| h.to_ascii_uppercase())
}
/// Uygulamayı İngilizce ya da dosya adıyla da buldurur: "notepad" → Not Defteri, "calculator" → Hesap Makinesi.
fn ek_adlar(u: &Uygulama, tek: bool) -> Vec<Vec<char>> {
    const EV: &[&str] = &["cmd", "powershell", "pwsh", "control", "mmc", "rundll32", "explorer", "msiexec", "wscript", "cscript", "java", "javaw", "python", "pythonw", "node"];
    let mut l = Vec::new();
    if let Some((k, _)) = u.exe.rsplit('\\').next().and_then(|d| d.rsplit_once('.')) { let k = k.to_lowercase(); if tek || !EV.contains(&k.as_str()) { l.push(esle::harfler(&k)) } }
    if let Some((paket, _)) = u.yol.strip_prefix(r"shell:AppsFolder\").filter(|k| k.contains('!')).and_then(|k| k.split_once('_')) {
        let mut kelime = String::new();
        let mut kelimeler = Vec::new();
        for c in paket.split_once('.').map_or(paket, |x| x.1).chars() { if (c.is_uppercase() || !c.is_alphanumeric()) && !kelime.is_empty() { kelimeler.push(std::mem::take(&mut kelime)) } if c.is_alphanumeric() { kelime.push(c) } }
        kelimeler.push(kelime);
        l.extend(kelimeler.iter().map(|k| esle::harfler(k)).filter(|k| k.len() > 2 && !["microsoft", "windows", "app"].contains(&k.iter().collect::<String>().as_str())));
    }
    l
}

impl Katalog {
    /// Boş liste, okunamamış listedir.
    pub fn oku(l: &[Uygulama]) -> Option<Katalog> { (!l.is_empty()).then(|| Katalog::kur(l)) }
    pub fn kur(l: &[Uygulama]) -> Katalog {
        let mut say: HashMap<String, u32> = HashMap::new();
        for u in l.iter().filter(|u| !u.exe.is_empty()) { *say.entry(u.exe.to_lowercase()).or_default() += 1 }
        let mut k: Vec<Kayit> = l.iter().filter(|u| !u.ad.is_empty() && !u.yol.is_empty()).map(|u| {
            let tek = say.get(&u.exe.to_lowercase()) == Some(&1);
            let ad = u.ad.to_lowercase();
            let gizli = ad.starts_with("uninstall") || ad.ends_with("uninstall") || ad.ends_with(" kaldır") || u.exe.to_lowercase().rsplit('\\').next().is_some_and(|e| e.starts_with("unins")) || u.yol.contains("http:") || u.yol.contains("https:");
            // aynı programı paylaşan kısayollar (cmd.exe ile açılanlar) birbirinin yerine geçmesin
            Kayit { exe: if tek { u.exe.clone() } else { String::new() }, ek: ek_adlar(u, tek), gizli, ..Kayit::yeni(Cins::Uygulama, &u.ad, &u.yol) }
        }).collect();
        let windows_ayar = k.iter().any(|x| x.yol.contains("immersivecontrolpanel"));
        k.extend(KISAYOLLAR.iter().filter(|s| s.0 != "wbd:ayar" || !windows_ayar).map(|s| Kayit { ek: match s.0 { "wbd:dosya" => vec![esle::harfler("explorer")], "wbd:ekran" => vec![esle::harfler("alinti"), esle::harfler("yakala")], "wbd:kilit" => vec![esle::harfler("lock")], _ => vec![] }, ..Kayit::yeni(Cins::Arac, s.1, s.0) }));
        k.push(Kayit { simge: Some(simge::UFUK), ..Kayit::yeni(Cins::Arac, "Win Bar Desktop ayarları", BIZIM_AYAR) });
        // A–Z'de uygulamalar ve kendi programlarımız; kısayollar ve ayar sayfaları yalnız aramada
        let mut sira: Vec<usize> = (0..k.len()).filter(|i| k[*i].cins == Cins::Uygulama || ["wbd:dosya", "wbd:hesap", "wbd:ekran"].contains(&k[*i].yol.as_str())).collect();
        sira.sort_by(|a, b| { let (a, b) = (&k[*a], &k[*b]); ALFABE.find(bas_harf(&a.ad)).cmp(&ALFABE.find(bas_harf(&b.ad))).then_with(|| sirala(&a.ad, &b.ad)).then_with(|| a.yol.cmp(&b.yol)) });
        let mut harfler: Vec<(char, Vec<usize>)> = Vec::new();
        for i in sira { let h = bas_harf(&k[i].ad); match harfler.iter_mut().find(|x| x.0 == h) { Some(x) => x.1.push(i), None => harfler.push((h, vec![i])) } }
        k.extend(AYARLAR.iter().map(|(ad, uri, s, ek)| Kayit { simge: Some(*s), ek: ek.split(' ').filter(|x| !x.is_empty()).map(esle::harfler).collect(), ..Kayit::yeni(Cins::Ayar, ad, &format!("ms-settings:{uri}")) }));
        let yer = k.iter().enumerate().rev().map(|(i, x)| (x.yol.clone(), i)).collect();
        Katalog { l: k, harfler, yer }
    }
    pub fn bul(&self, yol: &str) -> Option<usize> { self.yer.get(yol).copied() }
    /// Sıralı sonuçlar: (kayıt, kademe, parlatılacak yerler). `ogrenilen`: yolun kullanım puanı.
    pub fn ara(&self, s: &Sorgu, ogrenilen: impl Fn(&str) -> i32) -> Vec<(usize, i32, Vec<(usize, usize)>)> {
        let mut l: Vec<_> = self.l.iter().enumerate().filter(|(_, k)| !k.gizli).filter_map(|(i, k)| {
            let ayar = k.cins == Cins::Ayar;
            let (a, e) = (s.bul(&k.esle), s.ek(&k.esle, &k.ek, ayar));
            let (t, p, iz) = match (a, e) { (Some(a), Some(e)) if e > (a.0, a.1) => (e.0, e.1, vec![]), (Some(a), _) => a, (None, Some(e)) => (e.0, e.1, vec![]), _ => return None };
            // dağınık eşleşme yalnız uygulamada: ayar listesi uzun, rastlantı çok
            if ayar && t < 2 { return None }
            Some(((-t, -(p + ogrenilen(&k.yol) - if ayar { 30 } else { 0 }), k.esle.boy()), i, t, iz))
        }).collect();
        l.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| self.l[a.1].ad.cmp(&self.l[b.1].ad)).then_with(|| self.l[a.1].yol.cmp(&self.l[b.1].yol)));
        l.into_iter().map(|(_, i, t, iz)| (i, t, iz)).collect()
    }
}

/// Windows ayar sayfaları: ad, `ms-settings:` adresi, simge, anahtar kelimeler. Windows 10 1809'dan beri var olanlar.
const AYARLAR: &[(&str, &str, Simge, &str)] = &[
    ("Ekran", "display", simge::EKRAN, "çözünürlük monitör ölçek display"), ("Gece ışığı ayarları", "nightlight", simge::AY, "night"), ("Ses", "sound", simge::SES, "hoparlör mikrofon sound"), ("Uygulama sesleri", "apps-volume", simge::SES_AZ, "karıştırıcı mixer"),
    ("Bildirimler", "notifications", simge::ZIL, "eylemler odak rahatsız"), ("Güç ve uyku", "powersleep", simge::GUC, "power sleep"), ("Pil", "batterysaver", simge::PIL, "battery tasarruf"), ("Depolama", "storagesense", simge::DISK, "disk temizlik storage"),
    ("Çoklu görev", "multitasking", simge::DOSYALAR, "snap yaslama"), ("Bu bilgisayara yansıtma", "project", simge::EKRAN, "project"), ("Uzak masaüstü", "remotedesktop", simge::DIZUSTU, "rdp remote"), ("Pano geçmişi", "clipboard", simge::YAPISTIR, "clipboard kopyala"), ("Sistem hakkında", "about", simge::BILGI, "bilgisayar özellik ram işlemci sürüm about"),
    ("Bluetooth ve cihazlar", "bluetooth", simge::BLUETOOTH, "kulaklık eşleştir devices"), ("Yazıcılar ve tarayıcılar", "printers", simge::YAZICI, "printer scanner"), ("Fare", "mousetouchpad", simge::FARE, "mouse imleç"), ("Dokunmatik yüzey", "devices-touchpad", simge::FARE, "touchpad"), ("Yazma", "typing", simge::KLAVYE, "klavye otomatik düzeltme"), ("Otomatik kullan", "autoplay", simge::OYNAT, "autoplay"), ("USB", "usb", simge::USB, ""),
    ("Ağ durumu", "network-status", simge::AG, "internet network"), ("Wi-Fi", "network-wifi", simge::WIFI, "wifi kablosuz wireless"), ("Ethernet", "network-ethernet", simge::AG, "kablo"), ("VPN", "network-vpn", simge::KALKAN, "vpn"), ("Uçak modu", "network-airplanemode", simge::UCAK, "airplane"), ("Mobil etkin nokta", "network-mobilehotspot", simge::WIFI_ORTA, "hotspot paylaş"), ("Ara sunucu", "network-proxy", simge::SUNUCU, "proxy vekil"),
    ("Arka plan", "personalization-background", simge::RESIM, "duvar kağıdı wallpaper"), ("Renkler", "colors", simge::PALET, "koyu açık mod tema dark"), ("Kilit ekranı", "lockscreen", simge::KILIT, "lockscreen"), ("Temalar", "themes", simge::PALET, "themes simge"), ("Yazı tipleri", "fonts", simge::YAZI, "font"), ("Başlat menüsü", "personalization-start", simge::IZGARA, "start"), ("Görev çubuğu", "taskbar", simge::PENCERE, "taskbar"),
    ("Yüklü uygulamalar", "appsfeatures", simge::UYGULAMALAR, "program ekle kaldır uninstall apps"), ("Varsayılan uygulamalar", "defaultapps", simge::ONAY, "default tarayıcı"), ("İsteğe bağlı özellikler", "optionalfeatures", simge::PAKET, "features"), ("Başlangıç uygulamaları", "startupapps", simge::GUN_DOGUMU, "startup açılış otomatik"),
    ("Hesap bilgileri", "yourinfo", simge::KISI, "account profil"), ("E-posta ve hesaplar", "emailandaccounts", simge::POSTA, "mail"), ("Oturum açma seçenekleri", "signinoptions", simge::ANAHTAR, "parola şifre pin parmak"), ("Aile ve diğer kullanıcılar", "otherusers", simge::KISILER, "users"),
    ("Tarih ve saat", "dateandtime", simge::SAAT, "time date"), ("Dil ve bölge", "regionlanguage", simge::DUNYA, "language klavye region"), ("Konuşma", "speech", simge::MIKROFON, "speech"), ("Oyun modu", "gaming-gamemode", simge::OYUN, "game"), ("Oyun çubuğu", "gaming-gamebar", simge::OYUN, "xbox"),
    ("Metin boyutu", "easeofaccess-display", simge::YAZI, "erişilebilirlik büyük"), ("Büyüteç", "easeofaccess-magnifier", simge::ARA, "magnifier"), ("Ekran okuyucusu", "easeofaccess-narrator", simge::HOPARLOR, "narrator"), ("Yüksek karşıtlık", "easeofaccess-highcontrast", simge::GOZ, "kontrast contrast"),
    ("Gizlilik", "privacy", simge::KALKAN, "izinler privacy"), ("Konum izinleri", "privacy-location", simge::KONUM, "location"), ("Kamera izinleri", "privacy-webcam", simge::KAMERA, "webcam"), ("Mikrofon izinleri", "privacy-microphone", simge::MIKROFON, "microphone"),
    ("Windows Update", "windowsupdate", simge::YENILE, "güncelleme güncelle"), ("Windows Güvenliği", "windowsdefender", simge::KALKAN, "virüs antivirüs defender security"), ("Yedekleme", "backup", simge::BULUT, "backup"), ("Sorun giderme", "troubleshoot", simge::YARDIM, "troubleshoot"), ("Kurtarma", "recovery", simge::GERI_AL, "sıfırla reset recovery"), ("Etkinleştirme", "activation", simge::ANAHTAR, "lisans activation"), ("Geliştirici ayarları", "developers", simge::KOD, "developer"),
];

#[cfg(test)]
mod sinama {
    use super::*;
    fn u(ad: &str, yol: &str, exe: &str) -> Uygulama { Uygulama { ad: ad.into(), yol: format!(r"shell:AppsFolder\{yol}"), exe: exe.into() } }
    fn ornek() -> Katalog { Katalog::kur(&[u("Not Defteri", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", ""), u("Çizim", "a", ""), u("Ceviz", "b", ""), u("Işık", "c", ""), u("İnternet", "d", ""), u("7-Zip", "e", r"C:\7\7zFM.exe"), u("Uninstall 7-Zip", "f", r"C:\7\unins000.exe"), u("Kayıt Defteri Düzenleyicisi", "g", r"C:\Windows\regedit.exe"),
        u("Komut A", "h", r"C:\Windows\System32\cmd.exe"), u("Komut B", "i", r"C:\Windows\System32\cmd.exe"), u("Éclair", "j", "")]) }
    fn ad(k: &Katalog, q: &str) -> Vec<String> { k.ara(&Sorgu::yeni(q), |_| 0).iter().map(|x| k.l[x.0].ad.clone()).collect() }
    #[test] fn harf_sirasi() {
        let k = ornek();
        assert_eq!(k.harfler.iter().map(|x| x.0).collect::<String>(), "#CÇDEHIİKNU"); // Dosyalar, Hesap Makinesi ve Ekran görüntüsü de listede
        assert_eq!(k.harfler[0].1.len(), 1); assert_eq!(bas_harf("ışık"), 'I'); assert_eq!(bas_harf("ice"), 'İ'); assert_eq!(bas_harf("(x)"), 'X'); assert_eq!(bas_harf("…"), '#');
    }
    #[test] fn ek_adlarla_bulunur() {
        let k = ornek();
        assert_eq!(ad(&k, "notepad")[0], "Not Defteri"); assert_eq!(ad(&k, "regedit")[0], "Kayıt Defteri Düzenleyicisi"); assert_eq!(ad(&k, "7zip")[0], "7-Zip");
        assert!(!ad(&k, "uninstall").contains(&"Uninstall 7-Zip".to_string())); assert!(!ad(&k, "cmd").iter().any(|a| a.starts_with("Komut")), "aynı programı paylaşanlar program adıyla çıkmaz");
        assert_eq!(ad(&k, "duvar kağıdı"), ["Arka plan"]); assert_eq!(ad(&k, "wallpaper"), ["Arka plan"]); assert_eq!(ad(&k, "wifi ayarları")[0], "Wi-Fi"); assert_eq!(ad(&k, "ses ayar")[0], "Ses"); assert_eq!(ad(&k, "wifi")[0], "Wi-Fi"); assert_eq!(ad(&k, "guncelleme")[0], "Windows Update");
        assert_eq!(ad(&k, "ekran goruntusu")[0], "Ekran görüntüsü"); assert_eq!(ad(&k, "hesap")[0], "Hesap Makinesi"); assert_eq!(ad(&k, "ayarlar")[0], "Ayarlar");
    }
    #[test] fn ogrenilen_one_gecer_ama_kademeyi_asmaz() {
        let k = ornek();
        let l = k.ara(&Sorgu::yeni("k"), |y| if y.ends_with(r"\i") { 20 } else { 0 }); assert_eq!(k.l[l[0].0].ad, "Komut B");
        let l = k.ara(&Sorgu::yeni("defter"), |y| if y.ends_with(r"\g") { 70 } else { 0 }); assert_eq!(k.l[l[0].0].ad, "Kayıt Defteri Düzenleyicisi");
        let l = k.ara(&Sorgu::yeni("not"), |y| if !y.contains("Notepad") { 70 } else { 0 }); assert_eq!(k.l[l[0].0].ad, "Not Defteri");
    }
    #[test] fn sabitlenen_kimlik() { let k = ornek(); let x = k.l[0].uyg(); assert_eq!(x.kimlik, "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"); assert!(k.bul("wbd:hesap").is_some()); }
    #[test] fn her_tusta_yeterince_hizli() {
        let l: Vec<Uygulama> = (0..1500).map(|i| u(&format!("Örnek Uygulama {i} Düzenleyicisi"), &format!("x{i}"), "")).collect();
        let k = Katalog::kur(&l);
        let t = std::time::Instant::now();
        for q in ["o", "or", "orn", "ornek uyg", "dzn", "zzzz"] { k.ara(&Sorgu::yeni(q), |_| 0); }
        let ms = t.elapsed().as_millis(); println!("6 arama, 1500 uygulama: {ms} ms"); assert!(ms < 300);
    }
}
