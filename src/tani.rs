//! `--tani`: programın bu bilgisayarda ne kadar akıcı olduğunu ölçer, tani.txt yazar. Ekranda bir şey açmaz (pencere ekranın dışındadır),
//! hiçbir ayara dokunmaz; raporda kişisel bilgi yoktur (dosya, ağ ya da pencere adı yazılmaz).
use crate::cekirdek::*;
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::{LPARAM, WPARAM}, Graphics::Gdi::*, System::{Registry::*, SystemInformation::*}, UI::WindowsAndMessaging::*};

#[derive(Default)]
struct Olcu { kare: u32, tik: Option<Instant>, cok: bool, satir: usize, oyna: bool, /** düğmenin son çizimdeki hâli */ uzerinde: bool, basili: bool }
impl Gorunum for Olcu {
    fn ciz(&mut self, c: &mut Ciz) {
        self.kare += 1;
        if self.oyna { c.surdur() }
        c.fareyi_izle();
        c.dolgu(c.alan, 20.0, t().panel);
        c.isik(c.alan, 20.0, n(200.0, 0.0), 300.0, 120.0, &[(0.0, Renk::BEYAZ.alfa(0.2)), (1.0, Renk::BEYAZ.alfa(0.0))]);
        for i in 0..24 { c.yazi(kutu(20.0 + (i % 2) as f32 * 300.0, 16.0 + (i / 2) as f32 * 26.0, 280.0, 24.0), &format!("Örnek satır {}", i + self.satir), yz(13.0)); }
        let e = c.bolge(kimlik("dugme"), kutu(0.0, 0.0, 100.0, 40.0));
        (self.uzerinde, self.basili) = (e.uzerinde, e.basili);
        if e.tik { self.tik = Some(Instant::now()) }
        if std::mem::take(&mut self.cok) { c.icinde(kutu(0.0, 0.0, 10.0, 10.0), |_| panic!("sınama: bilerek")) }
    }
}
fn kayit(anahtar: windows::core::PCWSTR, ad: windows::core::PCWSTR) -> String {
    let mut b = [0u16; 128];
    let mut n = 256u32;
    unsafe { let _ = RegGetValueW(HKEY_LOCAL_MACHINE, anahtar, ad, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)); }
    String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1).min(128)]).trim().to_string()
}
fn ms(d: Duration) -> f64 { d.as_secs_f64() * 1e3 }
/// Gerçek tıklama gibi: bırakma, basma işlendikten sonra gelir (art arda atılan iki ileti, basmayı iptal eden hatayı gizlemişti).
fn tikla(p: &Pencere) {
    for (m, w) in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] { unsafe { let _ = PostMessageW(Some(p.hwnd()), m, WPARAM(w), LPARAM(20 | 20 << 16)); } if w == 1 { let b = Instant::now(); unsafe { let mut m = MSG::default(); while b.elapsed() < Duration::from_millis(25) { if PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } else { std::thread::sleep(Duration::from_millis(1)) } } } } }
}

