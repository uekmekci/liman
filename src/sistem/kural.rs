//! Pencere kuralları: hangisi bara girer, hangisi tam ekran, ekran ne zaman örtülü. Saf işlevler; sistemi okumaz.
use super::pencereler::OnDurum;
use std::collections::HashMap;
use windows::Win32::UI::WindowsAndMessaging::*;

/// (sol, üst, sağ, alt) ekran pikseli.
pub type Dikd = (i32, i32, i32, i32);
/// Bir üst düzey pencerenin kurallara giren özellikleri. Hepsi pencereye ileti göndermeden okunur.
#[derive(Clone, Debug, Default)]
pub struct Bakis {
    pub h: isize, pub pid: u32, pub sinif: String, pub baslik: String, pub stil: u32, pub ek: u32,
    /** en üstteki sahibi (sahipsizse kendisi) */ pub kok: isize,
    pub kucuk: bool, pub kapli: bool, /** DWMWA_CLOAKED */ pub ortu: u32,
    /** ITaskbarList::DeleteTab çağırmış */ pub silinmis: bool, /** "tam ekran sayma" işareti */ pub kaba_degil: bool,
    /** ApplicationFrameWindow'un içinde başka sürecin CoreWindow'u var */ pub dolu: bool,
    /** barın ekranında */ pub bizde: bool,
    pub r: Dikd, /** iç alan */ pub ic: Dikd, /** görünen çerçeve */ pub gor: Dikd,
}
impl Bakis {
    fn ex(&self, b: WINDOW_EX_STYLE) -> bool { self.ek & b.0 == b.0 }
    fn cerceveli(&self) -> bool { self.stil & WS_CAPTION.0 == WS_CAPTION.0 || self.stil & WS_THICKFRAME.0 != 0 }
}
/// Yönetici izni penceresi: "oluşturuldu" haberi gelmez, yalnız yanıp söner.
pub const IZIN: &str = "$$$Secure UAP Dummy Window Class For Interim Dialog";
/// Windows'un kendi yüzeyleri: hiçbiri uygulama penceresi değildir.
pub fn yuzey(sinif: &str) -> bool {
    matches!(sinif, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "Windows.Internal.Shell.TabProxyWindow" | "ForegroundStaging" | "ApplicationManager_DesktopShellWindow"
        | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskListThumbnailWnd" | "#32768")
}
pub fn masaustu_sinifi(s: &str) -> bool { matches!(s, "Progman" | "WorkerW") }

/// Barda yeri var mı. `tanidik`: listede zaten vardı; `masaustu`: Win+D sürüyor (bazı tam ekran oynatıcıları o sırada örtülür, listeden düşmesinler).
pub fn bara_ait(b: &Bakis, biz: u32, tanidik: bool, masaustu: bool) -> bool {
    let (app, arac, pasif) = (b.ex(WS_EX_APPWINDOW), b.ex(WS_EX_TOOLWINDOW), b.ex(WS_EX_NOACTIVATE));
    if b.pid == 0 || b.pid == biz || b.silinmis { return false }
    if b.sinif == IZIN { return true }
    if yuzey(&b.sinif) || b.ex(WS_EX_LAYERED | WS_EX_TRANSPARENT) || arac && pasif { return false }
    if !app && (arac || pasif || b.kok != b.h) { return false }
    if !b.kucuk && (b.r.2 <= b.r.0 || b.r.3 <= b.r.1) { return false }
    if b.ortu != 0 && !(tanidik && masaustu && b.ortu == 2) { return false }
    if b.sinif == "ApplicationFrameWindow" && !(b.dolu || b.kucuk || tanidik) { return false }
    !b.baslik.is_empty() || b.sinif != "ApplicationFrameWindow" && (app || b.stil & WS_SYSMENU.0 != 0 && b.stil & WS_MINIMIZEBOX.0 != 0)
}

fn kapsar(r: Dikd, m: Dikd) -> bool { r.0 <= m.0 && r.1 <= m.1 && r.2 >= m.2 && r.3 >= m.3 }
/// Biçimine bakmadan ekranı kaplıyor mu (Direct3D sorgusuna değer mi).
pub fn ekrani_kapsar(b: &Bakis, ekran: Dikd) -> bool { b.bizde && !b.kucuk && kapsar(b.r, ekran) }
/// Ekranı kaplamış program tam ekran değildir: görev çubuğu gizliyken Word da, VS Code da ekranla aynı boydadır. Çerçeve ve `kapli` ayırır.
pub fn tam_ekran(b: &Bakis, biz: u32, ekran: Dikd) -> bool {
    if b.pid == biz || b.kucuk || b.ortu != 0 || b.kaba_degil || !b.bizde || matches!(b.sinif.as_str(), "BBarWindowClass") { return false }
    let kabuk = matches!(b.sinif.as_str(), "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow" | "StartMenuSizingFrame" | "Shell_LightDismissOverlay");
    if if kabuk { !b.ex(WS_EX_WINDOWEDGE) } else { yuzey(&b.sinif) } { return false }
    if b.ex(WS_EX_LAYERED) && (b.ex(WS_EX_TRANSPARENT) || b.ex(WS_EX_NOACTIVATE)) { return false }
    if b.ex(WS_EX_TOPMOST) && !b.ex(WS_EX_APPWINDOW) && (b.ex(WS_EX_TOOLWINDOW) || b.ex(WS_EX_LAYERED)) { return false } // ekran görüntüsü araçları
    if b.kapli { return !b.cerceveli() && b.r == ekran }
    kapsar(if b.cerceveli() { b.ic } else { b.r }, ekran)
}
/// Yan yana dizilmiş pencereler alanı birlikte dolduruyor mu: Z sırasında üstten, birbirine binmeyenler toplanır.
fn doseli(l: &[&Bakis], alan: Dikd, pay: i32) -> bool {
    let kes = |a: Dikd, b: Dikd| (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    let boy = |a: Dikd| (a.2 - a.0).max(0) as i64 * (a.3 - a.1).max(0) as i64;
    let mut v: Vec<Dikd> = Vec::new();
    for b in l.iter().take(4) {
        // aradaki ince boşluk ve gölge payı sayılmasın diye biraz şişir
        let r = kes((b.gor.0 - pay, b.gor.1 - pay, b.gor.2 + pay, b.gor.3 + pay), alan);
        if v.iter().any(|o| { let k = kes(*o, r); (k.2 - k.0).min(k.3 - k.1) > pay * 4 }) { break }
        v.push(r);
    }
    // şişirilmiş kenarlar üst üste bindiği için toplam, boşluk varsa alanın altında kalır
    v.len() > 1 && v.iter().map(|r| boy(*r)).sum::<i64>() >= boy(alan) && [alan.0, alan.2].iter().all(|x| v.iter().any(|r| r.0 == *x || r.2 == *x)) && [alan.1, alan.3].iter().all(|y| v.iter().any(|r| r.1 == *y || r.3 == *y))
}
/// Barın ekranının ham hali: (durum, tam ekran penceresi, öndeki uygulama). `l`: görünür pencereler, Z sırasıyla; `ozel`: Direct3D tam ekranı sürüyor.
pub fn ekran_durumu(l: &[Bakis], on: isize, biz: u32, ekran: Dikd, alan: Dikd, pay: i32, ozel: bool, masaustu: bool) -> (OnDurum, Option<isize>, Option<isize>) {
    if masaustu { return (OnDurum::Masaustu, None, None) }
    let bul = |h: isize| l.iter().find(|b| b.h == h);
    // kendi penceremiz (Ayarlar) da ekranı kaplayabilir; bar ve araçlar sayılmaz
    let uyg = |b: &&Bakis| b.bizde && !b.kucuk && (bara_ait(b, biz, false, false) || b.pid == biz && b.ortu == 0 && b.ek & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 && b.stil & WS_CAPTION.0 == WS_CAPTION.0);
    let onde = bul(on).filter(|b| b.bizde);
    if let Some(b) = onde { if tam_ekran(b, biz, ekran) || ozel && ekrani_kapsar(b, ekran) { return (OnDurum::TamEkran, Some(b.h), Some(b.h)) } }
    // öndeki bir iletişim kutusuysa sahibine bak; başka ekrandaysa ya da Windows yüzeyiyse bu ekranın en üstündeki uygulamaya
    let Some(a) = onde.filter(uyg).or_else(|| onde.and_then(|b| bul(b.kok)).filter(uyg)).or_else(|| l.iter().find(uyg)) else { return (OnDurum::Masaustu, None, None) };
    if tam_ekran(a, biz, ekran) { return (OnDurum::TamEkran, Some(a.h), Some(a.h)) }
    let sira: Vec<&Bakis> = std::iter::once(a).chain(l.iter().filter(|b| b.h != a.h).filter(uyg)).collect();
    (if a.kapli || doseli(&sira, alan, pay) { OnDurum::Kapli } else { OnDurum::Normal }, None, Some(a.h))
}

/// Tam ekrana hemen girilir, kararsız anlarda geç çıkılır (video değişirken bar parlayıp sönmesin).
#[derive(Default)]
pub struct TamEkran { acik: Option<isize>, bitis: Option<u64> }
impl TamEkran {
    /// Dönen: tam ekran mı, ne zaman yeniden bakılsın.
    pub fn guncelle(&mut self, ham: Option<isize>, l: &[Bakis], onde: Option<isize>, simdi: u64) -> (bool, Option<u64>) {
        if ham.is_some() { *self = TamEkran { acik: ham, bitis: None }; return (true, None) }
        let Some(h) = self.acik else { return (false, None) };
        let bas = *self.bitis.get_or_insert(simdi);
        let bitti = l.iter().find(|b| b.h == h).is_none_or(|b| b.kucuk || b.cerceveli());
        let sure = if onde.is_some_and(|o| o != h) { 200 } else { 1500 };
        if bitti || simdi >= bas + sure { *self = Self::default(); (false, None) } else { (true, Some(bas + sure)) }
    }
}

/// Dikkat isteyen pencereler. Windows düğmeyi yaktıkça 0x8006, söndürdükçe 6 yollar: yanık biten öne gelene kadar işaretli kalır, sönük biten silinir.
#[derive(Default)]
pub struct Dikkat(HashMap<isize, (bool, u64)>);
impl Dikkat {
    pub fn yak(&mut self, h: isize, simdi: u64) { self.0.insert(h, (true, simdi)); }
    pub fn sondur(&mut self, h: isize, simdi: u64) { if let Some(d) = self.0.get_mut(&h) { *d = (false, simdi) } }
    /// Listede olmayan ve öndeki programa ait olanlar düşer. Dönen: işaretliler (liste sırasıyla), ne zaman yeniden bakılsın.
    pub fn suz(&mut self, l: &[(isize, u32)], on_pid: u32, simdi: u64) -> (Vec<isize>, Option<u64>) {
        self.0.retain(|h, d| (d.0 || simdi < d.1 + 1200) && l.iter().any(|x| x.0 == *h && x.1 != on_pid));
        (l.iter().filter(|x| self.0.contains_key(&x.0)).map(|x| x.0).collect(), self.0.values().filter(|d| !d.0).map(|d| d.1 + 1200).min())
    }
}

/// Kendi araçlarımız aynı exe'dir; hangisi olduğu komut satırından anlaşılır. `main.rs`deki kimliklerle aynı.
pub fn arac_kimligi(komut: &str) -> &'static str {
    let k = |s: &str| komut.split_whitespace().any(|p| p == s);
    if k("--dosya") { "uekmekci.WinBarDesktop.Dosyalar" } else if k("--hesap") { "uekmekci.WinBarDesktop.Hesap" } else if k("--yakala") { "uekmekci.WinBarDesktop.Yakala" } else { "uekmekci.WinBarDesktop" }
}

#[cfg(test)]
mod sinama {
    use super::*;
    const M: Dikd = (0, 0, 1920, 1080);
    const PEN: u32 = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0;
    fn p(h: isize, r: Dikd) -> Bakis { Bakis { h, kok: h, pid: 100 + h as u32, sinif: "Uyg".into(), baslik: "Belge".into(), stil: PEN, bizde: true, r, ic: r, gor: r, ..Default::default() } }
    fn ex(mut b: Bakis, e: WINDOW_EX_STYLE) -> Bakis { b.ek |= e.0; b }
    fn d(l: &[Bakis], on: isize) -> OnDurum { ekran_durumu(l, on, 1, M, M, 8, false, false).0 }
    fn ait(b: &Bakis) -> bool { bara_ait(b, 1, false, false) }

    #[test] fn bara_girenler() {
        let o = || p(5, (0, 0, 800, 600));
        assert!(ait(&o()));
        assert!(!ait(&Bakis { pid: 1, ..o() }) && !ait(&Bakis { pid: 0, ..o() }) && !ait(&Bakis { silinmis: true, ..o() }));
        assert!(!ait(&ex(o(), WS_EX_TOOLWINDOW)) && !ait(&ex(o(), WS_EX_NOACTIVATE)) && !ait(&ex(o(), WS_EX_LAYERED | WS_EX_TRANSPARENT)));
        assert!(ait(&ex(o(), WS_EX_LAYERED)), "yalnız saydam pencere bara girer");
        assert!(!ait(&ex(o(), WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_APPWINDOW)) && ait(&ex(o(), WS_EX_TOOLWINDOW | WS_EX_APPWINDOW)));
        assert!(!ait(&Bakis { kok: 9, ..o() }) && ait(&ex(Bakis { kok: 9, ..o() }, WS_EX_APPWINDOW)), "sahipli pencere ancak APPWINDOW ile");
        // başlıksız: kendi çizilen kurulumlar girer, yardımcı pencereler girmez
        assert!(ait(&Bakis { baslik: String::new(), ..o() }) && !ait(&Bakis { baslik: String::new(), stil: WS_POPUP.0, ..o() }) && ait(&ex(Bakis { baslik: String::new(), stil: WS_POPUP.0, ..o() }, WS_EX_APPWINDOW)));
        assert!(!ait(&Bakis { r: (5, 5, 5, 5), ..o() }) && ait(&Bakis { r: (5, 5, 5, 5), kucuk: true, ..o() }));
        for s in ["Shell_TrayWnd", "Progman", "WorkerW", "Windows.UI.Core.CoreWindow", "#32768"] { assert!(!ait(&Bakis { sinif: s.into(), ..o() })) }
        assert!(ait(&Bakis { sinif: IZIN.into(), stil: 0, ek: WS_EX_TOOLWINDOW.0, ..o() }));
    }
    #[test] fn magaza_ve_ortulu() {
        let f = Bakis { sinif: "ApplicationFrameWindow".into(), ..p(5, (0, 0, 800, 600)) };
        assert!(!ait(&f) && ait(&Bakis { dolu: true, ..f.clone() }) && ait(&Bakis { kucuk: true, ..f.clone() }), "küçükken içerik ayrı pencereye çıkar");
        assert!(!ait(&Bakis { dolu: true, baslik: String::new(), ..f.clone() }));
        let o = Bakis { ortu: 2, dolu: true, ..f }; // başka masaüstünde ya da önceden başlatılmış
        assert!(!ait(&o) && !bara_ait(&o, 1, true, false) && bara_ait(&o, 1, true, true) && !bara_ait(&o, 1, false, true));
    }
    #[test] fn tam_ekran_mi() {
        let t = |b: &Bakis| tam_ekran(b, 1, M);
        let oyun = Bakis { stil: WS_POPUP.0, ..p(5, M) };
        assert!(t(&oyun) && !t(&Bakis { pid: 1, ..oyun.clone() }) && !t(&Bakis { kaba_degil: true, ..oyun.clone() }) && !t(&Bakis { bizde: false, ..oyun.clone() }) && !t(&Bakis { kucuk: true, ..oyun.clone() }));
        // kaplanmış Word / VS Code: ekranla aynı boyda ama çerçeveli
        assert!(!t(&Bakis { kapli: true, ..p(5, M) }) && !t(&Bakis { kapli: true, ..p(5, (-8, -8, 1928, 1088)) }));
        assert!(t(&Bakis { kapli: true, stil: WS_POPUP.0, ..p(5, M) }), "F11: kaplı kalıp çerçevesini atan tarayıcı");
        assert!(!t(&Bakis { ic: (0, 30, 1920, 1080), ..p(5, M) }) && t(&Bakis { r: (-8, -31, 1928, 1088), ic: M, ..p(5, M) }));
        assert!(!t(&ex(oyun.clone(), WS_EX_TOPMOST | WS_EX_LAYERED)) && !t(&ex(oyun.clone(), WS_EX_TOPMOST | WS_EX_TOOLWINDOW)) && t(&ex(oyun.clone(), WS_EX_TOPMOST)) && !t(&ex(oyun.clone(), WS_EX_LAYERED | WS_EX_NOACTIVATE)));
        let kabuk = Bakis { sinif: "Windows.UI.Core.CoreWindow".into(), ..oyun.clone() };
        assert!(!t(&kabuk) && t(&ex(kabuk, WS_EX_WINDOWEDGE)));
        for s in ["Progman", "WorkerW", "MultitaskingViewFrame"] { assert!(!t(&Bakis { sinif: s.into(), ..oyun.clone() })) }
    }
    #[test] fn durumlar() {
        let (kapli, normal, oyun) = (Bakis { kapli: true, ..p(1, M) }, p(2, (100, 100, 900, 700)), Bakis { stil: WS_POPUP.0, ..p(3, M) });
        let progman = Bakis { sinif: "Progman".into(), ..p(9, M) };
        assert_eq!(d(&[], 0), OnDurum::Masaustu);
        assert_eq!(d(std::slice::from_ref(&progman), 9), OnDurum::Masaustu);
        assert_eq!(d(&[kapli.clone(), progman.clone()], 1), OnDurum::Kapli);
        assert_eq!(d(&[normal.clone(), kapli.clone()], 2), OnDurum::Normal, "öndeki karar verir");
        assert_eq!(d(&[oyun.clone(), normal.clone()], 3), OnDurum::TamEkran);
        // başka ekranda çalışırken bu ekranın en üstteki penceresi geçerlidir; öbür ekrandaki kaplı pencere barı çekmez
        let obur = Bakis { bizde: false, kapli: true, ..p(4, (1920, 0, 3840, 1080)) };
        assert_eq!(d(&[obur.clone(), oyun.clone()], 4), OnDurum::TamEkran);
        assert_eq!(d(&[obur.clone(), normal.clone()], 4), OnDurum::Normal);
        assert_eq!(d(std::slice::from_ref(&obur), 4), OnDurum::Masaustu);
        // kaplı programın iletişim kutusu barı oynatmaz; Başlat menüsü de
        let kutu = Bakis { kok: 1, stil: WS_CAPTION.0, ..p(6, (500, 300, 900, 600)) };
        assert_eq!(d(&[kutu, kapli.clone()], 6), OnDurum::Kapli);
        let baslat = Bakis { sinif: "Windows.UI.Core.CoreWindow".into(), ..p(7, M) };
        assert_eq!(d(&[baslat, kapli.clone()], 7), OnDurum::Kapli);
        assert_eq!(d(&[Bakis { kucuk: true, ..kapli.clone() }, normal], 9), OnDurum::Normal);
        // Win+D
        assert_eq!(ekran_durumu(&[kapli], 9, 1, M, M, 8, false, true).0, OnDurum::Masaustu);
        // Direct3D tam ekranı biçime bakılmadan sayılır
        assert_eq!(ekran_durumu(&[ex(oyun, WS_EX_TOPMOST | WS_EX_LAYERED)], 3, 1, M, M, 8, true, false).0, OnDurum::TamEkran);
        // kendi Ayarlar penceremiz kaplanırsa bar çekilir, bar penceremiz sayılmaz
        assert_eq!(d(&[Bakis { pid: 1, kapli: true, ..p(8, M) }], 8), OnDurum::Kapli);
        assert_eq!(d(&[ex(Bakis { pid: 1, stil: WS_POPUP.0, ..p(8, M) }, WS_EX_TOOLWINDOW)], 0), OnDurum::Masaustu);
    }
    #[test] fn yan_yana() {
        let (sol, sag) = (p(1, (0, 0, 960, 1080)), p(2, (960, 0, 1920, 1080)));
        assert_eq!(d(&[sol.clone(), sag.clone()], 1), OnDurum::Kapli);
        assert_eq!(d(&[sol.clone(), p(3, (300, 300, 700, 700)), sag.clone()], 1), OnDurum::Normal, "arada üst üste binen pencere var");
        assert_eq!(d(&[sol.clone(), p(2, (960, 0, 1920, 900))], 1), OnDurum::Normal, "altta boşluk var");
        assert_eq!(d(&[p(1, (4, 4, 956, 1076)), p(2, (964, 4, 1916, 1076))], 1), OnDurum::Kapli, "ince boşluklu dizilim");
        assert_eq!(d(&[p(1, (0, 0, 960, 540)), p(2, (960, 0, 1920, 540)), p(3, (0, 540, 960, 1080)), p(4, (960, 540, 1920, 1080))], 1), OnDurum::Kapli);
        assert_eq!(d(std::slice::from_ref(&sol), 1), OnDurum::Normal);
    }
    #[test] fn tam_ekrandan_cikis() {
        let (oyun, baska) = (Bakis { stil: WS_POPUP.0, ..p(3, M) }, p(4, (0, 0, 500, 500)));
        let mut t = TamEkran::default();
        assert_eq!(t.guncelle(None, &[], None, 0), (false, None));
        assert_eq!(t.guncelle(Some(3), &[], Some(3), 10), (true, None));
        assert_eq!(t.guncelle(None, std::slice::from_ref(&oyun), Some(3), 100), (true, Some(1600)));
        assert_eq!(t.guncelle(Some(3), &[], Some(3), 900), (true, None), "titreşim sayacı sıfırlar");
        assert_eq!(t.guncelle(None, std::slice::from_ref(&oyun), Some(3), 1000), (true, Some(2500)));
        assert_eq!(t.guncelle(None, std::slice::from_ref(&oyun), Some(3), 2500), (false, None));
        t.guncelle(Some(3), &[], Some(3), 3000);
        let l = [baska, oyun.clone()];
        assert_eq!(t.guncelle(None, &l, Some(4), 3000), (true, Some(3200))); assert!(!t.guncelle(None, &l, Some(4), 3200).0);
        t.guncelle(Some(3), &[], Some(3), 4000); assert!(!t.guncelle(None, &[], None, 4001).0, "pencere kapandı");
        t.guncelle(Some(3), &[], Some(3), 5000); assert!(!t.guncelle(None, &[Bakis { stil: PEN, ..oyun }], Some(3), 5001).0, "çerçevesi geri geldi");
    }
    #[test] fn dikkat() {
        let mut d = Dikkat::default(); let l = [(1, 11), (2, 22)];
        d.yak(2, 0); d.sondur(1, 0);
        assert_eq!(d.suz(&l, 11, 0), (vec![2], None));
        d.sondur(2, 500); assert_eq!(d.suz(&l, 11, 600), (vec![2], Some(1700)), "yanıp sönerken işaret titremez");
        d.yak(2, 1000); assert_eq!(d.suz(&l, 11, 60_000), (vec![2], None), "yanık bitti: bakılana kadar kalır");
        d.sondur(2, 60_000); assert_eq!(d.suz(&l, 11, 61_200).0, [0isize; 0], "program kendisi vazgeçti");
        d.yak(2, 70_000); assert!(d.suz(&l, 22, 70_001).0.is_empty(), "öne gelince"); assert!(d.suz(&l, 11, 70_002).0.is_empty());
        d.yak(2, 80_000); assert!(d.suz(&l[..1], 11, 80_001).0.is_empty(), "kapanınca");
    }
    #[test] fn araclar() {
        assert_eq!(arac_kimligi(r#""C:\W B\WinBarDesktop.exe" --dosya "C:\a --hesap b""#), "uekmekci.WinBarDesktop.Dosyalar");
        assert_eq!((arac_kimligi("x --hesap"), arac_kimligi("x --yakala"), arac_kimligi("x")), ("uekmekci.WinBarDesktop.Hesap", "uekmekci.WinBarDesktop.Yakala", "uekmekci.WinBarDesktop"));
    }
}
