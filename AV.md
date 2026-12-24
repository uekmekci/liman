# AV – dosya/isler avı (av-islem)

## Düzeltildi
- anahtar(): to_uppercase yerine dosya sistemi kuralı (ı/I, ß/SS ayrı) – harf_kurallari
- kutu::at: sığmayan öğede kabuğun GİZLİ sorusu işi sonsuza dek bekletiyordu → bekçi kapatır; yeni yeri gelmeyen öğe "kutuya taşındı" sayılmaz – kutuya_sigmayan
- iz(): okunamayan alt klasör toplamı 0 yapıyordu (kutu denetimi, klasör boyutu)
- ad_temizle: megabaytlık adda O(n²); kesilen ad nokta/boşlukla bitebiliyordu
- iş parçacığı arayüzde açılmaz: yurut, ara, uzak_listele, ag_oturumu (is içinden)
- keşif: iptal edilen her ziyaret 2 iş parçacığı bırakıyordu
- kopya::sor: başka işin sorusunu beklerken iptal edilemiyordu
- iş parçacığı uyku engeli (ES_SYSTEM_REQUIRED), arka_oncelik

## Sırada
- FTP: sonsuz çok satırlı yanıt, sınırsız liste, okumada iptal, WSAPoll hatası, bitir süresi, yeniden() son bekleyiş, birak() iş parçacıkları
- FTP indirme: üst düzeyde yalnız harfi farklı iki ad birbirinin üzerine yazıyor
- geri: yarım kalan klasör taşımasının geri alınması (birleştirerek)
- pano::surukle: eşzamansız veri nesnesi (Gezgin kopyalarken penceremiz donmasın)
- zip: yer taşması; arama; ölü kod listesi; baskasinda notları
