# 015 — Sıralama ekranı: gerçek durumlar ve veri arayüzü (plan.md 4.2, kullanıcı kararlarıyla güncel)

**Model:** Gemini 4 Neon (high) — agy
**Bağımlılık:** 012 ✓ (kabuk, token'lar, bileşenler main'de)
**Paralel güvenli mi:** Evet — ayrı worktree. 013 (Opus) aynı anda `crates/kaje-core/**` yazar. Sen yalnız `crates/kaje-app/ui/**` yazarsın.

## Amaç
Sıralama sayfasını, Rust tarafının (Faz 4.3) dolduracağı **açık bir veri arayüzü** ile gerçek iş akışının bütün durumlarını gösterecek hale getirmek. Örnek veri yerine `in property` modelleri kullanılır; örnek veriler yalnız ekran görüntüsü için `--load-data` JSON'larında durur.

## Önce oku (en fazla 3)
1. `AGENTS.md` (kural 6, 7)
2. `docs/DESIGN.md` (bağlayıcı) ve `memory-bank/productContext.md` §1–§2
3. `crates/kaje-app/ui/pages/ranking_page.slint` ve `ui/app.slint`

## Veri arayüzü (sözleşme — adları aynen kullan; Rust tarafı buna göre bağlanacak)
`ui/pages/ranking_types.slint` içinde export:
- `struct NewsFile { name: string, detail: string /* "23 haber, 64 KJ" */, warning: string /* boşsa yok */ }`
- `struct KjBlock { headline: string, kj-count: int, lines: [string], source: string, used-by: string /* "3" veya "" */ }`
- `struct Token { text: string, matched: bool }`
- `struct RankingRow { order: string, header: string, tokens: [Token], quality: string /* exact|review|low|missing|manual|duplicate */, block-index: int /* -1 yok */, note: string /* "Tekrar: 2. satır" vb. */ }`
- `struct Suggestion { block-index: int, headline: string, score-label: string /* "%72" */, used-by: string }`
- `struct Banner { kind: string /* warning|danger|info */, text: string }`
`RankingPage` özellikleri: `in property <[NewsFile]> news-files`, `<[KjBlock]> blocks`, `<[RankingRow]> rows`, `<string> ranking-file-name`, `<string> ranking-status` (ör. "Uyumlu" / "Uyarı"), `<[Banner]> banners`, `<string> xml-text`, `<string> summary-title` ("22/23 satır aktarıldı"), `<int> missing-count`, `<int> review-count`, `<string> saved-label` ("Kaydedildi 13:02 · …\cikti.xml" — orta nokta yerine ayrı alanlar kullan), `<string> clock`, `<string> next-bulletin`, `in-out property <int> selected-row`, `<[Suggestion]> suggestions`, `<bool> busy`.
Geri çağrılar: `add-news-files()`, `remove-news(int)`, `add-ranking-file()`, `select-row(int)`, `pick-suggestion(int /* row */, int /* block */)`, `show-all-blocks(int /* row */)`, `save-manual(int /* row */, [string] /* üst */, [string] /* alt */)`, `copy-xml()`, `search-rows(string)`, `toggle-only-missing(bool)`.

## Yapılacaklar
1. Yukarıdaki tipler ve `RankingPage` arayüzü; sayfa tamamen modellerden çizilir.
2. **Yan panel (satır seçilince, sağdan açılır, XML sütununun üstüne):** seçili satırın başlığı; eşleşen blok + KJ'leri; **En yakın öneriler** (en çok 5, skor etiketi, başka satırda kullanılıyorsa "3. satırda kullanılıyor" notu); **Tüm KJ blokları** düğmesi → filtrelenebilir tam liste (60+ öğe); **Manuel KJ** bölümü: ÜST/ALT KJ kutu çiftleri, "Satır ekle", "Kaydet" (biri boşsa satır içi hata: "Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı").
3. **Uyarılar:** sayfanın üstünde satır içi `Banner` listesi (modal YOK, engelleme YOK): ör. "Şu an 15:00 Gün Ortası bülteninin sıralamasını almalısınız; yüklenen: 16 SIRALAMA" (warning), "Dosya tarihi bugünle uyuşmuyor (dosya: 03.02, bugün: 04.02)" (warning).
4. **Durumlar:** boş (hiç dosya yok — iki sütunda "Dosya ekle" yönlendirmesi), yalnız haber yüklü, yükleniyor (`busy`), bozuk dosya (danger banner + ne yapılacağı), tekrar satırı (`duplicate`, muted + not), manuel satır (`manual` rozeti), 60+ satır, 120 karakterlik başlık.
5. Sürükle-bırak: Slint 1.19.1'de dosya bırakma desteğini dokümandan doğrula; varsa `files-dropped` benzeri geri çağrı ekle, yoksa raporla (Rust tarafında pencere olayıyla çözülecek).
6. Klavye: ↑/↓ satır seçimi, Enter yan paneli açar, Esc kapatır, Ctrl+Shift+C kopyala, Ctrl+O haber dosyası ekle.
7. Ekran görüntüsü JSON'ları: `docs/agent-tasks/reports/015/data-*.json` — `empty`, `loaded` (04 Şubat benzeri 23 satır), `warnings` (yanlış bülten + yanlış tarih), `side-panel` (eksik satır seçili, öneriler açık), `all-blocks`, `manual-error`, `long` (60+ satır, uzun başlıklar). Her biri açık/koyu.

## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui, Linear, Windows 11 Fluent (bkz. DESIGN.md).
Tokens: use only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Hierarchy: odak = XML sütunu durum başlığı; birincil eylem = `Kopyala`. Yan panel açıkken birincil eylem panelde "Kaydet"/"Bu bloğu kullan". Secondary content goes behind disclosure, a side panel, a tab or "tümünü göster". Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- use modal dialogs for warnings; warnings are inline banners

Build every state listed above. Accessibility: keyboard, contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot each data JSON at 1440×900 light and dark: `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/015/before-<ad>-<tema>.png --size 1440x900 --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (JSON'da `current-page: 0` ve sayfa özellikleri; app.slint gerekirse RankingPage özelliklerini dışa açar).
2. Open each screenshot and check: where the eye goes first, alignment, spacing scale, text style count, needless boxes, contrast, banned list.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. Report each round's fixes and paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/**`, `docs/agent-tasks/reports/015-report.md`, `docs/agent-tasks/reports/015/**`.
- Dokunma: `crates/kaje-core/**`, `crates/kaje-app/src/**` (Rust bağlama Faz 4.3'te), Cargo.toml'lar, `docs/DESIGN.md`, `memory-bank/**`. git ile durum değiştirme yok. `src/main.rs` yeni özellikler yüzünden derlenmezse yalnız derlenecek kadar minimal düzelt ve raporla.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `slint-viewer --check crates/kaje-app/ui/app.slint` temiz.
- [ ] Sözleşmedeki tüm tip/özellik/geri çağrı adları mevcut (raporda liste).
- [ ] 7 durum × açık/koyu ekran görüntüsü, iki tur.
- [ ] Bileşenlerde ham hex/piksel yok (yalnız theme.slint).

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
