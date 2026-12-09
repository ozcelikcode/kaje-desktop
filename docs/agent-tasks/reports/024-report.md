# 024 — Ayarlar, Bülten Planı ve Hakkında Ekranları Raporu

**Tarih:** 2026-12-09
**Çalışma ağacı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-024`
**Durum:** Tamamlandı

## 1. Kabul Kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` temiz | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-024 cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 25.93s` (exit 0) |
| `cargo clippy -p kaje-app -- -D warnings` temiz | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-024 cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 36.54s` (exit 0, 0 uyarı) |
| `cargo fmt --all --check` temiz | **PASS** | `cargo fmt --all --check` → çıkış kodu 0 (fark yok) |
| `slint-viewer --check crates/kaje-app/ui/app.slint` temiz | **PASS** | `slint-viewer --check crates/kaje-app/ui/app.slint` → `0 errors, 0 warnings` (`gallery.slint` de `0 errors, 0 warnings`) |
| Mevcut `cargo test -p kaje-app` geçer | **PASS** | `CARGO_TARGET_DIR=/tmp/kaje-target-024 cargo test -p kaje-app` → `test result: ok. 18 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 2.03s` |
| Sözleşmedeki tüm tip / özellik / geri çağrı adları mevcut | **PASS** | Aşağıdaki §3 tam listesi (`settings_types.slint`, `schedule_page.slint`, `settings_page.slint`, `app.slint`) |
| 11 durum × açık/koyu ekran görüntüsü, iki tur | **PASS** | `docs/agent-tasks/reports/024/` altında 22 `data-*.json`, 22 `before-*.png` (Tur 1) ve 22 `after-*.png` (Tur 2); 44 görüntünün tamamı açılıp incelendi |
| Bileşenlerde ham hex / piksel yok (yalnız `theme.slint`) | **PASS** | `grep -rnE '#[0-9a-fA-F]{3,8}\|[1-9][0-9]*px' crates/kaje-app/ui/ --exclude=theme.slint` → `0 raw hex/non-zero px matches` |

## 2. Değişen ve Eklenen Dosyalar

- **Yeni:** `crates/kaje-app/ui/pages/settings_types.slint` — Bülten Planı ve Ayarlar veri sözleşmesi struct'ları (`BulletinRow`, `ExceptionChangeRow`, `ExceptionRow`, `RepoRootRow`).
- **Güncellendi:** `crates/kaje-app/ui/pages/schedule_page.slint` — Sabit örnek veriler kaldırıldı; 7 gün sekmesi (bugün işaretli, `←/→` klavye gezinmesi), satır içi düzenlenebilir bülten tablosu + satır içi hata gösterimi, boş gün durumu (`"Bu gün için bülten yok."` + `"Bülten ekle"`), tarihe özel istisnalar (`add` / `remove` / `reschedule`), sayfa altı sabit eylem çubuğu (`Kaydet`, `Vazgeç`, `Varsayılanlara dön`) ve tek seviye sıfırlama onay diyaloğu eklendi.
- **Güncellendi:** `crates/kaje-app/ui/pages/settings_page.slint` — Sabit örnek veriler ve kaldırılan `"Dolgu kelimeleri"` alanı temizlendi; tek sütunlu 6 bölüm (**Depo**, **Klasör düzeni**, **XML çıktısı**, **Görünüm**, **KJ Arama**, **Hakkında**), satır içi `config-warning` uyarı şeridi, canlı şablon önizlemesi, satır içi alan hataları ve Slint 1.19 `AboutSlint` bileşeni bağlandı.
- **Güncellendi:** `crates/kaje-app/ui/app.slint` — Yalnız `SchedulePage` ve `SettingsPage` blokları, ilgili dışa aktarılan tipler/özellikler/geri çağrılar ve sayfa 3–4 klavye kısayolları (`Ctrl+S`, `Esc`, `←/→`) eklendi (`RankingPage`, `SearchPage`, `RepoPage` bloklarına dokunulmadı).
- **Yeni bileşenler (`crates/kaje-app/ui/components/`):**
  - `segmented_control.slint` — Yalnız `Theme` token'larını kullanan bölümlü seçim kontrolü (XML etiket harf biçimi ve Tema seçimi için; klavye `←/→`/`Enter`/`Space`, 2 px `accent` odak halkası).
  - `switch_row.slint` — Yalnız `Theme` token'larını kullanan erişilebilir anahtar satırı (`accessible-role: switch`, ≥ 32 px hedef).
  - `select.slint` — Yalnız `Theme` token'larını kullanan `PopupWindow` tabanlı açılır bülten seçicisi (`accessible-role: combobox`).
