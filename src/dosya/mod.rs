//! Dosya gezgini (kendi süreci). Tek pencere: sonradan açılan klasörler sekme olur.
use crate::{ayarlar, cekirdek::*, sistem::tek};
use std::{path::PathBuf, sync::Arc};
use windows::Win32::UI::WindowsAndMessaging::WM_DEVICECHANGE;
mod bicim; mod durum; pub mod depo; mod gezgin; pub mod isler; mod izle; mod komut; mod liste; mod metin_gor; mod onizleme; mod oynatici; mod sekme; mod simgeler; mod soru; mod tara; mod ust; mod yan; pub mod yerler; mod yol;
pub use simgeler::klasor_ornegi;
use gezgin::*; use soru::Soru;

impl Gorunum for Gezgin {
    fn ciz(&mut self, c: &mut Ciz) {
        let p = c.p.clone();
        for f in std::mem::take(&mut self.odak_istek) { f(c.gi) }
        let ad = yol::ad(self.yer().hedef()).to_string();
        if self.baslik != ad { p.baslik(&format!("{ad} – Dosyalar")); self.baslik = ad }
        self.hedefler.clear();
        self.simgeler.kare_basi();
        c.dolgu(c.alan, 0.0, t().panel);
        let mut a = c.alan;
        a.ust(ust::CIZGI);
        let yw = c.yaylan(kimlik("yan-w"), if self.yan_acik { yan::YAN } else { 0.0 }, 700.0);
        if yw > 1.0 { let k = a.sol(yw); c.icinde(k, |c| self.yan_ciz(c, kutu(k.sag_x() - yan::YAN, k.y + 8.0, yan::YAN, k.h - 8.0))) } else { a.sol(8.0); }
        let gez = a.ust(ust::GEZINTI);
        let dur = a.alt(ust::DURUM);
        if self.oniz_acik { self.oniz_guncelle(&p) }
        // dar pencerede listeye yer kalsın
        let ow = if self.oniz_acik && a.w > 560.0 { self.oniz_en.min(a.w - if self.cift { 480.0 } else { 320.0 }) } else { 0.0 };
        if ow > 200.0 { let k = a.sag(ow); self.oniz_ciz(c, k) }
        self.bolmeler_ciz(c, a);
        self.durum_ciz(c, kutu(dur.x + 16.0, dur.y, dur.w - 16.0, dur.h));
        self.gezinti_ciz(c, gez);
        let ok = 4.0 * 34.0 + 10.0;
        self.oneri_ciz(c, kutu(gez.x + ok, gez.y + 50.0, 360.0, 0.0));
        self.baslik_ciz(c);
        self.soru_ciz(c);
        self.simgeler.kare_sonu(&p);
        c.sonra(240_000); // gün ilerledikçe ışık yürür
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Bas { d, .. } => {
                self.ekler = ek_tuslar();
                match d { Dugme::Geri if self.sorular.is_empty() => self.geri(p), Dugme::Ileri if self.sorular.is_empty() => self.ileri(p), _ => return false }
                true
            }
            // sekmelerin üstünde teker: yan sekmeye
            Olay::Teker { y, dikey, .. } if *y < ust::CIZGI && *dikey != 0.0 && self.sorular.is_empty() => { let i = if *dikey > 0.0 { self.aktif.checked_sub(1) } else { Some(self.aktif + 1) }; if let Some(i) = i { self.sekme_sec(i, p) } true }
            Olay::Tus { tus, ctrl, shift, alt, tekrar } => *tekrar && self.tekrarsiz(*tus, p) || self.tus(*tus, *ctrl, *shift, *alt, p),
            Olay::Yazi(k) => self.harf(*k, p),
            Olay::Boyut | Olay::Tasindi => { self.boyutlandi(p); false }
            Olay::Etkin(true) => { ayarlar::uygula(); self.one_geldi(p); false }
            Olay::Kapat => { self.kapanis(p); true }
            Olay::Ileti { m: WM_DEVICECHANGE, .. } => { p.zamanla(1, 600); true }
            Olay::Zaman(1) => { p.zaman_durdur(1); self.yerleri_yenile(p); true }
            Olay::Sistem(SistemOlay::Kapaniyor) => { self.hemen_yaz(p); false }
            Olay::Sistem(SistemOlay::Uyandi) => { self.yerleri_yenile(p); self.one_geldi(p); false }
            _ => false,
        }
    }
}
thread_local! { static SAHTE_EK: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) }; }
/// (Ctrl, Shift) basılı mı. Sınamada kullanıcının klavyesine bakılmaz.
fn ek_tuslar() -> (bool, bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if sinamada() { return SAHTE_EK.get() }
    let b = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) } < 0;
    (b(VK_CONTROL), b(VK_SHIFT))
}

