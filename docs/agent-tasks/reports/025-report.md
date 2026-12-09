# 025 — Ayarlar, Bülten Planı ve Hakkında bağlaması

Ayarlar ve Bülten Planı açılışta aynı yapılandırma deposundan yükleniyor. Alanlar düzenlenirken doğrulanıyor. Ayarlar kaydedildiğinde Depo kökleri ve şablon önizlemesi yenileniyor, açık sıralamanın XML'i yeni tercihlerle tekrar yazılıyor ve Arama yeni köklerle tarama başlatıp zamanlayıcıyı yeniden kuruyor. Plan kaydı yüklü sıralamayı kendi yüklenme saatine göre yeniden değerlendiriyor ve beklenen bülten göstergesini hemen güncelliyor.

## Kabul ve doğrulama

Bütün Cargo komutlarında `CARGO_TARGET_DIR=/tmp/kaje-target-025` kullanıldı. Derleme denetimleri düşük disk kullanımı için `CARGO_PROFILE_DEV_DEBUG=0` ve `CARGO_INCREMENTAL=0` ile çalıştı. Windows bağımlılıkları, varsayılan Cargo önbelleğine yazma izni alınamadığı için `CARGO_HOME=/tmp/kaje-025-cargo-home` altında indirildi.

| Kabul ölçütü | Sonuç | Komut ve kanıt |
|---|---|---|
| Ayarlar yeniden başlatmadan Depo, Sıralama XML'i ve Arama'ya yansır. | PASS | `cargo test --workspace` → `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. Test kök, şablon önizlemesi, yeni XML yolu ve içeriği, yeni kökten gelen arama sonuçları ve 7 dakikalık zamanlayıcıyı doğruluyor. |
| Geçersiz ayar kaydedilmez. Hata ilgili alanda görünür. | PASS | `cargo test --workspace` → `settings_draft_validates_fields_and_discards_edits ... ok` ve Slint akışı `... ok`. Geçersiz şablon, göreli XML yolu ve 1441 dakika alanlarında hata, UNC kökünde Ağ işareti ve Vazgeç sonrası temiz taslak doğrulandı. |
| Geçersiz bülten planı kaydedilmez. Hata ilgili satır ve istisnada görünür. | PASS | `cargo test --workspace` → `schedule_draft_strict_time_row_errors_and_exception_round_trip ... ok` ve Slint akışı `... ok`. 12:25 çakışması ilgili Çarşamba satırlarına düşüyor. Geçersiz plan diske yazılmıyor. |
| Plan kaydolur, yeniden yüklenir ve açık oturum güncellenir. | PASS | `cargo test --workspace` → `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. Yeni Slint penceresi 13:05 ve tarih istisnasını diskten yükledi. Açık oturumun XML'i ve saat göstergesi de 13:05 oldu. |
| Tema seçimi ve sol alt düğme aynı ayarı kullanır. | PASS | `cargo test --workspace` → `slint_siralama_ve_depo_geri_cagri_akislari ... ok`. Ayarlardan Koyu kaydedildi. Sol alt düğmenin kullandığı `dark` değişikliği Açık tercihini diske ve Tema alanına yansıttı. |
| `cargo fmt --all --check` | PASS | Çıkış 0, çıktı yok. |
| `cargo build` | PASS | `Finished 'dev' profile [unoptimized] target(s) in 20.60s`. |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished 'dev' profile [unoptimized] target(s) in 11.33s`. |
| `cargo test --workspace`, varsayılan paralellikte art arda üç kez | PASS | Koşu 1, 2 ve 3'ün her birinde 280 geçti, 0 başarısız, 3 atlandı. Üçünde de platform sonucu `18 passed; 0 failed; 0 ignored`. [Koşu 1](/tmp/kaje-025-workspace-1.log) · [Koşu 2](/tmp/kaje-025-workspace-2.log) · [Koşu 3](/tmp/kaje-025-workspace-3.log) |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished 'dev' profile [unoptimized] target(s) in 40.28s`. |
| `cargo check --workspace --tests --target x86_64-pc-windows-msvc` | PASS | `Finished 'dev' profile [unoptimized] target(s) in 10.37s`. |
| `slint-viewer --style fluent --check crates/kaje-app/ui/app.slint` | PASS | Çıkış 0, hata ve uyarı yok. |

