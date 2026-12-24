//! Kullandıkça öğrenme: ne kadar sık ve ne kadar yakında açıldı. Yalnız başlatıcıdan açılan uygulama, araç ve ayar sayfaları sayılır.
use std::collections::HashMap;

pub const DOSYA: &str = "kullanim.txt";
const EN_COK: usize = 500;
#[derive(Default)]
pub struct Kullanim { m: HashMap<String, (u32, i64)> }
impl Kullanim {
    /// Satır: `yol<TAB>kaç kez<TAB>son (unix)`. Bozuk satır atlanır.
    pub fn oku(m: &str) -> Kullanim { Kullanim { m: m.lines().filter_map(|s| { let mut p = s.rsplitn(3, '\t'); let (t, n, y) = (p.next()?.trim().parse().ok()?, p.next()?.parse().ok()?, p.next()?); (!y.is_empty()).then(|| (y.to_string(), (n, t))) }).collect() } }
    pub fn yollar(&self) -> impl Iterator<Item = &str> { self.m.keys().map(String::as_str) }
    pub fn yaz(&self) -> String { let mut l: Vec<_> = self.m.iter().collect(); l.sort(); l.iter().map(|(y, (n, t))| format!("{y}\t{n}\t{t}\r\n")).collect() }
    pub fn say(&mut self, yol: &str, simdi: i64) {
        let e = self.m.entry(yol.into()).or_default();
        *e = (e.0.saturating_add(1), simdi);
        if self.m.len() > EN_COK { if let Some(k) = self.m.iter().min_by(|a, b| Self::puanla(*a.1, simdi).total_cmp(&Self::puanla(*b.1, simdi))).map(|x| x.0.clone()) { self.m.remove(&k); } }
    }
    /// 0-70: bugün bir kez açılan 20 eder; üç günde yarılanır. Kademeyi değil, kademe içindeki sırayı etkiler.
    pub fn puan(&self, yol: &str, simdi: i64) -> i32 { self.m.get(yol).map_or(0, |e| Self::puanla(*e, simdi).round() as i32) }
    fn puanla((n, t): (u32, i64), simdi: i64) -> f32 { let gun = (simdi - t).max(0) as f32 / 86_400.0; (0.5f32.powf(gun / 3.0) * (10.0 + 10.0 * (n as f32 + 1.0).log2())).clamp(0.0, 70.0) }
}
#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn ogrenir_ve_unutur() {
        let mut k = Kullanim::default();
        k.say("a", 0); assert_eq!(k.puan("a", 0), 20); assert_eq!(k.puan("a", 3 * 86_400), 10); assert_eq!(k.puan("a", -500), 20); assert_eq!(k.puan("b", 0), 0);
        for _ in 0..500 { k.say("a", 0) } assert_eq!(k.puan("a", 0), 70);
        for i in 0..600 { k.say(&format!("x{i}"), 10) } assert!(k.m.len() <= EN_COK); assert!(k.puan("a", 10) > 60);
    }
    #[test] fn dosya() {
        let mut k = Kullanim::default(); k.say("shell:AppsFolder\\A b", 7); k.say("wbd:dosya", 9); k.say("wbd:dosya", 9);
        let m = k.yaz(); assert_eq!(Kullanim::oku(&m).yaz(), m);
        assert_eq!(Kullanim::oku("bozuk\nx\ty\tz\n\t1\t2\niyi\t3\t4").m.len(), 1);
    }
}
