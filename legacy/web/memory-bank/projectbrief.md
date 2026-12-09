# Project Brief

## Overview
Kaje Sıralama Uygulaması, haber bülteni metinlerinden (DOCX) KJ bloklarını çıkarıp sıralama dosyasına göre XML çıktısı üreten, tarayıcıda çalışan bir newsroom aracıdır. Hedef kullanım basın operasyonudur; hata toleransı düşüktür ve çıktıların doğru, tutarlı ve eksiksiz olması kritiktir.

## Core Goals
- Haber dosyalarından KJ (ÜST_KJ / ALT_KJ) bloklarını güvenilir şekilde ayıklamak.
- Sıralama dosyasındaki başlıklara göre KJ bloklarını doğru eşleştirip XML çıktısı üretmek.
- Boş ALT_KJ, eksik eşleşme, yanlış eşleşme gibi riskleri raporlamak ve kullanıcıyı yönlendirmek.

## Non-Goals / Constraints
- PDF desteği eklenmeyecek (iş akışı DOCX üzerinde çalışacak).
- Mevcut yapıyı bozmadan, profesyonel ve güvenilir hale getirmek.
- Başlık eşleşmesi için “1=1 tam aynı başlık şartı” zorunlu olmayacak (mevcut esneklik korunup iyileştirilebilir).