/// Ölçümler: (ad, değer, tamam mı).
fn olc() -> Vec<(String, String, bool)> {
    let mut r = Vec::new();
    let mut yaz = |ad: &str, d: String, tamam: bool| r.push((ad.to_string(), d, tamam));
    let ilk = Instant::now();
    let mut a = Ayar::yeni(Tur::Katman, "tanı", 640.0, 340.0);
    a.yer = Some((-30_000, -30_000));
    let Ok(p) = Pencere::ac(a, Olcu::default()) else { yaz("Pencere", "açılamadı".into(), false); return r };
    p.goster();
    p.bekle(5000); // pencere ilk karesi ekrana verilince görünür
    let kare = |p: &Pencere| p.ile::<Olcu, _>(|v, _| v.kare).unwrap_or(0);
    let d = ms(ilk.elapsed());
    yaz("İlk kare", format!("{d:.0} ms"), kare(&p) > 0 && d < 1000.0);
    dongu::pompala(120);

    // gizli duran saydam pencere (gölge, saat) ileti fırtınası yaratmamalı: zamanlayıcılar durur, program donmuş görünür
    let g = Pencere::ac(Ayar { gecirgen: true, yer: Some((-30_000, -20_000)), ..Ayar::yeni(Tur::Katman, "tanı", 100.0, 100.0) }, Olcu::default());
    let (b, mut n) = (Instant::now(), 0);
    unsafe { let mut m = MSG::default(); while b.elapsed() < Duration::from_millis(150) { if PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { n += 1; DispatchMessageW(&m); } else { std::thread::sleep(Duration::from_millis(1)) } } }
    yaz("Gizli pencerede ileti", format!("{n}"), g.is_ok() && n < 500);
    if let Ok(g) = g { g.kapat() }

    // çizim süresi: arayüzde geçen (görünümün çalışması, komutların kaydı) ve çizicide geçenle birlikte toplam
    let (k, b, mut u) = (120, Instant::now(), Duration::ZERO);
    for i in 0..k { p.ile::<Olcu, _>(|v, _| v.satir = i); let b = Instant::now(); p.ciz_kare(); u += b.elapsed(); p.bekle(5000); }
    let (d, u) = (ms(b.elapsed()) / k as f64, ms(u) / k as f64);
    yaz("Bir karenin çizimi", format!("{d:.2} ms (arayüzde {u:.2} ms)"), d < 12.0 && u < 4.0);
    dongu::pompala(60);

    // fare fırtınası: 1000 hareket, ekran yenilemesinden sık çizilmemeli
    let (k0, b) = (kare(&p), Instant::now());
    for i in 0..1000i32 { unsafe { let _ = PostMessageW(Some(p.hwnd()), WM_MOUSEMOVE, WPARAM(0), LPARAM(((i % 300 + 100) | (i % 200 + 60) << 16) as isize)); } if i % 10 == 9 { dongu::pompala(1) } }
    let (sure, n) = (ms(b.elapsed()), kare(&p) - k0);
    yaz("Fare fırtınası", format!("1000 harekette {n} kare, {sure:.0} ms"), (n as f64) < sure / 7.0 + 8.0);
    dongu::pompala(60);

    // bar ile panel gibi birlikte oynayan üç pencere: hiçbiri öbürünü bekletmemeli
    let l: Vec<Pencere> = (0..3).filter_map(|i| { let mut a = Ayar::yeni(Tur::Katman, "tanı", 500.0, 300.0); a.yer = Some((-30_000, -25_000 + i * 1000)); Pencere::ac(a, Olcu { oyna: true, ..Default::default() }).ok() }).collect();
    for p in &l { p.goster() }
    dongu::pompala(100);
    let (b0, k0): (u32, Vec<u32>) = (pencere::bekletilen(), l.iter().map(&kare).collect());
    dongu::pompala(700);
    let n: Vec<u32> = l.iter().zip(&k0).map(|(p, k)| kare(p) - k).collect();
    let (az, cok, bek) = (n.iter().min().copied().unwrap_or(0), n.iter().max().copied().unwrap_or(0), pencere::bekletilen() - b0);
    yaz("Birlikte oynayan üç pencere", format!("{:.0} kare/sn, {bek} bekletme", az as f64 / 0.7), az * 10 >= cok * 8 && bek * 20 <= cok * 3);
    // canlandırma sürerken tıklama: kare iletileri girdinin önüne geçmemeli
    let b = Instant::now();
    if let Some(p) = l.first() { tikla(p) }
    dongu::bekle(2000, || l.first().and_then(|p| p.ile::<Olcu, _>(|v, _| v.tik.is_some())).unwrap_or(false));
    let d = l.first().and_then(|p| p.ile::<Olcu, _>(|v, _| v.tik)).flatten().map(|t| ms(t - b));
    yaz("Canlandırma sırasında tıklama", d.map_or("yanıt yok".into(), |d| format!("{d:.0} ms")), d.is_some_and(|d| d < 150.0));
    for p in l { p.kapat() }
    dongu::pompala(60);

    // yük altında tıklama: arka plandan 3000 sonuç yağarken tıklama ne kadar beklenir
    for _ in 0..3000 { ui(|| std::thread::sleep(Duration::from_micros(300))) }
    dongu::pompala(0);
    let b = Instant::now();
    tikla(&p);
    dongu::bekle(4000, || p.ile::<Olcu, _>(|v, _| v.tik.is_some()).unwrap_or(false));
    let d = p.ile::<Olcu, _>(|v, _| v.tik).flatten().map(|t| ms(t - b));
    yaz("Yük altında tıklama", d.map_or("yanıt yok".into(), |d| format!("{d:.0} ms")), d.is_some_and(|d| d < 100.0));
    dongu::bekle(4000, || dongu::bos());

    // çöken görünüm çizim aygıtını düşürmemeli, program sürmeli
    let nesil = aygit::nesil();
    p.ile::<Olcu, _>(|v, _| v.cok = true);
    p.ciz_kare();
    p.bekle(5000);
    let k0 = kare(&p);
    p.ciz_kare();
    p.bekle(5000);
    yaz("Çöken çizimden sonra", if kare(&p) > k0 { "sürüyor" } else { "durdu" }.into(), kare(&p) > k0 && aygit::nesil() == nesil);

    // çizim aygıtı kaybı: kendini yeniden kurmalı
    let b = Instant::now();
    pencere::aygit_kaybi_dene();
    let tamam = dongu::bekle(5000, || aygit::nesil() > nesil && kare(&p) > k0 + 1);
    yaz("Çizim aygıtı kaybı", if tamam { format!("{:.0} ms'de toparlandı", ms(b.elapsed())) } else { "toparlanamadı".into() }, tamam);

    // bırakma iletisi başka pencereye gitti: düğmesiz fare hareketi gelince öğe basılı kalmamalı
    let gonder = |p: &Pencere, m: u32, w: usize, l: isize| { unsafe { SendMessageW(p.hwnd(), m, Some(WPARAM(w)), Some(LPARAM(l))); } dongu::pompala(40); p.ciz_kare(); p.bekle(5000); };
    let hal = |p: &Pencere| p.ile::<Olcu, _>(|v, _| (v.uzerinde, v.basili)).unwrap_or_default();
    gonder(&p, WM_LBUTTONDOWN, 1, 20 | 20 << 16);
    let basildi = hal(&p);
    gonder(&p, WM_MOUSEMOVE, 0, 22 | 22 << 16);
    yaz("Kayıp fare bırakma", if hal(&p).1 { "basılı kaldı" } else { "bırakıldı" }.into(), basildi.1 && !hal(&p).1); // üzerinde olma, gerçek imleç başka yerde diye hemen kalkar
    // basılıyken gizlenen pencere yeniden açılınca düğme basılı ya da üzerinde görünmemeli
    gonder(&p, WM_LBUTTONDOWN, 1, 20 | 20 << 16);
    p.gizle();
    dongu::pompala(20);
    p.goster();
    p.bekle(5000);
    p.ciz_kare();
    yaz("Gizlenip açılınca fare durumu", format!("{:?}", hal(&p)), hal(&p) == (false, false));
    // "bütün pencereleri kapat" iletisi barı yok etmemeli
    gonder(&p, WM_CLOSE, 0, 0);
    yaz("Dışarıdan kapatma iletisi", if p.acik() { "duruyor" } else { "kapandı" }.into(), p.acik());
    // penceremizi başkası yok ederse listede ölü pencere kalmamalı
    let g = Pencere::ac(Ayar { yer: Some((-30_000, -20_000)), ..Ayar::yeni(Tur::Katman, "tanı", 100.0, 100.0) }, Olcu::default());
    if let Ok(g) = &g { g.goster(); g.bekle(5000); unsafe { let _ = DestroyWindow(g.hwnd()); } dongu::pompala(20); }
    yaz("Yok edilen pencere", if g.as_ref().is_ok_and(|g| !g.acik()) { "bırakıldı" } else { "listede kaldı" }.into(), g.is_ok_and(|g| !g.acik()));

    // boşta: hiç kare çizilmemeli (önce aygıt yenilemesinin son çizimi bitsin)
    dongu::pompala(700);
    let k0 = kare(&p);
    dongu::pompala(1500);
    yaz("Boşta çizilen kare", format!("{}", kare(&p) - k0), kare(&p) == k0);
    p.kapat();
    dongu::pompala(20);
    r
}

