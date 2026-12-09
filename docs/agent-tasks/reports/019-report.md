# 019 — Depo Ekranı: Gerçek Durumlar ve Veri Arayüzü Raporu

**Tarih:** 2026-12-09
**Çalışma ağacı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-019`
**Durum:** Tamamlandı

## 1. Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` temiz | **PASS** | `source $HOME/.cargo/env && cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 20.01s` (exit 0) |
| `cargo clippy -p kaje-app -- -D warnings` temiz | **PASS** | `source $HOME/.cargo/env && cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 10.27s` (exit 0, 0 uyarı) |
| `cargo fmt --all --check` temiz | **PASS** | `source $HOME/.cargo/env && cargo fmt --all --check` → çıkış kodu 0 (fark yok) |
| `slint-viewer --check crates/kaje-app/ui/app.slint` temiz | **PASS** | `source $HOME/.cargo/env && slint-viewer --check crates/kaje-app/ui/app.slint` → `0 errors, 0 warnings` (exit 0; `gallery.slint` de `0 errors, 0 warnings`) |
| Mevcut `cargo test -p kaje-app` geçer | **PASS** | `source $HOME/.cargo/env && cargo test -p kaje-app` → `test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.77s` |
| Sözleşmedeki tüm tip / özellik / geri çağrı adları mevcut | **PASS** | Aşağıdaki §3 tam listesi (`crates/kaje-app/ui/pages/repo_types.slint`, `repo_page.slint`, `app.slint`) |
| 12 durum × açık/koyu ekran görüntüsü, iki tur | **PASS** | `docs/agent-tasks/reports/019/` altında 24 `data-*-*.json`, 24 `before-*-*.png` (Tur 1) ve 24 `after-*-*.png` (Tur 2) + 2 önizleme görsel varlığı (`assets/*.png`); 48 görüntünün tamamı açılıp incelendi |
| Bileşenlerde ham hex / piksel yok (yalnız `theme.slint`) | **PASS** | `grep -rnE '#[0-9a-fA-F]{3,8}\|[1-9][0-9]*px' crates/kaje-app/ui/ --exclude=theme.slint` → `0 raw hex/non-zero px matches` |

## 2. Değişen ve Eklenen Dosyalar

- **Yeni:** `crates/kaje-app/ui/pages/repo_types.slint` — Depo sayfasının dışa aktarılan veri sözleşmesi struct'ları (`RepoRootItem`, `TreeNode`, `RepoEntry`, `TrashItem`, `EditLine`).
- **Güncellendi:** `crates/kaje-app/ui/pages/repo_page.slint` — Sabit örnek veriler kaldırıldı; 3 sütunlu operatör yerleşimi (Kökler + klasör ağacı + şablon önizlemesi + Çöp kutusu / Ekmek kırıntısı + araç çubuğu + satır içi yeni klasör & yeniden adlandırma + sürükle-bırak dosya listesi / Önizleme & satır satır KJ düzenleyici) ve silme/kalıcı silme onay diyalogları veri sözleşmesine bağlandı.
- **Güncellendi:** `crates/kaje-app/ui/app.slint` — Depo tipleri (`RepoRootItem`, `TreeNode`, `RepoEntry`, `TrashItem`, `EditLine`), `RepoPage` özellikleri/geri çağrıları dışa açıldı ve Depo klavye kısayolları (`↑/↓`, `Enter`, `F2`, `Delete`, `Ctrl+S`, `Esc`) eklendi.
- **Güncellendi:** `crates/kaje-app/ui/components/icons.slint` — Yalnız ekleme: `hard-drive`, `image`, `refresh`, `edit`, `rotate-ccw`, `folder-plus`, `layers`, `repeat` geometrik çizgi ikonları eklendi.
- **Güncellendi:** `crates/kaje-app/ui/components/button.slint` — Geriye uyumlu küçük ekleme: yalnız ikonlu düğmeler için `in property <string> accessible-name: ""` eklendi (`accessible-label` yedeği).
- **Güncellendi:** `crates/kaje-app/ui/components/list_row.slint` — Geriye uyumlu küçük ekleme: `callback double-clicked` eklendi (`TouchArea.double-clicked` bağlandı).
- **Yeni:** `docs/agent-tasks/reports/019/` — 24 JSON veri dosyası, 2 önizleme görsel varlığı (`assets/`), 24 Tur 1 (`before-*`) ve 24 Tur 2 (`after-*`) ekran görüntüsü.
- **Dokunulmadı:** `ui/pages/ranking_*.slint`, `crates/kaje-app/src/**`, `crates/kaje-core/**`, `crates/kaje-platform/**`, `Cargo.toml`, `docs/DESIGN.md`, `memory-bank/**`.

