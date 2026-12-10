use std::{ffi::OsStr, fs, path::Path};

use crate::PlatformError;

/// Yalnız `https://` ve `mailto:` adreslerini varsayılan tarayıcı / e-posta
/// uygulamasıyla açar. Boşluk ve denetim karakteri içeren adres reddedilir.
pub fn open_url(url: &str) -> Result<(), PlatformError> {
    if !is_openable_url(url) {
        return Err(PlatformError::InvalidInput {
            reason: "Yalnız https ve e-posta bağlantıları açılabilir.",
        });
    }
    launch(OsStr::new(url))
}

pub(crate) fn is_openable_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("mailto:"));
    rest.is_some_and(|rest| {
        !rest.is_empty() && !url.chars().any(|c| c.is_whitespace() || c.is_control())
    })
}

pub fn open_with_default(path: &Path) -> Result<(), PlatformError> {
    let absolute = fs::canonicalize(path).map_err(|source| PlatformError::Io {
        operation: "açılacak dosyanın yolunu çözme",
        path: path.to_owned(),
        source,
    })?;
    open(&absolute)
}

#[cfg(windows)]
pub(crate) fn application_path(path: &Path) -> std::path::PathBuf {
    use std::{
        ffi::OsString,
        os::windows::ffi::{OsStrExt, OsStringExt},
    };

    // Shell ve Office'in kullanıcıya dönük API'leri için normal DOS/UNC gösterimine dön.
    let path_wide: Vec<_> = path.as_os_str().encode_wide().collect();
    let unc: Vec<_> = r"\\?\UNC\".encode_utf16().collect();
    let verbatim: Vec<_> = r"\\?\".encode_utf16().collect();
    if let Some(tail) = path_wide.strip_prefix(unc.as_slice()) {
        let backslash = u16::from(b'\\');
        let mut normal = vec![backslash, backslash];
        normal.extend_from_slice(tail);
        OsString::from_wide(&normal).into()
    } else if let Some(tail) = path_wide.strip_prefix(verbatim.as_slice())
        && tail.get(1) == Some(&u16::from(b':'))
    {
        OsString::from_wide(tail).into()
    } else {
        path.to_owned()
    }
}

#[cfg(windows)]
fn open(path: &Path) -> Result<(), PlatformError> {
    launch(application_path(path).as_os_str())
}

#[cfg(windows)]
fn launch(target: &OsStr) -> Result<(), PlatformError> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::{
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };

    let normal = std::path::PathBuf::from(target);
    let file: Vec<_> = target.encode_wide().chain([0]).collect();
    // Shell uzantıları COM kullanabilir. Başarılı her başlatmaya bir kapatma eşlik eder.
    let hr = unsafe {
        CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    if hr < 0 {
        return Err(PlatformError::Open {
            path: normal,
            detail: format!("COM HRESULT 0x{:08X}", hr as u32),
        });
    }
    // file NUL ile sonlanan geçerli UTF-16'dır. İsteğe bağlı parametreler NULL'dır.
    let result = unsafe {
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            null(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize;
        CoUninitialize();
        result
    };
    if result <= 32 {
        return Err(PlatformError::Open {
            path: normal,
            detail: format!("ShellExecuteW {result}"),
        });
    }
    Ok(())
}

#[cfg(not(windows))]
fn open(path: &Path) -> Result<(), PlatformError> {
    launch(path.as_os_str())
}

#[cfg(not(windows))]
fn launch(target: &OsStr) -> Result<(), PlatformError> {
    let path = Path::new(target);
    let opener = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "xdg-open"
    };
    let output = std::process::Command::new(opener)
        .arg(path)
        .output()
        .map_err(|source| PlatformError::Io {
            operation: "varsayılan uygulamayı başlatma",
            path: path.to_owned(),
            source,
        })?;
    if !output.status.success() {
        return Err(PlatformError::Open {
            path: path.to_owned(),
            detail: format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        });
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::application_path;
    use std::path::Path;

    #[test]
    fn application_paths_distinguish_unc_drive_and_volume_prefixes() {
        for (extended, expected) in [
            (
                r"\\?\UNC\sunucu\paylasim\İçerik.docx",
                r"\\sunucu\paylasim\İçerik.docx",
            ),
            (r"\\?\C:\Kaje\İçerik.docx", r"C:\Kaje\İçerik.docx"),
            (
                r"\\?\Volume{abc}\İçerik.docx",
                r"\\?\Volume{abc}\İçerik.docx",
            ),
            (
                r"\\sunucu\paylasim\İçerik.docx",
                r"\\sunucu\paylasim\İçerik.docx",
            ),
        ] {
            assert_eq!(application_path(Path::new(extended)), Path::new(expected));
        }
    }
}

#[cfg(test)]
mod url_tests {
    use super::{is_openable_url, open_url};
    use crate::PlatformError;

    #[test]
    fn only_https_and_mailto_without_spaces_are_openable() {
        for url in [
            "https://ozcelikstudio.com",
            "mailto:support@ozcelikstudio.com",
            "https://slint.dev",
        ] {
            assert!(is_openable_url(url), "{url}");
        }
        for url in [
            "",
            "https://",
            "mailto:",
            "http://ozcelikstudio.com",
            "file:///etc/passwd",
            "-a Terminal",
            "C:\\Windows\\System32\\cmd.exe",
            "https://ozcelikstudio.com /etc",
            "https://ozcelikstudio.com\n",
            "javascript:alert(1)",
        ] {
            assert!(!is_openable_url(url), "{url:?}");
            assert!(matches!(
                open_url(url),
                Err(PlatformError::InvalidInput { .. })
            ));
        }
    }
}
