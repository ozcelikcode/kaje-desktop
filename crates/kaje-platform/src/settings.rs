use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::config::{check_replaceable, lock_config, read_source};

const APP_FOLDER: &str = "KajeDesktop";
pub(super) const MAX_SETTINGS_BYTES: u64 = 64 * 1024;
pub const CURRENT_SETTINGS_VERSION: u32 = 1;
pub(super) const FUTURE_SETTINGS_WARNING: &str =
    "Bu ayar dosyası daha yeni bir Kaje sürümüyle yazılmış.";
const DEFAULT_SEARCH_RESCAN_MINUTES: u32 = 10;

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

pub fn cache_dir() -> io::Result<PathBuf> {
    if cfg!(windows) {
        Ok(absolute_env_path("LOCALAPPDATA")?
            .join(APP_FOLDER)
            .join("cache"))
    } else {
        Ok(profile_dir()?
            .join("Library")
            .join("Caches")
            .join(APP_FOLDER))
    }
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
    kaje_core::fs_retry::persist(temporary, path)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagCaseSetting {
    #[default]
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoRootSetting {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default)]
    pub version: u32,
    pub tag_case: TagCaseSetting,
    pub output_path: Option<PathBuf>,
    #[serde(rename = "type")]
    pub type_: String,
    pub repo_roots: Vec<RepoRootSetting>,
    pub folder_template: String,
    pub month_names: bool,
    pub theme: ThemeSetting,
    pub search_rescan_minutes: u32,
    pub auto_resort: bool,
    pub auto_schedule_enabled: bool,
    pub auto_lead_minutes: u32,
    pub auto_source_root: Option<String>,
    pub bulletin_notify_enabled: bool,
    pub bulletin_notify_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_SETTINGS_VERSION,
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
            month_names: false,
            theme: ThemeSetting::default(),
            search_rescan_minutes: DEFAULT_SEARCH_RESCAN_MINUTES,
            auto_resort: false,
            auto_schedule_enabled: false,
            auto_lead_minutes: 15,
            auto_source_root: None,
            bulletin_notify_enabled: true,
            bulletin_notify_minutes: 15,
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
    #[error("Arama tarama aralığı 0 ile 1440 dakika arasında olmalı")]
    SearchRescanMinutes,
    #[error("Otomatik sıralama süresi 0 ile 120 dakika arasında olmalı")]
    AutoLeadMinutes,
    #[error("Otomatik sıralama için benzersiz etiketli bir depo kökü seçin")]
    AutoSourceRoot,
    #[error("{FUTURE_SETTINGS_WARNING}")]
    FutureVersion,
}