impl Gezgin {
    /// Pencerenin üstünde sürüklenen dosyalar: altındaki hedefi bul, parlat; sekmenin üstünde beklenince o sekmeye geç.
    fn birakma(&mut self, o: isler::BirakOlay, p: &Pencere) -> Option<String> {
        use isler::BirakOlay::*;
        let bul = |g: &Gezgin, x: f32, y: f32| g.hedefler.iter().rev().find(|(k, ..)| k.icinde(x, y)).map(|(_, h, id)| (h.clone(), *id));
        match o {
            Uzerinde(x, y) => {
                let b = if self.sorular.is_empty() { bul(self, x, y) } else { None };
                let yol_ = b.as_ref().and_then(|(h, _)| match h { Hedef::Klasor(y) if y == yol::PC || y == yol::AG || yol::sunucu(y) => None, Hedef::Klasor(y) => Some(y.clone()), Hedef::Sekme(i) => self.sekmeler.get(*i).map(|y| y.hedef().to_string()).filter(|y| !yol::liste(y)), Hedef::Sik => Some("wbd:sik".into()) });
                // listenin kenarında beklerken kayar
                if let Some(s) = [false, true].into_iter().find(|s| self.hedefler.iter().any(|(k, _, i)| *i == liste_id(*s) && k.icinde(x, y))) {
                    let k = self.hedefler.iter().find(|h| h.2 == liste_id(s)).unwrap().0;
                    let d = if y < k.y + 40.0 { -24.0 } else if y > k.alt_y() - 24.0 { 24.0 } else { 0.0 };
                    if d != 0.0 { let id = kimlik(("liste-kay", s)); p.girdi(|g| { let z = (g.kaydirma(id) + d).max(0.0); g.kaydir_kur(id, z) }); p.yenile() }
                }
                let id = b.as_ref().filter(|_| yol_.is_some() || matches!(b, Some((Hedef::Sekme(_), _)))).map(|b| b.1);
                if self.ustunde.map(|u| u.0) != id { self.ustunde = id.map(|i| (i, dongu::zaman())); p.yenile() }
                if let Some((Hedef::Sekme(i), id)) = b { if i != self.aktif && i < self.sekmeler.len() {
                    let (posta, no) = (p.posta::<Gezgin>(), self.sekmeler[i].no);
                    sonra(700, move || posta.gonder(move |g, p| if g.ustunde.is_some_and(|u| u.0 == id && dongu::zaman() - u.1 > 0.65) { if let Some(i) = g.sekmeler.iter().position(|y| y.no == no) { g.sekme_sec(i, p) } }));
                } }
                yol_
            }
            Ayrildi => { self.ustunde = None; p.yenile(); None }
            Birakildi(l, tasi, x, y) => {
                self.ustunde = None;
                p.yenile();
                match bul(self, x, y)?.0 {
                    Hedef::Sik => { let posta = p.posta::<Gezgin>(); is(move || for y in l { if yol::ftp(&y) || std::path::Path::new(&y).is_dir() { posta.gonder(move |g, p| g.sik_degis(y, true, p)) } }) }
                    h => { let h = match h { Hedef::Sekme(i) => self.sekmeler.get(i)?.hedef().to_string(), Hedef::Klasor(y) => y, Hedef::Sik => unreachable!() }; if !yol::liste(&h) && !l.iter().any(|y| yol::icinde(&h, y) || yol::ayni(&yol::ust(y), &h)) { self.aktar(l, h, tasi, p) } }
                }
                None
            }
        }
    }
}

