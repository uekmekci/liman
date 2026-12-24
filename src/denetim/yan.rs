//! Yan liste: Wi-Fi ağları ve Bluetooth aygıtları panelin içinde değil yanında, kendi penceresinde açılır. Karodaki ok açar (üzerine
//! gelmek açmaz), aynı ok kapatır, öbür karonun oku listeyi değiştirir; panel kapanınca liste de kapanır. Parola yazılabilsin diye
//! klavyeyi alır: öndelik panelle liste arasında gidip gelirken panel kapanmaz.
use super::{cizgi, durum::*, gorunum::{DenetimIcerik, Sayfa}, sayfa::{self, Liste}};
use crate::{ayarlar, bar::panel, cekirdek::{menu::MenuGorunum, *}};
use std::cell::RefCell;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::GetForegroundWindow};

/// Gövdenin eni ve en çok boyu, çevresindeki gölge payı, panelle arasındaki boşluk.
pub const EN: f32 = 340.0;
const EN_COK: f32 = 540.0;
const PAY: f32 = 12.0;
const ARA: f32 = 8.0;

pub struct Yan { pub l: Liste, /** yerleştirildiği sırada içeriğin istediği boy */ istenen: f32 }
thread_local! {
    /// Liste penceresi: ilk açılışta kurulur, gizlenerek kapanır.
    static PENCERE: RefCell<Option<Pencere>> = const { RefCell::new(None) };
    /// Açık liste ve yanında durduğu panel.
    static ACIK: RefCell<Option<(Sayfa, Pencere)>> = const { RefCell::new(None) };
}
/// Hangi liste açık?
pub fn acik() -> Option<Sayfa> { ACIK.with(|a| a.borrow().as_ref().map(|a| a.0)).filter(|_| pencere().is_some()) }
pub fn pencere() -> Option<Pencere> { PENCERE.with(|p| p.borrow().clone()).filter(Pencere::acik) }

