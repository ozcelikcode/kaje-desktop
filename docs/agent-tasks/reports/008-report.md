# 008 — XML üretimi + uçtan uca boru hattı — Rapor

**Ajan:** Claude Opus 5.5 (medium), worktree `kaje-wt-008`. git ile durum değiştiren komut çalıştırılmadı.

## Değişen dosyalar
- `crates/kaje-core/src/xml.rs` — `TagCase`, `XmlHeader`, `new_template_id`, `XmlItem` (alanlar özel; yalnız `XmlItem::new` / `XmlItem::from_kj_line` ile kurulur → kural 6 tip düzeyinde), `RowOutput`, `BulletinXml` (+ `items()`), `render`, `ManualKjError`, `manual_items`. 2 iç birim testi.
- `crates/kaje-core/src/pipeline.rs` (yeni) — `build_bulletin`, `BulletinOutput { xml, rows: Vec<RowReport>, missing_rows, duplicate_rows, extract }`, `empty_alt_kj()` (D8), `RowReport { order, header, matched, duplicate_of, quality, skipped_kj_lines }`.
- `crates/kaje-core/src/lib.rs` — yalnız `pub mod pipeline;`.
- `crates/kaje-core/tests/pipeline_golden.rs` (yeni) — 04 Şubat uçtan uca.
- `crates/kaje-core/tests/xml_rules.rs` (yeni) — 13 test.
- `tests/common/mod.rs` değişmedi (mevcut `crate_dir`, `nfc`, `sample_docx_by_nfc_name` yeterli). Yeni bağımlılık yok (`roxmltree` zaten normal bağımlılık; API context7 ile kontrol edildi).

## Kabul kriterleri
| Kriter | Durum | Kanıt |
|---|---|---|
| 04 Şubat uçtan uca: 64 öğe, `(no, üst, alt)` golden ile 0 fark; eksik 0 | **PASS** | `cargo test -p kaje-core --test pipeline_golden -- --nocapture` → `64/64 öğe golden ile aynı; eksik satır 0`, `1 passed`. Golden üst/alt `tr_upper` sonrası karşılaştırıldı; `missing_rows == missing_indices == []`; 23 satır, tekrar yok. |
| Başlık biçimi legacy ile birebir (sabit değerler) | **PASS** | Aynı test: `render` ilk 7 satırı `<?xml version="1.0" encoding="UTF-8"?>`, `<bulletin>`, `<id>00007</id>`, `<date>2026-02-04</date>`, `<type>NEWS</type>`, `<bulletin>12:32:00</bulletin>`, `<items>` (tarih/saat/tür golden başlığından, id sabit). `render_tam_metin_kucuk_etiket` başlık dahil bütün metni bayt düzeyinde kontrol eder (`<items>\n\n\n` legacy ile aynı). |
| roxmltree ile ayrıştırılabilir; boş/kısa ALT_KJ özellik testi | **PASS** | `xml_rules`: `13 passed`. `ozellik_bos_kisa_harfsiz_alt_kj_asla_yazilmaz`: LCG ile 200 rastgele KJ satırı (boşluk türleri, BOM, NBSP, `-`/`–`/`—`/`|`, harfsiz, âîû, NFD, `&<>`) → her öğe ve render+roxmltree ayrıştırması sonrası her ÜST/ALT_KJ > 3 karakter ve harf içerir. Golden testte de 64 `<news>` roxmltree ile sayıldı. |
| fmt, clippy `-D warnings`, `cargo test --workspace`, Windows derlemesi | **PASS** | `cargo fmt --all --check` → çıktı yok (OK); `cargo clippy --workspace --all-targets -- -D warnings` → sorun yok; `cargo test --workspace` → `105 passed (12 suites)`; `cargo check -p kaje-core --target x86_64-pc-windows-msvc` → `Finished`. |

Diğer brief maddeleri testleri: `tag_case_buyuk_yalniz_news_ve_no`, `kacis_ve_ayristirma`, `baslik_degerleri_kacirilir`, `tr_upper_uygulanir_nfd_dahil` (`istanbul`→`İSTANBUL`), `kj_satiri_bolme_kurallari`, `nfd_girdi_nfc_sonrasi_sayilir`, `template_id` (`7`→`00007`, `u32::MAX`→`67295`), `manuel_kj_kurallari` (biri boş → `IncompletePairs{rows}`, ikisi boş yok sayılır, kısa/harfsiz atlanır, geçerli yok → `NoValidPair`; Türkçe mesajlar legacy ile aynı), `d16_tekrar_satiri_ciktida_yok`, `bos_girdi_panik_yok`, `cok_uzun_metin`.

