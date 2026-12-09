# Project Brief — Kaje Desktop

## Ne
Eski web tabanlı **KJ-edit / Kaje Sıralama Uygulaması**nın (`legacy/web/`) saf Rust masaüstü uygulamasına taşınması ve yeni sayfalarla genişletilmesi.

## Kullanım ortamı
- Haber merkezi, **Windows** makineler. MS Word kurulu.
- Geliştirme ve test macOS'ta yapılır; mac'te günlük kullanım yok.
- Depo hem yerel klasörde hem ağ paylaşımlı klasörde olabilir (birden fazla kişi).

## Kapsam
1. **KJ Sıralama** (taşınır): haber DOCX → KJ blokları → sıralama DOCX → XML çıktı. Saat/bülten doğrulaması eklenir.
2. **Bülten Planı** (yeni): haftalık bülten çizelgesi + tarihe özel istisna.
3. **Depo** (yeni): KJ, haber, tasarım dosyaları; gözat, ekle, düzenle, sil (çöp kutusu).
4. **KJ Arama** (yeni, ayrı sayfa): depodaki KJ'lerde anlık arama, KJ kopyalamak için.
5. **Ayarlar**: depo yolları, klasör düzeni şablonu, XML çıktı dosyası konumu, bülten planı, tema.

## Kapsam dışı
- Gündem Sıralama (`gundem-siralama.html`) — şimdilik dokunulmaz, taşınmaz.
- Gemini / herhangi bir AI kontrolü — tamamen kaldırıldı.
- PDF'den KJ okuma (eskiden de esas değildi). PDF sadece depoda önizleme için.
- Web/webview arayüz.
