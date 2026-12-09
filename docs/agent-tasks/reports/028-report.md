# 028 — Windows eşzamanlılık düzeltmeleri: rapor

Worktree: `kaje-wt-028`, dal `task/028-windows-races`. git ile durum değiştirilmedi.
Ortam: `CARGO_TARGET_DIR=/tmp/kaje-target-028`, rustc 1.100.1, macOS (aarch64). Windows'ta çalıştırılamadı.

## Kök neden

Eski `restore`, `payload`'ı doğrudan hedefe taşıyordu, `purge` ise önce `payload` → `purging` ile sahiplik alıyordu. Kalıcı silme yarıda kalınca kurtarma, kalanı yine `payload` adına geri koyuyordu ve bunu ayırt eden bir işaret yoktu. Bu yüzden aşağıdaki sıra mümkündü:

1. `purge`: `payload` → `purging` (sahiplik alındı).
2. `remove_dir_all(purging)` alt öğeleri sildi, sonra bir hatayla durdu.
3. Kurtarma: `purging` → `payload` (artık boş ya da eksik).
4. `restore`: `payload`'ı özgün yere taşıdı ve **Ok** döndü. Sonuç: içeriği eksik bir "başarılı geri yükleme".

Neden yalnız Windows'ta olur:

- std'nin Windows `remove_dir_all`'ı dosyaları tutamaçla siler. Önce `FILE_DISPOSITION_FLAG_POSIX_SEMANTICS` dener. Dosya sistemi bunu desteklemezse (`INVALID_PARAMETER` / `NOT_SUPPORTED` / `INVALID_FUNCTION`, örneğin bazı SMB paylaşımları) Win32 silmesine düşer. Bu durumda dosya, son tutamaç kapanana kadar "silme beklemede" kalır.
- Üst klasörün silinmesi `ERROR_DIR_NOT_EMPTY` aldıkça yeniden denenir, deneme sayısı sınırlıdır. Kaynak: rust-lang/rust `library/std/src/sys/fs/windows/remove_dir_all.rs` (`retry(|| delete(&dir, name), WinError::DIR_NOT_EMPTY)`) ve `sys/fs/windows.rs` (`posix_delete` → `win32_delete` geri dönüşü).
- Microsoft Learn DeleteFileW: "The DeleteFile function marks a file for deletion on close… Subsequent calls to CreateFile to open the file fail with ERROR_ACCESS_DENIED."
- Rust belgesi (`std::fs::remove_dir_all`): "may return `io::ErrorKind::DirectoryNotEmpty` … which typically indicates some contents were removed but not all."
- Virüs tarayıcısı ya da dizinleyici yeni yazılmış `iç.txt`'yi tutarken klasör silmesi bu yüzden kısmen başarılı olup hata dönebilir. macOS'ta `unlink` hemen etkili olduğu için bu görülmez.

**Belirsizlik:** CI hatası `Os { code: 3 }` (ERROR_PATH_NOT_FOUND) idi. Bu, eksik dosyadan (beklenen code 2) çok geri yüklenen klasörün kendisinin bulunmadığına işaret ediyor. Eski kodda `restore`'un Ok dönüp içeriği eksik verdiği tek sıra yukarıdaki sıradır; bunu kod okuyarak doğruladım. Code 3'ün tam ayrıntısını (örneğin silme beklemedeki bir klasörün içinde yol çözümü) Windows'ta yeniden üretemedim. Düzeltme sıradan bağımsızdır: geri yükleme artık sahiplik almadan içeriğe dokunmaz, yarıda kalan silme de kayda işlenir.

## Yapılanlar

### `crates/kaje-core/src/repo/trash.rs`
- **`restore`**
  - Önce `payload` → `restoring` taşımasıyla (`claim`) sahiplik alır, sonra hedefe taşır.
  - Hedefe taşıma (ya da ara adımlar) başarısız olursa `restoring` → `payload` geri alınır. Geri alma da başarısız olursa hata, verinin kaldığı `restoring` yolunu gösterir.
