# 016 — Karışan haber tespiti ve bölme önerisi (D20)

**Model:** Claude Opus 5.5 (medium) — Claude Code alt ajanı
**Bağımlılık:** Faz 1 ✓ (extract), 013 ✓ (session)
**Paralel güvenli mi:** Evet — ayrı worktree. 015 (Neon) `crates/kaje-app/ui/**` yazar; 014 (GPT, bağlama) bu görev bitmeden başlamaz. Sen yalnız `kaje-core` yazarsın.

## Amaç
Haber dosyasında ayraç (`***`) unutulduğunda iki haber tek blokta birleşiyor. Kullanıcı kararı: **ayrı haber sayılır**, sistem karışmayı **kendisi bulur** ve dengeli davranır:
- **Yüksek güven →** otomatik böl, kullanıcıya bilgi ver, geri alınabilsin.
- **Orta güven →** öneri sun ("Bu blokta iki haber karışmış olabilir — Böl / Birleşik bırak").
- **Düşük güven →** dokunma.
Yanlış otomatik bölme, kaçırılan karışmadan daha zararlıdır (yayında yanlış KJ). Bu yüzden otomatik eşik temkinli olmalı; emin olunmayan her şey öneriye düşmeli.

Gerçek örnek: `samples/word/04 ?UBAT 2026.docx` — Japonya kar haberi FAS sel haberinin bloğuna karışmış (golden `04-subat-haber.json` içinde FAS bloğu 2 KJ: "FAS'TA SEL FELAKETİ…" ve "JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU…"). Önce bu belgede iki haberin sınırında hangi paragrafların olduğunu (başlık, kalınlık, büyük harf oranı, spot, VTR, KJ satırları) incele ve eski kurtarma kuralının (port-notes §3, "KJ'leri tamamlanmış bloktan sonra gelen kalın büyük-harf başlık") neden tetiklenmediğini raporla.

## Önce oku (en fazla 3)
1. `AGENTS.md`
2. `memory-bank/productContext.md` §1 "Karışan haberler" ve `memory-bank/port-notes.md` §3 + §12 (D20)
3. `crates/kaje-core/src/extract.rs` ve `crates/kaje-core/src/session.rs`

