//! Çalan parça (Windows'un ortam denetimi). Yardımcı süreçte okunur: o kitaplık bazı sürümlerde süreci düşürüyor.
//!
//! Kabuk `--medya` sürecini başlatır; komutlar onun girişine satır satır, durum çıkışından kareler hâlinde gelir. Süreç çökerse ya da
//! susarsa artan aralarla yeniden başlatılır. Kabuk kapanınca girişi kapanır ve yardımcı kendiliğinden biter.
use crate::cekirdek::*;
use std::{io::{BufRead, Read, Write}, sync::{Arc, Mutex, atomic::{AtomicU8, Ordering::*}, mpsc::{self, RecvTimeoutError}}, time::{Duration, Instant}};
use windows::{Foundation::{IAsyncOperation, IAsyncOperationWithProgress, TypedEventHandler}, Media::Control::*, Storage::Streams::*, Win32::System::Com::*, core::RuntimeType};

#[derive(Clone, Debug, Default)]
pub struct MedyaDurum { pub baslik: String, pub sanatci: String, pub kapak: Option<Resim>, pub caliyor: bool, pub konum: f32, pub sure: f32, /** `konum`un ölçüldüğü an (`zaman()`) */ pub an: f64 }
impl MedyaDurum { pub fn simdi(&self, z: f64) -> f32 { let k = self.konum + if self.caliyor { (z - self.an) as f32 } else { 0.0 }; if self.sure > 0.0 { k.min(self.sure) } else { k } } }

// ---------- kabuk tarafı
type Dinleyen = Arc<dyn Fn(Option<MedyaDurum>) + Send + Sync>;
struct Istemci { son: Option<MedyaDurum>, dinleyen: Vec<Dinleyen>, basladi: bool }
static ISTEMCI: Mutex<Istemci> = Mutex::new(Istemci { son: None, dinleyen: Vec::new(), basladi: false });
static GIRIS: Mutex<Option<std::process::ChildStdin>> = Mutex::new(None);

