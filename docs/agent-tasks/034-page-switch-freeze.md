# 034 — Sayfalar arası hızlı geçişte donma

**Model:** Opus 5.5 medium (Claude Code alt ajanı). **Paralel:** 035 (GPT, Ana sayfa) ve 036 (Neon, UI) aynı anda çalışıyor; dosya sahipliğine uy.

## Kullanıcı (aynen)
"ara sıra sayfalar arasında hızlı geçiş yapınca yanıt vermiyor."
Windows'ta gerçek kullanımda; sürekli değil, ara sıra. Uygulama bir süre yanıt vermiyor (donuyor).

## Görev
1. Kök nedeni bul. Şüpheliler (doğrula, varsayma): KJ Arama sayfası açılınca tetiklenen artımlı tarama (032) ve sonuç modelinin UI iş parçacığında kurulması; tarama kuyruğu/kilit beklemesi (UI iş parçacığında `Mutex::lock`, `recv`, dosya sistemi çağrısı, ağ paylaşımı `metadata`); Depo sayfasında PDF/docx önizlemesinin UI iş parçacığında üretilmesi veya klasör listeleme; Sıralama'da `window.get_*` ile büyük model kopyalama; zamanlayıcıların (saat, otomasyon) UI iş parçacığında dosya sistemine dokunması; sayfa değişiminde `changed page` geri çağrılarının ağır işi senkron başlatması.
2. UI iş parçacığında **hiç** engelleyen G/Ç veya uzun süren kilit beklemesi kalmasın: ağır iş arka plan iş parçacığına, sonuç `slint::invoke_from_event_loop` / `Weak::upgrade_in_event_loop` ile geri. Aynı iş üst üste istenirse birleştirilir veya eskisi iptal edilir (sayfaya her girişte yeni tarama kuyruğa yığılmaz; son tarama < 30 sn önceyse sayfa açılışında tarama yapılmaz).
3. Ağ paylaşımı yavaş/erişilemezken (Windows'ta UNC `metadata` saniyelerce bloklayabilir) UI donmamalı.
4. Kanıt: UI iş parçacığında çalışan geri çağrıların listesi ve her birinin engelleyen çağrı içerip içermediği (raporda tablo). Mümkünse bir test: sahte yavaş dosya sistemi/gecikmeli kök ile sayfa değiştirme geri çağrısının < 50 ms döndüğünü ölçen test (`#[test]`, UI'sız; motor/engine katmanında).

## Sahip olunan dosyalar
- Yazabilirsin: `crates/kaje-app/src/search/**`, `crates/kaje-app/src/repo/**`, `crates/kaje-app/src/actions.rs`, `crates/kaje-app/src/automation/**`, gerekirse `crates/kaje-core/src/search/**`, `crates/kaje-core/src/repo/**`.
- Dokunma: `crates/kaje-app/ui/**` (Neon'da), `crates/kaje-app/src/main.rs` ve yeni `home`/bildirim modülleri (GPT'de), Cargo bağımlılıkları (gerekirse raporla). git durum değiştirme yok.

## Kabul
- [ ] Kök neden(ler) kanıtla açıklanmış (hangi geri çağrı, hangi engelleyen çağrı).
- [ ] UI iş parçacığında engelleyen G/Ç kalmadı (tablo).
- [ ] Yeni test(ler) + `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` temiz.
- [ ] `memory-bank/port-notes.md`'ye gerekiyorsa davranış farkı (ör. sayfa açılışında tarama sıklığı).
Rapor: `docs/agent-tasks/reports/034-report.md` (her kriter PASS/FAIL/NOT VERIFIED + kanıt). `CARGO_TARGET_DIR=/tmp/kaje-target-034`, bitince sil.
