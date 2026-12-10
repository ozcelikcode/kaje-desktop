//! Depo köklerini tarar; değişmeyen dosyaları önbellekten alır.

use std::{
    collections::BTreeMap,
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::{
    SearchError,
    parse::{KjEntry, parse_file},
};
use crate::repo::{FileKind, RepoRoot, is_link_or_hidden, is_skipped_name};

/// 2 (029): DOCX satır içi satır sonu ve genişletilmiş KJ öneki; eski kayıtlar yeniden okunur.
const CACHE_VERSION: u32 = 2;
const MAX_DEPTH: usize = 32;

/// `.doc` dosyasını `.docx`'e çevirir (ör. platform katmanında Word otomasyonu).
/// Dönen yol dönüştürücüye aittir; çekirdek yalnız okur.
pub trait DocConverter {
    fn convert(&self, src: &Path) -> Result<PathBuf, String>;
}

#[derive(Default, Clone, Copy)]
pub struct ScanOptions<'a> {
    pub doc_converter: Option<&'a dyn DocConverter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanProgress {
    pub done: usize,
    pub total: usize,
    pub current: PathBuf,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ScanReport {
    /// İndekste kaydı olan dosya sayısı (önbellekten gelenler dahil).
    pub files: usize,
    pub entries: usize,
    /// Bu taramada erişilebilir köklerde bulunan aranabilir dosya (`.docx`, `.txt`, `.doc`) sayısı.
    pub found_files: usize,
    /// İndekste olup içinde hiç KJ bulunamayan dosya sayısı.
    pub files_without_kj: usize,
    /// Bu taramada yeniden okunan (önbellekte güncel olmayan) dosya sayısı.
    pub parsed: usize,
    pub skipped: Vec<(PathBuf, String)>,
    pub unreachable: Vec<String>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    pub root_label: String,
    pub entries: Vec<KjEntry>,
}

/// Dosya yolu → (boyut, değiştirilme zamanı, KJ kayıtları).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IndexCache {
    files: BTreeMap<PathBuf, CachedFile>,
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    files: Vec<CachedFile>,
}

impl IndexCache {
    /// Önbelleği okur. Dosya yoksa boş döner; bozuk ya da eski sürümse boş önbellek
    /// ve kullanıcıya gösterilecek uyarı döner.
    pub fn load(path: &Path) -> (Self, Option<String>) {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(error) => {
                return (
                    Self::default(),
                    Some(format!(
                        "Arama önbelleği okunamadı ({error}); depo baştan taranacak."
                    )),
                );
            }
        };
        match serde_json::from_slice::<CacheFile>(&bytes) {
            Ok(file) if file.version == CACHE_VERSION => {
                let files = file
                    .files
                    .into_iter()
                    .map(|file| (file.path.clone(), file))
                    .collect();
                (Self { files }, None)
            }
            Ok(_) => (
                Self::default(),
                Some("Arama önbelleği eski sürümde; depo baştan taranacak.".to_owned()),
            ),
            Err(error) => (
                Self::default(),
                Some(format!(
                    "Arama önbelleği bozuk ({error}); depo baştan taranacak."
                )),
            ),
        }
    }

    /// Önbelleği geçici dosyaya yazıp yerine taşır.
    pub fn save(&self, path: &Path) -> Result<(), SearchError> {
        let save_error = |source: io::Error| SearchError::CacheSave {
            path: path.to_owned(),
            source,
        };
        let file = CacheFile {
            version: CACHE_VERSION,
            files: self.files.values().cloned().collect(),
        };
        let bytes =
            serde_json::to_vec(&file).map_err(|error| save_error(io::Error::other(error)))?;
        let dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = NamedTempFile::new_in(dir).map_err(save_error)?;
        temp.write_all(&bytes).map_err(save_error)?;
        temp.as_file().sync_all().map_err(save_error)?;
        crate::fs_retry::persist(temp, path).map_err(save_error)?;
        Ok(())
    }

    pub fn files(&self) -> impl Iterator<Item = &CachedFile> {
        self.files.values()
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

struct Candidate {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
    root_label: String,
    kind: FileKind,
}

/// Kökleri özyinelemeli tarar (bağlantılar izlenmez, derinlik ≤ 32, depo gizleme
/// kuralları geçerli) ve önbelleği günceller. Değişmeyen dosya yeniden okunmaz,
/// silinen dosya önbellekten düşer. Erişilemeyen kökün eski kayıtları korunur.
/// İptalde o ana kadar okunanlar eklenir, hiçbir kayıt silinmez.
pub fn scan(
    roots: &[RepoRoot],
    cache: &mut IndexCache,
    opts: &ScanOptions,
    progress: &dyn Fn(ScanProgress),
    cancel: &AtomicBool,
) -> ScanReport {
    let mut report = ScanReport::default();
    let mut candidates: BTreeMap<PathBuf, Candidate> = BTreeMap::new();
    let mut unreachable_roots: Vec<&Path> = Vec::new();

    for root in roots {
        if let Err(error) = fs::metadata(&root.path).and_then(|metadata| {
            if metadata.is_dir() {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::NotADirectory, "klasör değil"))
            }
        }) {
            report
                .unreachable
                .push(format!("{} ({}): {error}", root.label, root.path.display()));
            unreachable_roots.push(&root.path);
            continue;
        }
        walk(root, &mut candidates, &mut report.skipped, cancel);
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
    }

    let mut fresh: BTreeMap<PathBuf, CachedFile> = BTreeMap::new();
    let total = candidates.len();
    report.found_files = total;
    if !report.cancelled {
        for (done, candidate) in candidates.into_values().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break;
            }
            let current = candidate.path.clone();
            match cache.files.get(&candidate.path) {
                Some(cached)
                    if cached.size == candidate.size && cached.modified == candidate.modified =>
                {
                    let mut cached = cached.clone();
                    cached.root_label = candidate.root_label;
                    fresh.insert(candidate.path, cached);
                }
                _ => {
                    report.parsed += 1;
                    match read_entries(&candidate, opts) {
                        Ok(entries) => {
                            fresh.insert(
                                candidate.path.clone(),
                                CachedFile {
                                    path: candidate.path,
                                    size: candidate.size,
                                    modified: candidate.modified,
                                    root_label: candidate.root_label,
                                    entries,
                                },
                            );
                        }
                        Err(message) => report.skipped.push((candidate.path, message)),
                    }
                }
            }
            progress(ScanProgress {
                done: done + 1,
                total,
                current,
            });
        }
    }

    if report.cancelled {
        cache.files.extend(fresh);
    } else {
        for (path, file) in std::mem::take(&mut cache.files) {
            if unreachable_roots.iter().any(|root| path.starts_with(root)) {
                fresh.entry(path).or_insert(file);
            }
        }
        cache.files = fresh;
    }
    report.files = cache.files.len();
    report.entries = cache.files.values().map(|file| file.entries.len()).sum();
    report.files_without_kj = cache
        .files
        .values()
        .filter(|file| file.entries.is_empty())
        .count();
    report
}

