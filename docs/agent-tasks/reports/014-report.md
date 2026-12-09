# 014 — Sıralama ekranını oturum modeline bağlama

## Kabul kriterleri

| Kriter | Durum | Kanıt |
|---|---|---|
| 04 Şubat haber belgesi ve `13 SIRALAMA.docx` ekranı doldurur, XML oturumla bayt bayt aynıdır | **PASS** | `cargo test -p kaje-app` → `subat_dosyalari_arayuze_ve_ayni_xml_dosyasina_gider ... ok` ve `slint_dosya_birakma_filtre_manuel_ve_bulten_uyarisi ... ok`. Slint modelinde 23 satır, 23 blok ve 64 KJ. Dosya, `RankingSession::xml_text()` ve Slint XML alanı ayrı testlerde bayt bayt karşılaştırıldı. |
| Yanlış bülten yüklenir, ekranda uyarı görünür ve XML yine yazılır | **PASS** | `cargo test -p kaje-app` → `yanlis_bulten_banneri_var_ve_xml_yazilir ... ok` ve Slint akış testi `ok`. 12.32'de `16 SIRALAMA.docx` 23 satırla yüklendi. Banner beklenen 13.00 ve yüklenen 16.00 bültenlerini gösterdi. Diskteki XML `<bulletin>16:00:00</bulletin>` içerdi. |
| Bozuk DOCX diğer belgeleri ve önceki sıralamayı etkilemez | **PASS** | `cargo test -p kaje-app` → `bozuk_docx_diger_dosyalari_ve_onceki_siralamayi_etkilemez ... ok`. Sıfır baytlık belge için danger banner verisi ve Word'de yeniden kaydetme metni üretildi. Geçerli 23 satır ve önceki XML korundu. |
| Biçim, derleme, Clippy, tüm testler ve Windows hedef kontrolü | **PASS** | `cargo fmt --all --check` → çıkış 0. `cargo build --workspace` ve `cargo clippy --workspace --all-targets -- -D warnings` → `Finished dev profile`, çıkış 0. `cargo test --workspace` → tüm gruplarda 0 hata, uygulamada 6 ve platformda 4 test geçti. `cargo check -p kaje-app --target x86_64-pc-windows-msvc` → `Finished dev profile`, çıkış 0. |
| Yerel macOS penceresinde elle `cargo run -p kaje-app` denemesi | **NOT VERIFIED** | İşletim sistemi penceresi açma talebini komut onay katmanı `Rejected("approval request failed")` ile durdurdu. Gerçek Slint bileşeni ve arka plan iş döngüsü başsız testte çalıştırıldı. OS dosya diyaloğu, Finder'dan bırakma ve sistem panosu bu denemede kullanılmadı. |

Cargo komutlarından önce `source "$HOME/.cargo/env"` çalıştırıldı. Cargo önbelleği, geçici dosyalar ve ekran kanıtı worktree içindeki `target/` altında tutuldu.

İlk `cargo test --workspace --offline` turunda yeni testlerin beklediği platform API'leri henüz yoktu. Uygulamadan sonra `cargo test --workspace` ve `git diff --check` sıfır çıkış koduyla tamamlandı. Atomik yazma testleri yeni dosyayı, mevcut dosyanın üstüne yazmayı ve yeniden adlandırma hatasında hedef ile geçici dosya temizliğini doğruladı. Bir uygulama testi de yazma hatası sonrasında XML görünümünün korunmasını ve bir sonraki hesapta kaydın toparlanmasını doğruladı.

## Değişen dosyalar

