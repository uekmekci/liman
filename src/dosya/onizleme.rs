//! Önizleme bölmesi: resim, metin, ses / video; ötekiler için küçük resim ya da simge. Altında dosyanın bilgileri.
use super::{bicim, depo::Iptal, gezgin::*, isler::{self, IsDurum}, metin_gor::MetinGor, oynatici::*, simgeler::*, tara::*, yol};
use crate::{ayarlar, cekirdek::*, klasor, sistem::konak};
use std::{path::Path, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}};

const METINLER: [&str; 55] = [".txt", ".md", ".log", ".ini", ".cfg", ".conf", ".csv", ".tsv", ".json", ".xml", ".xaml", ".yml", ".yaml", ".toml", ".html", ".htm", ".css", ".js", ".ts", ".jsx", ".tsx", ".cs", ".csproj", ".sln", ".props", ".c", ".h", ".cpp", ".hpp", ".java", ".kt", ".gradle", ".py", ".rb", ".go", ".rs", ".php", ".sql", ".sh", ".bat", ".cmd", ".ps1", ".reg", ".gitignore", ".srt", ".svg", ".vtt", ".tex", ".lua", ".swift", ".url", ".inf", ".nfo", ".diff", ".lock"];
const MEDYALAR: [&str; 14] = [".mp3", ".wav", ".wma", ".m4a", ".aac", ".flac", ".mp4", ".m4v", ".mov", ".avi", ".wmv", ".mkv", ".webm", ".3gp"];
const KENAR: u32 = 1400;

