# 021 — KJ Arama çekirdeği: rapor

Ajan: Opus 5.5 (Claude Code alt ajanı), worktree `kaje-wt-021`, dal `task/021-search-core`. Commit yapılmadı.

## Değişen dosyalar
- Silindi: `crates/kaje-core/src/search.rs` (tek satırlık yer tutucu).
- Yeni: `crates/kaje-core/src/search/{mod,parse,index,scan}.rs`.
- `crates/kaje-core/src/repo/mod.rs`: yalnız eklemeli iki `pub(crate)` yardımcı (`is_skipped_name`, `is_link_or_hidden`); `list_dir` ile aynı gizleme kuralını taramada yeniden kullanmak için. Mevcut kod değişmedi.
- Yeni testler: `crates/kaje-core/tests/search_{parse,index,scan,perf}.rs`.
- `lib.rs`, `Cargo.toml`, `Cargo.lock` değişmedi (`pub mod search;` zaten vardı).

## Eklenen bağımlılık
Yok. `encoding_rs` (crates.io'da var, son sürüm 0.8.44, bakımı sürüyor) yerine **32 girdilik kendi Windows-1254 tablosu** kullanıldı. Gerekçe: yalnız Windows-1254 gerekiyor; 0xA0–0xFF Latin-1'dir, yalnız 6 bayt farklıdır (Ğ İ Ş ğ ı ş). Tablo Python `cp1254` codec'iyle 0x80–0xFF aralığında tek tek karşılaştırıldı: `32 mismatches []`. Tanımsız baytlar (0x81, 0x8D–0x90, 0x9D, 0x9E) WHATWG gibi aynı numaralı C1 karakterine gider. UTF-16 çözümü std `char::decode_utf16`.

## Public API (GPT wiring için)
```rust
// kaje_core::search (yeniden dışa aktarımlar)
pub enum SearchError { TooLarge { path: PathBuf, size: u64 }, Io { path, source: io::Error },
                       Docx { path, source: CoreError }, Unsupported { path }, CacheSave { path, source: io::Error } }

// parse.rs
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KjEntry { pub upper: String, pub lower: String, pub heading: Option<String>, pub paragraph: usize }
pub fn parse_paragraphs(paras: &[&str]) -> Vec<KjEntry>;
pub fn decode_txt(bytes: &[u8]) -> String;
pub fn parse_file(path: &Path, kind: FileKind) -> Result<Vec<KjEntry>, SearchError>; // Docx | Txt; Doc → Unsupported

// index.rs
pub fn fold(s: &str) -> String;
pub struct SourceFile { pub path: PathBuf, pub modified: SystemTime, pub size: u64, pub root_label: String }
pub struct SearchHit { pub entry: KjEntry, pub source: PathBuf, pub root_label: String, pub modified: SystemTime,
                       pub upper_ranges: Vec<Range<usize>>, pub lower_ranges: Vec<Range<usize>> } // char indeksleri
#[derive(Default)] pub struct KjIndex;
impl KjIndex {
    pub fn new() -> Self;
    pub fn from_cache(cache: &IndexCache) -> Self;
    pub fn add_file(&mut self, source: SourceFile, entries: impl IntoIterator<Item = KjEntry>);
    pub fn len(&self) -> usize; pub fn is_empty(&self) -> bool; pub fn sources(&self) -> &[SourceFile];
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit>;
}

// scan.rs
pub trait DocConverter { fn convert(&self, src: &Path) -> Result<PathBuf, String>; }
#[derive(Default, Clone, Copy)] pub struct ScanOptions<'a> { pub doc_converter: Option<&'a dyn DocConverter> }
pub struct ScanProgress { pub done: usize, pub total: usize, pub current: PathBuf }
pub struct ScanReport { pub files: usize, pub entries: usize, pub parsed: usize,
                        pub skipped: Vec<(PathBuf, String)>, pub unreachable: Vec<String>, pub cancelled: bool }
pub struct CachedFile { pub path: PathBuf, pub size: u64, pub modified: SystemTime, pub root_label: String, pub entries: Vec<KjEntry> }
pub struct IndexCache; // Default, Clone, PartialEq
impl IndexCache {
    pub fn load(path: &Path) -> (Self, Option<String>); // dosya yok → boş, uyarı yok; bozuk/eski sürüm/okunamaz → boş + Türkçe uyarı
    pub fn save(&self, path: &Path) -> Result<(), SearchError>; // NamedTempFile + sync_all + persist (atomik)
    pub fn files(&self) -> impl Iterator<Item = &CachedFile>; pub fn len(&self) -> usize; pub fn is_empty(&self) -> bool;
}
pub fn scan(roots: &[RepoRoot], cache: &mut IndexCache, opts: &ScanOptions,
            progress: &dyn Fn(ScanProgress), cancel: &AtomicBool) -> ScanReport;
```
**Brief'teki imzaya ekler (müdür onayı gerekir):** `ScanReport.parsed` (önbellek testindeki "okunmadı" sayacı) ve `ScanReport.cancelled`; `CachedFile`, `KjIndex::{new, add_file, len, is_empty, sources}`, `IndexCache::{files, len, is_empty}`, `MAX_FILE_BYTES`. `IndexCache::load` uyarıyı `(Self, Option<String>)` olarak döndürür. Brief'teki alan ve imzaların hiçbiri değişmedi.

Wiring notları: `scan` engelleyici G/Ç yapar; arayüz iş parçacığında çağırmayın. `progress` her dosyadan sonra çağrılır (`done` 1..=total). `.doc` dönüştürücüsünün döndürdüğü geçici `.docx` dönüştürücüye aittir, çekirdek silmez; önbellek anahtarı `.doc` yoludur.

## Davranış özeti
- **Ayrıştırma:** paragraflar NFC'ye çevrilir, `js_trim`. `***` içeren satır başlığı sıfırlar. Etiketler (`ÜST_KJ`, `UST KJ`, `Üst_Kj`, `ALT-KJ`, `BAŞLIK`, `baslik`) iki noktadan önceki ≤12 karakter `fold`lanıp boşlukları atılarak tanınır. `KJ` satırı legacy `kj_prefix_rest` (`extract.rs`, `pub(crate)`) ile tanınır; `|` varsa `split_pipe`, yoksa aramaya özgü `split_spaced_dash` (bkz. Düzeltme 1). Aynı dosyada aynı (üst, alt) tek kayıt. Başlık: `***` kullanılan dosyada bloktaki ilk başlık-benzeri satır; `***` olmayan dosyada KJ grubundan sonra gelen ilk başlık-benzeri satır yeni başlık olur. Başlık-benzeri = üst veri satırı değil ve harflerin %70'inden fazlası büyük.
- **fold:** NFC → I/İ/ı→i, diğerleri `to_lowercase` → ç ğ ı ö ş ü â î û ASCII → birleşik işaretler (U+0300–036F) atılır → harf/rakam dışı boşluk → sadeleştirme.
- **Arama:** her token kelime öneki ya da (≥3 karakter) alt dize olarak ÜST veya ALT'ta geçmeli. Kademe: çok token'lı tam ifade > tüm token'lar kelime öneki > alt dize; eşitlikte tüm token'lar ÜST'te olan, daha yeni dosya, yol, paragraf. Vurgu aralıkları orijinal metnin char indeksleri (katlama eşleme tablosu yalnız dönen sonuçlar için yeniden hesaplanır; NFD'de birleşik işaret aralığa dahil).
- **Tarama:** derinlik ≤ 32 (aşan klasör `skipped`), bağlantı izlenmez, `list_dir` gizleme kuralları (`.kaje-cop`, `.kaje-copy-*`, `*.kaje-lock`, `~$*`, `.` ile başlayan, Windows gizli/sistem). Aynı yol iki kökte → ilk kök. Erişilemeyen kökün önbellek kayıtları korunur (ağ diski geçici koparsa indeks boşalmasın). İptalde o ana kadar okunanlar eklenir, hiçbir kayıt silinmez.

