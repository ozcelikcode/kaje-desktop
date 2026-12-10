# 032 — Beta.2 arayüz bağlaması (Arama, Depo önizleme, Bilgi)

**Tarih:** 2026-12-10 · **Worktree:** `/Users/ozcelik/dev/pro-cg/kaje-wt-032` (branch `task/032-beta2-wiring`) · Rust 1.100.1, arm64 macOS, `CARGO_TARGET_DIR=/tmp/kaje-target-032`.
Git durumu değiştirilmedi. `memory-bank/`, `.github/`, `packaging/` dokunulmadı. Yeni bağımlılık yok.

## Ne bağlandı

### 1. KJ Arama (`crates/kaje-app/src/search/{mod,view}.rs`)
- **`source-summary`**: `view::source_summary` → `Kaynak: Yerel Depo (C:\…), Ağ deposu (\\sunucu\paylasim)`. Erişilemeyen kökün sonuna ` (erişilemedi)` eklenir. Metin açılışta, ayar değişince ve her taramadan sonra yazılır. Erişilemeyen kökler `view::unreachable_roots` ile hesaplanır. Bu yardımcı `scan_warning` ile ortaktır.
- **Tüm KJ listesi**: Boş sorgu `KjIndex::search_counted(query, usize::MAX)` ile tüm kayıtları getirir. Sıra çekirdekteki gibi yeni dosyadan eskiye, dosya içinde paragraf sırasıyla. Etiket `Tüm KJ'ler (12.480)`. Sorgu varken sınır 200'dür. Etiket artık toplam eşleşmeyi doğru gösterir: `38 sonuç` ya da `1.234 sonuç, ilk 200 gösteriliyor`. Eski kod tam 200 eşleşmede de yanlışlıkla "İlk 200…" diyordu. Satırlar arka planda (`kaje-arama` iş parçacığı) `Arc<Vec<HitRow>>` olarak üretilir. Arayüze **tembel bir `slint::Model`** verilir (`view::HitModel`). `SearchHit` yalnız ListView bir satırı istediğinde kurulur. Model sabittir ve `model_tracker` `&()` döner (docs.rs `slint::Model` belgesine göre).
- **İlerleme çubuğu**: `run_scan` her taramada `indexing=true` ve ilerleme değerlerini gönderir. Test, ilk tarama olmayan bir taramada `indexing`'in true olduğunu doğrular.
- **`scan-detail`**: `view::scan_detail`. Sonuç olarak şu metinlerden biri yazılır:
  - `12 dosya tarandı, hiçbirinde KJ bulunamadı.`: 029 `ScanReport.found_files` değerinden.
  - `Depo köklerinde .docx, .txt veya .doc dosyası bulunamadı.`
  - `Depo köklerine erişilemedi; dosya taranamadı.`: bütün kökler erişilemezse. Bu ek bir durumdur, çünkü "dosya bulunamadı" demek yanıltıcı olurdu.
  - İndeks doluysa boş metin.
- **Sayfa açılışında tarama**: `app.slint` içine `callback search-page-opened()` eklendi ve `changed current-page` içinde `current-page == 1` olunca çağrılır. Rust bu çağrıda `ScanJob::Scan` kuyruğa koyar. Kuyruktaki istekler birleştirilir ve değişmeyen dosyalar önbellekten gelir.

