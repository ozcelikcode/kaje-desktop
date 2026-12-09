# 015 — Sıralama Ekranı: Gerçek Durumlar ve Veri Arayüzü Raporu

**Tarih:** 2026-12-09
**Çalışma ağacı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-015`
**Durum:** Tamamlandı

## 1. Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` temiz | **PASS** | `source $HOME/.cargo/env && cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 11.95s` (exit 0) |
| `cargo clippy -p kaje-app -- -D warnings` temiz | **PASS** | `source $HOME/.cargo/env && cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 8.30s` (exit 0, 0 uyarı) |
| `cargo fmt --all --check` temiz | **PASS** | `source $HOME/.cargo/env && cargo fmt --all --check` → çıkış kodu 0 (fark yok) |
| `slint-viewer --check crates/kaje-app/ui/app.slint` temiz | **PASS** | `source $HOME/.cargo/env && slint-viewer --check crates/kaje-app/ui/app.slint` → çıkış kodu 0 (`0 errors, 0 warnings`; `gallery.slint` de 0 hata / 0 uyarı) |
| Sözleşmedeki tüm tip / özellik / geri çağrı adları mevcut | **PASS** | Aşağıdaki §3 tablosu (`crates/kaje-app/ui/pages/ranking_types.slint`, `ranking_page.slint`, `app.slint`) |
| 7 durum × açık/koyu ekran görüntüsü, iki tur | **PASS** | `docs/agent-tasks/reports/015/` altında 14 `data-*-*.json`, 14 `before-*-*.png` (Tur 1) ve 14 `after-*-*.png` (Tur 2) = 42 dosya; tamamı açılıp incelendi |
| Bileşenlerde ham hex / piksel yok (yalnız `theme.slint`) | **PASS** | `grep -rnE '#[0-9a-fA-F]{3,8}\|[1-9][0-9]*px' crates/kaje-app/ui/ --exclude=theme.slint` → `0 raw hex/non-zero px matches` |

## 2. Değişen ve Eklenen Dosyalar

- **Yeni:** `crates/kaje-app/ui/pages/ranking_types.slint` — Sıralama sayfasının dışa aktarılan veri sözleşmesi struct'ları (`NewsFile`, `KjBlock`, `Token`, `RankingRow`, `Suggestion`, `Banner`).
- **Güncellendi:** `crates/kaje-app/ui/pages/ranking_page.slint` — Sabit örnek veriler kaldırıldı; tüm 4 sütun, uyarı şeritleri, sağdan XML sütunu üstüne açılan yan panel, en yakın öneriler (≤5), filtrelenebilir "Tüm KJ blokları" listesi (60+ sanal liste), çok satırlı manuel KJ doğrulaması, sürükle-bırak (`DropArea`) ve klavye kısayolları veri modeline bağlandı.
- **Güncellendi:** `crates/kaje-app/ui/app.slint` — `NewsFile`, `KjBlock`, `Token`, `RankingRow`, `Suggestion`, `Banner` tipleri re-export edildi; `RankingPage` özellikleri ve geri çağrıları `AppWindow` üzerinden dışa açıldı (`--load-data` ve Faz 4.3 Rust bağlaması için); `↑/↓`, `Enter`, `Esc`, `Ctrl+O`, `Ctrl+Shift+C` kısayolları bağlandı.
- **Güncellendi:** `crates/kaje-app/ui/components/icons.slint` — `chevron-left` çizgi ikonu eklendi (yan panel "Öneriler" geri düğmesi için).
- **Güncellendi:** `crates/kaje-app/ui/components/empty_state.slint` — İsteğe bağlı `in property <bool> align-top: false;` eklendi (4 sütunlu boş durumda tüm sütun ikonlarının aynı yatay hizada oturması için; varsayılan `false` korunduğundan diğer sayfalar ve galeri etkilenmez).
- **Güncellendi:** `crates/kaje-app/ui/components/text_input.slint` — İsteğe bağlı `in property <bool> invalid: false;` eklendi (alan kenarlığını tekrar metin üretmeden `Theme.danger` ile vurgulamak için).
- **Yeni:** `docs/agent-tasks/reports/015/` — 14 JSON veri dosyası + 14 Tur 1 (`before-*`) + 14 Tur 2 (`after-*`) ekran görüntüsü.
- **Dokunulmadı:** `crates/kaje-core/**`, `crates/kaje-app/src/**` (`src/main.rs` değişiklik gerektirmeden derlendi), `Cargo.toml`, `docs/DESIGN.md`, `memory-bank/**`.