/// Pencereyi kurar ve işlerle bağlar.
fn pencere(g: Gezgin, d: &durum::Durum) -> windows::core::Result<Pencere> {
    let p = Pencere::ac(Ayar { en_az: durum::EN_AZ, ..Ayar::yeni(Tur::Normal, "Dosyalar", d.en, d.boy) }, g)?;
    let posta = p.posta::<Gezgin>();
    isler::cakisma_soran(Arc::new(move |c, y| posta.gonder(move |g, p| g.sor(Soru::cakisma(c, y), p))));
    isler::giris_soran(Arc::new(move |s, h, y| posta.gonder(move |g, p| g.sor(Soru::giris(s, h, y), p))));
    let posta = p.posta::<Gezgin>();
    isler::birakma_bildir(Arc::new(move |d| posta.gonder(move |g, p| g.getirilen(d, p))));
    p.dinle(WM_DEVICECHANGE);
    Ok(p)
}

/// `--dosya [yol]`
pub fn calistir(yol_: Option<PathBuf>) -> ! {
    let y = yol_.map(|y| y.to_string_lossy().into_owned());
    // açık pencere varsa klasör orada sekme olur; yanıt vermiyorsa kendi penceremiz açılır
    if !tek::ilk_mi("dosya") && tek::gonder_esz("dosya", &y.iter().cloned().collect::<Vec<_>>()) { dongu::bitir(0) }
    dongu::baslat();
    ayarlar::yukle();
    let (en, boy) = { let k = pencere::ekran(Default::default()).1; (k.2 as f32, k.3 as f32) };
    let mut d = durum::Durum::coz(&ayar::oku("dosya.txt").unwrap_or_default());
    let olcek = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
    (d.en, d.boy) = (d.en.min(en / olcek - 16.0).max(durum::EN_AZ.0), d.boy.min(boy / olcek - 16.0).max(durum::EN_AZ.1));
    let sik = durum::sik_coz(&ayar::oku("sik.txt").unwrap_or_default());
    let g = Gezgin::olustur(d.clone(), sik, y.map(|y| yol::coz(&y, &yerler::ev())));
    let p = match pencere(g, &d) { Ok(p) => p, Err(h) => { ayar::kaydet_satir("hata.txt", &format!("dosyalar penceresi: {h}")); dongu::bitir(1) } };
    p.goster(); // ilk kare: hiçbir klasör okunmadan
    if d.kapli { p.kapla_degis() }
    // bırakma hedefi kabuk kitaplıklarını yükler: ilk kare yola çıktıktan sonra
    let p2 = p.clone();
    isler::birakma_kur(&p, move |o| p2.ile::<Gezgin, _>(|g, p| g.birakma(o, p)).flatten());
    p.ile::<Gezgin, _>(|g, p| g.basla(p));
    let posta = p.posta::<Gezgin>();
    tek::dinle("dosya", move |k| posta.gonder(move |g, p| g.disaridan(k.into_iter().next().filter(|y| !y.is_empty()), p)));
    sistem_dinle(|o| if o == SistemOlay::BizimAyar { ayarlar::yenile() });
    if tek::ilk_mi("dosya") { isler::gecici_temizle() } // yanıt vermeyen eski penceremiz varsa dosyaları onundur
    dongu::calistir();
    dongu::bitir(0)
}

#[cfg(test)]
mod sinama;
