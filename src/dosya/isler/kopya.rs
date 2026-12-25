//! Kopyalama, taşıma, kalıcı silme, adlandırma, yeni öğe.
//!
//! Neden kendi motorumuz: `IFileOperation` küçük dosyalarda 3-5 kat yavaş, kabuk penceresi yokken hiç bitmiyor, sorularını kendi
//! penceresinde soruyor ve "tamam" dediği öğe eksik olabiliyor. `CopyFile2` ise öznitelik, tarih ve ek akışları (indirilen dosyanın
//! güvenlik işareti) taşır, ilerleme bildirir, iptal edilince yarım dosyasını siler. Her planlanan öğe tek bir sonuçla biter.
use super::{geri, kutu, ortak::*, *};
use std::{collections::{HashMap, HashSet}, sync::{Mutex, atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering::*}, mpsc::{RecvTimeoutError, channel}}, time::Duration};
use windows::{Win32::{Foundation::*, Storage::FileSystem::*, System::Com::*, UI::Shell::{IShellLinkW, SHParseDisplayName, ShellLink}}, core::*};

const BUYUK: u64 = 1 << 20;
/// Tek bir öğe: nereden, hangi tam yola.
#[derive(Clone, Debug)]
struct Kalem { k: Oge, hedef: String, /** hedefteki aynı adlı dosyanın yerine */ degistir: bool, /** hedefte üstü de yeni oluşuyor */ ic: bool, /** planın hangi kaynağından */ kok: usize, baglanti: bool }
/// Motorun sonucu.
#[derive(Default)]
pub struct Olan { /** kaynağı eksiksiz biten kaynak sıraları */ pub tamam: usize, pub hatalar: Vec<String>, /** en üst düzeyde yeni oluşanlar: (kaynak, hedef) */ pub yeni: Vec<(String, String)>, /** listede seçilecekler */ pub sec: Vec<String>, /** birleşip boşaldığı için silinen kaynak klasörler, en derindeki önce: (yol, öznitelik) */ pub bosalan: Vec<(String, u32)>, pub vazgecti: bool }

static SORAN: Mutex<Option<CakismaSor>> = Mutex::new(None);
pub fn soran(f: CakismaSor) { *kilit(&SORAN) = Some(f) }
/// Arayüze sorar ve yanıtı bekler. Aynı anda tek soru; soran yoksa öğe atlanır.
pub fn sor(i: &Is, kaynak: Oge, hedef: Oge, kalan: usize) -> (CakismaYanit, bool) {
    static TEK: Mutex<()> = Mutex::new(());
    // başka işin sorusu yanıtlanana dek bekler; iptal bu beklemeyi de keser
    let _t = loop { match TEK.try_lock() { Ok(t) => break t, Err(std::sync::TryLockError::Poisoned(z)) => break z.into_inner(), _ if i.dur() => return (CakismaYanit::Vazgec, true), _ => std::thread::sleep(Duration::from_millis(50)) } };
    let Some(f) = kilit(&SORAN).clone() else { return (CakismaYanit::Atla, true) };
    let (g, a) = channel();
    ui(move || f(Cakisma { kaynak, hedef, kalan }, Box::new(move |y, h| { let _ = g.send((y, h)); })));
    loop {
        match a.recv_timeout(Duration::from_millis(100)) { Ok(y) => return y, Err(RecvTimeoutError::Timeout) if !i.dur() => {}, _ => return (CakismaYanit::Vazgec, true) }
    }
}

/// Kaynakları hedef klasöre: adları ve yasak durumları denetler, sonra motoru çalıştırır.
pub fn klasore(i: &Is, kaynaklar: &[String], hedef: &str, tasi: bool) -> Olan {
    let mut o = Olan::default();
    let mut ciftler = Vec::new();
    match oznitelik(hedef) { Ok(a) if a & FILE_ATTRIBUTE_DIRECTORY.0 != 0 => {}, Ok(_) => { o.hatalar.push(format!("{}: klasör değil", son_ad(hedef))); return o }, Err(k) => { o.hatalar.push(hata_satiri(hedef, k)); return o } }
    // hedef ve bütün üstleri. Ağ yolunda ad yetmez: `\\bu-pc\pay` ile `D:\pay` aynı klasör olabilir; "üzerine yaz" ile taşımak tek kopyayı silerdi.
    // (İki yerel yolda dosya kimliğine bakılmaz: kopyalanmış disklerde numaralar da aynıdır.)
    let hg = gercek(hedef).unwrap_or_else(|| hedef.into());
    let kimlik = |y: &str| dosya_kimligi(y).ok().filter(|k| k.1 != 0).map(|k| (k.0, k.1));
    let zincir: Vec<_> = std::iter::successors(Some(&*hg), |y| Some(ust_klasor(y)).filter(|u| !u.is_empty())).map(|y| (anahtar(y.trim_end_matches('\\')), kimlik(y))).collect();
    let zincirde = |g: &str| { let (a, k) = (anahtar(g.trim_end_matches('\\')), if ag_yolu(g) || ag_yolu(&hg) { kimlik(g) } else { None }); zincir.iter().position(|z| z.0 == a || (k.is_some() && k == z.1)) };
    let mut alinan = HashSet::new();
    for k in kaynaklar {
        let b = match bilgi(k) { Ok(b) => b, Err(e) => { o.hatalar.push(hata_satiri(k, e)); continue } };
        let ayni_yer = gercek(ust_klasor(k)).is_some_and(|u| zincirde(&u) == Some(0));
        if b.oge.klasor && !b.baglanti && gercek(k).is_some_and(|g| zincirde(&g).is_some()) {
            o.hatalar.push(format!("{}: klasör kendi içine {}", b.oge.ad, if tasi { "taşınamaz" } else { "kopyalanamaz" })); continue
        }
        if ayni_yer && tasi { o.hatalar.push(format!("{}: zaten bu klasörde", b.oge.ad)); continue }
        let dolu = |a: &str| alinan.contains(&anahtar(a)) || var(&birlestir(hedef, a));
        // başka klasörlerden gelen iki "a.txt" birbirinin üzerine yazmasın
        let ad = if ayni_yer { kopya_adi(&b.oge.ad, b.oge.klasor, dolu) } else if alinan.contains(&anahtar(&b.oge.ad)) { bos_ad(&b.oge.ad, b.oge.klasor, dolu) } else { b.oge.ad.clone() };
        alinan.insert(anahtar(&ad));
        ciftler.push((k.clone(), birlestir(hedef, &ad)));
    }
    let h = std::mem::take(&mut o.hatalar);
    if !ciftler.is_empty() { o = kos(i, ciftler, tasi) }
    o.hatalar.splice(0..0, h);
    if !o.yeni.is_empty() { duyur(hedef) }
    o
}

