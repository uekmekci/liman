//! Küçük JSON okuyucu: hava servislerinin yanıtları için. Olmayan alan `Yok` verir, çağıran zincirleyerek iner.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Yok, Mantik(bool), Sayi(f64), Yazi(String), Dizi(Vec<J>), Nesne(Vec<(String, J)>) }
impl J {
    pub fn coz(m: &str) -> Option<J> { let mut o = Oku { m, i: 0 }; let j = o.deger(0)?; o.bosluk(); (o.i == m.len()).then_some(j) }
    pub fn al(&self, ad: &str) -> &J { if let J::Nesne(l) = self { if let Some(x) = l.iter().find(|x| x.0 == ad) { return &x.1 } } &J::Yok }
    pub fn ogesi(&self, i: usize) -> &J { if let J::Dizi(l) = self { l.get(i).unwrap_or(&J::Yok) } else { &J::Yok } }
    pub fn boy(&self) -> usize { if let J::Dizi(l) = self { l.len() } else { 0 } }
    pub fn sayi(&self) -> Option<f64> { if let J::Sayi(v) = self { Some(*v) } else { None } }
    pub fn yazi(&self) -> Option<&str> { if let J::Yazi(s) = self { Some(s) } else { None } }
}
struct Oku<'a> { m: &'a str, i: usize }
impl Oku<'_> {
    fn bak(&self) -> u8 { self.m.as_bytes().get(self.i).copied().unwrap_or(0) }
    fn bosluk(&mut self) { while matches!(self.bak(), b' ' | b'\n' | b'\r' | b'\t') { self.i += 1 } }
    fn gec(&mut self, s: &str) -> Option<()> { self.m[self.i..].starts_with(s).then(|| self.i += s.len()) }
    fn deger(&mut self, derin: u32) -> Option<J> {
        if derin > 32 { return None }
        self.bosluk();
        match self.bak() {
            b'{' => { let mut l = vec![]; self.i += 1; self.bosluk(); if self.gec("}").is_some() { return Some(J::Nesne(l)) } loop { self.bosluk(); let k = self.dizgi()?; self.bosluk(); self.gec(":")?; l.push((k, self.deger(derin + 1)?)); self.bosluk(); if self.gec("}").is_some() { return Some(J::Nesne(l)) } self.gec(",")? } }
            b'[' => { let mut l = vec![]; self.i += 1; self.bosluk(); if self.gec("]").is_some() { return Some(J::Dizi(l)) } loop { l.push(self.deger(derin + 1)?); self.bosluk(); if self.gec("]").is_some() { return Some(J::Dizi(l)) } self.gec(",")? } }
            b'"' => Some(J::Yazi(self.dizgi()?)),
            b't' => self.gec("true").map(|_| J::Mantik(true)), b'f' => self.gec("false").map(|_| J::Mantik(false)), b'n' => self.gec("null").map(|_| J::Yok),
            _ => { let b = self.i; while matches!(self.bak(), b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1 } self.m[b..self.i].parse().ok().map(J::Sayi) }
        }
    }
    fn dizgi(&mut self) -> Option<String> {
        self.gec("\"")?;
        let mut s = String::new();
        loop {
            let k = self.m[self.i..].chars().next()?;
            self.i += k.len_utf8();
            match k {
                '"' => return Some(s),
                '\\' => { let k = self.bak() as char; self.i += k.is_ascii() as usize; s.push(match k { 'n' => '\n', 't' => '\t', 'r' => '\r', 'b' => '\u{8}', 'f' => '\u{c}', '"' | '\\' | '/' => k, 'u' => { let mut u = vec![self.onalti()?]; if (0xD800..0xDC00).contains(&u[0]) { self.gec("\\u")?; u.push(self.onalti()?) } char::decode_utf16(u).next()?.ok()? } _ => return None }) }
                _ => s.push(k),
            }
        }
    }
    fn onalti(&mut self) -> Option<u16> { let v = u16::from_str_radix(self.m.get(self.i..self.i + 4)?, 16).ok()?; self.i += 4; Some(v) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn okur() {
        let j = J::coz(r#" {"a":[1, -2.5e1,null,true],"b":{"ad":"\u0130zmir \"\ud83d\ude00\" ğ"}, "c":[] } "#).unwrap();
        assert_eq!((j.al("a").boy(), j.al("a").ogesi(1).sayi(), j.al("a").ogesi(2), j.al("a").ogesi(9), j.al("yok").al("yok").sayi()), (4, Some(-25.0), &J::Yok, &J::Yok, None));
        assert_eq!(j.al("b").al("ad").yazi(), Some("İzmir \"😀\" ğ"));
        for m in ["", "{", "[1,", "{\"a\"}", "[1 2]", "\"a", "\"\\x\"", "\"\\u12\"", "\"\\ud83d\"", "tru", "1 2", "{\"a\":}", "\"\\"] { assert_eq!(J::coz(m), None, "{m}") }
        assert_eq!(J::coz(&"[".repeat(5000)), None, "derinlik sınırı");
    }
}
