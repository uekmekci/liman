//! Metin önizlemesi: kodlamayı tanır, yalnız görünen satırları yerleştirir; seçilir ve kopyalanır.
use crate::cekirdek::*;
use std::{io::Read, path::Path};
use windows::Win32::Globalization::*;

const EN_COK: u64 = 2 << 20;
const PARCA: usize = 2000;
#[derive(Default)]
pub struct MetinGor { pub satirlar: Vec<String>, pub kesildi: bool, en_uzun: usize, uc: Option<((usize, usize), (usize, usize))> }
pub fn metin_id() -> u64 { kimlik("oniz-metin") }

/// İmine, yoksa UTF-8'e, o da değilse Windows'un kod sayfasına göre çözer. İkili dosyada None.
pub fn coz(v: &[u8]) -> Option<String> {
    let u16l = |v: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&v.chunks_exact(2).map(|x| f([x[0], x[1]])).collect::<Vec<_>>());
    if let Some(v) = v.strip_prefix(&[0xFF, 0xFE]) { return Some(u16l(v, u16::from_le_bytes)) }
    if let Some(v) = v.strip_prefix(&[0xFE, 0xFF]) { return Some(u16l(v, u16::from_be_bytes)) }
    if v.contains(&0) { return None }
    let v = v.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(v);
    match std::str::from_utf8(v) {
        Ok(s) => Some(s.into()),
        Err(h) if h.error_len().is_none() => Some(String::from_utf8_lossy(&v[..h.valid_up_to()]).into()), // sonda yarım kalan karakter
        Err(_) => unsafe { let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), v, None); let mut b = vec![0u16; n.max(0) as usize]; MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), v, Some(&mut b)); Some(String::from_utf16_lossy(&b)) },
    }
}
pub fn oku_esz(y: &Path, en_cok: u64) -> Option<Vec<u8>> { let mut v = Vec::new(); std::fs::File::open(y).ok()?.take(en_cok).read_to_end(&mut v).ok()?; Some(v) }

impl MetinGor {
    pub fn esz(y: &Path) -> Option<MetinGor> {
        let v = oku_esz(y, EN_COK + 1)?;
        let kesildi = v.len() as u64 > EN_COK;
        Some(MetinGor::yeni(&coz(&v[..v.len().min(EN_COK as usize)])?, kesildi))
    }
    pub fn yeni(m: &str, kesildi: bool) -> MetinGor {
        let mut l: Vec<String> = Vec::new();
        for s in m.split('\n') {
            let s = s.trim_end_matches('\r').replace('\t', "    ");
            if s.len() <= PARCA { l.push(s); continue }
            let c: Vec<char> = s.chars().collect(); // tek satırlık dev dosya: yerleşimi pahalı olmasın
            l.extend(c.chunks(PARCA).map(|p| p.iter().collect()));
        }
        MetinGor { en_uzun: l.iter().map(|s| s.chars().count()).max().unwrap_or(0), satirlar: l, kesildi, uc: None }
    }
    pub fn hepsini_sec(&mut self) { let n = self.satirlar.len() - 1; self.uc = Some(((0, 0), (n, self.satirlar[n].chars().count()))) }
    pub fn secili(&self) -> Option<String> {
        let (a, b) = self.aralik()?;
        let dilim = |i: usize, x: usize, y: usize| self.satirlar[i].chars().skip(x).take(y.saturating_sub(x)).collect::<String>();
        Some((a.0..=b.0).map(|i| dilim(i, if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 } else { usize::MAX })).collect::<Vec<_>>().join("\r\n"))
    }
    fn aralik(&self) -> Option<((usize, usize), (usize, usize))> { let (a, b) = self.uc?; (a != b).then(|| (a.min(b), a.max(b))) }
    pub fn ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        const SAT: f32 = 17.0;
        let y = yz(12.0).kod().renk(t.yazi.alfa(0.9));
        // kestirme: sabit genişlikli yazı varsayılır; Çince gibi çift enli harflerde seçim kayar, istenirse satır başına ölçülmeli
        let en = olc(&"0".repeat(100), y).0 / 100.0;
        let e = c.bolge_ayrinti(metin_id(), k, Imlec::Yazi, true, "Metin önizlemesi", Rol::Metin);
        let ic = k.ic2(12.0, 10.0);
        let (n, w) = (self.satirlar.len() + self.kesildi as usize, self.en_uzun as f32 * en + 8.0);
        c.kaydir(kimlik("oniz-dikey"), kutu(k.x, ic.y, k.w, ic.h), n as f32 * SAT, |c, oy| c.kaydir_yatay(kimlik("oniz-yatay"), kutu(ic.x, ic.y, ic.w, ic.h), w, |c, ox| {
            let yer = |x: f32, y: f32, s: &MetinGor| { let i = (((y - ic.y + oy) / SAT).max(0.0) as usize).min(s.satirlar.len() - 1); (i, (((x - ic.x + ox) / en).round().max(0.0) as usize).min(s.satirlar[i].chars().count())) };
            if e.basti { let b = yer(e.yer.0, e.yer.1, self); self.uc = Some((b, b)) }
            else if e.surukle.is_some() { if let (Some(f), Some((a, _))) = (c.fare(), self.uc) { self.uc = Some((a, yer(f.x, f.y, self))) } }
            let sec = self.aralik();
            for i in (oy / SAT) as usize..((oy + ic.h) / SAT).ceil() as usize {
                let s = kutu(ic.x - ox, ic.y + i as f32 * SAT - oy, w.max(ic.w), SAT);
                let Some(m) = self.satirlar.get(i) else { if i < n { c.yazi(s, "… devamı için dosyayı aç", yz(12.0).renk(t.soluk)); } break };
                if let Some((a, b)) = sec.filter(|(a, b)| i >= a.0 && i <= b.0) {
                    let (x, z) = (if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 } else { m.chars().count() + 1 });
                    c.dolgu(kutu(s.x + x as f32 * en, s.y, (z - x) as f32 * en, SAT), 0.0, Renk::h(0x3D6FE0).alfa(0.5));
                }
                c.yazi(s, m, y);
            }
        }));
    }
}

