//! Kabuk tarafı: istekleri sıraya koyan, yardımcı süreci açan, süresini ölçen, takılanı öldürüp yenisini açan tek iş parçacığı ("bekçi").
//! Bekleyecek bir şey yokken uyur. Simge ve menü ayrı yardımcılardadır: takılan bir simge, süren bir sıkıştırmayı yarım bırakmasın.
use crate::sistem::simge_cikar::uzakta;
use super::{*, onbellek::{Bellek, Paket, ozet, ozetli_oku, ozetli_yaz}, protokol::*};
use std::{
    collections::{HashMap, VecDeque}, io::Write, os::windows::{io::AsRawHandle, process::CommandExt}, panic::{AssertUnwindSafe, catch_unwind}, path::Path, process::{Child, Command, Stdio},
    sync::{LazyLock, Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, time::{Duration, Instant},
};
use windows::Win32::{Foundation::{CloseHandle, HANDLE}, Storage::FileSystem::*, System::{JobObjects::*, Threading::*}};

pub(super) type Geri<T> = Box<dyn FnOnce(T) + Send>;
pub(super) type Dinleyen = Arc<dyn Fn(Arc<Vec<Uygulama>>) + Send + Sync>;
/// İstenen resim: yol, piksel, küçük resim mi.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Anahtar { pub yol: String, pub piksel: u32, pub kucuk: bool }
/// Önbellek aşamasının sonucu.
pub(super) enum Okuma { Bulundu(Resim), /** aynı simgeyi paylaşan genel ad */ Baska(String), /** yardımcıya sorulacak; diske yazılacaksa (anahtar, mühür) */ Sor(Option<(u64, u64)>) }
pub(super) enum Ileti {
    Resim(Anahtar, Geri<Option<Resim>>), /** önbellek işçisi kaynağa bakmaya başladı (true) / bakmayı bitirdi */ Okunuyor(Anahtar, bool), Okundu(Anahtar, Okuma), Vazgec(String), Unut(String),
    Coz(String, Geri<Cozum>), Izle(Dinleyen), Tazele,
    Menu(Vec<String>, bool, bool, Geri<(u64, Vec<MenuOge>)>), Calistir(u64, u32),
    Hazir(u32), Yanit(u32, u32, Yanit), Koptu(u32),
    #[cfg(test)] Kapat(Sender<()>), #[cfg(test)] BellekSuresi(Duration), #[cfg(test)] Bosta,
}
pub(super) static BELLEK: LazyLock<Mutex<Bellek<Anahtar>>> = LazyLock::new(|| Mutex::new(Bellek::yeni(32 << 20)));
pub(super) static PAKET: LazyLock<Paket> = LazyLock::new(|| Paket::yeni(klasor().join("simge.pak")));
static KURULU: Mutex<Option<Arc<Vec<Kurulu>>>> = Mutex::new(None);
#[cfg(test)] pub(super) static SAYILAR: Mutex<(u32, u32, u32)> = Mutex::new((0, 0, 0)); // açılan süreç, sorulan resim, son süreç kimliği

pub(super) fn gonder(i: Ileti) {
    // iş parçacığı arayüzde açılmaz (yüklü bilgisayarda CreateThread yüzlerce ms sürebiliyor): iletiler o açılana dek kuyrukta bekler
    static G: LazyLock<Sender<Ileti>> = LazyLock::new(|| { let (g, a) = channel(); let g2 = g.clone(); is(move || { let _ = std::thread::Builder::new().name("konak".into()).spawn(move || { dongu::arka_oncelik(); Bekci::yeni(g2).dongu(a) }); }); g });
    let _ = G.send(i);
}
/// Önbellek klasörü: taşınabilir klasörde değil, bu bilgisayara özel yerde.
fn klasor() -> PathBuf { if std::env::var_os("WBD_KLASOR").is_some() { ayar::klasor().join("onbellek") } else { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Win Bar Desktop").join("onbellek") } }
/// Son bilinen uygulama listesi; ilk soruşta diskten.
fn kurulular() -> Arc<Vec<Kurulu>> { kilit(&KURULU).get_or_insert_with(|| Arc::new(ozetli_oku(&klasor().join("uygulamalar.bin")).and_then(|v| Vec::oku(&mut &v[..])).unwrap_or_default())).clone() }

// ---------- önbellek aşaması (arka plan işçilerinde: ölü ağ sürücüsünde takılabilir)
static OKUNACAK: Mutex<Vec<(String, Anahtar)>> = Mutex::new(Vec::new());
fn kok(yol: &str) -> String { if yol.starts_with('*') || yol.starts_with("shell:") { "*".into() } else { Path::new(yol).components().next().map(|k| k.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default() } }
/// Aynı sürücüde en çok dört okuma; sıradaki hep en son istenen.
fn okumaya_al(a: Anahtar) {
    let k = kok(&a.yol);
    kilit(&OKUNACAK).push((k.clone(), a));
    is_yolda(&PathBuf::from(&k), move || {
        let a = { let mut l = kilit(&OKUNACAK); l.iter().rposition(|x| x.0 == k).map(|i| l.remove(i).1) };
        if let Some(a) = a { gonder(Ileti::Okunuyor(a.clone(), true)); let o = oku(&a); gonder(Ileti::Okundu(a, o)) }
    })
}
fn oku(a: &Anahtar) -> Okuma {
    if a.kucuk { return Okuma::Sor(None) } // küçük resimleri Windows kendi önbelleğinde tutar
    match kaynak(&a.yol) {
        Err(b) => Okuma::Baska(b),
        Ok(None) => Okuma::Sor(None),
        Ok(Some(muhur)) => {
            // paket kendi diskimizde: ilk açılışta bütünü okunur, yavaş olabilir ama takılmaz; süre yalnız kaynağa bakılırken sayılır
            gonder(Ileti::Okunuyor(a.clone(), false));
            let k = ozet(format!("{}|{}", a.yol.to_lowercase(), a.piksel).as_bytes());
            PAKET.al(k, muhur).map_or(Okuma::Sor(Some((k, muhur))), Okuma::Bulundu)
        }
    }
}
/// Simgenin mührü (None: diske yazılmaz) ya da Err(aynı simgeyi paylaşan genel ad).
fn kaynak(yol: &str) -> std::result::Result<Option<u64>, String> {
    use std::os::windows::fs::MetadataExt;
    let iz = |m: &std::fs::Metadata| format!("{}|{}", m.last_write_time(), m.file_size());
    if yol.starts_with('*') { return Ok(Some(ozet(iliskili(yol, windows::Win32::UI::Shell::ASSOCSTR_DEFAULTICON).as_bytes()))) }
    if yol.starts_with(UYGULAMALAR) {
        return Ok(kurulular().iter().find(|k| k.u.yol == yol).filter(|k| !k.iz.is_empty()).map(|k| ozet(format!("{}|{}", k.iz, std::fs::metadata(&k.iz).map(|m| iz(&m)).unwrap_or_default()).as_bytes())))
    }
    let y = Path::new(yol);
    if yol.starts_with("shell:") || y.parent().is_none() { return Ok(None) } // sürücü ve paylaşım kökü: harf başka aygıta geçebilir
    match std::fs::metadata(y) {
        Err(_) => Err(tur_simgesi(yol, false)),
        Ok(m) if m.is_dir() => {
            if m.file_attributes() & (FILE_ATTRIBUTE_READONLY.0 | FILE_ATTRIBUTE_SYSTEM.0) == 0 { return Err(tur_simgesi(yol, true)) }
            std::fs::metadata(y.join("desktop.ini")).map(|m| Some(ozet(iz(&m).as_bytes()))).map_err(|_| tur_simgesi(yol, true))
        }
        Ok(m) => if kendi_simgeli(yol) { Ok(Some(ozet(iz(&m).as_bytes()))) } else { Err(tur_simgesi(yol, false)) },
    }
}

// ---------- yardımcı süreç
struct Surec { no: u32, cocuk: Child, is: HANDLE, yaz: Sender<Vec<u8>>, hazir: bool, dogum: Instant, son_is: Instant, adet: u32, dinlendi: bool, /** komut çalıştırdı: işini bitirip kendi çıkar */ komutlu: bool }
impl Drop for Surec { fn drop(&mut self) { if !self.komutlu { let _ = self.cocuk.kill(); } unsafe { let _ = CloseHandle(self.is); } } }
fn is_siniri(is: HANDLE, bizimle_olsun: bool, bellek: usize) {
    let mut b = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // komutların açtığı programlar (WinRAR, Git Bash) işe girmez: bizimle kapanmasınlar
    b.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
    if bizimle_olsun { b.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE }
    if bellek > 0 { b.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PROCESS_MEMORY; b.ProcessMemoryLimit = bellek }
    unsafe { let _ = SetInformationJobObject(is, JobObjectExtendedLimitInformation, &b as *const _ as _, size_of_val(&b) as u32); }
}
impl Surec {
    fn ac(no: u32, menu: bool, g: &Sender<Ileti>) -> std::io::Result<Surec> {
        // sınamada yardımcı, sınama programının kendisidir: derlenmiş exe'nin güncel olması gerekmez
        #[cfg(test)] let arg = ["--exact", "sistem::konak::sinama::konak_sureci", "--ignored", "--nocapture"];
        #[cfg(not(test))] let arg = ["--konak"];
        let mut k = Command::new(std::env::current_exe()?);
        k.args(arg).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // Simge yardımcısı arayüzün önceliğini alır (kabukta normalin üstü): bilgisayar doluyken düşük öncelikli süreç hiç sıra bulamıyor,
        // uygulama listesi ve simgeler dakikalarca gelmiyordu. İş parçacıkları arayüzün bir altındadır (dongu::arka_oncelik).
        // Menü yardımcısı normal kalır: içinde çalışan komutlar (sıkıştırma) uzun sürebilir.
        k.creation_flags(CREATE_NO_WINDOW.0 | if menu { 0 } else { unsafe { GetPriorityClass(GetCurrentProcess()) } });
        if let Some(w) = std::env::var_os("SystemRoot") { k.current_dir(w); } // bulunduğumuz klasör silinebilsin, sürücü çıkarılabilsin
        let mut cocuk = k.spawn()?;
        let is = unsafe { let i = CreateJobObjectW(None, None)?; is_siniri(i, true, if menu { 0 } else { 1 << 30 }); let _ = AssignProcessToJobObject(i, HANDLE(cocuk.as_raw_handle())); i };
        #[cfg(test)] { let mut s = kilit(&SAYILAR); s.0 += 1; s.2 = cocuk.id(); }
        let (Some(mut gir), Some(cik)) = (cocuk.stdin.take(), cocuk.stdout.take()) else { return Err(std::io::ErrorKind::BrokenPipe.into()) };
        let (yaz, al) = channel::<Vec<u8>>();
        // yazma ayrı iş parçacığında: donmuş yardımcı borusu bekçiyi tutmasın
        std::thread::Builder::new().name("konak-yaz".into()).stack_size(1 << 17).spawn(move || while let Ok(v) = al.recv() { if gir.write_all(&v).is_err() { break } })?;
        let g = g.clone();
        std::thread::Builder::new().name("konak-oku".into()).stack_size(1 << 20).spawn(move || {
            let mut o = std::io::BufReader::with_capacity(1 << 16, cik);
            if selam_bekle(&mut o).is_ok() { let _ = g.send(Ileti::Hazir(no)); while let Ok((n, y)) = cerceve_oku::<Yanit>(&mut o) { if g.send(Ileti::Yanit(no, n, y)).is_err() { return } } }
            let _ = g.send(Ileti::Koptu(no));
        })?;
        let t = Instant::now();
        Ok(Surec { no, cocuk, is, yaz, hazir: false, dogum: t, son_is: t, adet: 0, dinlendi: false, komutlu: false })
    }
    fn gonder(&mut self, no: u32, i: &Istek) { self.son_is = Instant::now(); self.adet += 1; self.dinlendi = false; let _ = self.yaz.send(cerceve(no, i)); }
}

// ---------- bekçi
#[derive(PartialEq, Clone, Copy)]
enum Evre { /** süre, işçi kaynağa bakmaya başlayınca işler: kuyrukta bekleyen okuma kimsenin kabahati değil */ Okunuyor(Option<Instant>), Sirada, Yolda }
struct Bekleyen { geri: Vec<Geri<Option<Resim>>>, sira: u64, evre: Evre, kayit: Option<(u64, u64)>, /** yardımcı bunu işlerken düştü ya da süresini aştı */ suphe: u32 }
enum Ne { Resim(Anahtar), Coz(String, Geri<Cozum>), Uygulamalar, Menu(Geri<(u64, Vec<MenuOge>)>, /** yardımcı yanıtlamadan düşerse bir kez daha sorulacak istek */ Option<(Vec<String>, bool, bool)>) }
struct Yolda { ne: Ne, son: Instant, surec: u32, /** yardımcı işe başladığını bildirince tanınan süre */ sure: Duration, basladi: bool }
struct Bekci {
    g: Sender<Ileti>, no: u32, sira: u64,
    bekleyen: HashMap<Anahtar, Bekleyen>, genel: VecDeque<Ne>, yolda: HashMap<u32, Yolda>,
    simge: Option<Surec>, menuler: Vec<Surec>,
    /// Art arda düşme sayısı ve bir sonraki açılışın vakti.
    dusme: u32, yeniden: Instant,
    /// Takan ya da düşüren öğeler (bir sonraki denemenin vakti): o zamana dek genel simgeyle geçilir. Simgesi olmayanlar: yarım dakika sorulmaz.
    zehir: HashMap<(String, bool), Instant>, olumsuz: HashMap<Anahtar, Instant>,
    /// Kök + uzantıda art arda takılma sayısı (küçük resim; ağdaysa simge de).
    vurus: HashMap<String, (u32, Instant)>,
    dinleyen: Vec<Dinleyen>, tara: Option<Instant>, tarandi: Option<Instant>, tara_hata: u32,
    /// Son istekten bu vakte dek yenisi gelmezse bellekteki resimler bırakılır.
    bellek_vakti: Option<Instant>, bellek_bosta: Duration,
}
const SN: Duration = Duration::from_secs(1);
/// Yardımcının bir işe başladığını (ya da açılıp selam verdiğini) bildirmesi için tanınan süre. Aşılırsa yardımcı yenilenir ama iş suçlanmaz:
/// yüklü bilgisayarda yardımcı sıra bulamamış olabilir.
const BASLAMA: Duration = Duration::from_secs(30);
const SELAM_SURESI: Duration = Duration::from_secs(60);
/// İstenenleri gösteren kendi kopyasını tutar; bellekteki ortak kopya ancak art arda isteklerde işe yarar.
const BELLEK_BOSTA: Duration = Duration::from_secs(120);
const ZEHIR: Duration = Duration::from_secs(600);
fn tur_kok(a: &Anahtar) -> String { kok(&a.yol) + &tur_simgesi(&a.yol, false) }

impl Bekci {
    fn yeni(g: Sender<Ileti>) -> Bekci {
        Bekci { g, no: 0, sira: 0, bekleyen: HashMap::new(), genel: VecDeque::new(), yolda: HashMap::new(), simge: None, menuler: Vec::new(), dusme: 0, yeniden: Instant::now(), zehir: HashMap::new(), olumsuz: HashMap::new(), vurus: HashMap::new(), dinleyen: Vec::new(), tara: None, tarandi: None, tara_hata: 0, bellek_vakti: None, bellek_bosta: BELLEK_BOSTA }
    }
    fn dongu(mut self, al: Receiver<Ileti>) {
        loop {
            let vakit = self.sonraki();
            let m = match vakit {
                None => match al.recv() { Ok(m) => Some(m), Err(_) => return },
                Some(t) => match al.recv_timeout(t.saturating_duration_since(Instant::now())) { Ok(m) => Some(m), Err(RecvTimeoutError::Timeout) => None, Err(_) => return },
            };
            // bilgisayar uyumuş ya da çok meşgul: o süre yardımcının kabahati sayılmaz
            if let Some(g) = vakit.map(|t| t.elapsed()).filter(|g| *g > SN) { self.kaydir(g) }
            // bir istekte çökülürse yalnız o istek kaybolur: bütün simgeler ve sağ tık menüsü program yeniden açılana dek ölmesin
            let tur = catch_unwind(AssertUnwindSafe(|| {
                if let Some(m) = m { self.isle(m); for m in al.try_iter().take(256) { self.isle(m) } }
                self.vakti_gelenler();
                self.dagit();
            }));
            if tur.is_err() { std::thread::sleep(SN) }
        }
    }
    fn no(&mut self) -> u32 { self.no = self.no.wrapping_add(1).max(1); self.no }

    // ----- zaman
    fn bosta_siniri(&self, s: &Surec) -> Instant { s.son_is + if s.dinlendi { 180 * SN } else { 60 * SN } }
    fn sonraki(&self) -> Option<Instant> {
        let okunan = self.bekleyen.values().filter_map(|b| if let Evre::Okunuyor(t) = b.evre { t } else { None });
        let mut l: Vec<Instant> = self.yolda.values().map(|y| y.son).chain(okunan).chain(self.tara).chain(self.bellek_vakti).collect();
        if let Some(s) = &self.simge { if !s.hazir { l.push(s.dogum + SELAM_SURESI) } else if !(s.dinlendi && !self.dinleyen.is_empty()) { l.push(self.bosta_siniri(s)) } }
        else if self.isi_var() { l.push(self.yeniden) }
        l.extend(self.menuler.iter().map(|s| s.son_is + 120 * SN));
        l.into_iter().min()
    }
    fn kaydir(&mut self, g: Duration) {
        for y in self.yolda.values_mut() { y.son += g }
        for b in self.bekleyen.values_mut() { if let Evre::Okunuyor(Some(t)) = &mut b.evre { *t += g } }
        if let Some(s) = &mut self.simge { s.dogum += g }
    }
    fn vakti_gelenler(&mut self) {
        let t = Instant::now();
        // takılan disk ya da ağ: okuma sürebilir ama bekleyen genel simgeyle yanıtlanır
        let olu: Vec<Anahtar> = self.bekleyen.iter().filter(|(_, b)| matches!(b.evre, Evre::Okunuyor(Some(s)) if s <= t)).map(|(a, _)| a.clone()).collect();
        for a in olu { self.zehir.insert((a.yol.clone(), a.kucuk), t + 30 * SN); if let Some(b) = self.bekleyen.remove(&a) { self.yedek(a, b.geri) } }
        if self.tara.is_some_and(|v| v <= t) { self.tara = None; if !self.genel.iter().chain(self.yolda.values().map(|y| &y.ne)).any(|n| matches!(n, Ne::Uygulamalar)) { self.genel.push_back(Ne::Uygulamalar) } }
        if self.bellek_vakti.is_some_and(|v| v <= t) { self.bellek_vakti = None; kilit(&BELLEK).at(|_| true) }
        let gecen: Vec<u32> = self.yolda.iter().filter(|(_, y)| y.son <= t).map(|(n, _)| *n).collect();
        for n in gecen {
            let Some(y) = self.yolda.remove(&n) else { continue };
            ayar::kaydet_satir("hata.txt", &format!("konak: süresi doldu ({})", match y.ne { Ne::Resim(ref a) => if a.kucuk { "küçük resim" } else { "simge" }, Ne::Coz(..) => "kısayol", Ne::Uygulamalar => "uygulamalar", Ne::Menu(..) => "menü" }));
            // yardımcı yenilenir: takılan daire başka türlü bırakılamaz; yoldaki öbür işler yenisine aktarılır
            self.surec_bitti(y.surec, false);
            match y.ne {
                // işe başladığını bile bildirmediyse (sıra bulamamış ya da bütünüyle donmuş yardımcı) işin kabahati yok. Başlayıp süresini aşan resim de
                // hemen suçlanmaz (bilgisayar yüklüyken sağlam öğe de aşar): tek başına ve geniş süreyle bir kez daha denenir, ikinci aşım kesinleştirir.
                Ne::Resim(a) => if let Some(b) = self.bekleyen.get_mut(&a) { b.evre = Evre::Sirada; b.suphe += y.basladi as u32; if b.suphe >= 2 { self.suclu(Ne::Resim(a)) } },
                ne if !y.basladi => self.geri_al(ne, true),
                ne => self.suclu(ne),
            }
        }
        if self.simge.as_ref().is_some_and(|s| !s.hazir && s.dogum + SELAM_SURESI <= t) { self.surec_bitti(self.simge.as_ref().map_or(0, |s| s.no), true) }
        // boşta: izlenecek bir şey yoksa kapan; iş görmüş yardımcı (yüklenen eklentiler onlarca MB tutar, sızdırır) tazelenir, taze olan belleğini geri verir
        let bos = self.yolda.values().all(|y| matches!(y.ne, Ne::Menu(..)));
        if bos && let Some(s) = &self.simge && s.hazir && self.bosta_siniri(s) <= t {
            let (izle, eski, dinlendi) = (!self.dinleyen.is_empty(), s.adet > 0, s.dinlendi);
            if eski && izle || dinlendi && !izle { self.simge = None; if izle { self.simge_ac() } }
            else if !dinlendi && let Some(s) = &mut self.simge { let _ = s.yaz.send(cerceve(0, &Istek::Dinlen())); s.dinlendi = true }
        }
        let mesgul: Vec<u32> = self.yolda.values().map(|y| y.surec).collect();
        self.menuler.retain(|s| s.son_is + 120 * SN > t || mesgul.contains(&s.no));
        for s in &mut self.menuler { if s.son_is + 120 * SN <= t { s.son_is = t } }
    }

    // ----- iletiler
    fn isle(&mut self, m: Ileti) {
        match m {
            Ileti::Resim(a, f) => self.iste(a, f),
            Ileti::Okunuyor(a, basladi) => if let Some(b) = self.bekleyen.get_mut(&a) && matches!(b.evre, Evre::Okunuyor(_)) { b.evre = Evre::Okunuyor(basladi.then(|| Instant::now() + 4 * SN)) },
            Ileti::Okundu(a, o) => match o {
                Okuma::Bulundu(r) => { if let Some(b) = self.bekleyen.get_mut(&a) { b.kayit = None; self.teslim(&a, Some(r)) } }
                Okuma::Sor(k) => if let Some(b) = self.bekleyen.get_mut(&a) && b.evre != Evre::Yolda { b.kayit = k; b.evre = Evre::Sirada },
                Okuma::Baska(g) => if let Some(b) = self.bekleyen.remove(&a) { self.genelden(a, g, b.geri) },
            },
            Ileti::Vazgec(k) => {
                // yalnız klasörün kendi öğeleri (alt klasördekiler değil); isteyen yanıtsız kalmaz
                let icinde = |y: &str| y.strip_prefix(k.as_str()).is_some_and(|ad| !ad.contains('\\'));
                kilit(&OKUNACAK).retain(|(_, a)| !icinde(&a.yol));
                let l: Vec<Anahtar> = self.bekleyen.iter().filter(|(a, b)| b.evre != Evre::Yolda && icinde(&a.yol)).map(|(a, _)| a.clone()).collect();
                for a in l { if let Some(b) = self.bekleyen.remove(&a) { ui(move || for f in b.geri { f(None) }) } }
            }
            Ileti::Unut(y) => { self.olumsuz.retain(|a, _| a.yol != y); self.zehir.retain(|a, _| a.0 != y) }
            Ileti::Coz(y, f) => self.genel.push_back(Ne::Coz(y, f)),
            Ileti::Izle(f) => {
                let l = kurulular();
                if !l.is_empty() { duyur(std::slice::from_ref(&f), &l) }
                self.dinleyen.push(f);
                // eldeki liste gösterildi: açılışın kalabalığı geçince tazele (başlatıcı daha önce açılırsa o tazeler)
                if self.dinleyen.len() == 1 { self.tara = Some(Instant::now() + if l.is_empty() { Duration::ZERO } else { 20 * SN }); if let Some(s) = &mut self.simge { s.gonder(0, &Istek::Izle()) } }
            }
            Ileti::Tazele => if !self.dinleyen.is_empty() && self.tarandi.is_none_or(|t| t.elapsed() > 120 * SN) { self.tara = Some(Instant::now()) },
            Ileti::Menu(y, zemin, genis, f) => self.menu(y, zemin, genis, f, true),
            Ileti::Calistir(menu, komut) => if let Some(s) = self.menuler.iter_mut().find(|s| s.cocuk.id() == (menu >> 32) as u32) {
                // kabuk ya da pencere kapansa da başlayan iş (sıkıştırma) bitsin
                if !std::mem::replace(&mut s.komutlu, true) { is_siniri(s.is, false, 0) }
                s.gonder(0, &Istek::Calistir(menu as u32, komut))
            } else { ayar::kaydet_satir("hata.txt", "konak: menü artık yok") },
            Ileti::Hazir(n) => {
                if let Some(s) = self.surec(n) { s.hazir = true; s.dogum = Instant::now(); s.son_is = s.dogum }
                for y in self.yolda.values_mut().filter(|y| y.surec == n) { y.son = Instant::now() + BASLAMA }
                if !self.dinleyen.is_empty() && let Some(s) = self.simge.as_mut().filter(|s| s.no == n) { let _ = s.yaz.send(cerceve(0, &Istek::Izle())); }
            }
            Ileti::Yanit(s, n, Yanit::Basladi()) => if let Some(y) = self.yolda.get_mut(&n).filter(|y| y.surec == s) { (y.basladi, y.son) = (true, Instant::now() + y.sure) },
            Ileti::Yanit(s, _, Yanit::UygulamaDegisti()) => if self.simge.as_ref().is_some_and(|x| x.no == s) { self.tara = Some(Instant::now()) },
            Ileti::Yanit(_, _, Yanit::IliskiDegisti()) => { kilit(&BELLEK).at(|a| a.yol.starts_with('*') || !kendi_simgeli(&a.yol)); self.olumsuz.clear() }
            Ileti::Yanit(s, n, y) => if self.yolda.get(&n).is_some_and(|x| x.surec == s) && let Some(x) = self.yolda.remove(&n) { self.yanit(s, x.ne, n, y) },
            Ileti::Koptu(n) => self.surec_bitti(n, true),
            #[cfg(test)] Ileti::Kapat(f) => { *self = Bekci::yeni(self.g.clone()); *kilit(&KURULU) = None; let _ = f.send(()); }
            #[cfg(test)] Ileti::BellekSuresi(s) => self.bellek_bosta = s,
            #[cfg(test)] Ileti::Bosta => if let Some(s) = &mut self.simge { s.son_is -= 181 * SN },
        }
    }
    fn surec(&mut self, n: u32) -> Option<&mut Surec> { self.simge.iter_mut().chain(&mut self.menuler).find(|s| s.no == n) }
    fn iste(&mut self, a: Anahtar, f: Geri<Option<Resim>>) {
        self.sira += 1;
        let sira = self.sira;
        self.bellek_vakti = Some(Instant::now() + self.bellek_bosta);
        if let Some(b) = self.bekleyen.get_mut(&a) { b.geri.push(f); b.sira = sira; return }
        if let Some(r) = kilit(&BELLEK).al(&a) { return ui(move || f(Some(r))) }
        if self.olumsuz.get(&a).is_some_and(|t| t.elapsed() < 30 * SN) { return ui(move || f(None)) }
        if self.zehir.get(&(a.yol.clone(), a.kucuk)).is_some_and(|t| *t > Instant::now()) { return self.yedek(a, vec![f]) }
        self.bekleyen.insert(a.clone(), Bekleyen { geri: vec![f], sira, evre: Evre::Okunuyor(None), kayit: None, suphe: 0 });
        okumaya_al(a)
    }
    /// Aynı simgeyi paylaşan genel addan ver; kendi adıyla da bellekte dursun.
    fn genelden(&mut self, a: Anahtar, genel: String, geri: Vec<Geri<Option<Resim>>>) {
        let b = Anahtar { yol: genel, ..a.clone() };
        self.iste(b, Box::new(move |r| { if let Some(r) = &r { kilit(&BELLEK).koy(a, r.clone(), true) } for f in geri { f(r.clone()) } }))
    }
    fn yedek(&mut self, a: Anahtar, geri: Vec<Geri<Option<Resim>>>) {
        if a.kucuk || a.yol.starts_with('*') || a.yol.starts_with("shell:") { return ui(move || for f in geri { f(None) }) }
        let g = tur_simgesi(&a.yol, false);
        self.genelden(a, g, geri)
    }
    fn teslim(&mut self, a: &Anahtar, r: Option<Resim>) {
        let Some(b) = self.bekleyen.remove(a) else { return };
        match &r {
            Some(r) => { kilit(&BELLEK).koy(a.clone(), r.clone(), false); self.bellek_vakti = Some(Instant::now() + self.bellek_bosta); if let Some((k, m)) = b.kayit { let r = r.clone(); is_yolda(Path::new("*paket"), move || PAKET.koy(k, m, &r)) } } // yüzlerce simge birden gelince havuz iş parçacığıyla dolmasın
            None => { if self.olumsuz.len() > 2000 { self.olumsuz.clear() } self.olumsuz.insert(a.clone(), Instant::now()); }
        }
        ui(move || for f in b.geri { f(r.clone()) })
    }
    fn yanit(&mut self, s: u32, ne: Ne, no: u32, y: Yanit) {
        let kimlik = self.surec(s).map_or(0, |s| { s.son_is = Instant::now(); s.cocuk.id() });
        if self.simge.as_ref().is_some_and(|x| x.no == s && x.dogum.elapsed() > 10 * SN) { self.dusme = 0 }
        match (ne, y) {
            // sunucusu kapalı kısayol: genel simge, diske yazılmadan (açılınca kendi simgesi gelsin)
            (Ne::Resim(a), Yanit::Resim(None)) if uzanti(&a.yol).as_deref() == Some("lnk") && !a.kucuk && !a.yol.starts_with('*') => if let Some(b) = self.bekleyen.remove(&a) { self.yedek(a, b.geri) },
            (Ne::Resim(a), Yanit::Resim(r)) => { self.vurus.remove(&tur_kok(&a)); self.teslim(&a, r) }
            (Ne::Coz(_, f), Yanit::Cozum(c)) => ui(move || f(c)),
            (Ne::Menu(f, _), Yanit::Menu(l)) => { let m = if l.is_empty() { 0 } else { (kimlik as u64) << 32 | no as u64 }; ui(move || f((m, l))) }
            (Ne::Uygulamalar, Yanit::Uygulamalar(l)) => self.uygulamalar(l),
            (ne, _) => self.suclu(ne),
        }
    }
    fn uygulamalar(&mut self, l: Vec<Kurulu>) {
        if l.is_empty() {
            // açılışta kabuk henüz hazır olmayabilir: birkaç kez, araları açılarak
            self.tara_hata += 1;
            if self.tara_hata <= 5 { self.tara = Some(Instant::now() + SN * (3 << self.tara_hata)) }
            if self.tara_hata == 1 && kurulular().is_empty() { duyur(&self.dinleyen, &[]) }
            return
        }
        (self.tara_hata, self.tarandi) = (0, Some(Instant::now()));
        if *kurulular() == l { return }
        let mut v = Vec::new();
        l.yaz(&mut v);
        duyur(&self.dinleyen, &l);
        *kilit(&KURULU) = Some(Arc::new(l));
        self.olumsuz.clear();
        is(move || { ozetli_yaz(&klasor().join("uygulamalar.bin"), &v); });
    }

    // ----- düşme ve takılma
    /// Süreyi aşan ya da tek başına süreci düşüren iş: sonuçsuz döner, bir süre denenmez.
    fn suclu(&mut self, ne: Ne) {
        match ne {
            Ne::Resim(a) => {
                self.zehir.insert((a.yol.clone(), a.kucuk), Instant::now() + ZEHIR);
                if a.kucuk || uzakta(&a.yol) { let v = self.vurus.entry(tur_kok(&a)).or_insert((0, Instant::now())); *v = (v.0 + 1, Instant::now()) }
                if let Some(b) = self.bekleyen.remove(&a) { self.yedek(a, b.geri) }
            }
            Ne::Coz(y, f) => ui(move || f(Cozum { exe: if y.to_lowercase().ends_with(".exe") { y } else { String::new() }, ..Default::default() })),
            Ne::Menu(f, _) => ui(move || f((0, Vec::new()))),
            Ne::Uygulamalar => self.uygulamalar(Vec::new()),
        }
    }
    /// Yardımcı düştü (`dustu`) ya da takıldığı için bırakılıyor: öldür, yarım kalan işleri yenisine aktar.
    fn surec_bitti(&mut self, n: u32, dustu: bool) {
        let simge = self.simge.as_ref().is_some_and(|s| s.no == n);
        if !simge && !self.menuler.iter().any(|s| s.no == n) { return }
        self.menuler.retain(|s| s.no != n);
        if simge {
            self.simge = None;
            self.dusme += 1;
            self.yeniden = Instant::now() + if self.dusme <= 2 { Duration::ZERO } else { SN * (1 << (self.dusme - 3).min(6)) };
        }
        let yarim: Vec<u32> = self.yolda.iter().filter(|(_, y)| y.surec == n).map(|(n, _)| *n).collect();
        for n in yarim { if let Some(y) = self.yolda.remove(&n) { self.geri_al(y.ne, dustu) } }
    }
    /// Yardımcısı giden yarım iş yeniden sıraya girer. `dustu`: yardımcı kendiliğinden düştü; o sırada işlenen her resim şüphelidir, ikinci düşüşte suçlanır.
    fn geri_al(&mut self, ne: Ne, dustu: bool) {
        match ne {
            Ne::Resim(a) => if let Some(b) = self.bekleyen.get_mut(&a) { b.evre = Evre::Sirada; b.suphe += dustu as u32; if b.suphe >= 2 { self.suclu(Ne::Resim(a)) } },
            ne @ (Ne::Coz(..) | Ne::Uygulamalar) if self.dusme <= 3 => self.genel.push_front(ne),
            Ne::Menu(f, Some((y, zemin, genis))) if dustu => self.menu(y, zemin, genis, f, false),
            ne => self.suclu(ne),
        }
    }

    // ----- dağıtım
    fn isi_var(&self) -> bool { !self.genel.is_empty() || self.bekleyen.values().any(|b| b.evre == Evre::Sirada) }
    fn simge_ac(&mut self) {
        let n = self.no();
        match Surec::ac(n, false, &self.g) {
            Ok(s) => self.simge = Some(s),
            Err(h) => { self.dusme += 1; self.yeniden = Instant::now() + SN * (1 << self.dusme.min(6)); ayar::kaydet_satir("hata.txt", &format!("konak açılamadı: {:?}", h.kind())) }
        }
    }
    fn dagit(&mut self) {
        if !self.isi_var() { return }
        if self.simge.is_none() {
            if self.yeniden > Instant::now() {
                // yardımcı bir türlü ayakta kalmıyor: bekletme, yer tutucuyla devam et
                if self.dusme >= 5 { for a in self.bekleyen.iter().filter(|(_, b)| b.evre == Evre::Sirada).map(|(a, _)| a.clone()).collect::<Vec<_>>() { self.teslim(&a, None) } while let Some(n) = self.genel.pop_front() { self.suclu(n) } }
                return
            }
            self.simge_ac();
        }
        let Some((surec, acemi)) = self.simge.as_ref().filter(|s| s.hazir).map(|s| (s.no, s.adet < 4 || s.dogum.elapsed() < 10 * SN)) else { return };
        let pay = if acemi { 4 * SN } else { Duration::ZERO }; // ilk işler kitaplıkları soğuk diskten yükler
        if !self.genel.is_empty() && !self.yolda.values().any(|y| matches!(y.ne, Ne::Coz(..) | Ne::Uygulamalar)) && let Some(ne) = self.genel.pop_front() {
            let (i, sure) = match &ne { Ne::Coz(y, _) => (Istek::Coz(y.clone()), 5), _ => (Istek::Uygulamalar(), 45) };
            self.yolla(surec, ne, i, sure * SN + pay);
        }
        let supheli = |b: &Bekci| b.bekleyen.iter().find(|(_, b)| b.suphe > 0).map(|(a, b)| (a.clone(), b.evre));
        loop {
            let mut n = [0; 2];
            for y in self.yolda.values() { if let Ne::Resim(a) = &y.ne { n[a.kucuk as usize] += 1 } }
            // süreci hangisinin düşürdüğü belli değil: şüpheliler tek tek denenir
            let a = match supheli(self) {
                Some((a, _)) if n == [0, 0] => Some(a),
                Some(_) => None,
                None => self.bekleyen.iter().filter(|(a, b)| b.evre == Evre::Sirada && n[a.kucuk as usize] < isci::daire_sayisi()).max_by_key(|(_, b)| b.sira).map(|(a, _)| a.clone()),
            };
            let Some(a) = a else { return };
            if self.vurus.get(&tur_kok(&a)).is_some_and(|v| v.0 >= 2 && v.1.elapsed() < 60 * SN) { if let Some(b) = self.bekleyen.remove(&a) { self.yedek(a, b.geri) } continue }
            let mut kat = 1;
            if let Some(b) = self.bekleyen.get_mut(&a) { b.evre = Evre::Yolda; if b.suphe > 0 { kat = 3 } }
            #[cfg(test)] { kilit(&SAYILAR).1 += 1; }
            let i = if a.kucuk { Istek::Kucuk(a.yol.clone(), a.piksel) } else { Istek::Simge(a.yol.clone(), a.piksel) };
            let sure = kat * if a.kucuk { 5 } else { 2 };
            self.yolla(surec, Ne::Resim(a), i, sure * SN + pay);
        }
    }
    fn yolla(&mut self, surec: u32, ne: Ne, i: Istek, sure: Duration) {
        let n = self.no();
        self.yolda.insert(n, Yolda { ne, son: Instant::now() + BASLAMA, surec, sure, basladi: false });
        if let Some(s) = self.surec(surec) { s.gonder(n, &i) }
    }
    /// Menüsünü hâlâ bekleten yardımcıya yeni menü sorulmaz: yedeği açılır (en çok üç).
    fn menu(&mut self, yollar: Vec<String>, zemin: bool, genis: bool, f: Geri<(u64, Vec<MenuOge>)>, ilk: bool) {
        let mesgul: Vec<u32> = self.yolda.values().map(|y| y.surec).collect();
        let bos = self.menuler.iter().find(|s| !mesgul.contains(&s.no) && s.adet < 100).map(|s| s.no);
        let n = bos.or_else(|| {
            self.menuler.retain(|s| mesgul.contains(&s.no) || s.adet < 100);
            if self.menuler.len() >= 3 { return None }
            let n = self.no();
            // bilgisayar çok yüklüyken süreç açılamayabiliyor: kısa bir aradan sonra bir kez daha
            let s = Surec::ac(n, true, &self.g).or_else(|_| { std::thread::sleep(Duration::from_millis(150)); Surec::ac(n, true, &self.g) });
            if let Err(h) = &s { ayar::kaydet_satir("hata.txt", &format!("menü yardımcısı açılamadı: {h}")) }
            s.ok().map(|s| { self.menuler.push(s); n })
        });
        match n { Some(n) => { let yine = ilk.then(|| (yollar.clone(), zemin, genis)); self.yolla(n, Ne::Menu(f, yine), Istek::Menu(yollar, zemin, genis), 10 * SN) } None => self.suclu(Ne::Menu(f, None)) }
    }
}
fn duyur(d: &[Dinleyen], l: &[Kurulu]) { let l = Arc::new(l.iter().map(|k| k.u.clone()).collect::<Vec<_>>()); for f in d { let (f, l) = (f.clone(), l.clone()); ui(move || f(l)) } }