/// Motor: planla → çakışmaları sor → aynı birimde yeniden adlandır, yoksa kopyala, doğrula, (taşımada) kaynağı sil.
pub fn kos(i: &Is, ciftler: Vec<(String, String)>, tasi: bool) -> Olan {
    let ne = if tasi { "Taşınıyor" } else { "Kopyalanıyor" };
    let mut o = Olan::default();
    let mut bozuk = vec![false; ciftler.len()];
    let (mut plan, mut bos_kalacak, mut cakisan) = (Vec::<Kalem>::new(), Vec::new(), Vec::new());
    // ---- plan. Kopyada bütün ağaç; taşımada yalnız birleşen klasörlerin içi açılır (gerisi tek adlandırma)
    i.yaz(ne, -1.0, "hazırlanıyor");
    let mut bak: Vec<(Kalem, bool)> = Vec::new();
    for (n, (k, h)) in ciftler.iter().enumerate().rev() { match bilgi(k) { Ok(b) => bak.push((Kalem { k: b.oge, hedef: h.clone(), degistir: false, ic: false, kok: n, baglanti: b.baglanti }, true)), Err(e) => { bozuk[n] = true; o.hatalar.push(hata_satiri(k, e)) } } }
    while let Some((mut k, sorgula)) = bak.pop() {
        if i.dur() { return Olan { vazgecti: true, ..o } }
        let eski = if sorgula { bilgi(&k.hedef).ok() } else { None };
        let (yol, hedef, kok, agac) = (k.k.yol.clone(), k.hedef.clone(), k.kok, k.k.klasor && !k.baglanti);
        let mut ic = k.ic;
        match eski {
            Some(e) if agac && e.oge.klasor => { if tasi { bos_kalacak.push(yol.clone()) } } // aynı adlı klasörler birleşir
            Some(e) if k.k.klasor || e.oge.klasor => { bozuk[kok] = true; o.hatalar.push(format!("{}: hedefte bu adda bir {} var", k.k.ad, if e.oge.klasor { "klasör" } else { "dosya" })); continue }
            Some(e) => { k.degistir = true; cakisan.push((plan.len(), e.oge)); plan.push(k); continue }
            None => { plan.push(k); if tasi || !agac { continue } ic = true }
        }
        let var: HashSet<String> = if ic { HashSet::new() } else { let mut v = HashSet::new(); let _ = listele(&hedef, &mut |x| { v.insert(anahtar(&x.oge.ad)); true }); v };
        let bas = bak.len();
        if let Err(e) = listele(&yol, &mut |x| { let s = var.contains(&anahtar(&x.oge.ad)); bak.push((Kalem { hedef: birlestir(&hedef, &x.oge.ad), k: x.oge, degistir: false, ic, kok, baglanti: x.baglanti }, s)); !i.dur() }) { bozuk[kok] = true; o.hatalar.push(hata_satiri(&yol, e)) }
        bak[bas..].reverse();
        if plan.len() % 512 < 8 { i.yaz(ne, -1.0, format!("hazırlanıyor  ·  {} öğe", plan.len())) }
    }
    // ---- sorular: ilk bayttan önce, tek tek ya da hepsine birden
    let (mut hep, mut atla, mut n) = (None, HashSet::new(), cakisan.len());
    let mut ezilen = HashSet::new();
    let mut alinan: HashSet<String> = if n > 0 { plan.iter().map(|p| anahtar(&p.hedef)).collect() } else { HashSet::new() };
    for (j, e) in cakisan {
        n -= 1;
        let y = match hep { Some(y) => y, None => { i.yaz(ne, -1.0, "yanıtın bekleniyor"); let (y, h) = sor(i, plan[j].k.clone(), e, n); if h { hep = Some(y) } y } };
        // harfe duyarlı klasörden (WSL) gelen `a.txt` ile `A.txt` aynı yere düşer: ikincisi az önce konanı ezmesin
        let y = if y == CakismaYanit::UzerineYaz && !ezilen.insert(anahtar(&plan[j].hedef)) { CakismaYanit::IkisiniDeTut } else { y };
        match y {
            CakismaYanit::Vazgec => return Olan { vazgecti: true, ..o },
            CakismaYanit::Atla => { atla.insert(j); }
            CakismaYanit::UzerineYaz => {}
            CakismaYanit::IkisiniDeTut => { let u = ust_klasor(&plan[j].hedef).to_string(); let a = bos_ad(son_ad(&plan[j].hedef), false, |a| { let y = birlestir(&u, a); alinan.contains(&anahtar(&y)) || var(&y) }); plan[j].hedef = birlestir(&u, &a); plan[j].degistir = false; alinan.insert(anahtar(&plan[j].hedef)); }
        }
    }
    let atlanan: HashSet<usize> = atla.iter().map(|j| plan[*j].kok).collect();
    let mut plan: Vec<Kalem> = plan.into_iter().enumerate().filter(|(j, _)| !atla.contains(j)).map(|(_, k)| k).collect();
    // ---- taşımada önce adlandırmayı dene: aynı birimdeyse anında biter; değilse ağacı aç, kopyala
    if tasi {
        let mut kalan = Vec::new();
        for k in plan {
            if i.dur() { o.vazgecti = true; break }
            match if i.deneme.ayri_birim { Err(17) } else { yerinden_al(&k.k.yol, &k.hedef, k.degistir) } {
                Ok(()) => { if !k.ic && !k.degistir { o.yeni.push((k.k.yol.clone(), k.hedef.clone())) } }
                Err(17) => { let bas = kalan.len(); kalan.push(k); let mut j = bas; while j < kalan.len() && !i.dur() { let u = kalan[j].clone(); j += 1; if u.k.klasor && !u.baglanti && let Err(e) = listele(&u.k.yol, &mut |x| { kalan.push(Kalem { hedef: birlestir(&u.hedef, &x.oge.ad), k: x.oge, degistir: false, ic: true, kok: u.kok, baglanti: x.baglanti }); !i.dur() }) { bozuk[u.kok] = true; o.hatalar.push(hata_satiri(&u.k.yol, e)) } } }
                Err(e) => { bozuk[k.kok] = true; o.hatalar.push(tasima_hatasi(&k.k.yol, &k.hedef, e)) }
            }
        }
        plan = kalan;
    }
    if !plan.is_empty() && !o.vazgecti { aktar(i, &plan, tasi, ne, &mut o, &mut bozuk) }
    if tasi { for k in bos_kalacak.into_iter().rev() { let a = oznitelik(&k).unwrap_or(0); if bosu_sil(&k).is_ok() { o.bosalan.push((k, a)) } } } // birleşen klasör ancak boşaldıysa gider
    o.vazgecti |= i.dur();
    o.tamam = if o.vazgecti { let bitti: HashSet<&String> = o.yeni.iter().map(|y| &y.0).collect(); ciftler.iter().enumerate().filter(|(n, c)| !bozuk[*n] && bitti.contains(&c.0)).count() } else { (0..ciftler.len()).filter(|n| !bozuk[*n] && !atlanan.contains(n)).count() };
    o.sec = ciftler.iter().enumerate().filter(|(n, _)| !bozuk[*n]).map(|(_, c)| c.1.clone()).filter(|h| var(h)).collect();
    if !o.yeni.is_empty() && o.sec.is_empty() { o.sec = o.yeni.iter().map(|y| y.1.clone()).collect() }
    o
}
/// Aynı birimde yer değiştirme. Farklı birim: Err(17).
pub fn yerinden_al(k: &str, h: &str, degistir: bool) -> std::result::Result<(), u32> {
    let dene = || unsafe { MoveFileExW(&w(k), &w(h), if degistir { MOVEFILE_REPLACE_EXISTING } else { Default::default() }) }.map_err(|e| kod(&e));
    let mut r = dene();
    let eski = if degistir && r == Err(5) { salt_okunuru_kaldir(h) } else { None };
    if eski.is_some() { r = dene() }
    // virüs tarayıcısı ya da dizinleyici az önce açmış olabilir: bırakması için ~1 sn tanınır ("erişim yok" çoğu kez kalıcıdır, bir kez denenir)
    for ms in [60, 120, 240, 480] { if !(r == Err(32) || r == Err(5) && ms == 60) { break } std::thread::sleep(Duration::from_millis(ms)); r = dene() }
    if r.is_err() { oznitelik_koy(h, eski) }
    r
}
/// İçinde açık dosya olan klasör taşınırken Windows yalnız "erişim yok" der: hakkımız varsa neden budur, "yönetici ol" denmez.
fn tasima_hatasi(k: &str, h: &str, e: u32) -> String {
    let hak = |y: &str, h: FILE_ACCESS_RIGHTS| unsafe { CreateFileW(&w(y), h.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None) }.map(|h| unsafe { let _ = CloseHandle(h); }).is_ok();
    if e == 5 && klasor_mu(k) && hak(k, DELETE) && hak(ust_klasor(h), FILE_ADD_SUBDIRECTORY) { return format!("{}: içinde açık bir dosya var; kullanan programı kapatıp yeniden dene", son_ad(k)) }
    hata_satiri(k, e)
}
/// Dönen: kaldırıldıysa önceki öznitelikler (iş yine olmazsa geri konur).
fn salt_okunuru_kaldir(y: &str) -> Option<u32> { let a = oznitelik(y).ok().filter(|a| a & FILE_ATTRIBUTE_READONLY.0 != 0)?; oznitelik_koy(y, Some(a & !FILE_ATTRIBUTE_READONLY.0)); Some(a) }
fn oznitelik_koy(y: &str, a: Option<u32>) { if let Some(a) = a { unsafe { let _ = SetFileAttributesW(&w(y), FILE_FLAGS_AND_ATTRIBUTES(a)); } } }
pub fn rastgele() -> String { use std::hash::{BuildHasher, Hasher}; format!("{:012x}", std::collections::hash_map::RandomState::new().build_hasher().finish() >> 16) }

