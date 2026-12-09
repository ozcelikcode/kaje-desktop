#[cfg(windows)]
use std::path::PathBuf;

use std::{fs, io, path::Path};

use crate::PlatformError;

const CONVERSION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// Dönüşümü arka planda çağırın. Mevcut bir hedef dosyanın üzerine yazılmaz.
pub fn convert_doc_to_docx(src: &Path, dest: &Path) -> Result<(), PlatformError> {
    validate_extension(src, "doc")?;
    validate_extension(dest, "docx")?;
    let source =
        fs::canonicalize(src).map_err(|error| io_error("Word kaynağını bulma", src, error))?;
    if !fs::metadata(&source)
        .map_err(|error| io_error("Word kaynağını okuma", src, error))?
        .is_file()
    {
        return Err(PlatformError::InvalidInput {
            reason: "Dönüştürmek için bir .doc dosyası seçin.",
        });
    }
    let dest = std::path::absolute(dest)
        .map_err(|error| io_error("Word hedef yolunu çözme", dest, error))?;
    match fs::symlink_metadata(&dest) {
        Ok(_) => {
            return Err(io_error(
                "DOCX hedefini oluşturma",
                &dest,
                io::ErrorKind::AlreadyExists.into(),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(io_error("DOCX hedefini denetleme", &dest, error)),
    }
    let parent = dest.parent().ok_or(PlatformError::InvalidInput {
        reason: "DOCX hedef klasörü bulunamadı.",
    })?;

    let work = tempfile::tempdir()
        .map_err(|error| io_error("Word için geçici klasör oluşturma", &dest, error))?;
    let converted = work.path().join("sonuc.docx");
    let command = conversion_command(&source, &converted)?;
    run_converter(command, work.path(), CONVERSION_TIMEOUT)?;

    let mut document = fs::File::open(&converted)
        .map_err(|error| io_error("dönüştürülmüş dosyayı açma", &converted, error))?;
    if document
        .metadata()
        .map_err(|error| io_error("dönüştürülmüş dosyayı okuma", &converted, error))?
        .len()
        == 0
    {
        return Err(PlatformError::Conversion {
            detail: "Dönüştürme boş bir dosya üretti.".into(),
        });
    }
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| io_error("geçici DOCX hedefi oluşturma", &dest, error))?;
    io::copy(&mut document, temporary.as_file_mut())
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|error| io_error("DOCX hedefini yazma", &dest, error))?;
    temporary
        .persist_noclobber(&dest)
        .map_err(|error| io_error("DOCX hedefini kaydetme", &dest, error.error))?;
    Ok(())
}

fn validate_extension(path: &Path, ext: &str) -> Result<(), PlatformError> {
    if path
        .extension()
        .is_some_and(|actual| actual.eq_ignore_ascii_case(ext))
    {
        return Ok(());
    }
    Err(PlatformError::InvalidInput {
        reason: "Kaynak .doc, hedef .docx uzantılı olmalıdır.",
    })
}

fn io_error(operation: &'static str, path: &Path, source: io::Error) -> PlatformError {
    PlatformError::Io {
        operation,
        path: path.to_owned(),
        source,
    }
}

#[cfg(windows)]
fn conversion_command(src: &Path, dest: &Path) -> Result<std::process::Command, PlatformError> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let system_root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or(PlatformError::Conversion {
            detail: "Windows sistem klasörü bulunamadı.".into(),
        })?;
    let powershell = system_root
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let mut command = std::process::Command::new(powershell);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
        ])
        .arg(include_str!("word_convert.ps1"))
        .env("KAJE_WORD_SOURCE", crate::open::application_path(src))
        .env("KAJE_WORD_DEST", crate::open::application_path(dest));
    Ok(command)
}

