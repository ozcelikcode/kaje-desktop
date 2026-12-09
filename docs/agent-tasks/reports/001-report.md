# 001 — Cargo workspace iskeleti

2026-12-09 · macOS arm64 · `rustc 1.100.1 (20ddd0171 2026-11-25)`

## Değişen dosyalar

- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` — resolver 3, Rust 2024, sabit bağımlılık sürümleri ve `x86_64-pc-windows-msvc` hedefi.
- `crates/kaje-core/Cargo.toml`, `crates/kaje-core/src/{lib,docx,error,extract,ranking,repo,schedule,search,text,xml}.rs`, `crates/kaje-core/tests/smoke.rs` — modül iskeleti, `CoreError` ve duman testi.
- `crates/kaje-platform/Cargo.toml`, `crates/kaje-platform/src/lib.rs` — Windows'ta `USERNAME`, diğer platformlarda `USER` okuyan işlev ve birim testi.
- `crates/kaje-app/Cargo.toml`, `crates/kaje-app/build.rs`, `crates/kaje-app/src/main.rs`, `crates/kaje-app/ui/app.slint` — `kaje-desktop` ikilisi, Fluent stili ve ortalanmış iskelet metni. Windows konsolunu kapatan derleme niteliği release derlemelerine uygulanır.
- `docs/agent-tasks/reports/001-report.md` — bu rapor.

## Bağımlılıklar

- `slint = "=1.19.1"` — pencere ve olay döngüsü. Crates.io kaydındaki en güncel kararlı 1.x sürümü. [Crates.io kaydı](https://crates.io/api/v1/crates/slint) · [Slint 1.19.1 API](https://docs.rs/slint/1.19.1/slint/)
- `slint-build = "=1.19.1"` — `.slint` dosyasını `build.rs` içinde Fluent stiliyle derler. Crates.io kaydındaki en güncel kararlı 1.x sürümü. [Crates.io kaydı](https://crates.io/api/v1/crates/slint-build) · [Derleme API’si](https://docs.rs/slint-build/1.19.1/slint_build/fn.compile_with_config.html) · [Slint stil belgesi](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/style/)
- `thiserror = "=2.0.21"` — `CoreError` için `Error` türetir ve `std::io::Error` dönüşümünü tanımlar. [Crates.io kaydı](https://crates.io/api/v1/crates/thiserror) · [thiserror 2.0.21 API](https://docs.rs/thiserror/2.0.21/thiserror/)

## Kabul doğrulaması

Komutlar, geçici `RUSTUP_HOME` ve `CARGO_HOME` dizinleriyle sabit Rust 1.100.1 üzerinde çalıştırıldı.

| Komut | Sonuç | Kanıt |
| --- | --- | --- |
| `cargo build --workspace` | PASS | macOS'ta çıkış `0`, `Finished dev profile [unoptimized + debuginfo] target(s) in 1.87s`. |
| `cargo test --workspace` | PASS | Çıkış `0`. `core_error_supports_io_and_invalid_docx ... ok` ve `tests::reads_the_platform_user_environment_variable ... ok`. Toplam 2 test geçti. |
| `cargo fmt --all --check` | PASS | Çıkış `0`, çıktı yok. |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | Çıkış `0`, `Finished dev profile [unoptimized + debuginfo] target(s) in 19.39s`. |
| `cargo build --target x86_64-pc-windows-msvc -p kaje-core -p kaje-platform` | PASS | Çıkış `0`. Her iki kitaplık derlendi, `Finished dev profile [unoptimized + debuginfo] target(s) in 2.75s`. |
| `cargo tree -p kaje-core` | PASS | Çıkış `0`. `kaje-core → thiserror v2.0.21 → thiserror-impl v2.0.21` ve makro bağımlılıkları listelendi. Slint bulunmadı. |
| `cargo run -p kaje-app` | NOT VERIFIED | Süreç 5,02 saniye çalıştı ve `SIGTERM` ile durduruldu. Rust paniği görülmedi. macOS servis bağlantısı hataları verdi ve CoreGraphics görünür pencere listeleyemedi. |

`cargo run -p kaje-app` çıktısı

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.12s
     Running `target/debug/kaje-desktop`
2026-12-09 13:54:26.944 kaje-desktop[10466:167174] Failure on line 688 in function id scheduleApplicationNotification(LSNotificationCode, NSWorkspaceNotificationCenter *): noErr == _LSModifyNotification(notificationID, 1, &code, 0, NULL, NULL, NULL)
2026-12-09 13:54:26.999 kaje-desktop[10466:167380] Connection Invalid error for service com.apple.hiservices-xpcservice.
2026-12-09 13:54:26.999 kaje-desktop[10466:167174] Error received in message reply handler: Connection invalid
```

Çekirdek duman testi ile platform birim testi, uygulamadan önce eksik `kaje_core::error` ve `current_user_display_name` içe aktarımlarıyla `E0432` verdi. Boş uygulama çalıştırma kontrolünde beş saniyeden önce kapandı. Son sürümde platform birim testi `USER` Türkçe bir örnek değere ayarlandığında ve `USER` kaldırıldığında da geçti.

## Atlananlar ve açık kalan doğrulama

- `001-window.png` alınamadı ve görsel inceleme yapılamadı. CoreGraphics ekran genişliğini `0` bildirdi, görünür pencere listesini alamadı ve ekran kaydı iznini `false` bildirdi. Sandbox dışında yeniden çalıştırma isteği `approval request failed` ile reddedildi.
- Windows doğrulaması iki kitaplığın çapraz derlemesiyle sınırlıydı. Windows ikilisinin çalıştırılması ve konsol davranışının gözlemlenmesi için bir Windows oturumu gerekir.
- Proje hafızası, golden dosyalar ve brief’in koruduğu diğer yollar kapsam dışında bırakıldı. Git yalnız durum okumak için kullanıldı.
