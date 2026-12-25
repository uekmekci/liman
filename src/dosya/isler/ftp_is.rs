//! FTP üzerindeki işler: listeleme (oturum sorarak), indirme, yükleme, taşıma, silme. Kopan aktarma kaldığı yerden sürer.
//! Aynı sunucuda işler sırayla yürür; geri alınamazlar (B93), silme kalıcıdır.
use super::{ag, ftp::*, kopya::{self, rastgele, yerinden_al}, kutu, ortak::*, zip_is::tarih_ver, *};
use std::{collections::{HashMap, HashSet}, fs::File, io::{Read, Seek, SeekFrom, Write}, sync::{Mutex, atomic::Ordering::Relaxed, mpsc::{RecvTimeoutError, channel}}, time::Duration};

type R<T> = std::result::Result<T, Hata>;
/// Bir sunucudaki iş boyunca kullanılan bağlantı: kopunca bir kez yeniden kurulur, iş bitince havuza döner.
struct Oturum<'a> { kok: String, iptal: &'a Iptal, f: Option<Ftp> }
impl Drop for Oturum<'_> { fn drop(&mut self) { if let Some(f) = self.f.take() { birak(f) } } }
impl<'a> Oturum<'a> {
    fn yeni(kok: &str, iptal: &'a Iptal) -> Oturum<'a> { Oturum { kok: kok.into(), iptal, f: None } }
    fn bir<T>(&mut self, g: &mut dyn FnMut(&mut Ftp) -> R<T>) -> R<T> {
        let mut f = match self.f.take() { Some(f) => f, None => al(&self.kok, self.iptal)? };
        let r = g(&mut f);
        if !f.yarim && !matches!(r, Err(Hata::Kopuk(_) | Hata::Durdu)) { self.f = Some(f) }
        r
    }
    fn yap<T>(&mut self, mut g: impl FnMut(&mut Ftp) -> R<T>) -> R<T> { match self.bir(&mut g) { Err(Hata::Kopuk(_)) if !self.iptal.edildi() => self.bir(&mut g), r => r } }
}
/// Sunucuda taşır. Yanıtı yiten komut işlenmiş olabilir: yeniden denenince "yok" denen kaynak hedefte duruyorsa taşınmıştır.
fn uzak_tasi(o: &mut Oturum, e: &str, y: &str) -> R<()> {
    let r = o.bir(&mut |f| f.tasi(e, y));
    if !matches!(r, Err(Hata::Kopuk(_))) || o.iptal.edildi() { return r }
    let r = o.bir(&mut |f| f.tasi(e, y));
    if matches!(r, Err(Hata::Ileti(_))) && !uzak_var(o, e)? && uzak_var(o, y)? { return Ok(()) }
    r
}
fn uzak_var(o: &mut Oturum, yol: &str) -> R<bool> { let (u, ad) = yol.rsplit_once('/').unwrap_or(("", yol)); Ok(o.yap(|f| f.liste(u))?.iter().any(|s| s.ad == ad)) }
/// Siler. Yanıtı yiten silme işlenmiş olabilir: yeniden denenince reddedilen ama artık listede olmayan öğe silinmiştir.
fn uzak_yok_et(o: &mut Oturum, yol: &str, klasor: bool) -> R<()> {
    let r = o.yap(|f| if klasor { f.klasor_sil(yol) } else { f.dosya_sil(yol) });
    if matches!(r, Err(Hata::Ileti(_))) && matches!(uzak_var(o, yol), Ok(false)) { return Ok(()) }
    r
}
/// Sunucuda kısa süreliğine kullanılan ad. Noktayla başlamaz: bazı sunucular noktalı adları listede göstermez, dosya yok sanılırdı.
fn gecici_ad(ust: &str) -> String { format!("{ust}/wbd-ad-{}", rastgele()) }
fn yerel(k: u32) -> Hata { Hata::Ileti(hata_metni(k)) }
fn io(e: std::io::Error) -> Hata { yerel(iok(&e)) }

// ---------- listeleme ve oturum
static SORAN: Mutex<Option<GirisSor>> = Mutex::new(None);
pub fn soran(f: GirisSor) { *kilit(&SORAN) = Some(f) }
fn sor(kok: &str, once: Option<String>, iptal: &Iptal) -> Option<FtpGiris> {
    let f = kilit(&SORAN).clone()?;
    let (g, a) = channel();
    let s = kok[kok.find("://").map_or(0, |i| i + 3)..].to_string();
    ui(move || f(s, once, Box::new(move |y| { let _ = g.send(y); })));
    loop { match a.recv_timeout(Duration::from_millis(100)) { Ok(y) => return y, Err(RecvTimeoutError::Timeout) if !iptal.edildi() => {}, _ => return None } }
}
/// Klasörü okur; gerekirse kullanıcıya oturum bilgisi sorar.
pub fn listele(adres: &str, iptal: &Iptal) -> std::result::Result<Vec<Oge>, String> {
    let adres = duzelt(adres);
    let (kok, yol) = bol(&adres);
    let (mut o, mut kim, mut sorulan) = (Oturum::yeni(kok, iptal), kok.to_string(), false);
    loop {
        match o.yap(|f| f.liste(yol)) {
            Ok(l) => { ag::hatirla(&kim); return Ok(l.iter().map(|s| s.oge(&adres)).collect()) }
            Err(Hata::Giris(red)) => {
                if red && !sorulan && kayitliyi_dene(kok) { continue }
                let once = (red && (sorulan || kok.contains('@'))).then(|| "Sunucu bu kullanıcı adını ya da parolayı kabul etmedi".to_string());
                sorulan = true;
                match sor(&kim, once, iptal) { Some(g) => kim = oturum_ac(kok, &g), None => return Err(format!("Oturum açılmadı: {}", sunucu_adi(kok))) }
            }
            Err(e) => return Err(e.metin()),
        }
    }
}

// ---------- plan
/// Aktarılacak tek öğe. Yönüne göre `a` kaynak, `b` hedef.
struct Kalem { a: String, b: String, klasor: bool, boyut: u64, tarih: i64 }
const DERINLIK: usize = 64;
/// Sunucudaki ağacı açar. Bağlantı klasöre gidiyorsa bir kez izlenir; içindeki bağlantı izlenmez: döngüye girilmez.
fn uzak_plan(o: &mut Oturum, i: &Is, yol: &str, s: &Satir, hedef: &str, hatalar: &mut Vec<String>) -> R<Vec<Kalem>> {
    let mut plan = Vec::new();
    let mut y = vec![(yol.to_string(), s.clone(), hedef.to_string(), false, 0)];
    while let Some((yol, s, hedef, bagda, derin)) = y.pop() {
        if i.dur() { return Err(Hata::Durdu) }
        let klasor = s.klasor || (s.baglanti && !bagda && o.yap(|f| f.klasor_mu(&yol))?);
        plan.push(Kalem { a: yol.clone(), b: hedef.clone(), klasor, boyut: if klasor || s.baglanti { 0 } else { s.boyut.unwrap_or(0) }, tarih: s.tarih() });
        if !klasor { continue }
        i.yaz("Hazırlanıyor", -1.0, format!("{}  ·  {} öğe", s.ad, plan.len()));
        if derin >= DERINLIK { hatalar.push(format!("{}: klasörler çok derin", s.ad)); continue }
        match o.yap(|f| f.liste(&yol)) {
            Ok(l) => { let mut alinan = HashSet::new(); for x in l { let ad = bos_ad(&ad_temizle(&x.ad), x.klasor, |a| alinan.contains(&anahtar(a))); alinan.insert(anahtar(&ad)); y.push((format!("{yol}/{}", x.ad), x.clone(), birlestir(&hedef, &ad), bagda || s.baglanti, derin + 1)) } }
            Err(Hata::Ileti(e)) => hatalar.push(format!("{}: {e}", s.ad)),
            Err(e) => return Err(e),
        }
    }
    Ok(plan)
}
fn yerel_plan(i: &Is, yol: &str, hedef: &str, hatalar: &mut Vec<String>) -> R<Vec<Kalem>> {
    let mut plan = Vec::new();
    let mut y = vec![(bilgi(yol).map_err(yerel)?, hedef.to_string())];
    while let Some((k, hedef)) = y.pop() {
        if i.dur() { return Err(Hata::Durdu) }
        if k.oge.klasor && k.baglanti { hatalar.push(format!("{}: klasör bağlantısı; yüklenmedi", k.oge.ad)); continue }
        if k.oge.klasor && let Err(e) = listele_(&k.oge.yol, &mut |x| { let h = format!("{hedef}/{}", x.oge.ad); y.push((x, h)); true }) { hatalar.push(hata_satiri(&k.oge.yol, e)) }
        plan.push(Kalem { a: k.oge.yol, b: hedef, klasor: k.oge.klasor, boyut: k.oge.boyut, tarih: k.oge.tarih });
    }
    Ok(plan)
}
use super::ortak::listele as listele_;

// ---------- aktarma
/// Kopan bağlantıda artan beklemelerle birkaç kez daha; iptal beklemeyi keser.
fn yeniden(i: &Is, n: &mut u32) -> bool { *n += 1; if *n > 4 { return false } for _ in 0..(5 << *n) { if i.dur() { return false } std::thread::sleep(Duration::from_millis(100)) } true }
/// Dosya geçici adla iner, bitince yerine konur: yarım dosya görünmez, var olan dosya boşuna kaybolmaz. `ez` değilse o arada beliren dosyanın üzerine de konmaz.
fn indir_dosya(o: &mut Oturum, i: &Is, k: &Kalem, ez: bool, s: &Sayac) -> R<()> {
    let ad = son_ad(&k.b);
    let g = birlestir(ust_klasor(&k.b), &format!(".{}.wbd-parca", rastgele()));
    let mut d = File::options().write(true).create_new(true).open(uzun(&g)).map_err(io)?;
    let (mut n, mut kez) = (0u64, 0);
    let r = loop {
        let mut r = o.bir(&mut |f| f.indir(&k.a, n, &mut |v| { if i.dur() { return Err(Hata::Durdu) } d.write_all(v).map_err(io)?; n += v.len() as u64; s.bayt.fetch_add(v.len() as u64, Relaxed); s.yaz(i, ad); Ok(()) }));
        // yarım veriye de "tamam" diyen sunucu var: listedeki boya ulaşmadıysa sunucuya sorulur
        if r.is_ok() && n < k.boyut && o.yap(|f| f.boyut(&k.a)).ok().flatten().unwrap_or(k.boyut) > n { r = Err(Hata::Kopuk("dosyanın tamamı gelmedi".into())) }
        match r {
            Err(Hata::Kopuk(_)) if yeniden(i, &mut kez) => {}
            Err(Hata::Ileti(_)) if n > 0 && kez > 0 && kez < 4 => { kez = 4; s.bayt.fetch_sub(n, Relaxed); n = 0; if let Err(e) = d.set_len(0).and_then(|_| d.seek(SeekFrom::Start(0))) { break Err(io(e)) } } // REST bilmiyor: baştan
            r => break if i.dur() { Err(Hata::Durdu) } else { r },
        }
    };
    tarih_ver(&d, k.tarih);
    drop(d);
    let r = r.and_then(|_| yerinden_al(&g, &k.b, ez).map_err(yerel));
    if r.is_err() { let _ = std::fs::remove_file(uzun(&g)); }
    r
}
fn yukle_dosya(o: &mut Oturum, i: &Is, k: &Kalem, vardi: bool, s: &Sayac) -> R<()> {
    let ad = son_ad(&k.a);
    let mut d = File::open(uzun(&k.a)).map_err(io)?;
    let (mut n, mut kez, mut basladi) = (0u64, 0, false);
    loop {
        let bas = n;
        let mut r = o.bir(&mut |f| f.yukle(&k.b, bas > 0, &mut |v| { basladi = true; if i.dur() { return Err(Hata::Durdu) } let x = d.read(v).map_err(io)?; n += x as u64; s.bayt.fetch_add(x as u64, Relaxed); s.yaz(i, ad); Ok(x) }));
        if r.is_ok() && o.yap(|f| f.boyut(&k.b)).ok().flatten().is_some_and(|b| b != n) { r = Err(Hata::Kopuk("dosyanın tamamı ulaşmadı".into())) }
        match r {
            Err(Hata::Kopuk(_)) if yeniden(i, &mut kez) => {
                // sunucuya gerçekte ne kadarı ulaştı: oradan sürdür, bilinmiyorsa baştan (üzerine yazarken oradaki hâlâ eski dosya olabilir)
                let var = o.yap(|f| f.boyut(&k.b)).ok().flatten().filter(|b| *b <= n && !vardi).unwrap_or(0);
                s.bayt.fetch_sub(n - var, Relaxed); n = var; d.seek(SeekFrom::Start(n)).map_err(io)?;
            }
            Ok(()) => return Ok(()),
            r => { if basladi && !vardi { let _ = Oturum::yeni(&o.kok, &Iptal::default()).bir(&mut |f| f.dosya_sil(&k.b)); } return if i.dur() { Err(Hata::Durdu) } else { r } } // yarım dosya sunucuda kalmasın; hiç başlamadıysa oradaki dosya bizim değildir
        }
    }
}
/// Ağacı sunucudan siler: önce içi. Bağlantı dosya gibi silinir, hedefine dokunulmaz. `inen` (taşımada): yalnız indirildiği hâliyle duran silinir.
fn uzak_sil(o: &mut Oturum, i: &Is, yol: &str, s: &Satir, inen: Option<&HashMap<String, (u64, i64)>>) -> R<()> {
    let (mut y, mut klasorler) = (vec![(yol.to_string(), s.clone(), 0)], Vec::new());
    while let Some((yol, s, d)) = y.pop() {
        if i.dur() { return Err(Hata::Durdu) }
        if inen.is_some_and(|l| l.get(&yol).is_none_or(|x| !s.klasor && !s.baglanti && *x != (s.boyut.unwrap_or(0), s.tarih()))) { return Err(Hata::Ileti(format!("“{}” bu sırada değişti", s.ad))) }
        if s.klasor && d < DERINLIK { for x in o.yap(|f| f.liste(&yol))? { y.push((format!("{yol}/{}", x.ad), x, d + 1)) } klasorler.push(yol) } else { i.yaz("Siliniyor", -1.0, s.ad.clone()); uzak_yok_et(o, &yol, false)? }
    }
    for k in klasorler.iter().rev() { uzak_yok_et(o, k, true)? }
    Ok(())
}
/// Taşınan öğenin sunucudaki özgünü: bu sırada gelen ya da değişen dosya silinmez.
fn ozgunu_sil(o: &mut Oturum, i: &Is, yol: &str, inen: &HashMap<String, (u64, i64)>) -> R<()> {
    // tek dosyada boyu ve tarihi sormak yeter; tarihi listedeki gibi vermeyen sunucuda üst klasör okunur (iki bin dosyada iki bin liste olmasın)
    if inen.len() == 1 && let Some(&(n, t)) = inen.get(yol) && t != 0 && o.yap(|f| f.boyut(yol))? == Some(n) && o.yap(|f| f.degisme(yol))? == t { return uzak_yok_et(o, yol, false) }
    let (u, ad) = yol.rsplit_once('/').unwrap_or(("", yol)); match o.yap(|f| f.liste(u))?.iter().find(|s| s.ad == ad) { Some(s) => uzak_sil(o, i, yol, s, Some(inen)), None => Ok(()) }
}
/// Seçilen adreslerin sunucudaki karşılığı (dosya mı, klasör mü, bağlantı mı): üst klasörler birer kez okunur.
fn bul(o: &mut Oturum, yollar: &[&str], hatalar: &mut Vec<String>) -> R<Vec<Option<Satir>>> {
    let mut l: HashMap<String, Vec<Satir>> = HashMap::new();
    let mut c = Vec::new();
    for y in yollar {
        let (u, ad) = y.rsplit_once('/').unwrap_or(("", y));
        if !l.contains_key(u) { l.insert(u.into(), o.yap(|f| f.liste(u))?); }
        let s = l[u].iter().find(|s| s.ad == ad).cloned();
        if s.is_none() { hatalar.push(format!("{ad}: sunucuda bulunamadı")) }
        c.push(s);
    }
    Ok(c)
}
fn yer_denetle(hedef: &str, gerek: u64) -> R<()> { let mut b = 0u64; if unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(birim_koku(hedef)), Some(&mut b), None, None) }.is_ok() && gerek > b { return Err(Hata::Ileti(format!("yer yetmiyor; {} gerekli, {} boş", boyut_yaz(gerek), boyut_yaz(b)))) } Ok(()) }