## Örnek dosya başına sayım (testte sabit: `sample_docx_entry_counts`)
Yöntem: Python `zipfile` ile `word/document.xml` paragrafları dökülüp okundu; `KJ:` / `ALT_KJ` satırları satır satır sayıldı, `sort | uniq -d` ile tekrar kontrol edildi (hiçbir dosyada tekrar yok). `ÜST_KJ`/`BAŞLIK` satırlarının hepsinin altında en az bir `ALT_KJ` var, ayrıca kayıt üretmez.

| Dosya (diskteki ad bozuk kodlamalı) | Düzen | Sayım |
|---|---|---|
| `04 ŞUBAT 2026.docx` | legacy `***` + `KJ: ÜST - ALT` | 64 KJ satırı → **64** |
| `05 ŞUBAT 2026.docx` | legacy | 17 → **17** |
| `DÜNYA AJANDASI KJ'LER.docx` | başlık + `KJ: tek metin` | 7 + 7 + 4 → **18** |
| `HAFTA BAŞI 13.07.2026.docx` | `ÜST_KJ` + `ALT_KJ` (7 üst) | 2+1+6+2+3+3+1 → **18** |
| `REHBER'DE GÜNDEM 03.07.2026.docx` | başlık + `KJ:` | 14+4+2+1+1+1 → **23** |
| `REHBER'DE GÜNDEM 17.07.2026.docx` | `BAŞLIK` + `ALT_KJ` (11 başlık, bir `***`) | 1+4+2+2+2+1+2+1+2+1+1 → **19** |
| `04-SUBAT-SIRALAMA.docx` | sıralama dosyası | **0** |