## 3. Veri Sözleşmesi (Tam Liste)

### Tipler (`crates/kaje-app/ui/pages/repo_types.slint`, `repo_page.slint` ve `app.slint` üzerinden export)
- `struct RepoRootItem { id: string, label: string, path: string, network: bool, reachable: bool }`
- `struct TreeNode { path: string, name: string, depth: int, expanded: bool, has-children: bool, loading: bool }`
- `struct RepoEntry { path: string, name: string, is-dir: bool, kind: string, size-label: string, modified-label: string, editing: string }`
- `struct TrashItem { id: string, name: string, original-path: string, deleted-by: string, deleted-at: string }`
- `struct EditLine { index: int, text: string, is-kj: bool, is-heading: bool, dirty: bool }`

### `RepoPage` Özellikleri (tam sözleşme adları)
- `in property <[RepoRootItem]> roots`
- `in-out property <string> current-root`
- `in property <[TreeNode]> tree`
- `in property <string> current-path`
- `in property <[string]> breadcrumb`
- `in property <[RepoEntry]> entries`
- `in-out property <int> selected-entry`
- `in property <string> preview-kind` (`none` | `image` | `pdf` | `text` | `unsupported`)
- `in property <image> preview-image`
- `in property <int> pdf-page`
- `in property <int> pdf-page-count`
- `in property <[EditLine]> edit-lines`
- `in property <string> edit-file-name`
- `in property <string> editing-banner`
- `in property <bool> busy` *(Not: `AppWindow` üzerinde `RankingPage.busy` ile isim çakışmasını önlemek için `repo-busy` olarak açılır; `RepoPage` içinde tam adı `busy` olarak korunur.)*
- `in property <string> busy-label`
- `in property <string> error-text`
- `in property <[TrashItem]> trash`
- `in-out property <bool> trash-open`
- `in property <string> template-preview`
- **Ek arayüz etkileşim durumları (`in-out`):** `delete-confirm-open`, `purge-confirm-id`, `new-folder-open`, `new-folder-name`, `rename-index`, `rename-text`.

### `RepoPage` Geri Çağrıları (tam sözleşme adları)
- `select-root(string)`, `toggle-node(string)`, `open-folder(string)`, `select-entry(int)`, `open-entry(int)`
- `add-files()`, `add-folder()`, `files-dropped([string])` *(Not: `AppWindow` üzerinde `RankingPage.files-dropped(string, data-transfer)` ile isim çakışmasını önlemek için `repo-files-dropped([string])` olarak açılır; `RepoPage` içinde tam adı `files-dropped([string])` olarak korunur.)*
- `new-folder(string)`, `rename-entry(int, string)`, `delete-entry(int)`
- `restore-trash(string)`, `purge-trash(string)`
- `open-in-word(int)`, `open-default(int)`, `convert-doc(int)`
- `edit-line(int, string)`, `add-kj-line-after(int)`, `delete-line(int)`, `save-edits()`, `discard-edits()`
- `pdf-prev()`, `pdf-next()`, `retry-root()`, `refresh()`
- **OS sürükle-bırak köprüsü (görev 020 için):** `can-drop-repo-files(data-transfer) -> bool`, `drop-repo-transfer(data-transfer)`.

