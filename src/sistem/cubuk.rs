//! Windows görev çubuğunu gizleme ve HER DURUMDA geri getirme (çıkış, çökme, zorla kapatma, oturum sonu).
//! İSKELET: imzalar sözleşmedir.
pub fn gizle() {}
pub fn goster() {}
pub fn gizli() -> bool { false }
/// Eşzamanlı geri yükleme: `--geri`, çöküş ve çıkış yolu.
pub fn geri_yukle_esz() {}
/// `--bekci <pid>`: ana süreci izler; düşerse görev çubuğunu geri getirir ve programı yeniden başlatır.
pub fn bekci(_pid: u32) -> ! { crate::cekirdek::dongu::bitir(0) }
pub fn bekciyi_baslat() {}
