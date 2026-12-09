//! `text_cases.json` altın vakaları: legacy `kaje.js` çıktılarıyla birebir karşılaştırma.

use std::path::Path;

use kaje_core::text::{normalize_text, split_kj, tokenize_for_match};
use serde_json::Value;

fn field<'a>(case: &'a Value, key: &str) -> &'a str {
    case[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` metin değil: {case}"))
}

#[test]
fn text_golden_tum_vakalar() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join("text_cases.json");
    let raw = std::fs::read_to_string(&path).expect("text_cases.json okunamadı");
    let doc: Value = serde_json::from_str(&raw).expect("text_cases.json geçersiz JSON");
    let cases = doc["cases"].as_array().expect("`cases` dizisi yok");
    assert!(!cases.is_empty(), "altın vaka yok");

    let mut failures = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let input = field(case, "input");

        let want_norm = field(case, "normalizeText");
        let got_norm = normalize_text(input);
        if got_norm != want_norm {
            failures.push(format!(
                "#{i} normalizeText {input:?}: {got_norm:?} != {want_norm:?}"
            ));
        }

        let want_tokens: Vec<&str> = case["tokenizeForMatch"]
            .as_array()
            .expect("`tokenizeForMatch` dizi değil")
            .iter()
            .map(|t| t.as_str().expect("token metin değil"))
            .collect();
        let got_tokens = tokenize_for_match(input);
        if got_tokens != want_tokens {
            failures.push(format!(
                "#{i} tokenizeForMatch {input:?}: {got_tokens:?} != {want_tokens:?}"
            ));
        }

        let split = &case["splitKJ"];
        let want_split = (field(split, "upper"), field(split, "lower"));
        let (got_upper, got_lower) = split_kj(input);
        if (got_upper.as_str(), got_lower.as_str()) != want_split {
            failures.push(format!(
                "#{i} splitKJ {input:?}: ({got_upper:?}, {got_lower:?}) != {want_split:?}"
            ));
        }
    }

    println!("text_golden: {} vaka karşılaştırıldı", cases.len());
    assert!(
        failures.is_empty(),
        "{} fark / {} vaka:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
