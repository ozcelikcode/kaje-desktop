# Progress

## Yapılanlar
- 2026-12-09 — Eski web projesi incelendi (kaje.html, kaje.js, gundem-siralama.html, eski memory-bank).
- 2026-12-09 — Kullanıcı kararları alındı ve `productContext.md`'ye yazıldı (saf Rust, Windows hedefi, bülten RET kuralı, depo, arama, Gemini kaldırma, gündem sıralamaya dokunmama).
- 2026-12-09 — Arayüz için Slint seçildi (ADR-0001).
- 2026-12-09 — Yeni private proje `kaje-desktop` oluşturuldu; eski kaynak `legacy/web/` altına salt okunur referans olarak kopyalandı.

## Yapılacaklar
Bkz. `activeContext.md` → Sıradaki adımlar.

## Bilinen riskler
- Eşleştirme mantığının JS→Rust taşınmasında ince davranış farkları (Türkçe küçük harf, regex farkları). Golden testlerle yakalanacak.
- Word COM yalnızca Windows'ta; mac'te test edilemez → CI'da Windows testi gerekir.
- Ağ paylaşımında dosya kilidi ve izleme güvenilirliği.