/// Karodaki ok: listeyi açar; açık olan buysa kapatır, öbürüyse onunla değiştirir.
pub fn ac(panel: &Pencere, s: Sayfa) {
    let panel = panel.clone();
    // panelin karesi çizilirken çağrılır: pencere işleri kare bitince
    birazdan(move || {
        if acik() == Some(s) { return kapat(true) }
        let Some(y) = pencere().or_else(|| Pencere::ac(Ayar { yer: Some(panel.yer()), en_az: (10.0, 10.0), ..Ayar::yeni(Tur::Panel, "", EN + 2.0 * PAY, 300.0) }, Yan { l: Liste::default(), istenen: 0.0 }).ok()) else { return };
        PENCERE.with(|p| *p.borrow_mut() = Some(y.clone()));
        if let Some(e) = acik() { birak(e) }
        ACIK.with(|a| *a.borrow_mut() = Some((s, panel.clone())));
        y.ile::<Yan, _>(|v, _| v.l.satiri_kapat());
        y.girdi(|g| { g.odakla(0); g.kaydir_kur(kimlik("alt-liste"), 0.0) });
        y.baslik(if s == Sayfa::Wifi { "Wi-Fi ağları" } else { "Bluetooth aygıtları" });
        if s == Sayfa::Wifi { sayfa::tara() } else { iste(Istek::CihazlariIzle(true)) }
        yerlestir();
        // panelin yanından çıkar
        if y.gorunur() { y.yenile(); y.one_getir() } else { y.belir(if y.yer().0 < panel.yer().0 { 8.0 } else { -8.0 }, 0.0, 120) }
        panel.yenile();
    })
}
/// Listenin aygıtı artık izlenmesin.
fn birak(s: Sayfa) { iste(if s == Sayfa::Wifi { Istek::AglariBirak } else { Istek::CihazlariIzle(false) }) }
/// Listeyi kapatır. `odak`: liste kendi isteğiyle kapanıyor, öndelik panele dönsün (panel de kapanıyorsa gerekmez).
pub fn kapat(odak: bool) {
    let Some((s, panel)) = ACIK.with(|a| a.borrow_mut().take()) else { return };
    birak(s);
    panel.yenile();
    let Some(y) = pencere() else { return };
    // yazılmış parola bellekte kalmasın (liste o an kendi karesindeyse kare bitince)
    if y.ile::<Yan, _>(|v, _| v.l.satiri_kapat()).is_none() { let y = y.clone(); birazdan(move || { y.ile::<Yan, _>(|v, _| v.l.satiri_kapat()); }) }
    if odak && !sinamada() && panel.gorunur() && unsafe { GetForegroundWindow() } == y.hwnd() { panel.one_getir() }
    y.gizle();
}
/// Listenin gövdesinin yeri ve boyu (piksel): panel gövdesinin (`g`) yanında, bardan uzak yanda (alt / üst barda solda) yer varsa
/// orada, yoksa öbür yanda; bardan uzak kenarlar hizalı. Ekrandan (`e`) taşmaz, barın çizgisini geçmez; sığmayan liste kısalır.
fn yer(g: (i32, i32, i32, i32), e: (i32, i32, i32, i32), konum: u8, en: i32, ist: i32, ara: i32) -> (i32, i32, i32) {
    let kalan = match konum { 0 => g.1 + g.3 - e.1 - ara, 1 => e.1 + e.3 - ara - g.1, _ => e.3 - 2 * ara };
    let boy = ist.min(kalan).max(1);
    let (sol, sag) = (g.0 - ara - en, g.0 + g.2 + ara);
    let sigar = |x: i32| x >= e.0 + ara && x + en <= e.0 + e.2 - ara;
    let (a, b) = if konum == 2 { (sag, sol) } else { (sol, sag) };
    let x = if sigar(a) { a } else if sigar(b) { b } else { a.clamp(e.0 + ara, (e.0 + e.2 - ara - en).max(e.0 + ara)) };
    let y = match konum { 0 => g.1.min(g.1 + g.3 - boy), 1 => (g.1 + g.3 - boy).max(g.1), _ => g.1 }.clamp(e.1 + ara, (e.1 + e.3 - ara - boy).max(e.1 + ara));
    (x, y, boy)
}
/// Listeyi panelin yanına koyar; boyu içeriği kadardır.
pub fn yerlestir() {
    let (Some((s, panel)), Some(y)) = (ACIK.with(|a| a.borrow().clone()), pencere()) else { return };
    let Some(ist) = y.ile::<Yan, _>(|v, _| { v.istenen = sayfa::yan_boy(s, &v.l, &durum()); v.istenen }) else { return };
    let o = y.olcek();
    let px = |v: f32| (v * o).round() as i32;
    // panelin gövdesi: penceresinden gölge payı düşülür
    let ((x, t), (w, h), pp) = (panel.yer(), panel.boyut_px(), (panel::PAY * panel.olcek()).round() as i32);
    let g = match ayarlar::al().konum { 0 => (x + pp, t + pp, w - 2 * pp, h - pp), 1 => (x + pp, t, w - 2 * pp, h - pp), 2 => (x, t + pp, w - pp, h - 2 * pp), _ => (x + pp, t + pp, w - pp, h - 2 * pp) };
    let (gx, gy, boy) = yer(g, panel.ekran_px(), ayarlar::al().konum, px(EN), px(ist.min(EN_COK)), px(ARA));
    let m = px(PAY);
    y.yerlestir(gx - m, gy - m, px(EN) + 2 * m, boy + 2 * m);
}
/// Aygıttan yeni durum geldi.
pub fn durum_degisti() {
    let (Some(s), Some(y)) = (acik(), pencere()) else { return };
    // parola tutmadı (kayıtlı ağın parolası değişmiş de olabilir): satır yeniden sorarak açılır
    y.ile::<Yan, _>(|v, p| if let (Sayfa::Wifi, None, Some((ad, AgHata::Parola))) = (s, &v.l.acilan, &durum().ag.hata) { v.l.acilan = Some(ad.clone()); p.girdi(|g| g.odakla(kimlik(sayfa::PAROLA))); });
    y.yenile()
}
/// Liste açıkken panelle liste aynı durumu gösterir: birinde değişen öbüründe de görünsün.
pub fn tazele() { if let Some((_, p)) = ACIK.with(|a| a.borrow().clone()) { p.yenile(); if let Some(y) = pencere() { y.yenile() } } }
/// Panel ya da liste öndeliği yitirdi. Öne geçen ikisinden biriyse bir şey olmaz, menüleri açıksa kapanması beklenir; başka bir
/// pencereyse panel (listesiyle) kapanır.
pub fn aile(panel: Pencere, yitiren: Pencere) {
    if sinamada() { return }
    sonra(60, move || {
        if bul_tur::<MenuGorunum>().is_some() { return aile(panel, yitiren) }
        if !panel.gorunur() { return }
        let on = unsafe { GetForegroundWindow() };
        if on == panel.hwnd() || pencere().is_some_and(|y| y.gorunur() && y.hwnd() == on) { return }
        // menü kapanınca öndelik boşta kalabilir: yitiren geri alır
        if on.0.is_null() && yitiren.gorunur() { return yitiren.one_getir() }
        panel::kapat::<DenetimIcerik>(&panel)
    });
}