/// Kopyalama aşaması: önce klasörler, sonra dosyalar (diskin kaldırdığı kadar iş parçacığıyla), en son klasör tarihleri ve kaynakların silinmesi.
fn aktar(i: &Is, plan: &[Kalem], tasi: bool, ne: &'static str, o: &mut Olan, bozuk: &mut [bool]) {
    let dosyalar: Vec<usize> = { let mut v: Vec<usize> = (0..plan.len()).filter(|j| !plan[*j].k.klasor).collect(); v.sort_by_key(|j| plan[*j].k.boyut < 8 * BUYUK); v };
    let toplam: u64 = dosyalar.iter().map(|j| plan[*j].k.boyut).sum();
    let hk = ust_klasor(&plan[0].hedef).to_string();
    // ---- yer ve dosya sistemi denetimi
    let (mut bos, mut fs) = (0u64, [0u16; 32]);
    let kok = birim_koku(&hk);
    let yer_var = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(&*kok), Some(&mut bos), None, None) }.is_ok();
    if let Some(b) = i.deneme.bos_yer { bos = b }
    if yer_var && toplam > bos { bozuk.fill(true); o.hatalar.push(format!("Yer yetmiyor: {} gerekli, hedefte {} boş", boyut_yaz(toplam), boyut_yaz(bos))); return }
    let fat = unsafe { GetVolumeInformationW(&HSTRING::from(&*kok), None, None, None, None, Some(&mut fs)) }.is_ok() && String::from_utf16_lossy(&fs).starts_with("FAT32");
    let (dk, dh) = (disk(&plan[0].k.yol), disk(&hk));
    let _sira = if toplam > 64 << 20 || plan.len() > 2000 { match Sira::al(i, vec![dk.anahtar.clone(), dh.anahtar.clone()]) { Some(s) => Some(s), None => { o.vazgecti = true; return } } } else { None };
    // ---- klasörler (planda üst klasör hep önce gelir)
    let sonuc: Vec<AtomicU8> = plan.iter().map(|_| AtomicU8::new(0)).collect(); // 0 yapılmadı, 1 tamam, 2 hata
    let hatalar = Mutex::new(Vec::new());
    let mut acilmayan = HashSet::new();
    for (j, k) in plan.iter().enumerate().filter(|(_, k)| k.k.klasor) {
        if i.dur() { break }
        if acilmayan.contains(ust_klasor(&k.hedef)) { acilmayan.insert(k.hedef.clone()); sonuc[j].store(2, Relaxed); continue }
        match klasor_ac(&k.k, &k.hedef, k.baglanti) { Ok(()) => sonuc[j].store(1, Relaxed), Err(e) => { sonuc[j].store(2, Relaxed); acilmayan.insert(k.hedef.clone()); kilit(&hatalar).push((j, hata_satiri(&k.k.yol, e))) } }
    }
    // ---- dosyalar
    let sayac = Sayac::yeni(ne, toplam, dosyalar.len() as u64);
    let sirada = AtomicUsize::new(0);
    let ek_bayrak = if dk.ag || dh.ag { if surum() >= 22621 { COPY_FILE_REQUEST_COMPRESSED_TRAFFIC } else { Default::default() } } else { Default::default() };
    let isle = || while let Some(&j) = dosyalar.get(sirada.fetch_add(1, Relaxed)) {
        if i.dur() { return }
        let k = &plan[j];
        if acilmayan.contains(ust_klasor(&k.hedef)) { sonuc[j].store(2, Relaxed); continue }
        sayac.yaz(i, &k.k.ad);
        let ek = if k.k.boyut >= 256 * BUYUK && dk.ssd && dh.ssd { ek_bayrak | COPY_FILE_NO_BUFFERING } else { ek_bayrak };
        let r = if fat && k.k.boyut >= u32::MAX as u64 { Err(223) } else { dosya(i, k, ek, &sayac) }.and_then(|_| if tasi { kaynagi_birak(k) } else { Ok(()) });
        match r {
            Ok(()) => sonuc[j].store(1, Relaxed),
            Err(995 | 1235) if i.dur() => return,
            Err(e) => { sonuc[j].store(2, Relaxed); kilit(&hatalar).push((j, hata_satiri(&k.k.yol, e))) }
        }
        sayac.dosya.fetch_add(1, Relaxed);
    };
    let iplik = dk.iplik.min(dh.iplik).min(dosyalar.len());
    if iplik <= 1 { isle() } else { std::thread::scope(|s| for _ in 0..iplik { s.spawn(|| { dongu::arka_oncelik(); i.kaydol(); isle() }); }) }
    // ---- klasör tarihleri; taşımada boşalan kaynak klasörler
    for (j, k) in plan.iter().enumerate().rev().filter(|(j, k)| k.k.klasor && sonuc[*j].load(Relaxed) == 1) {
        if !k.baglanti { klasor_tarihi(&k.k, &k.hedef) }
        if tasi && !i.dur() && let Err(e) = bosu_sil(&k.k.yol) && e != 145 { kilit(&hatalar).push((j, hata_satiri(&k.k.yol, e))) }
    }
    let mut h = hatalar.into_inner().unwrap_or_default();
    h.sort_by_key(|x| x.0);
    for (j, s) in h { bozuk[plan[j].kok] = true; o.hatalar.push(s) }
    for (k, s) in plan.iter().zip(&sonuc) {
        let s = s.load(Relaxed);
        if s != 1 { bozuk[k.kok] = true }
        if s == 1 && !k.ic && !k.degistir { o.yeni.push((k.k.yol.clone(), k.hedef.clone())) }
    }
    o.vazgecti |= i.dur();
}
fn klasor_ac(k: &Oge, hedef: &str, baglanti: bool) -> std::result::Result<(), u32> {
    unsafe {
        let h = w(hedef);
        // şablonlu oluşturma öznitelikleri ve bağlantının kendisini de kopyalar; olmazsa düz klasör
        if CreateDirectoryExW(&w(&k.yol), &h, None).is_ok() { return Ok(()) }
        if baglanti { return Err(son_hata()) }
        match CreateDirectoryW(&h, None) { Err(e) if kod(&e) != 183 || !klasor_mu(hedef) => Err(kod(&e)), _ => { let _ = SetFileAttributesW(&h, FILE_FLAGS_AND_ATTRIBUTES(k.oznitelik & 7)); Ok(()) } }
    }
}
/// Olabildiğince: virüs tarayıcısı içindeki dosyayı hâlâ açık tutuyorsa NTFS tarihi sonradan yine yenileyebilir.
fn klasor_tarihi(k: &Oge, hedef: &str) {
    unsafe {
        let Ok(h) = CreateFileW(&w(hedef), FILE_WRITE_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else { return };
        let t = FILETIME { dwLowDateTime: k.tarih as u32, dwHighDateTime: (k.tarih >> 32) as u32 };
        let _ = SetFileTime(h, None, None, Some(&t));
        let _ = CloseHandle(h);
    }
}
struct Izleyen<'a> { i: &'a Is, s: &'a Sayac, ad: &'a str, son: AtomicU64 }
unsafe extern "system" fn ilerledi(m: *const COPYFILE2_MESSAGE, v: *const std::ffi::c_void) -> COPYFILE2_MESSAGE_ACTION {
    let (m, z) = unsafe { (&*m, &*(v as *const Izleyen)) };
    if m.Type == COPYFILE2_CALLBACK_CHUNK_FINISHED { let t = unsafe { m.Info.ChunkFinished.uliTotalBytesTransferred }; z.s.bayt.fetch_add(t.saturating_sub(z.son.swap(t, Relaxed)), Relaxed); z.s.yaz(z.i, z.ad) }
    if z.i.dur() { COPYFILE2_PROGRESS_CANCEL } else { COPYFILE2_PROGRESS_CONTINUE }
}
/// Dosya ya eksiksizdir ya yoktur: büyükler ve başkasının yerine geçecekler geçici adla yazılır, bitince yerine konur.
fn dosya(i: &Is, k: &Kalem, ek: COPYFILE_FLAGS, s: &Sayac) -> std::result::Result<(), u32> {
    let gecici = k.degistir || k.k.boyut >= BUYUK;
    let h = if gecici { birlestir(ust_klasor(&k.hedef), &format!(".{}.wbd-parca", rastgele())) } else { k.hedef.clone() };
    let z = Izleyen { i, s, ad: &k.k.ad, son: 0.into() };
    let dene = |b: COPYFILE_FLAGS| {
        let p = COPYFILE2_EXTENDED_PARAMETERS { dwSize: size_of::<COPYFILE2_EXTENDED_PARAMETERS>() as u32, dwCopyFlags: COPY_FILE_FAIL_IF_EXISTS | b, pfCancel: std::ptr::null_mut(), pProgressRoutine: Some(ilerledi), pvCallbackContext: &z as *const _ as _ };
        unsafe { CopyFile2(&w(&k.k.yol), &w(&h), Some(&p)) }.map_err(|e| kod(&e))
    };
    let mut r = dene(ek);
    if matches!(r, Err(1 | 50 | 87)) && ek.0 != 0 { r = dene(Default::default()) } // RDP sürücüsü, exFAT kart ek bayrakları istemiyor
    if matches!(r, Err(5 | 32)) && !i.dur() { std::thread::sleep(Duration::from_millis(120)); r = dene(Default::default()) }
    if gecici {
        if r.is_ok() { r = yerinden_al(&h, &k.hedef, k.degistir) }
        if r.is_err() { salt_okunuru_kaldir(&h); let _ = std::fs::remove_file(uzun(&h)); }
    }
    s.bayt.fetch_add(k.k.boyut.saturating_sub(z.son.load(Relaxed)), Relaxed);
    r
}
/// Sürücüler arası taşımada kaynağı siler; ancak kopya aynı boy ve tarihte VE kaynak bu arada değişmemişse.
fn kaynagi_birak(k: &Kalem) -> std::result::Result<(), u32> {
    let (a, b) = (dosya_kimligi(&k.k.yol)?, dosya_kimligi(&k.hedef)?);
    if (a.0, a.1) == (b.0, b.1) && a.1 != 0 && !k.baglanti { return Err(183) } // başka yoldan bakılan aynı dosya: silinse geriye hiçbir şey kalmaz
    let (a, b) = ((a.2, a.3), (b.2, b.3));
    if a.0 != b.0 || (a.1 - b.1).abs() > 20_000_000 || (!k.baglanti && (a.0 != k.k.boyut || a.1 != k.k.tarih)) { return Err(DEGISTI) }
    if a.0 >= BUYUK && let Ok(f) = std::fs::OpenOptions::new().write(true).open(uzun(&k.hedef)) { let _ = f.sync_all(); } // elektrik kesilirse iki taraf birden gitmesin
    sil_bir(&k.k.yol, false)
}

