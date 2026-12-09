# 003 — Metin yardımcıları `kaje-core::text` — Rapor

**Ajan:** Claude Opus 5.5 (Claude Code alt ajanı) · **Worktree:** `kaje-wt-003` · **Tarih:** 2026-12-09

## Değişen dosyalar
- `crates/kaje-core/src/text.rs` — tüm fonksiyonlar + 43 birim test.
- `crates/kaje-core/tests/text_golden.rs` — yeni; `text_cases.json` altın testi.
- `Cargo.toml` (kök) — `[workspace.dependencies]` altına 2 satır eklendi.
- `crates/kaje-core/Cargo.toml` — `[dependencies]` altına 1 satır; yeni `[dev-dependencies]` bölümü (1 satır).
- `Cargo.lock` — otomatik güncellendi (+11 satır).
- `lib.rs`'ye dokunulmadı (gerek olmadı).

## Yazılan API (`kaje_core::text`)
`is_js_whitespace`, `js_trim`, `tr_lower`, `tr_upper` (yeni), `normalize_text`, `normalize_headline_key`,
`MATCH_STOPWORDS: &[&str]` (29), `stem_turkish_match_token(&str) -> &str`, `tokenize_for_match -> Vec<String>`,
`jaccard_similarity -> f64`, `split_kj -> (String, String)`, `split_pipe -> (String, String)`, `escape_xml_text`,
`has_empty_alt_kaje -> bool`, `normalize_search_text`.

Regex kullanılmadı: bütün desenler (karakter sınıfları, `\s+` daraltma, `/[-|]\s*$/`) açık karakter eşleşmesiyle
yazıldı. Böylece JS `\s` (U+FEFF dahil, U+0085 hariç) ve u'suz regex farkları tamamen kontrol altında; `regex` bağımlılığı gerekmedi.