## 3. Veri Sözleşmesi (Tam Liste)

### Tipler (`crates/kaje-app/ui/pages/ranking_types.slint`, `ranking_page.slint` ve `app.slint` üzerinden export)
- `struct NewsFile { name: string, detail: string, warning: string }`
- `struct KjBlock { headline: string, kj-count: int, lines: [string], source: string, used-by: string }`
- `struct Token { text: string, matched: bool }`
- `struct RankingRow { order: string, header: string, tokens: [Token], quality: string, block-index: int, note: string }`
- `struct Suggestion { block-index: int, headline: string, score-label: string, used-by: string }`
- `struct Banner { kind: string, text: string }` (`components/banner.slint` ile isim çakışması `import { Banner as AlertBanner }` takma adıyla giderildi.)

### `RankingPage` (ve `AppWindow`) Özellikleri
- Sözleşme özellikleri: `news-files`, `blocks`, `rows`, `ranking-file-name`, `ranking-status`, `banners`, `xml-text`, `summary-title`, `missing-count`, `review-count`, `saved-label`, `clock`, `next-bulletin`, `selected-row` (`in-out`), `suggestions`, `busy`.
- Yardımcı ayrı alan ve etkileşim durumları: `saved-path` (orta nokta kullanmadan dosya yolunu alt şeritte ayrı göstermek için), `side-panel-open`, `all-blocks-open`, `row-search-query`, `only-missing`, `block-filter-query`, `filtered-blocks`, `has-filtered-blocks`, `manual-pair-count`, `manual-ust-0..3`, `manual-alt-0..3`, `manual-error`.

### `RankingPage` (ve `AppWindow`) Geri Çağrıları
- Sözleşme geri çağrıları: `add-news-files()`, `remove-news(int)`, `add-ranking-file()`, `select-row(int)`, `pick-suggestion(int, int)`, `show-all-blocks(int)`, `save-manual(int, [string], [string])`, `copy-xml()`, `search-rows(string)`, `toggle-only-missing(bool)`.
- Ek geri çağrılar: `filter-blocks(string)` (yan paneldeki "Tüm KJ blokları" araması için), `can-drop-files(data-transfer) -> bool` ve `files-dropped(string, data-transfer)` (sürükle-bırak için; hedef `"news"` veya `"ranking"`).

## 4. Sürükle-Bırak ve Klavye Doğrulaması

- **Sürükle-bırak (Slint 1.19.1):** Context7 üzerinden güncel Slint dokümantasyonu (`DropArea`, `DropEvent`, `DataTransfer::file_paths()`) doğrulandı ve `slint-viewer --check` + `cargo build -p kaje-app` ile derlendiği kanıtlandı. Hem Haber dosyası sütunu hem de Sıralama sütunu `DropArea` ile sarıldı; sürükleme üzerinde `Theme.accent` odak çerçevesi ve `Theme.accent-soft` zemin geri bildirimi verir, `can-drop-files(data-transfer) -> bool` ve `files-dropped(string, data-transfer)` geri çağrılarını tetikler. Faz 4.3'te Rust tarafı `slint::DataTransfer::file_paths()` üzerinden bırakılan dosya yollarını okuyabilir.
- **Klavye:** `↑` / `↓` satır seçimini hareket ettirip `select-row` çağırır; `Enter` seçili satır için yan paneli açar; `Esc` önce "Tüm KJ blokları" görünümünü, ardından yan paneli kapatır; `Ctrl+Shift+C` XML çıktısını kopyalar; `Ctrl+O` haber dosyası ekleme geri çağrısını tetikler.

