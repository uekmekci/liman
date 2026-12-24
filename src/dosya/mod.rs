//! Dosya gezgini (kendi süreci).
use crate::cekirdek::*;
use std::path::PathBuf;
mod bicim; pub mod depo; pub mod isler; mod izle; mod tara; mod yol;
/// `--dosya [yol]`
pub fn calistir(_yol: Option<PathBuf>) -> ! { dongu::bitir(0) }
