# 022 — KJ Arama ekranı: gerçek durumlar ve veri arayüzü (plan.md 6.3, .slint kısmı)

**Model:** Gemini 4 Neon (high) — agy
**Bağımlılık:** 012 ✓ (kabuk, bileşenler), 015/019 ✓ (sözleşme örnekleri `ui/pages/ranking_types.slint`, `repo_types.slint`)
**Paralel güvenli mi:** Evet — ayrı worktree. 021 (Opus) ve 023 (GPT) yalnız Rust yazar. 024 (Neon, Ayarlar/Bülten Planı) aynı anda `app.slint`'in **başka** bloklarına dokunabilir: sen `app.slint`'te yalnız SearchPage bloğu ve Arama özelliklerinin dışa açılması kısmını değiştir.

## Amaç
`ui/pages/search_page.slint` şu an sabit örnek veriyle çalışan bir kabuk. Onu, Rust tarafının (görev 026) dolduracağı açık bir veri arayüzüne bağlayıp bütün gerçek durumları göstermek. Örnek veri yalnız `--load-data` JSON'larında.

## Kullanıcı kararları (bağlayıcı)
- Ayrı sayfa; amaç **KJ kopyalamak**. Kaynak: yerel depo ve `\\sunucu\paylasim` (ortak alan) içindeki `.docx`, `.txt`, `.doc` dosyalarından çıkarılan KJ'ler.
- Yazdıkça anlık arama. Türkçe karakter toleranslı ("sehit" → "ŞEHİT").
- Tek tıkla ÜST, ALT veya ikisi birden kopyalanır. Bazı KJ'lerin yalnız tek metni var (ALT yok).
- Sonuçtan kaynak dosyaya gidilebilir (Depo sayfasında o dosya seçili açılır).

## Önce oku (en fazla 3)
1. `AGENTS.md` ve `docs/DESIGN.md` (bağlayıcı; KJ Arama bölümü)
2. `crates/kaje-app/ui/pages/search_page.slint` ve `ui/app.slint`
3. `crates/kaje-app/ui/pages/repo_types.slint` (sözleşme yazım örneği)

## Veri arayüzü (sözleşme — adları aynen kullan)
`ui/pages/search_types.slint` içinde export:
- `struct TextSpan { text: string, hit: bool }` — vurgulu parçalar (Rust böler).
- `struct SearchHit { upper-spans: [TextSpan], lower-spans: [TextSpan], has-lower: bool, heading: string /* "" olabilir */, source-name: string, source-folder: string /* kök etiketi + göreli klasör, ör. "Ağ deposu › 2026/ŞUBAT/04" */, date-label: string }`
`SearchPage` özellikleri: `in-out property <string> query`, `in property <[SearchHit]> results`, `in property <string> result-label /* "38 sonuç" | "İlk 200 sonuç gösteriliyor" */`, `in-out property <int> selected-index`, `in property <string> index-summary /* "12.480 KJ, 1.312 dosya. Son güncelleme 14:32" */`, `in property <bool> indexing`, `in property <float> index-progress /* 0..1, bilinmiyorsa -1 */`, `in property <string> index-progress-label /* "Taranıyor: 412 / 1.312 dosya" */`, `in property <string> index-warning /* "" | "\\\\sunucu\\paylasim erişilemedi; yalnız yerel depo arandı." | "7 dosya okunamadı." */`, `in property <bool> index-empty /* hiç KJ yok */`, `in property <string> toast /* "ÜST KJ kopyalandı" — Rust 2 sn sonra temizler */`.
Geri çağrılar: `query-edited(string)` (her tuşta; debounce Rust'ta), `copy-upper(int)`, `copy-lower(int)`, `copy-both(int)`, `open-source(int)`, `refresh-index()`, `show-skipped()` (okunamayan dosya listesini göstermek için; UI'da basit bir açılır liste yeterli, veri: `in property <[string]> skipped-files`).

