//! Sayfalar: panelin içinde açılanlar (ses çıkışları ve uygulamalar, ekranlar, görünüm) ve panelin yanında açılan listeler (Wi-Fi
//! ağları, Bluetooth aygıtları; penceresi `yan`). Hepsi aynı düzende: başlık bir çizginin üstünde durur (arama sürerken o çizgide ışık
//! yanar), altında liste, en altta tek bir eylem.
use super::{cizgi, durum::*, gorunum::*, yan::Yan};
use crate::{ayarlar, cekirdek::*, gok, kabuk::{self, Komut}};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const SATIR: f32 = 40.0;
pub const PAROLA: &str = "ag-parola";

/// Liste sayfasının durumu: ok tuşlarının gezdiği satırlar, açılmış ağ satırı ve yazılan parola.
#[derive(Default)]
pub struct Liste {
    pub acilan: Option<String>, pub parola: String, pub parola_acik: bool,
    /// Parola yazılırken Enter'a basıldı; kısa parola gönderilmek istendi.
    pub gonder: bool, pub kisa: bool,
    /// Satırlar (kimlik, içerikteki yeri, boyu) ve içeriğin başı.
    pub satirlar: Vec<(u64, f32, f32)>, pub icerik_y: f32,
}
impl Liste {
    /// Açılmış ağ satırını kapatır; yazılan parola bellekte kalmaz.
    pub fn satiri_kapat(&mut self) { self.acilan = None; (self.parola_acik, self.gonder, self.kisa) = (false, false, false); drop(Parola(std::mem::take(&mut self.parola))); }
}

