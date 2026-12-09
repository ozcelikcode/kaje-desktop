# 011 — Dosya adından bülten ve tarih tanıma: rapor

**Ajan:** Claude Opus 5.5 (medium), worktree `kaje-wt-011`. git ile durum değiştirilmedi.

## Değişen dosyalar
- `crates/kaje-core/src/schedule/filename.rs` (yeni): `normalize_filename`, `NormalizedName`, `Token` (+ 6 birim test).
- `crates/kaje-core/src/schedule/recognize.rs` (yeni): `FileKind`, `recognize_bulletin`, `recognize_date` (+ 3 birim test).
- `crates/kaje-core/src/schedule/mod.rs`: yalnız `pub mod filename; pub mod recognize;` ve iki `pub use` satırı. Sözleşme tipleri değişmedi.
- `crates/kaje-core/tests/schedule_recognize.rs` (yeni): 5 entegrasyon testi.
- Yeni bağımlılık yok (düzenleme mesafesi elle yazıldı; `chrono`, `unicode-normalization` zaten vardı). `kaje_core::text::tr_upper` yeniden kullanıldı (NFC'yi içinde yapıyor).

## Tasarım özeti
- **Normalize:** uzantı (son noktadan sonra 1–5 ASCII harf/rakam, en az bir harf; böylece `13.07.2026`, `15.00` uzantı sanılmaz) → ilk 1024 karakter → `tr_upper` (NFC dahil) → ASCII katlama (İ Ş Ğ Ü Ö Ç Â Î Û + birkaç Batı aksanı), kesme işaretleri ve kalan birleşen işaretler silinir → harf/rakam dizileri token olur (harf↔rakam geçişi de sınır: `15SIRALAMA`), diğer her karakter (emoji dahil) ayraç.
  Kalıplar tek token: `dd.mm.yyyy` / `dd-mm-yyyy` → `Date`; `HH:MM` → `Number("HHMM")`; `a.bb` → geçerli gün.ay ise yılsız `Date`, değilse saat (`15.00` → `1500`, ay 0 olduğundan).
- **Bülten:** her bültenin adı + alias'ları aynı normalizasyonla token dizisine çevrilir; kelime sınırlı (token dizisi) eşleşir. En uzun eşleşme önce kabul edilir ve token'larını tüketir. Tarih kalıplarındaki sayılar ve tüketilmiş token'lar saat sayılmaz. Kalan sayılar saat: `8/08/15` → o saatte başlayan bülten; `1500/800` → saat+dakika tam eşleşme; `15 00` → ikinci token `00` (veya bir bültenin dakikası) ise dakika. Güç = eşleşen token sayısı; en güçlü düzeyde tek bülten → `Recognized`, birden çok → `Ambiguous` (girdi sırasıyla), hiç → `Unknown`.
- **Benzerlik:** kalıp kelime (alias/ad/ay/dolgu) ≥5 karakterse Levenshtein ≤1, kısaysa tam eşleşme. Sayılar daima tam.
- **Tarih:** `Date` token'ı veya `gün(1–2 hane) AY [yyyy]`; ay adı benzerlikle, iki aya eşit yakınsa ay sayılmaz. Yılsız → `today` yılı, ay `today`'den ≥6 ay ileride ise önceki yıl. `NaiveDate::from_ymd_opt` geçersizse aday düşer. Farklı iki geçerli tarih → `Unknown`. `News` + tarih yoksa: dolgu kelimeleri dışında tek bir 1–2 haneli sayı → bu ayın o günü.

## Bülten vakaları (`bulten_vakalari`; her girdi NFD haliyle de denendi, aynı sonuç)
| Girdi | Beklenen | Sonuç |
|---|---|---|
| `HAYIRLI SABAHLAR.docx` | 08 | Recognized(hayirli-sabahlar) |
| `SABAH-SIRALAMA` | 08 | Recognized(hayirli-sabahlar) |
| `HAYIRLI SABAHLR` (ek) | 08 | Recognized(hayirli-sabahlar) |
| `8 SIRALAMA`, `08 SIRALAMA` (ek) | 08 | Recognized(hayirli-sabahlar) |
| `12 BÜLTENİ` | 12 | Recognized(ogle-arasi) |
| `13 SIRALAMA` | 13 | Recognized(gunun-icinden) |
| `15 SIRALAMA` | 15 | Recognized(gun-ortasi) |
| `15 BÜLTENİ` | 15 | Recognized(gun-ortasi) |
| `15 bulteni` | 15 | Recognized(gun-ortasi) |
| `15 BULTNI` (ek) | 15 | Recognized(gun-ortasi) |
| `15.00 sıralama` | 15 | Recognized(gun-ortasi) |
| `15:00 SIRALAMA`, `15 00 SIRALAMA` (ek) | 15 | Recognized(gun-ortasi) |
| `1500` | 15 | Recognized(gun-ortasi) |
| `15_SIRALAMA` | 15 | Recognized(gun-ortasi) |
| `15 SIRALMA` | 15 | Recognized(gun-ortasi) |
| `16 SIRALAMA` | 16 | Recognized(dunya-bulteni) |
| `17 SIRALAMA` | 17 | Recognized(bes-bulteni) |
| `5 BÜLTENİ` | 17 | Recognized(bes-bulteni) |
| `18 SIRALAMA` | 18 | Recognized(ana-habere-dogru) |
| `ANA HABER'E DOĞRU` | 18 | Recognized(ana-habere-dogru) |
| `ANA HABERE DOGRU` | 18 | Recognized(ana-habere-dogru) |
| `ANA HABER SIRALAMA` | 19 | Recognized(ana-haber) |
| `04-SUBAT-SIRALAMA` | Unknown | Unknown |
| `08 ŞUBAT SIRALAMA` (ek: tarih içindeki 08 saat değil) | Unknown | Unknown |
| `13.07.2026 15 SIRALAMA` | 15 | Recognized(gun-ortasi) |
| `12 ve 13 SIRALAMA` | Ambiguous | Ambiguous([ogle-arasi, gunun-icinden]) |
| `5` (ek: tek başına 5 saat değil) | Unknown | Unknown |
| boş ad | Unknown | Unknown |

## Tarih vakaları (`tarih_vakalari`, today = 2026-02-04; NFD haliyle de aynı)
| Girdi | Tür | Beklenen | Sonuç |
|---|---|---|---|
| `04-SUBAT-SIRALAMA` | Ranking | 2026-02-04 | 2026-02-04 |
| `04 ŞUBAT 2026.docx` | News | 2026-02-04 | 2026-02-04 |
| `04 ûUBAT 2026.docx` | News | 2026-02-04 | 2026-02-04 |
| `4-Şubat.docx` | News | 2026-02-04 | 2026-02-04 |
| `4 Şubat.docx` | News | 2026-02-04 | 2026-02-04 |
| `4 SUBT.docx` (ek) | News | 2026-02-04 | 2026-02-04 |
| `4.docx` | News | 2026-02-04 | 2026-02-04 |
| `04` (ek) | News | 2026-02-04 | 2026-02-04 |
| `4.docx` | Ranking | Unknown | Unknown |
| `13.07.2026` | News | 2026-07-13 | 2026-07-13 |
| `04-02-2026.docx` (ek) | News | 2026-02-04 | 2026-02-04 |
| `HAFTA BAŞI 13.07.2026` | News | 2026-07-13 | 2026-07-13 |
| `31 ŞUBAT` | News | Unknown | Unknown |
| `05 ŞUBAT 2026` | News | 2026-02-05 | 2026-02-05 |
| `REHBER'DE GÜNDEM 03.07.2026` | News | 2026-07-03 | 2026-07-03 |
| `13.07.2026 15 SIRALAMA` (ek) | Ranking | 2026-07-13 | 2026-07-13 |
| `15 SIRALAMA`, `15.00 SIRALAMA` (ek) | Ranking | Unknown | Unknown |
| `10 AĞUSTOS` (ek: 6 ay ileri → önceki yıl) | News | 2025-08-10 | 2025-08-10 |
| `10 TEMMUZ` (ek: 5 ay ileri) | News | 2026-07-10 | 2026-07-10 |
| `04.02` (ek: `dd.mm`) | News | 2026-02-04 | 2026-02-04 |
| `04 ŞUBAT 05 ŞUBAT` (ek: çelişen tarihler) | News | Unknown | Unknown |
| `4 haber 5` (ek: iki sayı) | News | Unknown | Unknown |
| boş ad | News | Unknown | Unknown |

## Gerçek örnek dosya adları (`ornek_dosya_adlari_diskten`; diskten okunur, ham + NFD + NFC üçü de denenir; tarih `News`, today = 2026-02-04)
| Dosya | Tarih | Bülten |
|---|---|---|
| word/`04 ûUBAT 2026.docx` | 2026-02-04 | Unknown |
| word/`04-SUBAT-SIRALAMA.docx` | 2026-02-04 | Unknown |
| word/`05 ûUBAT 2026.docx` | 2026-02-05 | Unknown |
| word/`DöNYA AJANDASI KJ'LER.docx` | Unknown | **Recognized(dunya-bulteni)** — bkz. riskler |
| word/`HAFTA BAûI 13.07.2026.docx` | 2026-07-13 | Unknown |
| word/`REHBER'DE GöNDEM 03.07.2026.docx` | 2026-07-03 | Unknown |
| word/`REHBER'DE GöNDEM 17.07.2026.docx` | 2026-07-17 | Unknown |
| pdf/`04 ûUBAT 2026.pdf` | 2026-02-04 | Unknown |
| pdf/`04-SUBAT-SIRALAMA.pdf` | 2026-02-04 | Unknown |

## Benzerlik eşiği riskleri (`benzerlik_riskleri_belgelenir` testinde sabitlendi)
| Girdi | Sonuç | Yorum |
|---|---|---|
| `SABAHA KADAR` | hayirli-sabahlar | `SABAH`~`SABAHA` (1 ekleme). Türkçe ek alan her kelime 5+ harfli alias'a yaklaşır. |
| `ANA HABER'E` (DOĞRU yok) | ana-haber (19) | `HABER`~`HABERE`. Kullanıcı 18'i kastetmiş olabilir; yanlış uyarı riski. |
| `DÜNYA AJANDASI` / örnek `DöNYA AJANDASI KJ'LER` | dunya-bulteni | `DUNYA` alias'ı tek kelime; Dünya Ajandası ayrı bir haber dosyası. Haber dosyasında bülten tanıma çağrılmazsa sorun değil; çağrılırsa yanlış pozitif. |
| `DUNYADA BUGUN` | Unknown | 2 harf fark → eşleşmez. |
| `ÖĞLEN SIRALAMA` | Unknown | `OGLE` 4 harf → tam eşleşme gerekir; `OGLEN` kaçar (yanlış negatif). |
| `HAYIRLI SABAHLAR 15` | hayirli-sabahlar | 2 token'lık ad, 1 token'lık saati yener ("aynı güçte" kuralı). Çelişen sinyal sessizce çözülüyor; daha temkinli seçenek her çelişkiyi Ambiguous saymak olurdu (müdür kararı). |
| `SABAH 15` | Ambiguous | Eşit güç. |
| `2000 SIRALAMA` | Unknown | 20:00'de bülten yok. |

Diğer riskler:
- Levenshtein ≤1, bitişik harf yer değiştirmesini (`SIRLAAMA`) 2 düzenleme sayar → yakalanmaz. Gerekirse Damerau (OSA) bir satırlık değişiklik.
- Ay benzerliği: 5+ harfli kelimeler ay adına 1 harf uzaklıktaysa ay sayılır (`TEMUZ`, `SUBT` iyi; ama sayıdan sonra gelen ay benzeri herhangi bir kelime de tarih olur). Yalnız sayının hemen ardından geldiğinde aranır, bu riski sınırlar.
- `a.bb` belirsizliği: geçerli gün.ay önce gelir; `12.10 SIRALAMA` 12 Ekim tarihi okunur, 12:10 saati değil. Varsayılan bültenler tam saatte başladığı için (`15.00` ay 0 → saat) şu an etkisiz; dakikalı bülten eklenirse `HH.MM` (MM ≤ 12) yanlış okunur. `HH:MM` her zaman saattir.
- Yıl çıkarımı yalnız briefteki tek yönlü kural: Aralık sonunda `02 OCAK` adı aynı yılın Ocak'ı olur (11 ay geride). Sonuç yalnız uyarı olduğu için zararsız ama yanlış uyarı üretir; simetrik kural (≥6 ay geride → sonraki yıl) müdür kararına bırakıldı.
- 1024 karakterden sonrası işlenmez (dosya adı ≤255; uzun girdide işi sınırlar).

## Kabul kriterleri
| Kriter | Durum | Kanıt |
|---|---|---|
| Tüm bülten ve tarih vakaları geçer | PASS | `cargo test -p kaje-core --test schedule_recognize -- --nocapture` → `test result: ok. 5 passed; 0 failed` (tablolar bu çıktıdan) |
| Hiçbir girdide panik yok (boş, çok uzun, emoji, yalnız noktalama) | PASS | `kotu_girdide_panik_yok` (boş, `.`, `!!!---___`, emoji, 20 000 tekrar `ŞUBAT 15`, 23 haneli sayı, `31.13.2026`, `00.00.0000`, `0 ŞUBAT`, boş bülten listesi) + birim `bos_ve_noktalama_panik_yok` (100 000 karakter) — ok. Girdiye bağlı yolda `unwrap/expect/index panik` yok (indeksler sınır denetimli, sayı ayrıştırma `ok()`). |
| fmt, clippy `-D warnings`, `cargo test --workspace` temiz | PASS | `cargo fmt --all --check` → çıktı yok (FMT_OK); `cargo clippy --workspace --all-targets -- -D warnings` → `Finished`; `cargo test --workspace` → tüm suite'ler `ok` (kaje-core lib 94, schedule_recognize 5, xml_rules 14 …), `0 failed` |

## Atlananlar / sapmalar
- Red/green sırası tam uygulanmadı: testler ve kod aynı adımda yazıldı, ilk çalıştırmada yeşil geçti. Kırmızı aşaması kanıtlanmadı.
- `CoreError` kullanılmadı: tanıma hata döndürmez; tüm "bulunamadı" durumları sözleşmedeki `Unknown`/`Ambiguous` ile ifade ediliyor.
- `memory-bank/progress.md` / `activeContext.md` güncellenmedi (brief bu dosyaları yasaklıyor; müdür işler).
- Kod sayfası onarımı yazılmadı (brief gereği); bozuk adlar benzerlikle tanınıyor.

## Port-notes farkları
- **§9 "macOS'ta adlar NFD saklanıyor":** bu worktree'deki `samples/word` adları diskte **önbirleşik** (`û` = `C3 BB`, `ö` = `C3 B6`, `od -c` ile görüldü), NFD değil. Test her iki biçimi de deniyor; sonuç aynı. Not düzeltilmeli ya da "kopyalama yoluna göre değişir" denmeli.
- port-notes'ta dosya adı tanıma kuralları (dolgu listesi, benzerlik eşiği, `a.bb` gün.ay/saat önceliği, yıl çıkarımı, `News` tek sayı kuralı, uzantı tespiti) yok; D3 satırı yalnız genel kararı veriyor. Yukarıdaki "Tasarım özeti" port-notes'a işlenmeye aday.
- Legacy'de karşılığı yok (D3: eski uygulamada saat kontrolü yoktu), birebir taşıma farkı yok.

## Ek: müdür kararları (2026-12-09)
Bu bölüm yukarıdaki "Tasarım özeti" ve "Benzerlik eşiği riskleri" tablosunda çelişen satırların yerine geçer.

Önce testler yazıldı ve **kırmızı** görüldü: `cargo test -p kaje-core --test schedule_recognize` → `test result: FAILED. 4 passed; 3 failed` (`mudur_karari_yil_simetrik`: `left: Recognized(2026-01-02) right: Recognized(2027-01-02)`; `mudur_kararlari_bulten`: `HAYIRLI SABAHLAR 15` → `Recognized(hayirli-sabahlar)`, beklenen Ambiguous; `bulten_vakalari`: yeni `ANA HABERE` alias'ı ile `ANA HABER SIRALAMA` belirsizleşti). Sonra kod düzeltildi → `7 passed; 0 failed`.

| # | Karar | Uygulama | Doğrulama (test → sonuç) |
|---|---|---|---|
| 1 | Çelişen bülten bilgisi her zaman `Ambiguous` | "Güç" karşılaştırması kaldırıldı. Çakışan ad/alias eşleşmeleri yine en uzun + tam olan lehine elenir; elemeden sonra kalan (ad/alias + saat) bilgiler birden fazla bülteni gösteriyorsa `Ambiguous`. | `HAYIRLI SABAHLAR 15` → Ambiguous([hayirli-sabahlar, gun-ortasi]); `ANA HABER 18` → Ambiguous([ana-habere-dogru, ana-haber]); `HAYIRLI SABAHLAR 08` → hayirli-sabahlar; `12 ve 13 SIRALAMA` → Ambiguous (değişmedi) |
| 2 | Yıl simetrik: önceki/aynı/sonraki yıldan `today`'e en yakın | `resolve_date`: üç adaydan geçerli olanlar, mutlak gün farkı en küçük | `02 OCAK` @2026-12-30 → 2027-01-02; `30 ARALIK` @2026-01-02 → 2025-12-30; `02.01` @2026-12-30 → 2027-01-02; `10 AĞUSTOS` @2026-02-04 → 2025-08-10; `10 TEMMUZ` → 2026-07-10; `02 OCAK 2026` (yıllı) @2026-12-30 → 2026-01-02; `29 ŞUBAT` @2028-03-01 → 2028-02-29; `29 ŞUBAT` @2026-02-04 → Unknown |
| 3 | Tam eşleşme benzerlikten önce; test alias'ları `ANA HABERE` (18), `OGLEN` (12) | Her eşleşme benzerlikle eşleşen token sayısını taşır; sıralama (uzunluk ↓, benzerlik sayısı ↑). Aynı aralıkta tam eşleşme varsa benzerlik eşleşmesi elenir. | `ANA HABER'E` → ana-habere-dogru; `ANA HABER'E SIRALAMA` → ana-habere-dogru; `ANA HABER` / `ANA HABER SIRALAMA` → ana-haber; `ANA HABERE DOGRU` → ana-habere-dogru; `ÖĞLEN SIRALAMA` → ogle-arasi; `ÖĞLE SIRALAMA` → ogle-arasi |
| 4 | `recognize_bulletin` yalnız sıralama dosyaları için | `recognize.rs` modül dokümanına yazıldı (`DÜNYA AJANDASI` örneğiyle) | — (doküman) |

**Yorum (karar 3):** "Tam eşleşme her zaman önce" kuralını *aynı uzunluktaki* eşleşmeler arasında uyguladım; daha uzun ad/alias eşleşmesi önce gelir. Böylece yazım hatalı `ANA HABER DOĞRU` (3 token, benzerlikle) → **18**, 2 token'lık tam `ANA HABER` (19) onu yenmez (testte sabit). Kelimesi kelimesine okuma (her tam eşleşme, daha uzun benzerlik eşleşmesini de yener) bu adı 19'a götürürdü. Müdür farklı istiyorsa sıralama anahtarı tek satır değişir.

Güncel risk durumu: `ANA HABER'E` ve `ÖĞLEN` riskleri yeni alias'larla kapandı (alias'lar varsayılan plana eklenene kadar yalnız testte geçerli). `HAYIRLI SABAHLAR 15` artık sessizce çözülmüyor. `SABAHA KADAR` ~ `SABAH` ve `DÜNYA AJANDASI` ~ `DUNYA` sürüyor; ikincisi yalnız sıralama dosyasına uygulandığı için kabul edildi.

Son kontrol: `cargo fmt --all --check` → temiz; `cargo clippy --workspace --all-targets -- -D warnings` → `Finished` (uyarı yok); `cargo test --workspace` → tüm suite'ler ok, `schedule_recognize` 7 passed, 0 failed.