/// Değiştikçe arayüz iş parçacığında; hiçbir şey yoksa None.
pub fn izle(f: impl Fn(Option<MedyaDurum>) + Send + Sync + 'static) {
    let f: Dinleyen = Arc::new(f);
    let (son, basla) = { let mut i = kilit(&ISTEMCI); i.dinleyen.push(f.clone()); (i.son.clone(), !std::mem::replace(&mut i.basladi, true)) };
    if son.is_some() { ui(move || f(son)) }
    // iş parçacığı açmak dolu bilgisayarda 100 ms'yi aşabiliyor: arayüzde değil, işçide
    if basla && !sinamada() { is(|| { let _ = std::thread::Builder::new().name("medya".into()).spawn(surdur); }) }
}
/// Durum arayüz iş parçacığında kurulur (`an` oranın saatidir) ve aynı adımda yayılır: sıra bozulmaz.
fn yay(d: impl FnOnce() -> Option<MedyaDurum> + Send + 'static) { ui(move || { let d = d(); let l = { let mut i = kilit(&ISTEMCI); i.son = d.clone(); i.dinleyen.clone() }; for f in l { f(d.clone()) } }) }
/// Yardımcıdan gelen kare. Durum iki adımda yayılırken ardından gelen "yok" onu geçiyor, kapanan oynatıcının parçası ekranda kalıyordu.
fn isle(k: Kare, kapak: &mut Option<Resim>) {
    match k {
        Kare::Kapak(r) => *kapak = r,
        Kare::Yok => yay(|| None),
        Kare::Canli => {}
        Kare::Durum(d) => { let (kapak, t) = (kapak.clone(), Instant::now()); yay(move || Some(MedyaDurum { baslik: d.baslik, sanatci: d.sanatci, kapak, caliyor: d.caliyor, konum: d.konum, sure: d.sure, an: zaman() - t.elapsed().as_secs_f64() })) }
    }
}
fn gonder(s: String) {
    // boru doluysa (yardımcı takıldı) arayüz beklemesin
    is(move || if let Some(g) = &mut *kilit(&GIRIS) { let _ = writeln!(g, "{s}"); });
}
/// Sonucu beklemeden göster; yardımcının cevabı düzeltir.
fn hemen(f: impl FnOnce(&mut MedyaDurum)) { let d = kilit(&ISTEMCI).son.clone(); if let Some(mut d) = d { let z = zaman(); (d.konum, d.an) = (d.simdi(z), z); f(&mut d); yay(move || Some(d)) } }
/// -1 önceki, 0 oynat / duraklat, 1 sonraki.
pub fn komut(k: i8) { if k == 0 { hemen(|d| d.caliyor = !d.caliyor) } gonder(format!("k{k}")) }
/// Parçanın saniyesine git.
pub fn git(sn: f32) { hemen(|d| d.konum = sn); gonder(format!("g{sn}")) }

/// Yardımcıyı ayakta tutar. Bekleyen her satırı kendi iş parçacığındadır.
fn surdur() {
    use std::os::windows::process::CommandExt;
    dongu::arka_oncelik();
    let mut hata = 0usize;
    loop {
        let bas = Instant::now();
        let c = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--medya").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn()); // CREATE_NO_WINDOW
        if let Ok(mut c) = c {
            *kilit(&GIRIS) = c.stdin.take();
            let (g, a) = mpsc::sync_channel(8);
            if let Some(mut o) = c.stdout.take() { std::thread::spawn(move || { dongu::arka_oncelik(); while let Ok(k) = kare_oku(&mut o) { if g.send(k).is_err() { break } } }); }
            let mut kapak = None;
            // yardımcı en geç 20 sn'de bir ses verir; vermiyorsa takılmıştır
            while let Ok(k) = a.recv_timeout(Duration::from_secs(60)) { isle(k, &mut kapak) }
            let _ = c.kill();
            *kilit(&GIRIS) = None;
            let kod = c.wait().ok().and_then(|s| s.code());
            yay(|| None);
            // bu Windows'ta ortam denetimi hiç yok: on dakikada bir boşuna süreç başlatma
            if kod == Some(YOK_KODU) { return }
        }
        hata = if bas.elapsed() > Duration::from_secs(120) { 0 } else { hata + 1 };
        if hata == 5 { ayar::kaydet_satir("hata.txt", "çalan parça okunamıyor: yardımcı süreç üst üste kapandı") }
        std::thread::sleep(Duration::from_secs([1, 3, 10, 30, 120, 600][hata.min(5)]));
    }
}

// ---------- kareler: tür (1), uzunluk (4), içerik
#[derive(Clone, Debug, PartialEq, Default)]
struct Ham { baslik: String, sanatci: String, caliyor: bool, konum: f32, sure: f32 }
#[derive(Debug, PartialEq)]
enum Kare { Durum(Ham), Kapak(Option<Resim>), Yok, Canli }
fn kare_yaz(k: &Kare) -> Vec<u8> {
    let (tur, mut v) = match k { Kare::Durum(_) => (b'D', vec![]), Kare::Kapak(_) => (b'K', vec![]), Kare::Yok => (b'Y', vec![]), Kare::Canli => (b'C', vec![]) };
    match k {
        Kare::Durum(d) => { v.push(d.caliyor as u8); v.extend(d.konum.to_le_bytes()); v.extend(d.sure.to_le_bytes()); v.extend((d.baslik.len() as u32).to_le_bytes()); v.extend(d.baslik.as_bytes()); v.extend(d.sanatci.as_bytes()); }
        Kare::Kapak(Some(r)) => { v.extend(r.en.to_le_bytes()); v.extend(r.boy.to_le_bytes()); v.extend(r.veri.iter()); }
        _ => {}
    }
    let mut c = vec![tur];
    c.extend((v.len() as u32).to_le_bytes()); c.extend(v);
    c
}
fn kare_oku(g: &mut impl Read) -> std::io::Result<Kare> {
    let bozuk = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut b = [0u8; 5];
    g.read_exact(&mut b)?;
    let u32_ = |v: &[u8], i: usize| v.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap())).ok_or_else(bozuk);
    let n = u32_(&b, 1)? as usize;
    if n > 16 << 20 { return Err(bozuk()) }
    let mut v = vec![0u8; n];
    g.read_exact(&mut v)?;
    Ok(match b[0] {
        b'D' => { let y = u32_(&v, 9)? as usize; let m = |x: Option<&[u8]>| x.map(|x| String::from_utf8_lossy(x).into_owned()).ok_or_else(bozuk); Kare::Durum(Ham { caliyor: v[0] != 0, konum: f32::from_bits(u32_(&v, 1)?), sure: f32::from_bits(u32_(&v, 5)?), baslik: m(v.get(13..13 + y))?, sanatci: m(v.get(13 + y..))? }) }
        b'K' if n == 0 => Kare::Kapak(None),
        b'K' => { let (e, h) = (u32_(&v, 0)?, u32_(&v, 4)?); if (e as usize).checked_mul(h as usize).and_then(|p| p.checked_mul(4)) != Some(n - 8) { return Err(bozuk()) } Kare::Kapak(Some(Resim::yeni(e, h, v.split_off(8)))) }
        b'Y' => Kare::Yok, b'C' => Kare::Canli,
        _ => return Err(bozuk()),
    })
}

