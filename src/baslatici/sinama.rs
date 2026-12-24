//! Arayüz sınamaları: örnek verili sahte dünya, ekrana pencere açılmaz, program başlatılmaz.
use super::{dis::*, *};
use crate::{bar::{gorunum::{Yon, sinama::saatte}, panel::sinama::bar_kur}, cekirdek::{sahne::*, sinama_baslat}, gok, sistem::{konak::Uygulama, simge_cikar}};
use std::{cell::RefCell, path::Path};

const S32: &str = r"C:\Windows\System32\";
/// (ad, kimlik, simgesi alınacak Windows programı)
const UYG: &[(&str, &str, &str)] = &[
    ("Not Defteri", "Microsoft.WindowsNotepad_x!App", "notepad.exe"), ("Paint", "Microsoft.Paint_x!App", "mspaint.exe"), ("Hesap Makinesi", "Microsoft.WindowsCalculator_x!App", "calc.exe"), ("Komut İstemi", "cmd", "cmd.exe"), ("Kayıt Defteri Düzenleyicisi", "regedit", r"..\regedit.exe"), ("Görev Yöneticisi", "taskmgr", "Taskmgr.exe"),
    ("Dosya Gezgini", "Microsoft.Windows.Explorer", r"..\explorer.exe"), ("Denetim Masası", "Microsoft.Windows.ControlPanel", "control.exe"), ("Karakter Eşlem", "charmap", "charmap.exe"), ("Ekran Alıntısı Aracı", "Microsoft.ScreenSketch_x!App", "SnippingTool.exe"), ("Büyüteç", "magnify", "Magnify.exe"), ("Ekran Klavyesi", "osk", "osk.exe"),
    ("Ekran Okuyucusu", "narrator", "Narrator.exe"), ("Sistem Bilgisi", "msinfo", "msinfo32.exe"), ("Disk Temizleme", "cleanmgr", "cleanmgr.exe"), ("Sürücüleri Birleştir ve İyileştir", "dfrgui", "dfrgui.exe"), ("Performans İzleyicisi", "perfmon", "perfmon.exe"), ("Kaynak İzleyicisi", "resmon", "resmon.exe"),
    ("Olay Görüntüleyicisi", "eventvwr", "eventvwr.exe"), ("Uzak Masaüstü Bağlantısı", "mstsc", "mstsc.exe"), ("Windows PowerShell", "powershell", r"WindowsPowerShell\v1.0\powershell.exe"), ("Windows Bellek Tanılama", "mdsched", "MdSched.exe"), ("Sistem Yapılandırması", "msconfig", "msconfig.exe"), ("Yazı Tipi Görüntüleyicisi", "fontview", "fontview.exe"),
    ("Microsoft Edge", "MSEdge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), ("Windows Güvenliği", "Microsoft.SecHealthUI_x!App", "SecurityHealthSystray.exe"), ("İnternet Seçenekleri", "inetcpl", "iexpress.exe"), ("Çalıştır", "run", "rundll32.exe"), ("Hızlı Yardım", "quickassist", "quickassist.exe"), ("Ses Düzeyi Karıştırıcı", "sndvol", "SndVol.exe"),
    ("Renk Yönetimi", "colorcpl", "colorcpl.exe"), ("Kullanıcı Hesapları", "netplwiz", "Netplwiz.exe"), ("Faks ve Tarama", "wfs", "WFS.exe"), ("Adım Kaydedicisi", "psr", "psr.exe"), ("Lisans Durumu", "slui", "slui.exe"), ("Mobilite Merkezi", "mblctr", "mblctr.exe"), ("Ortam Yürütücüsü", "wmplayer", r"C:\Program Files\Windows Media Player\wmplayer.exe"), ("Türkçe Karakter Aracı", "eudcedit", "eudcedit.exe"),
    ("7-Zip Dosya Yöneticisi", "7zip", "compact.exe"), ("Uninstall Örnek", "un", "cttune.exe"),
];
fn exe(e: &str) -> String { if e.contains(':') { e.into() } else { format!("{S32}{e}") } }
fn uygulamalar() -> Vec<Uygulama> { UYG.iter().map(|(ad, k, e)| Uygulama { ad: (*ad).into(), yol: format!(r"shell:AppsFolder\{k}"), exe: exe(e) }).collect() }
const DOSYALAR: &[(&str, bool)] = &[(r"C:\Users\deniz\Documents\Sınav soruları.docx", false), (r"C:\Users\deniz\Documents\Okul\2026\Sınav takvimi 2026.xlsx", false), (r"C:\Users\deniz\Downloads\sinav-sonuc-belgesi.pdf", false), (r"C:\Users\deniz\Pictures\Sınıf fotoğrafı.png", false), (r"C:\Users\deniz\Documents\Sınıf", true), (r"C:\Users\deniz\Desktop\Notlar.txt", false), (r"C:\Users\deniz\Documents\Paris gezisi planı ve bütçe tablosu, son hâli.xlsx", false)];

/// Yapılanlar: "aç …", "yönetici …", "güç …", komutlar.
type Kayit = Rc<RefCell<Vec<String>>>;
struct Sahte { l: Kayit, dolu: bool, dizin_yok: bool, bekle: bool, simge: RefCell<HashMap<String, Option<Resim>>> }
impl Dis for Sahte {
    fn uygulamalar(&self, f: Box<dyn Fn(Arc<Vec<Uygulama>>) + Send + Sync>) { let l = if self.dolu { uygulamalar() } else { vec![] }; ui(move || f(Arc::new(l))) }
    fn simge_hazir(&self, yol: &str) -> Option<Resim> {
        let e = if let Some(k) = yol.strip_prefix(r"shell:AppsFolder\") { exe(UYG.iter().find(|u| u.1 == k)?.2) } else if yol.to_lowercase().ends_with(".exe") { yol.into() } else { return None };
        self.simge.borrow_mut().entry(e.clone()).or_insert_with(|| simge_cikar::cikar(&e, 96, false)).clone()
    }
    fn simge(&self, _: &str, _: Box<dyn FnOnce(Option<Resim>) + Send>) {}
    fn tazele(&self, _: Box<dyn Fn() + Send + Sync>) {}
    fn son_dosyalar(&self, f: Box<dyn FnOnce(Vec<Dosya>) + Send>) { let s = gok::unix(); let l = if self.dolu { [(3, 1200), (0, 9000), (6, 90_000), (2, 900_000)].iter().map(|(i, once)| Dosya::yeni(DOSYALAR[*i].0, false, s - once)).collect() } else { vec![] }; ui(move || f(l)) }
    fn dosya_ara(&self, yazi: &str, f: Yaniti) {
        self.l.borrow_mut().push(format!("ara {yazi}"));
        if self.bekle { return }
        let s = Sorgu::yeni(yazi);
        let l: Vec<Dosya> = DOSYALAR.iter().map(|d| Dosya::yeni(d.0, d.1, 0)).filter(|d| s.bul(&esle::Ad::yeni(&d.ad)).is_some()).collect();
        // iki parça halinde, ilk parça ikincide yinelenir
        f(Yanit { l: l.iter().take(2).cloned().collect(), ..Default::default() });
        f(Yanit { l, bitti: true, dizin_yok: self.dizin_yok });
    }
    fn adlarda_ara(&self, _: &str, _: Yaniti) {}
    fn hesapla(&self, i: &str) -> Option<String> { (i.replace(' ', "") == "128*12,5+64").then(|| "1.664,5".into()) }
    fn ac(&self, yol: &str, f: Box<dyn FnOnce(bool) + Send>) { self.l.borrow_mut().push(format!("aç {yol}")); let t = !yol.contains("regedit"); ui(move || f(t)) }
    fn yonetici(&self, yol: &str) { self.l.borrow_mut().push(format!("yönetici {yol}")) }
    fn klasorde(&self, yol: &str) { self.l.borrow_mut().push(format!("göster {yol}")) }
    fn guc(&self, g: Guc) { self.l.borrow_mut().push(format!("güç {g:?}")) }
    fn kullanici(&self) -> String { "deniz".into() }
}
fn sabitler() -> Vec<Uyg> {
    let u = |i: usize| Uyg { exe: exe(UYG[i].2), ..Uyg::yeni(UYG[i].0, &format!(r"shell:AppsFolder\{}", UYG[i].1)) };
    vec![Uyg::yeni("", "wbd:dosya"), u(24), u(0), Uyg::yeni("", "wbd:hesap"), Uyg { uyeler: vec![u(13), u(17), u(5), u(22)], ..Uyg::yeni("Bakım", "wbd:klasor:1") }, u(1), Uyg::yeni("", "wbd:ekran"), u(19)]
}
struct Kurulu { s: Sahne, bar: Sahne, l: Kayit }
#[derive(Clone)] struct Kur { ekran: (i32, i32), konum: u8, saat: f64, duvar: u32, sinir: Option<(f32, f32)>, dolu: bool, dizin_yok: bool, bekle: bool, gruplar: Option<&'static str> }
const GRUP: &str = "Araçlar=shell:AppsFolder\\taskmgr|shell:AppsFolder\\regedit|shell:AppsFolder\\Microsoft.Windows.ControlPanel|shell:AppsFolder\\cmd|shell:AppsFolder\\yok|wbd:hesap\r\nİnternet=shell:AppsFolder\\MSEdge|shell:AppsFolder\\mstsc|shell:AppsFolder\\quickassist\r\nMedya=shell:AppsFolder\\Microsoft.Paint_x!App|shell:AppsFolder\\sndvol\r\nErişilebilirlik ve yardım=shell:AppsFolder\\magnify|shell:AppsFolder\\osk|shell:AppsFolder\\narrator\r\n";
impl Default for Kur { fn default() -> Kur { Kur { ekran: (1920, 1080), konum: 0, saat: 17.2, duvar: 0x5B3A6E, sinir: None, dolu: true, dizin_yok: false, bekle: false, gruplar: Some(GRUP) } } }
fn dosyalar_dursun() { assert!(dongu::bekle(3000, dis::yazildi)) }
fn ac(k: Kur) -> Kurulu {
    sinama_baslat();
    dosyalar_dursun();
    let _ = std::fs::remove_file(ayar::yol(kullanim::DOSYA));
    match k.gruplar { Some(g) => { ayar::yaz(gruplar::DOSYA, g); } None => { let _ = std::fs::remove_file(ayar::yol(gruplar::DOSYA)); } }
    saatte(k.saat, k.duvar);
    kabuk::sabit_kur(if k.dolu { sabitler() } else { vec![] });
    let l: Kayit = Rc::default();
    let l2 = l.clone();
    kabuk::isleyen(move |k| { let m = match k { Komut::SabitDegis(u) => { let mut s = kabuk::sabitler(); crate::bar::model::degistir(&mut s, &u); kabuk::sabit_kur(s); format!("sabit {}", u.yol) } Komut::Surukle(u, y) => format!("sürükle {} {}", u.yol, y.1 > 0), k => format!("{k:?}") }; l2.borrow_mut().push(m) });
    let (bar, yer) = bar_kur(k.ekran, k.konum);
    let p = kur_dis(Rc::new(Sahte { l: l.clone(), dolu: k.dolu, dizin_yok: k.dizin_yok, bekle: k.bekle, simge: Default::default() }));
    p.ile::<P, _>(|v, _| v.i.sinir = k.sinir);
    assert!(dongu::bekle(5000, || p.ile::<P, _>(|v, _| (v.i.geldi || !k.dolu) && (!v.i.gruplar.is_empty() || v.i.grupsuz)).unwrap()), "veri gelmedi");
    let hiza = if k.konum >= 2 { yer.uzun / 2.0 } else { 33.0 };
    panel::ac::<BaslaticiIcerik>(&p, yer, hiza, if k.konum >= 2 { 0.5 } else { 0.0 });
    let s = Sahne { p }; s.durul(); bar.durul();
    Kurulu { s, bar, l }
}
impl Kurulu {
    fn v<R>(&self, f: impl FnOnce(&mut BaslaticiIcerik) -> R) -> R { self.s.p.ile::<P, _>(|v, _| f(&mut v.i)).unwrap() }
    fn adlar(&self) -> Vec<String> { self.v(|v| v.yer.iter().map(|y| y.ad.clone()).collect()) }
    fn secili(&self) -> String { self.v(|v| v.secili.and_then(|i| v.yer.get(i)).map(|y| y.ad.clone()).unwrap_or_default()) }
    fn gun(&self) -> Vec<String> { std::mem::take(&mut *self.l.borrow_mut()) }
    fn yaz(&self, m: &str) { self.s.yaz(m); self.s.durul() }
    fn menu(&self, ad: &str) -> Sahne { self.s.sag_tikla(ad); sahne_bul::<MenuGorunum>().expect("menü") }
    /// Paneli barıyla birlikte, sahte masaüstünde kaydeder.
    fn resim(&self, ad: &str, k: &Kur) { self.s.durul(); let g = gok::simdi(); let mut m = Masa::yeni(k.ekran.0 as u32, k.ekran.1 as u32, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440)); m.koy(&self.bar.p).koy(&self.s.p); m.kaydet(Path::new(&format!("target/baslatici-{ad}.png"))) }
    fn kesit(&self, ad: &str) { let p = crate::cekirdek::t().panel; self.s.kaydet(Path::new(&format!("target/baslatici-{ad}.png")), Some((p.karis(Renk::SIYAH, 0.5), p.karis(Renk::SIYAH, 0.3)))) }
}
impl Drop for Kurulu { fn drop(&mut self) { panel::hemen_kapat::<BaslaticiIcerik>(&self.s.p); self.s.p.kapat(); self.bar.p.kapat(); dongu::pompala(2); kabuk::sabit_kur(vec![]); gok::ani_sabitle(None) } }

#[test] fn goruntuler() {
    let k = Kur::default();
    { let b = ac(k.clone()); b.resim("ev-aksam", &k); b.kesit("ev"); b.s.tekerle(300.0, 400.0, -6.0); b.kesit("liste"); }
    { let b = ac(Kur { saat: 13.0, duvar: 0x78A9D8, ..k.clone() }); b.yaz("ekran"); b.resim("ara-gunduz", &Kur { saat: 13.0, ..k.clone() }); b.kesit("ara"); }
    { let b = ac(Kur { saat: 23.5, duvar: 0x0C1230, ..k.clone() }); b.yaz("sınav"); b.kesit("dosya-gece"); b.s.tikla("Aramayı temizle"); b.yaz("128*12,5+64"); b.kesit("hesap"); b.s.t(VK_RETURN); b.kesit("hesap-kopya"); }
}
#[test] fn arama_ve_acma() {
    let b = ac(Kur::default());
    b.yaz("not"); assert_eq!(b.secili(), "Not Defteri"); assert_eq!(b.adlar().last().unwrap(), "Notlar.txt");
    b.s.t(VK_RETURN); b.s.durul();
    let l = b.gun(); assert!(l.contains(&r"aç shell:AppsFolder\Microsoft.WindowsNotepad_x!App".into()) && l.contains(&"PanelKapat".into()), "{l:?}");
    assert_eq!(b.v(|v| v.kullanim.puan(r"shell:AppsFolder\Microsoft.WindowsNotepad_x!App", gok::unix())), 20);
}
