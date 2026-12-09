# 020 — Depo ekranını çekirdeğe bağlama

**Durum — Otomatik kabul ölçütleri PASS.** macOS’ta gerçek Slint penceresi yazılım arka ucuyla doğrulandı. Windows hedefi ve Windows test kodu çapraz denetimden geçti. Gerçek Windows, Word ve UNC çalıştırma adımları aşağıdaki elle test listesinde.

## Kabul ölçütleri

| Ölçüt | Sonuç | Komut ve kanıt |
|---|---|---|
| Depo uçtan uca işlemleri ve hata sonrası toparlanma | **PASS** | `cargo test --offline --workspace` → `lists_adds_renames_trashes_restores_and_purges ... ok`, `unavailable_root_and_missing_pdfium_allow_recovery ... ok`, `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. Slint testi dosya bırakmayı, 207 öğeli listeyi, satır içi ad hatasını, düzeltmeyi, kaydetmeyi, silmeyi ve geri yüklemeyi gerçek geri çağrılarla çalıştırdı. |
| Düzenle-kaydet yalnız hedef paragrafı değiştirir ve çöp kutusunda yedek oluşturur | **PASS** | `cargo test --offline --workspace` → `updates_only_the_edited_docx_paragraph_and_keeps_original_backup ... ok`, `atomic_save_error_keeps_draft_and_publishes_backup ... ok`, `docx_insert_delete_and_edit_keep_paragraph_order ... ok`, `supports_empty_docx_and_preserves_txt_bom_and_mixed_endings ... ok`. Hedef değişiklik dışında belge XML’i ve ek ZIP girdisi aynı kaldı. Geri yüklenen yedek, özgün baytlarla eşleşti. |
| Kilitli veya Word’de açık dosya düzenlemeyi ve sıralamayı engellemez | **PASS** | `cargo test --offline --workspace` → `app_and_word_locks_are_advisory_and_save_failure_keeps_draft ... ok`, `kilit_siralamayi_asla_engellemez ... ok`. Word sahip dosyası ve başka uygulama kullanıcısına ait kilit benzetildi. Slint testi sayfa değişiminde kilidin bırakılmasını, dönüşte alınmasını ve taslağın korunmasını doğruladı. Gerçek Word paylaşım kipi Windows elle testine dahil. |
| PDFium yokken uyarı ve varsayılan uygulamayla açma seçeneği | **PASS** | `cargo test --offline --workspace` → `unavailable_root_and_missing_pdfium_allow_recovery ... ok`, `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. Ekranda uyarı ve açma düğmesi birlikte görüldü. `KAJE_PDFIUM_PATH=… cargo test --offline -p kaje-app renders_pdf_and_changes_pages_with_real_library -- --ignored` → `1 passed; 0 failed`. PDFium 8179 ile çok sayfalı PDF’nin ilk, ikinci ve son sayfaları açıldı ve sınırda gezinme doğrulandı. |
| Biçim, Clippy, çalışma alanı testleri ve Windows hedefi | **PASS** | `cargo fmt --all --check` → çıkış 0. `cargo clippy --offline --workspace --all-targets -- -D warnings` → `Finished dev profile`, çıkış 0. `cargo test --offline --workspace` → toplam **228 geçti, 0 başarısız, 1 atlandı**. Atlanan gerçek PDFium testi yukarıdaki ayrı koşuda geçti. `cargo build --offline` ve `cargo check --offline --workspace --target x86_64-pc-windows-msvc` → `Finished dev profile`. `cargo check --offline --workspace --tests --target x86_64-pc-windows-msvc` → test kodu dahil çıkış 0. |

Önce yeni çekirdek ve depo senaryolarının testleri yazıldı. Çekirdek kırmızı koşusu `copy_to_trash` ve `reason()` eksikliğiyle, uygulama kırmızı koşusu depo modülleri eksikliğiyle durdu. Son koşuda `trash_copy_keeps_original_and_records_reason`, `trash_move_reads_metadata_without_reason`, `eski_ayar_depo_varsayilani_ve_yeni_depo_ayarlari` ve aynı adlı haberler için iki arayüz regresyon testi geçti. Cargo komutlarından önce `source "$HOME/.cargo/env"` kullanıldı.

## Değişiklikler

