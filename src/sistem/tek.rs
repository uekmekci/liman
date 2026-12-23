//! Tek örnek ve süreçler arası komut (adlandırılmış boru, yalnız aynı kullanıcı).
//! İSKELET: imzalar sözleşmedir.
/// `kanal`: "kabuk", "dosya", "hesap"… Bu kanalın ilk süreci mi?
pub fn ilk_mi(_kanal: &str) -> bool { true }
/// Bu kanala gelen komutları dinler (arayüz iş parçacığında çağrılır).
pub fn dinle(_kanal: &str, _f: impl Fn(Vec<String>) + Send + Sync + 'static) {}
/// Çalışan sürece komut verir; öne gelme hakkını da devreder. Yanıt veren yoksa false. En çok ~400 ms sürer.
pub fn gonder_esz(_kanal: &str, _komut: &[String]) -> bool { false }
