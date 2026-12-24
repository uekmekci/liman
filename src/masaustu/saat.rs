//! Masaüstü saati "Ufuk": rakamlar ufuk çizgisinin üstünde durur, güneş (gece gerçek evresiyle ay) günlük yolunu arkalarından izler.
//! Bütün biçimler aynı sahneyi paylaşır; değişen yalnız çizginin üstünde duran şeydir: rakam, kadran, halka. Güneşin önüne gelen
//! rakam koyu silüet olur: hem okunur hem ışığın arkada olduğu görülür.
use super::{masa_kaydi, ortulu, veri};
use crate::{ayarlar, cekirdek::*, gok::{self, Gok}};
use windows::{Win32::{Graphics::Direct2D::*, UI::Input::KeyboardAndMouse::*}, core::Interface};
use std::mem::ManuallyDrop;

/// Ölçüler (DIP). `ust` / `alt`: pencerenin çizgiden yukarısı ve aşağısı; `kenar`: çizginin iki ucunda ışığa bırakılan pay; `boy`: çizginin üstünde duranın boyu.
#[derive(Clone, Copy, Debug)]
pub struct Olcu { pub f: f32, pub cizgi: f32, pub kenar: f32, pub ust: f32, pub alt: f32, pub boy: f32, pub yazi: f32, /** güneşin en yüksek yeri */ pub tepe: f32 }
pub fn olcu(stil: u8, boyut: u8) -> Olcu {
    let b = (boyut as usize).min(2);
    let f = [112.0, 160.0, 216.0][b];
    let boy = f * match stil { 4 => 1.5, 5 => 1.31, 6 => 1.62, _ => 0.70 };
    let cizgi = (f * match stil { 1 => 3.08, 3 => 3.42, _ => 2.86f32 }).round();
    // güneş öğlen rakamların tam üstündedir; kadranda ve halkada kenarın üstünden yuvarlanır, ortadaki yazıyı örtmez
    let tepe = boy + f * 0.08;
    Olcu { f, cizgi, tepe, kenar: (f * 0.46).round(), ust: (tepe + f * 0.50).round(), alt: 44.0 + 6.0 * b as f32, boy, yazi: [13.0, 15.0, 18.0][b] }
}
/// Rakamların, soluk parçaların ve saniyenin rengi.
#[derive(Clone, Copy)]
struct Boya { ana: Renk, soluk: Renk, vurgu: Renk }
/// Outfit'in taban çizgisi satır kutusunun tepesinden 1 em aşağıdadır.
fn taban(c: &Ciz, x: f32, w: f32, y: f32, m: &str, s: Yz) { c.yazi(kutu(x, y - s.boyut, w, s.boyut * 1.3), m, s.baslik().ustte()); }

#[derive(Default)]
pub struct Saat {
    /// Koyu yazı mı, gölgenin gücü, koyu yazının tonu.
    koyu: bool, golge: f32, ton: f32,
    /// Güneş bırakıldı, yerine dönüyor; üzerinde imleç var.
    pub donuyor: bool, pub uzerinde: bool,
    gunduz: Option<bool>, dalga: Option<f64>,
}
impl Saat {
    /// Arkadaki duvar kâğıdının parlaklığı ve sapması; eşikler arasında eski renk kalır, renk ileri geri gidip gelmez.
    pub fn zemin(&mut self, l: f32, sapma: f32, renk: Renk) {
        if l > 0.58 { self.koyu = true } else if l < 0.46 { self.koyu = false }
        self.golge = (1.0 - 0.183 / l.max(0.05).powf(2.2) + sapma).clamp(0.12, 0.6);
        let (_, d, h) = renk.oklch(); self.ton = if d < 0.02 { 260.0 } else { h };
    }
    #[cfg(test)] pub fn koyu_mu(&self) -> bool { self.koyu }
    fn olcu() -> Olcu { let a = ayarlar::al(); olcu(a.saat_stil, a.saat_boyut) }
    /// Güneşin ortası (pencere içinde) ve yarıçapı.
    pub fn gunes(&self, g: &Gok) -> ((f32, f32), f32) { let o = Self::olcu(); let r = o.f * 0.13; ((o.kenar + r + (o.cizgi - 2.0 * r) * g.yol, o.ust - g.tirmanis * o.tepe), r) }
    /// Pencere içindeki x'in güneş yolundaki oranı.
    pub fn oran(&self, x: f32) -> f32 { let o = Self::olcu(); let r = o.f * 0.13; (x - o.kenar - r) / (o.cizgi - 2.0 * r) }
}

