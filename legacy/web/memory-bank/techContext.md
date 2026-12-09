# Tech Context

## Stack
- HTML/CSS/Vanilla JS
- Harici kütüphaneler:
  - mammoth (DOCX -> HTML)
  - PDF.js (mevcut kodda var, ancak operasyon DOCX üzerinde çalışıyor)

## Key Files
- [kaje.html](kaje.html): Ana arayüz ve panel düzeni.
- [assets/kaje.js](assets/kaje.js): İş mantığı (dosya okuma, KJ çıkarımı, eşleştirme, XML üretimi).
- [assets/kaje.css](assets/kaje.css): Stil ve tema.
- [gundem-siralama.html](gundem-siralama.html): Ayrı bir gündem sıralama arayüzü.

## Constraints
- PDF desteği eklenmeyecek (mevcut kodda PDF okuma var; yeni geliştirmeler DOCX odaklı olmalı).
- Yapı bozulmadan, eşleştirme doğruluğu ve boş KJ kontrolü güçlendirilmeli.

## Runtime
- Tamamen istemci tarafında çalışır; dosyalar tarayıcıda okunur ve işlenir.
