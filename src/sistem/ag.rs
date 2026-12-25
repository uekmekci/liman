//! HTTPS GET (WinHTTP, Windows'un vekil sunucu ayarıyla). Yönlendirme yalnız HTTPS'e izlenir; dışarıya adres dışında bir şey gitmez.
use std::time::{Duration, Instant};
use windows::{Win32::Networking::WinHttp::*, core::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgHata { /** ulaşılamadı ya da yarıda koptu */ Baglanti, /** sunucu başka bir şey dedi */ Sunucu }
struct Tutamac(*mut std::ffi::c_void);
impl Drop for Tutamac { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }

/// En çok `en_cok` bayt ve `sure`; aşan yanıt bağlantı hatasıdır. `ilerle`: şimdiye kadar inen bayt.
pub fn al_esz(sunucu: &str, yol: &str, en_cok: usize, sure: Duration, mut ilerle: impl FnMut(usize)) -> std::result::Result<Vec<u8>, AgHata> {
    let bas = Instant::now();
    let t = |h: *mut std::ffi::c_void| if h.is_null() { Err(AgHata::Baglanti) } else { Ok(Tutamac(h)) };
    let k = |_| AgHata::Baglanti;
    unsafe {
        let o = t(WinHttpOpen(w!("Mozilla/5.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(o.0, 5000, 5000, 5000, 8000).map_err(k)?;
        let b = t(WinHttpConnect(o.0, &HSTRING::from(sunucu), 443, 0))?;
        let r = t(WinHttpOpenRequest(b.0, w!("GET"), &HSTRING::from(yol), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(k)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(k)?;
        let (mut kod, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut kod as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(k)?;
        if !(200..300).contains(&kod) { return Err(AgHata::Sunucu) }
        let (mut v, mut p) = (Vec::new(), vec![0u8; 64 << 10]);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, p.as_mut_ptr() as _, p.len() as u32, &mut n).map_err(k)?;
            if n == 0 { return Ok(v) }
            v.extend_from_slice(&p[..n as usize]);
            if v.len() > en_cok || bas.elapsed() > sure { return Err(AgHata::Baglanti) }
            ilerle(v.len());
        }
    }
}
