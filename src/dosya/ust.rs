//! Pencerenin çatısı: ufuk çizgisi (sekmeler üstünde, etkin sekmede çizgi kabarır), gezinme satırı, durum satırı.
use super::{bicim, gezgin::*, komut::*, sekme::Yer, tara::Sutun, yol};
use crate::{bar::gorunum::{isik_huzmesi, isikli_cizgi}, cekirdek::*, gok};

/// Ufuk çizgisinin yüksekliği; üstü gök (sekmeler), altı yer (içerik).
pub const CIZGI: f32 = 42.0;
pub const GEZINTI: f32 = 56.0;
pub const DURUM: f32 = 36.0;
const TEPE: f32 = 7.0;
const SEKME: (f32, f32) = (76.0, 210.0);
const BASLIK_DUGME: f32 = 46.0;

/// Çizginin üstündeki gök: gövdeden koyu, o anki gökten renk almış. Yazı okunaklı kalacak kadar.
fn gok_rengi(panel: Renk, g: &gok::Gok) -> (Renk, Renk) { (panel.karis(Renk::SIYAH, 0.34).karis(g.ust, 0.22), panel.karis(Renk::SIYAH, 0.22).karis(g.ufuk, 0.13)) }
/// Yatay çizgi; [x0, x1] arasında `tepe`ye kabarır. `kapali`: kabarmanın gövdesi.
fn kabarma(w: f32, x0: f32, x1: f32, tepe: f32, kapali: bool) -> Yol {
    let (l, h) = (CIZGI, CIZGI - tepe);
    let (r, e) = (10.0f32.min(h / 2.0), 9.0f32.min(h / 2.0));
    Yol::kur(|y| {
        if kapali { y.git(x0 - e, l) } else { y.git(-4.0, l); y.cizgi(x0 - e, l) }
        y.yay(e, e, 0.0, false, false, x0, l - e); y.cizgi(x0, tepe + r); y.yay(r, r, 0.0, false, true, x0 + r, tepe);
        y.cizgi(x1 - r, tepe); y.yay(r, r, 0.0, false, true, x1, tepe + r); y.cizgi(x1, l - e); y.yay(e, e, 0.0, false, false, x1 + e, l);
        if kapali { y.kapat() } else { y.cizgi(w + 4.0, l) }
    })
}
/// Çizgiden aşağı sarkan yaprak (iletişim kutusu): bar panelinin baş aşağısı.
pub fn yaprak(c: &mut Ciz, k: Kutu) {
    if k.h < 4.0 { return }
    let (t, g) = (t(), gok::simdi());
    let (r, e) = (20.0f32.min(k.h / 2.0), 12.0f32.min(k.h / 2.0));
    let bicim = |kapali: bool| Yol::kur(|y| {
        y.git(k.x - e, k.y); y.yay(e, e, 0.0, false, true, k.x, k.y + e); y.cizgi(k.x, k.alt_y() - r); y.yay(r, r, 0.0, false, false, k.x + r, k.alt_y());
        y.cizgi(k.sag_x() - r, k.alt_y()); y.yay(r, r, 0.0, false, false, k.sag_x(), k.alt_y() - r); y.cizgi(k.sag_x(), k.y + e); y.yay(e, e, 0.0, false, true, k.sag_x() + e, k.y);
        if kapali { y.kapat() }
    });
    c.icinde(kutu(0.0, CIZGI, c.alan.w, c.alan.h - CIZGI), |c| c.golge(k, r, 16.0, Renk::SIYAH.alfa(0.40)));
    c.yol_doldur(&bicim(true), t.panel);
    let m = n(20.0 + (c.alan.w - 40.0) * g.yol, k.y);
    c.yol_isik(&bicim(true), m, 260.0, 120.0, &[(0.0, g.isik.alfa(0.10)), (0.4, g.isik.alfa(0.035)), (1.0, g.isik.alfa(0.0))]);
    isikli_cizgi(c, &bicim(false), m, &g);
}
pub fn yer_simgesi(y: &str) -> Simge { if y == yol::PC { simge::EKRAN } else if y == yol::AG { simge::AG } else if yol::ftp(y) || yol::sunucu(y) { simge::SUNUCU } else if yol::kok(y) { simge::DISK } else { simge::KLASOR } }

