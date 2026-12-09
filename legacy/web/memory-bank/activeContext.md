# Active Context

## Current Focus
- Projenin işleyişini dokümante etme.
- Eşleştirme hataları, yanlış çıktı ve “boş KJ” sorunlarının kök nedenlerini belirlemek.
- Sıralama dosyasından gelen başlıkların doğru bloklara bağlanmasını iyileştirmek.

## User-Reported Issues
- Bazen XML çıktı doğru oluşmuyor veya hata veriyor.
- Sıralama eşleşmesi yanlış ya da eksik çıkabiliyor.
- Boş ALT_KJ satırları yanlışlıkla çıktı sürecini etkileyebiliyor.

## Constraints/Notes
- “Başlıklar birebir aynı olacak” şartı zorunlu değil; mevcut esnek eşleştirme geliştirilecek.
- PDF desteği eklenmeyecek; DOCX iş akışı esas.
- Yapı bozulmadan daha profesyonel ve güvenilir hale getirilmeli.

## Recent Changes
- Panel3 sıralama satırlarından gelen sıra numarası XML’e aktarılır hale getirildi.
- Başlık eşleştirmede minimum skor eşiği eklendi ve düşük skorlar reddediliyor.
- Türkçe küçük harfe çevirme `toLocaleLowerCase('tr-TR')` ile iyileştirildi.
- Eksik kaje indeksleme ve gezinme mantığı sıfır-bazlı hale getirildi.
- XML üretimi satır bazlı açgözlü eşleştirmeden, tam eşleşmeleri önce ayıran global çözümlemeye geçirildi.
- Türkçe çekim farkları ve tekrarlanan sıralama başlıkları güvenli biçimde destekleniyor.
- Eksik haber ayraçları ve farklı yazılmış KJ önekleri biçim sinyalleriyle kurtarılıyor.
- Manuel KJ girişi karşılıklı ÜST/ALT kutularına geçirildi ve XML özel karakterleri güvenli hale getirildi.

## Immediate Next Steps
- Örnek dosyalarla (yanlış çıktı) eşleştirme ve sıra numarası doğruluğunu doğrulamak.
- Boş ALT_KJ bulunan blokların eşleştirme sonuçlarını gözden geçirmek.
