//! Resim dosyası çözme ve PNG yazma (WIC). Arka planda çağrılır.
use super::{aygit::wic, ciz::Resim};
use std::path::Path;
use windows::{
    Win32::{Foundation::GENERIC_READ, Graphics::{Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Imaging::*}, System::Com::StructuredStorage::*},
    core::*,
};

/// Dosyayı en çok `en_cok` piksellik kenara küçülterek çözer. (resim, özgün en, özgün boy)
pub fn coz(yol: &Path, en_cok: u32) -> Result<(Resim, u32, u32)> { unsafe { let w = wic()?; let d = w.CreateDecoderFromFilename(&HSTRING::from(yol), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; kare(&w, &d.GetFrame(0)?, en_cok) } }
/// Bellekteki PNG / JPEG… verisini çözer.
pub fn coz_bellek(v: &[u8], en_cok: u32) -> Result<(Resim, u32, u32)> {
    unsafe {
        let w = wic()?;
        let a = w.CreateStream()?;
        a.InitializeFromMemory(v)?;
        let d = w.CreateDecoderFromStream(&a, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        kare(&w, &d.GetFrame(0)?, en_cok) // akış v'ye bakar; v burada yaşıyor
    }
}
unsafe fn kare(w: &IWICImagingFactory, k: &IWICBitmapFrameDecode, en_cok: u32) -> Result<(Resim, u32, u32)> {
    unsafe {
        let (mut en, mut boy) = (0, 0);
        k.GetSize(&mut en, &mut boy)?;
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
