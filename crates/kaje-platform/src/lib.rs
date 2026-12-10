//! İşletim sistemine bağlı Kaje Desktop işlevleri.

pub mod config;
pub mod notification;
pub mod open;
mod settings;
pub mod word;

use std::{io, path::PathBuf};

pub use config::{ConfigError, ConfigStore, Loaded};
pub use open::{open_url, open_with_default};
pub use settings::{
    CURRENT_SETTINGS_VERSION, RepoRootSetting, Settings, SettingsError, TagCaseSetting,
    ThemeSetting, cache_dir, config_dir, default_output_path, is_unc, write_atomic,
};
use thiserror::Error;
pub use word::convert_doc_to_docx;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("{path} üzerinde {operation} işlemi tamamlanamadı.")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{reason}")]
    InvalidInput { reason: &'static str },
    #[error("{path} varsayılan uygulamayla açılamadı.")]
    Open { path: PathBuf, detail: String },
    #[error(".doc dosyası dönüştürülemedi.")]
    Conversion { detail: String },
    #[error(".doc dönüştürme zaman aşımına uğradı.")]
    ConversionTimeout,
    #[error("Bu işletim sisteminde .doc dönüştürme desteklenmiyor.")]
    UnsupportedConversion,
}

#[cfg(windows)]
pub fn machine_name() -> Option<String> {
    use windows_sys::Win32::System::WindowsProgramming::GetComputerNameW;

    let mut buffer = [0u16; 256];
    let mut len = buffer.len() as u32;
    // İşaretçi yazılabilir bir tamponu ve len onun kapasitesini gösterir.
    if unsafe { GetComputerNameW(buffer.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    String::from_utf16(buffer.get(..len as usize)?).ok()
}

#[cfg(not(windows))]
pub fn machine_name() -> Option<String> {
    let output = std::process::Command::new("/bin/hostname").output().ok()?;
    let name = std::str::from_utf8(&output.stdout).ok()?.trim();
    (output.status.success() && !name.is_empty()).then(|| name.to_owned())
}

/// Geçerli kullanıcının adını işletim sisteminin ortam değişkeninden okur.
pub fn current_user_display_name() -> Option<String> {
    let variable = if cfg!(windows) { "USERNAME" } else { "USER" };
    std::env::var(variable).ok()
}

#[cfg(test)]
mod user_tests {
    use super::current_user_display_name;

    #[test]
    fn reads_the_platform_user_environment_variable() {
        let name = if cfg!(windows) { "USERNAME" } else { "USER" };
        let expected = std::env::var_os(name).and_then(|value| value.into_string().ok());

        assert_eq!(current_user_display_name(), expected);
    }
}

#[cfg(test)]
mod tests;
