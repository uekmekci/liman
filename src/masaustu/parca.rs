//! Çalan parça: ekranın tepesinde ince bir şerit. Alt kenarı ufuk çizgisidir, ışık parçanın geldiği yerdedir. İmleç gelince açılır.
//! Tam ekranda hiç görünmez; kaplanmış pencerede ancak imleç ekranın tepesinde bekleyince iner.
use super::{MASA, pencereler, veri};
use crate::{ayarlar, cekirdek::*, gok, sistem::{medya::{self, MedyaDurum}, pencereler::OnDurum}};
use std::cell::Cell;
use windows::Win32::Foundation::{HWND, POINT};

const EN: f32 = 400.0;
const BOY: f32 = 140.0;
const INCE: f32 = 30.0;

#[derive(Default)]
pub struct Parca { m: Option<MedyaDurum>, /** duraklatıldığı an */ durdu: Option<f64>, acik: bool, cikti: Option<f64> }
impl Parca {
    pub fn kur(&mut self, m: Option<MedyaDurum>) { if self.m.as_ref().is_some_and(|x| x.caliyor) && m.as_ref().is_some_and(|x| !x.caliyor) { self.durdu = Some(zaman()) } self.m = m }
    /// Çalıyor ya da yeni duraklatıldı (hemen kaybolmasın, yanlışlıkla durdurulan geri başlatılabilsin).
    fn var(&self) -> bool { self.m.as_ref().is_some_and(|m| m.caliyor || self.acik || self.durdu.is_some_and(|d| zaman() - d < 60.0)) }
}
thread_local! { static CAGRILDI: Cell<bool> = const { Cell::new(false) }; static YOKLUYOR: Cell<bool> = const { Cell::new(false) }; }

/// Görünmesi gerekiyor mu: bak, göster ya da gizle.
pub fn denetle() {
    let Some(p) = pencereler() else { return };
    let (d, masaustu) = MASA.get();
    let a = ayarlar::al();
    let var = a.parca && dongu::ekran_acik() && !dongu::oturum_kilitli() && p.parca.ile::<Parca, _>(|v, _| v.var()).unwrap_or(false);
    let kapli = d == OnDurum::Kapli && !masaustu;
    if !kapli { CAGRILDI.set(false) }
    if kapli && var && !YOKLUYOR.replace(true) { yokla(0) }
    if var && (masaustu || d != OnDurum::TamEkran) && (!kapli || CAGRILDI.get()) {
        let (e, o) = (pencere::ekran(HWND::default()).0, p.parca.olcek());
        let px = |v: f32| (v * o).round() as i32;
        // üstteki barın altında dursun
        p.parca.yerlestir(e.0 + (e.2 - px(EN)) / 2, e.1 + px(if a.konum == 1 && !kapli { 74.0 } else { 8.0 }), px(EN), px(BOY));
        if !p.parca.gorunur() { p.parca.belir(0.0, -10.0, 180) }
        p.parca.yenile();
        if p.parca.ile::<Parca, _>(|v, _| v.m.as_ref().is_some_and(|m| !m.caliyor)) == Some(true) { sonra(60_500, denetle); }
    } else if p.parca.gorunur() { p.parca.kaybol(0.0, -10.0, 130) }
}
/// Kaplanmış pencerede tepeye dokunuş ancak sorularak anlaşılır (oraya konan pencere, altındaki sekmelere tıklamayı keserdi).
/// Yalnız parça çalarken ve pencere kaplıyken, saniyede dört kez.
fn yokla(kez: u8) {
    sonra(250, move || {
        let Some(p) = pencereler() else { return };
        let (d, masaustu) = MASA.get();
        if d != OnDurum::Kapli || masaustu || !dongu::ekran_acik() || !p.parca.ile::<Parca, _>(|v, _| v.var()).unwrap_or(false) { YOKLUYOR.set(false); return denetle() }
        let mut i = POINT::default();
        if !sinamada() { unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut i); } }
        let ((x, y), (w, _), o) = (p.parca.yer(), p.parca.boyut_px(), p.parca.olcek());
        let boyunca = i.x >= x && i.x < x + w;
        let acik = p.parca.ile::<Parca, _>(|v, _| v.acik).unwrap_or(false);
        let tepede = i.y <= pencere::ekran(HWND::default()).0.1 + 1 && boyunca;
        let icerde = boyunca && i.y < y + ((INCE + 10.0) * o) as i32;
        let kal = if CAGRILDI.get() { acik || icerde } else { tepede && kez >= 1 };
        if CAGRILDI.replace(kal) != kal { denetle() }
        yokla(if tepede { kez.saturating_add(1) } else { 0 })
    });
}
fn sure(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }

impl Gorunum for Parca {
    fn ciz(&mut self, c: &mut Ciz) {
        let Some(m) = self.m.clone() else { c.p.govde(&[(kutu(0.0, 0.0, 1.0, 1.0), 0.0)]); return };
        let (tm, g) = (t(), gok::simdi());
        // ---------- biçim: ince şeritten panele
        if self.cikti.is_some_and(|t| c.zaman - t > 0.22) { (self.acik, self.cikti) = (false, None) } else if self.cikti.is_some() { c.sonra(60) }
        let s = c.yaylan_sonum(kimlik("ac"), self.acik as u8 as f32, 620.0, 0.9).clamp(0.0, 1.02);
        let (yb, ys) = (yz(13.0).kalin(600), yz(13.0));
        let (bw, sw) = (olc(&m.baslik, yb).0, if m.sanatci.is_empty() { 0.0 } else { olc(&m.sanatci, ys).0 + 8.0 });
        let dar = (bw + sw + 5.0 + 20.0 + 9.0 + 15.0).clamp(120.0, 320.0);
        let q = s.min(1.0);
        let (w, h) = (dar + (EN - dar) * s.min(1.0), INCE + (BOY - INCE) * q);
        let k = c.px_kutu(kutu((c.alan.w - w) / 2.0, 0.0, w, h));
        let r = 15.0 + 7.0 * q;
        c.p.govde(&[(k, r - 1.5)]);
        let _ = c.bolge_ayrinti(kimlik("govde"), k, Imlec::Ok, false, &if m.sanatci.is_empty() { m.baslik.clone() } else { format!("{}, {}", m.baslik, m.sanatci) }, Rol::Bilgi);
        let icerde = c.fare().is_some_and(|f| k.icinde(f.x, f.y)) || c.gi.surukleniyor();
        if icerde && !self.acik { self.acik = true; c.surdur() }
        if icerde { self.cikti = None } else if self.acik && self.cikti.is_none() { self.cikti = Some(c.zaman); c.sonra(230) }
        c.dolgu(k, r, tm.panel);

        // ---------- ufuk: parçanın yolu
        let oran = if m.sure > 0.0 { m.simdi(c.zaman) / m.sure } else { 0.0 };
        let (x0, x1) = (k.x + r + (34.0) * q, k.sag_x() - r - 34.0 * q);
        let y = c.px(k.alt_y() - 0.75 - 21.25 * q);
        let mut oran_g = oran;
        if q > 0.5 && m.sure > 0.0 {
            let b = c.bolge_ayrinti(kimlik("yol"), kutu(x0 - 6.0, y - 10.0, x1 - x0 + 12.0, 20.0), Imlec::El, true, "Parçanın yeri", Rol::Kaydirici);
            let f = c.fare().map(|f| ((f.x - x0) / (x1 - x0)).clamp(0.0, 1.0));
            if let (Some(_), Some(f)) = (b.surukle, f) { oran_g = f; *c.gi.hafiza::<f32>(7) = f }
            if b.tik { medya::git(((b.yer.0 - x0) / (x1 - x0)).clamp(0.0, 1.0) * m.sure) }
            if b.birakti { let f = *c.gi.hafiza::<f32>(7); oran_g = f; medya::git(f * m.sure) }
            bilesen::halka(c, &b, 8.0);
        }
        let xp = x0 + (x1 - x0) * oran_g;
        let cz = |a: f32, b: f32| Yol::kur(|p| { p.git(a, y); p.cizgi(b, y) });
        if m.sure > 0.0 || q < 0.5 { c.yol_ciz(&cz(x0, x1), Renk::BEYAZ.alfa(0.22), 1.5) }
        if m.sure > 0.0 {
            c.yol_ciz(&cz(x0, xp), g.isik.alfa(0.9), 1.5 + 0.5 * q);
            let yr = 26.0; c.yol_isik_ciz(&cz((xp - yr).max(x0), xp.max(x0 + 0.1)), 3.0, n(xp, y), yr, yr, &[(0.0, g.isik.karis(Renk::BEYAZ, 0.35)), (1.0, g.isik.alfa(0.0))]);
            if q > 0.5 { c.daire(n(xp, y), 4.0 * q, Renk::BEYAZ) }
        }
        let kapak = |c: &mut Ciz, k: Kutu, r: f32, o: f32| match &m.kapak { Some(p) => c.resim_kapla(k, r, p, o), None => { c.dolgu(k, r, tm.secili.alfa(o)); let b = k.w * 0.56; c.simge(k.ortala(b, b), simge::MUZIK, tm.yazi.alfa(o)) } };

        // ---------- ince
        let od = (1.0 - q * 2.5).clamp(0.0, 1.0);
        if od > 0.0 {
            let mut i = kutu(k.x, k.y, k.w, INCE); i.sol(5.0);
            kapak(c, i.sol(20.0).ortala(20.0, 20.0), 10.0, od); i.sol(9.0); i.sag(15.0);
            // yer yetmezse önce sanatçı kısalır
            let b = bw.min(i.w * if sw > 0.0 { 0.68 } else { 1.0 }).max(i.w - sw).min(bw);
            c.yazi(i.sol(b), &m.baslik, yb.renk(tm.yazi.alfa(od)));
            if sw > 0.0 { i.sol(8.0); c.yazi(i, &m.sanatci, ys.renk(tm.soluk.alfa(od))); }
        }
        // ---------- açık
        let oa = ((q - 0.5) * 2.0).clamp(0.0, 1.0);
        if oa > 0.0 {
            c.icinde(k, |c| {
                let mut i = kutu(c.alan.x, 0.0, EN, BOY).ic2(18.0, 14.0);
                let u = gok::unix();
                let mut b = i.ust(20.0);
                let ys = yz(15.0).baslik().kalin(500).sona().renk(tm.yazi.alfa(oa));
                c.yazi(b.sag(48.0), &gok::saat_yaz(u), ys);
                let hava = veri::al().0.and_then(|h| h.anlik(u).map(|s| format!("  ·  {} {}", veri::derece(s.sicaklik), veri::durum_adi(s.kod)))).unwrap_or_default();
                c.yazi(b, &format!("{}{hava}", veri::tarih_yazisi(veri::yerel_gun(u))), yz(13.0).renk(tm.soluk.alfa(oa)));
                i.ust(12.0);
                let mut o = i.ust(48.0);
                kapak(c, o.sol(48.0), 8.0, oa); o.sol(12.0);
                let mut d = o.sag(108.0); o.sag(10.0);
                if m.sanatci.is_empty() { c.yazi(o, &m.baslik, yz(15.0).kalin(600).renk(tm.yazi.alfa(oa))); } else { let mut o = o.ortala(o.w, 42.0); c.yazi(o.ust(22.0), &m.baslik, yz(15.0).kalin(600).renk(tm.yazi.alfa(oa))); c.yazi(o, &m.sanatci, yz(13.0).renk(tm.soluk.alfa(oa))); }
                if oa > 0.9 { for (s, ad, kom) in [(simge::ONCEKI, "Önceki parça", -1i8), if m.caliyor { (simge::DURAKLAT, "Duraklat", 0) } else { (simge::OYNAT, "Oynat", 0) }, (simge::SONRAKI, "Sonraki parça", 1)] { if c.simge_dugme(d.sol(36.0).ortala(34.0, 34.0), s, ad).tik { medya::komut(kom) } } }
                let zy = yz(12.0).esit().renk(tm.soluk.alfa(oa));
                let alt = kutu(k.x + 18.0, y - 8.0, k.w - 36.0, 16.0);
                if m.sure > 0.0 { c.yazi(alt, &sure(oran_g * m.sure), zy); c.yazi(alt, &sure(m.sure), zy.sona()); } else { c.yazi(alt, "Canlı yayın", zy); }
            });
        }
        if m.caliyor && c.p.gorunur() { c.sonra(1000) }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        if matches!(o, Olay::FareCikti) { p.yenile() }
        false
    }
}