- `Cargo.toml`, `Cargo.lock`, `crates/kaje-app/Cargo.toml` ve `crates/kaje-platform/Cargo.toml` — sabit sürümler, mevcut çalışma alanı bağımlılıkları ve yerel crate bağlantıları.
- `crates/kaje-app/src/main.rs`, `state.rs`, `ranking_view.rs` ve `actions.rs` — ince başlangıç, oturum ve ayarlar, saf model dönüşümleri, bütün sıralama geri çağrıları ve 30 saniyelik yerel saat güncellemesi. Arka plan işçisi dosya okuma, oturum işlemleri ve XML yazmayı sırayla yürütür. Sonuç Slint olay döngüsüne `Weak` ile gelir.
- `crates/kaje-app/ui/app.slint` ve `ui/pages/ranking_page.slint` — pano başarı durumu Rust'a bağlandı. Meşgulken satır ve filtre girdileri korunuyor. Karışma kartlarının görünürlüğü ve sayısı Rust modelinden geliyor. Dosya biçimi ipuçları DOCX filtresiyle eşitlendi.
- `crates/kaje-platform/src/lib.rs` ve `settings.rs` — `config_dir()`, `default_output_path()`, 64 KiB sınırlı `settings.toml` okuma/yazma ve hedef klasörde atomik değişim. Ayar konumu Windows'ta `%APPDATA%\KajeDesktop`, macOS'ta `~/Library/Application Support/KajeDesktop`. Varsayılan XML konumu profilin `Documents/KajeDesktop/cikti.xml` yolu.
- `crates/kaje-app/src/tests.rs` ve `crates/kaje-platform/src/tests.rs` — gerçek DOCX, Slint modelleri ve geri çağrıları, filtreli satır ve blok indeksleri, satır içi manuel KJ hatası, uzun Türkçe ve NFD metin, TOML ve atomik yazma testleri.

## Eklenen bağımlılıklar

Sürümler crates.io dizininde tam adlarıyla doğrulandı. Üçü de kullanılabilir durumda ve `[workspace.dependencies]` altında tam sürüme sabit.

