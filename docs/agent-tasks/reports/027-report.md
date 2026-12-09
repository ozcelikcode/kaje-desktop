# 027 — Windows x64 beta paketi

## Değişiklikler ve seçimler

- `.github/workflows/ci.yml` Windows ve macOS denetimlerini ayrı işler olarak çalıştırıyor. `build-windows` yalnızca `check-windows` sonucunu bekliyor. Böylece macOS işi hata verirse veya runner alamazsa Windows denetimi ve yapıtı ilerleyebilir. macOS işinin çalışma süresi sınırı 30 dakika. Windows CI yapıtı `kaje-desktop-windows-x86_64` adıyla yüklenmeye devam ediyor. [GitHub Actions iş akışı söz dizimi](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax), [checkout v7](https://github.com/actions/checkout/tree/v7), [upload-artifact v7](https://github.com/actions/upload-artifact/tree/v7), [rust-cache v2](https://github.com/Swatinem/rust-cache/tree/v2)
- `.github/workflows/release.yml`, `v*` etiket push'u veya mevcut bir etiketle elle tetikleme üzerine Windows x64 runner'da çalışır. Etiket `v` önekiyle `kaje-app` sürümüyle birebir eşleşmelidir. Windows testleri, kilitli release derlemesi, EXE sürüm alanlarının doğrulanması, lisans üretimi ve ZIP paketlemesi başarılı olunca `gh release create --verify-tag --prerelease` çağrılır. `--verify-tag` mevcut uzak etiketi gerektirir. Aynı etiketin koşuları seri yürür. `contents: write` yalnız yayın işinde tanımlıdır ve belirteç yalnız yayın adımına aktarılır. Taşınabilirlik için release derlemesinde MSVC C çalışma zamanı statik bağlanır. [Windows runner araç listesi](https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md), [Actions ortam değişkenleri](https://docs.github.com/en/actions/reference/workflows-and-actions/variables), [GitHub CLI](https://cli.github.com/manual/gh_release_create), [Rust bağlantı ayarları](https://doc.rust-lang.org/reference/linkage.html#static-and-dynamic-c-runtimes), [Cargo hedef ayarları](https://doc.rust-lang.org/cargo/reference/config.html#targettriplerustflags), [Windows dosya sürüm bilgisi API'si](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.fileversioninfo.getversioninfo)
- `Cargo.toml`, `Cargo.lock` ve `crates/kaje-app/Cargo.toml` ile workspace sürümü `0.1.0-beta.1` oldu. Eklenen tek workspace crate'i `winresource = "=0.1.34"`. crates.io dizini 12 Ekim 2026 güncellemesini gösteriyor. `winresource` ürün alanlarını doğrudan düzenleyebildiği, sürümü Cargo'dan okuyabildiği ve Windows SDK kaynak derleyicisini bulduğu için `embed-resource` yerine seçildi. `crates/kaje-app/build.rs` ürünü **Kaje Desktop**, açıklamayı **KJ sıralama ve arama**, şirket alanını boş bırakır. Sürüm metni `0.1.0-beta.1`, sayısal Windows sürümü `0.1.0.0` olur. Kaynak derleme adımı Windows derleme makinesinde ve Windows hedefinde `kaje-desktop` ikilisi için çalışır. macOS üzerindeki Windows `cargo check`, uygulamanın Windows kodunu derleme açısından kontrol eder. Windows SDK kaynak derlemesi native koşuda sınanır. [crates.io kaydı](https://crates.io/crates/winresource), [crates.io kayıt verisi](https://crates.io/api/v1/crates/winresource), [winresource API](https://docs.rs/winresource/0.1.34/winresource/struct.WindowsResource.html), [embed-resource API](https://docs.rs/embed-resource/3.0.12/embed_resource/), [Cargo build script](https://doc.rust-lang.org/cargo/reference/build-scripts.html), [hedefe özel bağımlılıklar](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#build-dependencies), [Slint build](https://docs.rs/slint/1.19.1/slint/#the-slint-code-in-external-files-is-compiled-with-buildrs), [Windows VERSIONINFO](https://learn.microsoft.com/en-us/windows/win32/menurc/versioninfo-resource)
- `packaging/windows/generate_icon.py`, `docs/DESIGN.md` açık tema vurgu rengi `#2563EB` üzerinde beyaz K harfli 16, 32, 48 ve 256 px Windows simgesi üretir. Üretilen `packaging/windows/kaje.ico` depoya alınmaya hazırdır. Paketleme ve simge betikleri Python standart kütüphanesini kullanır. [Windows kaynak biçimleri](https://learn.microsoft.com/en-us/windows/win32/menurc/resource-file-formats), [struct](https://docs.python.org/3/library/struct.html), [zlib](https://docs.python.org/3/library/zlib.html), [pathlib](https://docs.python.org/3/library/pathlib.html), [argparse](https://docs.python.org/3/library/argparse.html), [urllib.request](https://docs.python.org/3/library/urllib.request.html), [hashlib](https://docs.python.org/3/library/hashlib.html), [io](https://docs.python.org/3/library/io.html), [os.environ](https://docs.python.org/3/library/os.html#os.environ), [tarfile](https://docs.python.org/3/library/tarfile.html), [shutil](https://docs.python.org/3/library/shutil.html), [tempfile](https://docs.python.org/3/library/tempfile.html), [zipfile](https://docs.python.org/3/library/zipfile.html)
- `about.toml` ile `packaging/about.hbs`, Windows x64 bağımlılıklarının lisans metnini çevrimdışı HTML olarak üretir. `cargo-about` `0.9.3` sürümüne sabitlenmiş bir CI aracıdır. crates.io dizini 26 Ekim 2026 güncellemesini gösteriyor. Slint'in özel lisansını kabul eder, ancak sürümün HTML üreticisinde ilgili metni dışarıda bırakan bir filtre hatası var. Bu yüzden `packaging/licenses/` altında Slint 1.19.1 lisans metni ve Slint'in içerdiği Inter yazı tipinin lisansı ayrı taşınır ve HTML'den bağlantı verilir. HTML şablonu lisans metnini HTML kaçışlı olarak işler. [crates.io kaydı](https://crates.io/crates/cargo-about), [crates.io kayıt verisi](https://crates.io/api/v1/crates/cargo-about), [cargo-about komutu](https://embarkstudios.github.io/cargo-about/cli/generate/index.html), [yapılandırma](https://embarkstudios.github.io/cargo-about/cli/generate/config.html), [şablon alanları](https://embarkstudios.github.io/cargo-about/cli/generate/output.html), [0.9.3 lisans filtresi](https://github.com/EmbarkStudios/cargo-about/blob/0.9.3/src/generate.rs), [Handlebars](https://handlebarsjs.com/guide/expressions.html#html-escaping), [Inter OFL](https://github.com/google/fonts/blob/main/ofl/inter/OFL.txt)
- `packaging/windows/BENIOKU.txt` açılış, SmartScreen, `%APPDATA%\KajeDesktop\settings.toml`, `%APPDATA%\KajeDesktop\kaje.log` ve hata bildirimi yönergelerini içeriyor. `Bilinen eksikler` başlığı müdürün doldurması için boş. `packaging/release-notes-beta.md` resmî Made with Slint rozetini içeriyor. Slint Royalty-free §2, uygulamada erişilebilir `AboutSlint` bileşeni veya herkese açık bir sayfada rozet istiyor. `BENIOKU.txt` metin atfı ek olarak duruyor. GitHub Releases sayfası özel kalacaksa dağıtımdan önce 024/025'teki `AboutSlint` entegrasyonu gerekir. [Slint 1.19.1 lisans şartı](https://raw.githubusercontent.com/slint-ui/slint/v1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md), [resmî rozet](https://github.com/slint-ui/slint/blob/v1.19.1/logo/MadeWithSlint-logo-whitebg.png), [SmartScreen](https://support.microsoft.com/en-gb/windows/security/windows-security/app-browser-control-in-the-windows-security-app)

## PDFium sabitlemesi

`pdfium-render` 0.9.7 sürüm notu, `pdfium_8179` özelliğini PDFium 8179 ile eşleştiriyor. Arşivdeki `VERSION` dosyası `MAJOR=160`, `MINOR=0`, `BUILD=8179`, `PATCH=0` değerlerini verdi. `args.gn` içinde `target_cpu = "x64"`, `target_os = "win"`. DLL PE32+ x86-64 ve yalnız `KERNEL32.dll`, `ADVAPI32.dll`, `GDI32.dll`, `USER32.dll` içe aktarıyor. [pdfium-render sürüm notu](https://docs.rs/pdfium-render/latest/pdfium_render/?search=bindings), [PDFium 160.0.8179.0 sürümü](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179), [GitHub varlık verisi](https://api.github.com/repos/bblanchon/pdfium-binaries/releases/tags/chromium%2F8179)

- Sabit varlık `chromium/8179` sürümündeki `pdfium-win-x64.tgz`.
- SHA-256 `836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6`.
- `packaging/windows/package.py` arşiv indirmesini 8 MiB ile sınırlar ve sabit SHA-256 doğrulanınca arşivi açar. Yalnız gerekli DLL ve lisanslar ZIP'e aktarılır. ZIP tamamlanınca hedef dosyanın yerini alır.

## ZIP içeriği

`dist/KajeDesktop-0.1.0-beta.1-win-x64.zip`

```text
kaje-desktop.exe
pdfium.dll
BENIOKU.txt
THIRD_PARTY_LICENSES.html
licenses/
  pdfium-LICENSE.txt
  slint-Royalty-free-2.0.md
  inter-OFL.txt
  pdfium/
    abseil.txt, agg23.txt, dragonbox-Apache2-LLVM.txt, dragonbox-Boost.txt,
    fast_float.txt, freetype.txt, harfbuzz.txt, highway.txt, icu.txt,
    lcms.txt, libjpeg_turbo.ijg, libjpeg_turbo.md, libopenjpeg.txt,
    libpng.txt, llvm-libc.txt, pdfium.txt, simdutf.txt, zlib.txt
```

## Kabul ve doğrulama

Cargo komutları macOS arm64 üzerinde `CARGO_TARGET_DIR=/tmp/kaje-target-027` ile çalıştı. Varsayılan Cargo önbelleğine yeni crate yazımı sandbox tarafından engellendi. Yükseltilmiş izin isteği için araç `approval request failed` döndürdü. Doğrulamalar `/tmp/kaje-packaging-027/cargo-home` altındaki yalıtılmış Cargo önbelleğiyle tamamlandı.

| Ölçüt | Sonuç | Komut ve kanıt |
|---|---|---|
| macOS'tan bağımsız Windows yapıtı | PASS | `ruby -ryaml -rjson …` ve `python3` iş grafiği denetimi: `DAG: check-windows -> build-windows; check-macos independent, timeout=30`. |
| PDFium sürümü ve SHA-256 | PASS | `shasum -a 256 /tmp/kaje-packaging-027/pdfium-win-x64.tgz` → `836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6`. `file …/bin/pdfium.dll` → `PE32+ executable (DLL) (console) x86-64, for MS Windows`. |
| Yayın yalnızca prerelease oluşturur | PASS | `gh release create --help` → `Mark the release as a prerelease`. YAML denetimi: `Release: v* + dispatch; read by default; one write job; gh release create --verify-tag --prerelease`. `pwsh` ile 11 adım ayrıştırıldı. Etiket denetimi `v0.1.0-beta.1` için geçti, `v0.1.0-beta.2` ve `main` için durdu. GitHub'da yayın oluşturma ayrı olarak **NOT VERIFIED**. |
| Taşınabilir ZIP içeriği | PASS | `python3 packaging/windows/package.py <yer-tutucu-exe> <lisans-html> <zip>` ve Python `zipfile` denetimi → `ZIP: 25 entries, CRC and source bytes OK; placeholder EXE`. Yanlış SHA-256 denemesi → `Wrong SHA-256 rejected; existing ZIP preserved; temporary files cleaned`. Gerçek Windows EXE ile açılış ayrı olarak **NOT VERIFIED**. |
| Sürüm, simge ve lisans girdileri | PASS | `cargo metadata --format-version 1 --no-deps --locked` → `('kaje-app', '0.1.0-beta.1')`. `python3 packaging/windows/generate_icon.py` → `ICO: 16x16, 32x32, 48x48, 256x256; regenerated bytes identical`. `sips -s format png` çıktısı açılarak simge incelendi. `cargo about generate --locked --offline --fail --output-file <html> packaging/about.hbs` → çıkış 0, HTML'deki üç yerel lisans bağlantısı ZIP içinde doğrulandı. Slint `LicenseRef` uyarıları yukarıdaki ayrı lisans dosyasıyla ele alındı. |
| `cargo fmt --all --check` | PASS | Çıkış 0, çıktı yok. |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 45.25s`. |
| `cargo test --workspace` | PASS | Tekrar koşusu 237 geçti, 0 hata, 1 PDFium testi varsayılan olarak atlandı. Platform özeti `test result: ok. 17 passed; 0 failed`. İlk koşu **FAIL**: `tests::config_round_trips_turkish_paths_themes_and_search_boundaries` geçici bir `WouldBlock` hatası verdi. `cargo test --workspace -- --test-threads=1` de 237 geçti, 0 hata, 1 atlandı. |
| `cargo check --workspace --target x86_64-pc-windows-msvc` | PASS | `Finished dev profile [unoptimized + debuginfo] target(s) in 7.63s`. `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS='-C target-feature=+crt-static'` ve `--locked` ile ek koşu 38.69 saniyede geçti. |
| `actionlint` | PASS | `actionlint -verbose .github/workflows/ci.yml .github/workflows/release.yml` → `Found 0 errors in 2 files` (1.7.12). Ortamda shellcheck ve pyflakes olmadığı için yardımcı linter'lar çalışmadı. Release PowerShell blokları ayrıca PowerShell 7.7.1 ile ayrıştırıldı. |
| macOS normal derleme | PASS | `cargo build` → `Finished dev profile [unoptimized + debuginfo] target(s) in 5.11s`. |
| Gerçek PDFium ile ek test | PASS | Aynı `chromium/8179` sürümünün macOS arm64 kütüphanesiyle `KAJE_PDFIUM_PATH=…/libpdfium.dylib cargo test -p kaje-app renders_pdf_and_changes_pages_with_real_library -- --ignored` → `1 passed; 0 failed`. |

Doğrulama araçlarının başvuruları. [Cargo build](https://doc.rust-lang.org/cargo/commands/cargo-build.html), [check](https://doc.rust-lang.org/cargo/commands/cargo-check.html), [test](https://doc.rust-lang.org/cargo/commands/cargo-test.html), [metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html), [install](https://doc.rust-lang.org/cargo/commands/cargo-install.html), [fetch](https://doc.rust-lang.org/cargo/commands/cargo-fetch.html), [rustfmt](https://github.com/rust-lang/rustfmt), [Clippy](https://doc.rust-lang.org/clippy/usage.html), [rustup](https://rust-lang.github.io/rustup/concepts/toolchains.html), [actionlint](https://github.com/rhysd/actionlint), [PowerShell](https://github.com/PowerShell/PowerShell/releases/tag/v7.7.1), [ConvertFrom-Json](https://learn.microsoft.com/powershell/module/microsoft.powershell.utility/convertfrom-json), [Where-Object](https://learn.microsoft.com/powershell/module/microsoft.powershell.core/where-object), [Join-Path](https://learn.microsoft.com/powershell/module/microsoft.powershell.management/join-path), [Resolve-Path](https://learn.microsoft.com/powershell/module/microsoft.powershell.management/resolve-path), [Git ortam ayarları](https://git-scm.com/docs/git-config), [GitHub Actions GITHUB_ENV](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-commands#setting-an-environment-variable)

**NOT VERIFIED.** Gerçek Actions koşusu ve yapıt yüklemesi, Windows SDK ile EXE kaynak bağlama, temiz Windows'ta EXE/DLL çalıştırma ve SmartScreen, GitHub Release yayını ve sayfa görünümü. Yerel makine macOS. Başlık/etiket ön denetimi ve ZIP biçimi yerelde sınandı. Yerel lisans üretiminde resmî, SHA-256'sı doğrulanmış macOS `cargo-about` ikilisi kullanıldı. CI'daki Windows `cargo install` adımı yalnız native koşuda sınanacak. MSI ve imzalama beta kapsamı dışında. Commit, push, etiket oluşturma ve CI tetikleme işlemleri yapılmadı.

## Müdürün yayın komutları

027 ve Hakkında ekranı `main` dalına alındıktan, `BENIOKU.txt` içindeki bilinen eksikler doldurulduktan ve hedef commit doğrulandıktan sonra çalıştırılır.

```sh
git fetch origin main
git tag -a v0.1.0-beta.1 -m 'Kaje Desktop 0.1.0-beta.1' FETCH_HEAD
git push origin refs/tags/v0.1.0-beta.1
gh run list --workflow release.yml --branch v0.1.0-beta.1 --event push --limit 1
```

Başarılı Actions koşusundan sonra yayımlanan nesnede `isPrerelease: true` ve `KajeDesktop-0.1.0-beta.1-win-x64.zip` görülmelidir.

```sh
gh release view v0.1.0-beta.1 --json tagName,isPrerelease,assets --jq '{tagName, isPrerelease, assets: [.assets[].name]}'
```

Etiket uzakta mevcutsa ve bir yayın oluşmadıysa, varsayılan dalda iş akışı bulunması koşuluyla elle tetikleme komutu kullanılabilir. [Git etiketleri](https://git-scm.com/docs/git-tag), [Git push](https://git-scm.com/docs/git-push), [elle tetiklenen iş akışı](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_dispatch), [gh workflow run](https://cli.github.com/manual/gh_workflow_run), [gh run list](https://cli.github.com/manual/gh_run_list), [gh release view](https://cli.github.com/manual/gh_release_view)

```sh
gh workflow run release.yml --ref v0.1.0-beta.1
```

## Port-notes farkları

- 027, eski web uygulamasından taşınan iş kurallarını değiştirmiyor. Port-notes'ta taşınabilir beta ZIP, GitHub prerelease akışı, Windows EXE kaynakları ve dağıtım lisansları yer almıyor. `memory-bank/plan.md` §8.1'deki MSI planının yerine beta ZIP, 027'deki kullanıcı kararıyla uygulanıyor.
- Port-notes, PDF'nin depoda önizlemeyle sınırlı olduğunu kaydediyor. DLL arama sırasını tarif etmiyor. Mevcut `preview.rs` önce tanımlı `KAJE_PDFIUM_PATH` değerini, sonra EXE'nin yanındaki `pdfium.dll` dosyasını dener. Bu sıra brief'in ön okuma özetinden farklı. ZIP, değişken tanımlanmadan çalışabilecek dizilimi sağlar.
- Port-notes'ta güncel Windows ayar ve günlük yolları yer almıyor. `BENIOKU.txt` içindeki `%APPDATA%\KajeDesktop` yolları mevcut `config_dir()` ve `log_failure()` uygulamasından doğrulandı.
