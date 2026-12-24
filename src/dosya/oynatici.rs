//! Ses ve video önizlemesi: Media Foundation kendi iş parçacığında; kareler resim olarak gelir. Durakken hiçbir şey çalışmaz.
use super::gezgin::Gezgin;
use crate::cekirdek::{aygit::wic, *};
use std::{sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::Duration};
use windows::{
    Win32::{Foundation::*, Graphics::{Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Imaging::*}, Media::MediaFoundation::*, System::{Com::*, LibraryLoader::*}},
    core::*,
};

#[derive(Clone, Default)]
pub struct Medya { pub kare: Option<Resim>, pub sure: f64, pub konum: f64, pub oynuyor: bool, pub hazir: bool, pub hata: bool }
enum Komut { Oynat(bool), Git(f64), Olay(u32), Kapat }
/// Bırakılınca durur ve dosyayı kapatır (`kapandi` doğru olur).
pub struct Oynatici { k: mpsc::Sender<Komut>, pub durum: Arc<Mutex<Medya>>, pub kapandi: Arc<AtomicBool> }
impl Drop for Oynatici { fn drop(&mut self) { let _ = self.k.send(Komut::Kapat); } }

#[implement(IMFMediaEngineNotify)]
struct Haberci(Mutex<mpsc::Sender<Komut>>);
impl IMFMediaEngineNotify_Impl for Haberci_Impl { fn EventNotify(&self, olay: u32, _: usize, _: u32) -> Result<()> { let _ = kilit(&self.0).send(Komut::Olay(olay)); Ok(()) } }

/// mfplat, Windows'un "N" sürümlerinde yoktur: exe'ye bağlanırsa program hiç açılmaz, bu yüzden gerektiğinde yüklenir.
struct Mf { kapat: unsafe extern "system" fn() -> HRESULT, oznitelik: unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT }
unsafe fn mf() -> Option<Mf> {
    unsafe {
        let m = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let ac: unsafe extern "system" fn(u32, u32) -> HRESULT = std::mem::transmute(GetProcAddress(m, s!("MFStartup"))?);
        let y = Mf { kapat: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFShutdown"))?), oznitelik: std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(GetProcAddress(m, s!("MFCreateAttributes"))?) };
        ac(MF_VERSION, MFSTARTUP_LITE).is_ok().then_some(y)
    }
}

impl Oynatici {
    /// `en_cok`: karenin en uzun kenarı (piksel).
    pub fn yeni(yol: &str, en_cok: u32, posta: Posta<Gezgin>) -> Oynatici {
        let (g, a) = mpsc::channel();
        let o = Oynatici { k: g.clone(), durum: Default::default(), kapandi: Default::default() };
        let (d, y, bitti) = (o.durum.clone(), yol.to_string(), o.kapandi.clone());
        let (d2, bitti2) = (d.clone(), bitti.clone());
        // iş parçacığı açmak yüklü bilgisayarda onlarca ms sürebiliyor: arayüzde değil, işçide açılır
        is(move || if std::thread::Builder::new().name("medya".into()).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let m = mf();
            let haber = || posta.gonder(|_, _| {});
            if m.as_ref().is_none_or(|m| oynat(&y, en_cok, m, g, a, &d, &haber).is_err()) { kilit(&d).hata = true; haber() }
            if let Some(m) = m { let _ = (m.kapat)(); }
            bitti.store(true, Relaxed);
            CoUninitialize();
        }).is_err() { kilit(&d2).hata = true; bitti2.store(true, Relaxed); posta.gonder(|_, _| {}) });
        o
    }
    pub fn oynat(&self, v: bool) { let _ = self.k.send(Komut::Oynat(v)); }
    pub fn git(&self, sn: f64) { kilit(&self.durum).konum = sn; let _ = self.k.send(Komut::Git(sn)); }
}

