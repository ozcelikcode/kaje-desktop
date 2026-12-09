# 004 — DOCX okuyucu

2026-12-09 · macOS arm64 · Rust 1.100.1

## Sonuç

**PASS.** Yedi DOCX dosyasındaki 654 paragrafın tamamı Mammoth 1.4.2 golden kayıtlarıyla `(tag, text, has_strong)` düzeyinde birebir eşleşti. Metin boşlukları korundu. Sıralama dosyası `ranking_mammoth_lines` ile, diğer altı dosya `mammoth_lines` ile karşılaştırıldı. Dosya eşlemesinde golden `source_file` ile dizinden okunan ad NFC'ye çevrildi.

## Değişen dosyalar

- `crates/kaje-core/src/docx.rs` — bellek ve dosya yolu API'leri, paragraf ve run modeli, XML okuma, biçim bilgisi ve sekiz birim testi. Geçersiz DOCX için mevcut `CoreError::InvalidDocx`, dosya erişim hataları için `CoreError::Io` kullanıldı.
- `crates/kaje-core/tests/docx_golden.rs` — yedi DOCX'i karşılaştırır, dosya başına satır ve fark sayısını, uyuşmazlıkta ilk etkilenen satırı veya farklı üçlüleri bildirir.
- `Cargo.toml`, `crates/kaje-core/Cargo.toml`, `Cargo.lock` — sabit bağımlılık sürümleri ve çözümleme sonucu.
- `docs/agent-tasks/reports/004-report.md` — bu rapor.

## Bağımlılıklar

Dört paketin crates.io kaydı, güncel kararlı sürümü, depo adresi ve son güncellenme tarihi doğrulandı. API'ler docs.rs üzerinden kontrol edildi.

