//! Bilgi sayfası: sürüm etiketi, izinli bağlantılar ve üçüncü taraf lisansları.

use std::{env, fs, io, path::PathBuf};

use kaje_platform::{PlatformError, open_url, open_with_default};
use slint::ComponentHandle;
use thiserror::Error;

use crate::{AppWindow, actions::log_failure};

/// Bilgi sayfasının açabileceği bağlantılar; başka adres hiç açılmaz.
pub(crate) const ALLOWED_URLS: [&str; 3] = [
    "https://ozcelikstudio.com",
    "mailto:support@ozcelikstudio.com",
    "https://slint.dev",
];

const LICENSES_FILE: &str = "THIRD_PARTY_LICENSES.html";

#[derive(Debug, Error)]
pub(crate) enum InfoError {
    #[error("Bu bağlantı uygulama içinden açılamaz.")]
    NotAllowed,
    #[error("Uygulamanın yanında üçüncü taraf lisansları dosyası bulunamadı.")]
    MissingLicenses,
    #[error("Lisans dosyası okunamadı: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Open(#[from] PlatformError),
}

pub(crate) fn version_label() -> String {
    concat!("Kaje Desktop ", env!("CARGO_PKG_VERSION")).to_owned()
}

/// İzin listesindeki adresi `open` ile açar; diğerlerinde `open` hiç çağrılmaz.
pub(crate) fn open_allowed(
    url: &str,
    open: &dyn Fn(&str) -> Result<(), PlatformError>,
) -> Result<(), InfoError> {
    if !ALLOWED_URLS.contains(&url) {
        return Err(InfoError::NotAllowed);
    }
    Ok(open(url)?)
}

fn licenses_path() -> Result<PathBuf, InfoError> {
    let path = env::current_exe()?.with_file_name(LICENSES_FILE);
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => Ok(path),
        Ok(_) => Err(InfoError::MissingLicenses),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(InfoError::MissingLicenses),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn bind(window: &AppWindow) {
    bind_with(window, open_url, open_with_default);
}

pub(crate) fn bind_with(
    window: &AppWindow,
    open: impl Fn(&str) -> Result<(), PlatformError> + 'static,
    open_file: impl Fn(&std::path::Path) -> Result<(), PlatformError> + 'static,
) {
    window.set_version_label(version_label().into());
    window.set_info_error("".into());

    let weak = window.as_weak();
    window.on_open_url(move |url| {
        if let Some(window) = weak.upgrade() {
            let result = open_allowed(url.as_str(), &open);
            report(&window, &format!("Bağlantı {url}"), result);
        }
    });
    let weak = window.as_weak();
    window.on_open_licenses(move || {
        if let Some(window) = weak.upgrade() {
            let result = licenses_path().and_then(|path| Ok(open_file(&path)?));
            report(&window, "Lisans dosyası", result);
        }
    });
}

fn report(window: &AppWindow, context: &str, result: Result<(), InfoError>) {
    match result {
        Ok(()) => window.set_info_error("".into()),
        Err(error) => {
            log_failure(&format!("{context}: {error:?}"));
            window.set_info_error(error.to_string().into());
        }
    }
}
