Windows x64 için taşınabilir beta. ZIP'i bir klasöre çıkarıp `kaje-desktop.exe` dosyasını çalıştırın. Başlatma ve hata bildirme adımları paketteki `BENIOKU.txt` dosyasında yer alır.

Bu sürüm imzasızdır ve **henüz gerçek Windows bilgisayarında tam test edilmedi**. Lütfen deneyin ve sorunları `kaje.log` ile birlikte bildirin.

## Beta.3'te yenilikler
- **Ana sayfa:** açılışta sıradaki bülten ve kalan süre, sıralamanın hazır olup olmadığı, bugünün bültenleri, KJ arşivi / son XML / otomatik sıralama / depo durumu.
- **Bülten bildirimi:** bülten başlangıcından 15 dk (Ayarlar'dan değiştirilebilir) ve 5 dk önce uygulama içi ve Windows bildirimi.
- **Sade Sıralama:** ekranda yalnız sıralama satırları; dosyalar üstte çip, satıra tıklayınca sağda KJ eşleşmesi ve öneriler, XML "XML'i göster" ile.
- **KJ Arama önizlemesi:** tıklanan KJ'nin ÜST/ALT metni sağda; kopyalama düğmeleri orada.
- **Sade Ayarlar**, ölçek yeniden %100 ve içerik pencerenin tamamını kullanır.
- **Sayfa geçişinde donma:** KJ Arama her açılışta tam tarama yapmıyor, log yazımı arka planda, Depo önizlemesi yalnız görünen satırları çiziyor.

## Beta.2'de yenilikler
- **Düzenli arayüz:** Sıralama ekranı sadeleşti (tek üst çubuk, uyarılar tek satırda toplanır, Otomatik ve ⋯ menüleri); tüm sayfalarda ortak düzen.
- **Haberler kaybolmuyor:** adında bülten adı geçen haber dosyası (ör. SABAH.docx) artık sıralama dosyası sanılmıyor; yalnız adında "SIRALAMA" geçen dosya sıralamadır.
- **Uyarılar tek tek kapatılır** (X); **⋯ → Sıfırla** ile sıralama tek tuşla temizlenir (XML dosyasına dokunulmaz).
- **Yeniden sırala:** elle (F5) ve dosya değişince otomatik; her otomatik sıralamada bilgi bildirimi.
- **Saate göre otomatik sıralama:** bülten başlamadan 15 dk önce (ayarlanabilir) ortak alandaki bülten klasöründen sıralama ve haber dosyalarını alır, XML'i yazar.
- **KJ Arama:** Depo'ya eklenen dosyalar artık aranıyor; tüm KJ listesi, kaynak bilgisi ve tarama çubuğu; Shift+Enter ile ayrılmış ÜST/ALT KJ ve farklı "KJ" yazımları tanınıyor.
- **DSF:** DSF dosyaları vurgulanıyor; sıralamada `(DSF)`/`DSF:` işaretli satırlar ve kısa başlıklı DSF haberleri "Benzer" yerine tam eşleşiyor.
- **Depo:** .docx, .txt ve PDF dosyalarında içerik önizlemesi.
- **Görünüm:** küçük ve ölçeklenmiş ekranlara sığan pencere, daha büyük yazı, geniş ekranda ortalanmış içerik.
- **Bilgi sayfası:** yapımcı ve ekip bilgileri.

## İçindekiler
- **Sıralama:** haber ve sıralama dosyalarını eşleştirme, öneriler, elle KJ girişi, karışan haber tespiti, XML'i otomatik yazma ve kopyalama. Bülten saati yalnız uyarır, hiçbir zaman engellemez.
- **KJ Arama:** depodaki `.docx`, `.txt` ve `.doc` dosyalarındaki KJ'lerde yazdıkça arama, ÜST, ALT veya ikisini birden kopyalama.
- **Depo:** yerel klasörler ve `\\sunucu\paylasim`; dosya ekleme, yeniden adlandırma, çöp kutusu, PDF ve görsel önizleme, KJ satırı düzenleme, Word'de açma, `.doc` dönüştürme, "Şu anda ... düzenliyor" bilgisi.
- **Bülten Planı** ve **Ayarlar:** haftalık plan, tarihe özel istisnalar, depo kökleri, klasör şablonu, XML ayarları, tema.

## Denenmesi gerekenler
Paketteki `BENIOKU.txt` dosyasının "Bilinen eksikler" bölümüne bakın.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/v1.19.1/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev/)