impl Gezgin {
    pub fn baslik_ciz(&mut self, c: &mut Ciz) {
        let (t, g, w) = (t(), gok::simdi(), c.alan.w);
        let p = c.p.clone();
        // gök
        let (ust, alt) = gok_rengi(t.panel, &g);
        c.gecis_dikey(kutu(0.0, 0.0, w, CIZGI), 0.0, &[(0.0, ust), (1.0, alt)]);
        c.tasima_alani(kutu(0.0, 0.0, w, CIZGI));
        let mut a = kutu(11.0, 0.0, w - 11.0 - 3.0 * BASLIK_DUGME, CIZGI);
        let yk = a.sol(34.0).ortala(34.0, 30.0);
        if c.simge_dugme_ayrinti(kimlik("yan-panel"), yk, simge::PANEL_SOL, "Yan paneli göster / gizle", false, true).tik { self.yan_degis(&p) }
        a.sol(10.0);
        a.sag(40.0 + 34.0); // yeni sekme düğmesi ve pencereyi tutacak boşluk
        let n_ = self.sekmeler.len();
        let en = |y: &Yer| (olc(yol::ad(y.hedef()), yz(13.0)).0 + 74.0).clamp(118.0, SEKME.1);
        let dogal: f32 = self.sekmeler.iter().map(en).sum();
        let mut enler: Vec<f32> = self.sekmeler.iter().map(en).collect();
        // sığmıyorsa etkin sekme kendi eninde kalır, ötekiler daralır
        if dogal > a.w { let e = enler[self.aktif]; let w = ((a.w - e) / (n_ as f32 - 1.0).max(1.0)).max(SEKME.0); for (i, x) in enler.iter_mut().enumerate() { if i != self.aktif { *x = w } } }
        let bas = |i: usize| enler[..i].iter().sum::<f32>();
        let kay = (bas(self.aktif) + enler[self.aktif] - a.w).max(0.0);
        let yer = |i: usize| kutu(a.x + bas(i) - kay, TEPE, enler[i], CIZGI - TEPE);
        // etkin sekmenin yeri: çizgi oraya kayar
        if !c.gi.surukleniyor() { self.sekme_surukle = None } // sürüklenen sekme kapandıysa ya da fare elden alındıysa bırakma haberi gelmez
        let suruklenen = self.sekme_surukle;
        let hedef = yer(self.aktif);
        let dx = suruklenen.filter(|s| s.0 == self.aktif).map(|s| s.1);
        let x0 = match dx { Some(d) => { let x = (hedef.x + d).clamp(a.x, (a.x + bas(n_) - hedef.w).max(a.x)); c.gi.yay_kur(kimlik("sekme-x"), x); x } None => c.yaylan(kimlik("sekme-x"), hedef.x, 620.0) };
        let x1 = x0 + c.yaylan(kimlik("sekme-w"), hedef.w, 620.0);
        let (x0, x1) = (c.px(x0), c.px(x1));
        let kirp = kutu(a.x - 10.0, 0.0, a.w + 20.0, CIZGI + 1.0);
        c.icinde(kirp, |c| {
            c.yol_doldur(&kabarma(w, x0, x1, TEPE, true), t.panel);
            for i in 0..n_ {
                let k = if i == self.aktif { Kutu { x: x0, w: x1 - x0, ..yer(i) } } else { yer(i) };
                if k.sag_x() < a.x || k.x > a.x + a.w { continue }
                let (ad, simge_, no) = { let y = &self.sekmeler[i]; (yol::ad(y.hedef()).to_string(), yer_simgesi(y.hedef()), y.no) };
                let e = c.bolge_ayrinti(kimlik(("sekme", no)), k, Imlec::Ok, true, &format!("Sekme: {ad}"), Rol::Sekme);
                self.hedefler.push((k, Hedef::Sekme(i), e.kimlik));
                let acik = i == self.aktif;
                let ustu = c.gec(kimlik(("sekme-g", no)), !acik && (e.uzerinde || self.ustunde.is_some_and(|u| u.0 == e.kimlik)));
                c.dolgu(Kutu { h: k.h - 5.0, ..k }.ic2(2.0, 0.0), 8.0, t.uzeri.alfa(ustu));
                if !acik && i + 1 != self.aktif && i + 1 < n_ && ustu == 0.0 { c.ayrac_d(k.sag_x(), k.y + 9.0, 13.0, t.cizgi) }
                let mut s = Kutu { h: k.h - 3.0, ..k }.ic2(12.0, 0.0);
                let r = if acik { t.yazi } else { t.soluk };
                if k.w > 108.0 { c.simge(s.sol(15.0).ortala(15.0, 15.0), simge_, r); s.sol(8.0); }
                if k.w > 108.0 || acik {
                    let kapat_yeri = s.sag(20.0).kay(5.0, 0.0);
                    let kk = kapat_yeri.ortala(20.0, 20.0);
                    let e2 = c.bolge_ayrinti(kimlik(("sekme-kapat", no)), kk, Imlec::El, false, &format!("Kapat: {ad}"), Rol::Dugme);
                    if e2.uzerinde { c.dolgu(kk, 6.0, t.secili) }
                    if acik || e.uzerinde || e2.uzerinde { c.simge_kalin(kk.ortala(11.0, 11.0), simge::KAPAT, r.alfa(if e2.uzerinde { 1.0 } else { 0.7 }), 1.3) }
                    c.ipucu(&e2, "Sekmeyi kapat (Ctrl+W, orta tık)");
                    if e2.tik { let (posta, no) = (p.posta::<Gezgin>(), no); posta.gonder(move |g, p| if let Some(i) = g.sekmeler.iter().position(|y| y.no == no) { g.sekme_kapat(i, p) }) }
                }
                c.yazi(s, &ad, yz(13.0).kalin(if acik { 500 } else { 400 }).renk(r));
                bilesen::halka(c, &Etki { kutu: k.ic(4.0), ..e }, 6.0);
                if e.basti || e.tik && !acik { p.posta::<Gezgin>().gonder(move |g, p| if let Some(i) = g.sekmeler.iter().position(|y| y.no == no) { g.sekme_sec(i, p) }) }
                if e.orta { p.posta::<Gezgin>().gonder(move |g, p| if let Some(i) = g.sekmeler.iter().position(|y| y.no == no) { g.sekme_kapat(i, p) }) }
                if e.sag { self.sekme_menusu(i).ac_farede(&p) }
                if let Some((d, _)) = e.surukle.filter(|_| n_ > 1 && acik) {
                    // komşusunun yarısını geçince yer değiştirir; tutulan nokta fareyle kalır
                    let taban = c.gi.hafiza::<f32>(kimlik("sekme-taban")); if self.sekme_surukle.is_none() { *taban = 0.0 }
                    let mut kayma = d - *taban;
                    let j = if kayma > 0.0 && i + 1 < n_ && kayma > enler[i + 1] / 2.0 { Some((i + 1, enler[i + 1])) } else if kayma < 0.0 && i > 0 && -kayma > enler[i - 1] / 2.0 { Some((i - 1, -enler[i - 1])) } else { None };
                    if let Some((j, en)) = j { *taban += en; kayma -= en; self.sekme_tasi(i, j); self.sekme_surukle = Some((j, kayma)); c.surdur(); break }
                    self.sekme_surukle = Some((i, kayma));
                }
                if e.birakti { self.sekme_surukle = None; self.kaydet(&p) }
            }
        });
        let son = (a.x + bas(n_) - kay).min(a.x + a.w);
        if c.simge_dugme(kutu(son + 6.0, TEPE + 1.0, 30.0, 28.0), simge::EKLE, "Yeni sekme (Ctrl+T)").tik { let y = self.yer().hedef().to_string(); p.posta::<Gezgin>().gonder(move |g, p| g.sekme_ac(y, p)) }
        if !self.sorular.is_empty() { c.gi.perde() } // yalnız soru ve pencere düğmeleri etkileşir
        for (i, (s, ad)) in [(simge::PENCERE_KUCULT, "Simge durumuna küçült"), (if p.kaplandi() { simge::PENCERE_ONCEKI } else { simge::PENCERE_KAPLA }, if p.kaplandi() { "Önceki boyut" } else { "Ekranı kapla" }), (simge::KAPAT, "Kapat")].into_iter().enumerate() {
            let k = kutu(w - (3 - i) as f32 * BASLIK_DUGME, 0.0, BASLIK_DUGME, 34.0);
            let e = c.bolge_ayrinti(kimlik(("baslik-d", i)), k, Imlec::Ok, false, ad, Rol::Dugme);
            let g = c.gec(kimlik(("baslik-dg", i)), e.uzerinde);
            c.dolgu(k, 0.0, if i == 2 { Renk::h(0xC42B1C).alfa(g) } else { t.uzeri.alfa(g) });
            c.simge_kalin(k.ortala(14.0, 14.0), s, t.yazi.alfa(if e.basili { 0.6 } else { 0.9 }), 1.2);
            if i == 1 { c.buyut_dugmesi(k) }
            if e.tik { match i { 0 => p.kucult(), 1 => { let p = p.clone(); birazdan(move || p.kapla_degis()) } _ => { p.posta::<Gezgin>().gonder(|g, p| g.kapanis(p)) } } }
        }
        // ufuk çizgisi ve üstündeki ışık
        let gx = 20.0 + (w - 40.0) * g.yol;
        let ustte = gx > x0 + 10.0 && gx < x1 - 10.0;
        let m = n(gx, if ustte { TEPE } else { CIZGI });
        c.isik(kutu(0.0, 0.0, w, CIZGI), 0.0, m, 240.0, 46.0, &[(0.0, g.isik.alfa(0.20)), (0.5, g.isik.alfa(0.06)), (1.0, g.isik.alfa(0.0))]);
        c.isik(kutu(0.0, CIZGI, w, 100.0), 0.0, n(gx, CIZGI), 280.0, 90.0, &[(0.0, g.isik.alfa(0.10)), (0.4, g.isik.alfa(0.035)), (1.0, g.isik.alfa(0.0))]);
        let cizgi = kabarma(w, x0, x1, TEPE, false);
        isikli_cizgi(c, &cizgi, m, &g);
        // süren işin ilerlemesi çizgiyi soldan doldurur
        let oran = self.isler.iter().filter(|x| x.durum.oran >= 0.0).map(|x| x.durum.oran).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.min(b))));
        let g2 = c.gec(kimlik("islem-g"), oran.is_some());
        if g2 > 0.0 {
            let o = c.yaylan(kimlik("islem"), oran.unwrap_or(1.0), 200.0).clamp(0.0, 0.998);
            let o = (o * 400.0).round() / 400.0;
            c.yol_gecis_ciz(&cizgi, 2.5, n(0.0, 0.0), n(w, 0.0), &[(0.0, t.vurgu.alfa(0.7)), (o, t.vurgu), ((o + 0.002).min(1.0), t.vurgu.alfa(0.0)), (1.0, t.vurgu.alfa(0.0))]);
        } else {
            let (yr, sol, sag) = if ustte { (26.0 + 70.0 * g.tirmanis, x0 + 10.0, x1 - 10.0) } else if gx < x0 { (26.0 + 70.0 * g.tirmanis, 0.0, x0 - 9.0) } else { (26.0 + 70.0 * g.tirmanis, x1 + 9.0, w) };
            let (b, s) = ((gx - yr).max(sol), (gx + yr).min(sag));
            if s > b { isik_huzmesi(c, n(b, m.y), n(s, m.y), m, yr, &g) }
        }
    }

    /// Gezinme düğmeleri, yol, komutlar, süzme kutusu.
    pub fn gezinti_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let p = c.p.clone();
        let mut a = k.ic2(0.0, 10.0);
        a.w -= 14.0;
        let y = self.yer();
        let (geri, ileri, ust) = (!y.geri.is_empty(), !y.ileri.is_empty(), y.yol != yol::PC || y.arama.is_some());
        let lid = liste_id(self.sagda);
        let d = |c: &mut Ciz, a: &mut Kutu, s, ad: &str, etkin| { let e = c.simge_dugme_ayrinti(kimlik(("sd", ad)), a.sol(34.0).ortala(34.0, 34.0), s, ad, false, etkin); if e.tik && !e.halka { c.gi.odakla(lid) } e.tik };
        if d(c, &mut a, simge::OK_SOL, "Geri (Alt+Sol)", geri) { self.geri(&p) }
        if d(c, &mut a, simge::OK_SAG, "İleri (Alt+Sağ)", ileri) { self.ileri(&p) }
        if d(c, &mut a, simge::OK_UST, "Üst klasör (Geri tuşu)", ust) { self.yukari(&p) }
        if d(c, &mut a, simge::YENILE, "Yenile (F5)", true) { self.yenile(&p) }
        a.sol(10.0);
        // süzme / arama
        let genis = a.w > 660.0;
        self.ara_ciz(c, a.sag(if a.w > 820.0 { 248.0 } else { 200.0 }));
        a.sag(10.0);
        // komutlar
        let y = self.yer();
        let (liste, sec) = (yol::liste(&y.yol), y.secim.adet());
        let islem = sec > 0 && !liste && y.hazir;
        let sanal_tek = y.tek().is_some_and(|s| yol::sanal(&s.tam(&y.yol)));
        let ozellik = if sec > 0 { !sanal_tek && !yol::ftp(&y.yol) } else { !yol::sanal(&y.yol) && y.yol != yol::PC };
        let yazilir = y.yazilir();
        if genis {
            let mut b = a.sag(6.0 * 34.0);
            for (s, ad, etkin, i) in [(simge::KES, "Kes (Ctrl+X)", islem, 0), (simge::KOPYALA, "Kopyala (Ctrl+C)", islem, 1), (simge::YAPISTIR, "Yapıştır (Ctrl+V)", yazilir, 2), (simge::ADLANDIR, "Yeniden adlandır (F2)", islem, 3), (simge::COP, "Sil: geri dönüşüm kutusuna (Del)", islem, 4), (simge::BILGI, "Özellikler (Alt+Enter)", ozellik, 5)] {
                if d(c, &mut b, s, ad, etkin) { match i { 0 | 1 => self.kopyala(i == 0, &p), 2 => self.yapistir(&p), 3 => self.adlandir(&p), 4 => self.sil(false, &p), _ => self.ozellikler(&p) } }
            }
        } else if c.simge_dugme(a.sag(34.0).ortala(34.0, 34.0), simge::DAHA, "Komutlar").tik { self.menu().ac_altinda(&p, kutu(a.sag_x(), k.y + 10.0, 34.0, 36.0)) }
        let yk = a.sag(92.0).ortala(88.0, 34.0);
        let e = c.bolge_ayrinti(kimlik("yeni"), yk, if yazilir { Imlec::El } else { Imlec::Ok }, yazilir, "Yeni", Rol::Dugme);
        let g = c.gec(kimlik("yeni-g"), e.uzerinde && yazilir);
        c.dolgu(yk, 9.0, t.uzeri.alfa(g));
        let r = t.yazi.alfa(if yazilir { 0.92 } else { 0.3 });
        let mut i = yk.ic2(10.0, 0.0);
        c.simge(i.sol(18.0).ortala(18.0, 18.0), simge::EKLE, r); i.sol(6.0);
        c.simge(i.sag(11.0).ortala(11.0, 11.0), simge::ALT, r.alfa(0.7));
        c.yazi(i, "Yeni", yz(13.0).renk(r));
        c.ipucu(&e, "Yeni klasör ya da dosya");
        bilesen::halka(c, &e, 9.0);
        if e.tik && yazilir { self.yeni_menusu().ac_altinda(&p, yk) }
        a.sag(8.0);
        self.yol_ciz(c, a);
    }
    fn yol_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let p = c.p.clone();
        if self.adres.is_some() {
            let id = kutu_id(ADRES);
            if !c.gi.odakta(id) && c.gi.odak() != 0 { self.adres = None } else if let Some(ad) = &mut self.adres {
                let b = k.ortala(k.w, 36.0);
                c.dolgu(b, 8.0, Renk::SIYAH.alfa(0.20));
                c.dolgu(kutu(b.x + 8.0, b.alt_y() - 1.5, b.w - 16.0, 1.5), 0.75, t.vurgu);
                let e = c.metin_kutusu(id, b.ic2(12.0, 0.0), &mut ad.metin, r"Yol, \\bilgisayar ya da ftp://sunucu", yz(14.0).renk(t.yazi));
                if e.degisti { self.oneri_iste(&p) }
                return;
            }
        }
        let e = c.bolge_ayrinti(kimlik("yol-bos"), k, Imlec::Yazi, false, "Adres", Rol::Metin);
        if e.tik { self.adres_ac(&p) }
        c.ipucu(&e, r"Yolu yazmak için tıkla (Ctrl+L). Ağ: \\bilgisayar\paylaşım  ·  FTP: ftp://sunucu");
        let y = self.yer().hedef().to_string();
        let z = yol::zincir(&y);
        let (son, ata) = z.split_last().unwrap();
        let sy = yz(20.0).baslik().kalin(500).renk(t.yazi);
        let son_w = olc(yol::ad(son), sy).0.min(k.w);
        let w = |y: &str| olc(yol::ad(y), yz(13.0)).0 + 12.0 + 14.0;
        let mut bas = ata.len();
        let mut top = son_w + 6.0;
        while bas > 0 && top + w(&ata[bas - 1]) + if bas > 1 { 40.0 } else { 0.0 } <= k.w { bas -= 1; top += w(&ata[bas]) }
        let mut a = k;
        let ok = |c: &mut Ciz, a: &mut Kutu| c.simge_kalin(a.sol(14.0).ortala(11.0, 11.0).kay(0.0, 1.5), simge::SAG, t.soluk.alfa(0.55), 1.2);
        if bas > 0 && k.w > 120.0 {
            let b = a.sol(26.0).ortala(26.0, 26.0);
            if c.simge_dugme(b, simge::DAHA, "Üstteki klasörler").tik { ata[..bas].iter().rev().fold(Menu::<Gezgin>::yeni(), |m, y| { let y = y.clone(); m.oge(yol::ad(&y).to_string().as_str(), yer_simgesi(&y), "", move |g: &mut Gezgin, p| g.git(y, p)) }).ac_altinda(&p, b) }
            ok(c, &mut a);
        }
        for y in &ata[bas..] {
            let b = a.sol(w(y) - 14.0).ortala(w(y) - 14.0, 26.0);
            let e = c.bolge_ayrinti(kimlik(("yol", y)), b, Imlec::El, true, yol::ad(y), Rol::Dugme);
            self.hedefler.push((b, Hedef::Klasor(y.clone()), e.kimlik));
            let g = c.gec(kimlik(("yol-g", y)), e.uzerinde || self.ustunde.is_some_and(|u| u.0 == e.kimlik));
            c.dolgu(b, 7.0, t.uzeri.alfa(g));
            // küçük yazı, büyük başlığın taban çizgisine otursun
            c.yazi(b.kay(0.0, 1.5), yol::ad(y), yz(13.0).orta().renk(t.soluk.karis(t.yazi, g)));
            bilesen::halka(c, &e, 7.0);
            if e.tik { self.git(y.clone(), &p) }
            ok(c, &mut a);
        }
        a.sol(4.0);
        c.yazi(a, yol::ad(son), sy);
    }
    /// Adres önerileri (en üstte çizilir).
    pub fn oneri_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let Some(ad) = &self.adres else { return };
        if ad.oneriler.is_empty() { return }
        let b = kutu(k.x, k.y, k.w.max(260.0), ad.oneriler.len() as f32 * 32.0 + 12.0);
        c.golge(b, 12.0, 12.0, Renk::SIYAH.alfa(0.5));
        c.dolgu(b, 12.0, t.panel);
        c.cerceve(b, 12.0, t.cizgi.alfa(1.5), c.ince());
        let mut secilen = None;
        for (i, y) in ad.oneriler.iter().enumerate() {
            let mut s = kutu(b.x + 6.0, b.y + 6.0 + i as f32 * 32.0, b.w - 12.0, 32.0);
            let e = c.bolge_ayrinti(kimlik(("oneri", i)), s, Imlec::El, false, yol::ad(y), Rol::Liste);
            if e.uzerinde || ad.secili == Some(i) { c.dolgu(s, 7.0, if ad.secili == Some(i) { t.secili } else { t.uzeri }) }
            c.simge(s.sol(34.0).ortala(16.0, 16.0), simge::KLASOR, t.soluk);
            c.yazi(s, yol::ad(y), yz(13.0).renk(t.yazi));
            if e.tik { secilen = Some(y.clone()) }
        }
        if let Some(y) = secilen { let p = c.p.clone(); self.git(y, &p) }
    }
    fn ara_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let p = c.p.clone();
        let k = k.ortala(k.w, 34.0);
        let id = kutu_id(ARA);
        let dolu = !self.yer().suz.is_empty();
        let odakta = c.gi.odakta(id);
        c.dolgu(k, 8.0, Renk::SIYAH.alfa(0.18));
        let g = c.gec(kimlik("ara-g"), odakta || dolu);
        c.dolgu(kutu(k.x + 8.0, k.alt_y() - 1.5, k.w - 16.0, 1.5), 0.75, t.vurgu.alfa(g));
        let mut a = k;
        c.simge(a.sol(36.0).ortala(15.0, 15.0), simge::ARA, t.soluk);
        let ik = a.sag(34.0).ortala(28.0, 26.0);
        if c.simge_dugme_ayrinti(kimlik("icerik"), ik, simge::METIN, "Dosya içeriğinde ara: açıkken Enter, alt klasörlerdeki dosyaların içinde arar", self.icerik, true).tik { self.icerik = !self.icerik; c.gi.metin_sec(id) }
        if dolu { let x = a.sag(26.0).ortala(24.0, 24.0); if c.simge_dugme(x, simge::KAPAT, "Süzmeyi temizle").tik { self.aramadan_cik(&p); let s = self.sagda; c.gi.odakla(liste_id(s)) } }
        let ic = self.icerik;
        let y = self.yer_mut();
        let m = c.metin_kutusu(id, a, &mut y.suz, if ic { "İçerikte ara (Enter)" } else { "Bu klasörde süz" }, yz(13.0).renk(t.yazi));
        let e = Etki { kimlik: id, kutu: k, uzerinde: c.fare().is_some_and(|f| a.icinde(f.x, f.y)) && !odakta, ..Default::default() };
        c.ipucu(&e, "Yazdıkça bu klasörü süzer; Enter alt klasörlerde arar (* ve ? kullanılabilir). Ctrl+F");
        if m.degisti { self.suzuldu(&p) }
    }

    /// Durum satırı: bildirim ya da klasör özeti; sağda görünüm düğmeleri.
    pub fn durum_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let p = c.p.clone();
        let mut a = k;
        a.w -= 10.0;
        let lid = liste_id(self.sagda);
        // sekme tuşu soldan sağa gezsin diye soldan çizilir; fareyle tıklanınca klavye listede kalır
        let mut g = a.sag(5.0 * 34.0);
        let mut d = |c: &mut Ciz, s, ad: &str, secili| { let k = g.sol(34.0).ortala(32.0, 28.0); let e = c.simge_dugme_ayrinti(kimlik(("sd", ad)), k, s, ad, secili, true); if e.tik && !e.halka { c.gi.odakla(lid) } (e.tik, k) };
        if d(c, if self.gizli { simge::GOZ } else { simge::GOZ_KAPALI }, "Gizli dosyaları göster (Ctrl+H)", self.gizli).0 { self.gizli_degis(&p) }
        let (s, sk) = d(c, simge::SIRALA, "Sırala", false);
        if s { self.sirala_menusu().ac_altinda(&p, sk) }
        if d(c, simge::IZGARA, "Karo görünümü: küçük resimler (Ctrl+Shift+2)", self.karo).0 { self.karo_degis(&p) }
        if d(c, simge::IKI_BOLME, "Çift bölme (F6)", self.cift).0 { self.cift_degis(&p) }
        if d(c, simge::PANEL_SAG, "Önizleme bölmesi (Alt+P)", self.oniz_acik).0 { self.oniz_degis(&p) }
        a.sag(12.0); a.sol(2.0);
        let yazi = yz(12.0).esit().renk(t.soluk);
        // süren iş
        if let Some(x) = self.isler.last() {
            let mut m = if x.durum.ne.is_empty() { "Hazırlanıyor…".to_string() } else { x.durum.ne.clone() };
            if x.durum.oran >= 0.0 { m += &format!("  %{}", (x.durum.oran * 100.0) as u32) }
            if !x.durum.ayrinti.is_empty() { m += &format!("  ·  {}", x.durum.ayrinti) }
            if self.isler.len() > 1 { m += &format!("  ·  {} iş sürüyor", self.isler.len()) }
            let w = olc(&m, yazi).0.min(a.w - 90.0);
            c.yazi(a.sol(w), &m, yazi.renk(t.yazi));
            a.sol(10.0);
            if baglanti(c, a.sol(56.0), "Durdur") { if let Some(x) = self.isler.last() { x.iptal.et() } }
            return;
        }
        let z = c.zaman;
        if self.bildirim.as_ref().is_some_and(|b| z > b.son) { self.bildirim = None }
        if let Some(b) = &self.bildirim {
            c.sonra(((b.son - z) * 1000.0) as u32 + 20);
            let w = olc(&b.yazi, yazi).0.min(a.w - 70.0);
            let kx = a.sol(w);
            c.bolge_ayrinti(kimlik("bildirim"), kx, Imlec::Ok, false, &b.yazi, Rol::Bilgi);
            c.yazi(kx, &b.yazi, yazi.renk(if b.hata { t.uyari } else { t.yazi }));
            a.sol(10.0);
            if b.geri && baglanti(c, a.sol(56.0), "Geri al") { self.bildirim = None; self.geri_al(false, &p) }
            if a.w > 220.0 { a.sol(14.0); let m = self.durum_yazisi(c); c.yazi(a, &m, yazi.renk(t.soluk.alfa(0.8))); }
            return;
        }
        let m = self.durum_yazisi(c);
        c.yazi(a, &m, yazi);
    }
    fn durum_yazisi(&self, c: &mut Ciz) -> String {
        let y = self.yer();
        if let Some(u) = y.yukleme.as_ref().filter(|u| u.nasil != super::sekme::Nasil::Yenile || !y.hazir) {
            let s = c.zaman - u.bas;
            if s > 0.3 { return if s > 4.0 { format!("{} yanıt vermedi, bekleniyor…", yol::ad(&u.hedef)) } else { c.sonra(4000); format!("Açılıyor: {}…", yol::ad(&u.hedef)) } }
            c.sonra(300);
        }
        if !y.hazir { return String::new() }
        let mut m = match &y.arama {
            Some(a) if !a.bitti && a.icerik => { c.sonra(500); format!("Dosya içeriklerinde aranıyor…  {} dosyaya bakıldı, {} bulundu  ·  Esc: durdur", bicim::sayi(super::isler::ara_taranan() as u64), bicim::sayi(y.gor.len() as u64)) }
            Some(a) if !a.bitti => format!("Alt klasörlerde aranıyor…  {} bulundu  ·  Esc: durdur", bicim::sayi(y.gor.len() as u64)),
            Some(a) => format!("“{}” için {} sonuç{}  ·  Esc: klasöre dön", a.metin, bicim::sayi(y.gor.len() as u64), if a.kesildi { format!(" (ilk {})", bicim::sayi(ARAMA_SINIRI as u64)) } else { String::new() }),
            None => if y.gor.len() < y.hepsi.len() && !y.suz.trim().is_empty() { format!("{} (toplam {})", oge(y.gor.len()), bicim::sayi(y.hepsi.len() as u64)) } else { oge(y.gor.len()) },
        };
        if y.ozet.0 > 0 { m += &format!("  ·  {} seçili", bicim::sayi(y.ozet.0 as u64)); if y.ozet.1 > 0 && y.yol != yol::PC { m += &format!(", {}", bicim::boyut(y.ozet.1)) } }
        if let (Some(b), Some(s)) = (y.bos_alan, yol::surucu(&y.yol)) { m += &format!("  ·  {} {} boş", &s[..2], bicim::boyut(b)) }
        m
    }
}
/// Durum satırındaki yazı düğmesi.
fn baglanti(c: &mut Ciz, k: Kutu, ad: &str) -> bool {
    let t = t();
    let e = c.bolge_ayrinti(kimlik(("bag", ad)), k.ortala(k.w, 28.0), Imlec::El, true, ad, Rol::Dugme);
    let g = c.gec(kimlik(("bag-g", ad)), e.uzerinde);
    c.yazi(k, ad, yz(12.0).kalin(600).orta().renk(t.vurgu.karis(Renk::BEYAZ, 0.3 * g)));
    bilesen::halka(c, &e, 7.0);
    e.tik
}
pub fn sutun_adi(s: Sutun) -> &'static str { match s { Sutun::Ad => "Ad", Sutun::Tarih => "Değiştirilme", Sutun::Tur => "Tür", Sutun::Boyut => "Boyut" } }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn gokte_yazi_okunur() {
        for d in [0xFFFFFF, 0x808080, 0xE8A58C, 0x2E7D32, 0x1565C0, 0xFFEB3B] { let p = gok::govde_rengi(Renk::h(d)); for s in 0..48 {
            let g = gok::Gok::hesapla(41.0, 29.0, 1_797_984_000 + s * 1800);
            let (t, (u, a)) = (g.tema(p), gok_rengi(p, &g));
            for z in [u, a] { let k = t.soluk.ustune(z).karsitlik(z); assert!(k >= 4.5, "{d:06X} {s}: {k}") }
        } }
    }
}
