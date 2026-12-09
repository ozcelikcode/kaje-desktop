# 007 — Sıralama okuma ve eşleştirme

2026-12-09 · macOS arm64 · Rust 1.100.1

## Sonuç

**PASS.** 04 Şubat sıralamasında 23 satırın tamamında blok indeksi, tam eşleşme bayrağı, `f64` skorunun bitleri ve doğrulama sınıfı golden ile aynı. Ham satırlar, haber satırları, sıra numaraları, görüntü satırları ve boş eksik indeks listesi de karşılaştırıldı. Örnekte `reused: true` kaydı yok. İki sentetik D16 testi, tekrar satırının ilk haber satırını işaretlediğini ve uygun başka blok bulunsa dahi eşleşmesiz kaldığını doğruladı.

## Değişen dosyalar

- `crates/kaje-core/src/ranking.rs` — DOCX paragraflarından sıralama satırları, geçişler, başlık skorlaması, tam ve bulanık atama, D16 ve doğrulama sınıfları. 11 birim testi eklendi.
- `crates/kaje-core/tests/ranking_golden.rs` — gerçek sıralama DOCX'i ile golden haber bloklarını eşleştiren bütünleşme testi.
- `docs/agent-tasks/reports/007-report.md` — görev raporu.

`resolve_matches`, brief'teki `Vec<Option<Match>>` imzasını korur. Aynı çözümün `resolve_matches_with_duplicates` çıktısı, satırdaki eşleşme ile sıfır tabanlı `duplicate_of` bilgisini verir. `RowMatch::quality`, dolu KJ satırı ve manuel KJ bilgisiyle §6 sınıfını hesaplar. D16 satırının sınıfı `Duplicate` olur.

Bulanık eşleştirme kuyruğu satır başına en fazla bir çift saklar. Alınmış bir bloğa işaret eden çift kuyruktan çıktığında o satırın en iyi müsait adayı yeniden hesaplanır. Bu seçim, tüm çiftlerin skor azalan, satır ve blok indeksi artan sırasını korur. Çok büyük ve yoğun girdilerde yeniden skorlamanın işlem süresi ölçülmedi. Dosya okuma sınırları mevcut DOCX okuyucusundadır. Yeni bağımlılık eklenmedi. [Rust BinaryHeap](https://doc.rust-lang.org/std/collections/struct.BinaryHeap.html) · [Rust f64 sıralaması](https://doc.rust-lang.org/std/primitive.f64.html#method.total_cmp) · [serde_json Number](https://docs.rs/serde_json/latest/serde_json/struct.Number.html)

## Kabul doğrulaması

| Ölçüt | Komut | Sonuç | Çıktı |
| --- | --- | --- | --- |
| 04 Şubat golden, skorlar bit düzeyinde eşit | `cargo test -p kaje-core --lib --test ranking_golden -- --nocapture` | PASS | `23/23 satır: blok indeksi, tam eşleşme bilgisi, f64 skor ve doğrulama sınıfı aynı` ve `subat_siralamasi_legacy_golden_ile_ayni ... ok`. |
| D16 | `cargo test -p kaje-core degisiklik_D16_` | PASS | `test result: ok. 2 passed; 0 failed`. |
| Biçim | `cargo fmt --all --check` | PASS | Çıkış kodu 0, çıktı yok. |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 22.70s`. |
| Workspace testleri | `cargo test --workspace` | PASS | Core birim testlerinde `62 passed; 0 failed`. Dört core bütünleşme testi ve bir platform testiyle toplam 67 test geçti. |
| Windows core derlemesi | `cargo build --target x86_64-pc-windows-msvc -p kaje-core` | PASS | `Compiling kaje-core v0.1.0` ve `Finished dev profile [unoptimized + debuginfo] target(s) in 5.12s`. |
| macOS geliştirme derlemesi | `cargo build` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 29.81s`. |

Uygulamadan önce birim testleri beklenen `E0425`, golden testi beklenen `E0432` hatasını verdi. İlk Windows denemesi mevcut kullanıcı Cargo önbelleğine yazarken `Operation not permitted (os error 1)` ile durdu. Komut, `CARGO_HOME` çalışma ağacındaki `target/cargo-home` dizinine yönlendirilince geçti. Workspace derlemesi, Clippy ve workspace testleri de aynı önbellekle çalıştırıldı.

## Port-notes farkları

- **§4.1 ve §12, yalnız NEL içeren paragraf.** Sentetik DOCX denemesinde Mammoth ve JavaScript `U+0085` satırını korudu. Mevcut Rust DOCX okuyucusu paragrafı `text.trim().is_empty()` ile eledi ve sıralama 0 satır döndürdü. Sıralama modülü, kendisine ulaşan NEL metnini JavaScript gibi korur. Fark DOCX okuyucusunda başlar.
- **§4.1, HTML'e özgü geri dönüş.** Rust, `Document.paragraphs` üzerinden çalışır. Seçici eşleşmeyince tüm HTML kapsayıcısının metnini satır sonlarından bölme yolu bu modelde yoktur. İç içe liste ve dipnotlardaki HTML düğüm farkları §1'de ve 004 raporunda kayıtlıdır.
- **§4.2, satır sonları.** Numaralı önekin ardından gelen ilk boşluk dizisi satır sonu içerebilir. Sonraki metinde LF, CR, U+2028 veya U+2029 varsa JavaScript deseni tutmaz ve konum numarasına dönülür. Normal belge akışında boşluk sadeleştirmesi bu durumdan önce çalışır.
- **§4.3, boş normalleştirme anahtarı.** JavaScript, iki normalleştirilmiş başlık da boş olduğunda tam eşleşme vermez. Örneğin `!` ile `?` skoru 0'dır. Sıralamada boş anahtarlar D16 tekrarı da üretmez.
- **§4.4 ve §6, D16 önceliği.** §12'deki kullanıcı kararı uygulanır. Tekrarlar her iki atama aşamasının dışında kalır ve eksik sayılmaz. İlk satırın da eşleşmesiz kaldığı durumda tekrar yine ilk satırı gösterir. §6'nın `reused` satırına skor aktarma açıklaması eski davranıştır.
- **§6, KJ varlığı.** Eski doğrulama, atanmış bir blokta en az bir dolu KJ satırı arar. Manuel KJ yolu ancak otomatik eşleşme yoksa devreye girer. XML'in eksik indeksleri ayrıca geçerli ÜST ve ALT KJ çiftlerine bağlıdır. Örnekte iki kontrol de eksik satır bulmadı.

## Atlananlar

- Windows üzerinde çalıştırma, arayüz, XML üretimi, D3 dosya adı ve saat kontrolü, gerçek `NewsBlock` entegrasyonu ve golden üretimi 007 kapsamı dışındaydı. Golden dosyası mevcut haliyle kullanıldı.
- Brief gereği `memory-bank/` alanına yazılmadı. Ana depo ve diğer worktree'ler salt okunur kullanıldı. Git ile durum değiştiren komut çalıştırılmadı.
