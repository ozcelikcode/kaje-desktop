# 036 — %100 ölçek, KJ Arama önizlemesi, sade Ayarlar, tek liste Sıralama

**Model:** Gemini 4 Neon (high). **Paralel:** 034 (Opus, Rust donma) ve 035 (GPT, Ana sayfa) aynı anda çalışıyor; dosya sahipliğine uy.

## Kullanıcı (aynen)
1. "kj aramasında tıkladığım kj bloku yanında önizleme alanı çıkacak. Önizleme sadece kj içindir. Dosyayı değil."
2. "genişliği 100 yap yine. Tasarım istediğim gibi olmadı." → Karar: **ölçek %100'e dönsün**.
3. "ayarlar bölümü çok karışık. Sayfalarda genel minimal ve düzen olmalı."
4. "kj sıralama sayfasında hala istediğim bir görünüm yok. Basit sade ve hoş gelmeli göze." → Karar: **Tek liste odaklı** (aşağıda).

## 1. Ölçek %100
`theme.slint`'te beta.1 değerlerine dön: font-caption 12, font-mono 13, font-body 14, font-title 18, font-display 24; control-height 32, row-height 36, header-height 48, icon-sm 14, icon-md 16, icon-lg 20. İçerik genişlik sınırlarını (`list-max-width`, `workspace-max-width`, `search-max-width`, `form-max-width` vb.) kaldır: içerik pencerenin tamamını kullanır (formlar dahil; Ayarlar'da form sütunu okunur genişlikte kalabilir ama sayfa ortalanmış dar kutu olmaz, sola hizalı). min-window 1024×640, varsayılan 1280×800 kalır. Tüm sayfalarda taşma/kırpma kontrolü.

## 2. KJ Arama önizlemesi
Sonuç listesinde bir KJ'ye tıklanınca (seçilince) listenin **sağında** önizleme paneli açılır (liste daralır; panel ~360–420 px). İçerik yalnız o KJ: ÜST KJ, ALT KJ (büyük, okunaklı, mono değil), haber başlığı, kaynak (dosya adı, kök, tarih) küçük meta olarak; eylemler: "ÜST kopyala", "ALT kopyala", "İkisini kopyala" (mevcut geri çağrılar), "Dosyaya git" ikincil. Dosya içeriği GÖSTERİLMEZ. Esc veya × kapatır. Seçim yokken panel yok, liste tam genişlik. Satırdaki ÜST/ALT/İkisi düğmeleri yalnız hover/seçili satırda kalabilir veya panele taşınır (satırlar sade). Veri mevcut `search-results` modelinden; gerekirse `search_types.slint`'e alan ekleme yerine seçili satır indeksini kullan. Rust bağı gerekirse yalnız minimal ve raporla.

