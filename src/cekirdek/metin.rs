//! Tek satırlık metin kutusu: imleç, seçim, pano, geri al, kelime atlama, parola gizleme.
use super::{ciz::*, girdi::*, pano, tur::*};
use windows::Win32::{Graphics::DirectWrite::*, UI::Input::KeyboardAndMouse::*};
use windows::core::BOOL;

#[derive(Default)]
pub struct MetinDurum {
    /// Bayt konumları (karakter sınırında): imleç ve seçimin öbür ucu.
    imlec: usize, uc: usize,
    kay: f32,
    tuslar: Vec<(u16, bool, bool)>, yazilan: String,
    gecmis: Vec<(String, usize)>, ileri: Vec<(String, usize)>,
    son_kare: u64, son_etki: f64, hepsini_sec: bool,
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
    pub(super) fn metne_yapistir(&mut self, s: &str) { if let Some(m) = self.metin_odakta() { m.yazilan.push_str(s.trim_end_matches(['\r', '\n'])); m.yazilan = m.yazilan.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ") } }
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

fn onceki(s: &str, i: usize) -> usize { s[..i].char_indices().next_back().map_or(0, |(k, _)| k) }
fn sonraki(s: &str, i: usize) -> usize { s[i..].chars().next().map_or(i, |c| i + c.len_utf8()) }
fn kelime(s: &str, mut i: usize, geri: bool) -> usize {
    let harf = |c: char| c.is_alphanumeric() || c == '_';
    if geri {
        while i > 0 && !s[..i].chars().next_back().is_some_and(harf) { i = onceki(s, i) }
        while i > 0 && s[..i].chars().next_back().is_some_and(harf) { i = onceki(s, i) }
    } else {
        while i < s.len() && s[i..].chars().next().is_some_and(harf) { i = sonraki(s, i) }
        while i < s.len() && !s[i..].chars().next().is_some_and(harf) { i = sonraki(s, i) }
    }
    i
}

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
        if !self.yazilan.is_empty() { self.kaydet(s); let y = std::mem::take(&mut self.yazilan); self.yerine(s, &y) }
        *s != eski
    }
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
        let y2 = Yz { yatay: Hiza::Bas, dikey: Hiza::Orta, sarma: false, ..y };
        if let Some(l) = duzen(&gosterilen, y2, 100_000.0, k.h) {
            let xy = |b: usize| unsafe { let (mut px, mut py, mut mt) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default()); let _ = l.HitTestTextPosition(u16_say(&gosterilen[..cevir(b)]), false, &mut px, &mut py, &mut mt); (px, mt.top, mt.height) };
            let yerden = |x: f32| unsafe { let (mut son, mut ic, mut mt) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default()); let _ = l.HitTestPoint(x, k.h / 2.0, &mut son, &mut ic, &mut mt); geri(bayt(&gosterilen, mt.textPosition + if son.as_bool() { mt.length } else { 0 })) };
            if e.cift { m.uc = kelime(s, sonraki(s, m.imlec).min(s.len()), true); m.imlec = kelime(s, m.uc, false); while m.imlec > m.uc && s[..m.imlec].ends_with(' ') { m.imlec -= 1 } }
            else if e.basti { m.imlec = yerden(e.yer.0 - k.x + m.kay); m.uc = m.imlec; }
            else if e.basili || e.surukle.is_some() { if let Some(f) = self.fare() { m.imlec = yerden(f.x - k.x + m.kay) } }
            let (ix, iy, ih) = xy(m.imlec);
            // imleç görünür kalsın
            if ix - m.kay > k.w - 2.0 { m.kay = ix - k.w + 2.0 } else if ix < m.kay { m.kay = ix }
            let tam = olc(&gosterilen, y2).0;
            m.kay = m.kay.clamp(0.0, (tam - k.w + 2.0).max(0.0));
            let (a, b) = m.aralik();
            let kay = m.kay;
            let secili = (a != b).then(|| (xy(a).0, xy(b).0));
            // imleç: pencere öndeyken yanıp söner, 15 sn dokunulmazsa sabit kalır (boşta çizim yok)
            let yanar = self.gi.pencere_odakta && (zaman - m.son_etki > 15.0 || (zaman - m.son_etki) % 1.06 < 0.53);
            if odakta { let k = self.disari(kutu(k.x + ix - kay, k.y + iy, 1.0, ih)); self.gi.imlec_yeri = Some(k) }
            self.icinde(k, |c| {
                if let Some((x1, x2)) = secili { c.dolgu(kutu(k.x + x1 - kay, k.y + iy, x2 - x1, ih), 3.0, Renk { a: if odakta { 0.55 } else { 0.25 }, ..Renk::h(0x3D6FE0) }) }
                if gosterilen.is_empty() { c.yazi(k, ipucu, Yz { renk: y.renk.alfa(0.45), yatay: Hiza::Bas, ..y }); }
                // çizici kendi düzenini alır: buradaki düzenden imleç yerleri okunurken o çiziliyor olabilir
                else if let Some(l) = duzen(&gosterilen, y2, 100_001.0, k.h) { c.duzen_ciz(n(k.x - kay, k.y), &l, y.renk) }
                if odakta && yanar { c.dolgu(kutu(c.px(k.x + ix - kay), k.y + iy + 1.0, c.ince() * 1.5, ih - 2.0), 0.0, y.renk) }
            });
        }
        if odakta && self.gi.pencere_odakta && zaman - m.son_etki < 15.0 { self.sonra(530) }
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
    #[test] fn donusum() { let s = "aş😀b"; assert_eq!(u16_say(s), 5); assert_eq!(bayt(s, 4), 7); assert_eq!(bayt(s, 99), s.len()); assert_eq!(kelime("bir iki", 0, false), 4); assert_eq!(kelime("bir iki", 7, true), 4); }
}
