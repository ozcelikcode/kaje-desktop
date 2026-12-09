# Tech Context

## Stack
- Dil: Rust (stable). **Henüz geliştirme Mac'ine kurulu değil** — rustup kurulumu gerekli.
- Arayüz: **Slint** (ADR-0001). Windows'ta `fluent` stili temel; üzerine kendi kurumsal teması (shadcn sadeliği).
- Hedef: `x86_64-pc-windows-msvc`. mac'te `aarch64-apple-darwin` ile geliştirme/test.
- Windows derlemesi: CI (GitHub Actions windows-latest) üzerinden; ileride kurulum paketi (MSI/installer).

## Doğrulanacaklar (planlama ajanı)
- Slint sürümü ve lisans koşulu (Royalty-free 2.0, masaüstü uygulamaları için ücretsiz; atıf/bildirim şartı kontrol edilecek).
- DOCX okuma crate'i (biçim bilgisi: renk, kalın, altı çizili gerekli) ya da `zip` + `quick-xml` ile kendi okuyucu.
- Word COM için crate (`windows` crate ile COM) ve mac yedeği.
- Anlık arama için indeks yaklaşımı (bellek içi n-gram / `tantivy` vb.) — depo boyutuna göre.
- Dosya izleme (`notify`) ağ paylaşımında güvenilirliği.

## Eski sistem (referans)
- `legacy/web/assets/kaje.js` (~2400 satır): mammoth ile DOCX→HTML, regex ile KJ çıkarma, global eşleştirme, XML üretimi.
- `legacy/web/memory-bank/`: eski projenin hafızası (eşleştirme kararları burada).
