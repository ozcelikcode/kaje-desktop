# 012 — Slint arayüz kabuğu, token'lar ve bileşenler (plan.md 3.1 + 3.2 + 3.3'ün .slint kısmı)

**Model:** Gemini 4 Neon (high) — agy
**Bağımlılık:** 001 ✓ (kaje-app iskeleti). kaje-core'a bağlanma YOK (Faz 4); bu görevde yalnız görünüm ve örnek veri.
**Paralel güvenli mi:** Evet — ayrı worktree. Başka ajanlar `crates/kaje-core/**` üzerinde çalışıyor; sen yalnız `crates/kaje-app/**` yazarsın.

## Amaç
Kaje Desktop'un kurumsal, sade arayüz kabuğunu kurmak: tasarım token'ları, temel bileşenler, sol gezinme ve beş sayfa iskeleti. Sıralama sayfası örnek (sabit) veriyle gerçekçi görünmeli ki tasarım değerlendirilebilsin.

## Önce oku (en fazla 3)
1. `AGENTS.md`
2. `docs/DESIGN.md` — **bağlayıcı**: ton, token değerleri, ekran planları, yasaklar.
3. `crates/kaje-app/ui/app.slint`, `crates/kaje-app/build.rs`

Slint 1.19.1, stil `fluent`. Slint API'sini hafızadan yazma: docs.slint.dev ve docs.rs/slint/1.19.1 ile doğrula.

## Yapılacaklar
1. `ui/theme.slint`: `export global Theme { in-out property <bool> dark; … }` — DESIGN.md'deki renkler (açık/koyu), boşluk ölçeği, yazı ölçeği, yarıçaplar, hareket süreleri. Bileşenlerde **ham renk/piksel değeri yok**; hepsi `Theme`'den.
2. `ui/components/`: `Button` (primary/secondary/ghost/danger), `TextInput`, `Badge` (success/warning/danger/neutral), `SideNav` + `NavItem`, `Banner` (satır içi uyarı şeridi), `EmptyState` (başlık + açıklama + eylem), `ListRow`, `SectionHeader`, `Dialog` (yalnız onay için). Odak halkası görünür (2 px accent). Fluent std-widgets'i ihtiyaç varsa kullan ama görünüm DESIGN.md'ye uymalı.
3. `ui/pages/`: `RankingPage` (4 sütun: Haber dosyası, KJ blokları, Sıralama, XML çıktı; üst şerit: saat, "Sıradaki: 13:00 Günün İçinden", tanınan sıralama dosyası; bir satır `warning` benzer eşleşme, bir satır `danger` eksik; XML sütununda durum başlığı ve `Kopyala` düğmesi), `SearchPage` (odakta arama kutusu, 3–4 örnek sonuç), `RepoPage` (klasör ağacı + liste + boş önizleme), `SchedulePage` (7 gün sekmesi + bülten tablosu: productContext'teki 8 bülten), `SettingsPage` (form alanları). Örnek veriler Türkçe ve gerçekçi (04 Şubat örneğinden başlıklar alınabilir: `samples/` salt okunur).
4. `ui/app.slint`: `AppWindow` — min 1280×800, sol `SideNav` + içerik; `in-out property <int> current-page`; `in-out property <bool> dark` (Theme'e bağlı). Klavye: Ctrl+1..5 sayfa değiştirir.
5. `ui/gallery.slint`: tüm bileşenleri durumlarıyla gösteren `export component Gallery` (açık/koyu).
6. `src/main.rs`: yalnız pencereyi açar (değişiklik gerekmezse dokunma). Rust tarafında iş mantığı YOK.
7. **Görsel öz-denetim (zorunlu):** `slint-viewer` 1.19.1 kurulu (`~/.cargo/bin/slint-viewer`). Headless ekran görüntüsü:
   `slint-viewer --style fluent --screenshot docs/agent-tasks/reports/012/<ad>.png --size 1440x900 --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint`
   (`--load-data` ile `current-page` ve `Theme.dark` ayarla). Her sayfa için açık ve koyu, ayrıca Gallery. Kontrol için `slint-viewer --check` kullanılabilir.

## Design quality bar (mandatory)

Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui (nötr gri, 1 px ayraç, küçük yarıçap, net odak), Linear (dar sol gezinme, her sayfa tek iş, yoğun listeler), Windows 11 Fluent (sistem yazı tipi, odak görünürlüğü).
Tokens: use only `ui/theme.slint` (`Theme` global, değerleri docs/DESIGN.md'den). Do not invent colors, font sizes, radii or shadows.
Hierarchy: Sıralama sayfasında tek odak = XML çıktı sütununun durum başlığı; tek birincil eylem = `Kopyala`. Secondary content goes behind disclosure, a side panel, a tab or "tümünü göster". Do not remove any information.

Do not:
- add cards, borders or shadows for decoration, or draw a card inside a list section
- use more than 4 text styles on a screen; use color only for interaction and state
- use gradient text, purple/blue gradients, glass blobs, glow, emoji icons, hover-scale on every card, fade-up on every section, eyebrow labels, middle-dot meta strings
- write placeholder or marketing copy; write real, specific Turkish text in sentence case
- center everything; align to a shared grid and the spacing scale 4/8/12/16/24/32/48

Build every state: empty (with action), error (with recovery), very long text (Turkish headlines up to 120 characters), 60+ rows.
Accessibility: keyboard navigation, contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, reduced motion, text scaling without clipping.

## Visual self-review (mandatory before reporting)

1. Screenshot every page at 1440×900, light and dark, plus the Gallery. Save to `docs/agent-tasks/reports/012/before-*.png`.
2. Open each screenshot and check: where the eye goes first, alignment to shared edges, spacing only from the scale, number of text styles, needless boxes or lines, contrast, and the banned list above.
3. Fix the 3–5 most important issues; screenshot again as `after-*.png`. At least two rounds.
4. In the report, list each round's fixes and the before/after paths.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/**`, `crates/kaje-app/src/main.rs` (yalnız gerekirse), `crates/kaje-app/build.rs` (yalnız gerekirse), `docs/agent-tasks/reports/012-report.md`, `docs/agent-tasks/reports/012/**`.
- Dokunma: `crates/kaje-core/**`, `crates/kaje-platform/**`, Cargo.toml'lar (yeni bağımlılık YOK), `legacy/**`, `samples/**` (salt okunur), `memory-bank/**`, `docs/DESIGN.md`, `tools/**`. git ile durum değiştiren komut YOK.

## Kabul kriterleri
- [ ] `cargo build -p kaje-app` ve `cargo clippy -p kaje-app -- -D warnings` temiz; `cargo fmt --all --check` temiz.
- [ ] `slint-viewer --check crates/kaje-app/ui/app.slint` hatasız.
- [ ] 5 sayfa × açık/koyu + Gallery ekran görüntüleri, iki tur (before/after).
- [ ] Bileşenlerde ham hex/piksel yok (`grep -rn "#[0-9A-Fa-f]\{6\}" crates/kaje-app/ui --include=*.slint` yalnız `theme.slint`'te sonuç verir).

## Report rules

For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence (command and decisive output line, or screenshot path). Never mark PASS without running the check. List everything you skipped and why.
