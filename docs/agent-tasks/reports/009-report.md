# 009 — Sentetik DOCX fixture’ları ve NEL paritesi

## Değişiklikler

- `crates/kaje-core/src/docx.rs` boş paragrafı `text::js_trim` ile eliyor. Yalnız U+0085 içeren paragraf korunuyor, yalnız U+FEFF içeren paragraf eleniyor.
- `tools/fixtures/make_fixtures.py` 17 senaryo için 25 DOCX üretiyor. ZIP girdileri sabit sırada, sıkıştırmasız ve 2026-02-04 00:00:00 zaman damgalı. Numaralı liste fixture’ı ayrıca `numbering.xml` ve belge ilişkisini içeriyor. Yeni bağımlılık eklenmedi. [Python zipfile](https://docs.python.org/3/library/zipfile.html), [WordprocessingML belge yapısı](https://learn.microsoft.com/en-us/office/open-xml/word/structure-of-a-wordprocessingml-document)
- `tools/golden-harness/run.mjs --fixtures` yalnız `crates/kaje-core/tests/golden/fixtures/` altına yazıyor. Çoklu dosya fixture’ında legacy’nin paralel yükleyicisi önce ters bitiş sırasıyla, sonra D5 için seçim sırasıyla çalıştırılıyor. Her iki sonuç aynı golden’da kayıtlı.
- `crates/kaje-core/tests/fixtures_golden.rs` DOCX paragraflarını, blokları, uyarıları, sıralama satırlarını, blok indekslerini, tam eşleşme işaretini, f64 skor bitlerini ve doğrulama sınıflarını kontrol ediyor. D5, D8, D16 ve mevcut NFC normalizasyonu ayrı testlerde doğrulanıyor. [serde_json Value API](https://docs.rs/serde_json/latest/serde_json/value/enum.Value.html)

## Senaryo sonuçları

| Fixture | Legacy sonucu | Rust sonucu |
|---|---|---|
| `eksik-ayrac` | İlk KJ’den sonra gelen kalın büyük harfli başlıktan yeni sınır çıkarır. İki blokta birer KJ. | İki blokta aynı başlıklar ve KJ’ler. |
| `ayrac-satirinda-metin` | Ortasında `***` bulunan satırın iki tarafını da atar. Sonraki blok `LİMANDA YENİ DÜZENLEME BAŞLADI` ile açılır. | Aynı iki blok. Ayraç satırındaki başlık ve KJ alınmaz. |
| `kj-onekleri` | `KJ:`, `Kj :` ve `kj ` kabul edilir. `KJmetin` elenir. | Aynı üç KJ. |
| `bos-kj` | `-`, `–` ve `—` ile biten üç satırı uyarıyla atar. `DİKEY ÇİZGİ \|` blokta kalır ve Panel 2 indeksi `[0]` olur. Ayraçsız satır da blokta kalır. XML’e sadece `ULAŞIM PLANI - YENİ GÜZERGÂH` girer. | Blok, üç eski uyarı ve Panel 2 indeksi aynı. D8 listesi üç `TrailingDash`, bir `EmptyAfterPipe` ve bir `NoSeparator` içerir. İlk üç kaydın blok indeksi yoktur, son ikisi blok 0’a bağlıdır. |
| `bes-karakter` | Bir karakterli `Ş` ile beş karakterli `ŞĞÜÖÇ` elenir, geçerli KJ kalır. | Tek KJ. Eşik Türkçe karakterlerin bayt uzunluğundan etkilenmez. |
| `alti-yirmi-karakter` | 6, 10 ve 20 karakterli üç KJ alınır. İlk satırdaki `ŞĞÜÖÇİ` eşleştirme başlığı olur. | Aynı üç KJ ve eşleştirme başlığı. |
| `blok-ici-tekrar` | `AYNI HABER` ile ek boşluklu `ayni  haber` aynı sayılır. `aynı haber` ayrı kalır. İkinci blok ilk KJ’yi yeniden içerebilir. | Birinci blokta iki, ikinci blokta bir KJ. |
| `basliksiz-blok` | İlk başlıksız grubun KJ’si ve tekrar anahtarı sonraki bloğa devrolur. Eşleştirme başlığı `DEVRALINAN HABER` olur. Dosya sonundaki ayrı başlıksız grubun KJ’si blok çıktısından düşer. | Aynı blok, eşleştirme başlığı ve iki KJ. |
| `siralama-numaralari` | `1.` ile `1-` açık sıra 1’dir. `5.` geçiştir. `1)` başlıkta kalır ve konumdan sıra 4 alır. Word listesi 7’den başlasa da metne numara eklenmez ve sıra 5 hesaplanır. Dört eşleşmeden `1)` satırı tam başlık eşleşmesi olmadan 1.0 Jaccard alır. | Beş görüntü satırı, dört haber satırı, aynı sıra numaraları ve dört aynı eşleşme. |
| `tekrar-baslik` | Eşdeğer başlıklı iki satır blok 0’a gider. İkincisi `reused: true` ve XML’de iki öğe çıkar. | D16 ile ilk satır blok 0’a gider. İkinci satırın eşleşmesi yoktur, `duplicate_of: Some(0)` ve `MatchQuality::Duplicate` döner. |
| `esit-skor` | İstanbul ve Ankara adayları `YAĞMUR UYARISI` için eşit durumda. İlk blok seçilir, skor `0.3333333333333333`. | İki adayın skoru ayrı ayrı `1/3`. Sonuç blok 0 ve skorun f64 bitleri aynı. |
| `coklu-dosya` | İkinci seçilen DOCX önce tamamlandığında blok sırası `[2, 1]`; ortak başlığın KJ’si `İKİNCİ DOSYA`. | D5 ile sıra `[1, 2]`; aynı başlığın KJ’si `İLK DOSYA`. Test seçimi ters verince legacy bitiş sırası ve seçimi de yeniden elde ediyor. |
| `satir-ici-kesme` | `w:br` metin üretmez. İki parça birleşerek `ŞEHİRDE YENİULAŞIM PLANI` olur ve tam eşleşir. | Paragraf metni, kalınlık ve tam eşleşme aynı. Türkçe karakterler ham paragrafta korunur. |
| `tablo-ici-kj` | Tablo hücresindeki KJ, mammoth paragrafında okunur ve haber bloğuna alınır. | Aynı paragraf metni ve tek KJ. |
| `bos-belge` | Boş `w:p` için paragraf ve blok çıkmaz. | Paragraf ve blok çıkmaz. |
| `nel-paragrafi` | U+0085 ayrı paragraf olarak kalır. Ardından bir haber bloğu çıkar. | Aynı dört paragraf ve bir blok. |
| `nfd-baslik` | Haber başlığındaki Ş ve İ ile KJ üstündeki Ö ayrık kalır. NFC sıralama başlığına eşleşme bulanık ve skor 0,6. | DOCX okuyucu aynı ham paragrafları verir. Çıkarım NFC başlık ve `ÖNLEM` döndürür. Sıralama skoru 1,0 ve tam eşleşmedir. |

## Kabul kriterleri

| Kriter | Durum | Komut ve belirleyici çıktı |
|---|---|---|
| NEL testi önce kırmızı, sonra yeşil | PASS | `cargo test -p kaje-core --lib degisiklik_yok_nel_paritesi` ilk koşu çıkış 101. `degisiklik_yok_nel_paritesi ... FAILED`, `left: ["\u{feff}"]`, `right: ["\u{85}"]`. Düzeltme sonrası `degisiklik_yok_nel_paritesi ... ok`, `1 passed; 0 failed`. |
| Mevcut DOCX paritesi | PASS | `cargo test -p kaje-core --test docx_golden -- --nocapture` → yedi DOCX’in her biri `0 fark`, toplam 654 paragraf, `1 passed; 0 failed`. |
| En az 12 senaryo ve deterministik DOCX | PASS | `python3 tools/fixtures/make_fixtures.py` iki kez çalıştı. İlk koşu sonrası `shasum -a 256 crates/kaje-core/tests/fixtures/*.docx` ile kaydedilen 25 özet ikinci koşu sonrası `shasum -a 256 -c /tmp/kaje-009-docx-before.sha256` ile `OK`. 17 senaryo. ZIP CRC’leri, XML ayrıştırması ve sabit ZIP zaman damgaları da kontrol edildi. |
| Deterministik fixture golden’ları | PASS | `node tools/golden-harness/run.mjs --fixtures` iki koşuda 17 senaryo ve sıfır ağ çağrısı. İlk koşu sonrası `shasum -a 256 crates/kaje-core/tests/golden/fixtures/*.json` ile kaydedilen 17 özet ikinci koşu sonrası `shasum -a 256 -c /tmp/kaje-009-fixtures-before.sha256` ile `OK`. |
| Mevcut sekiz golden bayt düzeyinde aynı | PASS | İlk değişiklikten önce `shasum -a 256 crates/kaje-core/tests/golden/*.json` kaydedildi. Hem varsayılan harness hem iki fixture koşusunun ardından `shasum -a 256 -c /tmp/kaje-009-original-golden.sha256` sekiz dosyanın her biri için `OK`. İlk varsayılan denemede dosya sistemi adları NFC döndürdüğü için yedi golden’ın `source` ve dosya adı alanları değişti. Harness eski kayıtların NFD biçimini açıkça üretince özgün sekiz özet yeniden eşleşti. |
| Fixture karşılaştırmaları ve ayrı değişiklik testleri | PASS | Üretimden önce `cargo test -p kaje-core --test fixtures_golden` → `En az 12 sentetik golden bekleniyor`, `1 failed`. Üretim sonrası `cargo test -p kaje-core --test fixtures_golden -- --nocapture` → 17 senaryo listelendi, D5/D8/D16 ve D-NFC testleri `ok`, `6 passed; 0 failed`. |
| Biçim | PASS | `cargo fmt --all --check` → çıkış 0. |
| Clippy | PASS | `cargo clippy --workspace --all-targets -- -D warnings` → `Finished dev profile`, çıkış 0. |
| Workspace testleri | PASS | `cargo test --workspace` → 96 test geçti, 0 hata. Mevcut uzun metin, boş giriş, Türkçe karakter ve bozuk DOCX testleri de geçti. |
| Workspace derlemesi | PASS | `cargo build --workspace` → `Finished dev profile`, çıkış 0. |

### Önce ve sonra alınan SHA-256 listeleri

`shasum -a 256 -c` tüm satırları doğruladı. Listelerin kendi SHA-256 özetleri aşağıda.

| Liste | Satır sayısı | SHA-256 |
|---|---:|---|
| Özgün golden’lar | 8 | `b9a3627f18b9c8007265ac24cf66441879767309d3ff757ca04c143a2f687806` |
| Sentetik DOCX | 25 | `28cec29b3a374b75a909207dfb4bb13863c9c9594fb7db50fe7587ccdddf9961` |
| Sentetik golden JSON | 17 | `5f6b9e48b8fb3c5d96655b9f460eb77c4c97314a1ca0578f7b5520705db4fbf8` |

## Port-notes farkları

- §1’deki boş paragraf notunda mammoth dönüştürme ile legacy panelinin elemesi ayrıştırılmalı. Mammoth 1.4.2 ile deneme U+0020, U+FEFF ve U+0085’ten oluşan üç ayrı paragrafı HTML’de korudu. Legacy panelde JS `trim()` ilk ikisini eliyor, U+0085’i koruyor. Rust okuyucu JS boşluk kümesini uyguluyor. §12’deki NEL tanımıyla uyumlu.
- §3.1–3.2’de başlıksız KJ’lerin sessizce kaybolduğu ifade ediliyor. `basliksiz-blok` fixture’ında yeni `***` geldiğinde eski grubun başlığı yoksa KJ’leri ve tekrar kümesi sonraki gruba devroluyor. Devralınan ilk KJ yeni grubun eşleştirme başlığını belirleyebiliyor. Başlıksız kalan son grup dosya sonunda düşüyor. 006 raporundaki bulgu DOCX düzeyinde doğrulandı.
- §3.1’deki eksik ayraç kurtarma legacy’de konsola ayrıca uyarı yazıyor. Rust çıkarımındaki sonuçta bu uyarı için ayrı alan bulunmuyor. Fixture iki bloğun oluşumunu doğruluyor. Açık arayüz kararı 006 raporunda.
- §3.3 ve D8’deki üç boş ALT_KJ durumunun çıktıları farklı aşamalarda oluşuyor. `bos-kj` deneyinde legacy üç tire satırını çıkarım uyarısına, yalnız dikey çizgiyle biten satırı Panel 2 kart sayımına ekledi. Rust her iki eski alanı korurken ayraçsız satırı da D8 listesine ekliyor.
- §4.4’teki yeniden kullanım ve Q3, legacy davranışı olarak geçerli. Rust sonucu için §12’deki D16 uygulanıyor. `tekrar-baslik` iki legacy XML öğesini ve Rust’taki `Duplicate` sınıfını doğruluyor.
- §12’deki D-NFC `tr_lower` ve `tr_upper` yardımcılarını adlandırıyor. Mevcut `extract` de paragrafı başlık algılama ve KJ çıkarımı öncesinde NFC’ye çeviriyor. NFD sentetik fixture’ında legacy’nin ayrık başlığı ile Rust’ın birleşik başlığı farklı. NFC sıralama girdisi legacy’de 0,6, Rust’ta 1,0 skor üretiyor.

## Kapsam ve açık kalanlar

- Rust fixture doğrulaması sıralama ve eşleşme aşamasına kadar yapıldı. Tablodaki XML sonuçları legacy harness’ten. Rust XML üretimi 008’in kapsamında.
- Windows ve Microsoft Word ile açma doğrulaması bu macOS koşusunda yapılmadı. Belgeler ZIP/XML kontrolünden geçti ve mammoth ile Rust okuyucusunda açıldı.
- `memory-bank/` güncellemeleri görev brief’i gereği bu worktree’de atlandı. Git durumunu değiştiren komut çalıştırılmadı.
