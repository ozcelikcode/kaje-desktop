# 030 — Yeniden sıralama ve saate göre otomasyon

## Değişiklikler

- `crates/kaje-core/src/schedule/{automation,mod}.rs` bülten penceresini ve ortak alan taramasını ekler. Pencere yerel tarihle sınırlıdır. Başlangıçtan ayarlanan süre kadar önce açılır ve bitiş dakikasının tamamını kapsar. Tarih istisnaları uygulanır.
- `crates/kaje-core/src/session.rs` aynı dosyaların belgelerini birlikte yeniler. Manuel KJ, normalize başlığı duran satıra bağlı kalır. Karışma kararı aynı haber dosyasındaki tekil başlık çiftiyle yeniden eşleştirilir ve paragraf kayınca korunur. Satır farkı sıra, başlık, eşleşen haber, kalite ve XML içeriğinden hesaplanır.
- `crates/kaje-app/src/{actions,state,ranking_view,main}.rs` ve `crates/kaje-app/src/automation/` arka plan okumasını, dosya yoklamasını, bülten zamanlayıcısını, atomik XML kaydını, bildirimleri ve DSF bilgisini bağlar. Dosyalar 5 saniyede bir yoklanır. İki gözlem arasında en az 2 saniye sabit kalan boyut ve mtime yeniden okumayı başlatır. Bülten taraması 30 saniyede bir çalışır. Aktif bültenin dosyaları, genel izleme kapalıyken de bitiş dakikasının sonuna kadar izlenir. Elle yüklenen dosyalar değişecekse dört saniyelik ön bildirim gösterilir.
- `crates/kaje-app/src/settings/mod.rs` ve `crates/kaje-platform/src/settings.rs` iki anahtarı, 0–120 dakika aralığını ve depo kökü etiketini kalıcı ayarlara bağlar. Eski yapılandırmalar 15 dakika ve iki anahtar kapalı olarak açılır. Varsayılan kaynak, varsa ilk UNC köküdür. Açılır listeden başka bir tanımlı kök seçilebilir.
- `crates/kaje-app/ui/app.slint` kök bildirimlerini, `crates/kaje-app/ui/pages/ranking_types.slint` ise `NewsFile.dsf` alanını ekler. Yeni testler `crates/kaje-core/tests/automation.rs`, `crates/kaje-app/src/{tests.rs,automation/tests.rs}` ve `crates/kaje-platform/src/tests.rs` dosyalarında.

## 031 ve 032 için sözleşme

| Alan | Ad ve davranış |
|---|---|
| Sıralama eylemi | `resort-now()` yüklü haber ve sıralama dosyalarını diskten yeniden okur. |
| Dosya izleme | `auto-resort` ve `auto-resort-toggled(bool)`. Geri çağrı ayarı kaydeder. Kalıcı alan `auto_resort`. |
| Saat otomasyonu | `auto-schedule` ve `auto-schedule-toggled(bool)`. Geri çağrı ayarı kaydeder. Kalıcı alan `auto_schedule_enabled`. |
| Durum ve bildirim | `auto-schedule-status` durum satırı. `ranking-toast` dört saniye sonra temizlenen bilgi metni. |
| DSF | `NewsFile.dsf` kaynak adında DSF için true. |
| Ayarlar | `auto-lead-minutes`, `auto-lead-error`, `auto-root-choices`, `auto-root-index`. İki düzenlenebilir alan değişince mevcut `template-edited()` taslak doğrulamasını günceller. `save-settings()` değerleri kaydeder. Kök indeksi sıfır tabanlıdır, `-1` seçim olmadığını gösterir. |

## Kabul kriterleri

Tüm Cargo komutları Rust 1.100.1 ve arm64 macOS üzerinde `CARGO_TARGET_DIR=/tmp/kaje-target-030` ile çalıştırıldı.

