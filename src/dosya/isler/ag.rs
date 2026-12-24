//! Ağ yerleri.
use super::{ortak::*, *};
pub fn hatirla(_kok: &str) {}
pub fn uzak_listele(yol: String, iptal: Iptal, f: Arc<dyn Fn(Parca) + Send + Sync>) { std::thread::spawn(move || { let p = match ftp_is::listele(&yol, &iptal) { Ok(l) => vec![Parca::Ogeler(l), Parca::Bitti], Err(e) => vec![Parca::Hata(e)] }; ui(move || if !iptal.edildi() { for x in p { f(x) } }) }); }
