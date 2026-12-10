//! Ayar ve bülten planı dosyalarının kalıcılığı ve bozuk dosya kurtarma.

use std::{
    fmt::Display,
    fs::{self, File, TryLockError},
    io::{self, Read},
    path::{Path, PathBuf},
};

use chrono::Local;
use kaje_core::{
    repo::{self, RepoError},
    schedule::{PlanError, ScheduleConfig, from_toml, to_toml, validate},
};
use serde::Deserialize;
use thiserror::Error;

use crate::settings::{
    CURRENT_SETTINGS_VERSION, FUTURE_SETTINGS_WARNING, MAX_SETTINGS_BYTES, Settings, SettingsError,
    config_dir, write_atomic,
};

const MAX_SCHEDULE_CHARS: usize = 1024 * 1024;
const CURRENT_SCHEDULE_VERSION: u32 = 1;
const FUTURE_SCHEDULE_WARNING: &str =
    "Bu bülten planı dosyası daha yeni bir Kaje sürümüyle yazılmış.";

#[derive(Debug)]
pub struct ConfigStore {
    dir: PathBuf,
}

#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    pub warning: Option<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Bülten planı dosyasına erişilemedi. {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error("Bülten planı geçersiz.")]
    InvalidPlan(Vec<PlanError>),
    #[error("{FUTURE_SCHEDULE_WARNING}")]
    FutureVersion,
}

impl ConfigStore {
    pub fn open_default() -> io::Result<Self> {
        Ok(Self::at(config_dir()?))
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load_settings(&self) -> Loaded<Settings> {
        if fs::symlink_metadata(self.dir.join(SETTINGS.name))
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            return LEGACY_SETTINGS.load(&self.dir, Settings::parse_legacy_json);
        }
        SETTINGS.load(&self.dir, Settings::parse)
    }