### 2. Depo içerik önizlemesi
- Çekirdeğe yalnız eklemeli değişiklik yapıldı. Yeni dosya `crates/kaje-core/src/search/preview.rs`: `preview_docx_bytes`, `preview_txt_bytes`, `DocumentPreview`, `PreviewLine`, `PREVIEW_LINE_LIMIT = 2000`, `PREVIEW_LINE_CHARS = 2000`.
  - **KJ satırı**: aramanın ayrıştırıcısındaki `kj_rest` ve `label_value` kullanılır (`KJ:`, `ÜST_KJ`, `ALT_KJ`, `BAŞLIK`, liste işaretli satır). Bu iki fonksiyon `parse.rs` içinde `pub(super)` yapıldı.
  - **Başlık**: çıkarımın (`extract::Scanner`) başlık seçimi izlenir. Başlık, `***` ile açılan bölümdeki ilk `is_likely_headline` satırıdır. KJ'den sonra gelen kalın ya da başlık stilli büyük harf satır da başlıktır. Word başlık stili de başlık sayılır.
  - İlk sürümde her büyük harf satır başlık sayılıyordu. Örnek belgelerde gövde metni tümüyle büyük harf olduğundan neredeyse her satır kalın görünüyordu. Bu durum ekran görüntüsünde fark edilip düzeltildi.
  - NFC uygulanır. Ardışık boş satırlar teke iner. Çok uzun satır 2.000 karakterde `…` ile kesilir; bu, bozuk ya da tek satırlık dev TXT dosyasına karşı korumadır.
- Uygulama (`crates/kaje-app/src/repo/{mod,preview,view,actions}.rs`):
  - `.docx` veya `.txt` seçilince `Preview::Document` oluşur ve `preview-kind = "document"`, `preview-lines` doldurulur.
  - Okuma depo işçi iş parçacığında (`kaje-depo`) yapılır. Boyut sınırı 20 MiB'dir ve bağlantılar reddedilir (`read_limited` / `checked_entry`).
  - 2.000 satırı aşan belgede bir boş satır ve devam notu eklenir: DOCX için `Devamı için Word'de açın.`, TXT için `Devamı için dosyayı uygulamada açın.`. Bozuk DOCX mevcut `unsupported` hata kartına düşer.
  - **Düzenle** mevcut `open-entry` düzenleyicisine geçer. Kaydet ya da Vazgeç sonrasında `preview_selected_document` önizlemeyi diskten yeniden okur. `.doc` dosyasında dönüştürme önerisi aynen kalır.
- **PDF çözünürlüğü**: Arayüz önizleme alanının genişliğini Rust'a vermiyor. Bu yüzden `Sender::request` pencerenin fiziksel boyutunu `Pending.viewport` alanına yazar. `preview::render_size` sayfayı "pencere genişliğinin yarısı × pencere yüksekliği" kutusuna sığdırır, uzun kenarı 1.000–3.200 px arasında tutar. Örnekler:
  - A4 sayfa, 1920×1080 ekran, %150 ölçek (2880×1620 fiziksel): 1145×1620 px.
  - Eski sabit değer 1400 px idi.
  - pdfium-render'da yeni API kullanılmadı; mevcut `set_fixed_size` kullanılmaya devam ediyor.

### 3. Bilgi sayfası (`crates/kaje-app/src/info.rs`, `crates/kaje-platform/src/open.rs`)
- `version-label` = `Kaje Desktop 0.1.0-beta.1`. Ayarlar modülündeki ayarlayıcı buraya taşındı.
- `open-url`: izin listesi `ALLOWED_URLS` şu üç adresi içerir ve adres **birebir** eşleşmelidir:
  - `https://ozcelikstudio.com`
  - `mailto:support@ozcelikstudio.com`
  - `https://slint.dev`

  Başka bir adreste açıcı hiç çağrılmaz.
- Platformda yeni `kaje_platform::open_url` var:
  - Windows'ta `ShellExecuteW` kullanılır. `open_with_default` ile aynı `launch` yolunu paylaşır.
  - macOS'ta `/usr/bin/open` kullanılır.
  - İkinci bir savunma olarak yalnız `https://` ve `mailto:` kabul edilir; boşluk ya da denetim karakteri içeren adres reddedilir.
- `open-licenses`: davranış aynıdır (exe yanındaki `THIRD_PARTY_LICENSES.html`).
- **Eksik düzeltildi**: Eskiden hata Ayarlar sayfasının durum satırına yazılıyordu ve Bilgi sayfasında görünmüyordu. Artık `info-error` ile Bilgi sayfasında gösteriliyor ve günlüğe yazılıyor.