pub fn calistir() -> ! {
    dongu::baslat();
    let mut m = String::from("Win Bar Desktop tanı raporu\r\n===========================\r\n");
    let (islemci, mut si, mut b) = (kayit(windows::core::w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), windows::core::w!("ProcessorNameString")), SYSTEM_INFO::default(), MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() });
    unsafe { GetNativeSystemInfo(&mut si); let _ = GlobalMemoryStatusEx(&mut b); }
    let (e, _) = pencere::ekran(Default::default());
    let hz = unsafe { let d = GetDC(None); let h = GetDeviceCaps(Some(d), VREFRESH); ReleaseDC(None, d); h };
    let olcek = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } * 100 / 96;
    m += &format!("Sürüm {} · Windows yapısı {} · {} · {} çekirdek · {:.0} GB bellek (%{} dolu)\r\nEkran {}×{}, %{olcek}, {hz} Hz{}\r\n\r\n", env!("CARGO_PKG_VERSION"), surum(), islemci, si.dwNumberOfProcessors, b.ullTotalPhys as f64 / (1u64 << 30) as f64, b.dwMemoryLoad, e.2, e.3, if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 { ", uzak oturum" } else { "" });
    let l = olc();
    for (ad, d, tamam) in &l { m += &format!("{}  {ad:<28} {d}\r\n", if *tamam { "TAMAM" } else { "SORUN" }) }
    m += &match ayar::yerel_oku("takilma.txt") { Some(t) => format!("\r\nKayıtlı takılmalar (son 20):\r\n{}\r\n", t.lines().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\r\n")), None => "\r\nKayıtlı takılma yok.\r\n".into() };
    if !ayar::yaz("tani.txt", &m) { m += &ayar::kayit_hatasi().unwrap_or_default() }
    println!("{m}");
    dongu::bitir(l.iter().any(|x| !x.2) as u32)
}

#[cfg(test)]
mod sinama {
    use super::*;
    /// Program simgesi: gün batımında ufuk çizgisi. `cargo test simge_uret -- --ignored` → target/simge/*.png (simge.ico bunlardan).
    struct Simge_;
    impl Gorunum for Simge_ {
        fn ciz(&mut self, c: &mut Ciz) {
            let b = c.alan.w;
            let pay = if b >= 48.0 { b * 0.045 } else { 0.0 }; // küçükte kenar boşluğu yok
            let k = c.alan.ic(pay);
            let r = k.w * 0.235;
            let ufuk = c.px(k.y + k.h * 0.635);
            c.katman(k, r, 1.0, |c| {
                c.gecis_dikey(kutu(k.x, k.y, k.w, ufuk - k.y), 0.0, &[(0.0, Renk::h(0x232B66)), (0.52, Renk::h(0x7C4B86)), (1.0, Renk::h(0xFF9A5C))]);
                let (m, gr) = (n(k.mx(), ufuk), k.w * 0.235);
                c.isik(kutu(k.x, k.y, k.w, ufuk - k.y), 0.0, m, k.w * 0.56, k.w * 0.50, &[(0.0, Renk::h(0xFFE2B0).alfa(0.85)), (0.45, Renk::h(0xFFB070).alfa(0.30)), (1.0, Renk::h(0xFFB070).alfa(0.0))]);
                let g = Yol::kur(|p| { p.git(m.x - gr, m.y); p.yay(gr, gr, 0.0, false, true, m.x + gr, m.y); p.kapat() });
                c.yol_gecis(&g, n(m.x, m.y - gr), m, &[(0.0, Renk::h(0xFFF6DC)), (1.0, Renk::h(0xFFCF86))]);
                c.gecis_dikey(kutu(k.x, ufuk, k.w, k.alt_y() - ufuk), 0.0, &[(0.0, Renk::h(0x2C2147)), (1.0, Renk::h(0x15122B))]);
                c.isik(kutu(k.x, ufuk, k.w, k.alt_y() - ufuk), 0.0, m, k.w * 0.40, k.w * 0.26, &[(0.0, Renk::h(0xFFB070).alfa(0.42)), (1.0, Renk::h(0xFFB070).alfa(0.0))]);
                let kal = (k.w * 0.032).max(1.0);
                c.gecis_yatay(kutu(k.x, ufuk - kal / 2.0, k.w, kal), 0.0, &[(0.0, Renk::BEYAZ.alfa(0.35)), (0.28, Renk::h(0xFFE9C8)), (0.5, Renk::BEYAZ), (0.72, Renk::h(0xFFE9C8)), (1.0, Renk::BEYAZ.alfa(0.35))]);
            });
        }
    }
    #[test] #[ignore] fn simge_uret() {
        sinama_baslat();
        sinama_kur(1.0);
        for b in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256, 512] { let s = sahne::Sahne::yeni(Simge_, b as f32, b as f32); s.kaydet(std::path::Path::new(&format!("target/simge/{b}.png")), None); s.p.kapat(); s.durul(); }
    }
}
