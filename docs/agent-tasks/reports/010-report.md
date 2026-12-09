# 010 — Haftalık bülten planı, beklenen bülten ve dosya uyarıları

## Değişen dosyalar

- `crates/kaje-core/src/schedule/model.rs` yedi günlük varsayılanı, tarihe özel değişiklikleri, Türkçe doğrulama hatalarını ve TOML okuma/yazmayı ekler. Aynı tarihe ait değişiklikler yapılandırmadaki sırayla uygulanır. Doğrulama, değişiklikler sonunda oluşan günü de denetler.
- `crates/kaje-core/src/schedule/expected.rs` bitiş dakikası dahil beklenen bülteni seçer, gerektiğinde 14 gün ileriye bakar ve sistemin yerel saatini `Clock` üzerinden sunar.
- `crates/kaje-core/src/schedule/gate.rs` sıralama için XML bülten dilimini ve Türkçe uyarıları döndürür. Haber kontrolü, tanınan tarihin bugünle uyuşmazlığını bildirir.
- `crates/kaje-core/src/schedule/mod.rs` üç modül bildirimi ve ilgili `pub use` satırlarını ekler.
- `crates/kaje-core/tests/schedule_plan.rs` 12 entegrasyon testi ekler. `expected.rs` içinde takvim üst sınırı için bir birim testi bulunur.
- `Cargo.toml`, `crates/kaje-core/Cargo.toml` ve `Cargo.lock` TOML okuma ve yazma için `kaje-core`'a doğrudan `toml` bağımlılığı ekler. Workspace sürümü `=1.2.3` olarak sabitlendi. Kilit zaten `1.2.3+spec-1.1.0` sürümünü içeriyordu ve tek fark doğrudan bağımlılık kaydıdır. Crates.io dizini 25 Kasım 2026 yayınının geri çekilmediğini gösterdi. Paket bildirimi MIT veya Apache-2.0 lisansını ve Rust 1.85 tabanını gösterdi. Bağımlılığın güncel yayınları, açık konuları ve kullanılan API'leri kontrol edildi. [Crates.io dizini](https://index.crates.io/to/ml/toml) · [TOML belgeleri](https://docs.rs/toml/latest/toml/) · [Bakım kayıtları](https://github.com/toml-rs/toml/issues)
- `docs/agent-tasks/reports/010-report.md` bu raporu ekler.

## Kabul kriterleri

| Ölçüt | Durum | Komut ve belirleyici çıktı |
|---|---|---|
| Briefteki tablo senaryoları | PASS | `cargo test --workspace` → `schedule_plan`: `test result: ok. 12 passed; 0 failed`. Takvim üst sınırı birim testi de `ok`. |
| `check_*` bilgi amaçlı çalışır ve paniksiz sonuç döndürür | PASS | `cargo test --workspace` → `wrong_bulletin_warns_but_xml_uses_the_recognized_slot_today ... ok`, `absent_recognized_slot_warns_and_date_warnings_are_independent ... ok`, `ranking_unknown_and_ambiguous_use_expected_slot_and_warn ... ok`. API'ler doğrudan `RankingCheck` ve `Vec<ScheduleWarning>` döndürüyor. |
| TOML gidiş-dönüş eşitliği ve geçersiz plan için Türkçe hata | PASS | `cargo test --workspace` → `toml_round_trips_empty_lists_and_each_change_with_unicode ... ok`, `toml_rejects_empty_malformed_and_oversized_text ... ok`, `validation_reports_weekday_and_bulletin_errors_in_turkish ... ok`. |
| Biçim | PASS | `cargo fmt --all --check` → çıkış 0, çıktı yok. |
| Clippy | PASS | `cargo clippy --workspace --all-targets -- -D warnings` → ``Finished `dev` profile [unoptimized + debuginfo] target(s) in 22.71s``. |
| Workspace testleri | PASS | `cargo test --workspace` → çıkış 0. Toplam 126 test geçti, hata ve atlanan test sayısı 0. Çekirdek birim testleri `86 passed; 0 failed`. |
| Workspace derlemesi | PASS | `cargo build --workspace --locked --offline` → ``Finished `dev` profile [unoptimized + debuginfo] target(s) in 32.76s``. |
| Windows hedefinde `kaje-core` derlemesi | PASS | `cargo build --locked --offline --target x86_64-pc-windows-msvc -p kaje-core --target-dir target/windows-verification` → ``Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.29s``. Çıktı `target/windows-verification/x86_64-pc-windows-msvc/debug/libkaje_core.rlib`. |
| Diff denetimi | PASS | `git diff --check` → çıkış 0, çıktı yok. |

İlk çalıştırmada `cargo test --offline -p kaje-core --test schedule_plan` kod eklenmeden önce `error[E0432]: unresolved import kaje_core::schedule::expected` ve diğer iki modülün aynı hatasıyla durdu. Modüller eklendikten sonra hedefli komut `12 passed; 0 failed` döndürdü.

## Tablo senaryoları

Aşağıdaki senaryoların tümü `cargo test --workspace` çıktısında ilgili test için `ok` verdi.

| Senaryo | Sonuç | Test |
|---|---|---|
| Varsayılan sekiz bülten, saatleri, kimlikleri ve takma adları | Yedi günün tamamı ürün tablosuyla eşleşti. | `default_week_matches_product_table_and_aliases` |
| 12:32, 13:10, 14:45 | Sırasıyla 13:00, 13:00, 15:00. | `expected_bulletin_uses_inclusive_end_minute_and_next_day` |
| 12:25:00, 12:25:59, 12:26:00 | Sırasıyla 12:00, 12:00, 13:00. | `expected_bulletin_uses_inclusive_end_minute_and_next_day` |
| 19:50:59, 19:51:00 | Sırasıyla bugünkü 19:00 ve ertesi günkü 08:00. | `expected_bulletin_uses_inclusive_end_minute_and_next_day` |
| Cumartesi ve tarihe özel istisnalar | Cumartesi ayrı plan, silme, saat kaydırma, ekleme, tarih yalıtımı ve başlangıca göre sıralama geçti. | `saturday_and_date_exceptions_change_only_their_own_days` |
| Boş günler ve takvim sınırı | Boş günler atlandı, 14. gün dahil ve 15. gün kapsam dışı. Chrono'nun son gününde arama taşmadı ve 23:59 dakikası seçilebildi. | `empty_days_stop_at_the_inclusive_fourteen_day_limit`, `last_representable_minute_can_still_have_a_bulletin` |
| 14:45'te 16:00 dosyası | Beklenen 15:00. `WrongBulletin` uyarısı çıktı ve XML dilimi bugünkü 16:00 oldu. | `wrong_bulletin_warns_but_xml_uses_the_recognized_slot_today` |
| Beklenen bültenle aynı tanınan kimlik | Beklenen dilim ertesi güne aitken XML dilimi de ertesi günü aldı. | `ranking_same_bulletin_uses_expected_slot_even_on_the_next_day` |
| Tanınmayan ve belirsiz bülten | İlgili uyarı çıktı ve XML dilimi beklenen 13:00 oldu. | `ranking_unknown_and_ambiguous_use_expected_slot_and_warn` |
| Bugünkü planda bulunmayan kimlik ve yanlış tarih | `NoBulletinToday` ile `WrongDate` birlikte döndü. XML dilimi boş kaldı. Haber denetimi yalnız tarih uyuşmazlığını bildirdi. Boş plan ve boş aday listesi de işlenebildi. | `absent_recognized_slot_warns_and_date_warnings_are_independent` |
| TOML gidiş-dönüş ve girdi sınırı | Boş listeler, üç istisna türü, Türkçe harfler, NFD, kontrol karakterleri ve 108.000 karakterlik takma ad aynen okundu. Boş, hatalı ve 1.048.576 karakteri aşan TOML metni reddedildi. | `toml_round_trips_empty_lists_and_each_change_with_unicode`, `toml_rejects_empty_malformed_and_oversized_text` |
| Bütün doğrulama hataları | Eksik ve tekrarlanan hafta günü, sıfır süre, gece yarısını aşan aralık, çakışma, yinelenen kimlik ve bilinmeyen kimliği silme/kaydırma hata üretti. İstisnaların oluşturduğu geçersiz gün de denetlendi. | `validation_reports_weekday_and_bulletin_errors_in_turkish`, `validation_applies_changes_in_order_and_checks_the_effective_day` |

## Port-notes farkları

- §5 ve D1, XML tarih ve saatinin bülten diliminden gelmesini öngörüyor. 010 brief'i dilim seçimini ayrıntılandırıyor. Aynı kimlikte beklenen gün kullanılır. Farklı kimlikte bugünkü tanınan dilim kullanılır veya o dilim yoksa `NoBulletinToday` döner. Tanınmayan ve belirsiz bültende beklenen dilim kullanılır. Arama sonuçsuz kalırsa beklenen dilim boştur. Çekirdek bu bilgiyi `slot_for_xml` üzerinden döndürür. §11 Q2'de açık görünen `HH:MM:SS` ve yerel tarih kararı productContext ve briefte kesinleşmiştir.
- D3 tanınamama durumunu genel olarak uyarı sayıyor. 010 brief'i tanınmayan ve belirsiz **bülten** için uyarı tanımlar. Tarih uyarısı yalnız tanınan tarih yerel bugünden farklıysa oluşur ve haber dosyalarında da geçerlidir. Tanınan dosya tarihi, XML dilimini seçen bülten kuralından bağımsızdır.
- D1 gece devrini örnekliyor. Bitiş dakikasının sonuna kadar mevcut bülteni seçme, bir bültenin bitiş dakikasında başlayan sonraki bülteni çakışma sayma, boş günleri atlama ve en çok 14 gün ileriye bakma ayrıntıları port-notes'ta yer almıyor.
- Yedi günlük düzenlenebilir varsayılan plan, sekiz bültenin takma adları, aynı tarihe ait istisnaların yapılandırma sırasıyla uygulanması ve sonuç gününün doğrulanması port-notes'ta yer almıyor.

## Kapsam ve açık kalan doğrulamalar

- **NOT VERIFIED — Windows üzerinde çalıştırma.** Doğrulama macOS üzerinde Windows MSVC hedefi için çekirdek kütüphane derlemesiyle sınırlıydı.
- Dosya adı tanıma 011 brief'ine, XML başlığına ve yükleme arayüzüne dilim bağlama sonraki entegrasyona ait. Bu görev tanıma sonucunu girdi olarak alıp XML dilimi ve uyarı döndürür. Arayüz değişikliği kapsam dışında olduğu için ekran görüntüsü alınmadı.
- Görev brief'i `memory-bank/**` düzenlemesini kapsam dışında bıraktığından proje hafızası için devir notları bu raporda yer alıyor. Ana depo ve diğer worktree'lerde değişiklik yapılmadı. Git yalnız okuma amaçlı kullanıldı.
