# 031 — Beta.2 Arayüz Raporu

**Tarih:** 2026-12-10
**Worktree:** `/Users/ozcelik/dev/pro-cg/kaje-wt-031`
**Hedef:** Oran/ölçek (Windows %125/%150 + 1920×1080), Bilgi sayfası, DSF vurgusu, sıralama otomasyonu kontrolleri, KJ Arama geliştirmeleri ve Depo içerik önizlemesi (`document` + tam alan PDF).

---

## Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `slint-viewer --check crates/kaje-app/ui/app.slint` temiz | **PASS** | `slint-viewer --check crates/kaje-app/ui/app.slint 2>&1 \| grep -E "^(warning\|error):"` → `0` uyarı, `0` hata (`CLEAN`). |
| `cargo build -p kaje-app` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-031 cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 30.87s`. |
| `cargo clippy -p kaje-app -- -D warnings` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-031 cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 19.52s` (0 uyarı). |
| `cargo fmt --all --check` | **PASS** | `cargo fmt --all --check` → çıkış kodu `0` (`CLEAN`). |
| `cargo test -p kaje-app` | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-031 cargo test -p kaje-app` → `test result: ok. 32 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.85s`. |
| 1093×614'te yatay taşma/kırpılma yok; 1920×1080'de kenardan kenara yayılmıyor | **PASS** | 64/64 `after-*.png` görüntüsü 4 boyutta (`1093x614`, `1280x720`, `1440x900`, `1920x1080`) üretildi ve görsel olarak incelendi (bkz. Görsel Öz-Eleştiri Tur 1–2). |
| Beta.2 sözleşmesindeki tüm adlar mevcut | **PASS** | Aşağıdaki Sözleşme Doğrulama Listesi'nde dosya bazlı doğrulandı. |
| `theme.slint` dışında ham hex renk ve ham piksel yok | **PASS** | `grep -rnE "#[0-9A-Fa-f]{3,8}" crates/kaje-app/ui/ --exclude="theme.slint"` → `NO_RAW_HEX`; `grep -rnE "[^0-9a-zA-Z_][1-9][0-9]*px" crates/kaje-app/ui/ --exclude="theme.slint" \| grep -v "//"` → `NO_RAW_PX`. |
| `/tmp/kaje-target-031` temizlendi | **PASS** | `rm -rf /tmp/kaje-target-031 && test ! -e /tmp/kaje-target-031` → `TARGET_DIR_DELETED`. |

---

## Değişen ve Eklenen Dosyalar

- `crates/kaje-app/ui/theme.slint`: Pencere ölçüleri (`min-window-width: 1024px`, `min-window-height: 640px`, `default-window-width: 1280px`, `default-window-height: 800px`), bir kademe büyütülmüş yazı ölçeği (`font-caption: 13px`, `font-mono: 14px`, `font-body: 15px`, `font-title: 20px`, `font-display: 26px`), orantılı 4 px kontrol/satır yükseklikleri (`control-height: 36px`, `row-height: 40px`, `header-height: 52px`), en fazla içerik genişlikleri (`form-max-width: 760px`, `list-max-width: 1200px`, `workspace-max-width: 1440px`) ve kırılım/sütun token'ları.
- `crates/kaje-app/ui/components/side_nav.slint`: 6. gezinme öğesi `"Bilgi"` (`icon: "info"`, `Ctrl+6`, `current-page == 5`) ve dar pencerelerde kısayol etiketlerini gizleyen `compact` modu (`156px` / `204px`).
- `crates/kaje-app/ui/components/list_row.slint`: DSF vurgusu için `"accent"` durum tonu (`Theme.accent` 2 px sol şerit + `Theme.accent-soft` zemin).
- `crates/kaje-app/ui/components/select.slint`: İndeks bazlı seçim için `callback selected-index(int)` eklendi (mevcut `selected(string)` korundu).
- `crates/kaje-app/ui/components/switch_row.slint`: Araç çubuğu için kompakt, ≥36 px hedefli, odak halkalı `InlineSwitch` bileşeni eklendi.
- `crates/kaje-app/ui/pages/info_page.slint` *(yeni)*: Bilgi sayfası (`version-label`, `open-url`, `open-licenses`), yapımcı (`ozcelikstudio`), tıklanabilir `ozcelikstudio.com` ve `support@ozcelikstudio.com` bağlantıları, 5 kişilik Ekip listesi, `"Üçüncü taraf lisansları"` düğmesi ve `AboutSlint` atfı.
- `crates/kaje-app/ui/pages/settings_page.slint`: `form-max-width` (760 px) ortalanmış düzen, `"Otomatik sıralama"` bölümü (`auto-lead-minutes`, `auto-lead-error`, `auto-root-choices`, `auto-root-index`), Hakkında bölümünün Bilgi sayfasına taşınması (`Ayar klasörünü aç` korundu).
- `crates/kaje-app/ui/pages/ranking_types.slint`: `NewsFile` yapısına `dsf: bool` eklendi.
- `crates/kaje-app/ui/pages/ranking_page.slint`: DSF dosya ve KJ bloğu vurgusu (yalnız `accent` token'ları), otomasyon araç çubuğu (`Yeniden sırala` / `F5`, `Dosya değişince otomatik sırala`, `Saate göre otomatik sırala`, `auto-schedule-status`), sayfa altı `ranking-toast` bildirimi, orantılı 4 sütun (Sıralama sütunu öncelikli `1.45` stretch, `workspace-max-width` ile 1920'de ortalanmış) ve daraltılabilir yan panel.
- `crates/kaje-app/ui/pages/search_page.slint`: `list-max-width` (1200 px) ortalanmış düzen, sağ üst köşede `source-summary` (+ uzun metinde ipucu), `indexing` açıkken her zaman ince ilerleme çubuğu + `index-progress-label`, sorgu boşken tüm KJ listesi (`ListView`) + `result-label`, boş indekste `scan-detail`.
- `crates/kaje-app/ui/pages/repo_types.slint`: `PreviewLine { text: string, is-kj: bool, is-heading: bool }` eklendi.
- `crates/kaje-app/ui/pages/repo_page.slint`: `workspace-max-width` (1440 px) ortalanmış ve dar ekrana uyumlu 3 sütun, `preview-kind == "document"` salt okunur `.docx`/`.txt` içerik önizlemesi (başlıklar güçlü, KJ satırları mono + 2 px sol `accent` işareti, `"Düzenle"` düğmesi `open-entry` ile düzenleme moduna geçer), tam alanı dolduran PDF sayfa önizlemesi + altta kompakt sayfa geçişi.
- `crates/kaje-app/ui/pages/schedule_page.slint`: `list-max-width` (1200 px) ortalanmış başlık, gövde ve alt eylem çubuğu; dar ekranda sıkı 7 gün sekme dolgusuna geçiş.
- `crates/kaje-app/ui/app.slint`: Tüm Beta.2 sözleşme özellikleri, geri çağrıları, `PreviewLine` dışa aktarımı, `InfoPage` (`current-page == 5`), `Ctrl+6` ve `F5` klavye kısayolları, bağlama döngüsüz `SideNav` yerleşimi.
- `crates/kaje-app/src/ranking_view.rs` *(minimal derleme düzeltmesi)*: `NewsFile` yapısına `dsf: bool` eklendiği için 135. satıra yalnız derlemeyi sağlayan `dsf: false,` alanı eklendi (gerçek DSF eşlemesi görev 032'de yapılacak).

---

## Beta.2 Sözleşme Doğrulama Listesi

| Kapsam | Sözleşme Öğesi | Konum |
|---|---|---|
| `AppWindow` & `RankingPage` | `callback resort-now()` | `app.slint`, `ranking_page.slint` |
| `AppWindow` & `RankingPage` | `in-out property <bool> auto-resort` + `callback auto-resort-toggled(bool)` | `app.slint`, `ranking_page.slint` |
| `AppWindow` & `RankingPage` | `in-out property <bool> auto-schedule` + `callback auto-schedule-toggled(bool)` | `app.slint`, `ranking_page.slint` |
| `AppWindow` & `RankingPage` | `in property <string> auto-schedule-status` | `app.slint`, `ranking_page.slint` |
| `AppWindow` & `RankingPage` | `in property <string> ranking-toast` | `app.slint`, `ranking_page.slint` |
| `NewsFile` | `dsf: bool` | `ranking_types.slint` (dışa aktarım: `ranking_page.slint`, `app.slint`) |
| `AppWindow` & `SettingsPage` | `in-out property <string> auto-lead-minutes` (varsayılan `"15"`) + `in property <string> auto-lead-error` | `app.slint`, `settings_page.slint` |
| `AppWindow` & `SettingsPage` | `in property <[string]> auto-root-choices` + `in-out property <int> auto-root-index` | `app.slint`, `settings_page.slint` |
| `AppWindow` & `SearchPage` | `in property <string> source-summary` | `app.slint`, `search_page.slint` |
| `AppWindow` & `SearchPage` | `in property <string> scan-detail` | `app.slint`, `search_page.slint` |
| `AppWindow` & `SearchPage` | `indexing` iken her zaman ilerleme çubuğu + `index-progress-label`; sorgu boşken tüm KJ listesi + `result-label` | `search_page.slint` |
| `AppWindow` & `RepoPage` | `preview-kind == "document"`, `struct PreviewLine { text, is-kj, is-heading }`, `in property <[PreviewLine]> preview-lines` | `repo_types.slint`, `repo_page.slint`, `app.slint` |
| `AppWindow` & `InfoPage` | `current-page == 5` ("Bilgi", `Ctrl+6`), `in property <string> version-label`, `callback open-url(string)`, `callback open-licenses()` | `app.slint`, `side_nav.slint`, `info_page.slint` |

---

## Görsel Öz-Eleştiri Döngüsü (2 Tur)

Tüm 22 JSON dosyası (`docs/agent-tasks/reports/031/data-*.json`) üzerinden 64 görüntü (`1093x614`, `1280x720`, `1440x900`, `1920x1080`, açık/koyu) üretilip incelendi. Ara `before-*.png` ve `mid-*.png` dosyaları inceleme sonrası silindi; yalnızca son `after-*.png` ve `data-*.json` dosyaları bırakıldı.

### Tur 1 (`before-*.png` → `mid-*.png`) — Bulunan ve Düzeltilen 5 Sorun
1. **Depo belge önizlemesi boş görünüyordu (`repo-docx-preview`, `repo-txt-preview`):** `ScrollView` içindeki `VerticalLayout`'a doğrudan `width:` atanması nedeniyle içerik yüksekliği 0'a çöküyordu. `ScrollView` üzerinde `content-width: self.visible-width` kullanılıp satır bileşenleri doğal yükseklikle yeniden kuruldu; başlık, gövde ve sol `accent` çizgili mono KJ blokları netleşti.
2. **Bilgi sayfası hizalama kayması (`info`):** `InfoLinkRow` satırındaki `alignment: space-between` nedeniyle `ozcelikstudio.com` ve `support@ozcelikstudio.com` bağlantıları sağ kenara yaslanmıştı; ayrıca `AboutSlint` 1280×720'de alttan kırpılıyordu. Tüm satırlar `Theme.col-name-width` dikey çizgisinde hizalandı ve lisanslar + `AboutSlint` yan yana sıkılaştırılarak 1280×720'de tek ekrana sığdırıldı.
3. **1093×614 Sıralama sütun sıkışması (`ranking-dsf`, `ranking-auto`):** `DSF.docx` adı yanındaki rozet yüzünden `"DSF...."` şeklinde kesiliyor, KJ blok başlıkları `#1 / 3 KJ` rozetleri yüzünden daralıyor, XML başlığı `"4/5 satır akt..."` olarak kırpılıyordu. DSF rozeti dosya ayrıntı satırına, KJ blok meta rozetleri (`DSF`, `#N`, `N KJ`) kart alt satırına taşındı; `col-files-min-width: 192px` ve `col-xml-min-width: 264px` ile tüm başlıklar okunabilir hale geldi.
4. **1280×720 otomasyon araç çubuğunda gereksiz alt satıra sarkma (`ranking-auto`):** `auto-schedule-status` metni 1280×720'de yer varken alt satıra iniyordu. `Theme.breakpoint-toolbar-wrap: 1000px` ile 1280×720'de tek satırda hizalandı, 1093×614'te güvenle alt satıra sarmaya devam etti.
5. **Bağlama döngüsü uyarısı (`SideNav.compact`):** `HorizontalLayout` içindeki `SideNav.compact` döngü uyarısı üretiyordu; `app.slint` kökünde `SideNav` ve sayfa konteyneri açık `x`/`width` yerleşimine alınarak 0 uyarıya indirildi.

