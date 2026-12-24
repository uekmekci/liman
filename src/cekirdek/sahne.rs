//! Sınama sahnesi: pencereleri ekrana hiç açmadan resme çizer, fare ve klavyeyi taklit eder.
//! Kullanıcının faresine, klavyesine, panosuna dokunmaz. Öğeler ekran okuyucu adıyla bulunur: `s.tikla("Sil")`.
use super::{dongu, girdi::*, pencere::*, resim, tur::*};
use std::path::Path;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub struct Sahne { pub p: Pencere }
impl Sahne {
    pub fn yeni<V: Gorunum>(v: V, en: f32, boy: f32) -> Sahne { let p = Pencere::ac(Ayar::yeni(Tur::Normal, "sınama", en, boy), v).expect("pencere"); Sahne::al(p) }
    pub fn al(p: Pencere) -> Sahne { p.goster(); let s = Sahne { p }; s.durul(); s }
    /// Bekleyen işler bitip çizim durulana kadar yürüt (en çok ~3 sn).
    pub fn durul(&self) { for _ in 0..4 { dongu::pompala(4); self.p.ciz_kare(); } }
    /// Canlandırmalar açıkken, girdi gelmezse görünüm kaç saniyede durulur? 5 sn'de durulmuyorsa None: bitmeyen canlandırma işlemciyi yer.
    pub fn durulma(&self) -> Option<f64> {
        self.p.girdi(|g| g.sakin = false);
        let r = (0..300).find(|_| { dongu::zaman_ileri(1000.0 / 60.0); dongu::isle(); self.p.ciz_kare(); !self.p.0.surer.get() }).map(|n| n as f64 / 60.0);
        self.p.girdi(|g| g.sakin = true);
        r
    }
    /// Görünüm kendini kaç ms sonra yeniden çizdirecek? None: boşta hiç uyanmıyor.
    #[cfg(test)] pub fn sonraki(&self) -> Option<u32> { self.p.ciz_kare(); SONRAKI.get() }
    pub fn bekle(&self, ms: u64, kosul: impl FnMut() -> bool) -> bool { let r = dongu::bekle(ms, kosul); self.durul(); r }
    pub fn zaman_ileri(&self, ms: f64) { dongu::zaman_ileri(ms); self.durul() }
    /// Yalnız olayı işler; durulmayı beklemez.
    pub fn olay(&self, o: Olay) { kuyruga(self.p.no(), o); dongu::isle(); }
    pub fn fare(&self, x: f32, y: f32) { self.olay(Olay::FareGit { x, y }); self.durul() }
    pub fn bas(&self, d: Dugme, x: f32, y: f32) { self.olay(Olay::FareGit { x, y }); self.olay(Olay::Bas { d, x, y, adet: 1 }) }
    pub fn birak(&self, d: Dugme, x: f32, y: f32) { self.olay(Olay::Birak { d, x, y }); self.durul() }
    pub fn tikla_yer(&self, x: f32, y: f32) { self.bas(Dugme::Sol, x, y); self.birak(Dugme::Sol, x, y) }
    pub fn sag_tikla_yer(&self, x: f32, y: f32) { self.bas(Dugme::Sag, x, y); self.birak(Dugme::Sag, x, y) }
    pub fn cift_tikla_yer(&self, x: f32, y: f32) { self.tikla_yer(x, y); self.olay(Olay::Bas { d: Dugme::Sol, x, y, adet: 2 }); self.birak(Dugme::Sol, x, y) }
    pub fn surukle(&self, a: (f32, f32), b: (f32, f32)) { self.bas(Dugme::Sol, a.0, a.1); for i in 1..=8 { let t = i as f32 / 8.0; self.olay(Olay::FareGit { x: a.0 + (b.0 - a.0) * t, y: a.1 + (b.1 - a.1) * t }) } self.birak(Dugme::Sol, b.0, b.1) }
    pub fn tekerle(&self, x: f32, y: f32, d: f32) { self.olay(Olay::Teker { x, y, dikey: d, yatay: 0.0, ctrl: false }); self.durul() }
    /// Adı verilen öğenin yeri (tam ad; yoksa içinde geçen).
    pub fn bul(&self, ad: &str) -> Option<Kutu> { self.p.girdi(|g| { let l = &g.bolgeler; l.iter().rev().find(|b| b.ad == ad).or_else(|| l.iter().rev().find(|b| b.ad.contains(ad))).map(|b| b.kutu) }).flatten() }
    pub fn adlar(&self) -> Vec<String> { self.p.girdi(|g| g.bolgeler.iter().filter(|b| !b.ad.is_empty()).map(|b| b.ad.clone()).collect()).unwrap_or_default() }
    pub fn var(&self, ad: &str) -> bool { self.bul(ad).is_some() }
    /// Bu adlı anahtar açık mı (ekran okuyucunun söylediği).
    #[cfg(test)] pub fn isaretli(&self, ad: &str) -> Option<bool> { self.p.girdi(|g| g.bolgeler.iter().rev().find(|b| b.ad == ad).and_then(|b| b.durum).map(|d| d > 0)).flatten() }
    #[track_caller] fn yeri(&self, ad: &str) -> (f32, f32) { let k = self.bul(ad).unwrap_or_else(|| panic!("öğe yok: {ad}\nolanlar: {:?}", self.adlar())); (k.mx(), k.my()) }
    #[track_caller] pub fn tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.tikla_yer(x, y) }
    #[track_caller] pub fn sag_tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.sag_tikla_yer(x, y) }
    #[track_caller] pub fn cift_tikla(&self, ad: &str) { let (x, y) = self.yeri(ad); self.cift_tikla_yer(x, y) }
    pub fn yaz(&self, s: &str) { for k in s.chars() { self.olay(Olay::Yazi(k)) } self.durul() }
    pub fn tus(&self, v: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) { self.olay(Olay::Tus { tus: v.0, ctrl, shift, alt, tekrar: false }); self.olay(Olay::TusBirak { tus: v.0 }); self.durul() }
    pub fn t(&self, v: VIRTUAL_KEY) { self.tus(v, false, false, false) }
    pub fn boyutla(&self, w: f32, h: f32) { let o = self.p.olcek(); let (x, y) = self.p.yer(); self.p.yerlestir(x, y, (w * o) as i32, (h * o) as i32); self.durul() }
    /// Kareyi PNG olarak yazar. `zemin`: saydam yerlerin arkasına konacak renk geçişi (duvar kâğıdı yerine).
    pub fn kaydet(&self, yol: &Path, zemin: Option<(Renk, Renk)>) {
        self.durul();
        let r = self.p.goruntu().expect("görüntü");
        let r = match zemin { None => r, Some((a, b)) => {
            let mut v = r.veri.as_ref().clone();
            for y in 0..r.boy { for x in 0..r.en {
                let i = ((y * r.en + x) * 4) as usize;
                let z = a.karis(b, (x as f32 / r.en as f32 + y as f32 / r.boy as f32) / 2.0);
                let s = 1.0 - v[i + 3] as f32 / 255.0;
                for (j, k) in [z.b, z.g, z.r].into_iter().enumerate() { v[i + j] = (v[i + j] as f32 + k * 255.0 * s).min(255.0) as u8 }
                v[i + 3] = 255;
            } }
            super::ciz::Resim::yeni(r.en, r.boy, v)
        } };
        if let Some(k) = yol.parent() { let _ = std::fs::create_dir_all(k); }
        resim::png_yaz(&r, yol).expect("png");
    }
}
/// Görünümü V olan (sınama kipinde açılmış) pencerenin sahnesi: menü, iletişim kutusu, alt pencere.
pub fn sahne_bul<V: Gorunum>() -> Option<Sahne> { dongu::pompala(2); bul_tur::<V>().map(Sahne::al) }

