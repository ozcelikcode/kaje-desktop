# 023 — Yapılandırma deposu

`ConfigStore`, `settings.toml` ve `schedule.toml` dosyalarını platformun yapılandırma klasöründen okur. Sıralama oturumu ve beklenen bülten göstergesi açılışta aynı kayıtlı planı kullanır. Yükleme uyarıları mevcut `Notice` şeridinde gösterilir ve `kaje.log` dosyasına yazılır.

## Doğrulama

Bütün Cargo komutları `CARGO_TARGET_DIR=/tmp/kaje-target-023` ile çalıştırıldı. Uygulamadan önceki hedefli test koşusu, henüz tanımlanmayan `ConfigStore`, `ThemeSetting` ve ilgili API'lerde derleme hatası verdi.

| Kabul ölçütü | Sonuç | Komut ve kanıt |
|---|---|---|
| Eksik dosyalar ve boş ayar metni uyarısız varsayılana döner. | PASS | `cargo test -p kaje-platform config_` → `config_missing_and_empty_settings_use_defaults_without_warning ... ok` |
| Bozuk TOML aynı klasöre taşınır, varsayılan döner ve uyarı verir. | PASS | `cargo test -p kaje-platform config_` → `config_moves_corrupt_settings_and_schedule_to_timestamped_backups ... ok` |
| Yedekleme engellenirse özgün dosya korunur ve kayıt reddedilir. | PASS | `cargo test -p kaje-platform config_` → `config_preserves_corrupt_file_when_backup_is_blocked ... ok` |
| Çakışan bülten planı alan bilgisi taşıyan hatayla reddedilir, mevcut dosya korunur. | PASS | `cargo test -p kaje-platform config_` → `config_invalid_schedule_cannot_replace_saved_plan ... ok` |
| v0 → v1 göçü çalışır, yeni alanları içermeyen eski ayarlar okunur. | PASS | `cargo test -p kaje-platform config_` → `config_migrates_v0_and_reads_settings_without_new_fields ... ok` |
| Gelecek sürüm uyarı verir ve varsayılan değerlerle üzerine yazma girişimi de reddedilir. | PASS | `cargo test -p kaje-platform config_` → `config_future_versions_warn_and_refuse_both_future_and_downgrade_saves ... ok` |
| Türkçe ve NFD yol, tema, 0 ve 1440 dakika sınırları korunur. 1441 reddedilir. | PASS | `cargo test -p kaje-platform config_` → `config_round_trips_turkish_paths_themes_and_search_boundaries ... ok` |
| Boyut sınırı ve dosya olmayan hedefler güvenle ele alınır. | PASS | `cargo test -p kaje-platform config_` → `config_limits_large_input_and_protects_non_file_targets ... ok` |
| Önbellek yolu mutlak ve platform kurallarına uygun. | PASS | `cargo test -p kaje-platform config_` → `config_cache_path_is_absolute_and_platform_specific ... ok` (macOS) |
| Biçim denetimi | PASS | `cargo fmt --all --check` → çıkış 0, çıktı yok. |
| Derleme | PASS | `cargo build` → `Finished dev profile [unoptimized + debuginfo]`, çıkış 0. |
| Clippy | PASS | `cargo clippy --workspace --all-targets -- -D warnings` → `Finished dev profile [unoptimized + debuginfo]`, çıkış 0. |
| Çalışma alanı testleri | PASS | `cargo test --workspace` → toplam `237 passed; 0 failed; 1 ignored`. `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. |
| Windows hedefi | PASS | `cargo check --workspace --target x86_64-pc-windows-msvc` → `Finished dev profile [unoptimized + debuginfo]`, çıkış 0. |
| Windows test kodu | PASS | `cargo check --workspace --tests --target x86_64-pc-windows-msvc` → `Finished dev profile [unoptimized + debuginfo]`, çıkış 0. |

## 024 ve 025 için public API

```rust
// kaje_platform ve kaje_platform::config
pub struct ConfigStore { /* özel alanlar */ }
pub struct Loaded<T> {
    pub value: T,
    pub warning: Option<String>,
}

impl ConfigStore {
    pub fn open_default() -> std::io::Result<Self>;
    pub fn at(dir: impl Into<std::path::PathBuf>) -> Self;
    pub fn load_settings(&self) -> Loaded<Settings>;
    pub fn load_schedule(&self) -> Loaded<ScheduleConfig>;
    pub fn save_settings(&self, settings: &Settings) -> Result<(), SettingsError>;
    pub fn save_schedule(&self, schedule: &ScheduleConfig) -> Result<(), ConfigError>;
}

// kaje_platform
pub const CURRENT_SETTINGS_VERSION: u32 = 1;
pub enum ThemeSetting { System, Light, Dark }
pub struct RepoRootSetting {
    pub label: String,
    pub path: std::path::PathBuf,
}
pub fn cache_dir() -> std::io::Result<std::path::PathBuf>;

impl Settings {
    pub fn validate(&self) -> Result<(), SettingsError>;
}

