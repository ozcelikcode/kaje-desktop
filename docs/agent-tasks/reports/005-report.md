# 005 — GitHub Actions CI

2026-12-09 · macOS arm64 · `ci.yml` oluşturma ve yerel YAML doğrulama

## Değişen dosyalar

- `.github/workflows/ci.yml` — `push` (`main`) ve `pull_request` tetikli, `permissions: contents: read` izinli CI iş akışı (`check` matrisi: `windows-latest` ve `macos-latest`; `build-windows`: Windows release derlemesi ve `target/release/kaje-desktop.exe` artifact yüklemesi).
- `docs/agent-tasks/reports/005-report.md` — bu rapor.

## Action sürümleri ve toolchain seçimi

Tüm sürümler GitHub API (`/releases/latest`) ve ham `README.md` dosyaları okunarak doğrulandı:

| Bileşen | Kullanılan sürüm / yöntem | Doğrulanan son sürüm | Kaynak |
| --- | --- | --- | --- |
| `actions/checkout` | `@v7` | `v7.0.1` | [Release v7.0.1](https://github.com/actions/checkout/releases/tag/v7.0.1) · [README](https://raw.githubusercontent.com/actions/checkout/main/README.md) |
| `Swatinem/rust-cache` | `@v2` | `v2.9.3` | [Release v2.9.3](https://github.com/Swatinem/rust-cache/releases/tag/v2.9.3) · [README](https://raw.githubusercontent.com/Swatinem/rust-cache/master/README.md) |
| `actions/upload-artifact` | `@v7` | `v7.0.2` | [Release v7.0.2](https://github.com/actions/upload-artifact/releases/tag/v7.0.2) · [README](https://raw.githubusercontent.com/actions/upload-artifact/main/README.md) |
| Rust kurulumu | `rustup show` | `rust-toolchain.toml` (`1.100.1`) | [dtolnay/rust-toolchain README](https://raw.githubusercontent.com/dtolnay/rust-toolchain/master/README.md) · [setup-rust-toolchain README](https://raw.githubusercontent.com/actions-rust-lang/setup-rust-toolchain/main/README.md) |

Notlar:
- `dtolnay/rust-toolchain` README'sinde araç zincirini `@rev` veya `toolchain:` girdisinden seçtiği (`rust-toolchain.toml`'u doğrudan okumadığı) doğrulandı; `rustup show` komutu depo kökündeki `rust-toolchain.toml` (`channel = "1.100.1"`, `components = ["rustfmt", "clippy"]`, `targets = ["x86_64-pc-windows-msvc"]`) dosyasını doğrudan okuyup kurduğu ve `Swatinem/rust-cache` README'sindeki manuel `rustup` kullanım örneğiyle uyumlu olduğu için seçildi.
- `samples/` altındaki Türkçe / uzun dosya adları için Windows çalıştırıcılarında `actions/checkout@v7` öncesinde `git config --system core.longpaths true` ve `git config --system core.quotepath false` eklendi.
- `Cargo.toml` ve `crates/kaje-app/Cargo.toml` incelenerek ikili adının `kaje-desktop` olduğu doğrulandı (`target/release/kaje-desktop.exe`).

## Kabul kriterleri

| Kriter | Durum | Kanıt |
| --- | --- | --- |
| `ci.yml` geçerli YAML (kanıt komutu) | PASS | `ruby -e 'require "yaml"; data = YAML.safe_load(File.read(".github/workflows/ci.yml")); puts "YAML valid: true"; ...'` komutu çıkış `0` verdi: `YAML valid: true`, üst anahtarlar `["name", true, "permissions", "env", "jobs"]` (`true`, YAML 1.1'de `on` anahtarı). (`actionlint` sistemde kurulu değil; `python3` içinde `yaml` modülü yok, bu nedenle Ruby `Psych`/`YAML` kullanıldı.) |
| Matris iki işletim sistemi, fmt + clippy -D warnings + test adımları var | PASS | Ruby YAML ayrıştırma çıktısında `jobs.check.strategy.matrix`: `{"os"=>["windows-latest", "macos-latest"]}` ve adımlar arasında `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` doğrulandı. |
| Windows release exe artifact yükleniyor | PASS | Ruby YAML ayrıştırma çıktısında `jobs.build-windows.needs`: `"check"`, `runs-on`: `"windows-latest"`, adımlar arasında `cargo build --release -p kaje-app` ve `actions/upload-artifact@v7` (`path: target/release/kaje-desktop.exe`, `if-no-files-found: error`) doğrulandı. |
| Tüm action sürümleri doğrulanmış (kaynak bağlantısıyla) | PASS | `curl -sL https://api.github.com/repos/<repo>/releases/latest` ile `actions/checkout` → `v7.0.1`, `actions/upload-artifact` → `v7.0.2`, `Swatinem/rust-cache` → `v2.9.3` çıktıları alındı; `README.md` içerikleri incelendi. |
| GitHub Actions üzerinde gerçek çalıştırma | NOT VERIFIED | Brief gereği push/commit ve `cargo` komutu çalıştırılmadı; iş akışının GitHub Actions üzerinde fiilen çalışması push sonrası müdür tarafından doğrulanacak. |

## Çalıştırılan doğrulama komutları ve çıktıları

1. Araç kontrolü:
   ```text
   $ which actionlint python3; python3 -c "import yaml; print(yaml.__version__)" 2>&1 || true
   actionlint not found
   /usr/bin/python3
   ModuleNotFoundError: No module named 'yaml'
   ```
2. GitHub son sürüm doğrulaması (`curl` + `api.github.com`):
   ```text
   === actions/checkout ===
   tag_name: v7.0.1 html_url: https://github.com/actions/checkout/releases/tag/v7.0.1
   === actions/upload-artifact ===
   tag_name: v7.0.2 html_url: https://github.com/actions/upload-artifact/releases/tag/v7.0.2
   === Swatinem/rust-cache ===
   tag_name: v2.9.3 html_url: https://github.com/Swatinem/rust-cache/releases/tag/v2.9.3
   ```
3. YAML sözdizimi ve yapı doğrulaması:
   ```text
   $ ruby -e '
   require "yaml"
   data = YAML.safe_load(File.read(".github/workflows/ci.yml"))
   puts "YAML valid: true"
   p data.keys
   p data["permissions"]
   p data["jobs"]["check"]["strategy"]["matrix"]
   p data["jobs"]["check"]["steps"].map { |s| s["uses"] || s["run"] }
   p data["jobs"]["build-windows"]["needs"]
   p data["jobs"]["build-windows"]["runs-on"]
   p data["jobs"]["build-windows"]["steps"].map { |s| s["uses"] || s["run"] }
   '
   YAML valid: true
   ["name", true, "permissions", "env", "jobs"]
   {"contents"=>"read"}
   {"os"=>["windows-latest", "macos-latest"]}
   ["git config --system core.longpaths true\ngit config --system core.quotepath false\n", "actions/checkout@v7", "rustup show", "Swatinem/rust-cache@v2", "cargo fmt --all --check", "cargo clippy --workspace --all-targets -- -D warnings", "cargo test --workspace"]
   "check"
   "windows-latest"
   ["git config --system core.longpaths true\ngit config --system core.quotepath false\n", "actions/checkout@v7", "rustup show", "Swatinem/rust-cache@v2", "cargo build --release -p kaje-app", "actions/upload-artifact@v7"]
   ```

## Atlananlar ve açık kalan riskler

- **GitHub Actions çalıştırması atlandı:** Yerel ortamda push yetkisi/izni kullanılmadı (`git` durum değiştiren komut yasak); gerçek Windows ve macOS runner davranışı (`rustup show` ile `1.100.1` kurulumu, `git config --system core.longpaths true` yetkisi, `Swatinem/rust-cache@v2` önbelleklemesi, `kaje-desktop.exe` üretimi ve artifact yüklemesi) push sonrası GitHub Actions üzerinden doğrulanacaktır.
- **`cargo` komutları atlandı:** Brief gereği paralel çalışan diğer ajanlarla `target/` çakışmasını önlemek için hiçbir `cargo` komutu çalıştırılmadı.
- **`actionlint` çalıştırılamadı:** Sistemde `actionlint` kurulu olmadığı için GitHub Actions şema/ifade lint'i yerine Ruby `YAML.safe_load` ile sözdizimi ve yapı doğrulaması yapıldı.