/// Çizginin üstünde duran şey. `k`: çizginin eni, alt kenarı çizgi.
fn icerik(c: &Ciz, k: Kutu, o: &Olcu, stil: u8, (s, d, sn): (u16, u16, u16), b: Boya) {
    let (f, y, m) = (o.f, k.alt_y() - o.f * 0.012, k.mx());
    let sd = format!("{s:02}:{d:02}");
    match stil {
        3 => {
            let (r, kr) = (yz(f).kalin(300), yz(f * 0.36).kalin(400).esit());
            let (w, kw, ara) = (olc(&sd, r.baslik()).0, olc("00", kr.baslik()).0, f * 0.10);
            let x = m - (w + ara + kw) / 2.0;
            taban(c, x, w + 4.0, y, &sd, r.renk(b.ana));
            taban(c, x + w + ara, kw + 4.0, y, &format!("{sn:02}"), kr.renk(b.vurgu));
        }
        4 => {
            let r = o.boy / 2.0;
            let my = y - r;
            c.halka(n(m, my), r - 1.0, b.soluk, 2.0);
            let nk = |a: f32, u: f32| { let t = a.to_radians(); n(m + u * r * t.sin(), my - u * r * t.cos()) };
            for i in 0..12 { let a = i as f32 * 30.0; if i % 3 == 0 { c.cizgi(nk(a, 0.80), nk(a, 0.90), b.ana, r * 0.032) } else { c.cizgi(nk(a, 0.86), nk(a, 0.90), b.soluk, r * 0.018) } }
            let (sf, df) = (s as f32 % 12.0 + d as f32 / 60.0, d as f32 + sn as f32 / 60.0);
            c.cizgi(nk(sf * 30.0, 0.0), nk(sf * 30.0, 0.48), b.ana, r * 0.070);
            c.cizgi(nk(df * 6.0, 0.0), nk(df * 6.0, 0.76), b.ana, r * 0.040);
            c.cizgi(nk(sn as f32 * 6.0 + 180.0, 0.17), nk(sn as f32 * 6.0, 0.84), b.vurgu, (r * 0.016).max(1.5));
            c.daire(n(m, my), r * 0.048, b.vurgu);
        }
        5 => {
            let q = f * 0.84;
            taban(c, k.x, k.w, y - q * 0.86, &format!("{s:02}"), yz(q).kalin(600).orta().renk(b.ana));
            taban(c, k.x, k.w, y, &format!("{d:02}"), yz(q).kalin(300).orta().renk(b.ana));
        }
        6 => {
            let r = o.boy / 2.0 - f * 0.012;
            let my = y - o.boy / 2.0;
            let kl = f * 0.024;
            c.halka(n(m, my), r, b.soluk, kl);
            c.yay(n(m, my), r, 0.0, sn as f32 * 6.0, b.vurgu, kl);
            taban(c, k.x, k.w, my + f * 0.125, &sd, yz(f * 0.50).kalin(300).orta().renk(b.ana));
            taban(c, k.x, k.w, my + f * 0.385, &format!("{sn:02}"), yz(f * 0.17).kalin(400).esit().orta().renk(b.vurgu));
        }
        _ => taban(c, k.x, k.w, y, &sd, yz(f).kalin(if stil == 1 { 700 } else { 300 }).orta().renk(b.ana)),
    }
}