## Yapılacaklar
1. **Analiz (rapora):** Japonya sınırındaki paragraf dizisi; legacy kurtarmanın neden kaçırdığı; hangi sinyallerin karışmayı gösterdiği.
2. **Algoritma** `crates/kaje-core/src/mixing.rs` (yeni modül; `lib.rs`'e `pub mod mixing;`): blok başına aday bölme noktaları ve güven puanı üret. Önerilen sinyaller (ağırlıkları gerekçelendir, örnekle ve fixture'larla ayarla):
   - Blok içinde başlığa benzeyen paragraf (kalın, büyük harf oranı yüksek, kısa) — özellikle bloğun bir önceki habere ait KJ'leri **zaten görülmüşken** veya araya gövde metni girmişken.
   - KJ satırının ÜST KJ'sinin blok başlığıyla kelime benzerliği (`tokenize_for_match`/stem/jaccard) çok düşük, ama bloğun içindeki aday başlıkla yüksek.
   - Blok içinde ikinci bir "spot/VTR/KJ döngüsü" başlaması (haber yapısının tekrarı).
   - Sıralama dosyası yüklüyse: aday başlık sıralamadaki **başka** bir satırla eşleşiyor veya bloğun KJ'leri iki farklı sıralama satırına ayrışıyor → güveni artırır. Aday başlık sıralamada hiç yoksa bölme yine yapılır ama o haber XML'e yazılmaz.
   - Karşı sinyaller: aynı konunun devamı (ortak özel isimler, ÜST KJ'lerin aynı başlığı paylaşması — ör. "BATI'DAN İTHAL EDİLEN YAŞAM TARZI" bloğundaki 3 KJ gibi aynı habere ait çoklu KJ'ler bölünmemeli).
   - Çıktı: `MixFinding { block_index, split_at_paragraph, new_headline, moved_kj_lines, confidence: f64, level: Auto|Suggest|None, reasons: Vec<String /* Türkçe, kullanıcıya gösterilebilir */> }`.
   - Eşikler sabit ve adlandırılmış; `Auto` için yüksek eşik.
3. **Oturuma bağlama** (`session.rs`): `mix_findings()`; `Auto` bulgular çıkarımda uygulanır (bloklar bölünür) ve `SessionWarning::AutoSplit { … }` bilgisi üretilir; `apply_split(finding_id)`, `reject_split(finding_id)`, `undo_auto_split(finding_id)`. Kullanıcı kararı aynı haber dosyası yüklü kaldıkça korunur. Bölme sonrası eşleştirme ve XML yeniden hesaplanır.
4. **Testler** `crates/kaje-core/tests/mixing.rs`:
   - 04 Şubat: Japonya bulunur (`Auto` veya en az `Suggest` — hangisi olduğunu ve neden olduğunu raporla); bölme sonrası FAS bloğu yalnız FAS KJ'sini taşır; Japonya ayrı blok olur; sıralamada Japonya yoksa XML'de yer almaz; FAS satırı yine eşleşir.
   - **Yanlış pozitif yok:** 04 Şubat'taki diğer 22 blok, 05 Şubat ve diğer örnek dosyalar için `Auto` bulgu yok; aynı habere ait çoklu KJ'ler (HÜDA PAR, BATI'DAN İTHAL…) bölünmez. Varsa `Suggest` bulgularını tek tek listele ve gerekçelendir.
   - Sentetik fixture'lar (`crates/kaje-core/tests/fixtures/` + `tools/fixtures/make_fixtures.py`'ye yeni senaryolar ekleyebilirsin; mevcut olanları değiştirme): açık karışma (Auto), belirsiz karışma (Suggest), aynı konunun devamı (None), ikinci haberin başlığı kalın değil (Suggest), üç haberin birleşmesi.
   - Kullanıcı kararları: reddedilen öneri tekrar gösterilmez; geri alınan otomatik bölme geri birleşir.
5. Rapor: `docs/agent-tasks/reports/016-report.md` — analiz, sinyaller ve ağırlıklar, eşikler, her test belgesinin bulguları (tablo), bilinen sınırlar.

## Sahip olunan dosyalar / Dokunma
- Yazabilirsin: `crates/kaje-core/src/mixing.rs`, `crates/kaje-core/src/lib.rs` (yalnız `pub mod mixing;`), `crates/kaje-core/src/session.rs`, `crates/kaje-core/src/extract.rs` (yalnız bölmeyi uygulamak için gereken küçük, golden'ı bozmayan değişiklikler), `crates/kaje-core/tests/mixing.rs`, `tools/fixtures/make_fixtures.py` (yalnız ekleme), `crates/kaje-core/tests/fixtures/**` (yalnız yeni dosya), rapor.
- Dokunma: `crates/kaje-app/**`, mevcut golden JSON'lar (legacy davranışı kaydı olarak kalır; D20 farkını ayrı `degisiklik_D20_*` testinde doğrula), `legacy/**`, `samples/**`, `memory-bank/**`. git ile durum değiştirme yok.

## Kabul kriterleri
- [ ] 04 Şubat Japonya karışması tespit edilir; bölme sonrası FAS ve Japonya ayrı bloklar; XML doğru.
- [ ] Gerçek örneklerde `Auto` yanlış pozitif yok; `Suggest` bulguları raporda gerekçeli.
- [ ] Sentetik 5 senaryo beklenen seviyede.
- [ ] Mevcut golden testleri (legacy kaydı) 0 fark; D20 farkı ayrı testte.
- [ ] fmt, clippy `-D warnings`, `cargo test --workspace` temiz.