### 4. 030 bağlama denetimi: bulunan eksikler
| Bulgu | Durum |
|---|---|
| `resort-now`, `auto-resort(-toggled)`, `auto-schedule(-toggled)`, `auto-schedule-status`, `ranking-toast`, `auto-lead-minutes/-error`, `auto-root-choices/-index`, `NewsFile.dsf` | Rust'ta bağlı (`actions.rs:481`, `settings/mod.rs:159-248,427-433`, `automation/mod.rs`, `ranking_view.rs`). `app.slint` RankingPage ve SettingsPage'e iki yönlü aktarıyor. |
| **`KjBlock.source` DSF vurgusu hiç çalışmıyordu.** Arayüz `block.source == "DSF"` ile karşılaştırıyor, Rust ise tam dosya adını (`… DSF.docx`) gönderiyordu. | Düzeltildi: `ranking_view::blocks_model` DSF kaynağı için `"DSF"` gönderir (`is_dsf_name`), diğerlerinde tam adı. |
| **`NewsFile` yapısında `dsf: bool` iki kez tanımlıydı** (`ranking_types.slint`; 030 ve 031 ayrı ayrı eklemiş). Slint derliyordu ama sözleşme hatalıydı. | Yinelenen alan silindi. |
| `open-licenses` hatası Bilgi sayfasında görünmüyordu (Ayarlar durum satırına gidiyordu). | Bkz. madde 3. |
| `open-url` Rust'a bağlı değildi. | Bağlandı. |

### Arayüz (`ui/`) değişiklikleri: yalnız bağlama için
- `app.slint`: `callback search-page-opened()` eklendi ve `changed current-page` içinde çağrılıyor. `in property <string> info-error` eklendi ve InfoPage'e aktarılıyor.
- `pages/info_page.slint`: `in property <string> info-error` eklendi. Lisans düğmesinin altında, değer boş değilse küçük `Theme.danger` metniyle gösteriliyor.
- `pages/ranking_types.slint`: yinelenen `dsf` alanı silindi.

## Tüm KJ listesinin performansı (release, M serisi Mac, yazılım çizici)
| Ölçüm | Değer | Komut |
|---|---|---|
| 12.480 KJ arka plan sorgusu ve satır üretimi | 4,6–9,5 ms | `cargo test --release -p kaje-app full_list_timing -- --ignored --nocapture` → `12480 KJ: arka plan sorgusu 9.50375ms; tembel model + 30 görünür satır 183.25µs` |
| 50.000 KJ arka plan sorgusu | 19,7 ms | aynı komut → `50000 KJ: arka plan sorgusu 19.72175ms` |
| Modeli arayüz iş parçacığında uygulama (12.480) | **14 µs** | `full_list_ui_timing` → `modeli uygulama (UI iş parçacığı) 14.166µs; ilk çizim 4.893709ms` |
| 12.480 satırlı pencerenin ilk çizimi (1280×720) | 4,9 ms | aynı |
| 4 seçim değişikliği ve yeniden çizim | toplam 10,9 ms | aynı |
| Karşılaştırma: tüm `SearchHit` nesnelerini baştan kurmak | 10,9 ms (12.480), 26 ms (50.000) | `full_list_timing` |
| Depo: 2.400 satırlık TXT önizlemesi (2.002 satır) | okuma ve model 2,4 ms (işçi); ilk çizim 43 ms | `beta2_capture` → `depo uzun txt: 2002 satır; okuma+model 2.432792ms; ilk çizim 43.298875ms` |

Arayüz iş parçacığı 12.480 satırda pratikte hiç beklemiyor. Depo önizlemesi 031'deki gibi `ScrollView` + `for` ile kaldı, çünkü 2.000 satırda ilk çizim 43 ms ve ListView'a geçmek gerekmedi.

