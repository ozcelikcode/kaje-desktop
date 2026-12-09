# Active Context

## Şu anki odak (2026-12-09)
Proje iskeleti kuruldu: AGENTS.md, memory-bank, ADR-0001, eski kaynak `legacy/web/` altında. Henüz Rust kodu yok.

## Sıradaki adımlar
1. Geliştirme Mac'ine Rust (rustup) kurulumu — kullanıcı onayı bekleniyor.
2. **Planlama ajanı (Opus 5.5 medium):** `legacy/web/assets/kaje.js` mantığını fonksiyon fonksiyon çıkarıp `memory-bank/port-notes.md` yazar (girdi, çıktı, kenar durumlar, eşik değerleri). Ardından faz planı `memory-bank/plan.md`.
3. Golden test verisi: kullanıcıdan gerçek örnek haber + sıralama DOCX dosyaları ve beklenen XML çıktıları istenecek.
4. Faz 1: workspace + `kaje-core` (docx, extract, ranking, xml) + golden testler.
5. Faz 2: `schedule` (bülten kuralı) + testler. Faz 3: Slint arayüz iskeleti (Neon). Faz 4: Depo + Arama.

## Açık sorular
- Gerçek örnek dosyalar (anonim olabilir) nerede?
- XML çıktı dosyasının Windows'taki varsayılan konumu?
- Ağ paylaşımı türü (SMB `\\sunucu\paylasim` mı, eşlenmiş sürücü mü)?