/// Sayfanın başı: adı, sayfaya özel düğmeler, altında çizgi. Panelin içindeki sayfada solda "Geri", yan listede sağda "Kapat" durur.
/// Dönen: (içeriğe kalan alan, geri / kapat istendi).
fn bas(c: &mut Ciz, k: Kutu, s: Sayfa, d: &Durum, yan: bool) -> (Kutu, bool) {
    let mut a = kutu(k.x + PAY, k.y + 14.0, k.w - 2.0 * PAY, k.h - 28.0);
    let ust = a.ust(32.0);
    a.ust(9.0);
    let y = a.ust(3.0).y;
    let (ad, ayar) = match s { Sayfa::Wifi => ("Wi-Fi", "ms-settings:network-wifi"), Sayfa::Bluetooth => ("Bluetooth", "ms-settings:bluetooth"), Sayfa::Ses => ("Ses", "ms-settings:sound"), Sayfa::Ekran => ("Ekran", "ms-settings:display"), _ => ("Görünüm", "") };
    // simgelerin kendisi kenara otursun: düğme 7 dışarı taşar
    let mut sag = if yan { kutu(ust.x, ust.y, ust.w + 7.0, 32.0) } else { kutu(ust.x + 32.0, ust.y, ust.w - 32.0, 32.0) };
    let cik = if yan { let e = simgecik(c, kimlik("kapat"), sag.sag(32.0), simge::KAPAT, "Kapat", 16.0, t().soluk).tik; sag.sag(3.0); e } else { simgecik(c, kimlik("geri"), kutu(ust.x - 8.0, ust.y, 32.0, 32.0), simge::SOL, "Geri", 18.0, t().yazi).tik };
    let radyo = match s { Sayfa::Wifi => Some(d.ag.radyo), Sayfa::Bluetooth => Some(d.mavi.radyo), _ => None };
    if let Some(r) = radyo.filter(|r| matches!(r, Radyo::Acik | Radyo::Kapali)) {
        let mut acik = r == Radyo::Acik;
        if c.anahtar(sag.sag(40.0), &format!("{ad} açık"), &mut acik) { radyo_degis(s == Sayfa::Wifi, acik) }
        sag.sag(8.0);
    } else if !yan { sag.w += 7.0 }
    if !ayar.is_empty() && simgecik(c, kimlik("win-ayar"), sag.sag(32.0), simge::DIS_BAG, "Windows ayarlarında aç", 17.0, t().soluk).tik { windows_ayari(ayar) }
    if s == Sayfa::Wifi && d.ag.radyo == Radyo::Acik && !d.ag.araniyor && simgecik(c, kimlik("yenile"), sag.sag(32.0), simge::YENILE, "Ağları yenile", 17.0, t().soluk).tik { tara() }
    c.yazi(sag, ad, yz(20.0).baslik().kalin(500).renk(t().yazi));
    if s == Sayfa::Wifi && d.ag.araniyor { cizgi::kosan_isik(c, kimlik("isik-tara"), a.x, y, a.w) } else { cizgi::olcek(c, a.x, y, a.w, 0.0, Renk::YOK) }
    (a, cik)
}
/// Panelin içinde açılan sayfa.
pub fn ciz(v: &mut DenetimIcerik, s: Sayfa, c: &mut Ciz, k: Kutu) {
    let d = durum();
    let (a, geri) = bas(c, k, s, &d, false);
    if geri { let p = c.p.clone(); v.git(Sayfa::Ana, &p) }
    match s { Sayfa::Ses => ses(v, c, a, &d), Sayfa::Ekran => ekran(v, c, a, &d), _ => gorunum(v, c, a) }
}
/// Yan liste. true: kapatılması istendi.
pub fn yan_ciz(v: &mut Liste, s: Sayfa, c: &mut Ciz, k: Kutu) -> bool {
    let d = durum();
    let (a, kapat) = bas(c, k, s, &d, true);
    if s == Sayfa::Wifi { wifi(v, c, a, &d) } else { mavi(v, c, a, &d) }
    kapat
}
/// Boş durumun (simge, cümle, tek eylem) istediği boy.
const BOS: f32 = 196.0;
/// Yan listenin istediği gövde boyu: listesi kadar, boş durumda bir cümlelik. `wifi` ve `mavi` ile aynı dallar.
pub fn yan_boy(s: Sayfa, v: &Liste, d: &Durum) -> f32 {
    let acik = |r: Radyo| matches!(r, Radyo::Acik | Radyo::Bilinmiyor);
    72.0 + match s {
        Sayfa::Wifi => (if d.ag.radyo == Radyo::Yok { 0.0 } else { SATIR + 6.0 }) + if acik(d.ag.radyo) && d.ag.liste_hali != AgListe::Izin && !d.ag.liste.is_empty() { d.ag.liste.iter().map(|o| SATIR + ag_ek(v, &d.ag, o)).sum::<f32>() + 12.0 } else { BOS },
        _ => match &d.mavi.liste { Some(l) if acik(d.mavi.radyo) && !l.is_empty() => l.iter().map(|x| SATIR + cihaz_ek(&d.mavi, x)).sum::<f32>() + 12.0 + 38.0, _ => BOS },
    }
}
/// Satırın altına eklenen boy: açılmış ağın parola kutusu, son denemenin hatası.
fn ag_ek(v: &Liste, ag: &Ag, o: &AgOge) -> f32 { if v.acilan.as_ref() == Some(&o.ad) { if o.guvenlik == Guvenlik::Acik { 52.0 } else { 74.0 } } else if ag.hata.as_ref().is_some_and(|h| h.0 == o.ad) { 20.0 } else { 0.0 } }
fn cihaz_ek(m: &Mavi, x: &Cihaz) -> f32 { if m.hata.as_ref() == Some(&x.id) { 20.0 } else { 0.0 } }
/// Radyoyu açar / kapar; ekranda hemen değişir, aygıt reddederse geri döner.
pub fn radyo_degis(wifi: bool, acik: bool) {
    let r = if acik { Radyo::Acik } else { Radyo::Kapali };
    yerinde_degistir(move |d| if wifi { d.ag.radyo = r; if !acik { d.ag.bagli = None; d.ag.liste.clear() } } else { d.mavi.radyo = r });
    iste(if wifi { Istek::Wifi(acik) } else { Istek::Bluetooth(acik) });
}
/// Ağları tarar. İşçi yanıt veremezse ışık sonsuza dek koşmasın.
pub fn tara() {
    if durum().ag.radyo != Radyo::Acik { return }
    yerinde_degistir(|d| d.ag.araniyor = true);
    iste(Istek::AglariTara);
    sureli("tara", 20_000, |d| d.ag.araniyor = false);
}
/// Kaydırılan bölge: levhalar içeriğin 8 dışına taşar, çubuk sağdaki paya düşer; üstte odak halkasına yer kalır. `f`: (içeriğin
/// kutusu, içeriğin başı: satırların yeri buna göre tutulur).
fn liste(c: &mut Ciz, a: Kutu, boy: f32, f: impl FnOnce(&mut Ciz, Kutu, f32)) {
    let g = kutu(a.x - 12.0, a.y, a.w + 24.0, a.h);
    c.kaydir(kimlik("alt-liste"), g, boy + 12.0, |c, o| f(c, kutu(a.x, a.y + 4.0 - o, a.w, boy), a.y - o));
}
/// Liste satırı: simge, ad, sağda not. Yukarı / aşağı tuşları bunlar arasında gezer. `sag`: satırın sağında kendi düğmesi olan pay.
fn satir(v: &mut Liste, c: &mut Ciz, id: u64, k: Kutu, s: Simge, ad: &str, not: &str, bagli: bool, sag: f32) -> Etki {
    let t = t();
    let e = c.bolge_ayrinti(id, kutu(k.x - 8.0, k.y, k.w + 16.0, k.h), Imlec::El, true, &if not.is_empty() { ad.to_string() } else { format!("{ad}, {not}") }, Rol::Dugme);
    v.satirlar.push((id, k.y - v.icerik_y, k.h));
    let q = c.gec(kimlik((id, "g")), e.uzerinde);
    c.dolgu(e.kutu.ic2(0.0, 1.0), 8.0, t.uzeri.alfa(q));
    if e.basili { c.dolgu(e.kutu.ic2(0.0, 1.0), 8.0, t.uzeri) }
    c.simge(kutu(k.x, k.y, 20.0, k.h).ortala(19.0, 19.0), s, if bagli { t.yazi } else { t.soluk });
    let w = if not.is_empty() { 0.0 } else { olc(not, yz(13.0)).0 + 1.0 };
    c.yazi(kutu(k.x + 32.0, k.y, k.w - 32.0 - w - 10.0 - sag, k.h), ad, yz(14.0).kalin(if bagli { 600 } else { 400 }).renk(t.yazi));
    c.yazi(kutu(k.sag_x() - w - sag, k.y, w, k.h), not, yz(13.0).sona().renk(t.soluk));
    if bagli { cizgi::olcek(c, k.x, k.alt_y() - 2.0, k.w, 1.0, t.vurgu) }
    bilesen::halka(c, &e, 8.0);
    e
}
/// Boş durum: simge, tek cümle, en çok bir eylem.
fn bos(c: &mut Ciz, a: Kutu, s: Simge, yazi: &str, eylem: &str) -> bool {
    let t = t();
    let h = olc_sarili(yazi, yz(14.0).sar(20.0), 260.0);
    let mut k = a.ortala(260.0, 36.0 + 14.0 + h + if eylem.is_empty() { 0.0 } else { 52.0 });
    c.simge(k.ust(36.0).ortala(34.0, 34.0), s, t.soluk.alfa(0.8));
    k.ust(14.0);
    c.yazi(k.ust(h), yazi, yz(14.0).sar(20.0).orta().ustte().renk(t.soluk));
    k.ust(16.0);
    !eylem.is_empty() && { let w = olc(eylem, yz(13.0).kalin(600)).0 + 36.0; let k = k.ust(36.0).ortala(w, 36.0); c.dugme(k, None, eylem, true).tik }
}
fn baslik(c: &Ciz, k: Kutu, ad: &str) { c.yazi(kutu(k.x, k.y, k.w, 24.0), ad, yz(12.0).kalin(600).renk(t().soluk)); }

