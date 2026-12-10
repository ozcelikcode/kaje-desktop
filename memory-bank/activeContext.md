# Active Context

> 2026-12-10: Faz 0–8 kodu TAMAM. Beta `v0.1.0-beta.1` GitHub prerelease olarak YAYINLANDI (2026-12-10) (kullanıcı kararı: "Beta diye paylaş, daha tam test etmedik"). Sıradaki: kullanıcının Windows'ta beta denemesi ve geri bildirim.

## Beta.2 sonrası açık işler (2026-12-10)
- Kullanıcıya sorulacak: "klasör eklemesi sadece ilgili klasörde olmalı" — yeniden üretilemedi; hangi işlemle olduğu öğrenilmeli.
- DSF düzeltmesi sentetik örnekle; gerçek DSF + sıralama dosyası gelince doğrulanmalı.
- 034: Arama sayfa açılışı taraması 30 sn ile sınırlandı (D24). Windows'ta gerçek ağ paylaşımıyla hızlı sayfa geçişi elle denenmeli; Slint tarafında sanallaştırılmamış uzun listeler (Depo önizleme/düzenleme satırları) ayrıca ölçülmeli (034 raporu "Açık riskler").
- Kullanıcı tercihi: commit'ler bölüm başına tek, her işlem için değil.
- Kullanıcı tercihi: arayüzde disiplin şart ("çorba" olmasın); her UI işi bağımsız tasarım eleştirisinden geçer.

## Beta sonrası açık işler (2026-12-10)
- Windows elle test listesi: `packaging/windows/BENIOKU.txt` "Bilinen eksikler" + aşağıdaki Faz 4–5 listesi.
- `kaje-app/src/search/engine.rs` `remove_stale`: ilk başarısız silme tüm temizliği durdurur (028 raporu) — ayrı küçük görev.
- `kaje-platform/src/word.rs` Windows dosya çekişmesi gözden geçirilmedi (028 kapsamı dışı).
- Çöp kutusunda `restoring`/`purging` adıyla kalan öğe (çökme sonrası) listede görünmez; kurtarma taraması eklenebilir.
- Pano yardımcısı paylaşımlı hale getirildi (025). "İkisi" kopyalama LF kullanır (D22).
- CI: macOS runner bazen atanmıyor; Windows işi artık bağımsız. Windows'a özgü yarışlar yalnız Windows CI'da görünür (kilit + çöp kutusu düzeltildi: `0d18267`, 028).
- Doğru XML örneği ekipten bekleniyor; karışma ağırlıkları yeni gerçek örneklerle yeniden ayarlanmalı.


> 2026-12-09: Faz 0 tamam. Faz 1: 1.1 text, 1.2 docx, 1.3 extract, 1.4 ranking tamam. Faz 1 ve Faz 2 TAMAM. Faz 3 arayüz kabuğu Neon'da (012). Sıradaki: Faz 4 Sıralama ekranını core'a bağlama.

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
- ~~NEL paritesi~~ ✓ (009). ~~Sentetik fixture'lar~~ ✓ (009, 17 senaryo).
- port-notes §3.2 başlıksız blok KJ devralma ve `EDİTÖR:` ayrıntıları 006 raporunda; port-notes'a işlenecek.
- Eksik `***` kurtarma uyarısı arayüzde gösterilmeli mi? (Faz 4 kararı.)

## Açık sorular
- ~~Japonya KJ'si~~ → karar: ayrı haber + karışma tespit algoritması (D20, görev 016).
- XML çıktı dosyasının Windows'taki varsayılan konumu?
- Doğru (beklenen) XML örnekleri.

- Karışma ağırlıkları tek gerçek örnekle ayarlandı; yeni gerçek karışma örnekleri gelince yeniden ayarla (016 raporu).
- Faz 4 bitti. Açık: Windows'ta .exe ile elle deneme (diyalog, pano, kilitli XML). Risk: farklı klasörlerden aynı adlı haber dosyalarında karışma kararı çakışması (MixFindingId dosya adına bağlı) — Faz 5'te tam yolla düzelt. Faz 5 bitti. Sıradaki: Faz 6 KJ indeksi + Arama.
- Windows elle test listesi (Faz 4–5): dosya diyaloğu, pano, kilitli XML hedefi, UNC erişimi/zaman aşımı, Explorer'dan bırakma, Word açıkken kaydetme, kilit yaşam döngüsü, Word `~$` ad okuma (7 karakter kuralı ve UTF-16 alanı doğrulanmadı), pdfium DLL yükleme, `.doc` dönüşümü (Word zaten açıkken COM mevcut oturumu verirse dönüşüm reddediliyor).
- Teknik borç: `docx_write.rs` paragraf yürüyüşü `docx.rs` ile tekrarlı (çalışma zamanı indeks kontrolü var) — birleştirilmeli.
- Ders: brief'te "çekirdeğe dokunma" kuralı GPT'yi tamamen durdurdu; bağlama brieflerinde küçük, eklemeli çekirdek değişikliğine izin ver.