/// Uçlardan en az biri sunucuda olan kopyala / taşı.
pub fn aktar(i: &Is, kaynaklar: &[String], hedef: &str, tasi: bool) -> Sonuc {
    let (alis, veris) = (kaynaklar.first().is_some_and(|k| ftp_mu(k)), ftp_mu(hedef));
    let kk = if alis { bol(&duzelt(&kaynaklar[0])).0.to_string() } else { String::new() };
    let mut baska = Vec::new();
    let kaynaklar: Vec<String> = kaynaklar.iter().filter_map(|k| { let y = if ftp_mu(k) { duzelt(k) } else { k.clone() }; let bu = if alis { ftp_mu(&y) && bol(&y).0.eq_ignore_ascii_case(&kk) } else { !ftp_mu(&y) }; if !bu { baska.push(format!("{}: başka bir yerde; ayrıca aktar", son_ad(k))) } bu.then_some(y) }).collect();
    let hedef = if veris { duzelt(hedef) } else { hedef.to_string() };
    let fiil = if tasi { "taşındı" } else if veris { "yüklendi" } else { "indirildi" };
    let (toplam, mut hatalar, mut yeni, mut tamam) = (kaynaklar.len() + baska.len(), baska, Vec::new(), 0);
    let kokler: Vec<String> = kaynaklar.iter().filter(|_| alis).chain(veris.then_some(&hedef)).map(|k| bol(k).0.to_lowercase()).collect::<HashSet<_>>().into_iter().collect();
    let Some(_sira) = Sira::al(i, kokler) else { return olmadi("Durduruldu") };
    let r = aktar_ic(i, &kaynaklar, &hedef, tasi, (alis, veris), &mut hatalar, &mut yeni, &mut tamam);
    if let Err(e) = r { if e != Hata::Durdu { hatalar.push(e.metin()) } else if !i.dur() { return olmadi("Durduruldu") } }
    if !veris && !yeni.is_empty() { duyur(&hedef) }
    ozetle(fiil, tamam, toplam, i.dur(), hatalar, yeni)
}
#[allow(clippy::too_many_arguments)]
fn aktar_ic(i: &Is, kaynaklar: &[String], hedef: &str, tasi: bool, (alis, veris): (bool, bool), hatalar: &mut Vec<String>, yeni: &mut Vec<String>, tamam: &mut usize) -> R<()> {
    let ne = if veris { "Yükleniyor" } else { "İndiriliyor" };
    i.yaz(ne, -1.0, "bağlanıyor");
    let (kk, hk) = (if alis { bol(&kaynaklar[0]).0.to_string() } else { String::new() }, bol(hedef).0.to_string());
    let (mut k, mut h) = (Oturum::yeni(&kk, &i.iptal), Oturum::yeni(&hk, &i.iptal));
    // ---- hedefte ne var
    let mut dolu: HashMap<String, Oge> = HashMap::new();
    if veris { for s in h.yap(|f| f.liste(bol(hedef).1))? { let o = s.oge(hedef); dolu.insert(anahtar(&o.ad), o); } } else { listele_(hedef, &mut |x| { dolu.insert(anahtar(&x.oge.ad), x.oge); true }).map_err(yerel)? }
    let satirlar = if alis { bul(&mut k, &kaynaklar.iter().map(|y| bol(y).1).collect::<Vec<_>>(), hatalar)? } else { vec![None; kaynaklar.len()] };
    // ---- sorular: ilk bayttan önce
    let mut isler = Vec::new();
    let mut cakisan = Vec::new();
    // bu işte verilmiş adlar doludur: sunucudaki `Not.txt` ile `NOT.TXT` (ya da ayrı klasörlerden iki `a.txt`) birbirinin üzerine yazılmaz
    let mut alinan = HashSet::new();
    for (y, s) in kaynaklar.iter().zip(satirlar) {
        let oge = if alis { let Some(s) = &s else { continue }; s.oge(y.rsplit_once('/').map_or("", |x| x.0)) } else { match bilgi(y) { Ok(b) => b.oge, Err(e) => { hatalar.push(hata_satiri(y, e)); continue } } };
        let mut ad = if veris { oge.ad.clone() } else { ad_temizle(&oge.ad) };
        let ayni_yer = alis && y.rsplit_once('/').is_some_and(|(u, _)| u == hedef);
        if ayni_yer && tasi { hatalar.push(format!("{}: zaten bu klasörde", oge.ad)); continue }
        // aynı sunucuya iki ayrı adresle (kullanıcılı, adsız) bakılıyor: öğe kendi üzerine aktarılıp silinmesin. İki hesabın ayrı ama boyu ve tarihi bile
        // aynı dosyası da reddedilir: hangisi olduğu buradan bilinemez, yanlışı dosyayı yok eder
        if !ayni_yer && alis && veris && sunucu_adi(&kk).eq_ignore_ascii_case(sunucu_adi(&hk)) && bol(y).1 == bol(&birlestir(hedef, &ad)).1 && dolu.get(&anahtar(&ad)).is_some_and(|d| (d.boyut, d.tarih) == (oge.boyut, oge.tarih)) { hatalar.push(format!("{}: iki adres aynı dosyayı gösteriyor", oge.ad)); continue }
        if alis && hedef.starts_with(&format!("{y}/")) || hedef == *y { hatalar.push(format!("{}: klasör kendi içine aktarılamaz", oge.ad)); continue }
        let dolu_mu = |a: &str| dolu.contains_key(&anahtar(a)) || alinan.contains(&anahtar(a));
        if ayni_yer { ad = kopya_adi(&ad, oge.klasor, dolu_mu) } else if alinan.contains(&anahtar(&ad)) { ad = bos_ad(&ad, oge.klasor, dolu_mu) } else if let Some(e) = dolu.get(&anahtar(&ad)) { cakisan.push((isler.len(), oge.clone(), e.clone())) }
        alinan.insert(anahtar(&ad));
        isler.push((y.to_string(), s, ad, oge, false, false)); // …, üzerine yaz, atla
    }
    let (mut hep, mut kalan) = (None, cakisan.len());
    for (j, a, b) in cakisan {
        kalan -= 1;
        let y = match hep { Some(y) => y, None => { i.yaz(ne, -1.0, "yanıtın bekleniyor"); let (y, h) = kopya::sor(i, a, b, kalan); if h { hep = Some(y) } y } };
        match y { CakismaYanit::Vazgec => return Err(Hata::Durdu), CakismaYanit::Atla => isler[j].5 = true, CakismaYanit::UzerineYaz => isler[j].4 = true, CakismaYanit::IkisiniDeTut => { isler[j].2 = bos_ad(&isler[j].2, isler[j].3.klasor, |a| dolu.contains_key(&anahtar(a)) || alinan.contains(&anahtar(a))); alinan.insert(anahtar(&isler[j].2)); } }
        if !isler[j].4 { dolu.insert(anahtar(&isler[j].2), isler[j].3.clone()); }
    }
    isler.retain(|x| !x.5);
    // ---- planlar (toplam boy bilinsin), sonra aktarma
    let ayni_kok = alis && veris && kk.eq_ignore_ascii_case(&hk);
    let mut planlar = Vec::new();
    for (y, s, ad, oge, uzerine, _) in isler {
        let b = birlestir(hedef, &ad);
        if ayni_kok && tasi {
            let (e, t) = (bol(&y).1, bol(&b).1);
            let r = match uzak_tasi(&mut k, e, t) {
                // var olanın üzerine yazdırmayan sunucu: eskisi önce kenara alınır, taşıma olmazsa geri konur
                Err(Hata::Ileti(_)) if uzerine && !oge.klasor && !dolu.get(&anahtar(&ad)).is_some_and(|d| d.klasor) => {
                    let g = gecici_ad(&t[..t.rfind('/').unwrap_or(0)]);
                    // yanıtı yiten kenara alma da işlenmiş olabilir: iki durumda da yeni bağlantıyla geri konur, konamadıysa adı söylenir
                    let geri_koy = |h: Hata| {
                        let kendi = Iptal::default();
                        let mut o = Oturum::yeni(&kk, &kendi);
                        if uzak_tasi(&mut o, &g, t).is_ok() || matches!(uzak_var(&mut o, &g), Ok(false)) { h } else { Hata::Ileti(format!("{}; hedefteki eski dosya “{}” adıyla kalmış olabilir", h.metin(), son_ad(&g))) }
                    };
                    match uzak_tasi(&mut k, t, &g) {
                        Ok(()) => match uzak_tasi(&mut k, e, t) {
                            Ok(()) => { if let Err(h) = uzak_yok_et(&mut k, &g, false) { hatalar.push(format!("{ad}: taşındı ama hedefteki eski dosya “{}” adıyla kaldı; {}", son_ad(&g), h.metin())) } Ok(()) }
                            Err(h) => Err(geri_koy(h)),
                        },
                        Err(h @ (Hata::Kopuk(_) | Hata::Durdu)) => Err(geri_koy(h)),
                        Err(h) => Err(h),
                    }
                }
                r => r,
            };
            match r { Ok(()) => { *tamam += 1; yeni.push(b) } Err(Hata::Ileti(e)) => hatalar.push(format!("{ad}: {e}")), Err(e) => return Err(e) }
            continue;
        }
        let once = hatalar.len();
        let yerel_hedef = if veris && alis { birlestir(&gecici_klasor().map_err(Hata::Ileti)?, &ad_temizle(&ad)) } else { b.clone() };
        let p = if alis { uzak_plan(&mut k, i, bol(&y).1, s.as_ref().unwrap(), &yerel_hedef, hatalar)? } else { match yerel_plan(i, &y, bol(&b).1, hatalar) { Ok(p) => p, Err(Hata::Ileti(e)) => { hatalar.push(format!("{ad}: {e}")); continue } Err(e) => return Err(e) } };
        planlar.push((y, ad, b, yerel_hedef, p, uzerine, hatalar.len() == once));
    }
    let (bayt, adet) = planlar.iter().flat_map(|p| &p.4).filter(|k| !k.klasor).fold((0, 0), |t, k| (t.0 + k.boyut, t.1 + 1));
    if alis { yer_denetle(&if veris { pano::gecici_kok() } else { hedef.to_string() }, bayt)? }
    let sayac = Sayac::yeni(ne, if alis && veris { bayt * 2 } else { bayt }, adet);
    let mut kutuya = Vec::new();
    let mut sonuc = Ok(());
    for (y, ad, b, yerel_hedef, plan, uzerine, mut saglam) in planlar {
        let mut calis = |plan: Vec<Kalem>, al: bool| -> R<bool> {
            let mut iyi = true;
            for x in plan {
                if i.dur() { return Err(Hata::Durdu) }
                let r = match (al, x.klasor) {
                    (true, true) => std::fs::create_dir_all(uzun(&x.b)).map_err(io),
                    (true, false) => { if x.b == b && uzerine && klasor_mu(&x.b) { Err(Hata::Ileti("hedefte bu adda bir klasör var".into())) } else { indir_dosya(&mut k, i, &x, uzerine, &sayac) } }
                    (false, true) => match h.yap(|f| f.klasor_yap(&x.b)) { Err(Hata::Ileti(e)) => if h.yap(|f| f.klasor_mu(&x.b))? { Ok(()) } else { Err(Hata::Ileti(e)) }, r => r },
                    (false, false) => yukle_dosya(&mut h, i, &x, uzerine, &sayac),
                };
                if !x.klasor { sayac.dosya.fetch_add(1, Relaxed); }
                match r { Ok(()) => {} Err(Hata::Ileti(e)) => { iyi = false; hatalar.push(format!("{}: {e}", son_ad(&x.a))) } Err(e @ Hata::Kopuk(_)) => { hatalar.push(format!("{}: {}", son_ad(&x.a), e.metin())); return Err(e) } Err(e) => return Err(e) }
            }
            Ok(iyi)
        };
        let inen: HashMap<String, (u64, i64)> = plan.iter().map(|x| (x.a.clone(), (x.boyut, x.tarih))).collect();
        let r = if alis && veris {
            let r = calis(plan, true).and_then(|a| { let mut h2 = Vec::new(); let p = yerel_plan(i, &yerel_hedef, bol(&b).1, &mut h2)?; Ok(calis(p, false)? && a && h2.is_empty()) });
            let _ = std::fs::remove_dir_all(uzun(ust_klasor(&yerel_hedef)));
            r
        } else { calis(plan, alis) };
        match r { Ok(a) => saglam &= a, Err(e) => { sonuc = Err(e); break } }
        if !saglam { continue }
        // taşıma: özgün ancak öğenin tamamı ulaştıktan sonra gider
        if tasi && alis { match ozgunu_sil(&mut k, i, bol(&y).1, &inen) { Ok(()) => {} Err(Hata::Ileti(e)) => { hatalar.push(format!("{ad}: aktarıldı ama sunucudan silinemedi; {e}")); yeni.push(b); continue } Err(e) => { sonuc = Err(e); break } } } else if tasi { kutuya.push(y) }
        *tamam += 1;
        yeni.push(b);
    }
    if !kutuya.is_empty() { let e = match kutu::engel(i, &kutuya) { Some((e, _)) => vec![e], None => kutu::at(i, &kutuya).1 }; hatalar.extend(e.into_iter().map(|e| format!("Yüklendi ama özgünler yerinde kaldı: {e}"))) }
    match sonuc { Err(Hata::Kopuk(_)) => Ok(()), r => r } // koptuğu dosyanın satırında yazıldı
}
fn gecici_klasor() -> std::result::Result<String, String> { pano::gecici_klasor() }