#[derive(Default)]
pub enum Icerik { #[default] Bos, Bekliyor, Simge(Option<Resim>), /** kendi simgesi; sıradan bir klasör mü */ Klasor(Option<Resim>, bool), Resim(Resim), Metin(MetinGor), Medya(Oynatici) }
#[derive(Default)]
pub struct Onizleme { anahtar: Option<(String, i64, u64)>, bilet: u64, iptal: Iptal, pub icerik: Icerik, pub ad: String, pub satirlar: Vec<(&'static str, String)>, pub ek: Option<(&'static str, String)>, bas: f64, birakilan: Option<Arc<AtomicBool>>, /** başlayacak işin dokunduğu yollar (boş: her yer); `is_yap` işe taşır */ pub tutulan: Vec<String> }

/// Yol, işin dokunduğu yerlerden birinde mi.
fn tutar(l: &[String], tam: &str) -> bool { l.iter().any(|t| t.is_empty() || yol::icinde(tam, t)) }
impl Onizleme {
    fn birak_medya(&mut self) { if let Icerik::Medya(m) = &self.icerik { self.birakilan = Some(m.kapandi.clone()); self.icerik = Icerik::Bos; self.anahtar = None } }
    /// Sürücüdeki (boş: her yerdeki) dosyayı bırakır; yalnız ses / video dosyayı açık tutar.
    pub fn birak(&mut self, kok: &str) { if self.anahtar.as_ref().is_some_and(|a| a.0.starts_with(kok)) { self.birak_medya() } }
    /// Bu öğeler silinecek, taşınacak ya da adları değişecek.
    pub fn birak_yollar(&mut self, l: &[String]) { self.tutulan.extend_from_slice(l); if self.anahtar.as_ref().is_some_and(|a| l.iter().any(|y| yol::icinde(&a.0, y))) { self.birak_medya() } }
    /// Geri alma: hangi dosyalara dokunacağı bilinmez.
    pub fn hepsini_birak(&mut self) { self.tutulan.push(String::new()); self.birak_medya() }
    /// İş sürerken açılmayan ses / video şimdi açılır.
    pub fn is_bitti(&mut self, l: &[String]) { if self.anahtar.as_ref().is_some_and(|a| uzantisi(&a.0, &MEDYALAR) && tutar(l, &a.0)) { self.anahtar = None } }
    /// Bırakılan dosya gerçekten kapandı mı.
    pub fn serbest(&self) -> bool { self.birakilan.as_ref().is_none_or(|b| b.load(Relaxed)) }
    pub fn metin(&mut self) -> Option<&mut MetinGor> { if let Icerik::Metin(m) = &mut self.icerik { Some(m) } else { None } }
}

/// Bilgi satırları: tür, boyut, tarih, yer.
fn bilgiler(s: &Satir, tam: &str, boyut: Option<u64>) -> Vec<(&'static str, String)> {
    let ust = yol::ust(tam);
    let mut l = vec![("Tür", tur_yazi(s, tam))];
    if yol::kok(tam) { if let Some(e) = &s.ek { l.push(("Boş alan", e.trim_end_matches(" boş").into())) } l.push(("Toplam", bicim::boyut(s.boyut))); return l }
    if let Some(b) = boyut.filter(|_| !yol::sunucu(tam)) { l.push(("Boyut", bicim::boyut(b))) }
    if s.tarih > 0 { l.push(("Değiştirilme", bicim::tarih(s.tarih))) }
    if ust != yol::PC && ust != yol::AG { l.push(("Konum", ust)) }
    l
}
/// Tür sütunundaki yazı.
pub fn tur_yazi(s: &Satir, tam: &str) -> String {
    if let Some(e) = isler::ek_bilgi(tam) { return e }
    if let Some(e) = s.ek.as_ref().filter(|_| !yol::kok(tam)) { return e.clone() }
    if yol::kok(tam) { "Sürücü".into() } else if yol::ftp(tam) && yol::ftp_ayir(tam).1.is_empty() { "FTP sunucusu".into() } else if yol::sunucu(tam) { "Bilgisayar".into() }
    else if yol::ftp(tam) && !s.klasor && s.oz & BAGLANTI != 0 { "Bağlantı".into() } else if s.klasor { if yol::sunucu(&yol::ust(tam)) { "Paylaşım" } else { "Klasör" }.into() } else { bicim::tur(yol::uzanti(&s.ad)) }
}

impl Gezgin {
    /// Seçim değiştiyse yeni önizlemeyi hazırlatır. Hızlı gezinirken yalnız son öğe yüklenir.
    pub fn oniz_guncelle(&mut self, p: &Pencere) {
        let y = self.yer();
        let tek = y.tek().cloned();
        let anahtar = tek.as_ref().map(|s| (s.tam(&y.yol), s.tarih, s.boyut));
        let o = &self.oniz;
        if let (Some(a), Some(b)) = (&anahtar, &o.anahtar) { if a.0 == b.0 && (a == b || matches!(o.icerik, Icerik::Medya(_))) { // boyut hesaplandıysa satırlar tazelensin
            if let Some(s) = &tek { let b = y.boyutu(s); self.oniz.satirlar = bilgiler(s, &a.0, b); self.oniz.satirlar.extend(self.oniz.ek.clone()) } return } }
        if anahtar == o.anahtar { return }
        let ayni_dosya = matches!((&anahtar, &o.anahtar), (Some(a), Some(b)) if a.0 == b.0);
        let boyut = tek.as_ref().and_then(|s| y.boyutu(s));
        self.oniz.iptal.et();
        self.oniz.birak_medya();
        let o = &mut self.oniz;
        o.bilet += 1;
        (o.iptal, o.anahtar, o.ek, o.bas) = (Iptal::default(), anahtar, None, dongu::zaman());
        let (Some(s), Some((tam, ..))) = (tek, o.anahtar.clone()) else { o.icerik = Icerik::Bos; o.satirlar.clear(); return };
        o.ad = yol::ad(&s.ad).to_string();
        o.satirlar = bilgiler(&s, &tam, boyut);
        if !ayni_dosya { o.icerik = Icerik::Bekliyor }
        let (b, posta) = (o.bilet, p.posta::<Gezgin>());
        let uzak = yol::ftp(&tam);
        sonra(if uzak { 250 } else { 60 }, move || posta.gonder(move |g, p| if g.oniz.bilet == b { g.oniz_yukle(s, tam, p) }));
    }
    fn oniz_yukle(&mut self, s: Arc<Satir>, tam: String, p: &Pencere) {
        let (b, iptal, posta) = (self.oniz.bilet, self.oniz.iptal.clone(), p.posta::<Gezgin>());
        let resimli = uzantisi(&s.ad, &RESIMLER);
        let metinli = uzantisi(&s.ad, &METINLER) || yol::uzanti(&s.ad).is_empty() && s.boyut < 65_536;
        let ek = move |ad: &'static str, d: String| posta.gonder(move |g, _| if g.oniz.bilet == b { g.oniz.ek = Some((ad, d)) });
        let koy = move |i: Icerik| posta.gonder(move |g, _| if g.oniz.bilet == b { g.oniz.icerik = i });
        let simge = move |y: String| ui(move || konak::simge(&y, 256, move |r| koy(Icerik::Simge(r))));
        if yol::ftp(&tam) && !s.klasor && (resimli || metinli) && s.boyut <= 8 << 20 {
            ek("Durum", "İndiriliyor…".into());
            let _ = isler::uzak_indir(tam, Arc::new(move |d| if let IsDurum::Bitti(r) = d { let s = s.clone(); posta.gonder(move |g, p| if g.oniz.bilet == b { g.oniz.ek = None; match r.yeni.first().filter(|_| r.tamam) { Some(y) => { let y = y.clone(); g.yerel_oniz(s, y, resimli, p) } None => { g.oniz.ek = Some(("Durum", "Önizlenemedi".into())); g.oniz.icerik = Icerik::Simge(None) } } }) }));
            return;
        }
        if yol::sanal(&tam) { self.oniz.icerik = Icerik::Simge(None); return }
        if s.klasor {
            // sıradan klasör mü, kendi simgesi mi var: örnek klasörünkiyle karşılaştırılır
            let kok = yol::kok(&tam);
            konak::simge(&tam, 256, move |r| konak::simge(&klasor_ornegi(), 256, move |o| { let siradan = !kok && r.as_ref().map(|r| &r.veri) == o.as_ref().map(|o| &o.veri); koy(Icerik::Klasor(r, siradan)) }));
            if yol::kok(&tam) { return }
            return is_yolda(Path::new(&tam.clone()), move || { let mut n = 0usize; let r = tara_esz(&tam, false, &iptal, |l| { n += l.len(); if n > 100_000 { iptal.et() } }); if r.is_ok() || n > 100_000 { ek("İçerik", if n == 0 { "Boş".into() } else { format!("{}{}", oge(n.min(100_000)), if n > 100_000 { "den çok" } else { "" }) }) } });
        }
        if s.bulutta() { ek("Durum", "İçeriği bulutta: açınca iner".into()); return simge(tam) }
        if uzantisi(&s.ad, &MEDYALAR) { if self.isler.iter().any(|x| tutar(&x.tutulan, &tam)) { return simge(tam) } self.oniz.icerik = Icerik::Medya(Oynatici::yeni(&tam, 960, posta)); return }
        if resimli || metinli { return self.yerel_oniz(s, tam, resimli, p) }
        konak::kucuk_resim(&tam.clone(), 512, move |r| match r { Some(r) => koy(Icerik::Resim(r)), None => simge(tam) });
    }
    fn yerel_oniz(&mut self, s: Arc<Satir>, tam: String, resimli: bool, p: &Pencere) {
        let (b, posta) = (self.oniz.bilet, p.posta::<Gezgin>());
        is_yolda(Path::new(&tam.clone()), move || {
            isci_hazirla();
            let r = if resimli { resim::coz(Path::new(&tam), KENAR).ok().map(|(r, w, h)| (Icerik::Resim(r), Some(("Boyutlar", format!("{w} × {h} piksel"))))) } else { MetinGor::esz(Path::new(&tam)).filter(|_| s.boyut > 0).map(|m| (Icerik::Metin(m), None)) };
            posta.gonder(move |g, _| {
                if g.oniz.bilet != b { return }
                match r { Some((i, e)) => (g.oniz.icerik, g.oniz.ek) = (i, e), None => {
                    g.oniz.ek = Some(("Durum", if s.boyut == 0 { "Dosya boş".into() } else { "Önizlenemedi".into() }));
                    konak::simge(&tam, 256, move |r| posta.gonder(move |g, _| if g.oniz.bilet == b { g.oniz.icerik = Icerik::Simge(r) }));
                } }
            });
        });
    }

