//! Yan panel: yerler. Sürücülerin doluluğu, adın altındaki ince çizgidir.
use super::{bicim, gezgin::*, ust::*, yol};
use crate::{cekirdek::*, sistem::tek};

pub const YAN: f32 = 224.0;
const SIK: usize = 4;
struct Oge { ad: String, yol: String, simge: Simge, ek: String, dolu: Option<f32> }

impl Gezgin {
    pub fn yan_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        let p = c.p.clone();
        let o = |ad: &str, y: &str, s: Simge| Oge { ad: ad.into(), yol: y.into(), simge: s, ek: String::new(), dolu: None };
        let r = &self.yerler;
        let sik: Vec<Oge> = r.sik.iter().filter(|y| !r.sik_yok.contains(y)).map(|y| o(yol::ad(y), y, if yol::sanal(y) { yer_simgesi(y) } else { simge::YILDIZ })).collect();
        let gruplar: Vec<(&str, Vec<Oge>)> = vec![
            ("", vec![o("Bu bilgisayar", yol::PC, simge::EKRAN), o("Ağ", yol::AG, simge::AG)]),
            ("Hızlı erişim", r.hizli.iter().map(|(a, y, s)| o(a, y, *s)).collect()),
            ("Sürücüler", r.suruculer.iter().map(|s| Oge { ek: if s.hazir { format!("{} boş", bicim::kisa_boyut(s.bos)) } else { String::new() }, dolu: s.dolu(), ..o(&s.ad(), &s.yol, if s.ag { simge::SUNUCU } else { simge::DISK }) }).collect()),
            ("Ağ yerleri", r.ag.iter().map(|(a, y, _)| o(a, y, if yol::ftp(y) || yol::sunucu(y) { simge::SUNUCU } else { simge::KLASOR })).collect()),
            ("Sık kullanılanlar", sik),
        ];
        let sik_bos = gruplar[SIK].1.is_empty();
        let mut a = k;
        let alt = a.alt(DURUM);
        self.hedefler.push((a, Hedef::Sik, kimlik("sik-alan")));
        let boyu = |x: &Oge| if x.dolu.is_some() { 41.0 } else { 31.0 };
        let bas_h = |i: usize, bos: bool| if bos && i != SIK { 0.0 } else if i == 0 { 6.0 } else { 34.0 };
        let boy: f32 = gruplar.iter().enumerate().map(|(i, g)| bas_h(i, g.1.is_empty()) + g.1.iter().map(boyu).sum::<f32>()).sum::<f32>() + if sik_bos { 31.0 } else { 0.0 } + 8.0;
        let simdiki = self.yer().hedef().to_string();
        let (mut git, mut menu) = (None, None);
        c.kaydir(kimlik("yan"), a, boy, |c, of| {
            let mut y = a.y - of;
            for (gi, (baslik, l)) in gruplar.iter().enumerate() {
                let h = bas_h(gi, l.is_empty());
                if gi > 0 && h > 0.0 { c.yazi(kutu(a.x + 20.0, y + 10.0, a.w - 32.0, 22.0), baslik, yz(12.0).kalin(600).renk(t.soluk.alfa(0.85))); }
                if gi == SIK { self.hedefler.push((kutu(a.x, y, a.w, h + if sik_bos { 31.0 } else { 0.0 }), Hedef::Sik, kimlik("sik-alan"))) }
                y += h;
                if gi == SIK && sik_bos { c.yazi(kutu(a.x + 20.0, y, a.w - 32.0, 30.0), "Eklemek için buraya klasör bırak", yz(12.0).renk(t.soluk.alfa(0.8))); }
                for x in l {
                    let s = kutu(a.x + 8.0, y, a.w - 16.0, boyu(x) - 1.0);
                    y += boyu(x);
                    if s.alt_y() < a.y || s.y > a.alt_y() { continue }
                    let e = c.bolge_ayrinti(kimlik(("yan", gi, &x.yol)), s, Imlec::El, true, &x.ad, Rol::Liste);
                    self.hedefler.push((s.kesisim(&a), Hedef::Klasor(x.yol.clone()), e.kimlik));
                    let secili = yol::ayni(&x.yol, &simdiki);
                    let g = c.gec(kimlik(("yan-g", gi, &x.yol)), e.uzerinde && !secili || self.ustunde.is_some_and(|u| u.0 == e.kimlik));
                    if secili { c.dolgu(s, 8.0, t.secili) }
                    c.dolgu(s, 8.0, t.uzeri.alfa(g));
                    let mut b = s.ic2(12.0, 0.0);
                    if x.dolu.is_some() { b.h = 31.0 }
                    c.simge(b.sol(17.0).ortala(17.0, 17.0), x.simge, if secili { t.yazi } else { t.soluk });
                    b.sol(11.0);
                    if !x.ek.is_empty() { let w = olc(&x.ek, yz(12.0)).0; c.yazi(b.sag(w), &x.ek, yz(12.0).sona().renk(t.soluk)); b.sag(8.0); }
                    c.yazi(b, &x.ad, yz(13.0).kalin(if secili { 600 } else { 400 }).renk(t.yazi));
                    if let Some(d) = x.dolu {
                        let l = kutu(s.x + 40.0, s.y + 31.0, s.w - 52.0, 2.0);
                        c.dolgu(l, 1.0, t.secili);
                        c.dolgu(Kutu { w: (l.w * d).max(2.0), ..l }, 1.0, if d > 0.9 { t.uyari } else { t.yazi.alfa(0.55) });
                    }
                    if !x.yol.starts_with("wbd:") { c.ipucu(&e, &if x.dolu.is_some() { format!("{}  ·  {}", x.yol, x.ek) } else { x.yol.clone() }) }
                    bilesen::halka(c, &e, 8.0);
                    if e.tik && !secili { git = Some(x.yol.clone()) }
                    if e.orta { menu = Some((x.yol.clone(), true)) }
                    if e.sag { menu = Some((x.yol.clone(), false)) }
                }
            }
        });
        if let Some(y) = git { self.git(y, &p) }
        match menu { Some((y, true)) => p.posta::<Gezgin>().gonder(move |g, p| g.sekme_ac(y, p)), Some((y, false)) => self.yan_menu(y).ac_farede(&p), None => {} }
        // ayarlar: durum satırıyla aynı hizada
        let s = alt.ic2(8.0, 2.0);
        let e = c.bolge_ayrinti(kimlik("ayarlar"), s, Imlec::El, true, "Ayarlar", Rol::Dugme);
        let g = c.gec(kimlik("ayarlar-g"), e.uzerinde);
        c.dolgu(s, 8.0, t.uzeri.alfa(g));
        let mut b = s.ic2(12.0, 0.0);
        c.simge(b.sol(17.0).ortala(17.0, 17.0), simge::AYAR, t.soluk); b.sol(11.0);
        c.yazi(b, "Ayarlar", yz(13.0).renk(t.soluk.karis(t.yazi, g)));
        c.ipucu(&e, "Win Bar Desktop ayarları");
        bilesen::halka(c, &e, 8.0);
        // çalışan kabuk varsa pencere onundur: görev çubuğu, açılış gibi ayarları o yürütür
        if e.tik { is_sonra(|| tek::gonder_esz("kabuk", &["ayarlar".into()]), |oldu| if !oldu { crate::ayar_pencere::ac() }) }
    }
}
