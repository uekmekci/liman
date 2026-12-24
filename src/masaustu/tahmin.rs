//! 14 günlük tahmin: tek bir ufuk çizgisi. Üstünde sıcaklığın bandı akar, altına yağış sarkar; seçilen günün ayrıntısı en altta.
use super::{pencereler, veri::{self, Gun, Hava}};
use crate::{cekirdek::*, gok};
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const EN: f32 = 728.0;
pub const BOY: f32 = 476.0;
const KOSE: f32 = 24.0;
const YAGMUR: Renk = Renk::h(0x8CBEF5);

#[derive(Default)]
pub struct Tahmin { sec: usize }

thread_local! { static ACILDI: std::cell::Cell<f64> = const { std::cell::Cell::new(f64::NEG_INFINITY) }; }
/// Karta tıklandı: açıksa kapat, kapalıysa kartın yanında aç.
pub fn degistir() {
    let Some(p) = pencereler() else { return };
    // masaüstünde çift tıklama alışkanlıktır: ikinci tık yeni açılanı kapatmasın
    if p.tahmin.gorunur() { if dongu::zaman() - ACILDI.get() > 0.5 { kapat(&p.tahmin) } return }
    ACILDI.set(dongu::zaman());
    let o = p.kart.olcek();
    let ((kx, ky), (kw, kh), (ex, ey, ew, eh)) = (p.kart.yer(), p.kart.boyut_px(), pencere::ekran(p.kart.hwnd()).1);
    let px = |v: f32| (v * o).round() as i32;
    let (w, h, b) = (px(EN).min(ew - px(20.0)), px(BOY).min(eh - px(20.0)), px(10.0));
    // kartın solunda; sığmazsa altında
    let (x, y) = if kx - b - w >= ex + b { (kx - b - w, ky) } else { (kx + kw - w, ky + kh + b) };
    p.tahmin.ile::<Tahmin, _>(|v, _| v.sec = 0);
    let (x, y, g) = (x.clamp(ex + b, (ex + ew - b - w).max(ex + b)), y.clamp(ey + b, (ey + eh - b - h).max(ey + b)), px(super::GOLGE_PAY));
    p.tahmin.yerlestir(x, y, w, h);
    p.tahmin_golge.yerlestir(x - g, y - g, w + 2 * g, h + 2 * g);
    p.tahmin_golge.belir(8.0, 0.0, 180);
    p.tahmin.belir(8.0, 0.0, 180);
}
pub fn kapat(p: &Pencere) { if let Some(x) = pencereler() { x.tahmin_golge.kaybol(6.0, 0.0, 130) } p.kaybol(6.0, 0.0, 130) }

/// Sıcaklığın rengi: buzdan kora.
fn isi_rengi(d: f32) -> Renk {
    const L: [(f32, u32); 6] = [(-12.0, 0x8AA6F2), (0.0, 0x7DB8EE), (10.0, 0x8FCBB8), (19.0, 0xE9CF7E), (28.0, 0xF6A45C), (38.0, 0xEB6B4E)];
    let i = L.iter().rposition(|x| x.0 <= d).unwrap_or(0).min(L.len() - 2);
    Renk::h(L[i].1).karis(Renk::h(L[i + 1].1), ((d - L[i].0) / (L[i + 1].0 - L[i].0)).clamp(0.0, 1.0))
}
/// Noktalardan geçen yumuşak eğri; iki uçta yatay uzar.
fn egri(y: &mut ciz::YolKurucu, n: &[(f32, f32)]) {
    for i in 1..n.len() {
        let (a, b) = (n[i - 1], n[i]);
        // eğim komşulardan; tepe ve çukurda yatay: eğri gerçek değeri aşmaz
        let m = |i: usize| { if i == 0 || i + 1 == n.len() { return 0.0 } let (p, q) = ((n[i].1 - n[i - 1].1) / (n[i].0 - n[i - 1].0), (n[i + 1].1 - n[i].1) / (n[i + 1].0 - n[i].0)); if p * q <= 0.0 { 0.0 } else { 2.0 * p * q / (p + q) } };
        let d = (b.0 - a.0) / 3.0;
        y.egri(a.0 + d, a.1 + m(i - 1) * d, b.0 - d, b.1 - m(i) * d, b.0, b.1);
    }
}