/// İçerik aramasında bulunan ilk satır: "12: metin". Dosya bu arada değiştiyse None.
pub fn alinti_esz(y: &Path, aranan: &str) -> Option<String> {
    let m = coz(&oku_esz(y, 20 << 20)?)?;
    let a = super::bicim::Aranan::yeni(aranan);
    m.lines().enumerate().find(|(_, s)| a.yeri(s).is_some()).map(|(i, s)| { let s = s.trim(); let k: String = s.chars().take(90).collect(); format!("{}: {k}{}", i + 1, if k.len() < s.len() { "…" } else { "" }) })
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::dosya::tara::sinama::klasor;
    #[test] fn kodlamalar() {
        assert_eq!(coz("ışık".as_bytes()).as_deref(), Some("ışık")); assert_eq!(coz(b"\xEF\xBB\xBFa").as_deref(), Some("a"));
        assert_eq!(coz(b"\xFF\xFEa\0\x5F\x01").as_deref(), Some("aş")); assert_eq!(coz(b"\xFE\xFF\0a").as_deref(), Some("a"));
        assert_eq!(coz(b"a\0b"), None); assert_eq!(coz(&"aş".as_bytes()[..2]).as_deref(), Some("a")); assert_eq!(coz(b"\xFDx yz").map(|s| s.chars().count()), Some(5));
    }
    #[test] fn alinti() {
        let k = klasor("alinti");
        std::fs::write(k.join("a.txt"), "alfa\nBeta gamma\n").unwrap(); std::fs::write(k.join("b"), b"gamma\0").unwrap(); std::fs::write(k.join("c"), "x".repeat(200)).unwrap();
        assert_eq!(alinti_esz(&k.join("a.txt"), "GAMMA").as_deref(), Some("2: Beta gamma")); assert_eq!(alinti_esz(&k.join("a.txt"), "delta"), None); assert_eq!(alinti_esz(&k.join("b"), "gamma"), None);
        assert_eq!(alinti_esz(&k.join("c"), "xx").map(|s| s.chars().count()), Some(3 + 90 + 1));
    }
    #[test] fn secim() {
        let mut m = MetinGor::yeni("bir\r\niki\tüç\n", false);
        assert_eq!(m.satirlar, ["bir", "iki    üç", ""]);
        m.uc = Some(((1, 3), (0, 1))); assert_eq!(m.secili().as_deref(), Some("ir\r\niki")); m.hepsini_sec(); assert_eq!(m.secili().as_deref(), Some("bir\r\niki    üç\r\n"));
        assert_eq!(MetinGor::yeni(&"a".repeat(5000), false).satirlar.len(), 3);
    }
}