| Kriter | Durum | Kanıt |
|---|---|---|
| Elle yeniden okuma, satır sayısı, KJ ve karışma kararı, bozuk DOCX'te önceki çıktı | PASS | `cargo test --workspace` → `resort_preserves_manual_kj_and_confirmed_splits_and_keeps_output_on_bad_docx ... ok`, `confirmed_split_survives_paragraph_insert_and_manual_kj_follows_its_row ... ok`. |
| Boyut ve mtime, sabitlik, yarım yazılmış dosyada sessiz yeniden deneme | PASS | `cargo test --workspace` → `file_size_and_mtime_must_settle_and_failures_can_retry ... ok`, `auto_resort_retries_a_half_written_file_and_pending_xml ... ok`. |
| Lead sınırları, son dakika, gece yarısı ve tarih istisnası | PASS | `cargo test --workspace` → `due_window_includes_lead_and_the_entire_final_minute ... ok`, `due_window_uses_exceptions_and_does_not_cross_midnight ... ok`. |
| Şablon, derinlik, DSF, Word geçici dosyası, en yeni aday, eksik klasör | PASS | `cargo test --workspace` → `collects_news_and_newest_ranking_from_the_bulletin_folder ... ok`, `empty_and_long_template_inputs_are_safe ... ok`. |
| 30 sn zamanlayıcı, bekleme, değişim öncesi bildirim, bülten başına tek yükleme ve XML | PASS | `cargo test --workspace` → `slint_siralama_ve_depo_geri_cagri_akislari ... ok`, `schedule_retries_waiting_and_loads_each_slot_once_per_date ... ok`, `scheduling_the_already_loaded_files_keeps_manual_kj_and_starts_watching ... ok`. Slint testi yapay saatle zamanlayıcıyı çalıştırdı, ön bildirimi ve bildirimin dört saniye sonra temizlenmesini denetledi. |
| Ayar kalıcılığı, eski TOML, aralık ve kök doğrulaması | PASS | `cargo test --workspace` → `automation_settings_round_trip_with_old_defaults_and_selected_root ... ok` ve Slint testinde anahtarlar, geçersiz süre ve kök seçimi. |
| `cargo build` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 31.18s`. |
| `cargo fmt --all --check` | PASS | Çıkış 0, çıktı boş. |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 10.96s`. |
| `cargo test --workspace` | PASS | 298 geçti, 0 başarısız, 3 mevcut test atlandı. |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 6.20s`. |
| Windows uygulaması, Word ve canlı UNC paylaşımı | NOT VERIFIED | Çalıştırma ortamı macOS. Windows hedefi derleme denetiminden geçti. |

İlk test koşularında çekirdek otomasyon modülü, `Change::Resort` ve kalıcı ayar alanları eksik olduğu için yeni testler derleme hatası verdi. Son koşuda ilgili testler geçti. Headless uygulamanın 1440×900 sıralama ekranı açılıp incelendi. Görüntüde değişim bildirimi, 23/23 satır, 64 KJ ve 13:00 bültenli XML görüldü. Yeni kontrollerin çizimi 031 kapsamındadır.

## Kararlar ve açık noktalar

- Birden fazla sıralama adayı varsa mtime değeri en yeni olan seçilir. Eşit zamanda yol sırası belirleyicidir. Eski sıralama adayları haber kümesinden çıkarılır. Tarama Word geçici dosyalarını, gizli öğeleri ve bağlantıları eler.
- Çakışan hazırlık pencerelerinde kullanılabilir dosyası bulunan bültenler başlangıç sırasına göre ele alınır. Tamamlanan yüklemeler aynı uygulama çalışması boyunca tarih ve bülten kimliğiyle izlenir. Dosya yoklaması başlangıçta yüklenen yolları kapsar.
- Ortak alan taraması ve dosya yoklaması ayrı işçilerdir. İşletim sisteminin uzun süre beklettiği ağ çağrısı ilgili işçinin sonraki yoklamasını geciktirebilir. Tarama kuyruğu dolduğunda ağ durumu uyarısı gösterilir.
- Varsayılan test koşusunun atladığı mevcut senaryolar gerçek PDFium ile PDF gösterimi, Arama ekranı görüntüsü ve release arama performans ölçümüdür. Bu senaryolar 030 kapsamı dışındadır.
- Yeni bağımlılık eklenmedi. API'ler docs.rs üzerinden doğrulandı. [Slint Timer](https://docs.rs/slint/1.19.1/slint/struct.Timer.html), [Slint Platform](https://docs.rs/slint/1.19.1/slint/platform/trait.Platform.html), [chrono Timelike](https://docs.rs/chrono/0.4.45/chrono/trait.Timelike.html), [UnicodeNormalization](https://docs.rs/unicode-normalization/0.1.26/unicode_normalization/trait.UnicodeNormalization.html), [tempfile](https://docs.rs/tempfile/3.27.0/tempfile/fn.tempdir.html), [serde](https://docs.rs/serde/1.0.230/serde/), [thiserror](https://docs.rs/thiserror/2.0.21/thiserror/).

## Port-notes farkları

- **D9 ve D20.** D9, yeni sıralama seçildiğinde manuel KJ'leri sıfırlar. 030 aynı kaynağın yeniden okunmasını ayrı işlem sayar. Manuel KJ'ler var olan satırlara, açık karışma kararları var olan tekil başlık çiftlerine taşınır. Çakışan veya artık bulunamayan başlık çiftlerinin eski kararı düşer.
- **D1 ve D12.** Saat otomasyonunda taranan klasörün planlanan bülteni XML tarihi ve saati için kullanılır. Dosya adı tanınamadığında veya başka bülteni işaret ettiğinde bilgi veya uyarı gösterilir. XML, D12'nin mevcut atomik kayıt yoluna yazılır.
- **D5 ve DSF.** Elle yüklemede seçme sırası korunur. Ortak alan taramasında haber dosyaları belirleyici yol sırasıyla yüklenir ve DSF dosyaları haber olarak ele alınır. 030, arayüze DSF bilgisini verir.
- **Yeni davranış.** Elle yeniden okuma, dosya değişikliğiyle yenileme, ortak alandan planlı yükleme ve geçici bildirim port-notes'ta tanımlı değildi.

Brief uyarınca `memory-bank/` ve golden dosyaları düzenlenmedi. Git durumu değiştirilmedi.
Doğrulama sonunda `CARGO_TARGET_DIR=/tmp/kaje-target-030 cargo clean` 23.036 dosyayı temizledi. Hedef dizinin kaldırıldığı doğrulandı.
