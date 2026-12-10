# 033 — Arayüz Disiplini Raporu

**Görev:** `docs/agent-tasks/033-ui-discipline.md`
**Tarih:** 2026-12-10
**Kapsam:** Yalnız `crates/kaje-app/ui/**` (Rust kaynak dosyalarına, `kaje-core`, `kaje-platform`, `Cargo.*`, `memory-bank` dosyalarına dokunulmadı; durum değiştiren git komutu çalıştırılmadı).

---

## 1. Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| Sıralama'da tek üst çubuk, tek "Dosya ekle", toplanmış uyarılar, menüye taşınmış otomasyon, sağ altta bildirim | **PASS** | `crates/kaje-app/ui/pages/ranking_page.slint` + `app.slint`; doğrulanan görüntüler: `docs/agent-tasks/reports/033/after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1093x614-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1920x1080-light.png`, `after-ranking-uyarilar-acik-1280x720-light.png`, `after-ranking-otomatik-menu-acik-1280x720-light.png`, `after-ranking-bos-1280x720-light.png`, `after-ranking-bildirim-1280x720-light.png`. |
| Disiplin listesi (8 kural) her sayfada uygulanmış | **PASS** | Aşağıda Bölüm 3'te 6 sayfa ve ortak bileşenler için tek tek tespit + düzeltme listesi; `grep` ile sıfır ham renk/piksel değeri (`CLEAN_TOKENS`) ve sıfır `weight-medium` / `font-display` kullanımı doğrulandı; 1280×720 ve 1920×1080 görüntüleriyle görsel denetim yapıldı. |
| `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `cargo test -p kaje-app`, `slint-viewer --check` temiz | **PASS** | `slint-viewer --check crates/kaje-app/ui/app.slint` ve `gallery.slint`: 0 hata / 0 uyarı (`APP_SLINT_OK`, `GALLERY_SLINT_OK`). `CARGO_TARGET_DIR=/tmp/kaje-target-033 cargo build -p kaje-app`: çıkış 0. `cargo clippy -p kaje-app -- -D warnings`: çıkış 0. `cargo fmt --all --check`: çıkış 0. `cargo test -p kaje-app`: **46 passed, 0 failed, 5 ignored**. Geçici `/tmp/kaje-target-033` silindi (`TARGET_DIR_DELETED`). |

---

## 2. Önce / Sonra Karşılaştırması (Sıralama — 1280×720)

Mevcut durumun başlangıç görüntüsü (`before-ranking-dolu-1280x720.png`, karşılaştırma için incelenip kural gereği sonunda silindi) ile yeni durum (`docs/agent-tasks/reports/033/after-ranking-dolu-1280x720-light.png`) arasındaki farklar:

- **Üst yoğunluk (5 şerit → 1 üst çubuk + 1 koşullu uyarı satırı):** Önceden saat/sıradaki çubuğu (52 px) + otomasyon araç çubuğu (52 px) + üst üste tam genişlik uyarı kutuları (~130 px) + sütun başlıkları (52 px) + sütun alt araç çubukları (52 px) toplam ~340 px dikey alan yiyordu (ekranın neredeyse yarısı). Yeni düzende tek 52 px üst çubuk (`18:45  Sıradaki 19:00 Ana Haber | 19 ANA HABER SIRALAMA.docx  Uyumlu ✓  [Yeniden sırala] [• Otomatik ▾] [⋯]`), yalnız uyarı varken 40 px tek satırlık toplanmış uyarı şeridi (`⚠ 2 uyarı ... Göster ▾`) ve tüm sütunlarda tek 52 px hizalı başlık satırı var (~144 px toplam, uyarısız 104 px). Sıralama listesi aynı pencerede 10 satır yerine 15+ satır gösteriyor.
- **Tek "Dosya ekle":** Sıralama sütun başlığındaki ikinci `Dosya ekle` düğmesi kaldırıldı. Tek `Dosya ekle` düğmesi Dosyalar sütununun altında (boş durumda ise Dosyalar `EmptyState`'inde) yer alıyor; sıralama dosyası sürükle-bırakla ya da `⋯ → Sıralama dosyası seç…` ile seçiliyor.
- **Otomasyon ve diğer işlemler menüde:** Ayrı otomasyon araç çubuğu kaldırıldı. İki anahtar (`Dosya değişince otomatik sırala`, `Saate göre otomatik sırala`) ve `auto-schedule-status` metni `Otomatik ▾` açılır menüsüne taşındı (herhangi biri açıkken düğmede `Theme.accent` nokta). `Sıfırla` ve `Sıralama dosyası seç…` eylemleri `⋯` menüsüne alındı. Her iki menü de klavye (Enter/Space/DownArrow/Esc) ve dış tıklama ile kapanıyor.
- **Toplanmış uyarılar:** Tüm `banners` öğeleri ve varsa karışma özeti tek satırda en ciddi tonda (`danger` > `warning` > `info`) özetleniyor; tıklanınca altında 1 px ayraçlı düz satırlar halinde açılıyor (`after-ranking-uyarilar-acik-1280x720-light.png`). Her uyarı kendi `X` düğmesiyle `dismiss-banner(text)` çağırıyor; karışma satırı `Bloğa git` ile ilgili bloğa kaydırıyor.
- **Sakin rozetler & XML sütunu:** XML sütun başlığındaki renkli `1 eksik` / `1 benzer` rozetleri tek satır sade özet metnine (`1 eksik / 1 benzer`) dönüştürüldü; tek birincil düğme `Kopyala` sağa alındı. DSF satırlarındaki tam satır mavi dolgu kaldırıldı; DSF yalnız küçük `Badge` ile belirtiliyor; KJ bloklarındaki `#1` kutu rozeti düz ikincil metne dönüştürüldü; karışma kutusundaki iç-içe kart kenarlığı kaldırılıp yalnız 2 px sol durum çizgisine indirildi. XML alanında `ScrollView` yatay kaydırmalı (`content-width` + `horizontal-scrollbar-policy: as-needed`) yapılarak satır kırpılması giderildi; alt şeritte `Kaydedildi 18:45` ve dosya yolu tek satırda birleştirildi.
- **Bildirim konumu:** Ortada sütunların üstüne binen yüzer toast kaldırıldı; sağ altta sütun alanının altında sabit şeride alındı (`after-ranking-bildirim-1280x720-light.png`), içeriğin tek pikseline binmiyor (Rust tarafındaki 4 sn zamanlayıcı korundu).

