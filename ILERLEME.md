# Masaüstü modülü
Bitti: duvar.rs (resim, slayt, düz renk, ekran başına, yayılma; olayla izleme)
Sırada: medya.rs, masaustu/{veri,saat,hava,tahmin,parca,mod}.rs, görüntüler
Kararlar
- Saat penceresi tıklama geçirir; güneşin üstünde ayrı, boş, küçük bir "tutamak" penceresi vardır. Kart gölgesi de ayrı geçirgen penceredir (bölge dışı piksel gösterilmez).
- Rakamlar güneşin önünde koyu silüet olur (karşıtlık).
- Hava sahnesi durağandır, yalnız imleç kartın üstüne gelince birkaç saniye kıpırdar.
- Çalan parça yardımcı süreçte, stdin / stdout üstünden konuşur.
