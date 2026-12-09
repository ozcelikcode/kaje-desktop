# Product Context

## Why This Exists
Basın üretim sürecinde haber metinlerinden KJ bloklarının çıkarılması ve sıralama dosyasına göre XML bülten üretimi kritik bir adımdır. Manuel süreç hataya açıktır ve zaman kaybına yol açar. Uygulama bu süreci otomatikleştirir.

## Primary Workflow (User View)
1. Kullanıcı “Haber Dosyası Ekle” bölümünden DOCX haber dosyasını seçer.
2. Sistem haber dosyasındaki KJ bloklarını ayıklar ve “Kaje Blokları” panelinde listeler.
3. Kullanıcı “Sıralama Dosyası Ekle” bölümünden DOCX sıralama dosyasını seçer.
4. Sistem sıralama başlıklarını KJ bloklarıyla eşleştirir ve “XML Çıktı” panelinde çıktı üretir.
5. Eksik eşleşmeler ve boş ALT_KJ’ler raporlanır; gerekirse manuel KJ eklenir.

## User Experience Goals
- Hızlı ve güvenilir KJ çıkarımı.
- Sıralamaya göre tutarlı eşleştirme.
- Eksik veya boş verilerin açıkça işaretlenmesi.
- Çıktı formatının XML standardına uyumlu olması.

## Key Quality Expectations
- Eksik/yanlış eşleşme minimum olmalı.
- Boş ALT_KJ satırları asla XML’e eklenmemeli.
- Aynı KJ bloğunun birden fazla sıralama satırına atanmaması.
