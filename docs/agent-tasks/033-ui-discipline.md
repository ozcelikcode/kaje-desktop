# 033 — Arayüz disiplini: Sıralama sadeleştirme + tüm sayfalarda tutarlılık

**Model:** Gemini 4 Neon (high) — agy
**Paralel güvenli mi:** Tek başına. Yalnız `crates/kaje-app/ui/**`.

## Kullanıcı (aynen)
"Ortalık çorba gibi duruyor. Düzene de dikkat edin demiştim. Her şey bir arada duruyor. Ui kısmında disiplin şart."
Karar (kullanıcı seçti): **Sıralama'da mevcut 4 sütun kalır** (Haber dosyaları, KJ blokları, Sıralama, XML), ama sadeleşir.

## Bugünkü sorunlar (müdür tespiti, 1280×720 görüntüsü)
- Sıralama'da üst üste 5 yatay şerit: saat/sıradaki/sıralama dosyası çubuğu → otomasyon araç çubuğu (Yeniden sırala, Sıfırla, durum metni, 2 anahtar) → uyarı şeritleri (alt alta, her biri tam genişlik) → sütun başlıkları (iki ayrı "Dosya ekle") → arama/filtre satırı.
- İki "Dosya ekle" düğmesi (Haber dosyası sütununda ve Sıralama başlığında), sayaç rozetleri, renkli çipler (DSF, Benzer, Eksik, 1 eksik/1 benzer) aynı anda — göz odak bulamıyor.
- Bildirim (toast) içeriğin ortasına biniyor.
- XML sütunu metni kırpıyor; sütun başlıkları farklı yüksekliklerde/hizalarda.

## Sıralama ekranı — hedef
```
┌───────────────────────────────────────────────────────────────────────┐
│ 18:45  Sıradaki 19:00 Ana Haber   19 ANA HABER SIRALAMA ✓  [Yeniden sırala] [Otomatik ▾] [⋯] │  ← TEK üst çubuk
├───────────────────────────────────────────────────────────────────────┤
│ ⚠ 2 uyarı  (tıklayınca altına açılır; her uyarı X ile tek tek kapanır) │  ← yalnız uyarı varsa, tek satır
├──────────┬────────────┬──────────────────────┬────────────────────────┤
│ Dosyalar │ KJ blokları│ Sıralama     [ara…]  │ XML          [Kopyala] │  ← aynı yükseklikte, aynı hizada başlıklar
│ …        │ …          │ …                    │ …                      │
│ [+ Ekle] │            │                      │ Kaydedildi 18:45  yol  │
└──────────┴────────────┴──────────────────────┴────────────────────────┘
                                              bildirim: sağ altta, içeriğe binmez
```
- **Tek üst çubuk:** saat + sıradaki bülten (sol), sıralama dosyası adı + durum çipi (orta/sol), sağda yalnız: "Yeniden sırala" (ikincil), "Otomatik ▾" (açılır menü: iki anahtar + `auto-schedule-status` metni; açıkken düğmede küçük nokta), "⋯" (açılır menü: "Sıfırla", "Sıralama dosyası seç…"). Ayrı otomasyon şeridi KALKAR.
- **Uyarılar:** tek satırlık özet ("2 uyarı", en ciddisinin rengi); tıklanınca altında liste açılır; her uyarının X'i `dismiss-banner(text)` çağırır (mevcut). Karışma özeti de bu listeye girer.
- **Tek "Dosya ekle"**: Haber dosyaları sütununun altında (sürükle-bırak hem haber hem sıralama dosyası kabul eder; sıralama dosyası "⋯ → Sıralama dosyası seç…" ile de seçilir). Sıralama başlığındaki "Dosya ekle" kalkar.
- **Sütun başlıkları:** dört sütunda aynı yükseklik, aynı tipografi (başlık + sağda tek sayaç/eylem). Arama/filtre yalnız Sıralama sütununun içinde.
- **Rozetler sakin:** durum yalnız satırdaki tek çip (Eksik=danger, Benzer=warning); özet sayaçları ("1 eksik / 1 benzer") XML sütun başlığındaki tek satır metin olur, çip değil. DSF rozeti küçük ve nötr/accent.
- **XML sütunu:** yatay taşmada satır kaydırma değil yatay kaydırma (kırpma yok); alt satırda "Kaydedildi 18:45" + yol tek satırda.
- **Bildirim:** sağ altta sabit, sütunların üstüne değil kenar boşluğuna; 4 sn.

