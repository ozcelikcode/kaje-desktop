# 002 — Golden harness raporu

Tarih: 2026-12-09 · Ajan: Claude Opus 5.5 (Claude Code alt ajanı)

## Değişen / oluşan dosyalar
- `tools/golden-harness/package.json` (type: module, sabit sürümler, `engines.node` = jsdom ile aynı)
- `tools/golden-harness/package-lock.json`
- `tools/golden-harness/.gitignore` (`node_modules/`)
- `tools/golden-harness/run.mjs` (kullanım dosya başında yorumda)
- `crates/kaje-core/tests/golden/` altında 8 JSON: `04-subat-haber.json`, `04-subat-siralama-esleme.json`, `05-subat-haber.json`, `dunya-ajandasi-kjler.json`, `hafta-basi-13-07-2026.json`, `rehberde-gundem-03-07-2026.json`, `rehberde-gundem-17-07-2026.json`, `text_cases.json`
- Bu rapor.

Dokunulmayanlar: `legacy/**`, `samples/**`, `memory-bank/**`, `Cargo.toml`, `crates/**` (golden klasörü hariç). git ile durum değiştiren komut çalıştırılmadı.
Not: AGENTS kural 8 (`progress.md` güncelle) brief'in "memory-bank'e dokunma" yasağıyla çelişiyor; brief'e uyuldu, güncellemeyi müdür yapmalı.

## Bağımlılıklar (npm'de bu adla var olduğu doğrulandı, sabitlendi)
| Paket | Sürüm | Neden |
|---|---|---|
| `mammoth` | 1.4.2 | kaje.html satır 391'deki CDN sürümüyle aynı; DOCX→HTML paritesi için şart |
| `jsdom` | 31.0.1 | `npm view jsdom version` = 31.0.1 (güncel kararlı, 2026-11-13); kaje.js'in DOM'u için |

