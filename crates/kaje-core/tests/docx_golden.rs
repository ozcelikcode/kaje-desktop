use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use kaje_core::docx::{ParagraphKind, read_docx_file};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

#[test]
fn seven_documents_match_mammoth() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let samples_dir = crate_dir.join("../../samples/word");
    let golden_dir = crate_dir.join("tests/golden");
    let mut samples = BTreeMap::new();
    for path in paths(&samples_dir, "docx") {
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(
            samples
                .insert(name.nfc().collect::<String>(), path)
                .is_none()
        );
    }
    assert_eq!(samples.len(), 7);

    let mut differences = Vec::new();
    for golden_path in paths(&golden_dir, "json") {
        let golden: Value =
            serde_json::from_str(&fs::read_to_string(&golden_path).unwrap()).unwrap();
        if golden_path.file_name().unwrap() == "text_cases.json" {
            continue;
        }

        let source = golden["source_file"].as_str().unwrap();
        let path = samples.remove(&source.nfc().collect::<String>()).unwrap();
        let expected = golden
            .get("ranking_mammoth_lines")
            .unwrap_or(&golden["mammoth_lines"])
            .as_array()
            .unwrap();
        let document = match read_docx_file(&path) {
            Ok(document) => document,
            Err(error) => {
                differences.push(format!("{source}: {error}"));
                continue;
            }
        };

        let before = differences.len();
        for (index, (paragraph, line)) in document.paragraphs.iter().zip(expected).enumerate() {
            let tag = match paragraph.kind {
                ParagraphKind::Heading(level) => format!("h{level}"),
                ParagraphKind::ListItem { .. } => "li".into(),
                ParagraphKind::Normal | ParagraphKind::TableCell => "p".into(),
            };
            let actual = (
                tag.as_str(),
                paragraph.text.as_str(),
                paragraph.has_bold_run,
            );
            let expected = (
                line["tag"].as_str().unwrap(),
                line["text"].as_str().unwrap(),
                line["has_strong"].as_bool().unwrap(),
            );
            if actual != expected {
                differences.push(format!(
                    "{source}, satır {}: beklenen {expected:?}, okunan {actual:?}",
                    index + 1
                ));
            }
        }

        let actual_count = document.paragraphs.len();
        let expected_count = expected.len();
        let count_difference = actual_count.abs_diff(expected_count);
        let difference_count = differences.len() - before + count_difference;
        if count_difference > 0 {
            differences.push(format!(
                "{source}, satır {} ve sonrası: beklenen {expected_count} satır, okunan {actual_count} satır",
                actual_count.min(expected_count) + 1
            ));
        }
        println!("{source}: {actual_count}/{expected_count} satır, {difference_count} fark");
    }

    assert!(samples.is_empty(), "Karşılığı eksik örnekler: {samples:?}");
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

fn paths(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect();
    paths.sort();
    paths
}
