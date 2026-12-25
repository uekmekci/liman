//! Kalıcı ayarlar (ayarlar.txt: anahtar=değer) ve bunlardan kurulan tema. Eski sürümün tema.txt / sehir.txt dosyaları ilk açılışta alınır.
use crate::{cekirdek::*, gok};
use std::{cell::{Cell, RefCell}, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub struct Ayarlar {
    /// Gövde rengi; yoksa duvar kâğıdından.
    pub renk: Option<Renk>,
    /// Duvar kâğıdının son bilinen baskın rengi (araç süreçleri beklemeden doğru renkle açılsın).
    pub duvar: Renk,
    /// Barın saydamlığı (0-0.9).
    pub saydam: f32,
    /// 0 cam, 1 tam şeffaf, 2 buzlu.
    pub bar: u8,
    /// 0 alt, 1 üst, 2 sol, 3 sağ.
    pub konum: u8,
    /// 0 pil, 1 bellek, 2 işlemci, 3 gizli.
    pub gosterge: u8,
    /// Bar çekilince ufuk çizgisi ekranın kenarında kalsın.
    pub cizgi: bool,
    /// Barda saat: 0 masaüstü saati örtülüyken, 1 her zaman, 2 hiç.
    pub bar_saat: u8,
    /// Masaüstü saati: 0 ufuk, 1 kalın, 2 gizli, 3 saniyeli, 4 analog, 5 dikey, 6 saniye halkası.
    pub saat_stil: u8,
    /// 0 küçük, 1 orta, 2 büyük.
    pub saat_boyut: u8,
    /// Hava: kart görünsün mü, dar mı; şehir (boş: konumdan).
    pub hava: bool, pub hava_dar: bool, pub sehir: String,
    /// Bir şey çalarken ekranın üstündeki ince bar.
    pub parca: bool,
    /// Canlandırmalar (Windows'un kendi ayarı da kapatır).
    pub canli: bool,
    /// Klasör görünümü: 0 Windows'un simgesi, 1-5 bizim çizimlerimiz (`klasor::STILLER`).
    pub klasor: u8,
    /// Yeni sürüm çıkınca haber ver.
    pub guncelle: bool,
    /// Açılışta Windows görev çubuğunu gizle.
    pub cubuk_gizle: bool,
    /// Bu sürümün tanımadığı satırlar (daha yeni bir sürümün ayarları): olduğu gibi geri yazılır.
    pub diger: String,
}
impl Default for Ayarlar {
    fn default() -> Self { Ayarlar { renk: None, duvar: Renk::h(0x3A4A6B), saydam: 0.10, bar: 0, konum: 0, gosterge: 0, cizgi: true, bar_saat: 0, saat_stil: 0, saat_boyut: 1, hava: true, hava_dar: false, sehir: String::new(), parca: true, canli: true, klasor: 0, guncelle: true, cubuk_gizle: true, diger: String::new() } }
}
/// Hazır renkler (Ayarlar penceresinde); ilki "duvar kâğıdından" seçeneğidir ve listede yoktur.
pub const RENKLER: [u32; 8] = [0x17181D, 0x2B2A33, 0x1B2B4A, 0x4A2F1A, 0x35214F, 0x1B3F2F, 0x4F2036, 0x3A3A3F];
pub const RENK_ADI: [&str; 8] = ["Kömür", "Arduvaz", "Gece mavisi", "Kestane", "Mürdüm", "Çam", "Vişne", "Duman"];

const DOSYA: &str = "ayarlar.txt";
impl Ayarlar {
    pub fn coz(m: &str) -> Ayarlar {
        let mut a = Ayarlar::default();
        for (s, (k, d)) in m.trim_start_matches('\u{feff}').lines().filter_map(|s| Some((s, s.split_once('=')?))) {
            let d = d.trim();
            let say = |en: u8, y: u8| d.parse::<u8>().map_or(y, |v| v.min(en));
            match k.trim() {
                "renk" => a.renk = Renk::coz(d), "duvar" => if let Some(r) = Renk::coz(d) { a.duvar = r },
                "saydam" => a.saydam = d.parse::<f32>().ok().filter(|v| v.is_finite()).map_or(a.saydam, |v| v.clamp(0.0, 0.9)),
                "bar" => a.bar = say(2, a.bar), "konum" => a.konum = say(3, a.konum), "gosterge" => a.gosterge = say(3, a.gosterge), "cizgi" => a.cizgi = d == "1", "bar_saat" => a.bar_saat = say(2, a.bar_saat),
                "saat_stil" => a.saat_stil = say(6, a.saat_stil), "saat_boyut" => a.saat_boyut = say(2, a.saat_boyut), "hava" => a.hava = d == "1", "hava_dar" => a.hava_dar = d == "1", "sehir" => a.sehir = d.to_string(),
                "parca" => a.parca = d == "1", "canli" => a.canli = d == "1", "klasor" => a.klasor = say(5, a.klasor), "guncelle" => a.guncelle = d == "1", "cubuk_gizle" => a.cubuk_gizle = d == "1",
                k if !k.is_empty() && a.diger.len() < 4096 => { a.diger.push_str(s.trim()); a.diger.push_str("\r\n") }
                _ => {}
            }
        }
        a
    }
    pub fn yaz(&self) -> String {
        let b = |v: bool| v as u8;
        format!("renk={}\r\nduvar={}\r\nsaydam={:.2}\r\nbar={}\r\nkonum={}\r\ngosterge={}\r\ncizgi={}\r\nbar_saat={}\r\nsaat_stil={}\r\nsaat_boyut={}\r\nhava={}\r\nhava_dar={}\r\nsehir={}\r\nparca={}\r\ncanli={}\r\nklasor={}\r\nguncelle={}\r\ncubuk_gizle={}\r\n{}",
            self.renk.map_or("duvar".into(), Renk::yaz), self.duvar.yaz(), self.saydam, self.bar, self.konum, self.gosterge, b(self.cizgi), self.bar_saat, self.saat_stil, self.saat_boyut, b(self.hava), b(self.hava_dar), self.sehir.replace(['\r', '\n'], " "), b(self.parca), b(self.canli), self.klasor, b(self.guncelle), b(self.cubuk_gizle), self.diger)
    }
    /// 2.x'in tema.txt'si: renk;saydamlık;bar;konum;gösterge;saat stili;saat boyutu;dar hava
    pub fn eskiden(tema: &str, sehir: &str, pil_var: bool) -> Ayarlar {
        let mut a = Ayarlar { gosterge: !pil_var as u8, sehir: sehir.trim().to_string(), ..Default::default() };
        let p: Vec<&str> = tema.trim().split(';').collect();
        let say = |i: usize, en: u8| p.get(i).and_then(|s| s.trim().parse::<u8>().ok()).map(|v| v.min(en));
        // eski varsayılan renk ve saydamlık: yeni varsayılana (duvar kâğıdı) geç
        a.renk = p.first().and_then(|s| Renk::coz(s)).filter(|r| !matches!(r.yaz().as_str(), "#0C0C0E" | "#241F1F"));
        if let Some(s) = p.get(1).and_then(|s| s.trim().parse::<f32>().ok()).filter(|s| (s - 0.60).abs() > 0.001) { a.saydam = s.clamp(0.0, 0.9) }
        (a.bar, a.konum) = (say(2, 2).unwrap_or(0), say(3, 3).unwrap_or(0));
        if let Some(g) = say(4, 3) { a.gosterge = g }
        if p.len() >= 8 { (a.saat_stil, a.saat_boyut, a.hava_dar) = (say(5, 6).unwrap_or(0), say(6, 2).unwrap_or(1), p[7].trim() == "1") }
        a
    }
}

thread_local! {
    static A: RefCell<Ayarlar> = RefCell::new(Ayarlar::default());
    static DINLE: RefCell<Vec<Rc<dyn Fn(&Ayarlar)>>> = const { RefCell::new(Vec::new()) };
    static KAYIT: Cell<usize> = const { Cell::new(0) };
    static SAYAC: Cell<u32> = const { Cell::new(0) }; // burada yapılan değişiklikler
    static EKSIK: RefCell<Option<String>> = const { RefCell::new(None) }; // dosya var ama açılışta okunamadı: eldeki varsayılanlar (burada yazılı) kullanıcının değil
}
pub fn al() -> Ayarlar { A.with(|a| a.borrow().clone()) }
/// Klasör görünümü (çizimde her klasör için sorulur: ayarların tamamı kopyalanmasın).
pub fn klasor() -> u8 { A.with(|a| a.borrow().klasor) }
/// Değişen her ayarda çağrılır (arayüz iş parçacığında).
pub fn dinle(f: impl Fn(&Ayarlar) + 'static) { DINLE.with(|d| d.borrow_mut().push(Rc::new(f))) }
/// Okur ve temayı kurar. Süreç başında bir kez.
pub fn yukle() {
    let m = ayar::oku_hali(DOSYA);
    let okunamadi = m == ayar::Okuma::Okunamadi;
    let a = match m { ayar::Okuma::Metin(m) => Ayarlar::coz(&m), _ => Ayarlar::eskiden(&ayar::oku("tema.txt").unwrap_or_default(), &ayar::oku("sehir.txt").unwrap_or_default(), crate::sistem::olcum::pil().is_some()) };
    A.with(|x| *x.borrow_mut() = a);
    if okunamadi { EKSIK.set(Some(al().yaz())); eksigi_tamamla(3000) }
    if let Some((k, b)) = crate::masaustu::sakli_gok() { gok::kur(k, b) }
    uygula()
}
/// Aralığı katlanarak ~6 dakika denenir; sonrası uyanışta ya da başka sürecimiz haber verince.
fn eksigi_tamamla(ms: u32) { sonra(ms, move || if EKSIK.with_borrow(|e| e.is_some()) { yenile(); if ms < 190_000 { eksigi_tamamla(ms * 2) } }); }
/// Başka bir sürecimiz ayarı değiştirdi: yeniden oku. Bu arada burada da değişen varsa (daha yazılmadı) dosyadaki eskidir.
pub fn yenile() {
    // bizim yazmamız yoldayken ya da okuma sürerken değişen ayar, okunandan yenidir
    let (yazilan, sayac) = (kilit(&YAZILAN).iter().any(|x| x.0 == DOSYA), SAYAC.get());
    is_sonra(|| ayar::oku(DOSYA), move |m| if let Some(m) = m {
        let ilk = EKSIK.take();
        if ilk.is_none() && (yazilan || KAYIT.get() != 0 || SAYAC.get() != sayac) { return }
        // dosya tutulurken kullanıcının değiştirdikleri gelenin üstüne yeniden uygulanır (aynı satırın sonuncusu geçerlidir)
        let y = Ayarlar::coz(&match &ilk { Some(ilk) => al().yaz().lines().filter(|s| !ilk.lines().any(|i| i == *s)).fold(m, |m, s| m + "\r\n" + s), None => m });
        if A.with(|x| x.replace(y.clone())) != y { uygula(); duyur(&y) }
        if ilk.is_some() { SAYAC.set(SAYAC.get() + 1); sirali_yaz(DOSYA, y.yaz()) } // okunması ile bu an arasında varsayılanlar üstüne yazılmış olabilir
    })
}
fn duyur(a: &Ayarlar) { for f in DINLE.with(|d| d.borrow().clone()) { f(a) } }
/// Ayarı değiştirir: hemen uygulanır, yarım saniye durulunca arka planda yazılır, öbür süreçlerimize duyurulur.
pub fn degistir(f: impl FnOnce(&mut Ayarlar)) {
    let (eski, yeni) = A.with(|a| { let mut a = a.borrow_mut(); let e = a.clone(); f(&mut a); (e, a.clone()) });
    if eski == yeni { return }
    SAYAC.set(SAYAC.get() + 1);
    uygula();
    duyur(&yeni);
    sonra_iptal(KAYIT.get());
    KAYIT.set(sonra(500, || { KAYIT.set(0); sirali_yaz(DOSYA, al().yaz()) }));
}
static YAZILAN: std::sync::Mutex<Vec<(&'static str, Option<String>)>> = std::sync::Mutex::new(Vec::new());
/// Tercih dosyasını arka planda yazar. Aynı dosyaya art arda gelen yazmalar tek yazıcıdan, sırayla geçer ve yalnız en son içerik yazılır:
/// iki işçi aynı geçici dosyaya birlikte yazıp birbirini bozmasın, yavaş diskte eski içerik yenisinin üstüne düşmesin.
pub fn sirali_yaz(ad: &'static str, m: String) {
    let mut y = kilit(&YAZILAN);
    if let Some(x) = y.iter_mut().find(|x| x.0 == ad) { return x.1 = Some(m) } // yazıcısı çalışıyor: sıradaki içerik bu
    y.push((ad, Some(m)));
    drop(y);
    is(move || loop {
        let m = { let mut y = kilit(&YAZILAN); let Some(i) = y.iter().position(|x| x.0 == ad) else { return }; match y[i].1.take() { Some(m) => m, None => { y.remove(i); return } } };
        let once = ayar::kayit_hatasi();
        if ayar::yaz(ad, &m) && ad == DOSYA { dongu::ayar_duyur() }
        if ayar::kayit_hatasi() != once { ui(pencere::hepsini_yenile) } // ayar penceresi nedenini gösterir
    })
}
/// Çıkarken: yarım saniyelik bekleyişteki ayar değişikliği ve sıradaki yazmalar diske insin (en çok ~2 sn bekler).
pub fn bosalt_esz() {
    if KAYIT.replace(0) != 0 { sirali_yaz(DOSYA, al().yaz()) }
    for _ in 0..200 { if kilit(&YAZILAN).is_empty() { return } std::thread::sleep(std::time::Duration::from_millis(10)) }
}
/// Gövde rengi: kullanıcının seçtiği ya da duvar kâğıdından.
pub fn govde(a: &Ayarlar) -> Renk { a.renk.map(gok::okunur).unwrap_or_else(|| gok::govde_rengi(a.duvar)) }
/// Temayı ayarlardan ve gökten kurar. Gök değiştikçe (gün ilerledikçe) yeniden çağrılır.
pub fn uygula() { let a = al(); pencere::canli_kur(a.canli); tema::kur(gok::simdi().tema(govde(&a))) }

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn gidis_donus() {
        let a = Ayarlar { renk: Some(Renk::h(0x1B3F2F)), saydam: 0.35, bar: 2, konum: 3, gosterge: 2, saat_stil: 6, hava_dar: true, sehir: "İzmir".into(), canli: false, cizgi: false, klasor: 4, guncelle: false, ..Default::default() };
        assert_eq!(Ayarlar::coz(&a.yaz()), a);
        let b = Ayarlar::coz("saydam=9\nkonum=77\nrenk=xyz\nbilinmeyen=1\nbozuk\nsaydam=NaN"); assert_eq!((b.saydam, b.konum, b.renk), (0.9, 3, None));
        // daha yeni sürümün satırları eski sürümden geçerken kaybolmaz; anlamsız satır taşınmaz
        let y = Ayarlar::coz(&b.yaz()); assert_eq!(y, b); assert!(y.yaz().ends_with("cubuk_gizle=1\r\nbilinmeyen=1\r\n"), "{}", y.yaz());
        let z = Ayarlar::coz("\u{feff}konum=2\r\n=x\r\n"); assert_eq!((z.konum, z.diger.as_str()), (2, ""), "BOM ilk satırı bozmaz");
    }
    /// Açılışta başka bir program ayar dosyasını tutuyordu: varsayılanla başlanır ama dosyadaki ayarlar geri gelir, varsayılanlar üstüne yazılmaz.
    #[test] fn tutulan_dosya() {
        use std::os::windows::fs::OpenOptionsExt;
        bosalt_esz(); // önceki sınamanın geciken yazması bu klasöre düşmesin
        unsafe { std::env::set_var("WBD_KLASOR", concat!(env!("CARGO_MANIFEST_DIR"), "/target/sinama/ayar-tutulan")) }; let y = ayar::yol(DOSYA); // kendi klasörü: başka modülün sınaması aynı dosyaya yazar
        sinama_baslat(); let ilk = Ayarlar { sehir: "Artvin".into(), konum: 2, ..Default::default() }.yaz(); std::fs::write(&y, &ilk).unwrap();
        let tutan = std::fs::OpenOptions::new().read(true).share_mode(0).open(&y).unwrap(); yukle(); assert_eq!(al().sehir, ""); drop(tutan);
        yenile(); degistir(|a| a.saat_stil = 3); // öbür sürecimiz haber verdi, o yarım saniyede burada da ayar değişti
        std::thread::sleep(std::time::Duration::from_millis(700)); sirali_yaz(DOSYA, al().yaz()); // dosya okundu, yanıtı daha işlenmedi: bekleyiş o arada doldu
        assert!(dongu::bekle(8000, || al().sehir == "Artvin"), "gerçek ayarlar hiç gelmedi"); dongu::bekle(900, || false); bosalt_esz();
        let d = Ayarlar::coz(&std::fs::read_to_string(&y).unwrap()); assert_eq!((d.sehir.as_str(), d.konum, d.saat_stil, al().saat_stil), ("Artvin", 2, 3, 3), "tutulurken seçilen saat de kalır"); let _ = std::fs::remove_file(&y);
    }
    #[test] fn yavas_okuma_geri_almaz() {
        // uyanışta okuma başladı, kullanıcı bu arada barı taşıdı ve yazıldı: dosyanın eski içeriği seçimi geri almaz
        sinama_baslat(); ayar::yaz(DOSYA, "konum=1\r\n"); yenile(); assert!(dongu::bekle(3000, || al().konum == 1));
        yenile(); std::thread::sleep(std::time::Duration::from_millis(150)); // okundu, sonucu arayüz sırasında
        degistir(|a| a.konum = 3); sonra_iptal(KAYIT.replace(0)); sirali_yaz(DOSYA, al().yaz());
        dongu::bekle(300, || false); assert_eq!(al().konum, 3); bosalt_esz(); let _ = std::fs::remove_file(ayar::yol(DOSYA));
    }
    #[test] fn sirali_yazma() {
        // art arda yazmalar birbirini bozmaz, dosyada en son içerik kalır
        sinama_baslat();
        for i in 0..40 { sirali_yaz("sinama-sirali.txt", format!("{i}").repeat(2000)) }
        bosalt_esz();
        assert_eq!(ayar::oku("sinama-sirali.txt"), Some("39".repeat(2000)));
        let _ = std::fs::remove_file(ayar::yol("sinama-sirali.txt"));
    }
    #[test] fn eski_surumden() {
        let a = Ayarlar::eskiden("#143A2A;0.10;0;2;1;5;0;1", "Ankara\n", true);
        assert_eq!((a.renk.unwrap().yaz().as_str(), a.saydam, a.konum, a.gosterge, a.saat_stil, a.saat_boyut, a.hava_dar, a.sehir.as_str()), ("#143A2A", 0.10, 2, 1, 5, 0, true, "Ankara"));
        let b = Ayarlar::eskiden("#0C0C0E;0.60;0;0;0;0;1;0", "", false); assert_eq!((b.renk, b.saydam), (None, 0.10));
        assert_eq!(Ayarlar::eskiden("", "", false).gosterge, 1);
    }
}
