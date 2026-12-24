//! Komutlar, kısayollar ve sağ tık menüleri.
use super::{bicim, gezgin::*, isler::{self, *}, metin_gor, sekme::Nasil, soru::*, tara::*, yerler, yol};
use crate::{cekirdek::*, sistem::{calistir, konak}};
use std::path::PathBuf;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const ARA: &str = "ara-kutusu";
pub const ADRES: &str = "adres-kutusu";
pub const AD: &str = "ad-kutusu";
pub fn kutu_id(k: &str) -> u64 { kimlik(k) }

/// Klasörde boş ad: "ad.zip", "ad (2).zip"…
pub fn bos_ad(govde: &str, uzanti: &str, var: impl Fn(&str) -> bool) -> String { (1..).map(|i| if i == 1 { format!("{govde}{uzanti}") } else { format!("{govde} ({i}){uzanti}") }).find(|a| !var(a)).unwrap_or_default() }
/// "#" sıra numarasıdır (en az iki basamak); yoksa sona eklenir. Dosyanın uzantısı kalır.
pub fn toplu_ad(desen: &str, sira: usize, adet: usize, ad: &str, klasor: bool) -> String {
    let d = if desen.contains('#') { desen.trim().to_string() } else { format!("{} #", desen.trim()) };
    let b = adet.to_string().len().max(2);
    format!("{}{}", d.replace('#', &format!("{sira:0b$}")), if klasor { "" } else { yol::uzanti(ad) })
}
fn surec(f: impl FnOnce() -> std::process::Command + Send + 'static) { if !sinamada() { is(move || { let _ = f().spawn(); }) } }

impl Gezgin {
    // ---------- açma
    pub fn ac(&mut self, p: &Pencere) {
        let l = self.yer().secililer();
        if l.len() > 15 { let n = l.len(); return self.sor(Soru::onay(&format!("{n} öğe birden açılsın mı?"), "Her biri kendi penceresinde açılır.", "Hepsini aç", false, move |g, p| g.ac_liste(l, p)), p) }
        self.ac_liste(l, p)
    }
    fn ac_liste(&mut self, l: Vec<std::sync::Arc<Satir>>, p: &Pencere) {
        let (yer, tek) = (self.yer().yol.clone(), l.len() == 1);
        for s in l {
            let y = s.tam(&yer);
            if s.klasor { if tek { self.git(y, p) } else { self.sekme_ac(y, p) } }
            else if yol::ftp(&y) { if s.oz & BAGLANTI != 0 { self.uzak_baglanti(y, p) } else { self.uzak_ac(y, p) } }
            else { self.calistir(y, p) }
        }
    }
    fn calistir(&mut self, y: String, p: &Pencere) { let posta = p.posta::<Gezgin>(); let ad = yol::ad(&y).to_string(); calistir::ac(&y, move |t| if !t { posta.gonder(move |g, p| g.bildir(format!("“{ad}” açılamadı: bu türü açan bir program yok ya da dosya artık yerinde değil"), true, p)) }) }
    fn uzak_ac(&mut self, y: String, p: &Pencere) { self.is_yap(p, false, move |b| isler::uzak_indir(y, b), |g, p, s| if let Some(y) = s.yeni.first().filter(|_| s.tamam) { g.calistir(y.clone(), p); g.bildir("Salt okunur bir kopya açıldı. Değiştireceksen dosyayı önce bir klasöre kopyala, sonra geri yükle".into(), false, p) }) }
    /// FTP bağlantısı klasöre de dosyaya da gidebilir: önce klasör olarak dene.
    fn uzak_baglanti(&mut self, y: String, p: &Pencere) {
        let (posta, iptal) = (p.posta::<Gezgin>(), super::depo::Iptal::default());
        let i2 = iptal.clone();
        isler::uzak_listele(y.clone(), iptal, std::sync::Arc::new(move |c| if !i2.edildi() { i2.et(); let y = y.clone(); posta.gonder(move |g, p| if matches!(c, super::depo::Parca::Hata(_)) { g.uzak_ac(y, p) } else { g.git(y, p) }) }));
    }
    pub fn diger_bolmede_ac(&mut self, y: String, p: &Pencere) { let no = self.bolme(!self.sagda).no; self.yukle(no, y, Nasil::Yeni, p) }

    // ---------- pano, kopyalama, silme
    pub fn kopyala(&mut self, kes: bool, p: &Pencere) {
        let l = self.yer().secili_yollar();
        if l.is_empty() || yol::liste(&self.yer().yol) { return }
        self.bildir(format!("{} {}", oge(l.len()), if kes { "kesildi" } else { "kopyalandı" }), false, p);
        isler::pano_koy(l, kes);
    }
    pub fn yapistir(&mut self, p: &Pencere) { if !self.yer().yazilir() { return } let y = self.yer().yol.clone(); self.is_yap(p, true, move |b| isler::yapistir(y, b), |_, _, _| {}) }
    pub fn aktar(&mut self, l: Vec<String>, hedef: String, tasi: bool, p: &Pencere) { if l.is_empty() { return } if tasi { self.oniz.birak_yollar(&l) } self.is_yap(p, true, move |b| isler::kopyala(l, hedef, tasi, b), |_, _, _| {}) }
    pub fn diger_bolmeye(&mut self, tasi: bool, p: &Pencere) { let (l, h) = (self.yer().secili_yollar(), self.bolme(!self.sagda).yol.clone()); self.aktar(l, h, tasi, p) }
    pub fn sil(&mut self, kalici: bool, p: &Pencere) {
        let l = self.yer().secili_yollar();
        if l.is_empty() || yol::liste(&self.yer().yol) { return }
        if l.iter().any(|y| self.silinen.contains(y)) { return }
        let ftp = yol::ftp(&l[0]);
        let ne = if l.len() == 1 { format!("“{}”", yol::ad(&l[0])) } else { oge(l.len()) };
        let yap = move |g: &mut Gezgin, p: &Pencere, kalici: bool| { g.oniz.birak_yollar(&l); g.silinen.extend(l.iter().cloned()); let l2 = l.clone(); g.is_yap(p, true, move |b| isler::sil(l, kalici, b), move |g, _, _| for y in &l2 { g.silinen.remove(y); }) };
        if ftp { self.sor(Soru::onay(&format!("{ne} sunucudan silinsin mi?"), "Sunucuda geri dönüşüm kutusu yok; bu işlem geri alınamaz.", "Sunucudan sil", true, move |g, p| yap(g, p, true)), p) }
        else if kalici { self.sor(Soru::onay(&format!("{ne} kalıcı olarak silinsin mi?"), "Geri dönüşüm kutusuna gitmez; bu işlem geri alınamaz.", "Kalıcı olarak sil", true, move |g, p| yap(g, p, true)), p) }
        else {
            // kutuya gidemeyecekse (USB bellek, ağ, kutuya sığmayan) silmeden önce sorulur
            let (posta, l) = (p.posta::<Gezgin>(), self.yer().secili_yollar());
            self.silinen.extend(l.iter().cloned());
            isler::silme_engeli(l.clone(), move |e| posta.gonder(move |g, p| {
                for y in &l { g.silinen.remove(y); }
                match e { None => yap(g, p, false), Some(n) => g.sor(Soru::onay(&format!("{ne} kalıcı olarak silinsin mi?"), &format!("{}. Bu işlem geri alınamaz.", n.trim_end_matches('.')), "Kalıcı olarak sil", true, move |g, p| yap(g, p, true)), p) }
            }));
        }
    }
    /// Basılı tutulan tuşun yinelemesi yalnız gezinirken ve yazarken geçerlidir: Del, Enter, Ctrl+V gibi işler bir basışta bir kez yapılır.
    pub fn tekrarsiz(&self, t: u16, p: &Pencere) -> bool { !matches!(VIRTUAL_KEY(t), VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_TAB | VK_BACK) && !p.girdi(|g| g.yaziliyor()).unwrap_or(false) }
    pub fn geri_al(&mut self, yinele: bool, p: &Pencere) {
        if if yinele { isler::yinele_adi() } else { isler::geri_adi() }.is_none() { return self.bildir(if yinele { "Yinelenecek işlem yok" } else { "Geri alınacak işlem yok" }.into(), false, p) }
        self.oniz.hepsini_birak();
        self.is_yap(p, true, move |b| if yinele { isler::yinele(b) } else { isler::geri_al(b) }, |_, _, _| {})
    }

    // ---------- ad verme, yeni öğe
    pub fn adlandir(&mut self, p: &Pencere) {
        if yol::liste(&self.yer().yol) { return }
        let l = self.yer().secililer();
        match l.len() {
            0 => {}
            1 => {
                let y = self.yer_mut();
                let (no, ad, klasor) = (l[0].no, yol::ad(&l[0].ad).to_string(), l[0].klasor);
                let uz = if klasor { ad.len() } else { yol::govde(&ad).len() };
                y.adlanan = Some(super::sekme::Adlandirma { no, metin: ad });
                y.odak = y.gor.iter().position(|s| s.no == no);
                y.getir = true;
                self.odakla(p, move |g| g.metin_araligi(kutu_id(AD), 0, uz));
                p.yenile();
            }
            _ => { let yer = self.yer(); let var = if yer.arama.is_some() { Default::default() } else { yer.hepsi.iter().filter(|s| !yer.secim.var(s.no)).map(|s| s.ad.to_lowercase()).collect() }; let t = Toplu { metin: format!("{} #", if l[0].klasor { &l[0].ad } else { yol::govde(&l[0].ad) }), yollar: yer.secili_yollar(), l, var, hazir: Default::default() }; self.sor(Soru::Toplu(t), p) }
        }
    }
    /// Satırdaki ad kutusu: kabul et ya da vazgeç. Geçersiz ad kutuda, odak kutuda kalır.
    pub fn ad_bitir(&mut self, sag: bool, kabul: bool, p: &Pencere) {
        let y = self.bolme_mut(sag);
        let Some(a) = y.adlanan.take() else { return };
        let (no, yer) = (y.no, y.yol.clone());
        let s = y.gor.iter().find(|s| s.no == a.no).cloned();
        let ad = a.metin.trim_end().to_string();
        if let (true, Some(s)) = (kabul, s) {
            let eski = yol::ad(&s.ad).to_string();
            if !ad.is_empty() && a.metin != eski {
                if let Some(h) = yol::ad_hatasi(&ad) { self.bolme_mut(sag).adlanan = Some(a); self.sagda = sag; self.odakla(p, |g| g.odakla(kutu_id(AD))); return self.bildir(h.into(), true, p) }
                let tam = s.tam(&yer);
                self.oniz.birak_yollar(std::slice::from_ref(&tam));
                let yeni = yol::birlestir(&yol::ust(&tam), &ad);
                self.is_yap(p, true, move |b| isler::adlandir(tam, ad, b), move |g, _, s| if s.tamam { if let Some(y) = g.bul(no) { if !y.yollari_sec(std::slice::from_ref(&yeni)) { y.sec_sonra = Some((vec![yeni], false)) } } });
            }
        }
        self.odakla(p, move |g| if g.odakta(kutu_id(AD)) || g.odak() == 0 { g.odakla(liste_id(sag)) }); // kullanıcı başka kutuya geçtiyse orada kalır
        self.bekleyeni_isle(no, p);
        p.yenile();
    }
    pub fn yeni(&mut self, klasor: bool, p: &Pencere) {
        let y = self.yer();
        if !y.yazilir() || !klasor && yol::ftp(&y.yol) { return }
        let (g, u) = if klasor { ("Yeni klasör", "") } else { ("Yeni metin belgesi", ".txt") };
        let ad = bos_ad(g, u, |a| y.hepsi.iter().any(|s| s.ad.to_lowercase() == a.to_lowercase()));
        let (no, yer) = (y.no, y.yol.clone());
        let tam = yol::birlestir(&yer, &ad);
        if !y.suz.is_empty() { self.yer_mut().suz.clear(); self.duzenle(no, p) }
        self.is_yap(p, true, move |b| if klasor { isler::klasor_yap(yer, ad, b) } else { isler::dosya_yap(yer, ad, b) }, move |g, p, s| if s.tamam { let yeni = s.yeni.first().cloned().unwrap_or(tam); if let Some(y) = g.bul(no) { y.sec_sonra = Some((vec![yeni], true)); if y.yukleme.is_none() { g.secilecegi_sec(no, false, p) } } });
    }
    pub fn toplu_uygula(&mut self, t: Toplu, p: &Pencere) { let l = t.adlar(); self.oniz.birak_yollar(&t.yollar); let l = t.yollar.iter().cloned().zip(l).collect(); self.is_yap(p, true, move |b| isler::toplu_adlandir(l, b), |_, _, _| {}) }

    // ---------- zip, boyut, özellikler
    pub fn zip(&mut self, ac: bool, p: &Pencere) {
        let (l, posta) = (self.yer().secili_yollar(), p.posta::<Gezgin>());
        let Some(ilk) = l.first().cloned() else { return };
        let tek_klasor = self.yer().secililer().first().is_some_and(|s| s.klasor);
        is(move || {
            let (ust, ad) = (yol::ust(&ilk), yol::ad(&ilk));
            let hedef = yol::birlestir(&ust, &bos_ad(if tek_klasor { ad } else { yol::govde(ad) }, if ac { "" } else { ".zip" }, |a| std::path::Path::new(&yol::birlestir(&ust, a)).exists()));
            posta.gonder(move |g, p| g.is_yap(p, true, move |b| if ac { isler::zip_ac(ilk, hedef, b) } else { isler::zip(l, hedef, b) }, |_, _, _| {}));
        });
    }
    /// Seçili öğenin yanına kısayolunu koyar.
    pub fn kisayol(&mut self, p: &Pencere) {
        let Some(y) = self.yer().secili_yollar().into_iter().next() else { return };
        self.is_yap(p, true, move |b| isler::kisayol_yap(y.clone(), yol::ust(&y), b), |_, _, _| {})
    }
    pub fn boyut_hesapla(&mut self, p: &Pencere) {
        let y = self.yer();
        let (no, yer, posta, l) = (y.no, y.yol.clone(), p.posta::<Gezgin>(), y.secililer());
        let l: Vec<(u32, String)> = l.iter().filter(|s| s.klasor).map(|s| (s.no, s.tam(&yer))).collect();
        let Some((_, ilk)) = l.first().cloned() else { return };
        let n = l.len();
        self.is_yap(p, false, move |b| {
            let i = super::depo::Iptal::default();
            let i2 = i.clone();
            is_yolda(std::path::Path::new(&ilk), move || {
                // binlerce klasörde her sonuç ayrı postalanırsa arayüz özeti binlerce kez toplar
                let (mut hazir, mut son) = (vec![], None::<std::time::Instant>);
                for (k, (sno, y)) in l.into_iter().enumerate() {
                    let ad = yol::ad(&y).to_string();
                    let vakti = son.is_none_or(|s| s.elapsed().as_millis() > 100);
                    if vakti { son = Some(std::time::Instant::now()); let b2 = b.clone(); ui(move || b2(IsDurum::Suruyor(super::depo::Ilerleme { ne: "Boyut hesaplanıyor".into(), oran: if n > 1 { k as f32 / n as f32 } else { -1.0 }, ayrinti: ad }))) }
                    let (t, _, _) = icerik_topla_esz(&y, &i2);
                    if i2.edildi() { break }
                    hazir.push((sno, t));
                    if vakti || k + 1 == n { let h = std::mem::take(&mut hazir); posta.gonder(move |g, _| if let Some(y) = g.bul(no) { y.boyutlar.extend(h); y.ozetle() }) }
                }
                ui(move || b(IsDurum::Bitti(super::depo::Sonuc { tamam: true, ..Default::default() })));
            });
            i
        }, |_, _, _| {});
    }
    /// Seçilenlerin, seçim yoksa klasörün özellikleri.
    pub fn ozellikler(&mut self, p: &Pencere) {
        let (yer, mut l) = (self.yer().yol.clone(), self.yer().secili_yollar());
        if l.is_empty() { l.push(yer.clone()) }
        if l.iter().any(|y| yol::sanal(y)) { return }
        self.sor(Soru::Ozellik(Box::new(Ozellik::yeni(l, p))), p)
    }
    pub fn yol_kopyala(&mut self, yalniz_ad: bool, p: &Pencere) {
        let y = self.yer();
        let l = if y.secim.adet() == 0 { if y.yol == yol::PC || y.yol == yol::AG { return } vec![y.yol.clone()] } else { y.secili_yollar() };
        pano::yazi_koy(&l.iter().map(|y| if yalniz_ad { yol::ad(y) } else { y }).collect::<Vec<_>>().join("\r\n"));
        self.bildir(if l.len() == 1 { if yalniz_ad { "Ad kopyalandı" } else { "Yol kopyalandı" }.into() } else { format!("{} {}", bicim::sayi(l.len() as u64), if yalniz_ad { "ad kopyalandı" } else { "yol kopyalandı" }) }, false, p);
    }

    // ---------- görünüm
    pub fn karo_degis(&mut self, p: &Pencere) { self.karo = !self.karo; for y in self.sekmeler.iter_mut().chain(self.ikinci.as_mut()) { y.getir = y.odak.is_some(); if !y.getir { (y.kay, y.kay_kur) = (0.0, true) } } self.kaydet(p); p.yenile() }
    pub fn gizli_degis(&mut self, p: &Pencere) { self.gizli = !self.gizli; let a = self.aktif; for (i, y) in self.sekmeler.iter_mut().enumerate() { if i != a { y.izleyici = None } } if let Some(y) = self.ikinci.as_mut().filter(|_| !self.cift) { y.izleyici = None } self.yenile(p) }
    pub fn oniz_degis(&mut self, p: &Pencere) { self.oniz_acik = !self.oniz_acik; if !self.oniz_acik { self.oniz.birak("") } self.kaydet(p); p.yenile() }
    pub fn yan_degis(&mut self, p: &Pencere) { self.yan_acik = !self.yan_acik; self.kaydet(p); p.yenile() }
    pub fn adres_ac(&mut self, p: &Pencere) { let y = &self.yer().yol; let m = if y == yol::PC || y == yol::AG { String::new() } else { y.clone() }; self.adres = Some(Adres { metin: m, ..Default::default() }); self.odakla(p, |g| g.metin_sec(kutu_id(ADRES))); p.yenile() }
    pub fn ara_odakla(&mut self, p: &Pencere) { self.adres = None; self.odakla(p, |g| g.metin_sec(kutu_id(ARA))); p.yenile() }
    pub fn adrese_git(&mut self, p: &Pencere) {
        let Some(a) = self.adres.take() else { return };
        let m = a.secili.and_then(|i| a.oneriler.get(i).cloned()).unwrap_or(a.metin);
        let y = yol::coz(&m, &self.yer().yol);
        self.git(yol::parolali(&m).unwrap_or(y), p)
    }
    /// Adres yazıldıkça alt klasör önerileri.
    pub fn oneri_iste(&mut self, p: &Pencere) {
        let simdi = self.yer().yol.clone();
        let Some(a) = &mut self.adres else { return };
        a.bilet += 1;
        a.secili = None;
        // önceki harfin taraması sürüyorsa bırakılır: büyük ya da yanıtsız klasörde taramalar birikmesin
        a.iptal.et();
        a.iptal = Default::default();
        let (b, posta, m, iptal) = (a.bilet, p.posta::<Gezgin>(), a.metin.clone(), a.iptal.clone());
        let Some(i) = m.rfind(['\\', '/']) else { a.oneriler.clear(); return };
        let (kok, bas) = (yol::coz(&m[..=i], &simdi), bicim::Aranan::yeni(&m[i + 1..]));
        if yol::sanal(&kok) { a.oneriler.clear(); return }
        is_yolda(std::path::Path::new(&kok.clone()), move || {
            let mut l = Vec::new();
            let _ = tara_esz(&kok, false, &iptal, |s| l.extend(s.into_iter().filter(|s| s.klasor && bas.basinda(&s.ad))));
            if iptal.edildi() { return }
            let l: Vec<String> = birlestir(None, l, &Default::default()).iter().take(8).map(|s| s.tam(&kok)).collect();
            posta.gonder(move |g, _| if let Some(a) = g.adres.as_mut().filter(|a| a.bilet == b) { a.oneriler = l });
        });
    }

    // ---------- klavye
    pub fn tus(&mut self, t: u16, ctrl: bool, shift: bool, alt: bool, p: &Pencere) -> bool {
        let v = VIRTUAL_KEY(t);
        if !self.sorular.is_empty() { return self.soru_tus(v, p) }
        let odak = p.girdi(|g| (g.odak(), g.yaziliyor())).unwrap_or_default();
        let sag = self.sagda;
        let listeye = |p: &Pencere| { p.girdi(|g| g.odakla(liste_id(sag))); };
        match (v, ctrl, shift, alt) {
            (VK_L, true, false, false) => self.adres_ac(p),
            (VK_F, true, false, false) | (VK_F3, false, false, false) => self.ara_odakla(p),
            (VK_T, true, false, false) => { let y = self.yer().hedef().to_string(); self.sekme_ac(y, p) }
            (VK_T, true, true, false) => self.sekme_geri_ac(p),
            (VK_W, true, false, false) => { let i = self.aktif; self.sekme_kapat(i, p) }
            (VK_TAB, true, _, false) => { let n = self.sekmeler.len(); let i = if shift { (self.aktif + n - 1) % n } else { (self.aktif + 1) % n }; self.sekme_sec(i, p) }
            (VK_N, true, true, false) => self.yeni(true, p),
            (VK_2, true, true, false) => self.karo_degis(p),
            (VK_H, true, false, false) => self.gizli_degis(p),
            (VK_P, false, false, true) => self.oniz_degis(p),
            (VK_LEFT, false, false, true) => self.geri(p),
            (VK_RIGHT, false, false, true) => self.ileri(p),
            (VK_UP, false, false, true) => self.yukari(p),
            (VK_F5, ..) => self.yenile(p),
            (VK_F6, ..) => self.cift_degis(p),
            _ if odak.0 == metin_gor::metin_id() && ctrl && !alt && matches!(v, VK_C | VK_A) => if let Some(m) = self.oniz.metin() { if v == VK_A { m.hepsini_sec() } else if let Some(s) = m.secili() { pano::yazi_koy(&s) } },
            _ if odak.1 => return self.yazarken(v, odak.0, p),
            (VK_ESCAPE, ..) => {
                if let Some(i) = self.isler.last() { i.iptal.et() }
                else if self.yer().arama.is_some() || !self.yer().suz.is_empty() { self.aramadan_cik(p) }
                else { self.yer_mut().birak() }
            }
            (VK_Y, true, false, false) | (VK_Z, true, true, false) => self.geri_al(true, p),
            (VK_Z, true, false, false) => self.geri_al(false, p),
            (VK_RETURN, false, false, true) => self.ozellikler(p),
            (VK_RETURN | VK_SPACE, false, ..) if odak.0 != 0 && odak.0 != liste_id(false) && odak.0 != liste_id(true) => return false, // odaktaki düğmenin
            (VK_RETURN, false, false, false) => self.ac(p),
            (VK_BACK, false, false, false) => self.yukari(p),
            (VK_DELETE, false, _, false) => self.sil(shift, p),
            (VK_F2, ..) => self.adlandir(p),
            (VK_C, true, true, false) => self.yol_kopyala(false, p),
            (VK_C | VK_INSERT, true, false, false) => self.kopyala(false, p),
            (VK_X, true, false, false) => self.kopyala(true, p),
            (VK_V, true, false, false) | (VK_INSERT, false, true, false) => self.yapistir(p),
            (VK_A, true, false, false) => { self.yer_mut().hepsini_sec(); listeye(p) }
            (VK_I, true, false, false) => self.yer_mut().ters_sec(),
            (VK_TAB, false, _, false) if self.cift => self.bolme_sec(!sag, p),
            (VK_APPS, ..) | (VK_F10, false, true, false) => { let k = self.odak_kutu; let m = self.menu(); if k.bos() { m.ac_farede(p) } else { m.ac_altinda(p, k) } }
            (VK_SPACE, true, false, false) => { if let Some(i) = self.yer().odak { self.yer_mut().sec(i, true, false) } }
            (VK_SPACE, false, ..) => {} // yazarak bulmaya aittir (Yazi)
            _ => return !alt && self.ok_tusu(v, ctrl, shift, p),
        }
        true
    }
    /// Metin kutusu odaktayken görünüme kalan tuşlar.
    fn yazarken(&mut self, v: VIRTUAL_KEY, id: u64, p: &Pencere) -> bool {
        let sag = self.sagda;
        let listeye = || { p.girdi(|g| g.odakla(liste_id(sag))); };
        if id == kutu_id(AD) {
            match v {
                VK_RETURN => self.ad_bitir(sag, true, p),
                VK_ESCAPE => self.ad_bitir(sag, false, p),
                VK_TAB => { let i = self.yer().odak; self.ad_bitir(sag, true, p); if let (Some(i), false) = (i, self.yer().adlanan.is_some()) { if i + 1 < self.yer().gor.len() { self.yer_mut().yalniz(i + 1); self.adlandir(p) } } }
                _ => return false,
            }
            return true;
        }
        if id == kutu_id(ADRES) {
            let Some(a) = &mut self.adres else { return false };
            let n = a.oneriler.len();
            match v {
                VK_RETURN => self.adrese_git(p),
                VK_ESCAPE => { self.adres = None; listeye() }
                VK_DOWN if n > 0 => a.secili = Some(a.secili.map_or(0, |i| (i + 1) % n)),
                VK_UP if n > 0 => a.secili = Some(a.secili.map_or(n - 1, |i| (i + n - 1) % n)),
                VK_TAB if n > 0 => { a.metin = format!("{}\\", a.oneriler[a.secili.unwrap_or(0)].trim_end_matches('\\')); let u = a.metin.len(); p.girdi(|g| g.metin_araligi(kutu_id(ADRES), u, u)); self.oneri_iste(p) }
                _ => return false,
            }
            return true;
        }
        match v {
            VK_ESCAPE => { self.aramadan_cik(p); listeye() }
            VK_RETURN => { self.ara(p); listeye() }
            VK_DOWN => { listeye(); if self.yer().secim.adet() == 0 { self.yer_mut().yalniz(0) } }
            _ => return false,
        }
        true
    }
    fn ok_tusu(&mut self, v: VIRTUAL_KEY, ctrl: bool, shift: bool, p: &Pencere) -> bool {
        let y = self.yer_mut();
        let (n, (s, sayfa)) = (y.gor.len(), y.duzen);
        let i = y.odak;
        let hedef = match v {
            VK_DOWN => i.map_or(0, |i| if i + s < n { i + s } else if i / s < (n - 1) / s { n - 1 } else { i }),
            VK_UP => i.map_or(0, |i| i.checked_sub(s).unwrap_or(i)),
            VK_RIGHT if s > 1 => i.map_or(0, |i| i + 1), VK_LEFT if s > 1 => i.map_or(0, |i| i.saturating_sub(1)),
            VK_HOME => 0, VK_END => usize::MAX,
            VK_NEXT => i.map_or(0, |i| i + s * sayfa.max(1)), VK_PRIOR => i.map_or(0, |i| i.saturating_sub(s * sayfa.max(1))),
            _ => return false,
        };
        if n == 0 { return true }
        let h = hedef.min(n - 1);
        if ctrl && !shift { y.odak = Some(h) } else { y.sec(h, false, shift) }
        y.getir = true;
        let sag = self.sagda;
        p.girdi(|g| g.odakla(liste_id(sag)));
        true
    }
    /// Listede yazılan harf: o harflerle başlayan sıradaki öğeye gider.
    pub fn harf(&mut self, k: char, p: &Pencere) -> bool {
        if !self.sorular.is_empty() || p.girdi(|g| g.yaziliyor()).unwrap_or(true) { return false }
        let (t, taze) = (dongu::zaman(), dongu::zaman() - self.yazma.1 < 1.0 && !self.yazma.0.is_empty());
        if k == ' ' && !taze { if let Some(i) = self.yer().odak { if !self.yer().secili(i) { self.yer_mut().yalniz(i) } } return true }
        let ayni_harf = taze && self.yazma.0.chars().all(|x| x == k);
        if !taze { self.yazma.0.clear() }
        self.yazma.0.push(k);
        self.yazma.1 = t;
        // aynı harfe art arda basmak o harfle başlayanlar arasında gezer
        let m = if ayni_harf { k.to_string() } else { self.yazma.0.clone() };
        let ileri = !taze || ayni_harf;
        if let Some(i) = self.yer().yazarak_bul(&m, ileri) { let y = self.yer_mut(); y.yalniz(i); y.getir = true }
        true
    }

    // ---------- sağ tık menüleri
    pub fn menu(&self) -> Menu<Gezgin> { if self.yer().secim.adet() > 0 { self.secim_menusu() } else { self.bos_menu() } }
    fn siralama_menusu(&self) -> Menu<Gezgin> {
        let (s, sag) = (self.yer().sira, self.sagda);
        [(Sutun::Ad, "Ad"), (Sutun::Tarih, "Değiştirilme"), (Sutun::Tur, "Tür"), (Sutun::Boyut, "Boyut")].into_iter().fold(Menu::yeni(), |m, (k, ad)| m.oge(ad, if s.sutun != k { menu::Isaret::Yok } else if s.ters { simge::OK_ALT.into() } else { simge::OK_UST.into() }, "", move |g: &mut Gezgin, p| g.sirala(sag, k, p)))
    }
    pub fn sirala_menusu(&self) -> Menu<Gezgin> { self.siralama_menusu() }
    pub fn yeni_menusu(&self) -> Menu<Gezgin> { let (y, f) = (self.yer().yazilir(), yol::ftp(&self.yer().yol)); Menu::yeni().oge("Yeni klasör", simge::KLASOR_EKLE, "Ctrl+Shift+N", |g: &mut Gezgin, p| g.yeni(true, p)).etkin(y).oge("Yeni metin belgesi", simge::METIN, "", |g, p| g.yeni(false, p)).etkin(y && !f) }
    fn secim_menusu(&self) -> Menu<Gezgin> {
        use simge::*;
        let y = self.yer();
        let (l, n) = (y.secililer(), y.secim.adet());
        let (yer, tek) = (y.yol.clone(), (n == 1).then(|| l[0].clone()));
        let (ftp, liste) = (yol::ftp(&yer), yol::liste(&yer));
        let klasor = tek.as_ref().filter(|s| s.klasor).map(|s| s.tam(&yer));
        let mut m = Menu::<Gezgin>::yeni().oge("Aç", if klasor.is_some() { KLASOR_ACIK } else { DIS_BAG }, "Enter", |g, p| g.ac(p));
        if let Some(d) = tek.as_ref().filter(|s| !s.klasor && !ftp) { let d = d.tam(&yer); m = m.oge("Birlikte aç…", UYGULAMALAR, "", move |_, _| surec(move || { let mut c = std::process::Command::new("rundll32.exe"); use std::os::windows::process::CommandExt; c.raw_arg(format!("shell32.dll,OpenAs_RunDLL {d}")); c })) }
        if let Some(k) = klasor {
            let (k2, k3, sik) = (k.clone(), k.clone(), self.sik_mi(&k));
            m = m.oge("Yeni sekmede aç", YENI_PENCERE, "", move |g, p| g.sekme_ac(k, p)).oge_ise(self.cift, "Diğer bölmede aç", IKI_BOLME, "", move |g, p| g.diger_bolmede_ac(k2, p));
            m = m.oge(if sik { "Sık kullanılanlardan kaldır" } else { "Sık kullanılanlara ekle" }, if sik { YILDIZ_KALDIR } else { YILDIZ }, "", move |g, p| g.sik_degis(k3, !sik, p));
        }
        if let Some(s) = &tek {
            let t = s.tam(&yer);
            if yer == yol::AG && (yol::ftp(&t) || yol::sunucu(&t)) && isler::ek_bilgi(&t).is_none_or(|a| a == "Sunucu" || a == "FTP sunucusu") { let t = t.clone(); m = m.oge(if yol::ftp(&t) { "Listeden kaldır ve parolayı unut" } else { "Listeden kaldır" }, COP, "", move |g, p| g.ag_unut(t, p)) }
            if liste && yol::kok(&t) && (yer == yol::AG || self.yerler.suruculer.iter().any(|s| s.ag && s.yol == t)) { let t = t.clone(); m = m.oge("Ağ sürücüsünün bağlantısını kes", AG, "", move |g, p| g.surucu_kes(t, p)) }
            if y.arama.is_some() { m = m.oge("Bulunduğu klasöre git", KLASOR, "", move |g, p| { let u = yol::ust(&t); g.git(u, p); g.yer_mut().sec_sonra = Some((vec![t], false)) }) }
        }
        if !liste {
            let diger = self.cift && !yol::liste(&self.bolme(!self.sagda).yol);
            m = m.ayrac().oge("Kes", KES, "Ctrl+X", |g, p| g.kopyala(true, p)).oge("Kopyala", KOPYALA, "Ctrl+C", |g, p| g.kopyala(false, p))
                .oge_ise(y.yazilir() && isler::pano_var(), "Yapıştır", YAPISTIR, "Ctrl+V", |g, p| g.yapistir(p))
                .oge_ise(ftp, "İndirilenler'e indir", INDIR, "", |g, p| { let (l, posta) = (g.yer().secili_yollar(), p.posta::<Gezgin>()); is_sonra(yerler::indirilenler_esz, move |h| posta.gonder(move |g, p| g.aktar(l, h, false, p))) })
                .oge_ise(diger, "Diğer bölmeye kopyala", IKI_BOLME, "", |g, p| g.diger_bolmeye(false, p)).oge_ise(diger, "Diğer bölmeye taşı", OK_SAG, "", |g, p| g.diger_bolmeye(true, p))
                .ayrac().oge(if n == 1 { "Yeniden adlandır" } else { "Toplu yeniden adlandır…" }, ADLANDIR, "F2", |g, p| g.adlandir(p));
            if ftp { m = m.oge("Sil", COP, "Del", |g, p| g.sil(true, p)).tehlikeli() }
            else {
                let zipli = tek.as_ref().is_some_and(|s| !s.klasor && yol::uzanti(&s.ad).eq_ignore_ascii_case(".zip"));
                m = m.oge("Sil", COP, "Del", |g, p| g.sil(false, p)).oge("Kalıcı olarak sil", menu::Isaret::Yok, "Shift+Del", |g, p| g.sil(true, p)).tehlikeli()
                    .ayrac().oge("Zip'e sıkıştır", ARSIV, "", |g, p| g.zip(false, p)).oge_ise(zipli, "Klasöre çıkar", PAKET, "", |g, p| g.zip(true, p))
                    .oge_ise(n == 1 && y.yazilir(), "Kısayol oluştur", KLASOR_EKLE, "", |g, p| g.kisayol(p))
                    .oge_ise(l.iter().any(|s| s.klasor), "Klasör boyutunu hesapla", HESAP, "", |g, p| g.boyut_hesapla(p));
            }
            m = m.ayrac().oge(if n == 1 { "Yolu kopyala" } else { "Yolları kopyala" }, BAG, "Ctrl+Shift+C", |g, p| g.yol_kopyala(false, p)).oge(if n == 1 { "Adı kopyala" } else { "Adları kopyala" }, YAZI, "", |g, p| g.yol_kopyala(true, p));
            if !ftp { let d = l[0].tam(&yer); m = m.oge("Windows Gezgini'nde göster", PENCERE, "", move |_, _| surec(move || { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new("explorer.exe"); c.raw_arg(format!("/select,\"{d}\"")); c })) }
        }
        let gercek = l.iter().all(|s| !yol::sanal(&s.tam(&yer)));
        m = m.oge_ise(gercek, "Özellikler", BILGI, "Alt+Enter", |g, p| g.ozellikler(p)).oge("Seçimi ters çevir", SEC_ALAN, "Ctrl+I", |g, _| g.yer_mut().ters_sec());
        // eklentilere binlerce yol vermek onları dakikalarca oyalar; bir kısmını vermek yanlış işi yapar
        if gercek && yer != yol::AG && n <= 1000 {
            // Windows'un menüsü tek klasörün öğeleri içindir (arama sonuçları dağınık olabilir)
            let t: Vec<String> = l.iter().map(|s| s.tam(&yer)).collect();
            let u = yol::ust(&t[0]);
            if t.iter().all(|x| yol::ust(x) == u) { m = m.ayrac().alt_gecikmeli("Diğer seçenekler", DAHA, kabuk_yukle(t, false, self.ekler.1)) }
        }
        m
    }
    fn bos_menu(&self) -> Menu<Gezgin> {
        use simge::*;
        let y = self.yer();
        let (yazilir, ftp) = (y.yazilir(), yol::ftp(&y.yol));
        let mut m = Menu::<Gezgin>::yeni();
        if yazilir {
            m = m.oge("Yapıştır", YAPISTIR, "Ctrl+V", |g, p| g.yapistir(p)).etkin(isler::pano_var()).oge("Yeni klasör", KLASOR_EKLE, "Ctrl+Shift+N", |g, p| g.yeni(true, p)).oge_ise(!ftp, "Yeni metin belgesi", METIN, "", |g, p| g.yeni(false, p)).ayrac();
            let d = y.yol.clone();
            m = m.oge_ise(!ftp, "Burada PowerShell aç", TERMINAL, "", move |_, _| surec(move || { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new("powershell.exe"); c.current_dir(PathBuf::from(d)).creation_flags(0x10); c }))
                .oge("Yolu kopyala", BAG, "Ctrl+Shift+C", |g, p| g.yol_kopyala(false, p)).oge_ise(!ftp, "Özellikler", BILGI, "Alt+Enter", |g, p| g.ozellikler(p));
        } else if yol::liste(&y.yol) { m = m.oge("Sunucuya bağlan…", AG, "", |g, p| g.sunucuya_baglan(p)).oge("Ağ sürücüsü bağla…", DISK, "", |g, p| g.surucu_bagla(p)) }
        m = m.ayrac();
        if let Some(a) = isler::geri_adi() { m = m.oge(&format!("Geri al: {a}"), GERI_AL, "Ctrl+Z", |g, p| g.geri_al(false, p)) }
        if let Some(a) = isler::yinele_adi() { m = m.oge(&format!("Yinele: {a}"), YINELE, "Ctrl+Y", |g, p| g.geri_al(true, p)) }
        m = m.alt("Sırala", SIRALA, self.siralama_menusu()).oge("Yenile", YENILE, "F5", |g, p| g.yenile(p)).oge("Tümünü seç", HEPSI, "Ctrl+A", |g, _| g.yer_mut().hepsini_sec());
        if yazilir && !ftp { m = m.ayrac().alt_gecikmeli("Diğer seçenekler", DAHA, kabuk_yukle(vec![y.yol.clone()], true, self.ekler.1)) }
        m
    }
    pub fn yan_menu(&self, y: String) -> Menu<Gezgin> {
        use simge::*;
        let (a, b, c) = (y.clone(), y.clone(), y.clone());
        Menu::<Gezgin>::yeni().oge("Yeni sekmede aç", YENI_PENCERE, "", move |g, p| g.sekme_ac(a, p))
            .oge_ise(!yol::sanal(&y), "Özellikler", BILGI, "", move |g, p| g.sor(Soru::Ozellik(Box::new(Ozellik::yeni(vec![b], p))), p))
            .oge_ise(y == yol::AG, "Sunucuya bağlan…", AG, "", |g, p| g.sunucuya_baglan(p))
            .oge_ise(self.sik_mi(&y), "Sık kullanılanlardan kaldır", YILDIZ_KALDIR, "", move |g, p| g.sik_degis(c, false, p))
    }
    pub fn sekme_menusu(&self, i: usize) -> Menu<Gezgin> {
        use simge::*;
        let no = self.sekmeler[i].no;
        let yeri = move |g: &Gezgin| g.sekmeler.iter().position(|y| y.no == no);
        let y = self.sekmeler[i].hedef().to_string();
        Menu::<Gezgin>::yeni().oge("Sekmeyi çoğalt", KOPYALA, "", move |g, p| g.sekme_ac(y, p)).oge("Kapatılan sekmeyi aç", GERI_AL, "Ctrl+Shift+T", |g, p| g.sekme_geri_ac(p)).etkin(!self.kapananlar.is_empty()).ayrac()
            .oge("Sekmeyi kapat", KAPAT, "Ctrl+W", move |g, p| if let Some(i) = yeri(g) { g.sekme_kapat(i, p) })
            .oge("Diğer sekmeleri kapat", menu::Isaret::Yok, "", move |g, p| { let mut i = g.sekmeler.len(); while i > 0 { i -= 1; if g.sekmeler[i].no != no { g.sekme_kapat(i, p) } } }).etkin(self.sekmeler.len() > 1)
    }

    // ---------- ağ
    pub fn sunucuya_baglan(&mut self, p: &Pencere) {
        self.sor(Soru::metin("Sunucuya bağlan", r"ftp://sunucu, ftps://sunucu ya da \\bilgisayar", "ftp://", "Bağlan", |g, p, m| if !matches!(m.trim(), "" | "ftp://" | "ftps://") { let y = yol::parolali(&m).unwrap_or_else(|| yol::coz(&m, yol::PC)); g.git(y, p) }), p)
    }
    fn surucu_bagla(&mut self, p: &Pencere) { self.is_yap(p, true, move |b| isler::surucu_bagla(String::new(), b), |_, _, _| {}) }
    /// Soruda sürücünün bağlı olduğu paylaşım da yazar.
    fn surucu_kes(&mut self, y: String, p: &Pencere) {
        let posta = p.posta::<Gezgin>();
        isler::ag_bilgisi(y.clone(), move |(_, unc)| posta.gonder(move |g, p| g.sor(Soru::onay(&format!("{} sürücüsünün bağlantısı kesilsin mi?", &y[..2]), &format!("{}Dosyalar sunucuda kalır; sürücü harfi kalkar.", unc.map_or(String::new(), |u| format!("{u}\n"))), "Bağlantıyı kes", false, move |g, p| g.is_yap(p, true, move |b| isler::surucu_kes(y, b), |_, _, _| {})), p)));
    }
    /// Listeden çıkarır; işlerin bellekte tuttuğu FTP parolası da unutulur.
    fn ag_unut(&mut self, y: String, p: &Pencere) { let posta = p.posta::<Gezgin>(); isler::ag_unut(y, move || posta.gonder(|g, p| g.yenile(p))) }
}
/// Klasörün altındaki her şey: (bayt, dosya, klasör). Bağlantıların içine girilmez, okunamayan atlanır.
pub fn icerik_topla_esz(y: &str, iptal: &super::depo::Iptal) -> (u64, u64, u64) {
    let (mut t, mut d, mut k, mut l) = (0, 0, 0, vec![y.to_string()]);
    while let Some(y) = l.pop() {
        if iptal.edildi() { break }
        let _ = tara_esz(&y, true, iptal, |s| for x in s { if x.klasor { k += 1; if x.oz & BAGLANTI == 0 { l.push(x.tam(&y)) } } else { d += 1; t += x.boyut } });
    }
    (t, d, k)
}
/// `zemin`: klasörün boş alanı. `genis`: sağ tıkta Shift basılıydı (Windows'un ek komutları da gelir).
fn kabuk_yukle(l: Vec<String>, zemin: bool, genis: bool) -> impl Fn(menu::MenuPosta<Gezgin>) + 'static {
    move |m| konak::kabuk_menusu_genis(l.iter().map(PathBuf::from).collect(), zemin, genis, move |no, l| m.doldur(if l.is_empty() { Menu::yeni().oge("Başka komut yok", menu::Isaret::Yok, "", |_: &mut Gezgin, _| {}).etkin(false) } else { kabuk_menusu(no, l) }))
}
fn kabuk_menusu(no: u64, l: Vec<konak::MenuOge>) -> Menu<Gezgin> {
    l.into_iter().fold(Menu::yeni(), |m, o| {
        let i = if o.isaretli { menu::Isaret::Onay } else { o.simge.into() };
        if o.ayrac { m.ayrac() } else if !o.alt.is_empty() { m.alt(&o.ad, i, kabuk_menusu(no, o.alt)).etkin(o.etkin) } else { m.oge(&o.ad, i, "", move |_: &mut Gezgin, _| konak::menu_calistir(no, o.komut)).etkin(o.etkin) }
    })
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn adlar() {
        assert_eq!([("Tatil #", 1, "x.JPG", false), ("Tatil #", 2, "y.png", false), ("Tatil #", 3, "k.v", true), ("Ad", 1, "a.txt", false)].map(|(d, s, a, k)| toplu_ad(d, s, 3, a, k)), ["Tatil 01.JPG", "Tatil 02.png", "Tatil 03", "Ad 01.txt"]);
        assert_eq!(toplu_ad("#-#", 7, 1000, "a", false), "0007-0007");
        assert_eq!(bos_ad("a", ".zip", |x| matches!(x, "a.zip" | "a (2).zip")), "a (3).zip");
    }
}
