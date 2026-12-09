# 026 — KJ Arama ekranını çekirdeğe bağlama: rapor

Ajan: Opus 5.5 (Claude Code alt ajanı), worktree `kaje-wt-026`, dal `task/026-search-wiring`. Commit yapılmadı.
`CARGO_TARGET_DIR=/tmp/kaje-target-026`.

## Değişen dosyalar
- Yeni: `crates/kaje-app/src/search/mod.rs` — `search::bind(&window, reveal)`; arama iş parçacığı (`kaje-arama`), tarama iş parçacığı (`kaje-arama-tarama`), sorgu sürüm sayacı (`QueryClock`), 100 ms debounce (`Timer` SingleShot yeniden başlatılır), kopyalama + toast (2 sn), "Dosyaya git", periyodik tarama `Timer`, `Drop`'ta `cancel` bayrağı + Stop.
- Yeni: `crates/kaje-app/src/search/engine.rs` — `Engine` (önbellek yükleme `IndexCache::load` → `KjIndex::from_cache`; `scan`; atomik `save`), `WordConverter: DocConverter` (`cache_dir()/doc-cache/<yol FNV-1a>-<boyut+mtime FNV-1a>.docx`; aynı boyut+mtime → yeniden kullanır, eski sürüm dosyasını siler).
- Yeni: `crates/kaje-app/src/search/view.rs` — `TextSpan` bölme, Türkçe binlik / tarih ("04 Şubat 2026"), `result-label`, `index-progress-label`, `index-summary`, `source-folder`, kopyalama metni, uyarı metni.
- Yeni: `crates/kaje-app/src/search/tests.rs` — 10 test + 1 `#[ignore]` ekran görüntüsü testi.
- `crates/kaje-app/src/main.rs`: `mod search;` ve `let _search = search::bind(&window, repository.revealer())?;` (repo bağlaması önce, arama sonra düşer).
- `crates/kaje-app/src/repo/mod.rs` (eklemeli): `Command::Reveal(PathBuf)`, `Repository::reveal` (en uzun eşleşen kök; erişilemeyen kökü bir kez yeniden yoklar; kök değişirse `leave_selection` + `activate_root`; `check_folder` ile bileşen/bağlantı denetimi; ağaçta ata klasörleri açar; klasöre gider; dosyayı seçer). **Tek değişiklik:** `is_unc` `fn` → `pub(crate) fn` (aramada kök türü için yeniden kullanıldı, kopya yazılmadı).
- `crates/kaje-app/src/repo/actions.rs` (eklemeli): `Binding::revealer()` (`current-page = 2`, `repo-busy`, "Dosya açılıyor…", `Job::Command(Reveal)` — repo kuyruğuna doğrudan gönderilir, meşgulse sıraya girer); `closes_rename` listesine `Command::Reveal(_)` kolu.
- `crates/kaje-app/src/repo/tests.rs` (eklemeli): `reveal_opens_folder_expands_tree_and_selects_file`.
- Ekran görüntüleri: `docs/agent-tasks/reports/026/search-{sehit,gazze,toast}.png`.
- **Dokunulmadı:** `.slint` dosyalarının hiçbiri (sözleşme yeterliydi), `kaje-core`, `kaje-platform`, `Cargo.toml`/`Cargo.lock`, `src/actions.rs`, `src/tests.rs`.

## Bağımlılık
Yeni bağımlılık yok. `arboard`, `chrono`, `slint`, `image` (yalnız ekran görüntüsü testi) zaten vardı.
Kontrol edilen API'ler (context7, docs.rs slint): `Timer::start/restart/stop`, `TimerMode::{SingleShot,Repeated}`, `invoke_from_event_loop`; `arboard::Clipboard::{new,set_text}` mevcut kodla aynı kullanım.

