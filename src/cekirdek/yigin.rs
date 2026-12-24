//! Takılan iş parçacığının o anki yığını: takilma.txt'ye "modül+göreli adres" olarak yazılır, işlev adına sembol dosyasıyla çevrilir
//! (arac/yigin_coz.py). Kullanıcının bilgisayarındaki donmanın nerede olduğunu söyleyen tek kanıt budur.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Win32::{Foundation::*, System::{Diagnostics::Debug::*, LibraryLoader::GetModuleFileNameW, Threading::*}};

/// Yığını alınabilecek iş parçacığı: kimliği ve yığınının sınırları. Sahibi kendi içinden bir kez `kaydol` der.
pub struct Iz([AtomicU64; 3]);
#[repr(align(16))]
struct Hizali(CONTEXT);
impl Iz {
    pub const fn yeni() -> Iz { Iz([AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)]) }
    pub fn kaydol(&self) {
        let (mut alt, mut ust) = (0, 0);
        unsafe { GetCurrentThreadStackLimits(&mut alt, &mut ust); }
        for (a, d) in self.0.iter().zip([unsafe { GetCurrentThreadId() } as u64, alt as u64, ust as u64]) { a.store(d, Relaxed) }
    }
    /// Kayıtlı iş parçacığının yığını, en içteki çağrı başta. Başka bir iş parçacığından çağrılır; alınamazsa boş.
    pub fn yigin(&self) -> String {
        let [tid, alt, ust] = [0, 1, 2].map(|i| self.0[i].load(Relaxed));
        if tid == 0 || tid as u32 == unsafe { GetCurrentThreadId() } { return String::new() }
        // O dururken bellek ayrılmaz, kilit alınmaz (öbek ya da yükleyici kilidini tutuyor olabilir: ikimiz de kalırız).
        // Yığını kopyalanır, kendisi yürümeye devam eder, çağrı zinciri kopyadan çözülür. Kopyanın sonundaki boşluk: çözücü son çerçevede ileriyi okuyabilir.
        let mut kopya = vec![0u64; (ust - alt) as usize / 4];
        let mut c = Hizali(CONTEXT { ContextFlags: CONTEXT_FULL_AMD64, ..Default::default() });
        let (bas, mut n) = (kopya.as_mut_ptr() as u64, 0);
        unsafe {
            let Ok(t) = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, false, tid as u32) else { return String::new() };
            if SuspendThread(t) != u32::MAX {
                if GetThreadContext(t, &mut c.0).is_ok() && (alt..ust).contains(&c.0.Rsp) {
                    n = (ust - (c.0.Rsp & !7)) as usize / 8;
                    std::ptr::copy_nonoverlapping((c.0.Rsp & !7) as *const u64, kopya.as_mut_ptr(), n);
                }
                ResumeThread(t);
            }
            let _ = CloseHandle(t);
        }
        if n == 0 { return String::new() }
        // yığının içini gösteren her değer (çerçeve işaretçileri) kopyayı göstersin
        let (ilk, kay) = (c.0.Rsp & !7, bas.wrapping_sub(c.0.Rsp & !7));
        let tasi = |d: &mut u64| if (ilk..ust).contains(d) { *d = d.wrapping_add(kay) };
        kopya[..n].iter_mut().for_each(tasi);
        let c = &mut c.0;
        for r in [&mut c.Rsp, &mut c.Rbp, &mut c.Rbx, &mut c.Rsi, &mut c.Rdi, &mut c.R12, &mut c.R13, &mut c.R14, &mut c.R15] { tasi(r) }
        let (son, mut l) = (bas + n as u64 * 8, Vec::new());
        while l.len() < 48 && c.Rip != 0 && (bas..son).contains(&c.Rsp) {
            l.push(c.Rip);
            let mut taban = 0;
            unsafe {
                let f = RtlLookupFunctionEntry(c.Rip, &mut taban, None);
                // yaprak işlev: dönüş adresi yığının tepesinde
                if f.is_null() { c.Rip = *(c.Rsp as *const u64); c.Rsp += 8 } else { let (mut veri, mut cerceve) = (std::ptr::null_mut(), 0); RtlVirtualUnwind(UNW_FLAG_NHANDLER, taban, c.Rip, f, c, &mut veri, &mut cerceve, None); }
            }
        }
        let mut adlar: Vec<(u64, String)> = Vec::new();
        l.iter().map(|a| {
            let mut taban = std::ptr::null_mut();
            unsafe { RtlPcToFileHeader(*a as _, &mut taban); }
            let t = taban as u64;
            if t == 0 { return format!("?+{a:x}") }
            if !adlar.iter().any(|x| x.0 == t) {
                let mut b = [0u16; 260];
                let k = unsafe { GetModuleFileNameW(Some(HMODULE(taban)), &mut b) } as usize;
                let yol = String::from_utf16_lossy(&b[..k]);
                adlar.push((t, std::path::Path::new(&yol).file_stem().map_or_else(|| "?".into(), |s| s.to_string_lossy().into_owned())));
            }
            format!("{}+{:x}", adlar.iter().find(|x| x.0 == t).map_or("?", |x| &x.1), a - t)
        }).collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod sinama {
    use super::*;
    #[inline(never)] fn derin(n: u32, hazir: &std::sync::mpsc::Sender<()>, dur: &std::sync::mpsc::Receiver<()>) -> u32 { if n == 0 { let _ = hazir.send(()); let _ = dur.recv(); 0 } else { std::hint::black_box(derin(n - 1, hazir, dur) + 1) } }
    /// Bekleyen bir iş parçacığının zinciri: en içte çekirdek beklemesi, ortada bizim iç içe çağrılarımız.
    #[test] fn bekleyenin_yigini() {
        static IZ: Iz = Iz::yeni();
        let ((hg, ha), (dg, da)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
        let t = std::thread::spawn(move || { IZ.kaydol(); derin(6, &hg, &da) });
        ha.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let y = IZ.yigin();
        dg.send(()).unwrap();
        assert_eq!(t.join().unwrap(), 6);
        let (l, biz) = (y.split(' ').collect::<Vec<_>>(), std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().into_owned());
        println!("yığın: {y}");
        assert!(l.len() >= 10 && l[0].starts_with("ntdll+"), "{y}");
        assert!(l.iter().filter(|x| x.starts_with(&format!("{biz}+"))).count() >= 7, "{y}");
    }
}