## Eklenen bağımlılıklar
| Crate | Sürüm | Tür | Neden | Doğrulama |
|---|---|---|---|---|
| `unicode-normalization` | `=0.1.26` | dependency | NFD girdiyi NFC'ye çevirmek (port-notes §2 "NFD girdi") | `cargo search` / `cargo info`: crates.io'da var, unicode-rs organizasyonu; API (`UnicodeNormalization::nfc`, `is_nfc`) indirilen kaynakta kontrol edildi (context7'de kayıt yok) |
| `serde_json` | `=1.0.157` | dev-dependency | Altın JSON'u okumak (`Value` ile; `serde` derive gerekmedi) | `cargo search serde_json` → 1.0.157 |

## Kabul kriterleri
| Kriter | Sonuç | Kanıt |
|---|---|---|
| `cargo test -p kaje-core` geçer; golden tüm vakalar, 0 fark | **PASS** | `text_golden: 567 vaka karşılaştırıldı` · `test result: ok. 1 passed; 0 failed` (her vaka için normalizeText + tokenizeForMatch + splitKJ = 1701 karşılaştırma, 0 fark) |
| plan.md 1.1 tablo testleri ve `tr_upper` testleri | **PASS** | birim testler `test result: ok. 43 passed; 0 failed`. Tablo: `tr_lower_noktasiz_ve_noktali_i` (UNICEF→unıcef, UNİCEF→unicef), `normalize_text_kesme_isareti_ayri_token` (EGE'DE→ege de), `js_trim_bom_kirpar`/`normalize_text_bom_ve_bosluk` (U+FEFF), `tr_lower_nfd_girdi`/`normalize_text_nfd_girdi`, `split_kj_ayrac_onceligi` (KASR EL-KEBİR – X), `split_pipe_ilk_iki_parca` (a\|b\|c→(a,b)); `degisiklik_kj_buyuk_harf_*` 4 test |
| fmt, clippy `-D warnings` temiz | **PASS** | `cargo fmt --all --check` → exit 0; `cargo clippy --workspace --all-targets -- -D warnings` → "No issues found" |
| `text.rs`'de `unwrap()`/`expect()`/`panic!` yok | **PASS** | `grep -nE '\.unwrap\(\)\|\.expect\(\|panic!' crates/kaje-core/src/text.rs` → eşleşme yok (exit 1). `split_pipe`'ta yalnız `unwrap_or_default` var (panik yok). |
| `cargo test --workspace` | **PASS** | tüm crate'ler `test result: ok`, 0 failed |

Her fonksiyon için ≥3 test var (boş girdi, Türkçe harfler İ ı I i Ş Ğ Ü Ö Ç, NFD, BOM, 20 000 token'lık uzun metin dahil).

## Atlananlar / notlar
- Red/green: `text.rs` başlangıçta boştu, golden test o hâliyle derlenemezdi (kırmızı); ayrı bir "kırmızı" çalıştırma çıktısı kaydedilmedi.
- `fmt` ilk çalıştırmada `text.rs`'de iki satır kırma farkı verdi; yalnız kendi dosyalarım `rustfmt --edition 2024` ile biçimlendirildi (`cargo fmt --all` çalıştırılmadı ki 004'ün dosyalarına dokunulmasın).
- `memory-bank/progress.md` güncellenmedi (brief bu görevde memory-bank'e yazmayı yasaklıyor; müdür işler).

## Port-notes farkları
1. **NFC yeri (§2 tuzaklar "NFD girdi"):** port-notes "girişte NFC" diyor ama yeri belirtmiyor. NFC `tr_lower` ve `tr_upper` içinde yapılıyor; dolayısıyla `normalize_text`, `normalize_headline_key`, `tokenize_for_match`, `jaccard_similarity`, `normalize_search_text` NFD girdide JS'ten **bilerek** farklıdır (JS NFD `Ş` → `s ` üretir, Rust → `ş`). `split_kj`, `split_pipe`, `escape_xml_text`, `has_empty_alt_kaje` girdiyi değiştirmez (NFC uygulanmaz, legacy ile birebir). Port-notes'a "eski → yeni → neden" kaydı eklenmeli.
2. **JS boşluk kümesi (§2 tuzaklar `trim()`/`\s`):** yalnız U+FEFF'in eklenmesi yetmez; Rust `char::is_whitespace` U+0085 (NEL)'i boşluk sayar, JS saymaz. `is_js_whitespace` bunu dışlar. Port-notes'a eklenmeli.
3. **§2.4 stem kuralı belirsiz:** "ilk uyan ek, gövde ≥ 3 ise kesilir" ifadesi "ilk uyan ek gövdeyi kısaltıyorsa hiç kesme" diye okunabilir. JS gerçeği: hem `endsWith` hem uzunluk şartını **birlikte** sağlayan ilk ek kesilir; şartı sağlamayan ek atlanıp aramaya devam edilir. Örnek: `evlerinden` → `lerinden` (gövde 2) atlanır, `inden` kesilir → `evler`. Uygulama JS'e uyar; test `stem_tek_ek_ve_bos`.
4. **§2.8 `|` ayracı / `split_pipe`:** `split_pipe` yalnız `|` bölmesini yapar; "`|` yoksa `split_kj`" seçimi çağırana bırakıldı (legacy'de de çağıran yerde). Ayrıca legacy çağrı yerlerinde (satır 445, 717, 1318) `parts.upper || line` yedeği var: `split_kj` üst KJ boş dönerse (yalnız boşluklu satır) ham satır kullanılır. Bu yedek port-notes §2.7/2.8'de yazmıyor; `split_kj`'de değil, çağıran modülde (extract/ranking) uygulanmalı.
5. **§2.3 sayısı:** `MATCH_STOPWORDS` 29 sözcüktür (testte sabitlendi).
6. Önemsiz, kayıt için: u'suz JS regex'te BMP dışı karakter (emoji) `normalizeText` 5. adımda iki boşluk üretir, Rust bir; 6. adım daralttığı için çıktı aynıdır. `splitKJ`'deki `idx > 0` UTF-16 indeksidir, Rust bayt indeksi; `> 0` karşılaştırmasında eşdeğer.

## Açık riskler
- 004 de `Cargo.toml` dosyalarına satır ekliyorsa birleştirmede basit satır çakışması olabilir (yalnız ekleme yapıldı, mevcut satırlar değişmedi). `[dev-dependencies]` başlığı 004'te de eklenirse başlık birleştirilmeli.