## Ekran
```
┌ Nav ┬─────────────────────────────────────────────────────────────────────┐
│     │ KJ Arama                                   12.480 KJ, 1.312 dosya.  │
│     │ [ 🔍 sehit                              ]  Son güncelleme 14:32 [Yenile]│
│     │ 38 sonuç                                                             │
│     │ ┌──────────────────────────────────────────────────────────────────┐│
│     │ │ ŞEHİT AİLELERİNE ZİYARET          (ÜST, body-strong, vurgulu)     ││
│     │ │ BAKAN, ŞEHİT AİLELERİYLE BİR ARAYA GELDİ          (ALT, body)     ││
│     │ │ 04 ŞUBAT 2026.docx  Ağ deposu › 2026/ŞUBAT/04  04 Şubat 2026     ││
│     │ │                          [ÜST] [ALT] [İkisi] [Dosyaya git] (hover/seçili)││
│     │ └──────────────────────────────────────────────────────────────────┘│
└─────┴─────────────────────────────────────────────────────────────────────┘
```
- **Odak:** arama kutusu (sayfa açılınca odakta). **Birincil eylem:** seçili sonucu kopyala — Enter = ikisi (ÜST ve ALT iki satır), Ctrl+1 = ÜST, Ctrl+2 = ALT, Ctrl+Enter = dosyaya git. ↑/↓ arama kutusundayken seçimi taşır.
- Kopyalama düğmeleri seçili/üzerine gelinen satırda görünür (sakin, ghost); her zaman klavyeyle ulaşılabilir. `has-lower` yoksa ALT ve İkisi düğmeleri gizlenir, ALT satırında muted "Alt KJ yok".
- Vurgu: `hit` parçaları accent alt-zemin veya accent renk + semibold (DESIGN.md token'ları); sarı highlighter yok.
- Toast: sayfanın altında küçük, kendiliğinden kaybolan bilgi (modal değil).

## Durumlar (her biri için JSON + görüntü)
`first-scan` (indeks yok, tarama sürüyor: ilerleme çubuğu + "Taranıyor: 412 / 1.312 dosya", arama kutusu yine kullanılabilir), `empty-query` (indeks hazır, sorgu boş: kısa yönlendirme + indeks özeti + son eklenen 10 KJ listesi), `results` (40+ sonuç, 3. satır seçili, vurgulu), `no-lower` (tek metinli KJ'ler), `no-results` ("«xqz» için sonuç yok." + "Yazımı kontrol edin veya daha kısa bir kelime deneyin."), `capped` ("İlk 200 sonuç gösteriliyor"), `unreachable` (warning banner: ağ deposu erişilemedi, yerel sonuçlar görünür, Yenile), `skipped` ("7 dosya okunamadı." + Göster açık liste), `index-empty` (depoda hiç KJ yok: "Depoda KJ içeren dosya bulunamadı." + "Depo sayfasından dosya ekleyin."), `copied` (toast görünür), `long-text` (120 karakterlik ÜST/ALT: satır kaydırma, kırpılma yok).

## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui command menu, Linear arama, Windows 11 Fluent (bkz. DESIGN.md).
Tokens: use only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Hierarchy: focal element = arama kutusu ve sonuç listesi; primary action = kopyala (Enter). Secondary content (atlanan dosyalar, indeks ayrıntısı) behind disclosure. Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- use modal dialogs for warnings

Build every state listed above. Accessibility: keyboard (yukarıdaki kısayollar, Tab ile düğmeler), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot each data JSON at 1440×900 light and dark: `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/022/before-<ad>-<tema>.png --size 1440x900 --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (JSON'da `current-page: 1`; app.slint SearchPage özelliklerini dışa açar). Mevcut JSON örnekleri için `docs/agent-tasks/reports/019/` klasörüne bak.
2. Open each screenshot and check: where the eye goes first, alignment, spacing scale, text style count, needless boxes, contrast, banned list.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. Report each round's fixes and paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/pages/search_page.slint`, `ui/pages/search_types.slint`, `ui/app.slint` (yalnız SearchPage bloğu + Arama özelliklerinin dışa açılması + Ctrl+K odak), `ui/components/**` (yalnız ekleme veya geriye uyumlu küçük değişiklik), `docs/agent-tasks/reports/022-report.md`, `docs/agent-tasks/reports/022/**`.
- Dokunma: `ui/pages/{ranking,repo,schedule,settings}_*.slint`, `crates/kaje-app/src/**` (derlenmezse yalnız derlenecek kadar minimal düzelt ve raporla), `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo dosyaları, `docs/DESIGN.md`, `memory-bank/**`. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `slint-viewer --check crates/kaje-app/ui/app.slint` temiz; mevcut `cargo test -p kaje-app` geçer.
- [ ] Sözleşmedeki tüm tip/özellik/geri çağrı adları mevcut (raporda liste).
- [ ] 11 durum × açık/koyu ekran görüntüsü, iki tur.
- [ ] Bileşenlerde ham hex/piksel yok.

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
