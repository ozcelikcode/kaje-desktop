# ADR-0001 — Arayüz: Slint

Tarih: 2026-12-09 · Durum: Kabul edildi

## Bağlam
Kullanıcı web tabanlı hiçbir çözüm istemiyor (Tauri/webview reddedildi). Görünüm minimal, kurumsal, shadcn/ui sadeliğinde olmalı. Hedef Windows, geliştirme macOS. Ek şart: "tasarımda problem çıkarmayacak" bir seçenek.

## Değerlendirilenler
- **GPUI + gpui-component**: shadcn'e en yakın hazır görünüm; ancak framework genç, API sık değişiyor → tasarımda kırılma riski.
- **egui**: hızlı ama kurumsal/temiz görünüm zor, immediate-mode.
- **Iced**: olgunlaşıyor, tema esnek; bileşen seti sınırlı.
- **Slint**: 1.x kararlı API, Windows'ta Fluent stili yerleşik, tasarım `.slint` dosyalarında koddan ayrı (tasarım ajanı bağımsız çalışabilir), masaüstü uygulamaları için royalty-free lisans.

## Karar
Slint. Kendi tasarım token'larımız (renk, boşluk, tipografi) `.slint` global'lerinde tanımlanır; bileşenler shadcn sadeliğinde yeniden çizilir.

## Sonuçlar
- Tasarım (Neon) `.slint` dosyalarında, mantık (Opus/GPT) Rust'ta — iş bölümü temiz.
- Lisans bildirimi şartı kontrol edilip "Hakkında" ekranına eklenecek.
