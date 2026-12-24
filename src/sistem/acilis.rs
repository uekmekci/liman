//! Windows ile birlikte başlama (zamanlanmış görev; olmazsa Run kaydı) ve "Gezgin yerine aç" kaydı.
//!
//! Görev yeğlenir: Windows, Run girişlerini sıraya koyup geciktirir. Kısıtlı hesapta görev kurulamıyorsa Run kaydı yazılır.
//! Exe bir bulut ya da ağ sürücüsündeyse o sürücü oturumdan sonra gelir: bulunamayan exe dakikada bir yeniden denenir.
use super::ortak::{dosya_adi, sid, yazi};
use crate::cekirdek::{ayar, is, is_sonra, sinamada, ui};
use windows::{
    Win32::{Foundation::*, System::{Com::*, Registry::*, TaskScheduler::*, Variant::VARIANT}},
    core::*,
};

const AD: &str = "WinBarDesktop";
/// Programın eski adları: girişleri temizlenir.
const ESKI: [&str; 2] = ["Liman", "Kabuk"];
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Görev Yöneticisi'nin "Başlangıç uygulamaları" sayfası buraya yazar: ilk bayt tekse kullanıcı kapatmış.
const ONAY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const SINIF: &str = r"Software\Classes";

/// Kayıt defteri (HKCU) ve Görev Zamanlayıcı; sınamada sahtesi geçer.
trait Sistem {
    fn oku(&self, yol: &str, ad: &str) -> Option<String>;
    fn yaz(&mut self, yol: &str, ad: &str, d: &str) -> bool;
    fn sil(&mut self, yol: &str, ad: &str);
    fn dal_sil(&mut self, yol: &str);
    fn kapatilmis(&self, ad: &str) -> bool;
    /// Görev varsa (komutu, etkin mi).
    fn gorev(&self, ad: &str) -> Option<(String, bool)>;
    fn gorev_kur(&mut self, ad: &str, xml: &str) -> bool;
    fn gorev_sil(&mut self, ad: &str);
}
/// Run değerindeki programın yolu (tırnaklar ve parametreler atılır).
fn komuttaki(d: &str) -> &str { let d = d.trim(); match d.strip_prefix('"') { Some(k) => k.split('"').next().unwrap_or(k), None => d } }
fn run(s: &impl Sistem) -> Option<String> { s.oku(RUN, AD).filter(|_| !s.kapatilmis(AD)) }
fn acik(s: &impl Sistem) -> bool { run(s).is_some() || s.gorev(AD).is_some_and(|g| g.1) }
/// Eski adla kalmış ve gerçekten bizim olan giriş (aynı adlı başka programa dokunulmaz).
fn eski_giris(s: &impl Sistem) -> Vec<&'static str> { ESKI.into_iter().filter(|e| s.oku(RUN, e).is_some_and(|d| { let a = dosya_adi(komuttaki(&d)).to_lowercase(); ["liman.exe", "kabuk.exe", "winbardesktop.exe"].contains(&a.as_str()) })).collect() }
fn ayarla(s: &mut impl Sistem, ac: bool, exe: &str, kim: &str) -> bool {
    for e in eski_giris(s) { s.sil(RUN, e) }
    if !ac { s.sil(RUN, AD); s.sil(ONAY, AD); s.gorev_sil(AD); return acik(s) }
    if s.gorev_kur(AD, &gorev_xml(exe, kim)) { s.sil(RUN, AD); s.sil(ONAY, AD) }
    else { s.gorev_sil(AD); s.sil(ONAY, AD); s.yaz(RUN, AD, &format!("\"{exe}\"")); }
    acik(s)
}
/// Exe taşındıysa ya da eski adla kayıtlıysa düzeltir; kapalıysa (Görev Yöneticisi'nden kapatıldıysa da) dokunmaz. Dönen: "geçici", "kapalı", "yerinde", "görev", "kayıt".
fn onar_ic(s: &mut impl Sistem, exe: &str, kim: &str) -> &'static str {
    if gecici(exe) { return "geçici" } // zip'in içinden açılan kopya yarın yok: kurulu kopyanın kayıtları kalsın
    if gezgin_acik(s) && s.oku(&format!(r"{SINIF}\Directory\shell\wbd\command"), "").as_deref() != Some(&gezgin_komutu(exe)) { gezgin_ayarla(s, true, exe); }
    let eski = !eski_giris(s).is_empty();
    if !eski && !acik(s) { return "kapalı" }
    if !eski && s.gorev(AD).is_some_and(|g| g.1 && g.0.eq_ignore_ascii_case(exe)) && s.oku(RUN, AD).is_none() { return "yerinde" }
    ayarla(s, true, exe, kim);
    if s.gorev(AD).is_some() { "görev" } else { "kayıt" }
}
fn kacis(m: &str) -> String { m.chars().map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&apos;".into(), c => c.to_string() }).collect() }
/// Öncelik 4 yazılmazsa görev 7 ile (düşük işlemci, disk, bellek) başlar ve bardan açılan her program bunu devralır.
fn gorev_xml(exe: &str, kim: &str) -> String {
    let (e, k) = (kacis(exe), kacis(kim));
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{k}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{k}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority><RestartOnFailure><Interval>PT1M</Interval><Count>10</Count></RestartOnFailure></Settings>
  <Actions Context="Author"><Exec><Command>{e}</Command></Exec></Actions>
</Task>"#)
}
/// Yeniden denemesi olmayan görev 2.x'ten kalmadır: komutu tanınmaz, onarılırken yenisi kurulur.
fn xml_komutu(x: &str) -> String { if x.contains("<RestartOnFailure>") { xml_exe(x) } else { String::new() } }
fn xml_exe(x: &str) -> String { x.split_once("<Command>").and_then(|(_, k)| k.split_once("</Command>")).map(|(k, _)| k.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")).unwrap_or_default() }

// ---------- klasörler Dosyalar ile açılsın
fn gezgin_komutu(exe: &str) -> String { format!("\"{exe}\" --dosya \"%1\"") }
fn gezgin_acik(s: &impl Sistem) -> bool { s.oku(&format!(r"{SINIF}\Directory\shell"), "").as_deref() == Some("wbd") }
/// Kapatınca eskisi geri gelsin diye önceki varsayılan, kendi dalımızda saklanır.
const ONCEKI: &str = "onceki";
fn gezgin_ayarla(s: &mut impl Sistem, ac: bool, exe: &str) -> bool {
    for sinif in ["Directory", "Drive"] {
        let k = format!(r"{SINIF}\{sinif}\shell");
        if ac {
            // önce komut, en son varsayılan: yarıda kalırsa klasörler yine Gezgin ile açılır
            if s.yaz(&format!(r"{k}\wbd\command"), "", &gezgin_komutu(exe)) && s.yaz(&format!(r"{k}\wbd"), "", "Dosyalar'da aç") {
                if let Some(e) = s.oku(&k, "").filter(|e| e != "wbd" && !e.is_empty()) { s.yaz(&format!(r"{k}\wbd"), ONCEKI, &e); }
                s.yaz(&k, "", "wbd");
            }
        } else {
            if s.oku(&k, "").as_deref() == Some("wbd") { match s.oku(&format!(r"{k}\wbd"), ONCEKI) { Some(e) => { s.yaz(&k, "", &e); } None => s.sil(&k, "") } }
            s.dal_sil(&format!(r"{k}\wbd"));
        }
    }
    gezgin_acik(s)
}

// ---------- gerçek Windows
struct Win { gorevler: Option<ITaskFolder> }
impl Win {
    /// Görev Zamanlayıcı kapalıysa görevsiz çalışır.
    fn yeni() -> Win {
        let b = || -> Result<ITaskFolder> { unsafe { let _ = CoIncrementMTAUsage(); let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?; let v = VARIANT::default(); s.Connect(&v, &v, &v, &v)?; s.GetFolder(&BSTR::from("\\")) } };
        Win { gorevler: b().map_err(|e| ayar::kaydet_satir("hata.txt", &format!("Görev Zamanlayıcı açılamadı: {:08X}", e.code().0))).ok() }
    }
}
impl Sistem for Win {
    fn oku(&self, yol: &str, ad: &str) -> Option<String> {
        let (y, a, mut b, mut n) = (HSTRING::from(yol), HSTRING::from(ad), vec![0u16; 2048], 4096);
        (unsafe { RegGetValueW(HKEY_CURRENT_USER, &y, &a, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) } == ERROR_SUCCESS).then(|| yazi(&b))
    }
    fn yaz(&mut self, yol: &str, ad: &str, d: &str) -> bool { let v: Vec<u16> = d.encode_utf16().chain([0]).collect(); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(yol), &HSTRING::from(ad), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2) == ERROR_SUCCESS } }
    fn sil(&mut self, yol: &str, ad: &str) { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(yol), &HSTRING::from(ad)); } }
    fn dal_sil(&mut self, yol: &str) { unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(yol)); } }
    fn kapatilmis(&self, ad: &str) -> bool { let (mut b, mut n) = ([0u8; 64], 64); unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(ONAY), &HSTRING::from(ad), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) == ERROR_SUCCESS && b[0] & 1 == 1 } }
    fn gorev(&self, ad: &str) -> Option<(String, bool)> { unsafe { let g = self.gorevler.as_ref()?.GetTask(&BSTR::from(ad)).ok()?; Some((xml_komutu(&String::from_utf16_lossy(&g.Xml().ok()?)), g.Enabled().is_ok_and(|e| e.as_bool()))) } }
    fn gorev_kur(&mut self, ad: &str, xml: &str) -> bool { let v = VARIANT::default(); self.gorevler.as_ref().is_some_and(|k| unsafe { k.RegisterTask(&BSTR::from(ad), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &v, &v, TASK_LOGON_INTERACTIVE_TOKEN, &v) }.is_ok()) }
    fn gorev_sil(&mut self, ad: &str) { if let Some(k) = &self.gorevler { unsafe { let _ = k.DeleteTask(&BSTR::from(ad), 0); } } }
}
fn exe() -> String { std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default() }

