# 035 — Ana sayfa + yaklaşan bülten bildirimi

**Model:** GPT 6.2 Sol high (codex). **Paralel:** 034 (Opus, donma) ve 036 (Neon, Sıralama/Arama/Ayarlar UI) aynı anda çalışıyor; dosya sahipliğine uy.

## Kullanıcı (aynen)
"bülten yaklaşacağı zaman bildirim gelmeli. Ana sayfa yap bu konuda. Yaklaşan bülteni ve diğer istatistik verileri vs görünsün ana sayfada. Düzen ve disiplin içinde. Profesyonel görünmeli."

## Yapılacaklar
1. **Ana sayfa** yeni sayfa, gezinmede EN ÜSTTE, uygulama açılınca bu sayfa açılır. Kısayollar: Ana sayfa Ctrl+1, Sıralama Ctrl+2, KJ Arama Ctrl+3, Depo Ctrl+4, Bülten Planı Ctrl+5, Ayarlar Ctrl+6, Bilgi Ctrl+7 (yan menü ipuçları ve klavye eşlemesi birlikte güncellenir).
2. **İçerik (yalnız gerçek veri, uydurma yok):**
   - Odak: **Sıradaki bülten** kartı yok — sayfanın üst bölgesi: bülten adı, saat aralığı, kalan süre (her 30 sn güncellenir; < 15 dk uyarı tonu, başladıysa "Yayında"), o bülten için sıralama hazır mı (yüklü sıralama dosyası bu bültene ait mi, X/Y satır aktarıldı, eksik sayısı), birincil eylem "Sıralamaya git".
   - **Bugünün bültenleri:** saat sırasıyla liste (geçti / yayında / sıradaki / bekliyor), istisnalar dahil (`day_bulletins`).
   - **Durum göstergeleri** (tek satır, 4 adet, sakin): KJ arşivi (KJ sayısı, dosya sayısı, son tarama saati), son XML kaydı (saat + yol), otomatik sıralama (açık/kapalı + son durum metni), depo kökleri (erişilebilir/erişilemez sayısı).
3. **Bildirim:** bülten başlangıcına N dk kala (varsayılan 15, ayrıca 5) bir kez: uygulama içi bildirim (mevcut toast bileşeni) + **Windows sistem bildirimi** (Windows'ta; mac'te yalnız uygulama içi). Aynı bülten için aynı eşikte tekrar gelmez; uygulama sonradan açıldıysa geçmiş eşik için bildirim yok. Crate seçimi: crates.io'da güncel ve bakımlı olduğunu doğrula (ör. `tauri-winrt-notification` / `winrt-notification` / `notify-rust`), `[target.'cfg(windows)'.dependencies]`; seçimi ve gerekçeyi raporla. Bildirim tıklanınca uygulama öne gelmesi gerekmez.
4. **Ayar alanları** (`kaje-platform` Settings): `bulletin_notify_enabled: bool` (varsayılan true), `bulletin_notify_minutes: u32` (varsayılan 15; 5 dk eşiği sabit ek). Serde varsayılanlarıyla geriye uyumlu. `app.slint` sözleşmesi: `in-out property <bool> bulletin-notify-enabled`, `in-out property <int> bulletin-notify-minutes`, `callback bulletin-notify-changed(bool, int)`. **Ayarlar sayfasının UI'ına dokunma** (Neon ekleyecek); yalnız AppWindow özellik/geri çağrısını ve Rust bağını ekle.
5. Zaman hesabı çekirdekte, saf ve testli (`kaje-core::schedule`): `next_bulletin(config, now) -> Option<(BulletinSlot, Status)>`, `notifications_due(config, now, last_fired, thresholds)`; gece yarısı geçişi, istisnalar, aynı dakikada iki bülten testleri.

