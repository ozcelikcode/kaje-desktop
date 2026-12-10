# Port Notes — kaje.js → kaje-core (Rust)

Tarih: 2026-12-09 · Yazan: planlama ajanı (Opus 5.5) · Kaynak: `legacy/web/assets/kaje.js` (2395 satır), `legacy/web/kaje.html` (398 satır)

Bu dosya taşımanın **anlam referansıdır**. Satır numaraları `kaje.js` içindir ve okunarak doğrulanmıştır.
Davranış değiştirilecekse önce "Bilinçli değişiklikler" bölümüne eklenir (AGENTS.md kural 3).

**Atlananlar (bilerek):**
- **Gemini/AI yazım kontrolü** — satır 1816–2290 (`GEMINI_API_KEY`/`GEMINI_API_URL` sabitleri 1817–1818, `openAICheckModal` 1824'ten `closeAICheckModal` 2282–2284'e ve buton bağlama 2286–2290). Taşınmaz (AGENTS kural 5). kaje.html'deki AI modalı (322–370) ve `aiCheckBtn` (299–305) da taşınmaz.
  - ⚠️ **Güvenlik:** satır 1817'de **gerçek bir Gemini API anahtarı düz metin** olarak duruyor ve `legacy/` bu repoya kopyalandı. Anahtar Google Cloud konsolundan iptal edilmeli/yenilenmeli (kullanıcıya soruldu, bkz. plan.md). Anahtar hiçbir yeni dosyaya kopyalanmaz.
- **PDF okuma** — `readPDFFile` satır 5–38 ve PDF.js worker ayarı satır 2. Taşınmaz (projectbrief: PDF yalnızca depoda önizleme).
- `gundem-siralama.html` — kapsam dışı.

---

## 0. Genel resim ve global durum

Eski uygulama tek sayfa, 4 panel: Panel1 Haber → Panel2 KJ Blokları → Panel3 Sıralama → Panel4 XML.
Global durum (satır 256–268):

| JS global | Anlamı | Rust karşılığı (öneri) |
|---|---|---|
| `panel2KJBlocks: string[][]` | Her haber bloğunun KJ satırları (ham, `KJ:` öneki atılmış) | `Vec<NewsBlock>` içinde `kj_lines` |
| `panel1Headlines: {headline, matchHeadline, kjBlock, source, rawText}[]` | Eşleştirmede kullanılan "haber öğeleri" | `NewsBlock { headline, match_headline, kj_lines, source, raw_text }` |
| `panel3Lines: string[]` | Sıralamadaki haber satırları (geçişler hariç) | `Ranking.news_lines` |
| `panel3DisplayRows` | Geçişler dahil görüntü satırları | `Ranking.display_rows` |
| `panel3LineOrders: string[]` | Her haber satırının görünen sıra no'su (string!) | `Ranking.orders: Vec<String>` |
| `panel3ResolvedMatches` | `resolvePanel3Matches` sonucu | `Vec<Option<Match>>` |
| `MIN_HEADLINE_MATCH_SCORE = 0.28` | Benzer eşleşme alt eşiği (satır 259) | `const MIN_HEADLINE_MATCH_SCORE: f64 = 0.28` |
| `isDSFIncluded` | DSF dosyası var mı (satır 262) | Gerek yok (bkz. §3.4) |
| `missingIndices`, `emptyAltKajeIndices`, `currentMissingIndex`, `currentEmptyIndex` | Rapor + gezinme (265–268) | UI durumu (`kaje-app`), sayımlar core'dan |
| `panel1LoadVersion`, `panel3LoadVersion` | Eski yüklemenin sonucunu at (yarış koruması) | Arka plan işinde "generation id" |
| `TEMPLATE_ID`, `TEMPLATE_TYPE`, `TEMPLATE_TIME_FMT` | XML başlık alanları (1689–1692) | `XmlHeader` + ayarlar |

Veri akışı: `loadPanel1` → `updatePanel2` → (sıralama varsa) `updatePanel4`; `loadPanel3` → `updatePanel4` → `scheduleAutomaticVerification` → `runAutomaticVerification`.

---

## 1. DOCX okuma — mammoth bağımlılığı (hedef: `kaje-core::docx`)

Eski kod DOCX'i doğrudan okumaz: `mammoth.convertToHtml({arrayBuffer})` (satır 343 ve 802; kaje.html satır 391'de **mammoth 1.4.2** CDN'den) ile HTML'e çevirir, sonra `p, li, h1..h6` düğümlerinin metnine bakar (satır 478 ve 1146). Rust'ta DOCX `zip` + XML ayrıştırıcı ile doğrudan okunacak; mammoth'un **gözlemlenebilir** etkileri birebir taklit edilmeli:

