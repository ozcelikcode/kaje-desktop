//! Arama indeksinin önbellek + tarama döngüsü (arayüzden bağımsız, arka planda çalışır).

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{SystemTime, UNIX_EPOCH},
};

use kaje_core::{
    repo::RepoRoot,
    search::{DocConverter, IndexCache, KjIndex, ScanOptions, ScanProgress, ScanReport, scan},
};
use kaje_platform::convert_doc_to_docx;

use crate::actions::log_failure;

pub(super) const CACHE_FILE: &str = "kj-index.json";
const DOC_CACHE_DIR: &str = "doc-cache";

pub(super) struct Engine {
    pub roots: Vec<RepoRoot>,
    cache: IndexCache,
    cache_path: Option<PathBuf>,
    converter: Option<WordConverter>,
}

pub(super) struct Loaded {
    pub index: KjIndex,
    pub files: usize,
    pub saved_at: Option<SystemTime>,
    pub warning: Option<String>,
}

pub(super) struct Scanned {
    pub index: KjIndex,
    pub files: usize,
    pub report: ScanReport,
    pub warnings: Vec<String>,
}

impl Engine {
    /// `cache_dir` yoksa önbellek ve `.doc` dönüştürme kapalıdır.
    pub fn new(roots: Vec<RepoRoot>, cache_dir: Option<PathBuf>) -> Self {
        Self {
            roots,
            cache: IndexCache::default(),
            cache_path: cache_dir.as_ref().map(|dir| dir.join(CACHE_FILE)),
            converter: cache_dir.map(|dir| WordConverter {
                dir: dir.join(DOC_CACHE_DIR),
            }),
        }
    }

    pub fn load(&mut self) -> Loaded {
        let Some(path) = &self.cache_path else {
            return Loaded {
                index: KjIndex::new(),
                files: 0,
                saved_at: None,
                warning: None,
            };
        };
        let (cache, warning) = IndexCache::load(path);
        if let Some(warning) = &warning {
            log_failure(&format!("Arama önbelleği: {warning}"));
        }
        self.cache = cache;
        Loaded {
            index: KjIndex::from_cache(&self.cache),
            files: self.cache.len(),
            saved_at: fs::metadata(path)
                .and_then(|meta| meta.modified())
                .ok()
                .filter(|_| !self.cache.is_empty()),
            warning,
        }
    }

    pub fn scan(&mut self, progress: &dyn Fn(ScanProgress), cancel: &AtomicBool) -> Scanned {
        let opts = ScanOptions {
            doc_converter: self
                .converter
                .as_ref()
                .map(|converter| converter as &dyn DocConverter),
        };
        // Windows UNC paths are kept in settings on macOS. They must never
        // be looked up as paths relative to the working directory.
        let (native, unsupported): (Vec<_>, Vec<_>) = self
            .roots
            .iter()
            .cloned()
            .partition(|root| root.path.is_absolute());
        let mut report = scan(&native, &mut self.cache, &opts, progress, cancel);
        report.unreachable.extend(unsupported.iter().map(|root| {
            format!(
                "{} ({}): Windows ağ yolu bu sistemde açılamıyor.",
                root.label,
                root.path.display()
            )
        }));
        for (path, reason) in &report.skipped {
            log_failure(&format!("Arama taraması: {} — {reason}", path.display()));
        }
        for root in &report.unreachable {
            log_failure(&format!("Arama taraması erişilemeyen kök: {root}"));
        }
        let mut warnings = Vec::new();
        if let Some(path) = &self.cache_path {
            let saved = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .map_err(|error| format!("{error:?}"))
                .and_then(|()| self.cache.save(path).map_err(|error| format!("{error:?}")));
            if let Err(error) = saved {
                log_failure(&format!("Arama önbelleği kaydedilemedi: {error}"));
                warnings.push(
                    "Arama önbelleği kaydedilemedi; sonraki açılışta depo yeniden taranacak."
                        .to_owned(),
                );
            }
        }
        Scanned {
            index: KjIndex::from_cache(&self.cache),
            files: self.cache.len(),
            report,
            warnings,
        }
    }
}

/// `.doc` dosyalarını Word ile `doc-cache/<yol özeti>-<sürüm özeti>.docx`'e çevirir.
/// Aynı yol, boyut ve değişiklik zamanı için var olan dönüşüm yeniden kullanılır.
pub(super) struct WordConverter {
    pub dir: PathBuf,
}

impl WordConverter {
    pub fn target(&self, src: &Path, size: u64, modified: SystemTime) -> PathBuf {
        let path_hash = fnv1a(src.as_os_str().as_encoded_bytes());
        let nanos = modified
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let mut version = size.to_le_bytes().to_vec();
        version.extend_from_slice(&nanos.to_le_bytes());
        self.dir
            .join(format!("{path_hash:016x}-{:016x}.docx", fnv1a(&version)))
    }

    fn remove_stale(&self, keep: &Path) -> io::Result<()> {
        let Some(prefix) = keep
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.split_once('-'))
            .map(|(prefix, _)| format!("{prefix}-"))
        else {
            return Ok(());
        };
        for item in fs::read_dir(&self.dir)? {
            let item = item?;
            let name = item.file_name();
            if name.to_string_lossy().starts_with(&prefix) && item.path() != keep {
                fs::remove_file(item.path())?;
            }
        }
        Ok(())
    }
}

impl DocConverter for WordConverter {
    fn convert(&self, src: &Path) -> Result<PathBuf, String> {
        let meta =
            fs::metadata(src).map_err(|error| format!("Dosya bilgisi okunamadı: {error}"))?;
        let modified = meta
            .modified()
            .map_err(|error| format!("Değiştirilme zamanı okunamadı: {error}"))?;
        let target = self.target(src, meta.len(), modified);
        if target.is_file() {
            return Ok(target);
        }
        fs::create_dir_all(&self.dir)
            .map_err(|error| format!("Dönüştürme klasörü oluşturulamadı: {error}"))?;
        if let Err(error) = self.remove_stale(&target) {
            log_failure(&format!("Eski .doc dönüşümleri silinemedi: {error:?}"));
        }
        convert_doc_to_docx(src, &target).map_err(|error| {
            log_failure(&format!(
                "Arama .doc dönüştürme {}: {error:?}",
                src.display()
            ));
            format!("Word ile dönüştürülemedi. {error}")
        })?;
        Ok(target)
    }
}

/// Kararlı 64 bit FNV-1a (araç zinciri sürümünden bağımsız dosya adı için).
pub(super) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
