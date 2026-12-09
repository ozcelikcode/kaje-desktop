# 022 Raporu — KJ Arama Ekranı (Gerçek Durumlar ve Veri Arayüzü)

**Tarih:** 2026-12-09
**Çalışma alanı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-022`
**Hedef dizin:** `CARGO_TARGET_DIR=/tmp/kaje-target-022`

---

## 1. Değişen / Eklenen Dosyalar

- `crates/kaje-app/ui/pages/search_types.slint` *(yeni)* — `TextSpan` ve `SearchHit` veri sözleşmesi tipleri.
- `crates/kaje-app/ui/pages/search_page.slint` *(güncellendi)* — Sabit örnek veri kaldırıldı; tam veri sözleşmesi, 11 gerçek durum, `StyledText` tabanlı kelime kaydırmalı inline vurgu (`HighlightedSpans`), klavye kısayolları (`Enter`, `Ctrl+1`, `Ctrl+2`, `Ctrl+Enter`, `↑/↓`, `Esc`), satır içi ilerleme çubuğu, uyarı şeridi + atlanan dosyalar açılır listesi ve modal olmayan toast bildirimi eklendi.
- `crates/kaje-app/ui/app.slint` *(yalnız SearchPage bloğu + Arama özelliklerinin/tiplerinin dışa açılması + `Ctrl+K` odak tetikleyici)* — `TextSpan` ve `SearchHit` re-export, `SearchPage` özellik/geri çağrı köprülemesi ve `Ctrl+K` ile arama kutusuna odaklanma eklendi.
- `docs/agent-tasks/reports/022/data-{durum}-{tema}.json` *(22 dosya)* — 11 durum × açık/koyu `--load-data` JSON verileri.
- `docs/agent-tasks/reports/022/before-{durum}-{tema}.png` *(22 dosya)* — 1. tur ekran görüntüleri (1440×900).
- `docs/agent-tasks/reports/022/after-{durum}-{tema}.png` *(22 dosya)* — 2. tur (düzeltme sonrası) ekran görüntüleri (1440×900).

Dokunulmayan alanlar korundu: `ui/pages/{ranking,repo,schedule,settings}_*.slint`, `crates/kaje-app/src/**`, `crates/kaje-core/**`, `crates/kaje-platform/**`, `Cargo.*`, `docs/DESIGN.md`, `memory-bank/**`, `ui/theme.slint`.

---

## 2. Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-022 cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 38.94s` (0 uyarı, 0 hata) |
| `cargo clippy -p kaje-app -- -D warnings` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-022 cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 47.11s` (0 uyarı, 0 hata) |
| `cargo fmt --all --check` | **PASS** | `cargo fmt --all --check` → çıkış kodu `0` (`FMT_EXIT=0`) |
| `slint-viewer --check crates/kaje-app/ui/app.slint` | **PASS** | `slint-viewer --check crates/kaje-app/ui/app.slint` → çıkış kodu `0`, `search_page.slint` / `search_types.slint` / `app.slint` için 0 hata ve 0 uyarı (`NO_SLINT_ERRORS_OR_WARNINGS`) |
| `cargo test -p kaje-app` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-022 cargo test -p kaje-app` → `test result: ok. 18 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.51s` |
| Sözleşmedeki tüm tip/özellik/geri çağrı adları mevcut | **PASS** | Aşağıdaki Bölüm 3'te birebir listelenmiş ve `app.slint` + `search_page.slint` + `search_types.slint` içinde doğrulanmıştır |
| 11 durum × açık/koyu ekran görüntüsü, iki tur | **PASS** | 22 `before-*.png` + 22 `after-*.png` dosyası üretildi ve tamamı tek tek görsel olarak incelendi (Bölüm 4) |
| Bileşenlerde ham hex/piksel yok | **PASS** | `grep -En "#[0-9a-fA-F]{3,8}\|[1-9][0-9]*px" crates/kaje-app/ui/pages/search_page.slint crates/kaje-app/ui/pages/search_types.slint` → eşleşme yok (`NO_RAW_HEX_OR_PX`) |

---

## 3. Veri Sözleşmesi Listesi (Birebir Adlar)

### Tipler (`crates/kaje-app/ui/pages/search_types.slint`, `search_page.slint` ve `app.slint`'ten export)
- `struct TextSpan { text: string, hit: bool }`
- `struct SearchHit { upper-spans: [TextSpan], lower-spans: [TextSpan], has-lower: bool, heading: string, source-name: string, source-folder: string, date-label: string }`

### `SearchPage` ve `AppWindow` Özellikleri
- `in-out property <string> query`
- `in property <[SearchHit]> results`
- `in property <string> result-label`
- `in-out property <int> selected-index`
- `in property <string> index-summary`
- `in property <bool> indexing`
- `in property <float> index-progress`
- `in property <string> index-progress-label`
- `in property <string> index-warning`
- `in property <bool> index-empty`
- `in property <string> toast`
- `in property <[string]> skipped-files`
- `in-out property <bool> skipped-open` *(açılır listenin durumunu kontrol etmek ve `--load-data` ile göstermek için)*

### `SearchPage` ve `AppWindow` Geri Çağrıları
- `callback query-edited(string)`
- `callback copy-upper(int)`
- `callback copy-lower(int)`
- `callback copy-both(int)`
- `callback open-source(int)`
- `callback refresh-index()`
- `callback show-skipped()`

### Klavye Kısayolları ve Odak
- Sayfa açılınca `init => { root.focus-search(); }` ve herhangi bir sayfadan `Ctrl+K` ile `current-page = 1` + `search-focus-request += 1` arama kutusunu odaklar.
- Arama kutusu odaktayken `↑` / `↓` seçili satırı (`selected-index`) kaydırır.
- `Enter`: `has-lower` ise `copy-both(idx)`, değilse `copy-upper(idx)`.
- `Ctrl+1`: `copy-upper(idx)` (`SearchPage` içindeki `capture-key-pressed` ile `AppWindow` sayfa geçişinden önce yakalanır).
- `Ctrl+2`: `has-lower` ise `copy-lower(idx)`.
- `Ctrl+Enter`: `open-source(idx)`.
- `Esc`: `skipped-open` açıksa kapatır.
- Tüm satır düğmeleri (`ÜST`, `ALT`, `İkisi`, `Dosyaya git`) Tab ile ulaşılabilir; herhangi bir düğme odaklandığında veya satır seçili/hover olduğunda görünür olur.

---

## 4. Görsel Öz-İnceleme (2 Tur)

### Tur 1 (`before-*.png`) Bulguları ve Düzeltmeler
22 adet `before-*.png` görüntüsü (11 durum × açık/koyu) açılıp incelendi; aşağıdaki 5 sorun tespit edilip düzeltildi:

1. **Arama kutusu genişliği (kritik):** Üst `HorizontalLayout` üzerinde `alignment: start` bulunduğu için `search-field` (`horizontal-stretch: 1`) metin genişliğine daralıyordu (~50–85 px) ve yer tutucu metin görünmüyordu. `alignment: start` kaldırılıp `min-width: 0px` ile tam genişlik verildi; odak halkası ve yer tutucu metin netleştirildi.
2. **Atlanan dosyalar (`skipped`) yinelenen başlık/düğme ve kırpılan satır:** Uyarı şeridindeki `Gizle` düğmesinin hemen altında ikinci bir `Okunamayan dosyalar (7)` + `Gizle` satırı tekrarlanıyordu ve `ScrollView` yüksekliği dar kaldığı için 3. satır alttan kırpılıyordu; ayrıca `viewport-width` deprecation uyarısı veriyordu. Yinelenen iç başlık/düğme kaldırıldı, `content-width` kullanıldı ve `ScrollView` yüksekliği `min(Theme.space-48 * 4, skipped-list.preferred-height)` olarak ayarlanarak 7 dosyanın da kırpılmadan görünmesi sağlandı.
3. **Sonuç sayısı hiyerarşisi (`empty-query` ve `capped`):** `result-label` ile yanındaki yönlendirme metni aynı soluk renkte olduğu için `Son eklenen 10 KJ` ve `İlk 200 sonuç gösteriliyor` metinleri geri planda kalıyordu. `result-label` rengi `Theme.text` yapılarak 4 yazı stili sınırını aşmadan net hiyerarşi sağlandı.
4. **Tek metinli KJ kısayol ipucu (`no-lower`):** Seçili satırda alt KJ yokken (`has-lower: false`) üst sağdaki kısayol ipucu yine `Enter İkisi` ve `Ctrl+2 ALT` gösteriyordu. Seçili satırın `has-lower` durumuna göre `Enter ÜST` gösterilip `Ctrl+2 ALT` gizlendi.
5. **Uzun ÜST KJ çok satırlı doğrulaması (`long-text`):** 1. turda ilk satırın ÜST KJ'si 1440 px genişlikte tek satıra sığıyordu; 150+ karakterlik gerçekçi ÜST KJ ile hem ÜST hem ALT KJ'nin satır kaydırma ve kırpılmasız yerleşimi 2. turda doğrulandı.

### Tur 2 (`after-*.png`) İncelemesi
22 adet `after-*.png` görüntüsü tekrar açılıp kontrol edildi:
- İlk çekimde `after-skipped-*.png` içinde 6. satırın altında 7. satırın ikonundan 1 px taşma fark edildi; `ScrollView` üst sınırı `Theme.space-48 * 3` → `Theme.space-48 * 4` yapılarak yeniden çekildi ve 7 öğenin tamamının kırpılmasız oturduğu doğrulandı.
- Tüm 11 durumda açık ve koyu temada odak noktası (arama kutusu + sonuç listesi), sol hizalama (`Theme.space-24`), 4 px boşluk ölçeği, ≤ 4 yazı stili, kontrast (≥ 4.5:1), kırpılmasız metin kaydırma ve yasak öğelerin yokluğu doğrulandı.

### Ekran Görüntüsü Yolları (11 Durum × Açık/Koyu × 2 Tur)

| Durum | Tur 1 (Açık / Koyu) | Tur 2 (Açık / Koyu) |
|---|---|---|
| `first-scan` | `docs/agent-tasks/reports/022/before-first-scan-light.png` / `before-first-scan-dark.png` | `docs/agent-tasks/reports/022/after-first-scan-light.png` / `after-first-scan-dark.png` |
| `empty-query` | `docs/agent-tasks/reports/022/before-empty-query-light.png` / `before-empty-query-dark.png` | `docs/agent-tasks/reports/022/after-empty-query-light.png` / `after-empty-query-dark.png` |
| `results` | `docs/agent-tasks/reports/022/before-results-light.png` / `before-results-dark.png` | `docs/agent-tasks/reports/022/after-results-light.png` / `after-results-dark.png` |
| `no-lower` | `docs/agent-tasks/reports/022/before-no-lower-light.png` / `before-no-lower-dark.png` | `docs/agent-tasks/reports/022/after-no-lower-light.png` / `after-no-lower-dark.png` |
| `no-results` | `docs/agent-tasks/reports/022/before-no-results-light.png` / `before-no-results-dark.png` | `docs/agent-tasks/reports/022/after-no-results-light.png` / `after-no-results-dark.png` |
| `capped` | `docs/agent-tasks/reports/022/before-capped-light.png` / `before-capped-dark.png` | `docs/agent-tasks/reports/022/after-capped-light.png` / `after-capped-dark.png` |
| `unreachable` | `docs/agent-tasks/reports/022/before-unreachable-light.png` / `before-unreachable-dark.png` | `docs/agent-tasks/reports/022/after-unreachable-light.png` / `after-unreachable-dark.png` |
| `skipped` | `docs/agent-tasks/reports/022/before-skipped-light.png` / `before-skipped-dark.png` | `docs/agent-tasks/reports/022/after-skipped-light.png` / `after-skipped-dark.png` |
| `index-empty` | `docs/agent-tasks/reports/022/before-index-empty-light.png` / `before-index-empty-dark.png` | `docs/agent-tasks/reports/022/after-index-empty-light.png` / `after-index-empty-dark.png` |
| `copied` | `docs/agent-tasks/reports/022/before-copied-light.png` / `before-copied-dark.png` | `docs/agent-tasks/reports/022/after-copied-light.png` / `after-copied-dark.png` |
| `long-text` | `docs/agent-tasks/reports/022/before-long-text-light.png` / `before-long-text-dark.png` | `docs/agent-tasks/reports/022/after-long-text-light.png` / `after-long-text-dark.png` |

---

## 5. Atlananlar ve Açık Riskler

- **Atlanan test:** `repo::tests::renders_pdf_and_changes_pages_with_real_library` mevcut test paketinde `#[ignore]` (`KAJE_PDFIUM_PATH` ile gerçek PDFium kütüphanesi gerektirdiği için); bu görevin kapsamında değildir.
- **Canlı klavye/etkileşim testi:** Bu görev yalnız `.slint` ekranını ve sözleşmesini kapsar; Rust tarafı bağlaması (görev 026) tamamlandığında `Ctrl+1` / `Ctrl+2` / `Ctrl+Enter` / `Ctrl+K` / `↑/↓` ve `Toast` 2 sn zamanlayıcısı canlı pencere üzerinde doğrulanmalıdır.
- **`HighlightedSpans` span sınırı:** `StyledText` + `@markdown` derleme zamanı şablonu satır başına en fazla **20 `TextSpan`** destekler (tek KJ satırında en fazla ~10 ayrı vurgulanan parça). Rust tarafı (026) tek satırda 20'den fazla parça üretiyorsa sondaki parçaları birleştirerek 20'de sınırlamalıdır.
- **Çok uzun listelerde `ListView` otomatik kaydırma:** `↑/↓` tuşlarıyla `selected-index` değiştiğinde `ListView` görünümünü seçili satıra otomatik kaydırma Slint 1.19 `ListView` üzerinde yerleşik değildir; 026 bağlamasında veya gerekirse `viewport-y` hesabıyla geliştirilebilir.