`npm audit`: 5 bulgu (jszip ≤3.7.1, lodash, underscore — hepsi mammoth 1.4.2'nin eski geçişli bağımlılıkları). Harness yalnız depodaki örnek dosyaları yerelde okur, ağ/kullanıcı girdisi yok; mammoth sürümü parite için bilerek eski. Düzeltme (`audit fix --force`) mammoth sürümünü değiştireceği için yapılmadı.

## Uygulama notları (plan.md adımlarından sapmalar — JSON sözleşmesi değişmedi)
1. **`window.eval` yerine `vm.Script(...).runInContext(dom.getInternalVMContext())`** (`runScripts: "outside-only"`). Neden: dolaylı `eval` içindeki üst düzey `let`/`const` bildirimleri o eval'e özel kalır; sonraki `window.eval("panel1Headlines")` ReferenceError verir. Klasik script olarak çalıştırınca `let` globalleri ortak global sözcük ortamına girer ve okunabilir. Dosya yine kopyalanmadan/değiştirilmeden okunuyor (jsdom README'deki `getInternalVMContext` örneği, context7 ile kontrol edildi).
2. mammoth sahtesi: Node sürümü `{arrayBuffer}` desteklemiyor (`lib/unzip.js` yalnız `path|buffer|file`). Sahte `convertToHtml({arrayBuffer})` → `convertToHtml({buffer})` çevirir; tarayıcı sürümüyle aynı `zipfile.openArrayBuffer` yoluna gider.
3. Sabit ortam: `TZ=Europe/Istanbul`, argümansız `new Date()`/`Date.now()` = 2026-02-04T12:32:00+03:00 (pencere realm'inde `Date` alt sınıfı), `crypto.getRandomValues` sabit doldurur, `innerText` → `textContent`, `scrollIntoView` boş, `navigator.clipboard` kaydedici, `pdfjsLib = {GlobalWorkerOptions:{}}`, `lucide` yok. CDN script'leri yüklenmez (`resources` varsayılan).
4. Ağ: `fetch`, `XMLHttpRequest`, `WebSocket`, `EventSource` sahte — çağrılırsa kaydedilir ve hata atar. Gemini fonksiyonları tanımlanır ama hiç çağrılmaz.
5. Hata yolu: her örnek ayrı jsdom penceresinde; legacy `console.error` / `jsdomError` / harness hatası → JSON'a `error: {name, code, message}`, çıkış kodu 1. (kaje.js `loadPanel1/loadPanel3` hataları kendi içinde yutup `console.error` yazdığı için virtual console dinleniyor.)
6. `empty_kj_warnings` global bir değişken değil (yerel `emptyKJWarnings`); kaje.js'in `⚠️ Boş KJ tespit edildi: "<başlık>" - "<kj>"` uyarısından ayrıştırılıyor.

## JSON alanları
Her örnek: `source_file`, `news_file`, `ranking_file`, `mode` (`full`/`extract`), `mammoth_lines` (`tag, text, has_strong`), `blocks` (`headline, matchHeadline, kjBlock, source`), `empty_kj_warnings`, `empty_alt_indices`, `panel3` (`raw_lines, news_lines, orders, display_rows`), `ranking_mammoth_lines`, `matches` (`itemIndex, score, exactMatch, reused, text` veya `null`), `verification` (`state, text, rows[index, header, matchScore, matchMethod, status]`), `xml` (`header{id:"<masked>", date, type, bulletin}`, `footer`, `items[row, no, üst, alt]` — değerler XML'deki kaçışlı metin), `missing_indices`, `error`, `harness` (legacy sha256'ları, sürümler, sabit saat, `network_calls`). Yalnız-çıkarma örneklerinde `panel3/matches/verification/xml/missing_indices = null`.
`text_cases.json`: 7 örneğin dolu, tekil (trim) satırları için `input, normalizeText, tokenizeForMatch, splitKJ` — **567 girdi** (1.1'in ≥200 şartını karşılar).

## Kabul kriterleri
| # | Kriter | Sonuç | Kanıt |
|---|---|---|---|
| 1 | `run.mjs` sıfır çıkış, 7 JSON + `text_cases.json` | **PASS** | `node tools/golden-harness/run.mjs; echo "exit=$?"` → 7 satır `ok …`, `ok text_cases: 567 girdi`, `exit=0` (iki çalıştırmada da) |
| 2 | İki çalıştırma bayt-aynı | **PASS** | `diff run1.txt run2.txt && echo IDENTICAL` → `IDENTICAL` (shasum listesi aşağıda) |
| 3 | `legacy/` değişmedi | **PASS** | Öncesi = sonrası: `063359a3…eb88 kaje.js`, `9e39120e…95be kaje.html` → `LEGACY_UNCHANGED`. Harness ayrıca kendi içinde başta/sonda hash karşılaştırıyor. |
| 4 | 04 Şubat çiftinde `xml.items` dolu, `matches` ~23 | **PASS** | `ok 04-subat-siralama-esleme: bloklar=23, xml.items=64, eksik=0`; 23 sıralama satırının 23'ü eşleşti (20 tam, 3 bulanık) |
| 5 | Ağ isteği yok | **PASS** | Konsol: `ağ çağrısı (fetch/XHR/WebSocket/EventSource sahtesi): 0`; 7 örnek JSON'unun her birinde `"network_calls": 0` (`grep -c` → 1/dosya) |

shasum -a 256 (her iki çalıştırmada aynı):
```
324721d5131eec9e4cec87308e2fccb2060165fc60533dc3880bb1bb69e7c73e  04-subat-haber.json
706751015598b41321013bc83ea790ac335feb4376cc9c44003ba86408be63b1  04-subat-siralama-esleme.json
38345e946dc23cbff84dc5088b677551c0af9252a705f3881fe0d05da0a6a65a  05-subat-haber.json
9af5d17d0c02e0592f0b4a28b81667d35601b70c8b7630112022565abdf03d7b  dunya-ajandasi-kjler.json
8f706f93c0a6d412b5c66fcf0d3f601727b05ff9cdbeb5336f741d4cffdeca57  hafta-basi-13-07-2026.json
73343013600e1f1ce9eb2f0f03ae502514d781b31f08f9ee0a93200fd09e58fc  rehberde-gundem-03-07-2026.json
5b10ecb57dd387000bf18d7ae8ffdf1e939d19a09aba2c2132d79f06cb3ca04a  rehberde-gundem-17-07-2026.json
f07c131fdf8543a669474b8ab94241a6ee5ded958c98f6a20ce6a62c3cf83f80  text_cases.json
```

## Örnek özeti
| Örnek | mammoth satır | blok | KJ | boş KJ uyarısı | Not |
|---|---|---|---|---|---|
| 04 ŞUBAT (haber) | 406 `p` (158 kalın) | 23 | 64 | 0 | |
| 04-SUBAT-SIRALAMA | 23 `li` | — | — | — | Word numaralı liste; sıra no = konum 1–23 |
| 05 ŞUBAT | 119 `p` | 7 | 17 | 0 | |
| DÜNYA AJANDASI KJ'LER | 21 `p` | 3 | 18 | 0 | farklı düzen (port-notes §3.7) |
| HAFTA BAŞI 13.07 | 25 `p` | **0** | 0 | 0 | legacy hiç blok çıkarmıyor (§3.7 ile tutarlı) |
| REHBER'DE GÜNDEM 03.07 | 29 `p` | 6 | 23 | 0 | |
| REHBER'DE GÜNDEM 17.07 | 31 `p` | **0** | 0 | 0 | legacy hiç blok çıkarmıyor |

Hiçbir örnekte `h1..h6` yok → mammoth'un stil adından başlık üretmesi bu örneklerle test edilemedi.

## Gözlemler — 04 Şubat çifti (legacy çıktısı)
- **(a) Aynı başlık tekrarında yeniden kullanma:** **Olmadı.** 23 eşleşmenin hiçbirinde `reused: true` yok; sıralamada tekrar eden başlık yok.
- **(b) Eksik eşleşme sayısı:** **0** (`missing_indices: []`). 23/23 satır eşleşti: 20 tam, 3 bulanık — satır 1 `EGE'DE GÖÇMEN FACİASI OLDU` (0.75), satır 2 `FAS’TA SEL FELAKETİ FELAKET YARATTI` (0.667), satır 6 `İŞGALCİLERDEN BİR İTİRAF DAHA` → `İŞGALCİDEN…` (0.333). Doğrulama durumu: `is-warning`, "20 tam · 3 gözden geçirilmeli". 23 bloğun hepsi kullanıldı.
- **(c) Boş ALT_KJ sayısı:** **0.** `empty_alt_indices: []`, `empty_kj_warnings: []`; 64 KJ satırının 64'ü de XML'e girdi (ayraçsız/ALT'sız satır yok).
- **(d) productContext kurallarına göre DOĞRU çıktının legacy'den farklı olacağı yerler** (legacy XML'in kanonik satır numaralarıyla: 1 `<?xml…>`, 2 `<bulletin>`, 3 `<id>`, 4 `<date>`, 5 `<type>`, 6 `<bulletin>saat</bulletin>`):
  1. **Satır 6 `<bulletin>12:32:00</bulletin>`** — legacy üretim anının saatini yazıyor. Doğrusu bültenin başlangıç saati (`HH:MM:SS`). Dosya adı `04-SUBAT-SIRALAMA` bülten içermiyor → değer **müdür kararı gerekir**: 12:32'de beklenen bülten 13 → `13:00:00` mı, yoksa "tanınamadı" durumunda ne yazılacağı mı (productContext §2 yalnız "bilgi verilir" diyor, XML değerini söylemiyor).
  2. **KJ büyük harf:** Fark **yok** — 64 öğenin hiçbirinde `toLocaleUpperCase('tr-TR')` ile değişen karakter yok.
  3. **Tekrar tek kez:** Fark **yok** (tekrar yok).
  4. Satır 4 `<date>2026-02-04</date>`: sabit saatte aynı; ancak legacy UTC tarihi kullanıyor (00:00–03:00 TR arasında bir önceki gün çıkar). Bu örnekte fark yok.
  5. Satır 3 `<id>`: rastgele, kural dışı; maskelendi.
  6. Etiket harfi (`<news>/<no>` vs `<NEWS>/<NO>`) ayara bağlı; varsayılan legacy ile aynıysa fark yok.
- **Ek gözlem (kural ihlali değil, içerik):** `<no>2` (FAS) altında Japonya kar haberi KJ'si de var (`JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU | ÜLKEDE REKOR…`). Kaynak DOCX'te FAS'tan sonra `***`/Japonya başlığı yok; port-notes §8 ile tutarlı. Doğru beklenen XML'de bu öğenin kalıp kalmayacağına müdür karar vermeli.

## Açık riskler / atlananlar
- **Çoklu haber dosyası modu (plan adım 5, D5 taklidi) yazılmadı:** örneklerde çoklu dosya senaryosu yok (YAGNI). Gerektiğinde `runSample`'a eklenebilir.
- **`source_file` / `blocks[].source` NFD:** macOS diskindeki ad olduğu gibi yazıldı (`04 ûUBAT 2026.docx`, `û` = `u`+U+0302). Başka makinede/checkout'ta ad NFC gelirse bu alanların baytları değişir. Rust testleri bu alanı karşılaştırmadan önce NFC'ye çevirmeli ya da müdür harness'te NFC'ye normalleştirmeyi seçmeli.
- **Hata yolu (exit 1 + `error` alanı) çalıştırılarak doğrulanmadı** — örnekleri bozmak yasak olduğundan negatif senaryo üretilmedi; kod incelemesiyle sınırlı. NOT VERIFIED.
- `orphan` (blok dışı) KJ uyarıları ve `⚠️ Eksik *** ayracı kurtarıldı` olayları JSON'a yazılmadı (sözleşmede yok); 1.3 için gerekirse eklenebilir.
- `toLocaleLowerCase('tr-TR')` Node'un ICU'suna bağlı (Node v26.13.1 ile üretildi; `harness`'e Node sürümü yazılmadı ki çıktı makineye göre değişmesin).
- npm audit bulguları (yukarıda) — kabul edilen risk, yalnız geliştirme aracı.

## Çalıştırılan komutlar
```
npm view jsdom version time.modified engines        → 31.0.1, 2026-11-13, node ^22.22.2 || ^24.15.0 || >=26
npm view mammoth@1.4.2 version dependencies        → 1.4.2
cd tools/golden-harness && npm install --save-exact mammoth@1.4.2 jsdom@31.0.1   → added 44 packages
shasum -a 256 legacy/web/assets/kaje.js legacy/web/kaje.html   (öncesi)
node tools/golden-harness/run.mjs   (1. çalıştırma) → exit=0
shasum -a 256 crates/kaje-core/tests/golden/*.json > run1.txt
node tools/golden-harness/run.mjs   (2. çalıştırma) → exit=0
shasum -a 256 crates/kaje-core/tests/golden/*.json > run2.txt ; diff → IDENTICAL
shasum -a 256 legacy/web/assets/kaje.js legacy/web/kaje.html   (sonrası) → LEGACY_UNCHANGED
```
