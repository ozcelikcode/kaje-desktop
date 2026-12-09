# 016 — Karışan haber tespiti ve bölme önerisi (D20) — Rapor

**Ajan:** Claude Opus 5.5 (alt ajan) · **Worktree:** `kaje-wt-016` · git durumu değiştirilmedi.

## 1. Analiz: 04 Şubat FAS / Japonya sınırı

FAS bloğu (`04 ŞUBAT 2026.docx`, paragraf 15–41). K = kalın.

| Par. | K | İçerik | Not |
|---|---|---|---|
| 15 | | `***` | blok açılır |
| 16 | K | FAS’TA SEL FELAKETİ | blok başlığı |
| 17 | K | FAS’TA LUKUS NEHRİ’NİN TAŞMASIYLA … CAN KAYBI 40'A YÜKSELDİ. **JAPONYA'DA 3 METREYE BULAN KAR YAĞIŞI SONRASI EN AZ 30 KİŞİ HAYATINI KAYBETTİ, 290 KİŞİ YARALANDI.** | spot **iki haberi birlikte** özetliyor |
| 18 | K | VTR | |
| 19–23 | | FAS gövdesi (büyük harf) | |
| 24–27 | | 4 bağlantı satırı (ilkha, youtube) | FAS kaynakları |
| 28 | | JAPONYA'DA REKOR KAR YAĞIŞI SONRASI CAN KAYBI ARTIYOR… | Japonya'nın ilk satırı: büyük harf, 56 karakter, **kalın değil**, kendi spotu/VTR'si yok |
| 29–34 | | Japonya gövdesi | |
| 35–38 | | 4 bağlantı satırı (iha, youtube) | Japonya kaynakları |
| 39 | K | KJ: FAS’TA SEL FELAKETİ – … 40 ÖLÜ | |
| 40 | K | KJ: JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU - … 290 KİŞİ YARALANDI | |
| 41 | | `***` | |

**Legacy kurtarma neden tetiklenmedi** (port-notes §3.1 adım 4 şartı: `!kj && inBlock && headlineFound && currentGroup.length > 0 && !metadata && isEmphasized && isLikelyHeadline`):
1. `currentGroup.length > 0` tutmuyor: iki haberin KJ'leri **en sonda toplu** (39–40); par. 28'e gelindiğinde blokta hiç KJ yok. Kural "KJ'leri tamamlanmış bloktan sonra gelen başlık" varsayıyor; burada haberler metin + metin + KJ'ler sırasıyla yazılmış.
2. `isEmphasized` tutmuyor: par. 28 kalın değil (bu belgede bütün gövde paragrafları zaten büyük harf olduğu için `isLikelyHeadline` tek başına ayırt edici değil).
3. Ek bulgu: spot (17) iki haberi birlikte anıyor; editör iki haberi tek paket olarak hazırlamış görünüyor. Bu yüzden içerik karşılaştırmasında spot hiçbir bölüme katılmıyor (yoksa Japonya KJ'si FAS bölümüne %62 benziyordu).

**Karışmayı gösteren sinyaller:** blok içinde bağlantı satırlarından sonra yeniden metin başlaması; Japonya KJ'sinin üst başlığının blok başlığıyla sıfır ortak sözcüğü; KJ'nin Japonya bölümüyle %77, FAS gövdesiyle %0 örtüşmesi; aday başlığın (par. 28) KJ üst başlığıyla örtüşmesi (Jaccard 0,30).

## 2. Algoritma (`crates/kaje-core/src/mixing.rs`)

1. Bloğun paragrafları (yeni `ExtractResult.layouts` ile; başlıktan bloğu kapatan paragrafa kadar) KJ / bağlantı / VTR / EDİTÖR / metin olarak sınıflanır.
2. **Aday sınır** yalnız yapısal ipucu olan metin paragrafıdır; ilk VTR'den önceki metin (başlık+spot) ve ardışık adaylar hariç. İpucu yoksa blok hiç incelenmez (HÜDA PAR, BATI'DAN İTHAL, DÜNYA AJANDASI gibi çok KJ'li bloklar böylece aday bile olmaz).
3. KJ'ler bölümlere içerik örtüşmesiyle (KJ token'larının bölüm metninde bulunma oranı) dağıtılır. Üst başlığı blok başlığına benzeyen (Jaccard ≥ 0,25) KJ ve aynı üst başlığı paylaşan KJ grupları blokta kalır. KJ almayan bölümün sınırı kaldırılır; blokta hiç KJ kalmıyorsa bulgu yok.
4. Her sınır için puan toplanır, seviye eşiklerle belirlenir.

### Sinyaller ve ağırlıklar