- **`rfd =0.18.0`** — Windows ve macOS yerel dosya seçicisi, DOCX filtresi ve çoklu haber seçimi. 7 Kasım 2026 yayımı. [crates.io](https://crates.io/crates/rfd) · [FileDialog](https://docs.rs/rfd/0.18.0/rfd/struct.FileDialog.html)
- **`arboard =3.7.0`** — XML metnini sistem panosuna yazmak için doğrudan bağımlılık. Sürüm zaten kilit dosyasındaydı. Görüntü özellikleri uygulamanın doğrudan bağımlılığında kapalı. 15 Ekim 2026 yayımı. [crates.io](https://crates.io/crates/arboard) · [Clipboard](https://docs.rs/arboard/3.7.0/arboard/struct.Clipboard.html)
- **`tempfile =3.27.0`** — hedefle aynı klasörde benzersiz geçici dosya, hata halinde temizlik ve var olan hedefi atomik değiştiren `persist`. Sürüm zaten kilit dosyasındaydı. 11 Mart 2026 yayımı. [crates.io](https://crates.io/crates/tempfile) · [NamedTempFile](https://docs.rs/tempfile/3.27.0/tempfile/struct.NamedTempFile.html#method.persist)

Slint 1.19.1'in `unstable-winit-030` özelliği, Winit'in yerel `DroppedFile` olaylarını mevcut `files-dropped` geri çağrısına aktarmak için açıldı. Pencere Winit arka ucuyla açılıyor. 25 ms'lik toplama süresi, aynı sürüklemede gelen dosya olaylarını tek yükleme grubuna alıyor. [Slint DataTransfer](https://docs.rs/slint/1.19.1/slint/struct.DataTransfer.html) · [Slint BackendSelector](https://docs.rs/slint/1.19.1/slint/struct.BackendSelector.html)

## macOS doğrulaması ve örnek çıktı

Başsız Slint testinde 04 Şubat haber belgesi ve örnek sıralamanın `13 SIRALAMA.docx` adlı kopyası, gerçek dosya yollarıyla `files-dropped` geri çağrısına verildi. Saat 4 Şubat 2026 12.32'ye sabitlendi. Ekran görüntüsü açıldı ve incelendi. Üst şerit 13.00 Günün İçinden, sıralama rozeti Uyumlu, XML özeti 23/23 ve 64 KJ, kayıt etiketi Kaydedildi 12:32 gösteriyor. FAS kartında Japonya önerisi ve sıralamada eşleşen kelime vurguları görünüyor. Alt şeritte uzun test yolu mevcut tasarıma göre üç noktayla kısalıyor.

- [Başsız Slint ekran görüntüsü](../../../target/014-manual-files/014-render.png)
- [Atomik yazılan dosyadan alınan 11.359 baytlık XML](../../../target/014-manual-files/cikti.xml). Kalıcı kanıt yolu `target/014-manual-files/cikti.xml`. Asıl test kaydı geçici klasördeki `çıktı.xml` yoluna yapıldı.

İlk 15 satır

```xml
<?xml version="1.0" encoding="UTF-8"?>
<bulletin>
<id>45810</id>
<date>2026-02-04</date>
<type>NEWS</type>
<bulletin>13:00:00</bulletin>
<items>


<news>
<no>1</no>
<ÜST_KJ>EGE'DE GÖÇMEN FACİASI</ÜST_KJ>
<ALT_KJ>YUNANİSTAN SAHİL GÜVENLİK GEMİSİ, GÖÇMENLERİ TAŞIYAN BOTLA ÇARPIŞTI: 14 ÖLÜ</ALT_KJ>
</news>

```

Kanıtı yeniden üretmek için `KAJE_014_CAPTURE_DIR` değişkenini worktree içinde mevcut bir dizine ayarlayıp `cargo test -p kaje-app slint_dosya_birakma_filtre_manuel_ve_bulten_uyarisi` çalıştırılabilir. Beş haneli XML kimliği oturum açılırken üretilir.

## Port-notes farkları

- **D3** — Sürüklemede yalnızca tek bülten olarak tanınan ad sıralama sayılıyor. Tanınmayan veya belirsiz ad haber olarak alınıyor ve bilgi banner'ı gösteriliyor. Saatsiz bir sıralama dosyası, Sıralama sütunundaki dosya seçiciyle yüklenebiliyor. Aynı bırakmada birden çok geçerli sıralama varsa son başarıyla okunan belge açık kalıyor.
- **D8** — Boş ALT KJ sayısı bir bilgi banner'ında gösteriliyor. Banner davranışı port-notes'taki birleşik tespit ve XML dışlama kuralının arayüz karşılığı.
- **D10** — Öneri ve filtrelenmiş tüm bloklar listesi, oturumun gerçek blok indeksine bağlanıyor. Kullanımdaki blok seçilirse çekirdek atamayı taşıyor ve kullanıcı bilgi banner'ında önceki satırı görüyor.
- **D11** — 015 Slint sözleşmesi, sıralama başlığındaki ortak token'ları vurguluyor. KJ bloğu başlığı tek metin alanı olarak gösteriliyor.
- **D12** — Kayıt, başarıyla hesaplanan her kullanıcı işleminin sonunda yapılıyor. Birden çok dosya tek işlemde gelirse son oturum tek seferde kaydediliyor. Yazma hatasında XML pencerede kalıyor ve danger banner gösteriliyor. `settings.toml` anahtarları `tag_case` (`lower` veya `upper`), mutlak dosya yolu `output_path` ve `type`. Eksik ayarlarda varsayılanlar kullanılıyor. Geçersiz ayar dosyasında varsayılanlara geçiş banner ile bildiriliyor.
- **D20** — Uygulanan öneri karttan kalkıyor. Geri alınan otomatik bölme yeniden öneri olarak gösteriliyor. Daha önce bölünen bloklar liste indekslerini kaydırdığında sonraki karışma kartı güncel bloğa bağlanıyor.

## Açık riskler ve doğrulanamayanlar

- Yerel macOS dosya diyaloğu, Finder sürüklemesi ve sistem panosu için elle deneme onay katmanında durdu. Windows'ta hedef derleme kontrolü geçti. Explorer bırakması, Windows panosu ve başka bir programın açık tuttuğu XML dosyasının üstüne yazma davranışı Windows üzerinde çalıştırılmadı.
- Ağa bağlı bir hedefin yazma veya okuma işlemi uzun sürerse sıralama işlemleri `busy` kalır. Dosya işi arka plandaki tek işçide yürür. Başka bir uygulama hedefi değiştirmeye kapalı açarsa yazma hatası görünür ve bir sonraki başarılı hesap yeniden kaydetmeyi dener.
- Çekirdek D20 kimliği kaynak dosya adı ve paragraf konumundan oluşuyor. Farklı dizinlerden aynı adlı haber dosyaları aynı paragraf konumunda karışma bulgusu üretirse karar kimlikleri çakışabilir. Gerçek dosya sistemi yolu ile ayrı oturum kimliği tutmak çekirdek sözleşmesi gerektirir.
- 30 saniyelik zamanlayıcının ilk saat ve beklenen bülten değeri test edildi. Gerçek masaüstü oturumunda 30 saniyelik geçiş gözlenmedi.