/// Kaynağından uzaklaştıkça yumuşakça sönen ışık: kenarı seçilmez.
pub fn sonen(r: Renk, guc: f32) -> [(f32, Renk); 6] { [(0.0, 1.0), (0.16, 0.74), (0.34, 0.42), (0.54, 0.18), (0.76, 0.05), (1.0, 0.0)].map(|(k, a)| (k, r.alfa(guc * a))) }

/// Ayın aydınlık yüzü (evre: 0 yeni ay, 0,5 dolunay). Güney yarıkürede ters döner.
fn ay_yolu(m: (f32, f32), r: f32, evre: f32, guney: bool) -> Yol {
    // yeni ayda bile ince bir hilal görünsün
    let k = (evre * std::f32::consts::TAU).cos().min(0.90);
    let sag = (evre < 0.5) != guney;
    let (ust, alt, w) = ((m.0, m.1 - r), (m.0, m.1 + r), (k.abs() * r).max(0.01));
    Yol::kur(|y| { y.git(ust.0, ust.1); y.yay(r, r, 0.0, false, sag, alt.0, alt.1); y.yay(w, r, 0.0, false, (k < 0.0) == sag, ust.0, ust.1); y.kapat() })
}
/// Yalnız `y`nin içini çizer.
fn yolda(c: &mut Ciz, y: &Yol, k: Kutu, f: impl FnOnce(&mut Ciz)) {
    unsafe {
        let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: k.d2(), geometricMask: ManuallyDrop::new(y.0.cast().ok()), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: windows_numerics::Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 }, opacity: 1.0, opacityBrush: ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        c.g.PushLayer(&p, None::<&ID2D1Layer>);
        ManuallyDrop::drop(&mut p.geometricMask);
    }
    struct Kapat(ID2D1DeviceContext1);
    impl Drop for Kapat { fn drop(&mut self) { unsafe { self.0.PopLayer() } } }
    let _k = Kapat(c.g.clone());
    f(c)
}
const SILUET: Renk = Renk::h(0x1A1613);

