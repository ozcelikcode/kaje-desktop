# Product Context — kullanıcı kararları (2026-12-09)

Bu dosyadaki maddeler kullanıcının açık kararlarıdır. Değiştirmek için kullanıcı onayı gerekir.

## 1. KJ Sıralama sayfası (taşınan)
- Eski 4 panelli akış korunur: Haber Dosyası → Kaje Blokları → Sıralama Dosyası → XML Çıktı. Görünüm yeniden tasarlanır (Slint).
- Eşleştirme mantığı eskisiyle aynı anlamda taşınır (bkz. `port-notes.md`).
- 4 sütunlu alanda **eşleşen kelimeler vurgulanarak gösterilir**.
- Eşleşme yoksa: **en yakın KJ önerileri** sırayla gösterilir + **tek butonla bütün KJ listesi** açılır (kritik anlarda hızlı seçim).
- XML çıktısı **ayarlardan seçilen bir dosyaya otomatik yazılır** (normal bir klasördeki dosya; varsayılan `Belgeler\KajeDesktop\cikti.xml`). Ayrıca **kopyala** butonu olur. Kodlama: UTF-8 BOM'suz (eski uygulamayla aynı).
- XML etiket harf biçimi (`<news>/<no>` veya `<NEWS>/<NO>`) **ayarlardan seçilir**.
- ÜST ve ALT KJ XML'e **her zaman Türkçe kurallı büyük harf** yazılır.
- Sıralamada aynı başlık iki kez geçerse KJ **yalnız bir kez** eklenir (eski koddaki yeniden kullanma kaldırılır).
- XML başlığındaki `<bulletin>` alanı o anki saat değil, sıralamanın ait olduğu bültenin başlangıç saatidir, biçim `HH:MM:SS` (ör. `13:00:00`) (eski kodda `new Date()` saati yazılıyordu; düzeltilecek — port-notes'a işlenecek).

### Karışan haberler (kullanıcı kararı 2026-12-09)
- Haber dosyasında ayraç (`***`) unutulup iki haber tek blokta birleşirse **ayrı haber sayılır** (ör. 04 Şubat: Japonya kar haberi FAS bloğuna karışmış).
- Sistem karışmayı **kendisi tespit eder** ve dengeli davranır: güven yüksekse **otomatik ayırır** ve bunu bilgi olarak gösterir (geri alınabilir); güven orta ise kullanıcıya **öneri** sunar ("Bu blokta iki haber karışmış olabilir — Böl / Birleşik bırak"); düşükse dokunmaz.
- Ayrılan haber sıralamada yoksa XML'e yazılmaz.

## 2. Bülten saat kuralı (KRİTİK)
Sadece **sıralama dosyaları** saatlidir. Haber dosyaları saatsizdir.

### Bülten listesi (varsayılan, düzenlenebilir)
| Bülten | Başlangıç | Bitiş |
|---|---|---|
| Hayırlı Sabahlar | 08:00 | 10:50 |
| Öğle Arası | 12:00 | 12:25 |
| Günün İçinden | 13:00 | 14:40 |
| Gün Ortası | 15:00 | 15:25 |
| Dünya Bülteni | 16:00 | 16:25 |
| 5 Bülteni | 17:00 | 17:25 |
| Ana Haber'e Doğru | 18:00 | 18:25 |
| Ana Haber | 19:00 | 19:50 |

Gece bülteni yoktur (gece yarısını geçen bülten yok).

### Beklenen bülten
Şu anki saatte **bitiş saati henüz geçmemiş ilk bülten** beklenen bültendir. Sıralama bir sonraki bültene hazırlık için önceden alınır.
- 12:32 → Öğle Arası 12:25'te bitti → beklenen **13**.
- 13:10 → Günün İçinden hâlâ yayında → beklenen **13**.
- 14:45 → 13 bülteni 14:40'ta bitti → beklenen **15**. Bu saatte 16 SIRALAMA alınırsa: dosya yüklenir ama uyarı verilir: "Şu an 15 bülteninin sıralamasını almalısınız".
- Ana Haber bittikten sonra (19:50 sonrası) beklenen: ertesi günün ilk bülteni.

### Uyumsuzluk = UYARI (engelleme yok) — 2026-12-09 güncel karar
Kontrol **bilgi amaçlıdır**. Dosya adındaki bülten beklenen bülten değilse belirgin bir uyarı gösterilir ("Şu an 15 bülteninin sıralamasını almalısınız; yüklenen: 16"). Dosya **her durumda yüklenir**, zorla engelleme yoktur. Bülten/tarih tanınamazsa da sadece bilgi verilir.
Sınır: bitiş dakikası dahildir — 12:25:00–12:25:59 arası beklenen hâlâ 12; 12:26'dan itibaren 13 (müdür varsayımı, ayarlanabilir).

### Dosya adından bülten tanıma — esnek olmalı
Bilinen yazımlar: `HAYIRLI SABAHLAR.docx`, `SABAH-SIRALAMA`, `12 BÜLTENİ`, `13 SIRALAMA`, `15 SIRALAMA`, `16 SIRALAMA`, `17 SIRALAMA`, `18 SIRALAMA`, `ANA HABER SIRALAMA`.
Tek sabit düzen yok: `15 BÜLTENİ`, `15 bulteni`, `15.00 sıralama`, `1500`, `15_SIRALAMA` gibi varyasyonların hepsi 15 olarak tanınmalı.
- Türkçe büyük/küçük harf ve aksan normalize edilir (İ/ı/I, Ü/U, Ş/S, Ğ/G…); `- _ .` ayraçları boşluk sayılır.
- `SIRALAMA`, `BÜLTEN(İ)`, `BULTEN` gibi dolgu kelimeleri yok sayılır.
- Her bültenin **takma adları (alias)** ayarlardan düzenlenebilir (ör. Hayırlı Sabahlar: `HAYIRLI SABAHLAR`, `SABAH`, `08`, `8`).
- **Dikkat:** `ANA HABER` (19:00) ile `ANA HABER'E DOĞRU` (18:00) karışmamalı; en uzun/özgül eşleşme kazanır.
- Bülten hiç tanınamazsa sadece bilgi verilir, dosya yüklenir.
- Saatsiz, tarihli adlar gerçek kullanımdır: `04-SUBAT-SIRALAMA`. Haber dosyaları da `4-Şubat.docx`, `4.docx`, `4 Şubat.docx`, `04 ŞUBAT 2026.docx` gibi olabilir. Tarih **kelime benzerliğiyle** yakalanır (ay adı yazım varyasyonları, rakam/yazı) ve bugünün tarihiyle karşılaştırılır; uyumsuzsa uyarı.
- Örnek dosyalardaki bozuk adlar (Ş→û) taşıma kaynaklıdır, normal kullanımda olmaz; özel onarım gerekmez ama tanıma bozulmuş harfe rağmen sayı/ay benzerliğiyle çalışırsa iyi olur.

### Haftalık plan
- Takvim uygulaması değil; **haftanın 7 günü için bülten listesi**. Cumartesi ve Pazar ayrıca düzenlenir.
- Üstüne **tarihe özel istisna**: belirli bir gün için bülten ekle/sil/saat kaydır (beklenmedik olaylar). İstisna sadece o tarihi etkiler.
- Bülten ekle/sil, saat ve süre düzenlenebilir.

## 3. Depo
- Yerel klasör **ve** ağ paylaşımlı klasör desteklenir.
- KJ dosyaları, haber dosyaları, tasarımlar düzenli klasörlerde tutulur. **Klasör düzeni ayarlardan kullanıcı tarafından belirlenir** (şablon, ör. `{yıl}/{ay}/{gün}/{bülten}`).
- Dosya ve klasör eklenebilir; KJ ve haber dosyalarına göz atılıp düzenlenebilir.
- Düzenleme: metin ve KJ satırları uygulama içinde; tam biçim (kırmızı başlık, kalın vb.) için **"Word'de aç"** butonu.
- Tasarımlar: **bütün dosya türleri** kabul edilir. Önizleme sadece PDF ve görseller (png, jpg, bmp, tiff, gif, webp…) için.
- Silme: **onay + çöp kutusu** (geri alınabilir).
- Eşzamanlı düzenleme: mümkünse düzenleyen kişinin adı gösterilir; bilinemezse "Şu anda birisi düzenliyor". Bu kilit **sıralama almayı asla engellemez**.
- `.doc` dosyaları Windows'ta **MS Word ile** `.docx`/metne dönüştürülerek aranabilir yapılır.

## 4. KJ Arama sayfası
- Ayrı sayfa. Amaç: **KJ kopyalamak**.
- Yazdıkça anlık arama; kaynak depodaki `.txt`, `.docx`, `.doc` dosyalarından çıkarılan KJ'ler (indeks).
- Sonuçtan tek tıkla ÜST/ALT KJ kopyalanır.
- KJ Sıralama'ya dahil değildir (sıralama ekranının eşleşme önerileri ayrı özelliktir).

## 5. Notlar
- PDF önizleme için pdfium DLL'i uygulamayla dağıtılabilir (onaylı).
- Doğru XML referanslarını ekip kendi üretir (kullanıcı `yanlis-cikti.xml`'i bilerek yanlış hazırladı). Golden beklenen çıktılar productContext kurallarına göre oluşturulur, eski uygulamanın hatalarını kopyalamaz.
- legacy kodundaki Gemini API anahtarı **eski ve geçersiz** (kullanıcı teyidi, 2026-12-09). Tekrar uyarı konusu yapılmaz; yeni koda hiçbir anahtar taşınmaz.
