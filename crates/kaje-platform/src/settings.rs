use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use thiserror::Error;

const APP_FOLDER: &str = "KajeDesktop";
const MAX_SETTINGS_BYTES: u64 = 64 * 1024;

fn profile_dir() -> io::Result<PathBuf> {
    absolute_env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

fn absolute_env_path(variable: &str) -> io::Result<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{variable} klasörü bulunamadı"),
            )
        })
}

pub fn config_dir() -> io::Result<PathBuf> {
    let base = if cfg!(windows) {
        absolute_env_path("APPDATA")?
    } else {
        profile_dir()?.join("Library").join("Application Support")
    };
    Ok(base.join(APP_FOLDER))
}

pub fn default_output_path() -> io::Result<PathBuf> {
    Ok(profile_dir()?
        .join("Documents")
        .join(APP_FOLDER)
        .join("cikti.xml"))
}

fn default_repo_path() -> io::Result<PathBuf> {
    Ok(documents_dir()?.join(APP_FOLDER).join("Depo"))
}

#[cfg(not(windows))]
fn documents_dir() -> io::Result<PathBuf> {
    Ok(profile_dir()?.join("Documents"))
}

#[cfg(windows)]
fn documents_dir() -> io::Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Documents, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
    };

    let mut raw = ptr::null_mut();
    // Shell döndürdüğü NUL sonlandırmalı yolu CoTaskMemFree ile bırakmamızı ister.
    let result = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_Documents,
            KF_FLAG_DONT_VERIFY as u32,
            ptr::null_mut(),
            &mut raw,
        )
    };
    let path = if result >= 0 && !raw.is_null() {
        // Başarılı çağrıda yol, CoTaskMemFree çağrısına kadar geçerlidir.
        let wide = unsafe {
            let count = (0..).take_while(|&i| *raw.add(i) != 0).count();
            std::slice::from_raw_parts(raw, count)
        };
        Some(PathBuf::from(OsString::from_wide(wide)))
    } else {
        None
    };
    unsafe { CoTaskMemFree(raw.cast()) };
    path.map_or_else(|| Ok(profile_dir()?.join("Documents")), Ok)
}

pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagCaseSetting {
    #[default]
    Lower,
    Upper,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoRootSetting {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tag_case: TagCaseSetting,
    pub output_path: Option<PathBuf>,
    #[serde(rename = "type")]
    pub type_: String,
    pub repo_roots: Vec<RepoRootSetting>,
    pub folder_template: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tag_case: TagCaseSetting::Lower,
            output_path: None,
            type_: "NEWS".into(),
            repo_roots: default_repo_path()
                .ok()
                .map(|path| RepoRootSetting {
                    label: "Yerel Depo".into(),
                    path,
                })
                .into_iter()
                .collect(),
            folder_template: "{yıl}/{ay}/{gün}/{bülten}".into(),
        }
    }
}

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("Ayar dosyası 64 KiB sınırını aşıyor")]
    TooLarge,
    #[error("Geçersiz ayar biçimi: {0}")]
    Parse(String),
    #[error("Ayarlar TOML olarak hazırlanamadı")]
    Serialize(#[from] toml::ser::Error),
    #[error("output_path dosya adı içeren mutlak bir yol olmalı")]
    OutputPath,
    #[error("Depo kökleri için bir etiket ve mutlak klasör yolu girin")]
    RepoRoot,
}

impl Settings {
    pub fn is_default_repo_path(path: &Path) -> bool {
        default_repo_path().is_ok_and(|default| default == path)
    }

    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_SETTINGS_BYTES {
            return Err(SettingsError::TooLarge);
        }

        let source = std::str::from_utf8(&bytes)
            .map_err(|_| SettingsError::Parse("UTF-8 metin bekleniyor".into()))?;
        let settings: Self = toml::from_str(source).map_err(|error: toml::de::Error| {
            let location = error
                .span()
                .map(|span| format!(" (bayt {})", span.start + 1));
            SettingsError::Parse(format!("TOML okunamadı{}", location.unwrap_or_default()))
        })?;
        settings.validate()?;
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        self.validate()?;
        let contents = toml::to_string_pretty(self)?;
        if contents.len() as u64 > MAX_SETTINGS_BYTES {
            return Err(SettingsError::TooLarge);
        }
        Ok(write_atomic(path, contents.as_bytes())?)
    }

    pub fn resolved_output_path(&self) -> Result<PathBuf, SettingsError> {
        self.validate()?;
        match &self.output_path {
            Some(path) => Ok(path.clone()),
            None => Ok(default_output_path()?),
        }
    }

    fn validate(&self) -> Result<(), SettingsError> {
        if self
            .output_path
            .as_ref()
            .is_some_and(|path| !path.is_absolute() || path.file_name().is_none())
        {
            return Err(SettingsError::OutputPath);
        }
        if self
            .repo_roots
            .iter()
            .any(|root| root.label.trim().is_empty() || !root.path.is_absolute())
        {
            return Err(SettingsError::RepoRoot);
        }
        Ok(())
    }
}
