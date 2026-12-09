# 018 — Düzenleme kilidi, DOCX metin düzenleme, karışma kimliği düzeltmesi — Rapor

Ajan: Claude Opus 5.5 (Claude Code alt ajanı), worktree `kaje-wt-018`. git ile durum değiştirilmedi.

## Kabul kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| Kilit testleri: edinme, başkasında, bayat, yenileme, yarış; kilitli dosya sıralamayı engellemez | **PASS** | `cargo test -p kaje-core --test lock` → `test result: ok. 9 passed; 0 failed`. Testler: `edinme_baskasinda_yenileme_ve_birakma`, `bayat_kilit_bildirilir_ve_devralinir`, `bozuk_kilit_sahipsiz_sayilir`, `yarista_tek_kazanan` (8 iş parçacığı × 20 tur), `bayat_kilit_yarisinda_tek_kazanan` (2 iş parçacığı × 20 tur), `word_sahip_dosyasi_ad_kurali_ve_ad`, `guncel_uygulama_kilidi_word_bilgisinden_once_gelir`, `kilit_siralamayi_asla_engellemez`. Yarış testleri 10 kez ayrıca koşuldu: 10/10 `ok. 2 passed`. |
| DOCX düzenleme testleri 7 örnekte geçer; değişmeyen her şey aynı kalır | **PASS** | `cargo test -p kaje-core --test docx_write` → `test result: ok. 10 passed; 0 failed`. 7 örnekte (geçici kopyadan): hedef KJ satırı değişir, diğer bütün `Paragraph` değerleri (run biçimleri dahil) eşit; hedefin ilk run biçimi (kalın/renk/altı çizili/vurgu) korunur; `word/document.xml` dışındaki tüm ZIP girdileri **ham sıkıştırılmış bayt** olarak aynı, sıra ve yöntem aynı; XML'de değişiklik yalnız paragraf bölgesinde (≤4096 bayt); ekle/sil indeks kayması ve ekle→sil gidiş-dönüşü özgün belgeyi verir. |
| Aynı adlı iki haber dosyası ayrı karışma kararları taşır | **PASS** | `cargo test -p kaje-core --test session` → `ok. 16 passed` (yeni: `ayni_adli_iki_haber_dosyasi_ayri_karisma_kararlari_tasir`). |
| Mevcut testler (golden dahil) 0 fark; fmt, clippy `-D warnings`, `cargo test --workspace` temiz | **PASS** | `cargo fmt --all --check` → çıktı yok (FMT_OK); `cargo clippy --workspace --all-targets -- -D warnings` → `No issues found`; `cargo test --workspace` → toplam **201 passed, 0 failed**; `git status` golden/legacy/samples dosyalarında değişiklik göstermiyor. `kaje-app` değişmeden derleniyor. |

## Değişen / eklenen dosyalar

- `crates/kaje-core/src/lock.rs` (yeni)
- `crates/kaje-core/src/docx_write.rs` (yeni)
- `crates/kaje-core/src/session.rs` (karışma kimliği)
- `crates/kaje-core/src/lib.rs` (yalnız `pub mod docx_write;`, `pub mod lock;`)
- `crates/kaje-core/Cargo.toml`: `serde_json` dev-dependency'den normal bağımlılığa taşındı (kilit JSON'u); `tempfile` dev-dependency eklendi (testlerde geçici klasör). İkisi de `[workspace.dependencies]` içinde zaten sabitli (`serde_json =1.0.157`, `tempfile =3.27.0`); **yeni crate yok**. `Cargo.lock`: yalnız kaje-core bağımlılık listesine `tempfile` satırı.
- `crates/kaje-core/tests/lock.rs`, `crates/kaje-core/tests/docx_write.rs` (yeni), `crates/kaje-core/tests/session.rs` (yalnız sona bir test eklendi; importlar değişmedi).

## Public API

### `kaje_core::lock`
```rust
pub const REFRESH_INTERVAL: TimeDelta;      // 2 dk
pub const DEFAULT_STALE_AFTER: TimeDelta;   // 10 dk
pub enum LockError { NoFileName(PathBuf), Io { path, source } }
pub struct LockInfo { pub user, pub machine, pub started_at, pub refreshed_at, pub app_version, /* token (özel) */ }
impl LockInfo { pub fn is_owned_by(&self, user, machine) -> bool; pub fn is_stale(&self, now, stale_after) -> bool }
pub enum LockOutcome { Acquired, HeldBy(LockInfo), Stale(LockInfo) }
pub struct WordOwner { pub name: Option<String> }
pub enum EditingStatus { Free, App(LockInfo), Word(WordOwner), Stale(LockInfo) }
pub fn lock_path(path: &Path) -> Result<PathBuf, LockError>;            // .<ad>.kaje-lock
pub fn acquire(path, user, machine, now) -> Result<LockOutcome, LockError>;
pub fn acquire_with(path, user, machine, now, stale_after) -> Result<LockOutcome, LockError>;
pub fn refresh(path, user, machine, now) -> Result<LockOutcome, LockError>;
pub fn release(path, user, machine) -> Result<bool, LockError>;         // yalnız kendi kilidini siler
pub fn editing_status(path, now) -> Result<EditingStatus, LockError>;
pub fn editing_status_with(path, now, stale_after) -> Result<EditingStatus, LockError>;
pub fn word_owner(path: &Path) -> Option<WordOwner>;
```
Brief'teki imzalardan fark: IO hatası olabileceği için (ağ paylaşımı) `acquire`/`editing_status` `Result` döner. Hiçbir sonuç düzenlemeyi engellemez; `HeldBy` durumunda kilide dokunulmaz.

