//! Tarayıcı ve Dosya Gezgini sekmelerinin adları (UI Automation). Arka planda, süre ve öğe sınırıyla; sayfa içeriğine hiç girmez.
use crate::cekirdek::*;
use std::{collections::HashMap, sync::{Mutex, atomic::{AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};
use windows::{Win32::{Foundation::HWND, System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance}, UI::Accessibility::*}, core::*};

const PROGRAMLAR: [&str; 7] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "explorer"];
pub fn sekmeli(exe: &str) -> bool { let a = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase(); PROGRAMLAR.contains(&a.trim_end_matches(".exe")) }

static ISTEK: AtomicU64 = AtomicU64::new(0);
/// Pencere → (başlık, sekmeler): başlık değişmedikçe yeniden taranmaz.
static BELLEK: Mutex<Option<HashMap<isize, (String, Vec<String>)>>> = Mutex::new(None);
/// Süren ve sıradaki taramaları bırakır.
pub fn iptal() { ISTEK.fetch_add(1, SeqCst); }

/// Birden çok sekmesi olan pencerenin sekme adları (tek sekmede boş). Yeni istek eskisini iptal eder.
pub fn oku(l: Vec<(isize, String)>, f: impl Fn(isize, Vec<String>) + Send + Sync + 'static) {
    let no = ISTEK.fetch_add(1, SeqCst) + 1;
    let f = std::sync::Arc::new(f);
    is(move || for (h, baslik) in l {
        if ISTEK.load(SeqCst) != no { return }
        let v = kilit(&BELLEK).get_or_insert_default().get(&h).filter(|x| x.0 == baslik).map(|x| x.1.clone());
        let v = v.unwrap_or_else(|| { let v = tara(h, no).unwrap_or_default(); let mut b = kilit(&BELLEK); let b = b.get_or_insert_default(); if b.len() > 60 { b.clear() } b.insert(h, (baslik, v.clone())); v });
        let f = f.clone();
        if v.len() > 1 { ui(move || f(h, v)) }
    })
}
fn metin(b: &BSTR) -> String { String::from_utf16_lossy(b) }
fn uia() -> Result<IUIAutomation2> { unsafe { let u: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?; u.SetConnectionTimeout(600)?; u.SetTransactionTimeout(600)?; Ok(u) } }
/// Sekme şeridini genişlik öncelikli arar.
fn serit(u: &IUIAutomation2, h: isize, dur: &dyn Fn() -> bool) -> Result<(IUIAutomationTreeWalker, IUIAutomationElement)> {
    unsafe {
        let w = u.ControlViewWalker()?;
        let mut sira = std::collections::VecDeque::from([(u.ElementFromHandle(HWND(h as _))?, 0)]);
        let mut n = 0;
        while let Some((e, d)) = sira.pop_front() {
            n += 1;
            if n > 500 || dur() { break }
            let t = e.CurrentControlType()?;
            if t == UIA_TabControlTypeId { return Ok((w, e)) }
            // sayfa içeriği, listeler ve menüler: sekme orada olmaz, ağaç devasa olabilir
            if d >= 12 || matches!(t, UIA_DocumentControlTypeId | UIA_ListControlTypeId | UIA_TreeControlTypeId | UIA_MenuBarControlTypeId | UIA_DataGridControlTypeId | UIA_EditControlTypeId) { continue }
            if e.CurrentClassName().is_ok_and(|c| metin(&c).starts_with("Chrome_RenderWidgetHost")) { continue }
            let mut c = w.GetFirstChildElement(&e);
            while let Ok(x) = c { c = w.GetNextSiblingElement(&x); sira.push_back((x, d + 1)); if sira.len() > 800 { break } }
        }
        Err(Error::empty())
    }
}
fn sekme_gez(w: &IUIAutomationTreeWalker, e: &IUIAutomationElement, d: u32, f: &mut dyn FnMut(&IUIAutomationElement) -> bool) -> bool {
    unsafe {
        let mut c = w.GetFirstChildElement(e);
        while let Ok(x) = c {
            if x.CurrentControlType() == Ok(UIA_TabItemControlTypeId) { if !f(&x) { return false } } else if d < 4 && !sekme_gez(w, &x, d + 1, f) { return false }
            c = w.GetNextSiblingElement(&x);
        }
    }
    true
}
fn tara(h: isize, no: u64) -> Result<Vec<String>> {
    let bas = Instant::now();
    let u = uia()?;
    let (w, s) = serit(&u, h, &|| bas.elapsed() > Duration::from_millis(2500) || ISTEK.load(SeqCst) != no)?;
    let mut l = Vec::new();
    sekme_gez(&w, &s, 0, &mut |x| { if let Ok(a) = unsafe { x.CurrentName() } { let a = metin(&a); if !a.trim().is_empty() { l.push(a) } } l.len() < 200 && bas.elapsed() < Duration::from_secs(4) });
    Ok(l)
}
/// Sekmeyi seçer (sırası ve adıyla).
pub fn sec(h: isize, sira: usize, ad: String) {
    is(move || {
        let r = || -> Result<()> {
            let u = uia()?;
            let bas = Instant::now();
            let (w, s) = serit(&u, h, &|| bas.elapsed() > Duration::from_millis(2500))?;
            let (mut i, mut hedef) = (0, None);
            sekme_gez(&w, &s, 0, &mut |x| { let a = unsafe { x.CurrentName() }.map(|a| metin(&a)).unwrap_or_default(); if !a.trim().is_empty() { if a == ad && (i == sira || hedef.is_none()) { hedef = Some(x.clone()) } i += 1 } true });
            let Some(e) = hedef else { return Ok(()) };
            unsafe {
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) { return p.Select() }
                e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()
            }
        };
        if r().is_err() { kilit(&BELLEK).get_or_insert_default().remove(&h); }
    })
}
#[cfg(test)]
mod sinama { #[test] fn programlar() { assert!(super::sekmeli(r"C:\X\Chrome.EXE") && super::sekmeli(r"C:\Windows\explorer.exe") && !super::sekmeli(r"C:\Windows\notepad.exe") && !super::sekmeli("")); } }
