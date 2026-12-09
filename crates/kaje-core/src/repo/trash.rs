//! Köke ait geri alınabilir çöp kutusu.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::{
    RepoError, RepoRoot,
    filesystem::{
        TRASH_DIR, checked_name, directory_path, entry_metadata, file_name, is_link, move_unique,
        relative_components, rename_new, walk_dirs,
    },
};

const META: &str = "meta.json";
const PAYLOAD: &str = "payload";
const PURGING: &str = "purging";
const ITEM_PREFIX: &str = "oge-";
const MAX_META_BYTES: u64 = 64 * 1024;
const MAX_IDENTITY_CHARS: usize = 256;

#[derive(Debug, Clone, Copy)]
pub struct TrashUser<'a> {
    pub name: &'a str,
    pub machine: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Metadata {
    original_path: String,
    deleted_by: String,
    machine: String,
    deleted_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashItem {
    root: PathBuf,
    id: String,
    metadata: Metadata,
    original_path: PathBuf,
    is_dir: bool,
}

impl TrashItem {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn original_path(&self) -> &Path {
        &self.original_path
    }

    pub fn deleted_by(&self) -> &str {
        &self.metadata.deleted_by
    }

    pub fn machine(&self) -> &str {
        &self.metadata.machine
    }

    pub fn deleted_at(&self) -> DateTime<Utc> {
        self.metadata.deleted_at
    }

    pub fn reason(&self) -> Option<&str> {
        self.metadata.reason.as_deref()
    }

    pub fn is_dir(&self) -> bool {
        self.is_dir
    }

    fn directory(&self) -> Result<PathBuf, RepoError> {
        let base = directory_path(&self.root)?;
        walk_dirs(&base, &Path::new(TRASH_DIR).join(&self.id), false)
    }
}

pub fn move_to_trash(
    root: &RepoRoot,
    path: &Path,
    user: &TrashUser<'_>,
) -> Result<TrashItem, RepoError> {
    let base = directory_path(&root.path)?;
    let relative = path
        .strip_prefix(&root.path)
        .or_else(|_| path.strip_prefix(&base))
        .unwrap_or(path);
    let original_path = portable_path(relative)?;
    let name = file_name(relative)?;
    let relative_parent = relative.parent().unwrap_or(Path::new(""));
    let source_parent = walk_dirs(&base, relative_parent, false)?;
    let source = source_parent.join(name);
    let is_dir = entry_metadata(&source)?.is_dir();
    let metadata = Metadata {
        original_path,
        deleted_by: identity(user.name)?,
        machine: identity(user.machine)?,
        deleted_at: Utc::now(),
        reason: None,
    };

    let trash = walk_dirs(&base, Path::new(TRASH_DIR), true)?;
    let item_dir = tempfile::Builder::new()
        .prefix(ITEM_PREFIX)
        .tempdir_in(&trash)
        .map_err(|error| RepoError::io("çöp kutusunda öğe oluşturma", &trash, error))?;
    let id = file_name(item_dir.path())?.to_string_lossy().into_owned();
    write_metadata(item_dir.path(), &metadata)?;
    // Taşıma ağda tamamlandığı halde yanıt kaybolabilir. Bu noktadan sonra
    // geçici klasörün otomatik silinmesi, tek kopyayı da silebilir.
    let item_dir = item_dir.keep();
    rename_new(&source, &item_dir.join(PAYLOAD))
        .map_err(|error| RepoError::io("çöp kutusuna taşıma", path, error))?;
    Ok(TrashItem {
        root: root.path.clone(),
        id,
        metadata,
        original_path: relative.to_owned(),
        is_dir,
    })
}

/// Özgün dosyayı koruyarak çöp kutusuna geri yüklenebilir bir yedek koyar.
pub fn copy_to_trash(
    root: &RepoRoot,
    path: &Path,
    user: TrashUser<'_>,
    reason: &str,
) -> Result<TrashItem, RepoError> {
    let base = directory_path(&root.path)?;
    let relative = path
        .strip_prefix(&root.path)
        .or_else(|_| path.strip_prefix(&base))
        .unwrap_or(path);
    let original_path = portable_path(relative)?;
    let parent = walk_dirs(&base, relative.parent().unwrap_or(Path::new("")), false)?;
    let source = parent.join(file_name(relative)?);
    if !entry_metadata(&source)?.is_file() {
        return Err(RepoError::invalid("Yedeklemek için bir dosya seçin."));
    }
    if reason.chars().take(MAX_META_BYTES as usize + 1).count() > MAX_META_BYTES as usize {
        return Err(RepoError::invalid(
            "Çöp kutusu kaydı 64 KiB sınırını aşıyor.",
        ));
    }
    let metadata = Metadata {
        original_path,
        deleted_by: identity(user.name)?,
        machine: identity(user.machine)?,
        deleted_at: Utc::now(),
        reason: Some(reason.to_owned()),
    };
    let trash = walk_dirs(&base, Path::new(TRASH_DIR), true)?;
    let item_dir = tempfile::Builder::new()
        .prefix(ITEM_PREFIX)
        .tempdir_in(&trash)
        .map_err(|error| RepoError::io("çöp kutusunda öğe oluşturma", &trash, error))?;
    let id = file_name(item_dir.path())?.to_string_lossy().into_owned();
    write_metadata(item_dir.path(), &metadata)?;
    let staged = item_dir.path().join("backup.tmp");
    (|| {
        let mut input = File::open(&source)?;
        let mut output = File::create_new(&staged)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()
    })()
    .map_err(|error| RepoError::io("çöp kutusuna yedekleme", path, error))?;
    // Liste, yalnız tam olarak kopyalanmış ve metadata'sı bulunan payload'ı görür.
    rename_new(&staged, &item_dir.path().join(PAYLOAD))
        .map_err(|error| RepoError::io("çöp kutusu yedeğini yayımlama", path, error))?;
    let _ = item_dir.keep();
    Ok(TrashItem {
        root: root.path.clone(),
        id,
        metadata,
        original_path: relative.to_owned(),
        is_dir: false,
    })
}

pub fn list_trash(root: &RepoRoot) -> Result<Vec<TrashItem>, RepoError> {
    let trash = directory_path(&root.path)?.join(TRASH_DIR);
    let Some(metadata) = existing_metadata(&trash)? else {
        return Ok(Vec::new());
    };
    if !metadata.is_dir() || is_link(&metadata) {
        return Err(RepoError::invalid(
            "Çöp kutusu normal bir klasör olmalıdır.",
        ));
    }

    let mut items = Vec::new();
    for entry in fs::read_dir(&trash)
        .map_err(|error| RepoError::io("çöp kutusunu listeleme", &trash, error))?
    {
        let entry =
            entry.map_err(|error| RepoError::io("çöp kutusunu listeleme", &trash, error))?;
        let id = entry.file_name();
        let Some(id) = id.to_str().filter(|id| id.starts_with(ITEM_PREFIX)) else {
            continue;
        };
        let path = entry.path();
        let Some(item_type) = existing_metadata(&path)? else {
            continue;
        };
        if !item_type.is_dir() || is_link(&item_type) {
            return Err(RepoError::invalid(
                "Çöp kutusu öğesi normal bir klasör olmalıdır.",
            ));
        }
        let payload = path.join(PAYLOAD);
        let Some(payload_type) = existing_metadata(&payload)? else {
            continue;
        };
        if is_link(&payload_type) || !(payload_type.is_file() || payload_type.is_dir()) {
            return Err(RepoError::invalid(
                "Çöp kutusu yalnızca normal dosya ve klasör içerebilir.",
            ));
        }
        let meta_path = path.join(META);
        let Some(metadata) = read_metadata(&meta_path)? else {
            if existing_metadata(&payload)?.is_none() {
                continue;
            }
            return Err(RepoError::io(
                "çöp kutusu bilgisini okuma",
                &meta_path,
                io::ErrorKind::NotFound.into(),
            ));
        };
        items.push(TrashItem {
            root: root.path.clone(),
            id: id.to_owned(),
            original_path: parse_original_path(&metadata.original_path)?,
            metadata,
            is_dir: payload_type.is_dir(),
        });
    }
    items.sort_unstable_by(|a, b| b.deleted_at().cmp(&a.deleted_at()).then(a.id.cmp(&b.id)));
    Ok(items)
}

pub fn restore(item: &TrashItem) -> Result<PathBuf, RepoError> {
    let directory = item.directory()?;
    let source = directory.join(PAYLOAD);
    let metadata = entry_metadata(&source)?;
    let relative_parent = item.original_path.parent().unwrap_or(Path::new(""));
    let base = directory_path(&item.root)?;
    let parent = walk_dirs(&base, relative_parent, true)?;
    let name = file_name(&item.original_path)?;
    let restored = move_unique(&source, &parent, name, metadata.is_dir())?;
    let path = item.root.join(relative_parent).join(restored);
    remove_record(&directory).map_err(|source| RepoError::Cleanup {
        operation: "Geri yükleme",
        path: path.clone(),
        source: source.into(),
    })?;
    Ok(path)
}

pub fn purge(item: &TrashItem) -> Result<(), RepoError> {
    let directory = item.directory()?;
    let source = directory.join(PAYLOAD);
    let purging = directory.join(PURGING);
    let metadata = entry_metadata(&source)?;
    // Geri yükleme ve diğer silme işlemleri aynı kaynak adına yarışır.
    // Taşımayı kazanan işlem dosya ya da klasörün tek sahibi olur.
    rename_new(&source, &purging)
        .map_err(|error| RepoError::io("çöp kutusundan kalıcı silme", &source, error))?;
    let removed = if metadata.is_dir() {
        fs::remove_dir_all(&purging)
    } else {
        fs::remove_file(&purging)
    };
    if let Err(error) = removed {
        // Silme yarıda kalırsa kalan içeriği tekrar listelenebilir yap.
        let detail = match rename_new(&purging, &source) {
            Ok(()) => error,
            Err(recovery) => io::Error::new(
                error.kind(),
                format!("{error}. Kalan öğe çöp kutusuna geri taşınamadı: {recovery}"),
            ),
        };
        return Err(RepoError::io(
            "çöp kutusundan kalıcı silme",
            &purging,
            detail,
        ));
    }
    remove_record(&directory).map_err(|source| RepoError::Cleanup {
        operation: "Kalıcı silme",
        path: directory,
        source: source.into(),
    })
}

/// UTC silinme zamanı belirtilen süreden eski olan kök kayıtlarını siler.
pub fn purge_older_than(root: &RepoRoot, days: u32) -> Result<usize, RepoError> {
    let cutoff = TimeDelta::try_days(i64::from(days))
        .and_then(|delta| Utc::now().checked_sub_signed(delta))
        .ok_or_else(|| RepoError::invalid("Çöp kutusu saklama süresi geçersiz."))?;
    let mut removed = 0;
    for item in list_trash(root)? {
        if item.deleted_at() < cutoff {
            purge(&item)?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn existing_metadata(path: &Path) -> Result<Option<fs::Metadata>, RepoError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(RepoError::io("çöp kutusu bilgilerini okuma", path, error)),
    }
}

fn identity(value: &str) -> Result<String, RepoError> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().take(MAX_IDENTITY_CHARS + 1).count() > MAX_IDENTITY_CHARS
        || value.chars().any(char::is_control)
    {
        return Err(RepoError::invalid(
            "Çöp kutusu için kullanıcı veya makine adı geçersiz.",
        ));
    }
    Ok(value.to_owned())
}

fn portable_path(path: &Path) -> Result<String, RepoError> {
    let mut components = Vec::new();
    for part in relative_components(path)? {
        let part = part
            .to_str()
            .ok_or_else(|| RepoError::invalid("Dosya yolu Unicode olmalıdır."))?;
        checked_name(part)?;
        components.push(part);
    }
    if components.is_empty() {
        return Err(RepoError::invalid("Depo kökü çöp kutusuna taşınamaz."));
    }
    Ok(components.join("/"))
}

fn parse_original_path(path: &str) -> Result<PathBuf, RepoError> {
    let mut result = PathBuf::new();
    for name in path.split('/') {
        result.push(checked_name(name)?);
    }
    Ok(result)
}

fn write_metadata(directory: &Path, metadata: &Metadata) -> Result<(), RepoError> {
    let path = directory.join(META);
    let bytes = serde_json::to_vec(metadata).map_err(|source| RepoError::TrashMetadata {
        path: path.clone(),
        source,
    })?;
    if bytes.len() as u64 > MAX_META_BYTES {
        return Err(RepoError::invalid(
            "Çöp kutusu kaydı 64 KiB sınırını aşıyor.",
        ));
    }
    let mut file = File::create_new(&path)
        .map_err(|error| RepoError::io("çöp kutusu bilgisi oluşturma", &path, error))?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| RepoError::io("çöp kutusu bilgisini yazma", &path, error))
}

fn read_metadata(path: &Path) -> Result<Option<Metadata>, RepoError> {
    let Some(metadata) = existing_metadata(path)? else {
        return Ok(None);
    };
    if !metadata.is_file() || is_link(&metadata) {
        return Err(RepoError::invalid(
            "Çöp kutusu bilgisi normal bir dosya olmalıdır.",
        ));
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(RepoError::io("çöp kutusu bilgisini açma", path, error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_META_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| RepoError::io("çöp kutusu bilgisini okuma", path, error))?;
    if bytes.len() as u64 > MAX_META_BYTES {
        return Err(RepoError::invalid(
            "Çöp kutusu kaydı 64 KiB sınırını aşıyor.",
        ));
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|source| RepoError::TrashMetadata {
            path: path.to_owned(),
            source,
        })
}

fn remove_record(directory: &Path) -> io::Result<()> {
    fs::remove_file(directory.join(META)).and_then(|()| fs::remove_dir(directory))
}