## 4. Erişilebilirlik ve Klavye Doğrulaması

- **Klavye (`crates/kaje-app/ui/app.slint` `current-page == 2` ve bileşen `FocusScope`):**
  - `↑` / `↓`: dosya listesinde seçim taşır ve `select-entry(idx)` çağırır.
  - `Enter`: seçili klasör/dosya için `open-entry(idx)` çağırır; ağaç düğümünde klasörü açar; `←`/`→` ağaç düğümünü daraltır/genişletir.
  - `F2`: seçili satırda satır içi yeniden adlandırmayı açar (`rename-index`, `rename-text`).
  - `Delete`: seçili öğe için çöp kutusuna taşıma onay penceresini açar (`delete-confirm-open = true`); onay sonrası `delete-entry(idx)` tetiklenir.
  - `Ctrl+S`: metin/KJ düzenleme açıkken `save-edits()` çağırır.
  - `Esc`: sırasıyla kalıcı silme onayı → silme onayı → satır içi adlandırma → satır içi yeni klasör → çöp kutusu → metin düzenleme (`discard-edits()`) katmanlarını kapatır.
- **Hedefler ve kontrast:** Tüm etkileşimli hedefler ≥ 32 px (`Theme.control-height`, `Theme.row-height`), odak halkası 2 px `Theme.accent`, yalnız `Theme` renkleri kullanılır (kontrast ≥ 4.5:1), kırpılma yok.

## 5. Görsel Öz-Denetim (İki Tur — 12 Durum × Açık/Koyu)

Tüm 12 durum (`empty-root`, `list`, `preview-image`, `preview-pdf`, `unsupported`, `edit-docx`, `doc-file`, `unreachable`, `busy`, `delete-confirm`, `trash-open`, `long-names`) `1440x900` çözünürlükte açık ve koyu temada `slint-viewer --style fluent` ile üretildi ve her iki turdaki 24'er görüntü tek tek açılıp incelendi.