- **Sahiplik alamayan işlem** yeni `RepoError::Busy` hatasını döner: "Bu öğe üzerinde başka bir işlem sürüyor."
  - Kayıt klasörü yoksa da aynı hata döner: işlem başkası tarafından bitirilmiştir.
  - Belirleyici koşul kaynağın artık olmamasıdır, hata türü değil. macOS'ta yarışı kaybeden `renamex_np` bazen `EINVAL` dönüyor (testte görüldü). Windows'ta ise önce erişim hatası gelebilir.
- **`purge`**
  - Silme, `fs_retry::retry` ile geçici hatalarda (PermissionDenied, DirectoryNotEmpty, sharing/lock violation, delete pending) kısa beklemeyle yeniden denenir. Yeniden denemede `NotFound` başarı sayılır, çünkü bekleyen silme tamamlanmıştır.
  - Ancak bundan sonra kurtarmaya geçilir. Klasörse kurtarmadan **önce** `meta.json`'a `partial: true` atomik olarak yazılır, sonra `purging` → `payload` yapılır. Böylece kurtarılan öğeyi alan bir geri yükleme bu bilgiyi kesin görür.
- **Kayıt şeması ve API**
  - `Metadata.partial` (`serde(default)`, yalnız true iken yazılır): eski kayıtlarla uyumlu.
  - Yeni `TrashItem::is_partial()`.
- **Dönüş tipi değişti (sözleşme değişikliği):** `restore` artık `Result<Restored, RepoError>` döner (`Restored { path, partial }`). Brief "geri yükleme bunu döndürsün" diyor. Bunu `PathBuf` dönüşünü bozmadan yapmanın yolu yok; çağıranlar güncellendi.
- **`purge_older_than`** `Busy` öğeleri atlar. Başka bir kullanıcı o anda geri yüklüyorsa toplu temizlik düşmez.
- **`move_to_trash`** taşıması ve **`remove_record`** geçici hatalarda yeniden dener. `meta.json` zaten yoksa bu kabul edilir.

### Diğer dosyalar
- **`crates/kaje-core/src/fs_retry.rs` (yeni, `pub`):** ortak yardımcılar `is_transient`, `backoff`, `retry` ve `persist`. `persist`, `NamedTempFile::persist` için yeniden deneme yapar; `PersistError.file` geri alınarak tekrar denenir (tempfile 3.27 belgesi).
  - Windows ham kodları: 32 `ERROR_SHARING_VIOLATION`, 33 `ERROR_LOCK_VIOLATION`, 303 `ERROR_DELETE_PENDING`. std bunları `Uncategorized` yapar (`sys/io/error/windows.rs` `decode_error_kind`), bu yüzden ham kodla bakılıyor.
  - Toplam bekleme yaklaşık 1 sn.
- **`lock.rs`:** `is_transient` ve `backoff` artık ortak yardımcıyı kullanıyor. Kapsam PermissionDenied'dan sharing/lock violation, delete pending ve DirectoryNotEmpty'ye genişledi; deneme sınırı aynı (20).
- **`crates/kaje-core/src/repo/mod.rs`:** `RepoError::Busy` varyantı eklendi, `Restored` dışa açıldı.
- **`crates/kaje-app/src/repo/mod.rs`:** geri yükleme kısmi ise işlem tamamlandıktan ve liste yenilendikten sonra kullanıcıya şu mesaj gösterilir: "Öğe geri yüklendi. Bazı dosyalar kalıcı silme sırasında silinmişti."
  - Mesaj mevcut hata kanalıyla gösteriliyor, çünkü `ui/**` yasak ve ayrı bir bilgi kanalı yok. Log'a da düşer.
- **`crates/kaje-app/src/repo/tests.rs`:** yalnız `restore(..).path` derleme uyarlaması ve yeni test.