// ---------- Wi-Fi
/// Ev kullanıcısının parolası: 8-63 karakter ya da 64 onaltılık basamak.
pub fn parola_uygun(p: &str) -> bool { let n = p.len(); (8..=63).contains(&n) && p.bytes().all(|b| (32..127).contains(&b)) || n == 64 && p.bytes().all(|b| b.is_ascii_hexdigit()) }
fn agda_ne(a: &Ag, o: &AgOge) -> &'static str { if o.bagli { if a.internet { "Bağlı" } else { "İnternet yok" } } else if a.deneniyor.as_ref() == Some(&o.ad) { "Bağlanıyor" } else if o.profil.is_some() { "Kayıtlı" } else if o.guvenlik == Guvenlik::Acik { "Şifresiz" } else { "" } }

fn wifi(v: &mut Liste, c: &mut Ciz, mut a: Kutu, d: &Durum) {
    let ag = &d.ag;
    if ag.radyo != Radyo::Yok {
        let mut f = a.alt(SATIR);
        c.ayrac_y(f.x, f.y - 5.0, f.w, t().cizgi);
        a.alt(6.0);
        c.simge(f.sol(20.0).ortala(19.0, 19.0), simge::UCAK, t().soluk);
        f.sol(12.0);
        let mut u = ag.ucak;
        if c.anahtar(f.sag(40.0), "Uçak modu", &mut u) { yerinde_degistir(move |d| d.ag.ucak = u); iste(Istek::Ucak(u)) }
        c.yazi(f, "Uçak modu", yz(14.0).renk(t().yazi));
    }
    match ag.radyo {
        Radyo::Yok => { bos(c, a, simge::WIFI_KAPALI, "Bu bilgisayarda Wi-Fi yok.", ""); return }
        Radyo::Engelli => { bos(c, a, simge::WIFI_KAPALI, "Wi-Fi bilgisayarın düğmesinden ya da kurum kuralıyla kapatılmış. Buradan açılamaz.", ""); return }
        Radyo::Kapali => { if bos(c, a, simge::WIFI_KAPALI, if ag.ucak { "Uçak modu açık. Wi-Fi'ı yine de açabilirsin." } else { "Wi-Fi kapalı." }, "Wi-Fi'ı aç") { radyo_degis(true, true); tara() } return }
        _ => {}
    }
    match ag.liste_hali {
        AgListe::Izin => { if bos(c, a, simge::KONUM, "Yakındaki ağları göstermek için Windows'ta konum izni gerekiyor. İzni açınca ağlar burada görünür.", "Konum ayarını aç") { windows_ayari("ms-settings:privacy-location") } return }
        AgListe::Okunamadi if ag.liste.is_empty() => { if bos(c, a, simge::UYARI, "Ağlar okunamadı.", "Yeniden dene") { tara() } return }
        _ => {}
    }
    if ag.liste.is_empty() { if !ag.araniyor { bos(c, a, simge::WIFI, "Yakında ağ bulunamadı.", ""); } else if gecikti(c, "ag-bekle") { bos(c, a, simge::WIFI, "Ağlar aranıyor…", ""); } return }
    let boy: f32 = ag.liste.iter().map(|o| SATIR + ag_ek(v, ag, o)).sum();
    liste(c, a, boy, |c, mut k, y| { v.icerik_y = y; for o in &ag.liste {
        let mut b = k.ust(SATIR + ag_ek(v, ag, o));
        // görünmeyen satır çizilmez ama ok tuşları ona da varır (yoksa klavyeyle görünenlerin ötesine geçilemez)
        if b.alt_y() > a.y && b.y < a.alt_y() || v.acilan.as_ref() == Some(&o.ad) { ag_satiri(v, c, &mut b, ag, o) } else { v.satirlar.push((kimlik(("ag", &o.ad)), b.y - y, SATIR)) }
    } });
}
/// Yükleme yazısı ancak 300 ms sonra görünür: çabuk gelen liste titremesin.
fn gecikti(c: &mut Ciz, ne: &str) -> bool {
    let b = cizgi::bekleyis(c, kimlik(ne));
    if b < 0.3 { c.sonra(((0.3 - b) * 1000.0) as u32 + 10) }
    b >= 0.3
}
fn ag_satiri(v: &mut Liste, c: &mut Ciz, b: &mut Kutu, ag: &Ag, o: &AgOge) {
    let t = t();
    let p = c.p.clone();
    let k = b.ust(SATIR);
    let deneniyor = ag.deneniyor.as_ref() == Some(&o.ad);
    let id = kimlik(("ag", &o.ad));
    let e = satir(v, c, id, k, sinyal_simgesi(o.sinyal), &o.ad, agda_ne(ag, o), o.bagli, 54.0);
    if o.guvenlik != Guvenlik::Acik { c.simge(kutu(k.sag_x() - 48.0, k.y, 20.0, k.h).ortala(14.0, 14.0), simge::KILIT, t.soluk) }
    let mut menu = (e.sag && o.profil.is_some()).then_some(None);
    if o.profil.is_some() { let m = kutu(k.sag_x() - 24.0, k.y + 5.0, 30.0, 30.0); if simgecik(c, kimlik((id, "menu")), m, simge::DAHA, &format!("{} seçenekleri", o.ad), 17.0, t.soluk).tik { menu = Some(Some(m)) } }
    if deneniyor { cizgi::kosan_isik(c, kimlik((id, "isik")), k.x, k.alt_y() - 2.0, k.w) }
    if e.tik && !deneniyor {
        if o.bagli { menu = Some(Some(k)) }
        else if v.acilan.as_ref() == Some(&o.ad) { v.satiri_kapat(); yerinde_degistir(|d| d.ag.hata = None) }
        else if o.profil.is_some() { v.satiri_kapat(); baglan(o.clone(), None) }
        else if o.guvenlik == Guvenlik::Kurumsal { windows_ayari("ms-availablenetworks:") }
        else { v.satiri_kapat(); yerinde_degistir(|d| d.ag.hata = None); v.acilan = Some(o.ad.clone()); if o.guvenlik == Guvenlik::Parola { c.gi.odakla(kimlik(PAROLA)) } c.surdur() }
    }
    if let Some(yer) = menu {
        let (o1, prf) = (o.clone(), o.profil.clone().unwrap_or_default());
        let m = Menu::<Yan>::yeni();
        let m = if o.bagli { m.oge("Bağlantıyı kes", simge::KAPAT, "", |_, _| { yerinde_degistir(|d| { d.ag.bagli = None; for o in &mut d.ag.liste { o.bagli = false } }); iste(Istek::AgiKes) }) } else { m.oge("Bağlan", simge::WIFI, "", move |v, _| { v.l.satiri_kapat(); baglan(o1, None) }) };
        let ad = o.ad.clone();
        let m = m.oge("Ağı unut", simge::COP, "", move |_, _| { yerinde_degistir(move |d| for o in &mut d.ag.liste { if o.ad == ad { o.profil = None; if std::mem::take(&mut o.bagli) { d.ag.bagli = None } } }); iste(Istek::AgiUnut(prf)) }).tehlikeli();
        match yer { Some(k) => m.ac_altinda(&p, k), None => m.ac_farede(&p) }
    }
    let hata = ag.hata.as_ref().filter(|h| h.0 == o.ad).map(|h| match h.1 { AgHata::Parola => "Parola yanlış görünüyor. Yeniden dene.", AgHata::Kapsam => "Ağ menzilden çıktı.", AgHata::Olmadi => "Bağlanılamadı. Yeniden dene." });
    let mut n = kutu(k.x + 32.0, b.y, k.w - 32.0, b.h);
    if v.acilan.as_ref() != Some(&o.ad) { if let Some(h) = hata { c.yazi(n.ust(16.0), h, yz(12.0).renk(t.uyari)); } return }
    let acik = o.guvenlik == Guvenlik::Acik;
    let mut s = n.ust(36.0);
    let dg = s.sag(86.0);
    s.sag(12.0);
    let uygun = acik || parola_uygun(&v.parola);
    let mut gonder = c.dugme(kutu(dg.x, dg.y + 1.0, dg.w, 34.0), None, "Bağlan", uygun).tik;
    if acik { c.yazi(s, "Şifresiz ağ: gönderdiklerin çevreden izlenebilir.", yz(12.0).sar(17.0).renk(t.soluk)); }
    else {
        // yazı da bir çizginin üstünde durur; yazılırken çizgi yanar
        let g = s.sag(30.0);
        if simgecik(c, kimlik("goz"), g.ortala(30.0, 30.0), if v.parola_acik { simge::GOZ_KAPALI } else { simge::GOZ }, if v.parola_acik { "Parolayı gizle" } else { "Parolayı göster" }, 17.0, t.soluk).tik { v.parola_acik = !v.parola_acik }
        let m = c.metin_kutusu_ayrinti(kimlik(PAROLA), kutu(s.x, s.y, s.w, 34.0), &mut v.parola, "Ağ parolası", yz(14.0).renk(t.yazi), !v.parola_acik);
        if m.degisti && ag.hata.is_some() { yerinde_degistir(|d| d.ag.hata = None) }
        cizgi::olcek(c, s.x, s.alt_y() - 1.0, s.w + 30.0, m.odakta as u8 as f32, t.vurgu);
        gonder |= std::mem::take(&mut v.gonder) && m.odakta;
    }
    n.ust(6.0);
    let (not, r) = if let Some(h) = hata { (h, t.uyari) } else if v.kisa && !uygun { ("Parola en az 8 karakter olmalı.", t.uyari) } else { ("", t.soluk) };
    c.yazi(n.ust(18.0), not, yz(12.0).renk(r));
    if gonder { if uygun { let pr = (!acik).then(|| Parola(std::mem::take(&mut v.parola))); v.satiri_kapat(); c.gi.odakla(id); baglan(o.clone(), pr) } else { v.kisa = true; c.surdur() } }
}
fn baglan(o: AgOge, parola: Option<Parola>) {
    let ad = o.ad.clone();
    yerinde_degistir(move |d| { d.ag.deneniyor = Some(ad); d.ag.hata = None });
    let ad = o.ad.clone();
    iste(Istek::AgaBaglan(o, parola));
    sureli("ag", 35_000, move |d| if d.ag.deneniyor.as_ref() == Some(&ad) { d.ag.deneniyor = None; d.ag.hata = Some((ad, AgHata::Olmadi)) });
}

