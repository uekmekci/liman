//! İptal edilebilir soket ve Windows'un kendi TLS'i (Schannel). Sertifika Windows'un güvendiği bir kurumdan ve o sunucunun adına olmalı;
//! sorun yok sayılmaz, ne olduğu ve ne yapılacağı söylenir. Aynı kimlik tutamacı veri bağlantılarında da kullanılır: oturum sürdürülür,
//! "aynı TLS oturumu" isteyen sunucular (vsftpd, FileZilla) kabul eder.
use super::{ortak::hata_metni, *};
use std::{io::{Error, ErrorKind, Read, Result, Write}, net::{TcpStream, ToSocketAddrs}, os::windows::io::AsRawSocket, sync::Mutex, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Networking::WinSock::*, Security::{Authentication::Identity::*, Credentials::SecHandle}};

pub fn durdu() -> Error { Error::from_raw_os_error(ERROR_CANCELLED.0 as i32) }
/// Bekletmeyen soket: her bekleme süreli ve iptal edilebilir.
pub struct Soket { s: TcpStream, iptal: Iptal, pub sure: Duration }
impl Soket {
    pub fn baglan(sunucu: &str, kapi: u16, iptal: &Iptal) -> Result<Soket> {
        let mut son = Error::new(ErrorKind::NotFound, "sunucu bulunamadı; adresi ve internet bağlantısını denetle");
        let l: Vec<_> = (sunucu, kapi).to_socket_addrs().map(|a| a.collect()).unwrap_or_default();
        for a in l.iter().take(4) {
            // kısa dilimlerle: iptal beklemeyi keser
            match baglan_iptalli(a, iptal) { Ok(s) => return Ok(s), Err(e) => son = e }
            if iptal.edildi() { return Err(durdu()) }
        }
        Err(son)
    }
    pub fn uc(&self) -> Result<std::net::SocketAddr> { self.s.peer_addr() }
    fn bekle(&self, yaz: bool) -> Result<()> { poll(&self.s, yaz, &self.iptal, self.sure) }
    pub fn yazmayi_kapat(&self) { let _ = self.s.shutdown(std::net::Shutdown::Write); }
    pub fn iptal_degis(&mut self, i: &Iptal) { self.iptal = i.clone() }
}
fn poll(s: &TcpStream, yaz: bool, iptal: &Iptal, sure: Duration) -> Result<()> {
    let b = Instant::now();
    loop {
        if iptal.edildi() { return Err(durdu()) }
        let mut p = WSAPOLLFD { fd: SOCKET(s.as_raw_socket() as _), events: if yaz { POLLWRNORM } else { POLLRDNORM }, revents: Default::default() };
        match unsafe { WSAPoll(&mut p, 1, 100) } { 0 => {} 1.. => return Ok(()), _ => return Err(Error::last_os_error()) } // hazır ya da koptu: gerçek neden sıradaki çağrıda görünür. Hata: beklemeden dönüp işlemciyi yakmasın
        if b.elapsed() > sure { return Err(Error::new(ErrorKind::TimedOut, "sunucu yanıt vermiyor")) }
    }
}
fn baglan_iptalli(a: &std::net::SocketAddr, iptal: &Iptal) -> Result<Soket> {
    let (g, al) = std::sync::mpsc::channel();
    let a = *a;
    std::thread::Builder::new().name("bağlan".into()).stack_size(1 << 17).spawn(move || { let _ = g.send(TcpStream::connect_timeout(&a, Duration::from_secs(12))); })?;
    loop {
        match al.recv_timeout(Duration::from_millis(100)) {
            Ok(s) => { let s = s.map_err(|e| if e.kind() == ErrorKind::TimedOut { Error::new(ErrorKind::TimedOut, "sunucu yanıt vermiyor") } else if e.kind() == ErrorKind::ConnectionRefused { Error::new(e.kind(), "sunucu bu kapıda bağlantı kabul etmiyor") } else { e })?; s.set_nonblocking(true)?; let _ = s.set_nodelay(true); return Ok(Soket { s, iptal: iptal.clone(), sure: Duration::from_secs(20) }) }
            Err(_) if iptal.edildi() => return Err(durdu()),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return Err(ErrorKind::ConnectionAborted.into()),
        }
    }
}
// iptal her okumada / yazmada sorulur: durmadan veri yollayan sunucu "hazır" soketle iptali atlatamaz
impl Read for Soket { fn read(&mut self, v: &mut [u8]) -> Result<usize> { loop { if self.iptal.edildi() { return Err(durdu()) } match self.s.read(v) { Err(e) if e.kind() == ErrorKind::WouldBlock => self.bekle(false)?, r => return r } } } }
impl Write for Soket { fn write(&mut self, v: &[u8]) -> Result<usize> { loop { if self.iptal.edildi() { return Err(durdu()) } match self.s.write(v) { Err(e) if e.kind() == ErrorKind::WouldBlock => self.bekle(true)?, r => return r } } } fn flush(&mut self) -> Result<()> { Ok(()) } }

