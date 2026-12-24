//! Arayüz sınamaları: örnek verili sahte dünya, ekrana pencere açılmaz, program başlatılmaz.
use super::{dis::*, *};
use crate::{bar::{gorunum::sinama::saatte, panel::sinama::bar_kur}, cekirdek::{menu::MenuGorunum, sahne::*, sinama_baslat}, gok, sistem::{konak::Uygulama, simge_cikar}};
use std::{cell::RefCell, path::Path};

const S32: &str = r"C:\Windows\System32\";
/// (ad, kimlik, simgesi alınacak Windows programı)
const UYG: &[(&str, &str, &str)] = &[
    ("Not Defteri", "Microsoft.WindowsNotepad_x!App", "notepad.exe"), ("Paint", "Microsoft.Paint_x!App", "mspaint.exe"), ("Hesap Makinesi", "Microsoft.WindowsCalculator_x!App", "calc.exe"), ("Komut İstemi", "cmd", "cmd.exe"), ("Kayıt Defteri Düzenleyicisi", "regedit", r"C:\Windows\regedit.exe"), ("Görev Yöneticisi", "taskmgr", "Taskmgr.exe"),
    ("Dosya Gezgini", "Microsoft.Windows.Explorer", r"C:\Windows\explorer.exe"), ("Denetim Masası", "Microsoft.Windows.ControlPanel", "control.exe"), ("Karakter Eşlem", "charmap", "charmap.exe"), ("Ekran Alıntısı Aracı", "Microsoft.ScreenSketch_x!App", "SnippingTool.exe"), ("Büyüteç", "magnify", "Magnify.exe"), ("Ekran Klavyesi", "osk", "osk.exe"),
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
    fn uygulamalar(&self, f: Box<dyn Fn(Arc<Vec<Uygulama>>) + Send + Sync>) { if self.dolu { ui(move || f(Arc::new(uygulamalar()))) } } // boş bilgisayar: liste hâlâ okunuyor
    fn simge_hazir(&self, yol: &str) -> Option<Resim> {
        let e = if let Some(k) = yol.strip_prefix(r"shell:AppsFolder\") { exe(UYG.iter().find(|u| u.1 == k)?.2) } else if yol.to_lowercase().ends_with(".exe") { yol.into() } else { let d = std::env::current_dir().unwrap().join("target\\sinama"); let _ = std::fs::create_dir_all(&d); let y = d.join(format!("tür.{}", yol.rsplit_once('.')?.1)); let _ = std::fs::write(&y, b""); y.to_string_lossy().into() };
        self.simge.borrow_mut().entry(e.clone()).or_insert_with(|| simge_cikar::cikar(&e, 96, false)).clone()
    }
    fn simge(&self, _: &str, _: Box<dyn FnOnce(Option<Resim>) + Send>) {}
    fn tazele(&self) {}
    fn adlari_tazele(&self, _: Box<dyn Fn() + Send + Sync>) { self.l.borrow_mut().push("adlar".into()) }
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
struct Kurulu { s: Sahne, bar: Sahne, l: Kayit, yer: panel::BarYeri }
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
    Kurulu { s, bar, l, yer }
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
    { let b = ac(k.clone()); b.resim("ev-aksam", &k); b.kesit("ev"); b.s.tekerle(300.0, 400.0, -6.0); b.kesit("liste"); b.s.tikla("U harfi"); b.kesit("liste-son"); }
    { let k = Kur { saat: 13.0, duvar: 0x78A9D8, ..k.clone() }; let b = ac(k.clone()); b.yaz("ekran"); b.resim("ara-gunduz", &k); b.kesit("ara"); b.s.t(VK_DOWN); b.s.t(VK_DOWN); b.kesit("ara-secim"); let m = b.menu("Ekran Klavyesi"); m.kaydet(Path::new("target/baslatici-menu.png"), Some((Renk::h(0x3A4A60), Renk::h(0x1A2433)))); m.t(VK_ESCAPE); }
    { let b = ac(Kur { saat: 23.5, duvar: 0x0C1230, ..k.clone() }); b.yaz("sınav"); b.kesit("dosya-gece"); b.s.tikla("Aramayı temizle"); b.yaz("128*12,5+64"); b.kesit("hesap"); b.s.t(VK_RETURN); b.kesit("hesap-kopya"); b.s.tikla("Aramayı temizle"); b.yaz("qwxz"); b.kesit("yok"); }
    { let b = ac(k.clone()); b.s.tikla("Araçlar grubu"); b.kesit("grup"); let m = b.menu("Komut İstemi"); m.tikla("Gruba ekle"); m.durul(); m.t(VK_ESCAPE); b.v(|v| v.adla(AdNe::Yeni("wbd:ekran".into()))); b.s.p.yenile(); b.s.durul(); b.yaz("Sık kullandıklarım"); b.kesit("yeni-grup"); }
    // sürüklerken: grup şeridi ve gruplar arası sıra
    { let b = ac(k.clone()); let (a, h) = (b.s.bul("Paint").unwrap(), b.s.bul("Medya grubu").unwrap()); b.s.bas(Dugme::Sol, a.mx(), a.my()); b.s.fare(a.mx() - 40.0, a.my() + 60.0); b.s.fare(290.0, 590.0); b.kesit("surukle"); b.s.t(VK_ESCAPE); b.s.birak(Dugme::Sol, 300.0, 300.0);
      let a = b.s.bul("Araçlar grubu").unwrap(); b.s.bas(Dugme::Sol, a.mx(), a.my()); b.s.fare(a.mx() + 80.0, a.my() + 10.0); b.s.fare(h.sag_x() - 30.0, h.my()); b.kesit("grup-sira"); b.s.t(VK_ESCAPE); b.s.birak(Dugme::Sol, h.mx(), h.my()); }
    // dar ve alçak ekran, yandaki ve üstteki bar, boş bilgisayar, kapalı dizin
    { let k = Kur { ekran: (1366, 768), sinir: Some((560.0, 420.0)), saat: 9.0, duvar: 0x2F5D43, ..k.clone() }; let b = ac(k.clone()); b.resim("alcak", &k); }
    { let b = ac(Kur { sinir: Some((360.0, 480.0)), ..k.clone() }); b.kesit("dar"); b.yaz("ses"); b.kesit("dar-ara"); }
    for (konum, ad) in [(1, "ust"), (2, "sol"), (3, "sag")] { let k = Kur { ekran: (2400, 1400), konum, saat: 11.0, duvar: 0x2F5D43, ..k.clone() }; let b = ac(k.clone()); b.resim(ad, &k); }
    { let b = ac(Kur { dolu: false, ..k.clone() }); b.s.zaman_ileri(400.0); b.kesit("yukleniyor"); b.s.zaman_ileri(11_000.0); assert!(b.s.p.ile::<P, _>(|v, _| !v.i.okunamadi).unwrap(), "süren okuma hata sayıldı"); b.v(|v| v.liste_geldi(None)); b.s.p.yenile(); b.kesit("liste-yok"); }
    { let b = ac(Kur { dizin_yok: true, ..k.clone() }); b.yaz("sınıf"); b.kesit("dizin-yok"); }
    { let b = ac(Kur { bekle: true, ..k.clone() }); b.yaz("not"); b.s.zaman_ileri(500.0); b.kesit("araniyor"); assert!(b.v(|v| v.araniyor.is_some())); }
}
#[test] fn arama_ve_acma() {
    let b = ac(Kur::default());
    b.yaz("n"); b.yaz("ot"); assert_eq!(b.secili(), "Not Defteri"); assert_eq!(b.adlar(), ["Not Defteri", "Notlar.txt"]);
    b.s.t(VK_RETURN); b.s.durul();
    let l = b.gun(); assert!(l.contains(&r"aç shell:AppsFolder\Microsoft.WindowsNotepad_x!App".into()) && l.contains(&"PanelKapat".into()), "{l:?}");
    assert_eq!(b.v(|v| v.kullanim.puan(r"shell:AppsFolder\Microsoft.WindowsNotepad_x!App", gok::unix())), 20);
    dosyalar_dursun(); assert!(ayar::oku(kullanim::DOSYA).unwrap().contains("Notepad"), "öğrenilen kalıcı");
    // yönetici, ayar sayfası, kendi ayarlarımız, web, dosya
    let dene = |yaz: &str, ctrl: bool| { b.s.t(VK_HOME); b.v(|v| { v.sorgu.clear(); v.sorgu_degisti(); v.odak_ara() }); b.yaz(yaz); b.gun(); b.s.tus(VK_RETURN, ctrl, false, false); b.s.durul(); b.gun().first().cloned().unwrap_or_default() };
    assert_eq!(dene("cmd", true), r"yönetici shell:AppsFolder\cmd"); assert_eq!(dene("duvar kağıdı", false), "aç ms-settings:personalization-background"); assert_eq!(dene("win bar", false), "Ayarlar");
    assert_eq!(dene("ornek.com/a", false), "aç https://ornek.com/a"); assert_eq!(dene("takvimi 2026", false), format!("aç {}", DOSYALAR[1].0)); assert_eq!(dene("kilitle", true), "aç wbd:kilit");
    // hesap: gruplama noktasız kopyalanır, panel açık kalır
    assert_eq!(dene("128*12,5+64", false), ""); assert_eq!(pano::yazi_al().as_deref(), Some("1664,5")); assert!(b.v(|v| v.ileti.is_some()));
    // açılamayan program: panel kapanmaz, söyler
    b.s.bekle(300, || false); b.gun();
    b.v(|v| { v.sorgu = "regedit".into(); v.sorgu_degisti() }); b.s.p.yenile(); b.s.durul(); b.s.t(VK_RETURN); b.s.durul();
    let l = b.gun(); assert!(l.contains(&r"aç shell:AppsFolder\regedit".into()) && !l.contains(&"PanelKapat".into()), "{l:?}"); assert!(b.v(|v| v.ileti.as_ref().is_some_and(|i| i.hata))); b.kesit("hata");
}
#[test] fn klavye() {
    let b = ac(Kur::default());
    let t = |v| b.s.t(v);
    t(VK_DOWN); assert_eq!(b.secili(), "Dosyalar"); t(VK_RIGHT); assert_eq!(b.secili(), "Microsoft Edge"); t(VK_DOWN); assert_eq!(b.secili(), "Uzak Masaüstü Bağlantısı"); t(VK_UP); t(VK_LEFT); assert_eq!(b.secili(), "Dosyalar");
    t(VK_UP); assert_eq!(b.secili(), "", "en üstten yukarı: arama satırı");
    // Tab bölümden bölüme, sonunda güç düğmesi, sonra başa
    let mut l = vec![]; for _ in 0..4 { t(VK_TAB); l.push(b.secili()) } assert_eq!(l, ["Dosyalar", "Araçlar", "Sınıf fotoğrafı.png", "7-Zip Dosya Yöneticisi"]);
    b.s.tus(VK_TAB, false, true, false); assert_eq!(b.secili(), "Sınıf fotoğrafı.png"); t(VK_TAB); t(VK_TAB); assert_eq!(b.secili(), "");
    t(VK_RETURN); let m = sahne_bul::<MenuGorunum>().expect("güç menüsü klavyeyle açılır"); assert_eq!(m.adlar(), ["Kilitle", "Uyku", "Oturumu kapat", "Yeniden başlat", "Bilgisayarı kapat"]); m.t(VK_ESCAPE); b.s.durul(); assert!(!b.gun().iter().any(|x| x.starts_with("güç")));
    // satırdayken yazınca arama sürer; geri silme de
    t(VK_TAB); t(VK_DOWN); b.yaz("pa"); assert_eq!(b.v(|v| v.sorgu.clone()), "pa"); assert_eq!(b.secili(), "Paint");
    t(VK_DOWN); assert_ne!(b.secili(), "Paint"); t(VK_BACK); assert_eq!(b.v(|v| v.sorgu.clone()), "p"); b.yaz("aint"); assert_eq!(b.adlar(), ["Paint"]);
    t(VK_DOWN); assert_eq!(b.secili(), "Paint"); t(VK_UP); b.yaz("x"); assert_eq!(b.v(|v| v.sorgu.clone()), "paintx"); assert!(b.adlar().is_empty()); t(VK_RETURN); t(VK_DOWN);
    // menü tuşu
    t(VK_BACK); t(VK_APPS); let m = sahne_bul::<MenuGorunum>().expect("menü tuşu"); assert!(m.var("Yönetici olarak aç") && m.var("Bardan kaldır")); m.t(VK_ESCAPE); b.s.durul();
    // PageDown / End listeyi izler
    b.v(|v| v.sayfa_ac(Sayfa::Ev)); b.s.durul(); t(VK_DOWN); t(VK_END); assert!(b.s.var(&b.secili()), "son öğe görünür"); t(VK_PRIOR); assert!(b.s.var(&b.secili())); t(VK_HOME); assert_eq!(b.secili(), "Dosyalar"); assert!(b.v(|v| v.liste.1) < 1.0);
    // Esc: önce gruptan çıkar, sonra paneli kapatır
    t(VK_TAB); t(VK_RETURN); assert_eq!(b.v(|v| v.sayfa.clone()), Sayfa::Grup(0)); t(VK_ESCAPE); assert_eq!(b.v(|v| v.sayfa.clone()), Sayfa::Ev); assert!(b.s.p.gorunur());
    t(VK_ESCAPE); b.s.durul(); assert!(!b.s.p.gorunur());
}
#[test] fn grup_islemleri() {
    let b = ac(Kur::default());
    let g = || b.v(|v| v.gruplar.clone());
    let menuden = |ad: &str, l: &[&str]| { let m = b.menu(ad); m.tikla(l[0]); if l.len() > 1 { let a = pencereler().into_iter().filter(|p| p.ile::<MenuGorunum, _>(|_, _| ()).is_some()).map(Sahne::al).find(|a| a.var(l[1])).expect("alt menü"); a.tikla(l[1]) } b.s.durul() };
    // ekle, yeni grup, adlandır
    menuden("Paint", &["Gruba ekle", "İnternet"]); assert!(g()[1].yollar.contains(&r"shell:AppsFolder\Microsoft.Paint_x!App".to_string()));
    menuden("Dosyalar", &["Gruba ekle", "Yeni grup…"]); b.yaz("İş=1"); b.s.t(VK_RETURN); assert_eq!((g().len(), g()[4].ad.as_str(), g()[4].yollar.clone()), (5, "İş1", vec!["wbd:dosya".to_string()])); assert_eq!(b.v(|v| v.sayfa.clone()), Sayfa::Grup(4));
    b.s.t(VK_F2); b.yaz("Belgeler"); b.s.t(VK_RETURN); assert_eq!(g()[4].ad, "Belgeler");
    b.s.t(VK_F2); b.yaz("vazgeç"); b.s.t(VK_ESCAPE); assert_eq!(g()[4].ad, "Belgeler"); assert!(b.s.p.gorunur());
    // son üye çıkınca grup kalkar
    menuden("Dosyalar", &["Gruptan çıkar"]); assert_eq!((g().len(), b.v(|v| v.sayfa.clone())), (4, Sayfa::Ev));
    // sürükleyerek: gruplar arası sıra, grup içi sıra, şeride bırakma, yeni grup
    let git = |a: Kutu, x: f32, y: f32| { b.s.bas(Dugme::Sol, a.mx(), a.my()); b.s.fare(a.mx() + 9.0, a.my() + 9.0); b.s.fare(x, y); b.s.birak(Dugme::Sol, x, y); b.s.durul() };
    let (a, m) = (b.s.bul("Araçlar grubu").unwrap(), b.s.bul("Medya grubu").unwrap());
    git(a, m.sag_x() - 5.0, m.my()); assert_eq!(g().iter().map(|g| g.ad.as_str()).collect::<Vec<_>>(), ["İnternet", "Medya", "Araçlar", "Erişilebilirlik ve yardım"]);
    b.s.tikla("Araçlar grubu"); assert_eq!(b.adlar(), ["Görev Yöneticisi", "Kayıt Defteri Düzenleyicisi", "Denetim Masası", "Komut İstemi", "Hesap Makinesi"]);
    let (a, h) = (b.s.bul("Hesap Makinesi").unwrap(), b.s.bul("Görev Yöneticisi").unwrap());
    git(a, h.x + 4.0, h.my()); assert_eq!(b.adlar()[0], "Hesap Makinesi"); assert!(g()[2].yollar.contains(&r"shell:AppsFolder\yok".to_string()), "bulunmayan yol dosyada kalır");
    b.s.tikla("Geri");
    let a = b.s.bul("Not Defteri").unwrap(); let boy = b.s.p.boyut().1;
    git(a, 90.0, boy - 73.0); assert!(g()[0].yollar.iter().any(|y| y.contains("Notepad")), "şeritteki ilk grup");
    // dağıt ve dosya
    menuden("İnternet grubu", &["Grubu dağıt"]); assert_eq!(g().len(), 3); b.kesit("dagitildi");
    dosyalar_dursun(); assert_eq!(gruplar::oku(&ayar::oku(gruplar::DOSYA).unwrap()), g());
}
#[test] fn bara_surukleme_ve_sabitleme() {
    let b = ac(Kur::default());
    let (a, boy) = (b.s.bul("Paint").unwrap(), b.s.p.boyut().1);
    b.s.bas(Dugme::Sol, a.mx(), a.my()); b.s.fare(a.mx(), a.my() + 40.0); assert!(b.gun().is_empty());
    b.s.fare(300.0, boy + 30.0); b.s.durul(); assert!(b.gun().iter().any(|x| x.starts_with(r"sürükle shell:AppsFolder\Microsoft.Paint")));
    b.s.fare(300.0, boy - 200.0); b.s.durul(); assert!(b.gun().contains(&"SurukleIptal".into()));
    b.s.fare(300.0, boy + 30.0); b.s.birak(Dugme::Sol, 300.0, boy + 30.0); b.s.durul(); assert_eq!(b.gun().last().unwrap(), "SurukleBirak"); assert!(b.v(|v| v.tasinan.is_none()));
    // grup sürüklenirken bar karışmaz
    let a = b.s.bul("Medya grubu").unwrap(); b.s.bas(Dugme::Sol, a.mx(), a.my()); b.s.fare(a.mx(), boy + 30.0); b.s.birak(Dugme::Sol, a.mx(), boy + 30.0); assert!(b.gun().is_empty());
    // menüden kaldır / sabitle: sayfa hemen yenilenir
    b.menu("Paint").tikla("Bardan kaldır"); b.s.bekle(200, || false); assert!(!b.v(|v| v.yer.iter().any(|y| y.b == Bolum::Sabit && y.ad == "Paint")));
    b.yaz("paint"); b.menu("Paint").tikla("Bara sabitle"); b.s.bekle(200, || false); assert!(kabuk::sabitler().iter().any(|u| u.ad == "Paint"));
    // bar klasörü yerinde açılır
    b.s.tikla("Aramayı temizle"); b.s.tikla("Bakım"); assert_eq!(b.adlar().len(), 4); b.s.tikla("Sistem Bilgisi"); assert!(b.gun().contains(&r"aç shell:AppsFolder\msinfo".into()));
}
#[test] fn harf_cetveli_ve_gec_dosyalar() {
    let b = ac(Kur { gruplar: None, ..Kur::default() });
    // gruplar.txt yoktu: hazır gruplar kuruldu ve yazıldı
    dosyalar_dursun(); let g = gruplar::oku(&ayar::oku(gruplar::DOSYA).unwrap()); assert_eq!(g.iter().map(|g| g.ad.as_str()).collect::<Vec<_>>(), ["Geliştirici", "İnternet", "Ofis", "Medya", "Araçlar"]);
    b.s.tikla("K harfi"); let k = b.s.bul("Karakter Eşlem").unwrap(); assert!(k.y < 160.0, "{k:?}");
    // son harf üste gelemese de cetvelde seçili kalır
    b.s.tikla("Y harfi"); assert_eq!(b.v(|v| v.harf_istek.map(|h| h.0)), Some('Y')); b.s.tekerle(300.0, 300.0, 1.0); assert_eq!(b.v(|v| v.harf_istek), None);
    // cetvelde sürükleme
    let (a, z) = (b.s.bul("Başa dön").unwrap(), b.s.bul("D harfi").unwrap()); b.s.bas(Dugme::Sol, z.mx(), z.my()); b.s.fare(a.mx() + 2.0, a.my()); b.s.birak(Dugme::Sol, a.mx() + 2.0, a.my()); assert!(b.v(|v| v.liste.1) < 1.0);
    // geç gelen yanıt görünen satırı oynatmaz, seçim öğede kalır; eski aramanın yanıtı atılır
    b.yaz("sınav"); b.s.t(VK_DOWN); let (once, sec, no) = (b.adlar(), b.secili(), b.v(|v| v.ara_no));
    b.v(|v| { v.yanit_geldi(no, Yanit { l: vec![Dosya::yeni(r"C:\Users\deniz\Desktop\Sınav.txt", false, 0), Dosya::yeni(&DOSYALAR[0].0.to_ascii_uppercase(), false, 0)], ..Default::default() }); v.yanit_geldi(no - 1, Yanit { l: vec![Dosya::yeni(r"C:\eski sınav.txt", false, 0)], ..Default::default() }) }); b.s.p.yenile(); b.s.durul();
    let sonra = b.adlar(); assert_eq!((&sonra[..once.len()], sonra.len(), b.secili()), (&once[..], once.len() + 1, sec));
}
/// Program kurulunca liste yenilenir ve sıra numaraları kayar: açık menü, seçili satır ve sürüklenen öğe başka programa dönüşmemeli.
#[test] fn liste_yenilenince_hedef_kaymaz() {
    let b = ac(Kur::default());
    let yeni = || { let mut l = uygulamalar(); l.insert(0, Uygulama { ad: "Aaa Yeni Kurulan".into(), yol: r"shell:AppsFolderaa".into(), exe: String::new() }); l };
    const PAINT: &str = r"aç shell:AppsFolder\Microsoft.Paint_x!App";
    // seçili satır: yeni liste geldi, kare çizilmeden Enter
    b.yaz("paint"); assert_eq!(b.secili(), "Paint"); b.gun();
    b.v(|v| v.liste_geldi(Katalog::oku(&yeni()))); b.s.p.ile::<P, _>(|v, p| v.i.tus(VK_RETURN, false, false, p));
    b.s.durul(); let l = b.gun(); assert!(!l.iter().any(|x| x.starts_with("aç ") && x != PAINT), "{l:?}");
    assert_eq!(b.secili(), "Paint");
    // açık menü (arama sonucundaki satırın)
    let m = b.menu("Paint"); b.v(|v| v.liste_geldi(Katalog::oku(&uygulamalar()))); m.tikla("Aç"); b.s.durul();
    let l = b.gun(); assert!(l.contains(&PAINT.into()), "{l:?}");
}
/// Boşta işlemci harcanmaz: her durumda canlandırma kısa sürede durulur (bekleyen durum sabit durur, süre dolunca tek kare çizilir).
#[test] fn her_durumda_durulur() {
    let d = |b: &Kurulu, ad: &str| { b.s.p.yenile(); let d = b.s.durulma(); assert!(d.is_some_and(|d| d < 1.5), "{ad}: {d:?}") };
    let b = ac(Kur::default()); d(&b, "ev");
    let k = b.s.bul("Paint").unwrap(); b.s.p.girdi(|g| g.sakin = false); b.s.fare(k.mx(), k.my()); d(&b, "üzerinde");
    b.s.p.girdi(|g| g.sakin = false); b.s.tikla("K harfi"); d(&b, "harf"); b.s.p.girdi(|g| g.sakin = false); b.s.tekerle(300.0, 400.0, -6.0); d(&b, "kaydırma");
    b.s.p.girdi(|g| g.sakin = false); b.yaz("sınav"); d(&b, "arama"); b.s.t(VK_DOWN); d(&b, "seçim");
    b.v(|v| v.bildir("“Örnek” açılamadı. Taşınmış ya da kaldırılmış olabilir.".into(), true)); d(&b, "hata");
    b.s.tikla("Aramayı temizle"); b.yaz("128*12,5+64"); b.s.t(VK_RETURN); assert_eq!(b.v(|v| v.ileti.as_ref().map(|i| (i.yazi.clone(), i.hata))), Some(("1664,5 kopyalandı".into(), false))); d(&b, "kopyalandı");
    b.s.tikla("Aramayı temizle"); b.s.tikla("Başa dön"); b.s.tikla("Araçlar grubu"); d(&b, "grup"); b.v(|v| v.adla(AdNe::Grup(0))); d(&b, "adlama"); b.s.t(VK_ESCAPE);
    b.v(|v| v.sayfa_ac(Sayfa::Ev)); b.s.p.yenile(); b.s.durul(); let k = b.s.bul("Paint").unwrap(); b.s.bas(Dugme::Sol, k.mx(), k.my()); b.s.fare(k.mx() - 40.0, k.my() + 60.0); d(&b, "sürükleme"); b.s.t(VK_ESCAPE); b.s.birak(Dugme::Sol, 300.0, 300.0);
    drop(b);
    { let b = ac(Kur { dolu: false, ..Kur::default() }); d(&b, "okunuyor"); b.v(|v| v.liste_geldi(None)); d(&b, "okunamadı"); }
    { let b = ac(Kur { bekle: true, ..Kur::default() }); b.yaz("not"); d(&b, "aranıyor"); }
    { let b = ac(Kur { dizin_yok: true, sinir: Some((360.0, 480.0)), ..Kur::default() }); b.yaz("sınıf"); d(&b, "dizin yok, dar"); b.s.tikla("Aramayı temizle"); b.yaz("qwxz"); d(&b, "sonuç yok"); }
}
/// Kapandıktan iki dakika sonra yalnız ilk karenin simgeleri tutulur; erken açılırsa hiçbiri bırakılmaz; bırakılan, satırı görününce yine gelir.
#[test] fn kapaninca_bellek_birakilir() {
    let b = ac(Kur::default());
    let say = || b.v(|v| v.simgeler.len());
    let gez = || { for _ in 0..14 { b.s.tekerle(300.0, 400.0, -6.0) } b.yaz("sınav") };
    let ac_yine = || { panel::ac::<BaslaticiIcerik>(&b.s.p, b.yer, 33.0, 0.0); b.s.durul() };
    // Windows'un bu sürümünde olmayan programın simgesi hiç gelmez
    let ilkler: Vec<String> = b.v(|v| v.ilk_simgeler().into_iter().filter(|y| v.simgeler.contains_key(y)).collect());
    let ilk = say(); gez(); let hepsi = say(); assert!(hepsi > ilk + 10, "simgeler satırı görününce istenir: {ilk} {hepsi}");
    panel::kapat::<BaslaticiIcerik>(&b.s.p); b.s.durul(); b.s.zaman_ileri(60_000.0); assert_eq!(say(), hepsi);
    ac_yine(); b.s.zaman_ileri(70_000.0); assert_eq!(say(), hepsi, "açıkken bırakıldı");
    panel::kapat::<BaslaticiIcerik>(&b.s.p); b.s.durul(); b.s.zaman_ileri(121_000.0);
    let kalan = say(); assert!(kalan <= ilk && kalan >= 8, "{kalan} {ilk}"); assert_eq!(b.v(|v| v.istenen.iter().filter(|y| !v.simgeler.contains_key(*y)).cloned().collect::<Vec<_>>()), Vec::<String>::new());
    b.v(|v| for y in ilkler { assert!(v.simgeler.contains_key(&y), "ilk karenin simgesi bırakıldı: {y}") });
    ac_yine(); assert!(b.s.var("Paint")); gez(); assert_eq!(say(), hepsi);
}
/// Yavaş diskte ayarlar okunmadan yapılan değişiklik, dosyadaki kullanımı ve grupları ezmez.
#[test] fn okunmadan_yazilmaz() {
    sinama_baslat(); dosyalar_dursun();
    ayar::yaz(gruplar::DOSYA, GRUP); ayar::yaz(kullanim::DOSYA, "wbd:hesap\t9\t1000\r\n");
    let p = kur_dis(Rc::new(Sahte { l: Rc::default(), dolu: true, dizin_yok: false, bekle: false, simge: Default::default() }));
    p.ile::<P, _>(|v, _| { assert!(!v.i.okundu); v.i.say("wbd:dosya"); v.i.gruplar.push(Grup { ad: "Yeni".into(), yollar: vec!["wbd:ekran".into()] }); v.i.gruplari_yaz(); });
    assert!(dongu::bekle(5000, || p.ile::<P, _>(|v, _| v.i.okundu).unwrap())); dosyalar_dursun();
    let (k, g) = (ayar::oku(kullanim::DOSYA).unwrap(), ayar::oku(gruplar::DOSYA).unwrap());
    assert!(k.contains("wbd:hesap\t9") && k.contains("wbd:dosya\t1"), "{k}"); assert!(g.starts_with("Araçlar=") && g.contains("Yeni=wbd:ekran"), "{g}");
    p.kapat(); dongu::pompala(2);
}
/// Dosya adları her açılışta değil, o açılışın ilk harfinde bir kez taranır: açıp geçmek diski yormaz.
#[test] fn ad_taramasi_ilk_harfte() {
    let b = ac(Kur::default());
    let say = || b.gun().iter().filter(|x| *x == "adlar").count();
    assert_eq!(say(), 0, "yazılmadan tarandı"); b.yaz("no"); b.yaz("t"); assert_eq!(say(), 1);
    b.s.tikla("Aramayı temizle"); b.yaz("s"); assert_eq!(say(), 0);
    panel::hemen_kapat::<BaslaticiIcerik>(&b.s.p); panel::ac::<BaslaticiIcerik>(&b.s.p, b.yer, 33.0, 0.0); b.s.durul(); assert_eq!(say(), 0); b.yaz("s"); assert_eq!(say(), 1);
}
#[test] fn web() {
    for (s, y) in [("ornek.com", Some("https://ornek.com")), ("https://a.b/c d", None), ("http://yerel.lan/x", Some("http://yerel.lan/x")), ("www.meb.gov.tr", Some("https://www.meb.gov.tr")), ("localhost:3000/a", Some("http://localhost:3000/a")), ("rapor.docx", None), ("3.5", None), ("a..com", None), ("com", None), ("file:///c:/x", None)] { assert_eq!(web_adresi(s).as_deref(), y, "{s}") }
}
#[test] fn olay_firtinasi() {
    for t in 1..=4 { let b = ac(Kur { dolu: t != 3, konum: t as u8 - 1, ..Kur::default() }); firtina(t, 400); for p in pencereler() { p.kapat() } b.s.durul(); }
}