impl Gorunum for Saat {
    fn ciz(&mut self, c: &mut Ciz) {
        // bırakılan güneş yaylanıp yerine döner
        let id = kimlik("cekim");
        if self.donuyor { let v = c.yaylan(id, 0.0, 90.0); gok::kaydir(v as i64); if v == 0.0 { self.donuyor = false } birazdan(masa_kaydi) } else { c.gi.yay_kur(id, gok::kayma() as f32) }

        let (a, u, g) = (ayarlar::al(), gok::unix(), gok::simdi());
        let (stil, o) = (a.saat_stil, Self::olcu());
        let t = gok::yerel(u);
        let k = c.yaylan(kimlik("koyu"), self.koyu as u8 as f32, 180.0).clamp(0.0, 1.0);
        let koyu = Renk::oklch_den(0.22, 0.030, self.ton);
        let ink = Renk::BEYAZ.karis(koyu, k);
        // aydınlık zeminde solgun gün ışığı kaybolur: tonu koyulaşır
        let (_, d, h) = g.isik.oklch();
        let isik = g.isik.karis(Renk::oklch_den(if g.gunduz { 0.84 } else { 0.72 }, d.max(0.13), h), k * if g.gunduz { 0.75 } else { 0.9 });
        let zemin = kutu(o.kenar, o.ust - o.boy, o.cizgi, o.boy);
        let (y, x0, x1) = (c.px(o.ust), zemin.x, zemin.sag_x());
        let ((mx, my), r) = self.gunes(&g);
        let uz = c.gec(kimlik("uzerinde"), self.uzerinde);
        let _ = c.bolge_ayrinti(kimlik("saat"), zemin, Imlec::Ok, false, &format!("Saat {:02}:{:02}, {}", t.4, t.5, veri::tarih_yazisi(veri::yerel_gun(u))), Rol::Bilgi); // ekran okuyucu için

        // ---------- gök: ışığın halesi, güneş ya da ay
        let gok_k = kutu(0.0, 0.0, c.alan.w, y);
        let govde = if g.gunduz { Yol::kur(|p| { p.git(mx - r, my); p.yay(r, r, 0.0, false, true, mx + r, my); p.yay(r, r, 0.0, false, true, mx - r, my); p.kapat() }) } else { ay_yolu((mx, my), r, gok::ay_evresi(u), gok::konum().0 < 0.0) };
        let (hale, hr) = (r * 3.5, isik.karis(g.isik.karis(Renk::BEYAZ, 0.4), k));
        let guc = (0.30 + 0.12 * uz) * (1.0 - 0.45 * k) * if g.gunduz { 1.0 } else { 0.55 };
        let boya = Boya { ana: ink, soluk: ink.alfa(0.34), vurgu: if k > 0.5 { ink.alfa(0.74) } else { isik } };
        let siluet = if g.gunduz { SILUET } else { Renk::h(0x141A2E) };
        let saat = (t.4, t.5, t.6);
        let lekeler = |c: &mut Ciz| for (dx, dy, q) in [(-0.34, -0.30, 0.25), (0.26, -0.42, 0.15), (0.12, 0.20, 0.29), (-0.44, 0.36, 0.13)] { c.daire(n(mx + dx * r, my + dy * r), q * r, Renk::h(0x3A4670).alfa(0.15)) };
        c.icinde(gok_k, |c| {
            c.isik(kutu(mx - hale, my - hale, 2.0 * hale, 2.0 * hale), 0.0, n(mx, my), hale, hale, &sonen(hr, guc));
            if !g.gunduz { c.daire(n(mx, my), r, ink.alfa(0.10)) } // ayın karanlık yüzü: dünya ışığı
            c.yol_doldur(&govde, isik);
            if !g.gunduz { yolda(c, &govde, gok_k, lekeler) }
            // ---------- çizginin üstünde duran
            if k < 0.99 { let g = Renk::SIYAH.alfa(self.golge * 0.55 * (1.0 - k)); icerik(c, zemin.kay(0.0, 1.0 + o.f * 0.008), &o, stil, saat, Boya { ana: g, soluk: g.alfa(0.4), vurgu: g }) }
        });
        icerik(c, zemin, &o, stil, saat, boya);
        if k < 0.99 { c.icinde(gok_k, |c| yolda(c, &govde, gok_k, |c| { c.yol_doldur(&govde, isik.alfa(1.0 - k)); if !g.gunduz { lekeler(c) } icerik(c, zemin, &o, stil, saat, Boya { ana: siluet.alfa(1.0 - k), soluk: siluet.alfa(0.4 * (1.0 - k)), vurgu: siluet.alfa(1.0 - k) }) })) }

        // ---------- ufuk ve üstünde yatan ışık
        let cz = |a: f32, b: f32| Yol::kur(|p| { p.git(a, y); p.cizgi(b, y) });
        if k < 0.99 { c.cizgi(n(x0, y + 1.0), n(x1, y + 1.0), Renk::SIYAH.alfa(self.golge * 0.4 * (1.0 - k)), 1.5) }
        c.yol_isik_ciz(&cz(x0, x1), 1.5, n(mx, y), o.cizgi * 0.95, o.cizgi * 0.95, &[(0.0, isik), (0.12, isik.alfa(0.85)), (0.45, ink.alfa(0.46)), (1.0, ink.alfa(0.34))]);
        if stil == 5 && t.6 > 0 { c.cizgi(n(x0, y), n(x0 + o.cizgi * t.6.min(59) as f32 / 59.0, y), ink.alfa(0.95), 2.5) } // saniye çizginin üstünde ilerler
        { let yr = (26.0 + 70.0 * g.tirmanis) * o.f / 160.0; c.yol_isik_ciz(&cz((mx - yr).max(x0), (mx + yr).min(x1)), 3.0, n(mx, y), yr, yr, &[(0.0, isik.karis(Renk::BEYAZ, 0.35 * (1.0 - k))), (0.35, isik.alfa(0.85)), (1.0, isik.alfa(0.0))]) }
        // gerçek gün doğumu ve batımında, günde iki kez: çizgiden tek bir ışık dalgası geçer
        if gok::kayma() == 0 { if self.gunduz.replace(g.gunduz).is_some_and(|e| e != g.gunduz) && super::kipirdar(c) { self.dalga = Some(c.zaman) } }
        if let Some(t0) = self.dalga {
            let q = ((c.zaman - t0) / 1.2) as f32;
            if q >= 1.0 { self.dalga = None } else { let e = q * q * (3.0 - 2.0 * q); let (m, s) = (x0 + o.cizgi * e, (q * std::f32::consts::PI).sin()); c.yol_isik_ciz(&cz((m - 90.0).max(x0), (m + 90.0).min(x1)), 3.0, n(m, y), 90.0, 90.0, &[(0.0, isik.karis(Renk::BEYAZ, 0.5).alfa(s)), (1.0, isik.alfa(0.0))]); c.surdur() }
        }

        // ---------- çizginin altı: tarih, gün batımı ya da hava
        let yk = kutu(x0, y + 9.0, o.cizgi, o.yazi * 1.5);
        let tarih = veri::tarih_yazisi(veri::yerel_gun(u));
        let (st, ss) = (yz(o.yazi).kalin(600), yz(o.yazi).kalin(500).sona());
        let yer = o.cizgi - olc(&tarih, st).0 - 20.0;
        let sag = alt_yazi(&a, &g, u).into_iter().find(|m| olc(m, ss).0 <= yer).unwrap_or_default();
        let yaz = |kay: f32, r: Renk, q: f32| { c.yazi(yk.kay(0.0, kay), &tarih, st.renk(r)); c.yazi(yk.kay(0.0, kay), &sag, ss.renk(r.alfa(q))); };
        if k < 0.99 { yaz(1.0, Renk::SIYAH.alfa(self.golge * 0.8 * (1.0 - k)), 1.0) }
        yaz(0.0, ink.alfa(0.96), 0.88);

        if !ortulu() && gok::kayma() == 0 { let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()); c.sonra(if stil >= 3 { 1005 - ms } else { (60 - t.6.min(59) as u32) * 1000 - ms + 15 }) }
        birazdan(super::isik_ilerledi);
    }
    fn olay(&mut self, o: &Olay, _p: &Pencere) -> bool { if matches!(o, Olay::Sistem(SistemOlay::Ekran)) { super::yerlesim_iste() } false }
}
/// Sağ alttaki söz, uzundan kısaya: masa başka bir saatteyse ne kadar uzakta olduğu; hava kartı kapalıysa hava; yoksa güneşin kalan yolu.
fn alt_yazi(a: &ayarlar::Ayarlar, g: &Gok, u: i64) -> Vec<String> {
    let k = gok::kayma();
    if k.abs() >= 60 { let s = if k > 0 { "sonra" } else { "önce" }; return vec![format!("{} {s}", gok::kalan(k.abs()))] }
    let gunes = gok::gunes_yazisi();
    let kisa = match (g.gunduz, g.dogus, g.batis) { (true, _, Some(b)) => format!("Batım {}", gok::saat_yaz(b)), (false, Some(d), _) => format!("Doğum {}", gok::saat_yaz(if d < u { d + 86_400 } else { d })), _ => String::new() };
    let mut l = vec![gunes.split(" (").next().unwrap_or_default().to_string(), kisa];
    // gün doğumuna ya da batımına bir saatten az kaldıysa söz güneşindir
    let yakin = g.batis.into_iter().chain(g.dogus).any(|t| (0..3600).contains(&(t - u)));
    if !a.hava && !yakin { if let Some(s) = veri::al().0.and_then(|h| h.anlik(u)) { l.insert(0, format!("{}  {}", veri::derece(s.sicaklik), veri::durum_adi(s.kod))) } }
    l
}