### Tur 1 (`before-*.png`) Bulguları ve Uygulanan Düzeltmeler
1. **Ekmek kırıntısı dikey hizalama kayması (`before-empty-root-*`, `before-list-*`, `before-long-names-*`):** `BreadcrumbSegment` (`32px`) `48px` başlık çubuğu içinde dikey ortalanmadığı için metinler üst kenara yapışıyor, `>` ayraç okları ise ortada kalarak basamaklı görünüyordu. → Tüm `BreadcrumbSegment` ve kısaltma (`…`) öğeleri `VerticalLayout { alignment: center; }` içine alındı; sol `"Kökler"` ve sağ panel başlığıyla aynı yatay eksene oturdu.
2. **Yinelenen eylem düğmeleri (`before-empty-root-*`, `before-unreachable-*`):** Boş klasörde hem araç çubuğunda hem `EmptyState` içinde çift `"Dosya ekle"` düğmesi, erişilemez ağ kökünde ise hem tehlike şeridinde hem `EmptyState` içinde çift `"Yeniden dene"` düğmesi vardı; ayrıca erişilemez seçili kök mavi zemin + kırmızı sol şerit çelişkisi üretiyordu. → Boş klasörde birincil `"Dosya ekle"` yalnız `EmptyState` içinde bırakıldı; erişilemez durumda `"Yeniden dene"` yalnız tehlike şeridinde tutuldu ve erişilemez seçili kök `Theme.danger-soft` zeminine geçirildi.
3. **Düzenleniyor rozetinin dosya adlarını sıkıştırması (`before-edit-docx-*`, `before-list-*`, `before-long-names-*`):** Satır içi kenarlıklı `Badge` (`Ayşe Y. düzenliyor` / `Birisi düzenliyor`), özellikle düzenleme paneli açıkken (`448px`) `04 ŞUBAT 2026.docx` adını `04 ŞUBAT 202...` şeklinde kesiyordu. → Düzenleniyor bilgisi kenarlıksız, sakin `Theme.warning` ikon + metin olarak dosya adının hemen altına taşındı; `Tür`/`Boyut`/`Değiştirilme` sütun genişlikleri sıkılaştırıldı (`Theme.space-48 + Theme.space-12`, `Theme.space-48 + Theme.space-16`, `Theme.col-time-width`). Böylece dosya adları tam genişlikte okunuyor ve listelerde gereksiz rozet kutusu kalmıyor.
4. **Görsel/PDF önizlemede gereksiz iç çerçeve kutusu (`before-preview-image-*`, `before-preview-pdf-*`):** `Theme.surface` içinde tam yükseklikte kenarlıklı ikinci `Theme.bg` kutusu, özellikle koyu temada 16:9 görselin altında/üstünde büyük siyah boş çerçeve şeritleri oluşturuyordu. → İç çerçeve kaldırıldı; görsel ve PDF sayfası doğrudan sakin `Theme.surface` önizleme alanında `image-fit: contain` ile konumlandırıldı.
5. **Seçili dosyada çelişkili sağ panel boş durumu ve düzenleyicide satır ekleme keşfi (`before-list-*`, `before-long-names-*`, `before-edit-docx-*`):** `preview-kind == "none"` iken bir dosya seçili olsa bile sağ panel `"Önizleme için bir dosya seçin"` diyordu. → Seçili dosya özeti görünümü eklendi (tam satır kırılan dosya adı, varsa `"Şu anda …"` bilgi şeridi, orta noktasız Tür/Boyut/Değiştirilme satırları ve `Uygulamada düzenle` / `Word'de aç` eylemleri). Düzenleme listesinin sonuna keşfedilebilir `+ KJ satırı ekle` (`ghost`) düğmesi ve çöp kutusu özgün konum sütununa `Tooltip` eklendi.

### Tur 2 (`after-*.png`) Doğrulaması
Tüm 24 `after-*.png` görüntüsü tek tek açılıp kontrol edildi:
- **Odak ve hiyerarşi:** Normal görünümde göz dosya listesine ve tek birincil `Dosya ekle` düğmesine, `edit-docx` görünümünde KJ düzenleyicisine ve tek birincil `Kaydet` düğmesine gidiyor.
- **Hizalama ve temizlik:** 3 sütun üst başlıkları (`Kökler`, ekmek kırıntısı, önizleme başlığı) aynı yatay çizgide; derin yollar (`\\sunucu\paylasim › … › KJ VE HABER TAS… › SON KONTROL ARŞİVİ`) ve 90 karakterlik dosya adları kırpılmasız kesilip sağ panelde/ipucunda tam okunuyor.
- **Açık ve koyu tema:** Tüm durum renkleri (`success`, `warning`, `danger`, `accent`) yalnız gerçek durumlar için kullanıldı; orta noktalı meta dizgesi, emoji, gradyan veya dekoratif kart yok.

### Ekran Görüntüsü ve Veri Yolları (`docs/agent-tasks/reports/019/`)
- **Tur 1:** `docs/agent-tasks/reports/019/before-{empty-root,list,preview-image,preview-pdf,unsupported,edit-docx,doc-file,unreachable,busy,delete-confirm,trash-open,long-names}-{light,dark}.png` (24 dosya)
- **Tur 2:** `docs/agent-tasks/reports/019/after-{empty-root,list,preview-image,preview-pdf,unsupported,edit-docx,doc-file,unreachable,busy,delete-confirm,trash-open,long-names}-{light,dark}.png` (24 dosya)
- **JSON verileri:** `docs/agent-tasks/reports/019/data-{empty-root,list,preview-image,preview-pdf,unsupported,edit-docx,doc-file,unreachable,busy,delete-confirm,trash-open,long-names}-{light,dark}.json` (24 dosya)
- **Önizleme örnek varlıkları:** `docs/agent-tasks/reports/019/assets/ege-gocmen-harita-grafik.png`, `docs/agent-tasks/reports/019/assets/ekran-alt-bant-sayfa-2.png`

