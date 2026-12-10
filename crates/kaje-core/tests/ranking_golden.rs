use std::path::Path;

use kaje_core::{
    docx::read_docx_file,
    ranking::{
        MatchCandidate, MatchQuality, build_display_rows, extract_lines, resolve_matches,
        resolve_matches_with_duplicates,
    },
    text::{js_trim, split_kj},
};
use serde_json::{Value, json};

#[test]
fn subat_siralamasi_legacy_golden_ile_ayni() {
    let golden: Value =
        serde_json::from_str(include_str!("golden/04-subat-siralama-esleme.json")).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/word")
        .join("04-SUBAT-SIRALAMA.docx");
    let document = read_docx_file(&path).unwrap();
    let panel = &golden["panel3"];
    let raw_lines = extract_lines(&document);
    assert_eq!(json!(raw_lines), panel["raw_lines"]);

    let display_rows = build_display_rows(&raw_lines);
    let display_json: Vec<_> = display_rows
        .iter()
        .map(|row| match (&row.text, row.news_index) {
            (Some(text), Some(index)) => json!({
                "order": row.order,
                "isTransition": row.is_transition(),
                "text": text,
                "newsIndex": index,
            }),
            (None, None) => json!({"order": row.order, "isTransition": row.is_transition()}),
            _ => panic!("Geçersiz sıralama satırı: {row:?}"),
        })
        .collect();
    assert_eq!(json!(display_json), panel["display_rows"]);
    let (orders, headers): (Vec<_>, Vec<_>) = display_rows
        .into_iter()
        .filter_map(|row| row.text.map(|text| (row.order, text)))
        .unzip();
    assert_eq!(json!(orders), panel["orders"]);
    assert_eq!(json!(headers), panel["news_lines"]);

    let blocks = golden["blocks"].as_array().unwrap();
    let candidates: Vec<_> = blocks
        .iter()
        .map(|block| MatchCandidate {
            headline: block["headline"].as_str().unwrap().to_owned(),
            match_headline: block["matchHeadline"].as_str().unwrap().to_owned(),
            // D23: bütün ÜST KJ'ler de tam eşleşme adayıdır; golden sonucu değişmez.
            kj_uppers: block["kjBlock"]
                .as_array()
                .unwrap()
                .iter()
                .map(|line| split_kj(line.as_str().unwrap()).0)
                .filter(|upper| !upper.is_empty())
                .collect(),
        })
        .collect();
    let matches = resolve_matches(&headers, &candidates);
    let rows = resolve_matches_with_duplicates(&headers, &candidates);
    let expected_matches = golden["matches"].as_array().unwrap();
    let expected_verification = golden["verification"]["rows"].as_array().unwrap();
    for count in [
        headers.len(),
        rows.len(),
        matches.len(),
        expected_matches.len(),
        expected_verification.len(),
    ] {
        assert_eq!(count, 23);
    }
    let mut missing = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let expected = &expected_matches[index];
        assert_eq!(expected["reused"].as_bool(), Some(false), "satır {index}");
        assert_eq!(row.duplicate_of, None, "satır {index}");

        let matched = matches[index].as_ref().unwrap();
        assert_eq!(Some(matched), row.matched.as_ref());
        assert_eq!(
            json!(matched.item_index),
            expected["itemIndex"],
            "satır {index}"
        );
        assert_eq!(
            json!(matched.exact_match),
            expected["exactMatch"],
            "satır {index}"
        );
        assert_eq!(
            matched.score.to_bits(),
            expected["score"].as_f64().unwrap().to_bits(),
            "satır {index}",
        );

        let has_nonempty_kj = blocks[matched.item_index]["kjBlock"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| !js_trim(line.as_str().unwrap()).is_empty());
        let quality = row.quality(has_nonempty_kj, false);
        let status = match quality {
            MatchQuality::Exact | MatchQuality::Manual => "success",
            MatchQuality::Review => "warning",
            MatchQuality::Low => "low",
            MatchQuality::Missing => {
                missing.push(index);
                "error"
            }
            MatchQuality::Duplicate => panic!("Golden örnekte tekrar yok: satır {index}"),
        };
        assert_eq!(
            json!(status),
            expected_verification[index]["status"],
            "satır {index}",
        );
    }
    assert_eq!(json!(missing), golden["missing_indices"]);
    println!("23/23 satır: blok indeksi, tam eşleşme bilgisi, f64 skor ve doğrulama sınıfı aynı");
}
