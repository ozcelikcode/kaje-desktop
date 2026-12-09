//! `extract` çıktısının legacy harness golden'larıyla birebir karşılaştırması.
mod common;

use std::{collections::BTreeSet, fs};

use common::{nfc, sample_docx_by_nfc_name, sample_golden_paths};
use kaje_core::{
    docx::{Document, read_docx_file},
    extract::{ExtractResult, extract_blocks, extract_many},
};
use serde_json::{Value, json};

const NO_HEADLINE: &str = "Başlık bulunamadı";

fn actual_json(result: &ExtractResult) -> (Value, Value, Value) {
    let blocks = result
        .blocks
        .iter()
        .map(|b| {
            json!({
                "headline": b.headline,
                "matchHeadline": b.match_headline,
                "kjBlock": b.kj_lines,
                "source": nfc(&b.source),
            })
        })
        .collect();
    let warnings = result
        .empty_kj_warnings
        .iter()
        .map(|w| {
            json!({
                "headline": w.headline.as_deref().unwrap_or(NO_HEADLINE),
                "kjText": w.kj_text,
                "source": nfc(&w.source),
            })
        })
        .collect();
    (
        Value::Array(blocks),
        Value::Array(warnings),
        json!(result.empty_alt_indices),
    )
}

fn nfc_sources(value: &Value) -> Value {
    let mut value = value.clone();
    for item in value.as_array_mut().unwrap() {
        let source = nfc(item["source"].as_str().unwrap());
        item["source"] = Value::String(source);
    }
    value
}

fn diff_list(label: &str, expected: &Value, actual: &Value, out: &mut Vec<String>) {
    let (e, a) = (expected.as_array().unwrap(), actual.as_array().unwrap());
    if e.len() != a.len() {
        out.push(format!(
            "{label}: beklenen {} öğe, çıkan {}",
            e.len(),
            a.len()
        ));
    }
    for (index, (e, a)) in e.iter().zip(a).enumerate() {
        if e != a {
            out.push(format!("{label}[{index}]: beklenen {e}, çıkan {a}"));
        }
    }
}

#[test]
fn seven_samples_match_legacy_extract() {
    let mut samples = sample_docx_by_nfc_name();
    assert_eq!(samples.len(), 7);
    let mut news_files = BTreeSet::new();
    let mut differences = Vec::new();

    for golden_path in sample_golden_paths() {
        let golden: Value =
            serde_json::from_str(&fs::read_to_string(&golden_path).unwrap()).unwrap();
        let news_file = nfc(golden["news_file"].as_str().unwrap());
        news_files.insert(news_file.clone());
        let path = &samples[&news_file];
        let source = path.file_name().unwrap().to_str().unwrap();
        let document = read_docx_file(path).unwrap();
        let result = extract_blocks(&document, source);
        let (blocks, warnings, empty_alt) = actual_json(&result);

        let label = golden_path.file_name().unwrap().to_string_lossy();
        let before = differences.len();
        diff_list(
            &format!("{label} blocks"),
            &nfc_sources(&golden["blocks"]),
            &blocks,
            &mut differences,
        );
        diff_list(
            &format!("{label} empty_kj_warnings"),
            &nfc_sources(&golden["empty_kj_warnings"]),
            &warnings,
            &mut differences,
        );
        if golden["empty_alt_indices"] != empty_alt {
            differences.push(format!(
                "{label} empty_alt_indices: beklenen {}, çıkan {empty_alt}",
                golden["empty_alt_indices"]
            ));
        }
        let kj_count: usize = result.blocks.iter().map(|b| b.kj_lines.len()).sum();
        println!(
            "{label} ({news_file}): {} blok, {kj_count} KJ, {} boş KJ uyarısı, {} boş-alt blok, {} fark",
            result.blocks.len(),
            result.empty_kj_warnings.len(),
            result.empty_alt_indices.len(),
            differences.len() - before
        );
    }

    // Sıralama DOCX'inin extract golden'ı yok; `KJ` önekli satır içermediği için blok çıkmamalı.
    for (name, path) in &samples {
        if news_files.contains(name) {
            continue;
        }
        let result = extract_blocks(&read_docx_file(path).unwrap(), name);
        println!("{name} (golden yok): {} blok", result.blocks.len());
        assert!(result.blocks.is_empty(), "{name}: {:?}", result.blocks);
        assert!(result.empty_kj_warnings.is_empty());
    }
    samples.retain(|name, _| !news_files.contains(name));
    assert_eq!(samples.len(), 1, "golden'sız örnek sayısı: {samples:?}");

    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn extract_many_keeps_selection_order() {
    let samples = sample_docx_by_nfc_name();
    let docs: Vec<(String, Document)> = samples
        .iter()
        .rev()
        .map(|(name, path)| (name.clone(), read_docx_file(path).unwrap()))
        .collect();

    let combined = extract_many(&docs);
    let mut expected = Vec::new();
    for (name, doc) in &docs {
        expected.extend(extract_blocks(doc, name).blocks);
    }
    assert!(!expected.is_empty());
    assert_eq!(combined.blocks, expected);
}