/// Şifresiz ya da TLS'li akış.
pub enum Akis { Duz(Soket), Tls(Box<Tls>) }
impl Akis {
    pub fn soket(&mut self) -> &mut Soket { match self { Akis::Duz(s) => s, Akis::Tls(t) => &mut t.s } }
    pub fn sifrele(self, sunucu: &str) -> Result<Akis> { match self { Akis::Duz(s) => Ok(Akis::Tls(Box::new(Tls::kur(s, sunucu)?))), t => Ok(t) } }
    /// Gönderme bitti: karşı taraf dosyanın sonunu görsün.
    /// Okunmamış bayt (TLS 1.3 biletleri) varken kapatılan soket RST yollar ve yoldaki veriyi yok eder: karşı taraf kapatana dek boşaltılır.
    pub fn bitir(mut self) { if let Akis::Tls(t) = &mut self { t.kapat() } let s = self.soket(); s.yazmayi_kapat(); s.sure = Duration::from_secs(10); let (b, mut t) = (Instant::now(), [0; 4096]); while b.elapsed() < Duration::from_secs(10) && matches!(s.read(&mut t), Ok(1..)) {} }
}
impl Read for Akis { fn read(&mut self, v: &mut [u8]) -> Result<usize> { match self { Akis::Duz(s) => s.read(v), Akis::Tls(t) => t.read(v) } } }
impl Write for Akis { fn write(&mut self, v: &[u8]) -> Result<usize> { match self { Akis::Duz(s) => s.write(v), Akis::Tls(t) => t.write(v) } } fn flush(&mut self) -> Result<()> { Ok(()) } }

struct Kimlik(SecHandle);
unsafe impl Send for Kimlik {}
unsafe impl Sync for Kimlik {}
impl Drop for Kimlik { fn drop(&mut self) { unsafe { let _ = FreeCredentialsHandle(&self.0); } } }
/// Yalnız sınamada: kendi imzalı sertifikalı deneme sunucusuna bağlanabilmek için.
#[cfg(test)] pub static DENETIMSIZ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn kimlik() -> Result<Arc<Kimlik>> {
    static K: Mutex<Option<(bool, Arc<Kimlik>)>> = Mutex::new(None);
    #[cfg(test)] let denetimsiz = DENETIMSIZ.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(test))] let denetimsiz = false;
    let mut k = kilit(&K);
    if let Some((d, k)) = k.as_ref() && *d == denetimsiz { return Ok(k.clone()) }
    let denetim = if denetimsiz { SCH_CRED_MANUAL_CRED_VALIDATION.0 | SCH_CRED_NO_SERVERNAME_CHECK.0 } else { SCH_CRED_AUTO_CRED_VALIDATION.0 };
    let c = SCH_CREDENTIALS { dwVersion: SCH_CREDENTIALS_VERSION, dwFlags: denetim | SCH_CRED_NO_DEFAULT_CREDS.0 | SCH_USE_STRONG_CRYPTO.0, ..Default::default() };
    let mut h = SecHandle::default();
    unsafe { AcquireCredentialsHandleW(None, UNISP_NAME_W, SECPKG_CRED_OUTBOUND, None, Some(&c as *const _ as _), None, None, &mut h, None) }.map_err(|e| Error::other(hata_metni(super::ortak::kod(&e))))?;
    let y = Arc::new(Kimlik(h));
    *k = Some((denetimsiz, y.clone()));
    Ok(y)
}
fn tls_hatasi(h: windows::core::HRESULT, sunucu: &str) -> Error {
    Error::new(ErrorKind::PermissionDenied, match h {
        SEC_E_UNTRUSTED_ROOT | CERT_E_UNTRUSTEDROOT | CERT_E_CHAINING | SEC_E_ISSUING_CA_UNTRUSTED | SEC_E_CERT_UNKNOWN => "Sunucunun güvenlik sertifikasını tanınan bir kurum vermemiş; karşıdaki sunucu başkası olabilir, bağlanılmadı. Sunucu seninse sertifikasını Windows'un güvenilen kökleri arasına ekle".to_string(),
        SEC_E_WRONG_PRINCIPAL | CERT_E_CN_NO_MATCH => format!("Güvenlik sertifikası “{sunucu}” adına değil; karşıdaki sunucu başkası olabilir, bağlanılmadı. Adresi denetle"),
        SEC_E_CERT_EXPIRED | CERT_E_EXPIRED => "Sunucunun güvenlik sertifikasının süresi dolmuş ya da bu bilgisayarın saati yanlış; bağlanılmadı".into(),
        CRYPT_E_REVOKED | CERT_E_REVOKED => "Sunucunun güvenlik sertifikası iptal edilmiş; bağlanılmadı".into(),
        SEC_E_ALGORITHM_MISMATCH | SEC_E_ILLEGAL_MESSAGE | SEC_E_UNSUPPORTED_FUNCTION | SEC_E_INVALID_TOKEN => "Sunucuyla ortak bir güvenli bağlantı yöntemi yok (sunucu çok eski olabilir)".into(),
        h => format!("Güvenli bağlantı kurulamadı: {}", hata_metni(super::ortak::hr(h))),
    })
}
fn tampon(tur: u32, v: &mut [u8]) -> SecBuffer { SecBuffer { cbBuffer: v.len() as u32, BufferType: tur, pvBuffer: if v.is_empty() { std::ptr::null_mut() } else { v.as_mut_ptr() as _ } } }
fn dizi(b: &mut [SecBuffer]) -> SecBufferDesc { SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: b.len() as u32, pBuffers: b.as_mut_ptr() } }

