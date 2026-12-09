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
#[serde(default)]
pub struct Settings {
    pub tag_case: TagCaseSetting,
    pub output_path: Option<PathBuf>,
    #[serde(rename = "type")]
    pub type_: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tag_case: TagCaseSetting::Lower,
            output_path: None,
            type_: "NEWS".into(),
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
}

impl Settings {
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
        Ok(())
    }
}