impl Settings {
    pub fn is_default_repo_path(path: &Path) -> bool {
        default_repo_path().is_ok_and(|default| default == path)
    }

    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        Ok(read_source(path, MAX_SETTINGS_BYTES)
            .map_err(settings_read_error)?
            .as_deref()
            .map(Self::parse)
            .transpose()?
            .unwrap_or_default())
    }

    pub(super) fn parse(source: &str) -> Result<Self, SettingsError> {
        let settings: Self = toml::from_str(source).map_err(|error: toml::de::Error| {
            let location = error
                .span()
                .map(|span| format!(" (bayt {})", span.start + 1));
            SettingsError::Parse(format!("TOML okunamadı{}", location.unwrap_or_default()))
        })?;
        settings.finish_load()
    }

    pub(super) fn parse_legacy_json(source: &str) -> Result<Self, SettingsError> {
        serde_json::from_str::<Self>(source)
            .map_err(|error| {
                SettingsError::Parse(format!("JSON okunamadı (satır {})", error.line()))
            })?
            .finish_load()
    }

    fn finish_load(mut self) -> Result<Self, SettingsError> {
        self.validate()?;
        self.migrate();
        Ok(self)
    }

    fn migrate(&mut self) {
        if self.version == 0 {
            self.version = CURRENT_SETTINGS_VERSION;
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if self.version > CURRENT_SETTINGS_VERSION {
            return Err(SettingsError::FutureVersion);
        }
        self.validate()?;
        let mut settings = self.clone();
        settings.migrate();
        let contents = toml::to_string_pretty(&settings)?;
        let bytes = contents.as_bytes();
        if bytes.len() as u64 > MAX_SETTINGS_BYTES {
            return Err(SettingsError::TooLarge);
        }
        let _lock = lock_config(path)?;
        check_replaceable(
            read_source(path, MAX_SETTINGS_BYTES).map_err(settings_read_error)?,
            CURRENT_SETTINGS_VERSION,
            SettingsError::FutureVersion,
            Self::parse,
        )?;
        Ok(write_atomic(path, bytes)?)
    }

    pub fn resolved_output_path(&self) -> Result<PathBuf, SettingsError> {
        self.validate()?;
        match &self.output_path {
            Some(path) => Ok(path.clone()),
            None => Ok(default_output_path()?),
        }
    }

    pub fn validate(&self) -> Result<(), SettingsError> {
        if self
            .output_path
            .as_ref()
            .is_some_and(|path| !Self::valid_output_path(path))
        {
            return Err(SettingsError::OutputPath);
        }
        if self.repo_roots.iter().any(|root| !root.valid()) {
            return Err(SettingsError::RepoRoot);
        }
        if !Self::valid_rescan_minutes(self.search_rescan_minutes) {
            return Err(SettingsError::SearchRescanMinutes);
        }
        if !Self::valid_auto_lead_minutes(self.auto_lead_minutes) {
            return Err(SettingsError::AutoLeadMinutes);
        }
        if self.auto_source_root.is_some() && self.auto_source().is_none() {
            return Err(SettingsError::AutoSourceRoot);
        }
        Ok(())
    }

    pub fn valid_auto_lead_minutes(minutes: u32) -> bool {
        minutes <= 120
    }

    pub fn auto_source_index(&self) -> Option<usize> {
        match &self.auto_source_root {
            Some(label) => {
                let mut matches = self
                    .repo_roots
                    .iter()
                    .enumerate()
                    .filter(|(_, root)| &root.label == label);
                let (index, _) = matches.next()?;
                matches.next().is_none().then_some(index)
            }
            None => self.repo_roots.iter().position(|root| is_unc(&root.path)),
        }
    }

    pub fn auto_source(&self) -> Option<&RepoRootSetting> {
        self.repo_roots.get(self.auto_source_index()?)
    }

    pub fn valid_output_path(path: &Path) -> bool {
        path.is_absolute() && path.file_name().is_some() && !has_nul(path)
    }

    pub fn valid_rescan_minutes(minutes: u32) -> bool {
        minutes <= 1440
    }
}

impl RepoRootSetting {
    pub fn valid(&self) -> bool {
        !self.label.trim().is_empty()
            && !has_nul(&self.path)
            && (self.path.is_absolute() || is_unc(&self.path))
    }
}

fn has_nul(path: &Path) -> bool {
    path.as_os_str().as_encoded_bytes().contains(&0)
}

#[cfg(windows)]
pub fn is_unc(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix))
            if matches!(
                prefix.kind(),
                Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share)
                    if !server.is_empty() && !share.is_empty()
            )
    )
}

#[cfg(not(windows))]
pub fn is_unc(path: &Path) -> bool {
    let Some(path) = path.to_str() else {
        return false;
    };
    let Some(share) = path
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| path.strip_prefix(r"\\"))
    else {
        return false;
    };
    let mut parts = share.split(['\\', '/']);
    parts
        .next()
        .is_some_and(|host| !matches!(host, "" | "." | "?"))
        && parts.next().is_some_and(|name| !name.is_empty())
}

fn settings_read_error(error: io::Error) -> SettingsError {
    match error.kind() {
        io::ErrorKind::FileTooLarge => SettingsError::TooLarge,
        io::ErrorKind::InvalidData => SettingsError::Parse(error.to_string()),
        _ => SettingsError::Io(error),
    }
}

#[cfg(test)]
mod notification_tests {
    use super::*;

    #[test]
    fn loads_old_settings_and_round_trips_notification_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::ConfigStore::at(dir.path());
        let legacy = dir.path().join("settings.json");
        fs::write(&legacy, r#"{"tag_case":"upper","type":"NEWS"}"#).unwrap();
        let mut settings = store.load_settings().value;
        assert_eq!(settings.tag_case, TagCaseSetting::Upper);
        assert!(settings.bulletin_notify_enabled);
        assert_eq!(settings.bulletin_notify_minutes, 15);
        settings.bulletin_notify_enabled = false;
        settings.bulletin_notify_minutes = 20;
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().value, settings);
        assert!(legacy.is_file());

        let old_toml = Settings::parse("tag_case = 'upper'").unwrap();
        assert!(old_toml.bulletin_notify_enabled);
        assert_eq!(old_toml.bulletin_notify_minutes, 15);
    }
}