    pub fn oniz_ciz(&mut self, c: &mut Ciz, k: Kutu) {
        let t = t();
        // sol kenarından tutup genişlet
        let e = c.bolge_ayrinti(kimlik("oniz-boy"), kutu(k.x - 4.0, k.y, 8.0, k.h), Imlec::YatayBoyut, false, "Önizleme genişliği", Rol::Kaydirici);
        if e.surukle.is_some() { if let Some(f) = c.fare() { self.oniz_en = (k.sag_x() - f.x).clamp(240.0, 720.0).min(c.alan.w * 0.5); c.surdur() } }
        if e.birakti { let p = c.p.clone(); self.kaydet(&p) }
        let g = c.gec(kimlik("oniz-boy-g"), e.uzerinde || e.surukle.is_some());
        c.dolgu(kutu(k.x - 1.0, k.my() - 24.0, 3.0, 48.0), 1.5, t.yazi.alfa(0.35 * g));
        let mut a = kutu(k.x + 16.0, k.y + 4.0, k.w - 32.0, k.h - 12.0);
        let (n, boyut) = self.yer().ozet;
        if n != 1 {
            let (s, m) = if n == 0 { (simge::GOZ, "Önizlemek için bir dosya seç".to_string()) } else { (simge::HEPSI, format!("{} seçili{}", oge(n), if boyut > 0 { format!(", {}", bicim::boyut(boyut)) } else { String::new() })) };
            return bos_durum(c, a, s, &m);
        }
        let bilinen = self.oniz.anahtar.as_ref().and_then(|a| self.bilinen_simge(&a.0));
        let o = &mut self.oniz;
        let satirlar: Vec<_> = o.satirlar.iter().chain(o.ek.as_ref().filter(|e| !o.satirlar.iter().any(|x| x.0 == e.0))).cloned().collect();
        const ETIKET: f32 = 92.0;
        let yb = yz(15.0).kalin(600).renk(t.yazi).sar(20.0).ustte();
        let ad_h = olc_sarili(&o.ad, yb, a.w).min(60.0);
        let deger = yz(13.0).renk(t.yazi).sar(18.0).ustte();
        let hs: Vec<f32> = satirlar.iter().map(|(_, d)| olc_sarili(d, deger, a.w - ETIKET).clamp(18.0, 54.0)).collect();
        let bilgi_h = ad_h + 10.0 + hs.iter().map(|h| h + 6.0).sum::<f32>();
        let ust = kutu(a.x, a.y, a.w, (a.h - bilgi_h - 16.0).max(60.0));
        // içerik kendi boyunda; bilgiler hemen altında
        let alt = match &mut o.icerik {
            Icerik::Bos => ust.y,
            Icerik::Bekliyor => { if c.zaman - o.bas > 0.3 { c.yazi(kutu(ust.x, ust.y, ust.w, 120.0), "Hazırlanıyor…", yz(12.0).orta().renk(t.soluk)); } else { c.sonra(300) } ust.y + 136.0 }
            Icerik::Klasor(_, siradan) if ayarlar::klasor() > 0 && (*siradan || bilinen.is_some()) => { let b = kutu(ust.x, ust.y + 12.0, ust.w, 112.0); klasor::ciz(c, b.ortala(112.0, 112.0), ayarlar::klasor(), false, bilinen, 1.0); b.alt_y() + 12.0 }
            Icerik::Simge(r) | Icerik::Klasor(r, _) => { let b = kutu(ust.x, ust.y + 12.0, ust.w, 112.0); match r { Some(r) => { c.resim_sigdir(b.ortala(96.0, 96.0), r, 1.0); } None => c.simge_kalin(b.ortala(56.0, 56.0), simge::DOSYA, t.soluk, 1.6) } b.alt_y() + 12.0 }
            Icerik::Resim(r) => {
                let ol = (ust.w * c.olcek / r.en as f32).min(ust.h.min(ust.w * 1.3) * c.olcek / r.boy as f32).min(1.0);
                let (w, h) = (r.en as f32 * ol / c.olcek, r.boy as f32 * ol / c.olcek);
                let b = c.px_kutu(kutu(ust.x + (ust.w - w) / 2.0, ust.y + if h < 64.0 { 24.0 } else { 0.0 }, w, h));
                if w > 48.0 { c.katman(b, 8.0, 1.0, |c| c.resim(b, r, 1.0)) } else { c.resim(b, r, 1.0) }
                b.alt_y() + if h < 64.0 { 40.0 } else { 16.0 }
            }
            Icerik::Metin(m) => { let b = kutu(ust.x, ust.y, ust.w, ust.h); c.dolgu(b, 8.0, Renk::SIYAH.alfa(0.16)); m.ciz(c, b); b.alt_y() + 16.0 }
            Icerik::Medya(m) => medya_ciz(c, m, ust),
        };
        a.ust(alt - a.y);
        c.yazi(kutu(a.x, a.y, a.w, 60.0), &o.ad, yb);
        a.ust(ad_h + 10.0);
        for ((e, d), h) in satirlar.iter().zip(hs) {
            let mut s = a.ust(h);
            c.yazi(s.sol(ETIKET), e, yz(12.0).renk(t.soluk).sar(18.0).ustte());
            c.yazi(s, d, deger);
            a.ust(6.0);
        }
    }
}
/// Boş durum: simge ve tek cümle.
pub fn bos_durum(c: &mut Ciz, k: Kutu, s: Simge, m: &str) {
    let t = t();
    let y = yz(13.0).renk(t.soluk).orta().sar(19.0).ustte();
    let w = k.w.min(340.0);
    let h = olc_sarili(m, y, w);
    let b = k.ortala(w, 36.0 + 12.0 + h);
    let b = Kutu { y: k.y + (k.h - b.h) * 0.42, ..b };
    c.simge_kalin(kutu(b.x, b.y, b.w, 36.0), s, t.soluk.alfa(0.75), 1.5);
    c.yazi(kutu(b.x, b.y + 48.0, b.w, h + 4.0), m, y);
}
fn medya_ciz(c: &mut Ciz, m: &Oynatici, k: Kutu) -> f32 {
    let t = t();
    let d = kilit(&m.durum).clone();
    let y = match &d.kare {
        Some(r) => { let o = (k.w / r.en as f32).min((k.h - 48.0).max(40.0) / r.boy as f32); let b = kutu(k.x + (k.w - r.en as f32 * o) / 2.0, k.y, r.en as f32 * o, r.boy as f32 * o); c.resim_kapla(b, 8.0, r, 1.0); b.alt_y() }
        None => { let b = kutu(k.x, k.y, k.w, 120.0); c.simge_kalin(b.ortala(44.0, 44.0), if d.hata { simge::UYARI } else { simge::MUZIK }, t.soluk.alfa(0.75), 1.6); b.alt_y() }
    };
    let mut s = kutu(k.x, y + 8.0, k.w, 36.0);
    if d.hata { c.yazi(s, "Bu dosya burada oynatılamıyor", yz(12.0).orta().renk(t.soluk)); return s.alt_y() + 12.0 }
    if c.simge_dugme_ayrinti(kimlik("oynat"), s.sol(36.0), if d.oynuyor { simge::DURAKLAT } else { simge::OYNAT }, if d.oynuyor { "Duraklat" } else { "Oynat" }, false, d.hazir).tik { m.oynat(!d.oynuyor) }
    let z = format!("{} / {}", sure(d.konum), sure(d.sure));
    let w = olc(&z, yz(12.0).esit()).0;
    c.yazi(s.sag(w), &z, yz(12.0).esit().sona().renk(t.soluk));
    s.sol(8.0); s.sag(12.0);
    if d.sure > 0.0 {
        let e = c.bolge_ayrinti(kimlik("medya-yer"), s, Imlec::El, true, "Oynatma yeri", Rol::Kaydirici);
        let mut o = (d.konum / d.sure).clamp(0.0, 1.0) as f32;
        if e.basti || e.surukle.is_some() { if let Some(f) = c.fare() { o = ((f.x - s.x) / s.w).clamp(0.0, 1.0); m.git(o as f64 * d.sure) } }
        c.dolgu(kutu(s.x, s.my() - 1.0, s.w, 2.0), 1.0, t.secili);
        c.dolgu(kutu(s.x, s.my() - 1.0, s.w * o, 2.0), 1.0, t.vurgu);
        c.daire(n(s.x + s.w * o, s.my()), 5.0, Renk::BEYAZ);
        bilesen::halka(c, &e, 8.0);
    }
    s.alt_y() + 12.0
}