/// Boş klasörü siler. Simgesi değiştirilmiş klasör salt okunurdur ve silinmez: özellik kaldırılıp denenir, yine olmuyorsa geri konur.
pub fn bosu_sil(y: &str) -> std::result::Result<(), u32> {
    let sil = || unsafe { RemoveDirectoryW(&w(y)) }.map_err(|e| kod(&e));
    match sil() {
        Err(5) => { let a = salt_okunuru_kaldir(y); sil().inspect_err(|_| oznitelik_koy(y, a)) }
        r => r,
    }
}
/// Tek dosya, bağlantı ya da boş klasör; salt okunurluk ve anlık kilitler aşılır.
fn sil_bir(y: &str, klasor: bool) -> std::result::Result<(), u32> {
    #[cfg(test)] assert!(y.contains(r"\target\sinama\"), "sınama kendi alanının dışında silemez");
    let (mut son, mut eski) = (0, None);
    for n in 0..12 {
        match unsafe { if klasor { RemoveDirectoryW(&w(y)) } else { DeleteFileW(&w(y)) } } {
            Ok(()) => return Ok(()),
            Err(e) => match kod(&e) { 2 | 3 => return Ok(()), k @ (5 | 32 | 145) => { son = k; if n == 0 && k == 5 { eski = salt_okunuru_kaldir(y) } else if n > 2 && k == 5 { break } else { std::thread::sleep(Duration::from_millis(40)) } }, k => { son = k; break } },
        }
    }
    oznitelik_koy(y, eski);
    Err(son)
}
/// Kalıcı silme: bağlantıların içine girilmez, en derinden yukarı. Dönen: (tamamlanan, hatalar).
pub fn kalici_sil(i: &Is, yollar: &[String]) -> (usize, Vec<String>) {
    let (mut tamam, mut hatalar, mut n) = (0, Vec::new(), 0u64);
    for y in yollar {
        if ust_klasor(y).is_empty() { hatalar.push(format!("{y}: bir sürücü ya da paylaşım silinemez")); continue }
        let b = match bilgi(y) { Ok(b) => b, Err(e) => { hatalar.push(hata_satiri(y, e)); continue } };
        let once = hatalar.len();
        // (yol, klasör mü, içi açıldı mı)
        let mut l = vec![(b.oge.yol, b.oge.klasor, b.baglanti)];
        while let Some((y, k, acik)) = l.pop() {
            if i.dur() { return (tamam, hatalar) }
            if k && !acik { l.push((y.clone(), true, true)); if let Err(e) = listele(&y, &mut |x| { l.push((x.oge.yol, x.oge.klasor, x.baglanti)); !i.dur() }) { hatalar.push(hata_satiri(&y, e)) } continue }
            if let Err(e) = sil_bir(&y, k) && (e != 145 || hatalar.len() == once) { hatalar.push(hata_satiri(&y, e)) }
            n += 1;
            if n % 64 == 1 { i.yaz("Siliniyor", if yollar.len() > 1 { tamam as f32 / yollar.len() as f32 } else { -1.0 }, format!("{}  ·  {n} öğe", son_ad(&y))) }
        }
        if hatalar.len() == once { tamam += 1 }
    }
    (tamam, hatalar)
}