---

## 3. Tüm Sayfalarda Disiplin Denetimi (Sayfa Başına Bulunan → Düzeltilen)

### Ortak Bileşenler & Token'lar
- `theme.slint`: Açılır menü genişlikleri token'a bağlandı (`menu-width: 340px`, `overflow-menu-width: 224px`). Tüm sayfalarda sıfır ham renk ve sıfır ham piksel değeri doğrulandı.
- `components/icons.slint`: `⋯` menüsü için geometrik `more-horizontal` çizgi/nokta ikonu eklendi (emoji/unicode yok).
- `components/badge.slint`: Tüm sayfalarda tek boyut (`height: Theme.space-24`, tek tip `font-caption` regular) sabitlendi.
- `components/button.slint`, `banner.slint`, `section_header.slint`, `switch_row.slint`, `text_input.slint`: 5. metin ağırlığı olan `weight-medium` kaldırılarak kesin 4 metin stiline (`title` 20/600, `body-strong` 15/600, `body` 15/400 [+ mono 14/400], `caption` 13/400) indirildi.
- `components/empty_state.slint`: İkon etrafındaki gereksiz çerçeveli kutu kaldırıldı; tüm sayfalarda aynı `ikon + tek cümle + tek eylem` düzeni sağlandı.
- `components/side_nav.slint`: Üst "Kaje Desktop" başlık bölgesi `Theme.header-height` (52 px) ve alt 1 px ayraç ile tüm 6 sayfanın başlık çizgisiyle birebir hizalandı.

### Sayfa 1 — Sıralama (`pages/ranking_page.slint`, `app.slint`)
- **Bulunanlar:** 5 yatay üst şerit, çift `Dosya ekle`, açık duran otomasyon çubuğu, üst üste tam genişlik banner kutuları, XML sütununda kırpılan metin ve çift renkli özet rozeti, DSF satırlarında seçili gibi görünen mavi arka plan, KJ bloğu içinde kart-içinde-kart karışma kutusu, içeriğin ortasına binen toast.
- **Düzeltilenler:** Yukarıdaki Bölüm 2'de listelenen tüm maddeler uygulandı; 1093×614'te sıfır kırpılma doğrulandı; `Esc` tuşu sırasıyla açık menü → uyarı listesi → tüm bloklar → yan paneli kapatacak şekilde `app.slint` ve `ranking_page.slint`'e eklendi.

### Sayfa 2 — KJ Arama (`pages/search_page.slint`)
- **Bulunanlar:** Başlık, indeks özeti, kaynak özeti, arama kutusu, ilerleme çubuğu, uyarı ve klavye kısayolları tek değişken yükseklikli büyük başlık bloğunda toplanmıştı; arama kutusu ile sonuç satırlarının sol kenar boşluğu farklıydı (`16 px` vs `24 px`); sayfada görsel olarak belirgin tek birincil düğme yoktu; toast sonuç listesinin üstüne biniyordu; `weight-medium` vardı.
- **Düzeltilenler:** Tüm sayfalarla birebir aynı 52 px tam genişlik sayfa başlığı + altında tek 52 px arama araç satırı (`search-field` + sonuç sayısı) oluşturuldu; seçili sonuç satırının varsayılan kopyalama düğmesi (`İkisi` veya `ÜST`) sayfanın tek birincil (`primary`) düğmesi yapıldı; klavye kısayolları ve sağ alttaki kopyalandı bildirimi 40 px alt durum şeridine alındı (içeriğe binmiyor); satır yatay boşluğu `Theme.space-16` ile arama kutusuyla hizalandı; `weight-medium` temizlendi.