Dosyalar adla değil, `read_dir` + adın ASCII başı/sonu ile bulunur (diskteki adlarda `Ş`→`û`, `Ü`→`ö` bozulması var; NFC/NFD'den bağımsız).

## Kabul kriterleri
| Ölçüt | Sonuç | Kanıt |
|---|---|---|
| 7 örnek DOCX elle sayılan kayıt sayıları testte ve geçiyor | PASS | `cargo test -p kaje-core --test search_parse` → `test sample_docx_entry_counts ... ok`, `test result: ok. 11 passed` |
| 4 düzen + TXT kodlamaları (UTF-8, UTF-8 BOM, UTF-16 LE BOM, Windows-1254) testli | PASS | `layout_legacy_dash_pipe_and_empty_lower`, `layout_heading_with_single_text_kj`, `layout_upper_with_many_lowers_and_tolerant_labels`, `layout_title_with_lower`, `nfd_input_is_stored_as_nfc`, `txt_encodings` (UTF-8, UTF-8 BOM, UTF-16 LE/BE BOM, cp1254, NFD), `decode_txt_edge_cases` — hepsi ok |
| 10k KJ sorgusu release'te < 20 ms | PASS | `cargo test --release -p kaje-core search_perf -- --ignored --nocapture` → en kötü (20 tekrar, limit 50): `""` 0.98 ms, `"s"` 1.63 ms, `"sehit"` 1.28 ms, `"ist gazze"` 1.16 ms, `"değerlendirme çağrı"` 2.43 ms, `"oğren"` 1.20 ms, `"yokboyle"` 1.00 ms; `test search_perf ... ok` (Apple Silicon mac; Windows'ta ölçülmedi) |
| Önbellek: değişmeyen dosya yeniden ayrıştırılmaz; bozuk önbellek panik etmez | PASS | `search_scan`: `unchanged_files_are_not_reparsed_and_deleted_files_drop` (2. tarama `parsed == 0`; aynı boyut + geri alınmış mtime ile içerik değişse bile eski kayıt kalır; boyut değişince `parsed == 1`; silinen dosya düşer), `cache_round_trip_and_bad_cache_files` (bozuk JSON, boş, ikili, `[]`, yanlış tip, sürüm 999, klasör yolu → boş + uyarı). `test result: ok. 9 passed` |
| `cargo fmt --all --check` | PASS | çıkış 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | çıkış 0, `No issues found` |
| `cargo test --workspace` | PASS | çıkış 0; 25 test ikilisi `test result: ok`, 0 failed (perf testi ignored) |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile ... in 1m 18s` |

Diğer testler: iptal (baştan iptal → `parsed 0`; 5. dosyadan sonra iptal → `parsed 5, files 5`, sonraki tarama `parsed 15, files 20`), 1.000 dosyalık kökte 1.000 ilerleme çağrısı (`done` 1..=1000, `total` 1000), erişilemeyen kök, `.doc` (dönüştürücü yok / hata / başarılı → 18 kayıt), bozuk DOCX `skipped`, derinlik 32, sembolik bağlantı (unix), 20 MiB+1 → `TooLarge`, `fold` tablosu 16 durum, sıralama/vurgu (Türkçe ve NFD orijinalde char aralığı).

Red/green: testler kodla aynı turda yazıldı, kod önce yazıldığı için ilk çalıştırmada yeşildi. Kırmızıyı göstermek için iki mutasyon denendi ve geri alındı: önbellek eşleşmesi kapatılınca `unchanged_files_…` `left: (3, 3, 20) right: (3, 0, 20)` ile düştü; tekrar ayıklama kapatılınca `layout_legacy_…` ve `layout_title_…` düştü.

## Atlananlar / doğrulanmayanlar
- NOT VERIFIED: Windows'ta çalışma zamanı (gizli dosya özniteliği, `persist` ile üzerine yazma, ağ kökü). Yalnız `cargo check` Windows hedefinde yapıldı.
- NOT VERIFIED: gerçek `.doc` dönüştürme (çekirdek Word çağırmaz; 023/platform işi).
- `memory-bank/progress.md` güncellenmedi (brief `memory-bank/**` yazmayı yasaklıyor; müdür işler).

## Port-notes farkları
1. **Arama katlaması `tr_lower` değil `fold`:** "UNICEF" ile "UNİCEF", "ISTANBUL" ile "İstanbul", "sehit" ile "ŞEHİT" aramada eşleşir. Sıralamadaki katı kural değişmedi. §2.11 `normalizeSearchText` yalnız global panel için kalır.
2. **Aramada bitişik tire ayraç değil (müdür kararı, Düzeltme 1):** tire (`-`, `–`, `—`) yalnız en az bir yanında boşluk varsa ÜST/ALT ayracıdır; `ABD–İRAN` metnin parçası kalır. Legacy `splitKJ` (§2.7) ilk bulunan tire türünden boşluksuz da bölerdi. Sıralama yolundaki `text::split_kj` değişmedi. `|` kuralı aynı.
3. **Legacy'nin attığı KJ'ler aramada tutulur:** ≤ 5 karakterlik KJ ve tireyle biten boş KJ (`lower = ""`) alınır (§3.1 adım 6 farkı; brief kararı).
4. **`KJ metin` / `K J metin`** (iki noktasız, boşluklu) legacy regex'i gereği KJ sayılır; yalnız `KJmetin` reddedilir.
5. **Öksüz `ALT_KJ`** (öncesinde `ÜST_KJ`/`BAŞLIK` yok) → `upper = ""`, `lower = metin` kaydı. `ALT_KJ` olmadan biten `BAŞLIK` da `ÜST_KJ` gibi tek kayıt (alt boş) verir. Brief bu iki durumu belirtmiyordu.
6. **Metin "dosyadaki gibi" ama NFC:** NFD girdi NFC'ye çevrilerek saklanır (vurgu aralıkları bu metne göre).
7. **Başlık kuralı §3.7 için yeni:** legacy `isLikelyHeadline` (> 15 karakter) yerine "harflerin > %70'i büyük" kullanıldı (kısa başlıklar da alınsın); `***` olmayan dosyada KJ grubundan sonra gelen başlık-benzeri satır yeni başlıktır. `ÜST_KJ`/`BAŞLIK` düzenlerinde `heading` yalnız bağlamdaki başlık satırıdır (örneklerde `None`).
8. **Gizli dosya kuralı:** brief `.kaje-cop` diyor; depo kuralı ayrıca `.kaje-copy-*` ve nokta ile başlayan her adı da gizler; tarama aynısını kullanır.
9. **Örnek dosya adları** NFC/NFD değil, kodlaması bozuk (`04 ûUBAT 2026.docx`, `DöNYA …`); §9'daki NFD notuna eklenebilir.

## Düzeltme 1 — boşluksuz tire (müdür isteği)
- `search/parse.rs`: yeni özel `split_spaced_dash`. Öncelik: iki yanı boşluklu tire (soldaki) → tek yanı boşluklu tire (soldaki) → yoksa bölünmez, `lower = ""`. Baştaki tire ayraç değil. Her iki parçada boşluklar sadeleşir.
- Sentetik test `dash_splits_only_when_spaced_on_at_least_one_side` (14 durum): `ABD–İRAN …` (bölünmez), `F-15 İDAMESİ—ONAY` (bölünmez), `X - Y`, `X -Y`, `X- Y`, `X – Y`, `X —Y`, `TÜRK-ALMAN İLİŞKİLERİ - BAKAN KONUŞTU` → `TÜRK-ALMAN İLİŞKİLERİ` / `BAKAN KONUŞTU`, `KASR EL-KEBİR- SULAR ALTINDA`, `A -B - C` → `A -B` / `C`, baştaki tire, `BOŞ ALT -`, `|` ile tireli metin, çoklu boşluk.
- `sample_layouts_have_expected_fields`: DÜNYA AJANDASI 3. kayıt artık `upper = "ABD–İRAN ANLAŞMASI KALICI MI, YOKSA GEÇİCİ BİR ATEŞKES Mİ?"`, `lower = ""`.
- **Örnek sayımları değişmedi** (64 / 17 / 18 / 18 / 23 / 19 / 0). Geçici döküm testiyle bütün örnek kayıtları gözden geçirildi: değişen tek kayıt DÜNYA'daki `ABD–İRAN` satırı; 05 ŞUBAT'taki `İRAN-ABD GÖRÜŞME PLANI ÇÖKÜYOR MU? – …` boşluklu `–`'den bölünmeye devam ediyor. Döküm testi silindi.
- Yeniden doğrulama: `cargo fmt --all --check` çıkış 0; `cargo clippy --workspace --all-targets -- -D warnings` çıkış 0; `cargo test --workspace` çıkış 0, 25 ikili `test result: ok`, başarısız 0 (`dash_splits_… ok`, `sample_docx_entry_counts ok`, `sample_layouts_have_expected_fields ok`); `cargo check --workspace --target x86_64-pc-windows-msvc` çıkış 0, `Finished dev profile`.