impl Gorunum for Yan {
    fn ciz(&mut self, c: &mut Ciz) {
        let Some(s) = acik() else { return };
        cizgi::kare(c);
        let k = c.alan.ic(PAY);
        c.golge(k, panel::KOSE, 10.0, Renk::SIYAH.alfa(0.38));
        c.dolgu(k, panel::KOSE, t().panel);
        self.l.satirlar.clear();
        if c.icinde(k, |c| sayfa::yan_ciz(&mut self.l, s, c, k)) { birazdan(|| kapat(true)) }
        // içerik boy değiştirdi (liste geldi, satır açıldı): pencere de
        if (sayfa::yan_boy(s, &self.l, &durum()) - self.istenen).abs() > 0.5 { birazdan(yerlestir) }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        let Some((s, panel)) = ACIK.with(|a| a.borrow().clone()) else { return false };
        match o {
            Olay::Etkin(false) => { aile(panel, p.clone()); true }
            // Alt+F4 pencereyi yok etmesin; farenin geri düğmesi de kapatır
            Olay::Kapat | Olay::Bas { d: Dugme::Geri, .. } => { birazdan(|| kapat(true)); true }
            Olay::Sistem(SistemOlay::Ekran) => { birazdan(yerlestir); false }
            Olay::Tus { tus, ctrl: false, alt: false, .. } => {
                let v = VIRTUAL_KEY(*tus);
                // Esc önce açılmış satırı, sonra listeyi kapatır
                if v == VK_ESCAPE && self.l.acilan.is_some() { self.l.satiri_kapat(); yerinde_degistir(|d| d.ag.hata = None); p.girdi(|g| g.odakla(0)); return true }
                if v == VK_ESCAPE { birazdan(|| kapat(true)); return true }
                sayfa::tus(&mut self.l, s, v, p)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod sinama {
    use super::yer;
    /// Gövdeler üst üste binmez, liste ekranda kalır ve çizgiyi geçmez.
    #[test] fn yerlesim() {
        let e = (0, 0, 1920, 1080);
        // alt bar: solda, üstler hizalı; panelden uzun liste çizgide biter
        assert_eq!(yer((1300, 500, 570, 520), e, 0, 510, 400, 12), (778, 500, 400));
        assert_eq!(yer((1300, 500, 570, 520), e, 0, 510, 800, 12), (778, 220, 800));
        // üst bar: altlar hizalı; uzun liste çizgiden başlar
        assert_eq!(yer((1300, 60, 570, 520), e, 1, 510, 400, 12), (778, 180, 400));
        assert_eq!(yer((1300, 60, 570, 520), e, 1, 510, 800, 12), (778, 60, 800));
        // sol bar: sağda; sağ bar: solda; üstler hizalı
        assert_eq!(yer((70, 300, 570, 520), e, 2, 510, 400, 12), (652, 300, 400));
        assert_eq!(yer((1280, 300, 570, 520), e, 3, 510, 400, 12), (758, 300, 400));
        // solda yer yoksa sağda
        assert_eq!(yer((300, 500, 570, 520), e, 0, 510, 400, 12).0, 882);
        // 1366x768, %150: iki yana da sığmaz; ekranda kalır, boyu çizgiye kadar olan yere iner
        let k = (0, 0, 1366, 768);
        let (x, y, boy) = yer((398, 150, 570, 540), k, 0, 510, 810, 12);
        assert!(x >= 12 && x + 510 <= 1366 - 12 && y >= 12 && y + boy <= 150 + 540 && boy == 678, "{x} {y} {boy}");
        // ikinci ekran (eksi koordinat)
        assert_eq!(yer((-700, 500, 570, 520), (-1920, 0, 1920, 1080), 0, 510, 400, 12), (-1222, 500, 400));
    }
}