## Tasarım (Ana sayfa)
```
┌────────────────────────────────────────────────────────────────┐
│ Ana sayfa                                        Çarşamba 10 Aralık │
├────────────────────────────────────────────────────────────────┤
│ Sıradaki bülten                                                  │
│ 19:00 Ana Haber            12 dk sonra          [Sıralamaya git] │
│ Sıralama hazır · 22/23 satır aktarıldı · 1 eksik                 │
├──────────────────────────────┬─────────────────────────────────┤
│ Bugünün bültenleri           │ Durum                            │
│ 08:00 Sabah Haberleri  Geçti │ KJ arşivi     159 KJ · 7 dosya   │
│ 13:00 Günün İçinden    Geçti │ Son XML       18:45 · C:\Kaje\…  │
│ 19:00 Ana Haber   Sıradaki   │ Otomatik      Açık · 18:45'te…   │
│ 23:00 Gece Bülteni  Bekliyor │ Depo          2 kök · 1 erişilemez│
└──────────────────────────────┴─────────────────────────────────┘
```
Kart yok, gölge yok; bölgeler yalnız ince ayraçla. Tek birincil düğme. Rakamlar tabular. Boş durum: plan yoksa "Bülten planı boş" + "Bülten Planı'na git".

## Design quality bar (mandatory)
Direction: sakin, sıkı, kurumsal operatör konsolu (shadcn/ui, Linear, Windows 11 Fluent; `docs/DESIGN.md`). Tokens: only `ui/theme.slint`. Do not invent colors, font sizes, radii or shadows. Do not: decorative cards/borders/shadows, card-in-card, more than 4 text styles, gradients, emoji icons, eyebrow labels, placeholder copy, fake numbers. Accessibility: keyboard, contrast ≥ 4.5:1, visible focus, ≥ 32 px targets, no clipping at 1093×614.
## Visual self-review (mandatory)
`~/.cargo/bin/slint-viewer --style fluent --screenshot docs/agent-tasks/reports/035/after-home-<durum>-<G>x<Y>-<tema>.png --size <G>x<Y> --component AppWindow --load-data <json> crates/kaje-app/ui/app.slint` — durumlar: dolu, bos-plan, yayinda; 1280×720 açık/koyu, 1920×1080, 1093×614. Her görüntüyü aç, hiza/boşluk/hiyerarşi eleştir, düzelt, en az iki tur.

## Sahip olunan dosyalar
- Yazabilirsin: yeni `crates/kaje-app/ui/pages/home_page.slint` (+ `home_types.slint`), `crates/kaje-app/ui/components/side_nav.slint` (yalnız yeni öğe/kısayol), `crates/kaje-app/ui/app.slint` (yalnız sayfa ekleme, kısayollar, yeni özellikler), yeni `crates/kaje-app/src/home/**`, `crates/kaje-app/src/main.rs`, `crates/kaje-core/src/schedule/**` (yeni fonksiyonlar), `crates/kaje-platform/src/settings.rs` + yeni bildirim modülü, Cargo.toml'lar (bildirim crate'i).
- Dokunma: `ranking_page.slint`, `search_page.slint`, `settings_page.slint`, `theme.slint` (036'da), `crates/kaje-app/src/search/**`, `repo/**`, `actions.rs` (034'te; gereken veri için okuma amaçlı public fonksiyon gerekirse raporla, küçük getter ekleyebilirsin). git durum değiştirme yok.

## Kabul
- [ ] Ana sayfa açılışta görünür, Ctrl+1..7 doğru; veriler gerçek kaynaktan.
- [ ] Bildirim eşikleri testli (çekirdek), tekrar yok; Windows bildirimi `cargo check --target x86_64-pc-windows-msvc` (veya CI eşdeğeri) derleniyor — derlenemiyorsa NOT VERIFIED yaz.
- [ ] Ayar alanları geriye uyumlu (eski settings.json yüklenir; test).
- [ ] fmt, clippy -D warnings, cargo test --workspace, slint-viewer --check temiz; ekran görüntüleri açılıp eleştirildi.
- [ ] `memory-bank/progress.md` değil — rapora yaz (müdür günceller).
Rapor: `docs/agent-tasks/reports/035-report.md`. `CARGO_TARGET_DIR=/tmp/kaje-target-035`, bitince sil.
