# 034 — Sayfalar arası hızlı geçişte donma: rapor

**Ajan:** Opus 5.5 (Claude Code alt ajanı) · **Dal:** `task/034-page-switch-freeze` · **Tarih:** 2026-12-10
**Not:** Windows makinesi ve gerçek ağ paylaşımı yok. Bütün kanıt kod okuması ile macOS'taki başsız (headless) Slint testlerinden geliyor. Donma Windows'ta yeniden üretilmedi.

## Kabul ölçütleri

| # | Ölçüt | Durum | Kanıt |
|---|---|---|---|
| 1 | Kök neden(ler) kanıtla açıklanmış | **NOT VERIFIED** (kodla gerekçelendirildi, Windows'ta yeniden üretilmedi) | Aşağıda "Kök neden". Sayfa değişimi Rust geri çağrılarının hiçbiri (önce de) doğrudan engelleyen G/Ç yapmıyordu; bu yüzden tek bir "suçlu çağrı" kanıtlanamadı. Kanıtlanan: her Arama girişinde tam bir artımlı tarama başlıyordu, bu tarama ağ paylaşımını baştan dolaşıyor, başarısız `.doc` dosyaları için Word'ü her seferinde yeniden çalıştırıyor ve önbelleğin tamamını yeniden yazıyordu. Ayrıca her geçiş Depo kilit dosyası işi kuyruğa ekliyordu. Ana iş parçacığında günlük yazımı da doğrudan dosya G/Ç'siydi. |
| 2 | UI iş parçacığında engelleyen G/Ç kalmadı (tablo) | **PASS** (sahip olunan dosyalar için) / iki dosya kapsam dışı | Aşağıdaki tablo. Sahip olunan modüllerde (search, repo, actions, automation) kalan tek bekleme `Binding::drop` içinde, yalnız kapanışta (≤3 sn). Kapsam dışı: `settings/mod.rs` ile `schedule_view/mod.rs` kaydetmeleri (kullanıcı eylemi, sayfa geçişi değil) ve senkron `rfd` diyalogları. Bunlar "Açık riskler" bölümünde. |
| 3 | Yeni testler + fmt + clippy + workspace testleri temiz | **PASS** | `cargo fmt --all --check` çıkış 0. `cargo clippy --workspace --all-targets -- -D warnings` uyarısız bitti. `cargo test --workspace` tüm paketler ok (kaje-app 49 geçti, 5 yok sayıldı; kaje-core 106 + entegrasyon testleri; başarısız yok). |
| 4 | Gerekiyorsa port-notes'a davranış farkı | **PASS** | `memory-bank/port-notes.md` → **D24** (sayfa açılışında tarama sıklığı). `progress.md` ve `activeContext.md` güncellendi. |

## Kök neden (kodla gerekçelendirildi)

1. **Her Arama girişi tam bir tarama başlatıyordu** (`search/mod.rs`, eski `on_search_page_opened` → `request_scan(ScanJob::Scan)`, koşulsuz).
   - Kuyruk birleştirme yalnız *bekleyen* işleri birleştiriyordu. Tarama sürerken gelen her giriş, bitişte bir tarama daha ekliyordu. Hızlı geçişte ardı ardına tam taramalar çalışıyordu.
   - Her taramada:
     - (a) her kök için `fs::metadata` çağrılıyor ve UNC paylaşımı baştan dolaşılıyor (`kaje-core/src/search/scan.rs` `scan`/`walk`);
     - (b) ayrıştırılamayan dosyalar önbelleğe girmediği için yeniden deneniyor. `.doc` için bu, her taramada PowerShell + Word COM süreci demek (dosya başına 60 sn'ye kadar; `scan.rs` `read_entries` → `WordConverter::convert` → `kaje-platform/src/word.rs` `run_converter`);
     - (c) önbellek JSON'u değişiklik olmasa bile baştan yazılıyor (`engine.rs` `scan` → `cache.save`);
     - (d) bitişte arayüze yeni "tüm KJ" modeli, atlanan dosya modeli, çubuk durumu ve sorgunun yeniden çalıştırılması gönderiliyor (seçim 0'a dönüyor).
   - Ana iş parçacığındaki model uygulaması ucuz: 12.480 satır için 23 µs (`full_list_ui_timing`, release). Yani donma tek bir arayüz çağrısından değil, Windows'ta CPU, disk ve ağı dolduran üst üste taramalardan kaynaklanıyor olabilir. Bu Windows'ta doğrulanmadı.
2. **Ana iş parçacığında dosya G/Ç'si: `log_failure`** (`actions.rs`). Her çağrıda `%APPDATA%\…\kaje.log` dosyası açılıp yazılıyordu. `%APPDATA%` Roaming klasörüdür ve kurumsal Windows'ta sık sık ağ paylaşımına yönlendirilir. Ana iş parçacığından çağıranlar:
   - `show_notice` (Sıralama ve Ayarlar uyarıları);
   - otomasyon zamanlayıcıları: `submit_probe` "Ortak alan henüz yanıt vermedi", `schedule_probe`, `accept`;
   - Arama kopyalama/açma hataları;
   - `request_scan` hatası.

   Bu çağrılar sayfa geçişinin doğrudan yolunda değil, ama aynı iş parçacığında ve ağ yavaşken tam da bu mesajlar üretiliyor.
3. **Depo görünürlük işi her geçişte kuyruğa giriyordu** (`repo/actions.rs` `Job::Page(bool)`). Açık bir belge varken işçi her geçişte ağ paylaşımında kilit dosyası alıp bırakıyordu (`change_page` → `lock::acquire`/`release_lock`). Arayüzü dondurmuyordu, ama sonraki Depo komutlarını yavaş ağ G/Ç'sinin arkasında bekletiyordu. Kullanıcı bunu Depo'da "Dosya açılıyor…" katmanının takılması olarak görür.
4. **Kilit tutma süresi:** `publish_index` eski (büyük) `KjIndex`'i yazma kilidi altında bırakıyordu. `reload_settings` aynısını arayüz iş parçacığında yapıyordu. Arayüz her `deliver_scan` kapanışında aynı `RwLock`'u okuyor. Bekleme milisaniyeler mertebesindeydi ama sınırsızdı.

## Yapılan değişiklikler

- `crates/kaje-app/src/search/mod.rs`
  - Yeni `ScanRequests`: kilitsiz, yalnız atomikler. Tutulanlar: kuyruktaki/süren istek sayısı, son taramanın bitiş zamanı, sayfa açılışı aralığı.
  - `page_opened()`: tarama kuyruktaysa veya sürüyorsa `Pending`, son tarama 30 sn'den yeniyse `Recent`, yoksa tek bir `Scan` kuyruğa ekler (`PAGE_OPEN_MIN_INTERVAL = 30 sn`).
  - Yenile düğmesi, zamanlayıcı, Depo değişikliği ve ayar değişikliği koşulsuz istemeye devam ediyor.
  - Kuyruk boşaltma `next_batch` fonksiyonuna çıkarıldı ve birleşen istekleri sayıyor. İşçi tarama biter bitmez, arayüz `indexing=false` görmeden önce `finished(n)` çağırıyor.
  - `publish_index`: yazma kilidi yalnız `Arc` takası süresince tutuluyor; eski indeks kilit dışında bırakılıyor.
  - `reload_settings`: eski indeks `drop_in_background` ile arka plan iş parçacığında bırakılıyor.
- `crates/kaje-app/src/repo/actions.rs`
  - `Pending.page_active` ve `page_queued` eklendi. Arayüz yalnız atomik yazıyor; kuyrukta en çok bir `Job::Page` oluyor; işçi en son durumu uyguluyor.
  - Yeni birim test.
- `crates/kaje-app/src/actions.rs` — `log_failure`:
  - Ana iş parçacığında satır `kaje-gunluk` iş parçacığına kuyruklanıyor (toplu yazım).
  - İşçi iş parçacıkları eskisi gibi doğrudan yazıyor; zaten arka plandalar ve kalıcılık korunuyor.
  - Günlük iş parçacığı başlatılamazsa eski senkron yazıma dönülüyor.
- Testler: `search/tests.rs` (2 yeni), `repo/tests.rs` (032 akışı D24'e göre güncellendi + hızlı geçiş döngüsü), `repo/actions.rs` (1 yeni).
- Bellek: `memory-bank/port-notes.md` (D24), `progress.md`, `activeContext.md`.

## UI iş parçacığı geri çağrıları tablosu

"Engelleyen?" sütunu: G/Ç veya süresi belirsiz kilit/kanal beklemesi. O(1) = kısa, sınırlı süreli kilit.

### Sayfa değişimi (`changed current-page`, `app.slint` 244–248)

| Geri çağrı | Dosya | Önce | Şimdi |
|---|---|---|---|
| `repo-page-changed(bool)` | repo/actions.rs | Hayır (kanal gönderimi), ama **her geçişte** işçiye kilit G/Ç'si | Hayır: 2 atomik + en çok 1 kanal gönderimi |
| `search-page-opened()` | search/mod.rs | Hayır (kanal gönderimi), ama **her girişte tam tarama** | Hayır: 3 atomik okuma + koşullu gönderim |
| `settings-page-opened()` | settings/mod.rs (kapsam dışı) | Hayır: saf hesap (`restore`/`render`) | Değişmedi |

### KJ Arama (`search/mod.rs`)

| Geri çağrı / zamanlayıcı / kapanış | Engelleyen? |
|---|---|
| `query-edited` (100 ms debounce zamanlayıcısı → kanal) | Hayır |
| `copy-upper/lower/both` | Hayır: `rows` Mutex O(1). İşletim sistemi panosuna `arboard` ile yazılıyor; pano başka uygulamada kilitliyse kısa yeniden deneme olabilir. Hata günlüğü artık asenkron. |
| `open-source` | Hayır: `RwLock` okuma O(1) (yazar artık yalnız takas tutuyor) + Depo kanalı |
| `refresh-index`, otomatik tarama `Timer` | Hayır (kanal) |
| `deliver_scan` kapanışları (ilerleme, bitiş) | Hayır: `RwLock` okuma O(1), model kurulumu tembel (12.480 satır = 23 µs) |
| `apply_results` (sorgu sonucu) | Hayır (ölçüldü: 23 µs) |
| `reload_settings` (Ayarlar kaydı) | Hayır: yazma kilidi O(1); eski indeks artık arka planda bırakılıyor (önce arayüzde, kilit altında bırakılıyordu) |
| `Binding::drop` | **Evet, yalnız kapanışta**: `recv_timeout(3 sn)` |

### Depo (`repo/actions.rs`)

| Geri çağrı / zamanlayıcı / kapanış | Engelleyen? |
|---|---|
| Gezinme ve dosya komutları: `select-root`, `open-folder`, `select-entry`, `open-entry`, `retry-root`, `refresh`, `toggle-node`, `new-folder`, `rename-entry`, `delete-entry`, `restore-trash`, `purge-trash`, `open-in-word`, `open-default`, `convert-doc` | Hayır: pencere özellikleri + kanal |
| Düzenleyici komutları: `edit-line`, `add-kj-line-after`, `delete-line`, `save-edits`, `discard-edits`, `pdf-prev`, `pdf-next` | Hayır: pencere özellikleri + kanal |
| `repo-trash-changed` | Hayır (kanal) |
| `add-files`, `add-folder` | Hayır: `rfd::AsyncFileDialog` + `spawn_local` |
| `repo-files-dropped`, `can-drop-repo-files`, `drop-repo-transfer` | Hayır |
| Kilit yenileme `Timer` (2 dk) | Hayır (kanal) |
| `deliver` → `View::apply` | Hayır: işçinin hazırladığı veriden model; PDF piksel tamponu taşınıyor, kopyalanmıyor |
| `Binding::drop` | **Evet, yalnız kapanışta**: `recv_timeout(3 sn)` |

### Sıralama (`actions.rs`)

| Geri çağrı / zamanlayıcı / kapanış | Engelleyen? |
|---|---|
| `resort-now`, `reset-ranking`, `remove-news`, `select-row`, `show-all-blocks`, `search-rows`, `toggle-only-missing`, `filter-blocks`, `pick-suggestion`, `save-manual`, `apply-split`, `reject-split`, `undo-split` | Hayır: `ui` Mutex O(1) (diğer tutucular da O(1)) + kanal |
| `add-news-files`, `add-ranking-file` | Senkron `rfd::FileDialog`: modal yerel diyalog, tasarım gereği; kullanıcı eylemi, sayfa geçişiyle ilgisiz |
| `can-drop-files`, `files-dropped`, winit `DroppedFile` + 25 ms zamanlayıcı | Hayır |
| `copy-xml` | Hayır (pano, yukarıdaki not) |
| `dismiss-banner` | Hayır |
| Saat `Timer` (30 sn) | Hayır (saf hesap) |
| `apply_view` kapanışı | Hayır: hazır `View`'dan model, Mutex O(1) |
| `show_notice` → `log_failure` | **Önce evet** (`%APPDATA%` dosya aç/yaz). **Şimdi hayır** (günlük iş parçacığına kuyruk). |

### Otomasyon (`automation/mod.rs`)

| Geri çağrı / zamanlayıcı / kapanış | Engelleyen? |
|---|---|
| İzleme `Timer` (5 sn) | Hayır: Mutex O(1) anlık görüntü + `try_send` (dolu kuyrukta beklemez). Dosya damgaları yoklama işçisinde okunuyor. |
| Plan `Timer` (30 sn) | Hayır: saf hesap + `try_send`. Hata/durum günlüğü önce senkron dosya G/Ç'siydi, şimdi asenkron. |
| `accept` kapanışı | Hayır |

### Kapsam dışı dosyalar (yalnız raporlandı)

| Geri çağrı | Dosya | Engelleyen? |
|---|---|---|
| `save-settings`, `sidebar-theme-changed`, `auto-resort/schedule-toggled` | settings/mod.rs | **Evet**: `ConfigStore::save_settings` arayüz iş parçacığında `%APPDATA%`'ya yazıyor. Kullanıcı eylemi, sayfa geçişi değil. |
| `add-repo-root`, `browse-repo-root`, `browse-xml-output` | settings/mod.rs | Senkron `rfd` modal diyalog |
| `open-config-folder` | settings/mod.rs | **Evet**: `fs::create_dir_all` + `open_with_default` |
| `save-plan` | schedule_view/mod.rs | **Evet**: `save_schedule` |
| `open-licenses` | info.rs | `fs::metadata` (exe klasörü, yerel) + açma |

## Testler

| Test | Ne kanıtlıyor | Sonuç |
|---|---|---|
| `search::tests::page_open_returns_fast_and_does_not_pile_up_scans_while_root_is_slow` (UI'sız) | Gerçek kuyruk mantığı (`next_batch` + `finished`) ile, tarama işçisi "yavaş kök"te takılıyken (test serbest bırakana dek): 500 sayfa açılışının her biri < 50 ms (**en yavaş 42 ns**), hepsi `Pending`. Arada gelen 5 Depo isteği tek taramada birleşiyor (`[1, 5, 1]`). Bitişten sonra 30 sn dolmadan `Recent`, yeni iş yok. Aralık 0'da `Queued`. | ok |
| `search::tests::queued_scan_requests_merge_into_one_batch` | `Reload` sonraki `Scan`'leri kapsıyor, `Stop` kesiyor, sayım doğru | ok |
| `repo::actions::tests::rapid_page_switches_queue_one_job_with_the_latest_state` | 1.000 geçişte Depo işçisine tek iş gidiyor ve son durum uygulanıyor | ok |
| `tests::slint_siralama_ve_depo_geri_cagri_akislari` → repo akışı (güncellendi) | Gerçek pencere bağlamasıyla: tarama yeni bittiyse sayfa açılışı tarama istemiyor. Aralık 0'da 032 davranışı korunuyor (Explorer'dan kopyalanan dosya görünüyor). Sayfalar 1/2/0/4/1/3 arasında 300 hızlı geçişte geri çağrılar < 50 ms (**en yavaş 8 µs**, debug) ve hiçbir anda 1'den fazla tarama kuyrukta değil. | ok |

Komutlar (`PATH="$HOME/.cargo/bin:$PATH" CARGO_TARGET_DIR=/tmp/kaje-target-034`):
```
cargo fmt --all --check                                   → çıkış 0
cargo clippy --workspace --all-targets -- -D warnings     → Finished, uyarı yok
cargo test --workspace                                    → tüm "test result: ok", başarısız 0
cargo test --release -p kaje-app full_list_ui_timing -- --ignored --nocapture
  → 12.480 KJ: arka plan sorgusu 4,5 ms; modeli uygulama (UI) 23 µs; ilk çizim 4,8 ms
```

## Açık riskler / sonraki adımlar

- **Windows'ta elle doğrulama gerekli:** UNC kökü yavaş/erişilemezken Sıralama → Arama → Depo arasında hızlı geçiş denenmeli. Ardından `kaje.log`'da her girişte tarama satırı olmadığı görülmeli.
- **Slint tarafı (Neon'a, kapsam dışı, ölçülmedi):** sayfalar `if root.current-page == N : Page {}` ile her geçişte yeniden kuruluyor. `repo_page.slint` 2179 (`preview-lines`) ve 2332 (`edit-lines`) sanallaştırılmamış `ScrollView` + `for`. Uzun bir belge açıkken Depo'ya her girişte bütün satırlar yeniden örnekleniyor; aralıklı donmanın diğer güçlü adayı bu. Ayrıca `ranking_page.slint` 2058 `for tok in row.tokens` var. Önerilen ölçüm: başsız pencerede 3.000 satırlık `preview-lines` ile `set_current_page(2)` + `take_snapshot` süresi.
- **Kapsam dışı ana iş parçacığı G/Ç'si:** Ayarlar ve Bülten Planı kaydetmeleri ile `open-config-folder` (yukarıdaki tablo). Kullanıcı eylemidir ama `%APPDATA%` ağa yönlendirilmişse kayıt anında donabilir; ayrı görev önerilir.
- **Başarısız `.doc` dönüşümleri önbelleğe alınmıyor:** zamanlayıcı ya da Yenile ile her taramada Word yeniden çalışıyor (arka planda). Başarısızlığı (yol, boyut, mtime) ile önbelleğe almak çekirdek değişikliği gerektirir (`kaje-core/src/search/scan.rs`); ayrı görev önerilir.
- **Önbellek her taramada yeniden yazılıyor** (değişiklik olmasa da). Arka planda, ama büyük depoda disk yükü yaratıyor. `report.parsed == 0` ve silinen yoksa kayıt atlanabilir.
- **Günlük kuyruğu:** ana iş parçacığı satırları ayrı iş parçacığında yazılıyor. Uygulama satır kuyruğa girdikten hemen sonra kapanırsa son birkaç satır kaybolabilir. İşçi satırları senkron kaldığı için etkilenmiyor.
- **Davranış değişikliği (D24):** Explorer'dan kopyalanan dosya, son taramadan 30 sn geçmeden Arama açılırsa ancak Yenile ile (veya sonraki açılışta) görünür.