## 5. Görsel Öz-Denetim (İki Tur)

Tüm 7 durum (`empty`, `loaded`, `warnings`, `side-panel`, `all-blocks`, `manual-error`, `long`) açık ve koyu temada `1440x900` çözünürlükte `slint-viewer --style fluent` ile üretildi ve her görüntü tek tek açılıp incelendi. Ayrıca ek 3 durum (`only-news`, `busy`, `corrupt` danger banner) geçici görüntülerle doğrulandı.

### Tur 1 (`before-*.png`) Bulguları ve Uygulanan Düzeltmeler
1. **Yan panel öneri düğmeleri satır dışına taşıyordu (`before-side-panel-light/dark.png`):** `VerticalLayout { if sidx < 5 : ListRow { ... } }` sarmalaması `ScrollView` içinde satır yüksekliğini yanlış hesaplatıyordu; ayrıca kullanılan her öneride tam kehribar satır zemini görsel gürültü yaratıyordu. → Her öneri için doğrudan kendi yüksekliğini hesaplayan (`sug-inner.preferred-height`) sade `Rectangle` satırı yazıldı, eylem düğmesi (`"Bu bloğu kullan"` / `"Kullan"`) alt meta satırında sağa hizalandı ve `"X. satırda kullanılıyor"` bilgisi yalnızca sakin `Theme.warning` ikon + alt metin olarak gösterildi (`all-blocks` listesinde de aynı sakinleştirme uygulandı).
2. **Sıralama satırlarında uzun token dizileri harf ortasından üç noktasız kesiliyordu (`before-loaded-*`, `before-long-*`):** → `token-row` içinde taşma (`token-strip.preferred-width > self.width`) tespit edilip sağda `Theme.space-12` alanda temiz `…` üç nokta gösterildi (döngüsüz, gradyansız).
3. **Boş durumda çift "Dosya ekle" düğmesi ve hizasız `EmptyState` ikonları (`before-empty-light/dark.png`):** → Boş araç çubuğu satırlarında tekrar düğme yerine sakin biçim ipuçları (`Word (.docx) veya metin (.txt)`, `Bülten sıralama belgesi (.docx veya .txt)`) gösterildi; `EmptyState` bileşenine `align-top: true` eklenerek 4 sütundaki tüm boş durum ikonları aynı yatay çizgiye hizalandı.
4. **Üst şerit saat/sıradaki ayracı fazla açıktı ve `all-blocks` başlığı sıkışıktı (`before-loaded-*`, `before-all-blocks-*`):** → Saat ve sıradaki bülten gruplarına `horizontal-stretch: 0` verilerek üst şerit sol hizası sıkılaştırıldı; `all-blocks` başlığında `< Öneriler` ile `Tüm KJ blokları` arasına 1 px dikey ayraç eklendi.
5. **Manuel KJ hata görünümünde yinelenen mesaj ve sütun genişliği kayması (`before-manual-error-*`, `only-news`):** → `TextInput.invalid` özelliği eklenerek boş `ALT KJ` alanı kırmızı kenarlıkla vurgulandı ve tek satır içi doğrulama şeridi (`"Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı"`) yinelensiz sunuldu; Sütun 2 ve 3'e `preferred-width: 0px` eklenerek `empty → only-news → loaded` geçişlerinde sütun ayraçlarının piksel düzeyinde sabit kalması sağlandı. Örnek JSON'larda `warnings` ve `long` XML `<bulletin>` saatleri üst şeritle tutarlı hale getirildi.