## Tüm sayfalar — disiplin kuralları (Arama, Depo, Bülten Planı, Ayarlar, Bilgi dahil)
1. Her sayfada **tek sayfa başlığı bölgesi** aynı yükseklik ve iç boşlukta; altında en fazla bir araç satırı.
2. **Tek birincil düğme** (dolu) sayfa başına; diğerleri ikincil/ghost.
3. Boşluklar yalnız `theme.slint` ölçeğinden (4/8/12/16/24/32); sütun iç boşlukları her sayfada aynı.
4. En fazla 4 metin stili: başlık, gövde-güçlü, gövde, açıklama. Gereksiz kalınlık yok.
5. Kenarlık yalnız bölge ayırmak için; kart içinde kart yok; gölge yok.
6. Renk yalnız etkileşim ve durum için; dekoratif renk yok.
7. Durum çipleri her sayfada aynı bileşen ve aynı boyut.
8. Boş durumlar: ikon + bir cümle + tek eylem, her sayfada aynı yerleşim.
Her sayfayı bu listeye göre gözden geçir ve sapmaları düzelt (raporda sayfa başına bulunan/düzeltilen).

## Ekran görüntüleri
Her sayfa 1280×720 ve 1920×1080, açık; Sıralama ayrıca koyu ve 1093×614. Sıralama durumları: `dolu` (2 haber dosyası + DSF, 23 satır, 1 eksik 1 benzer), `uyarilar-acik` (3 uyarı listesi açık), `otomatik-menu-acik`, `bos` (dosya yok), `bildirim`. Önce/sonra karşılaştırması için mevcut durumun `before-ranking-dolu-1280x720.png` görüntüsünü al; rapora koy, sonra sil yalnız `after-*` kalsın.

## Design quality bar (mandatory)
Direction: sakin, sıkı, kurumsal operatör konsolu. References: shadcn/ui, Linear, Windows 11 Fluent (bkz. `docs/DESIGN.md`).
Tokens: only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows.
Do not: decorative cards/borders/shadows, card-in-list, more than 4 text styles, gradients, glow, emoji icons, eyebrow labels, middle-dot meta strings, placeholder copy, modal dialogs for warnings.
Accessibility: keyboard (F5 yeniden sırala, menüler klavyeyle açılır/kapanır, Esc kapatır), contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping at 1093×614.

## Visual self-review (mandatory)
`slint-viewer --style fluent --screenshot docs/agent-tasks/reports/033/after-<durum>-<G>x<Y>-<tema>.png --size <G>x<Y> --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` (mevcut JSON'lar `docs/agent-tasks/reports/031/` altında). Her görüntüyü aç; gözün ilk gittiği yer, hiza, boşluk ölçeği, metin stili sayısı, gereksiz kutu, kontrast. 3–5 en önemli sorunu düzelt, yeniden çek. En az iki tur.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-app/ui/**`, rapor `docs/agent-tasks/reports/033-report.md`, `docs/agent-tasks/reports/033/**` (yalnız `after-*` ve JSON).
- Dokunma: `crates/kaje-app/src/**` (yeni geri çağrı gerekirse yalnız derlenecek kadar minimal Rust bağı ekle ve raporla; mevcut geri çağrı adlarını DEĞİŞTİRME), core/platform, Cargo, memory-bank. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] Sıralama'da tek üst çubuk, tek "Dosya ekle", toplanmış uyarılar, menüye taşınmış otomasyon, sağ altta bildirim.
- [ ] Disiplin listesi her sayfada uygulanmış (raporda sayfa başına).
- [ ] `cargo build -p kaje-app`, `cargo clippy -p kaje-app -- -D warnings`, `cargo fmt --all --check`, `cargo test -p kaje-app`, `slint-viewer --check` temiz.

## Report rules
For every acceptance criterion write PASS / FAIL / NOT VERIFIED with evidence. Never mark PASS without running the check.
