# Uygulama Planı — Kaje Desktop

> **2026-12-09 kullanıcı cevapları işlendi (müdür):** Bülten/tarih kontrolü RET değil UYARI (engelleme yok). Aynı başlık tekrarında KJ tek kez (eski 3. aşama kaldırılır). KJ'ler her zaman Türkçe BÜYÜK HARF. XML etiket harfi ayardan; `<bulletin>` = `HH:MM:SS`. Bitiş dakikası dahil. pdfium onaylı. npm kurulumu onaylı. Doğru XML referansını ekip üretir. Tarihli dosya adları gerçek kullanım (kelime benzerliğiyle tarih tanıma). Bu not plan içindeki çelişen ifadelerin önüne geçer; ayrıntı productContext.md.

Tarih: 2026-12-09 · Yazan: planlama ajanı (Opus 5.5) · Dayanak: `productContext.md` (bağlayıcı), `port-notes.md`, `systemPatterns.md`, ADR-0001

## Okuma kuralları
- **Ajan rolleri** (AGENTS.md): **Opus** = Opus 5.5 medium · **GPT** = GPT 6.2 Sol high · **Neon** = tasarım · **Basit** = Hydrogen → Haiku 5.5 → GPT 6 Luna.
- **Paralel:** aynı anda en fazla 1 Opus + 1 GPT. Neon ve Basit, dosya çakışmazsa bunlara ek çalışabilir. Aynı dosyaya iki ajan dokunmaz. "Paralel" sütunu hangi görevle birlikte yürüyebileceğini söyler.
- **Her görevin ortak kabulü** (ayrıca yazılmaz): `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace` yeşil; `progress.md` güncel; rapor = değişen dosyalar + komut çıktıları + açık riskler. Arayüz görevlerinde ek olarak çalışan uygulamanın ekran görüntüsü + eleştiri (pro-craft critique rubric).
- **Crate'ler:** aşağıda adı geçen her crate için **"doğrulanmalı"** geçerlidir: uygulayan ajan crates.io'da varlığını, son sürümünü, bakım durumunu (son yayın tarihi, açık issue), lisansını ve API'yi (context7/docs.rs) kontrol eder; sürüm `Cargo.toml`'a sabitlenir. Burada sürüm numarası bilerek verilmedi.

---