/// (eski yol, yeni yol) çiftleri. Önce hepsi denetlenir; adlar birbirine dolaşıyorsa (a→b, b→a) geçici addan geçer.
pub fn adlandir(ciftler: &[(String, String)]) -> std::result::Result<(), (Vec<(String, String)>, String)> {
    let kaynak: HashSet<String> = ciftler.iter().map(|c| anahtar(&c.0)).collect();
    let mut hedefler = HashSet::new();
    let yok = |s: String| Err((vec![], s));
    for (e, y) in ciftler {
        if let Some(k) = ad_kusuru(son_ad(y)) { return yok(k) }
        if let Err(k) = oznitelik(e) { return yok(hata_satiri(e, k)) }
        if !hedefler.insert(anahtar(y)) { return yok(format!("İki öğeye aynı ad verilemez: {}", son_ad(y))) }
        if !kaynak.contains(&anahtar(y)) && var(y) { return yok(format!("Bu adda bir öğe zaten var: {}", son_ad(y))) }
    }
    let dolasik = ciftler.iter().any(|(e, y)| !ayni(e, y) && kaynak.contains(&anahtar(y)));
    let mut ara: HashMap<&str, String> = HashMap::new();
    let mut biten = Vec::new();
    // geri dönemeyen olursa geçici adı söylenir: dosya gizli adla sessizce kaybolmasın
    let geri_koy = |ara: &HashMap<&str, String>, mut s: String| { for (e, g) in ara { if yerinden_al(g, e, false).is_err() { s += &format!("; “{}” şimdilik “{}” adıyla duruyor", son_ad(e), son_ad(g)) } } s };
    if dolasik { for (e, _) in ciftler { let g = birlestir(ust_klasor(e), &format!(".{}.wbd-ad", rastgele())); if let Err(k) = yerinden_al(e, &g, false) { return yok(geri_koy(&ara, tasima_hatasi(e, e, k))) } ara.insert(e, g); } }
    for (e, y) in ciftler {
        if let Err(k) = yerinden_al(ara.get(&**e).map_or(e, |g| g), y, false) {
            // dolaşık adlarda bitenler başkasının eski adında durur: önce onlar geçici ada çekilir, sonra herkes eski adına döner
            if dolasik { for (e, y) in ciftler.iter().take(biten.len()) { let g = birlestir(ust_klasor(e), &format!(".{}.wbd-ad", rastgele())); if yerinden_al(y, &g, false).is_ok() { ara.insert(e, g); } } biten.clear() }
            return Err((biten, geri_koy(&ara, tasima_hatasi(e, y, k))))
        }
        ara.remove(&**e);
        biten.push((e.clone(), y.clone()));
    }
    Ok(())
}
fn yeni(yol: &str, klasor: bool) -> std::result::Result<(), String> {
    let r = if klasor { std::fs::create_dir(uzun(yol)) } else { std::fs::OpenOptions::new().write(true).create_new(true).open(uzun(yol)).map(|_| ()) };
    r.map_err(|e| match iok(&e) { 80 | 183 => "Bu adda bir öğe zaten var".into(), k => format!("Oluşturulamadı: {}", hata_metni(k)) })
}
/// Kısayol dosyası; oluşan yol döner. Tek iş parçacıklı COM ister.
fn kisayol(hedef: &str, klasor: &str) -> std::result::Result<String, String> {
    let g = if klasor_mu(hedef) { son_ad(hedef) } else { govde_uzanti(son_ad(hedef)).0 };
    let y = birlestir(klasor, &bos_ad(&format!("{g} - Kısayol.lnk"), false, |a| var(&birlestir(klasor, a))));
    kisayol_yaz(hedef, &y).map(|_| y)
}
/// `hedef`: dosya, klasör ya da `shell:AppsFolder\…`.
fn kisayol_yaz(hedef: &str, y: &str) -> std::result::Result<(), String> {
    let t = || -> Result<()> { unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        if hedef.starts_with("shell:") {
            let mut p = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(hedef), None, &mut p, 0, None)?;
            let r = l.SetIDList(p); CoTaskMemFree(Some(p as _)); r?
        } else {
            l.SetPath(&HSTRING::from(hedef))?;
            if !klasor_mu(hedef) { l.SetWorkingDirectory(&HSTRING::from(ust_klasor(hedef)))?; }
        }
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(y), true)
    } };
    t().map_err(|e| format!("Kısayol oluşturulamadı: {}", hata_metni(kod(&e))))
}
/// `masa`: masaüstü klasörleri, ilki kullanıcınınki. Aslına hiçbir durumda dokunulmaz.
pub fn masaustune_is(yol: &str, ad: &str, masa: &[String]) -> Sonuc {
    let Some(m) = masa.first() else { return olmadi("Masaüstü klasörü bulunamadı") };
    let yeni = |a: &str| birlestir(m, &bos_ad(a, false, |a| var(&birlestir(m, a))));
    let bitti = |y: String| { duyur(ust_klasor(&y)); oldu("", vec![y]) };
    if !yol.starts_with("shell:") {
        if !var(yol) {
            let Some(r) = kutu::bul(yol) else { return olmadi("Dosya yerinde yok, Geri Dönüşüm Kutusu'nda da bulunamadı. Taşınmış, adı değişmiş ya da sürücüsü takılı değil olabilir.") };
            if kutu::geri_koy(&[kutu::Kutuda { yol: yol.into(), yer: Some(r.clone()) }]).is_empty() { return masaustune_is(yol, ad, masa) }
            // özgün yeri yazılamıyor (ortak masaüstü yönetici ister): kullanıcının masaüstüne
            let y = yeni(son_ad(yol));
            let h = kutu::geri_koy(&[kutu::Kutuda { yol: y.clone(), yer: Some(r) }]);
            return if h.is_empty() { bitti(y) } else { olmadi(h.join("\n")) }
        }
        if masa.iter().any(|m| ayni(ust_klasor(yol), m)) { return oldu("", vec![yol.into()]) }
        // kısayolun kısayolu olmaz: kendisi kopyalanır
        if matches!(govde_uzanti(son_ad(yol)).1.to_lowercase().as_str(), ".lnk" | ".url") { let y = yeni(son_ad(yol)); return match std::fs::copy(uzun(yol), uzun(&y)) { Ok(_) => bitti(y), Err(e) => olmadi(hata_satiri(yol, iok(&e))) } }
    }
    let y = yeni(&format!("{}.lnk", ad_temizle(ad)));
    match kisayol_yaz(yol, &y) { Ok(()) => bitti(y), Err(e) => olmadi(e) }
}