| mammoth davranışı | Eski koda etkisi | Rust okuyucuda yapılacak |
|---|---|---|
| Her `w:p` → `<p>`; stil adı "Heading N" → `<hN>`; numaralı/madde (`w:numPr`) → `<ol>/<ul><li>` | Seçici `p, li, h1..h6` hepsini aynı işler; `hN` "vurgulu" sayılır (satır 498) | `Paragraph.kind = Normal | Heading(n) | ListItem{num_id, ilvl} | TableCell` |
| **Liste numarası metne yazılmaz** | Sıralama DOCX'i Word numaralı listesiyse (`04-SUBAT-SIRALAMA.docx`: 23 paragrafın 23'ü `ListParagraph`+`numPr`) `^(\d+)[.\-]` tutmaz; sıra no = satır konumu (bkz. §4.2) | Numarayı **metne ekleme**. `numPr` bilgisini ayrıca sakla (ileride kullanılabilir). |
| Boş paragraflar atılır (`ignoreEmptyParagraphs` varsayılanı) | Boş numaralı liste öğesi kaybolur → sonraki sıra no'ları kayar | Boş (yalnız boşluk) paragrafı listeye koyma — eski kodda zaten `!trimmed` ile atlanıyor; sonuç aynı |
| Kalın run → `<strong>` | `isEmphasized = node.querySelector('strong, b')` — paragrafta **herhangi bir** kalın run yeterli | `Paragraph.has_bold_run`. `w:b` yoksa/`w:val` ∈ {0,false,off} ise kalın değil. **Doğrulanmalı:** mammoth stil kaynaklı (pStyle/rStyle) kalınlığı `<strong>` yapıyor mu? Harness ile ölçülecek. |
| Renk, vurgulama (highlight), altı çizili → **atılır** | Eski mantık renk kullanmaz | Okunur ve saklanır (yeni özellikler/arama için) ama legacy-uyumlu yol **kullanmaz** |
| `w:br` → `<br>`; metin `innerText`/`textContent` ile alınır | Ayrık (DOM'a takılmamış) öğede `innerText` = `textContent` → **`<br>` hiçbir karakter üretmez**, iki satır bitişir ("A<br>B" → "AB") | Parite için `w:br` → "" (boş). ⚠️ Bkz. Bilinçli değişiklik önerisi D7 |
| `w:tab` → `\t` | `\s` ile boşluğa dönüşür | `\t` üret |
| Tablolar → `table/tr/td/p` | Hücre paragrafları sırayla işlenir | Belge sırasında hücre paragraflarını da üret |
| Dipnot/sonnot sona `<ol><li><p>` olarak eklenir | `li` ve içindeki `p` **ikisi de** seçilir → metin iki kez işlenir | Dipnotları **okuma** (pratikte haber dosyalarında yok); fark golden'da çıkarsa not düş |
| Silinmiş izlenen değişiklik (`w:del`) atılır, eklenen (`w:ins`) alınır | — | `w:delText` atla, `w:ins` içeriğini al |
| Alan kodları: `w:instrText` atılır, sonuç metni kalır | — | Aynı |
| Köprü `<a>` metni korunur | URL satırları `isIgnoredMetadataLine` ile atlanır | Köprü metnini normal run gibi al |
| Metin kutusu (`w:txbxContent`), `mc:AlternateContent` | **Doğrulanmalı** (mammoth'un bunları okuyup okumadığı harness ile kontrol edilecek) | Harness sonucuna göre |

**Rust'ta gerekli biçim bilgisi (özet):** paragraf metni (run birleşimi), paragraf türü (Heading N / liste / tablo hücresi), "en az bir kalın run var mı", run bazında renk (`w:color`), altı çizili (`w:u`), vurgulama (`w:highlight`) — son üçü yalnız yeni özellikler için. Paragraf düzeyi stil adını çözmek için `word/styles.xml` okunmalı (stil kimliği ≠ stil adı; "Heading 1" / Türkçe Word'de "Başlık 1" kimliği farklı olabilir — **mammoth stil adına bakar, kimliğe değil; doğrulanmalı**).

Örnek dosyalarda gözlem (`04 ŞUBAT 2026.docx`, 406 dolu paragraf): `***` ayraçları, kırmızı+kalın başlık, kalın büyük harf spot, kırmızı "VTR", düz gövde, kırmızı+kalın `KJ:` satırları, URL'ler, kırmızı+vurgulu "OKUMA"/"GRAF:" satırları. Tablo yok.

---

## 2. Metin yardımcıları (hedef: `kaje-core::text` — systemPatterns'a eklenecek ortak modül)

### 2.1 `normalizeText(str)` — satır 860–869
Girdi: herhangi bir metin. Çıktı: eşleştirme için küçük harfli, noktalamasız metin. Sıra **önemli**:
1. `[\u2018\u2019\u201a\u201b´]` → `'`
2. `[\u201c\u201d\u201e]` → `"`
3. `[\u2013\u2014\u2212]` → `-`
4. `toLocaleLowerCase('tr-TR')`
5. `[^a-z0-9çğıöşüıİâêîôû\s-]` → ` ` (izin dışı her karakter boşluk; kesme işareti de!)
6. `[\s_-]+` → ` `
7. `trim()`

Sonuç: `EGE'DE` → `ege de` (kesme işareti ayrı token üretir; `de` stopword olduğu için düşer). `é, ä, ë, ß`, Arapça, Kiril → boşluk. Rakamlar korunur.

### 2.2 `normalizeHeadlineKey(text)` — 933–935
`normalizeText(text).replace(/\s+/g,' ').trim()` — pratikte `normalizeText` ile aynı (idempotent). Tam eşleşme anahtarı.

### 2.3 `MATCH_STOPWORDS` — 908–914 (birebir)
`ve, ile, da, de, ya, veya, ama, fakat, ancak, bir, bu, şu, o, olarak, için, gibi, mi, mı, mu, mü, çok, az, daha, en, ise, ki, haber, tur, turu`
Son üçü ("haber", "tur", "turu") legacy kararıdır: "Haber turu" gibi ayırt edici olmayan ifadeler zayıf eşleşmeyle başka bloğu tüketemesin (legacy systemPatterns "Matching Patterns").

### 2.4 `TURKISH_MATCH_SUFFIXES` + `stemTurkishMatchToken` — 916–931 (birebir, **sıra önemli**)
`larındaki, lerindeki, larından, lerinden, larında, lerinde, larının, lerinin, ların, lerin, ları, leri, lar, ler, ından, inden, undan, ünden`
Kural: listede **ilk** uyan ek, kalan gövde `>= 3` karakter ise kesilir; tek ek kesilir (`break`). Gerekçe: Türkçe çekim farkları ("HAC KESİN KAYITLARINDA" vs "KAYITLARI") eşleşsin (legacy progress.md).
Not: `-den/-dan`, `-de/-da`, `-ci` gibi ekler listede **yok** (ör. "İŞGALCİLERDEN" ≠ "İŞGALCİDEN" token düzeyinde; yine de 04 Şubat örneğinde Jaccard 1/3 ≥ 0.28 ile eşleşir). Liste genişletilmez (anlam korunur).

### 2.5 `tokenizeForMatch(text)` — 937–944
`normalizeText` → `split(' ')` → trim → `len > 1` ve stopword değil → stem → tekrar `len > 1` ve stopword değil. (Stem sonrası tekrar stopword kontrolü var.)

### 2.6 `jaccardSimilarity(a, b)` — 946–953
Token **kümeleri**; biri boşsa 0; `inter / (|A| + |B| - inter)`. `f64` bölme — JS ile bit-aynı sonuç verir (aynı tamsayılar, IEEE-754).

### 2.7 `splitKJ(text)` — 843–856
Girdi: KJ satırı. Çıktı: `{upper, lower}`.
- Önce `\s+` → ` ` ve trim.
- Ayraçlar **öncelik sırasıyla** denenir: `' — '`, `' – '`, `' - '`, `'—'`, `'–'`, `'-'`. İlk **bulunan ayraç türü** kazanır (metindeki konuma göre değil!). `indexOf(sep) > 0` şartı (baştaki tire sayılmaz).
- Bulunamazsa `{upper: s, lower: ''}`.
- Örnek: `KASR EL-KEBİR – ...` → `' – '` önce denendiği için doğru bölünür. `ATIF HOCA KABRİ BAŞINDA ANILDI- İSKİLİPLİ` → boşluklu ayraç yok, `'-'` ilk konumda bölünür.
- Kenar: boşluklu ayraç yok ve üst KJ içinde tire var (`F-15 ANLAŞMASI-...`) → yanlış yerden bölünür. Legacy davranışı; korunur.

### 2.8 `|` ayracı (satır 439–447, 711–719, 1312–1317)
Satırda `|` varsa `split('|')` ve **yalnız ilk iki parça** alınır (üçüncü ve sonrası atılır), trim. Yoksa `splitKJ`. Rust: `splitn` değil, `split('|')` sonrası `nth(0)`, `nth(1)` (3+ parçada ikinci parça ile üçüncüyü birleştirme!).

### 2.9 `escapeXmlText` — 878–883
Yalnız `&`→`&amp;`, `<`→`&lt;`, `>`→`&gt;` (sıra: önce `&`). Tırnaklar kaçırılmaz (metin düğümü için yeterli). `String(text || '')`.

### 2.10 `hasEmptyAltKaje(kjLine)` — 280–285
`/[-|]\s*$/` — yalnız ASCII tire ve `|`. (Çıkarım aşamasındaki boş KJ testi `/[-–—]\s*$/` ile **farklı**; bkz. §3.3.)

### 2.11 `normalizeSearchText` — 1748–1750
`toLocaleLowerCase('tr-TR')` + boşluk sadeleştirme + trim. Global panel araması için (§7).

### JS→Rust tuzakları (metin)
- **`toLocaleLowerCase('tr-TR')`**: `I→ı`, `İ→i`. Rust `str::to_lowercase()` locale bilmez: `I→i`, `İ→"i̇"` (i + U+0307). Çözüm: `tr_lower()` = önce `I→ı`, `İ→i` değiştir, sonra `to_lowercase()`. Sonuç: "UNICEF" → `unıcef`, "UNİCEF" → `unicef` — **ikisi eşleşmez**; legacy da böyle, korunur.
- **`toLowerCase()` (locale'siz)**: satır 542 (KJ tekrar anahtarı) ve 836 (`wordSimilarity`, ölü kod). Rust `to_lowercase()` ile aynı sonuç (İ→i̇ dahil).
- **NFD girdi**: tr-TR küçültmede `I + U+0307` → `i` özel kuralı var; Rust özel fonksiyonu bunu yapmaz. DOCX metni normalde NFC; yine de girişte **NFC normalizasyonu** yapılmalı (`unicode-normalization`). macOS dosya adları NFD'dir (bkz. §9).
- **`.length` UTF-16 birimidir.** Türkçe harfler BMP'de olduğu için `chars().count()` ile aynı; ama Rust `str::len()` **bayt** sayar ("Ş" = 2 bayt). Bütün eşikler (`> 15`, `> 5`, `> 3`, `> 1`, `>= 3`, oranlar) `chars().count()` ile yazılmalı. Emoji gibi BMP dışı karakterde fark doğar (önemsiz, not edilir).
- **`trim()` / `\s`**: JS `\s` ve `trim` U+FEFF'i (BOM) boşluk sayar; Rust `char::is_whitespace` ve regex `\s` saymaz. `js_trim()` / `js_ws` yardımcıları yazılmalı (U+FEFF dahil).
- **Regex `\d`, `\b`**: JS (u bayrağı yok) `\d` = `[0-9]`, `\b` ASCII kelime sınırı. Rust `regex` varsayılanı Unicode'dur → `[0-9]` yaz, `\b` için `(?-u:\b)` kullan.
- **`/i` bayrağı u'suz**: JS büyük/küçük karşılaştırmasında `i`↔`I` eşler ama `i`↔`İ` eşlemez. Rust `(?i)` Unicode basit katlama yapar; fark doğabilir (ör. `EDİTÖR` vs `editör`). Gerekirse karakter sınıflarını açık yaz.
- **Regex `.`** satır sonu (`\n`) eşlemez — Rust'ta da aynı (varsayılan `s` bayrağı kapalı). `w:br` → "" seçildiği için satır içi `\n` oluşmaz.
- **Lookbehind**: kaje.js'te (AI hariç) lookbehind **yok**; `regex` crate'in lookbehind desteklememesi sorun değil.
- **Set sırası**: JS `Set` ekleme sırasını korur; eşleştirme bundan etkilenir (§4.3). Rust'ta `HashSet` kullanılmaz; `Vec<bool>`/`BTreeSet` kullanılır.

---

## 3. Haber dosyası → KJ blokları (hedef: `kaje-core::extract`)

### 3.1 `loadPanel1(files)` — satır 307–628
Girdi: bir veya çok `.docx` (satır 1443–1444: `accept='.docx'`, `multiple`). Her seçim **öncekini tamamen değiştirir** (ekleme değil). Uzantı `.pdf`/`.docx` değilse hata.

Her dosya için düğüm döngüsü (478–570), her `p, li, h1..h6` için `text = innerText`, `trimmed = text.trim()`:

1. `!trimmed` → atla.
2. **Ayraç:** `text.includes("***")` (satırın **herhangi bir yerinde**) → açık blok varsa (`inBlock && currentHeadline`) `pushCurrentGroup()`; sonra `inBlock = true`, `headlineFound = false`; satırın geri kalanı **atılır** (`*** BAŞLIK` yazılırsa başlık kaybolur).
3. Hesaplananlar:
   - `upperRatio = count(/[A-ZÇĞİÖŞÜ0-9 ']/g) / trimmed.length` — sayılanlar: ASCII büyük harf, Türkçe büyük harfler, rakam, **boşluk**, düz kesme `'`. Sayılmayanlar: `’`, `“`, `…`, `,`, `.`, `:`, `!`, `?`, `-`, `Â` vb.
   - `isLikelyHeadline = trimmed.length > 15 && upperRatio > 0.70` (iki eşik de **kesin büyük**).
   - `isEmphasized = etiket hN || paragrafta kalın run`.
   - `kjPrefixMatch = /^k\s*j(?:(?:\s*:\s*)|\s+)(.+)$/i` — `KJ:`, `Kj :`, `k j: `, `KJ metin` kabul; `KJmetin` (ayraçsız) **ret**. Yakalanan grup `(.+)`.
   - `isIgnoredMetadataLine = /^(?:https?:\/\/|VTR\b|EDİTÖR\s*:)/i`.
4. **Eksik `***` kurtarma** (504–513): `!kjPrefixMatch && inBlock && headlineFound && currentGroup.length > 0 && !isIgnoredMetadataLine && isEmphasized && isLikelyHeadline` → `pushCurrentGroup()`, yeni blok bu satırı başlık alarak başlar, `currentBlockRawText = trimmed + '\n'`. Gerekçe: "KJ'leri tamamlanmış bloktan sonra gelen kalın büyük-harf başlık yeni haber sınırı" (legacy systemPatterns; 18 Ağustos bozuk kopyasıyla doğrulanmış: 26 haber, 57 KJ).
   - Dikkat: haberlerin **spot paragrafı** da kalın ve büyük harftir; ama KJ'lerden **önce** geldiği için (`currentGroup.length > 0` şartı) tetiklemez. KJ'lerden sonra kalın büyük harf bir satır gelirse yanlış bölünme olabilir.
5. `inBlock` ise `currentBlockRawText += trimmed + '\n'`.
6. **KJ satırı** (521–549): blok yoksa uyarı + atla. `line = match[1].trim()`.
   - `/[-–—]\s*$/` ile bitiyorsa → **boş KJ uyarısı**, satır **bloğa eklenmez**.
   - `line.length > 5` ise ve blok içi tekrar değilse eklenir. Tekrar anahtarı: `line.toLowerCase().replace(/\s+/g,' ').trim()` (locale'siz küçültme!). `≤ 5` karakterlik KJ sessizce atılır.
7. Metadata satırı → atla.
8. `!inBlock && isLikelyHeadline` → ilk haber, blok başlar (ilk haber için `***` gerekmez).
9. `inBlock && !headlineFound && isLikelyHeadline` → başlık budur. (Başlık bulunduktan sonra gelen başlık-benzeri satırlar, KJ yoksa, **yok sayılır**.)

Dosya sonunda açık blok `pushCurrentGroup()`.

### 3.2 `pushCurrentGroup()` — satır 376–476
- `validGroup` = boş olmayan KJ satırları. **Blok yalnız `validGroup.length > 0 && currentHeadline` ise kaydedilir.** → KJ'siz haber bloğu kaydedilmez; **başlığı bulunamayan bloğun KJ'leri sessizce kaybolur** (başlık ≤ 15 karakterse ve sonraki satırların hiçbiri başlık-benzeri değilse). Pratikte spot/gövde büyük harf olduğu için çoğu kez spot başlık olur.
- `matchHeadline = splitKJ(ilk KJ satırı).upper || currentHeadline`. ⚠️ Burada **`|` kontrolü yok**; ilk KJ `ÜST | ALT` ise `splitKJ` tire arar. Legacy davranışı; korunur.
- Kayıt: `{headline: currentHeadline.trim(), matchHeadline, kjBlock: [...validGroup], source: file.name, rawText}`.
- Sıfırlama: `currentGroup`, `currentHeadline`, `headlineFound=false`, `addedLines`, `currentBlockRawText`. `inBlock` **sıfırlanmaz**.

### 3.3 Boş KJ — iki farklı kavram (dikkat)
- Çıkarımda tire/uzun tire ile biten KJ → bloktan **atılır**, toast ile sayısı söylenir (satır 610–613).
- Panel2'de `hasEmptyAltKaje` (`-` veya `|` ile biten) → kart uyarısı ve rapordaki **"Boş"** sayısı. Tireyle bitenler zaten atıldığı için pratikte yalnız `|` ile bitenler sayılır.
- `splitKJ` ayraç bulamazsa `lower = ''` → XML'e yazılmaz ama **hiçbir sayımda görünmez**.
→ Rust'ta core üç durumu ayrı ayrı raporlamalı (bkz. D8).

### 3.4 DSF dosyası özel davranışı
- Satır 325: `isDSFIncluded = dosyalardan birinin adı (toUpperCase) 'DSF' içeriyor mu`. Satır 327 sadece "İki taraflı tarama aktif" **log'u** yazar; bayrak başka **hiçbir yerde kullanılmıyor** (grep ile doğrulandı). "İki taraflı tarama" uygulanmamış.
- Tek gözlemlenen etki (satır 666–670): Panel2 kartında kaynak çipi, dosya adı `DSF` içeriyorsa kısaltılmış ad yerine **"DSF"** yazar ve `kj-chip-dsf` sınıfı alır. Panel1 çipi normal kısaltmayı kullanır (413–414: uzantı atılır, > 18 karakterse ilk 15 + "...").
- Rust: eşleştirmeye etkisi yok. UI'da kaynak etiketi kuralı korunur: `source.to_uppercase().contains("DSF")` → "DSF". (`toUpperCase` locale'siz; `dsf` küçük yazılsa da eşleşir.)
- Açık soru: "iki taraflı tarama" ile ne amaçlanmıştı? (kullanıcıya sorulacak).

### 3.5 Çoklu dosya sırası — **deterministik değil**
Dosyalar `Promise.all` ile paralel işlenir; her dosyanın blokları **kendi mammoth dönüşümü bittiğinde** global dizilere eklenir (578–579). Bloğun global sırası = dönüşümün bitiş sırası → büyük dosya sonra biter. Eşleştirmenin beraberlik kırma kuralı `itemIndex`e baktığı için sonuç teorik olarak yüklemeye göre değişebilir. → Bilinçli değişiklik D5.

### 3.6 `updatePanel2()` — 632–775
- `validGroups = panel2KJBlocks.filter(g => g.length > 0 && g.some(boş olmayan))`.
- Kart başlığı: `panel1Headlines.find(h => JSON.stringify(h.kjBlock) === JSON.stringify(group))` → **içerik eşitliğiyle** arar; iki blokta KJ'ler aynıysa ilkini bulur. Başlık `matchHeadline || headline || 'KAJE BLOGU n'`; farklıysa alt başlık `headline`.
- Footer: "HABER SAYISI: n | TOPLAM KAJE SAYISI: m"; renk yeşil (`#016B61`) yalnız `validGroups.length === panel1HaberSayisi`.
- Rust: içerik karşılaştırması yerine **indeks** kullan (davranış aynı kalır, çift blok hatası kalkar).

### Hedef modül ve tuzaklar
`kaje-core::extract::extract_blocks(doc: &Document, source: &str) -> ExtractResult { blocks, empty_kj_warnings, orphan_kj_lines, headless_blocks }`. Tuzaklar: §2 sonundaki liste; `upperRatio` paydası `chars().count()`; `/i` regex'te `EDİTÖR` küçük harfle eşleşmez (legacy), korunur.

### 3.7 Diğer örnek dosya biçimleri (eski çıkarıcı desteklemiyor)
`DÜNYA AJANDASI KJ'LER`, `REHBER'DE GÜNDEM 03.07`, `HAFTA BAŞI 13.07`, `REHBER'DE GÜNDEM 17.07` farklı düzendedir ve `***` içermez:
- Kırmızı başlık satırı + altında `KJ: <tek metin>` (tire yok → üst/alt yok).
- `ÜST_KJ: X` + birden çok `ALT_KJ:Y` (iki noktadan sonra boşluk olmayabilir).
- `BAŞLIK: X` + `ALT_KJ: Y`.
Eski çıkarıcı bunlardan XML üretemez (lower boş). Bunlar büyük olasılıkla **KJ Arama indeksi** için örnek. Arama indeksleyicisi (`kaje-core::search`) bu 4 düzeni ayrıca tanımalı; sıralama yolu değişmez. (Kullanıcıya doğrulatılacak.)

---

## 4. Sıralama dosyası (hedef: `kaje-core::ranking`)

### 4.1 `extractPanel3LinesFromHtml(html)` — 1143–1160
Her `p, li, h1..h6` için `textContent.replace(/\s+/g,' ').trim()`, boş değilse satır. Hiç satır yoksa tüm `textContent`'i `\r?\n` ile böler (mammoth çıktısında pratikte oluşmaz).

### 4.2 `buildPanel3DisplayRows(rawLines)` — 1162–1190
- `raw.match(/^(\d+)[\.\-]\s*(.*)$/)` → sıra no ve kalan metin. Yoksa `order = String(displayRows.length + 1)` (geçiş satırları da sayılır) ve metin = satırın tamamı.
- Kalan boşsa → **geçiş satırı** (`isTransition`, "Geçiş var - Bu sırada haber yok"), haber satırı değildir.
- `order` **string**dir; XML `<no>` alanına aynen yazılır ("05." yazılırsa `05`).
- `1) METİN`, `1 METİN`, `1/ METİN` → regex tutmaz, metin numarasıyla birlikte başlık olur ve konum numarası alır.
- Word numaralı listesi (örnek dosya) → numara metinde yok → konum numarası. Boş numaralı öğe mammoth'ta düştüğü için Word'de görünen numarayla **kayabilir**. → Açık soru Q6.
- Tuzak: Rust'ta `\d` yerine `[0-9]`.

### 4.3 `scoreHeadlineItem(header, item)` — 955–976
Adaylar `[item.headline, item.matchHeadline]` (trim, boşlar atılır). Herhangi biri `normalizeHeadlineKey` ile header'a eşitse `{score: 1, exactMatch: true}` döner. Değilse en yüksek `jaccardSimilarity(header, aday)` (eşitlikte **ilk** aday; `>` ile karşılaştırma). Aday yoksa `score = -1`.

### 4.4 `resolvePanel3Matches(headers, items)` — 982–1046 (çekirdek algoritma)
Gerekçe (yorum 978–981 ve legacy activeContext): satır satır açgözlü eşleştirme, erken gelen zayıf eşleşmenin ilerideki tam eşleşmenin bloğunu tüketmesine yol açıyordu.
1. **Tam eşleşmeler:** satırlar sırayla; her satır için **müsait öğeler artan indeks sırasıyla** (Set ekleme sırası) taranır, ilk tam eşleşen atanır ve müsaitlikten düşer.
2. **Bulanık:** atanmamış her satır × müsait her öğe için skor `>= 0.28` olan adaylar toplanır; sıralama `skor azalan, rowIndex artan, itemIndex artan`; sırayla, satır ve öğe hâlâ boşsa atanır. (Karşılaştırıcı tam sıralama verdiği için kararlılık sorunu yok; Rust'ta `sort_by(|a,b| b.score.partial_cmp(&a.score).unwrap().then(a.row.cmp(&b.row)).then(a.item.cmp(&b.item)))`. NaN oluşamaz.)
3. **Tekrarlanan başlık:** her normalize anahtar için ilk atanmış satır kaydedilir; atanmamış satırların anahtarı aynıysa o eşleşme **`reused: true`** ile kopyalanır (aynı KJ bloğu ikinci kez kullanılır). Gerekçe: sıralamada aynı haber gerçekten iki kez geçiyorsa ve ayrı blok yoksa.
   - ⚠️ AGENTS.md kural 6 ("Bir KJ bloğu birden fazla sıralama satırına atanmaz") ile **çelişiyor**. Açık soru Q3.
- Sonuç: satır başına `{item, itemIndex, score, text, exactMatch, reused}` veya `null`.
- Karmaşıklık O(satır × öğe × token) — 30×60 boyutta önemsiz.

### 4.5 Seçim/gezinme (UI, `kaje-app`)
`selectPanel3Index` 1062–1097 (Panel2/Panel1/Panel4 vurgula+kaydır; Panel4 indeksi `i+1` çünkü 0 başlık bloğu), `onPanel3KeyNav` 1098–1105 (↑/↓), `onPanel3Click` 1106–1125 (tıklanan metin satırlarla birebir değilse Jaccard ≥ **0.3** ile en yakın satır), `enablePanel3Hover` 1128–1141, `renderPanel3Lines` 1192–1246 (Enter/Space ile seçim).

---

## 5. XML üretimi (hedef: `kaje-core::xml`)

### 5.1 `updatePanel4()` — 1258–1379
Başlık (1269) — birebir:
```
<?xml version="1.0" encoding="UTF-8"?>\n<bulletin>\n<id>{TEMPLATE_ID}</id>\n<date>{dateStr}</date>\n<type>{TEMPLATE_TYPE}</type>\n<bulletin>{timeStr}</bulletin>\n<items>\n\n\n
```
- `dateStr = new Date().toISOString().slice(0,10)` → **UTC** tarihi (TR'de 00:00–03:00 arası önceki gün).
- `timeStr = new Date().toTimeString().slice(0,8)` → yerel `HH:MM:SS`, **o anki saat** (→ D1).
- `TEMPLATE_ID` (1679–1689): sayfa yüklenişinde bir kez, `crypto` rastgele `% 100000`, 5 haneye sıfırla doldurulur. Yenile butonu yeni ID üretir.
- `TEMPLATE_TYPE`: `localStorage` yoksa `'NEWS'`. `TEMPLATE_TIME_FMT` ('HH:mm:ss') ayarlarda düzenlenir ama **hiç kullanılmaz** (ölü ayar).
- İç içe `<bulletin>` (kök ve saat alanı aynı ad) — legacy biçimi; grafik sistemi böyle bekliyor varsayılır, korunur.

Her sıralama satırı (1278–1341):
- `displayOrder = panel3LineOrders[index] || String(index+1)`.
- Eşleşme varsa `validLines = kjBlock.filter(trimmed && trimmed.length > 3 && /[a-zA-ZçÇğĞıİöÖşŞüÜ]/)` (harf sınıfında `âîû` yok; yalnız bunlardan oluşan satır elenir — pratikte önemsiz).
- Her satır `|` veya `splitKJ` ile bölünür; `upper = parts.upper || line`, `lower = parts.lower || ''`.
- **Yazma şartı (kural 6'nın kaynağı):** `upper.trim().length > 3 && harf içerir && lower.trim().length > 3 && harf içerir`. Aksi halde satır XML'e **girmez** (sayılmaz da).
- Öğe biçimi: `<news>\n<no>{displayOrder}</no>\n<ÜST_KJ>{esc(upper)}</ÜST_KJ>\n<ALT_KJ>{esc(lower)}</ALT_KJ>\n</news>\n`. Not: `upper`/`lower` trimlenmiş (`|` yolunda trim var; `splitKJ` yolunda da trim var).
- Bloğun tüm öğeleri + `"\n\n\n\n\n"`. Hiç geçerli öğe yoksa → **eksik blok**.
- Eksik blok (`markMissingXmlBlock` 1248–1256): metin `"{order}. HABER BULUNAMADI = {header}\n\nÇift tıklayarak manuel ekleyin\n\n\n\n\n"`, çift tıkla manuel modal.
- Kapanış: `</items>\n</bulletin>`.
- `actualCount` = geçerli XML'i olan satır sayısı; toast "Tüm haberler aktarıldı" veya "{n} haber bulunamadı".

### 5.2 Kopyalama = fiili çıktı — `copyPanel4Content` 1617–1627
Kullanıcının grafik sistemine verdiği metin buradan gelir: her blok `innerText` → `/\r?\n\n\n\n/` ile bölünür → **"HABER BULUNAMADI" içeren parçalar atılır** → bloklar arasına boş satır → `\n` ile birleştirilir. Yani **eksik satırlar XML'de hiç yer almaz**; kullanıcının Panel4'te elle yaptığı düzenlemeler (contenteditable, 893–906) çıktıya girer. KJ metninde "HABER BULUNAMADI" geçerse o parça da atılır (kenar).
- `savePanel4Content` (1629–1661, "Haberler.xml" indirme) ve `exportPanel4AsTxt/Csv` (1780–1812) **hiçbir butona bağlı değil** (`exportBtn`, `exportTxtBtn`, `exportCsvBtn` HTML'de yok) → ölü kod, taşınmaz.
- Boşluk/satır sonu düzeni DOM render'ına bağlı; **golden karşılaştırma bayt düzeyinde değil, yapısal** yapılmalı (başlık alanları + `(no, üst, alt)` listesi). Yeni uygulama kanonik biçimi kendisi tanımlar (LF, öğeler arası boş satırlar legacy'ye benzer).

### 5.3 Manuel KJ modalı — kaje.html 372–389, kaje.js 117–232
- `openKJModal(target, xmlNo)` 121–129: eksik bloğa çift tıklayınca, tek boş çift satırla açılır, ÜST kutusuna odak.
- `addKJPairRow` 136–163: ÜST/ALT textarea çifti; "×" son satırda satırı silmez, **temizler**.
- `saveKJModal` 182–232:
  - İkisi de boş satır → yok sayılır.
  - Biri boş → satır hatalı işaretlenir, **hiçbir şey kaydedilmez**, "Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı".
  - İkisi dolu ama biri `≤ 3` karakter veya harfsiz → **sessizce atlanır** (uyarı yok).
  - Geçerli çift yoksa "Lütfen en az bir ÜST KJ ve ALT KJ çifti girin".
  - Öğeler `<no>` = eksik satırın `displayOrder`ı; aynı XML biçimi; `refreshPanel4StatusFromDom` (165–180) + otomatik doğrulama.
- ESC ve dışarı tıklama modalı kapatır (235–253).
- ⚠️ Manuel girişler ve Panel4 düzenlemeleri, haber/sıralama dosyası yeniden yüklenince veya ayar kaydedilince `updatePanel4` ile **kaybolur** (→ D9).
- `refreshPanel4StatusFromDom`'daki "eşleşen" sayısı `satır - eksik` iken `updatePanel4`'teki `actualCount` "geçerli XML'i olan" sayıdır — iki farklı tanım; Rust'ta tek tanım.

### Hedef modül ve tuzaklar
`kaje-core::xml::render(header: &XmlHeader, rows: &[OutputRow]) -> String` + `OutputRow = Matched{items} | Manual{items} | Missing`. Missing satırlar **çıktıya yazılmaz** (kopyalama davranışı). Etiket adları `ÜST_KJ`/`ALT_KJ` ASCII dışı — string olarak elle yazmak en güvenlisi. Büyük/küçük harf: Q1.

---

## 6. Otomatik doğrulama (hedef: `kaje-core::ranking` sınıflandırma + UI)
`scheduleAutomaticVerification` 2310–2319 (90 ms gecikme), `runAutomaticVerification` 2321–2395:
- Eşleşme varsa (`reused` dahil) skor: `>= 0.95` → success ("tam"), `>= 0.3` → warning, değilse → low. Bulanık eşleşmeler 0.28'den başladığı için **0.28–0.30 arası "low"**. Tekrarlanan satır orijinalin skorunu taşır.
- Eşleşme yok ama Panel4'te manuel `<news>` var → skor 1, success.
- Durum metinleri: `"{n} hata · {m} eşleşme"`, `"{exact} tam · {k} gözden geçirilmeli"`, `"Kontrol tamamlandı · {exact}/{total} eşleşme"`.
- Rust: `MatchQuality { Exact, Review, Low, Missing, Manual }` core'da hesaplanır; gecikme UI'da gereksiz (hesap senkron ve hızlı).

---

## 7. UI-only parçalar (hedef: `kaje-app`; core'a taşınmaz)

| Parça | Satır | Karar |
|---|---|---|
| Tema (açık/koyu, `localStorage`) | 40–60 | Ayarlarda tema (Slint) |
| Navbar saat (`tr-TR`, 1 sn) | 63–69 | Korunur; beklenen bülten göstergesiyle birlikte |
| Tooltip / toast | 72–96 | Slint bildirim bileşeni |
| Dosya çipleri | 98–115 | Korunur |
| `prepareOutputRefresh` | 270–277 | "Çıktı yenileniyor" durumu |
| `updateReport` (Haber/Aktarılan/Eksik/Boş) | 288–304 | Korunur |
| Eksik/boş gezinme (döngüsel) | 1397–1440 | Korunur |
| "Sadece eksikleri göster" | 1382–1394 | Korunur |
| Sürükle-bırak | 1457–1484 | Slint'te dosya bırakma desteği **doğrulanmalı**; yoksa dosya seçici + depo |
| Panel kopyala | 1487, 1663–1666 | Korunur |
| Yazdır (`printPanel`) | 1488–1556 | Q9 |
| "Word olarak kaydet" (`downloadWord`) | 1558–1615 | Gerçek DOCX değil, `.docx` uzantılı HTML üretiyor. Q9 |
| Ayarlar menüsü (Type, Saat formatı) | 1693–1736 | Ayarlar sayfasına; saat formatı ölü ayardı |
| Global panel araması | 1738–1778 | 4 sütunda filtre olarak korunur (KJ Arama sayfasından ayrı) |
| Yenile = sayfa yenileme | 1449–1451 | "Sıfırla" eylemi (yeni XML id üretir) |
| `wordSimilarity` | 835–841 | Ölü kod, taşınmaz |

---

## 8. `yanlis-cikti.xml` analizi (doğru referans DEĞİL)
`samples/pdf/yanlis-cikti.xml` ile `04-SUBAT-SIRALAMA.docx` + `04 ŞUBAT 2026.docx` karşılaştırması (bu çalışmada Python ile DOCX XML'i okunarak yapıldı):
- `<date>2026-02-05</date>`, `<bulletin>10:54:47</bulletin>` → 4 Şubat dosyaları için ertesi gün, duvar saatiyle üretilmiş (D1 hatasının canlı örneği).
- Etiketler `<NEWS>/<NO>` büyük harf; güncel kaje.js `<news>/<no>` küçük harf üretir (satır 204, 1325) → bu dosya **güncel kaje.js ile üretilmemiş** olabilir (Q1).
- `<NO>` numaraları **haber dosyasının sırasını** izliyor (4 = HÜDA PAR'DAN ANLAMLI PANEL, 8 = İNSAN HAKLARI İZLEME ÖRGÜTÜ'NDE SKANDAL, 22 = ŞEHİD ATIF HOCA), oysa sıralamada 4. satır İNSAN HAKLARI…, 5. HÜDA PAR PANEL, 8. ŞEHİD ATIF HOCA. Güncel kaje.js `<no>`yu sıralama satırından alır. Muhtemel "yanlışlık" budur — **kullanıcıdan teyit alınmalı**.
- `<NO>2` altında Japonya kar haberi KJ'si var: kaynak dosyada FAS haberinden sonra `***` ve Japonya başlığı **yok**; Japonya KJ'si FAS bloğuna düşüyor. Kaynak dosya hatası; legacy de aynı sonucu verir.

---

## 9. Dosya adı kodlama bozulması (hedef: `kaje-core::schedule::filename`)
Örnek adlar: `04 ûUBAT 2026.docx`, `HAFTA BAûI`, `DöNYA`, `REHBER'DE GöNDEM`. Ölçüm:
- macOS'ta adlar **NFD** saklanıyor (`û` = `u` + U+0302, `ö` = `o` + U+0308) → önce NFC.
- Bozulma **CP857 (Türkçe OEM) baytlarının Mac Roman olarak okunması** (Python ile doğrulandı: `'Ş'.encode('cp857').decode('mac_roman') == 'û'`, `'Ü'→'ö'`). activeContext'teki "CP437" tahmini düzeltilmeli. Aynı zip Windows'ta açılırsa CP437/CP850 yorumuyla farklı bozulma çıkar.
- Tablo (CP857 → hedef):
  - Mac Roman: `Ç→Ä Ğ→¶ İ→ò Ö→ô Ş→û Ü→ö ç→á ğ→ß ı→ç ö→î ş→ü ü→Å`
  - CP437: `Ğ→ª İ→ÿ Ş→₧ ğ→º ı→ì ş→ƒ` (Ç Ö Ü ç ö ü aynı kalır)
  - CP850: CP437 ile aynı, yalnız `Ş→×`
  - Ayrıca UTF-8 → CP1252 (`Ş→Åž`, `Ü→Ãœ`, `İ→Ä°`) yaygın bir başka bozulma.
- Dikkat: Mac Roman yorumunda `ı→ç`, `ş→ü`, `ö→î` gibi **gerçek Türkçe harfe** dönüşenler var; körlemesine karakter değiştirmek doğru adları bozar. Strateji plan.md F2'de.

---

## 10. Bilinçli değişiklikler (eski → yeni → neden)

| # | Eski davranış | Yeni davranış | Neden |
|---|---|---|---|
| D1 | XML `<bulletin>` = üretim anındaki yerel saat (`toTimeString`), `<date>` = **UTC** bugünün tarihi | `<bulletin>` = sıralama dosyasının ait olduğu **bültenin başlangıç saati** (biçim `HH:MM:SS`, ör. `13:00:00` — Q2); `<date>` = o bültenin **yerel** tarihi (19:50 sonrası alınan sıralama ertesi günün tarihini alır) | Kullanıcı kararı (productContext §1); yanlis-cikti.xml'de 10:54:47 / ertesi gün tarihi görülüyor |
| D2 | Gemini yazım kontrolü (AI modalı, API çağrısı) | Tamamen kaldırıldı; AI çağrısı yok | Kullanıcı kararı, AGENTS kural 5; ayrıca anahtar kaynak kodda açıktaydı |
| D3 | Sıralama dosyası saat kontrolü yok | Dosya adından bülten **ve tarih** kelime benzerliğiyle tanınır; beklenen bülten/bugünün tarihi değilse veya tanınamazsa **uyarı** verilir, dosya **her durumda yüklenir** | Kullanıcı kararı 2026-12-09 (productContext §2, AGENTS kural 7) — önceki RET kararının yerine geçer |
| D4 | PDF haber/sıralama okunabiliyordu (dosya seçici yalnız .docx gösterse de sürükle-bırakla PDF geçiyordu) | Sıralama akışı yalnız `.docx` | projectbrief kapsam dışı |
| D5 | Çoklu haber dosyasında blok sırası mammoth'un bitiş sırasına bağlı (deterministik değil) | Bloklar **dosya seçim sırasına** göre, dosya içinde belge sırasına göre | Tekrarlanabilir sonuç ve golden test; beraberlik kırma `itemIndex`e bağlı |
| D6 | XML `<no>` için her durumda `displayOrder` string'i | Aynı (değişiklik yok) — **yalnız not**: Word numaralı listesinde numara konumdan hesaplanır | — |
| D7 (öneri, onay gerek) | `w:br` (satır içi satır sonu) metinde hiçbir karakter üretmiyor, kelimeler bitişiyor | Golden parite için ilk sürümde **aynı**; kullanıcı onaylarsa boşluk | Bitişik kelime başlık eşleşmesini bozabilir; ama anlam değişikliği olduğundan onaysız yapılmaz |
| D8 | Boş KJ üç farklı yerde üç farklı tanımla ele alınıyor (§3.3), bazısı sayılmıyor | XML yazma kuralı **aynı** (ikisi de > 3 karakter ve harf). Raporlama birleşir: "boş ALT_KJ" = tireyle/`|` ile biten **veya** ayraçsız KJ satırı; hepsi listelenir, hiçbiri XML'e girmez | Kullanıcı eksikleri görsün; XML davranışı değişmez |
| D9 | Manuel KJ ve Panel4 elle düzenlemeleri yeniden üretimde kaybolur | Aynı sıralama dosyası yüklü kaldıkça manuel girişler satır metnine (normalize anahtar) bağlı korunur; yeni sıralama dosyası gelince sıfırlanır | Kritik anda yeniden yükleme emeği silmesin (Q8 ile teyit) |
| D10 | Eşleşme yoksa yalnız "HABER BULUNAMADI" + manuel modal | Ek olarak: `scoreHeadlineItem` skoruna göre **en yakın KJ blokları** (eşik altı dahil) sıralı öneri + tek tuşla **bütün blok listesi**; seçim kural 6'ya uyar (kullanılmış blok seçilemez veya önce eski satırdan alınır — Q4) | productContext §1 |
| D11 | Eşleşen kelimeler gösterilmiyor | Sıralama satırı ile blok başlığında **ortak token'lar vurgulanır** (`tokenizeForMatch` kesişimi; vurgulama orijinal metindeki kelimelere geri eşlenir) | productContext §1 |
| D12 | XML yalnız panoya kopyalanıyor | Ayarlarda seçilen dosyaya **otomatik yazılır** (geçici dosya + atomik yeniden adlandırma) + kopyala butonu | productContext §1 |
| D13 | `TEMPLATE_TIME_FMT` ayarı var ama kullanılmıyor | Ayar kaldırılır (saat biçimi sabit, Q2) | Ölü ayar kafa karıştırır |
| D14 | `savePanel4Content`, `exportPanel4AsTxt/Csv`, `wordSimilarity`, `isDSFIncluded` | Taşınmaz | Ölü kod |
| D15 | Panel1/2 kart eşleme `JSON.stringify` içerik karşılaştırması (çift blokta yanlış kart) | İndeks tabanlı | Aynı görünür davranış, hata yok |

## 11. Açık sorular (kullanıcıya; plan.md sonunda da listelenir)
- **Q1 — XML etiket büyük/küçük harfi:** `yanlis-cikti.xml` `<NEWS>/<NO>`, güncel kaje.js `<news>/<no>` üretiyor. Grafik sistemi hangisini bekliyor? XML etiketleri büyük/küçük harfe duyarlıdır. Karar gelene kadar Rust'ta **ayardan seçilebilir**, varsayılan güncel kaje.js (`news`/`no`).
- Q2 — `<bulletin>` biçimi: `13:00:00` mı `13:00` mı? `<date>` yerel tarih mi?
- Q3 — Tekrarlanan sıralama başlığında KJ'yi yeniden kullanma (§4.4 aşama 3) kural 6 ile çelişiyor: korunsun mu?
- Q4 — Önerilerden kullanılmış bir blok seçilirse ne olsun?
- Q5 — `<id>`: oturum başına bir kez mi, her XML üretiminde yeni mi?
- Q6 — Word numaralı listede boş öğe varsa numara Word'deki gibi mi olsun (legacy'den sapma) yoksa legacy gibi konum mu?
- Q7 — `yanlis-cikti.xml` neden yanlış? (§8 hipotezi teyit)
- Q8 — D9 (manuel girişleri koruma) onaylı mı?
- Q9 — Yazdır ve "Word olarak kaydet" taşınsın mı?
- Q10 — DSF "iki taraflı tarama" amacı neydi?
- Q11 — Gemini anahtarı iptal edildi mi?

---

## 12. Uygulama sırasında eklenen bilinçli değişiklikler (müdür, 2026-12-09)
- **D20 — karışma tespiti:** Eksik `***` nedeniyle birleşen haberler ayrı haber sayılır (legacy: önceki bloğa eklenir). Güven puanına göre otomatik bölme / öneri / dokunmama. Kullanıcı kararı; ayrıntı productContext §1 "Karışan haberler", görev 016. Uygulama: legacy kurtarma, blokta henüz KJ yokken ve satır kalın değilken tetiklenmiyordu (Japonya par. 28). `mixing.rs` güven puanı (AUTO ≥0,80, SUGGEST ≥0,50); bölme yalnız oturumda uygulanır, `pipeline::build_bulletin` legacy kalır. Sınır: hiçbir yapısal ipucu olmayan karışma bulunmaz; ağırlıklar yeni gerçek örneklerle yeniden ayarlanmalı.
- **D17 — kalite Missing:** Eşleşen bloğun bütün KJ satırları XML yazma kuralına takılırsa satır kalite sınıfı `Missing` olur (legacy: başarılı/uyarı). Eksik listesi, XML ve kalite her zaman tutarlı. Kullanıcı satırı görür, manuel KJ ekleyebilir (008).
- **D18 — yazma kuralı son metne:** >3 karakter + harf kuralı NFC + büyük harf sonrası XML'e yazılacak metne uygulanır (008 özellik testiyle bulundu).
- **D19 — başlık kaçışı:** XML başlık alanları da kaçıştan geçer (legacy geçirmiyordu).
- **D-NFC genişletme:** paragraf metni çıkarımdan önce NFC'ye çevrilir (006).
- **Yeni raporlama alanları:** `skipped_kj_lines` (kısa/harfsiz ALT_KJ), `headless_kj_groups` (başlıksız blok KJ devri).
- **D16 — tekrar başlık:** `resolvePanel3Matches` 3. aşaması (satır 1030–1043, aynı başlıklı ikinci satıra önceki eşleşmeyi `reused:true` ile vermek) **kaldırılır**. Sıralamada aynı başlık iki kez geçerse KJ yalnız ilk satıra yazılır; ikinci satır eşleşmesiz kalır ve 'tekrar eden başlık' bilgisiyle raporlanır (eksik sayılmaz). Kullanıcı kararı.
- **D-NFC:** `tr_lower`/`tr_upper` girdiyi önce NFC'ye çevirir. Eski JS NFD "Ş"yi `s ` gibi bozuyordu; yeni sürüm doğru harfi korur. DOCX metni pratikte NFC olduğundan golden farkı yok (003 raporu).
- **D-UPPER:** `tr_upper` yeni; ÜST/ALT KJ XML'e her zaman Türkçe büyük harf yazılır (kullanıcı kararı).
- **NEL (U+0085):** JS boşluk saymaz; Rust `is_js_whitespace` de saymaz (parite).
- **Stem (§2.4):** ilk uygun ek kesilir, koşulu tutmayan ek atlanır (`evlerinden`→`evler`) — JS ile aynı.
- **`parts.upper || line` geri dönüşü:** `split_kj` içinde değil, çağıran modülde (extract/ranking) uygulanacak.
- **DOCX kalınlık:** run `w:b` → karakter stili (basedOn) → paragraf stili; `Strong` stil adı kalın sayılır. 7 örnekte mammoth ile 0 fark (004 raporu). İç içe liste/numbering.xml çözümü örneklerde yok — risk notu.
- **D21 — KJ Arama ayrıştırma ve katlama (021):** Arama, sıralamadan ayrı kurallar kullanır: `fold` (Türkçe harfler ASCII'ye, büyük/küçük duyarsız; "sehit" ↔ "ŞEHİT"); tire yalnız en az bir yanı boşluksa ÜST/ALT ayracı (`ABD–İRAN` bölünmez; legacy `splitKJ` bölerdi); legacy'nin attığı ≤5 karakterlik ve boş ALT'lı KJ'ler aramada tutulur; öksüz `ALT_KJ` → `upper=""`; metin NFC saklanır. Sıralama yolu (`text::split_kj`, extract) değişmedi. Ayrıntı: `docs/agent-tasks/reports/021-report.md` "Port-notes farkları".
- **D22 — Kopyalama (026):** "İkisi" = `ÜST\nALT` (LF); ALT boşsa yalnız ÜST. Metin dosyadaki gibi (büyütme yok).
- **D23 — DSF/VTR işaretleri ve ÜST KJ tam eşleşmesi (029, beta.2):** Eski (§4.3): tam eşleşme adayı yalnız `headline` ve `matchHeadline`; sıralama satırı olduğu gibi karşılaştırılır, `(DSF)` gibi işaretler Jaccard puanını düşürür. Yeni: (1) eşleştirmede satır başı/sonundaki `DSF`/`VTR` işareti (`(DSF)`, `[VTR]`, `DSF:`, `- dsf` …) yok sayılır, görüntü ve XML değişmez; (2) legacy tam + bulanık aşamalardan sonra bloğun bütün ÜST KJ'leri tam eşleşme adayıdır — bulanık eşleşen satır kendi bloğunun bir ÜST KJ'sine eşitse tam sayılır, bloksuz satır boşta kalan bloğun ÜST KJ'siyle tam eşleşir; legacy atamaları başka bloğa geçmez (aşama sırası karışma testini korumak için en sonda). Neden: kullanıcı "DSF'den alınan içerikler de düzgün bir şekilde aktarılır. Benzer dememelidir."; DSF = VTR'siz haber dosyası, biçimi aynı. 04 Şubat golden'ı 23/23 aynı.
- **D24 — KJ Arama sayfa açılışı taraması (034):** Eski (032): Arama sayfası her açıldığında artımlı tarama kuyruğa girer. Yeni: sayfa açılışı yalnız (a) kuyrukta/süren tarama yoksa ve (b) son tarama 30 sn'den eskiyse tarama ister (`search::PAGE_OPEN_MIN_INTERVAL`). Yenile düğmesi, otomatik tarama zamanlayıcısı, Depo dosya değişikliği ve ayar değişikliği koşulsuz ister; kuyrukta birikenler tek taramada birleşir. Sonuç: Explorer'dan kopyalanan dosya, son taramadan 30 sn geçmeden sayfa açılırsa ancak Yenile ile (veya sonraki açılışta) görünür. Neden: kullanıcı "ara sıra sayfalar arasında hızlı geçiş yapınca yanıt vermiyor"; her girişte ağ paylaşımı yeniden yürünüyor, başarısız `.doc`'lar için Word yeniden çalıştırılıyor ve önbellek baştan yazılıyordu. Aynı görevde: Depo sayfası görünürlük işi hızlı geçişte tek işe iner (kilit dosyası her geçişte alınıp bırakılmaz) ve ana iş parçacığındaki günlük yazımı arka plan iş parçacığına taşındı.