#[cfg(target_os = "macos")]
fn conversion_command(src: &Path, dest: &Path) -> Result<std::process::Command, PlatformError> {
    let mut command = std::process::Command::new("/usr/bin/textutil");
    command
        .args(["-convert", "docx", "-output"])
        .arg(dest)
        .arg(src);
    Ok(command)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn conversion_command(_: &Path, _: &Path) -> Result<std::process::Command, PlatformError> {
    Err(PlatformError::UnsupportedConversion)
}

fn run_converter(
    mut command: std::process::Command,
    work: &Path,
    timeout: std::time::Duration,
) -> Result<(), PlatformError> {
    use std::{
        io::Read,
        process::Stdio,
        thread,
        time::{Duration, Instant},
    };

    let errors = work.join("converter.stderr");
    let stderr = fs::File::create_new(&errors)
        .map_err(|error| io_error("dönüştürme hata dosyasını açma", &errors, error))?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .map_err(|error| {
            io_error(
                "Word dönüştürücüsünü başlatma",
                Path::new(command.get_program()),
                error,
            )
        })?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(25)),
            result => {
                let stopped = child.kill();
                if stopped.is_ok() {
                    child
                        .wait()
                        .map_err(|error| io_error("Word dönüştürücüsünü kapatma", work, error))?;
                } else {
                    // İşlem, son yoklama ile sonlandırma isteği arasında çıkmış olabilir.
                    let wait = child
                        .try_wait()
                        .map_err(|error| io_error("Word dönüştürücüsünü kapatma", work, error))?;
                    if wait.is_none() {
                        stopped.map_err(|error| {
                            io_error("Word dönüştürücüsünü kapatma", work, error)
                        })?;
                    }
                }
                return match result {
                    Err(error) => Err(io_error("Word dönüştürücüsünü izleme", work, error)),
                    Ok(_) => Err(PlatformError::ConversionTimeout),
                };
            }
        }
    };
    if !status.success() {
        let mut bytes = Vec::new();
        fs::File::open(&errors)
            .and_then(|file| file.take(4096).read_to_end(&mut bytes))
            .map_err(|error| io_error("dönüştürme hatasını okuma", &errors, error))?;
        return Err(PlatformError::Conversion {
            detail: format!("{}: {}", status, String::from_utf8_lossy(&bytes).trim()),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_invalid_extension_and_existing_target() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("örnek.DOC");
        let target = dir.path().join("örnek.docx");
        assert!(matches!(
            convert_doc_to_docx(&target, &source),
            Err(PlatformError::InvalidInput { .. })
        ));
        fs::write(&source, b"word")?;
        fs::write(&target, b"koru")?;
        assert!(matches!(
            convert_doc_to_docx(&source, &target),
            Err(PlatformError::Io { source, .. }) if source.kind() == io::ErrorKind::AlreadyExists
        ));
        assert_eq!(fs::read(&target)?, b"koru");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn stops_a_timed_out_converter() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let mut command = std::process::Command::new("/bin/sleep");
        command.arg("10");
        assert!(matches!(
            run_converter(command, dir.path(), std::time::Duration::from_millis(40)),
            Err(PlatformError::ConversionTimeout)
        ));
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_textutil_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let rtf = dir.path().join("örnek.rtf");
        let source = dir.path().join("örnek.doc");
        let dest = dir.path().join("İçerik.docx");
        fs::write(&rtf, br"{\rtf1\ansi KJ - haber}")?;
        let status = std::process::Command::new("/usr/bin/textutil")
            .args(["-convert", "doc", "-output"])
            .arg(&source)
            .arg(&rtf)
            .status()?;
        assert!(status.success());
        convert_doc_to_docx(&source, &dest)?;
        assert!(fs::read(&dest)?.starts_with(b"PK\x03\x04"));
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Kurulu Microsoft Word ve KAJE_TEST_DOC ile gerçek .doc örneği gerekir"]
    fn windows_word_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let source = PathBuf::from(std::env::var_os("KAJE_TEST_DOC").ok_or("KAJE_TEST_DOC eksik")?);
        let dir = tempfile::tempdir()?;
        let dest = dir.path().join("İçerik.docx");
        convert_doc_to_docx(&source, &dest)?;
        assert!(fs::read(&dest)?.starts_with(b"PK\x03\x04"));
        Ok(())
    }
}
