# yakala modülü – ilerleme
Kararlar: ekran başına bir araç takımı penceresi (Tur::Panel), her karede resim+karartma+araçlar (WARP ölçümü: 1080p iki zayıf çekirdekte ~3 ms).
Koordinatlar sanal masaüstü pikselinde. GDI SRCCOPY; HDR ikinci geçişi yok. Esc her zaman kapatır, sağ tık bir adım geri.
Tek süreç, "yakala" kanalı; iğne/bildirim kalmayınca süreç biter.
Dosyalar: ekran.rs (yakalama, pencere listesi), isaret.rs (çizimler), gorunum.rs (katman), cikti.rs (pano/kayıt/OCR), bildirim.rs, igne.rs, mod.rs (akış).
Sıra: ekran -> isaret -> gorunum -> cikti -> bildirim/igne -> mod -> görüntüler.