/// Olay fırtınası (sabit tohum): açık bütün pencerelere (menü, yan panel, bildirim de) rastgele fare, tuş, boyut, gizle-göster, sistem olayı ve
/// aygıt kaybı; arka plan sonuçları araya girer. `korumali`nın yuttuğu çökme de sayılır; sonunda kuyruklar boşalmalıdır.
#[cfg(test)] pub fn firtina(tohum: u64, adet: u32) { firtina_ile(tohum, adet, |_, _| true) }
/// `uygun(öğenin adı, olay)` yanlışsa olay gönderilmez: gerçek dosyaya ya da programa uzanan düğmeler dışarıda kalır.
#[cfg(test)] pub fn firtina_ile(tohum: u64, adet: u32, uygun: impl Fn(&str, &Olay) -> bool) {
    use std::sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}};
    let (coktu, eski) = (Arc::new(AtomicBool::new(false)), std::panic::take_hook());
    let c = coktu.clone(); std::panic::set_hook(Box::new(move |b| { c.store(true, SeqCst); eski(b) }));
    let mut t = tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut r = move |n: u32| { t = t.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((t >> 33) % n as u64) as u32 };
    let mut iz: std::collections::VecDeque<String> = Default::default();
    const TUS: [VIRTUAL_KEY; 28] = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_TAB, VK_RETURN, VK_ESCAPE, VK_SPACE, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_DELETE, VK_BACK, VK_F2, VK_F5, VK_APPS, VK_A, VK_C, VK_V, VK_X, VK_Z, VK_Y, VK_F, VK_S, VK_1, VK_9, VK_INSERT];
    for no in 0..adet {
        let l = pencereler();
        if l.is_empty() { break }
        let p = &l[r(l.len() as u32) as usize];
        let (w, h) = p.boyut();
        // çoğu zaman adlı bir öğenin ortası, arada boşluk ya da pencerenin dışı
        let oge = p.girdi(|g| { let n = g.bolgeler.len() as u32; if n > 0 { let k = g.bolgeler[r(n) as usize].kutu; (k.mx(), k.my()) } else { (0.0, 0.0) } }).unwrap_or_default();
        let (x, y) = if r(4) > 0 { oge } else { (r(w as u32 + 60) as f32 - 30.0, r(h as u32 + 60) as f32 - 30.0) };
        let d = [Dugme::Sol, Dugme::Sol, Dugme::Sol, Dugme::Sag, Dugme::Orta][r(5) as usize];
        let (ctrl, shift, alt) = (r(4) == 0, r(5) == 0, r(12) == 0);
        let hh = p.no();
        let ne = r(40);
        let ol: Vec<Olay> = match ne {
            0..=6 => vec![Olay::FareGit { x, y }],
            7..=15 => vec![Olay::FareGit { x, y }, Olay::Bas { d, x, y, adet: 1 + (r(6) == 0) as u8 }, Olay::Birak { d, x, y }],
            16 => vec![Olay::Bas { d, x, y, adet: 1 }], 17 => vec![Olay::Birak { d, x, y }], 18 => vec![Olay::FareCikti],
            19..=20 => vec![Olay::Teker { x, y, dikey: r(7) as f32 - 3.0, yatay: r(3) as f32 - 1.0, ctrl }],
            21..=27 => { let tus = TUS[r(28) as usize].0; vec![Olay::Tus { tus, ctrl, shift, alt, tekrar: r(6) == 0 }, Olay::TusBirak { tus }] }
            28..=29 => vec![Olay::Yazi(['a', 'ş', '7', ',', '+', '\u{8}', '😀', ' '][r(8) as usize])],
            30 => vec![Olay::Odak(r(2) == 0)], 31 => vec![Olay::Etkin(r(2) == 0)],
            _ => vec![],
        };
        iz.push_back(format!("{no}: {} {ne} {ol:?} ({x:.0},{y:.0})", p.boyut().0)); if iz.len() > 14 { iz.pop_front(); }
        let ad = p.girdi(|g| g.bolgeler.iter().rev().find(|b| b.kutu.x <= x && x < b.kutu.sag_x() && b.kutu.y <= y && y < b.kutu.y + b.kutu.h).map(|b| b.ad.clone())).flatten().unwrap_or_default();
        for o in ol { if uygun(&ad, &o) { kuyruga(hh, o) } }
        match ne {
            32 => { let (x, y) = p.yer(); let o = p.olcek(); p.yerlestir(x, y, ((40 + r(1400)) as f32 * o) as i32, ((40 + r(900)) as f32 * o) as i32) }
            33 => { p.gizle(); p.goster() } 34 => { p.gizle(); dongu::pompala(0); p.goster() }
            35 => dongu::sistem_yay([dongu::SistemOlay::Ekran, dongu::SistemOlay::Ayar, dongu::SistemOlay::Tema, dongu::SistemOlay::Saat, dongu::SistemOlay::Guc, dongu::SistemOlay::Gorunurluk, dongu::SistemOlay::Uyandi, dongu::SistemOlay::GorevCubugu, dongu::SistemOlay::BizimAyar][r(9) as usize]),
            36 => aygit_kaybi_dene(), 37 => super::cizici::sifirla(),
            38..=39 => dongu::zaman_ileri(r(1500) as f64),
            _ => {}
        }
        // bazen işlenir, bazen birikir; araya arka plan sonucu da girer
        match r(6) { 0 => {} 1 => dongu::pompala(1), _ => dongu::isle() }
        if r(3) == 0 { dongu::zaman_ileri(16.0) }
        if r(2) == 0 { p.ciz_kare(); }
        assert!(!coktu.load(SeqCst), "çöktü, tohum {tohum}:\n{}", Vec::from(iz).join("\n"));
    }
    for p in pencereler() { kuyruga(p.no(), Olay::FareCikti); }
    dongu::zaman_ileri(30_000.0);
    assert!(dongu::bekle(20_000, dongu::bos), "durulmadı, tohum {tohum}");
    for p in pencereler() { p.ciz_kare(); }
    assert!(!coktu.load(SeqCst), "sonunda çöktü, tohum {tohum}:\n{}", Vec::from(iz).join("\n"));
}

