# Active Context

> 2026-12-09: Faz 0 tamam. Faz 1: 1.1 text, 1.2 docx, 1.3 extract, 1.4 ranking tamam. Sıradaki: 1.5 XML + 1.6 sentetik fixture'lar + 1.7 golden koşucusu.

## Şu anki odak (2026-12-09)
Proje iskeleti kuruldu: AGENTS.md, memory-bank, ADR-0001, eski kaynak `legacy/web/` altında. Henüz Rust kodu yok.

## Sıradaki adımlar
1. ~~Rust kurulumu~~ ✓  2. ~~port-notes.md + plan.md~~ ✓
3. Kullanıcıya plan.md "Kullanıcıya sorulacaklar" maddeleri soruldu — cevap bekleniyor.
4. Faz 0 (plan.md): 0.1 workspace (GPT) ∥ 0.3 golden harness (Opus, npm onayı gerekli) → 0.2 CI (basit ajan).
5. Faz 1 → 8 plan.md sırasıyla.

## Kesinleşenler (2026-12-09)
- Rust 1.100.1 kuruldu (rustup, mac). `x86_64-pc-windows-msvc` hedefi eklendi.
- Örnek dosyalar `samples/word/` ve `samples/pdf/` altında. `samples/pdf/yanlis-cikti.xml` = eski uygulamanın **yanlış** çıktısı (doğru değil!).
- Ağ deposu UNC yolu: `\\sunucu\paylasim` — **ortak alan**, birden fazla kişi aynı anda kullanır.

## Gözlemler
- Örnek dosya adlarında **bozuk kodlama** var: `04 ûUBAT 2026.docx` (Ş→û), `DöNYA` (Ü→ö). Kaynak: Türkçe OEM kod sayfası (CP857) baytları Mac Roman olarak okunmuş; macOS adları NFD saklar (planlama ajanı tespiti, port-notes §9). Dosya adından bülten tanıma bu bozulmalara dayanıklı olmalı.
- Örnek sıralama `04-SUBAT-SIRALAMA.docx` bülten saati içermiyor (sadece tarih). → Kullanıcıya sorulacak: bu tür adlar gerçek kullanımda var mı?
- yanlis-cikti.xml `<NEWS>/<NO>` büyük harf etiket kullanıyor; güncel kaje.js `<news>/<no>` küçük harf üretiyor. Hedef sistemin hangisini beklediği doğrulanacak.

## Teknik borç (Faz 1 içinde kapatılacak)
- `docx.rs`: yalnız U+0085 (NEL) içeren paragraf `trim()` ile atılıyor; JS/mammoth korur → `text::js_trim` kullanılmalı (007 raporu).
- Golden'da boş KJ / eksik `***` gerçek örneği yok → 1.6 sentetik fixture'lar gerekli. KJ uzunluk eşiği (>5) golden'da yakalanmıyor (006 raporu).
- port-notes §3.2 başlıksız blok KJ devralma ve `EDİTÖR:` ayrıntıları 006 raporunda; port-notes'a işlenecek.
- Eksik `***` kurtarma uyarısı arayüzde gösterilmeli mi? (Faz 4 kararı.)

## Açık sorular
- Japonya KJ'si (04 Şubat, `***` eksik → FAS bloğuna karışıyor): kullanıcı cevabı bekleniyor.
- XML çıktı dosyasının Windows'taki varsayılan konumu?
- Doğru (beklenen) XML örnekleri.
