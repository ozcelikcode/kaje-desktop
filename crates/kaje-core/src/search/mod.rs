//! KJ indeksini oluşturur ve anlık arama sağlar.
//!
//! Sıralama yolundan (`extract`, `pipeline`, `session`) bağımsızdır: depodaki
//! dosyalardan KJ'leri çıkarır ([`parse`]), bellekte indeksler ([`index`]) ve
//! depoyu önbellekle tarar ([`scan`]).

pub mod index;
pub mod parse;
pub mod preview;
pub mod scan;

use std::{io, path::PathBuf};

use thiserror::Error;

use crate::error::CoreError;

pub use index::{KjIndex, SearchHit, SourceFile, fold};
pub use parse::{
    KjEntry, MAX_FILE_BYTES, decode_txt, parse_docx_bytes, parse_file, parse_paragraphs,
};
pub use preview::{
    DocumentPreview, PREVIEW_LINE_CHARS, PREVIEW_LINE_LIMIT, PreviewLine, preview_docx_bytes,
    preview_txt_bytes,
};
pub use scan::{CachedFile, DocConverter, IndexCache, ScanOptions, ScanProgress, ScanReport, scan};

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("{path} çok büyük ({size} bayt). Arama için en fazla 20 MiB okunur.")]
    TooLarge { path: PathBuf, size: u64 },
    #[error("{path} okunamadı.")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} Word belgesi olarak okunamadı.")]
    Docx {
        path: PathBuf,
        #[source]
        source: CoreError,
    },
    #[error("{path} aranabilir bir dosya türü değil.")]
    Unsupported { path: PathBuf },
    #[error("Arama önbelleği {path} konumuna kaydedilemedi.")]
    CacheSave {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