- **Geriye uyumlu küçük bileşen düzeltmesi:** `crates/kaje-app/ui/components/text_input.slint` — Uzun dosya yollarının flex satırlarında taşmasını önlemek için `min-width: 0px` eklendi.
- **Yeni rapor ve görsel varlıklar:** `docs/agent-tasks/reports/024-report.md` ve `docs/agent-tasks/reports/024/` (22 JSON + 44 PNG).
- **Dokunulmadı:** `ui/pages/{ranking,repo,search}_*.slint`, `ui/theme.slint`, `crates/kaje-app/src/**`, `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo dosyaları, `docs/DESIGN.md`, `memory-bank/**`.

## 3. Veri Sözleşmesi (Tam Liste)

### Tipler (`crates/kaje-app/ui/pages/settings_types.slint`, ilgili sayfalar ve `app.slint` üzerinden export)
- `struct BulletinRow { id: string, name: string, start: string, end: string, aliases: string, error: string }`
- `struct ExceptionChangeRow { kind: string, bulletin-id: string, name: string, start: string, end: string, error: string }`
- `struct ExceptionRow { date: string, weekday-label: string, changes: [ExceptionChangeRow], error: string }`
- `struct RepoRootRow { label: string, path: string, network: bool, error: string }`

### `SchedulePage` Özellikleri (birebir sözleşme adları)
- `in property <[string]> day-names`
- `in-out property <int> active-day`
- `in property <int> today-index`
- `in property <[BulletinRow]> day-bulletins`
- `in property <[string]> bulletin-choices`
- `in property <[ExceptionRow]> exceptions`
- `in property <string> plan-error`
- `in property <bool> dirty` *(Not: `AppWindow` üzerinde `SettingsPage.dirty` ile isim çakışmasını önlemek için `schedule-dirty` olarak açılır; `SchedulePage` bileşeninde tam adı `dirty` olarak korunur.)*
- `in property <string> status-text` *(Not: `AppWindow` üzerinde `schedule-status-text` olarak açılır; `SchedulePage` bileşeninde tam adı `status-text` olarak korunur.)*
- **Ek arayüz etkileşim durumları:** `reset-confirm-open`, `add-exception-open`, `new-exception-date`, `scroll-to-exceptions` (`AppWindow`'da `schedule-*` önekiyle).

### `SchedulePage` Geri Çağrıları (birebir sözleşme adları)
- `select-day(int)`
- `edit-bulletin(int, string, string)` (`name` | `start` | `end` | `aliases`)
- `add-bulletin()`
- `remove-bulletin(int)`
- `copy-day-to-weekdays()`
- `add-exception(string)`
- `remove-exception(int)`
- `add-exception-change(int, string)` (`add` | `remove` | `reschedule`)
- `edit-exception-change(int, int, string, string)` (`bulletin` | `start` | `end`)
- `remove-exception-change(int, int)`
- `save-plan()`
- `discard-plan()`
- `reset-defaults()` *(yalnız tek seviye onay diyaloğunda `"Varsayılanlara dön"` onaylanınca çağrılır)*

### `SettingsPage` Özellikleri (birebir sözleşme adları)
- `in property <[RepoRootRow]> repo-roots`
- `in-out property <string> folder-template`
- `in-out property <bool> month-names`
- `in property <string> template-preview` *(Not: `AppWindow` üzerinde `RepoPage.template-preview` (`src/repo/view.rs` tarafından kullanılıyor) ile isim çakışmasını önlemek için `settings-template-preview` olarak açılır; `SettingsPage` bileşeninde tam adı `template-preview` olarak korunur.)*
- `in property <string> template-error`
- `in-out property <string> xml-output-path`
- `in property <string> xml-output-error`
- `in-out property <string> xml-type`
- `in-out property <bool> tag-uppercase`
- `in-out property <int> theme-index` (`0` = Sistem, `1` = Açık, `2` = Koyu)
- `in-out property <string> rescan-minutes`
- `in property <string> rescan-error`
- `in property <bool> dirty` *(Not: `AppWindow` üzerinde `settings-dirty` olarak açılır; `SettingsPage` bileşeninde tam adı `dirty` olarak korunur.)*
- `in property <string> status-text` *(Not: `AppWindow` üzerinde `settings-status-text` olarak açılır; `SettingsPage` bileşeninde tam adı `status-text` olarak korunur.)*
- `in property <string> config-warning`
- `in property <string> version-label`
- **Ek arayüz durumu:** `scroll-to-about` (`AppWindow`'da `settings-scroll-to-about`).

### `SettingsPage` Geri Çağrıları (birebir sözleşme adları)
- `add-repo-root()`, `remove-repo-root(int)`, `edit-repo-root-label(int, string)`, `browse-repo-root(int)`
- `browse-xml-output()`, `template-edited()`
- `save-settings()`, `discard-settings()`
- `open-config-folder()`, `open-licenses()`

## 4. `AboutSlint` ve Slint Lisans Atfı Doğrulaması

- **Kullanılan bileşen:** `import { AboutSlint, Palette, ScrollView } from "std-widgets.slint";` (`crates/kaje-app/ui/pages/settings_page.slint`).
- **Doğrulanan doküman kaynakları:**
  - Slint standart bileşen referansı: `https://docs.slint.dev/latest/docs/slint/reference/std-widgets/misc/aboutslint/` (Context7 `/websites/slint_dev` üzerinden doğrulandı; `AboutSlint {}` `std-widgets.slint` içinde mevcut ve Slint 1.19.1 `slint-viewer --check` ile hatasız derleniyor).
  - Slint Royalty-free lisans atıf şartı (`slint.dev`): Hakkında (About) ekranında `AboutSlint` bileşeninin görüntülenmesi Slint royalty-free lisansının atıf koşulunu karşılar.
  - Açık/koyu tema uyumu: `Palette.color-scheme` (`https://docs.slint.dev/latest/docs/slint/reference/std-widgets/globals/palette/`) `Theme.dark` ile eşzamanlandığı için `AboutSlint` logosu ve sürüm metni (`Version 1.19.1 / https://slint.dev/`) hem açık hem koyu temada yüksek kontrastla render ediliyor (`after-settings-about-light.png` ve `after-settings-about-dark.png`).

## 5. Erişilebilirlik ve Klavye Doğrulaması

- **Bülten Planı (`current-page == 3`):**
  - `Ctrl+S`: `save-plan()` çağırır.
  - `Esc`: sırasıyla sıfırlama onay diyaloğunu → satır içi istisna tarihi alanını kapatır; kirli değişiklik varsa `discard-plan()` çağırır.
  - `←` / `→`: gün sekmeleri arasında geçiş yapar ve `select-day(int)` çağırır (hem gün sekmesi `FocusScope` içinde hem sayfa düzeyi `key-handler` içinde).
- **Ayarlar (`current-page == 4`):**
  - `Ctrl+S`: `save-settings()` çağırır.
  - `Esc`: kirli değişiklik varsa `discard-settings()` çağırır.
- **Kontroller ve kontrast:** Tüm etkileşimli hedefler ≥ 32 px (`Theme.control-height`), 2 px `Theme.accent` odak halkası, metin kontrastı ≥ 4.5:1 (yalnız `Theme` token'ları), `Kaydet` düğmesi hatalı girişte asla pasif değil (`enabled: true`).

## 6. Görsel Öz-Denetim (İki Tur — 11 Durum × Açık/Koyu = 44 Görüntü)

Bülten Planı 6 durum (`schedule-weekday`, `schedule-weekend`, `schedule-row-errors`, `schedule-exceptions`, `schedule-dirty`, `schedule-empty-day`) ve Ayarlar 5 durum (`settings-default`, `settings-errors`, `settings-config-warning`, `settings-dirty`, `settings-about`), `1440×900` açık ve koyu temada `slint-viewer --style fluent` ile üretilip tek tek açıldı.

### Tur 1 (`before-*.png`) Bulguları ve Uygulanan Düzeltmeler
1. **Depo kökü satırında yatay taşma ve etiket kırpılması (`before-settings-default-*`, `before-settings-errors-*`, `before-settings-config-warning-*`, `before-settings-dirty-*`):** Uzun yerel klasör yolu (`C:\Kullanicilar\Operator\Belgeler\KajeDepo`), `TextInput` içinde `min-width: 0px` olmaması nedeniyle `Gözat` ve sil düğmelerini `672px` form sütununun dışına itiyor, ikinci satırda `"Haber Merkezi Paylaşımı"` etiketi kesiliyordu. → `TextInput` içine `min-width: 0px` eklendi ve Depo kökü satırı iki kompakt alt satırlı düzene alındı (üst satır: tür ikonu + `Yerel`/`Ağ` + geniş etiket alanı + sil düğmesi; alt satır: tam genişlik `monospace` yol + `Gözat` düğmesi). Tüm sağ kenarlar `672px` sütununa tam hizalandı.
2. **Boş gün durumunda çift `"Bülten ekle"` düğmesi (`before-schedule-empty-day-*`):** Pazar (0 bülten) ekranında hem tablo üst başlığında hem `EmptyState` içinde iki kez `"Bülten ekle"` görünüyordu; ayrıca boş günde `"Bu günü hafta içine uygula"` düğmesi anlam taşımıyordu. → `day-bulletins.length == 0` iken üst başlık düğmeleri gizlenerek tek eylem `EmptyState` içindeki `"Bülten ekle"` düğmesi bırakıldı.
3. **`SwitchRow` sağ hizalaması ve dar `TextInput` yardım metni kırılması (`before-settings-default-*`, `before-settings-about-*`):** `SwitchRow` içindeki `alignment: start` nedeniyle anahtarlar metnin hemen yanında ortada asılı kalıyordu; `XML type değeri` ve `Yeniden tarama sıklığı` alanlarında dar genişlik (`208px`) tüm bileşene verildiği için yardım metinleri tek kelimelik yetim satır (`yazılır`, `kapanır`) bırakıyordu. → `SwitchRow` tam genişlik hizaya geçirildi; `XML type değeri` ile `XML etiket harf biçimi` yan yana dengeli konuma alındı ve dar giriş alanlarının yardım/hata metinleri tam satır genişliğine çıkarıldı.
4. **`AboutSlint` sol eksen hizası ve Hakkında yerleşimi (`before-settings-about-*`):** `AboutSlint` bileşeni kendi iç ortalaması nedeniyle `"Kaje Desktop 0.1.0-beta"` sol ekseninden sağa kayık görünüyordu ve sürüm açıklaması düğmelerle yan yana dar kalarak 2 satıra kırılıyordu. → Sürüm başlığı ve açıklama tam genişliğe, `"Üçüncü taraf lisansları"` ve `"Ayar klasörünü aç"` düğmeleri hemen altına, `AboutSlint` ise `width: Theme.col-date-width` ile sol eksene tam hizalı yerleştirildi.
5. **Bülten Planı hata satırı vurgusu ve istisna kaydırma hizası (`before-schedule-row-errors-*`, `before-schedule-exceptions-*`):** Hatalı saat satırında `Bülten adı` kutusu da kırmızı kenarlık alıyordu. → `Bülten adı` yalnız boşsa kırmızı kenarlık alacak şekilde güncellenip saat kutuları (`Başlangıç`/`Bitiş`) + satır içi danger mesajı öne çıkarıldı; `scroll-to-exceptions` doğrudan `exceptions-section.y` konumuna bağlandı.

### Tur 2 (`after-*.png`) Doğrulaması
Tüm 22 `after-*.png` görüntüsü tek tek açılıp incelendi:
- **Bülten Planı:** Göz doğrudan gün tablosuna ve kirli durumda sabit alt çubuktaki tek birincil `Kaydet` düğmesine gidiyor; `weekday` (8 bülten), `weekend` (4 bülten), `row-errors` (ters saat + çakışma satır içi danger mesajları ve saat vurguları), `exceptions` (3 istisnada `Ekle` / `Kaldır` / `Saat değiştir`), `dirty` (`accent` rozet + `Vazgeç`/`Kaydet`) ve `empty-day` (tek `"Bülten ekle"` eylemi) hem açık hem koyu temada temiz ve kırpılmasız.
- **Ayarlar:** Tüm bölümlerde (`Depo`, `Klasör düzeni`, `XML çıktısı`, `Görünüm`, `KJ Arama`, `Hakkında`) sol ve sağ kenarlar `672px` eksenine tam hizalı; `"Dolgu kelimeleri"` kaldırıldı; `config-warning` satır içi uyarı şeridiyle akışı kesmiyor; `dirty` iken yalnız `Kaydet` birincil vurgulu; `about` görünümünde `AboutSlint` her iki temada yüksek kontrastlı ve sola hizalı.

### Ekran Görüntüsü ve Veri Yolları (`docs/agent-tasks/reports/024/`)
- **Tur 1 (22 dosya):**
  - `docs/agent-tasks/reports/024/before-schedule-{weekday,weekend,row-errors,exceptions,dirty,empty-day}-{light,dark}.png`
  - `docs/agent-tasks/reports/024/before-settings-{default,errors,config-warning,dirty,about}-{light,dark}.png`
- **Tur 2 (22 dosya):**
  - `docs/agent-tasks/reports/024/after-schedule-{weekday,weekend,row-errors,exceptions,dirty,empty-day}-{light,dark}.png`
  - `docs/agent-tasks/reports/024/after-settings-{default,errors,config-warning,dirty,about}-{light,dark}.png`
- **Veri JSON'ları (22 dosya):**
  - `docs/agent-tasks/reports/024/data-schedule-{weekday,weekend,row-errors,exceptions,dirty,empty-day}-{light,dark}.json`
  - `docs/agent-tasks/reports/024/data-settings-{default,errors,config-warning,dirty,about}-{light,dark}.json`

## 7. Atlananlar ve Görev 025 (Rust Bağlaması) İçin Notlar

- **Atlanan iş:** Yok.
- **Görev 025 notları:**
  - `AppWindow` üzerinde diğer sayfalarla isim çakışmasını önleyen 3 özellik önekle ayrıldı:
    - `schedule-dirty` (`SchedulePage.dirty`) ve `settings-dirty` (`SettingsPage.dirty`)
    - `schedule-status-text` (`SchedulePage.status-text`) ve `settings-status-text` (`SettingsPage.status-text`)
    - `settings-template-preview` (`SettingsPage.template-preview`; `AppWindow.template-preview` `RepoPage` için korunur)
  - İlgili sayfa bileşenlerinin (`SchedulePage`, `SettingsPage`) kendilerinde sözleşmedeki birebir adlar (`dirty`, `status-text`, `template-preview`) korunmuştur.
  - `reset-defaults()` yalnız onay diyaloğu kullanıcı tarafından onaylandığında tetiklenir.
  - `theme-index` (`0` = Sistem, `1` = Açık, `2` = Koyu) seçildiğinde `1`/`2` anında `Theme.dark`'ı günceller; `0` (Sistem) seçimi için sistem temasını okuma görevi 025'te Rust tarafından bağlanacaktır.
