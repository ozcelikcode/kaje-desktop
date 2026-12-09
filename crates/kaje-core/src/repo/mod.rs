//! Depo dosya işlemleri. Ağ dahil, disk işlemlerini arayüzün iş parçacığı dışında çağırın.

mod filesystem;
pub mod template;
pub mod trash;

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{error::CoreError, text::tr_lower};
use filesystem::{
    checked_name, directory_path, entry_metadata, is_link, is_system_name, move_unique, rename_new,
};
pub use template::{FolderKind, FolderTemplate, MonthFormat, ensure_dir_for, render};
pub use trash::{
    Restored, TrashItem, TrashUser, list_trash, move_to_trash, purge, purge_older_than, restore,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoRoot {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub kind: RepoRootKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepoRootKind {
    Local,
    Network,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: SystemTime,
    pub kind: FileKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Docx,
    Doc,
    Txt,
    Pdf,
    Image,
    Other,
}

impl FileKind {
    pub fn from_path(path: &Path) -> Self {
        let extension = path.extension().and_then(OsStr::to_str).unwrap_or_default();
        match extension.to_ascii_lowercase().as_str() {
            "docx" => Self::Docx,
            "doc" => Self::Doc,
            "txt" => Self::Txt,
            "pdf" => Self::Pdf,
            "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff" | "gif" | "webp" => Self::Image,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("{path} üzerinde {operation} işlemi tamamlanamadı.")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: CoreError,
    },
    #[error("{path} zaten var. Başka bir ad seçin.")]
    AlreadyExists {
        path: PathBuf,
        #[source]
        source: CoreError,
    },
    #[error("{operation} tamamlandı. {path} ile ilgili geçici kayıt temizlenemedi.")]
    Cleanup {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: CoreError,
    },
    #[error("{path} şu anda erişilemiyor. Ağ bağlantısını kontrol edin.")]
    Unreachable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Bu öğe üzerinde başka bir işlem sürüyor.")]
    Busy { path: PathBuf },
    #[error("{reason}")]
    InvalidInput { reason: &'static str },
    #[error("Geçersiz klasör şablonu. {reason}")]
    InvalidTemplate { reason: &'static str },
    #[error("{path} için çöp kutusu bilgisi okunamadı.")]
    TrashMetadata {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

impl RepoError {
    pub(crate) fn io(operation: &'static str, path: &Path, source: io::Error) -> Self {
        if source.kind() == io::ErrorKind::AlreadyExists {
            return Self::AlreadyExists {
                path: path.to_owned(),
                source: source.into(),
            };
        }
        Self::Io {
            operation,
            path: path.to_owned(),
            source: source.into(),
        }
    }

    fn invalid(reason: &'static str) -> Self {
        Self::InvalidInput { reason }
    }
}

pub fn list_dir(path: &Path) -> Result<Vec<Entry>, RepoError> {
    let mut entries = Vec::new();
    for item in
        fs::read_dir(path).map_err(|error| RepoError::io("klasör listeleme", path, error))?
    {
        let item = item.map_err(|error| RepoError::io("klasör listeleme", path, error))?;
        let name = item.file_name();
        if is_system_name(&name) || name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let item_path = item.path();
        let metadata = match fs::symlink_metadata(&item_path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(RepoError::io("dosya bilgisi okuma", &item_path, error)),
        };
        if is_link(&metadata) || is_hidden(&metadata) || !(metadata.is_dir() || metadata.is_file())
        {
            continue;
        }
        let is_dir = metadata.is_dir();
        entries.push(Entry {
            name: name.to_string_lossy().into_owned(),
            kind: if is_dir {
                FileKind::Other
            } else {
                FileKind::from_path(&item_path)
            },
            modified: metadata
                .modified()
                .map_err(|error| RepoError::io("değiştirilme zamanı okuma", &item_path, error))?,
            path: item_path,
            is_dir,
            size: if is_dir { 0 } else { metadata.len() },
        });
    }
    entries.sort_by_cached_key(|entry| {
        (
            !entry.is_dir,
            turkish_sort_key(&entry.name),
            entry.path.clone(),
        )
    });
    Ok(entries)
}

/// `list_dir` ile aynı ad kuralı: çöp kutusu, kilit, `~$`, kopya ve nokta ile başlayan adlar.
pub(crate) fn is_skipped_name(name: &OsStr) -> bool {
    is_system_name(name) || name.as_encoded_bytes().starts_with(b".")
}

/// `list_dir` ile aynı bilgi kuralı: bağlantı ve gizli/sistem öğeleri atlanır.
pub(crate) fn is_link_or_hidden(metadata: &fs::Metadata) -> bool {
    is_link(metadata) || is_hidden(metadata)
}

#[cfg(windows)]
fn is_hidden(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};

    metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
}

#[cfg(not(windows))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

fn turkish_sort_key(name: &str) -> Vec<(char, u8)> {
    tr_lower(name)
        .chars()
        .map(|letter| match letter {
            'ç' => ('c', 1),
            'ğ' => ('g', 1),
            'ı' => ('i', 0),
            'i' => ('i', 1),
            'ö' => ('o', 1),
            'ş' => ('s', 1),
            'ü' => ('u', 1),
            _ => (letter, 0),
        })
        .collect()
}

pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, RepoError> {
    let name = checked_name(name)?;
    let path = parent.join(name);
    fs::create_dir(&path).map_err(|error| RepoError::io("klasör oluşturma", &path, error))?;
    Ok(path)
}

/// Kaynakları sırayla kopyalar. Hata öncesinde tamamlanan kopyalar hedefte kalır.
pub fn copy_into(sources: &[PathBuf], dest_dir: &Path) -> Result<Vec<PathBuf>, RepoError> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let destination = directory_path(dest_dir)?;
    sources
        .iter()
        .map(|source| {
            let name = filesystem::file_name(source)?;
            let metadata = entry_metadata(source)?;
            let source_path = fs::canonicalize(source)
                .map_err(|error| RepoError::io("kaynak yolu çözme", source, error))?;
            if metadata.is_dir() && destination.starts_with(&source_path) {
                return Err(RepoError::invalid("Klasör kendi içine kopyalanamaz."));
            }

            let staging = tempfile::Builder::new()
                .prefix(".kaje-copy-")
                .tempdir_in(&destination)
                .map_err(|error| RepoError::io("geçici kopya oluşturma", dest_dir, error))?;
            let payload = staging.path().join("payload");
            filesystem::copy_tree(&source_path, &payload, metadata.is_dir())?;
            let copied = move_unique(&payload, &destination, name, metadata.is_dir())?;
            let path = dest_dir.join(copied);
            staging.close().map_err(|source| RepoError::Cleanup {
                operation: "Kopyalama",
                path: path.clone(),
                source: source.into(),
            })?;
            Ok(path)
        })
        .collect()
}

/// Öğe aynı klasörde yeni adını alır. Çakışma halinde mevcut öğe korunur.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, RepoError> {
    let new_name = checked_name(new_name)?;
    let old_name = filesystem::file_name(path)?;
    entry_metadata(path)?;
    let parent = filesystem::parent_dir(path)?;
    let canonical_parent = directory_path(parent)?;
    if old_name != new_name {
        let target = canonical_parent.join(new_name);
        rename_new(&canonical_parent.join(old_name), &target)
            .map_err(|error| RepoError::io("yeniden adlandırma", &target, error))?;
    }
    Ok(parent.join(new_name))
}

/// Zaman aşımı yalnızca beklemeyi bitirir. İşletim sistemi çağrısı bitene kadar işçi sürebilir.
pub fn probe_root(root: &RepoRoot, timeout: Duration) -> Result<(), RepoError> {
    probe_root_with(root, timeout, |path| fs::read_dir(path).map(|_| ()))
}

/// Dosya sistemi yoklaması yerine verilen işlemi çalıştırır.
pub fn probe_root_with(
    root: &RepoRoot,
    timeout: Duration,
    probe: impl FnOnce(&Path) -> io::Result<()> + Send + 'static,
) -> Result<(), RepoError> {
    let unreachable = |source| match root.kind {
        RepoRootKind::Local => RepoError::io("depo erişimini denetleme", &root.path, source),
        RepoRootKind::Network => RepoError::Unreachable {
            path: root.path.clone(),
            source,
        },
    };
    let path = root.path.clone();
    let (result, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("kaje-depo-yoklama".into())
        .spawn(move || {
            // Zaman aşımından sonra alıcı kapanmış olabilir.
            let _ = result.send(probe(&path));
        })
        .map_err(unreachable)?;
    receiver
        .recv_timeout(timeout)
        .map_err(|error| {
            let kind = match error {
                mpsc::RecvTimeoutError::Timeout => io::ErrorKind::TimedOut,
                mpsc::RecvTimeoutError::Disconnected => io::ErrorKind::BrokenPipe,
            };
            unreachable(io::Error::new(kind, error))
        })?
        .map_err(unreachable)
}
