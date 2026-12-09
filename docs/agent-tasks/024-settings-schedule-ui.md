# 024 — Ayarlar, Bülten Planı ve Hakkında ekranları: gerçek durumlar ve veri arayüzü (plan.md 7.2, 7.3; .slint kısmı)

**Model:** Gemini 4 Neon (high) — agy
**Bağımlılık:** 012 ✓ (kabuk), sözleşme örnekleri `ui/pages/repo_types.slint`
**Paralel güvenli mi:** Evet — ayrı worktree. 022 (Neon, Arama) aynı anda `app.slint`'in SearchPage kısmına dokunur: sen `app.slint`'te yalnız SchedulePage ve SettingsPage bloklarını ve onların özelliklerinin dışa açılmasını değiştir. 021/023 yalnız Rust yazar.

## Amaç
`schedule_page.slint` ve `settings_page.slint` sabit örnek veriyle çalışan kabuklar. Onları, Rust tarafının (görev 025) dolduracağı açık veri arayüzlerine bağlayıp bütün gerçek durumları göstermek. Ayarlar sayfasının altına **Hakkında** bölümü eklenir. Örnek veri yalnız `--load-data` JSON'larında.

## Kullanıcı kararları (bağlayıcı)
- **Bülten Planı:** haftalık 7 günlük plan; her gün ayrı düzenlenir (Cumartesi ve Pazar farklı olabilir). Tarihe özel istisnalar (o gün bülten ekle / kaldır / saatini değiştir). Gece bülteni yok. Varsayılanlar: Hayırlı Sabahlar 08.00–10.50, Öğle Arası 12.00–12.25, Günün İçinden 13.00–14.40, Gün Ortası 15.00–15.25, Dünya Bülteni 16.00–16.25, 5 Bülteni 17.00–17.25, Ana Haber'e Doğru 18.00–18.25, Ana Haber 19.00–19.50. Hepsi düzenlenebilir. Her bültenin dosya adı tanıma için **takma adları** var (ör. "SABAH, 08").
- Saat kontrolü yalnız uyarır, hiçbir zaman engellemez (bu ekranda yalnız plan düzenlenir).
- **Ayarlar:** depo kökleri (yerel klasörler + ağ `\\sunucu\paylasim`, birden çok), klasör şablonu (`{yıl}/{ay}/{gün}/{bülten}/{tür}`, ay sayı veya Türkçe ad) ve canlı örnek yol, XML çıktı dosyası, XML `type` değeri, XML etiket harf biçimi (`<news>` / `<NEWS>`), tema (Sistem/Açık/Koyu), KJ arama yeniden tarama sıklığı (dakika, 0 = kapalı). **Dolgu kelimeleri ayarı YOK** (sabit liste; mevcut kabuktaki alanı kaldır).
- Geçersiz girişte satır içi hata (alanın altında), kaydetme düğmesi pasif değil ama kaydetme hatayı gösterir.

## Önce oku (en fazla 3)
1. `AGENTS.md` ve `docs/DESIGN.md` (Bülten Planı ve Ayarlar bölümleri)
2. `crates/kaje-app/ui/pages/{schedule_page,settings_page}.slint` ve `ui/app.slint`
3. `crates/kaje-app/ui/pages/repo_types.slint` (sözleşme yazım örneği)

## Veri arayüzü (sözleşme — adları aynen kullan)
`ui/pages/settings_types.slint` içinde export:
- `struct BulletinRow { id: string, name: string, start: string /* "08:00" */, end: string, aliases: string /* "SABAH, 08" */, error: string }`
- `struct ExceptionChangeRow { kind: string /* add|remove|reschedule */, bulletin-id: string, name: string, start: string, end: string, error: string }`
- `struct ExceptionRow { date: string /* "23.04.2026" */, weekday-label: string, changes: [ExceptionChangeRow], error: string }`
- `struct RepoRootRow { label: string, path: string, network: bool, error: string }`

`SchedulePage`: `in property <[string]> day-names` (Pazartesi…Pazar), `in-out property <int> active-day` (0 = Pazartesi), `in property <int> today-index`, `in property <[BulletinRow]> day-bulletins` (etkin günün), `in property <[string]> bulletin-choices` (istisna için bülten adları), `in property <[ExceptionRow]> exceptions`, `in property <string> plan-error`, `in property <bool> dirty`, `in property <string> status-text /* "Kaydedildi 14:32" */`.
Geri çağrılar: `select-day(int)`, `edit-bulletin(int, string /* name|start|end|aliases */, string)`, `add-bulletin()`, `remove-bulletin(int)`, `copy-day-to-weekdays()` ("Bu günü hafta içine uygula"), `add-exception(string /* tarih */)`, `remove-exception(int)`, `add-exception-change(int, string /* kind */)`, `edit-exception-change(int, int, string /* bulletin|start|end */, string)`, `remove-exception-change(int, int)`, `save-plan()`, `discard-plan()`, `reset-defaults()` (onaylı).

