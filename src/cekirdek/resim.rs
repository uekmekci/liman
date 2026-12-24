//! Resim dosyası çözme ve PNG yazma (WIC). Arka planda çağrılır.
use super::{aygit::wic, ciz::Resim};
use std::path::Path;
use windows::{
    Win32::{Foundation::GENERIC_READ, Graphics::{Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Imaging::*}, System::Com::StructuredStorage::*},
    core::*,
};

/// İlk baytlardan Microsoft'un kendi çözücüsü. Başka biçimler (HEIC, ham kamera…) üçüncü taraf kod yükler: onlar konakta küçük resim olarak istenir.
fn cozucu(w: &IWICImagingFactory, b: &[u8]) -> Result<IWICBitmapDecoder> {
    let k = match b { [0x89, b'P', b'N', b'G', ..] => GUID_ContainerFormatPng, [0xFF, 0xD8, 0xFF, ..] => GUID_ContainerFormatJpeg, [b'G', b'I', b'F', b'8', ..] => GUID_ContainerFormatGif, [b'B', b'M', ..] => GUID_ContainerFormatBmp, [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => GUID_ContainerFormatTiff, [0, 0, 1, 0, ..] => GUID_ContainerFormatIco, _ => return Err(windows::Win32::Foundation::WINCODEC_ERR_COMPONENTNOTFOUND.into()) };
    unsafe { w.CreateDecoder(&k, &GUID_VendorMicrosoftBuiltIn) }
}
/// Çözülebilen biçim mi (yalnız ilk baytlara bakar)?
pub fn taninir(b: &[u8]) -> bool { matches!(b, [0x89, b'P', b'N', b'G', ..] | [0xFF, 0xD8, 0xFF, ..] | [b'G', b'I', b'F', b'8', ..] | [b'B', b'M', ..] | [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] | [0, 0, 1, 0, ..]) }
/// 64 megapikselden büyüğü çözülmez: yarıda kesilemeyen bir iş olurdu.
const EN_COK_PIKSEL: u64 = 64_000_000;

/// Dosyayı en çok `en_cok` piksellik kenara küçülterek çözer. (resim, özgün en, özgün boy)
pub fn coz(yol: &Path, en_cok: u32) -> Result<(Resim, u32, u32)> {
    let mut b = [0u8; 16];
    std::io::Read::read(&mut std::fs::File::open(yol)?, &mut b)?;
    unsafe {
        let w = wic()?;
        let a = w.CreateStream()?;
        a.InitializeFromFilename(&HSTRING::from(yol), GENERIC_READ.0)?;
        let d = cozucu(&w, &b)?;
        d.Initialize(&a, WICDecodeMetadataCacheOnDemand)?;
        kare(&w, &d.GetFrame(0)?, en_cok)
    }
}
/// Bellekteki PNG / JPEG… verisini çözer.
pub fn coz_bellek(v: &[u8], en_cok: u32) -> Result<(Resim, u32, u32)> {
    unsafe {
        let w = wic()?;
        let a = w.CreateStream()?;
        a.InitializeFromMemory(v)?;
        let d = cozucu(&w, v)?;
        d.Initialize(&a, WICDecodeMetadataCacheOnDemand)?;
        kare(&w, &d.GetFrame(0)?, en_cok) // akış v'ye bakar; v burada yaşıyor
    }
}
unsafe fn kare(w: &IWICImagingFactory, k: &IWICBitmapFrameDecode, en_cok: u32) -> Result<(Resim, u32, u32)> {
    unsafe {
        let (mut en, mut boy) = (0, 0);
        k.GetSize(&mut en, &mut boy)?;
        if en as u64 * boy as u64 > EN_COK_PIKSEL { return Err(windows::Win32::Foundation::WINCODEC_ERR_IMAGESIZEOUTOFRANGE.into()) }
        // EXIF yönü: telefon fotoğrafı yan durmasın
        let yon = k.GetMetadataQueryReader().ok().and_then(|m| { let mut v = PROPVARIANT::default(); m.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v).ok()?; PropVariantToUInt16(&v).ok() }).unwrap_or(1);
        let o = (en_cok as f64 / en.max(boy) as f64).min(1.0);
        let (ke, kb) = (((en as f64 * o) as u32).max(1), ((boy as f64 * o) as u32).max(1));
        let mut kaynak: IWICBitmapSource = k.cast()?;
        if o < 1.0 { let s = w.CreateBitmapScaler()?; s.Initialize(&kaynak, ke, kb, WICBitmapInterpolationModeFant)?; kaynak = s.cast()?; }
        let c = w.CreateFormatConverter()?;
        c.Initialize(&kaynak, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None::<&IWICPalette>, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut son: IWICBitmapSource = c.cast()?;
        let d = match yon { 3 => WICBitmapTransformRotate180, 6 => WICBitmapTransformRotate90, 8 => WICBitmapTransformRotate270, _ => WICBitmapTransformRotate0 };
        if d != WICBitmapTransformRotate0 { let b = w.CreateBitmapFromSource(&son, WICBitmapCacheOnLoad)?; let f = w.CreateBitmapFlipRotator()?; f.Initialize(&b, d)?; son = f.cast()?; }
        let (mut re, mut rb) = (0, 0);
        son.GetSize(&mut re, &mut rb)?;
        let mut v = vec![0u8; (re * rb * 4) as usize];
        son.CopyPixels(std::ptr::null(), re * 4, &mut v)?;
        if matches!(yon, 6 | 8) { std::mem::swap(&mut en, &mut boy) }
        Ok((Resim::yeni(re, rb, v), en, boy))
    }
}

/// Yüksek nitelikli küçültme (simge, kapak).
pub fn kucult(r: &Resim, en: u32, boy: u32) -> Result<Resim> {
    unsafe {
        let w = wic()?;
        let b = w.CreateBitmapFromMemory(r.en, r.boy, &GUID_WICPixelFormat32bppPBGRA, r.en * 4, &r.veri)?;
        let s = w.CreateBitmapScaler()?;
        s.Initialize(&b, en, boy, WICBitmapInterpolationModeHighQualityCubic)?;
        let mut v = vec![0u8; (en * boy * 4) as usize];
        s.CopyPixels(std::ptr::null(), en * 4, &mut v)?;
        for p in v.chunks_exact_mut(4) { let a = p[3]; for k in &mut p[..3] { *k = (*k).min(a) } } // kübik taşma: renk alfayı aşmasın
        Ok(Resim::yeni(en, boy, v))
    }
}

/// PNG olarak kodlar.
pub fn png(r: &Resim) -> Result<Vec<u8>> {
    unsafe {
        let w = wic()?;
        let a = CreateStreamOnHGlobal(Default::default(), true)?;
        let k = w.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        k.Initialize(&a, WICBitmapEncoderNoCache)?;
        let mut kr = None;
        k.CreateNewFrame(&mut kr, std::ptr::null_mut())?;
        let kr = kr.ok_or_else(Error::empty)?;
        kr.Initialize(None::<&windows::Win32::System::Com::StructuredStorage::IPropertyBag2>)?;
        kr.SetSize(r.en, r.boy)?;
        let mut f = GUID_WICPixelFormat32bppBGRA;
        kr.SetPixelFormat(&mut f)?;
        let b = w.CreateBitmapFromMemory(r.en, r.boy, &GUID_WICPixelFormat32bppPBGRA, r.en * 4, &r.veri)?;
        kr.WriteSource(&b, std::ptr::null())?;
        kr.Commit()?;
        k.Commit()?;
        let mut st = Default::default();
        a.Stat(&mut st, windows::Win32::System::Com::STATFLAG_NONAME)?;
        a.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None)?;
        let mut v = vec![0u8; st.cbSize as usize];
        let mut n = 0;
        a.Read(v.as_mut_ptr() as _, v.len() as u32, Some(&mut n)).ok()?;
        v.truncate(n as usize);
        Ok(v)
    }
}
pub fn png_yaz(r: &Resim, yol: &Path) -> std::io::Result<()> { let v = png(r).map_err(|h| std::io::Error::other(h.message()))?; std::fs::write(yol, v) }
#[allow(unused)] const _: i32 = DXGI_FORMAT_B8G8R8A8_UNORM.0;
#[cfg(test)]
mod sinama {
    use super::*;
    use crate::cekirdek::{Ciz, Gorunum, kutu, sahne::Sahne, sinama_baslat};
    /// Bozuk, yarım ve dev başlıklı veri: hata döner, çökmez, bellek patlatmaz.
    #[test] fn bozuk_veri() {
        sinama_baslat();
        let r = Resim::yeni(40, 30, (0..40 * 30).flat_map(|i| [(i % 256) as u8 / 2, 60, 90, 255]).collect());
        let p = png(&r).unwrap();
        assert_eq!(coz_bellek(&p, 20).map(|x| ((x.0.en, x.0.boy), x.1, x.2)).unwrap(), ((20, 15), 40, 30));
        for n in [0, 1, 7, 8, 20, 33, p.len() / 2, p.len() - 9] { let _ = coz_bellek(&p[..n], 64); }
        for n in 0..p.len() { let mut b = p.clone(); b[n] ^= 0x5A; let _ = coz_bellek(&b, 64); }
        // 100 000 x 100 000 piksel diyen başlık (sağlaması doğru): ayırmadan geri çevrilir
        let mut dev = p[..33].to_vec();
        for k in [16, 20] { dev[k..k + 4].copy_from_slice(&100_000u32.to_be_bytes()) }
        let crc = dev[12..29].iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        dev[29..33].copy_from_slice(&(!crc).to_be_bytes());
        dev.extend(&p[33..]);
        assert!(coz_bellek(&dev, 256).is_err());
        for b in [&b"BM"[..], &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16], b"GIF89a\xff\xff\xff\xff\0\0\0", b"II*\0\x08\0\0\0\xff\xff", &[0, 0, 1, 0, 1, 0, 0, 0], b"metin dosyasi"] { assert!(coz_bellek(b, 64).is_err()) }
        assert!(coz(Path::new("target/sinama/yok.png"), 64).is_err());
        assert!(kucult(&r, 1, 1).is_ok());
    }
    /// Yüzlerce simge aynı anda gelir: hiçbiri pürüzlü (küçültülmemiş) kalmaz, küçültme kareler arasında bölünür, sonra durulur.
    #[test] fn simge_yagmuru() {
        struct S(Vec<Resim>);
        impl Gorunum for S { fn ciz(&mut self, c: &mut Ciz) { for (i, r) in self.0.iter().enumerate() { c.resim(kutu((i % 30) as f32 * 20.0, (i / 30) as f32 * 20.0, 16.0, 16.0), r, 1.0) } } }
        sinama_baslat();
        let l: Vec<_> = (0..400).map(|_| Resim::yeni(256, 256, vec![90; 256 * 256 * 4])).collect();
        let k: Vec<_> = l.iter().map(|r| r.kimlik()).collect();
        let s = Sahne::yeni(S(l), 600.0, 300.0);
        assert!(s.durulma().is_some(), "durulmuyor");
        let n = super::super::ciz::kucultulen(&k);
        assert_eq!(n, 400, "{} simge pürüzlü kaldı", 400 - n);
    }
}