/// Açılışta başlıyor mu: arka planda okunur.
pub fn oku(f: impl FnOnce(bool) + Send + 'static) { if sinamada() { return ui(move || f(false)) } is_sonra(|| acik(&Win::yeni()), f) }
/// Aç / kapat; sonuçta geçerli durum döner.
pub fn kur(ac: bool, f: impl FnOnce(bool) + Send + 'static) { if sinamada() { return ui(move || f(ac)) } is_sonra(move || kur_ic(&mut Win::yeni(), ac, &exe(), &sid()), f) }
/// Zip'in içinden (geçici klasörden) çalışan kopya yazılmaz: sonraki oturumda yerinde olmaz, kurulu kopyanın kaydı da ezilirdi.
fn kur_ic(s: &mut impl Sistem, ac: bool, exe: &str, kim: &str) -> bool { if ac && gecici(exe) { acik(s) } else { ayarla(s, ac, exe, kim) } }
fn gezgin_kur_ic(s: &mut impl Sistem, ac: bool, exe: &str) -> bool { if ac && gecici(exe) { gezgin_acik(s) } else { gezgin_ayarla(s, ac, exe) } }
/// İlk açılışta "Böyle kalsın" denince: Windows ile birlikte açılmayı kurar.
pub fn ilk_kur(f: impl FnOnce(bool) + Send + 'static) { if !ayar::deneme().is_empty() { return ui(move || f(false)) } kur(true, f) }
/// Windows ile birlikte açılan kopyamızın (2.x de olabilir) exe'si.
pub fn kayitli_exe_esz() -> Option<String> {
    let s = Win::yeni();
    let g = s.gorevler.as_ref().and_then(|k| unsafe { k.GetTask(&BSTR::from(AD)).ok()?.Xml().ok() }).map(|x| xml_exe(&String::from_utf16_lossy(&x))).filter(|k| !k.is_empty());
    g.or_else(|| [AD].iter().chain(&ESKI).find_map(|a| s.oku(RUN, a)).map(|d| komuttaki(&d).into()))
}
fn gecici(exe: &str) -> bool { ayar::gecici(exe.as_ref()) }
/// Exe taşındıysa kaydı düzeltir (açılışta, düşük öncelikte). Zorla kapatılmış önceki kopyadan gizli kalan görev çubuğunu da geri getirir.
pub fn onar() { if !sinamada() && ayar::deneme().is_empty() { is(|| { super::cubuk::artigi_temizle_esz(); super::prtsc::tazele_esz(); onar_esz(); }) } }
/// `--acilis`: onarır ve sonucu söyler ("geçici", "kapalı", "yerinde", "görev", "kayıt").
pub fn onar_esz() -> &'static str { onar_ic(&mut Win::yeni(), &exe(), &sid()) }
/// Klasörler Windows Gezgini yerine Dosyalar ile açılsın mı.
pub fn gezgin_oku(f: impl FnOnce(bool) + Send + 'static) { if sinamada() { return ui(move || f(false)) } is_sonra(|| gezgin_acik(&Win { gorevler: None }), f) }
pub fn gezgin_kur(ac: bool, f: impl FnOnce(bool) + Send + 'static) { if sinamada() { return ui(move || f(ac)) } is_sonra(move || gezgin_kur_esz(ac), f) }
/// Açılış girişini ve klasör kaydını siler. Dönen: hangileri vardı.
pub fn kaldir_esz() -> (bool, bool) { let mut s = Win::yeni(); let v = (acik(&s), gezgin_acik(&s)); ayarla(&mut s, false, &exe(), &sid()); gezgin_ayarla(&mut s, false, &exe()); v }
/// `--gezgin 1` / `--gezgin 0`.
pub fn gezgin_kur_esz(ac: bool) -> bool { gezgin_kur_ic(&mut Win { gorevler: None }, ac, &exe()) }

#[cfg(test)]
mod sinama {
    use super::*;
    use std::collections::BTreeMap;
    const EXE: &str = r"D:\Şu & bu\WinBarDesktop.exe";
    #[derive(Default)]
    struct Sahte { k: BTreeMap<(String, String), String>, g: BTreeMap<String, (String, bool)>, kisitli: bool, kapatilan: bool }
    impl Sahte { fn koy(mut self, yol: &str, ad: &str, d: &str) -> Self { self.k.insert((yol.into(), ad.into()), d.into()); self } fn gorevli(mut self, exe: &str, acik: bool) -> Self { self.g.insert(AD.into(), (exe.into(), acik)); self } }
    impl Sistem for Sahte {
        fn oku(&self, y: &str, a: &str) -> Option<String> { self.k.get(&(y.into(), a.into())).cloned() }
        fn yaz(&mut self, y: &str, a: &str, d: &str) -> bool { self.k.insert((y.into(), a.into()), d.into()); true }
        fn sil(&mut self, y: &str, a: &str) { if y == ONAY { self.kapatilan = false } self.k.remove(&(y.into(), a.into())); }
        fn dal_sil(&mut self, y: &str) { let alt = format!(r"{y}\"); self.k.retain(|k, _| k.0 != y && !k.0.starts_with(&alt)) }
        fn kapatilmis(&self, _: &str) -> bool { self.kapatilan }
        fn gorev(&self, a: &str) -> Option<(String, bool)> { self.g.get(a).cloned() }
        fn gorev_kur(&mut self, a: &str, x: &str) -> bool { if !self.kisitli { self.g.insert(a.into(), (xml_komutu(x), true)); } !self.kisitli }
        fn gorev_sil(&mut self, a: &str) { self.g.remove(a); }
    }
    #[test] fn ac_kapat() {
        let mut s = Sahte::default().koy(RUN, "Liman", r#""C:\eski\Liman.exe""#).koy(RUN, "Kabuk", r"C:\Başka\Program.exe").koy(RUN, AD, "x");
        assert!(ayarla(&mut s, true, EXE, "S-1-5-21")); assert_eq!(s.gorev(AD), Some((EXE.into(), true)));
        assert_eq!((s.oku(RUN, AD), s.oku(RUN, "Liman")), (None, None)); assert!(s.oku(RUN, "Kabuk").is_some(), "adı benzeyen başka program silinmez");
        assert!(!ayarla(&mut s, false, EXE, "")); assert!(s.g.is_empty() && !acik(&s));
        // kısıtlı hesap: Run kaydı
        let mut s = Sahte { kisitli: true, kapatilan: true, ..Default::default() };
        assert!(ayarla(&mut s, true, EXE, "")); assert_eq!(s.oku(RUN, AD), Some(format!("\"{EXE}\""))); assert!(!ayarla(&mut s, false, EXE, ""));
    }
    #[test] fn onarma() {
        assert_eq!((xml_komutu(&gorev_xml(EXE, "S-1")), xml_komutu("<Command>C:\\2.x.exe</Command>")), (EXE.into(), String::new())); assert_eq!(xml_exe("<Command>C:\\a &amp; b\\2.x.exe</Command>"), r"C:\a & b\2.x.exe");
        let g = std::env::temp_dir().join(format!("wbd-gecici-{}.exe", std::process::id())); std::fs::write(&g, b"").unwrap(); assert!(gecici(&g.to_string_lossy()) && !gecici(&exe()));
        // zip'in içinden açılan kopya, kurulu kopyanın görevini ve klasör kaydını kendine çevirmez: geçici klasör silinince ikisi de boşa düşerdi
        let mut s = Sahte::default().gorevli(EXE, true); gezgin_ayarla(&mut s, true, EXE); let k = s.k.clone();
        let e = g.to_string_lossy(); assert_eq!(onar_ic(&mut s, &e, ""), "geçici"); assert!(kur_ic(&mut s, true, &e, "") && gezgin_kur_ic(&mut s, true, &e), "kullanıcı elle açsa da"); assert_eq!((s.gorev(AD).unwrap().0, s.k.clone()), (EXE.into(), k));
        assert!(!kur_ic(&mut s, false, &e, "") && !gezgin_kur_ic(&mut s, false, &e), "kapatmak her zaman olur"); let _ = std::fs::remove_file(&g);
        assert_eq!(onar_ic(&mut Sahte::default(), EXE, ""), "kapalı");
        let mut s = Sahte::default().gorevli(r"C:\eski\WinBarDesktop.exe", true); assert_eq!(onar_ic(&mut s, EXE, ""), "görev"); assert_eq!(s.gorev(AD).unwrap().0, EXE); assert_eq!(onar_ic(&mut s, EXE, ""), "yerinde");
        let mut s = Sahte::default().koy(RUN, "Kabuk", r#""C:\x\Kabuk.exe" -a"#); assert_eq!(onar_ic(&mut s, EXE, ""), "görev"); assert!(s.oku(RUN, "Kabuk").is_none());
        let mut s = Sahte { kisitli: true, ..Default::default() }.koy(RUN, AD, "\"C:\\eski.exe\""); assert_eq!(onar_ic(&mut s, EXE, ""), "kayıt"); assert_eq!(komuttaki(&s.oku(RUN, AD).unwrap()), EXE);
        // kullanıcı Görev Yöneticisi'nden ya da Görev Zamanlayıcı'dan kapatmış: yeniden açılmaz
        assert_eq!(onar_ic(&mut Sahte { kapatilan: true, ..Default::default() }.koy(RUN, AD, "x"), EXE, ""), "kapalı");
        let mut s = Sahte::default().gorevli(r"C:\eski.exe", false); assert_eq!(onar_ic(&mut s, EXE, ""), "kapalı"); assert_eq!(s.gorev(AD).unwrap(), (r"C:\eski.exe".into(), false));
    }
    #[test] fn gezgin() {
        let mut s = Sahte::default(); assert!(!gezgin_acik(&s)); assert!(gezgin_ayarla(&mut s, true, EXE));
        for c in ["Directory", "Drive"] { let k = |y: &str| s.oku(&format!(r"Software\Classes\{c}\shell{y}"), ""); assert_eq!((k(""), k(r"\wbd"), k(r"\wbd\command")), (Some("wbd".into()), Some("Dosyalar'da aç".into()), Some(format!("\"{EXE}\" --dosya \"%1\"")))) }
        // exe taşındı: komut yenilenir, açılışta başlama kapalı kalır
        assert_eq!(onar_ic(&mut s, r"E:\w.exe", ""), "kapalı"); assert_eq!(s.oku(r"Software\Classes\Drive\shell\wbd\command", "").unwrap(), "\"E:\\w.exe\" --dosya \"%1\"");
        assert!(!gezgin_ayarla(&mut s, false, EXE)); assert!(s.k.is_empty());
        // başka programın varsayılanına dokunulmaz
        let mut s = Sahte::default().koy(r"Software\Classes\Directory\shell", "", "baska"); gezgin_ayarla(&mut s, false, EXE); assert_eq!(s.k.len(), 1);
        // açıp kapatınca önceki varsayılan geri gelir (araya ikinci bir açma girse de)
        gezgin_ayarla(&mut s, true, EXE); gezgin_ayarla(&mut s, true, EXE); assert!(gezgin_acik(&s)); gezgin_ayarla(&mut s, false, EXE); assert_eq!((s.k.len(), s.oku(r"Software\Classes\Directory\shell", "").as_deref()), (1, Some("baska")));
    }
    #[test] fn gorev_metni() {
        let x = gorev_xml(EXE, r"PC\Ali <veli>");
        assert!(x.contains("<Priority>4</Priority>") && x.contains("PT0S") && x.contains(r"PC\Ali &lt;veli&gt;") && x.contains("Şu &amp; bu")); assert_eq!(xml_komutu(&x), EXE); assert_eq!(xml_komutu("bozuk"), "");
        assert_eq!((komuttaki(r#""C:\a b\x.exe" -y"#), komuttaki(r"C:\a b\x.exe")), (r"C:\a b\x.exe", r"C:\a b\x.exe"));
    }
    /// İlk açılışta görevler ana iş parçacığında, ondan önce sorulur: iş parçacığını çok parçalı COM'a sokarsa sürükle-bırak bütün oturum ölür. Yalnız okur.
    #[test] fn sorgu_com_kipini_bozmaz() { std::thread::spawn(|| { let _ = kayitli_exe_esz(); assert!(unsafe { windows::Win32::System::Ole::OleInitialize(None) }.is_ok()); }).join().unwrap() }
    /// Yalnız okur: `cargo test --profile hizli gercek_acilis -- --ignored --nocapture`
    #[test] #[ignore] fn gercek_acilis() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let w = Win::yeni(); println!("zamanlayıcı {} · açık {} · görev {} · gezgin {}", w.gorevler.is_some(), acik(&w), w.gorev(AD).is_some(), gezgin_acik(&w));
        // XML'i Windows'a yalnız doğrulatır, kaydetmez
        let v = VARIANT::default();
        let r = unsafe { w.gorevler.as_ref().unwrap().RegisterTask(&BSTR::from(AD), &BSTR::from(gorev_xml(EXE, &sid())), TASK_VALIDATE_ONLY.0, &v, &v, TASK_LOGON_INTERACTIVE_TOKEN, &v) };
        println!("görev metni geçerli: {:?}", r.as_ref().err().map(|e| e.code()));
    }
}
