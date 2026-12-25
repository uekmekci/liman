//! Seçeneklerin ne yapacağını gösteren küçük çizimler: canlı küçük masa, bar ve saat örnekleri. Kullanıcının kendi duvar kâğıdı ve kendi simgeleriyle.
use crate::{ayarlar::Ayarlar, bar::gorunum::{govde_tabani, isikli_cizgi, isik_huzmesi, oge_ciz}, bar::model::Uyg, cekirdek::*, gok::{self, Gok}, kabuk, sistem::duvar::Duvar};
use std::{cell::RefCell, sync::Arc};

thread_local! { static DUVAR: RefCell<Option<Arc<Duvar>>> = const { RefCell::new(None) }; static IZLENIYOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Duvar kâğıdını (bir kez abone olarak) izler.
pub fn duvar_izle() { if !IZLENIYOR.replace(true) { crate::sistem::duvar::izle(|d| { DUVAR.with(|x| *x.borrow_mut() = Some(d)); hepsini_yenile() }) } }
#[cfg(test)]
pub fn duvar_kur(d: Option<Duvar>) { DUVAR.with(|x| *x.borrow_mut() = d.map(Arc::new)) }
fn duvar(bulanik: bool) -> Option<Resim> { DUVAR.with(|d| d.borrow().as_ref().map(|d| if bulanik { d.bulanik.clone() } else { d.kucuk.clone() })) }
/// Duvar kâğıdı; henüz okunmadıysa renginden bir gök.
pub fn duvar_ciz(c: &Ciz, k: Kutu, r: f32, a: &Ayarlar) {
    match duvar(false) { Some(d) => c.resim_kapla(k, r, &d, 1.0), None => { let (l, s, h) = a.duvar.oklch(); c.gecis_dikey(k, r, &[(0.0, Renk::oklch_den((l * 0.75).max(0.2), s, h)), (1.0, Renk::oklch_den((l * 1.25).clamp(0.35, 0.85), s, h))]) } }
}

/// Barın küçüğü. `k`: ekran, `o`: ölçek (gerçek bar 58 DIP kalınlıkta).
pub fn bar_ciz(c: &mut Ciz, k: Kutu, a: &Ayarlar, o: f32, oran: f32) {
    let (t, g) = (t(), gok::simdi());
    let dikey = a.konum >= 2;
    let kalin = 58.0 * o;
    let (kenar, r) = (8.0 * o, 20.0 * o);
    let boy = if dikey { k.h } else { k.w };
    let uz = (boy * oran).min(boy - 4.0 * kenar);
    let b = c.px_kutu(match a.konum { 0 => kutu(k.mx() - uz / 2.0, k.alt_y() - kalin - kenar, uz, kalin), 1 => kutu(k.mx() - uz / 2.0, k.y + kenar, uz, kalin), 2 => kutu(k.x + kenar, k.my() - uz / 2.0, kalin, uz), _ => kutu(k.sag_x() - kalin - kenar, k.my() - uz / 2.0, kalin, uz) });
    // çizgi, barın ekrana bakan kenarı
    let (p, q) = match a.konum { 0 => (n(b.x, b.y), n(b.sag_x(), b.y)), 1 => (n(b.x, b.alt_y()), n(b.sag_x(), b.alt_y())), 2 => (n(b.sag_x(), b.y), n(b.sag_x(), b.alt_y())), _ => (n(b.x, b.y), n(b.x, b.alt_y())) };
    let yer = |u: f32| n(p.x + (q.x - p.x) * u, p.y + (q.y - p.y) * u);
    let (iu, m) = (0.06 + 0.88 * g.yol, yer(0.06 + 0.88 * g.yol));
    // gerçek bar gibi: açık kâğıtta gövde okunacak kadar koyu, şeffaf stilde de
    let taban = DUVAR.with(|d| d.borrow().as_ref().map_or(0.0, |d| { let l = d.serit(kutu((b.x - k.x) / k.w, (b.y - k.y) / k.h, b.w / k.w, b.h / k.h), dikey).into_iter().fold(0.0, f32::max); govde_tabani(l, t.panel, a.bar == 1) }));
    if a.bar != 1 || taban > 0.0 {
        c.golge(b, r, 8.0 * o, Renk::SIYAH.alfa(0.34));
        if a.bar == 2 { if let Some(d) = duvar(true) { c.resim_kapla(b, r, &d, 1.0) } }
        c.dolgu(b, r, t.panel.alfa((if a.bar == 1 { 0.0 } else { 1.0 - a.saydam }).max(taban)));
    }
    let uc = (r / uz.max(1.0)).min(0.4);
    let (x, y) = (yer(uc), yer(1.0 - uc));
    let yol = Yol::kur(|k| { k.git(x.x, x.y); k.cizgi(y.x, y.y) });
    isikli_cizgi(c, &yol, m, &g);
    let yr = ((26.0 + 70.0 * g.tirmanis) * o).max(7.0);
    let (h1, h2) = (yer((iu - yr / uz).max(uc)), yer((iu + yr / uz).min(1.0 - uc)));
    isik_huzmesi(c, h1, h2, m, yr, &g);
    if o < 0.25 { // karo: simge yerine nokta
        let d = kalin * 0.34;
        let n_ = ((uz - 2.0 * r) / (d * 2.1)) as usize;
        for i in 0..n_ { let u = (i as f32 + 0.5 - n_ as f32 / 2.0) * d * 2.1; let m = if dikey { n(b.mx(), b.my() + u) } else { n(b.mx() + u, b.my()) }; c.dolgu(kutu(m.x - d / 2.0, m.y - d / 2.0, d, d), d * 0.3, t.yazi.alfa(0.55)) }
        return;
    }
    let mut l: Vec<Uyg> = kabuk::sabitler().into_iter().filter(|u| u.klasor() || u.simge.is_some() || u.yol.starts_with("wbd:")).collect();
    if l.is_empty() { l = ["wbd:dosya", "wbd:hesap", "wbd:ekran", "wbd:ayar"].map(|y| Uyg::yeni("", y)).to_vec() }
    let (s, adim) = (34.0 * o, 48.0 * o);
    let son = if a.gosterge < 3 { 2 } else { 1 };
    let sigar = ((uz - r) / adim) as usize;
    l.truncate(sigar.saturating_sub(1 + son));
    let hucre = |i: f32| { let u = r * 0.4 + adim * (i + 0.5); let m = if dikey { n(b.mx(), b.y + u) } else { n(b.x + u, b.my()) }; c.px_kutu(kutu(m.x - s / 2.0, m.y - s / 2.0, s, s)) };
    let sondan = |i: f32| { let u = uz - r * 0.4 - adim * (i + 0.5); let m = if dikey { n(b.mx(), b.y + u) } else { n(b.x + u, b.my()) }; kutu(m.x - s / 2.0, m.y - s / 2.0, s, s) };
    crate::bar::gorunum::ufuk_isareti(c, hucre(0.0), 0.0, t.yazi);
    for (i, u) in l.iter().enumerate() { oge_ciz(c, hucre(i as f32 + 1.0), u, 1.0) }
    c.simge(sondan(0.0).ic(s * 0.2), simge::WIFI, t.yazi);
    if a.gosterge < 3 { let k = sondan(1.0); let (r, kl) = (s * 0.36, (2.6 * o).max(1.2)); c.halka(k.orta(), r, t.yazi.alfa(0.25), kl); c.yay(k.orta(), r, 0.0, 223.0, Renk::h([0x5EE07A, 0x6FB6FF, 0xFFB454][a.gosterge as usize]), kl) }
    if a.bar_saat == 1 && !dikey && (l.len() + 4 + son) as f32 * adim < uz { let k = sondan(if a.gosterge < 3 { 2.6 } else { 1.6 }); c.yazi(kutu(k.x - s, k.y, k.w + 2.0 * s, k.h), &gok::saat_yaz(gok::unix()), yz((15.0 * o).max(9.0)).baslik().orta().renk(t.yazi)); }
}

/// Saat örneği: `k`nin ortasına sığar. `buyuk`: rakam yüksekliği (yazı boyu).
pub fn saat_ciz(c: &mut Ciz, k: Kutu, stil: u8, buyuk: f32) {
    let g = gok::simdi();
    let (.., sa, dk, sn) = gok::yerel(gok::unix());
    let (yazi, vurgu, m) = (Renk::BEYAZ.alfa(0.95), t().vurgu, k.orta());
    let rakam = |f: f32, kalin: u16| yz(f).baslik().kalin(kalin).orta().esit().renk(yazi);
    let ikili = |v: u16| format!("{v:02}");
    match stil {
        0 | 1 | 3 => {
            let y = rakam(buyuk, if stil == 1 { 700 } else { 300 });
            let s = format!("{sa:02}:{dk:02}");
            let (w, _) = olc(&s, y);
            let ys = yz(buyuk * 0.42).baslik().kalin(300).esit().renk(yazi.alfa(0.8));
            let ek = if stil == 3 { olc("00", ys).0 + buyuk * 0.12 } else { 0.0 };
            let (x0, taban) = (m.x - (w + ek) / 2.0, c.px(m.y + buyuk * 0.36));
            gunes(c, &g, x0, w + ek, taban, buyuk);
            c.yazi(kutu(x0 - 4.0, taban - buyuk, w + 8.0, buyuk * 1.26), &s, Yz { dikey: Hiza::Son, ..y });
            if stil == 3 { c.yazi(kutu(x0 + w + buyuk * 0.12, taban - buyuk, ek + 4.0, buyuk + buyuk * 0.42 * 0.26), &ikili(sn), Yz { dikey: Hiza::Son, ..ys }); }
            let yol = Yol::kur(|p| { p.git(x0 - buyuk * 0.3, taban); p.cizgi(x0 + w + ek + buyuk * 0.3, taban) });
            isikli_cizgi(c, &yol, n(x0 + (w + ek) * g.yol, taban), &g);
        }
        4 | 6 => {
            let r = (buyuk * 1.02).min(k.h / 2.0 - 4.0);
            let kol = |c: &Ciz, d: f32, a: f32, b: f32, renk: Renk, kal: f32| { let (s, co) = d.to_radians().sin_cos(); c.cizgi(n(m.x + s * r * a, m.y - co * r * a), n(m.x + s * r * b, m.y - co * r * b), renk, kal) };
            let kal = (r * 0.045).max(1.0);
            if stil == 4 {
                c.daire(m, r, Renk::SIYAH.alfa(0.22));
                for i in 0..12 { let ana = i % 3 == 0; kol(c, i as f32 * 30.0, if ana { 0.80 } else { 0.88 }, 0.94, yazi.alfa(if ana { 0.9 } else { 0.4 }), kal) }
                kol(c, (sa % 12) as f32 * 30.0 + dk as f32 * 0.5, 0.0, 0.50, yazi, kal * 1.9);
                kol(c, dk as f32 * 6.0 + sn as f32 * 0.1, 0.0, 0.76, yazi, kal * 1.4);
                kol(c, sn as f32 * 6.0, -0.14, 0.84, vurgu, kal * 0.8);
                c.daire(m, kal * 1.5, vurgu);
            } else {
                c.halka(m, r - kal, yazi.alfa(0.22), kal * 1.3);
                c.yay(m, r - kal, 0.0, sn as f32 * 6.0, vurgu, kal * 1.5);
                c.yazi(kutu(m.x - r, m.y - r, 2.0 * r, 2.0 * r), &format!("{sa:02}:{dk:02}"), rakam(r * 0.56, 400));
            }
        }
        5 => {
            let f = (buyuk * 0.92).min(k.h * 0.46);
            for (i, v) in [sa, dk].into_iter().enumerate() { c.yazi(kutu(m.x - f, m.y - f * 0.90 + i as f32 * f * 0.86 - f * 0.12, 2.0 * f, f * 1.1), &ikili(v), rakam(f, if i == 0 { 600 } else { 300 })); }
            let x = m.x + f * 0.78;
            c.yazi(kutu(x, m.y + f * 0.32, f, f * 0.4), &ikili(sn), yz(f * 0.32).baslik().esit().renk(vurgu));
        }
        _ => { c.simge_kalin(k.ortala(26.0, 26.0), simge::GOZ_KAPALI, yazi.alfa(0.7), 1.7) }
    }
}
/// Güneş (gece ay) rakamların arkasından geçer, ufukta kesilir.
fn gunes(c: &mut Ciz, g: &Gok, x0: f32, w: f32, taban: f32, f: f32) {
    let r = f * 0.14;
    let m = n(x0 + r + (w - 2.0 * r) * g.yol, taban - g.tirmanis * 0.78 * f);
    let a = kutu(x0 - f, taban - 2.4 * f, w + 2.0 * f, 2.4 * f);
    c.icinde(a, |c| { c.isik(a, 0.0, m, r * 4.5, r * 4.5, &[(0.0, g.isik.alfa(0.40)), (0.35, g.isik.alfa(0.12)), (1.0, g.isik.alfa(0.0))]); c.daire(m, r, g.isik.alfa(0.9)) });
}

/// Bütün ayarların sonucu: masanın küçüğü.
pub fn masa_ciz(c: &mut Ciz, k: Kutu, a: &Ayarlar, sehir: &str) {
    let o = k.h / 430.0;
    duvar_ciz(c, k, 14.0, a);
    c.dolgu(k, 14.0, Renk::SIYAH.alfa(0.12)); // beyaz yazı parlak duvar kâğıdında da okunsun
    let sag = if a.konum == 3 { 80.0 * o } else { 0.0 };
    let f = [66.0, 92.0, 122.0][a.saat_boyut.min(2) as usize] * o;
    let orta = kutu(k.x, k.y + if a.konum == 1 { 74.0 * o } else { 10.0 * o }, k.w, k.h - 84.0 * o);
    if a.saat_stil != 2 { saat_ciz(c, orta, a.saat_stil, f) }
    if a.hava {
        let (w, h) = (150.0 * o * 1.25, if a.hava_dar { 62.0 * o } else { 168.0 * o });
        let b = c.px_kutu(kutu(k.sag_x() - w - 26.0 * o - sag, k.y + if a.konum == 1 { 82.0 * o } else { 26.0 * o }, w, h));
        let (t, g) = (t(), gok::simdi());
        c.dolgu(b, 16.0 * o, t.panel);
        let ufuk = if a.hava_dar { b.y } else { c.px(b.y + h * 0.46) };
        if !a.hava_dar { c.katman(b, 16.0 * o, 1.0, |c| c.gecis_dikey(kutu(b.x, b.y, b.w, ufuk - b.y), 0.0, &[(0.0, g.ust), (0.6, g.orta), (1.0, g.ufuk)])); }
        let mut y = kutu(b.x, ufuk, b.w, b.alt_y() - ufuk).ic2(12.0 * o, 6.0 * o);
        let b = 24.0 * o;
        let s = if a.hava_dar { let s = y.sol(b); y.sol(8.0 * o); s } else { y.ust(y.h * 0.58) };
        c.simge(kutu(s.x, s.my() - b / 2.0, b, b), if g.gunduz { simge::PARCALI } else { simge::GECE_BULUT }, t.yazi);
        c.yazi(y, sehir, yz((13.0 * o).max(8.0)).renk(t.soluk));
    }
    bar_ciz(c, k, a, o, if a.konum >= 2 { 0.86 } else { 0.5 });
}
