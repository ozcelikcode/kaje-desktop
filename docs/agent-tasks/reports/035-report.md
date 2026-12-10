# 035 — Ana sayfa ve yaklaşan bülten bildirimi

Ana sayfa açılışta seçiliyor. Ctrl+1–7 sırasıyla Ana sayfa, Sıralama, KJ Arama, Depo, Bülten Planı, Ayarlar ve Bilgi sayfalarını açıyor. Mevcut sayfa kimlikleri korundu. Arama alanı odaktayken sayfa kısayolları da çalışıyor.

Ana sayfa kayıtlı haftalık planı ve tarih istisnalarını kullanıyor. Geri sayım 30 saniyede bir güncelleniyor. Son 15 dakikada uyarı rengi, yayın sırasında “Yayında” gösteriliyor. Sıralama bilgisi oturumdaki bülten ve tarih eşleşmesinden ve gerçek aktarım özetinden geliyor. KJ arşivi son indeks taramasını, Son XML kaydı bu oturumdaki son başarılı yazımı, Otomatik sıralama mevcut ayarı ve son durum mesajını, Depo kökleri son erişim yoklamasını gösteriyor.

Bildirim eşiği varsayılan 15 dakika ve ek eşik 5 dakika. Her yayın tarihi, bülten kimliği ve eşik birleşimi bir kez bildirilir. Uygulama açılmadan önce geçilmiş eşikler atlanır. Aynı dakikada iki bülten için uygulama içi şeritler sırayla gösterilir. Ayar sözleşmesi AppWindow üzerinde bağlı ve değerler mevcut ayar düzenleyicisi üzerinden atomik kaydediliyor. Eski TOML ve `settings.json` dosyalarında yeni alanlar varsayılanlarla yükleniyor. Kayıtlar mevcut TOML biçiminde yazılıyor.

## Değişen dosyalar

- `crates/kaje-app/ui/pages/home_page.slint` ve `home_types.slint` ana sayfayı, `ui/app.slint` ve `ui/components/side_nav.slint` sayfa geçişlerini ve pencere genelindeki bildirim şeridini ekliyor. Sıralama ekranındaki mevcut şerit görünümü kabukta kullanıldı.
- `crates/kaje-app/src/home/mod.rs` ve `main.rs` ekranı, zamanı ve bildirimleri bağlıyor. `actions.rs` ana sayfaya sıralama özetini ve başarılı XML kaydı bilgisini aktaran dar okuma bağını içeriyor.
- `crates/kaje-app/src/settings/mod.rs` yeni AppWindow ayar geri çağrısını mevcut Rust ayar düzenleyicisine bağlıyor. Ayarlar sayfasının Slint dosyası 036 kapsamındadır.
- `crates/kaje-core/src/schedule/home.rs` ve `mod.rs` yayın durumu, eşik hesabı ve çekirdek testleri içeriyor.
- `crates/kaje-platform/src/settings.rs` yeni ayarları tanımlıyor. `config.rs` TOML yoksa eski JSON dosyasını okuyor. `notification.rs`, `lib.rs`, platform `Cargo.toml` ve `Cargo.lock` Windows bildirim bağlantısını ekliyor.

## Windows bildirimi

`tauri-winrt-notification` 0.8.1 seçildi. crates.io dizininde sürümün yayımlandığı ve geri çekilmediği, bakım deposunda da sürüm geçmişi doğrulandı. Doğrudan WinRT çağrısı kullanıyor ve projede zaten bulunan `windows` 0.62 serisiyle uyumlu. Bağımlılık yalnız Windows hedefinde etkin. Taşınabilir ZIP dağıtımı için crate’in belgelenmiş PowerShell AppUserModelID’si kullanılıyor. Windows bildirim kaynağını PowerShell olarak gösterebilir. Bildirim başlığı “Kaje Desktop”. macOS’ta uygulama içi şerit gösteriliyor. Windows masaüstünde bildirim teslimi gözlemlenmedi, Windows hedefi derleme kontrolünden geçti. [crates.io](https://crates.io/crates/tauri-winrt-notification) · [Sürüm dizini](https://index.crates.io/ta/ur/tauri-winrt-notification) · [Bakım deposu](https://github.com/tauri-apps/winrt-notification) · [Toast API](https://docs.rs/tauri-winrt-notification/0.8.1/tauri_winrt_notification/struct.Toast.html)

## Görsel inceleme

Dolu, boş plan ve yayında durumları 1093×614, 1280×720 ve 1920×1080 boyutlarında açık ve koyu temada oluşturuldu. İlk turda 1093×614 boyutunda sekizinci satır aşağıda kalıyordu. Durum değerlerinin başlangıç hizaları da farklıydı. İkinci turda odak alanındaki dikey boşluklar azaltıldı, kompakt satırlar 32 piksele çekildi ve dört durum göstergesi üstten hizalandı. Sekiz satırın tümü iki temada da 1093×614 içine sığdı. Boş planda yalnız yönlendirme ve durum göstergeleri, yayında durumunda yeşil yayın bilgisi ve listede bir sonraki yayın görüldü. Son kabuk değişikliğinden sonra aynı matris yeniden oluşturulup açıldı. Ana içerikteki metin renklerinin zeminle hesaplanan en düşük kontrastı açık temada 5,02:1 ve koyu temada 7,76:1.

- [Dolu, 1093×614 açık](035/after-home-dolu-1093x614-acik.png)
- [Boş plan, 1280×720 açık](035/after-home-bos-plan-1280x720-acik.png)
- [Yayında, 1920×1080 koyu](035/after-home-yayinda-1920x1080-koyu.png)

Tam matris `035/` dizininde 18 PNG olarak bulunuyor. Görsel senaryolar `slint-viewer --load-data` ile tekrar üretilebilir girdilerden oluşturuldu. Bu girdiler uygulamaya dahil edilmiyor.

## Doğrulama

| Komut | Sonuç |
|---|---|
| `cargo fmt --all --check` | Geçti. |
| `cargo build --workspace --locked` | macOS derlemesi tamamlandı. |
| `cargo test --workspace --locked` | 336 geçti, 0 başarısız, depoda önceden işaretlenmiş 6 test atlandı. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Geçti. |
| `slint-viewer --style fluent --check --component AppWindow crates/kaje-app/ui/app.slint` | Çıkış kodu 0, derleyici uyarısı veya hatası yok. |
| `cargo check --target x86_64-pc-windows-msvc --locked` | Windows çapraz derleme denetimi geçti. |
| `git diff --check` | Geçti. |

Çekirdek testleri gece yarısı, bitiş dakikası, uzak tarihli istisna, iptal ve saat değişikliği, yeniden açılış, yinelenen eşik ve aynı dakikada başlayan iki yayını kapsıyor. Slint testi açılış sayfasını, Ctrl+1–7 tuş olaylarını ve bildirim tercihinin tema ile genel ayarlar kaydedildikten sonra korunmasını doğruluyor.

Cargo komutlarında `CARGO_TARGET_DIR=/tmp/kaje-target-035` kullanıldı. Windows bağımlılık indirmesi için yazılabilir Cargo önbelleği aynı geçici dizinde oluşturuldu. Git işlemleri okumayla sınırlı kaldı.
İş sonunda geçici hedef dizini ve içindeki Cargo önbelleği silindi.
