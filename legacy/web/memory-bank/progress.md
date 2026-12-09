# Progress

## Current Status
- Proje yapısı ve ana iş akışı incelendi.
- Memory bank temel dokümantasyonu oluşturuldu.
- Sıralama sıra numaralarının XML’e doğru aktarımı sağlandı.
- Başlık eşleştirmede minimum skor eşiği eklendi.
- Tam eşleşmelerin zayıf başlıklar tarafından tüketilmesi ve tekrarlanan sıralama başlıklarının eksik kalması giderildi.
- “HAC KESİN KAYITLARINDA SON GÜN” örneğiyle Türkçe çekim farklarının XML’e aktarımı doğrulandı.
- Bilerek bozulan 18 Ağustos kopyasında eksik `***` ayraçları ve KJ önek varyasyonları kurtarıldı: 26 haber, 57 gerçek KJ, 12/12 aktarım.
- Manuel ÜST/ALT KJ çift editörü, eksik-kutu kontrolü ve XML özel karakter kaçırma doğrulandı.

## What Works
- DOCX haber ve sıralama dosyaları içe aktarılıyor.
- KJ blokları Panel2’de listeleniyor.
- Sıralama dosyasındaki başlıklara göre XML çıktısı oluşturuluyor.
- Eksik ve boş KJ raporlama mevcut.

## Known Issues / Risks
- Eşik altındaki ve ayırt edici ortak kelimesi bulunmayan başlıklar yanlış eşleştirme yerine bilinçli olarak eksik bırakılır.
- Boş ALT_KJ içeren blokların manuel/otomatik iş akışında kullanıcı doğrulaması gerekebilir.
- Sıralama dosyası satırları “geçiş” şeklinde algılandığında yanlış eşleştirme riski devam edebilir.

## Next Milestones
- Hatalı çıktı örneğini (yanlis-cikti.xml) sebep-sonuç üzerinden doğrulamak.
- Eşleştirme doğruluğunu artırmak için ek sinyal veya ağırlıklandırma gerekirse planlamak.
