//! Ekran görüntüsü aracı (kendi süreci): dondur, seç, üstüne çiz, kopyala / kaydet / sabitle / metnini al.
//!
//! Akış: ekranlar arka planda dondurulur → her ekrana bir katman (`gorunum`) → istek gelince katmanlar HEMEN gizlenir, iş arkada sürer,
//! sonucu `bildirim` söyler. Oturum, bildirim ve sabitlenen görüntü kalmayınca süreç biter; ekranın pikselleri onunla gider.
mod bildirim; mod cikti; mod ekran; mod gorunum; mod igne; mod isaret; mod oturum;
use crate::{ayarlar, cekirdek::*, sistem::tek};
use bildirim::Bildirim;
use cikti::{Kirpik, OkuHata};
use ekran::Px;
use gorunum::Yuzey;
use oturum::{Cikis, Islem, Oturum, Tercih};
use std::{cell::{Cell, RefCell}, panic::{AssertUnwindSafe, catch_unwind}, path::PathBuf, rc::Rc, sync::{Arc, atomic::{AtomicU32, Ordering::SeqCst}}};
use windows::{
    Win32::{
        Foundation::{E_FAIL, POINT},
        Graphics::Dwm::*,
        UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::*,
};

const DOSYA: &str = "yakala.txt";
const KANAL: &str = "yakala";

/// Süreci açık tutan her şey (oturum, süren iş, bildirim, sabitlenen görüntü) bir tane taşır; sonuncusu gidince süreç biter.
pub struct Canli(());
static CANLI: AtomicU32 = AtomicU32::new(0);
impl Canli { pub fn yeni() -> Canli { CANLI.fetch_add(1, SeqCst); Canli(()) } }
impl Drop for Canli { fn drop(&mut self) { if CANLI.fetch_sub(1, SeqCst) == 1 { ui(|| if CANLI.load(SeqCst) == 0 && !sinamada() { dongu::bitir(0) }) } } }

struct Acik { o: Rc<RefCell<Oturum>>, p: Vec<Pencere>, /** çıktı hazırlanıyor (katman gizli): ikinci istek alınmaz */ mesgul: Cell<bool>, _c: Canli }
#[derive(Default)]
struct Durum { acik: Option<Acik>, /** ekranlar şu an donduruluyor: çekimin sırası */ aliniyor: Option<(u32, Canli)>, sira: u32 }
thread_local! { static D: RefCell<Durum> = Default::default(); }

/// `--yakala`
pub fn calistir() -> ! {
    // sabitlenen görüntüsü ya da açık katmanı olan süreç varsa iş onundur. O daha açılıyorsa (yavaş disk: kilidi var, yanıtı yok) birkaç kez sorulur,
    // yoksa PrtSc'ye iki kez basan üst üste iki katman görürdü; o arada kapanırsa kilit bize geçer
    for _ in 0..8 { if tek::ilk_mi(KANAL) { break } if tek::gonder_esz(KANAL, &["cek".into()]) { dongu::bitir(0) } }
    al(false); // her şeyden önce: açık menüler ve ipuçları kaçmasın
    tek::dinle(KANAL, |_| ui(istek)); // döngüden önce: açılırken gelen ikinci PrtSc bizi bulsun
    dongu::baslat();
    ayarlar::yukle();
    aygit::isit(); // ekranlar kopyalanırken çizici de hazırlansın
    dongu::calistir();
    dongu::bitir(0)
}

/// PrtSc'ye yeniden basıldı.
fn istek() {
    if bildirim::hemen() || D.with(|d| d.borrow().aliniyor.is_some()) { return }
    let p = D.with(|d| d.borrow().acik.as_ref().map(|a| a.p.clone()));
    match p { Some(l) => if let Some(p) = l.iter().find(|p| p.gorunur()) { p.one_getir() }, None => { bildirim::kapat(); al(true) } }
}
/// Ekranları arka planda dondurur. `bekle`: kendi penceremiz az önce gizlendi, ekrandan silinmesini bekle.
fn al(bekle: bool) {
    let no = cekim_basla();
    is_sonra(move || {
        if bekle { unsafe { let _ = DwmFlush(); let _ = DwmFlush(); } }
        let r = ekran::dondur_esz();
        (r, imlec(), ayar::oku(DOSYA).map_or(Tercih::default(), |m| Tercih::coz(&m)))
    }, move |((e, p), f, t)| if suruyor(no) { ac(e, p, t, f) });
    // sürücü yanıt vermezse araç kilitli kalmasın: sonraki PrtSc yeniden denesin
    birazdan(move || { sonra(6000, move || sure_doldu(no)); });
}
fn cekim_basla() -> u32 { D.with(|d| { let mut d = d.borrow_mut(); d.sira += 1; d.aliniyor = Some((d.sira, Canli::yeni())); d.sira }) }
fn suruyor(no: u32) -> bool { D.with(|d| d.borrow().aliniyor.as_ref().is_some_and(|a| a.0 == no)) }
/// Yalnız kendi çekimini bırakır: biten çekimin bekçisi, o arada başlamış yenisini kesmez.
fn sure_doldu(no: u32) { if suruyor(no) { let _c = D.with(|d| d.borrow_mut().aliniyor.take()); hata("Ekran görüntüsü alınamadı", "Ekran yanıt vermiyor. Biraz sonra yeniden dene.", vec![]) } }
/// Tek işlik ayrı iş parçacığı (kabuk pencereleri). İş, dairesini kendisi yaşatır. İş parçacığını işçi kurar: arayüz çekirdeği ve antivirüsü beklemez.
fn tek_is(ad: &'static str, f: impl FnOnce() + Send + 'static) { is(move || { let s = Sta::yeni(ad); let t = s.clone(); s.calistir(move || { f(); drop(t) }) }) }

/// Her ekrana bir katman açar; imlecin ekranındaki klavyeyi alır.
fn ac(ekranlar: Vec<ekran::Ekran>, pencereler: Vec<Px>, tercih: Tercih, fare: (i32, i32)) {
    let _alinan = D.with(|d| d.borrow_mut().aliniyor.take());
    if ekranlar.is_empty() { return hata("Ekran görüntüsü alınamadı", "Kilit ekranında ya da yönetici izni sorulurken çekilemez.", vec![("Yeniden dene", Rc::new(|| al(true)))]) }
    let o = Rc::new(RefCell::new(Oturum::yeni(ekranlar, pencereler, tercih, fare)));
    let yerler: Vec<_> = o.borrow().ekranlar.iter().map(|e| (e.yer, e.olcek)).collect();
    let mut l = Vec::new();
    for (i, (y, olcek)) in yerler.iter().enumerate() {
        let a = Ayar { yer: Some((y.x, y.y)), ..Ayar::yeni(Tur::Panel, "Ekran görüntüsü", y.w as f32 / olcek, y.h as f32 / olcek) };
        let Ok(p) = Pencere::ac(a, Yuzey::yeni(i, o.clone(), Rc::new(cikis))) else { continue };
        p.yerlestir(y.x, y.y, y.w, y.h);
        if !sinamada() { p.dinle(WM_HOTKEY); let v = BOOL(1); for a in [DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_EXCLUDED_FROM_PEEK] { unsafe { let _ = DwmSetWindowAttribute(p.hwnd(), a, &v as *const _ as _, 4); } } }
        l.push(p);
    }
    if l.is_empty() { return hata("Ekran görüntüsü açılamadı", "Çizim başlatılamadı. Biraz sonra yeniden dene.", vec![]) }
    let i = o.borrow().ekran_no(fare).min(l.len() - 1);
    l.swap(i, 0);
    D.with(|d| d.borrow_mut().acik = Some(Acik { o, p: l, mesgul: Cell::new(false), _c: Canli::yeni() }));
    goster();
    // katman gelmeden sürüklemeye başlanmışsa oradan sürdür
    if !sinamada() && pencere::sol_basili() { if let Some(o) = D.with(|d| d.borrow().acik.as_ref().map(|a| a.o.clone())) { { let mut b = o.borrow_mut(); b.fare = imlec(); b.basti(false); } erken_izle(o, || (imlec(), pencere::sol_basili())) } }
}
fn imlec() -> (i32, i32) { let mut f = POINT::default(); unsafe { let _ = GetCursorPos(&mut f); } (f.x, f.y) }
/// Basış katmandan önceydi: fareyi o anki pencere tutar, hareket ve bırakma bize gelmez. Bırakılana kadar farenin kendisine bakılır.
fn erken_izle(o: Rc<RefCell<Oturum>>, oku: impl Fn() -> ((i32, i32), bool) + 'static) {
    sonra(15, move || {
        {
            let mut b = o.borrow_mut();
            if matches!(b.islem, Islem::Yok) { return }
            let (f, basili) = oku();
            if f == b.fare && basili { drop(b); return erken_izle(o, oku) }
            b.fare = f;
            b.kaydi();
            if !basili { if matches!(b.islem, Islem::Alan { asildi: false, .. }) { b.islem = Islem::Yok } else { b.birakti() } }
        }
        pencere::hepsini_yenile();
        erken_izle(o, oku)
    });
}
fn goster() {
    let Some(l) = D.with(|d| d.borrow().acik.as_ref().map(|a| { a.mesgul.set(false); a.p.clone() })) else { return };
    // etkin olacak en son: klavye onda kalır
    for p in l.iter().rev() { p.goster() }
    if sinamada() { return }
    // Windows odağı vermediyse Esc'yi genel kısayol olarak al: katmandan her zaman çıkılır
    sonra(150, move || unsafe { if l[0].gorunur() && !l.iter().any(|p| p.hwnd() == GetForegroundWindow()) { let _ = RegisterHotKey(Some(l[0].hwnd()), 1, MOD_NOREPEAT, VK_ESCAPE.0 as u32); } });
}
fn gizle() { D.with(|d| if let Some(a) = &d.borrow().acik { for p in &a.p { if !sinamada() { unsafe { let _ = UnregisterHotKey(Some(p.hwnd()), 1); } } p.gizle() } }) }
/// Katmanları kapatır; dondurulmuş ekranların belleği burada bırakılır.
fn kapat() { gizle(); if let Some(a) = D.with(|d| d.borrow_mut().acik.take()) { for p in &a.p { p.kapat() } } }

fn cikis(c: Cikis) {
    // çıktı hazırlanırken (katman gizli) kuyrukta kalmış ikinci istek: basılı tutulan Ctrl+S iki dosya yazmasın. Vazgeçmek her zaman olur
    let kapatir = matches!(c, Cikis::Vazgec | Cikis::DuzenDegisti | Cikis::Gecikme(_) | Cikis::RenkKopyala(_));
    let Some(o) = D.with(|d| d.borrow().acik.as_ref().filter(|a| kapatir || !a.mesgul.get()).map(|a| a.o.clone())) else { return };
    let secim = o.borrow().secim;
    {
        let mut b = o.borrow_mut();
        if let (Some(s), false) = (secim, matches!(c, Cikis::Vazgec | Cikis::DuzenDegisti)) { b.tercih.alan = Some(s) }
        let (m, canli) = (b.tercih.yaz(), Canli::yeni());
        is(move || { ayar::yaz(DOSYA, &m); drop(canli) });
    }
    match c {
        Cikis::Vazgec => return kapat(),
        Cikis::DuzenDegisti => { kapat(); return hata("Ekran düzeni değişti", "Görüntü artık ekrana uymuyor, yeniden çek.", vec![("Yeniden çek", Rc::new(|| al(true)))]) }
        Cikis::Gecikme(sn) => { kapat(); let canli = Canli::yeni(); return bildirim::say(sn, move |cek| { if cek { al(true) } drop(canli) }) }
        Cikis::RenkKopyala(r) => { kapat(); return yazi_kopyala(r, "Renk kopyalandı") }
        _ => {}
    }
    let Some(secim) = secim else { return };
    gizle(); // önce ekran geri gelsin, birleştirme ve kodlama sonra
    D.with(|d| if let Some(a) = &d.borrow().acik { a.mesgul.set(true) });
    // metin, üstüne çizilenler harfleri örtmesin diye temiz resimden okunur
    let h = cikti::hazirla(&o.borrow(), c != Cikis::Oku);
    // çökse de katman geri gelir: "meşgul" kalsaydı sonraki PrtSc'ler hiçbir şey yapmazdı
    arkada(move || catch_unwind(AssertUnwindSafe(|| h.and_then(cikti::birlestir))).unwrap_or_else(|_| Err(E_FAIL.into())), move |r| {
        let Ok(k) = r else { goster(); return hata("Görüntü hazırlanamadı", "Çizimler resme eklenemedi. Yeniden dene.", vec![]) };
        let k = Arc::new(k);
        if c != Cikis::Farkli { kapat() }
        match c {
            Cikis::Kopyala => kopyala(k),
            Cikis::Kaydet => kaydet(k),
            Cikis::Igne => if !igne::ac(k.clone(), secim) { hata("Sabitlenemedi", "Çizim başlatılamadı. Görüntü kaybolmadı, dosyaya kaydedebilirsin.", vec![("Dosyaya kaydet", Rc::new(move || kaydet(k.clone())))]) },
            Cikis::Oku => oku(k),
            Cikis::Farkli => farkli(k),
            _ => {}
        }
    });
}

// ---------- işler (arka planda; sonucu bildirimle)
fn arkada<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, g: impl FnOnce(T) + Send + 'static) { let c = Canli::yeni(); is_sonra(f, move |s| { g(s); drop(c) }) }
type Eylemler = Vec<(&'static str, Rc<dyn Fn()>)>;
fn tamam(baslik: &str, alt: &str, kucuk: Option<Resim>, eylemler: Eylemler) { bildirim::goster(Bildirim { baslik: baslik.into(), alt: alt.into(), hata: false, kucuk, eylemler }) }
fn hata(baslik: &str, alt: &str, eylemler: Eylemler) { bildirim::goster(Bildirim { baslik: baslik.into(), alt: alt.into(), hata: true, kucuk: None, eylemler }) }
/// Bildirimdeki küçük resim: karenin tamamını bellekte tutma.
fn kucuk(r: &Resim) -> Option<Resim> { let o = (336.0 / r.en as f32).max(224.0 / r.boy as f32).min(1.0); resim::kucult(r, ((r.en as f32 * o) as u32).clamp(1, 2000), ((r.boy as f32 * o) as u32).clamp(1, 2000)).ok() }
fn boyut(k: &Kirpik) -> String { format!("{} × {}", k.r.en, k.r.boy) }
/// Kodlayıcının hatası Windows'un dilinde ve tekniktir: kullanıcıya ne yapacağı söylenir, kod kayda yazılır.
fn kodla(k: &Kirpik, jpeg: bool) -> std::result::Result<Vec<u8>, String> { cikti::kodla_esz(k, jpeg).map_err(|e| { ayar::kaydet_satir("hata.txt", &format!("ekran görüntüsü kodlanamadı: {:08X}", e.code().0)); "Görüntü dosyaya çevrilemedi. Daha küçük bir alan seçip yeniden dene.".into() }) }

fn kopyala(k: Arc<Kirpik>) {
    let k2 = k.clone();
    arkada(move || (kodla(&k2, false).and_then(|p| cikti::panoya_esz(&k2, &p)), kucuk(&k2.r)), move |(s, r)| match s {
        Ok(()) => tamam("Kopyalandı", &boyut(&k), r, vec![]),
        Err(h) => { let (a, b) = (k.clone(), k); hata("Kopyalanamadı", &h, vec![("Yeniden dene", Rc::new(move || kopyala(a.clone()))), ("Dosyaya kaydet", Rc::new(move || kaydet(b.clone())))]) }
    })
}
/// Dosyaya yazar, eskisi gibi panoya da koyar. Biri olmazsa öbürü yine yapılır.
fn kaydet(k: Arc<Kirpik>) {
    let (k2, ad) = (k.clone(), cikti::dosya_adi());
    arkada(move || {
        let p = match kodla(&k2, false) { Ok(p) => Arc::new(p), Err(h) => return (Err(h), Ok(()), None) };
        (cikti::kaydet_esz(p.clone(), ad), cikti::panoya_esz(&k2, &p), kucuk(&k2.r))
    }, move |(d, pano, r)| match d {
        Ok(y) => kaydedildi(y, if pano.is_ok() { "Kaydedildi ve kopyalandı" } else { "Kaydedildi" }, r),
        Err(h) => { let (a, b) = (k.clone(), k); hata("Kaydedilemedi", &h, vec![("Farklı kaydet…", Rc::new(move || farkli(a.clone()))), ("Kopyala", Rc::new(move || kopyala(b.clone())))]) }
    })
}
fn kaydedildi(y: PathBuf, baslik: &str, r: Option<Resim>) {
    let ad = y.file_name().map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let (a, b) = (y.clone(), y.to_string_lossy().into_owned());
    tamam(baslik, &ad, r, vec![("Klasörde göster", Rc::new(move || cikti::klasorde_goster(a.clone()))), ("Yolu kopyala", Rc::new(move || yazi_kopyala(b.clone(), "Dosya yolu kopyalandı")))])
}
fn yazi_kopyala(m: String, baslik: &'static str) {
    // sınama kullanıcının panosuna dokunmaz (yazi_koy_esz sınama kipine bakmıyor)
    arkada(move || (sinamada() || pano::yazi_koy_esz(&m), m), move |(oldu, m)| if oldu { tamam(baslik, &m.split_whitespace().collect::<Vec<_>>().join(" "), None, vec![]) } else { hata("Kopyalanamadı", "Panoyu başka bir program kullanıyor.", vec![("Yeniden dene", Rc::new(move || yazi_kopyala(m.clone(), baslik)))]) })
}
/// Yer sorar. Vazgeçilirse katman çizimleriyle geri gelir.
fn farkli(k: Arc<Kirpik>) {
    let (c, ad) = (Canli::yeni(), cikti::dosya_adi());
    // Windows'un kaydetme penceresi kabuk eklentileri yükler: kendi iş parçacığında
    tek_is("farkli", move || {
        let s = catch_unwind(AssertUnwindSafe(|| cikti::yer_sor_esz(&ad).map(|y| {
            let jpeg = y.extension().is_some_and(|u| ["jpg", "jpeg"].iter().any(|j| u.eq_ignore_ascii_case(j)));
            let r = kodla(&k, jpeg).and_then(|v| cikti::yerine_yaz(&y, &v).map_err(|h| cikti::hata_yazisi(&h)));
            (r.map(|_| y), kucuk(&k.r))
        }))).unwrap_or(None);
        ui(move || {
            match s {
                None => goster(),
                Some((Ok(y), r)) => { kapat(); kaydedildi(y, "Kaydedildi", r) }
                Some((Err(h), _)) => { goster(); hata("Kaydedilemedi", &h, vec![]) }
            }
            drop(c)
        })
    })
}
fn oku(k: Arc<Kirpik>) {
    arkada(move || cikti::oku_esz(&k.r), |s| match s {
        Ok(m) if m.trim().is_empty() => hata("Yazı bulunamadı", "Yazıyı tam içine alan bir alan seç.", vec![]),
        Ok(m) => yazi_kopyala(m, "Metin kopyalandı"),
        Err(OkuHata::DilYok) => hata("Metin tanıma yüklü değil", "Windows'un dil ayarlarından Türkçe için metin tanımayı ekle.", vec![("Dil ayarlarını aç", Rc::new(|| if !sinamada() { is(|| unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:regionlanguage"), None, None, SW_SHOWNORMAL); }) }))]),
        Err(OkuHata::Olmadi) => hata("Metin okunamadı", "Daha küçük bir alan seçip yeniden dene.", vec![]),
    })
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::{bar::gorunum::sinama::saatte, cekirdek::{sahne::*, sinama_baslat, sinama_kur}, gok};
    use gorunum::sinama::sahte_ekran;
    use ekran::px;
    use std::path::Path;
    fn var(p: &Pencere, ad: &str) -> bool { Sahne { p: p.clone() }.var(ad) }
    fn ekran_ac(saat: f64) -> Sahne { ac_ile(saat, vec![sahte_ekran(px(0, 0, 1920, 1080), 1.5, vec![px(330, 170, 860, 620)])]) }
    fn ac_ile(saat: f64, e: Vec<ekran::Ekran>) -> Sahne { saatte(saat, 0x3A4A6B); sinama_kur(1.5); ac(e, vec![], Tercih::default(), (900, 500)); sahne_bul::<Yuzey>().expect("katman") }
    /// Bildirimi sahte masaüstünde gösterir; içindeki öğelerle birlikte verir.
    fn bildirim_bekle(ad: &str, baslik: &str) -> Sahne {
        let bul = || pencereler().into_iter().find(|p| var(p, baslik));
        assert!(dongu::bekle(8000, || { for p in pencereler() { p.ciz_kare() } bul().is_some() }), "bildirim gelmedi: {baslik}");
        let s = Sahne::al(bul().unwrap());
        assert!(!pencereler().iter().any(|p| p.ile::<Yuzey, _>(|_, _| ()).is_some() && p.gorunur()), "katman hemen gizlenir");
        let g = gok::simdi();
        let mut m = Masa::yeni(720, 330, [g.ust, g.orta, g.ufuk], Renk::h(0x2A2440));
        let r = s.p.goruntu().unwrap(); m.resim(&r, 720 - r.en as i32 - 12, 330 - r.boy as i32 - 12);
        m.kaydet(Path::new(&format!("target/yakala-bildirim-{ad}.png")));
        s
    }
    #[test] fn akis() {
        sinama_baslat();
        let sec = |s: &Sahne| s.surukle((224.0, 160.0), (520.0, 290.0));
        // kaydet: dosya yazılır, bildirimde klasör düğmesi
        let s = ekran_ac(17.0); sec(&s); s.tus(VK_S, true, false, false);
        let b = bildirim_bekle("kaydet", "Kaydedildi ve kopyalandı"); assert!(b.var("Klasörde göster") && b.var("Yolu kopyala"));
        assert!(b.durulma().is_some_and(|x| x < 1.0), "bildirim durulmuyor");
        assert!(D.with(|d| d.borrow().acik.is_none()), "dondurulmuş ekran bırakılır");
        let k = ayar::klasor().join("Ekran Görüntüleri");
        let d: Vec<_> = std::fs::read_dir(&k).unwrap().flatten().map(|d| d.path()).collect();
        let r = resim::coz_bellek(&std::fs::read(d.last().unwrap()).unwrap(), 5000).unwrap(); assert_eq!((r.1, r.2), (445, 196));
        let _ = std::fs::remove_dir_all(&k);
        assert_eq!(Tercih::coz(&ayar::oku(DOSYA).unwrap()).alan, Some(px(336, 240, 445, 196)));
        // farklı kaydet'ten vazgeçilince çizimler geri gelir
        let s = ekran_ac(12.0); sec(&s); s.t(VK_A); s.surukle((250.0, 180.0), (400.0, 250.0)); s.tus(VK_S, true, true, false);
        assert!(dongu::bekle(3000, || s.p.gorunur() && D.with(|d| d.borrow().acik.as_ref().is_some_and(|a| a.o.borrow().l.len() == 1))));
        // metin
        s.tikla("Metni al");
        assert!(dongu::bekle(25_000, || { for p in pencereler() { p.ciz_kare() } pencereler().iter().any(|p| var(p, "Metin kopyalandı") || var(p, "Metin tanıma yüklü değil")) }));
        if pencereler().iter().any(|p| var(p, "Metin kopyalandı")) { bildirim_bekle("metin", "Metin kopyalandı"); }
        // hata, düğmeleriyle
        saatte(22.0, 0x5B3A6E);
        hata("Kopyalanamadı", "Panoyu başka bir program kullanıyor. Biraz sonra yeniden dene.", vec![("Yeniden dene", Rc::new(|| {})), ("Dosyaya kaydet", Rc::new(|| {}))]);
        let b = bildirim_bekle("hata", "Kopyalanamadı"); assert!(b.durulma().is_some_and(|x| x < 1.0), "hata bildirimi durulmuyor"); b.tikla("Yeniden dene"); b.durul(); assert!(!b.p.acik());
        // başarı kendiliğinden kapanır
        tamam("Kopyalandı", "445 × 196", None, vec![]); let b = bildirim_bekle("kopya", "Kopyalandı"); b.p.girdi(|g| g.fare = None); for _ in 0..4 { b.zaman_ileri(1500.0) } assert!(!b.p.acik());
        ac(vec![], vec![], Tercih::default(), (0, 0)); bildirim_bekle("alinamadi", "Ekran görüntüsü alınamadı"); bildirim::kapat();
        gok::ani_sabitle(None);
    }
    /// Basılı tutulan Ctrl+S (ya da art arda iki istek) katman gizlenmeden ikinci kez gelir: tek dosya yazılmalı.
    #[test] fn cift_istek_tek_is() {
        sinama_baslat();
        let k = ayar::klasor().join("Ekran Görüntüleri"); let _ = std::fs::remove_dir_all(&k);
        let n0 = CANLI.load(SeqCst);
        let s = ekran_ac(17.0); s.surukle((224.0, 160.0), (520.0, 290.0));
        cikis(Cikis::Kaydet); cikis(Cikis::Kaydet); cikis(Cikis::Kopyala);
        bildirim_bekle("cift", "Kaydedildi ve kopyalandı");
        assert!(dongu::bekle(20_000, || CANLI.load(SeqCst) <= n0 + 1), "işler bitmedi");
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1, "aynı görüntü iki kez kaydedildi");
        bildirim::kapat(); let _ = std::fs::remove_dir_all(&k);
        // hazırlanamayan iş katmanı geri getirir: yeni istek yeniden kabul edilir
        let s = ekran_ac(17.0); s.surukle((224.0, 160.0), (520.0, 290.0));
        cikis(Cikis::Farkli); assert!(dongu::bekle(8000, || s.p.gorunur()), "vazgeçilen farklı kaydet katmanı geri getirir");
        cikis(Cikis::Kaydet); bildirim_bekle("cift2", "Kaydedildi ve kopyalandı");
        bildirim::kapat(); let _ = std::fs::remove_dir_all(&k); gok::ani_sabitle(None);
    }
    /// İlk çekimin 6 saniyelik bekçisi, o arada başlamış ikinci çekimi "ekran yanıt vermiyor" diye kesmemeli; geç gelen eski sonuç da yenisinin yerine açılmamalı.
    #[test] fn eski_cekim_yenisini_kesmez() {
        sinama_baslat(); saatte(9.0, 0x3A4A6B);
        let a = cekim_basla(); D.with(|d| d.borrow_mut().aliniyor.take());
        let b = cekim_basla();
        sure_doldu(a); assert!(!suruyor(a) && suruyor(b)); dongu::pompala(30);
        assert!(!pencereler().iter().any(|p| var(p, "Ekran görüntüsü alınamadı")), "yanlış hata gösterildi");
        sure_doldu(b); assert!(!suruyor(b)); bildirim_bekle("sure", "Ekran görüntüsü alınamadı"); bildirim::kapat(); dongu::pompala(10);
        gok::ani_sabitle(None);
    }
    /// Sabitlenen görüntüde basılı tutulan Ctrl+S her tekrarda yeni dosya yazmamalı.
    #[test] fn ignede_basili_tus_tek_dosya() {
        sinama_baslat(); saatte(17.0, 0x3A4A6B); sinama_kur(1.5);
        let k = ayar::klasor().join("Ekran Görüntüleri"); let _ = std::fs::remove_dir_all(&k);
        let n0 = CANLI.load(SeqCst);
        assert!(igne::ac(Arc::new(Kirpik { r: Resim::yeni(200, 120, vec![200; 200 * 120 * 4]), olcek: 1.5 }), px(100, 100, 200, 120)));
        let s = sahne_bul::<igne::Igne>().unwrap();
        for i in 0..6 { s.p.ile::<igne::Igne, _>(|v, p| v.olay(&Olay::Tus { tus: VK_S.0, ctrl: true, shift: false, alt: false, tekrar: i > 0 }, p)); }
        bildirim_bekle("igne", "Kaydedildi ve kopyalandı");
        assert!(dongu::bekle(20_000, || CANLI.load(SeqCst) <= n0 + 2), "işler bitmedi");
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1);
        s.p.kapat(); bildirim::kapat(); let _ = std::fs::remove_dir_all(&k); gok::ani_sabitle(None);
    }
    /// Ekran kapalıyken (kilit, uyku, düşen çizim aygıtı) kare çizilmez: bildirim ve geri sayım yine kendiliğinden biter, süreç açık kalmaz.
    #[test] fn cizilmeyen_bildirim_kapanir() {
        sinama_baslat(); saatte(22.0, 0x5B3A6E);
        let ileri = |ms: f64| { dongu::zaman_ileri(ms); dongu::pompala(20) };
        let n0 = CANLI.load(SeqCst);
        ac(vec![], vec![], Tercih::default(), (0, 0)); dongu::pompala(20); assert_eq!(CANLI.load(SeqCst), n0 + 1);
        ileri(8000.0); assert_eq!(CANLI.load(SeqCst), n0 + 1, "okunmadan kapandı");
        ileri(4200.0); ileri(300.0); assert_eq!(CANLI.load(SeqCst), n0, "çizilmeyen bildirim süreci açık tuttu");
        let c = Rc::new(Cell::new(0)); let k = c.clone(); bildirim::say(3, move |v| if v { k.set(k.get() + 1) });
        ileri(3100.0); assert_eq!(c.get(), 1, "çizilmeyen geri sayım bitmedi");
        // fare üstünde dururken bekler ama sonsuza kadar değil; o sırada kare de çizmez
        tamam("Kopyalandı", "445 × 196", None, vec![]); let b = bildirim_bekle("kopya", "Kopyalandı");
        b.fare(100.0, 60.0); assert!(b.durulma().is_some_and(|x| x < 0.5)); for _ in 0..5 { ileri(1500.0) } assert!(b.p.acik() && b.p.gorunur(), "okunurken kapandı");
        for _ in 0..30 { ileri(2600.0) } assert!(!b.p.acik(), "unutulan fare bildirimi hiç kapatmadı");
        gok::ani_sabitle(None);
    }
    /// Fareye katman gelmeden basıldıysa bırakma iletisi başka programa gider: seçim, düğme basılı değilken fareyi izlememeli.
    #[test] fn erken_surukleme_biter() {
        sinama_baslat();
        let o = || Rc::new(RefCell::new(Oturum::yeni(vec![sahte_ekran(px(0, 0, 800, 600), 1.0, vec![])], vec![], Tercih::default(), (100, 100))));
        let izle = |o: &Rc<RefCell<Oturum>>, l: &[((i32, i32), bool)]| { let l = RefCell::new(l.to_vec()); o.borrow_mut().basti(false); erken_izle(o.clone(), move || { let mut l = l.borrow_mut(); if l.len() > 1 { l.remove(0) } else { l[0] } }); for _ in 0..8 { dongu::zaman_ileri(20.0); dongu::pompala(1) } };
        let a = o(); izle(&a, &[((150, 140), true), ((300, 260), true), ((320, 280), false)]);
        assert!(matches!(a.borrow().islem, Islem::Yok), "seçim bırakılan fareyi izliyor"); assert_eq!(a.borrow().secim, Some(px(100, 100, 221, 181)));
        let a = o(); izle(&a, &[((101, 100), false)]); assert!(matches!(a.borrow().islem, Islem::Yok) && a.borrow().secim.is_none(), "sürüklenmeyen basış başka programındı");
        sinama_kur(1.5); gok::ani_sabitle(None);
    }
    #[test] fn geri_sayim() {
        sinama_baslat(); saatte(7.6, 0x3A4A6B);
        let c = Rc::new(RefCell::new(vec![]));
        let k = c.clone(); bildirim::say(3, move |v| k.borrow_mut().push(v));
        let s = bildirim_bekle("sayim", "Vazgeç"); s.zaman_ileri(1100.0); bildirim_bekle("sayim2", "Vazgeç"); assert!(c.borrow().is_empty());
        assert!(s.durulma().is_some_and(|x| x < 0.5), "geri sayım saniyede bir kareyle yetinmeli"); assert!(c.borrow().is_empty());
        s.zaman_ileri(2000.0); assert_eq!(*c.borrow(), [true]); assert!(!s.p.acik());
        let k = c.clone(); bildirim::say(5, move |v| k.borrow_mut().push(v)); bildirim_bekle("sayim", "Vazgeç").tikla("Vazgeç"); assert_eq!(*c.borrow(), [true, false]);
        let k = c.clone(); bildirim::say(10, move |v| k.borrow_mut().push(v)); assert!(bildirim::hemen()); s.durul(); assert_eq!(c.borrow().len(), 3); assert!(!bildirim::hemen());
        gok::ani_sabitle(None);
    }
    #[test] fn sabitle() {
        sinama_baslat();
        let e = sahte_ekran(px(0, 0, 1920, 1080), 1.5, vec![px(330, 170, 860, 620)]);
        let zemin = Resim::yeni(1920, 1080, e.resim.veri().to_vec());
        let s = ac_ile(17.2, vec![e]); s.surukle((224.0, 160.0), (520.0, 290.0)); s.tikla("Ekrana sabitle");
        let s = sahne_bul::<igne::Igne>().expect("iğne");
        assert_eq!((s.p.yer(), s.p.boyut_px()), ((336 - 24, 240 - 24), (445 + 48, 196 + 48)), "tam kesildiği yerde");
        assert!(s.durulma().is_some_and(|x| x < 1.0), "sabitlenen görüntü durulmuyor");
        s.surukle((100.0, 60.0), (400.0, 260.0)); assert_eq!(s.p.yer(), (312 + 450, 216 + 300));
        s.tekerle(100.0, 60.0, 3.0); let b = s.p.boyut_px(); assert!((b.0 - 48 - 592).abs() <= 1, "{b:?}");
        s.fare(100.0, 60.0); assert!(s.durulma().is_some_and(|x| x < 1.0), "büyütülmüş, fare üstünde: durulmuyor");
        // AltGr+C (Ctrl+Alt) kopyalama kısayolu değildir
        let n0 = CANLI.load(SeqCst); s.tus(VK_C, true, false, true); assert_eq!(CANLI.load(SeqCst), n0, "AltGr+C kopyalama başlattı");
        let mut m = Masa::yeni(1920, 1080, [Renk::SIYAH; 3], Renk::SIYAH); m.resim(&zemin, 0, 0); m.koy(&s.p); m.kaydet(Path::new("target/yakala-igne.png"));
        s.sag_tikla_yer(100.0, 60.0); let q = sahne_bul::<menu::MenuGorunum>().unwrap(); q.kaydet(Path::new("target/yakala-igne-menu.png"), Some((Renk::h(0x223344), Renk::h(0x334455)))); q.tikla("Özgün boyut"); s.durul();
        assert_eq!(s.p.boyut_px(), (445 + 48, 196 + 48));
        s.t(VK_ESCAPE); assert!(!s.p.acik());
        gok::ani_sabitle(None);
    }
    #[test] fn olay_firtinasi() {
        for t in 1..=20 { let _s = ekran_ac(17.2); firtina_ile(t, 300, |ad, o| t % 3 == 0 || !["Kapat", "Vazgeç"].contains(&ad) && !matches!(o, Olay::Tus { tus: 27 | 13, .. })); for p in pencere::pencereler() { p.kapat() } dongu::pompala(5); }
        gok::ani_sabitle(None);
    }
}
