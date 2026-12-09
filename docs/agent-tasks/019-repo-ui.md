# 019 — Depo ekranı: gerçek durumlar ve veri arayüzü (plan.md 5.5, .slint kısmı)

**Model:** Gemini 4 Neon (high) — agy
**Bağımlılık:** 012 ✓, 015 ✓ (bileşenler, sıralama sözleşmesi örneği `ui/pages/ranking_types.slint`)
**Paralel güvenli mi:** Evet — ayrı worktree. 017 (GPT) ve 018 (Opus) yalnız Rust çekirdeği yazar. Sen yalnız `crates/kaje-app/ui/**` yazarsın (sıralama dosyalarına dokunma).

## Amaç
Depo sayfasını, Rust tarafının (görev 020) dolduracağı açık bir veri arayüzüyle bütün gerçek durumları gösterecek hale getirmek. Örnek veri yalnız `--load-data` JSON'larında.

## Kullanıcı kararları (bağlayıcı)
- Kökler: yerel klasör **ve** ağ ortak alanı `\\sunucu\paylasim` (birden çok kişi aynı anda kullanır).
- KJ, haber ve tasarım dosyaları düzenli klasörlerde (`{yıl}/{ay}/{gün}/{bülten}` şablonu ayarlardan).
- Dosya ve klasör eklenir, yeniden adlandırılır; silme = **onay + çöp kutusu** (geri alınabilir).
- Tasarımlar her türden olabilir; **önizleme yalnız PDF ve görseller** (png, jpg, bmp, tiff, gif, webp). Diğerleri: ikon + bilgi + "Varsayılan uygulamada aç".
- KJ/haber dosyaları (.docx/.txt) uygulama içinde **metin ve KJ satırı** olarak düzenlenir; tam biçim için **"Word'de aç"**. `.doc` dosyası için "Word ile .docx'e dönüştür".
- Başkası düzenliyorsa: "Şu anda Ayşe Y. düzenliyor" (ad bilinmiyorsa "Şu anda birisi düzenliyor") — **bilgi**, engel değil; düzenleme yine mümkün, yalnız uyarı.

## Önce oku (en fazla 3)
1. `AGENTS.md` ve `docs/DESIGN.md` (bağlayıcı; Depo bölümü)
2. `crates/kaje-app/ui/pages/repo_page.slint` (mevcut örnek kabuk) ve `ui/app.slint`
3. `crates/kaje-app/ui/pages/ranking_types.slint` (sözleşme yazım örneği)