impl Tahmin {
    #[cfg(test)] pub fn secili(&self) -> usize { self.sec }
    fn gunler(&mut self, c: &mut Ciz, a: Kutu, h: &Hava, l: &[Gun], u: i64) {
        let t = t();
        let (etiket, alan) = (kutu(a.x, a.y, 54.0, a.h), kutu(a.x + 54.0, a.y, a.w - 54.0, a.h));
        let col = |i: usize| alan.sutun(i, l.len(), 0.0);
        // ---------- seçim levhası
        let x = c.yaylan(kimlik("sec"), col(self.sec).x, 520.0);
        c.dolgu(kutu(x, a.y, col(0).w, a.h), 12.0, t.secili);
        let (bant, cizgi) = (kutu(alan.x, a.y + 74.0, alan.w, 128.0), c.px(a.y + 212.0));
        let (dip, tepe) = l.iter().fold((f32::MAX, f32::MIN), |x, g| (x.0.min(g.en_az), x.1.max(g.en_cok)));
        let y = |v: f32| bant.y + 20.0 + (bant.h - 38.0) * (1.0 - (v - dip) / (tepe - dip).max(1.0));
        let nokta = |f: &dyn Fn(&Gun) -> f32| -> Vec<(f32, f32)> { let mut v: Vec<_> = l.iter().enumerate().map(|(i, g)| (col(i).mx(), y(f(g)))).collect(); let (a, b) = (v[0], v[v.len() - 1]); let p = col(0).w * 0.36; v.insert(0, (a.0 - p, a.1)); v.push((b.0 + p, b.1)); v };
        // ---------- sıcaklık bandı
        let (ust, alt) = (nokta(&|g| g.en_cok), nokta(&|g| g.en_az));
        let ters: Vec<_> = alt.iter().rev().copied().collect();
        let dolu = Yol::kur(|p| { p.git(ust[0].0, ust[0].1); egri(p, &ust); p.cizgi(ters[0].0, ters[0].1); egri(p, &ters); p.kapat() });
        let kenar = |v: &[(f32, f32)]| Yol::kur(|p| { p.git(v[0].0, v[0].1); egri(p, v) });
        let (d0, d1) = (n(0.0, y(tepe)), n(0.0, y(dip)));
        let renkler = |al: f32| -> Vec<(f32, Renk)> { (0..5).map(|i| { let q = i as f32 / 4.0; (q, isi_rengi(tepe + (dip - tepe) * q).alfa(al)) }).collect() };
        c.yol_gecis(&dolu, d0, d1, &renkler(0.30));
        c.yol_gecis_ciz(&kenar(&ust), 2.0, d0, d1, &renkler(1.0));
        c.yol_gecis_ciz(&kenar(&alt), 1.5, d0, d1, &renkler(0.65));
        // ---------- günler
        let mut sec = None;
        for (i, g) in l.iter().enumerate() {
            let k = col(i);
            let ad = if i == 0 { "Bugün" } else { veri::gun_kisa(g.tarih) };
            let e = c.bolge_ayrinti(kimlik(("gun", i)), k, Imlec::El, true, &format!("{}: {}, en çok {}, en az {}, yağış %{}, rüzgâr {} km/sa", veri::tarih_yazisi(g.tarih), veri::durum_adi(g.kod), veri::derece(g.en_cok), veri::derece(g.en_az), g.yagis, g.ruzgar.round()), Rol::Sekme);
            if e.uzerinde && self.sec != i { c.dolgu(kutu(k.x, a.y, k.w, a.h), 12.0, t.uzeri.alfa(0.6)) }
            if e.tik { sec = Some(i) }
            let on = i == self.sec;
            c.yazi(kutu(k.x, a.y + 8.0, k.w, 16.0), ad, yz(12.0).kalin(if i == 0 || on { 600 } else { 500 }).orta().renk(t.yazi));
            c.yazi(kutu(k.x, a.y + 24.0, k.w, 16.0), &veri::ayin_gunu(g.tarih).to_string(), yz(12.0).orta().renk(t.soluk));
            c.simge(kutu(k.x, a.y + 46.0, k.w, 20.0), veri::hava_simgesi(g.kod, true), t.yazi.alfa(0.9));
            c.yazi(kutu(k.x, y(g.en_cok) - 21.0, k.w, 18.0), &veri::derece(g.en_cok), yz(13.0).kalin(600).orta().renk(t.yazi));
            c.yazi(kutu(k.x, y(g.en_az) + 3.0, k.w, 18.0), &veri::derece(g.en_az), yz(12.0).orta().renk(t.soluk));
            // yağış çizginin altına sarkar
            if g.yagis >= 5 { let b = 4.0 + 24.0 * g.yagis as f32 / 100.0; let q = kutu(c.px(k.mx() - 6.0), cizgi, 12.0, b); let y = Yol::kur(|p| { p.git(q.x, q.y); p.cizgi(q.sag_x(), q.y); p.cizgi(q.sag_x(), q.alt_y() - 3.0); p.yay(3.0, 3.0, 0.0, false, true, q.sag_x() - 3.0, q.alt_y()); p.cizgi(q.x + 3.0, q.alt_y()); p.yay(3.0, 3.0, 0.0, false, true, q.x, q.alt_y() - 3.0); p.kapat() }); c.yol_gecis(&y, n(0.0, cizgi), n(0.0, cizgi + 28.0), &[(0.0, YAGMUR.alfa(0.95)), (1.0, YAGMUR.alfa(0.55))]) }
            c.yazi(kutu(k.x, cizgi + 32.0, k.w, 16.0), &if g.yagis >= 5 { format!("%{}", g.yagis) } else { "–".into() }, yz(12.0).orta().renk(if g.yagis >= 5 { YAGMUR } else { t.soluk.alfa(0.5) }));
            let rz = kutu(k.x, cizgi + 54.0, k.w, 16.0);
            let m = format!("{}", g.ruzgar.round());
            let w = olc(&m, yz(12.0)).0;
            let mut q = rz.ortala(w + if g.yon.is_some() { 14.0 } else { 0.0 }, 16.0);
            if let Some(d) = g.yon { let s = q.sol(11.0).ortala(11.0, 11.0); c.dondur(d + 180.0, s.orta(), |c| c.simge_kalin(s, simge::OK_UST, t.soluk, 1.3)); q.sol(3.0); } // ok, rüzgârın gittiği yöne bakar
            c.yazi(q, &m, yz(12.0).renk(t.soluk));
            bilesen::halka(c, &Etki { kutu: k.ic(2.0), ..e }, 10.0);
        }
        // ---------- ufuk: ışık bugünün sütununda, günün saatinde
        let gk = gok::simdi();
        let sx = col(0).x + col(0).w * ((u + h.fark).rem_euclid(86_400) as f32 / 86_400.0);
        c.yol_isik_ciz(&Yol::kur(|p| { p.git(alan.x, cizgi); p.cizgi(alan.sag_x(), cizgi) }), 1.5, n(sx, cizgi), 420.0, 420.0, &[(0.0, gk.isik), (0.06, gk.isik.alfa(0.9)), (0.25, Renk::BEYAZ.alfa(0.34)), (1.0, Renk::BEYAZ.alfa(0.20))]);
        for (y, m) in [(cizgi + 32.0, "Yağış"), (cizgi + 54.0, "Rüzgâr")] { c.yazi(kutu(etiket.x, y, etiket.w, 16.0), m, yz(12.0).renk(t.soluk)); }
        if let Some(i) = sec { self.sec = i; c.surdur() }
    }
    fn ayrinti(&self, c: &mut Ciz, mut a: Kutu, h: &Hava, g: &Gun, u: i64) {
        let t = t();
        // ---------- söz
        let mut s = a.sol(216.0);
        c.yazi(s.ust(22.0), &veri::tarih_yazisi(g.tarih), yz(15.0).kalin(600).renk(t.yazi)); s.ust(4.0);
        let yagis = if g.miktar >= 0.1 { format!(", {} mm yağış", if g.miktar < 10.0 { format!("{:.1}", g.miktar).replace('.', ",") } else { format!("{:.0}", g.miktar) }) } else { String::new() };
        c.yazi(s.ust(20.0), &format!("{}{yagis}", veri::durum_adi(g.kod)), yz(13.0).renk(t.soluk));
        c.yazi(s.ust(20.0), &format!("Rüzgâr {}{} km/sa", g.yon.map_or(String::new(), |d| format!("{} ", veri::yon_adi(d))), g.ruzgar.round()), yz(13.0).renk(t.soluk));
        a.sol(20.0);
        // ---------- gündüz: doğuştan batışa yay
        let mut s = a.sol(148.0); a.sol(28.0);
        if let (Some(d), Some(b)) = (g.dogus, g.batis) {
            let saat = |x: i64| { let y = (x + h.fark).rem_euclid(86_400); format!("{:02}:{:02}", y / 3600, y / 60 % 60) };
            let alt = s.alt(18.0);
            let y = c.px(alt.y - 5.0);
            let (rx, ry) = (58.0, 34.0);
            let gk = gok::simdi();
            c.yol_ciz(&Yol::kur(|p| { p.git(s.mx() - rx, y); p.yay(rx, ry, 0.0, false, true, s.mx() + rx, y) }), t.cizgi.alfa(2.2), 1.5);
            if self.sec == 0 && gk.gunduz { let q = gk.yol * std::f32::consts::PI; c.icinde(kutu(s.x, s.y - 10.0, s.w, y - s.y + 10.0), |c| c.daire(n(s.mx() - rx * q.cos(), y - ry * q.sin()), 5.0, gk.isik)) }
            c.cizgi(n(s.x, y), n(s.sag_x(), y), t.yazi.alfa(0.30), 1.5);
            c.yazi(alt, &saat(d), yz(12.0).renk(t.soluk)); c.yazi(alt, &saat(b), yz(12.0).sona().renk(t.soluk));
            let sn = (b - d + 30) / 60;
            c.yazi(kutu(s.x, y - 20.0, s.w, 16.0), &format!("{} sa {} dk", sn / 60, sn % 60), yz(12.0).orta().renk(t.soluk));
        }
        // ---------- saat saat
        let gece = g.tarih * 86_400 - h.fark;
        let l: Vec<_> = (0..8).filter_map(|i| Some((i, h.saat(gece + i * 3 * 3600)?))).collect();
        if l.is_empty() { c.yazi(a, "Saatlik tahmin henüz yok", yz(13.0).orta().renk(t.soluk)); return }
        for (i, s) in l {
            let mut k = a.sutun(i as usize, 8, 0.0);
            let simdi = (0..3 * 3600).contains(&(u - gece - i * 3 * 3600));
            c.yazi(k.ust(20.0), &format!("{:02}", i * 3), yz(12.0).orta().kalin(if simdi { 600 } else { 400 }).renk(if simdi { t.yazi } else { t.soluk })); k.ust(4.0);
            c.simge(k.ust(18.0).ortala(16.0, 16.0), veri::hava_simgesi(s.kod, g.dogus.zip(g.batis).map_or((7..19).contains(&(i * 3)), |(d, b)| (d - 1800..b).contains(&(gece + i * 3 * 3600)))), t.yazi.alfa(0.8)); k.ust(4.0);
            c.yazi(k.ust(20.0), &veri::derece(s.sicaklik), yz(13.0).kalin(600).orta().renk(t.yazi));
        }
    }
}
impl Gorunum for Tahmin {
    fn ciz(&mut self, c: &mut Ciz) {
        let (t, u, k) = (t(), gok::unix(), c.alan);
        c.p.govde(&[(k, KOSE - 2.0)]);
        c.dolgu(k, KOSE, t.panel);
        let (hava, hata, suruyor) = veri::al();
        let mut a = k.ic2(24.0, 18.0);
        // günler gerçek bugünden başlar: gece yarısından sonra ya da eski veride dün "Bugün" olmaz
        let Some(h) = hava.filter(|h: &Rc<Hava>| !h.gunler_den(u - gok::kayma()).is_empty()) else {
            let mut o = a.ortala(320.0, 132.0);
            c.simge(o.ust(40.0).ortala(36.0, 36.0), simge::BULUT, t.soluk); o.ust(12.0);
            c.yazi(o.ust(24.0), if hata.is_some() { "Tahmin alınamadı" } else { "Tahmin alınıyor…" }, yz(15.0).kalin(600).orta().renk(t.yazi)); o.ust(16.0);
            if !suruyor && hata.is_some() && c.dugme(o.ust(36.0).ortala(150.0, 36.0), Some(simge::YENILE), "Yeniden dene", false).tik { veri::yenile() }
            return;
        };
        let l = h.gunler_den(u - gok::kayma());
        self.sec = self.sec.min(l.len() - 1);
        let mut b = a.ust(30.0);
        c.yazi(b, &{ let y = u - gok::kayma() - h.an; if y < 90 { "Az önce güncellendi".into() } else { format!("{} önce güncellendi", gok::kalan(y)) } }, yz(12.0).sona().renk(t.soluk));
        let y20 = yz(20.0).baslik().kalin(500).renk(t.yazi);
        let w = olc(&h.yer.ad, y20).0.min(380.0);
        c.yazi(b.sol(w), &h.yer.ad, y20); b.sol(10.0);
        c.yazi(b.kay(0.0, 2.0), &format!("{} günlük tahmin", l.len()), yz(13.0).renk(t.soluk));
        a.ust(10.0);
        self.gunler(c, a.ust(292.0), &h, l, u);
        a.ust(14.0); c.ayrac_y(a.x, a.y, a.w, t.cizgi); a.ust(14.0);
        self.ayrinti(c, a, &h, &l[self.sec], u);
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Etkin(false) => { let p = p.clone(); birazdan(move || kapat(&p)); true }
            Olay::Tus { tus, .. } => { let son = veri::al().0.map_or(0, |h| h.gunler_den(gok::unix() - gok::kayma()).len().saturating_sub(1)); match VIRTUAL_KEY(*tus) { VK_ESCAPE => { let p = p.clone(); birazdan(move || kapat(&p)) } VK_LEFT => self.sec = self.sec.saturating_sub(1), VK_RIGHT => self.sec = (self.sec + 1).min(son), VK_HOME => self.sec = 0, VK_END => self.sec = son, _ => return false } true }
            _ => false,
        }
    }
}