pub struct Tls { s: Soket, k: Arc<Kimlik>, c: Option<SecHandle>, ad: windows::core::HSTRING, sunucu: String, /** gelen şifreli */ ham: Vec<u8>, /** çözülmüş, okunmayı bekleyen */ acik: Vec<u8>, yer: usize, boy: SecPkgContext_StreamSizes, bitti: bool }
impl Drop for Tls { fn drop(&mut self) { if let Some(c) = &self.c { unsafe { let _ = DeleteSecurityContext(c); } } } }
impl Tls {
    fn kur(s: Soket, sunucu: &str) -> Result<Tls> { let mut t = Tls { s, k: kimlik()?, c: None, ad: sunucu.into(), sunucu: sunucu.into(), ham: vec![], acik: vec![], yer: 0, boy: Default::default(), bitti: false }; t.el_sikis()?; Ok(t) }
    fn daha(&mut self) -> Result<usize> { let n = self.ham.len(); self.ham.resize(n + 32768, 0); let r = self.s.read(&mut self.ham[n..]); self.ham.truncate(n + *r.as_ref().unwrap_or(&0)); r }
    /// El sıkışma; bağlantı sürerken gelen el sıkışma iletileri (TLS 1.3 biletleri, anahtar yenileme) de buradan geçer.
    fn el_sikis(&mut self) -> Result<()> {
        let mut kimliksiz = false;
        loop {
            let mut gir = [tampon(SECBUFFER_TOKEN, &mut self.ham), SecBuffer { BufferType: SECBUFFER_EMPTY, ..Default::default() }];
            let mut cik = [SecBuffer { BufferType: SECBUFFER_TOKEN, ..Default::default() }, SecBuffer { BufferType: SECBUFFER_ALERT, ..Default::default() }];
            let (g, mut d, mut oz, mut yeni) = (dizi(&mut gir), dizi(&mut cik), 0u32, self.c.unwrap_or_default());
            let istek = ISC_REQ_SEQUENCE_DETECT | ISC_REQ_REPLAY_DETECT | ISC_REQ_CONFIDENTIALITY | ISC_REQ_EXTENDED_ERROR | ISC_REQ_ALLOCATE_MEMORY | ISC_REQ_STREAM;
            let r = unsafe { InitializeSecurityContextW(Some(&self.k.0), self.c.as_ref().map(|c| c as *const _), Some(self.ad.as_ptr()), istek, 0, 0, self.c.is_some().then_some(&g as *const _), 0, Some(&mut yeni), Some(&mut d), &mut oz, None) };
            if r != SEC_E_INCOMPLETE_MESSAGE && (r.is_ok() || self.c.is_some()) { self.c = Some(yeni) }
            for b in &cik { if !b.pvBuffer.is_null() { let g = if b.cbBuffer > 0 { self.s.write_all(unsafe { std::slice::from_raw_parts(b.pvBuffer as *const u8, b.cbBuffer as usize) }) } else { Ok(()) }; unsafe { let _ = FreeContextBuffer(b.pvBuffer); } if r.is_ok() { g? } } }
            match r {
                SEC_E_INCOMPLETE_MESSAGE => { if self.daha()? == 0 { return Err(ErrorKind::ConnectionReset.into()) } continue }
                SEC_I_INCOMPLETE_CREDENTIALS if !kimliksiz => { kimliksiz = true; continue } // sunucu istemci sertifikası soruyor: yok, onsuz sürdür
                r if r.is_err() => return Err(tls_hatasi(r, &self.sunucu)),
                _ => {}
            }
            let ek = if gir[1].BufferType == SECBUFFER_EXTRA { gir[1].cbBuffer as usize } else { 0 };
            self.ham.drain(..self.ham.len() - ek);
            if r == S_OK {
                if self.boy.cbMaximumMessage == 0 { unsafe { QueryContextAttributesW(self.c.as_ref().unwrap(), SECPKG_ATTR_STREAM_SIZES, &mut self.boy as *mut _ as _) }.map_err(|e| tls_hatasi(e.code(), &self.sunucu))? }
                return Ok(());
            }
            if self.ham.is_empty() && self.daha()? == 0 { return Err(ErrorKind::ConnectionReset.into()) }
        }
    }
    /// "Bitti" bildirimi: yarım kesilmiş aktarmayla karışmasın.
    fn kapat(&mut self) {
        let Some(c) = self.c else { return };
        let mut v = SCHANNEL_SHUTDOWN.to_le_bytes();
        let mut b = [tampon(SECBUFFER_TOKEN, &mut v)];
        let mut cik = [SecBuffer { BufferType: SECBUFFER_TOKEN, ..Default::default() }];
        let (mut d, mut oz, mut c2) = (dizi(&mut cik), 0u32, c);
        unsafe {
            if ApplyControlToken(&c, &dizi(&mut b)).is_err() { return }
            let r = InitializeSecurityContextW(Some(&self.k.0), Some(&c), Some(self.ad.as_ptr()), ISC_REQ_ALLOCATE_MEMORY | ISC_REQ_STREAM | ISC_REQ_CONFIDENTIALITY, 0, 0, None, 0, Some(&mut c2), Some(&mut d), &mut oz, None);
            let b = cik[0];
            if !b.pvBuffer.is_null() { if r.is_ok() { let _ = self.s.write_all(std::slice::from_raw_parts(b.pvBuffer as *const u8, b.cbBuffer as usize)); } let _ = FreeContextBuffer(b.pvBuffer); }
        }
    }
}
impl Read for Tls {
    fn read(&mut self, v: &mut [u8]) -> Result<usize> {
        loop {
            if self.yer < self.acik.len() { let n = v.len().min(self.acik.len() - self.yer); v[..n].copy_from_slice(&self.acik[self.yer..self.yer + n]); self.yer += n; return Ok(n) }
            if self.bitti { return Ok(0) }
            if !self.ham.is_empty() {
                let bos = SecBuffer { BufferType: SECBUFFER_EMPTY, ..Default::default() };
                let mut b = [tampon(SECBUFFER_DATA, &mut self.ham), bos, bos, bos];
                let r = unsafe { DecryptMessage(self.c.as_ref().unwrap(), &dizi(&mut b), 0, None) };
                if r != SEC_E_INCOMPLETE_MESSAGE {
                    self.acik.clear(); self.yer = 0;
                    if r.is_err() { return Err(tls_hatasi(r, &self.sunucu)) }
                    if let Some(d) = b[1..].iter().find(|b| b.BufferType == SECBUFFER_DATA && b.cbBuffer > 0) { self.acik.extend_from_slice(unsafe { std::slice::from_raw_parts(d.pvBuffer as *const u8, d.cbBuffer as usize) }) }
                    let ek = b[1..].iter().find(|b| b.BufferType == SECBUFFER_EXTRA).map_or(0, |b| b.cbBuffer as usize);
                    self.ham.drain(..self.ham.len() - ek);
                    if r == SEC_I_CONTEXT_EXPIRED { self.bitti = true } else if r == SEC_I_RENEGOTIATE { self.el_sikis()? }
                    continue;
                }
            }
            // bazı sunucular "bitti" demeden kapatır; dosyanın tamlığını kontrol bağlantısındaki son yanıt söyler
            if self.daha()? == 0 { self.bitti = true }
        }
    }
}
impl Write for Tls {
    fn write(&mut self, v: &[u8]) -> Result<usize> {
        let (b, k, n) = (self.boy.cbHeader as usize, self.boy.cbTrailer as usize, v.len().min(self.boy.cbMaximumMessage as usize));
        if n == 0 { return Ok(0) }
        let mut t = vec![0u8; b + n + k];
        t[b..b + n].copy_from_slice(&v[..n]);
        let (bas, gerisi) = t.split_at_mut(b);
        let (orta, son) = gerisi.split_at_mut(n);
        let mut l = [tampon(SECBUFFER_STREAM_HEADER, bas), tampon(SECBUFFER_DATA, orta), tampon(SECBUFFER_STREAM_TRAILER, son), SecBuffer { BufferType: SECBUFFER_EMPTY, ..Default::default() }];
        let r = unsafe { EncryptMessage(self.c.as_ref().unwrap(), 0, &dizi(&mut l), 0) };
        if r.is_err() { return Err(tls_hatasi(r, &self.sunucu)) }
        let top = l[..3].iter().map(|b| b.cbBuffer as usize).sum::<usize>();
        self.s.write_all(&t[..top])?;
        Ok(n)
    }
    fn flush(&mut self) -> Result<()> { Ok(()) }
}