## Veri arayüzü (sözleşme — adları aynen kullan)
`ui/pages/repo_types.slint` içinde export:
- `struct RepoRootItem { id: string, label: string, path: string, network: bool, reachable: bool }`
- `struct TreeNode { path: string, name: string, depth: int, expanded: bool, has-children: bool, loading: bool }`
- `struct RepoEntry { path: string, name: string, is-dir: bool, kind: string /* docx|doc|txt|pdf|image|other|folder */, size-label: string, modified-label: string, editing: string /* "" | "Ayşe Y. düzenliyor" | "Birisi düzenliyor" */ }`
- `struct TrashItem { id: string, name: string, original-path: string, deleted-by: string, deleted-at: string }`
- `struct EditLine { index: int, text: string, is-kj: bool, is-heading: bool, dirty: bool }`
`RepoPage` özellikleri: `in property <[RepoRootItem]> roots`, `in-out property <string> current-root`, `in property <[TreeNode]> tree`, `in property <string> current-path`, `in property <[string]> breadcrumb`, `in property <[RepoEntry]> entries`, `in-out property <int> selected-entry`, `in property <string> preview-kind /* none|image|pdf|text|unsupported */`, `in property <image> preview-image`, `in property <int> pdf-page`, `in property <int> pdf-page-count`, `in property <[EditLine]> edit-lines`, `in property <string> edit-file-name`, `in property <string> editing-banner`, `in property <bool> busy`, `in property <string> busy-label`, `in property <string> error-text`, `in property <[TrashItem]> trash`, `in-out property <bool> trash-open`, `in property <string> template-preview /* "2026/02/04/13 SIRALAMA/KJ" */`.
Geri çağrılar: `select-root(string)`, `toggle-node(string)`, `open-folder(string)`, `select-entry(int)`, `open-entry(int)` (çift tık/Enter), `add-files()`, `add-folder()`, `files-dropped([string])`, `new-folder(string)`, `rename-entry(int, string)`, `delete-entry(int)` (onay UI'da; onaydan sonra çağrılır), `restore-trash(string)`, `purge-trash(string)` (ikinci onay), `open-in-word(int)`, `open-default(int)`, `convert-doc(int)`, `edit-line(int, string)`, `add-kj-line-after(int)`, `delete-line(int)`, `save-edits()`, `discard-edits()`, `pdf-prev()`, `pdf-next()`, `retry-root()`, `refresh()`.

## Ekran
```
┌ Nav ┬───────────────┬───────────────────────────────┬─────────────────────────┐
│     │ Kökler        │ 2026 › ŞUBAT › 04 › 13 SIRAL. │ Önizleme / Düzenleme     │
│     │ ● Yerel       │ [Dosya ekle] [Klasör] [Yeni…] │                          │
│     │ ● \\sunucu\…  │ Ad              Tür  Boyut  …  │ (PDF / görsel / metin)   │
│     │  ▾ 2026       │ ▸ KJ                           │                          │
│     │    ▾ ŞUBAT    │ 04 ŞUBAT.docx  DOCX 48 KB  ⓘ  │ [Word'de aç] [Kaydet]    │
│     │ Çöp kutusu (3)│                                │                          │
└─────┴───────────────┴───────────────────────────────┴─────────────────────────┘
```
- **Odak:** dosya listesi. **Birincil eylem:** listede "Dosya ekle"; düzenleme açıkken "Kaydet".
- Düzenleme görünümü: paragraflar satır satır; KJ satırları (`is-kj`) mono yazı ve ince sol işaret; başlık satırları `body-strong`; kirli satırlar belirgin ama sakin; "Kaydet" / "Vazgeç"; üstte `editing-banner` varsa warning banner (engel değil).
- Silme onayı: küçük satır içi onay veya tek seviye açılır pencere (yıkıcı eylem için kabul edilir): "04 ŞUBAT.docx çöp kutusuna taşınsın mı? Çöp kutusundan geri alınabilir." [Çöp kutusuna taşı] [Vazgeç]. Kalıcı silme ayrıca: "Bu işlem geri alınamaz."
- Çöp kutusu: sol alttan açılan liste (ad, nereden, kim, ne zaman, Geri yükle / Kalıcı sil).

## Durumlar (her biri için JSON + görüntü)
`empty-root` (kök boş: "Bu klasörde dosya yok" + Dosya ekle), `list` (40+ dosya karışık tür, klasörler önce), `preview-image`, `preview-pdf` (sayfa 2/5), `unsupported` (.psd: ikon + bilgi + Varsayılan uygulamada aç), `edit-docx` (KJ satırları, 2 kirli satır, "Şu anda Ayşe Y. düzenliyor" banner'ı), `doc-file` (.doc seçili: "Word ile .docx'e dönüştür"), `unreachable` (ağ kökü erişilemez: danger banner "\\sunucu\paylasim şu anda erişilemiyor. Ağ bağlantısını kontrol edin." + Yeniden dene; yerel kök çalışır), `busy` (tarama sürüyor), `delete-confirm`, `trash-open`, `long-names` (90 karakterlik dosya adı, derin yol breadcrumb kısaltma).

## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui, Linear, Windows 11 Fluent (bkz. DESIGN.md).
Tokens: use only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Hierarchy: focal element = dosya listesi; primary action = "Dosya ekle" (düzenlemede "Kaydet"). Secondary content goes behind disclosure, a side panel, a tab or "tümünü göster". Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- use modal dialogs for warnings (only the delete confirmation may be a single-level dialog)

Build every state listed above. Accessibility: keyboard (↑/↓ liste, Enter aç, F2 yeniden adlandır, Delete sil→onay, Ctrl+S kaydet, Esc vazgeç), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot each data JSON at 1440×900 light and dark: `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/019/before-<ad>-<tema>.png --size 1440x900 --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (JSON'da `current-page` Depo sayfasının indeksi; app.slint RepoPage özelliklerini dışa açar).
2. Open each screenshot and check: where the eye goes first, alignment, spacing scale, text style count, needless boxes, contrast, banned list.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. Report each round's fixes and paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/pages/repo_page.slint`, `ui/pages/repo_types.slint`, `ui/app.slint` (yalnız Depo özelliklerini dışa açmak için), `ui/components/**` (yalnız ekleme veya geriye uyumlu küçük değişiklik), `docs/agent-tasks/reports/019-report.md`, `docs/agent-tasks/reports/019/**`.
- Dokunma: `ui/pages/ranking_*.slint`, `crates/kaje-app/src/**` (derlenmezse yalnız derlenecek kadar minimal düzelt ve raporla), `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo dosyaları, `docs/DESIGN.md`, `memory-bank/**`. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `slint-viewer --check crates/kaje-app/ui/app.slint` temiz; mevcut `cargo test -p kaje-app` geçer.
- [ ] Sözleşmedeki tüm tip/özellik/geri çağrı adları mevcut (raporda liste).
- [ ] 12 durum × açık/koyu ekran görüntüsü, iki tur.
- [ ] Bileşenlerde ham hex/piksel yok.

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