unsafe fn oynat(yol: &str, en_cok: u32, m: &Mf, g: mpsc::Sender<Komut>, a: mpsc::Receiver<Komut>, d: &Mutex<Medya>, haber: &dyn Fn()) -> Result<()> {
    unsafe {
        let mut oz = None;
        (m.oznitelik)(&mut oz, 2).ok()?;
        let oz = oz.ok_or(E_FAIL)?;
        let h: IMFMediaEngineNotify = Haberci(Mutex::new(g)).into();
        oz.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &h)?;
        oz.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
        let e = f.CreateInstance(0, &oz)?;
        struct Kapat(IMFMediaEngine);
        impl Drop for Kapat { fn drop(&mut self) { unsafe { let _ = self.0.Shutdown(); } } }
        let _kapat = Kapat(e.clone());
        e.SetAutoPlay(false)?;
        if sinamada() { e.SetMuted(true)? }
        e.SetSource(&BSTR::from(yol))?;
        let w = wic()?;
        let mut tuval: Option<(IWICBitmap, u32, u32)> = None;
        let kare = |t: &Option<(IWICBitmap, u32, u32)>| -> Option<Resim> {
            let (b, en, boy) = t.as_ref()?;
            e.OnVideoStreamTick().ok()?;
            e.TransferVideoFrame(b, None, &RECT { left: 0, top: 0, right: *en as i32, bottom: *boy as i32 }, None).ok()?;
            let mut v = vec![0u8; (en * boy * 4) as usize];
            b.CopyPixels(std::ptr::null(), en * 4, &mut v).ok()?;
            for p in v.chunks_exact_mut(4) { p[3] = 255 }
            Some(Resim::yeni(*en, *boy, v))
        };
        let mut oynuyor = false;
        loop {
            let k = if oynuyor { match a.recv_timeout(Duration::from_millis(if tuval.is_some() { 33 } else { 250 })) { Ok(k) => Some(k), Err(mpsc::RecvTimeoutError::Timeout) => None, Err(_) => return Ok(()) } } else { match a.recv() { Ok(k) => Some(k), Err(_) => return Ok(()) } };
            match k {
                Some(Komut::Kapat) => return Ok(()),
                Some(Komut::Oynat(v)) => { if v { e.Play()? } else { e.Pause()? } oynuyor = v; }
                Some(Komut::Git(s)) => { let _ = e.SetCurrentTime(s); }
                Some(Komut::Olay(o)) => match MF_MEDIA_ENGINE_EVENT(o as i32) {
                    MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                        let (mut en, mut boy) = (0, 0);
                        if e.HasVideo().as_bool() && e.GetNativeVideoSize(Some(&mut en), Some(&mut boy)).is_ok() && en > 0 && boy > 0 {
                            let o = (en_cok as f32 / en.max(boy) as f32).min(1.0);
                            let (en, boy) = (((en as f32 * o) as u32).max(1), ((boy as f32 * o) as u32).max(1));
                            tuval = Some((w.CreateBitmap(en, boy, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand)?, en, boy));
                        }
                        let s = e.GetDuration();
                        let mut d = kilit(d);
                        (d.hazir, d.sure) = (true, if s.is_finite() { s } else { 0.0 });
                    }
                    MF_MEDIA_ENGINE_EVENT_ENDED => { oynuyor = false; e.Pause()?; let _ = e.SetCurrentTime(0.0); }
                    MF_MEDIA_ENGINE_EVENT_ERROR => return Err(E_FAIL.into()),
                    MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY | MF_MEDIA_ENGINE_EVENT_SEEKED | MF_MEDIA_ENGINE_EVENT_PAUSE | MF_MEDIA_ENGINE_EVENT_PLAYING => {}
                    _ => continue,
                },
                None => {}
            }
            let r = kare(&tuval);
            { let mut d = kilit(d); if r.is_some() { d.kare = r } d.konum = e.GetCurrentTime(); d.oynuyor = oynuyor; }
            haber();
        }
    }
}
/// "3:07", "1:02:45"
pub fn sure(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

#[cfg(test)]
pub mod sinama {
    use super::*;
    /// `sn` saniyelik sessiz WAV.
    pub fn wav(sn: u32) -> Vec<u8> {
        let n = sn * 8000;
        let mut v = b"RIFF".to_vec();
        v.extend((36 + n).to_le_bytes()); v.extend(b"WAVEfmt "); v.extend(16u32.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(8000u32.to_le_bytes()); v.extend(8000u32.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(8u16.to_le_bytes()); v.extend(b"data"); v.extend(n.to_le_bytes());
        v.resize(v.len() + n as usize, 128);
        v
    }
    #[test] fn sureler() { assert_eq!([0.0, 187.9, 3765.0].map(sure), ["0:00", "3:07", "1:02:45"]); }
}
