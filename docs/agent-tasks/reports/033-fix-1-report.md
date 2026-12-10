# 033-fix-1 — Arayüz Disiplini İkinci Tur Raporu

**Görev:** `docs/agent-tasks/033-fix-1.md` (kurallar: `docs/agent-tasks/033-ui-discipline.md`)
**Tarih:** 2026-12-10
**Kapsam:** Yalnız `crates/kaje-app/ui/**` ve `docs/agent-tasks/reports/033/after-*.png` (Rust kaynakları, `kaje-core`, `kaje-platform`, `Cargo.*`, `memory-bank` değiştirilmedi; durum değiştiren git komutu çalıştırılmadı; 4 sütun korundu).

---

## 1. Kabul Kriterleri (1–7 + Teknik Kontroller)

| # | Kriter | Durum | Kanıt |
|---|---|---|---|
| 1 | **Sütun başlıkları tek hizada (48 px):** dört sütunda aynı 48 px tek satır başlık (sol: gövde-güçlü, sağ: tek sayaç/eylem); Sıralama'da arama + "Yalnız eksik" başlık altında 40 px araç satırında; XML'de özet tek satır + Kopyala sağda | **PASS** | `theme.slint` (`column-header-height: 48px`), `ranking_page.slint`, `text_input.slint` (`compact: true`). Görüntüler: `docs/agent-tasks/reports/033/after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1920x1080-light.png`, `after-ranking-dolu-1093x614-light.png`, `after-ranking-bos-1280x720-light.png`. Dört başlık (`Dosyalar 3 dosya`, `KJ blokları 8 blok`, `Sıralama 23 satır`, `22/23 satır aktarıldı 1 eksik / 1 benzer [Kopyala]`) tek 48 px çizgide; arama + `Yalnız eksik` altında 40 px şeritte. |
| 2 | **Kart içinde kart yok:** KJ bloklarındaki turuncu karışma kutusu kaldırıldı; blok satırı altında en fazla 2 px sol çizgi + tek satır (`⚠ İkinci haber olabilir  Böl  Neden?`), açıklama yalnız `Neden?` açılınca | **PASS** | `ranking_page.slint` (`InlineTextAction` + şeffaf şerit + 2 px `Theme.nav-indicator-width` sol çizgi; `finding.detail` ve `finding.reasons` yalnız `is-expanded` iken görünür). Görüntüler: `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1920x1080-light.png` (`FAS'TA SEL FELAKETİ` altında tek satırda kırpılmadan `⚠ İkinci haber olabilir  Böl  Neden?`). |
| 3 | **Uyarı paneli içeriği zıplatmaz:** "N uyarı" açılınca sütunların üstüne binen overlay panel olur; en fazla 3 satır görünür, fazlası kaydırılır; Esc kapatır | **PASS** | `ranking_page.slint` (overlay panel `y: Theme.row-height`, dış tıklama kapatma + `ScrollView` üst sınırı `Theme.column-header-height * 3` = 144 px = 3 satır, `Esc` bağlantısı `app.slint` + `ranking_page.slint`). Görüntü karşılaştırması: `after-ranking-dolu-1280x720-light.png` vs `after-ranking-uyarilar-acik-1280x720-light.png` — alt sütunlar (`FAS'TA SEL FELAKETİ`, 3–18. sıralama satırları, XML satırları) tek piksel aşağı kaymıyor. |
| 4 | **Üst çubukta tek vurgu:** "Yeniden sırala", "Otomatik" ve "⋯" çerçevesiz ghost; dolu tek düğme Kopyala; "Uyumlu" uyumluyken küçük muted ✓ ikonu, yalnız sorun varken çip | **PASS** | `ranking_page.slint` (`variant: "ghost"`, çerçevesiz `auto-trigger` ve `more-trigger`, `ranking-status == "Uyumlu"` iken `Theme.text-muted` `check` ikonu + tooltip, sorun varken `Badge`). Görüntüler: `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-otomatik-menu-acik-1280x720-light.png`, `after-ranking-bos-1280x720-light.png`. |
| 5 | **Satır tipografisi:** Sıralama satırları 40 px, başlık gövde ağırlığında, yalnız kısmi eşleşmelerde eşleşen sözcükler gövde-güçlü; eksik satırı 2 px sol çizgi + çok hafif ton; KJ blok satırında başlık + meta, mono ÜST/ALT yalnız seçili blokta | **PASS** | `theme.slint` (`danger-row-tint`, `warning-row-tint`), `list_row.slint` (`compact: true` 40 px, hafif ton + 2 px sol şerit), `ranking_page.slint` (`has-unmatched-token`, seçili blokta mono ÜST/ALT, seçilmemişte yalnız başlık + meta). Görüntüler: `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1920x1080-light.png`. |
| 6 | **Erişilebilirlik:** tüm muted yazılar `Theme.text-muted` ve ≥ 12 px (`font-caption: 13px`); kapat × düğmeleri ≥ 32 px (`36×36 px`); kısaltılan satır başlıklarında tam metin tooltip + `accessible-label` | **PASS** | `theme.slint` (`font-caption: 13px`, `text-muted` kontrastı açıkta 7,56:1 / koyuda 7,86:1), `button.slint` (`min/preferred` 36×36 px), `banner.slint`, `list_row.slint` (`accessible-name` → `accessible-label`), `ranking_page.slint` (`saved-label` ve `xml-status-meta` → `Theme.text-muted`; `file.name`, `block.headline`, `row.header`, XML özeti için `Tooltip` + `accessible-name`; `InlineTextAction` ≥ 32 px), `repo_page.slint` (`accessible-name: entry.name`). Görüntüler: `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1093x614-light.png`, `after-settings-1280x720-light.png`. |
| 7 | **Sayfalar arası:** Bülten Planı'nda gün sekmeleri ile gün başlığı birleşir (ayrı gün başlığı kalkar, eylemler sekme satırının sağına); Ayarlar ve Bilgi başlık bölgesi diğer sayfalarla aynı 52 px yükseklik/boşlukta | **PASS** | `schedule_page.slint` (ayrı `Çarşamba 5 bülten` satırı kaldırıldı; `Hafta içine uygula` + `Bülten ekle` 52 px sekme satırının sağında, tablo kenarlarıyla tam hizalı), `settings_page.slint` ve `info_page.slint` (52 px tam genişlik başlık, `space-16` yatay başlık boşluğu, `space-24` gövde üst boşluğu, `alignment: start` ile 1920×1080'de dikey esneme giderildi). Görüntüler: `after-schedule-1280x720-light.png`, `after-schedule-1920x1080-light.png`, `after-settings-1280x720-light.png`, `after-settings-1920x1080-light.png`, `after-info-1280x720-light.png`, `after-info-1920x1080-light.png`. |
| T | **`fmt`, `clippy -D warnings`, `cargo build -p kaje-app`, `cargo test -p kaje-app`, `slint-viewer --check` temiz; `/tmp/kaje-target-033b` silindi** | **PASS** | Tüm komutlar çıkış 0 ile geçti (aşağıdaki Bölüm 3'te ham özet). |

---

## 2. Görsel Öz-Denetim (2 Tur)

### Tur 1 → Tur 2 tespitleri ve düzeltmeleri
1. **1280×720'de karışma satırının elide olması (`after-ranking-dolu-1280x720-light.png`):** Tur 1'de `KJ blokları` sütunu 232 px kaldığı için `⚠ İkinci haber ola...` biçiminde son 3 harf kesiliyordu. Tur 2'de `col-files-w` (`0.165`, min `176 px`), `col-xml-w` (`0.335`), `KJ blokları` (`stretch: 1.06`) ve `col-num-width` (`24 px`) dengelenerek 1280×720'de hem `⚠ İkinci haber olabilir  Böl  Neden?` hem XML tek satır başlığı (`22/23 satır aktarıldı  1 eksik / 1 benzer  [Kopyala]`) kesintisiz sığdırıldı ve `Sıralama` sütunu başlık alanı genişletildi.
2. **Uyarı overlay alt ayrımı (`after-ranking-uyarilar-acik-1280x720-light.png`):** Açılır uyarı panelinin alt çizgisi `Theme.border-strong` yapılarak alttaki beyaz sütun içeriğinden görsel ayrımı netleştirildi.
3. **Bülten Planı sekme-tablo sol hizası (`after-schedule-1280x720-light.png`):** Tur 1'de `compact-tabs` eşiği 1200 px olduğundan 1280×720'de `Pazartesi` (8 px sol boşluk) ile `Bülten adı` (12 px sol boşluk) arasında 4 px kayma vardı. Eşik `Theme.breakpoint-toolbar-wrap` (1000 px) yapılarak 1280×720 ve 1920×1080'de piksel-piksel dikey hiza sağlandı.
4. **1920×1080 Bilgi sayfası dikey satır esnemesi (`after-info-1920x1080-light.png`):** `info_page.slint` ve `settings_page.slint` kaydırma gövdesindeki `VerticalLayout`'a `alignment: start` eklendi; satırlar yüksek çözünürlükte artık doğal 40 px yüksekliğini koruyor.

---

## 3. Çalıştırılan Komutlar ve Çıktıları

- `~/.cargo/bin/slint-viewer --check crates/kaje-app/ui/app.slint` → 0 uyarı, 0 hata (`APP_SLINT_CLEAN`)
- `~/.cargo/bin/slint-viewer --check crates/kaje-app/ui/gallery.slint` → 0 uyarı, 0 hata (`GALLERY_SLINT_CLEAN`)
- Token & tipografi taraması (`crates/kaje-app/ui/` dışı ham renk/px, `weight-medium`, `font-display`) → 0 ihlal (`TOKENS_CLEAN`, `TYPOGRAPHY_4_STYLES_CLEAN`)
- `cargo fmt --all --check` → çıkış 0 (`FMT_OK`)
- `CARGO_TARGET_DIR=/tmp/kaje-target-033b cargo build -p kaje-app` → çıkış 0 (`BUILD_OK`)
- `CARGO_TARGET_DIR=/tmp/kaje-target-033b cargo clippy -p kaje-app -- -D warnings` → çıkış 0 (`CLIPPY_OK`)
- `CARGO_TARGET_DIR=/tmp/kaje-target-033b cargo test -p kaje-app` → çıkış 0 (`46 passed; 0 failed; 5 ignored`)
- `rm -rf /tmp/kaje-target-033b` → silindi doğrulandı (`TARGET_DIR_DELETED`)

---

## 4. Değişen Dosyalar

- `crates/kaje-app/ui/theme.slint`
- `crates/kaje-app/ui/components/banner.slint`
- `crates/kaje-app/ui/components/button.slint`
- `crates/kaje-app/ui/components/list_row.slint`
- `crates/kaje-app/ui/components/text_input.slint`
- `crates/kaje-app/ui/pages/ranking_page.slint`
- `crates/kaje-app/ui/pages/schedule_page.slint`
- `crates/kaje-app/ui/pages/settings_page.slint`
- `crates/kaje-app/ui/pages/info_page.slint`
- `crates/kaje-app/ui/pages/repo_page.slint`
- `docs/agent-tasks/reports/033/after-*.png` (18 ekran görüntüsü güncellendi)
- `docs/agent-tasks/reports/033-fix-1-report.md`

## 5. Açık Kalan Riskler
- Uyarı overlay panelinde 4+ uyarılı kaydırma, `Esc` ile overlay/menü kapatma, `Tooltip` hover davranışı ve Windows %125/%150 DPI ölçeklemesi macOS headless `slint-viewer` ortamında statik görüntüler ve kod incelemesiyle doğrulandı; Windows üzerinde kısa bir canlı etkileşim testi önerilir.
