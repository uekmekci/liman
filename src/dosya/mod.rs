//! Dosya gezgini (kendi süreci).
//! İSKELET: `calistir` sözleşmedir.
use crate::cekirdek::*;
use std::path::PathBuf;
pub mod depo;
pub mod isler;
/// `--dosya [yol]`
pub fn calistir(_yol: Option<PathBuf>) -> ! { dongu::bitir(0) }