Davranış:
- Kilit yalnız **atomik oluşturma** ile alınır: JSON önce geçici dosyaya yazılır, `fs::hard_link` ile kilit adına bağlanır (yarım içerik asla görünmez); sabit bağ desteklenmiyorsa `OpenOptions::create_new`.
- Bayat kilit: dosya atomik `rename` ile kenara alınır, içerik okunan bayat kilitle (token) karşılaştırılır; arada başkası taze kilit yazdıysa geri konur. Sonra yeniden atomik oluşturma denenir → yarışta tek kazanan.
- Aynı kullanıcı+makine yeniden `acquire`/`refresh` → `Acquired`, `started_at` korunur, `refreshed_at` ilerler.
- Bozuk (ayrıştırılamayan) kilit sahipsiz sayılır (`editing_status` → `Free`), ilk `acquire` kaldırır.
- `editing_status` önceliği: güncel uygulama kilidi → Word sahip dosyası → bayat kilit → `Free`. Çağıranın **kendi** kilidi de `App` döner; UI `is_owned_by` ile ayırmalı.
- Zamanlar çağıranın `now` değeriyle (yerel `NaiveDateTime`) yazılır; serde ile ISO biçimi.

### `kaje_core::docx_write`
```rust
pub enum DocxWriteError { Read(CoreError), IndexOutOfRange{index,count}, DuplicateEdit(usize),
    EmptyText{index}, InvalidText{index,code}, Unsupported{index,reason}, IndexMismatch, Zip(String), Io{path,source} }
pub struct ParagraphEdit { pub index: usize, pub new_text: String }
pub fn apply_text_edits(docx: &[u8], edits: &[ParagraphEdit]) -> Result<Vec<u8>, DocxWriteError>;
pub fn insert_paragraph_after(docx: &[u8], index: usize, text: &str, like: usize) -> Result<Vec<u8>, DocxWriteError>;
pub fn delete_paragraph(docx: &[u8], index: usize) -> Result<Vec<u8>, DocxWriteError>;
pub fn write_docx_atomic(path: &Path, bytes: &[u8]) -> Result<(), DocxWriteError>;
```
- Brief'teki `insert_paragraph_after(index, text, like)` / `delete_paragraph(index)` bayt girdisi alan serbest fonksiyonlar olarak uygulandı (saf dönüşüm).
- İndeksler `read_docx` ile aynıdır; **her çağrıda** kendi gezintim `read_docx` metinleriyle karşılaştırılır, uyuşmazsa `IndexMismatch` ve belge değişmez.
- Düzenleme: yalnız metin öğeleri (`w:t`, `w:tab`, `w:noBreakHyphen`, satır sonu `w:br`) değişir. Yeni metin ilk metin öğesinin yerine (ilk metin run'ının `w:rPr`'si altında) yazılır; diğer metin öğeleri silinir, run'lar ve `w:rPr`'leri kalır. `\t` → `<w:tab/>`; `& < >` kaçışlanır; baş/son boşluk veya çift boşlukta `xml:space="preserve"`. Boş/yalnız boşluk metin → `EmptyText` (silme için `delete_paragraph`); `\n` dahil U+0020 altı kontrol karakterleri ve U+FFFE/FFFF → `InvalidText`.
- `mc:AlternateContent` içindeki metin (Word `Choice` dalını gösterir, okuyucu `Fallback`'i okur) → `Unsupported` ("Word'de açın").
- Ekleme: `like` paragrafının `w:pPr`'si (`w:sectPr` ve `w:pPrChange` çıkarılarak) ve ilk metin run'ının `w:rPr`'si (`w:rPrChange` çıkarılarak) kopyalanır; paragraf öznitelikleri (`w14:paraId`, rsid) kopyalanmaz. Önek (`w:`) kaynak paragraftan alınır.
- Silme: paragraf öğesi kaldırılır; **ancak** bölüm sonu (`pPr/sectPr`) taşıyorsa, görsel/metin kutusu/nesne/alternatif içerik barındırıyorsa ya da üst öğesindeki tek `p`/`tbl` ise (ör. tablo hücresinin tek paragrafı) yalnız metni boşaltılır. Her iki durumda okuyucuda paragraf yoktur.
- ZIP: girdiler özgün sırayla; `word/document.xml` dışındakiler `ZipWriter::raw_copy_file(by_index_raw(i))` ile **yeniden sıkıştırılmadan** kopyalanır; `document.xml` özgün girdinin `options()`'ı (yöntem, tarih, öznitelik) ile yeniden yazılır; arşiv yorumu korunur. Mevcut `zip =9.9.0` + `deflate-flate2-zlib-rs` özelliği yazmaya yeter (kaynak: `~/.cargo/registry/.../zip-9.9.0/src/write.rs` `raw_copy_file`, `start_file`; `read/zipfile.rs` `options()`); **ek feature gerekmedi**.
- Boyut sınırları: arşiv ve `document.xml` 64 MiB, XML düğüm sınırı 1 000 000 (okuyucuyla aynı).
- `write_docx_atomic`: aynı klasörde `.<ad>.<pid>-<nanos>.tmp` → `sync_all` → `rename`; hata olursa geçici dosya silinir. Yedekleme çağıranın işi (017 çöp kutusu).

## Word sahip dosyası biçimi — kaynak

- **Ad kuralı:** Microsoft KB 313472 ("The document is locked for editing by another user", https://support.microsoft.com/kb/313472): sahip dosyası `~` + `$` + belge adının kalanıyla başlar; örnek `Document.doc` → `~$cument.doc` (ilk 2 karakter düşer). Kısa adlar için kural MS dokümanında **yok**; brief'teki kural uygulandı: uzantısız ad 1–6 karakter → `~$` + adın tamamı; 8+ → ilk 2 karakter düşer. 7 karakter için güvenilir kaynak bulunamadı (topluluk gözlemi: ilk 1 karakter düşer) → **iki aday da** (1 ve 2 karakter düşmüş) denenir.
- **İçerik biçimi:** The National Archives PRONOM fmt/473 "Microsoft Office Owner File" (https://pronom.nationalarchives.gov.uk/fmt/473.xml): imza `XX{52}00XX00` — 0. bayt ad uzunluğu, ardından kayıtlı kullanıcı adı (ANSI), 55. bayt (ofset 54) ilk baytla aynı, 56. bayt (ofset 55) `00`. Yani ofset 54'te u16 LE uzunluk tekrarı. Ofset 56'dan itibaren UTF-16LE ad PRONOM'da **açıkça yazmıyor**; yaygın gözleme dayanıyor (toplam 162 bayt). Uygulama: önce UTF-16 ad (ofset 54 uzunluk, 56'dan ad) denenir; geçersizse ANSI ad yalnız ASCII ise kullanılır (kod sayfası bilinmediği için Türkçe ANSI baytları yorumlanmaz); hiçbiri yoksa `name: None` → UI "Şu anda birisi düzenliyor".
- Gerçek Word ile oluşturulmuş bir sahip dosyasıyla **doğrulanmadı** (mac'te Word yok) → açık risk.

## Session API değişikliği (karışma kimliği)

- Yeni: `pub struct NewsId` (oturumda ekleme sırasıyla verilir, yeniden kullanılmaz), `pub struct MixKey { pub news: NewsId, pub id: MixFindingId }`.
- `RankingSession::add_news(...)` artık `NewsId` döndürür (önceden `()`; çağıranlar etkilenmez). Yeni `news_ids() -> &[NewsId]`.
- `MixFindingView` yeni alan: `pub key: MixKey`.
- Kararlar `BTreeMap<MixKey, _>` içinde; haber kaldırılınca yalnız o `NewsId`'nin kararları düşer. Aynı adla yeniden eklenen dosya yeni kimlik alır, eski kararı devralmaz.
- Yeni metotlar: `apply_split_by_key`, `reject_split_by_key`, `undo_auto_split_by_key` (`&MixKey`).
- Eski metotlar (`apply_split`, `reject_split`, `undo_auto_split` — `&MixFindingId`) **geriye uyumlu**: kimlik gösterilen bulgulardan yalnız birine uyuyorsa çalışır; aynı adlı birden çok dosyada uyuyorsa yeni `SessionError::MixFindingAmbiguous(MixFindingId)` döner (sessizce ikisini birden değiştirmez).
- `mixing.rs` (`MixFindingId`) değiştirilmedi (sahip olunan dosyalar dışında).
- `SessionWarning::AutoSplit { id, .. }` değişmedi (metin hâlâ dosya adını gösterir).

### kaje-app'te gereken değişiklik (bu görevde yapılmadı)
`crates/kaje-app/src/state.rs` `fn split` (≈193–207. satırlar):
```rust
let key = self.session.mix_findings().into_iter().nth(index)
    .ok_or(ChangeError::StaleFinding)?.key;
match action {
    Split::Apply => self.session.apply_split_by_key(&key)?,
    Split::Reject => self.session.reject_split_by_key(&key)?,
    Split::Undo => self.session.undo_auto_split_by_key(&key)?,
}
```
Bu değişiklik yapılmazsa uygulama derlenir ve tek dosyalı durumda aynen çalışır; aynı adlı iki dosyada aynı bulgu varsa kullanıcı Türkçe "dosya belirtilmeli" hatası görür.
Ayrıca (bu görevin kapsamı dışı, bilgi): `kaje-app/src/ranking_view.rs` haber kartı sayımları `block.source` (dosya adı) ile gruplanıyor; aynı adlı iki dosyanın blok/KJ sayıları birleşik görünür. Düzeltmek için `NewsBlock`'a kaynak kimliği ya da `BlockLayout.doc_index` üzerinden eşleme gerekir.

## Çalıştırılan komutlar (son durum)
```
source "$HOME/.cargo/env"
cargo fmt --all --check                                  → çıktı yok
cargo clippy --workspace --all-targets -- -D warnings    → No issues found
cargo test --workspace                                   → 201 passed, 0 failed
cargo test -p kaje-core --test lock yaris  (10 kez)      → 10/10 ok. 2 passed
```

## Açık riskler
1. **Windows/SMB doğrulanmadı.** Testler macOS APFS'te koştu. Ağ paylaşımında `hard_link` desteklenmeyebilir (yedek yol `create_new`; o yolda yarışan okuyucu çok kısa süre yarım JSON görebilir → "bozuk" sayılıp kaldırılabilir). Windows'ta `rename` hedef dosya paylaşım kipiyle açıksa başarısız olabilir; `write_docx_atomic` Word'de açık dosyanın üzerine yazamazsa `Io` hatası döner (UI bunu Türkçe göstermeli).
2. **3+ taraflı bayat kilit yarışında** nadiren iki taraf `Stale/Acquired` görebilir (birinin geri koyma denemesi üçüncü tarafın oluşturmasıyla çakışırsa); sonraki `refresh` durumu düzeltir (`HeldBy`). Kilit yalnız bilgi amaçlı olduğundan etkisi görüntüyle sınırlı. Taze kilit yarışı tek kazananlı (8 iş parçacığı testi).
3. **Saat farkı:** zamanlar her makinenin yerel saatiyle yazılır; makineler arası saat/saat dilimi farkı bayatlık kararını kaydırır (10 dk eşik çoğu farkı tolere eder).
4. **Word sahip dosyası:** 7 karakterlik ad kuralı ve UTF-16 alanı birincil MS kaynağıyla doğrulanmadı; gerçek Word 365 ile Windows'ta test edilmeli. Word kapanınca çöken oturumların bıraktığı `~$` dosyaları "birisi düzenliyor" gösterir (Word'ün kendisi de böyle davranır).
5. **Kod tekrarı:** `docx_write.rs` okuyucunun paragraf gezintisini kopyalar (`docx.rs` bu görevde düzenlenemezdi). Uyumsuzluk çalışma anında `IndexMismatch` ile yakalanır; `docx.rs` ileride gezintiyi `pub(crate)` olarak paylaşacak şekilde düzenlenmeli.
6. Yeni metinde satır sonu (`\n`) reddedilir; çok satırlı yapıştırmayı UI ayrı paragraflara bölmeli (`insert_paragraph_after`).
7. Silme, paragraf içindeki yer imi/yorum aralığı işaretlerini de kaldırır (eşi başka paragrafta kalabilir); Word bunu tolere eder ama test edilmedi.

## Atlananlar
- Gerçek Word sahip dosyası örneği ve Windows/SMB testi (ortamda yok).
- `kaje-app` bağlaması (brief gereği dokunulmadı; yukarıdaki satırlar).
- `memory-bank/**` güncellemesi (brief gereği dokunulmadı; müdür işler).

## Port-notes farkları
- `port-notes.md` D20 satırı karar kimliğinden söz etmiyor; `session.rs` modül belgesi eskiden "kararlar dosya adı + paragrafa bağlı" diyordu. Yeni davranış: **dosya adı yerine oturumdaki haber kimliği (`NewsId`) + bulgu kimliği**; aynı adlı dosyalar ayrı karar taşır, kaldırılan dosyanın kararları düşer, aynı adla yeniden eklenen dosya kararı devralmaz. Eklenmeli.
- Kilit (`.<ad>.kaje-lock`, 2 dk yenileme, 10 dk bayat, Word `~$` okuma) ve DOCX yazma kuralları (boş metin reddi, silmede yapı koruma, AlternateContent reddi) legacy'de yok; yeni davranış olarak port-notes/systemPatterns'e eklenmeli.