// kaje_core::schedule
impl Default for ScheduleConfig {
    fn default() -> Self;
}
```

- `Settings` yeni `version: u32`, `theme: ThemeSetting` ve `search_rescan_minutes: u32` alanlarını sunar. TOML tema değerleri `system`, `light` ve `dark` biçimindedir. Varsayılan tarama aralığı 10 dakikadır. `0` taramayı kapatır.
- Ayar alanları için `SettingsError::{OutputPath, RepoRoot, SearchRescanMinutes}` eşleştirilebilir. Plan satırları için `ConfigError::InvalidPlan(Vec<PlanError>)` bülten kimlikleri, gün ve tarih bilgilerini taşır. `SettingsError::FutureVersion` ve `ConfigError::FutureVersion` kayıt engelini bildirir. `ConfigError::{Io, Plan}` ise dosya erişimi ve mevcut planın okunmasıyla ilgili hataları taşır.
- Geçerli v0 içeriği bellekte v1'e göç eder. Açık kayıt çağrısında v1 diske yazılır. İleri sürümün okunabilen içeriği sürüm numarasıyla döner. Şema okunamıyorsa uyarıyla varsayılan döner ve ileri sürüm dosyası yerinde kalır.
- Bozuk dosya yedeği `settings.bozuk-YYYYMMDD-HHMMSS.toml` veya `schedule.bozuk-YYYYMMDD-HHMMSS.toml` adını alır. Aynı saniyede ad çakışırsa `-2` ve sonraki ekler kullanılır. Yedekleme ve kayıt, klasördeki `.kaje-config.lock` ile eşzamanlı Kaje süreçlerine karşı korunur. Kayıt mevcut dosyayı da doğrular ve `write_atomic` kullanır.
- Ayar dosyasının sınırı 64 KiB. Bülten planı çekirdekte 1.048.576 karakterle sınırlıdır. UTF-8 okumada en fazla 4 MiB artı sınır kontrolü için bir bayt alınır.
- `cache_dir()` Windows'ta `%LOCALAPPDATA%\KajeDesktop\cache`, macOS'ta `~/Library/Caches/KajeDesktop` yolunu çözer. Bu çağrı klasör oluşturmaz.

## Değişen dosyalar

- `crates/kaje-platform/src/{config,settings,lib,tests}.rs` yapılandırma deposu, sürüm ve ayar alanları, önbellek yolu, dışa aktarımlar ve testler.
- `crates/kaje-core/src/schedule/model.rs` mevcut `default_week_plan()` üzerine eklenen `ScheduleConfig::default()`.
- `crates/kaje-app/src/{actions,state}.rs` kayıtlı ayar ve planın açılışta yüklenmesi, uyarıların gösterilmesi, bülten saatinin aynı planla hesaplanması.
- `crates/kaje-platform/Cargo.toml` ve `Cargo.lock` yerel `kaje-core` bağımlılığını ve zaman damgası için zaten `[workspace.dependencies]` altında `=0.4.45` olarak sabitlenmiş `chrono` bağımlılığını platforma bağlar. Yeni harici paket çözülmedi. [chrono 0.4.45 paket kaydı](https://crates.io/crates/chrono/0.4.45)

Kullanılan API'ler kontrol edildi. [Chrono `Local`](https://docs.rs/chrono/latest/chrono/offset/struct.Local.html), [Chrono tarih biçimi](https://docs.rs/chrono/latest/chrono/format/strftime/index.html), [Serde `Deserialize`](https://docs.rs/serde/latest/serde/trait.Deserialize.html), [Serde alan varsayılanları](https://serde.rs/field-attrs.html), [TOML okuma](https://docs.rs/toml/latest/toml/fn.from_str.html), [TOML yazma](https://docs.rs/toml/latest/toml/fn.to_string_pretty.html), [TOML hata konumu](https://docs.rs/toml/latest/toml/de/struct.Error.html#method.span), [thiserror](https://docs.rs/thiserror/2.0.21/thiserror/), [tempfile atomik değiştirme](https://docs.rs/tempfile/3.27.0/tempfile/struct.NamedTempFile.html#method.persist), [Rust dosya kilidi](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock).

## Açık doğrulamalar ve kapsam

- **NOT VERIFIED** Windows çalışma zamanı. `%LOCALAPPDATA%` çözümleme, dosya kilidi ve yedek taşıma testleri macOS'ta çalışan testlere ve Windows hedefi derleme denetimine dayanıyor. Yerel Windows oturumu kullanılmadı.
- **NOT VERIFIED** Yapılandırma uyarılarının çalışan penceredeki görünümü. Görev mevcut `Notice` mekanizmasına bağlantıyla sınırlı ve Slint dosyalarında görsel değişiklik yok. Depo klasör şablonunun önizlemesi kendi mevcut varsayılan plan çağrısını kullanıyor.
- **NOT VERIFIED** Var olan gerçek PDFium testi `renders_pdf_and_changes_pages_with_real_library`, uyumlu kütüphane ve `KAJE_PDFIUM_PATH` gerektirdiğinden `cargo test --workspace` tarafından atlandı.
- Kilit Kaje'nin aynı yapılandırma klasörüne yaptığı işlemleri koordine eder. Harici düzenleyiciler bu kilide katılmadığında eşzamanlı düzenleme desteklenmez.
- 023 brief'i `memory-bank/**` yazımını hariç tuttuğu için iş kaydı bu rapora yazıldı.

## Port-notes farkları

- §5.1 ve §7, eski `localStorage` tabanlı XML tipi ve temayı açıklar. Masaüstünde ortak `settings.toml` bu değerlerle birlikte çıkış yolu, XML etiket harfi, depo kökleri ve klasör şablonunu saklar. Yeni `system` tema seçeneği ve arama tarama aralığı da aynı dosyadadır.
- §9, D1 ve D3 bülten tanıma ve saat davranışını açıklar. Yedi ayrı gün, Cumartesi/Pazar ve tarih istisnalarının yerel `schedule.toml` içinde kalıcı olması bu görevle eklenmiştir.
- İki TOML dosyası için sürüm göçü, ileri sürüm koruması, bozuk dosyayı zaman damgasıyla taşıma, depolama sınırları ve atomik kayıt port-notes içinde tarif edilmiyor.
- KJ arama önbelleğinin işletim sistemine özel yolu port-notes içinde tarif edilmiyor.
