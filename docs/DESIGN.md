# DESIGN.md — Kaje Desktop

Bu dosya arayüzün tek tasarım kaynağıdır. Burada açıkça seçilen her şey, genel alışkanlıkların önüne geçer.

## Zemin
- **Kim kullanır:** Haber merkezinde bülten hazırlayan operatör. Windows, geniş ekran, klavye + fare. Yayın saatine dakikalar kala, baskı altında çalışır.
- **Ne için gelir:** Doğru bültenin sıralamasını alıp KJ'leri eksiksiz ve doğru sırayla grafik sistemine vermek. Ya da depodan bir KJ'yi bulup kopyalamak.
- **Çalıştığında ne hisseder:** Sakin, kontrol bende. Eksik ya da yanlış bir şey varsa hemen görürüm.

## Yön
**Ton:** Sakin, sıkı, kurumsal operatör konsolu. Süs yok. Bilgi yoğun ama dağınık değil.

**Referanslar:**
- **shadcn/ui:** nötr gri tonlar, 1 px ince ayraçlar, küçük yarıçap, net odak halkası, sade düğmeler.
- **Linear:** solda dar gezinme çubuğu; her sayfanın tek bir işi var; yoğun listelerde rahat satır yüksekliği.
- **Windows 11 (Fluent):** sistem yazı tipi, pencere davranışı, klavye kısayolları, odak görünürlüğü.

**Düzen ilkesi:** Her şey tek ekranda değil. Her sayfanın bir işi var. Sayfalar: **Sıralama**, **KJ Arama**, **Depo**, **Bülten Planı**, **Ayarlar**.

## Token'lar (yalnız bunlar kullanılır; `crates/kaje-app/ui/theme.slint` içinde `Theme` global'i)

### Yazı
- Aile: `Segoe UI Variable` (Windows), yedek `Segoe UI`, macOS'ta sistem yazı tipi. Türkçe karakterlerin hepsi desteklenmeli.
- Ölçek (px): `caption 12`, `body 14`, `body-strong 14/600`, `title 18/600`, `display 24/600`. **En fazla 4 stil** bir ekranda.
- KJ metni ve XML: `Cascadia Mono` (yedek `Consolas`, macOS `Menlo`), 13 px.

### Boşluk
4 px tabanlı ölçek: `4, 8, 12, 16, 24, 32, 48`. Başka değer yok.

### Renk (açık / koyu)
| Ad | Açık | Koyu | Kullanım |
|---|---|---|---|
| `bg` | `#FFFFFF` | `#09090B` | Pencere zemini |
| `surface` | `#F4F4F5` | `#18181B` | Gezinme çubuğu, ikincil alanlar |
| `border` | `#E4E4E7` | `#27272A` | 1 px ayraçlar, giriş kenarları |
| `text` | `#09090B` | `#FAFAFA` | Ana metin |
| `text-muted` | `#52525B` | `#A1A1AA` | İkincil metin (kontrast ≥ 4.5:1) |
| `primary` | `#18181B` | `#FAFAFA` | Birincil düğme zemini (üzerindeki metin `bg`) |
| `accent` | `#2563EB` | `#3B82F6` | Seçili öğe, odak halkası, bağlantı. Tek vurgu rengi. |
| `success` | `#15803D` | `#22C55E` | Eşleşti, aktarıldı |
| `warning` | `#B45309` | `#F59E0B` | Bülten/tarih uyarısı, benzer eşleşme (kontrol et) |
| `danger` | `#B91C1C` | `#EF4444` | Eksik KJ, hata, silme |

Durum renkleri **yalnız durum** için. Dekoratif renk yok.

### Biçim
- Yarıçap: `radius-sm 4`, `radius 6`. Başka değer yok.
- Yükseklik (gölge): yalnız açılır pencere/menü için tek seviye. Kartlarda gölge yok.
- Hareket: `120 ms` (hover/focus), `180 ms` (panel açılışı). Azaltılmış hareket ayarında kapalı.
- Kontroller: yükseklik 32 px (yoğun), tıklama alanı en az 32×32 (masaüstü fare), odak halkası 2 px `accent`.

## Ekran planları