| Sinyal | Ağırlık | Gerekçe |
|---|---|---|
| Önceki haberin KJ'lerinden sonra yeni metin | +0,30 | Legacy kurtarmanın kalın olmayan hâli; gerçek örneklerde KJ'den sonra yalnız EDİTÖR/bağlantı/`***` gelir |
| Bağlantı satırlarından sonra yeni metin | +0,20 | Bağlantılar haber sonunu işaretler (Japonya); tek başına zayıf, Auto'ya yetmez |
| Ardından VTR (≤1 paragraf arayla) | +0,20 | Haber yapısının (başlık/spot/VTR) tekrarı |
| Kalın, başlık benzeri (≤120 kr.) | +0,20 | Legacy'nin başlık ölçütü |
| Küçük harfli gövdede kalın olmayan büyük harfli kısa satır | +0,15 | Kalınlık yoksa daha zayıf |
| Kısa başlık (≤90 kr.) bonusu | +0,05 | |
| Yapısal toplam üst sınırı | 0,45 | Yapı tek başına Auto'ya ulaşamaz |
| Taşınan KJ üstü blok başlığıyla hiç örtüşmüyor | +0,15 (az örtüşme +0,05) | |
| İçerik farkı (yeni bölüm − diğer) ≥ 0,30 / ≥ 0,15 / < 0 | +0,25 / +0,15 / −0,10 | |
| Aday başlık KJ üstüyle örtüşüyor (≥0,20) | +0,10 | |
| Sıralama: yeni haber başka satırla eşleşiyor (skor ≥ 0,3) | +0,15 | |
| Sıralama: iki bölüm aynı satıra benziyor | −0,20 | |
| Karşı: aday başlık blok başlığıyla örtüşüyor (≥0,25) | −0,20 | Aynı konunun devamı |
| Karşı: bloğun kendi (başlığa ait) KJ'si yeni bölümü de anlatıyor | −0,30 | Aynı haberin ikinci bölümü |

### Eşikler
`AUTO_THRESHOLD = 0,80`, `SUGGEST_THRESHOLD = 0,50` (adlandırılmış sabitler). Yapısal tavan 0,45 + içerik en çok 0,50 olduğundan Auto için **hem güçlü yapı hem güçlü içerik** gerekir; bağlantı-tabanlı sınır (0,25) ancak sıralama doğrularsa Auto olur.

## 3. Bulgular

| Belge | Bloklar | Auto | Suggest | None-adaylar |
|---|---|---|---|---|
| 04 ŞUBAT 2026 | 23 | 0 | 1 — FAS → Japonya, **0,75** | 0 |
| 04 ŞUBAT + sıralamaya Japonya satırı eklenmiş (test) | 23 | 1 — Japonya, 0,90 | 0 | 0 |
| 05 ŞUBAT 2026 | 7 | 0 | 0 | 0 |
| DÜNYA AJANDASI KJ'LER | 3 | 0 | 0 | 0 |
| REHBER'DE GÜNDEM 03.07 | 6 | 0 | 0 | 0 |
| HAFTA BAŞI 13.07, REHBER'DE GÜNDEM 17.07 | 0 | 0 | 0 | 0 |
| Legacy sentetik fixture'lar (17 senaryo) | – | 0 | 0 | 0 |

**Japonya neden Suggest:** yapısal kanıt yalnız "bağlantılardan sonra metin" (+0,20) ve kısa başlık (+0,05); başlık kalın değil, kendi spotu/VTR'si yok, spot iki haberi birlikte anıyor. İçerik kanıtı tam (0,50) → 0,75. Japonya sıralamada olmadığından sıralama desteği yok. Yanlış otomatik bölme daha zararlı olduğu için bu düzey öneriye düşer. Sıralamada Japonya ayrı satır olarak bulunursa +0,15 → 0,90 Auto. (Yan etki olarak mevcut `tests/session.rs` beklentileri — 23 blok, 64 KJ — değişmeden kalır.)

Tek Suggest bulgusunun gerekçeleri (kullanıcıya gösterilen): "Bağlantı satırlarından sonra yeni bir metin başlıyor", "Taşınan KJ'nin üst başlığı blok başlığıyla hiç örtüşmüyor", "KJ içeriği yeni bölümle örtüşüyor (%77 / önceki haber %0)", "Aday başlık KJ üst başlığıyla örtüşüyor", "Yeni haber sıralamada yok; bölünürse XML'e yazılmaz".

### Sentetik senaryolar (`tests/fixtures/karisma/`, `make_fixtures.py::mixing_scenarios`)

