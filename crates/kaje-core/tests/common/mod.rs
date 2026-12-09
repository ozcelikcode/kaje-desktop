//! Golden testlerinin ortak yardımcıları.
#![allow(dead_code)]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use unicode_normalization::UnicodeNormalization;

pub fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

pub fn golden_dir() -> PathBuf {
    crate_dir().join("tests/golden")
}

pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// `samples/word` DOCX dosyaları, NFC dosya adına göre.
pub fn sample_docx_by_nfc_name() -> BTreeMap<String, PathBuf> {
    let mut samples = BTreeMap::new();
    for path in paths(&crate_dir().join("../../samples/word"), "docx") {
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(samples.insert(nfc(name), path).is_none());
    }
    samples
}

/// Örnek golden JSON yolları (`text_cases.json` hariç).
pub fn sample_golden_paths() -> Vec<PathBuf> {
    paths(&golden_dir(), "json")
        .into_iter()
        .filter(|path| path.file_name().unwrap() != "text_cases.json")
        .collect()
}

pub fn paths(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect();
    paths.sort();
    paths
}