// ---------- Bluetooth
fn mavi(v: &mut Liste, c: &mut Ciz, mut a: Kutu, d: &Durum) {
    let m = &d.mavi;
    match m.radyo {
        Radyo::Yok => { bos(c, a, simge::BLUETOOTH_KAPALI, "Bu bilgisayarda Bluetooth yok.", ""); return }
        Radyo::Engelli => { bos(c, a, simge::BLUETOOTH_KAPALI, "Bluetooth bilgisayarın düğmesinden ya da kurum kuralıyla kapatılmış. Buradan açılamaz.", ""); return }
        Radyo::Kapali => { if bos(c, a, simge::BLUETOOTH_KAPALI, "Bluetooth kapalı.", "Bluetooth'u aç") { radyo_degis(false, true) } return }
        _ => {}
    }
    let Some(l) = &m.liste else { if gecikti(c, "mavi-bekle") { bos(c, a, simge::BLUETOOTH, "Aygıtlar okunuyor…", ""); } return };
    if l.is_empty() { if bos(c, a, simge::BLUETOOTH, "Eşleşmiş aygıt yok.", "Yeni aygıt ekle") { windows_ayari("ms-settings:bluetooth") } return }
    let f = a.alt(34.0);
    a.alt(4.0);
    if yazi_dugme(c, f, "Yeni aygıt ekle", Some(simge::EKLE), false).tik { windows_ayari("ms-settings:bluetooth") }
    liste(c, a, l.iter().map(|x| SATIR + cihaz_ek(m, x)).sum::<f32>(), |c, mut k, y| for x in l {
        v.icerik_y = y;
        let mut b = k.ust(SATIR + cihaz_ek(m, x));
        let id = kimlik(("cihaz", &x.id));
        if b.alt_y() <= a.y || b.y >= a.alt_y() { v.satirlar.push((id, b.y - y, SATIR)); continue }
        let s = b.ust(SATIR);
        let deneniyor = m.deneniyor.as_ref().filter(|z| z.0 == x.id).map(|z| z.1);
        let pil = x.pil.filter(|_| x.bagli).map_or(String::new(), |p| format!("Pil %{p}"));
        let not = match (deneniyor, x.bagli) { (Some(true), _) => "Bağlanıyor".to_string(), (Some(false), _) => "Kesiliyor".into(), (None, true) => if pil.is_empty() { "Bağlı".into() } else { pil }, _ => String::new() };
        let e = satir(v, c, id, s, x.tur.simge(), &x.ad, &not, x.bagli, 0.0);
        c.ipucu(&e, if !x.baglanir { "Windows ayarlarında aç" } else if x.bagli { "Bağlantıyı kes" } else { "Bağlan" });
        if deneniyor.is_some() { cizgi::kosan_isik(c, kimlik((id, "isik")), s.x, s.alt_y() - 2.0, s.w) }
        if m.hata.as_ref() == Some(&x.id) { c.yazi(kutu(s.x + 32.0, b.y, s.w - 32.0, 16.0), "Bağlanılamadı. Aygıt açık ve yakında mı?", yz(12.0).renk(t().uyari)); }
        if e.tik && deneniyor.is_none() {
            if !x.baglanir { windows_ayari("ms-settings:bluetooth"); continue }
            let (id, y) = (x.id.clone(), !x.bagli);
            yerinde_degistir(move |d| { d.mavi.deneniyor = Some((id, y)); d.mavi.hata = None });
            iste(Istek::CihazBagla(x.id.clone(), y));
            let id = x.id.clone();
            sureli("mavi", 30_000, move |d| if d.mavi.deneniyor.as_ref().is_some_and(|z| z.0 == id) { d.mavi.deneniyor = None; if y { d.mavi.hata = Some(id) } });
        }
    });
}