pub fn sil(i: &Is, adresler: &[String]) -> Sonuc {
    let l: Vec<String> = adresler.iter().map(|a| duzelt(a)).collect();
    let kok = bol(&l[0]).0.to_string();
    let Some(_sira) = Sira::al(i, vec![kok.to_lowercase()]) else { return olmadi("Durduruldu") };
    let (mut o, mut hatalar, mut n) = (Oturum::yeni(&kok, &i.iptal), Vec::new(), 0);
    i.yaz("Siliniyor", -1.0, "bağlanıyor");
    let yollar: Vec<&str> = l.iter().map(|a| bol(a).1).filter(|y| !y.is_empty()).collect();
    let mut calis = || -> R<()> {
        for (y, s) in yollar.iter().zip(bul(&mut o, &yollar, &mut hatalar)?) { let Some(s) = s else { continue }; match uzak_sil(&mut o, i, y, &s, None) { Ok(()) => n += 1, Err(Hata::Ileti(e)) => hatalar.push(format!("{}: {e}", s.ad)), Err(e) => return Err(e) } }
        Ok(())
    };
    if let Err(e) = calis() && e != Hata::Durdu { hatalar.push(e.metin()) }
    ozetle("sunucudan silindi", n, l.len(), i.dur(), hatalar, vec![])
}
/// Unix sunucuları RNTO ile var olan dosyanın üzerine sormadan yazar: adlar önce denetlenir; birbirine dolaşıyorsa (a→b, b→a) geçici addan geçer.
pub fn adlandir(i: &Is, l: &[(String, String)]) -> Sonuc {
    let Some((kok, ilk)) = l.first().map(|x| bol(&x.0)) else { return oldu("", vec![]) };
    if l.iter().any(|(_, ad)| ad.trim().is_empty() || ad.contains('/')) { return olmadi("Ad boş olamaz ve / içeremez") }
    let ust = &ilk[..ilk.rfind('/').unwrap_or(0)];
    let c: Vec<(&str, String)> = l.iter().map(|(e, ad)| { let e = bol(e).1; (e, format!("{}/{ad}", &e[..e.rfind('/').unwrap_or(0)])) }).filter(|(e, y)| e != y).collect();
    if c.is_empty() { return oldu("", vec![]) }
    let hata = |h: Hata| format!("Yeniden adlandırılamadı: {}", h.metin());
    let mut o = Oturum::yeni(kok, &i.iptal);
    let var: HashSet<String> = match o.yap(|f| f.liste(ust)) { Ok(v) => v.into_iter().map(|s| format!("{ust}/{}", s.ad)).collect(), Err(h) => return olmadi(hata(h)) };
    let (kaynak, mut hedefler): (HashSet<&str>, _) = (c.iter().map(|x| x.0).collect(), HashSet::new());
    for (_, y) in &c {
        if !hedefler.insert(y) { return olmadi(format!("İki öğeye aynı ad verilemez: {}", son_ad(y))) }
        if var.contains(y) && !kaynak.contains(&**y) { return olmadi(format!("Bu adda bir öğe zaten var: {}", son_ad(y))) }
    }
    let dolasik = c.iter().any(|(_, y)| kaynak.contains(&**y));
    let adimlar: Vec<(String, String)> = if dolasik { let g: Vec<String> = c.iter().map(|_| gecici_ad(ust)).collect(); c.iter().zip(&g).map(|(c, g)| (c.0.to_string(), g.clone())).chain(g.iter().cloned().zip(c.iter().map(|c| c.1.clone()))).collect() } else { c.iter().map(|c| (c.0.to_string(), c.1.clone())).collect() };
    for (n, (e, y)) in adimlar.iter().enumerate() {
        let Err(h) = uzak_tasi(&mut o, e, y) else { continue };
        let n = n + (dolasik && matches!(h, Hata::Kopuk(_) | Hata::Durdu)) as usize; // yanıtı yiten adım da işlenmiş olabilir
        let mut s = hata(h);
        if !dolasik { return Sonuc { tamam: false, ileti: s, yeni: c[..n].iter().map(|c| format!("{kok}{}", c.1)).collect() } }
        // yarıda kaldı: ters sırayla hepsi eski adına. Üzerine sormadan yazan sunucuda kimse ezilmesin diye her adımda iki ada da bakılır
        let bos = Iptal::default();
        let mut o = Oturum::yeni(kok, &bos);
        for (e, y) in adimlar[..n].iter().rev() {
            match uzak_var(&mut o, y).and_then(|y| Ok((y, uzak_var(&mut o, e)?))) {
                Ok((false, _)) => {} // bu adım hiç olmamış
                Ok((true, false)) if uzak_tasi(&mut o, y, e).is_ok() => {}
                Ok(_) => s += &format!("; “{}” sunucuda “{}” adıyla kaldı", son_ad(e), son_ad(y)),
                Err(_) => { s += "; bazı dosyalar sunucuda “wbd-ad-…” adıyla kalmış olabilir"; break }
            }
        }
        return olmadi(s)
    }
    oldu(if c.len() == 1 { "Yeniden adlandırıldı".into() } else { format!("{} öğe yeniden adlandırıldı", c.len()) }, c.iter().map(|c| format!("{kok}{}", c.1)).collect())
}
pub fn klasor_yap(i: &Is, ust: &str, ad: &str) -> Sonuc {
    if ad.trim().is_empty() || ad.contains('/') { return olmadi("Ad boş olamaz ve / içeremez") }
    let y = birlestir(ust, ad);
    match Oturum::yeni(bol(ust).0, &i.iptal).yap(|f| f.klasor_yap(bol(&y).1)) { Ok(()) => oldu(format!("Oluşturuldu: {ad}"), vec![y]), Err(e) => olmadi(format!("Klasör oluşturulamadı: {}", e.metin())) }
}
/// Açmak ya da önizlemek için geçici kopya. Aynı dosya (adres, boy, tarih) süreç boyunca bir kez iner.
pub fn gecici_indir(i: &Is, adres: &str) -> Sonuc {
    static INEN: Mutex<Option<HashMap<(String, Option<u64>, i64), String>>> = Mutex::new(None);
    let (adres, ad) = (duzelt(adres), son_ad(adres).to_string());
    let (kok, yol) = bol(&adres);
    i.yaz("İndiriliyor", -1.0, ad.clone());
    let mut o = Oturum::yeni(kok, &i.iptal);
    let r = (|| {
        let (boy, tarih) = o.yap(|f| Ok((f.boyut(yol)?, f.degisme(yol)?)))?;
        let a = (adres.clone(), boy, tarih);
        if let Some(y) = kilit(&INEN).get_or_insert_default().get(&a).filter(|y| var(y)) { return Ok(y.clone()) }
        let b = birlestir(&gecici_klasor().map_err(Hata::Ileti)?, &ad_temizle(&ad));
        yer_denetle(&b, boy.unwrap_or(0))?;
        indir_dosya(&mut o, i, &Kalem { a: yol.into(), b: b.clone(), klasor: false, boyut: boy.unwrap_or(0), tarih }, false, &Sayac::yeni("İndiriliyor", boy.unwrap_or(0), 1))?;
        // salt okunur: açan program "farklı kaydet" der. Yoksa buraya kaydedilen emek, sunucuya gitmeden geçici klasörle birlikte silinirdi
        if let Ok(mut z) = std::fs::metadata(uzun(&b)).map(|m| m.permissions()) { z.set_readonly(true); let _ = std::fs::set_permissions(uzun(&b), z); }
        kilit(&INEN).get_or_insert_default().insert(a, b.clone());
        Ok(b)
    })();
    match r { Ok(y) => oldu(format!("İndirildi: {ad}"), vec![y]), Err(Hata::Giris(_)) => olmadi("Oturum açmak gerekiyor"), Err(e) => olmadi(e.metin()) }
}