// ---------- yardımcı süreç
/// Süreli WinRT işlemi: `.join()` sonsuza dek bekler, bu beklemez; süresi dolunca vazgeçer. Arka planda çağrılır.
pub fn sinirli<T: RuntimeType + 'static>(o: windows::core::Result<IAsyncOperation<T>>, ms: u64) -> Option<T> {
    let o = o.ok()?;
    let (g, a) = mpsc::channel();
    o.when(move |s| { let _ = g.send(Tasi(s.ok())); }).ok()?;
    a.recv_timeout(Duration::from_millis(ms)).map_or_else(|_| { let _ = o.Cancel(); None }, |s| s.0)
}
/// Çok iş parçacıklı COM dairesinde sonuç iş parçacıkları arasında serbestçe taşınır.
struct Tasi<T>(T);
unsafe impl<T> Send for Tasi<T> {}
fn sinirli2<T: RuntimeType + 'static, P: RuntimeType>(o: windows::core::Result<IAsyncOperationWithProgress<T, P>>, ms: u64) -> Option<T> {
    let o = o.ok()?;
    let (g, a) = mpsc::channel();
    o.when(move |s| { let _ = g.send(Tasi(s.ok())); }).ok()?;
    a.recv_timeout(Duration::from_millis(ms)).map_or_else(|_| { let _ = o.Cancel(); None }, |s| s.0)
}

type Oturum = GlobalSystemMediaTransportControlsSession;
type Durum = GlobalSystemMediaTransportControlsSessionPlaybackStatus;
const KAPALI: Durum = GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed;
const DEGISIYOR: Durum = GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing;
const CALIYOR: Durum = GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
const DURAKLADI: Durum = GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused;
struct Aday { ad: String, durum: Durum, /** Windows'un seçtiği */ sistemin: bool }
/// Hangi oynatıcı gösterilsin: çalan öne geçer; parça değişirken (durumu belirsizken) eskisinde kalınır.
fn sec(l: &[Aday], onceki: &str) -> Option<usize> {
    let olc: [&dyn Fn(&Aday) -> bool; 7] = [&|a| a.sistemin && a.durum == CALIYOR, &|a| a.durum == CALIYOR, &|a| a.ad == onceki && a.durum == DEGISIYOR, &|a| a.sistemin && a.durum != KAPALI, &|a| a.ad == onceki && a.durum != KAPALI, &|a| a.durum == DURAKLADI, &|a| a.durum != KAPALI];
    olc.iter().find_map(|f| l.iter().position(f))
}
/// Oynatıcının bildirdiği konum eskimiştir: bildirdiği andan bu yana geçen süre eklenir (100 ns birimleri).
fn konum(bas: i64, son: i64, yer: i64, guncel: i64, simdi: i64, caliyor: bool, hiz: f64) -> (f32, f32) {
    let sn = |t: i64| t as f64 / 1e7;
    let sure = sn(son - bas).max(0.0);
    let hiz = if (0.05..=4.0).contains(&hiz) { hiz } else { 1.0 };
    let gecen = if caliyor && guncel > 0 { sn(simdi - guncel).max(0.0) * hiz } else { 0.0 };
    let k = (sn(yer - bas) + gecen).max(0.0);
    ((if sure > 0.0 { k.min(sure) } else { 0.0 }) as f32, sure as f32)
}

