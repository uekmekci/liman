//! Tek satırlık metin kutusu: imleç, seçim, pano, geri al, kelime atlama, parola gizleme.
use super::{ciz::*, girdi::*, pano, tur::*};
use windows::Win32::{Graphics::DirectWrite::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::{GetCaretBlinkTime, SPI_GETCARETTIMEOUT, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW}}};
use windows::core::BOOL;

#[derive(Default)]
pub struct MetinDurum {
    /// Bayt konumları (karakter sınırında): imleç ve seçimin öbür ucu.
    imlec: usize, uc: usize,
    kay: f32,
    tuslar: Vec<(u16, bool, bool)>, yazilan: String,
    gecmis: Vec<(String, usize)>, ileri: Vec<(String, usize)>,
    son_kare: u64, son_etki: f64, hepsini_sec: bool,
    /// Son çift tıklamanın anı: hemen ardından gelen tık üçüncüdür, hepsini seçer.
    cift_an: f64,
    /// Parola: geri alma geçmişi tutulmaz.
    gizli: bool,
}

/// Metin kutusunun bu karedeki sonucu.
#[derive(Clone, Copy, Debug, Default)]
pub struct MetinEtki { pub degisti: bool, pub odakta: bool }

impl Girdi {
    fn metin_odakta(&mut self) -> Option<&mut MetinDurum> { let k = self.kare; self.metinler.get_mut(&self.odak).filter(|m| m.son_kare == k) }
    /// Klavye odağı bir metin kutusunda mı?
    pub fn yaziliyor(&self) -> bool { self.metinler.get(&self.odak).is_some_and(|m| m.son_kare == self.kare) }
    /// Tuş metin kutusuna aitse alır. Enter, Esc, yukarı/aşağı, işlev tuşları görünüme kalır.
    pub(super) fn metne_tus(&mut self, t: u16, ctrl: bool, shift: bool, alt: bool) -> bool {
        let v = VIRTUAL_KEY(t);
        let bizim = !alt && (matches!(v, VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK | VK_DELETE) || (v == VK_INSERT && ctrl) || (ctrl && !shift && matches!(v, VK_A | VK_C | VK_X | VK_Z | VK_Y)));
        if !bizim { return false }
        match self.metin_odakta() { Some(m) => { m.tuslar.push((t, ctrl, shift)); true } None => false }
    }
    /// Ctrl+V / Shift+Insert bir metin kutusuna mı basıldı? (Pano arka planda okunur.)
    pub(super) fn yapistirma_mi(&mut self, t: u16, ctrl: bool, shift: bool, alt: bool) -> bool { let v = VIRTUAL_KEY(t); !alt && (ctrl && !shift && v == VK_V || shift && !ctrl && v == VK_INSERT) && self.metin_odakta().is_some() }
    /// Panodaki yazı tek satıra indirilir; denetim karakterleri (NUL dahil) atılır. Sınırdan uzunu baştan kesilir: megabaytlık pano arayüzde işlenmesin.
    pub(super) fn metne_yapistir(&mut self, s: &str) { if let Some(m) = self.metin_odakta() { let s = kirp(s, EN_COK); m.yazilan.extend(s.trim_end_matches(['\r', '\n']).replace("\r\n", " ").chars().map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control())) } }
    pub(super) fn metne_yazi(&mut self, k: char) -> bool { match self.metin_odakta() { Some(m) => { m.yazilan.push(k); true } None => false } }
    /// Kutudaki yazının tamamını seçili getirir (yeniden adlandırma, adres çubuğu).
    pub fn metin_sec(&mut self, id: u64) { self.metinler.entry(id).or_default().hepsini_sec = true; self.odak = id }
    /// Yazının [bas, son) baytlarını seçer.
    pub fn metin_araligi(&mut self, id: u64, bas: usize, son: usize) { let m = self.metinler.entry(id).or_default(); (m.uc, m.imlec, m.hepsini_sec) = (bas, son, false); self.odak = id }
    /// Seçimin (seçim yoksa imlecin) [bas, son) baytları.
    pub fn metin_secimi(&self, id: u64) -> (usize, usize) { self.metinler.get(&id).map_or((0, 0), |m| m.aralik()) }
    /// Ekrandaki düğme: imlecin yerine yazar / tuşa basılmış sayar. Kutu bir sonraki çizilişinde uygular, geri alınabilir.
    pub fn metin_yazdir(&mut self, id: u64, s: &str) { self.metinler.entry(id).or_default().yazilan.push_str(s) }
    pub fn metin_tusla(&mut self, id: u64, tus: VIRTUAL_KEY) { self.metinler.entry(id).or_default().tuslar.push((tus.0, false, false)) }
    /// Kutunun henüz uygulamadığı bir tuş var mı (Ctrl+C'ye ya da Delete'e ek anlam vermek için; kutudan önce sorulur).
    pub fn metin_bekleyen(&self, id: u64, tus: VIRTUAL_KEY, ctrl: bool) -> bool { self.metinler.get(&id).is_some_and(|m| m.tuslar.iter().any(|(t, c, _)| *t == tus.0 && *c == ctrl)) }
}