## Windows anlamıyla gözden geçirme

| Yer | Windows davranışı (kaynak) | Karar |
|---|---|---|
| `docx_write::write_docx_atomic` (`fs::rename` hedefin üzerine) | std `rename` → `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`; `ACCESS_DENIED` olursa `FileRenameInfoEx` (POSIX semantics) ile dener (std kaynağı `sys/fs/windows.rs`; std belgesi: "MoveFileExW with a fallback to SetFileInformationByHandle"). Hedef `FILE_SHARE_DELETE` olmadan açıksa (Word, tarayıcı) değiştirme reddedilir. | **Sertleştirildi:** `fs_retry::retry`. Word dosyayı sürekli açık tutuyorsa yaklaşık 1 sn sonra yine hata verir (doğru davranış). |
| `kaje-platform::settings::write_atomic` | tempfile `persist` = "atomically replace" (docs.rs tempfile 3.27.0); Windows'ta aynı paylaşım ihlali riski. | **Sertleştirildi:** `fs_retry::persist`. |
| `search::scan` önbellek kaydı (`persist`) | Aynı. | **Sertleştirildi:** `fs_retry::persist`. |
| `lock.rs` | Önceki düzeltme (`0d18267`). Kilit dosyası silme beklemedeyken `CreateFile` `ERROR_ACCESS_DENIED` döner (DeleteFileW belgesi). | Ortak yardımcıya taşındı, kapsam genişledi. |
| `repo::filesystem::rename_new` (`MoveFileExW` bayrak 0) | Hedef varsa hata verir (MoveFileExW belgesi: yalnız `REPLACE_EXISTING` değiştirir; dizin hedefi her zaman hata). | Doğru, değişmedi. |
| `move_unique` | Bazı paylaşımlar var olan hedef için `PermissionDenied` döner; mevcut kod bunu çakışma sayıyor. | Değişmedi. |
| `repo::rename`, `copy_into` (`staging.close()`) | Klasör içinde açık dosya varken klasör adı değiştirme kalıcı olarak reddedilebilir; geçici değil. | **Dokunulmadı:** yeniden deneme yalnız gecikme ekler; hata kullanıcıya zaten Türkçe dönüyor. |
| `kaje-platform/src/word.rs` (`persist_noclobber`) | Hedef yeni ad; paylaşım riski düşük. | Kapsam dışı, dokunulmadı. |
| `kaje-app/src/search/engine.rs::remove_stale` (`remove_file`) | Okunmakta olan önbellek dosyası silinemeyebilir. | Kapsam dışı (`kaje-app/src/search`). İlk hatada `?` ile bütün temizliği bırakıyor. **Öneri:** ayrı görevde `fs_retry::retry` + hatayı loglayıp devam etme. |
| std `File::open` varsayılan paylaşımı | `FILE_SHARE_READ \| FILE_SHARE_WRITE \| FILE_SHARE_DELETE` (std kaynağı). Kendi okuyucularımız rename/silmeyi engellemez; risk yalnız dış süreçlerden. | Bilgi. |

## Testler (önce kırmızı → sonra yeşil)

`crates/kaje-core/tests/repo_core.rs`:
- `simultaneous_restore_and_purge_have_one_winner`: 50 tur, `Barrier` ile eşzamanlı başlatma, iç içe klasör ve Türkçe adlar.
  - Tam bir kazanan olmalı; kaybeden `Busy` almalı.
  - Geri yükleme kazanırsa `partial == false` ve bütün içerik tam olmalı.
  - Her tur sonunda çöp kutusu klasörü boş olmalı.