/// Sahte masaüstü: birden çok pencereyi ekrandaki yerleriyle, çizilmiş bir manzaranın üstünde birleştirir (inceleme ve tanıtım görüntüleri).
pub struct Masa { en: u32, boy: u32, v: Vec<u8> }
impl Masa {
    /// `gok`: tepe, orta, ufuk rengi; `tepe`: en öndeki tepenin rengi.
    pub fn yeni(en: u32, boy: u32, gok: [Renk; 3], tepe: Renk) -> Masa {
        let mut v = vec![255u8; (en * boy * 4) as usize];
        for y in 0..boy { for x in 0..en {
            let (fx, fy) = (x as f32 / en as f32, y as f32 / boy as f32);
            let t = (fy / 0.72).min(1.0);
            let mut r = if t < 0.55 { gok[0].karis(gok[1], t / 0.55) } else { gok[1].karis(gok[2], (t - 0.55) / 0.45) };
            for (i, (yer, dalga, faz, koyu)) in [(0.60, 0.05, 0.3, 0.42), (0.70, 0.045, 2.1, 0.68), (0.80, 0.05, 4.0, 1.0)].into_iter().enumerate() {
                let h = yer - dalga * ((fx * (5.0 + i as f32 * 1.7) + faz).sin() + 0.4 * (fx * 11.0 + faz * 2.0).sin());
                let k = ((fy - h) * boy as f32).clamp(0.0, 1.0);
                r = r.karis(gok[2].karis(tepe, koyu), k);
            }
            let i = ((y * en + x) * 4) as usize;
            for (j, k) in [r.b, r.g, r.r].into_iter().enumerate() { v[i + j] = (k * 255.0) as u8 }
        } }
        Masa { en, boy, v }
    }
    /// Pencereyi ekrandaki yerine koyar.
    pub fn koy(&mut self, p: &Pencere) -> &mut Masa { let (x, y) = p.yer(); if let Some(r) = p.goruntu() { self.resim(&r, x, y) } self }
    pub fn resim(&mut self, r: &super::ciz::Resim, x0: i32, y0: i32) {
        for y in 0..r.boy as i32 { for x in 0..r.en as i32 {
            let (dx, dy) = (x + x0, y + y0);
            if dx < 0 || dy < 0 || dx >= self.en as i32 || dy >= self.boy as i32 { continue }
            let (i, j) = (((dy as u32 * self.en + dx as u32) * 4) as usize, ((y as u32 * r.en + x as u32) * 4) as usize);
            let s = 255 - r.veri[j + 3] as u32;
            for k in 0..3 { self.v[i + k] = (r.veri[j + k] as u32 + self.v[i + k] as u32 * s / 255).min(255) as u8 }
        } }
    }
    pub fn goruntu(&self) -> super::ciz::Resim { super::ciz::Resim::yeni(self.en, self.boy, self.v.clone()) }
    pub fn kaydet(&self, yol: &Path) { if let Some(k) = yol.parent() { let _ = std::fs::create_dir_all(k); } resim::png_yaz(&self.goruntu(), yol).expect("png") }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use super::super::{ciz::Ciz, menu::Menu, simge, sinama_baslat};
    #[derive(Default)] struct S { acik: bool, ses: f32, n: u32 }
    impl Gorunum for S {
        fn ciz(&mut self, c: &mut Ciz) {
            let mut a = c.alan.ic(8.0);
            if c.dugme(a.ust(30.0), None, "Menü", true).tik { let p = c.p.clone(); Menu::<S>::yeni().oge("Bir", simge::KAPAT, "", |v, _| v.n += 1).oge("Kapat", simge::KAPAT, "", |_, p| p.kapat()).ac_farede(&p) }
            c.anahtar(a.ust(30.0), "Anahtar", &mut self.acik); c.kaydirici(a.ust(24.0), "Ses", &mut self.ses);
        }
    }
    /// Binlerce kez aç, göster, boyutla, sonucu yoldayken gizle ve kapat: kapanan pencereye gelen sonuç zararsızdır, hiçbir pencere kalmaz.
    #[test] fn ac_kapat() {
        sinama_baslat();
        let once = pencereler().len();
        for i in 0..2000u32 {
            let p = Pencere::ac(Ayar::yeni(Tur::Normal, "döngü", 60.0 + (i % 7) as f32 * 20.0, 60.0), S::default()).unwrap();
            let posta = p.posta::<S>(); dongu::is(move || posta.gonder(|v, p| { v.n += 1; p.yenile() }));
            if i % 3 != 0 { p.goster() }
            if i % 4 == 0 { p.yerlestir(0, 0, 90 + (i % 50) as i32, 80) }
            if i % 5 == 0 { p.gizle(); p.goster() }
            if i % 97 == 0 { aygit_kaybi_dene() }
            if i % 2 == 0 { dongu::isle() }
            p.kapat(); if i % 6 == 0 { p.kapat(); p.goster(); p.yenile() }
        }
        dongu::zaman_ileri(10_000.0);
        assert!(dongu::bekle(20_000, || dongu::bos() && pencereler().len() == once), "kalan pencere: {}", pencereler().len() - once);
    }
    #[test] fn firtina_bilesenler() { sinama_baslat(); for t in 1..=4 { let s = Sahne::yeni(S::default(), 300.0, 200.0); firtina(t, 1500); s.p.kapat(); s.durul(); for p in pencereler() { p.kapat() } s.durul(); } }
}