## Ekran görüntüleri (gerçek bağlamalar, `samples/word` kopyası kök, 1280×720, açık tema)
`KAJE_032_CAPTURE_DIR=… cargo test --release -p kaje-app beta2_capture -- --ignored --nocapture`
- `docs/agent-tasks/reports/032/032-search-all-1280x720.png`: boş sorgu, `Tüm KJ'ler (159)`. Sağ üst köşede `Kaynak: Yerel Depo (/tmp/…/Haber Deposu), Ağ deposu (\\sunucu\paylasim) (erişilemedi)` ve erişilemeyen kök uyarısı.
- `docs/agent-tasks/reports/032/032-repo-docx-preview-1280x720.png`: `04 ŞUBAT 2026.docx` içerik önizlemesi. Başlık `EGE'DE GÖÇMEN FACİASI` kalın, gövde normal, KJ satırı mono ve sol çizgili. Altta Word'de aç ve Düzenle düğmeleri.
- `docs/agent-tasks/reports/032/032-repo-long-txt-1280x720.png`: 2.400 satırlık TXT, KJ satırları işaretli.
- `docs/agent-tasks/reports/032/032-info-1280x720.png`: Bilgi sayfası, `Kaje Desktop 0.1.0-beta.1`.

**Görsel eleştiri**:
- İlk docx görüntüsünde büyük harf gövde paragraflarının tümü kalındı. Başlık kuralı çıkarım kuralına çekilerek düzeltildi; yeni görüntüde yalnız blok başlığı kalın.
- Kaynak satırı uzun yollarda elide oluyor. macOS geçici klasör yolu (`/var/folders/…`) ilk denemede ` (erişilemedi)` ekini kesti; yakalama için kısa `/tmp/kaje…` yolu kullanıldı. Windows'ta `C:\…` daha kısadır ve uzun metinde 031'in ipucu var.
- Bilgi görüntüsünde yan menüde "KJ Arama" ve "Depo" öğeleri hafif gri. Bu, headless gezinmede kalan hover ya da basılı durumu gibi görünüyor ve 031 bileşeni kapsamında. Gerçek fare ile denenmedi.
- Belgede `***` ayracı düz metin olarak görünüyor. Belge içeriğidir, ama Neon ileride soluk gösterebilir.