Taslak testlerinin ilk koşusu `unresolved import crate::settings` ve `unresolved import crate::schedule_view` ile başarısız oldu. Uygulama eklendikten sonra aynı senaryolar ve Slint üzerinden geçen kayıt akışı başarılı oldu.

## Paralel test kararsızlığı

Düzeltmeden önce platform test ikilisinin 106. paralel koşusunda hata yeniden oluştu. `config_round_trips_turkish_paths_themes_and_search_boundaries` içindeki `save_schedule`, `WouldBlock` döndürdü. Aynı koşuda bir başka yapılandırma testi bozuk planı taşıyamadı. İki test ayrı `tempdir()` dizinleri kullanıyor.

macOS'ta bir çocuk süreç başlatılırken dosya tanıtıcısı kapanışa kadar geçici olarak devralınabiliyor. Açık dosya tanıtımının bu aralıkta yaşamaya devam etmesi, birbirinden bağımsız geçici dizinlerde görülen kısa süreli kilit hatasını açıklıyor. `ConfigLock` artık tanıtıcıyı kapatmadan önce kilidi açıkça bırakıyor. Regresyon testi ikinci bir tanıtıcı açıkken kilidin yeniden alınabildiğini gösteriyor ve mevcut çekişme testi gerçek bir kilit tutulurken kaydın reddedildiğini doğruluyor. [Rust File::unlock](https://doc.rust-lang.org/std/fs/struct.File.html#method.unlock)

Düzeltmeden sonra son çalışma alanı koşusunun platform test ikilisi 150 kez daha varsayılan paralellikte çalıştırıldı. Çıktı `Platform parallel stress: 150/150 runs passed`.

## Değişen dosyalar

- `crates/kaje-app/src/settings/mod.rs`, `schedule_view/{mod,draft}.rs` ve ilgili iki Slint sayfası taslakları, alan ve satır hatalarını, tarih istisnalarını, dosya seçicileri, sürüm bilgisini ve Hakkında bağlantılarını bağlar.
- `crates/kaje-app/src/{main,actions,state}.rs` ile `ui/app.slint` açılış yapılandırmasını, sıralama işçisine canlı güncellemeleri, bülten saatini ve tema tercihini bağlar. Sol alt düğme kayıtlı tema tercihini tek başına kaydeder.
- `crates/kaje-app/src/repo/{mod,actions,tests}.rs` ile `search/{mod,engine}.rs` yeni kökleri işçilere iletir. Arama eski köklere ait gecikmiş sonuçları eler. Sıralama ve Arama aynı pano yazma yardımcısını kullanır.
- `crates/kaje-platform/src/{config,settings,lib}.rs` kilidin yaşam döngüsünü düzeltir, `month_names` tercihini geriye uyumlu biçimde saklar ve UNC doğrulamasını paylaşır.
- `crates/kaje-app/src/tests.rs` taslak ve uçtan uca Slint senaryolarını kapsar. Görev brief'i iş kaydı olarak bu raporu belirler.

