# 006 — `kaje-core::extract` raporu

Ajan: Claude Opus 5.5 (Claude Code alt ajanı) · Worktree: `kaje-wt-006` · Tarih: 2026-12-09
Okunan: `AGENTS.md`, brief `006-extract.md`, ana depodaki güncel `memory-bank/port-notes.md` (§3, §10, §12), golden JSON'lar, `legacy/web/assets/kaje.js` 307–628 ve 632–760, `tools/golden-harness/run.mjs` (uyarı yakalama).

## Değişen dosyalar
- `crates/kaje-core/src/extract.rs`: modül ve 20 birim testi.
- `crates/kaje-core/tests/extract_golden.rs`: yeni golden testi.
- `crates/kaje-core/tests/common/mod.rs`: yeni ortak yardımcılar (NFC adlı örnek haritası, golden yolları, `paths`).
- `crates/kaje-core/tests/docx_golden.rs`: yalnız ortak yardımcıya geçirildi; mantık aynı, hâlâ 7/7 dosyada 0 fark.
- Cargo.toml / Cargo.lock değişmedi. **Yeni bağımlılık yok** (`unicode-normalization` zaten bağımlılıktı).

## API
- `NewsBlock { headline, match_headline, kj_lines, source }` ve `is_dsf()`, `source_label()`. Golden `blocks` alanlarının hepsi bunlar; golden'da `rawText` yok, legacy'de de hiçbir yerde okunmuyor, bu yüzden eklenmedi.
- `ExtractResult` alanları:
  - Legacy: `blocks`, `empty_kj_warnings: Vec<EmptyKjWarning{headline: Option, kj_text, source}>`, `empty_alt_indices: Vec<usize>`.
  - D8: `empty_alt_kj: Vec<EmptyAltKj{kj_line, headline, source, block_index, reason}>`; `reason` = `TrailingDash | EmptyAfterPipe | NoSeparator`.
  - Ek: `orphan_kj_lines`, `headless_kj_groups{kj_lines, source, merged_into}`.
- `extract_blocks(&Document, &str) -> ExtractResult` ve `extract_many(&[(String, Document)]) -> ExtractResult` (D5: seçim sırası, blok indeksleri kaydırılır).
- Saf ve hatasız fonksiyonlar: `Result` gerekmiyor. Kodda `unwrap`/`expect` yok, girdiye bağlı indeksleme yok.
- `parts.upper || line` geri dönüşü `push_group` içinde (`match_headline`); §12'ye uygun.
- DSF yalnız `is_dsf()` / `source_label()` ile taşınıyor; çıkarımı etkilemiyor.

## Kabul kriterleri
| Kriter | Durum | Kanıt |
|---|---|---|
| 7 örnek: blok sayısı, headline/match_headline/kj_lines/source, boş KJ uyarıları golden ile 0 fark | PASS | `cargo test -p kaje-core --test extract_golden -- --nocapture` → her golden için "0 fark", `test result: ok. 2 passed` |
| Birim testler geçer; bozuk/boş `Document`'ta panik yok | PASS | `cargo test -p kaje-core --lib extract` → `test result: ok. 20 passed`. `bos_ve_bosluklu_belge_panik_yok` boş belge, boşluk/BOM, yalnız `***` ve `KJ:` girdilerini; `cok_uzun_metin` 100 000 karakterlik girdiyi kapsıyor |
| fmt, clippy `-D warnings`, `cargo test --workspace` temiz | PASS | `cargo fmt --all --check` → çıkış 0; clippy → "No issues found"; workspace: kaje-core lib 71, docx_golden 1, extract_golden 2, smoke 1, text_golden 1, platform 1 geçti, 0 hata |

### Dosya başına sayılar (golden = çıkan, fark 0)
| Golden | DOCX | Blok | KJ | Boş KJ uyarısı | empty_alt_indices |
|---|---|---|---|---|---|
| 04-subat-haber | 04 ŞUBAT 2026.docx | 23 | 64 | 0 | [] |
| 04-subat-siralama-esleme | 04 ŞUBAT 2026.docx (news_file) | 23 | 64 | 0 | [] |
| 05-subat-haber | 05 ŞUBAT 2026.docx | 7 | 17 | 0 | [] |
| dunya-ajandasi-kjler | DÜNYA AJANDASI KJ'LER.docx | 3 | 18 | 0 | [] |
| hafta-basi-13-07-2026 | HAFTA BAŞI 13.07.2026.docx | 0 | 0 | 0 | [] |
| rehberde-gundem-03-07-2026 | REHBER'DE GÜNDEM 03.07.2026.docx | 6 | 23 | 0 | [] |
| rehberde-gundem-17-07-2026 | REHBER'DE GÜNDEM 17.07.2026.docx | 0 | 0 | 0 | [] |
| (golden yok) | 04-SUBAT-SIRALAMA.docx | 0 | — | 0 | — |

- 7 DOCX'in 6'sının extract golden'ı var. `04-SUBAT-SIRALAMA.docx` bir sıralama dosyası ve extract golden'ı yok. Test bu dosyada blok ve uyarı çıkmadığını doğruluyor; satırların hiçbiri `KJ` önekli değil, bu yüzden legacy de blok üretemez.
- Golden'ların hepsinde `empty_kj_warnings` ve `empty_alt_indices` boş. Bu iki alanın dolu olduğu durum yalnız birim testlerle doğrulandı; golden'la karşılaştırma yapılamadı.
- Golden testin gerçekten hata yakaladığı mutasyonla doğrulandı: başlık oranı eşiği 0.70 → 0.95 yapılınca 4 golden'da fark çıktı. KJ uzunluk eşiği `> 5` → `> 6` yapılınca birim testi düştü; örneklerde 6–20 karakterlik KJ olmadığı için golden bunu tek başına yakalamıyor. İki mutasyon da geri alındı.

