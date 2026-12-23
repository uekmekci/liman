//! Kabuktan simge ve küçük resim çıkarma. Üçüncü taraf kabuk eklentisi yükleyebilir: yalnız yardımcı süreçte (konak) ya da sınamada çağrılır.
use crate::cekirdek::Resim;
use windows::{Win32::{Foundation::SIZE, Graphics::Gdi::*, UI::Shell::*}, core::*};

/// `boyut` piksellik simge; `kucukResim` ise dosyanın içeriğinden küçük resim (resim, PDF, video…), yoksa simge.
pub fn cikar(yol: &str, boyut: i32, kucuk_resim: bool) -> Option<Resim> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(yol), None).ok()?;
        let al = |b: i32| -> Option<Resim> { let h = f.GetImage(SIZE { cx: b, cy: b }, if kucuk_resim { SIIGBF_RESIZETOFIT } else { SIIGBF_ICONONLY }).ok()?; let r = bitmap(h); let _ = DeleteObject(h.into()); r };
        let r = al(boyut)?;
        // büyük simgesi olmayan programda kabuk, küçük simgeyi çerçeveli kutuya koyar: küçüğünü iste
        if !kucuk_resim && boyut > 48 && cerceveli(&r) { return al(48) }
        Some(r)
    }
}
fn a(r: &Resim, x: u32, y: u32) -> u8 { r.veri[((y * r.en + x) * 4 + 3) as usize] }
fn cerceveli(r: &Resim) -> bool { let (o, y) = (r.en / 2, r.boy / 2); r.en > 16 && r.boy > 16 && a(r, o, 0) > 0 && a(r, 0, y) > 0 && a(r, o, 4) == 0 && a(r, 4, y) == 0 }

/// HBITMAP → önçarpılmış BGRA. Kabuk bazen düz, bazen önçarpılmış alfa verir: kanal alfadan büyükse düzdür.
pub fn bitmap(h: HBITMAP) -> Option<Resim> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 || b.bmWidth <= 0 || b.bmHeight == 0 { return None }
        let (w, hh) = (b.bmWidth, b.bmHeight.abs());
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut v = vec![0u8; (w * hh * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, h, 0, hh as u32, Some(v.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 { return None }
        if v.chunks_exact(4).all(|p| p[3] == 0) { for p in v.chunks_exact_mut(4) { p[3] = 255 } } // alfası yok: opak
        else if v.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]) { for p in v.chunks_exact_mut(4) { let a = p[3] as u16; for k in &mut p[..3] { *k = ((*k as u16 * a + 127) / 255) as u8 } } }
        Some(Resim::yeni(w as u32, hh as u32, v))
    }
}
