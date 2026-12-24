//! Kendi başlık çubuğumuz: taşıma alanı ve pencere düğmeleri. Bağımsızdır; ortasını çağıran doldurur.
use super::{bilesen::halka, birazdan, ciz::*, girdi::*, pencere::{Olay, Pencere, kuyruga}, simge::{self, Simge}, tema::t, tur::*};

impl Ciz<'_> {
    /// Çubuğu kurar, düğmelerin solunda kalan alanı verir (boş yerinden pencere taşınır). `k`: pencerenin üst şeridi. `buyur`: ekranı kapla düğmesi.
    /// Kapat düğmesi `Olay::Kapat` gönderir: görünüm Alt+F4 ile aynı yerde karşılar.
    pub fn baslik_cubugu(&mut self, k: Kutu, buyur: bool) -> Kutu {
        self.tasima_alani(k);
        let mut a = k;
        a.sag(6.0);
        let p = self.p.clone();
        if self.pencere_dugmesi(a.sag(38.0), simge::KAPAT, "Kapat", true).tik { kuyruga(p.no(), Olay::Kapat) }
        if buyur {
            let (b, kapli) = (a.sag(38.0), p.kaplandi());
            self.buyut_dugmesi(b);
            let p = p.clone();
            if self.pencere_dugmesi(b, if kapli { simge::PENCERE_ONCEKI } else { simge::PENCERE_KAPLA }, if kapli { "Önceki boyut" } else { "Ekranı kapla" }, false).tik { birazdan(move || p.kapla_degis()) }
        }
        if self.pencere_dugmesi(a.sag(38.0), simge::PENCERE_KUCULT, "Simge durumuna küçült", false).tik { birazdan(move || p.kucult()) }
        a.sag(6.0);
        a
    }
    /// Basma alanı çubuğun tepesine kadar uzanır; görünen levha içeridedir.
    fn pencere_dugmesi(&mut self, k: Kutu, s: Simge, ad: &str, kapat: bool) -> Etki {
        let id = kimlik(("pencere", if kapat { "kapat" } else { ad }));
        // kapat pencerenin köşesine dayanır: kaplı pencerede imleci köşeye atıp tıklamak kapatır
        let e = self.bolge_ayrinti(id, if kapat { Kutu { w: k.w + 6.0, ..k } } else { k }, Imlec::Ok, true, ad, Rol::Dugme);
        let (t, g) = (t(), self.gec(kimlik((id, "g")), e.uzerinde));
        let l = k.ortala(32.0, 28.0);
        self.dolgu(l, 8.0, if kapat { t.uyari } else { t.uzeri }.alfa(g * if e.basili { 0.7 } else { 1.0 }));
        let sonuk = if self.gi.pencere_odakta || e.uzerinde { 0.86 } else { 0.45 };
        self.simge_kalin(l.ortala(14.0, 14.0), s, t.yazi.alfa(sonuk).karis(super::tema::Tema::VURGU_YAZI, if kapat { g } else { 0.0 }), 1.25);
        halka(self, &Etki { kutu: l, ..e }, 8.0);
        if ad != "Ekranı kapla" { self.ipucu(&e, ad) } // orada Windows kendi yerleşim önerilerini açar
        e
    }
    /// Pencere önde mi: başlık yazısı arkadayken solar.
    pub fn onde(&self) -> bool { self.gi.pencere_odakta }
}
/// Açılıştan önce: küçük ekranda (1366×768, %125) pencere çalışma alanına sığsın.
pub fn sigdir(p: &Pencere) {
    if super::sinamada() { return }
    let ((x, y, w, h), (cx, cy, cw, ch)) = ({ let (a, b) = (p.yer(), p.boyut_px()); (a.0, a.1, b.0, b.1) }, super::pencere::barsiz(p.calisma_px()));
    let (gw, gh) = (w.min(cw - 16), h.min(ch - 16));
    if (gw, gh) != (w, h) || y < cy || y + h > cy + ch { p.yerlestir(if gw < w { cx + (cw - gw) / 2 } else { x }, cy + (ch - gh) / 2, gw, gh) }
}

#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{pencere::Gorunum, sahne::Sahne, sinama_baslat};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    #[derive(Default)] struct S { kapat: u32 }
    impl Gorunum for S {
        fn ciz(&mut self, c: &mut Ciz) { c.dolgu(c.alan, 0.0, t().panel); let a = c.baslik_cubugu(kutu(0.0, 0.0, c.alan.w, 40.0), true); c.yazi(a.ic2(12.0, 0.0), "Başlık", yz(13.0)); }
        fn olay(&mut self, o: &Olay, _: &Pencere) -> bool { if matches!(o, Olay::Kapat) { self.kapat += 1; return true } false }
    }
    #[test] fn baslik() {
        sinama_baslat();
        let s = Sahne::yeni(S::default(), 360.0, 80.0);
        let kapat = |s: &Sahne| s.p.ile::<S, _>(|v, _| v.kapat).unwrap();
        assert!(s.durulma().is_some_and(|x| x < 1.0)); assert_eq!(s.sonraki(), None);
        let k = s.bul("Kapat").unwrap();
        s.fare(k.mx(), k.my()); assert!(s.durulma().is_some_and(|x| x < 1.0));
        s.kaydet(std::path::Path::new("target/sinama/cekirdek-baslik.png"), None);
        s.tikla("Kapat"); assert_eq!(kapat(&s), 1, "kapat düğmesi görünüme sorar");
        // köşeye dayanan imleç de düğmeyi bulur
        s.tikla_yer(359.5, 0.5); assert_eq!(kapat(&s), 2);
        s.p.girdi(|g| g.odakla(0)); s.t(VK_TAB); s.t(VK_SPACE); assert_eq!(kapat(&s), 3, "klavyeyle");
    }
}
