# 012 Rapor — Slint Arayüz Kabuğu, Token'lar ve Bileşenler

**Tarih:** 2026-12-09  
**Çalışma dizini:** `/Users/ozcelik/dev/pro-cg/kaje-wt-012`  
**Brief:** `/Users/ozcelik/dev/pro-cg/kaje-desktop/docs/agent-tasks/012-ui-shell.md`  
**Referans tasarım:** `docs/DESIGN.md` (değiştirilmedi)  
**Slint sürümü / stil:** Slint 1.19.1, `fluent`

---

## 1. Özet ve Değişen / Oluşturulan Dosyalar

Yalnız `crates/kaje-app/ui/**` ve `docs/agent-tasks/reports/012*` altında yazıldı. `crates/kaje-app/src/main.rs`, `build.rs`, `Cargo.toml` ve proje dışındaki hiçbir dosyaya dokunulmadı; Rust iş mantığı veya `kaje-core` bağlantısı eklenmedi.

### Oluşturulan / Güncellenen UI Dosyaları (19 dosya)
- `crates/kaje-app/ui/theme.slint` — `export global Theme` (açık/koyu tüm `DESIGN.md` renkleri, türetilmiş alfa tonları, 4/8/12/16/24/32/48 boşluk ölçeği, 12/13/14/18/24 yazı ölçeği, 4/6 yarıçap, 120/180 ms hareket + `reduced-motion`, düzen ölçüleri).
- `crates/kaje-app/ui/components/icons.slint` — Emoji yerine 24×24 `Path` tabanlı çizgi ikonlar.
- `crates/kaje-app/ui/components/button.slint` — `Button` (`primary`, `secondary`, `ghost`, `danger`), ikon, devre dışı, 2 px `accent` odak halkası, klavye Enter/Space desteği, ≥ 32 px hedef.
- `crates/kaje-app/ui/components/badge.slint` — `Badge` (`neutral`, `accent`, `success`, `warning`, `danger`), ikon desteği.
- `crates/kaje-app/ui/components/text_input_base.slint` & `crates/kaje-app/ui/components/text_input.slint` — `TextInput` (etiket, yer tutucu, yardım/hata metni, sol ikon, monospace modu, 2 px `accent` odak halkası).
- `crates/kaje-app/ui/components/side_nav.slint` — `SideNav` + `NavItem` (192 px dar sol gezinme, 2 px `accent` aktif çubuk, `Ctrl+1..5` kısayol ipuçları, alt tema geçişi).
- `crates/kaje-app/ui/components/banner.slint` — `Banner` (satır içi uyarı/hata/başarı/bilgi şeridi, kurtarma eylemi ve kapatma düğmesi; modal değil).
- `crates/kaje-app/ui/components/empty_state.slint` — `EmptyState` (ikon, başlık, açıklama, eylem düğmesi).
- `crates/kaje-app/ui/components/list_row.slint` — `ListRow` (seçim, `warning`/`danger`/`success` durum şeridi, odak halkası, 1 px ayraç).
- `crates/kaje-app/ui/components/section_header.slint` — `SectionHeader` (başlık, alt bilgi, sağ eylem yuvası).
- `crates/kaje-app/ui/components/dialog.slint` — `Dialog` (yalnız silme/onay için, tek seviye açılır pencere gölgesi, `Esc` ile kapatma).
- `crates/kaje-app/ui/pages/ranking_page.slint` — `RankingPage`: üst durum şeridi (`12:32`, `Sıradaki: 13:00 Günün İçinden`, `Sıralama: 13 SIRALAMA` + `Uyumlu` rozeti), isteğe bağlı bülten uyumsuzluğu şeridi, hata kurtarma şeridi, boş durum, 4 sütunlu düzen (`Haber dosyası`, `KJ blokları`, `Sıralama` [60 satır sanallaştırılmış `ListView`, 121 karakterlik Türkçe başlık kesimi, kelime vurgusu, 3. satır `warning/Benzer`, 4. satır `danger/Eksik` + açılır eksik KJ yan paneli], `XML çıktı` [durum başlığı + tek birincil eylem `Kopyala` + otomatik kayıt bilgisi + kanonik UTF-8 XML önizlemesi]).
- `crates/kaje-app/ui/pages/search_page.slint` — `SearchPage` (odakta arama kutusu, 4 gerçekçi 04 Şubat sonucu, kelime vurgusu, kaynak dosya ve tarih, tek tıkla / Enter ile kopyalama).
- `crates/kaje-app/ui/pages/repo_page.slint` — `RepoPage` (yerel ve `\\sunucu\paylasim` klasör ağacı + dosya listesi ve "Şu anda A. Yılmaz düzenliyor" rozeti + boş önizleme paneli + çöp kutusu silme onay diyaloğu).
- `crates/kaje-app/ui/pages/schedule_page.slint` — `SchedulePage` (7 gün sekmesi + `productContext.md`'deki 8 bülten tablosu + ayrı `Tarihe özel istisnalar` bölümü).
- `crates/kaje-app/ui/pages/settings_page.slint` — `SettingsPage` (yerel/UNC depo yolları, klasör şablonu, otomatik XML dosya yolu, `<news>`/`<NEWS>` seçimi, dolgu kelimeleri, canlı tema ve `Hareketi azalt` seçimi).
- `crates/kaje-app/ui/app.slint` — `AppWindow` (min 1280×800, `current-page`, `dark <=> Theme.dark`, `Ctrl+1..5`, `Ctrl+K`, `Ctrl+O`, `Ctrl+Shift+C`).
- `crates/kaje-app/ui/gallery.slint` — `Gallery` (tüm bileşenler ve durumları, açık/koyu).

---

## 2. Kabul Kriterleri ve Kanıtlar

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` | **PASS** | `source $HOME/.cargo/env && cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 8.61s` (çıkış kodu `0`) |
| `cargo clippy -p kaje-app -- -D warnings` | **PASS** | `source $HOME/.cargo/env && cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 5.96s` (0 uyarı, çıkış kodu `0`) |
| `cargo fmt --all --check` | **PASS** | `source $HOME/.cargo/env && cargo fmt --all --check` → boş çıktı, çıkış kodu `0` |
| `slint-viewer --check crates/kaje-app/ui/app.slint` | **PASS** | `slint-viewer --style fluent --check crates/kaje-app/ui/app.slint` → çıkış kodu `0` (0 error, 0 warning); `gallery.slint` de aynı şekilde çıkış kodu `0` |
| 5 sayfa × açık/koyu + Gallery ekran görüntüleri, iki tur (before/after) | **PASS** | Toplam 24 PNG (`12 before-*.png` + `12 after-*.png`), hepsi 1440×900 boyutunda üretildi ve tek tek açılıp incelendi (liste §3'te) |
| Bileşenlerde ham hex / piksel yok | **PASS** | `grep -rn "#[0-9A-Fa-f]\{6\}" crates/kaje-app/ui --include="*.slint"` yalnız `crates/kaje-app/ui/theme.slint` satır 9–19'da sonuç verdi (10 DESIGN.md renk çifti). Ek kontrol: `grep -rn "[1-9][0-9]*px" crates/kaje-app/ui --include="*.slint" \| grep -v "theme.slint"` → `NONE`; orta nokta (`·`) taraması → `NONE` |

---

## 3. Görsel Öz-Denetim (2 Tur)

### Tur 1 (`before-*.png`) Bulguları ve Yapılan Düzeltmeler
Tüm 12 `before-*.png` görüntüsü 1440×900 çözünürlükte açılıp incelendiğinde şu 5 temel görsel sorun tespit edildi:

1. **Düğme ve rozetlerde istenmeyen esneme (`horizontal-stretch` / `vertical-stretch`):**
   Slint `Rectangle` tabanlı `Button` ve `Badge` bileşenleri varsayılan olarak yatay/dikey esnediğinden; `RankingPage` üst şeridindeki `Uyumlu` rozeti ve `Kopyala` düğmesi, `SearchPage`'deki `Kopyala` düğmeleri, `RepoPage` üst eylem düğmeleri, `SchedulePage`'deki `+ Bülten ekle` / `+ İstisna ekle` düğmeleri ve `Gallery`'deki `Durum rozetleri` gereksiz geniş/yüksek görünüyordu. Ayrıca `RankingPage` satır 3–4'teki `Benzer` ve `Eksik` rozetleri yer daralmasında `⚠ ...` / `✕ ...` şeklinde kırpılıyordu.
   - **Düzeltme:** `Button` ve `Badge` bileşenlerine `horizontal-stretch: 0; vertical-stretch: 0;` ve içerik genişliğinden türetilmiş `min-width` eklendi; `Badge` metnindeki `overflow: elide` kaldırıldı; `RankingPage` başlık hücresine `min-width: 0px` verilerek başlığın zarifçe kesilmesi, rozetlerin ise asla kırpılmaması sağlandı.
2. **Arama sayfasında meta veri yayılması ve kelime içi vurgu bölünmesi (`SearchPage`):**
   Sonuç satırlarında kaynak dosya ve tarih arasına geniş boşluk giriyor, `FİLİSTİN` vurgusu `FİLİSTİN` + `LİLERİN` şeklinde kelimeyi görsel olarak bölüyordu.
   - **Düzeltme:** Sonuç özeti ve meta veri `HorizontalLayout`'larına `alignment: start` eklendi; vurgu tüm Türkçe kelime (`FİLİSTİNLİLERİN`, `FİLİSTİNLİ`) üzerinde bütünleştirildi.
3. **Ayarlar sayfasında giriş-düğme hizalaması ve alt bölüm kesilmesi (`SettingsPage`):**
   `Ağ paylaşımı (UNC)` alanının yanındaki `Bağlantıyı sına` düğmesi yardımcı metin nedeniyle giriş kutusunun taban çizgisinden kaymıştı; ayrıca `Görünüm` (`Tema` / `Hareket`) düğmeleri 900 px pencere yüksekliğinin hemen altında kalıyordu.
   - **Düzeltme:** Etiket üstte, `TextInput + Button` aynı satırda, yardımcı metin altta olacak şekilde yeniden hizalandı; bölüm boşlukları 4 px ölçeğine sadık kalınarak (`space-12` / `space-16`) sıkılaştırıldı ve tüm ayarlar 1440×900 içinde kesilmeden görünür kılındı.
4. **Bülten Planı istisna tablosunda sütun hizası (`SchedulePage`):**
   `15:15 - 15:40` ve `İptal` rozetleri farklı genişlikte olduğundan sağdaki açıklama metinleri aynı dikey kenara hizalanmıyordu.
   - **Düzeltme:** Rozet hücresine ortak `Theme.col-date-width` sabit sütun genişliği ve `alignment: start` verildi; açıklamalar tek dikey çizgide hizalandı.
5. **Bileşen Galerisi dikey sığma, giriş taban hizası ve gereksiz kutu kaldırma (`Gallery`):**
   `TextInput` örnekleri yardımcı/hata metni farkından dolayı farklı dikey hizadaydı; `EmptyState` etrafında gereksiz dekoratif kenarlık kutusu vardı; alt üçlü blok 900 px sınırında kesiliyordu.
   - **Düzeltme:** `TextInput` köküne `alignment: start` eklendi; `EmptyState` dekoratif kutusu kaldırılıp ince 1 px `Theme.border` ayraçlarla ayrıldı; galeri boşlukları düzenlenerek 8 bileşen grubunun tamamı 1440×900 içine eksiksiz sığdırıldı.

### Tur 2 (`after-*.png`) Doğrulaması
Tüm 12 `after-*.png` görüntüsü yeniden üretilip tek tek açıldı:
- `RankingPage` (açık/koyu): Göz ilk olarak sağ üstteki `59/60 satır aktarıldı`, `1 eksik` / `1 benzer` rozetleri ve tek birincil eylem olan `Kopyala` düğmesine gidiyor; 4 sütun başlık ve araç çubuğu çizgileri tek yatay ızgarada birleşiyor; 3. (`Benzer`) ve 4. (`Eksik`) satır rozetleri tam okunaklı, 121 karakterlik başlık temizce elide ediliyor.
- `SearchPage`, `RepoPage`, `SchedulePage`, `SettingsPage` ve `Gallery` (açık/koyu): Tüm düğme, rozet, giriş ve tablo kenarları ortak ızgaraya oturmuş; kontrast (koyu temada `danger` düğmesi dahil) ≥ 4.5:1; Türkçe karakterler (`ğ Ğ ş Ş ı İ ö Ö ü Ü ç Ç`) ve monospace XML çıktısı hatasız.

### Before / After Ekran Görüntüsü Yolları
- Sıralama (açık): `docs/agent-tasks/reports/012/before-ranking-light.png` → `docs/agent-tasks/reports/012/after-ranking-light.png`
- Sıralama (koyu): `docs/agent-tasks/reports/012/before-ranking-dark.png` → `docs/agent-tasks/reports/012/after-ranking-dark.png`
- KJ Arama (açık): `docs/agent-tasks/reports/012/before-search-light.png` → `docs/agent-tasks/reports/012/after-search-light.png`
- KJ Arama (koyu): `docs/agent-tasks/reports/012/before-search-dark.png` → `docs/agent-tasks/reports/012/after-search-dark.png`
- Depo (açık): `docs/agent-tasks/reports/012/before-repo-light.png` → `docs/agent-tasks/reports/012/after-repo-light.png`
- Depo (koyu): `docs/agent-tasks/reports/012/before-repo-dark.png` → `docs/agent-tasks/reports/012/after-repo-dark.png`
- Bülten Planı (açık): `docs/agent-tasks/reports/012/before-schedule-light.png` → `docs/agent-tasks/reports/012/after-schedule-light.png`
- Bülten Planı (koyu): `docs/agent-tasks/reports/012/before-schedule-dark.png` → `docs/agent-tasks/reports/012/after-schedule-dark.png`
- Ayarlar (açık): `docs/agent-tasks/reports/012/before-settings-light.png` → `docs/agent-tasks/reports/012/after-settings-light.png`
- Ayarlar (koyu): `docs/agent-tasks/reports/012/before-settings-dark.png` → `docs/agent-tasks/reports/012/after-settings-dark.png`
- Galeri (açık): `docs/agent-tasks/reports/012/before-gallery-light.png` → `docs/agent-tasks/reports/012/after-gallery-light.png`
- Galeri (koyu): `docs/agent-tasks/reports/012/before-gallery-dark.png` → `docs/agent-tasks/reports/012/after-gallery-dark.png`

---

## 4. Açık Riskler ve Faz 4 Notları

- **Monospace yazı tipi (Windows vs macOS):** Slint `font-family` tek bir aile adı kabul ettiği için macOS ekran görüntülerinde sabit genişlikli görünüm sağlamak amacıyla `Theme.font-mono-family` şu an `"Menlo"` ayarlıdır. Faz 4'te (veya Windows build yapılandırmasında) Rust tarafından platforma göre `"Cascadia Mono"` (Windows) / `"Menlo"` (macOS) geçilmesi önerilir.
- **Slint 1.19 `edition` bilgisi:** `slint-viewer --check` çıktı olarak `info: No edition is set` bilgisi verir (hata/uyarı değildir; `build.rs` ve `slint-project.json` görev kapsamında değiştirilmemiştir).
- **Slint LLR çift yönlü global bağlama kısıtı:** Aynı global özelliğe (`Theme.dark`) hem üst bileşenden hem alt bileşenden zincirleme `<=>` bağlamak `i-slint-compiler 1.19.1` içinde paniğe yol açtığı için yalnız `AppWindow` (`dark <=> Theme.dark`) bağlandı, `SideNav` doğrudan `Theme.dark` okur/değiştirir.
- **Atlanan işler:** Görev kapsamı gereği `kaje-core` bağlantısı, dosya seçici / pano / gerçek arama indeksi ve `git` durum değiştiren komutlar atlandı (Faz 4 kapsamı).

---

## Fix-1 — Müdür Eleştirisi Sonrası Düzeltmeler

**Tarih:** 2026-12-09  
**Brief:** `docs/agent-tasks/012-fix-1.md`

### Değişen Dosyalar
- `crates/kaje-app/ui/pages/ranking_page.slint`
- `crates/kaje-app/ui/pages/search_page.slint`
- `crates/kaje-app/ui/components/side_nav.slint`

### Uygulanan Düzeltmeler (Madde Madde)
1. **Sıralama — eşleşen kelime vurgusu sadeleştirildi (`ranking_page.slint`):**
   - Mavi zeminli `Rectangle` (`Theme.accent-soft`) ve `Theme.accent` vurgu bloğu tamamen kaldırıldı.
   - Eşleşen kelimeler `Theme.text` renginde ve `Theme.weight-semibold` (600) ağırlıkta, eşleşmeyen kelimeler `Theme.text-muted` renginde ve `Theme.weight-regular` (400) ağırlıkta gösteriliyor (`danger` / eksik satırın başlığı okunurluk için `Theme.text` 600 olarak korunur). `Benzer` (`warning`) ve `Eksik` (`danger`) rozetleri ile satır zeminleri korundu; odak noktası XML durum başlığına geri döndü.
   - Görüntüler: `docs/agent-tasks/reports/012/fix1-ranking-light.png`, `docs/agent-tasks/reports/012/fix1-ranking-dark.png`
2. **KJ Arama — vurgu metin akışına oturtuldu (`search_page.slint`):**
   - Eşleşen kelimeyi saran yatay iç boşluklu (`space-4`) `Rectangle` kaldırıldı; vurgu yalnızca `Theme.accent` renk + `Theme.weight-semibold` (600) ağırlıkla doğrudan `Text` olarak veriliyor (yatay padding `0`).
   - Kelime aralıkları vurgusuz metinle birebir aynı (`GAZZE, FİLİSTİN DEVLETİ...`).
   - Görüntüler: `docs/agent-tasks/reports/012/fix1-search-light.png`, `docs/agent-tasks/reports/012/fix1-search-dark.png`
3. **XML sütunu — etiket bölünmesi engellendi ve `<type>` düzeltildi (`ranking_page.slint`):**
   - XML `Text` öğesinde `wrap: word-wrap` yerine `wrap: no-wrap` kullanıldı; `ScrollView` taşan satırlar için yatay kaydırma çubuğu gösteriyor, XML etiketleri (`</ALT_KJ>`, `</ÜST_KJ>`) hiçbir yerde bölünmüyor.
   - Örnek XML içindeki `<type>13 SIRALAMA</type>` değeri `<type>NEWS</type>` olarak düzeltildi.
   - Görüntüler: `docs/agent-tasks/reports/012/fix1-ranking-light.png`, `docs/agent-tasks/reports/012/fix1-ranking-dark.png`
4. **Örnek veri tutarlılığı sağlandı (`ranking_page.slint`):**
   - `ranking-rows` 60 satırdan 23 satıra indirildi (04 Şubat örneğiyle tutarlı: 1 eksik satır, 1 benzer satır).
   - Sıralama sütun sayacı `"23 satır"`, XML durum başlığı `"22/23 satır aktarıldı"`, rozetler `"1 eksik"` ve `"1 benzer"` olacak şekilde KJ blokları (`23 haber, 64 KJ`) ile uyumlu hale getirildi.
   - Görüntüler: `docs/agent-tasks/reports/012/fix1-ranking-light.png`, `docs/agent-tasks/reports/012/fix1-ranking-dark.png`
5. **Sol üst marka güncellendi (`side_nav.slint`):**
   - Sol gezinme üst başlığı `"Kaje"` → `"Kaje Desktop"` olarak değiştirildi.
   - Görüntüler: `docs/agent-tasks/reports/012/fix1-ranking-light.png`, `docs/agent-tasks/reports/012/fix1-ranking-dark.png`, `docs/agent-tasks/reports/012/fix1-search-light.png`, `docs/agent-tasks/reports/012/fix1-search-dark.png`

### Fix-1 Kabul Kriterleri ve Kanıtlar

| Kriter | Durum | Kanıt |
|---|---|---|
| `cargo build -p kaje-app` | **PASS** | `source $HOME/.cargo/env && cargo build -p kaje-app` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 7.71s` (çıkış kodu `0`) |
| `cargo clippy -p kaje-app -- -D warnings` | **PASS** | `source $HOME/.cargo/env && cargo clippy -p kaje-app -- -D warnings` → `Finished 'dev' profile [unoptimized + debuginfo] target(s) in 5.40s` (0 uyarı, çıkış kodu `0`) |
| `cargo fmt --all --check` | **PASS** | `source $HOME/.cargo/env && cargo fmt --all --check` → boş çıktı, çıkış kodu `0` |
| `slint-viewer --check crates/kaje-app/ui/app.slint` | **PASS** | `slint-viewer --style fluent --check crates/kaje-app/ui/app.slint` → çıkış kodu `0`, `0` error / `0` warning (`gallery.slint` de çıkış kodu `0`) |
| Bileşenlerde ham hex / piksel yok | **PASS** | `grep -rn "#[0-9A-Fa-f]\{6\}" crates/kaje-app/ui --include="*.slint"` yalnız `theme.slint` satır 9–19'da; `grep -rn "[1-9][0-9]*px" crates/kaje-app/ui --include="*.slint" \| grep -v "theme.slint"` boş |
| Fix-1 açık/koyu ekran görüntüleri (1440×900) ve görsel doğrulama | **PASS** | `docs/agent-tasks/reports/012/fix1-ranking-light.png`, `fix1-ranking-dark.png`, `fix1-search-light.png`, `fix1-search-dark.png` üretildi ve tek tek açılıp doğrulandı |

### Atlanan İşler
- `git` ile durum değiştiren komutlar brief kuralı gereği çalıştırılmadı.
- İçeriği değişmeyen diğer sayfalar (`RepoPage`, `SchedulePage`, `SettingsPage`, `Gallery`) için ayrıca `fix1-*` görüntüsü alınmadı; sol üst marka değişikliği (`SideNav`) `fix1-ranking-*` ve `fix1-search-*` görüntülerinde doğrulandı.
