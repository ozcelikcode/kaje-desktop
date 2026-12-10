# 031 — Beta.2 arayüzü: oran/ölçek, Bilgi sayfası, Arama, Depo önizleme, sıralama otomasyonu kontrolleri, DSF vurgusu

**Model:** Gemini 4 Neon (high) — agy
**Paralel güvenli mi:** Evet — ayrı worktree. 029 (Opus) ve 030 (GPT) Rust yazar; 030 `app.slint` köküne yalnız sözleşme bildirimlerini ekler (çakışmayı müdür çözer). Sen `ui/**` yazarsın.

## Kullanıcı geri bildirimi (Windows'ta beta.1, sözleri aynen)
- "uygulama çok geniş kapsamlı. Biraz daha düzgün görünmeli. Çok geniş geldi bana. Ya büyüt ya da orantılı düzelt."
- "bilgi bölümü ekle. Yapımcının ozcelikstudio (ozcelikstudio.com site, mail: support@ozcelikstudio.com şeklinde gösterebilirsin uygun bir yere) tarafından olduğunu ve opus 5.5 ve diğer ajanların isimlerini de ekip olarak ekle."
- "DSF dosyaları eklendiği vakit farklı vurgulanacak. Örnek: DSF.docx, dsf.docx"
- "önizlemeler dosya bilgileri değil dosya içeriği olmalıdır. Bu da sadece PDF, docx ve txt formatları içindir."
- "arama bölümü nereden veri çektiğini de bilgi vermeli ufak bir köşede."
- "tarama yapıldığına dair bir bar gerek."
- "kj arama sayfasında bütün kj listesi görünecek"
- "sıralamada tekrar sırala seçeneği olmalı. Hem manuel hem de otomatik. Otomatikte de sıralama yapılırsa bilgi bildirimi gelmelidir."
- "saate göre otomatik kj sırala seçeneği ile ortak alan klasöründen çektiği ilgili haberi çıktıya aktaracak vakti gelince." (bülten başlamadan 15 dk önce, ayarlanabilir)

## Yapılacaklar
1. **Oran ve ölçek (en önemli):** Windows'ta ekran ölçeklemesi (125 %, 150 %) ile etkin alan küçülür: 1920×1080 @150 % = 1280×720, 1366×768 @125 % = 1093×614. Şu an `min-window-width 1280` / `min-window-height 800` bu ekranlara sığmıyor; geniş ekranda (1920 @100 %) ise içerik kenardan kenara yayılıyor. Düzelt: en küçük pencere ~1024×640, varsayılan ~1280×800; her sayfada okunabilir **en fazla içerik genişliği** (form sayfaları ~760, listeler ~1200; fazlası ortalanır ya da yan panel orantılı büyür); yazı ölçeği bir kademe büyüsün (gövde 14→15, başlık 18→20, ızgara/boşluklar orantılı) — token'ları `theme.slint`'te değiştir, bileşenler token kullanıyor. Sıralama sayfasının 4 sütunu dar pencerede taşmamalı (öncelik: satır listesi; yan panel daraltılabilir).
   Ekran görüntüsü boyutları: **1093×614, 1280×720, 1440×900, 1920×1080** (her sayfa, açık; ana sayfalar koyu da).
2. **Bilgi sayfası** (gezinmede 6. öğe "Bilgi", `current-page == 5`, Ctrl+6): uygulama adı + sürüm; "Yapımcı: ozcelikstudio" — `ozcelikstudio.com` (tıklanır → `open-url("https://ozcelikstudio.com")`), `support@ozcelikstudio.com` (tıklanır → `open-url("mailto:support@ozcelikstudio.com")`); **Ekip** listesi (ad — rol): Claude Opus 5.5 — proje yönetimi ve geliştirme; GPT 6.2 Sol — geliştirme; Gemini 4 Neon — arayüz tasarımı; Gemini 4 Hydrogen — arayüz düzeltmeleri; Claude Haiku 5.5 — sürüm yönetimi. Slint atfı (`AboutSlint`) ve "Üçüncü taraf lisansları" buraya taşınır; Ayarlar'daki Hakkında bölümü kaldırılır. Sade, tek sütun; logo uydurma.
3. **DSF vurgusu:** Sıralama sayfasının haber dosyası listesinde `dsf` dosyası ayrı rozet ("DSF") ve ince sol işaretle; KJ blok kartlarında kaynak etiketi zaten "DSF" — aynı vurgu dili. Renk yalnız durum tokenlarından (accent/info), uyarı rengi değil.
4. **Sıralama otomasyonu kontrolleri:** Sıralama sayfası araç çubuğunda "Yeniden sırala" (ikincil düğme, F5), "Dosya değişince otomatik sırala" ve "Saate göre otomatik sırala" anahtarları (küçük, araç çubuğu sağında ya da açılır menüde), `auto-schedule-status` metni (caption, muted), `ranking-toast` sayfa altında kendiliğinden kaybolan bilgi şeridi. Ayarlar'da "Otomatik sıralama" bölümü: başlangıçtan kaç dk önce (`auto-lead-minutes` + hata), kaynak kök (`auto-root-choices`).
5. **KJ Arama:** sağ üst köşede küçük `source-summary`; `indexing` iken başlık altında her zaman ince ilerleme çubuğu (+ `index-progress-label`); sorgu boşken tüm KJ listesi (ListView; 10.000 satırda akıcı — sanal liste) ve `result-label`; boş indekste `scan-detail` açıklaması.
6. **Depo önizleme:** `document` türü — `.docx`/`.txt` içeriği salt okunur, okunabilir sayfa görünümü (başlık satırları güçlü, KJ satırları mono + sol işaret, makul satır genişliği), "Düzenle" düğmesi mevcut düzenleme moduna geçer. PDF sayfası önizleme alanını dolduracak büyüklükte, sayfa geçişi altta. Diğer türlerde bilgi kartı kalır.