/// Tek satırlık kutunun alabileceği en uzun yazı (bayt): yazı her değişiklikte baştan ölçülür, sınırsız yapıştırma arayüzü dondururdu.
const EN_COK: usize = 8192;
/// En çok `n` baytlık baş parça (karakter ortasından kesmeden).
fn kirp(s: &str, n: usize) -> &str { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1 } &s[..n] }
/// Öncekine eklenen işaret: ayrık yazılmış ü'nün noktaları (macOS dosya adları), harekeler, emoji ten rengi ve biçim seçicileri.
fn eklenen(c: char) -> bool { matches!(c as u32, 0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x5BF | 0x5C1..=0x5C2 | 0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x6D6..=0x6DC | 0x6DF..=0x6E4 | 0x900..=0x903 | 0x93A..=0x93C | 0x93E..=0x94F | 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200D | 0x20D0..=0x20FF | 0x3099..=0x309A | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF) }
fn bayrak(c: char) -> bool { matches!(c as u32, 0x1F1E6..=0x1F1FF) }
/// `i` iki görünen harfin arasında mı? İmleç birleşik harfin, bayrağın ya da çok parçalı emojinin içinde durmaz.
fn harf_siniri(s: &str, i: usize) -> bool {
    let (Some(a), Some(b)) = (s[..i].chars().next_back(), s[i..].chars().next()) else { return true };
    !(eklenen(b) || a == '\u{200D}' && !b.is_alphanumeric() || bayrak(a) && bayrak(b) && s[..i].chars().rev().take_while(|c| bayrak(*c)).count() % 2 == 1)
}
fn onceki(s: &str, mut i: usize) -> usize { while let Some(c) = s[..i].chars().next_back() { i -= c.len_utf8(); if harf_siniri(s, i) { break } } i }
fn sonraki(s: &str, mut i: usize) -> usize { while let Some(c) = s[i..].chars().next() { i += c.len_utf8(); if harf_siniri(s, i) { break } } i }
fn harf(c: char) -> bool { c.is_alphanumeric() || c == '_' || (c as u32) < 0x200D && eklenen(c) }
fn kelime(s: &str, mut i: usize, geri: bool) -> usize {
    if geri {
        while i > 0 && !s[..i].chars().next_back().is_some_and(harf) { i = onceki(s, i) }
        while i > 0 && s[..i].chars().next_back().is_some_and(harf) { i = onceki(s, i) }
    } else {
        while i < s.len() && s[i..].chars().next().is_some_and(harf) { i = sonraki(s, i) }
        while i < s.len() && !s[i..].chars().next().is_some_and(harf) { i = sonraki(s, i) }
    }
    i
}

/// Çift tıklanan kelimenin sonu: ardındaki boşluk, noktalama ve emoji seçime girmez. Kelime değilse tek karakter.
fn kelime_sonu(s: &str, bas: usize) -> usize { let n = s[bas..].find(|c| !harf(c)).map_or(s.len(), |n| bas + n); if n == bas { sonraki(s, bas) } else { n } }