| Senaryo | Beklenen | Sonuç |
|---|---|---|
| karisma-acik (kalın başlık+spot+VTR, KJ'ler sonda) | Auto | Auto 0,95 |
| karisma-belirsiz (yalnız bağlantı sonrası metin) | Suggest | Suggest 0,65 |
| karisma-devam (aynı haberin ikinci bölümü, 3 KJ) | None | None 0,45 (karşı sinyal −0,30) |
| karisma-kalin-degil (küçük harfli gövde, kalın olmayan başlık) | Suggest | Suggest 0,70 |
| karisma-uclu (üç haber) | 2 bulgu | Auto 0,95 ×2 → 3 blok |

Fixture'lar alt klasörde: `fixtures_golden.rs` üst klasördeki her DOCX için legacy golden bekliyor. `make_fixtures.py` tam çalıştırıldığında mevcut fixture'lar bayt bayt aynı üretildi (git'te değişiklik yok).

## 4. Oturum API'si (`session.rs`)

- `mix_findings() -> Vec<MixFindingView { finding, status, blocks }>`; `MixStatus::{AutoApplied, Applied, Pending, Undone}`; reddedilen öneriler listelenmez. `blocks` = uygulandıysa güncel `(kalan, ayrılan)` blok indeksi.
- `apply_split(&MixFindingId)`, `reject_split(&MixFindingId)`, `undo_auto_split(&MixFindingId)`; hatalar `SessionError::MixFindingNotFound`, `SessionError::NotAutoSplit`.
- `SessionWarning::AutoSplit { id, headline, new_headline, moved }` (Türkçe Display, "Geri alınabilir").
- `MixFindingId { source, split_at_paragraph }` kalıcı kimlik; kararlar dosya yüklü kaldıkça korunur, dosya kaldırılınca silinir. Bölme durumu değişince blok seçimleri (`picks`) sıfırlanır, manuel KJ'ler kalır (D9 ile aynı).
- Her hesapta: çıkarım → tespit (sıralama başlıklarıyla) → `Auto` + onaylanan bölmeler `apply_splits` ile → eşleştirme → XML.

`mixing.rs` dışa açık API: `detect_mixing(docs, &extract, &ranking_headers)`, `apply_splits(extract, &[&MixFinding]) -> (ExtractResult, Vec<Option<(usize, usize)>>)`, `MixFinding`, `MixLevel`, `MixFindingId`, eşik sabitleri.

## 5. Değişen dosyalar
- `crates/kaje-core/src/mixing.rs` (yeni), `src/lib.rs` (`pub mod mixing;`)
- `src/extract.rs`: `BlockLayout` + `ExtractResult.layouts` (blok paragraf aralığı ve KJ paragrafları), `is_emphasized` yardımcı, üç yardımcı `pub(crate)`. Legacy çıktısı değişmedi.
- `src/session.rs`: yukarıdaki API.
- `tests/mixing.rs` (9 test, `degisiklik_d20_fas_ve_japonya_ayri_bloklar` dahil), `tests/fixtures/karisma/*.haber.docx` (5), `tools/fixtures/make_fixtures.py` (yalnız ekleme).
- `pipeline::build_bulletin` legacy kalır (golden'lar 0 fark); D20 yalnız oturumda uygulanır.

## 6. Komutlar
- `cargo fmt --all -- --check` → temiz
- `cargo clippy --workspace --all-targets -- -D warnings` → temiz
- `cargo test --workspace` → bütün testler geçti (kaje-core birim 95, mixing 9, golden/session/xml vb. hepsi ok)

## 7. Kabul kriterleri
- [x] 04 Şubat Japonya karışması tespit edilir (Suggest 0,75); bölme sonrası FAS (1 KJ) ve Japonya ayrı bloklar; FAS satırı yine blok 1 ile eşleşir; Japonya sıralamada olmadığı için XML'de yok (24 blok, 63 KJ).
- [x] Gerçek örneklerde Auto yanlış pozitif yok; tek Suggest gerekçeli (§3).
- [x] Sentetik 5 senaryo beklenen seviyede.
- [x] Golden testleri 0 fark; D20 farkı ayrı testte.
- [x] fmt, clippy `-D warnings`, `cargo test --workspace` temiz.

## 8. Bilinen sınırlar / riskler
- Ağırlıklar tek gerçek karışma örneği + sentetik senaryolarla ayarlandı; yeni gerçek örneklerle yeniden kalibre edilmeli.
- İçerik örtüşmesi basit token eşleşmesidir (stem sınırlı: `yağışlar`/`yağışı` farklı token). Kısa gövdeli haberlerde içerik kanıtı zayıflar → Suggest'e düşer (güvenli yön).
- Sınır ipucu olmayan karışma (bağlantı, VTR, kalın başlık, KJ sonrası metin yok; büyük harfli gövde) **bulunmaz**.
- Bulgu kimliği dosya adı + paragraf: aynı adla iki farklı dosya yüklenirse kararlar paylaşılır.
- Ayrılan haberin başlığı ilk paragrafıdır (≤120 karakter, yoksa KJ üstü); Japonya örneğinde sonda "…" taşır.
- `memory-bank/**` bu görevde yazılamadığı için port-notes/progress güncellemesi müdüre bırakıldı.
