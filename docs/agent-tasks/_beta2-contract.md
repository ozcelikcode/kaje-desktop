## Beta.2 ortak arayüz sözleşmesi (030 GPT, 031 Neon, 032 Opus — adları aynen kullan)

**Kök `AppWindow` (app.slint) — Sıralama otomasyonu:**
- `callback resort-now()` — elle "Yeniden sırala": yüklü bütün haber ve sıralama dosyalarını diskten yeniden okur, yeniden eşleştirir.
- `in-out property <bool> auto-resort` + `callback auto-resort-toggled(bool)` — "Dosya değişince otomatik sırala".
- `in-out property <bool> auto-schedule` + `callback auto-schedule-toggled(bool)` — "Saate göre otomatik sırala" (bülten başlamadan N dk önce ortak alandan dosyaları alır, XML'i yazar).
- `in property <string> auto-schedule-status` — ör. "Ana Haber için 18:45'te otomatik sıralanacak", "13 SIRALAMA dosyası bekleniyor", "Otomatik sıralandı 12:45 (Günün İçinden)".
- `in property <string> ranking-toast` — bilgi bildirimi ("Sıralama güncellendi: 04 ŞUBAT 2026.docx değişti, 2 satır değişti."); Rust 4 sn sonra temizler. Modal değil.
- `NewsFile` yapısına `dsf: bool` alanı (DSF dosyası farklı vurgulanır).

**Ayarlar (`SettingsPage`):** `in-out property <string> auto-lead-minutes` (varsayılan "15") + `in property <string> auto-lead-error`; `in property <[string]> auto-root-choices` + `in-out property <int> auto-root-index` (otomatik sıralamanın dosya alacağı depo kökü; varsayılan ilk ağ kökü).

**KJ Arama (`SearchPage`):** `in property <string> source-summary` (köşede küçük: "Kaynak: Yerel Depo (C:\…), Ağ deposu (\\sunucu\paylasim)"); `in property <string> scan-detail` (boş indekste: "12 dosya tarandı, hiçbirinde KJ bulunamadı."); sorgu boşken `results` TÜM KJ listesini taşır ve `result-label` "Tüm KJ'ler (12.480)" olur. `indexing` true iken her zaman ince ilerleme çubuğu (ilk taramada değil yalnız).

**Depo önizleme (`RepoPage`):** `preview-kind` yeni değer `document`; `struct PreviewLine { text: string, is-kj: bool, is-heading: bool }`, `in property <[PreviewLine]> preview-lines` — `.docx` ve `.txt` için salt okunur **içerik** önizlemesi (dosya bilgi kartı değil). PDF: sayfa görüntüsü içerik olarak büyük gösterilir. Diğer türler: mevcut bilgi kartı.

**Bilgi sayfası (yeni, gezinmede 6. öğe "Bilgi", `current-page == 5`):** `in property <string> version-label`, `callback open-url(string)`, `callback open-licenses()`. Ayarlar'daki Hakkında bölümü buraya taşınır.