// ---------- ses
fn ses(v: &mut DenetimIcerik, c: &mut Ciz, a: Kutu, d: &Durum) {
    let s = &d.ses;
    if s.cikislar.is_empty() && s.uygulamalar.is_empty() { if s.var == Some(false) { bos(c, a, simge::SES_KAPALI, "Ses çıkış aygıtı bulunamadı. Bir hoparlör ya da kulaklık bağla.", ""); } return }
    let uy = &s.uygulamalar;
    let boy = 28.0 + s.cikislar.len() as f32 * SATIR + 12.0 + 28.0 + if uy.is_empty() { 28.0 } else { uy.len() as f32 * 56.0 };
    liste(c, a, boy, |c, mut k, y| {
        v.l.icerik_y = y;
        baslik(c, k.ust(28.0), "Çıkış");
        for x in &s.cikislar {
            let e = satir(&mut v.l, c, kimlik(("cikis", &x.id)), k.ust(SATIR), x.tur.simge(), if x.ad.is_empty() { &x.aygit } else { &x.ad }, if x.ad.is_empty() { "" } else { &x.aygit }, x.secili, 0.0);
            if e.tik && !x.secili { let id = x.id.clone(); yerinde_degistir(move |d| for y in &mut d.ses.cikislar { y.secili = y.id == id }); iste(Istek::Cikis(x.id.clone())) }
        }
        k.ust(12.0);
        baslik(c, k.ust(24.0), "Uygulamalar");
        k.ust(4.0);
        if uy.is_empty() { c.yazi(k.ust(24.0), "Şu anda ses çıkaran uygulama yok.", yz(13.0).renk(t().soluk)); }
        for u in uy {
            let b = k.ust(56.0);
            let sg = if u.sessiz { t().soluk } else { t().yazi };
            let h = kutu(b.x - 6.0, b.y, 32.0, 32.0);
            let ad = format!("{}: {}", u.ad, if u.sessiz { "sesi aç" } else { "sesi kapat" });
            let e = simgecik(c, kimlik(("uyg-sessiz", &u.id)), h, if u.simge.is_some() { Simge("") } else { simge::PENCERE }, &ad, 18.0, sg);
            if let Some(r) = &u.simge { c.resim(h.ortala(20.0, 20.0), r, if u.sessiz { 0.4 } else { 1.0 }) }
            if e.tik { let (id, y) = (u.id.clone(), !u.sessiz); yerinde_degistir(move |d| if let Some(u) = d.ses.uygulamalar.iter_mut().find(|u| u.id == id) { u.sessiz = y }); iste(Istek::UygSessiz(u.id.clone(), y)) }
            deger_yazisi(c, b, &u.ad, &if u.sessiz { "Sessiz".into() } else { yuzde(u.duzey) }, u.sessiz);
            v.cizgili(c, Ayarlanan::Uyg(u.id.clone()), kutu(b.x + 32.0, b.y + 24.0, b.w - 32.0, 26.0), b.y + 38.0, &format!("{} sesi, yüzde {}", u.ad, yuzde(u.duzey)), if u.sessiz { cizgi::sonuk() } else { t().vurgu });
        }
    });
}
/// Çizginin üstünde ad ve sağ ucunda değer.
fn deger_yazisi(c: &Ciz, b: Kutu, ad: &str, deger: &str, soluk: bool) {
    let t = t();
    c.yazi(kutu(b.x + 32.0, b.y + 3.0, b.w - 32.0 - 64.0, 26.0), ad, yz(14.0).renk(if soluk { t.soluk } else { t.yazi }));
    let y = if deger.starts_with(|k: char| k.is_ascii_digit()) { yz(16.0).baslik().kalin(500).esit().renk(t.yazi) } else { yz(13.0).renk(t.soluk) };
    c.yazi(kutu(b.sag_x() - 150.0, b.y + 3.0, 150.0, 26.0), deger, y.sona());
}

