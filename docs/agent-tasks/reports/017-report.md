# 017 — Depo çekirdeği ve platform işlemleri

## Kabul ölçütleri

| Ölçüt | Sonuç | Komut ve belirleyici çıktı |
|---|---|---|
| Depo testleri ve türlenmiş hatalar | PASS | `cargo test --offline --workspace` → `repo_core` için `9 passed; 0 failed`. Liste sırası ve gizleme, özyinelemeli kopyalama, çakışma, Türkçe/NFD, boş ve uzun girdi, çöp kutusu, sahte zaman aşımı, kök dışı yollar, bozuk/büyük metadata ve eşzamanlı işlemler sınandı. Beklenen hatalar `RepoError` olarak dönüyor. |
| Yerel ve sahte ağ kökünde aynı çöp kutusu davranışı | PASS | Aynı komutta `trash_on_local_root ... ok` ve `trash_on_mock_network_root ... ok`. İki test aynı silme, listeleme, geri yükleme, ad çakışması, klasör, kalıcı silme ve saklama süresi senaryolarını çalıştırıyor. |
| Biçim | PASS | `cargo fmt --all --check` → çıkış kodu `0`, çıktı yok. |
| Clippy | PASS | `cargo clippy --offline --workspace --all-targets -- -D warnings` → `Finished … profile`, çıkış kodu `0`. |
| Workspace testleri | PASS | `cargo test --offline --workspace` → toplam 190 geçti, 0 başarısız. `macos_textutil_round_trip ... ok` ve `stops_a_timed_out_converter ... ok`. |
| Windows hedefi | PASS | `cargo check --offline --workspace --target x86_64-pc-windows-msvc` → `Finished … profile`, çıkış kodu `0`. `--all-targets` ile tekrar da geçti. |
| Gerçek Windows çalışma zamanı | NOT VERIFIED | Çalışma ortamı macOS. Word, Shell ve gerçek SMB çalışma zamanı testleri aşağıdaki listede. Word entegrasyon testi `#[ignore]`. |

`cargo build --offline` da `Finished … profile` ve çıkış kodu `0` ile geçti. İlk `cargo test --offline -p kaje-core --test repo_core`, API eklenmeden önce `E0432` ile başarısız oldu. 255 karakterlik ad çakışması testi önce `InvalidFilename` üretti, ad gövdesi kısaltıldıktan sonra geçti. Cargo önbelleği ve testlerin geçici dizini bu worktree altında tutuldu.

## Değişen dosyalar

- `crates/kaje-core/src/repo.rs` yer tutucusunun yerine `repo/{mod,filesystem,template,trash}.rs` geldi. Mevcut `pub mod repo;` bildirimi modülü dışa açıyor.
- `crates/kaje-core/tests/repo_core.rs` depo kabul ve regresyon testlerini içeriyor.
- `crates/kaje-platform/src/{lib,open,word}.rs` varsayılan uygulamayla açmayı, dönüşümü ve makine adını sunuyor. `word_convert.ps1` Windows otomasyon çalışanı olarak ikiliye gömülüyor.
- Kök ve ilgili crate manifestleri ile `Cargo.lock` bağımlılıkları kaydediyor. Brief kapsamı gereği proje hafızasının iş kaydı bu rapordadır.

## Public API · 019/020

| Alan | Tip ve işlevler |
|---|---|
| Depo modeli | `kaje_core::repo` içinde `RepoRoot { id: String, label: String, path: PathBuf, kind: RepoRootKind }` ve `RepoRootKind::{Local, Network}`. `Entry { name: String, path: PathBuf, is_dir: bool, size: u64, modified: SystemTime, kind: FileKind }`, `FileKind::{Docx, Doc, Txt, Pdf, Image, Other}` ve `FileKind::from_path(&Path)`. Disk işlemlerinde `Entry.path` kullanılır. |
| Dosya işlemleri | `list_dir(path) → Result<Vec<Entry>, RepoError>`, `create_folder(parent, name: &str) → Result<PathBuf, RepoError>`, `copy_into(sources: &[PathBuf], dest_dir) → Result<Vec<PathBuf>, RepoError>`, `rename(path, new_name: &str) → Result<PathBuf, RepoError>`, `probe_root(&RepoRoot, Duration) → Result<(), RepoError>`. `probe_root_with` çağıranın verdiği `FnOnce(&Path) → io::Result<()>` yoklamasını çalıştırır. |
| Şablon | `FolderTemplate::new(pattern: &str, MonthFormat) → Result<FolderTemplate, RepoError>`, `pattern()` ve `month_format()`. `MonthFormat::{Number, TurkishName}` ve `FolderKind::{Kj, News, Design}`. `render(&FolderTemplate, NaiveDate, bulletin: &str, FolderKind) → PathBuf` göreli yolu verir. `ensure_dir_for(&RepoRoot, &FolderTemplate, NaiveDate, bulletin, kind) → Result<PathBuf, RepoError>` oluşturulmuş yolu döndürür. |
| Çöp kutusu | `move_to_trash(&RepoRoot, &Path, &TrashUser) → Result<TrashItem, RepoError>`, `list_trash(&RepoRoot) → Result<Vec<TrashItem>, RepoError>`, `restore(&TrashItem) → Result<PathBuf, RepoError>`, `purge(&TrashItem) → Result<(), RepoError>`, `purge_older_than(&RepoRoot, days: u32) → Result<usize, RepoError>`. Saklama işleminin ilk argümanı temizlenecek kökü seçer. |
| Çöp kutusu kimliği | `TrashUser { name: &str, machine: &str }` platform kimliklerini çağırandan alır. `TrashItem` üzerinde `id()`, `original_path()`, `deleted_by()`, `machine()`, `deleted_at()` ve `is_dir()` bulunur. `meta.json` göreli yolu, kullanıcıyı, makineyi ve UTC zamanını saklar. |
| Platform | `kaje_platform` içinde `open_with_default(&Path) → Result<(), PlatformError>`, `convert_doc_to_docx(&Path, &Path) → Result<(), PlatformError>`, `machine_name() → Option<String>` ve mevcut `current_user_display_name() → Option<String>`. |