### Tur 2 (`after-*.png`) Doğrulaması
Tüm 14 `after-*.png` görüntüsü açılıp incelendi:
- Odak ve tek birincil eylem: Normal görünümde göz doğrudan XML durum başlığına (`21/23 satır aktarıldı`) ve tek birincil `Kopyala` düğmesine gidiyor; yan panel açıldığında XML sütununun üstüne oturup tek birincil eylemi panel içine (`Bu bloğu kullan` veya `Kaydet`) alıyor.
- Hizalama ve kontrast: Açık ve koyu temada 4 sütun başlıkları, araç çubukları, 1 px ayraçlar, uyarı şeritleri, rozetler ve 60+ öğeli listeler kırpılmasız ve temiz.

### Ekran Görüntüsü Yolları
- Tur 1: `docs/agent-tasks/reports/015/before-{empty,loaded,warnings,side-panel,all-blocks,manual-error,long}-{light,dark}.png`
- Tur 2: `docs/agent-tasks/reports/015/after-{empty,loaded,warnings,side-panel,all-blocks,manual-error,long}-{light,dark}.png`
- JSON verileri: `docs/agent-tasks/reports/015/data-{empty,loaded,warnings,side-panel,all-blocks,manual-error,long}-{light,dark}.json`

## 6. Atlananlar ve Faz 4.3 İçin Notlar

- **Atlanan iş:** Yok.
- **Faz 4.3 (Rust bağlaması) notları:**
  - `RankingPage` ve `AppWindow` içinde `Banner` struct'ı export edildiği için Rust tarafı `slint::include_modules!()` üzerinden doğrudan `NewsFile`, `KjBlock`, `Token`, `RankingRow`, `Suggestion`, `Banner` tiplerini kullanabilir.
  - "Tüm KJ blokları" aramasında Rust tarafı `filter-blocks(query)` geri çağrısını dinleyip `filtered-blocks` ve `has-filtered-blocks` özelliklerini güncelleyerek Sütun 2'deki `blocks` listesini bozmadan yan paneli filtreleyebilir.
  - Sürükle-bırak için Rust tarafında `on_can_drop_files` (`.docx`/`.txt`/`.doc` kontrolü) ve `on_files_dropped(target, transfer)` (`transfer.file_paths()`) bağlanmalıdır.
  - Manuel KJ alanı şu anda Slint içinde 1–4 satır çiftini yerel olarak yönetip `save-manual(row, [ust], [alt])` geri çağrısına tam uzunlukta dizi olarak iletir; 4'ten fazla manuel KJ satırı gerekirse Faz 4.3'te `VecModel` tabanlı dinamik modele geçilebilir.


---

## Fix-1 — Müdür Eleştirisi + Karışma (D20) Arayüzü

**Tarih:** 2026-12-09
**Çalışma ağacı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-015`

### 1. Fix-1 Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` temiz | **PASS** | `source $HOME/.cargo/env && cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 11.87s` (`BUILD_EXIT=0`) |
| `cargo clippy -p kaje-app -- -D warnings` temiz | **PASS** | `source $HOME/.cargo/env && cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 8.92s` (`CLIPPY_EXIT=0`, 0 uyarı) |
| `cargo fmt --all --check` temiz | **PASS** | `source $HOME/.cargo/env && cargo fmt --all --check` → `FMT_EXIT=0` (fark yok) |
| `slint-viewer --check crates/kaje-app/ui/app.slint` temiz | **PASS** | `source $HOME/.cargo/env && slint-viewer --check crates/kaje-app/ui/app.slint` → `0 errors, 0 warnings` (`SLINT_APP_EXIT=0`; `gallery.slint` de `SLINT_GALLERY_EXIT=0`) |
| Ham hex / piksel yalnız `theme.slint` içinde | **PASS** | `grep -rnE '#[0-9a-fA-F]{3,8}\|[1-9][0-9]*px' crates/kaje-app/ui/ --exclude=theme.slint` → `0 raw hex/non-zero px matches` |
| D20 sözleşmesi (`MixFinding`, `mix-findings`, `apply-split`, `reject-split`, `undo-split`) | **PASS** | `crates/kaje-app/ui/pages/ranking_types.slint`, `ranking_page.slint` ve `app.slint` üzerinden tanımlı ve dışa aktarılmış |
| İki tur görsel öz-denetim (`1440x900`, açık/koyu) | **PASS** | Tur 1: 14 `fix1-r1-*.png`; Tur 2: 16 `fix1-*.png` (yeni `mix-suggest`, `mix-auto` + `loaded`, `warnings`, `side-panel`, `all-blocks`, `long`, `empty` — tamamı açılıp incelendi) |