### Sıralama (ana sayfa)
- **Odak noktası:** XML çıktı sütunu ve onun durum başlığı ("23/23 satır aktarıldı" / "2 haber bulunamadı").
- **Birincil eylem:** `Kopyala` (XML'i panoya). Dosyaya yazma otomatiktir; başlıkta "Kaydedildi · 13:02 · C:\…\cikti.xml" görünür.
- Üst şerit: saat, **beklenen bülten** ("Sıradaki: 13:00 Günün İçinden"), yüklü sıralama dosyasının tanınan bülteni. Uyumsuzluk varsa `warning` renginde tek satırlık şerit. Engelleme yok.

```
┌────────┬───────────────────────────────────────────────────────────────────┐
│ Kaje   │ 12:32  Sıradaki: 13:00 Günün İçinden   Sıralama: 13 SIRALAMA ✓      │
│        ├───────────────┬────────────────┬────────────────┬──────────────────┤
│▸Sırala │ Haber dosyası │ KJ blokları    │ Sıralama       │ XML çıktı        │
│ KJ Ara │ [+ Dosya ekle]│ 23 haber · 64KJ│ [+ Dosya ekle] │ 23/23 aktarıldı  │
│ Depo   │ 04 ŞUBAT.docx │ ┌────────────┐ │ 1 EGE'DE GÖÇ…  │ <news>           │
│ Bülten │               │ │EGE'DE GÖÇ… │ │ 2 FAS'TA SEL…  │  <no>1</no> …    │
│ Ayarlar│               │ └────────────┘ │ 3 …  ⚠ benzer  │                  │
│        │               │                │ 4 …  ✕ eksik → │ [Kopyala]        │
└────────┴───────────────┴────────────────┴────────────────┴──────────────────┘
```
- Sıralama satırında eşleşen kelimeler vurgulanır. Eşleşme yoksa satır `danger`, tıklayınca **en yakın KJ önerileri** ve tek tuşla **tüm KJ listesi** açılır (yan panel). Manuel ÜST/ALT KJ girişi de buradan.
- Durumlar: boş (dosya ekleme yönlendirmesi), yükleniyor, bozuk dosya hatası (ne oldu + ne yapmalı), çok uzun başlık (tek satırda kesilir, tam metin ipucunda), 60+ satır.

### KJ Arama
- **Odak:** arama kutusu (sayfa açılınca odakta). **Birincil eylem:** sonuçtaki KJ'yi kopyala (Enter).
- Sonuç satırı: ÜST KJ (body-strong), ALT KJ (body), altında kaynak dosya + tarih (caption, muted). Eşleşen kelime vurgulu.

### Depo
- Sol: klasör ağacı (yerel / `\\sunucu\paylasim`). Sağ: dosya listesi + önizleme (PDF, görseller). Düzenleniyorsa "Şu anda X düzenliyor" rozeti. Silme: onay + çöp kutusu.

### Bülten Planı
- Haftanın 7 günü sekme; her gün bülten tablosu (ad, başlangıç, bitiş, takma adlar). Ayrı bölüm: tarihe özel istisnalar.

### Ayarlar
- Depo yolları, klasör düzeni şablonu, XML çıktı dosyası, XML etiket biçimi (`<news>` / `<NEWS>`), dolgu kelimeleri, tema.

## Yasaklar (bu proje)
- Kart içinde kart, dekoratif gölge, gradyan, cam efekti, parlama, emoji ikon.
- Her sütuna ayrı renkli başlık. Renk yalnız durum ve etkileşim için.
- Pazarlama dili, "Hoş geldiniz" ekranı, boş süslemeler. Metinler gerçek ve Türkçe, cümle düzeninde ("Dosya ekle", "Kopyala", "2 haber bulunamadı").
- Uyarıyı modal diyalogla göstermek (akışı keser). Uyarılar satır içi şerit.
- Eski web uygulamasının görünümünü kopyalamak.

## Erişilebilirlik tabanı
Klavyeyle tam kullanım (Tab sırası, Ctrl+O dosya ekle, Ctrl+Shift+C XML kopyala, Ctrl+K KJ Arama), görünür odak, metin kontrastı ≥ 4.5:1, sistem yazı ölçeklemesinde kırpılma yok.