| Paket | Son kayıt güncellemesi | Kullanım |
| --- | --- | --- |
| `zip = "=9.9.0"` | 2026-11-28 | DOCX arşivindeki sabit parçaları okuyup açar. Varsayılan özellikler kapalı, Rust DEFLATE arka ucu `deflate-flate2-zlib-rs` etkin. [Crates.io kaydı](https://crates.io/api/v1/crates/zip) · [ZIP API](https://docs.rs/zip/9.9.0/zip/read/struct.ZipArchive.html) · [Özellikler](https://docs.rs/crate/zip/latest/features) |
| `roxmltree = "=0.21.2"` | 2026-10-24 | XML ad alanlarını çözer, ayrıştırma hataları ve düğüm sınırı sağlar. Ağaç API'siyle belge, paragraf ve run özellikleri doğrudan okunur. Sürüm zaten kilit dosyasındaydı. [Crates.io kaydı](https://crates.io/api/v1/crates/roxmltree) · [XML API](https://docs.rs/roxmltree/latest/roxmltree/) |
| `serde_json = "=1.0.157"` | 2026-12-07 | Golden JSON'u testte okur. Sürüm zaten kilit dosyasındaydı. [Crates.io kaydı](https://crates.io/api/v1/crates/serde_json) · [JSON API](https://docs.rs/serde_json/1.0.157/serde_json/fn.from_str.html) |
| `unicode-normalization = "=0.1.26"` | 2026-10-16 | Testte dosya adlarını NFC biçiminde eşleştirir. [Crates.io kaydı](https://crates.io/api/v1/crates/unicode-normalization) · [NFC API](https://docs.rs/unicode-normalization/0.1.26/unicode_normalization/) |

## Kabul doğrulaması

| Komut | Sonuç | Kanıt |
| --- | --- | --- |
| `cargo test -p kaje-core --test docx_golden -- --nocapture` | PASS | `seven_documents_match_mammoth ... ok`. Aşağıdaki her satır test çıktısından alındı. |
| `cargo test --workspace` | PASS | DOCX birim testleri için `8 passed; 0 failed`. Golden ve mevcut iki duman/platform testiyle toplam 11 test geçti. |
| `cargo build --target x86_64-pc-windows-msvc -p kaje-core` | PASS | `Compiling kaje-core v0.1.0` ve `Finished dev profile [unoptimized + debuginfo] target(s) in 0.49s`. |
| `cargo fmt --all --check` | PASS | Çıkış kodu 0, çıktı yok. |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 19.44s`. |
| `cargo build` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 0.49s`. |

| Örnek | Okunan / beklenen satır | Fark |
| --- | ---: | ---: |
| `04 ûUBAT 2026.docx` | 406 / 406 | 0 |
| `04-SUBAT-SIRALAMA.docx` | 23 / 23 | 0 |
| `05 ûUBAT 2026.docx` | 119 / 119 | 0 |
| `DöNYA AJANDASI KJ'LER.docx` | 21 / 21 | 0 |
| `HAFTA BAûI 13.07.2026.docx` | 25 / 25 | 0 |
| `REHBER'DE GöNDEM 03.07.2026.docx` | 29 / 29 | 0 |
| `REHBER'DE GöNDEM 17.07.2026.docx` | 31 / 31 | 0 |

Testler uygulamadan önce çalıştırıldı. `cargo test --locked -p kaje-core --no-fail-fast` başlangıçta sekiz birim testi ile golden testi için beklenen başarısızlıkları verdi. Tamamlanan okuyucuda testler boş ve bozuk ZIP'i, eksik belge parçasını, geçersiz belge ve stil XML'ini, yanlış kök öğeyi, 64 MiB sınırını aşan açılmış girdiyi, Türkçe ve NFD metni, 140.000 karakterlik paragrafı ve biçim kurallarını kapsadı.

Sıkıştırılmış dosya ve okunan her XML parçası için 64 MiB sınırı, XML başına bir milyon düğüm sınırı uygulanır. Açılmış boyut hem ZIP üstverisinden hem okuma sırasında denetlenir. Parçalar bellekte işlenir ve XML ayrıştırıcısında DTD kapalıdır.

## Port-notes farkları

- **Başlıklar.** Mammoth 1.4.2'nin varsayılan stili hem `Heading1`–`Heading6` kimliklerini hem de İngilizce `Heading N` stil adlarını eşler. Sentetik belgede özel kimlikli `Heading 2` başlık oldu, `Custom` adlı `Heading3` kimliği de başlık oldu, `Başlık 1` ise paragraf olarak kaldı. Rust okuyucu brief uyarınca stil adından `Heading N` ve `Başlık N` tanır. [Mammoth varsayılan stil eşlemesi](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/options-reader.js)
- **Kalınlık.** Uygulama öncesi yedi örnekte doğrudan kalınlık ile yapılan ölçüm ve açık paragraf/karakter stillerinin kalınlığını ekleyen ölçüm ayrı ayrı 654 satırda sıfır fark verdi. Sentetik Mammoth denemesinde genel paragraf veya karakter stilinin `w:b` özelliği `strong` üretmedi. `Strong` adlı karakter stili ve doğrudan `w:b w:val="off"` üretti. Rust, brief gereği açık `0`, `false` ve `off` değerlerini kapalı sayar. Açık run değerini, ardından `basedOn` kalıtımı dahil karakter stilini, ardından paragraf stilini uygular. `Strong` stil adı ayrıca desteklenir. [Mammoth run okuyucusu](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/body-reader.js) · [Mammoth varsayılan stil eşlemesi](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/options-reader.js)
- **Boşluk ve satır sonu.** Sentetik Mammoth çıktısında yalnızca boşluk içeren paragraf HTML'de kaldı. Rust, §1'de istendiği gibi böyle paragrafları eler ve kalan metnin bütün boşluklarını korur. `w:br` metinde karakter üretmez. Satır içi `w:br` tek başına kalın bir run içindeyse Mammoth'un `strong` işaretini korumak için paragrafın `has_bold_run` değerine katılır. Mammoth'un `w:noBreakHyphen` için kullandığı U+2011 de korunur. [Mammoth run okuyucusu](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/body-reader.js)
- **Metin kutuları ve alternatif içerik.** Ayrı Mammoth denemesinde `mc:Fallback` içindeki VML metin kutusu, taşıyıcı paragraftan sonra ayrı paragraf olarak çıktı. Rust aynı sırayı ve geri dönüş dalını izler. Mammoth'un çizim okuyucusu modern `wp:inline` ve `wp:anchor` içinde resim verisi arar. Modern çizim dalında yer alan metin kutuları bu paragraf modelinin kapsamı dışındadır. [Mammoth alternatif içerik işlemesi](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/office-xml-reader.js) · [Mammoth gövde okuyucusu](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/body-reader.js)
- **Liste ve tablo.** Model doğrudan `w:numPr` içindeki `numId` ve `ilvl` değerlerini tutar. Eksik `ilvl` için 0 kullanılır, `numId=0` listeyi kapatır. Tablodaki başlık ve listeler kendi türünü korur, düz hücre paragrafı `TableCell` olur. Mammoth ayrıca `numbering.xml` üzerinden seviye ve liste tipini çözer. İç içe HTML listelerinde ebeveyn `li` metni alt öğeleri de kapsayabilir. Rust modelinde her Word paragrafı kendi metniyle temsil edilir. Bu kombinasyonlar yedi örnekte bulunmadı. [Mammoth gövde okuyucusu](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/body-reader.js)
- **Alanlar ve notlar.** `w:instrText` atlanır, `w:fldSimple` içindeki görünür sonuç okunur. Mammoth 1.4.2 gövde okuyucusunda `w:fldSimple` için ayrı eşleme bulunmaz. §1'deki kapsam gereği dipnot ve sonnotların kendi metinleri ile gövde referansları paragraf çıktısının dışındadır. [Mammoth gövde okuyucusu](https://cdn.jsdelivr.net/npm/mammoth@1.4.2/lib/docx/body-reader.js)

## Atlananlar ve açık kalan doğrulama

- Windows'ta çalıştırma kapsam dışıydı. Windows kabul ölçütü `kaje-core` çapraz derlemesiyle doğrulandı. Bu görev arayüz değişikliği içermediği için pencere doğrulaması yapılmadı.
- Mevcut golden dosyaları doğrudan kullanıldı. Mammoth 1.4.2'nin sentetik denemesi geçici dizinde çalıştırıldı. Korunan yollar, ana depo ve Git durumu için yazma işlemi yapılmadı.
- Parça okuma `word/document.xml` ve isteğe bağlı `word/styles.xml` içindeki UTF-8 XML ile sınırlı. Word'ün tam sayfa yerleşimi, alternatif parça yolları ve gömülü Mammoth stil eşlemeleri bu modelin kapsamı dışında.
