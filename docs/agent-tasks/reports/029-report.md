# 029 Raporu — Beta.1 hata düzeltmeleri (klasör, KJ arama boş, DSF)

Ajan: Opus 5.5 · Worktree: `kaje-wt-029` (`task/029-beta2-fixes`) · git ile durum değiştirilmedi.

## Özet

| Madde | Kök neden (kanıtlı) | Sonuç |
|---|---|---|
| 1. Klasör ekleme | Hata yeniden üretilemedi. Yeni klasör, Klasör ekle ve sürükle-bırak zaten `Repository::current_dir()` (breadcrumb `current-path`) hedefine yazıyor. | Davranış doğru. 3 yeni koruma testi eklendi. |
| 2. KJ arama boş | (a) Depo'daki değişiklikler aramayı yeniden taratmıyordu: tarama yalnız açılışta, ayarlarda ve 10 dakikada bir çalışıyordu. (d) Ayrıştırıcı `w:br` ile ayrılmış ÜST/ALT KJ'yi, `Kj-`/`KJ.`/`KJ –` öneklerini ve elle yazılmış liste işaretlerini (`1.`, `•`, `-`) tanımıyordu. (b) ve (c) neden değil. | Depo→Arama tetikleyicisi eklendi, ayrıştırıcı genişletildi, önbellek sürümü 2'ye yükseltildi, `ScanReport`'a sayaçlar eklendi. |
| 3. DSF "Benzer" | (c) Sıralama satırındaki `DSF`/`VTR` işareti (`… (DSF)`, `DSF: …`) Jaccard puanını düşürüyor; satır `Review` ("Benzer") oluyordu. (b) Kısa başlıklı DSF haberinde başlık ve ilk KJ sıralama satırına uymuyor; satır `Missing` oluyordu. (a) neden değil. | İşaretler eşleştirmede yok sayılıyor. Bütün ÜST KJ'ler ek tam eşleşme adayı oldu (D23). 04 Şubat golden'ı değişmedi. |
| 4. `is_dsf` | — | `extract::is_dsf_name`, `session::NewsFile::is_dsf()` ve `RankingSession::news_files()` eklendi. |

## 1. Klasör (Depo) — doğrulama

Kodda kanıt:
- `Command::NewFolder` → `repo::create_folder(self.current_dir()?, …)` (`repo/mod.rs`).
- `Command::Add` (Klasör ekle diyaloğu ve iki bırakma yolu) → `repo::copy_into(&paths, self.current_dir()?)`.
- `current_dir()` → `check_current()` → `check_folder()`: her bileşen kök içinde, normal ve bağlantı olmayan bir klasör olmalı.
- Ağaçta bir klasöre tıklamak `open-folder` çağırır ve `current` değişir. Ok ile açmak (`Toggle`) `current`'ı değiştirmez. Böylece ekleme hedefi her zaman breadcrumb'da açık görünen klasördür.

Önce çalışan kod üzerinde yazılan testler. Üçü de ilk çalıştırmada yeşildi, yani hata yeniden üretilemedi:
- `additions_go_only_to_the_open_folder_even_when_tree_selection_differs`: ağaçta başka bir klasör açıkken klasör, dosya ve klasör (iç içe) ekleme yalnız açık klasöre gider.
- `switching_roots_moves_the_target_and_unreachable_root_writes_nothing`: kök değişince hedef yeni kök olur. Erişilemeyen ağ kökünde ekleme reddedilir ve başka hiçbir yere yazılmaz.
- `writes_outside_the_root_are_rejected`: `../`, `..`, `a/b`, `a\b`, `C:` adları ve kök dışı `OpenFolder` reddedilir. Açık klasör dışarıdan silinirse ekleme köke düşmez, hata verir.

Not: Ana pencerede başka bir klasör oluşturma yolu yok (`create_dir_all` yalnız günlük, ayar ve önbellek klasörleri için). Kullanıcı başka bir şeyi kastediyorsa (ör. şablona göre otomatik klasör) müdürün sorması gerek.

## 2. KJ arama boş

