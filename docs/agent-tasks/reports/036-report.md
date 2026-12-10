# 036 Rapor — %100 ölçek, KJ Arama önizlemesi, sade Ayarlar, tek liste Sıralama

**Tarih:** 2026-12-10  
**Çalışma ağacı:** `/Users/ozcelik/dev/pro-cg/kaje-wt-036`

## Kabul ölçütleri

| # | Ölçüt | Durum | Kanıt |
|---|---|---|---|
| 1 | **Ölçek %100** (`theme.slint` beta.1 değerleri + içerik genişlik sınırlarının kaldırılması, tüm sayfalarda kırpma/taşma yok) | **PASS** | `crates/kaje-app/ui/theme.slint`, `after-ranking-dolu-1920x1080-light.png`, `after-ranking-dolu-1093x614-light.png`, `after-search-liste-1920x1080-light.png`, `after-repo-1280x720-light.png`, `after-repo-1920x1080-light.png`, `after-schedule-1280x720-light.png`, `after-schedule-1920x1080-light.png`, `after-info-1280x720-light.png` |
| 2 | **KJ Arama önizlemesi** (sağ panel ~360–400 px, yalnız seçili KJ — büyük non-mono ÜST/ALT KJ, haber başlığı, kaynak meta, kopyalama + Dosyaya git eylemleri, dosya içeriği yok, Esc/× kapatır, seçim yokken tam genişlik) | **PASS** | `crates/kaje-app/ui/pages/search_page.slint`, `after-search-liste-1280x720-light.png`, `after-search-liste-1280x720-dark.png`, `after-search-liste-1093x614-light.png`, `after-search-onizleme-1280x720-light.png`, `after-search-onizleme-1280x720-dark.png`, `after-search-onizleme-1093x614-light.png`, `after-search-onizleme-1920x1080-light.png` |
| 3 | **Ayarlar sade** (tek sütun, sola hizalı, Çıktı / Otomasyon / Bildirim (`bulletin-notify-enabled`, `bulletin-notify-minutes`, `bulletin-notify-changed(bool,int)`) / Arama / Görünüm (+ Depo), her ayar tek satır, kart/iç içe kutu yok, `Kaydet` yalnız değişiklik varken etkin) | **PASS** | `crates/kaje-app/ui/pages/settings_page.slint`, `crates/kaje-app/ui/app.slint`, `after-settings-1280x720-light.png`, `after-settings-1280x720-dark.png`, `after-settings-1093x614-light.png`, `after-settings-1920x1080-light.png` |
| 4 | **Sıralama — tek liste odaklı** (tek üst satır + tek birincil `Kopyala`, üstte dosya çipleri + `+ Dosya` + özet, 40 px tam genişlik sıralama satırları, sağ üstte `Yalnız eksik` + arama, satıra tıklayınca sağ inceleme paneli (eşleşen KJ, karışma/Böl, öneriler, tüm bloklar, manuel KJ), `XML'i göster` → sağ XML paneli, 033 uyarı özeti/overlay + Otomatik + ⋯ menüleri + tam sayfa sürükle-bırak) | **PASS** | `crates/kaje-app/ui/pages/ranking_page.slint`, `after-ranking-dolu-1280x720-light.png`, `after-ranking-dolu-1280x720-dark.png`, `after-ranking-dolu-1093x614-light.png`, `after-ranking-dolu-1920x1080-light.png`, `after-ranking-panel-acik-1280x720-light.png`, `after-ranking-panel-acik-1280x720-dark.png`, `after-ranking-panel-acik-1093x614-light.png`, `after-ranking-panel-mix-1280x720-light.png`, `after-ranking-xml-acik-1280x720-light.png`, `after-ranking-xml-acik-1280x720-dark.png`, `after-ranking-xml-acik-1093x614-light.png`, `after-ranking-xml-acik-1920x1080-light.png`, `after-ranking-bos-1280x720-light.png` |
| 5 | **Derleme, biçim, lint ve testler** (`fmt`, `clippy -p kaje-app -D warnings`, `cargo test -p kaje-app`, `slint-viewer --check`) | **PASS** | Tüm komutlar çıkış kodu 0 ile temiz geçti (aşağıda çıktılar). `/tmp/kaje-target-036` silindi. |