`SettingsPage`: `in property <[RepoRootRow]> repo-roots`, `in-out property <string> folder-template`, `in-out property <bool> month-names` (ay Türkçe adla), `in property <string> template-preview /* "2026/ŞUBAT/04/13 SIRALAMA/KJ" */`, `in property <string> template-error`, `in-out property <string> xml-output-path`, `in property <string> xml-output-error`, `in-out property <string> xml-type`, `in-out property <bool> tag-uppercase`, `in-out property <int> theme-index /* 0 sistem 1 açık 2 koyu */`, `in-out property <string> rescan-minutes`, `in property <string> rescan-error`, `in property <bool> dirty`, `in property <string> status-text`, `in property <string> config-warning /* bozuk dosya yedeklendi uyarısı */`, `in property <string> version-label /* "Kaje Desktop 0.1.0-beta" */`.
Geri çağrılar: `add-repo-root()`, `remove-repo-root(int)`, `edit-repo-root-label(int, string)`, `browse-repo-root(int)`, `browse-xml-output()`, `template-edited()`, `save-settings()`, `discard-settings()`, `open-config-folder()`, `open-licenses()`.

## Ekranlar
- **Bülten Planı:** üstte gün sekmeleri (bugün işaretli), altında etkin günün bülten tablosu (Ad, Başlangıç, Bitiş, Takma adlar, sil); satır içi düzenleme; hatalı satırda alanın altında danger metin ("Başlangıç bitişten önce olmalı", "Ana Haber ile çakışıyor"). Altında ayrı bölüm "Tarihe özel istisnalar": tarih + değişiklik listesi (Ekle / Kaldır / Saat değiştir). Sayfa altında sabit eylem çubuğu: dirty ise "Kaydet" (birincil) + "Vazgeç"; "Varsayılanlara dön" ikincil, onaylı. **Odak:** gün tablosu. **Birincil eylem:** Kaydet.
- **Ayarlar:** tek sütun, bölümler: Depo, Klasör düzeni (şablon + canlı örnek + değişken listesi), XML çıktısı, Görünüm, KJ Arama, Hakkında. Hakkında bölümünde sürüm, "Üçüncü taraf lisansları" düğmesi ve Slint atfı: Slint 1.19 `std-widgets.slint` içinde `AboutSlint` bileşeni varsa onu kullan (Slint royalty-free lisansı atıf istiyor; dokümanda doğrula ve rapora kaynak yaz), yoksa raporda belirt. **Birincil eylem:** Kaydet (yalnız dirty iken vurgulu).

## Durumlar (her biri için JSON + görüntü)
Bülten Planı: `weekday` (Çarşamba, 8 bülten), `weekend` (Cumartesi farklı, 4 bülten), `row-errors` (bir satırda çakışma, birinde ters saat), `exceptions` (3 istisna; ekle/kaldır/saat değiştir), `dirty` (kaydedilmemiş değişiklik), `empty-day` (Pazar boş: "Bu gün için bülten yok." + Bülten ekle).
Ayarlar: `default` (1 yerel + 1 ağ kökü), `errors` (geçersiz şablon, göreli XML yolu, rescan 5000), `config-warning` (bozuk dosya yedeklendi uyarısı), `dirty`, `about` (Hakkında'ya kaydırılmış).

## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui, Linear, Windows 11 Fluent (bkz. DESIGN.md).
Tokens: use only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Hierarchy: focal element = gün tablosu (Bülten Planı), ayar bölümleri (Ayarlar); primary action = Kaydet. Secondary content goes behind disclosure, a side panel, a tab or "tümünü göster". Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- use modal dialogs for warnings (only "Varsayılanlara dön" confirmation may be a single-level dialog)

Build every state listed above. Accessibility: keyboard (Tab sırası, Ctrl+S kaydet, Esc vazgeç, ←/→ gün sekmeleri), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot each data JSON at 1440×900 light and dark: `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/024/before-<ad>-<tema>.png --size 1440x900 --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (JSON'da `current-page` Bülten Planı = 3, Ayarlar = 4; app.slint ilgili sayfa özelliklerini dışa açar).
2. Open each screenshot and check: where the eye goes first, alignment, spacing scale, text style count, needless boxes, contrast, banned list.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. Report each round's fixes and paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/pages/{schedule_page,settings_page}.slint`, `ui/pages/settings_types.slint`, `ui/app.slint` (yalnız SchedulePage/SettingsPage blokları + özelliklerin dışa açılması), `ui/components/**` (yalnız ekleme veya geriye uyumlu küçük değişiklik), `docs/agent-tasks/reports/024-report.md`, `docs/agent-tasks/reports/024/**`.
- Dokunma: `ui/pages/{ranking,repo,search}_*.slint`, `crates/kaje-app/src/**` (derlenmezse yalnız derlenecek kadar minimal düzelt ve raporla), `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo dosyaları, `docs/DESIGN.md`, `memory-bank/**`. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `slint-viewer --check crates/kaje-app/ui/app.slint` temiz; mevcut `cargo test -p kaje-app` geçer.
- [ ] Sözleşmedeki tüm tip/özellik/geri çağrı adları mevcut (raporda liste).
- [ ] 11 durum × açık/koyu ekran görüntüsü, iki tur.
- [ ] Bileşenlerde ham hex/piksel yok.

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
