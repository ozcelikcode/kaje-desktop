# AGENTS.md — Kaje Desktop

Bu dosya projede çalışan **bütün ajanlar** (Claude, GPT, Gemini/Antigravity, Hydrogen, Neon…) için tek kural kaynağıdır.
İşe başlamadan önce sırayla oku: `AGENTS.md` → `memory-bank/activeContext.md` → `memory-bank/progress.md` → görevin ilgili dosyaları.

## Proje tek cümlede
Haber merkezi için **Windows'ta çalışan, saf Rust masaüstü uygulaması**: KJ sıralama (eski web uygulamasından taşınır), bülten saat kontrolü, dosya deposu ve KJ arama.

## Değişmez kurallar
1. **Web yok.** Webview, Tauri, Electron, gömülü tarayıcı kullanılmaz. Arayüz Rust + Slint ile yazılır (bkz. `docs/adr/0001-gui-slint.md`).
2. **Hedef Windows.** macOS sadece geliştirme ve test içindir. Windows'a özgü kod (`#[cfg(windows)]`) mac'te derlenmeyebilir ama mac'te bir yedek yolu olmalı.
3. **Taşıma tamamlandı (2026-12-10).** Eski web uygulamasının davranışı `memory-bank/port-notes.md` ve `crates/kaje-core/tests/golden/` altındaki golden dosyalarda kayıtlıdır; eski kaynak depodan kaldırıldı. Bir kural değiştirilecekse önce port-notes'a "eski davranış → yeni davranış → neden" yazılır ve golden test bilinçli olarak güncellenir.
4. **Gündem Sıralama taşınmaz.** Eski `gundem-siralama.html` bu projenin kapsamı dışındadır.
5. **Gemini/AI kontrolü kaldırıldı.** Hiçbir AI API çağrısı eklenmez.
6. **Boş ALT_KJ asla XML'e yazılmaz.** Bir KJ bloğu birden fazla sıralama satırına atanmaz; sıralamada aynı başlık iki kez geçerse KJ yalnız bir kez eklenir. ÜST ve ALT KJ her zaman Türkçe kurallı BÜYÜK HARF yazılır (i→İ, ı→I).
7. **Saat/bülten kontrolü bilgi amaçlıdır: uyarır, asla engellemez.** Dosya her durumda yüklenir (bkz. productContext §2). (2026-12-09 kararı; önceki "RET" kararının yerine geçer.)
8. **Her iş not alınır.** İş bitince `memory-bank/progress.md` güncellenir; açık iş `activeContext.md`'ye yazılır.
9. Kütüphane API'si hafızadan yazılmaz; güncel doküman (context7 / docs.rs) kontrol edilir. Yeni bağımlılık eklemeden önce crates.io'da gerçekten var olduğu ve bakımının sürdüğü doğrulanır.
10. Sırlar (API anahtarı, şifre) koda yazılmaz.

## Rol dağılımı (yönetim)
| Rol | Kim | İş |
|---|---|---|
| Müdür | Claude (bu oturum) | İş dağıtır, brief yazar, kontrol eder, kritik kararı verir, kabul/ret |
| Taşıma / genel geliştirme | Opus 5.5 medium, GPT 6.2 Sol medium-high (high önerilen) | Çekirdek mantık, eşleştirme, dosya okuma, depo, saat kuralı |
| Planlama | Opus 5.5 medium (iş büyüklüğüne göre) | Faz planı, port spesifikasyonu |
| Tasarım | Neon medium-high | Slint arayüzü, tema, ekranlar |
| Basit işler | Hydrogen medium-high → Haiku 5.5 medium-high → GPT 6 Luna (son çare) | Commit/push, dosya taşıma, küçük düzeltmeler, doküman |

Paralel çalışma: aynı anda en fazla **1 Opus + 1 GPT 6.2**. İki Opus veya iki GPT 6.2 birlikte çalışmaz. Paralel iki ajan aynı dosyalara dokunmaz.

## Çalışma döngüsü
1. Müdür görevi brief olarak yazar (hedef, dosyalar, kabul ölçütü, yasaklar).
2. Ajan küçük adımlarla çalışır, her adımda `cargo build` + ilgili testler.
3. Ajan raporunda: değişen dosyalar, çalıştırılan komutlar ve çıktıları, açık kalan riskler.
4. Müdür kanıta bakarak kabul eder (diff + test çıktısı; arayüzde ekran görüntüsü).
5. Basit ajan commit + push yapar. Commit mesajı Türkçe, kısa, ne ve neden.

## Kalite
- Çekirdek mantık (`core` crate) arayüzden bağımsızdır ve birim testlidir. Eski uygulamadaki örnek dosyalarla altın (golden) testler yazılır.
- Hata sessizce yutulmaz: kullanıcıya Türkçe, anlaşılır mesaj; log dosyasına ayrıntı.
- Arayüz işi, çalışan uygulamanın ekran görüntüsü açılıp eleştirilmeden bitmiş sayılmaz.
- Görünüm: minimal, kurumsal, shadcn/ui sadeliğinde. Her şey tek ekrana yığılmaz; sayfalar ayrı ve düzenli.

## Klasör düzeni (hedef)
```
kaje-desktop/
  AGENTS.md            ← bu dosya
  memory-bank/         ← proje hafızası (her ajan okur/yazar)
  docs/adr/            ← mimari kararlar
  crates/              ← (kurulacak) core, app, platform
```