// ---------- ekran
fn ekran(v: &mut DenetimIcerik, c: &mut Ciz, mut a: Kutu, d: &Durum) {
    if let Some(g) = d.gece {
        let mut f = a.alt(SATIR);
        c.ayrac_y(f.x, f.y - 5.0, f.w, t().cizgi);
        a.alt(6.0);
        c.simge(f.sol(20.0).ortala(19.0, 19.0), simge::AY, t().soluk);
        f.sol(12.0);
        let mut y = g;
        if c.anahtar(f.sag(40.0), "Gece ışığı", &mut y) { yerinde_degistir(move |d| d.gece = Some(y)); iste(Istek::Gece(y)) }
        c.yazi(f, "Gece ışığı", yz(14.0).renk(t().yazi));
    }
    let pr = &d.parlaklik;
    if pr.ic.is_none() && pr.dis.is_empty() { bos(c, a, simge::GUNES, "Bu ekranın parlaklığı buradan ayarlanamıyor. Ekranın kendi düğmelerini kullan.", ""); return }
    let n = pr.dis.len() + pr.ic.is_some() as usize;
    liste(c, a, n as f32 * 64.0 + 4.0, |c, mut k, _| {
        k.ust(4.0);
        if let Some(x) = pr.ic {
            let b = k.ust(64.0);
            c.simge(kutu(b.x, b.y + 3.0, 20.0, 26.0).ortala(19.0, 19.0), simge::DIZUSTU, t().yazi);
            deger_yazisi(c, b, "Bu bilgisayarın ekranı", &yuzde(x), false);
            v.cizgili(c, Ayarlanan::Parlaklik, kutu(b.x + 32.0, b.y + 24.0, b.w - 32.0, 28.0), b.y + 39.0, &format!("Bu bilgisayarın ekranı, yüzde {}", yuzde(x)), t().vurgu);
        }
        for x in &pr.dis {
            let b = k.ust(64.0);
            let cz = kutu(b.x + 32.0, b.y + 24.0, b.w - 32.0, 28.0);
            let hazir = x.hal == DisHal::Hazir;
            c.simge(kutu(b.x, b.y + 3.0, 20.0, 26.0).ortala(19.0, 19.0), simge::EKRAN, if hazir { t().yazi } else { t().soluk });
            let y = match x.hal { DisHal::Hazir => yuzde(x.deger), DisHal::Desteklemiyor => "Buradan ayarlanamıyor".into(), _ => String::new() };
            deger_yazisi(c, b, &x.ad, &y, !hazir);
            match x.hal {
                DisHal::Hazir => { v.cizgili(c, Ayarlanan::Dis(x.id.clone()), cz, b.y + 39.0, &format!("{}, yüzde {}", x.ad, yuzde(x.deger)), t().vurgu); }
                DisHal::Bilinmiyor | DisHal::Soruluyor => cizgi::kosan_isik(c, kimlik(("isik-ekran", &x.id)), cz.x, b.y + 39.0, cz.w),
                DisHal::Desteklemiyor => cizgi::olcek(c, cz.x, b.y + 39.0, cz.w, 0.0, Renk::YOK),
                DisHal::Yanitsiz => {
                    cizgi::olcek(c, cz.x, b.y + 39.0, cz.w, 0.0, Renk::YOK);
                    if yazi_dugme(c, kutu(b.x + 32.0, b.y + 1.0, b.w - 32.0, 30.0), "Yanıt vermedi, yeniden sor", Some(simge::YENILE), true).tik { let id = x.id.clone(); yerinde_degistir(move |d| if let Some(e) = d.parlaklik.dis.iter_mut().find(|e| e.id == id) { e.hal = DisHal::Soruluyor }); ekranlari_sor(true) }
                }
            }
        }
    });
}
/// Harici ekranlara parlaklık sorar. `yeniden`: yanıt vermeyene kullanıcının isteğiyle bir daha.
pub fn ekranlari_sor(yeniden: bool) {
    yerinde_degistir(|d| for e in &mut d.parlaklik.dis { if e.hal == DisHal::Bilinmiyor { e.hal = DisHal::Soruluyor } });
    iste(Istek::EkranlariYokla(yeniden));
    sureli("ekran", 60_000, |d| for e in &mut d.parlaklik.dis { if e.hal == DisHal::Soruluyor { e.hal = DisHal::Yanitsiz } });
}

