//! Başlatıcının çizimi. Tek çizgi: üstünde yazı durur, altında A–Z cetveli; ışık yazının ya da bulunulan harfin altında yatar.
//! Liste tek düz dizidir (`Yer`): ana sayfa, grup içi ve sonuçlar aynı seçim, menü, sürükleme kodunu kullanır; yalnız görünen çizilir.
use super::{*, dosyalar::zaman_yazisi};
use crate::{ayarlar, bar::{gorunum, model::kisayol}, gok, klasor};

const YAN: f32 = 28.0;
const ALT: f32 = 56.0;
const OYUK: f32 = 40.0; // A–Z'de harflerin durduğu sol pay
const TAS: f32 = 10.0; // satır levhası yazı hizasından bu kadar taşar: içerik çizgiyle hizalı kalır

fn baslik_yz() -> Yz { yz(12.0).kalin(600).renk(t().soluk) }
/// Tık gibi, girdi bırakıldıktan sonra yapılacak iş.
fn sonra_yap(p: &Pencere, f: impl FnOnce(&mut BaslaticiIcerik, &Pencere) + 'static) { let p = p.clone(); birazdan(move || { p.ile::<P, _>(|v, p| f(&mut v.i, p)); p.yenile() }) }

impl BaslaticiIcerik {
    // ---------- yerleşim
    fn yerlestir(&mut self, w: f32) {
        (self.kirli, self.yer_en) = (false, w);
        let secili = self.secili.and_then(|i| self.yer.get(i)).map(|y| y.h.clone());
        (self.yer, self.baslik, self.harf) = (vec![], vec![], vec![]);
        let mut y = 0.0;
        if !self.sorgu.trim().is_empty() { self.sonuclar(w, &mut y) } else { match self.sayfa.clone() { Sayfa::Ev => self.ev(w, &mut y), Sayfa::Grup(i) => self.uyeler(self.gruplar.get(i).map(|g| g.yollar.iter().filter_map(|y| self.katalog.bul(y)).map(Hedef::Kayit).collect()).unwrap_or_default(), w, &mut y), Sayfa::Klasor(yol) => self.uyeler(self.sabit.iter().find(|u| u.yol == yol).map(|u| u.uyeler.iter().cloned().map(Hedef::Sabit).collect()).unwrap_or_default(), w, &mut y) } }
        self.boy = y;
        // seçim öğeyi izler; aramada en azından ilk satır seçilidir
        self.secili = self.secili.and_then(|i| secili.and_then(|h| self.yer.iter().position(|y| y.h == h)).or(if self.sorgu.trim().is_empty() { None } else { Some(i.min(self.yer.len().saturating_sub(1))) })).filter(|_| !self.yer.is_empty()).or((!self.sorgu.trim().is_empty() && !self.yer.is_empty()).then_some(0));
    }
    fn koy(&mut self, h: Hedef, k: Kutu, b: Bolum, alt: String, iz: Vec<(usize, usize)>) {
        let ad = match &h { Hedef::Kayit(i) => self.katalog.l[*i].ad.clone(), Hedef::Sabit(u) => u.ad.clone(), Hedef::Grup(i) => self.gruplar[*i].ad.clone(), Hedef::Dosya(d) => d.ad.clone(), Hedef::Web(u) => u.split_once("://").map_or(u.as_str(), |x| x.1).into(), Hedef::Hesap(s) => s.clone() };
        self.yer.push(Yer { h, k, b, ad, alt, iz })
    }
    fn izgara(&mut self, l: Vec<Hedef>, b: Bolum, w: f32, y: &mut f32) {
        // ilk simge yazıyla, son simge çizginin ucuyla hizalı
        let n = ((w - 44.0) / 96.0).floor().max(2.0) as usize + 1;
        let ara = (w - 44.0) / (n - 1) as f32;
        let adet = l.len();
        for (i, h) in l.into_iter().enumerate() { let k = kutu(22.0 + (i % n) as f32 * ara - 44.0, *y + (i / n) as f32 * 100.0, 88.0, 97.0); self.koy(h, k, b, String::new(), vec![]) }
        *y += adet.div_ceil(n) as f32 * 100.0;
    }
    fn uyeler(&mut self, l: Vec<Hedef>, w: f32, y: &mut f32) { self.izgara(l, Bolum::Uye, w, y); *y += 12.0 }
    fn ev(&mut self, w: f32, y: &mut f32) {
        let bas = |v: &mut Self, y: &mut f32, ad: &str| { v.baslik.push((*y, ad.into())); *y += 30.0 };
        if !self.sabit.is_empty() { bas(self, y, "Sabitlenenler"); self.izgara(self.sabit.iter().cloned().map(Hedef::Sabit).collect(), Bolum::Sabit, w, y); *y += 14.0 }
        let sutunlu = |v: &mut Self, l: Vec<(Hedef, String)>, b: Bolum, n: usize, h: f32, y: &mut f32| {
            let adet = l.len();
            for (i, (x, alt)) in l.into_iter().enumerate() { let k = kutu(-TAS, *y + (i / n) as f32 * h, w + 2.0 * TAS, h - 2.0).sutun(i % n, n, 4.0); v.koy(x, k, b, alt, vec![]) }
            *y += adet.div_ceil(n) as f32 * h + 16.0;
        };
        if !self.gruplar.is_empty() && self.geldi {
            bas(self, y, "Gruplar");
            let l = (0..self.gruplar.len()).map(|i| { let n = self.gruplar[i].yollar.iter().filter(|y| self.katalog.bul(y).is_some()).count(); (Hedef::Grup(i), format!("{n} uygulama")) }).collect();
            sutunlu(self, l, Bolum::Grup, if w > 440.0 { 3 } else { 2 }, 56.0, y);
        }
        if !self.son.is_empty() {
            bas(self, y, "Son dosyalar");
            let simdi = gok::unix();
            sutunlu(self, self.son.iter().map(|d| (Hedef::Dosya(d.clone()), zaman_yazisi(d.zaman, simdi))).collect(), Bolum::Son, 2, 52.0, y);
        }
        if !self.geldi { return }
        bas(self, y, "Bütün uygulamalar");
        for (h, l) in self.katalog.harfler.clone() {
            self.harf.push((h, *y));
            let n = if w > 440.0 { 2 } else { 1 };
            let adet = l.len();
            for (i, x) in l.into_iter().enumerate() { let k = kutu(OYUK - TAS, *y + (i / n) as f32 * 42.0, w - OYUK + 2.0 * TAS, 40.0).sutun(i % n, n, 4.0); self.koy(Hedef::Kayit(x), k, Bolum::Hepsi, String::new(), vec![]) }
            *y += adet.div_ceil(n) as f32 * 42.0 + 12.0;
        }
    }
    fn sonuclar(&mut self, w: f32, y: &mut f32) {
        let simdi = gok::unix();
        let satir = |v: &mut Self, h: Hedef, b: Bolum, alt: String, iz: Vec<(usize, usize)>, y: &mut f32| { let boy = if v.yer.is_empty() { 76.0 } else { 44.0 }; v.koy(h, kutu(-TAS, *y, w + 2.0 * TAS, boy), b, alt, iz); *y += boy + if boy > 50.0 { 8.0 } else { 2.0 } };
        if self.sorgu.bytes().any(|b| b.is_ascii_digit()) { if let Some(s) = self.dis.hesapla(self.sorgu.trim()) { let ifade = self.sorgu.trim().to_string(); satir(self, Hedef::Hesap(s), Bolum::Sonuc, ifade, vec![], y) } }
        if let Some(u) = web_adresi(&self.sorgu) { satir(self, Hedef::Web(u), Bolum::Sonuc, "Web adresi".into(), vec![], y) }
        let (mut ayar, mut n) = (0, 0);
        let kul = &self.kullanim;
        for (i, _, iz) in self.katalog.ara(&Sorgu::yeni(&self.sorgu), |y| kul.puan(y, simdi)) {
            let c = self.katalog.l[i].cins;
            if c == Cins::Ayar { ayar += 1; if ayar > 4 { continue } }
            n += 1;
            if n > 9 { break }
            satir(self, Hedef::Kayit(i), Bolum::Sonuc, match c { Cins::Uygulama => "Uygulama", Cins::Arac => "Win Bar Desktop", Cins::Ayar => "Windows ayarı" }.into(), iz, y);
        }
        let exe: Vec<String> = self.yer.iter().filter_map(|x| if let Hedef::Kayit(i) = x.h { Some(self.katalog.l[i].exe.to_lowercase()) } else { None }).collect();
        let s = Sorgu::yeni(&self.sorgu);
        let l: Vec<Dosya> = self.dosya.iter().filter(|d| !exe.contains(&d.yol.to_lowercase())).cloned().collect();
        if !l.is_empty() { if !self.yer.is_empty() { *y += 8.0; self.baslik.push((*y, "Dosyalar".into())); *y += 30.0 } }
        for d in l { let (alt, iz) = (yer_yazisi(d.ust()), s.bul(&esle::Ad::yeni(&d.ad)).map(|x| x.2).unwrap_or_default()); satir(self, Hedef::Dosya(d), Bolum::Dosya, alt, iz, y) }
        *y += 6.0;
    }

    // ---------- simge
    fn simge_ciz(&self, c: &Ciz, k: Kutu, yol: &str, ad: &str) {
        let k = c.px_kutu(k);
        if let Some(x) = kisayol(yol) { return gorunum::karo(c, k, x.2, Renk::h(x.3), 1.0) }
        if let Some(r) = self.simgeler.get(yol) { c.resim_sigdir(k, r, 1.0); return }
        if let Some(s) = self.katalog.bul(yol).and_then(|i| self.katalog.l[i].simge) { return isaret(c, k, s) }
        c.dolgu(k, k.w * 0.27, t().secili);
        c.yazi(k, &ad.chars().next().unwrap_or('?').to_uppercase().to_string(), yz(k.h * 0.46).kalin(600).orta().renk(t().yazi));
    }
    /// Grup: ilk dört uygulama tek yuvada.
    fn grup_ciz(&self, c: &Ciz, k: Kutu, l: &[(&str, &str)]) {
        if ayarlar::klasor() > 0 { let f = klasor::ciz(c, k, ayarlar::klasor(), true, None, 1.0); for ((yol, ad), y) in l.iter().zip(klasor::yuvalar(c, f)) { self.simge_ciz(c, y, yol, ad) } return }
        c.dolgu(k, k.w * 0.27, t().secili);
        let (b, p) = (k.w * 0.34, k.w * 0.12);
        for (i, (yol, ad)) in l.iter().take(4).enumerate() { self.simge_ciz(c, kutu(k.x + p + (i % 2) as f32 * (b + k.w * 0.08), k.y + p + (i / 2) as f32 * (b + k.w * 0.08), b, b), yol, ad) }
    }
    fn hedef_simgesi(&mut self, c: &Ciz, k: Kutu, h: &Hedef, ad: &str) {
        match h {
            Hedef::Kayit(i) => {
                let x = &self.katalog.l[*i];
                if x.cins == Cins::Uygulama && !self.simgeler.contains_key(&x.yol) { let y = x.yol.clone(); self.simge_gerek(&y) }
                self.simge_ciz(c, k, &self.katalog.l[*i].yol, ad)
            }
            Hedef::Sabit(u) if u.klasor() => { for x in u.uyeler.iter().take(4) { self.simge_gerek(&x.yol) } self.grup_ciz(c, k, &u.uyeler.iter().map(|x| (x.yol.as_str(), x.ad.as_str())).collect::<Vec<_>>()) }
            Hedef::Sabit(u) => { self.simge_gerek(&u.yol); self.simge_ciz(c, k, &u.yol, ad) }
            Hedef::Grup(i) => {
                let l: Vec<(&str, &str)> = self.gruplar.get(*i).map(|g| g.yollar.iter().filter_map(|y| self.katalog.bul(y)).map(|i| (self.katalog.l[i].yol.as_str(), self.katalog.l[i].ad.as_str())).take(4).collect()).unwrap_or_default();
                let eksik: Vec<String> = l.iter().filter(|x| !self.simgeler.contains_key(x.0)).map(|x| x.0.to_string()).collect();
                self.grup_ciz(c, k, &l);
                for y in eksik { self.simge_gerek(&y) }
            }
            Hedef::Dosya(d) if d.klasor && ayarlar::klasor() > 0 => { klasor::ciz(c, c.px_kutu(k), ayarlar::klasor(), false, None, 1.0); }
            Hedef::Dosya(d) => {
                let a = Self::dosya_anahtari(d);
                self.simge_al(a.clone(), &d.yol);
                match self.simgeler.get(&a) { Some(r) => { c.resim_sigdir(c.px_kutu(k), r, 1.0); } None => c.simge(k.ic(k.w * 0.12), tur_simgesi(d), t().soluk) }
            }
            Hedef::Web(_) => isaret(c, c.px_kutu(k), simge::DUNYA),
            Hedef::Hesap(_) => { c.yazi(k, "=", yz(k.h * 0.8).baslik().orta().renk(t().vurgu)); }
        }
    }

    // ---------- sayfa
    pub(super) fn sayfayi_ciz(&mut self, c: &mut Ciz, govde: Kutu) {
        let s = kabuk::sabitler();
        if s != self.sabit { self.sabit = s; self.kirli = true; self.simge_iste() }
        let mut a = govde.ic2(YAN, 0.0);
        let mut alt = a.alt(ALT);
        a.ust(14.0);
        let ust = a.ust(46.0);
        let metin_en = self.ust_satir(c, ust);
        let cizgi_y = ust.alt_y();
        let arama = !self.sorgu.trim().is_empty();
        let cetvel = !arama && self.adlama.is_none() && self.sayfa == Sayfa::Ev && !self.harf.is_empty();
        let serit = a.ust(if !arama && self.sayfa == Sayfa::Ev { 34.0 } else { 12.0 });
        if !arama && self.sayfa != Sayfa::Ev { let b = a.ust(48.0); self.sayfa_basligi(c, b); a.ust(4.0); }
        if self.kirli || self.yer_en != a.w { self.yerlestir(a.w) }
        // liste kenarları gövdeye kadar uzanır: kaydırma çubuğu içeriğin üstüne binmesin
        let liste = kutu(govde.x + 4.0, a.y, govde.w - 8.0, a.h);
        let no = sayfa_no(&self.sayfa, arama);
        let ofset = self.liste_ciz(c, no, liste, a);
        self.liste = (kutu(a.x, a.y, a.w, a.h), ofset);
        // ışığın yeri
        let isikli = if cetvel { self.cetvel_ciz(c, kutu(serit.x, cizgi_y, serit.w, 28.0), no, ofset, liste.h) } else { (ust.x, ust.x + metin_en.max(26.0)) };
        let (x0, x1) = (c.yaylan(kimlik("b-isik0"), isikli.0, 520.0), c.yaylan(kimlik("b-isik1"), isikli.1, 520.0));
        c.ayrac_y(ust.x, cizgi_y, ust.w, t().yazi.alfa(0.22));
        c.dolgu(kutu(x0, c.px(cizgi_y) - 1.0, (x1 - x0).max(2.0), 2.0 + c.ince()), 1.5, t().vurgu);
        // ad verilirken sayfa geri çekilir; dışarı tıklamak vazgeçirir
        if self.adlama.is_some() {
            let k = kutu(govde.x, cizgi_y + 4.0, govde.w, govde.alt_y() - cizgi_y - 4.0);
            c.dolgu(kutu(k.x + 2.0, k.y, k.w - 4.0, k.h - ALT), 0.0, t().panel.alfa(0.72));
            if c.bolge_ayrinti(kimlik("b-ortu"), k, Imlec::Ok, false, "", Rol::Bilgi).tik { sonra_yap(c.p, |v, _| v.adlama_bitti(false)) }
        }
        c.ayrac_y(alt.x, alt.y, alt.w, t().cizgi);
        alt.ust(1.0);
        self.alt_satir(c, alt);
        self.tasima_ciz(c, govde, kutu(govde.x, a.y, govde.w, a.h), a.x, ofset);
        if std::mem::take(&mut self.duyur) { let p = c.p.clone(); birazdan(move || p.odak_duyur()) }
    }
    /// Arama yazısı (ya da grup adı). Yazının genişliğini verir.
    fn ust_satir(&mut self, c: &mut Ciz, k: Kutu) -> f32 {
        let y = yz(22.0).baslik().renk(t().yazi);
        if let Some((ne, ad)) = &mut self.adlama {
            let ipucu = if matches!(ne, AdNe::Yeni(_)) { "Yeni grubun adı" } else { "Grubun adı" };
            c.metin_kutusu(kimlik(ADLAMA), k, ad, ipucu, y);
            return olc(ad, y).0.min(k.w);
        }
        let mut k = k;
        if !self.sorgu.is_empty() { let d = k.sag(32.0).ortala(32.0, 32.0).kay(8.0, 0.0); if c.simge_dugme(d, simge::KAPAT, "Aramayı temizle").tik { sonra_yap(c.p, |v, _| { v.sorgu.clear(); v.sorgu_degisti(); v.odak_ara() }) } k.sag(8.0); }
        let mut s = std::mem::take(&mut self.sorgu);
        let e = c.metin_kutusu(kimlik(ARA), k, &mut s, if k.w > 420.0 { "Uygulama, dosya, ayar ya da hesap" } else { "Uygulama, dosya, ayar" }, y);
        self.sorgu = s;
        if e.degisti { self.sorgu_degisti(); c.gi.kaydir_kur(sayfa_no(&self.sayfa, true), 0.0) }
        olc(&self.sorgu, y).0.min(k.w)
    }
    fn sayfa_basligi(&mut self, c: &mut Ciz, k: Kutu) {
        let mut k = k;
        let (ad, grup) = match &self.sayfa { Sayfa::Grup(i) => (self.gruplar.get(*i).map(|g| g.ad.clone()).unwrap_or_default(), Some(*i)), Sayfa::Klasor(y) => (self.sabit.iter().find(|u| u.yol == *y).map(|u| u.ad.clone()).unwrap_or_default(), None), Sayfa::Ev => return };
        if c.simge_dugme(k.sol(34.0).ortala(34.0, 34.0).kay(-9.0, 0.0), simge::SOL, "Geri").tik { sonra_yap(c.p, |v, _| v.sayfa_ac(Sayfa::Ev)) }
        if let Some(i) = grup { let d = k.sag(34.0).ortala(34.0, 34.0).kay(8.0, 0.0); let e = c.simge_dugme(d, simge::DAHA, "Grup seçenekleri"); if e.tik || e.sag { self.grup_menusu(Menu::<P>::yeni(), i).ac_altinda(c.p, d) } k.sag(8.0); }
        c.yazi(k, &ad, yz(20.0).baslik().kalin(500).renk(t().yazi));
    }
    /// A–Z cetveli: tıkla ya da sürükle, liste o harfe gider. Bulunulan harfin aralığını verir.
    fn cetvel_ciz(&mut self, c: &mut Ciz, k: Kutu, no: u64, ofset: f32, gorunen: f32) -> (f32, f32) {
        let n = self.harf.len() + 1;
        // ilk işaret yazıyla, son harf çizginin ucuyla hizalı
        let en = ((k.w - 12.0) / (n - 1).max(1) as f32).min(36.0);
        let k = Kutu { x: k.x + 6.0 - en / 2.0, ..k };
        let sonu = (self.boy - gorunen).max(0.0);
        // en alta inilince son harfler üste gelemez: tıklanan harf, liste kaydırılana kadar geçerli
        if self.harf_istek.is_some_and(|(_, y)| (c.gi.kaydirma(no) - y.min(sonu)).abs() > 1.0) { self.harf_istek = None }
        let simdiki = self.harf_istek.map(|x| x.0).or_else(|| self.harf.iter().rev().find(|h| h.1 <= ofset + 20.0).map(|h| h.0));
        let mut git = None;
        let mut yer = 0;
        for i in 0..n {
            let h = i.checked_sub(1).map(|i| self.harf[i]);
            let hk = kutu(k.x + i as f32 * en, k.y, en, k.h);
            let ad = h.map_or("Başa dön".to_string(), |h| if h.0 == '#' { "Rakam ve işaretler".into() } else { format!("{} harfi", h.0) });
            let e = c.bolge_ayrinti(kimlik(("b-harf", i)), hk, Imlec::El, false, &ad, Rol::Dugme);
            if e.tik || e.basti { git = Some((i, e.tik)) }
            if e.surukle.is_some() { if let Some(f) = c.fare() { git = Some((((f.x - k.x) / en).floor().clamp(0.0, n as f32 - 1.0) as usize, false)) } }
            let secili = h.map(|h| h.0) == simdiki;
            if secili { yer = i }
            let r = if secili || e.uzerinde { t().yazi } else { t().soluk.alfa(0.86) };
            match h { None => c.simge(hk.ortala(13.0, 13.0), simge::EV, r), Some(h) => { c.yazi(hk, &h.0.to_string(), yz(12.0).kalin(if secili { 700 } else { 500 }).orta().renk(r)); } }
        }
        if let Some((i, _)) = git {
            let y = i.checked_sub(1).map_or(0.0, |i| self.harf[i].1 - 4.0).max(0.0);
            // en az kaydırma yerine harfi üste al
            c.gi.kaydir_getir(no, y, gorunen);
            self.harf_istek = i.checked_sub(1).map(|i| (self.harf[i].0, y));
            c.surdur();
        }
        let x = k.x + yer as f32 * en;
        ((x + 3.0).max(k.x + en / 2.0 - 6.0), (x + en - 3.0).min(k.x + k.w - 6.0 + en / 2.0))
    }

    fn liste_ciz(&mut self, c: &mut Ciz, no: u64, alan: Kutu, k: Kutu) -> f32 {
        if self.yer.is_empty() || !self.geldi && self.sorgu.trim().is_empty() { self.bos_durum(c, k) }
        let bekliyor = self.araniyor.map(|t| c.zaman - t).filter(|s| *s < 4.0);
        let ek = if !self.yer.is_empty() && !self.sorgu.trim().is_empty() && (bekliyor.is_some_and(|s| s > 0.3) || self.dizin_yok) { 34.0 } else { 0.0 };
        if let Some(s) = bekliyor { c.sonra(if s < 0.3 { 310 } else { 4010 - (s * 1000.0) as u32 }) }
        let (yer, baslik, harf) = (std::mem::take(&mut self.yer), std::mem::take(&mut self.baslik), std::mem::take(&mut self.harf));
        let simdiki = self.harf_istek.map(|x| x.0);
        let ofset = c.kaydir(no, alan, self.boy + ek, |c, o| {
            let gorunur = |y: f32, h: f32| y - o < k.h && y + h - o > 0.0;
            for (y, ad) in baslik.iter().filter(|b| gorunur(b.0, 30.0)) { c.yazi(kutu(k.x, k.y + y - o, k.w, 26.0), ad, baslik_yz()); }
            for (h, y) in harf.iter().filter(|h| gorunur(h.1, 40.0)) { c.yazi(kutu(k.x, k.y + y - o, OYUK - 8.0, 40.0), &h.to_string(), yz(20.0).baslik().kalin(500).renk(if simdiki == Some(*h) { t().vurgu } else { t().soluk.alfa(0.86) })); }
            for (i, y) in yer.iter().enumerate().filter(|(_, y)| gorunur(y.k.y, y.k.h)) { self.oge(c, i, y, y.k.kay(k.x, k.y - o)) }
            if ek > 0.0 { c.yazi(kutu(k.x, k.y + self.boy - o, k.w, 26.0), if self.dizin_yok { "Windows araması kapalı; yalnız kişisel klasörlerine bakıldı." } else { "Dosyalar aranıyor…" }, yz(12.0).renk(t().soluk)); }
            o
        });
        (self.yer, self.baslik, self.harf) = (yer, baslik, harf);
        // liste kenarlarda birden kesilmez
        let p = t().panel;
        let sol = kutu(alan.x, alan.y, alan.w - 8.0, alan.h);
        if ofset > 0.5 { c.gecis_dikey(kutu(sol.x, sol.y - 0.5, sol.w, 14.0), 0.0, &[(0.0, p), (1.0, p.alfa(0.0))]) }
        if self.boy + ek - ofset > k.h + 1.0 { c.gecis_dikey(kutu(sol.x, sol.alt_y() - 20.0, sol.w, 20.5), 0.0, &[(0.0, p.alfa(0.0)), (1.0, p)]) }
        ofset
    }
    fn oge(&mut self, c: &mut Ciz, i: usize, y: &Yer, k: Kutu) {
        let secili = self.secili == Some(i) && self.tasinan.is_none();
        let okunan = match (&y.h, y.b) { (Hedef::Grup(_), _) => format!("{} grubu", y.ad), (Hedef::Hesap(_), _) => format!("{} = {}", y.alt, y.ad), _ => y.ad.clone() };
        let e = c.bolge_ayrinti(yer_no(y.b, i), k, Imlec::El, false, &okunan, Rol::Dugme);
        let g = c.gec(kimlik(("b-g", y.b, i)), e.uzerinde && self.tasinan.is_none());
        let r = if k.h > 60.0 { 12.0 } else { 8.0 };
        if secili { c.dolgu(k, r, t().secili) } else { c.dolgu(k, r, t().uzeri.alfa(g)) }
        if e.basili { c.dolgu(k, r, t().uzeri.alfa(0.7)) }
        let tasinan = self.tasinan.as_ref().is_some_and(|x| x.h == y.h);
        let soluk = t().soluk;
        let ad_yz = yz(14.0).renk(if tasinan { soluk.alfa(0.6) } else { t().yazi });
        let mut kesik = false;
        let yaz = |c: &mut Ciz, kesik: &mut bool, k: Kutu, s: Yz| { *kesik = olc(&y.ad, s).0 > k.w; parlak_yazi(c, k, &y.ad, &y.iz, s) };
        match y.b {
            Bolum::Sabit | Bolum::Uye => { let mut a = k.ic2(3.0, 0.0); a.ust(9.0); let s = a.ust(44.0).ortala(44.0, 44.0); self.hedef_simgesi(c, s, &y.h, &y.ad); a.ust(5.0); iki_satir(c, a.ust(32.0), &y.ad, yz(12.0).orta().renk(ad_yz.renk)); kesik = olc(&y.ad, yz(12.0)).0 > a.w }
            Bolum::Grup | Bolum::Son => {
                let mut a = k.ic2(TAS, 0.0);
                let b = if y.b == Bolum::Grup { 38.0 } else { 28.0 };
                let s = a.sol(b).ortala(b, b); self.hedef_simgesi(c, s, &y.h, &y.ad); a.sol(12.0);
                let mut a = a.ortala(a.w, 36.0);
                yaz(c, &mut kesik, a.ust(19.0), yz(13.5).renk(ad_yz.renk));
                c.yazi(a, &y.alt, yz(12.0).renk(soluk));
            }
            Bolum::Hepsi => { let mut a = k.ic2(TAS, 0.0); let s = a.sol(26.0).ortala(26.0, 26.0); self.hedef_simgesi(c, s, &y.h, &y.ad); a.sol(12.0); yaz(c, &mut kesik, a, ad_yz) }
            _ if k.h > 60.0 => {
                let mut a = k.ic2(TAS, 0.0);
                let s = a.sol(46.0).ortala(46.0, 46.0); self.hedef_simgesi(c, s, &y.h, &y.ad); a.sol(16.0);
                let mut a = a.ortala(a.w, 48.0);
                yaz(c, &mut kesik, a.ust(28.0), if matches!(y.h, Hedef::Hesap(_)) { yz(26.0).baslik().kalin(500).renk(t().yazi) } else { yz(20.0).baslik().renk(t().yazi) });
                c.yazi(a, &y.alt, yz(13.0).renk(soluk));
            }
            _ => {
                let mut a = k.ic2(TAS, 0.0);
                // simge, ilk satırın simgesiyle aynı eksende
                let s = a.sol(46.0).ortala(26.0, 26.0); self.hedef_simgesi(c, s, &y.h, &y.ad); a.sol(16.0);
                let en = (olc(&y.alt, yz(12.0)).0 + 2.0).min(a.w * 0.42);
                c.yazi(a.sag(en), &y.alt, yz(12.0).sona().renk(soluk)); a.sag(16.0);
                yaz(c, &mut kesik, a, ad_yz)
            }
        }
        if let Hedef::Dosya(d) = &y.h { c.ipucu(&e, &d.yol) } else if kesik { c.ipucu(&e, &y.ad) }
        if e.tik { let k = self.kalici(&y.h); let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 && !sinamada(); sonra_yap(c.p, move |v, _| if let Some(h) = k(v) { v.calistir(&h, ctrl) }) }
        if e.sag { self.secili = Some(i); self.menu(&y.h).ac_farede(c.p) }
        if e.surukle.is_some() && self.tasinan.is_none() && (self.hedef_yolu(&y.h).is_some() || matches!(y.h, Hedef::Grup(_))) { self.tasinan = Some(Tasinan { h: y.h.clone(), ad: y.ad.clone(), disarida: false }) }
    }
    fn bos_durum(&mut self, c: &mut Ciz, k: Kutu) {
        let arama = !self.sorgu.trim().is_empty();
        if arama && self.araniyor.is_some_and(|t| c.zaman - t < 4.0) { return }
        if !arama && self.sayfa == Sayfa::Ev && self.geldi { return }
        let gecen = c.zaman - self.kuruldu;
        // liste daha gelmedi: kısa bekleyişte bir şey yazılmaz, sabitlenenler zaten görünür
        if !arama && self.sayfa == Sayfa::Ev && gecen < 0.3 { return c.sonra(310) }
        let (s, m, a) = if arama { (simge::ARA, "Eşleşen bir şey yok", "Daha kısa yazmayı ya da başka bir kelimeyi dene.") }
            else if self.sayfa != Sayfa::Ev { (simge::KLASOR, "Bu grup şimdilik boş", "İçindeki uygulamalar bu bilgisayarda bulunamadı.") }
            // süre tutulmaz: yavaş bilgisayarda süren okuma "okunamadı" diye gösterilmesin; başarısız okumayı konak bildirir ve yeniden dener
            else if !self.okunamadi { (simge::UYGULAMALAR, "Uygulamalar okunuyor…", "Dosyaları, ayarları ve web adreslerini şimdiden arayabilirsin.") } else { (simge::UYGULAMALAR, "Uygulama listesi okunamadı", "Yeniden denenecek. Dosyaları ve ayarları yine de arayabilirsin.") };
        let ust = if self.yer.is_empty() { 0.0 } else { self.boy };
        let mut b = kutu(k.x, k.y + ust, k.w, (k.h - ust).max(0.0)).ortala(k.w, 104.0);
        c.simge_kalin(b.ust(36.0), s, t().soluk.alfa(0.7), 1.6);
        b.ust(14.0);
        c.yazi(b.ust(22.0), m, yz(15.0).kalin(500).orta().renk(t().yazi));
        b.ust(4.0);
        c.yazi(b.ust(20.0), a, yz(13.0).orta().renk(t().soluk));
    }

    // ---------- alt satır: kişi ve güç; aramada tuşlar; ileti
    fn alt_satir(&mut self, c: &mut Ciz, k: Kutu) {
        let mut k = k;
        if let Some(i) = &mut self.ileti {
            let an = *i.an.get_or_insert(c.zaman);
            let kalan = if i.hata { 6.0 } else { 2.6 } - (c.zaman - an);
            if kalan > 0.0 {
                c.sonra((kalan * 1000.0) as u32 + 10);
                c.simge(k.sol(20.0).ortala(18.0, 18.0), if i.hata { simge::UYARI } else { simge::ONAY }, if i.hata { t().uyari } else { t().vurgu });
                k.sol(12.0);
                c.yazi(k, &i.yazi, yz(13.0).renk(t().yazi));
                return
            }
            self.ileti = None;
        }
        if self.adlama.is_some() { return tuslar(c, k, &[("Enter", "kaydet"), ("Esc", "vazgeç")]) }
        if !self.sorgu.trim().is_empty() {
            let Some(y) = self.secili.and_then(|i| self.yer.get(i)) else { return tuslar(c, k, &[("Esc", "kapat")]) };
            let yonetici = match &y.h { Hedef::Kayit(i) => self.katalog.l[*i].cins == Cins::Uygulama, Hedef::Dosya(d) => d.yol.to_lowercase().ends_with(".exe"), _ => false };
            let ilk = ("Enter", if matches!(y.h, Hedef::Hesap(_)) { "sonucu kopyala" } else { "aç" });
            let sag = c.simge_dugme(k.sag(34.0).ortala(34.0, 34.0).kay(8.0, 0.0), simge::DAHA, "Diğer seçenekler");
            if sag.tik { self.menu(&y.h).ac_altinda(c.p, sag.kutu) }
            return if yonetici { tuslar(c, k, &[ilk, ("Ctrl+Enter", "yönetici olarak aç")]) } else { tuslar(c, k, &[ilk]) }
        }
        let g = k.sag(36.0).ortala(36.0, 36.0).kay(8.0, 0.0);
        let e = c.simge_dugme(g, simge::GUC, "Güç");
        if e.tik || e.sag { Self::guc_menusu().ac_altinda(c.p, g) }
        let ad = self.dis.kullanici();
        let d = k.sol(30.0).ortala(30.0, 30.0);
        c.daire(d.orta(), 15.0, t().secili);
        c.yazi(d, &ad.chars().next().map(|x| if x == 'i' { "İ".into() } else { x.to_uppercase().to_string() }).unwrap_or_default(), yz(13.0).kalin(600).orta().renk(t().yazi));
        k.sol(12.0);
        c.yazi(k, &ad, yz(13.5).kalin(500).renk(t().yazi));
    }

    // ---------- sürükleme
    /// Taşınan öğe: grup içinde ve gruplar arasında sıra, alttaki şeritte grup, panelin dışında bar.
    fn tasima_ciz(&mut self, c: &mut Ciz, govde: Kutu, liste: Kutu, x0: f32, ofset: f32) {
        let Some(x) = &self.tasinan else { return };
        let (h, ad) = (x.h.clone(), x.ad.clone());
        let Some(f) = c.fare() else { return self.tasima_iptal() };
        let birakildi = !c.gi.surukleniyor();
        let grup = matches!(h, Hedef::Grup(_));
        let icerde = govde.icinde(f.x, f.y);
        // panelin dışı: bar kendi araya girme yerini gösterir
        if !grup {
            let x = self.tasinan.as_mut().unwrap();
            if !icerde { x.disarida = true } else if std::mem::take(&mut x.disarida) { kabuk::komut(Komut::SurukleIptal) }
            if !icerde {
                if birakildi { self.tasinan = None; kabuk::komut(Komut::SurukleBirak); let p = c.p.clone(); sonra(50, move || p.yenile()); return }
                if let Some(u) = self.hedef_uyg(&h) { let y = c.p.ekranda(kutu(f.x, f.y, 0.0, 0.0)); kabuk::komut(Komut::Surukle(u, (y.0, y.1))) }
                return;
            }
        }
        let yol = self.hedef_yolu(&h);
        // grup şeridi
        let mut birak: Option<Box<dyn FnOnce(&mut Self)>> = None;
        let mut seritte = false;
        if let Some(yol) = yol.clone() {
            let n = if govde.w > 480.0 { 4 } else { 3 };
            let adet = self.gruplar.len().min(n * 4 - 1) + 1;
            let boy = 44.0 + adet.div_ceil(n) as f32 * 40.0;
            let s = kutu(govde.x + 1.0, govde.alt_y() - boy, govde.w - 2.0, boy);
            seritte = s.icinde(f.x, f.y);
            c.gecis_dikey(kutu(s.x, s.y - 24.0, s.w, 24.0), 0.0, &[(0.0, t().panel.alfa(0.0)), (1.0, t().panel)]);
            c.dolgu(s, 0.0, t().panel);
            let mut a = s.ic2(YAN - 1.0, 0.0);
            c.ayrac_y(a.x, a.y, a.w, t().cizgi);
            c.yazi(a.ust(34.0), "Gruba bırak ya da bara sürükle", baslik_yz());
            for i in 0..adet {
                let k = kutu(a.x, a.y + (i / n) as f32 * 40.0, a.w, 34.0).sutun(i % n, n, 8.0);
                let (yeni, icinde) = (i + 1 == adet, self.gruplar.get(i).filter(|_| i + 1 < adet).is_some_and(|g| g.yollar.contains(&yol)));
                let ustunde = k.icinde(f.x, f.y) && !icinde;
                c.dolgu(k, 8.0, if ustunde { t().vurgu } else { t().kart });
                let r = if ustunde { Tema::VURGU_YAZI } else if icinde { t().yazi.alfa(0.35) } else { t().yazi };
                let mut ic = k.ic2(10.0, 0.0);
                c.simge(ic.sol(16.0).ortala(16.0, 16.0), if yeni { simge::EKLE } else if icinde { simge::ONAY } else { simge::KLASOR }, r); ic.sol(8.0);
                c.yazi(ic, if yeni { "Yeni grup" } else { &self.gruplar[i].ad }, yz(13.0).renk(r));
                if ustunde { let (y, ad) = (yol.clone(), ad.clone()); birak = Some(if yeni { Box::new(move |v: &mut Self| v.adla(AdNe::Yeni(y))) } else { Box::new(move |v: &mut Self| v.gruba_ekle(i, &y, &ad)) }) }
            }
        }
        // sıra: grup içi ve gruplar
        let bolum = if grup { Some(Bolum::Grup) } else if matches!(self.sayfa, Sayfa::Grup(_)) && self.sorgu.trim().is_empty() { Some(Bolum::Uye) } else { None };
        if let Some(b) = bolum.filter(|_| !seritte && liste.icinde(f.x, f.y)) {
            let l: Vec<Kutu> = self.yer.iter().filter(|y| y.b == b).map(|y| y.k.kay(x0, liste.y - ofset)).collect();
            if let Some((i, k)) = l.iter().enumerate().min_by(|p, q| { let u = |k: &Kutu| (k.my() - f.y).abs() * 3.0 + (k.mx() - f.x).abs(); u(p.1).total_cmp(&u(q.1)) }) {
                let sag = f.x > k.mx();
                c.icinde(liste, |c| c.dolgu(kutu(if sag { k.sag_x() + 0.5 } else { k.x - 3.0 }, k.y + 8.0, 2.5, k.h - 16.0), 1.2, t().vurgu));
                let ara = i + sag as usize;
                birak = Some(match (&h, &self.sayfa) {
                    (Hedef::Grup(g), _) => { let g = *g; Box::new(move |v| { gruplar::tasi(&mut v.gruplar, g, ara); v.gruplari_yaz() }) }
                    (_, Sayfa::Grup(g)) => { let (g, yol, hedef) = (*g, yol.unwrap_or_default(), self.yer.get(ara).and_then(|y| self.hedef_yolu(&y.h))); Box::new(move |v| if let Some(x) = v.gruplar.get_mut(g) {
                        // bu bilgisayarda bulunmayan yollar listede durur: sıra görünenlere göre değil yola göre
                        if let Some(ne) = x.yollar.iter().position(|y| *y == yol) { let ara = hedef.and_then(|h| x.yollar.iter().position(|y| *y == h)).unwrap_or(x.yollar.len()); gruplar::tasi(&mut x.yollar, ne, ara); v.gruplari_yaz() }
                    }) }
                    _ => return,
                });
            }
        }
        if birakildi { self.tasinan = None; self.secili = None; if let Some(b) = birak { sonra_yap(c.p, move |v, _| b(v)) } c.surdur(); return }
        let s = kutu(f.x + 6.0, f.y + 8.0, 36.0, 36.0); // hedefin yazısını örtmesin
        c.golge(s, 12.0, 9.0, Renk::SIYAH.alfa(0.35));
        self.hedef_simgesi(c, s, &h, &ad);
    }
}

/// Çizgi simgeli sessiz karo: ayar sayfaları, web.
fn isaret(c: &Ciz, k: Kutu, s: Simge) { c.dolgu(k, k.w * 0.27, t().secili.alfa(0.7)); c.simge(k.ic(k.w * 0.25), s, t().yazi.alfa(0.9)) }
fn tur_simgesi(d: &Dosya) -> Simge {
    if d.klasor { return simge::KLASOR }
    match d.ad.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default().as_str() { "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" => simge::RESIM, "mp4" | "mkv" | "mov" | "avi" | "webm" => simge::FILM, "mp3" | "wav" | "flac" | "m4a" | "ogg" => simge::MUZIK, "zip" | "rar" | "7z" | "tar" | "gz" => simge::ARSIV, "txt" | "md" | "doc" | "docx" | "pdf" | "rtf" | "odt" => simge::METIN, "exe" | "msc" | "cpl" | "lnk" => simge::PENCERE, _ => simge::DOSYA }
}
/// "C:\Users\ad\Documents\İş" → "Belgeler › İş": yalnız son iki klasör.
fn yer_yazisi(ust: &str) -> String {
    let ad = |p: &str| match p { "Desktop" => "Masaüstü", "Documents" => "Belgeler", "Downloads" => "İndirilenler", "Pictures" => "Resimler", "Videos" => "Videolar", "Music" => "Müzik", "System32" => "Windows aracı", x => x }.to_string();
    let l: Vec<String> = ust.trim_end_matches('\\').split('\\').filter(|p| !p.is_empty()).map(ad).collect();
    let kok = l.iter().rposition(|p| ["Masaüstü", "Belgeler", "İndirilenler", "Resimler", "Videolar", "Müzik", "Windows aracı"].contains(&p.as_str()));
    let l = &l[kok.unwrap_or(0)..];
    if l.len() > if kok.is_some() { 3 } else { 2 } { if kok.is_some() { format!("{} › … › {}", l[0], l[l.len() - 1]) } else { l[l.len() - 2..].join(" › ") } } else { l.join(" › ") }
}
/// Eşleşen harfler parlak, gerisi soluk. Aynı yazı düzeni iki kez çizilir; harfler kaymaz.
fn parlak_yazi(c: &mut Ciz, k: Kutu, m: &str, iz: &[(usize, usize)], s: Yz) {
    if iz.is_empty() { c.yazi(k, m, s); return }
    c.yazi(k, m, s.renk(t().soluk));
    for (a, b) in iz { let (x0, x1) = (if *a == 0 { 0.0 } else { olc(&m[..*a], s).0 - 0.5 }, olc(&m[..*b], s).0); if x0 < k.w { c.icinde(kutu(k.x + x0, k.y, (x1 - x0).min(k.w - x0), k.h), |c| c.yazi(k, m, s)); } }
}
/// Simge altı ad: en çok iki satır. Sığmayan son satır "…" ile biter; bölme kelime arasından.
fn iki_satir(c: &Ciz, k: Kutu, m: &str, s: Yz) {
    if olc(m, s).0 <= k.w { c.yazi(k, m, s.ustte()); return }
    let bol = m.char_indices().filter(|x| x.1 == ' ').map(|x| x.0).take_while(|i| olc(&m[..*i], s).0 <= k.w).last();
    let mut k = k;
    match bol { Some(i) => { c.yazi(k.ust(16.0), &m[..i], s); c.yazi(k.ust(16.0), &m[i + 1..], s); } None => { c.yazi(k.ust(16.0), m, s); } }
}
/// Alt satırdaki tuş ipuçları.
fn tuslar(c: &mut Ciz, k: Kutu, l: &[(&str, &str)]) {
    let mut k = k;
    for (tus, is) in l {
        let w = olc(tus, yz(12.0)).0 + 14.0;
        let b = k.sol(w).ortala(w, 24.0);
        c.dolgu(b, 7.0, t().kart.alfa(1.6));
        c.yazi(b, tus, yz(12.0).orta().renk(t().yazi));
        k.sol(8.0);
        let y = yz(13.0).renk(t().soluk);
        c.yazi(k.sol(olc(is, y).0 + 1.0), is, y);
        k.sol(22.0);
    }
}