- `crates/kaje-core/src/repo/trash.rs` ve `crates/kaje-core/tests/repo_core.rs` isteğe bağlı yedek nedenini, eski metadata uyumluluğunu ve tamamlanan kopyanın çöp kutusunda yayımlanmasını kapsıyor. Taşıma kayıtları neden alanı olmadan aynı metadata biçimini yazıyor.
- `crates/kaje-app/src/repo/{mod,actions,view,preview,edit,tests}.rs` kök yoklamasını, tembel klasör ağacını, dosya ve çöp kutusu işlemlerini, düzenleme kilidini, görsel/PDF önizlemeyi ve DOCX/TXT kaydını depo işçisinde çalıştırıyor. Yerel dosya seçiciler için `rfd`’nin asenkron API’si kullanıldı.
- `crates/kaje-app/src/{main,actions,state,ranking_view,tests}.rs` depo bağlantısını, yerel sürükle-bırak hedefini ve Slint senaryosunu içeriyor. Karışma kararları `MixKey`, haber kartı sayıları çekirdek yerleşimindeki `doc_index` üzerinden `NewsId` kullanıyor.
- `crates/kaje-platform/src/{settings,tests}.rs` `[[repo_roots]]` ve `folder_template` ayarlarını okuyor. Windows varsayılanı sistemdeki Belgeler klasörüne göre çözülür. Bu klasör OneDrive’a veya başka bir konuma yönlendirilmiş olabilir. [Windows Known Folders](https://learn.microsoft.com/en-us/windows/win32/shell/known-folders).
- `crates/kaje-app/ui/app.slint` ve `ui/pages/repo_page.slint` sayfa ve çöp kutusu değişimlerini Rust’a iletiyor. Kırıntılar gerçek klasör yollarını taşıyor. Yeniden adlandırma hatası girdi altında, önizleme hatası mevcut önizleme panelinde gösteriliyor. `slint-viewer --check crates/kaje-app/ui/app.slint` çıkış kodu 0.
- Çekirdeğin KJ öneki ve başlık sınaması dışa açık olmadığından editör aynı kuralları uygulama içinde kullanıyor. Okuyucunun sıfır paragraf döndürdüğü DOCX’te ilk ekleme için belge XML’ine geçici hedef paragraf ekleniyor. Satır metnini, sonraki satır eklemelerini ve atomik kaydı çekirdeğin DOCX yazıcısı yapıyor.

### Ekran görüntüleri

Slint testinde gerçek işçi sonuçlarıyla üretilen 1440×900 pencereler açılıp incelendi. KJ satırı ve değişiklik sayacı okunuyor. Geçersiz ad hatası satırın altında, yeniden deneme düğmesi ağ hatasıyla aynı şeritte, varsayılan uygulama düğmesi PDF uyarısının altında görünüyor. Görüntüler çalışma ağacının `target/` dizininde.

- [Düzenleyici ve değişiklik sayacı](../../../target/020-editor.png)
- [Geçersiz ad](../../../target/020-gecersiz-ad.png)
- [Erişilemeyen kök](../../../target/020-erisim-yok.png)
- [PDFium bulunamadığında önizleme](../../../target/020-pdf-yok.png)

## Bağımlılıklar

| Bağımlılık | Sürüm | Lisans | Kullanım |
|---|---|---|---|
| `image` | 0.25.10 | MIT veya Apache-2.0 | Depo için doğrudan bağımlılık. PNG, JPEG, BMP, TIFF, GIF ve WebP çözücüleri, 1400 piksele kadar ölçekleme. [Crate kaydı](https://docs.rs/crate/image/0.25.10). |
| `pdfium-render` | 0.9.7 | MIT veya Apache-2.0 | PDFium 8179 API’siyle paylaşımlı kitaplığı çalışma zamanında bağlama ve sayfa işleme. [Crate kaydı](https://docs.rs/crate/pdfium-render/0.9.7). |
| `roxmltree`, `zip`, `unicode-normalization` | 0.21.2, 9.9.0, 0.1.26 | Sırasıyla MIT veya Apache-2.0, MIT, (MIT veya Apache-2.0) ve Unicode-3.0 | Mevcut çalışma alanı sürümleri. Uygulama boş DOCX’in ilk paragrafı ve KJ başlıklarında NFC için kullanıyor. |

PDFium’u Faz 8’de paketlemek için 8179 dağıtımındaki `pdfium-win-x64.tgz` arşivinin `bin/pdfium.dll` dosyası kullanılabilir. Paketin ana lisansı MIT, PDFium lisansı BSD-3-Clause ve Apache-2.0 metinlerini içeriyor. Dağıtımın `LICENSE` ve `licenses/` bildirimleri de teslimata dahil edilmeli. [Sürüme sabitlenmiş PDFium paketi](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179), [PDFium lisansı](https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE).

## Windows elle test listesi

1. Yerel kökle birlikte `\\sunucu\paylasim` biçiminde bir kök yapılandır. Ortak kök çevrimdışıyken yerel klasörü kullan. Paylaşımı geri getirip “Yeniden dene”yi çalıştır. 200’den fazla dosyada klasör ağacını, dosya ve klasör seçicilerini, Explorer’dan sürükle-bırakmayı, aynı adlı kopyanın `(2)` ekini ve çöp kutusu işlemlerini doğrula.
2. DOCX’i Word’de açık tut. Sahip bilgisi varken editörü ve sıralama akışını aç. Windows atomik değiştirmeyi reddederse Türkçe hatayı, açık taslağı ve çöp kutusundaki yedeği kontrol et. Word kapanınca yeniden kaydetmeyi dene. İki kullanıcıyla iki dakikalık kilit yenilemesini ve kaydetme, vazgeçme, sayfa değişimi ve çıkışta bırakmayı doğrula.
3. PDFium yokken uyarıyı gör ve “Varsayılan uygulamada aç” düğmesiyle PDF’yi aç. DLL’i önce exe yanında, sonra `KAJE_PDFIUM_PATH` ile dene. Çok sayfalı PDF’de ileri, geri ve sayfa sınırlarını doğrula. PNG, JPEG, BMP, TIFF, GIF ve WebP örneklerini aç.
4. Word kurulu Windows’ta `.doc` dosyasını `.docx` olarak dönüştür. Çıktının aynı klasörde göründüğünü ve mevcut hedef dosyanın korunduğunu doğrula. Word bulunmadığında veya dönüştürme başarısız olduğunda hata metnini kontrol et.

## Açık riskler

- Windows’ta gerçek SMB erişimi, Explorer bırakma olayları, Word’ün paylaşım kipi ve COM dönüşümü ile DLL yükleme çalışma zamanı doğrulaması bekliyor. Bu oturum macOS üzerinde çalıştı.
- SMB’de işletim sistemi çağrısı, kök yoklamasının iki saniyelik bekleme sınırından sonra sürebilir. Uzayan bir dosya işlemi sırasında depo işçisi meşgul kalır. Sıralama kendi işçisinde çalışır.
- Kilit ve kaynak sürümü denetimleri eşzamanlı düzenleme hakkında bilgi verir. Harici bir işlemle son kontrol ile atomik değiştirme arasında kalan yarış aralığı vardır. Kayıt tekrar denendiğinde başarılı olmuş önceki yedek de çöp kutusunda kalabilir.
- Uygulama bir kilidi ağ kesintisi yüzünden bırakamazsa çıkışta yeniden dener. Dosyaya hâlâ erişilemiyorsa çekirdeğin bayat kilit süresi uygulanır.

## Port-notes farkları

- Yerel Belgeler varsayılanı, birden çok kök, süreli kök yoklaması ve “Yeniden dene” akışı.
- Kalıcı silme, çakışmada `(2)` ile geri yükleme ve “Düzenleme öncesi yedek” gerekçesinin özgün göreli yolla saklanması.
- DOCX’te salt paragraf değişikliği, boş DOCX’in ilk paragrafına izin verme, TXT’de BOM ve karma satır sonlarını koruma, başarısız kayıtta taslağın tutulması.
- PDFium’un çalışma zamanında yüklenmesi, sayfa gezinmesi ve kitaplık bulunamazsa varsayılan uygulama seçeneği. Görsel önizlemenin boyut sınırları.
- Word sahip dosyası, uygulamanın bilgi amaçlı kilidi ve `.doc` dönüşümünün Windows Word arka ucu.
- D20’de aynı adlı haberlerin kararlarının `MixKey` ile, kart sayaçlarının `NewsId` ile ayrılması.