## 3. Ayarlar sade
Tek sütun, sola hizalı, bölümler: **Çıktı** (XML yolu, etiket harfi, tür), **Otomasyon** (dosya değişince sırala, saate göre sırala + dakika + kök), **Bildirim** (yeni: "Bülten yaklaşınca bildir" anahtar + dakika; özellikler `bulletin-notify-enabled`, `bulletin-notify-minutes`, geri çağrı `bulletin-notify-changed(bool,int)` — AppWindow'da 035 ekliyor; sen SettingsPage'de aynı adlarla tanımla ve app.slint'te bağla), **Arama** (yeniden tarama süresi), **Görünüm** (tema). Her ayar tek satır: sol etiket + bir satır açıklama (muted), sağ kontrol. Bölüm başlığı + ince ayraç; kart yok. Tek birincil düğme "Kaydet" yalnız değişiklik varken etkin (mevcut davranışı koru). Gereksiz yardım metni, tekrar eden açıklama, iç içe kutu yok.

## 4. Sıralama — tek liste odaklı
```
┌────────────────────────────────────────────────────────────┐
│ 19:00 Ana Haber · 15 dk        [Yeniden sırala] [Kopyala] [⋯]│  ← tek üst satır
│ 04 ŞUBAT.docx ×  DSF.docx ×  [+ Dosya]    22/23 aktarıldı    │  ← dosya çipleri + özet
├────────────────────────────────────────────────────────────┤
│  1  EGE'DE GÖÇMEN FACİASI                         ✓        │
│  2  DOĞU AKDENİZ'DE SONDAJ GEMİSİ                 ✓        │
│  3  FAS'TA ŞİDDETLİ YAĞIŞ                    Benzer  ›     │
│  4  JAPONYA'DA YOĞUN KAR                      Eksik  ›     │
│                                   [XML'i göster]            │
└────────────────────────────────────────────────────────────┘
```
- Ekranın asıl içeriği yalnız sıralama satırları (tam genişlik, 40 px satır, başlık tek satır, sağda durum). "Yalnız eksik" ve arama küçük, satır listesinin üstünde sağda.
- **Dosyalar:** üstte tek satır çipler (ad + DSF işareti + ×), sonda "+ Dosya" ghost. Ayrı Dosyalar sütunu YOK. Sürükle-bırak tüm sayfada çalışır (mevcut drop alanı korunur).
- **KJ blokları ve XML ayrı sütun değil:** satıra tıklanınca (Eksik/Benzer veya herhangi) sağdan panel açılır: o satırın eşleşen KJ'si, öneriler / KJ bloğu seçme (mevcut manuel atama ve öneri akışı bu panelde), karışma (Böl) bilgisi o bloğa aitse orada. "XML'i göster" (veya ⋯ menüsünde) → sağ panelde XML + Kopyala. Panel kapalıyken liste tam genişlik.
- Uyarılar: 033'teki tek satır özet + overlay korunur. Otomatik menüsü ve ⋯ (Sıfırla, Sıralama dosyası seç) korunur. Kopyala tek dolu düğme.
- Mevcut tüm geri çağrılar ve davranış (manuel atama, öneri seçme, böl, kaldır, sürükle-bırak, F5, kısayollar) çalışmaya devam eder; yalnız yerleşim değişir.

## Design quality bar (mandatory)
Direction: basit, sade, göze hoş; sakin kurumsal konsol (shadcn/ui, Linear, Windows 11 Fluent; `docs/DESIGN.md`). Tokens: only `ui/theme.slint`. Do not: decorative cards/borders/shadows, card-in-card, more than 4 text styles, gradients, emoji icons, eyebrow labels, placeholder copy, renk dekorasyonu. Tek birincil düğme/sayfa. Accessibility: keyboard (Esc paneli kapatır), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping at 1093×614.
## Visual self-review (mandatory)
`~/.cargo/bin/slint-viewer --style fluent --screenshot docs/agent-tasks/reports/036/after-<sayfa>-<durum>-<G>x<Y>-<tema>.png ...` (JSON örnekleri `docs/agent-tasks/reports/033/`). Durumlar: ranking-dolu, ranking-panel-acik (Eksik satır), ranking-xml-acik, ranking-bos; search-liste, search-onizleme; settings; diğer sayfalar bir kez (ölçek kontrolü). 1280×720 açık + koyu, 1920×1080, 1093×614. Her görüntüyü aç ve eleştir; en az iki tur.

## Sahip olunan dosyalar
- Yazabilirsin: `crates/kaje-app/ui/theme.slint`, `ui/pages/ranking_page.slint`, `ranking_types.slint`, `search_page.slint`, `search_types.slint`, `settings_page.slint`, `settings_types.slint`, `ui/components/**` (side_nav hariç), `ui/app.slint` (yalnız bu sayfaların bağları); Rust'ta yalnız UI bağı için zorunlu minimal değişiklik (raporla).
- Dokunma: `side_nav.slint`, yeni home sayfası (035), `crates/kaje-app/src/search/**`, `repo/**`, `actions.rs` mantığı (034), core/platform, Cargo. git durum değiştirme yok.

## Kabul
- [ ] 1–4 her biri PASS/FAIL/NOT VERIFIED + kanıt (görüntü adı).
- [ ] fmt, clippy -p kaje-app -D warnings, cargo test -p kaje-app, slint-viewer --check temiz.
Rapor: `docs/agent-tasks/reports/036-report.md`. `CARGO_TARGET_DIR=/tmp/kaje-target-036`, bitince sil.