/// Yardımcının çıkış kodu: bu Windows'ta ortam denetimi yok (N sürümleri), yeniden başlatma.
const YOK_KODU: i32 = 2;
const OTURUM: u8 = 1; const CALMA: u8 = 2; const PARCA: u8 = 4;
static BIT: AtomicU8 = AtomicU8::new(0);
enum Mesaj { Olay, Komut(i8), Git(f32), Bitti }
struct Dinle { o: Oturum, ad: String, t: (i64, i64, i64) }
impl Drop for Dinle { fn drop(&mut self) { let _ = self.o.RemovePlaybackInfoChanged(self.t.0); let _ = self.o.RemoveMediaPropertiesChanged(self.t.1); let _ = self.o.RemoveTimelinePropertiesChanged(self.t.2); } }

/// `--medya`: yardımcı süreç.
pub fn calistir() -> ! {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let (g, a) = mpsc::channel();
    let g2 = g.clone();
    std::thread::spawn(move || {
        for s in std::io::stdin().lock().lines().map_while(Result::ok) {
            let m = match s.split_at_checked(1) { Some(("k", n)) => n.trim().parse().ok().map(Mesaj::Komut), Some(("g", n)) => n.trim().parse().ok().map(Mesaj::Git), _ => None };
            if let Some(m) = m { let _ = g2.send(m); }
        }
        let _ = g2.send(Mesaj::Bitti);
        // sahibi gitti: takılmış bir çağrı süreci ayakta tutmasın
        std::thread::sleep(Duration::from_secs(3));
        dongu::bitir(0)
    });
    dongu::bitir(oku(g, a).is_none() as u32)
}
/// Bütün çağrılar bu iş parçacığından; olaylar yalnız işaret bırakır.
fn oku(g: mpsc::Sender<Mesaj>, a: mpsc::Receiver<Mesaj>) -> Option<()> {
    let haber = move |b: u8| { let g = g.clone(); move || if BIT.fetch_or(b, AcqRel) == 0 { let _ = g.send(Mesaj::Olay); } };
    let istek = GlobalSystemMediaTransportControlsSessionManager::RequestAsync();
    if istek.as_ref().is_err_and(|h| h.code() == windows::Win32::Foundation::REGDB_E_CLASSNOTREG) { dongu::bitir(YOK_KODU as u32) }
    // açılışta dolu bilgisayarda saniyeler sürer; kimse beklemiyor (kabuk 60 sn sessizliğe izin verir)
    let yonetici = sinirli(istek, 30_000)?;
    let h = haber(OTURUM); let _ = yonetici.SessionsChanged(&TypedEventHandler::new(move |_, _| { h(); Ok(()) }));
    let h = haber(OTURUM); let _ = yonetici.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { h(); Ok(()) }));
    let yaz = |k: &Kare| -> Option<()> { let mut o = std::io::stdout().lock(); o.write_all(&kare_yaz(k)).ok()?; o.flush().ok() };
    let durumu = |o: &Oturum| o.GetPlaybackInfo().and_then(|b| b.PlaybackStatus()).unwrap_or(KAPALI);
    let mut l: Vec<Dinle> = vec![];
    let (mut secili, mut son, mut son_an, mut parca): (String, Option<Ham>, Instant, (String, String, String)) = (String::new(), None, Instant::now(), Default::default());
    let mut bit = OTURUM | CALMA | PARCA;
    // "bir şey çalmıyor" bir kez söylenir: her 20 sn'de yinelenince bar boşta yeniden çiziliyordu
    let (mut son_kapak, mut yok) = (None::<Resim>, false);
    loop {
        // oturumlar: olayla ya da (bazı sistemlerde olay hiç gelmez) seyrek denetimde değişmişse
        let yeni: Vec<(Oturum, String)> = yonetici.GetSessions().map(|v| v.into_iter().map(|o| { let ad = o.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default(); (o, ad) }).collect()).unwrap_or_default();
        // aynı adla yerine yenisi gelmiş olabilir (tarayıcıda sekme değişimi): eldeki kapandıysa da liste yenilenir
        if bit & OTURUM != 0 && (!yeni.iter().map(|y| &y.1).eq(l.iter().map(|d| &d.ad)) || l.iter().any(|d| durumu(&d.o) == KAPALI)) || yeni.len() != l.len() {
            l = yeni.into_iter().map(|(o, ad)| {
                let (x, y, z) = (haber(CALMA), haber(PARCA | CALMA), haber(CALMA));
                let t = (o.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { x(); Ok(()) })).unwrap_or(0), o.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { y(); Ok(()) })).unwrap_or(0), o.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { z(); Ok(()) })).unwrap_or(0));
                Dinle { o, ad, t }
            }).collect();
            bit |= PARCA;
        }
        let sistemin = yonetici.GetCurrentSession().and_then(|s| s.SourceAppUserModelId()).map(|h| h.to_string_lossy()).unwrap_or_default();
        let adaylar: Vec<Aday> = l.iter().map(|d| Aday { ad: d.ad.clone(), durum: durumu(&d.o), sistemin: d.ad == sistemin }).collect();
        let s = sec(&adaylar, &secili);
        match s {
            None => { secili.clear(); son = None; if !std::mem::replace(&mut yok, true) { yaz(&Kare::Yok)? } }
            Some(i) => {
                let o = &l[i].o;
                if secili != l[i].ad { secili = l[i].ad.clone(); bit |= PARCA }
                if bit & PARCA != 0 {
                    // parça değişirken başlık bir an boşalır: "bir şey çalmıyor" demeden önce yeniden sor
                    let mut b = None;
                    for _ in 0..3 {
                        b = sinirli(o.TryGetMediaPropertiesAsync(), 2500);
                        if b.as_ref().is_some_and(|b| b.Title().is_ok_and(|t| !t.is_empty())) { break }
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    let m = |h: windows::core::Result<windows::core::HSTRING>| h.map(|h| h.to_string_lossy()).unwrap_or_default();
                    let y = b.as_ref().map(|b| (m(b.Title()), m(b.Artist()), m(b.AlbumTitle()))).unwrap_or_default();
                    let k = b.and_then(|b| b.Thumbnail().ok()).and_then(|k| kapak(&k));
                    if kapak_gider(y != parca || son.is_none(), &son_kapak, &k) {
                        yaz(&Kare::Kapak(k.clone()))?;
                        (parca, son_kapak, son) = (y, k, None);
                    }
                }
                if parca.0.is_empty() { son = None; if !std::mem::replace(&mut yok, true) { yaz(&Kare::Yok)? } } else {
                    let bilgi = o.GetPlaybackInfo().ok();
                    let caliyor = adaylar[i].durum == CALIYOR || adaylar[i].durum == DEGISIYOR && son.as_ref().is_some_and(|s| s.caliyor);
                    let hiz = bilgi.and_then(|b| b.PlaybackRate().ok()).and_then(|r| r.Value().ok()).unwrap_or(1.0);
                    let (k, sure) = o.GetTimelineProperties().and_then(|t| Ok(konum(t.StartTime()?.duration, t.EndTime()?.duration, t.Position()?.duration, t.LastUpdatedTime()?.universal_time, simdi_100ns(), caliyor, hiz))).unwrap_or_default();
                    let y = Ham { baslik: parca.0.clone(), sanatci: parca.1.clone(), caliyor, konum: k, sure };
                    // aynı şeyi iki kez söyleme: olaylar her tıklamada iki üç kez gelir
                    let ayni = son.as_ref().is_some_and(|s| { let beklenen = s.konum + if s.caliyor { son_an.elapsed().as_secs_f32() } else { 0.0 }; Ham { konum: k, ..s.clone() } == y && (beklenen - k).abs() < 1.2 });
                    if !ayni { yaz(&Kare::Durum(y.clone()))?; (son, son_an, yok) = (Some(y), Instant::now(), false) }
                }
            }
        }
        bit = 0;
        match a.recv_timeout(Duration::from_secs(20)) {
            Err(RecvTimeoutError::Timeout) => { yaz(&Kare::Canli)?; bit = OTURUM | CALMA | if parca.0.is_empty() { PARCA } else { 0 } } // dolu bilgisayarda ad süresinde gelmediyse yeniden sor
            Err(_) | Ok(Mesaj::Bitti) => return Some(()),
            Ok(Mesaj::Olay) => { std::thread::sleep(Duration::from_millis(60)); if BIT.load(Acquire) & PARCA != 0 { std::thread::sleep(Duration::from_millis(240)) } }
            Ok(m) => if let Some(o) = l.iter().find(|d| d.ad == secili).map(|d| &d.o) {
                let _ = sinirli(match m { Mesaj::Komut(0) => o.TryTogglePlayPauseAsync(), Mesaj::Komut(k) if k > 0 => o.TrySkipNextAsync(), Mesaj::Git(s) => { let b = o.GetTimelineProperties().and_then(|t| t.StartTime()).map_or(0, |t| t.duration); o.TryChangePlaybackPositionAsync(b + (s as f64 * 1e7) as i64) } _ => o.TrySkipPreviousAsync() }, 2500);
                // kabuk sonucu önceden gösterdi: gerçek durum her zaman yeniden bildirilsin
                std::thread::sleep(Duration::from_millis(150)); son = son.map(|s| Ham { sure: -1.0, ..s }); bit = CALMA
            } else { yok = false } // oynatıcı kapanmış ama kabuk düğmeye basılınca onu yeniden gösterdi
        }
        bit |= BIT.swap(0, AcqRel);
    }
}
/// Kapak çoğu oynatıcıda addan sonra gelir ya da önce eski parçanınki verilir: aynı parçada da değişince yollanır; okunamayan yenisi eldekini silmez.
fn kapak_gider(yeni_parca: bool, eski: &Option<Resim>, k: &Option<Resim>) -> bool { let v = |r: &Option<Resim>| r.as_ref().map(|r| (r.en, r.veri.clone())); yeni_parca || k.is_some() && v(k) != v(eski) }
fn simdi_100ns() -> i64 { let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() }; ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64 }
/// Kapak burada küçültülür; kabuğa yalnız çizilecek piksel gider.
fn kapak(k: &IRandomAccessStreamReference) -> Option<Resim> {
    let a = sinirli(k.OpenReadAsync(), 2200)?;
    let n = a.Size().ok()?;
    if n == 0 || n > 8 << 20 { return None }
    let b = Buffer::Create(n as u32).ok()?;
    let b = sinirli2(a.ReadAsync(&b, n as u32, InputStreamOptions::None), 2200)?;
    let mut v = vec![0u8; b.Length().ok()? as usize];
    DataReader::FromBuffer(&b).ok()?.ReadBytes(&mut v).ok()?;
    let _ = a.Close();
    Some(resim::coz_bellek(&v, 160).ok()?.0)
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[test] fn kareler() {
        let d = Ham { baslik: "Uzun İnce Bir Yoldayım".into(), sanatci: "Âşık Veysel".into(), caliyor: true, konum: 61.5, sure: 240.0 };
        let r = Resim::yeni(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let b = [kare_yaz(&Kare::Kapak(Some(r))), kare_yaz(&Kare::Durum(d.clone())), kare_yaz(&Kare::Kapak(None)), kare_yaz(&Kare::Yok), kare_yaz(&Kare::Canli)].concat();
        let mut g = &b[..];
        let Kare::Kapak(Some(k)) = kare_oku(&mut g).unwrap() else { panic!() }; assert_eq!((k.en, k.boy, k.veri[7]), (2, 1, 8));
        assert_eq!(kare_oku(&mut g).unwrap(), Kare::Durum(d));
        assert_eq!([kare_oku(&mut g).unwrap(), kare_oku(&mut g).unwrap(), kare_oku(&mut g).unwrap()], [Kare::Kapak(None), Kare::Yok, Kare::Canli]);
        assert!(kare_oku(&mut g).is_err(), "boru kapandı");
        // bozuk kare çökertmez
        for b in [&b"K\x08\0\0\0\0\0\0\x80\0\0\0\x80"[..], b"K\x0c\0\0\0\0\0\0\x80\0\0\0\x80abcd", &b"D\x03\0\0\0abc"[..], b"K\x09\0\0\0\x01\0\0\0\x01\0\0\0a", b"X\0\0\0\0", b"D\xff\xff\xff\xff", b"D\x0d\0\0\0\0\0\0\0\0\0\0\0\0\xff\xff\0\0"] { assert!(kare_oku(&mut &b[..]).is_err()) }
    }
    #[test] fn kare_sirasi() {
        // oynatıcı kapanırken arayüz meşguldü: "parça" ile "yok" aynı turda işlenir; son söz "yok" olmalı
        sinama_baslat();
        let l = Arc::new(Mutex::new(vec![]));
        let l2 = l.clone(); izle(move |m| kilit(&l2).push(m.map(|m| (m.baslik, m.kapak.is_some()))));
        let mut kapak = None;
        for k in [Kare::Kapak(Some(Resim::yeni(1, 1, vec![0; 4]))), Kare::Durum(Ham { baslik: "a".into(), ..Default::default() }), Kare::Canli, Kare::Kapak(None), Kare::Durum(Ham { baslik: "b".into(), ..Default::default() }), Kare::Yok] { isle(k, &mut kapak) }
        dongu::pompala(20);
        assert_eq!(*kilit(&l), [Some(("a".to_string(), true)), Some(("b".to_string(), false)), None]);
        assert!(kilit(&ISTEMCI).son.is_none());
    }
    #[test] fn oynatici_secimi() {
        let a = |ad: &str, durum, sistemin| Aday { ad: ad.into(), durum, sistemin };
        assert_eq!(sec(&[], "x"), None);
        assert_eq!(sec(&[a("t", DURAKLADI, true), a("m", CALIYOR, false)], "t"), Some(1), "çalan öne geçer");
        assert_eq!(sec(&[a("t", DURAKLADI, true), a("m", DEGISIYOR, false)], "m"), Some(1), "parça değişirken yerinde kalır");
        assert_eq!(sec(&[a("t", KAPALI, true), a("m", DURAKLADI, false)], ""), Some(1));
        assert_eq!(sec(&[a("t", KAPALI, true)], "t"), None);
    }
    #[test] fn kapak_sonradan_gelir() {
        let r = |v: u8| Some(Resim::yeni(1, 1, vec![v; 4]));
        assert!(kapak_gider(true, &r(1), &None), "yeni parça: eski kapak kalmaz");
        assert!(kapak_gider(false, &None, &r(1)) && kapak_gider(false, &r(1), &r(2)), "aynı parçada sonradan gelen kapak");
        assert!(!kapak_gider(false, &r(1), &r(1)) && !kapak_gider(false, &r(1), &None) && !kapak_gider(false, &None, &None));
    }
    #[test] fn konum_hesabi() {
        let s = 10_000_000i64;
        assert_eq!(konum(0, 200 * s, 50 * s, 1000 * s, 1010 * s, true, 1.0), (60.0, 200.0));
        assert_eq!(konum(0, 200 * s, 50 * s, 1000 * s, 1010 * s, false, 1.0).0, 50.0);
        assert_eq!(konum(0, 200 * s, 50 * s, 1000 * s, 9000 * s, true, 1.0).0, 200.0, "sürenin sonunu aşmaz");
        assert_eq!(konum(0, 200 * s, 50 * s, 1000 * s, 1010 * s, true, 1.5).0, 65.0);
        assert_eq!(konum(0, 200 * s, 50 * s, 1000 * s, 1010 * s, true, 0.0).0, 60.0, "geçersiz hız");
        assert_eq!(konum(0, 0, 0, 0, 9 * s, true, 1.0), (0.0, 0.0), "canlı yayın: süre yok");
        let d = MedyaDurum { caliyor: true, konum: 10.0, sure: 12.0, an: 5.0, ..Default::default() }; assert_eq!((d.simdi(6.0), d.simdi(99.0)), (11.0, 12.0));
    }
}
