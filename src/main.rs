#![windows_subsystem = "windows"]
mod cekirdek;
mod bar;
mod gok;
mod sistem;
use cekirdek::*;

struct Dene { sayi: u32, metin: String }
impl Gorunum for Dene {
    fn ciz(&mut self, c: &mut Ciz) {
        let mut a = c.alan.ic(24.0);
        c.golge(a, 24.0, 20.0, Renk::SIYAH.alfa(0.5));
        c.dolgu(a, 24.0, t().panel);
        c.isik_cerceve(a, 24.0, 1.5, n(a.x + 120.0, a.y), 260.0, 90.0, &[(0.0, Renk::h(0xFFD59B)), (1.0, Renk::BEYAZ.alfa(0.12))]);
        a = a.ic(20.0);
        c.yazi(a.ust(90.0), "17:54", yz(84.0).baslik().kalin(200));
        c.yazi(a.ust(26.0), "Çarşamba, 23 Aralık — ğüşıöç İ", yz(16.0).renk(t().soluk));
        a.ust(12.0);
        let k = a.ust(34.0);
        let e = c.bolge_ayrinti(kimlik("arttir"), k, Imlec::El, true, "Arttır", Rol::Dugme);
        let g = c.gec(kimlik("arttir-g"), e.uzerinde);
        c.dolgu(k, 10.0, t().kart.karis(t().secili, g));
        if e.tik { self.sayi += 1 }
        c.yazi(k, &format!("Tıklandı: {}", self.sayi), yz(14.0).orta());
        c.ipucu(&e, "Sayacı bir arttırır");
        a.ust(10.0);
        let k = a.ust(34.0);
        c.dolgu(k, 10.0, t().kart);
        c.metin_kutusu(kimlik("metin"), k.ic2(12.0, 0.0), &mut self.metin, "Bir şey yaz", yz(14.0));
        a.ust(10.0);
        c.kaydir(kimlik("liste"), a, 40.0 * 28.0, |c, o| for i in 0..40 { let y = a.y + i as f32 * 28.0 - o; if y > a.y - 28.0 && y < a.alt_y() { c.yazi(kutu(a.x, y, a.w, 28.0), &format!("Satır {i}"), yz(13.0)); } });
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.iter().any(|x| x == "--dene") {
        let t0 = dongu::surec_ms();
        if a.iter().any(|x| x == "--once") { let b = std::time::Instant::now(); aygit::aygit().unwrap(); println!("  baslat'tan ONCE aygit: {:.0} ms", b.elapsed().as_secs_f64() * 1e3); }
        dongu::baslat();
        if a.iter().any(|x| x == "--adim") {
            let mut b = std::time::Instant::now();
            let mut o = |ad: &str| { println!("  {ad}: {:.0} ms", b.elapsed().as_secs_f64() * 1e3); b = std::time::Instant::now(); };
            let f = aygit::fabrika(); o("fabrika");
            f.bicim(aygit::Aile::Govde, 14.0, 400, false).unwrap(); o("govde bicim");
            f.bicim(aygit::Aile::Baslik, 84.0, 200, false).unwrap(); o("baslik bicim");
            aygit::aygit().unwrap(); o("aygit");
            olc("Merhaba", yz(14.0)); o("govde olc");
            olc("17:54", yz(84.0).baslik().kalin(200)); o("baslik olc");
        }
        let t1 = dongu::surec_ms();
        let p = Pencere::ac(Ayar::yeni(Tur::Normal, "Deneme", 460.0, 560.0), Dene { sayi: 0, metin: String::new() }).unwrap();
        let t2 = dongu::surec_ms();
        p.goster();
        println!("surec->main {t0:.0} ms, dongu {t1:.0}, pencere {t2:.0}, ilk kare {:.0}", dongu::surec_ms());
        if a.iter().any(|x| x == "--cik") { dongu::bitir(0) }
        dongu::calistir();
        dongu::bitir(0)
    }
    // sınama: ekrana bir şey açmadan
    sinama_kur(1.5);
    dongu::baslat();
    let s = sahne::Sahne::yeni(Dene { sayi: 0, metin: String::new() }, 460.0, 560.0);
    s.tikla("Arttır"); s.tikla("Arttır");
    s.tikla("Bir şey yaz"); s.yaz("Çiğ köfte 12");
    s.tekerle(100.0, 450.0, -3.0);
    assert_eq!(s.p.ile::<Dene, _>(|v, _| (v.sayi, v.metin.clone())), Some((2, "Çiğ köfte 12".into())));
    s.kaydet(std::path::Path::new("target/dene.png"), Some((Renk::h(0x4A2A5E), Renk::h(0xD97A4A))));
    println!("tamam");
    dongu::bitir(0)
}