## Kabul kriterleri
| Kriter | Durum | Kanıt |
|---|---|---|
| Kaynak satırı ve erişilemeyen kök eki | PASS | `source_summary_and_scan_detail_texts ... ok`; Slint testinde `get_source_summary() == "Kaynak: Yerel Depo (<dir>)"` |
| Boş sorguda tüm liste, yeniden eskiye sıra, `Tüm KJ'ler (12.480)`, tembel model | PASS | `empty_query_lists_every_kj_newest_first_through_a_lazy_model ... ok` (12.480 satır, ilk satır en yeni dosya, model `row_count` 12.480) |
| Sorgu etiketi doğru | PASS | aynı test: `12.480 sonuç, ilk 200 gösteriliyor` / `10 sonuç`; `turkish_number_date_and_labels ... ok` |
| `indexing` her taramada | PASS | `slint_siralama_ve_depo_geri_cagri_akislari ... ok`: sayfa açılışı taramasında `wait_for_view(|| window.get_indexing())` |
| `scan-detail` metinleri | PASS | `source_summary_and_scan_detail_texts ... ok` (12 dosya / 1.312 dosya / dosya yok / kök yok / dolu indeks) |
| Arama sayfası açılınca tarama | PASS | Slint testi: Depo'yu atlayarak diske yazılan `Explorer'dan.txt`, `set_current_page(1)` sonrası sonuçlarda 2. satır olarak görünür; silinince yeniden açılışta 1 satıra iner |
| docx/txt önizleme satırları, KJ ve başlık işaretleri, kesme, NFC, Türkçe kodlama | PASS | `cargo test -p kaje-core --test search_preview` → `5 passed`; `selecting_docx_and_txt_shows_marked_content_and_refreshes_after_editing ... ok` (2.002 satır, `Devamı için dosyayı uygulamada açın.`, bozuk docx hatası, kaydet/vazgeç sonrası yenileme); Slint testinde `preview-kind == "document"` ve `is_kj` |
| PDF çözünürlüğü alana göre | PASS (birim) | `truncated_docx_points_to_word_and_pdf_size_follows_the_window ... ok` |
| URL izin listesi, izinsiz URL açılmaz | PASS | `slint_info_page_opens_only_allowed_links` (açıcı yalnız 3 izinli adresle çağrıldı; 7 izinsiz adreste `Bu bağlantı uygulama içinden açılamaz.`); `only_https_and_mailto_without_spaces_are_openable ... ok` (platform) |
| Lisans dosyası yoksa görünür hata | PASS | aynı Slint testi: açıcı çağrılmadı, `info-error` "lisans" içeriyor |
| `cargo fmt --all --check` | PASS | çıkış 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished 'dev' profile … in 16.60s` |
| `cargo test --workspace` | PASS | 326 geçti, 0 başarısız, 6 yok sayıldı (pdfium gerçek DLL, 026 yakalama, çekirdek arama perf, ve bu görevin `full_list_timing`, `full_list_ui_timing`, `beta2_capture` yakalama/ölçüm testleri; üçü ayrıca çalıştırıldı ve geçti) |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished 'dev' profile … in 47.11s` |
| Ekran görüntüleri raporda | PASS | yukarıdaki 4 dosya |

## Doğrulanmadı (NOT VERIFIED)
- **Windows'ta `open_url` / `ShellExecuteW`**: yalnız Windows hedefine derleme denetimi yapıldı. Tarayıcı ve e-posta istemcisinin gerçekten açılması denenmedi.
- **Gerçek PDFium ile PDF çizimi ve bulanıklık**: macOS'ta PDFium yok. `render_size` yalnız birim testiyle doğrulandı. Windows'ta %125/%150 ölçekte görsel kontrol gerekli.
- **ListView'da 12.480 satırı gerçekten kaydırma**: Headless testte ListView'un viewport'u değiştirilemedi. Seçim değişikliği ve çizim ölçüldü, kaydırma ölçülmedi.
- **Gerçek winit penceresinde sayfa geçişi**: `changed current-page` headless Slint'te sınandı. Gerçek pencerede Ctrl+2 ile tetiklenmesi elle denenmedi.
- **Ağ deposunda sayfa her açıldığında tarama maliyeti**: Yavaş UNC bağlantısında her açılışta tam dizin yürüyüşü yapılır; okuma yalnız değişen dosyalar içindir. Gerçek ağda süre ölçülmedi.
- Tema: yalnız açık tema görüntülendi.

## Riskler ve notlar
- Sayfa her açıldığında tarama yapıldığı için ilerleme çubuğu her açılışta kısa süre görünür. Bu brief'in istediği davranış.
- `KjIndex::search` artık `search_counted` üzerinden çalışıyor; davranış aynı (`search_index` testleri geçti).
- Yeni bağımlılık eklenmedi. Slint `Model` API'si context7 (docs.rs `slint::Model`) üzerinden doğrulandı. pdfium-render için yeni API kullanılmadı.

## Port-notes farkları
- **§3.1 başlık kuralı Depo önizlemesinde**: Önizleme başlığı çıkarımın blok başlığı seçimini izler. Ek olarak Word başlık stili (`Heading N`) her zaman başlık sayılır. Çıkarım bunu yapmaz. Bu yalnız gösterimdir ve sıralamayı etkilemez.
- **Arama sonucu etiketi**: Port-notes'ta boş sorgu davranışı "son 10 KJ" olarak geçiyorsa, beta.2 ile "tüm KJ'ler, yeniden eskiye" oldu. Sorgu etiketi toplam eşleşme sayısını gösterir. Port-notes'a işlenmeli.
- **`scan-detail` erişilemeyen kök durumu**: `Depo köklerine erişilemedi; dosya taranamadı.` metni brief'te yoktu; yanıltıcı "dosya bulunamadı" mesajını önlemek için eklendi.
