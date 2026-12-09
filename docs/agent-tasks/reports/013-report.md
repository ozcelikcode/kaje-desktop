# 013 — Sıralama oturum modeli `kaje-core::session` — Rapor

## Değişen dosyalar
- `crates/kaje-core/src/session.rs` (yeni)
- `crates/kaje-core/src/lib.rs` — yalnız `pub mod session;`
- `crates/kaje-core/src/pipeline.rs` — `build_bulletin` davranışı aynı; gövdesi üç `pub(crate)` yardımcıya bölündü (aşağıda)
- `crates/kaje-core/tests/session.rs` (yeni, 15 test)
- Yeni bağımlılık yok. `kaje-app`, `kaje-platform`, `legacy`, `samples`, `memory-bank`, golden dosyalarına dokunulmadı. git ile durum değiştirilmedi.

## Kabul kriterleri
| Kriter | Durum | Kanıt |
|---|---|---|
| Senaryo testleri geçer, hiçbir yükleme `Err` döndürmez | PASS | `cargo test -p kaje-core --test session` → `test result: ok. 15 passed; 0 failed`. `set_ranking` imzası `-> RankingCheck` (Result değil); 13/16/04-SUBAT/boş plan senaryolarının hepsi yükler |
| Mevcut golden testleri 0 fark | PASS | `cargo test --workspace` → pipeline_golden 1, ranking_golden 1, extract_golden 2, fixtures_golden 6, docx_golden 1, text_golden 1 — hepsi `ok` |
| `cargo fmt --all --check` | PASS | `FMT_OK` |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished dev profile` (uyarı yok) |
| `cargo test --workspace` | PASS | bütün `test result: ok`, 0 failed |
| Windows hedefinde `kaje-core` derlenir | PASS | `cargo check -p kaje-core --target x86_64-pc-windows-msvc --all-targets` → `Finished` |

## Testlerin kapsadığı senaryolar (04 Şubat örneği, saat 2026-02-04 12:32)
- `13 SIRALAMA.docx`: uyarı yok, `<date>2026-02-04</date>`, `<bulletin>13:00:00</bulletin>`.
- `16 SIRALAMA.docx`: tek `WrongBulletin {expected: gunun-icinden, got: dunya-bulteni}`, 23 satır yüklenir, `<bulletin>16:00:00</bulletin>`.
- `04-SUBAT-SIRALAMA.docx`: `BulletinUnknown {expected: 13}`, `<bulletin>13:00:00</bulletin>`.
- Planda hiç bülten yok: `SessionWarning::NoBulletinSlot`, `<bulletin>00:00:00</bulletin>`, tarih yükleme günü.
- Özet: `news 1, blocks 23, kj 64, rows 23, transferred 23, missing 0, review 3, duplicate 0, empty_alt 0`.
- D11 vurgu: `EGE'DE GÖÇMEN FACİASI OLDU` → `OLDU` dışında hepsi `true`.
- Elle eksik + öneriler: `pick_block(1, 0)` → `taken_from: Some(0)`; satır 0 `Missing`; `suggestions(0,5)` ilk öğe blok 0 (skor 0.75, `used_by: Some(1)`), skor azalan; limitsiz 23 blok (eşik altı dahil); `all_blocks()` kullanım bilgisi.
- Kural 6: geri alma, otomatik satırdan alma (o satır `Missing`), blok tekrar kullanılmıyor.
- Aynı satıra aynı blok: görünüm değişmez.
- Tipli hatalar: `NoRanking`, `RowOutOfRange`, `BlockOutOfRange`, `Manual(IncompletePairs/NoValidPair)`, `NewsOutOfRange`, `DuplicateRow`.
- D9: manuel KJ (küçük harf girdi → `ISLAK BOTTA 14 KİŞİ ÖLDÜ`) haber dosyası temizlenip yeniden eklenince korunur; yeni sıralama yüklenince silinir.
- XML'deki 128 ÜST/ALT alanının hepsi `tr_upper` ile aynı.
- `TagCase::Upper` + yeni şablon id ayarla `set_settings`.
- Panel araması Türkçe harf/boşluk duyarsız (`insan hakları` = `İNSAN  HAKLARI`), `only_missing`.
- Haber dosyası tarih uyarısı (`05 ŞUBAT 2026.docx` 4 Şubat'ta → `WrongDate`), dosya silinince kalkar.
- NFD tekrar başlık (D16), boş anahtarlı başlık (`***`, manuel satır indeksine bağlanır), 6000 karakterlik başlık.

## Public API (Faz 4.3 için)
```rust
pub struct SessionSettings { pub schedule: ScheduleConfig, pub tag_case: TagCase, pub type_: String, pub template_id: String }
RankingSession::new(settings, clock: Box<dyn Clock + Send + Sync>) -> Self
settings(&self) -> &SessionSettings;  set_settings(&mut self, SessionSettings)
add_news(&mut self, name, Document);  remove_news(&mut self, idx) -> Result<(), SessionError>;  clear_news(&mut self);  news_names(&self) -> Vec<&str>
set_ranking(&mut self, name, Document, now: NaiveDateTime) -> RankingCheck;  ranking_name() -> Option<&str>;  ranking_check() -> Option<&RankingCheck>
output(&self) -> &BulletinOutput;  rows() -> Vec<RowView>;  row(i) -> Option<RowView>
suggestions(&self, row, limit) -> Vec<Suggestion>;  all_blocks() -> Vec<BlockView>
pick_block(&mut self, row, block) -> Result<PickOutcome, SessionError>   // PickOutcome { taken_from: Option<usize> }
assign_manual(&mut self, row, Vec<(String,String)>) -> Result<(), SessionError>;  clear_manual(row) -> Result<(), SessionError>;  manual_pairs(row) -> Option<&[(String,String)]>
summary() -> Summary;  xml_text() -> String;  warnings() -> Vec<SessionWarning>;  filter_rows(query, only_missing) -> Vec<usize>
RowView { order, header, quality, matched_block, header_tokens: Vec<(String,bool)>, kj_preview: Vec<(String,String)>, duplicate_of }
Suggestion { block_index, score, headline, used_by }   BlockView { block_index, headline, source, kj_lines, used_by }
Summary { news_count, block_count, kj_count, rows, transferred, missing, review, duplicate, empty_alt }
SessionWarning { Ranking(ScheduleWarning), News { file, warning }, NoBulletinSlot }  — Display Türkçe
SessionError { NoRanking, NewsOutOfRange, RowOutOfRange, BlockOutOfRange, DuplicateRow, Manual(ManualKjError) } — thiserror, Türkçe
```

## Diğer modüllerdeki genişletmeler
- `pipeline.rs`: `build_bulletin` gövdesi `pub(crate) fn match_candidates`, `pub(crate) fn ranking_rows`, `pub(crate) fn assemble_bulletin(extract, orders, headers, matches, manual: Vec<Option<Vec<XmlItem>>>, header)` olarak bölündü. `assemble_bulletin` manuel öğeleri olan satırı `Manual` kalitesiyle `Items` yazar (önceden `quality(.., false)` sabitti). Public API değişmedi; golden testler aynı.

## Brief sözleşmesinden sapmalar (müdür onayı gerekli)
1. **`pick_block` dönüşü** `Result<(), SessionError>` yerine `Result<PickOutcome, SessionError>`: brief aynı maddede "bu bilgi dönülür" diyor; `()` bunu taşıyamaz.
2. **`assign_manual` hatası** `ManualKjError` yerine `SessionError` (içinde `Manual(ManualKjError)` `#[from]`): sıralama yok / satır aralık dışı / D16 tekrar satırı `ManualKjError` ile ifade edilemiyor; `xml.rs`'e varyant eklemek daha büyük sözleşme değişikliği olurdu.
3. `remove_news`, `clear_manual` aralık dışı indekste `Err` döner (brief dönüş tipi belirtmemişti).
4. `filter_rows(query, only_missing)` satır indeksleri döner; `only_missing` ikinci parametre.
5. Kurucu bir `Clock` alır: `add_news(name, Document)` imzasında `now` yok, haber dosyası tarih kontrolü (`check_news_file`) için bugünün tarihi gerekiyor. `set_ranking` brief'teki gibi `now` alır.

## Açık kararlar (verdiğim varsayımlar)
- **Seçilen bloğun kalitesi:** kullanıcının `pick_block` ile seçtiği satır `RowView.quality = Manual` (skora göre Low/Review gösterilmesi kullanıcının onayını yok sayardı). `output().rows[i].quality` ise skora göre kalır; arayüz `rows()` kullanmalı.
- **Manuel KJ önceliği:** manuel girişi olan satır bloğunu bırakır (blok boşa düşer, önerilerde `used_by: None`). Haber dosyası değişip satıra uyan blok gelse bile manuel kazanır; `clear_manual` ile otomatiğe döner. `pick_block` satırın manuelini, `assign_manual` satırın seçimini siler (ikisi birden olmaz).
- **Seçimler (pick) haber dosyası değişince sıfırlanır** (blok indeksleri kayar); manuel KJ'ler korunur (D9). Yeni sıralamada ikisi de sıfırlanır.
- **Blok alma zinciri:** otomatik eşleşmiş satırdan alınan blok → o satır `Missing` (yeniden otomatik eşleştirme yok, zincirleme değişiklik olmasın). Seçimle almış satırdan geri alınırsa o satırın seçimi kalkar ve otomatik bloğu boştaysa ona döner.
- Seçimi geri almak için ayrı `clear_pick` yok (YAGNI); gerekirse eklenir.
- `NoBulletinSlot` durumunda `<date>` yükleme anının tarihi.
- `xml_text()` sıralama yüklenmemişse boş string.
- `filter_rows` sıra no + başlık + XML'e gidecek KJ metninde arar (legacy Panel3+Panel4 metnine yakın).
- Tekrar (D16) satırına `pick_block`/`assign_manual` → `DuplicateRow` hatası.
- Normalize anahtarı boş başlık (`***`) manuel girişi satır indeksine bağlanır (aynı sıralama yüklüyken satırlar sabit).

## Port-notes farkları
- §5.3 / D9: legacy manuel girişleri yalnız eksik bloğa izin veriyordu; yeni modelde eşleşmiş satıra da manuel girilebilir ve bloğu bırakır. port-notes'ta bu yok.
- D10/Q4: "kullanılmış blok seçilirse önce eski satırdan alınır" seçeneği uygulandı; seçimin haber dosyası değişince sıfırlanması port-notes'ta yazılı değil.
- §6: kullanıcı seçimi satırın `Manual` kalitesi port-notes'ta tanımlı değil (legacy'de seçim yoktu).
- D1: bülten bulunamazsa `00:00:00` + uyarı davranışı port-notes D1'de yok (productContext/brief'te var).

## Atlananlar
- Arayüz bağlantısı (Faz 4.3) ve XML dosyaya yazma (D12, platform/app işi) — kapsam dışı.
- Girdi boyut sınırı: oturum DOCX okumaz; boyut sınırı `docx` modülünde.