## Faz 0 — Cargo workspace + CI

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 0.1 | Workspace iskeleti | `Cargo.toml` (workspace, `resolver`), `rust-toolchain.toml`, `crates/kaje-core` (lib), `crates/kaje-platform` (lib), `crates/kaje-app` (bin, boş Slint penceresi "Kaje Desktop"), `.gitignore` (`target/`) | mac'te `cargo build --workspace` ve `cargo run -p kaje-app` pencere açar; `cargo build --target x86_64-pc-windows-msvc -p kaje-core` derlenir (core platformdan bağımsız); `kaje-core`'un Slint'e/OS'a bağımlılığı yok (`cargo tree -p kaje-core` ile kanıt) | GPT | — | 0.3 ile |
| 0.2 | CI | `.github/workflows/ci.yml` | `windows-latest` ve `macos-latest` matrisi: fmt, clippy `-D warnings`, test; Windows'ta `cargo build --release -p kaje-app` ve exe artifact olarak yüklenir; cache (ör. `Swatinem/rust-cache` — doğrulanmalı); Türkçe/NFD dosya adı içeren `samples/` testleri her iki işletim sisteminde çalışır. Kanıt: yeşil bir CI koşusunun bağlantısı | Basit (Hydrogen) | 0.1 | 0.3 ile |
| 0.3 | Golden harness (Node) | `tools/golden-harness/` (package.json, `run.mjs`, README yok — kullanım `run.mjs` başında yorum) ; çıktı `crates/kaje-core/tests/golden/*.json` | Bkz. "Golden test stratejisi". `node tools/golden-harness/run.mjs` her örnek için JSON üretir; iki kez çalıştırınca çıktı **bayt-aynı** (rastgele id/tarih maskeli); `legacy/` dosyalarında değişiklik yok (`git status` / dosya hash'i ile kanıt) | Opus | — (npm indirmesi için kullanıcı onayı) | 0.1, 0.2 ile |

## Faz 1 — kaje-core: DOCX, extract, ranking, xml + golden testler

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 1.1 | Metin yardımcıları | `kaje-core/src/text.rs` | port-notes §2 fonksiyonlarının hepsi: `js_trim`, `tr_lower`, `normalize_text`, `normalize_headline_key`, `tokenize_for_match`, `stem`, `jaccard`, `split_kj`, `split_pipe`, `escape_xml_text`, `has_empty_alt_kaje`. Her biri için ≥ 3 birim test; tablo testleri: `"UNICEF"`→`unıcef`, `"UNİCEF"`→`unicef`, `"EGE'DE"`→`ege de`, U+FEFF trim, NFD girdi, `KASR EL-KEBİR – X` bölünmesi, `a|b|c`→(a,b). Ayrıca harness'ten üretilen **fonksiyon düzeyi golden** (≥ 200 girdi: örnek DOCX satırları) ile birebir aynı çıktı | Opus | 0.1 | 1.2 ile |
| 1.2 | DOCX okuyucu | `kaje-core/src/docx.rs` | `Document { paragraphs: Vec<Paragraph> }`; `Paragraph { text, kind: Normal/Heading(n)/ListItem{num_id,ilvl}/TableCell, has_bold_run, runs: [Run{text,bold,color,underline,highlight}] }`; port-notes §1 tablosundaki mammoth kuralları (boş paragraf atılır, `w:br`→"", `w:tab`→`\t`, `w:del` atlanır, stil adı `styles.xml`'den). Kabul: 7 örnek DOCX için paragraf metin listesi harness'in mammoth `p,li,hN` metin listesiyle **birebir aynı**; `has_bold_run` harness'teki `querySelector('strong,b')` ile aynı; bozuk zip / document.xml yok → Türkçe hata (`thiserror` enum), panik yok | GPT | 0.1, 0.3 | 1.1 ile |
| 1.3 | KJ çıkarma | `kaje-core/src/extract.rs` | port-notes §3; 9 adımlı döngü ve `pushCurrentGroup` birebir. Çoklu dosya: seçim sırası (D5). Kabul: her örnek haber DOCX'i için blok listesi (`headline`, `match_headline`, `kj_lines`, `source`) golden JSON ile birebir; boş KJ uyarıları ve sayılar aynı; sentetik fixture'lar (1.6) geçer | Opus | 1.1, 1.2 | 1.4 ile (dosya ayrı) |
| 1.4 | Sıralama okuma + eşleştirme | `kaje-core/src/ranking.rs` | port-notes §4: `extract_lines`, `build_display_rows`, `score_headline_item`, `resolve_matches` (3 aşama), doğrulama sınıfları (§6: 0.95/0.3). Kabul: `04-SUBAT` çifti için 23 satırın her birinde `item_index`, `exact_match`, `reused` golden ile aynı, `|score_rust - score_js| == 0` (f64 eşit); sentetik fixture'larda beraberlik kırma ve tekrarlanan başlık senaryoları geçer | GPT | 1.1, 1.2 | 1.3 ile |
| 1.5 | XML üretimi | `kaje-core/src/xml.rs` | port-notes §5: `XmlHeader { id, date, type_, bulletin_time, tag_case }`, `render()`; eksik satır yazılmaz; boş/kısa ALT_KJ asla yazılmaz (özellik testi: rastgele girdide çıktıda `<ALT_KJ></ALT_KJ>` veya ≤ 3 karakterlik ALT_KJ yok — `proptest` doğrulanmalı); `&<>` kaçışı; manuel girişler. Kabul: golden'daki `(no, üst, alt)` listesiyle birebir; çıktı `roxmltree` veya `quick-xml` (doğrulanmalı) ile **ayrıştırılabilir** iyi biçimli XML | Opus | 1.3, 1.4 | — |
| 1.6 | Sentetik fixture'lar | `crates/kaje-core/tests/fixtures/*.docx` + üreteç `tools/fixtures/make_fixtures.py` (yalnız stdlib `zipfile`) | ≥ 12 senaryo: eksik `***` + kalın başlık kurtarma; `***` satırında metin; `KJ:`/`Kj :`/`kj `/`KJmetin`; tireyle/`|` ile biten boş KJ; ayraçsız KJ; ≤ 5 karakter KJ; blok içi tekrar KJ; başlıksız blok; `1.`/`1-`/`1)`/numaralı liste/geçiş (`5.`) satırları; aynı başlığın iki kez geçtiği sıralama; eşit skorlu iki aday; iki dosyalı haber seti; `w:br` içeren başlık; tablo içinde KJ. Her fixture'ın golden'ı harness'le üretilir | Basit (Haiku) — senaryo listesi Opus'tan | 0.3 | 1.1/1.2 ile |
| 1.7 | Golden test koşucusu | `crates/kaje-core/tests/golden.rs` | Klasördeki her `*.json` için Rust çıktısı karşılaştırılır; fark varsa okunur diff (`pretty_assertions` doğrulanmalı). CI'da iki işletim sisteminde yeşil | GPT | 1.3, 1.4, 1.5 | — |

## Faz 2 — schedule: haftalık plan, istisna, beklenen bülten, dosya adından tanıma

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 2.1 | Veri modeli + saklama | `kaje-core/src/schedule/model.rs` | `Bulletin { id, name, start: HH:MM, end: HH:MM, aliases: Vec<String> }`, `WeekPlan` (7 gün; Cmt/Paz ayrı), `DateException { date, add, remove, shift }`; productContext'teki 8 bülten varsayılan (Pzt–Paz aynı, kullanıcı ayrı düzenler). `serde` + TOML (doğrulanmalı) ile gidiş-dönüş testi; doğrulama: başlangıç < bitiş, gece yarısını geçen yok, aynı günde çakışma yok → Türkçe hata | GPT | 0.1 | Faz 1 Opus görevleriyle |
| 2.2 | Beklenen bülten | `schedule/expected.rs` | `expected_bulletin(now: NaiveDateTime, plan, exceptions) -> Option<(NaiveDate, Bulletin)>`: o günün listesinde **bitişi geçmemiş ilk bülten**; yoksa sonraki günlerin ilki (7 gün + istisnalarla en fazla 14 gün ileri bakılır). Tablo testleri: 12:32→13, 13:10→13, 14:45→15, 19:51→ertesi gün 08, Cumartesi farklı plan, istisna ile silinmiş/kaydırılmış bülten, sınır `12:25:00` (Q12 kararına göre). Zaman kaynağı enjekte edilir (`Clock` trait), test saate bağlı değil. Saat dilimi: yerel saat (`chrono`/`jiff` — doğrulanmalı) | GPT | 2.1 | 2.3 ile değil (aynı ajan) |
| 2.3 | Dosya adı normalizasyonu | `schedule/filename.rs` | Boru hattı: (1) uzantıyı at; (2) **NFC** (`unicode-normalization`); (3) **mojibake onarımı**: metin Türkçe olmayan işaretler içeriyorsa (`û ö ò ô ¶ ß Ä Å ª º ÿ ₧ ƒ Ã Å…`) adayları üret: `mac_roman→cp857`, `cp437→cp857`, `cp850→cp857`, `cp1252→utf8` ters dönüşümleri; Türkçe harf oranı artan ve geçerli olan seçilir; hiçbiri yoksa orijinal; (4) Türkçe katlama → ASCII büyük harf (`İ ı I i → I`, `Ş→S`, `Ğ→G`, `Ü→U`, `Ö→O`, `Ç→C`, `Â→A`…); (5) kesme işaretleri (`' ’ ´`) silinir (ayraç değil: `HABER'E`→`HABERE`); (6) `- _ .` ve boşluk → tek boşluk; (7) tarih kalıpları silinir (`dd.mm.yyyy`, `dd-mm-yyyy`, `dd AY yyyy`, ay adları, 4 haneli yıl) — **saat/tarih karışmasın**: `13.07.2026` içindeki 13 bülten sayılmaz; (8) dolgu kelimeleri atılır (`SIRALAMA`, `BULTEN`, `BULTENI`, `BULTENİ`→katlanmış hali, `KJ`, `HABERLER`? — liste ayardan). Kabul: aşağıdaki 25+ örneğin hepsi testte | Opus | 2.1 | 2.2 ile (GPT) |
| 2.4 | Bülten tanıma | `schedule/recognize.rs` | Normalize ada karşı: (a) alias ifadeleri **en uzun eşleşme kazanır** (kelime sınırlı; `ANA HABERE DOGRU` ⊃ `ANA HABER`); (b) saat token'ı: `15`, `1500`, `15 00`, `15:00`, `15.00` → başlangıç saati 15 olan bülten; `08`/`8` alias'tan; (c) birden çok farklı bülten tanınırsa → "belirsiz" ret; hiç yoksa → "tanınamadı" ret. Sonuç `Recognized(bulletin) | Ambiguous(list) | Unknown`. Testler: `HAYIRLI SABAHLAR.docx`, `SABAH-SIRALAMA`, `12 BÜLTENİ`, `13 SIRALAMA`, `15 bulteni`, `15.00 sıralama`, `1500`, `15_SIRALAMA`, `16 SIRALAMA`, `17 SIRALAMA`, `5 BÜLTENİ`, `18 SIRALAMA`, `ANA HABER SIRALAMA` (→19), `ANA HABER'E DOĞRU` (→18), `ANA HABERE DOGRU`, mojibake'li `ANA HABER'E DO¶RU`, `ûUBAT` içeren tarihli adlar, `04-SUBAT-SIRALAMA` (→Unknown), `13.07.2026 15 SIRALAMA` (→15) | Opus | 2.3 | 2.2 ile |
| 2.5 | Kabul/ret kararı | `schedule/gate.rs` | `check_ranking_file(name, now, plan) -> Result<BulletinSlot, GateRejection>`; ret mesajları Türkçe ve beklenen bülteni söyler: "Şu an 15 bülteninin sıralamasını almalısınız (dosya: 16 SIRALAMA)" / "Dosya adından bülten tanınamadı" / "Dosya adı birden çok bülteni gösteriyor". Haber dosyaları kapıdan geçmez. `BulletinSlot` (tarih + başlangıç saati) XML başlığına gider (D1). Kabul: productContext'teki 4 örnek + geçmiş/ileri bülten ret testleri | GPT | 2.2, 2.4 | — |

## Faz 3 — Slint arayüz iskeleti + tasarım token'ları

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 3.1 | Tasarım yönü + token'lar | `crates/kaje-app/ui/theme.slint` (global `Tokens`: renk açık/koyu, boşluk ölçeği, yazı boyutları, köşe yarıçapı, gölge), `docs/DESIGN.md` | shadcn sadeliği; kurumsal; kontrast WCAG AA (metin ≥ 4.5:1 — ölçüm tablosu DESIGN.md'de); Türkçe karakterli font Windows'ta mevcut (Segoe UI) ve mac yedeği; ekran görüntüsü + eleştiri | Neon | 0.1 | Faz 1/2 ile |
| 3.2 | Temel bileşenler | `ui/components/*.slint`: Button (primary/secondary/ghost/danger), Input, Card, Badge/Chip, Toast, Modal, Tabs/SideNav, EmptyState, ListRow | Her bileşen bir "galeri" sayfasında; klavye odağı görünür; ekran görüntüsü açık/koyu | Neon | 3.1 | Faz 1/2 ile |
| 3.3 | Uygulama kabuğu | `ui/app.slint`, `kaje-app/src/main.rs`, `src/state.rs` | Sol gezinme: Sıralama · KJ Arama · Depo · Bülten Planı · Ayarlar; üst şerit: saat + **beklenen bülten** göstergesi (core'dan); arka plan iş parçacığı + UI'ya güvenli geri çağrı deseni (Slint `invoke_from_event_loop` — doğrulanmalı) tek yerde; log dosyası (`tracing` + dosya yazıcı — doğrulanmalı) | GPT (Rust), Neon (.slint) — dosyalar ayrık | 3.2, 2.2 | — |

## Faz 4 — Sıralama ekranı

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 4.1 | Oturum modeli (UI'sız) | `kaje-core/src/session.rs` | `RankingSession`: haber dosyaları, sıralama, eşleşmeler, manuel girişler (D9), seçili satır, rapor sayıları (Haber/Aktarılan/Eksik/Boş), "sadece eksikler" filtresi, panel araması (`normalizeSearchText`). Saf Rust, birim testli; `load_news(paths)`, `load_ranking(path, now)` (kapıdan geçer, ret = hata), `assign_manual(row, pairs)` (port-notes §5.3 kuralları ve mesajları birebir), `pick_suggestion(row, item)` (kural 6) | Opus | Faz 1, 2.5 | 4.2 ile |
| 4.2 | 4 sütun ekranı | `ui/pages/ranking.slint` | Haber → KJ Blokları → Sıralama → XML; sütun ↔ sütun vurgulama ve ↑/↓ gezinme; **ortak kelime vurgusu** (D11); eşleşme kalitesi rozetleri (tam/gözden geçir/düşük/eksik/manuel); eksik satırda **en yakın öneriler** + "Bütün KJ'ler" butonu (D10); ret mesajı belirgin ve engelleyici (diyalog); ekran görüntüleri: boş durum, dolu, eksikli, ret | Neon | 3.3 | 4.1 ile |
| 4.3 | Bağlama + dosya çıktısı | `kaje-app/src/pages/ranking.rs` | Dosya seçici (`rfd` — doğrulanmalı) + sürükle-bırak (Slint desteği doğrulanmalı); XML ayardaki dosyaya **atomik** yazılır (aynı klasörde geçici dosya + rename; hata → Türkçe toast + log); kopyala (`arboard` — doğrulanmalı); manuel KJ modalı; 04 Şubat örneğiyle uçtan uca: saat 12:32 simülasyonunda dosya adı `13 SIRALAMA.docx` olan kopya kabul, `16 SIRALAMA.docx` ret | GPT | 4.1, 4.2 | — |

## Faz 5 — Depo (yerel + UNC ortak alan)

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 5.1 | Depo modeli + şablon | `kaje-core/src/repo/{mod,template}.rs` | Kökler: yerel yol ve `\\sunucu\paylasim` (UNC; `std::path` ile `\\?\UNC\` öneki dikkat); şablon `{yıl}/{ay}/{gün}/{bülten}` + `{tür}` (KJ/Haber/Tasarım); geçersiz karakter (`<>:"/\|?*`, sondaki nokta/boşluk, `CON` vb.) temizliği; testler mac'te sahte kök ile | GPT | 0.1 | Faz 3 Neon ile |
| 5.2 | Çöp kutusu | `repo/trash.rs` | Uygulama düzeyinde `.kaje-cop/` (her kökte) + meta (`orijinal yol, silen, zaman`); geri al; çakışan adla geri yüklemede yeni ad. Gerekçe: Windows Geri Dönüşüm Kutusu ağ paylaşımında çalışmaz (doğrulanmalı) → yerel ve UNC aynı davranış. Silme onay diyaloğu UI'da | GPT | 5.1 | 5.3 ile değil (aynı ajan) |
| 5.3 | Düzenleme kilidi | `repo/lock.rs` + `kaje-platform` (kullanıcı adı) | Kilit dosyası `.<ad>.kaje-lock` (JSON: kullanıcı, makine, zaman, yenileme); 2 dk yenileme, 10 dk bayat (ayarlanabilir); Word'ün `~$` sahip dosyası varsa "Şu anda birisi düzenliyor" (sahip adı okunabiliyorsa ad — biçim doğrulanmalı); kilit **asla** sıralamayı engellemez (test: kilitli dosya sıralama kapısından geçer) | Opus | 5.1 | 5.2 ile |
| 5.4 | Platform işleri | `kaje-platform/src/{word,open,user}.rs` | Windows: "Word'de aç" (`ShellExecute`/`open` crate — doğrulanmalı), Word COM ile `.doc→.docx` (`windows` crate COM veya PowerShell otomasyonu — ikisi değerlendirilir, doğrulanmalı), kullanıcı adı. mac yedeği: `open`, `textutil -convert docx`. CI'da Word yok → COM testleri `#[ignore]` + manuel test listesi | GPT | 0.1 | Faz 4 Neon ile |
| 5.5 | Depo ekranı | `ui/pages/repo.slint`, `src/pages/repo.rs` | Ağaç + liste; ekle (dosya/klasör), yeniden adlandır, sil→çöp, geri al; KJ/haber dosyası için metin ve KJ satırı düzenleme (DOCX'e yazma kapsamı Q14), "Word'de aç"; önizleme yalnız PDF + görseller (`image` crate; PDF için `pdfium-render` veya Windows yerleşik önizleme — doğrulanmalı, Q15); ağ erişilemez → zaman aşımı + açık mesaj; tarama arka planda | Neon (.slint) + GPT (Rust) | 5.1–5.4 | — |

## Faz 6 — KJ indeksi + Arama sayfası

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 6.1 | KJ ayrıştırıcıları | `kaje-core/src/search/parse.rs` | 4 düzen (port-notes §3.7): `KJ: ÜST - ALT` (legacy `splitKJ`), başlık + `KJ: metin`, `ÜST_KJ:`/`ALT_KJ:`, `BAŞLIK:`/`ALT_KJ:`; `.txt` (UTF-8, BOM, CP1254 yedeği — `encoding_rs` doğrulanmalı). Kabul: 7 örnek DOCX'in her biri için beklenen (üst, alt) çift sayısı elle sayılıp testte | Opus | 1.2 | 5.x GPT ile |
| 6.2 | İndeks | `search/index.rs` | Bellek içi; normalize (Türkçe katlama) metin üzerinde alt dize + token önek araması; önbellek dosyası (yol, boyut, mtime anahtarlı; `serde` + `bincode`/JSON — doğrulanmalı); artımlı yeniden tarama arka planda; `notify` ağ paylaşımında güvenilmez → periyodik tarama + elle "Yenile". Kabul: 10.000 KJ'lik sentetik veride sorgu < 20 ms (bench), 1.000 dosyalık ilk tarama ilerleme gösterir. `tantivy` gerekmez (depo boyutu Q16'ya göre yeniden değerlendirilir) | Opus | 6.1, 5.1 | 5.5 GPT ile |
| 6.3 | Arama sayfası | `ui/pages/search.slint`, `src/pages/search.rs` | Yazdıkça arama (debounce ~100 ms), eşleşen kısım vurgulu; tek tıkla ÜST / ALT / ikisi kopyalanır; kaynak dosyaya git; `.doc` dosyaları 5.4 ile dönüştürülüp indekslenir | Neon + GPT | 6.2 | — |

## Faz 7 — Ayarlar

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 7.1 | Yapılandırma | `kaje-core/src/config.rs` | `%APPDATA%/KajeDesktop/config.toml` (mac: `~/Library/Application Support/KajeDesktop/`; `directories` crate — doğrulanmalı); `version` alanı + göç fonksiyonu; bozuk dosya → yedekle + varsayılan + uyarı; atomik yazma | GPT | 2.1, 5.1 | 7.2 ile |
| 7.2 | Ayarlar + Bülten Planı ekranları | `ui/pages/settings.slint`, `ui/pages/schedule.slint` | Depo kökleri, klasör şablonu (canlı örnek yol), XML çıktı dosyası, XML `type`, etiket harf biçimi (Q1), tema; haftalık plan tablosu (7 gün), tarih istisnaları, alias düzenleme, dolgu kelimeleri; geçersiz girişte satır içi hata | Neon + GPT | 7.1, 3.2 | 7.1 ile |
| 7.3 | Hakkında + lisanslar | `ui/pages/about.slint` | Slint royalty-free lisansının istediği atıf (şart **doğrulanmalı**: `AboutSlint` bileşeni / rozet), üçüncü taraf lisans listesi (`cargo-about` veya `cargo-deny` — doğrulanmalı) | Basit | 3.3 | herhangi |

## Faz 8 — Windows paketleme

| ID | Görev | Hedef | Kabul ölçütü | Ajan | Bağımlılık | Paralel |
|---|---|---|---|---|---|---|
| 8.1 | Kurulum paketi | `packaging/windows/`, CI işi | MSI (`cargo-wix` + WiX) veya `cargo-packager` / Inno Setup — biri seçilir (doğrulanmalı); simge, sürüm bilgisi (`winres`/`embed-resource` — doğrulanmalı), konsol penceresi yok (`windows_subsystem = "windows"`); temiz Windows VM'de kur → çalıştır → kaldır, ayarlar korunur | GPT | Faz 4 | — |
| 8.2 | İmzalama + güncelleme | — | Kod imzalama sertifikası var mı (Q17); yoksa SmartScreen uyarısı belgelenir | Basit | 8.1 | — |
| 8.3 | Saha testi | `docs/test-plan-windows.md` | Gerçek ağ paylaşımında iki kullanıcı: kilit adı görünür, çöp kutusu geri alır, sıralama kilitten etkilenmez, XML grafik sisteminin okuduğu yere yazılır | Müdür + kullanıcı | 8.1 | — |

---

## Golden test stratejisi

**İlke:** referans, güncel `legacy/web/assets/kaje.js`'in **değiştirilmeden** Node'da çalıştırılmasıdır. `samples/pdf/yanlis-cikti.xml` **referans değildir** (eski/yanlış çıktı; port-notes §8) — yalnız "bu hatalar tekrarlanmasın" negatif testi için kullanılır (ör. `<no>` haber sırasını değil sıralama sırasını izler; `<bulletin>` duvar saati değildir).

**Harness (görev 0.3):**
1. `tools/golden-harness/` içinde `npm install mammoth@1.4.2 jsdom` (mammoth sürümü kaje.html satır 391 ile aynı; jsdom sürümü doğrulanmalı; **indirme için kullanıcı onayı**). Alternatif DOM: `linkedom` (doğrulanmalı).
2. `kaje.html`'i jsdom'a yükle; CDN script'lerini yükleme, yerine global sahteler koy: `mammoth` = npm paketi, `pdfjsLib` = boş nesne (`GlobalWorkerOptions` ile), `lucide` = yok, `navigator.clipboard` = kaydedici, `requestAnimationFrame`, sabit `Date` (ör. 2026-02-04T12:32:00+03:00) ve sabit `crypto.getRandomValues`.
3. **jsdom `innerText` uygulamaz** → `HTMLElement.prototype.innerText` getter'ını `textContent`'e yönlendir. Bu, tarayıcıda DOM'a takılmamış öğedeki davranışla aynıdır (kaje.js `tempDiv` takılmamış). Panel4 kopyalama metni DOM render'ına bağlı olduğundan XML **yapısal** karşılaştırılır.
4. `kaje.js` metnini `window.eval` ile aynı realm'de çalıştır (script içi `let` globalleri `window.eval("panel1Headlines")` ile okunur). Dosya kopyalanmaz, değiştirilmez.
5. `File` benzeri nesne (`name`, `arrayBuffer()`) ile `loadPanel1([...])` ve `loadPanel3(file)` çağır; `await` + `setTimeout` boşaltma; çoklu dosyada D5'i taklit etmek için dosyaları **tek tek sırayla** yükleyip blokları birleştiren ayrı bir mod.
6. JSON'a yaz (anahtarlar sıralı, girintili): `mammoth_lines` (p/li/hN metni + `has_strong` + etiket), `blocks` (`headline, matchHeadline, kjBlock, source`), `empty_kj_warnings`, `panel3.raw_lines/news_lines/orders/display_rows`, `matches` (`itemIndex, score, exactMatch, reused`), `verification` (status), `xml.header` (id/tarih maskeli), `xml.items` (`no, üst, alt`), `missing_indices`, `empty_alt_indices`. Ayrıca `text_cases.json`: örnek DOCX'lerdeki her satır için `normalizeText`, `tokenizeForMatch`, `splitKJ` çıktıları (1.1 için).
7. Çıktılar `crates/kaje-core/tests/golden/` altına commit edilir; Rust testleri Node'a bağımlı değildir (CI'da Node gerekmez). Harness yalnız legacy davranışını yeniden üretmek gerektiğinde çalıştırılır.

**Kapsam:** `04 ŞUBAT` + `04-SUBAT-SIRALAMA` (tek gerçek çift); `05 ŞUBAT` (yalnız çıkarma); 4 program dosyası (çıkarma — legacy'nin ne ürettiğini kayıt altına almak için); 1.6 sentetik fixture'ları. Gerçek sıralama örneği tek olduğu için **kullanıcıdan daha fazla gerçek çift** istenir (Q18).

**Bilinçli değişikliklerin testi:** D1, D3, D5, D8, D9, D10 golden'dan **sapar**; bu testler golden'ı değil port-notes'taki yeni kuralı doğrular ve test adında `degisiklik_D#` geçer.

## Crate önerileri (hepsi **doğrulanmalı**: varlık, sürüm, bakım, lisans, API)
| Amaç | Öneri | Not |
|---|---|---|
| Arayüz | `slint`, `slint-build` | ADR-0001; lisans atfı şartı kontrol |
| DOCX | `zip` + `quick-xml` | Kendi okuyucumuz; `docx-rs` biçim/okuma ihtiyacı için yeterli mi diye bakılabilir ama mammoth paritesi için elle okuma öneriliyor |
| Regex | `regex` | Unicode varsayılanı → `[0-9]`, `(?-u:\b)` |
| Unicode | `unicode-normalization` | NFC |
| Kod sayfası | `codepage-437` / `oem_cp` | CP857 ve Mac Roman desteği **belirsiz**; yoksa 128 girdilik tabloları elle yazmak (tablolar port-notes §9 + Python ile üretilip test verisi yapılabilir). `encoding_rs` CP437/CP857 içermiyor olabilir — doğrulanmalı |
| Zaman | `chrono` veya `jiff` | Yerel saat dilimi |
| Serileştirme | `serde`, `toml`, `serde_json` | |
| Hata/log | `thiserror`, `anyhow` (yalnız app), `tracing`, `tracing-subscriber`, `tracing-appender` | |
| Dosya diyaloğu / pano | `rfd`, `arboard` | |
| Platform | `windows` (COM, ShellExecute), `directories`, `open` | |
| İzleme | `notify` | SMB'de güvenilmez; yalnız yerel kökte |
| Görsel önizleme | `image`; PDF: `pdfium-render` (pdfium DLL dağıtımı gerekir) | Q15 |
| Test | `pretty_assertions`, `proptest`, `insta` (isteğe bağlı) | |
| Paketleme | `cargo-wix` / `cargo-packager`, `embed-resource` | |

## Riskler (öncelik sırası)
1. mammoth paritesi (kalınlık stil kaynaklı mı, `w:br`, liste numarası, metin kutusu) → 1.2 kabulü harness'e bağlı.
2. Türkçe küçük harf + regex Unicode farkları → 1.1 fonksiyon düzeyi golden.
3. Dosya adı tanımada yanlış kabul (ör. tarihteki 13'ü bülten sanmak) → RET kuralı yanlış dosyayı kabul ederse yayın hatası; testler yanlış-kabul odaklı.
4. Ağ paylaşımı (kilit, çöp kutusu, izleme, zaman aşımı) → saha testi 8.3.
5. Tek gerçek sıralama örneği → Q18.

---

## Kullanıcıya sorulacaklar
1. **XML etiketleri:** grafik sistemi `<news>/<no>` (güncel kaje.js) mi, `<NEWS>/<NO>` (yanlis-cikti.xml) mı bekliyor? (Q1)
2. `<bulletin>` alanı `13:00:00` mı `13:00` mı olmalı? `<date>` bültenin yerel tarihi olsun mu? (Q2)
3. Sıralamada aynı başlık iki kez geçerse aynı KJ'ler ikinci satıra da yazılsın mı? (Eski kod yazıyor; AGENTS kural 6 yasaklıyor.) (Q3)
4. Eşleşme önerilerinden başka satıra atanmış bir blok seçilirse: engellensin mi, eski satırdan alınıp buraya mı taşınsın? (Q4)
5. XML `<id>`: uygulama açıldığında bir kez mi, her XML'de yeni mi? Grafik sistemi bu alanı kullanıyor mu? (Q5)
6. Sıralama dosyası Word numaralı listesiyse ve arada boş madde varsa, `<no>` Word'de görünen numara mı olmalı? (Q6)
7. `yanlis-cikti.xml` tam olarak neden yanlıştı? (Hipotez: numaralar sıralama yerine haber dosyası sırasını izliyor.) (Q7)
8. Manuel girilen KJ'ler haber dosyası yeniden yüklenince korunsun mu? (Q8)
9. Yazdır ve "Word olarak kaydet" butonları yeni uygulamada gerekli mi? (Q9)
10. DSF dosyası için "iki taraflı tarama" ne demekti; gerçekten bir davranış bekleniyor mu? (Q10)
11. **Eski kaje.js'te açık duran Gemini API anahtarı iptal edildi mi?** (Q11 — güvenlik, öncelikli)
12. Bitiş saatinde tam sınır: 12:25:00'da beklenen hâlâ 12 mi, yoksa 13 mü? (Q12)
13. `04-SUBAT-SIRALAMA.docx` gibi bülten bilgisi olmayan adlar gerçekte kullanılıyor mu? (Yeni kurala göre reddedilir.) (Q13)
14. Depoda KJ/haber dosyası uygulama içinden düzenlenince DOCX'e geri yazılsın mı (biçim kaybı riski), yoksa yalnız "Word'de aç" mı? (Q14)
15. PDF önizleme için ek bir DLL (pdfium) dağıtmak kabul mü? (Q15)
16. Deponun yaklaşık büyüklüğü (dosya sayısı, toplam boyut, `.doc` oranı)? (Q16)
17. Windows kod imzalama sertifikası var mı? Kurulum yönetici yetkisiyle mi yapılacak? (Q17)
18. Daha fazla **gerçek haber + sıralama çifti** ve bunların **doğru** XML çıktıları verilebilir mi (her bülten türünden en az bir tane)? (Q18)
19. Golden harness için `npm install mammoth@1.4.2 jsdom` (internetten paket indirme) onaylanıyor mu?
20. XML çıktı dosyasının Windows'taki yolu ve kodlaması (UTF-8 BOM'lu/BOM'suz, LF/CRLF) — grafik sistemi neyi okuyor?
21. Örnek program dosyaları (DÜNYA AJANDASI, HAFTA BAŞI, REHBER'DE GÜNDEM) KJ Arama indeksine mi giriyor, sıralamaya mı?