## Davranış
- **Açılış:** pencere `indexing = true`, "Arama önbelleği yükleniyor…" ile açılır; önbellek tarama iş parçacığında okunur (arayüz bloklanmaz), indeks hemen değiştirilir, `index-summary` önbellek dosyasının mtime'ı ile yazılır ("Son güncelleme HH:MM", bugün değilse tarih de), mevcut sorgu yeniden çalıştırılır. Ardından ilk tarama başlar.
- **Tarama:** `progress` ≥100 ms aralıkla (son adım her zaman) arayüze gider: `index-progress` 0..1, "Taranıyor: 412 / 1.312 dosya". Bitince önbellek kaydedilir, indeks `Arc<RwLock<Arc<KjIndex>>>` içinde değiştirilir (arama sürerken eski `Arc` kullanılır), `index-summary`, `index-warning`, `skipped-files` ("<yol> — <neden>"), `index-empty = boş` (tarama bitti) yazılır ve sorgu yeniden çalıştırılır.
- **Uyarılar:** erişilemeyen kök → "<yol> erişilemedi; yalnız yerel depo arandı." (kalan kökler ağ ise "yalnız erişilebilen depolar arandı.", hiç kök kalmadıysa "önceki taramanın sonuçları gösteriliyor."); "N dosya okunamadı."; önbellek okuma/kaydetme hataları. Hepsi ayrıca `kaje.log`'a.
- **Tek tarama:** iş kanalı tek işçi; tarama sürerken gelen istekler kuyrukta birikir, tarama bitince hepsi tek taramaya indirgenir. `refresh-index` ve `search_rescan_minutes` (>0) zamanlayıcısı aynı kanala yazar.
- **Sorgu:** her `query-edited` sürümü hemen artırır; 100 ms sonra sorgu arama iş parçacığına gider. İş parçacığı kuyruğu en son sorguya indirger, eskimiş sürümü hiç aramaz; sonuç arayüze gelince sürüm hâlâ güncel değilse atılır. Boş sorgu (`fold` sonrası boş) → en yeni 10 KJ, `result-label = ""` (UI "Son eklenen KJ'ler" yazar); aksi hâlde "38 sonuç" / 200'de "İlk 200 sonuç gösteriliyor". Yeni sonuçta `selected-index = 0`.
- **Kopyalama:** satır verisi (orijinal NFC metin) saklanır; `copy-upper/lower/both` metni değiştirmeden panoya yazar. "İkisi" = `ÜST\nALT`, alt boşsa yalnız ÜST. ÜST/ALT boşsa panoya yazılmaz, toast "Bu KJ'nin ALT satırı yok." vb. Pano hatası → toast "Panoya kopyalanamadı: …" + log.
- **Dosyaya git:** yol ayardaki köklerin dışında → toast + log, sayfa değişmez. İçindeyse Depo sayfası açılır, repo işçisi `Reveal` çalıştırır; hata (silinmiş dosya, kök erişilemez, taslak kaydedilmemiş) Depo'nun `error-text` bildiriminde Türkçe görünür.
- **.doc:** `WordConverter` `kaje_platform::convert_doc_to_docx` çağırır; hata → "Word ile dönüştürülemedi. …" ve dosya okunamadı listesine girer. `cache_dir()` alınamazsa önbellek ve dönüştürücü kapalı, tarama yine çalışır.
- **Kapanış:** `Binding::drop` → `cancel = true`, Stop, en fazla 3 sn bekleme (repo kalıbı).

## Kabul kriterleri
| Ölçüt | Sonuç | Kanıt |
|---|---|---|
| Açılışta önbellek varsa indeks taramadan önce kullanılabilir; tarama arayüzü dondurmaz | PASS | `scan_then_search_builds_result_model_and_cache_is_used_on_next_start ... ok` (ikinci `Engine::load` taramasız 3 KJ verir, "istanbul kar" bulunur). Yükleme ve tarama `kaje-arama-tarama` iş parçacığında; arayüz yalnız `invoke_from_event_loop` ile güncellenir (kod incelemesi + ekran görüntüsü testinde tarama sırasında olay döngüsü pompalanmaya devam etti). |
| Yazdıkça arama, eski sonuç yeni sonucu ezmez (test) | PASS | `late_result_of_old_query_is_dropped ... ok`. Kırmızı kanıt: `run_query` içindeki sürüm denetimi geçici silinince `test search::tests::late_result_of_old_query_is_dropped ... FAILED`; geri alındı. |
| Kopyalama metni dosyadaki metinle birebir; alt boşsa yalnız ÜST | PASS | `copy_text_is_verbatim_and_lower_may_be_empty ... ok` (sondaki boşluklar, `i̇ı` korunur); uçtan uca testte "gazze" sonucu `GAZZE'DE ATEŞKES GÖRÜŞMESİ` (alt boş). Ekran testi: `invoke_copy_both(0)` → `toast: KJ kopyalandı`. |
| Dosyaya git Depo'da doğru dosyayı seçer | PASS | `repo::tests::reveal_opens_folder_expands_tree_and_selects_file ... ok` (ikinci köke geçer, `current` = dosyanın klasörü, `selected` = dosya, 4 ata klasör ağaçta açık; kök dışı → "Dosya hiçbir depo kökünün içinde değil."; silinmiş dosya → "…bulunamadı…"; `..` içeren yol reddedilir). Ekran testi: `invoke_open_source(0)` → `reveal: Some(".../Haber Deposu/2026/ŞUBAT/REHBER'DE GöNDEM 17.07.2026.docx")`. Slint penceresinde Depo sayfasının bu dosyayı seçili gösterdiği **ekranda** doğrulanmadı (yalnız `Repository` düzeyinde). |
| `cargo fmt --all --check` | PASS | çıkış 0 (`FMT_OK`) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `cargo clippy: No issues found` |
| `cargo test --workspace` | PASS | toplam 277 geçti, 0 başarısız, 3 ignored; `kaje-app`: `test result: ok. 29 passed; 0 failed; 2 ignored` (yeni: 10 arama + 1 reveal) |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile [unoptimized + debuginfo]` |

## Ekran görüntüsü
Yöntem: gerçek `bind_engine` + gerçek `AppWindow`, Slint yazılım çizicisi (`MinimalSoftwareWindow`), `samples/word` kopyası `Haber Deposu/2026/ŞUBAT` altında kök. Komut:
`KAJE_026_CAPTURE_DIR=docs/agent-tasks/reports/026 cargo test -p kaje-app search_page_capture -- --ignored --nocapture` →
`sehit: 1 sonuç | 159 KJ, 7 dosya. Son güncelleme 23:36`, `gazze: 15 sonuç | …`, `toast: KJ kopyalandı`.
Dosyalar: `docs/agent-tasks/reports/026/search-sehit.png`, `search-gazze.png`, `search-toast.png` (1440×900) açılıp incelendi.
- Vurgular doğru yerde (`ŞEHİT`, `GAZZE` / `GAZZE'YI` içinde), kaynak satırı "Yerel Depo › 2026/ŞUBAT", tarih "09 Aralık 2026" (kopyalanan dosyanın mtime'ı), başlık sütunu dolu, alt boş kayıtlarda "Alt KJ yok", toast alt ortada.
- Not: winit ile gerçek pencere (macOS) açılıp yakalanmadı — NOT VERIFIED (yazılım çizicisi aynı `.slint` ve Rust bağlamasını kullanır; yazı tipi işlemesi farklı olabilir).
- Not: ekran testi `invoke_copy_both` çağırdığı için çalıştırıldığı makinenin gerçek panosuna bir KJ metni yazar.

