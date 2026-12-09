# System Patterns — hedef mimari (taslak, planlama ajanı netleştirecek)

## Katmanlar (Cargo workspace)
- `crates/kaje-core` — saf mantık, arayüz ve işletim sisteminden bağımsız. Birim + golden testler.
  - `docx`: DOCX okuma (paragraf, run, renk/kalın/altı çizili bilgisi)
  - `extract`: haber blokları ve KJ çıkarma (eski `loadPanel1` mantığı)
  - `ranking`: sıralama dosyası okuma ve başlık eşleştirme (eski `resolvePanel3Matches`)
  - `xml`: bülten XML üretimi (kaçış, boş ALT_KJ filtresi)
  - `schedule`: haftalık plan, istisnalar, beklenen bülten, dosya adından bülten tanıma
  - `repo`: depo modeli, klasör şablonu, çöp kutusu, düzenleme kilidi
  - `search`: KJ indeksi ve anlık arama
- `crates/kaje-platform` — Windows'a özgü işler: Word COM ile `.doc` dönüştürme, "Word'de aç", kullanıcı adı. mac'te yedek yol (textutil / `open`).
- `crates/kaje-app` — Slint arayüzü: sayfalar (Sıralama, Arama, Depo, Bülten Planı, Ayarlar), tema.

## İlkeler
- Veri akışı tek yönlü; arayüz core'u çağırır, core arayüzü bilmez.
- Uzun işler (indeksleme, ağ klasörü tarama) arka plan iş parçacığında; arayüz donmaz.
- Ayarlar tek bir yapılandırma dosyasında (ör. `%APPDATA%/KajeDesktop/config.toml`), sürüm alanı ile.
- Ağ klasörü yavaş/erişilemez olabilir: zaman aşımı + açık hata mesajı; sıralama akışı depoya bağımlı olmamalı.