Disk işlemlerini arka plan iş parçacığından çağırın. `RepoError` ve `PlatformError` Türkçe gösterim metniyle birlikte hata kaynağı veya ayrıntısı sunar. `RepoError::Cleanup` asıl işlemin tamamlandığını ve temizlikte hata olduğunu belirtir. Çoklu kopyada hata öncesi tamamlanmış kopyalar hedefte kalır. Çöp kutusuna gönderme ve kalıcı silme onayı arayüz sorumluluğundadır.

## Bağımlılıklar ve platform seçimi

| Bağımlılık | Sürüm | Kullanım |
|---|---|---|
| [rustix](https://crates.io/crates/rustix) | `=1.1.6` | Mevcut kilitli sürüm, macOS/Linux için yeni doğrudan bağımlılık. `renameat_with(NOREPLACE)` dosya ve klasörü hedefin üzerine yazmadan taşır. [API](https://docs.rs/rustix/latest/rustix/fs/fn.renameat_with.html) |
| [windows-sys](https://crates.io/crates/windows-sys) | `=0.61.2` | Mevcut kilitli sürüm, Windows için yeni doğrudan bağımlılık. `MoveFileExW`, `ShellExecuteW`, Shell COM başlatması ve `GetComputerNameW`. [Shell API](https://docs.rs/windows-sys/latest/windows_sys/Win32/UI/Shell/fn.ShellExecuteW.html) |
| [tempfile](https://crates.io/crates/tempfile) | `=3.27.0` | Benzersiz çöp kutusu kayıt dizini ve kopyalama hazırlık alanı için core'a eklendi. Workspace ve platform zaten kullanıyordu. [API](https://docs.rs/tempfile/latest/tempfile/struct.TempDir.html) |
| [serde_json](https://crates.io/crates/serde_json) | `=1.0.157` | `meta.json` için core test bağımlılığından çalışma zamanı bağımlılığına taşındı. [API](https://docs.rs/serde_json/latest/serde_json/) |

Dört sürümün varlığı ve `yanked=false` kaydı crates.io'nun resmî sparse dizininden doğrulandı. Dört paketin dizindeki son yayınları 2026 tarihlidir. Kilit dosyasına yeni paket sürümü eklenmedi.

- Windows'ta `ShellExecuteW` dosya ilişkilendirmesini kullanır ve Shell hata kodunu döndürür. Kullanılan Win32 bağımlılığı bu API'yi de sağladığından `open` crate'i eklenmedi. macOS'ta `/usr/bin/open` kullanılır. İç depo işlemleri uzun UNC biçimini korur. Shell ve Word çağrıları DOS/UNC gösterimine çevirir. [ShellExecuteW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew) · [Rust canonicalize](https://doc.rust-lang.org/std/fs/fn.canonicalize.html)
- Doğrudan Rust COM seçeneği `IDispatch` ve `VARIANT` yönetimini uygulamaya getirir. Seçilen Windows PowerShell 5.1 çalışanı geç bağlamalı Word API'sini ve 60 saniyelik süreç sınırını birlikte sağlar. Kaynak yol ortam değişkeniyle aktarılır. Word görünmez çalışır, kaynak salt okunur açılır, makrolar kapalıdır ve `SaveAs2` biçimi 16'dır. `finally` belgeyi ve Word'ü kapatır. Sahipliği doğrulanan Word süreci Windows Job Object'e alınır. macOS yedeği `textutil -convert docx` kullanır. Mevcut hedef korunur. [Word Open](https://learn.microsoft.com/en-us/office/vba/api/word.documents.open) · [SaveAs2](https://learn.microsoft.com/en-us/office/vba/api/word.saveas2) · [WdSaveFormat](https://learn.microsoft.com/en-us/office/vba/api/word.wdsaveformat) · [Word AutomationSecurity](https://learn.microsoft.com/en-us/office/vba/api/word.application.automationsecurity) · [Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)
- `.kaje-cop` yerel ve UNC depolara aynı geri alma işlevini verir. Windows'un yerel Geri Dönüşüm Kutusu, doğrudan UNC yolları için güvenilir bir geri alma mekanizması sağlamaz. [Microsoft Support](https://support.microsoft.com/en-us/windows/experience/backup-recovery/windows-file-recovery) · [UNC davranışı](https://learn.microsoft.com/en-us/answers/questions/2415191/windows-7-recycle-bin-mapped-drives)

## Windows elle test listesi

1. Yerel disk ve gerçek SMB paylaşımında normal UNC ile `\\?\UNC\` gösterimini deneyin. Klasör önceliğini, Türkçe sıralamayı, gizli/sistem özniteliklerini, `~$`, `*.kaje-lock` ve `.kaje-cop` gizlemesini doğrulayın. Uzun yolu ve Türkçe klasör adlarını sınayın.
2. SMB üzerinde iki istemciden aynı adla eşzamanlı kopyalayın. Dosya ve klasör için ` (2)` ve ` (3)` eklerini, özgün dosyanın içeriğini ve yeniden adlandırma çakışmasını kontrol edin. Bağlantı kesildiğinde yoklamanın süresinde dönmesini ve ağ hata metnini doğrulayın.
3. İki Windows hesabıyla silmeyi, kullanıcı ve makine bilgisini okumayı, çakışan ada geri yüklemeyi, eksik üst klasörü oluşturmayı, kalıcı silmeyi ve yaş eşiğini sınayın. Aynı kaydı eşzamanlı geri yükleme ve kalıcı silme ile deneyin.
4. Word varsayılan uygulamayken Türkçe karakter ve boşluk içeren yerel ve UNC `.doc` ve `.docx` dosyalarını açın. Dosya ilişkilendirmesi eksik olduğunda Shell hatasını kontrol edin.
5. Aşağıdaki testi yerel ve UNC kaynakla çalıştırın. Çıktıyı Word ile açıp metni ve biçimi kontrol edin. Dönüşüm sürerken başka bir Word penceresini açık tutup etkilenmediğini doğrulayın.
6. Eksik Word kurulumu, bozuk/parolalı kaynak, hedef çakışması ve yazma izni hatasını deneyin. Word çağrısı zaman aşımına uğradığında hedefin yayınlanmadığını ve otomasyon `WINWORD.exe` sürecinin sonlandığını kontrol edin. Otomasyon sürecinin Job Object'e alınmasından önce takılan başlangıç durumunu ayrıca gözlemleyin.

```powershell
$env:KAJE_TEST_DOC = 'C:\Test\Dönüşüm örneği.doc'
cargo test -p kaje-platform word::tests::windows_word_round_trip -- --ignored --exact
```

## Açık riskler

- Sahte ağ kökü yerel dosya sisteminde çalışır. SMB sunucusunun izinleri, yeniden adlandırma davranışı, bağlantı kesildikten sonra sunucunun verdiği sonuç ve Office'in uzun UNC desteği Windows üzerinde doğrulanacak. Yoklama zaman aşımı çağıranı serbest bırakır, işletim sistemi çağrısı işçide sürebilir.
- Word COM etkinleştirme veya pencere/süreç tanımlama aşamasında kilitlenirse Word henüz Job Object'e alınmamıştır. Bu aralık otomasyon sürecinin kapatma garantisinin sınırıdır. Gerçek Word ve yönetilen Office/PowerShell kuralları Windows üzerinde doğrulanacak.
- `meta.json` yazıldıktan sonra ağ veya süreç kesilirse boş bir çöp kaydı kalabilir. Kalıcı silme sırasında kesinti olursa `purging` kaydı kalabilir. Birimler arası çöp taşıması hata verir.
- Yol bileşenleri ve bağlantılar kontrol edilir. Paylaşımda dizin yapısını aynı anda değiştirebilen bir istemciye karşı işlemler dosya tanıtıcısıyla sabitlenmez. Paylaşım ACL'leri erişim sınırıdır.

## Port-notes farkları

- Legacy belge biçimi notları `.doc` dönüşümünü kapsamıyordu. Dönüştürücü depo/arama kullanımı için eklendi. [Word biçimleri](https://learn.microsoft.com/en-us/office/vba/api/word.wdsaveformat)
- `port-notes.md` depo sıralamasını, sistem öğesi filtrelerini, UNC zaman aşımını, çakışma adlandırmasını, şablon temizliğini veya kök başına çöp kutusu biçimini tarif etmiyor. Bunlar productContext §3, plan Faz 5 ve 017 ile tanımlanan yeni depo davranışlarıdır.
- Şablonda NFC ve dinamik klasör adı için 255 karakter sınırı, çakışma ekine yer açmak için ad gövdesinin kısaltılması, çoklu kopyada tamamlanan kopyaların korunması ve UTC üzerinden yaşa göre kalıcı silme bu uygulamanın kararlarıdır. Mevcut sıralama/XML taşıma kurallarıyla çelişki bulunmadı.