## Tasarım notları
- `render` kanonik biçimi: legacy başlık birebir; öğe biçimi legacy (`<news>\n<no>..</no>\n<ÜST_KJ>..</ÜST_KJ>\n<ALT_KJ>..</ALT_KJ>\n</news>\n`); her satırın öğelerinden sonra **bir** boş satır (legacy ham hali `\n\n\n\n\n`, kopya hali DOM'a bağlı — §5.2 "yapısal" karşılaştırma); kapanış `</items>\n</bulletin>\n` (sonda LF). LF, UTF-8, BOM yok.
- `RowReport.quality` artık XML ile tutarlı: eşleşen blokta yazılabilir öğe yoksa `Missing` (bkz. "Ek: kalite Missing düzeltmesi").
- Saat/dosya adı kontrolü yok (Faz 2). Tarih/saat/id çağırandan gelir.

## Port-notes farkları (müdür işlesin; port-notes düzenlenmedi)
1. **Yazma kuralı NFC/büyük harf sonrası uygulanır (yeni).** Özellik testi gerçek bir açık buldu: `"!?S\u{0327}"` ham halde 4 karakter, NFC+`tr_upper` sonrası `"!?Ş"` 3 karakter → kural ham metne uygulanırsa XML'e 3 karakterlik ALT_KJ yazılıyordu. `XmlItem::new` kuralı yazılacak metne uygular. Legacy (ham UTF-16 sayımı) NFD girdide farklı sonuç verir; D-NFC ile uyumlu. Port-notes §5.1'e eklenmeli.
2. **Başlık değerleri kaçırılır.** Legacy `id/date/type/bulletin`'i kaçırmadan yazıyordu; `type_` ayardan geldiği için `escape_xml_text` uygulanıyor (normal değerlerde fark yok).
3. **Kanonik gövde düzeni** (yukarıda) port-notes'ta tanımlı değil; §5.2 "yeni uygulama kanonik biçimi kendisi tanımlar" diyor — seçilen biçim yazılmalı.
4. **Doğrulama ile XML eksikliği ayrışıyor (legacy hatası, karar gerek).** Eşleşen bloktaki satırların hepsi yazma kuralına takılırsa (ör. tek satır `ÜST - ab`), legacy `runAutomaticVerification` satırı yine success/warning sayar (yalnız boş olmayan satır arar), oysa `updatePanel4` onu "HABER BULUNAMADI" yapar. Pipeline legacy'yi koruyor: `quality` Exact/Review olabilirken satır `missing_rows` içinde ve `RowOutput::Missing`. Öneri: bu durumda `quality = Missing` (ranking'e `has_nonempty_kj` yerine "yazılabilir öğe var mı" verilerek).
5. **D16 + eksik ilk satır:** ilk geçiş eşleşmezse tekrar satırı yine `Duplicate` olur (eksik sayılmaz, bulanık eşleşme denenmez). Kullanıcı tek "eksik" görür; D16 metni bu kenarı söylemiyor.
6. **`parts.upper || line` geri dönüşü XML'de:** `| alt metin` gibi satırda ÜST_KJ = satırın kendisi (`| ALT METİN`) yazılır — legacy ile aynı, korunuyor; port-notes §5.1'de açıkça yazmıyor.
7. **§5 "Hedef modül" satırı eskimiş:** `render(header, rows)` + `OutputRow = Matched|Manual|Missing` öneriyor; uygulanan sözleşme brief'teki `render(&BulletinXml)` + `RowOutput = Items|Missing|Duplicate` (manuel öğeler `Items` ile gelir).
8. **Yeni rapor alanı `skipped_kj_lines`:** D8 yalnız boş ALT_KJ'yi listeler; kısa (≤3) / harfsiz ALT'lı satırlar hiçbir raporda görünmüyordu. Satır başına "XML'e yazılmayan KJ satırları" eklendi.

## extract / ranking'de bulunan hatalar
- `extract`, `ranking`, `text` içinde golden'ı bozan hata bulunmadı (64/64, 23/23).
- Yukarıdaki madde 4 bir **semantik tutarsızlık** (ranking `RowMatch::quality` girdisi legacy'den birebir; hata legacy'de). Madde 1 `xml` içinde düzeltildi; `text::tr_upper`/`split_kj` doğru çalışıyor.

## Atlananlar
- `tests/common/mod.rs`'e ekleme gerekmedi.
- `memory-bank/progress.md` / `activeContext.md` güncellenmedi (brief `memory-bank/**` dokunma diyor; müdür işler).
- Windows için yalnız `x86_64-pc-windows-msvc` `cargo check` yapıldı (test çalıştırılmadı).

## Ek: kalite Missing düzeltmesi
**Karar:** Müdür, port-notes farkı 4'teki öneriyi kabul etti. Eşleşen bloğun bütün KJ satırları yazma kuralına takılıp satır XML'de eksik kalıyorsa satırın kalite sınıfı `Missing` olur; kullanıcı satırı eksik görür ve manuel KJ ekleyebilir.

**Red:** Önce `crates/kaje-core/tests/xml_rules.rs::degisiklik_kalite_missing_tum_satirlar_elenince` eklendi. Tam eşleşen bloğun satırları `GÖÇMEN FACİASI - ab` ve `GÖÇMEN FACİASI - 1234`. Düzeltmeden önce test şu çıktıyla başarısız oldu: `assertion left == right failed  left: Exact  right: Missing`.

**Düzeltme:** `crates/kaje-core/src/pipeline.rs` artık `RowMatch::quality`'ye `has_nonempty_kj` (boş olmayan satır var mı) yerine `!items.is_empty()` (XML'e yazılabilir öğe var mı) veriyor. `ranking.rs` değişmedi. Bu durumda `quality`, `missing_rows` ve `RowOutput::Missing` her zaman aynı sonucu verir. Kullanılmayan `js_trim` içe aktarması kaldırıldı.

**Green / kanıt:**
- `cargo fmt --all --check`: OK
- `cargo clippy --workspace --all-targets -- -D warnings`: temiz
- `cargo test --workspace`: hepsi geçti (106 test). `xml_rules` 14/14, `degisiklik_kalite_missing_tum_satirlar_elenince ... ok`.
- Golden testlerde 0 fark: `pipeline_golden` (64/64 öğe, eksik 0, hiçbir satırın kalitesi Missing değil) ve `ranking_golden` (23/23) geçiyor.

**Port-notes için:** Legacy `runAutomaticVerification` bu durumda success/warning veriyordu. Yeni davranış `Missing`. Gerekçe: XML ile doğrulama ekranı aynı şeyi göstermeli; müdür kararı. Bu farkın port-notes §6 / §12'ye işlenmesi gerekiyor.