- `concurrent_restores_and_purges_of_one_item_have_one_winner`: 50 tur × 4 iş parçacığı (2 restore + 2 purge); tam bir kazanan, diğerleri `Busy`. İlk çalıştırmada macOS `EINVAL` kaybedenini yakaladı ve `claim` buna göre düzeltildi.
- `interrupted_purge_is_recovered_and_reported_as_partial` (unix):
  - Senaryo: silinemeyen alt klasör (0o555) ile kalıcı silme yarıda kalır.
  - Beklenen sonuç: `purge` Err döner, öğe listede `is_partial()` olarak kalır, `restore` `partial == true` döner, kalan dosya korunur.
  - Kök kullanıcıyla çalışırken senaryo kurulamaz; test bu durumda erken çıkar.
- `operations_on_a_finished_item_report_busy`.

Diğer testler:
- `fs_retry` birim testleri: yalnız geçici hatalar yeniden denenir, sınırda bırakılır, `persist` hedefin üzerine yazar.
- `kaje-app` `restoring_a_partially_purged_item_warns_but_keeps_the_files`: Türkçe uyarı metni, dosya korunur, çöp kutusu boşalır.

## Kabul kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| Geri yükleme/kalıcı silme yarışında tam bir kazanan; eksik içerikle "başarılı" geri yükleme yok | PASS (macOS) / NOT VERIFIED (Windows) | Yukarıdaki yarış testleri geçti. Kısmi içerik artık `Restored.partial` ve UI uyarısıyla dönüyor. Windows doğrulaması müdürün push'u sonrası CI'da yapılacak. |
| `cargo fmt --all --check` | PASS | çıktı boş (`FMT_OK`) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `No issues found` (mac); ayrıca `--target x86_64-pc-windows-msvc` ile de `No issues found` |
| `cargo test --workspace` 5 kez art arda | PASS | 5 çalıştırmanın hepsinde her ikili `0 failed`; `repo_core` her seferinde `14 passed`, yaklaşık 1,16 sn |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile` |

## Açık riskler / atlananlar

- **Windows'ta çalıştırılamadı.** Windows'a özgü yollar (hata kodları 32/33/303, `MoveFileExW` kaybeden davranışı) yalnız derleme ve clippy ile denetlendi.
- **Çökme durumunda öğe gizlenebilir.** `restoring`/`purging` adındayken uygulama çökerse öğe listede görünmez (`purging` için önceden de böyleydi). Veri diskte durur ama UI'dan erişilemez. Öneri: sahipsiz `restoring`/`purging` adlarını yaşa göre `payload`'a döndüren bir onarım adımı (ayrı görev).
- **`partial` muhafazakârdır.** Klasör silme hatasında hiçbir şey silinmemiş olsa bile işaretlenir; yanlış uyarı mümkün, veri kaybı yok. Dosya silme hatasında işaretlenmez, çünkü tek dosya ya silinir ya silinmez.
- **`partial` yazılamazsa** kurtarma yine yapılır (veri bayraktan önemli); hata ayrıntısı bunu söyler.
- **Unix'te gecikme.** `PermissionDenied` unix'te de yeniden deneniyor (lock.rs ile tutarlı). Gerçek izin hatası yaklaşık 1 sn gecikmeyle bildirilir.
- **Uyarının görünümü.** Kısmi geri yükleme uyarısı hata kanalıyla, yani hata görünümünde çıkıyor. Ayrı bir bilgi/uyarı görünümü `ui/**` işi.
- **Ekran görüntüsü yok.** UI dosyası değişmedi, yalnız mevcut mesaj kanalı kullanıldı.
- **Bağımlılık değişikliği yok.** Yeni crate ya da feature eklenmedi.

## Port-notes farkları

- **Kapsam.** Çöp kutusu eşzamanlılığı ve `partial` işareti eski web uygulamasında yok; port-notes'ta karşılığı yok.
- **Yeni davranış.** "Kalıcı silme yarıda kalırsa öğe çöp kutusunda kalır ve geri yüklemede 'bazı dosyalar silinmişti' uyarısı verilir; eşzamanlı işlemde kaybedene 'Bu öğe üzerinde başka bir işlem sürüyor.' denir."
- **Öneri.** Müdür bu davranışı port-notes'a eklesin.