## Durumlar (JSON + görüntü)
Her sayfa × 4 boyut (yukarıda) açık; ayrıca: `ranking-dsf` (2 haber + 1 DSF dosyası), `ranking-auto` (iki anahtar açık, status ve toast görünür), `search-all` (sorgu boş, tüm liste, kaynak köşede), `search-scanning` (dolu indeks + tarama çubuğu), `search-empty-detail`, `repo-docx-preview`, `repo-txt-preview`, `repo-pdf-preview`, `info`, `settings-auto` — açık ve koyu.

## Beta.2 ortak arayüz sözleşmesi (030 GPT, 031 Neon, 032 Opus — adları aynen kullan)

**Kök `AppWindow` (app.slint) — Sıralama otomasyonu:**
- `callback resort-now()` — elle "Yeniden sırala": yüklü bütün haber ve sıralama dosyalarını diskten yeniden okur, yeniden eşleştirir.
- `in-out property <bool> auto-resort` + `callback auto-resort-toggled(bool)` — "Dosya değişince otomatik sırala".
- `in-out property <bool> auto-schedule` + `callback auto-schedule-toggled(bool)` — "Saate göre otomatik sırala" (bülten başlamadan N dk önce ortak alandan dosyaları alır, XML'i yazar).
- `in property <string> auto-schedule-status` — ör. "Ana Haber için 18:45'te otomatik sıralanacak", "13 SIRALAMA dosyası bekleniyor", "Otomatik sıralandı 12:45 (Günün İçinden)".
- `in property <string> ranking-toast` — bilgi bildirimi ("Sıralama güncellendi: 04 ŞUBAT 2026.docx değişti, 2 satır değişti."); Rust 4 sn sonra temizler. Modal değil.
- `NewsFile` yapısına `dsf: bool` alanı (DSF dosyası farklı vurgulanır).

**Ayarlar (`SettingsPage`):** `in-out property <string> auto-lead-minutes` (varsayılan "15") + `in property <string> auto-lead-error`; `in property <[string]> auto-root-choices` + `in-out property <int> auto-root-index` (otomatik sıralamanın dosya alacağı depo kökü; varsayılan ilk ağ kökü).

**KJ Arama (`SearchPage`):** `in property <string> source-summary` (köşede küçük: "Kaynak: Yerel Depo (C:\…), Ağ deposu (\\sunucu\paylasim)"); `in property <string> scan-detail` (boş indekste: "12 dosya tarandı, hiçbirinde KJ bulunamadı."); sorgu boşken `results` TÜM KJ listesini taşır ve `result-label` "Tüm KJ'ler (12.480)" olur. `indexing` true iken her zaman ince ilerleme çubuğu (ilk taramada değil yalnız).

**Depo önizleme (`RepoPage`):** `preview-kind` yeni değer `document`; `struct PreviewLine { text: string, is-kj: bool, is-heading: bool }`, `in property <[PreviewLine]> preview-lines` — `.docx` ve `.txt` için salt okunur **içerik** önizlemesi (dosya bilgi kartı değil). PDF: sayfa görüntüsü içerik olarak büyük gösterilir. Diğer türler: mevcut bilgi kartı.

**Bilgi sayfası (yeni, gezinmede 6. öğe "Bilgi", `current-page == 5`):** `in property <string> version-label`, `callback open-url(string)`, `callback open-licenses()`. Ayarlar'daki Hakkında bölümü buraya taşınır.
## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui, Linear, Windows 11 Fluent (bkz. DESIGN.md).
Tokens: use only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Hierarchy: focal element and primary action per page as in DESIGN.md; Bilgi sayfası: odak uygulama adı + yapımcı. Secondary content goes behind disclosure, a side panel, a tab or "tümünü göster". Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- use modal dialogs for warnings (only existing confirmations may be single-level dialogs)

Build every state listed above. Accessibility: keyboard (mevcut kısayollar + F5 yeniden sırala, Ctrl+6 Bilgi), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot each data JSON at the sizes listed above: `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/031/before-<ad>-<tema>.png --size <G>x<Y> --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (JSON'da `current-page` ilgili sayfa; dosya adına boyutu ekle: <durum>-<G>x<Y>-<tema>.png).
2. Open each screenshot and check: where the eye goes first, alignment, spacing scale, text style count, needless boxes, contrast, banned list.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. Report each round's fixes and paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/**`, `docs/agent-tasks/reports/031-report.md`, `docs/agent-tasks/reports/031/**` (yalnız `after-*.png` ve JSON'ları bırak; ara görüntüleri sil — depo büyümesin).
- Dokunma: `crates/kaje-app/src/**` (derlenmezse yalnız derlenecek kadar minimal düzelt ve raporla; yeni geri çağrıların Rust tarafı 032'de), `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo dosyaları, `memory-bank/**`. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `slint-viewer --check crates/kaje-app/ui/app.slint` temiz; mevcut `cargo test -p kaje-app` geçer.
- [ ] 1093×614'te hiçbir sayfada yatay taşma/kırpılma yok; 1920×1080'de içerik kenardan kenara yayılmıyor.
- [ ] Sözleşmedeki tüm adlar mevcut (raporda liste). Ham hex/piksel yok.

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