impl MetinDurum {
    fn aralik(&self) -> (usize, usize) { (self.imlec.min(self.uc), self.imlec.max(self.uc)) }
    fn sinirla(&mut self, s: &str) { for i in [&mut self.imlec, &mut self.uc] { *i = (*i).min(s.len()); while !s.is_char_boundary(*i) { *i -= 1 } } }
    fn kaydet(&mut self, s: &str) { if self.gizli { return } if self.gecmis.last().is_none_or(|(g, _)| g != s) { self.gecmis.push((s.to_string(), self.imlec)); if self.gecmis.len() > 100 { self.gecmis.remove(0); } } self.ileri.clear(); }
    fn yerine(&mut self, s: &mut String, y: &str) { let (a, b) = self.aralik(); s.replace_range(a..b, y); self.imlec = a + y.len(); self.uc = self.imlec; }
    /// Bekleyen tuşları ve yazıları metne uygular. Değiştiyse true.
    fn uygula(&mut self, s: &mut String, parola: bool) -> bool {
        self.gizli = parola;
        let eski = s.clone();
        for (t, ctrl, shift) in std::mem::take(&mut self.tuslar) {
            let v = VIRTUAL_KEY(t);
            let (a, b) = self.aralik();
            let secili = a != b;
            let git = |m: &mut MetinDurum, i: usize| { m.imlec = i; if !shift { m.uc = i } };
            match v {
                VK_LEFT => { let i = if ctrl { kelime(s, self.imlec, true) } else if secili && !shift { a } else { onceki(s, self.imlec) }; git(self, i) }
                VK_RIGHT => { let i = if ctrl { kelime(s, self.imlec, false) } else if secili && !shift { b } else { sonraki(s, self.imlec) }; git(self, i) }
                VK_HOME => git(self, 0),
                VK_END => git(self, s.len()),
                VK_BACK => { self.kaydet(s); if !secili { self.uc = if ctrl { kelime(s, self.imlec, true) } else { onceki(s, self.imlec) } } self.yerine(s, "") }
                VK_DELETE if shift && !ctrl => { if secili && !parola { pano::yazi_koy(&s[a..b]); self.kaydet(s); self.yerine(s, "") } }
                VK_DELETE => { self.kaydet(s); if !secili { self.uc = if ctrl { kelime(s, self.imlec, false) } else { sonraki(s, self.imlec) } } self.yerine(s, "") }
                VK_A => (self.uc, self.imlec) = (0, s.len()),
                VK_C => if secili && !parola { pano::yazi_koy(&s[a..b]) },
                VK_INSERT if ctrl => if secili && !parola { pano::yazi_koy(&s[a..b]) },
                VK_X => if secili && !parola { pano::yazi_koy(&s[a..b]); self.kaydet(s); self.yerine(s, "") },
                VK_Z => if let Some((g, i)) = self.gecmis.pop() { self.ileri.push((s.clone(), self.imlec)); *s = g; (self.imlec, self.uc) = (i, i) },
                VK_Y => if let Some((g, i)) = self.ileri.pop() { self.gecmis.push((s.clone(), self.imlec)); *s = g; (self.imlec, self.uc) = (i, i) },
                _ => {}
            }
            self.sinirla(s);
        }
        if !self.yazilan.is_empty() { self.kaydet(s); let y = std::mem::take(&mut self.yazilan); let (a, b) = self.aralik(); self.yerine(s, kirp(&y, EN_COK.saturating_sub(s.len() - (b - a)))) }
        *s != eski
    }
}