### Sayfa 3 — Depo (`pages/repo_page.slint`)
- **Bulunanlar:** Sayfanın birleşik başlık şeridi yoktu; orta sütunda ekmek kırıntısı + araç çubuğu + tablo başlığı olmak üzere 3 üst üste şerit vardı; dar orta sütunda `Klasör ekle` ve `Yeni klasör` etiketleri kaybolup yalnız ikona düşüyordu; önizleme boş/desteklenmeyen durumlarda `EmptyState`'ten farklı çerçeveli 48 px ikon kutuları ve 12 yerde `weight-medium` vardı.
- **Düzeltilenler:** Tüm sayfalarla aynı 52 px tam genişlik sayfa başlığı eklendi (`Depo | Ekmek kırıntısı` + sağda `Yeniden adlandır`/`Sil`/`Yenile`/`Yeni klasör`/`Klasör ekle` + tek birincil `Dosya ekle`); 3 sütunun alt başlıkları 40 px (`Theme.row-height`) tek yatay çizgide hizalandı; orta sütun 104 px dikey alan kazandı; çerçeveli ikon kutuları ve tüm `weight-medium` / kalın caption'lar temizlendi.

### Sayfa 4 — Bülten Planı (`pages/schedule_page.slint`)
- **Bulunanlar:** `Kaydet` / `Vazgeç` / durum satırı Ayarlar'dan farklı olarak sayfa altında ayrı sabit şeritteydi; üst başlık ~115 px'ti; "Bugün" etiketi `Badge` bileşeni yerine düz mavi metindi; tablo başlıklarında kalın caption (`weight-semibold`) vardı.
- **Düzeltilenler:** Ayarlar ve diğer sayfalarla tutarlı 52 px tam genişlik sayfa başlığına taşındı (`Bülten Planı` + durum + `Varsayılanlara dön` + `Vazgeç` + tek birincil `Kaydet`); alttaki yinelenen eylem çubuğu kaldırıldı; başlığın hemen altına tek 52 px 7 gün sekme araç satırı kondu; "Bugün" ortak `Badge` bileşenine çevrildi; tablo başlıkları `caption` regular'a indirildi.

### Sayfa 5 — Ayarlar (`pages/settings_page.slint`)
- **Bulunanlar:** Başlık bölgesi ~76 px'ti ve 1280 px'te başlık metni sola yaslanmak yerine ortada boşluk bırakıyordu; `font-body` `weight-medium` ve `font-caption` `weight-semibold` ile 6 farklı metin stili oluşuyordu; `Kaydet` düğmesi değişiklik yokken ikincil görünüyordu; "Örnek yol" satırında ek dış kenarlık vardı.
- **Düzeltilenler:** 52 px tam genişlik sayfa başlığına geçirildi (sol gezinme çizgisiyle kesintisiz); `Kaydet` tek birincil (`primary`) düğme olarak sabitlendi; tüm `weight-medium` alan etiketleri `body` regular, kalın caption'lar `caption` regular yapıldı (≤ 4 metin stili); "Örnek yol" çerçevesiz düz `Theme.surface` şeridine sadeleştirildi.

### Sayfa 6 — Bilgi (`pages/info_page.slint`)
- **Bulunanlar:** Başlık bölgesi ~76 px'ti ve ortada başlıyordu; sürüm başlığında 5. metin stili olan `font-display` (26 px), ekip ve bağlantılarda `weight-medium` kullanılıyordu.
- **Düzeltilenler:** 52 px tam genişlik sayfa başlığına geçirildi; `font-display` kaldırılıp `font-title` kullanıldı; `weight-medium` kaldırılarak ≤ 4 metin stiline indirildi.

---

## 4. Görsel Öz-Denetim Döngüsü (2 Tur)