### 2. Uygulanan Değişiklikler

1. **Önerilerde sakin "N. satırda kullanılıyor" bilgisi + odak/hover uyarısı:**
   - `crates/kaje-app/ui/components/button.slint` ve `list_row.slint`: `out property <bool> is-hovered` ve `is-focused` eklendi.
   - `crates/kaje-app/ui/pages/ranking_page.slint`: Yan paneldeki **En yakın öneriler** ve **Tüm KJ blokları** listelerinde `"N. satırda kullanılıyor"` notundan `warning` rengi ve uyarı ikonu kaldırılarak sakin `Theme.text-muted` bilgi metnine çevrildi. Yalnız kullanıcı öneriyi seçmek üzereyken (satır veya düğme hover/odak ya da `selected-suggestion` seçili durumda) `"Seçerseniz N. satır eksik kalır"` notu `Theme.warning` renginde gösterilir.
2. **Uzun başlık kesilmesi (kelime sınırında, boşluksuz `"…"` + Tooltip):**
   - `crates/kaje-app/ui/pages/ranking_page.slint`: `token-row` içinde her token'ın sığıp sığmadığı ve bir sonraki token'ın taşma durumu ölçülerek kelime ortasından kesme ve `"…"` öncesi boşluk giderildi (ör. satır 3: `İNSAN HAKLARI ÖRGÜTÜNDE…`, satır 18: `BATI'DAN İTHAL EDİLEN YAŞAM…`). Tek bir ilk kelime bile sığmazsa düz `overflow: elide` yedeğine düşer. Taşan hem token'lı hem düz başlıklara `Theme` token'larıyla biçimlendirilmiş `Tooltip` eklendi (tam metin ayrıca yan panelde görünür).
3. **Karışan haber (D20) sözleşmesi ve arayüzü:**
   - `crates/kaje-app/ui/pages/ranking_types.slint`: `struct MixFinding { id: int, block-index: int, level: string, title: string, detail: string, reasons: [string] }` eklendi ve `ranking_page.slint` + `app.slint` üzerinden dışa aktarıldı.
   - `RankingPage` ve `AppWindow`: `in property <[MixFinding]> mix-findings`, geri çağrılar `apply-split(int)`, `reject-split(int)`, `undo-split(int)` ve etkileşim yardımcıları (`selected-suggestion`, `expanded-mix-id`, `focused-block-index`, `scroll-to-block(int)`) eklendi.
   - `crates/kaje-app/ui/components/banner.slint`: İsteğe bağlı `clickable: bool` eklendi.
   - `crates/kaje-app/ui/components/icons.slint`: `chevron-up` ikonu eklendi.
   - Üst banner listesine özet şerit (`"1 blokta karışma önerisi"` / `"1 blokta karışan haber otomatik ayrıldı"`) eklendi; tıklayınca `blocks-list.ensure-row-visible(target, ScrollBehavior.smooth)` ile ilgili bloğa kaydırır.
   - KJ blokları sütununda ilgili bloğun içinde modal olmadan satır içi şerit: `suggest` için `warning` şerit + `"Böl"` (secondary) + `"Birleşik bırak"` (ghost) + açılır `"Neden?"` ayrıntısı (`reasons`); `auto` için `info`/muted şerit `"Otomatik ayrıldı"` + `"Geri al"` (ghost) + `"Neden?"`.