## Birim test kapsamı
- Eksik `***` kurtarma: kalın, `Heading` stili; kalın olmayan veya metadata satırında kurtarma yok.
- Spot satırı (KJ'den önce) bölmüyor.
- `KJ:`, `Kj :`, `kj `, `k j:`, NBSP önekleri; `KJmetin`, `KJ:`, `KJ :`, satır sonu içeren ve Kiril `Қ` girdileri.
- Tire, uzun tire (—) ve en tire (–) ile biten KJ: atılır ve başlıkla ya da başlıksız uyarılır.
- `|` ile biten ve ayraçsız KJ: D8 birleşik listesi ve legacy `empty_alt_indices`.
- ≤5 karakter KJ; Türkçe "ŞĞÜÖÇ" bayt değil karakter sayılıyor.
- Blok içi tekrar (locale'siz küçültme: `AYNI`≡`ayni`, `aynı` ayrı); bloklar arası tekrar serbest.
- Başlıksız blok: KJ'ler sonraki bloğa taşınıyor; dosya sonunda kayboluyor.
- Yetim KJ, KJ'siz blok, başlık eşikleri (15/16 karakter, `’` ve noktalama sayılmıyor).
- NFD girdi, metadata regex'i (`EDİTÖR` / `Editör` / `EDITÖR`), 100k karakterlik girdi.
- `extract_many` indeks kaydırma, `source_label`.

## Port-notes farkları (müdüre; port-notes düzenlenmedi)
1. **§3.2 eksik/yanlış: başlıksız bloğun KJ'leri her zaman kaybolmuyor.**
   - `***` satırında `pushCurrentGroup` yalnız `inBlock && currentHeadline` ise çağrılıyor; başlıksız blokta `currentGroup` ve `addedLines` sıfırlanmıyor.
   - Sonuç: başlıksız bloğun KJ'leri **sonraki başlıklı bloğa ekleniyor**. O bloğun `match_headline`'ı da bu devralınan ilk KJ'den hesaplanıyor.
   - Satırlar yalnız dosya sonuna kadar başlık gelmezse kayboluyor.
   - Parite için birebir taşındı ve `headless_kj_groups.merged_into` ile raporlanıyor.
   - Aynı sebeple blok içi tekrar kümesi de devrediliyor.
2. **§3.1 adım 2:** `***` içeren satır blok açık olsa bile başlıksızsa yukarıdaki devralmaya yol açıyor; not edilmeli.
3. **NFC girişi:**
   - Değişiklik: paragraf metni çıkarımdan önce NFC'ye çevriliyor. §2 "girişte NFC normalizasyonu yapılmalı" diyor; D-NFC ise yalnız `tr_lower`/`tr_upper` için yazılmış.
   - Sonuç: NFD girdide legacy'den farklı; başlık oranı doğru hesaplanıyor ve çıktı NFC oluyor.
   - Golden farkı 0. §12'ye "extract girişte NFC" olarak eklenmesi önerilir.
4. **Uzunluk ölçüsü:** brief gereği `chars().count()` kullanıldı. JS UTF-16 sayar; yalnız BMP dışı karakterde (emoji) fark doğar. Bilinçli kabul olarak not edilmeli.
5. **D8 sınıflandırması netleştirildi:**
   - `EmptyAfterPipe` = `|` var ve ikinci parça boş. Bu `"A||B"` girdisini de kapsar; `has_empty_alt_kaje` bu girdiyi yakalamaz.
   - `NoSeparator` = `|` yok ve `split_kj` alt kısmı boş.
   - Legacy `empty_alt_indices` ayrı korunuyor. ≤3 karakterlik dolu ALT_KJ "boş" sayılmıyor; bu XML modülünün kuralı.
6. **`rawText`:** §0 tablosunda `raw_text` öneriliyor ama legacy'de hiçbir yerde okunmuyor ve golden'da yok, bu yüzden taşınmadı (YAGNI). KJ arama indeksi isterse eklenebilir.
7. **Metadata regex (`/i`, u bayraksız):**
   - `İ` yalnız `İ` ile eşleşiyor; `Ö`/`ö` eşleşiyor.
   - Sonuç: `EDİTÖR:` ve `edİtör:` atlanıyor; `Editör:` ve `EDITÖR:` atlanmıyor.
   - §3 tuzaklar notuyla uyumlu; yalnız `ö` ayrıntısı eksik.
8. **"Eksik `***` kurtarıldı" uyarısı:** legacy yalnız console'a yazıyor; Rust'ta raporlanmıyor. UI'da gösterilecekse ayrı alan gerekir. Açık karar.

## Atlananlar
- `text.rs` ve `docx.rs`'de hata bulunmadı, dokunulmadı.
- `memory-bank` güncellemesi brief gereği yapılmadı (müdür işler).
- git ile durum değiştiren komut çalıştırılmadı.
- Yeni dış kütüphane API'si kullanılmadığı için context7 / docs.rs kontrolü gerekmedi.

## Açık riskler
- Boş KJ ve kurtarma yollarının gerçek DOCX'te golden kanıtı yok; örneklerde bu durum yok. Uyarılı bir örnek dosyayla harness çalıştırılması önerilir.
