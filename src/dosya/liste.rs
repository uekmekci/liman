//! Dosya listesi: ayrıntılar, karolar, sürücüler. Üçü de aynı ızgaradır (ayrıntılarda tek sütun): seçim, klavye, sürükleme ortaktır.
use super::{bicim, gezgin::*, isler, komut::*, metin_gor, onizleme::{bos_durum, tur_yazi}, simgeler::*, tara::*, ust::*, yol};
use crate::{ayarlar, cekirdek::*, klasor};
use std::sync::Arc;

const SATIR: f32 = 32.0;
const BASLIK: f32 = 30.0;
const KARO: (f32, f32) = (132.0, 158.0);
const SURUCU: (f32, f32) = (300.0, 84.0);
const KENAR: f32 = 10.0;

/// Görünen parçanın geometrisi.
#[derive(Clone, Copy)]
struct Izgara { k: Kutu, sutun: usize, w: f32, h: f32, adet: usize }
impl Izgara {
    fn boy(&self) -> f32 { self.adet.div_ceil(self.sutun) as f32 * self.h + 10.0 }
    fn yer(&self, i: usize, of: f32) -> Kutu { kutu(self.k.x + (i % self.sutun) as f32 * self.w, self.k.y + (i / self.sutun) as f32 * self.h - of, self.w, self.h) }
    /// Ekranda görünen aralık.
    fn gorunen(&self, of: f32) -> std::ops::Range<usize> { let a = (of / self.h).max(0.0) as usize * self.sutun; a.min(self.adet)..(((of + self.k.h) / self.h).ceil() as usize * self.sutun).min(self.adet) }
    /// Çerçeveye (içerik koordinatı) değenler.
    fn icinde(&self, r: Kutu) -> impl Iterator<Item = usize> { let s = *self; let a = ((r.y / s.h).max(0.0) as usize * s.sutun).min(s.adet); let b = (((r.alt_y() / s.h).max(0.0).ceil() as usize) * s.sutun).min(s.adet); (a..b).filter(move |i| { let h = kutu((i % s.sutun) as f32 * s.w, (i / s.sutun) as f32 * s.h, s.w, s.h); !h.kesisim(&r).bos() }) }
}

