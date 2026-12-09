//! 04 Şubat haber + sıralama çiftinin uçtan uca XML golden karşılaştırması.
mod common;

use common::{crate_dir, nfc, sample_docx_by_nfc_name};
use kaje_core::{
    docx::read_docx_file,
    pipeline::build_bulletin,
    ranking::MatchQuality,
    text::tr_upper,
    xml::{TagCase, XmlHeader, render},
};
use serde_json::Value;

fn header(golden: &Value) -> XmlHeader {
    let h = &golden["xml"]["header"];
    XmlHeader {
        id: "00007".to_owned(),
        date: h["date"].as_str().unwrap().to_owned(),
        type_: h["type"].as_str().unwrap().to_owned(),
        bulletin_time: h["bulletin"].as_str().unwrap().to_owned(),
        tag_case: TagCase::Lower,
    }
}

#[test]
fn subat_04_uctan_uca_golden_ile_ayni() {
    let golden: Value =
        serde_json::from_str(include_str!("golden/04-subat-siralama-esleme.json")).unwrap();
    let samples = sample_docx_by_nfc_name();
    let news_name = nfc(golden["news_file"].as_str().unwrap());
    let news_path = &samples[&news_name];
    let news = vec![(news_name.clone(), read_docx_file(news_path).unwrap())];
    let ranking =
        read_docx_file(&crate_dir().join("../../samples/word/04-SUBAT-SIRALAMA.docx")).unwrap();

    let output = build_bulletin(&news, &ranking, header(&golden));

    let expected: Vec<_> = golden["xml"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["no"].as_str().unwrap().to_owned(),
                tr_upper(item["üst"].as_str().unwrap()),
                tr_upper(item["alt"].as_str().unwrap()),
            )
        })
        .collect();
    let actual: Vec<_> = output
        .xml
        .items()
        .map(|item| {
            (
                item.no().to_owned(),
                item.upper().to_owned(),
                item.lower().to_owned(),
            )
        })
        .collect();
    assert_eq!(expected.len(), 64);
    let differences: Vec<_> = expected
        .iter()
        .zip(&actual)
        .enumerate()
        .filter(|(_, (e, a))| e != a)
        .map(|(i, (e, a))| format!("öğe {i}: beklenen {e:?}, çıkan {a:?}"))
        .collect();
    assert!(differences.is_empty(), "{differences:#?}");
    assert_eq!(actual.len(), expected.len());

    let expected_missing: Vec<usize> = golden["missing_indices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    assert_eq!(output.missing_rows, expected_missing);
    assert!(output.duplicate_rows.is_empty());
    assert_eq!(output.rows.len(), 23);
    assert!(
        output
            .rows
            .iter()
            .all(|row| row.quality != MatchQuality::Missing)
    );

    let rendered = render(&output.xml);
    let first_seven: Vec<_> = rendered.lines().take(7).collect();
    assert_eq!(
        first_seven,
        [
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "<bulletin>",
            "<id>00007</id>",
            "<date>2026-02-04</date>",
            "<type>NEWS</type>",
            "<bulletin>12:32:00</bulletin>",
            "<items>",
        ]
    );
    assert!(rendered.ends_with("</items>\n</bulletin>\n"));
    assert!(!rendered.contains('\r') && !rendered.starts_with('\u{FEFF}'));

    let doc = roxmltree::Document::parse(&rendered).unwrap();
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("news")).count(),
        64
    );
    println!("64/64 öğe golden ile aynı; eksik satır 0");
}