## Atlananlar / doğrulanmayanlar
- NOT VERIFIED: Slint olay döngüsü düzeyinde otomatik test (debounce zamanlayıcısı + `apply_results` sürüm reddi). `slint::platform::set_platform` süreç başına bir kez çalışır ve mevcut `src/tests.rs` (dokunma listesinde) bunu kullanıyor; bu yüzden pencere düzeyindeki akış yalnız `#[ignore]` ekran testinde çalıştırıldı. Sürüm reddi `run_query` + `QueryClock` düzeyinde testli; `apply_results` aynı `is_current` denetimini kullanır.
- NOT VERIFIED: Windows çalışma zamanı (UNC kök, Word ile `.doc` dönüştürme, `%LOCALAPPDATA%` önbellek). macOS'ta `convert_doc_to_docx` `textutil` kullandığı için `.doc` testi burada başarılı dönüşüm + yeniden kullanım yolunu doğruladı; hata yolu yalnız mesaj biçimi olarak kodda.
- Ayarlar ekranından değiştirilen `search_rescan_minutes` / depo kökleri çalışma sırasında yeniden okunmaz (açılışta okunur); 024 ayarları canlı uygularsa yeniden bağlama gerekir.
- "Mevcut pano yardımcısını yeniden kullan": `actions.rs`'teki yardımcı ayrı bir fonksiyon değil, `bind_clipboard` içinde kapanış; `actions.rs` sahip olunan dosyalar dışında olduğundan aynı tembel `RefCell<Option<Clipboard>>` kalıbı aramada yeniden yazıldı (6 satır). Ortak fonksiyona çıkarmak müdürün kararına bırakıldı.
- `show-skipped` geri çağrısı bağlanmadı (liste zaten `skipped-files` ile dolu; aç/kapa UI içinde).
- `memory-bank/progress.md` güncellenmedi (brief yasaklıyor; müdür işler).

## Port-notes farkları
1. Legacy'de depo taraması / önbellek / "dosyaya git" yok; bu davranışların tamamı yeni (port-notes'ta §3.x arama bölümüne eklenebilir): boş sorguda en yeni 10 KJ, 200 sonuç sınırı, 100 ms debounce.
2. Kopyalamada "İkisi" `ÜST\nALT` (LF). Windows'ta bazı hedef programlar CRLF bekleyebilir; brief LF dediği için LF kullanıldı.
3. ÜST'ü boş kayıt (öksüz `ALT_KJ`, 021 port-notes farkı 5) için "ÜST" kopyalama panoya yazmaz, toast "Bu KJ'nin ÜST satırı yok." der; "İkisi" yalnız ALT'ı kopyalar. Brief bu durumu belirtmiyordu.
4. Erişilemeyen kök uyarısında brief örneği "yalnız yerel depo arandı"; kalan kökler arasında ağ kökü varsa "yalnız erişilebilen depolar arandı", hiç kök kalmadıysa "önceki taramanın sonuçları gösteriliyor" yazılır (çekirdek erişilemeyen kökün önbellek kayıtlarını korur).