4. **Yeni ve güncellenen JSON verileri (`docs/agent-tasks/reports/015/`):**
   - Yeni: `data-mix-suggest-light.json`, `data-mix-suggest-dark.json`, `data-mix-auto-light.json`, `data-mix-auto-dark.json` (04 Şubat FAS/JAPONYA örneği).
   - Güncellendi: `data-side-panel-light.json`, `data-side-panel-dark.json` (`selected-suggestion: 0` ile hem seçili uyarıyı hem diğer öğelerin sakin `text-muted` durumunu aynı karede doğrulamak için).

### 3. Fix-1 Görsel Öz-Denetim (İki Tur)

- **Tur 1 (`fix1-r1-*.png`) bulguları ve düzeltmeler:**
  1. `KJ blokları` alt bilgi çubuğunda sağa rozet (`1 karışma` / `1 ayrıldı`) eklendiğinde soldaki `"Haber dosyalarından ayrıştırılan KJ blokları"` metni kesiliyordu → karışma bulgusu varken kısa `"Karışma kontrolü"` etiketi kullanıldı.
  2. D20 satır içi şeritlerinde `"Neden?"` ghost düğmesi sol kenarda girintili duruyor, `auto` şeridinde `"Geri al"` ile arasında dengesiz boşluk bırakıyor ve ikon ilk satırın biraz altında kalıyordu → ikon ilk metin satırıyla optik hizalandı; `suggest` şeridinde `"Neden?"` tam genişlikli ince ayraçlı açılır satıra (≥ 32 px hedef) alındı; `auto` şeridinde solda `"Neden?"`, sağda `"Geri al"` (ghost) dengeli tek alt satıra oturtuldu.
  3. Yan panelde seçili öneri satırındaki `Theme.accent-soft` mavi zemin üzerinde turuncu `Theme.warning` uyarısı renk çatışması yaratıyordu → seçili öneri zemini nötr `Theme.surface` + sol 2 px `Theme.accent` şeridine çekilerek kontrast ve okunurluk artırıldı.
- **Tur 2 (`fix1-*.png`) doğrulaması:**
  - `fix1-{loaded,warnings,side-panel,all-blocks,long,mix-suggest,mix-auto,empty}-{light,dark}.png` (16 dosya) tek tek açılıp kontrol edildi: tüm token kesmeleri kelime sınırında ve boşluksuz `"…"` ile; öneri panelinde turuncu gürültü yok, yalnız aktif öneride `"Seçerseniz 22. satır eksik kalır"` uyarısı; `mix-suggest` ve `mix-auto` şeritleri açık/koyu temada taşmasız, kırpılmasız ve net kontrastlı.

### 4. Değişen Dosyalar (Fix-1)

- `crates/kaje-app/ui/pages/ranking_types.slint`
- `crates/kaje-app/ui/pages/ranking_page.slint`
- `crates/kaje-app/ui/app.slint`
- `crates/kaje-app/ui/components/banner.slint`
- `crates/kaje-app/ui/components/button.slint`
- `crates/kaje-app/ui/components/list_row.slint`
- `crates/kaje-app/ui/components/icons.slint`
- `docs/agent-tasks/reports/015/data-mix-suggest-{light,dark}.json`
- `docs/agent-tasks/reports/015/data-mix-auto-{light,dark}.json`
- `docs/agent-tasks/reports/015/data-side-panel-{light,dark}.json`
- `docs/agent-tasks/reports/015/fix1-r1-*.png` (Tur 1, 14 görüntü) ve `docs/agent-tasks/reports/015/fix1-*.png` (Tur 2, 16 görüntü)
- `docs/agent-tasks/reports/015-report.md`
- **Atlanan iş:** Yok. Ana depoya yazılmadı, `git` durum değiştiren komut çalıştırılmadı.