impl Gezgin {
    pub fn bolmeler_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        if !self.cift { return self.bolme_ciz(c, false, k) }
        let w = ((k.w - 1.0) / 2.0).floor();
        let (a, b) = (kutu(k.x, k.y, w, k.h), kutu(k.x + w + 1.0, k.y, k.w - w - 1.0, k.h));
        self.bolme_ciz(c, false, a);
        self.bolme_ciz(c, true, b);
        c.ayrac_d(k.x + w, k.y + 8.0, k.h - 16.0, t().cizgi);
    }
    fn bolme_ciz(&mut self, c: &mut Ciz, sag: bool, mut k: Kutu) {
        let t = t();
        let p = c.p.clone();
        let etkin = !self.cift || self.sagda == sag;
        if self.cift {
            // iki bölmede her listenin kendi adı ve çizgisi var; etkin olanınki yanar
            let b = k.ust(34.0).ic2(KENAR, 0.0);
            let y = self.bolme(sag).hedef().to_string();
            let e = c.bolge_ayrinti(kimlik(("bolme-ad", sag)), b, Imlec::Ok, false, &format!("Bölme: {}", yol::ad(&y)), Rol::Sekme);
            if e.basti { self.bolme_sec(sag, &p) }
            let mut s = b.ic2(8.0, 0.0);
            c.simge(s.sol(15.0).ortala(15.0, 15.0), yer_simgesi(&y), if etkin { t.yazi } else { t.soluk }); s.sol(8.0);
            c.yazi(s, yol::ad(&y), yz(13.0).kalin(600).renk(if etkin { t.yazi } else { t.soluk }));
            c.ipucu(&e, &y);
            let g = c.gec(kimlik(("bolme-g", sag)), etkin);
            c.dolgu(kutu(b.x, b.alt_y() - 2.0, b.w, 1.5), 0.75, t.cizgi.karis(t.vurgu, g));
        }
        let y = self.bolme(sag);
        let pc = y.hedef() == yol::PC && y.arama.is_none();
        if y.arama.is_none() { self.hedefler.push((k, Hedef::Klasor(y.yol.clone()), liste_id(sag))) }
        // bölmenin boş yeri: seçimi bırakır, çerçeve çeker, çift tık geri götürür
        let e = c.bolge_ayrinti(liste_id(sag), k, Imlec::Ok, true, "Dosya listesi", Rol::Bilgi);
        let sutunlar = if pc || self.karo || self.bolme(sag).hata.is_some() { vec![] } else { let u = k.ust(BASLIK); self.basliklar(c, sag, u.ic2(KENAR, 0.0)) };
        if sutunlar.is_empty() { k.ust(6.0); }
        let y = self.bolme(sag);
        let ic = kutu(k.x + KENAR, k.y, k.w - 2.0 * KENAR, k.h);
        let hucre = if pc { SURUCU } else { KARO };
        let sutun = if pc || self.karo { ((ic.w / hucre.0) as usize).max(1) } else { 1 };
        let iz = Izgara { k: ic, sutun, w: if pc { (ic.w / sutun as f32).min(420.0) } else { ic.w / sutun as f32 }, h: if pc || self.karo { hucre.1 } else { SATIR }, adet: y.gor.len() };
        let id = kimlik(("liste-kay", sag));
        let y = self.bolme_mut(sag);
        y.duzen = (iz.sutun, (ic.h / iz.h) as usize);
        if y.kay_kur { y.kay_kur = false; c.gi.kaydir_kur(id, y.kay) }
        if y.getir { y.getir = false; if let Some(i) = y.odak { let r = iz.yer(i, 0.0); c.gi.kaydir_getir(id, r.y - ic.y, iz.h + 6.0) } }
        let gor = y.gor.clone();
        let (sec, ad_no, odak) = (y.secim.clone(), y.adlanan.as_ref().map(|a| a.no), y.odak);
        let boy = iz.boy();
        let mut olaylar: Vec<(usize, u32, Etki)> = vec![];
        let of = c.kaydir(id, kutu(k.x, k.y, k.w, k.h), boy, |c, of| {
            for i in iz.gorunen(of) {
                let s = &gor[i];
                let h = iz.yer(i, of);
                let e = c.bolge_ayrinti(kimlik(("satir", sag, s.no)), h, Imlec::Ok, false, &s.ad, Rol::Liste);
                if s.klasor { self.hedefler.push((h.kesisim(&k), Hedef::Klasor(s.tam(&self.bolme(sag).yol)), e.kimlik)) }
                let (secili, birak) = (sec.var(s.no), self.ustunde.is_some_and(|u| u.0 == e.kimlik));
                if ad_no != Some(s.no) { olaylar.push((i, s.no, e)) }
                let sf = t.secili.alfa(if etkin { 1.0 } else { 0.6 });
                if iz.sutun == 1 && !pc {
                    if secili {
                        // art arda seçilenler tek levhadır: köşeler yalnız uçlarda
                        let (u, a) = (i > 0 && sec.var(gor[i - 1].no), i + 1 < gor.len() && sec.var(gor[i + 1].no));
                        let l = kutu(h.x, h.y - if u { 10.0 } else { 0.0 }, h.w, h.h + if u { 10.0 } else { 0.0 } + if a { 10.0 } else { 0.0 });
                        c.icinde(h, |c| c.dolgu(l, 8.0, sf));
                    }
                    if e.uzerinde && !secili || birak { c.dolgu(h, 8.0, t.uzeri) }
                } else {
                    let l = h.ic(3.0);
                    if secili { c.dolgu(l, 12.0, sf) }
                    if e.uzerinde && !secili || birak { c.dolgu(l, 12.0, t.uzeri) }
                }
                if odak == Some(i) { self.odak_kutu = h; let ls = c.gi.odakta(liste_id(sag)); if ls && !secili && etkin { c.cerceve(if iz.sutun == 1 { h } else { h.ic(3.0) }, 8.0, t.cizgi.alfa(2.2), 1.0) } }
                if pc { self.surucu_ciz(c, h, s) } else if self.karo { self.karo_ciz(c, sag, h, s, ad_no == Some(s.no)) } else { self.satir_ciz(c, sag, h, s, &sutunlar, ad_no == Some(s.no)) }
            }
            of
        });
        self.bolme_mut(sag).kay = of;
        self.liste_olay(c, sag, &iz, of, e, olaylar);
        self.kement_ciz(c, sag, &iz, of, &e);
        self.bos_yazi(c, sag, k);
    }

    fn liste_olay(&mut self, c: &mut Ciz, sag: bool, iz: &Izgara, of: f32, bos: Etki, l: Vec<(usize, u32, Etki)>) {
        let p = c.p.clone();
        let (ctrl, shift) = self.ekler;
        // geçersiz ad kutudaysa tık yalnız onu hatırlatır
        let dokun = |g: &mut Gezgin| { g.ad_bitir(sag, true, &p); if g.bolme(sag).adlanan.is_some() { return false } g.adres = None; g.bolme_sec(sag, &p); true };
        let mut suruklenecek = false;
        for (i, no, e) in l {
            if (e.basti || e.sag) && !dokun(self) { continue }
            // ad bitince bekleyen değişiklikler işlenmiş, satırlar kaymış olabilir
            let i = if self.bolme(sag).gor.get(i).is_some_and(|s| s.no == no) { i } else if let Some(i) = self.bolme(sag).gor.iter().position(|s| s.no == no) { i } else { continue };
            if e.basti {
                let y = self.bolme_mut(sag);
                // seçili gruba basılınca seçim bırakılana kadar durur: sürüklenebilsin
                if ctrl || shift || !y.secili(i) { y.sec(i, ctrl, shift) }
            }
            if e.tik && !ctrl && !shift && self.bolme(sag).secim.adet() > 1 && !e.cift { self.bolme_mut(sag).yalniz(i) }
            if e.cift && !ctrl && !shift { self.bolme_mut(sag).yalniz(i); let posta = p.posta::<Gezgin>(); posta.gonder(|g, p| g.ac(p)) }
            if e.orta { let y = self.bolme(sag); let s = y.gor[i].clone(); if s.klasor { let t = s.tam(&y.yol); p.posta::<Gezgin>().gonder(move |g, p| { let a = g.aktif; g.sekme_ac(t, p); g.sekme_sec(a, p) }) } }
            if e.sag { if !self.bolme(sag).secili(i) { self.bolme_mut(sag).yalniz(i) } else { self.bolme_mut(sag).odak = Some(i) } self.menu().ac_farede(&p) }
            suruklenecek |= e.surukle.is_some();
        }
        if suruklenecek && !self.surukleniyor && self.bolme(sag).secim.adet() > 0 && !yol::liste(&self.bolme(sag).yol) {
            self.surukleniyor = true;
            let (l, p2) = (self.bolme(sag).secili_yollar(), p.clone());
            kipli(move || { isler::surukle(&p2, l); p2.ile::<Gezgin, _>(|g, _| { g.surukleniyor = false; g.ustunde = None; }); p2.girdi(|g| g.basmayi_birak()); p2.yenile(); });
        }
        if bos.basti && dokun(self) {
            let f = (bos.yer.0 - iz.k.x, bos.yer.1 - iz.k.y + of);
            let y = self.bolme_mut(sag);
            let onceki = if ctrl || shift { y.secim.clone() } else { y.birak(); y.odak = None; Default::default() };
            self.kement = Some(Kement { sag, bas: f, onceki });
        }
        if bos.cift { self.kement = None; if self.yer().geri.is_empty() { self.yukari(&p) } else { self.geri(&p) } }
        if bos.sag && dokun(self) { self.bolme_mut(sag).birak(); self.menu().ac_farede(&p) }
    }
    /// Boş yerden sürükleyince seçim çerçevesi; kenara gelince liste kayar.
    fn kement_ciz(&mut self, c: &mut Ciz, sag: bool, iz: &Izgara, of: f32, e: &Etki) {
        let Some(k) = self.kement.as_ref().filter(|k| k.sag == sag) else { return };
        if e.surukle.is_none() { if !e.basili && !e.basti { self.kement = None } return }
        let Some(f) = c.fare() else { return };
        let (b, s) = (k.bas, (f.x - iz.k.x, f.y - iz.k.y + of));
        let r = kutu(b.0.min(s.0), b.1.min(s.1), (b.0 - s.0).abs().max(1.0), (b.1 - s.1).abs().max(1.0));
        let mut yeni = k.onceki.clone();
        let y = self.bolme_mut(sag);
        for i in iz.icinde(r) { yeni.koy(y.gor[i].no, true) }
        y.secim = yeni;
        y.ozetle();
        let g = kutu(iz.k.x + r.x, iz.k.y + r.y - of, r.w, r.h).kesisim(&kutu(iz.k.x - KENAR, iz.k.y, iz.k.w + 2.0 * KENAR, iz.k.h));
        c.dolgu(g, 4.0, t().vurgu.alfa(0.12));
        c.cerceve(g, 4.0, t().vurgu.alfa(0.7), 1.0);
        let d = if f.y < iz.k.y + 16.0 { f.y - iz.k.y - 16.0 } else if f.y > iz.k.alt_y() - 16.0 { f.y - iz.k.alt_y() + 16.0 } else { 0.0 };
        if d != 0.0 { let en_cok = (iz.boy() - iz.k.h).max(0.0); c.gi.kaydir_kur(kimlik(("liste-kay", sag)), (of + d.clamp(-60.0, 60.0) * c.dt * 14.0).clamp(0.0, en_cok)); c.surdur() }
    }
    fn bos_yazi(&mut self, c: &mut Ciz, sag: bool, k: Kutu) {
        let p = c.p.clone();
        let y = self.bolme(sag);
        if !y.gor.is_empty() { return }
        if let Some(h) = &y.hata {
            let (h, no, yer) = (h.clone(), y.no, y.yol.clone());
            bos_durum(c, k, simge::UYARI, &h);
            if c.dugme(kutu(k.mx() - 70.0, k.y + k.h * 0.42 + 72.0, 140.0, 34.0), Some(simge::YENILE), "Yeniden dene", false).tik { self.yukle(no, yer, super::sekme::Nasil::Ilk, &p) }
            return;
        }
        if let Some(u) = &y.yukleme { if c.zaman - u.bas > 0.3 && !y.hazir { bos_durum(c, k, yer_simgesi(&u.hedef), "Açılıyor…") } else { c.sonra(300) } return }
        if !y.hazir { return }
        let suzulmus = !y.hepsi.is_empty();
        let (s, m) = match &y.arama {
            Some(a) if !a.bitti => { return bos_durum(c, k, simge::ARA, if a.icerik { "Dosyaların içine bakılıyor…" } else { "Alt klasörlerde aranıyor…" }) }
            Some(a) => (simge::ARA, format!("“{}” bu klasörde ve alt klasörlerinde bulunamadı", a.metin)),
            None if suzulmus => (simge::SUZ, format!("Bu klasörde “{}” ile eşleşen bir şey yok", y.suz.trim())),
            None if y.yol == yol::AG => (simge::AG, "Ağda henüz bir yer yok".into()),
            None => (simge::KLASOR_ACIK, "Bu klasör boş".into()),
        };
        let (ara, ag) = (suzulmus && y.arama.is_none() && !yol::liste(&y.yol) && !yol::ftp(&y.yol), y.yol == yol::AG);
        bos_durum(c, k, s, &m);
        let d = kutu(k.mx() - 100.0, k.y + k.h * 0.42 + 64.0, 200.0, 34.0);
        if ara && c.dugme(d, Some(simge::ARA), "Alt klasörlerde ara", false).tik { self.ara(&p) }
        if ag && c.dugme(d, Some(simge::EKLE), "Sunucuya bağlan…", false).tik { self.sunucuya_baglan(&p) }
    }

    /// Sütun başlıkları: tıkla sırala, kenarından tut genişlet, sürükle yer değiştir. Dar bölmede önemsizden başlayarak düşer.
    fn basliklar(&mut self, c: &mut Ciz, sag: bool, k: Kutu) -> Vec<(Sutun, Kutu)> {
        let t = t();
        let p = c.p.clone();
        let mut l: Vec<(Sutun, f32)> = self.sutunlar.clone();
        // içerik aramasında bulunan satıra yer aç
        let icerik = self.bolme(sag).arama.as_ref().is_some_and(|a| a.icerik);
        if icerik { l.retain(|x| x.0 != Sutun::Tarih); if let Some(x) = l.iter_mut().find(|x| x.0 == Sutun::Tur) { x.1 = (k.w * 0.45).max(x.1) } }
        let adi = |s: Sutun| if icerik && s == Sutun::Tur { "Eşleşen satır" } else { sutun_adi(s) };
        for dusen in [Sutun::Tur, Sutun::Tarih, Sutun::Boyut] { if k.w - l.iter().map(|x| x.1).sum::<f32>() < 220.0 { l.retain(|x| x.0 != dusen) } }
        let mut a = k;
        let mut yer: Vec<(Sutun, Kutu)> = l.iter().rev().map(|(s, w)| (*s, a.sag(*w))).collect();
        yer.push((Sutun::Ad, a));
        yer.reverse();
        let sira = self.bolme(sag).sira;
        for (i, (s, b)) in yer.iter().enumerate() {
            let e = c.bolge_ayrinti(kimlik(("sutun", sag, s)), *b, Imlec::Ok, false, &format!("Sırala: {}", adi(*s)), Rol::Dugme);
            let secili = sira.sutun == *s;
            let mut y = b.ic2(8.0, 0.0);
            if *s == Sutun::Ad { y.sol(28.0); }
            let yz_ = yz(12.0).kalin(if secili { 600 } else { 400 }).renk(if secili || e.uzerinde { t.yazi } else { t.soluk });
            let w = olc(adi(*s), yz_).0;
            let sola = *s != Sutun::Boyut;
            c.yazi(y, adi(*s), if sola { yz_ } else { yz_.sona() });
            if secili { c.simge(kutu(if sola { y.x + w + 5.0 } else { y.sag_x() - w - 17.0 }, y.y, 12.0, y.h).ortala(12.0, 12.0), if sira.ters { simge::ALT } else { simge::UST }, t.yazi) }
            if e.tik { self.sirala(sag, *s, &p) }
            // yer değiştirme: komşu sütunun ortasını geçince
            if let (Some(_), Some(f), true) = (e.surukle, c.fare(), i > 0) { if let Some((h, _)) = yer.iter().skip(1).find(|(h, k)| h != s && f.x > k.x && f.x < k.sag_x()) {
                let (x, z) = (self.sutunlar.iter().position(|q| q.0 == *s).unwrap(), self.sutunlar.iter().position(|q| q.0 == *h).unwrap());
                let hk = yer.iter().find(|q| q.0 == *h).unwrap().1;
                if (x < z && f.x > hk.mx()) || (x > z && f.x < hk.mx()) { self.sutunlar.swap(x, z); self.kaydet(&p); c.surdur() }
            } }
            if i > 0 {
                let tut = c.bolge_ayrinti(kimlik(("sutun-en", sag, s)), kutu(b.x - 4.0, b.y, 8.0, b.h), Imlec::YatayBoyut, false, &format!("Sütun genişliği: {}", sutun_adi(*s)), Rol::Kaydirici);
                let g = c.gec(kimlik(("sutun-en-g", sag, s)), tut.uzerinde || tut.surukle.is_some());
                c.ayrac_d(b.x, b.y + 8.0, b.h - 16.0, t.cizgi.alfa(0.6 + 2.0 * g));
                if tut.surukle.is_some() { if let (Some(f), Some(q)) = (c.fare(), self.sutunlar.iter_mut().find(|q| q.0 == *s)) { q.1 = (b.sag_x() - f.x).clamp(56.0, 480.0); c.surdur() } }
                if tut.cift { if let (Some(q), Some(v)) = (self.sutunlar.iter_mut().find(|q| q.0 == *s), super::durum::SUTUNLAR.iter().find(|q| q.0 == *s)) { q.1 = v.1 } }
                if tut.birakti { self.kaydet(&p) }
            }
        }
        yer
    }

    /// İndirilenler, Müzik… klasörünün işareti (kendi çizimimizin üstüne konur).
    pub fn bilinen_simge(&self, tam: &str) -> Option<Simge> { self.yerler.hizli.iter().find(|x| yol::ayni(&x.1, tam)).map(|x| x.2) }
    /// Satırın simgesi; gelmediyse yerini çizgi simge tutar.
    fn simge_ciz(&mut self, c: &mut Ciz, sag: bool, k: Kutu, s: &Satir, opak: f32) {
        let px = basamak(k.w * c.olcek);
        let yer = self.bolme(sag).yol.clone();
        let stil = ayarlar::klasor();
        if stil > 0 && s.klasor { let bilinen = self.bilinen_simge(&s.tam(&yer)); if bilinen.is_some() || self.simgeler.siradan_klasor(s, &yer, px) { klasor::ciz(c, k, stil, false, bilinen, opak); return } }
        match self.simgeler.simge(s, &yer, px) {
            // simge pikseli ekran pikseline bire bir
            Some(r) => { c.resim_sigdir(k, &r, opak); }
            None => c.simge(k.ic(1.0), if s.klasor { yer_simgesi(&s.tam(&yer)) } else { simge::DOSYA }, t().soluk.alfa(opak)),
        }
    }
    fn satir_ciz(&mut self, c: &mut Ciz, sag: bool, h: Kutu, s: &Arc<Satir>, l: &[(Sutun, Kutu)], adlanan: bool) {
        let t = t();
        let opak = if s.oz & GIZLI != 0 { 0.55 } else { 1.0 };
        let soluk = yz(12.0).esit().renk(t.soluk.alfa(opak));
        for (su, b) in l {
            let mut b = kutu(b.x + 8.0, h.y, b.w - 16.0, h.h);
            match su {
                Sutun::Ad => {
                    let ik = b.sol(20.0).ortala(20.0, 20.0);
                    self.simge_ciz(c, sag, ik, s, opak);
                    b.sol(8.0);
                    if adlanan { self.ad_kutusu(c, sag, kutu(b.x - 6.0, h.y + 2.0, b.w + 10.0, h.h - 4.0)); continue }
                    let y = self.bolme(sag);
                    let (ad, suz) = (yol::ad(&s.ad).to_string(), if y.arama.as_ref().is_some_and(|a| !a.icerik) { y.arama.as_ref().map(|a| a.metin.clone()).unwrap_or_default() } else { y.suz.clone() });
                    let w = self.ad_yaz(c, b, &ad, &suz, yz(13.0).renk(t.yazi.alfa(opak)));
                    // aramada bulunan öğenin bulunduğu alt klasör
                    if self.bolme(sag).arama.is_some() { let y = self.bolme(sag); let u = yol::ust(&s.tam(&y.yol)); if u.len() > y.yol.len() { b.sol(w + 12.0); let g = u.get(y.yol.trim_end_matches('\\').len()..).unwrap_or("").trim_start_matches('\\').to_string(); c.yazi(b, &g, yz(12.0).renk(t.soluk.alfa(0.8))); } }
                }
                Sutun::Tarih => { c.yazi(b, &bicim::tarih(s.tarih), soluk); }
                Sutun::Tur => { let m = self.tur_metni(c, sag, s); c.yazi(b, &m, soluk); }
                Sutun::Boyut => if let Some(x) = self.bolme(sag).boyutu(s).filter(|_| !(s.boyut == 0 && yol::sanal(&s.tam(&self.bolme(sag).yol)) && s.klasor)) { c.yazi(b, &bicim::boyut(x), soluk.sona()); },
            }
        }
    }
    /// Adı yazar; süzülen harfler kalın görünür. Genişliğini verir.
    fn ad_yaz(&self, c: &mut Ciz, k: Kutu, ad: &str, suz: &str, y: Yz) -> f32 {
        if let Some((a, b)) = (!suz.trim().is_empty()).then(|| bicim::Aranan::yeni(suz).yeri(ad)).flatten() {
            let x = |i: usize| olc(&ad[..i], y).0;
            let (x1, x2) = (x(a), x(b));
            if x2 < k.w { c.dolgu(kutu(k.x + x1 - 1.0, k.my() - 9.0, x2 - x1 + 2.0, 18.0), 4.0, t().vurgu.alfa(0.28)) }
        }
        c.yazi(k, ad, y)
    }
    /// Tür sütunu; içerik aramasında eşleşen satır (görünen satırlar için arka planda bulunur).
    fn tur_metni(&mut self, c: &mut Ciz, sag: bool, s: &Arc<Satir>) -> String {
        let posta = c.p.posta::<Gezgin>();
        let tam = s.tam(&self.bolme(sag).yol);
        if self.bolme(sag).yol == yol::AG { if let Some(a) = self.yerler.ag.iter().find(|a| !a.2.is_empty() && yol::ayni(&a.1, &tam)) { return a.2.clone() } }
        let y = self.bolme_mut(sag);
        let Some(a) = y.arama.as_ref().filter(|a| a.icerik && !s.klasor) else { return tur_yazi(s, &tam) };
        match y.alinti.get(&s.no) {
            Some(Some(m)) => m.clone(),
            Some(None) => tur_yazi(s, &tam),
            None => {
                if let Some(e) = isler::ek_bilgi(&tam) { y.alinti.insert(s.no, Some(e.clone())); return e } // arama satırı zaten buldu: dosya bir daha okunmaz
                let (no, sno, m) = (y.no, s.no, a.metin.clone());
                y.alinti.insert(sno, None);
                is_yolda(std::path::Path::new(&tam.clone()), move || { if let Some(x) = metin_gor::alinti_esz(std::path::Path::new(&tam), &m) { posta.gonder(move |g, _| if let Some(y) = g.bul(no) { y.alinti.insert(sno, Some(x)); }) } });
                tur_yazi(s, &s.tam(&self.bolme(sag).yol))
            }
        }
    }
    fn ad_kutusu(&mut self, c: &mut Ciz, sag: bool, k: Kutu) {
        let p = c.p.clone();
        let id = kutu_id(AD);
        // odak başka yere gitti: yazılan ad kabul edilir
        if !c.gi.odakta(id) && self.sorular.is_empty() { p.posta::<Gezgin>().gonder(move |g, p| if g.sorular.is_empty() { g.ad_bitir(sag, true, p) }) }
        c.dolgu(k, 6.0, Renk::SIYAH.alfa(0.32));
        c.dolgu(kutu(k.x + 5.0, k.alt_y() - 1.5, k.w - 10.0, 1.5), 0.75, t().vurgu);
        if let Some(a) = &mut self.bolme_mut(sag).adlanan { c.metin_kutusu(id, k.ic2(6.0, 0.0), &mut a.metin, "Ad", yz(13.0).renk(t().yazi)); }
    }
    fn karo_ciz(&mut self, c: &mut Ciz, sag: bool, h: Kutu, s: &Arc<Satir>, adlanan: bool) {
        let t = t();
        let opak = if s.oz & GIZLI != 0 { 0.55 } else { 1.0 };
        let r = kutu(h.mx() - 48.0, h.y + 12.0, 96.0, 96.0);
        let yer = self.bolme(sag).yol.clone();
        let px = (96.0 * c.olcek).round() as u32;
        match self.simgeler.kucuk(s, &yer, px) {
            Some(k) => { let o = (r.w * c.olcek / k.en as f32).min(r.h * c.olcek / k.boy as f32).min(1.0); let b = c.px_kutu(r.ortala(k.en as f32 * o / c.olcek, k.boy as f32 * o / c.olcek)); let b = Kutu { y: c.px(r.alt_y() - b.h), ..b }; if b.w > 40.0 && b.h > 40.0 { c.resim_kapla(b, 6.0, &k, opak) } else { c.resim(b, &k, opak) } }
            None => self.simge_ciz(c, sag, kutu(r.mx() - 40.0, r.alt_y() - 80.0, 80.0, 80.0), s, opak),
        }
        let y = kutu(h.x + 8.0, h.y + 114.0, h.w - 16.0, 34.0);
        if adlanan { return self.ad_kutusu(c, sag, kutu(h.x + 4.0, y.y - 3.0, h.w - 8.0, 26.0)) }
        c.yazi(y, yol::ad(&s.ad), yz(12.0).orta().ustte().renk(t.yazi.alfa(opak)).sar(16.0));
    }
    /// "Bu bilgisayar": sürücü adı, boş alan ve doluluk çizgisi.
    fn surucu_ciz(&mut self, c: &mut Ciz, h: Kutu, s: &Arc<Satir>) {
        let t = t();
        let mut b = h.ic2(18.0, 0.0);
        let ik = b.sol(40.0).ortala(40.0, 40.0);
        self.simge_ciz(c, self.sagda && self.cift, ik, s, 1.0);
        b.sol(16.0);
        let d = self.yerler.suruculer.iter().find(|x| Some(&x.yol) == s.yol.as_ref()).cloned().unwrap_or_default();
        c.yazi(kutu(b.x, h.y + 15.0, b.w, 20.0), &s.ad, yz(15.0).kalin(500).renk(t.yazi));
        c.yazi(kutu(b.x, h.y + 36.0, b.w, 18.0), &if d.hazir { format!("{} boş, toplam {}", bicim::boyut(d.bos), bicim::boyut(d.toplam)) } else if !d.etiket.is_empty() { "BitLocker ile kilitli".into() } else if d.ag { "Bağlı değil".into() } else { "Bakılıyor…".into() }, yz(12.0).esit().renk(t.soluk));
        if let Some(o) = d.dolu() { let l = kutu(b.x, h.y + 61.0, b.w, 3.0); c.dolgu(l, 1.5, t.secili); c.dolgu(Kutu { w: (l.w * o).max(3.0), ..l }, 1.5, if o > 0.9 { t.uyari } else { t.yazi.alfa(0.6) }) }
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn izgara() {
        let i = Izgara { k: kutu(0.0, 0.0, 660.0, 312.0), sutun: 5, w: 132.0, h: 156.0, adet: 58 };
        assert_eq!((i.gorunen(0.0), i.gorunen(1560.0)), (0..10, 50..58)); assert_eq!(Izgara { adet: 0, ..i }.gorunen(0.0), 0..0);
        assert_eq!(i.icinde(kutu(100.0, 100.0, 60.0, 100.0)).collect::<Vec<_>>(), [0, 1, 5, 6]);
    }
}
