# System Patterns

## Architecture Overview
- Tek sayfa, tarayıcı tabanlı arayüz (HTML + CSS + vanilla JS).
- Ana ekran: 4 panel (Haber Dosyası, Kaje Blokları, Sıralama Dosyası, XML Çıktı).
- Veri akışı tek yönlü: Panel1 -> Panel2 -> Panel3 -> Panel4.

## Data Extraction Patterns
- Haber dosyası: DOCX -> HTML (mammoth) -> metin işleme.
- Haber blokları “***” ayıracıyla belirlenir.
- KJ satırları “KJ:” ile başlar; “ÜST | ALT” veya “ÜST - ALT” biçimi ayrıştırılır.
- Başlık tespiti: büyük harf oranı yüksek satırlar (kırmızı başlıklar).
- `Kj:`, `kj`, `KJ ` gibi güvenli KJ önek varyasyonları normalize edilir.
- `***` unutulduğunda, KJ’leri tamamlanmış bloktan sonra gelen kalın büyük-harf başlık yeni haber sınırı sayılır.

## Matching Patterns
- Panel3 başlıkları normalize edilir ve Panel1’den gelen “headline” ile “matchHeadline” alanlarıyla karşılaştırılır.
- Eşleştirme sıralamanın tamamı için üç aşamalı yapılır:
  1) Bütün tam başlık eşleşmeleri önceden ayrılır.
  2) Kalan satırlar Türkçe çekim eklerine duyarlı kelime benzerliğiyle global olarak dağıtılır.
  3) Sıralamada aynı başlık gerçekten tekrar ediyorsa ve ayrı bir haber bloğu yoksa önceki eşleşmenin KJ’leri güvenli biçimde yeniden kullanılır.
- “Haber turu” gibi tek başına ayırt edici olmayan ifadeler zayıf eşleşmeyle başka bir bloğu tüketemez.

## Error/Quality Patterns
- Boş ALT_KJ tespiti: “-” veya “|” sonrası boş bırakılan satırlar işaretlenir.
- XML’e boş ALT_KJ satırı eklenmez.
- Eksik eşleşmeler kırmızı blok olarak işaretlenir ve manuel ekleme modalı sunulur.
- Manuel ekleme, ayrı ÜST KJ ve ALT KJ kutularından oluşan tekrarlanabilir çiftler kullanır; tek tarafı boş çift kaydedilmez.
- XML metin düğümlerindeki `&`, `<` ve `>` karakterleri kaçırılarak çıktı yapısının bozulması engellenir.
- Raporlama: toplam haber, eşleşen, eksik ve boş ALT_KJ sayıları üst şeritte gösterilir.