Yeni bağımlılık eklenmedi. Slint 1.19.1 modelleri, tema, zamanlayıcı, pencere ebeveyni ve görüntü alma; rfd 0.18.0 yerel klasör ve dosya seçimi; Chrono tarih ve saat ayrıştırması; arboard pano yazımı için sürüm belgeleri kontrol edildi. [Slint modelleri](https://docs.rs/slint/1.19.1/slint/struct.VecModel.html) · [Palette](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/globals/palette/) · [Slint Timer](https://docs.rs/slint/1.19.1/slint/struct.Timer.html) · [WinitWindowAccessor](https://docs.rs/slint/1.19.1/slint/winit_030/trait.WinitWindowAccessor.html) · [Slint Window](https://docs.rs/slint/1.19.1/slint/struct.Window.html#method.take_snapshot) · [rfd FileDialog](https://docs.rs/rfd/latest/rfd/struct.FileDialog.html) · [Chrono NaiveDate](https://docs.rs/chrono/0.4.45/chrono/naive/struct.NaiveDate.html) · [Chrono NaiveTime](https://docs.rs/chrono/0.4.45/chrono/naive/struct.NaiveTime.html) · [arboard Clipboard](https://docs.rs/arboard/3.7.0/arboard/struct.Clipboard.html)

## Açık doğrulamalar ve kararlar

- **NOT VERIFIED** Windows masaüstü çalışma zamanı. Yerel rfd diyalogları, gerçek ağ paylaşımı, işletim sistemi tema değişimi, pano ve yapılandırma/lisans dosyalarının varsayılan uygulamada açılması için etkileşimli Windows oturumu gerekir. Windows derleme denetimi tabloda yer alıyor.
- **NOT VERIFIED** İşletim sistemi penceresinden ekran görüntüsü. Ayarlar ve Bülten Planı görüntüleri uygulamanın gerçek Slint bileşenleri ve arka plan işçileri ile, macOS'ta yazılım çizicisi üzerinden alınıp incelendi. [Ayarlar](</tmp/kaje-025-captures/025-settings.png>) · [Bülten Planı](</tmp/kaje-025-captures/025-schedule.png>)
- Çalışma alanı testleri mevcut `search_page_capture`, `renders_pdf_and_changes_pages_with_real_library` ve `search_perf` testlerini varsayılan olarak atladı. İlki ayrı Arama görselini üretir ve panoya yazar. İkincisi uyumlu PDFium kitaplığı gerektirir. Üçüncüsü ayrı release performans ölçümüdür.
- Kayıtlı kökü kaldırılan bir Depo belgesinde kaydedilmemiş düzenleme varsa yeni kökler belge kaydedildiğinde veya taslak bırakıldığında uygulanır. macOS'ta Windows UNC yolu ayarda saklanabilir. Depo ve Arama bu yolun mevcut işletim sisteminden kullanılamadığını bildirir.
- Sistem teması Slint Palette üzerinden izlenir ve tanınmayan şema açık temaya düşer. Hakkında'daki Slint atfı okunabilirlik için kendi Palette arka planıyla çizilir.

## Port-notes farkları

- §5.1, §7 ve D12, legacy Type tercihini ve otomatik XML yazımını tarif ediyor. Kaydedilen XML yolu, Type veya etiket biçimi artık açık sıralamayı yeniden üretir. Büyük harf tercihi yalnız `news` ve `no` etiketlerini etkiler. Boş çıktı yolu masaüstü varsayılanına döner.
- §7 temada iki legacy seçenek belirtiyor. Masaüstünde Sistem seçeneği bulunur. Kenar çubuğu temayı hemen kaydeder ve Ayarlar'daki seçimle eşzamanlar.
- D1 ve D3 bülten tanıma ve uyarı kuralını açıklıyor. Yedi ayrı gün, seçilen günü hafta içine kopyalama, `GG.AA.YYYY` tarihli ekleme, kaldırma ve saat değiştirme istisnaları, kayıttan sonra açık oturumun güncellenmesi ve varsayılan planı taslağa yükleme port-notes'ta yer almıyor.
- Depo kökleri ve UNC doğrulaması, kalıcı Türkçe ay adı seçimi, KJ örnek yolu, Arama'nın 0–1440 dakikalık tarama aralığı ve canlı kök yenileme masaüstü davranışlarıdır. §7 ayrı KJ Arama ekranına değinir.
- Yapılandırma klasörü ve exe yanındaki üçüncü taraf lisanslarının açılması, sürüm etiketi, başlangıç uyarısı ve ayar taslaklarının kaydetme/vazgeçme akışı port-notes'ta yer almıyor.
