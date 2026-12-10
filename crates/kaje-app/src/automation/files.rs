use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use kaje_core::error::CoreError;
use thiserror::Error;

const SETTLE_TIME: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub size: u64,
    pub modified: SystemTime,
}

impl Stamp {
    pub fn read(path: &Path) -> Result<Self, CoreError> {
        let metadata = fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(CoreError::InvalidDocx("normal bir dosya bekleniyor".into()));
        }
        Ok(Self {
            size: metadata.len(),
            modified: metadata.modified()?,
        })
    }
}

#[derive(Debug, Error)]
#[error("«{path}» okunamadı: {source}")]
pub(crate) struct FileError {
    pub path: PathBuf,
    #[source]
    pub source: CoreError,
}

impl FileError {
    pub fn changed(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            source: io::Error::new(io::ErrorKind::Interrupted, "Dosya okuma sırasında değişti.")
                .into(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct LoadedFile {
    pub path: PathBuf,
    pub stamp: Stamp,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Sources {
    pub news: Vec<LoadedFile>,
    pub ranking: Option<LoadedFile>,
}

impl Sources {
    pub fn is_empty(&self) -> bool {
        self.news.is_empty() && self.ranking.is_none()
    }

    pub fn same_paths(&self, news: &[PathBuf], ranking: Option<&Path>) -> bool {
        if self.ranking.as_ref().map(|file| file.path.as_path()) != ranking
            || self.news.len() != news.len()
        {
            return false;
        }
        let mut current: Vec<_> = self.news.iter().map(|file| &file.path).collect();
        let mut proposed: Vec<_> = news.iter().collect();
        current.sort();
        proposed.sort();
        current == proposed
    }

    pub fn files(&self) -> impl Iterator<Item = &LoadedFile> {
        self.news.iter().chain(&self.ranking)
    }

    pub fn stamps(&self) -> Result<Vec<Stamp>, FileError> {
        self.files()
            .map(|file| {
                Stamp::read(&file.path).map_err(|source| FileError {
                    path: file.path.clone(),
                    source,
                })
            })
            .collect()
    }
}

#[derive(Default)]
pub(crate) struct FileChanges {
    pending: Option<(Vec<Stamp>, Instant)>,
}

impl FileChanges {
    pub fn observe(&mut self, loaded: &[Stamp], observed: Option<&[Stamp]>, now: Instant) -> bool {
        match observed {
            Some(stamps) if stamps != loaded => {
                if let Some((pending, since)) = &self.pending
                    && pending == stamps
                {
                    return now.saturating_duration_since(*since) >= SETTLE_TIME;
                }
                self.pending = Some((stamps.to_vec(), now));
            }
            _ => self.pending = None,
        }
        false
    }
}