    pub fn load_schedule(&self) -> Loaded<ScheduleConfig> {
        SCHEDULE.load(&self.dir, |source| {
            let mut schedule = from_toml(source)?;
            if schedule.version == 0 {
                schedule.version = CURRENT_SCHEDULE_VERSION;
            }
            Ok::<_, PlanError>(schedule)
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), SettingsError> {
        settings.save(&self.dir.join(SETTINGS.name))
    }

    pub fn save_schedule(&self, schedule: &ScheduleConfig) -> Result<(), ConfigError> {
        if schedule.version > CURRENT_SCHEDULE_VERSION {
            return Err(ConfigError::FutureVersion);
        }
        validate(&schedule.week, &schedule.exceptions).map_err(ConfigError::InvalidPlan)?;
        let mut schedule = schedule.clone();
        schedule.version = CURRENT_SCHEDULE_VERSION;
        let contents = to_toml(&schedule);
        if contents.chars().take(MAX_SCHEDULE_CHARS + 1).count() > MAX_SCHEDULE_CHARS {
            return Err(PlanError::TomlTooLong.into());
        }
        let path = self.dir.join(SCHEDULE.name);
        let _lock = lock_config(&path)?;
        check_replaceable(
            read_source(&path, SCHEDULE.max_bytes)?,
            CURRENT_SCHEDULE_VERSION,
            ConfigError::FutureVersion,
            |source| from_toml(source).map_err(ConfigError::from),
        )?;
        Ok(write_atomic(&path, contents.as_bytes())?)
    }
}

struct ConfigFile {
    name: &'static str,
    stem: &'static str,
    label: &'static str,
    defaults: &'static str,
    version: u32,
    future_warning: &'static str,
    max_bytes: u64,
}

const SETTINGS: ConfigFile = ConfigFile {
    name: "settings.toml",
    stem: "settings",
    label: "Ayar dosyası",
    defaults: "varsayılan ayarlar kullanılıyor",
    version: CURRENT_SETTINGS_VERSION,
    future_warning: FUTURE_SETTINGS_WARNING,
    max_bytes: MAX_SETTINGS_BYTES,
};

const LEGACY_SETTINGS: ConfigFile = ConfigFile {
    name: "settings.json",
    ..SETTINGS
};

const SCHEDULE: ConfigFile = ConfigFile {
    name: "schedule.toml",
    stem: "schedule",
    label: "Bülten planı dosyası",
    defaults: "varsayılan bülten planı kullanılıyor",
    version: CURRENT_SCHEDULE_VERSION,
    future_warning: FUTURE_SCHEDULE_WARNING,
    max_bytes: MAX_SCHEDULE_CHARS as u64 * 4,
};

impl ConfigFile {
    fn load<T: Default, E: Display>(
        &self,
        dir: &Path,
        parse: impl Fn(&str) -> Result<T, E>,
    ) -> Loaded<T> {
        let path = dir.join(self.name);
        let reason = match self.read(&path, &parse) {
            Ok(loaded) => return loaded,
            Err(reason) => reason,
        };
        let _lock = match lock_config(&path) {
            Ok(lock) => lock,
            Err(error) => {
                return self.fallback(format!(
                    "{reason}. Eski dosya yedeklenemedi ({error}). {}.",
                    self.defaults
                ));
            }
        };
        // Bir başka Kaje örneği kilit alınmadan önce dosyayı kurtarmış olabilir.
        match self.read(&path, &parse) {
            Ok(loaded) => loaded,
            Err(reason) => {
                let backup = match self.backup(&path) {
                    Ok(name) => format!("Eski dosya {name} olarak saklandı"),
                    Err(error) => format!("Eski dosya yedeklenemedi ({error})"),
                };
                self.fallback(format!("{reason}. {backup}; {}.", self.defaults))
            }
        }
    }

    fn read<T: Default, E: Display>(
        &self,
        path: &Path,
        parse: impl FnOnce(&str) -> Result<T, E>,
    ) -> Result<Loaded<T>, String> {
        let source = match read_source(path, self.max_bytes) {
            Ok(Some(source)) => source,
            Ok(None) => {
                return Ok(Loaded {
                    value: T::default(),
                    warning: None,
                });
            }
            Err(error) => {
                let reason = format!("{} okunamadı ({error})", self.label);
                if matches!(
                    error.kind(),
                    io::ErrorKind::FileTooLarge | io::ErrorKind::InvalidData
                ) {
                    return Err(reason);
                }
                return Ok(self.fallback(format!("{reason}. {}.", self.defaults)));
            }
        };
        let newer = is_future_version(&source, self.version);
        match parse(&source) {
            Ok(value) => Ok(Loaded {
                value,
                warning: newer.then(|| self.future_warning.into()),
            }),
            Err(error) => {
                let reason = format!("{} okunamadı ({error})", self.label);
                if newer {
                    Ok(self.fallback(format!(
                        "{} {reason}. {}.",
                        self.future_warning, self.defaults
                    )))
                } else {
                    Err(reason)
                }
            }
        }
    }

    fn fallback<T: Default>(&self, warning: String) -> Loaded<T> {
        Loaded {
            value: T::default(),
            warning: Some(warning),
        }
    }

    fn backup(&self, path: &Path) -> Result<String, RepoError> {
        let stamp = Local::now().format("%Y%m%d-%H%M%S");
        let extension = self
            .name
            .rsplit_once('.')
            .map_or("toml", |(_, extension)| extension);
        for number in 1..=10_000 {
            let suffix = if number == 1 {
                String::new()
            } else {
                format!("-{number}")
            };
            let name = format!("{}.bozuk-{stamp}{suffix}.{extension}", self.stem);
            match repo::rename(path, &name) {
                Ok(_) => return Ok(name),
                Err(RepoError::AlreadyExists { .. }) => continue,
                Err(error) => return Err(error),
            }
        }
        Err(RepoError::InvalidInput {
            reason: "Boş bir yedek dosya adı bulunamadı.",
        })
    }
}

pub(super) struct ConfigLock(File);

impl Drop for ConfigLock {
    fn drop(&mut self) {
        // fork/exec sırasında çocuk süreç aynı açık dosya tanımını geçici
        // olarak devralabilir. Yalnızca tanıtıcıyı kapatmak kilidi bırakmayabilir.
        if let Err(error) = self.0.unlock() {
            eprintln!("Yapılandırma dosyası kilidi bırakılamadı: {error}");
        }
    }
}

pub(super) fn lock_config(path: &Path) -> io::Result<ConfigLock> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(parent.join(".kaje-config.lock"))?;
    lock.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => io::Error::new(
            io::ErrorKind::WouldBlock,
            "Yapılandırma dosyaları başka bir işlem tarafından kullanılıyor",
        ),
        TryLockError::Error(error) => error,
    })?;
    Ok(ConfigLock(lock))
}

#[cfg(all(test, unix))]
#[test]
fn config_lock_releases_with_an_inherited_file_handle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(SETTINGS.name);
    let lock = lock_config(&path).unwrap();
    let inherited = lock.0.try_clone().unwrap();
    assert!(matches!(lock_config(&path), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    drop(lock);
    let _next = lock_config(&path).unwrap();
    drop(inherited);
}

pub(super) fn read_source(path: &Path, max_bytes: u64) -> io::Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Normal bir dosya bekleniyor",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            format!("Dosya {} KiB sınırını aşıyor", max_bytes / 1024),
        ));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "UTF-8 metin bekleniyor"))
}

pub(super) fn check_replaceable<T, E>(
    source: Option<String>,
    current: u32,
    future_error: E,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Result<(), E> {
    if let Some(source) = source {
        if is_future_version(&source, current) {
            return Err(future_error);
        }
        parse(&source)?;
    }
    Ok(())
}

fn is_future_version(source: &str, current: u32) -> bool {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    if source.trim_start().starts_with('{') {
        serde_json::from_str::<Version>(source).is_ok_and(|header| header.version > current)
    } else {
        toml::from_str::<Version>(source).is_ok_and(|header| header.version > current)
    }
}
