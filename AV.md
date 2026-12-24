# AV: bar dilimi (src/bar, kabuk.rs, gok.rs, ayarlar.rs, main.rs)

## Okundu
MIMARI.md, dilimin tamamı, bar.md, yasam.md, riskler, elestiri (D6 D18 D19 D30 D31 E7 E14-E17 E28), pencere.rs / dongu.rs ileti akışı.

## Düzeltilecekler (sırayla)
- [ ] F3 panel açılınca uzayan barda ortada boşluk + tıklanan düğmenin kayması (gorunum::yerlesim)
- [ ] F2 sürükle: aynı exe'li iki sabit, degistir tam eşleşme, tasi artığı
- [ ] F1 soru paneli: başka panel açılınca yanıtsız kapanmasın (askıya al, geri getir)
- [ ] F6 panel kapanışı: panelden panele geçişte ön pencere yarışı; klasör paneli dışarı tıkta kapanmıyor
- [ ] F7 arayüzde dosya / kayıt defteri: ONAY, PRTSC_SORULDU, prtsc::windowsun
- [ ] F8 açılış: dinleyiciler ayrı turlarda (bar önce ekrana çıksın)
- [ ] F4 pil süresi, gösterge ipucu; F5 Komut::Cik
- [ ] F10 ayarlar: bilinmeyen satırlar, sıralı yazma (aynı geçici dosyaya iki yazıcı), çıkışta bekleyen yazma
- [ ] F15 cekil_bekle zincirleri çoğalıyor; bar_yeri her bakışta barı çizdiriyor
- [ ] AltGr+Boşluk / AltGr+R genel kısayolu tetikliyor
- [ ] ölü kod: Yon::pencere, boyut, acik_mi, ani_sabitle
- [ ] durulma sınamaları: soru, klasör, ad, önizleme, bar (çekili, sürükleme)
- [ ] görüntüler: her durum gözle

## Bakılacak
gok uç enlemler (okundu: sorun görülmedi), main.rs `::ag` yolu, 1366x768 taşma, dikey bar.