// ---------- görünüm
fn gorunum(v: &mut DenetimIcerik, c: &mut Ciz, mut a: Kutu) {
    let (t, h) = (t(), ayarlar::al());
    let f = a.alt(34.0);
    a.alt(4.0);
    liste(c, a, 100.0 + 60.0 + 5.0 * 36.0, |c, mut k, _| {
        k.ust(4.0);
        let b = k.ust(28.0);
        c.yazi(b, "Renk", yz(14.0).kalin(500).renk(t.yazi));
        let secili = h.renk.map_or("Duvar kâğıdından", |r| ayarlar::RENKLER.iter().position(|x| Renk::h(*x) == r).map_or("Kendi rengin", |i| ayarlar::RENK_ADI[i]));
        c.yazi(b, secili, yz(13.0).sona().renk(t.soluk));
        let r = k.ust(52.0);
        for i in 0..9usize {
            let secim = i.checked_sub(1).map(|i| Renk::h(ayarlar::RENKLER[i]));
            let ad = if i == 0 { "Duvar kâğıdından" } else { ayarlar::RENK_ADI[i - 1] };
            let m = n(r.x + 14.0 + (r.w - 28.0) * i as f32 / 8.0, r.y + 18.0);
            let e = c.bolge_ayrinti(kimlik(("renk", i)), kutu(m.x - 18.0, m.y - 18.0, 36.0, 44.0), Imlec::El, true, ad, Rol::Sekme);
            let q = c.gec(kimlik(("renk-g", i)), e.uzerinde);
            c.daire(m, 13.0 + q, secim.unwrap_or_else(|| gok::govde_rengi(h.duvar)));
            c.halka(m, 13.0 + q, Renk::BEYAZ.alfa(0.28 + 0.3 * q), 1.0);
            if i == 0 { c.simge(kutu(m.x - 7.0, m.y - 7.0, 14.0, 14.0), simge::RESIM, t.yazi) }
            if h.renk == secim { c.dolgu(kutu(m.x - 8.0, m.y + 20.0, 16.0, 2.0), 1.0, t.vurgu) }
            c.ipucu(&e, ad);
            bilesen::halka(c, &e, 10.0);
            if e.tik { ayarlar::degistir(|a| a.renk = secim) }
        }
        k.ust(8.0);
        let b = k.ust(60.0);
        c.yazi(kutu(b.x, b.y, b.w, 24.0), "Barın saydamlığı", yz(14.0).kalin(500).renk(t.yazi));
        rakam(c, b, &yuzde(h.saydam), t.yazi);
        v.cizgili(c, Ayarlanan::Saydam, kutu(b.x, b.y + 22.0, b.w, 28.0), b.y + 37.0, &format!("Barın saydamlığı, yüzde {}", yuzde(h.saydam)), t.vurgu);
        // öbür saat biçimleri Ayarlar'da seçilir; seçiliyse burada da adıyla görünür
        let saatler = ["Ufuk", "Kalın", "Gizli", ["Saniyeli", "Analog", "Dikey", "Halka"][h.saat_stil.clamp(3, 6) as usize - 3]];
        for (ad, simdiki, l) in [("Bar", h.bar, &["Cam", "Şeffaf", "Buzlu"][..]), ("Konum", h.konum, &["Alt", "Üst", "Sol", "Sağ"]), ("Gösterge", h.gosterge, &["Pil", "Bellek", "İşlemci", "Gizli"]), ("Saat", h.saat_stil.min(3), &saatler[..if h.saat_stil > 2 { 4 } else { 3 }]), ("Saat boyu", h.saat_boyut, &["Küçük", "Orta", "Büyük"])] {
            let Some(i) = secenek(c, k.ust(36.0), ad, simdiki, l) else { continue };
            ayarlar::degistir(|a| match ad { "Bar" => a.bar = i, "Konum" => a.konum = i, "Gösterge" => a.gosterge = i, "Saat" => a.saat_stil = i, _ => a.saat_boyut = i });
            if ad == "Konum" { kabuk::komut(Komut::PanelKapat) } // bar başka kenara gitti
        }
    });
    if yazi_dugme(c, f, "Tüm ayarlar", Some(simge::SURGU), true).tik { kabuk::komut(Komut::PanelKapat); kabuk::komut(Komut::Ayarlar) }
}
/// Yan yana yazılı seçenekler; seçili olan bir çizginin üstünde durur.
fn secenek(c: &mut Ciz, k: Kutu, ad: &str, simdiki: u8, l: &[&str]) -> Option<u8> {
    let t = t();
    c.yazi(kutu(k.x, k.y, 80.0, k.h), ad, yz(14.0).renk(t.yazi));
    let a = kutu(k.x + 92.0, k.y, k.w - 92.0 + 12.0, k.h);
    let mut sonuc = None;
    for (i, m) in l.iter().enumerate() {
        let s = a.sutun(i, 4, 0.0); // üçlüler de aynı sütunlarda dursun
        let sec = simdiki as usize == i;
        let e = c.bolge_ayrinti(kimlik((ad, i)), s, Imlec::El, true, &format!("{ad}: {m}{}", if sec { ", seçili" } else { "" }), Rol::Sekme);
        let y = yz(13.0).kalin(if sec { 600 } else { 400 });
        let q = c.gec(kimlik((ad, i, "g")), e.uzerinde);
        c.yazi(s, m, y.renk(if sec { t.yazi } else { t.soluk.karis(t.yazi, q) }));
        if sec { let w = olc(m, y).0; c.dolgu(kutu(s.x, s.my() + 11.0, w, 2.0), 1.0, t.vurgu) }
        bilesen::halka(c, &e, 8.0);
        if e.tik && !sec { sonuc = Some(i as u8) }
    }
    sonuc
}

/// Liste sayfalarında tuşlar: yukarı / aşağı satırlar arasında gezer, F5 yeniler, parola yazılırken Enter bağlanır.
pub fn tus(v: &mut Liste, s: Sayfa, tus: VIRTUAL_KEY, p: &Pencere) -> bool {
    let odak = p.girdi(|g| g.odak()).unwrap_or(0);
    match tus {
        VK_RETURN if odak == kimlik(PAROLA) && v.acilan.is_some() => { v.gonder = true; true }
        VK_F5 if s == Sayfa::Wifi => { tara(); true }
        VK_DOWN | VK_UP if !v.satirlar.is_empty() => {
            let i = v.satirlar.iter().position(|s| s.0 == odak);
            let son = v.satirlar.len() - 1;
            let i = match (i, tus == VK_DOWN) { (None, true) => 0, (None, false) => son, (Some(i), true) => (i + 1).min(son), (Some(i), false) => i.saturating_sub(1) };
            let (id, y, h) = v.satirlar[i];
            p.girdi(|g| { g.klavyeyle_odakla(id); g.kaydir_getir(kimlik("alt-liste"), y, h) });
            true
        }
        _ => false,
    }
}