## 6. Atlananlar ve Görev 020 (Rust Bağlaması) İçin Notlar

- **Atlanan iş:** Yok.
- **Görev 020 notları:**
  - `AppWindow` üzerinde `RankingPage` ile çakışan iki isim önekle ayrıldı: `repo-busy` (`RepoPage.busy`) ve `repo-files-dropped([string])` (`RepoPage.files-dropped([string])`). `RepoPage` bileşeninin kendisinde sözleşmedeki birebir adlar (`busy`, `files-dropped`) geçerlidir.
  - Sürükle-bırak için Rust tarafında `on_can_drop_repo_files` ve `on_drop_repo_transfer` bağlanıp `DataTransfer::file_paths()` üzerinden okunan yollar işlenebilir veya doğrudan `repo-files-dropped([string])` yolu kullanılabilir.
  - `delete-entry(int)` yalnız kullanıcı silme onay penceresinde `"Çöp kutusuna taşı"` dedikten sonra, `purge-trash(string)` yalnız çöp kutusunda ikinci onay penceresinde `"Kalıcı sil"` dedikten sonra tetiklenir.

## Fix-1

- **Amaç:** `docs/DESIGN.md` doğrultusunda `warning` renginin yalnızca bülten/eşleşme ve eşzamanlı düzenleme uyarılarında kalması; kaydedilmemiş (dirty) düzenleme işaretlerinin `Theme.accent` token'larına taşınması.
- **Değişiklik (`crates/kaje-app/ui/pages/repo_page.slint`):**
  - `EditLineRow` içinde `root.line.dirty` durumu `Theme.warning-soft` zemin ve `Theme.warning` sol çizgi yerine `Theme.accent-soft` zemin ve `Theme.accent` sol çizgiye çevrildi (yalnız `theme.slint` token'ları kullanıldı; temiz KJ satırları `Theme.surface` + `Theme.accent` sol çizgi olarak ayrışmaya devam eder).
  - Sağ panel başlığındaki `"N değişiklik"` `Badge` bileşeninde `variant: "warning"` → `variant: "accent"` (`Theme.accent-border` kenar, `Theme.accent` metin, `Theme.accent-soft` zemin) yapıldı.
  - Dosya listesi ve düzenleyici/özet panelindeki `"Şu anda … düzenliyor"` / `"Birisi düzenliyor"` uyarıları `warning` olarak korundu. Başka dosyaya ve davranışa dokunulmadı.
- **Ekran Görüntüsü Kontrolü:**
  - `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/019/fix1-edit-docx-light.png --size 1440x900 --component AppWindow --load-data docs/agent-tasks/reports/019/data-edit-docx-light.json crates/kaje-app/ui/app.slint`
  - `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/019/fix1-edit-docx-dark.png --size 1440x900 --component AppWindow --load-data docs/agent-tasks/reports/019/data-edit-docx-dark.json crates/kaje-app/ui/app.slint`
  - Açık ve koyu görüntüler açılıp kontrol edildi: kirli satırlar ince sol `accent` çizgisi ve hafif `accent-soft` zeminiyle, `"2 değişiklik"` rozeti `accent` kenar/metinle görünürken `"Şu anda Ayşe Y. düzenliyor"` ve `"Birisi düzenliyor"` uyarıları `warning` renginde kaldı.
- **Doğrulama:**
  - `cargo build -p kaje-app`: **PASS** (exit 0)
  - `cargo clippy -p kaje-app -- -D warnings`: **PASS** (exit 0)
  - `cargo fmt --all --check`: **PASS** (exit 0)
  - `slint-viewer --check crates/kaje-app/ui/app.slint`: **PASS** (0 error, 0 warning)
