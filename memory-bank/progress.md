# Progress

## Yapılanlar
- 2026-12-09 — Eski web projesi incelendi (kaje.html, kaje.js, gundem-siralama.html, eski memory-bank).
- 2026-12-09 — Kullanıcı kararları alındı ve `productContext.md`'ye yazıldı (saf Rust, Windows hedefi, bülten RET kuralı, depo, arama, Gemini kaldırma, gündem sıralamaya dokunmama).
- 2026-12-09 — Arayüz için Slint seçildi (ADR-0001).
- 2026-12-09 — Yeni private proje `kaje-desktop` oluşturuldu; eski kaynak `legacy/web/` altına salt okunur referans olarak kopyalandı.

- 2026-12-09 — Rust 1.100.1 (rustup) kuruldu, windows-msvc hedefi eklendi.
- 2026-12-09 — Örnek dosyalar `samples/` altına alındı.
- 2026-12-09 — Planlama ajanı (Opus 5.5 medium) `port-notes.md` (eski kodun fonksiyon fonksiyon analizi, D1–D15 bilinçli değişiklikler) ve `plan.md` (Faz 0–8) yazdı; müdür kontrolü: satır referansları örneklemle doğrulandı.
- 2026-12-09 — Kullanıcı cevapları işlendi: saat kontrolü UYARI (RET değil), KJ büyük harf, tekrar başlık tek KJ, XML etiket harfi ayardan, `<bulletin>` HH:MM:SS, pdfium onaylı.
- 2026-12-09 — **Faz 0 / 001 workspace** (GPT 6.2 Sol high, codex): Cargo workspace (resolver 3, edition 2024, Rust 1.100.1), kaje-core / kaje-platform / kaje-app, Slint 1.19.1 fluent. Müdür doğruladı: build, test, clippy -D warnings, fmt, Windows hedefi lib derlemesi, kaje-core'da slint yok. Pencere ekran görüntüsü alınamadı (Remote Control; ekran izni yok) — Faz 3'te ilk arayüz kabulünde yapılacak.
- 2026-12-09 — **Faz 0 / 002 golden harness** (Opus 5.5 medium): `tools/golden-harness/run.mjs` eski kaje.js'i jsdom'da değiştirmeden çalıştırır; 7 örnek + text_cases.json → `crates/kaje-core/tests/golden/`. Müdür yeniden çalıştırdı: deterministik, legacy değişmedi. 04 Şubat: 23/23 satır eşleşti, 64 XML öğesi.
- 2026-12-09 — **Faz 0 / 005 CI** (Hydrogen high, agy): `.github/workflows/ci.yml` (windows+macos: fmt, clippy, test; Windows release exe artifact). Müdür düzeltmesi: `rustup show` → `rustup toolchain install` (rustup ≥1.28 otomatik kurmuyor). Action sürümleri gh api ile doğrulandı. İlk gerçek koşu push sonrası kontrol edilecek.
- 2026-12-09 — **Faz 1 / 003 metin yardımcıları** (Opus 5.5 medium, worktree task/003-text): `text.rs` — 567 golden vaka 0 fark, 43 birim test; `tr_upper` (yeni). Müdür doğruladı.
- 2026-12-09 — **Faz 1 / 004 DOCX okuyucu** (GPT 6.2 Sol high, worktree task/004-docx): `docx.rs` (zip 9.9.0 + roxmltree 0.21.2) — 7 örnekte 654 paragraf mammoth golden ile 0 fark; 64 MiB / 1M düğüm sınırı. Müdür doğruladı.
- 2026-12-09 — **Faz 1 / 006 KJ çıkarma** (Opus 5.5 medium, task/006-extract): `extract.rs` — 7 golden 0 fark (04 Şubat 23 blok/64 KJ), 20 birim test; D5 seçim sırası, D8 birleşik boş KJ sınıfları, `headless_kj_groups`. Müdür doğruladı.
- 2026-12-09 — **Faz 1 / 007 sıralama eşleştirme** (GPT 6.2 Sol high, task/007-ranking): `ranking.rs` — 04 Şubat 23/23 satır golden ile tam eşit (skorlar bit düzeyinde), D16 uygulandı (`duplicate_of`). Müdür doğruladı.
- 2026-12-09 — **Faz 1 / 008 XML + pipeline** (Opus 5.5 medium, task/008-xml): `xml.rs` (TagCase, legacy başlık, tr_upper, manuel KJ kuralları), `pipeline.rs` (`build_bulletin`). 04 Şubat uçtan uca 64/64 öğe 0 fark; 106 test. D17/D18/D19. Müdür doğruladı.
- 2026-12-09 — **Faz 1 / 009 fixture'lar + NEL** (GPT 6.2 Sol high, task/009-fixtures): 17 senaryo / 25 sentetik DOCX (deterministik), harness `--fixtures`, `fixtures_golden` (D5/D8/D16/D-NFC ayrı testler); docx NEL paritesi düzeltildi. Mevcut golden'lar değişmedi. Müdür doğruladı.
- 2026-12-09 — **Faz 1 TAMAM** (main dd384cd; 113 test). CI: Windows + macOS check yeşil.
- 2026-12-09 — **Faz 2 sözleşmesi** (müdür): `schedule/mod.rs` ortak tipler (Bulletin, WeekPlan, DateException, BulletinRecognition, DateRecognition, Clock); chrono 0.4.45 + serde 1.0.230 eklendi. Briefler 010 (GPT: plan/beklenen/uyarı kapısı) ∥ 011 (Opus: dosya adı tanıma).
- 2026-12-09 — **Faz 2 / 010 plan + beklenen + uyarı** (GPT 6.2 Sol high): model.rs (varsayılan 8 bülten, doğrulama, TOML), expected.rs (bitiş dakikası dahil), gate.rs (yalnız uyarı; slot_for_xml). 126 test. Müdür doğruladı.
- 2026-12-09 — **Faz 2 / 011 dosya adı tanıma** (Opus 5.5 medium): filename.rs + recognize.rs; esnek bülten/tarih tanıma, 1-düzenleme benzerlik (≥5 harf), en uzun eşleşme önce, çelişki → Ambiguous, yılsız tarihte bugüne en yakın yıl. Yalnız sıralama dosyalarında bülten tanıma. Müdür doğruladı.
- 2026-12-09 — **Faz 2 TAMAM** (müdür entegrasyonu): varsayılan alias'lara `OGLEN`, `ANA HABERE` eklendi; `schedule_defaults_integration` testi (varsayılan plan + tanıma + uyarı kapısı birlikte).
- 2026-12-09 — **Faz 3 / 012 arayüz kabuğu** (Neon high, agy, task/012-ui): theme.slint token'ları, 10 bileşen, 5 sayfa + Gallery, açık/koyu. Müdür eleştirisi (headless slint-viewer görüntüleri) → 012-fix-1: eşleşme vurgusu sadeleşti, XML etiket bölünmesi giderildi, arama vurgu aralığı, örnek veri tutarlılığı. Müdür kendi görüntüleriyle doğruladı. Ekran görüntüsü: `slint-viewer --style fluent --screenshot X.png --size 1440x900 --component AppWindow --load-data d.json crates/kaje-app/ui/app.slint`.
- 2026-12-09 — **Faz 4 / 013 oturum modeli** (Opus 5.5 medium, task/013-session): `session.rs` RankingSession (uyarı, öneriler, pick_block, manuel KJ D9, özet, filtre); 160 test. İmza sapmaları onaylandı (PickOutcome, SessionError, Clock, aralık dışı Err). Müdür doğruladı.
- 2026-12-09 — **Faz 4 / 015 sıralama ekranı** (Neon high + fix-1): veri sözleşmesi `ranking_types.slint`, yan panel, öneriler, tüm KJ, manuel KJ, banner'lar, karışma şeridi, DropArea, klavye. Müdür ekran görüntüleriyle kabul etti. main `dfc616a`.
- 2026-12-09 — **016 karışma tespiti (D20)** (Opus medium; 5 saatlik kota bitince kaldığı yerden sürdü): `mixing.rs` yapısal + içerik + sıralama sinyalleri, AUTO 0,80 / SUGGEST 0,50. 04 Şubat Japonya → Suggest 0,75 (sıralamada Japonya satırı varsa Auto 0,90). Gerçek örneklerde yanlış pozitif yok; 5 sentetik senaryo `tests/fixtures/karisma/`. Session: `mix_findings`, `apply_split`, `reject_split`, `undo_auto_split`. 169 test. Müdür doğruladı.
- 2026-12-09 — **Faz 4 / 014 bağlama** (GPT 6.2 Sol high): rfd 0.18.0, arboard 3.7.0, tempfile 3.27.0; arka plan okuma, atomik XML yazımı, settings.toml, canlı saat. 178 test. main `b69a760` (test dosya adı NFC/NFD düzeltmesi müdürden). Windows'ta pencere/diyalog/pano elle denenmedi.
- 2026-12-09 — **Faz 5 Depo tamamlandı.** 017 (GPT): repo modeli, şablon, `.kaje-cop` çöp kutusu, zaman aşımlı UNC yoklaması, Word'de aç, `.doc→.docx` (PowerShell + COM, job object ile temizlik). 018 (Opus): bilgi amaçlı kilit + Word `~$` sahip adı, biçimi koruyan DOCX düzenleme, `NewsId`/`MixKey`. 019 (Neon + Hydrogen renk düzeltmesi): Depo ekranı 12 durum. 020 (GPT, ikinci deneme): bağlama; `copy_to_trash` + `reason` (müdür izniyle çekirdeğe ekleme), image 0.25.10, pdfium-render 0.9.7. 228 test. Windows elle testleri bekliyor.
- Değerlendirme: GPT 6.2 Sol ve Opus ikisi de ilk denemede kabul ölçütlerini karşıladı; Hydrogen CI'da bir sürüm davranışını kaçırdı (küçük).
- 2026-12-09 — **Faz 6 KJ Arama tamam.** 021 (Opus): `search/{parse,index,scan}` 4 düzen + txt kodlamaları (kendi CP1254 tablosu), `fold`, 10k KJ sorgusu 2,43 ms (release, mac), JSON önbellek, iptal, `.doc` için `DocConverter`; müdür düzeltmesi: boşluksuz tire bölmez (D21). 022 (Neon): Arama ekranı 11 durum. 026 (Opus): bağlama — önbellekten anında indeks, arka plan tarama, 100 ms debounce, sürüm sayacı, kopyalama, Depo'da dosyaya git (`Command::Reveal`). Örnek klasörde 159 KJ / 7 dosya. 277 test.
- 2026-12-09 — **Faz 7 kısmi.** 023 (GPT): `ConfigStore` (bozuk dosya yedeklenir + uyarı, sürüm göçü, gelecekteki sürüme yazma reddi), bülten planı kalıcı, `theme`, `search_rescan_minutes`, `cache_dir`. 024 (Neon): Ayarlar (Hakkında + `AboutSlint` atfı dahil) ve Bülten Planı ekranları 11 durum; dolgu kelimeleri ayarı kaldırıldı (sabit liste, müdür kararı). 025 bağlama GPT'de.
- 2026-12-09 — **Faz 8 / 027** (GPT): CI'da Windows macOS'tan bağımsız (macOS runner kapasite yüzünden atanmıyordu); `release.yml` `v*` etiketinde taşınabilir ZIP (exe + pdfium chromium/8179 SHA-256 sabit + lisanslar + BENIOKU.txt) → GitHub prerelease; sürüm 0.1.0-beta.1; winresource ile sürüm bilgisi + simge; cargo-about lisans listesi.
- 2026-12-09 — **Windows CI bulgusu:** bayat kilidi aynı anda devralmada Windows `PermissionDenied` (silme beklemede) → `lock.rs` geçici çekişmede kısa beklemeyle yeniden dener (müdür düzeltmesi).
- 2026-12-10 — **Faz 7 tamam / 025** (GPT): Ayarlar + Bülten Planı + Hakkında bağlandı; kayıt yeniden başlatmadan Depo, XML, Arama, temaya yansır; platform testleri paralelde kararlı. 280 test.
- 2026-12-10 — **028 Windows yarışları** (Opus): çöp kutusu geri yükleme sahipliği (`restoring`), kalıcı silmede geçici hata yeniden denemesi + `partial` işareti, ortak `fs_retry` (kilit, docx_write, write_atomic, arama önbelleği).
- 2026-12-10 — **BETA YAYINLANDI:** `v0.1.0-beta.1` GitHub prerelease (https://github.com/ozcelikcode/kaje-desktop/releases/tag/v0.1.0-beta.1), `KajeDesktop-0.1.0-beta.1-win-x64.zip` 17 MB: exe + pdfium.dll + lisanslar + BENIOKU.txt. Windows CI teşhisiyle çöp kutusu sahipliği `CREATE_NEW` claim dosyasına geçti (Windows'ta `MoveFileExW` tutamaç üzerinden taşıdığı için iki eşzamanlı yeniden adlandırma da başarılı dönebiliyor). Release iş akışında `cargo-about --features cli` düzeltmesi.
- 2026-12-10 — **Depo public öncesi temizlik:** `legacy/` (eski web uygulaması, içinde geçersiz Gemini anahtarı) ve yalnız ona dayanan `tools/golden-harness/` kaldırıldı; git geçmişinden de silindi. Golden JSON'lar `crates/kaje-core/tests/golden/` altında kalır (yeniden üretilemez, artık referans bunlar). Ara `before-*.png` ekran görüntüleri kaldırıldı.

## Müdür kararları (golden açık noktaları, 2026-12-09)
- Dosya adında bülten yoksa `<bulletin>` = yükleme anındaki **beklenen bültenin** başlangıç saati (12:32'de yüklenirse 13:00:00).
- `<date>` yerel (makine saat dilimi) tarihtir; eski koddaki UTC hatası düzeltilir (D-değişikliği olarak port-notes'a işlenecek).
- Dosya adları Rust tarafında NFC'ye normalize edilerek karşılaştırılır.
- Japonya kar KJ'sinin FAS bloğuna karışması (kaynakta `***` eksik): kullanıcıya soruldu; cevaba kadar golden legacy davranışını tutar.

## Yapılacaklar
Bkz. `activeContext.md` → Sıradaki adımlar.

## Bilinen riskler
- Eşleştirme mantığının JS→Rust taşınmasında ince davranış farkları (Türkçe küçük harf, regex farkları). Golden testlerle yakalanacak.
- Word COM yalnızca Windows'ta; mac'te test edilemez → CI'da Windows testi gerekir.
- Ağ paylaşımında dosya kilidi ve izleme güvenilirliği.