/// Güneşin üstündeki görünmez tutamak. Saat penceresi tıklamaları masaüstüne geçirir; yalnız burası tutulur.
/// Çekilirken yerinde durur (fare yakalanmıştır), bırakılınca güneşle birlikte gider.
#[derive(Default)]
pub struct Tutamak { pub cekiyor: bool, /** 1 tekerle, 2 tuşla gezildi */ geziyor: u8 }
impl Tutamak {
    fn gez(&mut self, dk: i64, nasil: u8) { self.geziyor = nasil; gok::kaydir((gok::kayma() + dk * 60).clamp(-86_400, 86_400)); birazdan(|| { saat_ile(|s| s.donuyor = false); masa_kaydi() }) }
    fn birak(&mut self) { if (std::mem::take(&mut self.geziyor) != 0) | std::mem::take(&mut self.cekiyor) { saat_ile(|s| s.donuyor = true) } }
}
fn saat_ile(f: impl FnOnce(&mut Saat) + 'static) { birazdan(move || if let Some(p) = super::pencereler() { p.saat.ile::<Saat, _>(|v, _| f(v)); p.saat.yenile() }) }
impl Gorunum for Tutamak {
    fn ciz(&mut self, c: &mut Ciz) {
        let g = gok::simdi();
        let e = c.bolge_ayrinti(kimlik("gunes"), c.alan, Imlec::El, true, if g.gunduz { "Güneş: çekince masa o saate gider" } else { "Ay: çekince masa o saate gider" }, Rol::Kaydirici);
        let r = c.alan.w / 2.0;
        let i = Etki { kutu: c.alan.ic(6.0), ..e };
        bilesen::halka(c, &i, r - 6.0);
        c.p.govde(&[(c.alan, r)]);
        if e.uzerinde && !self.cekiyor && self.geziyor == 0 { c.ipucu(&e, &format!("{}\nTut ve çek: günün başka bir saatine bak", gok::gunes_yazisi())) }
        let uz = e.uzerinde || e.surukle.is_some();
        if std::mem::replace(c.gi.hafiza::<bool>(1), uz) != uz { saat_ile(move |s| s.uzerinde = uz) }
        if e.surukle.is_some() {
            if let (Some(f), Some(p)) = (c.fare(), super::pencereler()) {
                self.cekiyor = true;
                let x = (c.p.yer().0 - p.saat.yer().0) as f32 / c.olcek + f.x;
                let o = p.saat.ile::<Saat, _>(|v, _| { v.donuyor = false; v.oran(x) }).unwrap_or(g.yol);
                let an = gok::unix();
                gok::kaydir(gok::kayma() + gok::yoldaki_an(&g, an, o) - an);
                birazdan(masa_kaydi);
            }
        }
        if e.birakti || self.cekiyor && e.surukle.is_none() { self.birak() }
        // masaüstü öndeyken tıklanan güneş klavyeyi alır: oklarla da gezilir. Win+D sırasında alınmaz, yoksa masaüstü gösterimi biter
        if e.tik && !super::MASA.get().1 { c.p.one_getir() }
    }
    fn olay(&mut self, o: &Olay, p: &Pencere) -> bool {
        match o {
            Olay::Tus { tus, .. } => match VIRTUAL_KEY(*tus) { VK_RIGHT | VK_UP => { self.gez(15, 2); true } VK_LEFT | VK_DOWN => { self.gez(-15, 2); true } VK_ESCAPE | VK_HOME => { self.birak(); true } _ => false },
            Olay::Teker { dikey, .. } if *dikey != 0.0 => { self.gez(if *dikey > 0.0 { 15 } else { -15 }, 1); true }
            // tekerle gezen imleci çekince, tuşla gezen başka pencereye geçince döner
            Olay::FareCikti | Olay::Odak(false) => { if !self.cekiyor && (self.geziyor == 1 || matches!(o, Olay::Odak(_))) { self.birak(); p.yenile() } false }
            _ => false,
        }
    }
}
