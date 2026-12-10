//! 029: kullanıcıların gerçekte yazdığı KJ biçimleri (beta.1 "KJ arama boş" bulgusu).

use std::io::{Cursor, Write};

use kaje_core::search::{KjEntry, parse_docx_bytes, parse_paragraphs};

const NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn docx(body: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    write!(
        zip,
        r#"<w:document xmlns:w="{NAMESPACE}"><w:body>{body}</w:body></w:document>"#
    )
    .unwrap();
    zip.finish().unwrap().into_inner()
}

fn pairs(entries: &[KjEntry]) -> Vec<(&str, &str)> {
    entries
        .iter()
        .map(|entry| (entry.upper.as_str(), entry.lower.as_str()))
        .collect()
}

#[test]
fn kj_prefix_accepts_space_tab_dash_and_dot() {
    let cases = [
        ("KJ ŞEHİT - ANILDI", ("ŞEHİT", "ANILDI")),
        ("KJ\tŞEHİT - ANILDI", ("ŞEHİT", "ANILDI")),
        ("Kj-ŞEHİT - ANILDI", ("ŞEHİT", "ANILDI")),
        ("KJ – IĞDIR | KAR", ("IĞDIR", "KAR")),
        ("kj. İZMİR - YAĞMUR", ("İZMİR", "YAĞMUR")),
        ("KJ : ÇANKIRI - ÖĞRENCİ", ("ÇANKIRI", "ÖĞRENCİ")),
    ];
    for (line, expected) in cases {
        let entries = parse_paragraphs(&["BAŞLIK SATIRI", line]);
        assert_eq!(pairs(&entries), vec![expected], "{line}");
    }
}

#[test]
fn typed_list_markers_before_kj_are_ignored() {
    for line in [
        "1. KJ: ŞEHİT - ANILDI",
        "2) KJ: ŞEHİT - ANILDI",
        "• KJ: ŞEHİT - ANILDI",
        "- KJ: ŞEHİT - ANILDI",
        "– ÜST KJ: ŞEHİT",
    ] {
        let mut paras = vec![line];
        if line.contains("ÜST") {
            paras.push("ALT KJ: ANILDI");
        }
        assert_eq!(
            pairs(&parse_paragraphs(&paras)),
            vec![("ŞEHİT", "ANILDI")],
            "{line}"
        );
    }
}

#[test]
fn kj_word_inside_text_is_not_a_prefix() {
    // "KJELL" bir addır; "KJ" ardından ayraç gelmiyor.
    assert!(parse_paragraphs(&["KJELL HABERİ - DEVAM"]).is_empty());
    assert!(parse_paragraphs(&["1. MADDE"]).is_empty());
}

#[test]
fn spaced_labels_without_underscore() {
    let entries = parse_paragraphs(&[
        "ÜST KJ: ANKARA",
        "ALT KJ: KAR YAĞIŞI",
        "Üst-Kj : İZMİR",
        "Alt Kj: SEL",
    ]);
    assert_eq!(
        pairs(&entries),
        vec![("ANKARA", "KAR YAĞIŞI"), ("İZMİR", "SEL")]
    );
}

#[test]
fn docx_numbered_list_and_table_cells_are_read() {
    let body = r#"
        <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="3"/></w:numPr></w:pPr>
            <w:r><w:t>KJ: LİSTE - MADDESİ</w:t></w:r></w:p>
        <w:tbl><w:tr>
            <w:tc><w:p><w:r><w:t>KJ: TABLO - HÜCRESİ</w:t></w:r></w:p></w:tc>
            <w:tc><w:p><w:r><w:t>ÜST KJ: SOL</w:t></w:r></w:p><w:p><w:r><w:t>ALT KJ: SAĞ</w:t></w:r></w:p></w:tc>
        </w:tr></w:tbl>"#;
    let entries = parse_docx_bytes(&docx(body)).unwrap();
    assert_eq!(
        pairs(&entries),
        vec![("LİSTE", "MADDESİ"), ("TABLO", "HÜCRESİ"), ("SOL", "SAĞ")]
    );
}

#[test]
fn docx_line_breaks_split_upper_and_lower() {
    // Shift+Enter ile ayrılmış ÜST/ALT tek paragraftır; arama satırlara ayırmalı.
    let body = r#"
        <w:p><w:r><w:t>ÜST KJ: ANKARA</w:t><w:br/><w:t>ALT KJ: KAR</w:t></w:r></w:p>
        <w:p><w:r><w:t>ÜST_KJ: İZMİR</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>ALT_KJ: SEL</w:t></w:r></w:p>
        <w:p><w:r><w:t>BAŞKENTTE KAR</w:t><w:br/><w:t>KJ: ŞEHİR - BEYAZ</w:t></w:r></w:p>"#;
    let entries = parse_docx_bytes(&docx(body)).unwrap();
    assert_eq!(
        pairs(&entries),
        vec![("ANKARA", "KAR"), ("İZMİR", "SEL"), ("ŞEHİR", "BEYAZ")]
    );
    assert_eq!(entries[2].heading.as_deref(), Some("BAŞKENTTE KAR"));
}