### Kök nedenler
- **(a) Kanıtlandı.** `search::bind_engine` taramayı yalnız açılışta, `on_refresh_index`, `reload_settings` ve `search_rescan_minutes` zamanlayıcısında (varsayılan 10 dk) kuyruğa koyuyordu. Depo işçisinden Arama'ya bir bağlantı yoktu. Uçtan uca test (`slint_callbacks_route_…`, otomatik tarama 0 dk): tetikleyici kapatılınca Depo'ya bırakılan dosya aramada hiç görünmüyor, `Slint iş döngüsünden sonuç gelmedi: Timeout` (kırmızı). Tetikleyiciyle 1 sonuç (yeşil).
- **(a′) Kanıtlandı, (a)'nın uzantısı.** Önbellek boyut ve değiştirilme zamanına bakıyor. Eski ayrıştırıcının "KJ yok" diye sakladığı dosyalar değişmedikçe yeniden okunmazdı. `CACHE_VERSION` 1 → 2 yapıldı. Eski önbellek "eski sürüm, baştan taranacak" uyarısıyla atılır. Test: `cache_round_trip_and_bad_cache_files` (1. sürüm için önce kırmızı, sonra yeşil).
- **(b) Neden değil.** `scan::walk`, `list_dir` ile aynı `is_skipped_name` ve `is_link_or_hidden` kurallarını kullanıyor. Depo listesinde görünen her dosyaya taramada da bakılır. Taramada `canonicalize` yok; yollar ayar kökünden `join` ile kurulur, `\\?\` öneki oluşmaz.
- **(c) Neden değil.** İki taraf da kökü `repo::configured_roots(&settings)` ile alıyor. `main.rs` kök değişince ikisini de yeniliyor.
- **(d) Kısmen kanıtlandı.** `tests/search_variants.rs` önce kırmızıydı:
  - `w:br` ile ayrılmış ÜST/ALT KJ: `[("ANKARAALT KJ: KAR", "")]` çıkıyordu, çünkü `w:br` legacy paritesi için karakter üretmiyor (port-notes D7).
  - `Kj-ŞEHİT - ANILDI`, `KJ – …`, `kj. …`: KJ sayılmıyordu.
  - `1. KJ: …`, `• KJ: …`, `- KJ: …`: KJ sayılmıyordu.
  - Zaten çalışanlar: `KJ ` (boşluk), tab, `ÜST KJ:` / `ALT KJ:` (alt çizgisiz), Word numaralı listesi (numara metinde yok), tablo hücresi (`w:tbl/w:tc` zaten okunuyor).

### Değişiklikler
- `kaje-app/src/repo/actions.rs`: `Binding::on_files_changed(listener)`. Depo işçisi şu komutlardan sonra dinleyiciyi çağırır: `Add` (kısmi kopya da sayılır, hata olsa bile), `Rename`, `Delete`, `Restore`, `Convert`, `Save`, `Refresh`, `Retry` (başarılıysa). Gezinme, seçim, boş klasör ve çöp kutusu işlemleri tarama istemez (`Command::changes_files`, `repo/mod.rs`).
- `kaje-app/src/search/mod.rs`: `Binding::rescan_requester() -> impl Fn() + Send`. Mevcut tek tarama kuyruğuna `ScanJob::Scan` gönderir. Arka arkaya gelen istekler tek taramada birleşir. Tarama önbellekle artımlıdır: değişmeyen dosya yeniden okunmaz.
- `kaje-app/src/main.rs` (`bind_configuration_views`): `repository.on_files_changed(search.rescan_requester())`.
- `kaje-core/src/docx.rs`: `read_docx_with_line_breaks`. `w:br` ve `w:cr` paragraf metninde `\n` olur. `read_docx` (sıralama yolu) değişmedi; D7 paritesi korunur.
- `kaje-core/src/search/parse.rs`:
  - `parse_docx_bytes` paragrafı `\n`'den satırlara böler; satırlar paragraf sırasını korur.
  - Yalnız aramaya özgü `kj_rest`: `KJ`'den sonra boşluk ya da tek ayraç (`:` `-` `–` `—` `.`). `KJELL` gibi sözcükler KJ sayılmaz.
  - `strip_list_marker`: 1–3 rakam + `.`/`)`, ya da `• · ▪ - – — *`; ardından boşluk gelmeli.
  - Sıralama yolundaki `extract::kj_prefix_rest` değişmedi.
- `kaje-core/src/search/scan.rs`: `ScanReport` alanları ve `CACHE_VERSION = 2`.

### 032'nin kullanacağı yeni `ScanReport` alanları
```rust
/// Bu taramada erişilebilir köklerde bulunan aranabilir dosya (.docx, .txt, .doc) sayısı.
pub found_files: usize,
/// İndekste olup içinde hiç KJ bulunamayan dosya sayısı.
pub files_without_kj: usize,
```
`files` (indeksteki dosya), `entries`, `skipped` ve `unreachable` aynı kaldı. "Depoda KJ içeren dosya bulunamadı" yerine örnek metin: "{found_files} dosya tarandı, {files_without_kj} dosyada KJ bulunamadı". Arayüze bağlama yapılmadı: `ui/**` ve `view.rs` mesajı 032'ye ait. Değerler `Scanned.report` içinde `run_scan`'a kadar geliyor.

## 3. DSF "Benzer"

### Fixture
`crates/kaje-core/tests/fixtures/dsf/DSF.docx`, `make_dsf.py` ile 04 Şubat örneğinden üretildi. Paragraf XML'i özgün; `VTR` satırları atıldı.
- DSÖ'DEN KANSER RAPORU ve SUÇA KARIŞAN ÇOCUKLAR!: yalnız VTR satırı yok.
- İSPANYA'DA SOSYAL MEDYA YASAĞI: kısa başlıklı varyant. Başlık "İSPANYA" (≤ 15 karakter olduğu için legacy kuralıyla başlık sayılmaz), spot yok ve alıntı KJ'si başa alındı. Bu son ikisi, kullanıcının dosyası görülmediği için **varsayımdır**.

### Hipotezler (`tests/dsf.rs`)
- **(a) Neden değil.** `recognize_bulletin("DSF.docx" / "dsf.docx" / "Dsf.docx" / "DSF 2.docx" / "04 ŞUBAT DSF.docx")` → `Unknown`. Bırakılan dosya haber olarak eklenir. Test: `dsf_file_names_are_news_not_ranking`, ilk çalıştırmada yeşil.
- **(b) Kısmen.** VTR satırının olmaması çıkarımı etkilemiyor (`dsf_blocks_are_extracted_like_news` yeşil, başlıklar doğru). Kısa başlıkta ise spot/gövde satırı başlık olur ve `matchHeadline` alıntı KJ'si olur. Sonuç `(false, Missing, "")` (kırmızı).
- **(c) Kanıtlandı, kullanıcının gördüğü belirti bu.** `"DSÖ'DEN KANSER RAPORU (DSF)"`, `"DSF: SUÇA KARIŞAN ÇOCUKLAR!"` → `[(false, Review, "dsf.docx"), (false, Review, "dsf.docx"), …]` (kırmızı). `Review`, arayüzde "Benzer" olarak görünür.

### Düzeltme (`kaje-core/src/ranking.rs`)
- `pub fn match_text(header) -> &str`: baştaki ve sondaki `DSF`/`VTR` işaretini atar.
  - Kapsanan biçimler: `(DSF)`, `[VTR]`, `DSF:`, `DSF -`, `- dsf`, `/ VTR / DSF`; büyük/küçük harf gözetilmez.
  - Atılmayanlar: işaret satırın tamamıysa (`DSF`, `(DSF)`), sözcüğün parçasıysa (`DSFX`, `VTRS`, `DSF'DEN`) ya da parantez kapanmamışsa.
  - Yalnız eşleştirmede kullanılır: tam anahtar, bulanık puan ve D16 tekrar anahtarı. Görüntülenen satır, XML `<no>`/başlık ve manuel KJ anahtarı değişmez.
- `MatchCandidate.kj_uppers: Vec<String>` (pipeline bloğun bütün `split_kj` üst kısımlarını doldurur) ve `MatchCandidate::is_exact(header)`.
- `resolve_matches_with_duplicates` sırası:
  1. Legacy tam eşleşme (başlık, `matchHeadline`).
  2. Legacy bulanık eşleşme.
  3. **Yeni:** ÜST KJ katmanı. Bulanık eşleşmiş satırın başlığı o bloğun bir ÜST KJ'siyse eşleşme tam sayılır (puan 1). Bloksuz satır, boşta kalan bir bloğun ÜST KJ'siyle tam eşleşir.
  
  İlk denemede ÜST KJ katmanı bulanık eşleşmeden önce çalışıyordu. Bu, `mixing::japonya_siralamada_ayri_satirsa_otomatik_bolunur` testini bozdu: geri alınan bölmede Japonya satırı, FAS satırının bloğunu çaldı. Katman bu yüzden sona taşındı. Artık hiçbir legacy ataması başka bloğa geçmez.
- `score_headline_item` ve `session.rs` (kullanıcı seçimi) aynı `is_exact` kuralını kullanır. Çift kod kaldırıldı.
- `mixing.rs` `kj_uppers: Vec::new()` geçirir; karışma puanlaması değişmedi.

### Golden
- `ranking_golden.rs` ve `fixtures_golden.rs`: adaylara artık golden `kjBlock` ve blok KJ'lerinden `kj_uppers` veriliyor, yani D23 golden'larda da çalışıyor. **Beklenen JSON değerlerinin hiçbiri değişmedi.** 04 Şubat için 23/23 satırda blok indeksi, `exactMatch`, f64 puanı (bit eşitliği) ve doğrulama sınıfı aynı.
- 04 Şubat'ta tam eşleşmeyen satırlar (0, 1, 5) hiçbir bloğun ÜST KJ'sine eşit değil; bu yüzden değişmediler.

### D23 — port-notes'a eklenecek metin (müdür işler)
| D23 | Eski davranış | Yeni davranış | Neden |
|---|---|---|---|
| D23 | §4.3: Tam eşleşme adayı yalnız `headline` ve `matchHeadline` (ilk KJ'nin üstü). Sıralama satırı olduğu gibi karşılaştırılır; `… (DSF)` gibi işaretler Jaccard'ı düşürür. | (1) Eşleştirmede satırın başındaki ve sonundaki `DSF`/`VTR` işareti (`(DSF)`, `[VTR]`, `DSF:`, `- dsf` …) yok sayılır; görüntü ve XML değişmez. (2) Legacy tam ve bulanık aşamalardan sonra bloğun **bütün ÜST KJ'leri** tam eşleşme adayıdır: bulanık eşleşen satır kendi bloğunun bir ÜST KJ'sine eşitse tam sayılır; bloksuz satır boşta kalan bir bloğun ÜST KJ'siyle tam eşleşir. Legacy atamaları başka bloğa geçmez. | Beta.1 geri bildirimi: "DSF'den alınan içerikler de düzgün bir şekilde aktarılır. Benzer dememelidir." DSF, VTR'siz haber dosyasıdır ve biçimi haber dosyasıyla aynıdır. İşaretli satır "Benzer" oluyordu; kısa başlıklı DSF haberinde başlık ve ilk KJ satıra uymadığı için satır "Eksik" kalıyordu. |

## 4. `is_dsf` (UI 031/032 için çekirdek API)
- `kaje_core::extract::is_dsf_name(name: &str) -> bool`: adda büyük/küçük harf gözetmeksizin "DSF" geçiyor mu (legacy kuralı). `NewsBlock::is_dsf()` artık bunu kullanıyor.
- `kaje_core::session::NewsFile { id: NewsId, name: String }` ve `NewsFile::is_dsf()`.
- `RankingSession::news_files() -> Vec<NewsFile>`: `news_names` ile aynı sırada.

## UI bağlamada kullanılacaklar (özet)
- Depo→Arama: zaten bağlı (`main.rs`). Ek iş gerekmez.
- `ScanReport::found_files`, `ScanReport::files_without_kj`: boş indeks mesajı (032).
- `RankingSession::news_files()` / `NewsFile::is_dsf()`, `NewsBlock::is_dsf()`: DSF vurgusu (031/032).
- `ranking::match_text`: gerekirse satırda "DSF" rozeti göstermek için (isteğe bağlı).

## Kabul kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| Her madde için kök neden kanıtla | PASS | Yukarıdaki kırmızı çıktılar ve kod satırları |
| Her düzeltme için önce kırmızı, sonra yeşil test | PASS (madde 1 hariç; orada hata yoktu, testler ilk çalıştırmada yeşildi) | `search_variants` 3 kırmızı → yeşil; `dsf` 3 kırmızı → yeşil; Depo→Arama e2e Timeout → yeşil; önbellek sürümü None → yeşil; `ScanReport` alanları ve `on_files_changed` derleme hatası → yeşil |
| `cargo fmt --all --check` | PASS | çıktı boş, çıkış 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `No issues found` (mac ve `--target x86_64-pc-windows-msvc`) |
| `cargo test --workspace` | PASS | `passed=305 failed=0 ignored=3` (son tam çalıştırma) |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile` |
| 04 Şubat golden bozulmadı | PASS | `ranking_golden::subat_siralamasi_legacy_golden_ile_ayni` yeşil, D23 adaylarıyla |
| Windows'ta gerçek deneme | NOT VERIFIED | Windows makinesi yok. Yalnız çapraz derleme ve clippy yapıldı. |

Ara bir tam çalıştırmada `repo_core::concurrent_restores_and_purges_of_one_item_have_one_winner` bir kez düştü. Ardından 6 kez tek başına ve bir kez tam takımla çalıştırıldı; hepsi yeşil. Test, çöp kutusundaki eşzamanlılık yarışını sınıyor ve bu görevin dokunmadığı `trash.rs`'e ait. Ara sıra düşen (flaky) bir test olabilir; ayrı bir görevde bakılmalı.

## Değişen dosyalar
- Çekirdek: `docx.rs`, `extract.rs`, `mixing.rs` (alan ekleme), `pipeline.rs`, `ranking.rs`, `session.rs`, `search/{mod,parse,scan}.rs`
- Çekirdek testleri: `tests/{dsf.rs (yeni), search_variants.rs (yeni), search_scan.rs, ranking_golden.rs, fixtures_golden.rs}`, `tests/fixtures/dsf/{DSF.docx, make_dsf.py}` (yeni)
- Uygulama: `repo/{actions.rs, mod.rs, tests.rs}`, `search/mod.rs`, `main.rs` (tek satır bağlantı)
- Yeni bağımlılık yok.

## Port-notes farkları
- §3.4 diyor ki "DSF eşleştirmeyi etkilemez". D23'ten sonra da dosya adı eşleştirmeyi etkilemiyor, ama sıralama satırındaki `DSF`/`VTR` işareti artık yok sayılıyor. §3.4'e D23 bağlantısı eklenmeli.
- §4.3 aday listesi D23 ile genişledi (yukarıdaki tablo).
- §3.7 (arama düzenleri) eksik. Arama artık şunları da tanıyor: `w:br`/`w:cr` ile ayrılmış satırlar; `KJ` sonrası `-` `–` `—` `.` ayracı; elle yazılmış liste işaretleri. Sıralama yolunun `kj_prefix_rest` ve D7 kuralı değişmedi.
- Arama önbelleği sürümü 2 oldu. Port-notes'ta önbellek sürümü geçmiyor; `systemPatterns.md`'ye not düşülebilir.

## Atlananlar ve riskler
- Kullanıcının gerçek DSF ve KJ dosyaları görülmedi. DSF kök nedeni sentetik fixture ve ekip alışkanlığına dayalı varsayımla gösterildi (işaretli sıralama satırı, kısa başlık). Gerçek bir DSF ve sıralama örneği istenmeli.
- Madde 1'de kod düzeyinde hata bulunamadı. Kullanıcı Windows'ta neyi gördüğünü (hangi düğme, hangi klasör) tarif ederse yeniden bakılmalı. Ayrıca bir Explorer'dan bırakma testi Windows'ta elle yapılmalı.
- Explorer ile depoya doğrudan kopyalanan dosyalar Depo işlemi sayılmaz. Arama ancak Depo'da "Yenile", Arama'da "Yenile", 10 dakikalık zamanlayıcı ya da yeniden açılışla taranır. Arama sayfası açılınca tarama tetiklemek `ui/**` (`changed current-page`) işi; 030/031'e önerilir.
- Önbellek sürümü yükseltildiği için ilk açılışta tüm depo baştan okunur. Büyük UNC deposunda ilk tarama uzun sürebilir.
- Hedef dizin `/tmp/kaje-target-029` iş bitince silindi.