fn read_entries(candidate: &Candidate, opts: &ScanOptions) -> Result<Vec<KjEntry>, String> {
    match candidate.kind {
        FileKind::Doc => {
            let converter = opts.doc_converter.ok_or_else(|| {
                "Word dönüştürücüsü yok; .doc dosyası dönüştürülemedi.".to_owned()
            })?;
            let converted = converter
                .convert(&candidate.path)
                .map_err(|error| format!(".doc dosyası dönüştürülemedi: {error}"))?;
            parse_file(&converted, FileKind::Docx).map_err(|error| error.to_string())
        }
        kind => parse_file(&candidate.path, kind).map_err(|error| error.to_string()),
    }
}

fn walk(
    root: &RepoRoot,
    candidates: &mut BTreeMap<PathBuf, Candidate>,
    skipped: &mut Vec<(PathBuf, String)>,
    cancel: &AtomicBool,
) {
    let mut stack = vec![(root.path.clone(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let items = match fs::read_dir(&dir) {
            Ok(items) => items,
            Err(error) => {
                skipped.push((dir, format!("Klasör okunamadı: {error}")));
                continue;
            }
        };
        for item in items {
            let item = match item {
                Ok(item) => item,
                Err(error) => {
                    skipped.push((dir.clone(), format!("Klasör okunamadı: {error}")));
                    continue;
                }
            };
            if is_skipped_name(&item.file_name()) {
                continue;
            }
            let path = item.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    skipped.push((path, format!("Dosya bilgisi okunamadı: {error}")));
                    continue;
                }
            };
            if is_link_or_hidden(&metadata) {
                continue;
            }
            if metadata.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                } else {
                    skipped.push((path, "Klasör derinliği 32 düzeyi aşıyor.".to_owned()));
                }
                continue;
            }
            let kind = FileKind::from_path(&path);
            if !metadata.is_file()
                || !matches!(kind, FileKind::Docx | FileKind::Txt | FileKind::Doc)
            {
                continue;
            }
            let modified = match metadata.modified() {
                Ok(modified) => modified,
                Err(error) => {
                    skipped.push((path, format!("Değiştirilme zamanı okunamadı: {error}")));
                    continue;
                }
            };
            candidates.entry(path.clone()).or_insert(Candidate {
                path,
                size: metadata.len(),
                modified,
                root_label: root.label.clone(),
                kind,
            });
        }
    }
}