/// İmlecin yanma-sönme aralığı (0: hiç yanıp sönmez) ve son dokunuştan sonra ne kadar sürdüğü (sn): Windows'un ayarları.
fn yanip_sonme_ayari() -> (f64, f64) {
    if super::sinamada() { return (0.53, 5.0) }
    let (ara, mut sure) = (unsafe { GetCaretBlinkTime() }, 5000u32);
    unsafe { let _ = SystemParametersInfoW(SPI_GETCARETTIMEOUT, 0, Some(&mut sure as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
    (if ara == 0 || ara == u32::MAX { 0.0 } else { ara as f64 / 1000.0 }, (sure as f64 / 1000.0).min(15.0))
}
/// (imleç şu an yanıyor mu, kaç sn sonra değişecek). Süre dolunca sabit yanar: açık bırakılan kutu boşta hiç çizim yaptırmaz.
fn yanip_sonme(gecen: f64, (ara, sure): (f64, f64)) -> (bool, Option<f64>) {
    if ara == 0.0 || gecen >= sure { return (true, None) }
    (gecen % (2.0 * ara) < ara, Some((ara - gecen % ara).min(sure - gecen)))
}

fn u16_say(s: &str) -> u32 { s.chars().map(|c| c.len_utf16() as u32).sum() }
fn bayt(s: &str, u: u32) -> usize { let mut n = 0; for (i, c) in s.char_indices() { if n >= u { return i } n += c.len_utf16() as u32 } s.len() }

impl Ciz<'_> {
    /// Metin kutusu: yalnız yazıyı, seçimi ve imleci çizer; zemini çağıran çizer. `ipucu` boşken soluk görünür.
    pub fn metin_kutusu(&mut self, id: u64, k: Kutu, s: &mut String, ipucu: &str, y: Yz) -> MetinEtki { self.metin_kutusu_ayrinti(id, k, s, ipucu, y, false) }
    pub fn metin_kutusu_ayrinti(&mut self, id: u64, k: Kutu, s: &mut String, ipucu: &str, y: Yz, parola: bool) -> MetinEtki {
        let e = self.bolge_ayrinti(id, k, Imlec::Yazi, true, ipucu, Rol::Metin);
        let (kare, zaman) = (self.gi.kare, self.zaman);
        let odakta = self.gi.odakta(id);
        let mut m = self.gi.metinler.remove(&id).unwrap_or_default();
        m.son_kare = kare;
        m.sinirla(s);
        if m.hepsini_sec { m.hepsini_sec = false; (m.uc, m.imlec) = (0, s.len()); }
        let islem = !m.tuslar.is_empty() || !m.yazilan.is_empty();
        let degisti = m.uygula(s, parola);
        if islem || e.basti { m.son_etki = zaman }
        let gosterilen = if parola { "\u{25CF}".repeat(s.chars().count()) } else { s.clone() };
        // parola kipinde bayt konumları noktalara çevrilir
        let cevir = |i: usize| if parola { s[..i].chars().count() * '\u{25CF}'.len_utf8() } else { i };
        let geri = |i: usize| if parola { s.char_indices().nth(i / '\u{25CF}'.len_utf8()).map_or(s.len(), |x| x.0) } else { i };
        let (yanar, degisir) = if odakta && self.gi.pencere_odakta { yanip_sonme(zaman - m.son_etki, yanip_sonme_ayari()) } else { (false, None) };
        let y2 = Yz { yatay: Hiza::Bas, dikey: Hiza::Orta, sarma: false, ..y };
        if let Some(l) = duzen(&gosterilen, y2, 100_000.0, k.h) {
            let xy = |b: usize| unsafe { let (mut px, mut py, mut mt) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default()); let _ = l.HitTestTextPosition(u16_say(&gosterilen[..cevir(b)]), false, &mut px, &mut py, &mut mt); (px, mt.top, mt.height) };
            let yerden = |x: f32| unsafe { let (mut son, mut ic, mut mt) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default()); let _ = l.HitTestPoint(x, k.h / 2.0, &mut son, &mut ic, &mut mt); geri(bayt(&gosterilen, mt.textPosition + if son.as_bool() { mt.length } else { 0 })) };
            if e.cift { m.cift_an = zaman; m.uc = kelime(s, sonraki(s, m.imlec).min(s.len()), true); m.imlec = kelime_sonu(s, m.uc) }
            else if e.basti && m.cift_an != 0.0 && zaman - m.cift_an < 0.5 { (m.uc, m.imlec, m.cift_an) = (0, s.len(), 0.0) } // üçüncü tık: hepsi
            else if e.basti { m.imlec = yerden(e.yer.0 - k.x + m.kay); m.uc = m.imlec; }
            // yalnız fare gerçekten sürüklenince: düğme basılıyken çizilen her kare imleci fareye çekerse çift tıkla seçilen kelime tıklanan yere kadar kısalır
            else if e.surukle.is_some() { if let Some(f) = self.fare() { m.imlec = yerden(f.x - k.x + m.kay) } }
            let (ix, iy, ih) = xy(m.imlec);
            // imleç görünür kalsın
            if ix - m.kay > k.w - 2.0 { m.kay = ix - k.w + 2.0 } else if ix < m.kay { m.kay = ix }
            let tam = olc(&gosterilen, y2).0;
            m.kay = m.kay.clamp(0.0, (tam - k.w + 2.0).max(0.0));
            let (a, b) = m.aralik();
            let kay = m.kay;
            let secili = (a != b).then(|| (xy(a).0, xy(b).0));
            if odakta { let k = self.disari(kutu(k.x + ix - kay, k.y + iy, 1.0, ih)); self.gi.imlec_yeri = Some(k) }
            self.icinde(k, |c| {
                if let Some((x1, x2)) = secili { c.dolgu(kutu(k.x + x1 - kay, k.y + iy, x2 - x1, ih), 3.0, Renk { a: if odakta { 0.55 } else { 0.25 }, ..Renk::h(0x3D6FE0) }) }
                if gosterilen.is_empty() { c.yazi(k, ipucu, Yz { renk: super::tema::t().soluk, yatay: Hiza::Bas, ..y }); }
                // çizici kendi düzenini alır: buradaki düzenden imleç yerleri okunurken o çiziliyor olabilir
                else if let Some(l) = duzen(&gosterilen, y2, 100_001.0, k.h) { c.duzen_ciz(n(k.x - kay, k.y), &l, y.renk) }
                if odakta && yanar { c.dolgu(kutu(c.px(k.x + ix - kay), k.y + iy + 1.0, c.ince() * 1.5, ih - 2.0), 0.0, y.renk) }
            });
        }
        if let Some(d) = degisir { self.sonra((d * 1000.0) as u32 + 1) }
        self.gi.metinler.insert(id, m);
        MetinEtki { degisti, odakta }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    fn t(m: &mut MetinDurum, s: &mut String, l: &[(VIRTUAL_KEY, bool, bool)]) { m.tuslar = l.iter().map(|(v, c, sh)| (v.0, *c, *sh)).collect(); m.uygula(s, false); }
    #[test] fn duzenleme() {
        let (mut m, mut s) = (MetinDurum::default(), String::new());
        m.yazilan = "Çiğ köfte".into(); m.uygula(&mut s, false);
        assert_eq!(s, "Çiğ köfte");
        t(&mut m, &mut s, &[(VK_BACK, true, false)]); assert_eq!(s, "Çiğ ");
        t(&mut m, &mut s, &[(VK_LEFT, false, false), (VK_BACK, false, false)]); assert_eq!(s, "Çi ");
        t(&mut m, &mut s, &[(VK_Z, true, false), (VK_Z, true, false)]); assert_eq!(s, "Çiğ köfte");
        t(&mut m, &mut s, &[(VK_Y, true, false)]); assert_eq!(s, "Çiğ ");
        t(&mut m, &mut s, &[(VK_HOME, false, false), (VK_END, false, true)]); assert_eq!(m.aralik(), (0, s.len()));
        m.yazilan = "ş".into(); m.uygula(&mut s, false); assert_eq!(s, "ş");
        t(&mut m, &mut s, &[(VK_RIGHT, false, false), (VK_DELETE, false, false), (VK_BACK, false, false), (VK_BACK, false, false)]); assert_eq!(s, "");
    }
    /// Gerçek kutu: tıkla, yaz, çift ve üçlü tık, parola; her durumda çizim durulur.
    #[test] fn kutu() {
        use crate::cekirdek::{Gorunum, sahne::Sahne, sinama_baslat, t};
        struct S { ad: String, parola: String, bos: String }
        impl Gorunum for S {
            fn ciz(&mut self, c: &mut Ciz) {
                c.dolgu(c.alan, 0.0, t().panel);
                let mut a = c.alan.ic(12.0);
                for (i, (s, ipucu, parola)) in [(&mut self.ad, "Ad", false), (&mut self.parola, "Parola", true), (&mut self.bos, "Ara: dosya, klasör, program", false)].into_iter().enumerate() {
                    let k = a.ust(34.0); a.ust(8.0);
                    c.dolgu(k, 8.0, t().kart);
                    c.metin_kutusu_ayrinti(kimlik(("kutu", i)), k.ic2(10.0, 0.0), s, ipucu, yz(14.0).renk(t().yazi), parola);
                }
            }
        }
        sinama_baslat();
        let s = Sahne::yeni(S { ad: String::new(), parola: String::new(), bos: String::new() }, 320.0, 150.0);
        let (ad, secim) = (|s: &Sahne| s.p.ile::<S, _>(|v, _| v.ad.clone()).unwrap(), |s: &Sahne| s.p.girdi(|g| g.metin_secimi(kimlik(("kutu", 0usize)))).unwrap());
        s.tikla("Ad"); s.yaz("Çiğ köfte 😀 e\u{301}");
        assert_eq!(ad(&s), "Çiğ köfte 😀 e\u{301}");
        assert!(s.durulma().is_some_and(|x| x < 0.5), "yazdıktan sonra durulmuyor");
        // yazarken imleç yanıp söner; dokunulmazsa durur, pencere boşta hiç uyanmaz
        s.t(VK_END); assert!(s.sonraki().is_some_and(|x| x <= 531));
        s.zaman_ileri(4900.0); assert!(s.sonraki().is_some_and(|x| x <= 101), "{:?}", s.sonraki());
        s.zaman_ileri(200.0); assert_eq!(s.sonraki(), None, "odaktaki kutu boşta çizim yaptırıyor");
        s.t(VK_LEFT); s.t(VK_END); assert!(s.sonraki().is_some(), "tuşa basınca yeniden yanıp söner");
        let k = s.bul("Ad").unwrap();
        s.cift_tikla_yer(k.x + 40.0, k.my()); assert_eq!(secim(&s), (6, 12), "çift tık kelimeyi seçer"); // "köfte"
        s.tikla_yer(k.x + 40.0, k.my()); assert_eq!(secim(&s), (0, ad(&s).len()), "üçüncü tık hepsini seçer");
        s.kaydet(std::path::Path::new("target/sinama/cekirdek-metin/secili.png"), None);
        // seçim kutunun dışına sürüklenir: çökmez, uca kadar seçer
        s.surukle((k.x + 2.0, k.my()), (k.x + 900.0, k.my() + 300.0)); assert_eq!(secim(&s), (0, ad(&s).len()));
        s.tus(VK_A, true, false, false); s.yaz("x"); assert_eq!(ad(&s), "x");
        s.t(VK_BACK); s.t(VK_BACK); s.t(VK_LEFT); s.t(VK_DELETE); assert_eq!(ad(&s), "");
        // parola: nokta görünür, kopyalanmaz, geri alma geçmişi tutulmaz
        s.tikla("Parola"); s.yaz("gizli şifre"); s.tus(VK_A, true, false, false); s.tus(VK_C, true, false, false); s.durul();
        assert_ne!(pano::yazi_al().as_deref(), Some("gizli şifre"), "parola panoya gitti");
        assert!(s.p.girdi(|g| g.metinler[&kimlik(("kutu", 1usize))].gecmis.is_empty()).unwrap(), "parola geçmişte tutuldu");
        assert!(s.durulma().is_some_and(|x| x < 0.5));
        s.kaydet(std::path::Path::new("target/sinama/cekirdek-metin/parola.png"), None);
    }
    /// Birleşik harf, ten renkli ve çok parçalı emoji, bayrak: ok tuşu ve silme tek vuruşta bütününü geçer.
    #[test] fn birlesik_harfler() {
        for h in ["u\u{308}", "👍🏽", "👨\u{200D}👩\u{200D}👧", "❤\u{FE0F}", "🇹🇷", "ş"] {
            let s = format!("a{h}🇩🇪b"); let son = 1 + h.len();
            assert_eq!((sonraki(&s, 1), onceki(&s, son)), (son, 1), "{h}");
            let (mut m, mut y) = (MetinDurum { imlec: son, uc: son, ..Default::default() }, s.clone());
            t(&mut m, &mut y, &[(VK_BACK, false, false)]); assert_eq!(y, "a🇩🇪b");
            let (mut m, mut y) = (MetinDurum { imlec: 1, uc: 1, ..Default::default() }, s);
            t(&mut m, &mut y, &[(VK_DELETE, false, false)]); assert_eq!(y, "a🇩🇪b");
        }
        assert_eq!((onceki("\u{301}", 2), sonraki("\u{301}", 0), onceki("", 0), sonraki("", 0)), (0, 2, 0, 0));
        assert_eq!(kelime("bu\u{308}yu\u{308}k ev", 0, false), 10, "ayrık ü kelimeyi bölmez");
        assert_eq!((kelime("bir bu\u{308}yu\u{308}k", 13, true), kelime_sonu("u\u{308}c ev", 0)), (4, 4));
    }
    #[test] fn sinir_ve_yapistirma() {
        let (mut m, mut s) = (MetinDurum::default(), "ab".to_string());
        (m.imlec, m.uc) = (2, 2);
        m.yazilan = "ğ".repeat(40_000); m.uygula(&mut s, false);
        assert!(s.len() <= EN_COK && s.len() > EN_COK - 4 && s.is_char_boundary(s.len()), "{}", s.len());
        m.yazilan = "x".into(); assert!(!m.uygula(&mut s, false), "dolu kutuya yazılmaz");
        // seçim varken yer açılır
        (m.uc, m.imlec) = (0, s.len()); m.yazilan = "yeni".into(); m.uygula(&mut s, false); assert_eq!(s, "yeni");
        assert_eq!(kirp("aş", 2), "a");
        let mut g = Girdi::default();
        g.metinler.insert(5, MetinDurum::default()); g.odak = 5;
        g.metne_yapistir("bir\r\niki\tüç\0dört\u{7}\r\n");
        assert_eq!(g.metinler[&5].yazilan, "bir iki üçdört");
        g.metne_yapistir(&"a".repeat(5_000_000)); assert!(g.metinler[&5].yazilan.len() <= EN_COK + 20);
    }
    #[test] fn imlec_yanip_sonmesi() {
        let a = (0.5, 5.0);
        assert_eq!([yanip_sonme(0.0, a), yanip_sonme(0.75, a), yanip_sonme(4.75, a)], [(true, Some(0.5)), (false, Some(0.25)), (false, Some(0.25))]);
        assert_eq!([yanip_sonme(5.0, a), yanip_sonme(0.7, (0.0, 5.0))], [(true, None), (true, None)], "süre doldu / Windows'ta yanıp sönme kapalı: imleç görünür kalır");
        let g = yanip_sonme_ayari(); assert!(g.0 >= 0.0 && g.1 <= 15.0);
    }
    #[test] fn donusum() { let s = "aş😀b"; assert_eq!(u16_say(s), 5); assert_eq!(bayt(s, 4), 7); assert_eq!(bayt(s, 99), s.len()); assert_eq!(kelime("bir iki", 0, false), 4); assert_eq!(kelime("bir iki", 7, true), 4); assert_eq!(kelime_sonu("köfte 😀 e", 0), 6); assert_eq!(kelime_sonu("a, b", 1), 2); assert_eq!(kelime_sonu("ab", 2), 2); }
}