## Değişen dosyalar

- `crates/kaje-app/ui/theme.slint`: Beta.1 %100 ölçeğine dönüldü (`font-caption: 12px`, `font-mono: 13px`, `font-body: 14px`, `font-title: 18px`, `font-display: 24px`; `control-height: 32px`, `row-height: 36px`, `header-height: 48px`, `icon-sm: 14px`, `icon-md: 16px`, `icon-lg: 20px`); `list-max-width`, `workspace-max-width`, `search-max-width`, `form-max-width` kaldırıldı; `ranking-row-height` (40 px), `search-preview-*`, `ranking-panel-*`, `settings-*` token'ları eklendi.
- `crates/kaje-app/ui/pages/search_page.slint`: İçerik genişlik sınırı kaldırıldı; sonuç satırları sadeleştirildi; satıra tıklandığında listenin sağında açılan KJ önizleme paneli (`preview-open`, 360–400 px) eklendi (büyük, okunaklı, mono olmayan ÜST/ALT KJ; `İkisini kopyala`, `ÜST kopyala`, `ALT kopyala`, ikincil `Dosyaya git`; haber başlığı ve kaynak meta; dosya içeriği yok; Esc ve × kapatır).
- `crates/kaje-app/ui/pages/settings_page.slint`: Tek sütun, sola hizalı, kartsız sade düzen; **Çıktı**, **Otomasyon** (`auto-resort` ve `auto-schedule` anahtarları dahil), **Bildirim** (`bulletin-notify-enabled`, `bulletin-notify-minutes`, `bulletin-notify-changed(bool, int)`), **Arama**, **Görünüm** ve (mevcut depo/şablon işlevlerini koruyan) **Depo** bölümleri. Her ayar tek satır (sol etiket + bir satır muted açıklama, sağ kontrol). `Kaydet` birincil düğmesi yalnız `dirty` iken etkin.
- `crates/kaje-app/ui/pages/ranking_page.slint`: 4 sütunlu düzen yerine tek liste odaklı tasarım; tek üst çubuk (bülten, saat, sıralama dosyası, `Yeniden sırala`, `Otomatik ▾`, tek dolu birincil `Kopyala`, `⋯`), üstte tek satır dosya çipleri (`FileChip`, DSF etiketi, `×`) + `+ Dosya` + özet, 033 uyarı özeti ve overlay'i, 40 px sıralama satırları (`✓` / `Benzer ›` / `Eksik ›`), sağ üstte `Yalnız eksik` + arama, satıra tıklayınca sağ panel (eşleşen KJ, bloğa ait karışma/Böl akışı, öneriler, tüm bloklar, manuel KJ), `XML'i göster` (alt şerit ve `⋯` menüsü) ile sağ XML paneli, tam sayfa sürükle-bırak.
- `crates/kaje-app/ui/components/switch_row.slint`: Etiketsiz `InlineSwitch` kullanımında sağ kenar hizası için gereksiz yatay iç boşluk kaldırıldı.
- `crates/kaje-app/ui/app.slint`: Yalnız Ranking (`xml-panel-open`, Esc/Return), Search (`search-preview-open`, Esc) ve Settings (`auto-resort`, `auto-schedule`, `bulletin-notify-enabled`, `bulletin-notify-minutes`, `bulletin-notify-changed`) bağları eklendi.
- `crates/kaje-app/ui/pages/repo_page.slint`, `schedule_page.slint`, `info_page.slint`: `theme.slint`'ten kaldırılan `*-max-width` token'larına olan referanslar temizlenerek tam pencere genişliği (ve `info_page` için sola hizalı düzen) sağlandı.
- **Rust değişikliği:** Gerekmedi (0 satır). Mevcut `src/search/**`, `src/repo/**`, `src/actions.rs`, `src/settings/mod.rs` ve `side_nav.slint` dosyalarına dokunulmadı.

## Görsel öz-inceleme (2 tur)

Tüm ekran görüntüleri `docs/agent-tasks/reports/036/` altında üretilip tek tek açılarak incelendi.

### Tur 1 bulguları ve Tur 2 düzeltmeleri
1. **Sıralama bölünmüş başlık çizgisi hizası:** Sol liste araç çubuğu (40 px) ile sağ inceleme/XML paneli başlığı (48 px) arasında 8 px basamak oluşuyordu → sol araç çubuğu `Theme.header-height` (48 px) yapılarak kesintisiz yatay çizgi sağlandı.
2. **Sıralama boş durumda tekrarlı metin:** Dosya yokken üst dosya çipi şeridindeki ipucu ve `+ Dosya` düğmesi, alttaki `EmptyState` ile aynı metni ve eylemi tekrarlıyordu → dosya/sıralama yokken çip şeridi gizlendi.
3. **Sıralama sağ kenar ve XML kırpma:** Sıralama satırlarında sağ durum simgelerine `space-4` sağ boşluk eklendi; XML paneline `clip: true` eklendi; özet ayırıcı boşluğu dengelendi.
4. **KJ Arama önizleme 1093×614 kaydırma çubuğu:** Kısa KJ önizlemesinde 614 px yükseklikte gereksiz dikey kaydırma çubuğu çıkıyordu → panel iç boşluğu `space-12` olarak sıkılaştırıldı, `Dosyaya git` sola hizalanarak ikincil konumu netleştirildi; 1093×614'te kaydırma çubuğu kalktı.
5. **Ayarlar sağ hiza ve dikey yoğunluk:** `InlineSwitch` sağdaki 8 px iç boşluk nedeniyle diğer kontrollerden içeride kalıyordu ve 1280×720'de `Bildirim süresi` alt kenardan kesiliyordu → etiketsiz `InlineSwitch` yatay boşluğu sıfırlandı ve bölüm/satır dikey boşlukları sıkılaştırıldı; 1280×720'de Çıktı, Otomasyon, Bildirim ve Arama temiz görünüyor, tüm sağ kontroller tek düşey çizgide hizalı.

## Çalıştırılan komutlar ve çıktıları

```text
cargo fmt --all --check
→ çıkış kodu 0

CARGO_TARGET_DIR=/tmp/kaje-target-036 cargo clippy -p kaje-app --all-targets -- -D warnings
→ Finished `dev` profile [unoptimized + debuginfo] target(s) in 25.03s (0 uyarı)

CARGO_TARGET_DIR=/tmp/kaje-target-036 cargo test -p kaje-app
→ test result: ok. 46 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out; finished in 1.14s

~/.cargo/bin/slint-viewer --style fluent --check crates/kaje-app/ui/app.slint
~/.cargo/bin/slint-viewer --style fluent --check crates/kaje-app/ui/gallery.slint
→ slint-viewer app.slint: CLEAN
→ slint-viewer gallery.slint: CLEAN

rm -rf /tmp/kaje-target-036 && test ! -e /tmp/kaje-target-036
→ DELETED /tmp/kaje-target-036
```

## Açık kalan riskler / entegrasyon notları

- **035 ile birleştirme (`app.slint`):** `bulletin-notify-enabled`, `bulletin-notify-minutes` ve `bulletin-notify-changed(bool, int)` özellikleri ve geri çağrısı 035 sözleşmesiyle birebir aynı ad ve imzayla `AppWindow` ve `SettingsPage`'de tanımlandı; 035 birleştirilirken `app.slint` içindeki bu üç bildirim tekilleştirilmelidir.
- **Çok sayıda haber dosyası çipi:** Sıralama üst şeridinde normal bülten akışında (2–4 dosya) tüm çipler tek satırda rahat sığar; 6+ uzun adlı dosya yüklendiğinde çip satırı için yatay kaydırma veya taşma menüsü sonraki sürümde değerlendirilebilir.
- **Karışma bloğuna satırdan atlama (`find-row-for-block`):** Slint saf fonksiyon sınırlaması nedeniyle uyarı overlay'indeki `İncele` kısayolu ilk 24 satırda doğrudan eşleşen satırı bulur; 25+ sıradaki bir blokta `Tüm bloklar` görünümüne açılır.