### Tur 1'de tespit edilen ve Tur 2'de düzeltilen sorunlar
1. **Açılır menü yüksekliği (`after-ranking-otomatik-menu-acik-1280x720-light.png`):** `workspace` içindeki açılır menü `Rectangle`'larında açık `height` olmadığı için pencere boyuna uzanıyordu → `height: auto-menu-body.preferred-height` / `more-menu-body.preferred-height` ve `Theme.menu-width: 340px` ile düzeltildi.
2. **1920×1080'de kırık başlık çizgisi (tüm 6 sayfa):** 52 px sayfa başlığı `workspace-max-width` (1440 px) içine gömülü olduğundan sol gezinme çubuğunun `y = 52 px` çizgisiyle arasında 138 px boşluk oluşuyordu → tüm 6 sayfada 52 px sayfa başlığı tam genişliğe çıkarılarak `SideNav` başlığıyla tek kesintisiz yatay çizgi elde edildi (gövdeler okunabilir genişlik sınırını korudu).
3. **XML sütunu alt kaydırma boşluğu:** Yatay kaydırma çubuğu son satıra yaklaşıyordu → `col-xml-w` oranı `0.27 → 0.29` yapıldı ve `content-height` / `content-width` alt/sağ boşluğu `Theme.space-48`'e çıkarıldı.
4. **Sıralama bildirim şeridi çift kenarlık (`after-ranking-bildirim-1280x720-light.png`):** Alt şerit içinde ikinci kenarlıklı kapsül vardı → tek 40 px `Theme.surface` alt şeritte sağa yaslı ikon + metne sadeleştirildi (`SearchPage` ile aynı kalıp).
5. **KJ Arama sol hiza farkı (`after-search-1280x720-light.png`):** Arama kutusu (`space-16`) ile sonuç satırları (`space-24`) 8 px kayıktı → `SearchResultRow` yatay dolgusu `Theme.space-16` yapılarak tek dikey hizaya oturtuldu.
6. **Tur 2 ara kontrolünde yakalanan kapatma parantezi / yükseklik döngüsü:** Tam genişlik başlık dönüşümünde `ranking_page.slint`'te bir fazla kapatma parantezi üst çubuğu gizliyordu ve `repo_page.slint`'te `height: parent.height` bağlama döngüsü veriyordu → her ikisi düzeltilip `slint-viewer --check` temiz alındı ve tüm 18 ekran görüntüsü yeniden çekilip tek tek açılarak doğrulandı.

---

## 5. Değişen Dosyalar ve Ekran Görüntüleri

### Değiştirilen UI dosyaları (`crates/kaje-app/ui/**`)
- `crates/kaje-app/ui/theme.slint`
- `crates/kaje-app/ui/app.slint`
- `crates/kaje-app/ui/components/badge.slint`
- `crates/kaje-app/ui/components/banner.slint`
- `crates/kaje-app/ui/components/button.slint`
- `crates/kaje-app/ui/components/empty_state.slint`
- `crates/kaje-app/ui/components/icons.slint`
- `crates/kaje-app/ui/components/section_header.slint`
- `crates/kaje-app/ui/components/side_nav.slint`
- `crates/kaje-app/ui/components/switch_row.slint`
- `crates/kaje-app/ui/components/text_input.slint`
- `crates/kaje-app/ui/pages/ranking_page.slint`
- `crates/kaje-app/ui/pages/search_page.slint`
- `crates/kaje-app/ui/pages/repo_page.slint`
- `crates/kaje-app/ui/pages/schedule_page.slint`
- `crates/kaje-app/ui/pages/settings_page.slint`
- `crates/kaje-app/ui/pages/info_page.slint`

### Ekran görüntüleri ve JSON verileri (`docs/agent-tasks/reports/033/`)
- Sıralama: `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1920x1080-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1093x614-light.png`, `after-ranking-uyarilar-acik-1280x720-light.png`, `after-ranking-otomatik-menu-acik-1280x720-light.png`, `after-ranking-bos-1280x720-light.png`, `after-ranking-bildirim-1280x720-light.png`
- KJ Arama: `after-search-1280x720-light.png`, `after-search-1920x1080-light.png`
- Depo: `after-repo-1280x720-light.png`, `after-repo-1920x1080-light.png`
- Bülten Planı: `after-schedule-1280x720-light.png`, `after-schedule-1920x1080-light.png`
- Ayarlar: `after-settings-1280x720-light.png`, `after-settings-1920x1080-light.png`
- Bilgi: `after-info-1280x720-light.png`, `after-info-1920x1080-light.png`
- JSON dosyaları: `data-ranking-dolu-light.json`, `data-ranking-dolu-dark.json`, `data-ranking-uyarilar-acik-light.json`, `data-ranking-otomatik-menu-acik-light.json`, `data-ranking-bos-light.json`, `data-ranking-bildirim-light.json`, `data-settings-light.json`

## 6. Açık Kalan Riskler
- Windows 11 gerçek DPI ölçekleme (%125 / %150) ve sistem yazı tipi (`Segoe UI Variable` / `Cascadia Mono`) ile canlı etkileşim (açılır menülerde Tab sırası, F5, Esc, yatay XML kaydırma) macOS headless `slint-viewer` ortamında yalnızca düzen ve boyut açısından doğrulanabildi; Windows üzerinde kısa bir elle doğrulama önerilir.