// ---------- sözleşmenin işleri
pub fn kopyala_is(i: &Is, kaynaklar: &[String], hedef: &str, tasi: bool) -> Sonuc {
    let o = klasore(i, kaynaklar, hedef, tasi);
    let n = o.yeni.len();
    if n > 0 { if tasi { geri::ekle(format!("taşıma ({n} öğe)"), geri::Adim::Tasi(o.yeni.clone(), o.bosalan.clone())) } else { geri::ekle(format!("kopyalama ({n} öğe)"), geri::Adim::Yeni(geri::izle(&o.yeni))) } }
    if o.vazgecti && o.yeni.is_empty() && o.hatalar.is_empty() { return olmadi("Durduruldu") }
    ozetle(if tasi { "taşındı" } else { "kopyalandı" }, o.tamam, kaynaklar.len(), o.vazgecti, o.hatalar, o.sec)
}
pub fn sil_is(i: &Is, yollar: &[String], kalici: bool) -> Sonuc {
    if kalici { let (n, h) = kalici_sil(i, yollar); for u in yollar.iter().map(|y| ust_klasor(y)).collect::<HashSet<_>>() { duyur(u) } return ozetle("silindi", n, yollar.len(), i.dur(), h, vec![]) }
    if let Some((e, kalici)) = kutu::engel(i, yollar) { return olmadi(if kalici { format!("{e}. Kalıcı olarak silmek için Shift+Del kullan") } else { e }) }
    let (l, h) = kutu::at(i, yollar);
    let n = l.len();
    if n > 0 { geri::ekle(format!("silme ({n} öğe)"), geri::Adim::Sil(l)) }
    ozetle("geri dönüşüm kutusuna taşındı", n, yollar.len(), i.dur(), h, vec![])
}
pub fn adlandir_is(l: Vec<(String, String)>) -> Sonuc {
    if let Some(k) = l.iter().find_map(|(_, a)| ad_kusuru(a)) { return olmadi(k) }
    let c: Vec<(String, String)> = l.into_iter().map(|(e, a)| { let y = birlestir(ust_klasor(&e), &a); (e, y) }).filter(|(e, y)| e != y).collect();
    if c.is_empty() { return oldu("", vec![]) }
    let ad = |n| if n > 1 { format!("yeniden adlandırma ({n} öğe)") } else { "yeniden adlandırma".to_string() };
    match adlandir(&c) {
        Ok(()) => { geri::ekle(ad(c.len()), geri::Adim::Ad(c.clone())); oldu(if c.len() > 1 { format!("{} öğe yeniden adlandırıldı", c.len()) } else { "Yeniden adlandırıldı".into() }, c.into_iter().map(|x| x.1).collect()) }
        Err((b, s)) => { if !b.is_empty() { geri::ekle(ad(b.len()), geri::Adim::Ad(b)) } olmadi(s) }
    }
}
pub fn yeni_is(ust: &str, ad: &str, klasor: bool) -> Sonuc {
    let yol = birlestir(ust, ad);
    if let Some(e) = ad_kusuru(ad).or_else(|| yeni(&yol, klasor).err()) { return olmadi(e) }
    geri::ekle(if klasor { "yeni klasör" } else { "yeni dosya" }.into(), geri::Adim::Yeni(geri::izle(&[(String::new(), yol.clone())])));
    oldu(format!("Oluşturuldu: {ad}"), vec![yol])
}
pub fn kisayol_is(hedef: &str, klasor: &str) -> Sonuc { match kisayol(hedef, klasor) { Err(e) => olmadi(e), Ok(y) => { geri::ekle("kısayol".into(), geri::Adim::Yeni(geri::izle(&[(String::new(), y.clone())]))); oldu(format!("Oluşturuldu: {}", son_ad(&y)), vec![y]) } } }