### Tur 2 (`mid-*.png` → `after-*.png`) — İnce Cilalar
1. **XML alt kaydırma çubuğu boşluğu (`ranking_page.slint`):** XML içeriği `ScrollView` altına `Theme.space-24` eklenerek yatay kaydırma çubuğunun son satıra değmesi önlendi; `ranking-toast` yüksekliği `Theme.space-32` yukarı alınarak XML alt bilgi çubuğuyla çakışması engellendi.
2. **Depo dar araç çubuğu ikon anlamı ve ipuçları (`repo_page.slint`):** Dar listede `"Klasör ekle"` (`folder`) ve `"Yeni klasör"` (`folder-plus`) ikonları anlamlarına göre ayrıştırıldı ve `Tooltip` eklendi.
3. **Koyu temada `AboutSlint` çerçevesi (`info_page.slint`):** `AboutSlint` kutusuna `Theme.border` 1 px kenar eklendi.

### Örnek Son Görüntü Yolları (`docs/agent-tasks/reports/031/`)
- Sıralama (DSF + Otomasyon): `after-ranking-dsf-1093x614-light.png`, `after-ranking-dsf-1440x900-light.png`, `after-ranking-dsf-1920x1080-light.png`, `after-ranking-auto-1093x614-light.png`, `after-ranking-auto-1280x720-dark.png`
- KJ Arama: `after-search-all-1093x614-light.png`, `after-search-all-1920x1080-light.png`, `after-search-scanning-1280x720-dark.png`, `after-search-empty-detail-1280x720-light.png`
- Depo Önizleme: `after-repo-docx-preview-1093x614-light.png`, `after-repo-docx-preview-1920x1080-light.png`, `after-repo-txt-preview-1280x720-dark.png`, `after-repo-pdf-preview-1280x720-light.png`, `after-repo-pdf-preview-1280x720-dark.png`
- Bülten Planı, Ayarlar, Bilgi: `after-schedule-1093x614-light.png`, `after-schedule-1920x1080-light.png`, `after-settings-auto-1093x614-light.png`, `after-settings-auto-1920x1080-light.png`, `after-info-1280x720-light.png`, `after-info-1280x720-dark.png`, `after-info-1920x1080-light.png`

---

## Atlananlar ve Riskler
- **Atlanan:** `cargo test -p kaje-app` içindeki 2 mevcut `#[ignore]` testi (`renders_pdf_and_changes_pages_with_real_library` — gerçek PDFium DLL gerektirir; `search_page_capture` — 026 yakalama ortam değişkeni gerektirir) görev kapsamı dışında olduğundan çalıştırılmadı.
- **Rust bağlaması (032 kapsamı):** Yeni Beta.2 geri çağrıları (`resort-now`, `auto-resort-toggled`, `auto-schedule-toggled`, `open-url`) ve `NewsFile.dsf` / `PreviewLine` / `source-summary` / `scan-detail` / `auto-lead-minutes` / `auto-root-choices` verilerinin Rust bağlantısı 032 görevinde yapılacaktır; bu görevde `crates/kaje-app/src/ranking_view.rs` dosyasına yalnızca derleme için `dsf: false,` eklendi.
- **Windows %125/%150 canlı test:** Headless `slint-viewer` 1093×614 ve 1280×720 mantıksal çözünürlüklerde doğrulandı; gerçek Windows DPI ölçeklemesinde Segoe UI Variable metrikleri beta.2 Windows derlemesinde son kez gözden geçirilmelidir.
