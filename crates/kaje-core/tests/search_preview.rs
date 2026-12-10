//! 032: Depo içerik önizlemesi satırları (KJ / başlık işareti, kesme, kodlama).

mod common;

use std::{
    fs,
    io::{Cursor, Write},
};

use kaje_core::search::{
    DocumentPreview, PREVIEW_LINE_CHARS, PREVIEW_LINE_LIMIT, preview_docx_bytes, preview_txt_bytes,
};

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

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

fn bold(text: &str) -> String {
    format!("<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{text}</w:t></w:r></w:p>")
}

fn marks(preview: &DocumentPreview) -> Vec<(&str, bool, bool)> {
    preview
        .lines
        .iter()
        .map(|line| (line.text.as_str(), line.is_kj, line.is_heading))
        .collect()
}

#[test]
fn docx_marks_kj_and_headings_and_keeps_line_breaks() {
    // DOCX okuyucu boş paragrafları atar; TXT'de boş satır aralık olarak kalır.
    let body = [
        para(""),
        para("İSTANBUL'DA ŞİDDETLİ KAR YAĞIŞI"),
        para("KAR YAĞIŞI ŞEHİR GENELİNDE ULAŞIMI OLUMSUZ ETKİLEDİ."),
        para("Muhabir: Ayşe Yılmaz"),
        para("KJ: IĞDIR'DA KAR - ULAŞIM AKSADI"),
        para(""),
        bold("ANKARA'DA YENİ METRO HATTI AÇILDI"),
        para("ANKARA'DA YENİ METRO HATTI BUGÜN HİZMETE GİRDİ"),
        "<w:p><w:r><w:t>ÜST_KJ: ŞEHİT</w:t><w:br/><w:t>ALT_KJ: ANILDI</w:t></w:r></w:p>".into(),
        para("1. kj: küçük harfli ve liste işaretli"),
        para("***"),
        para("https://ornek.com/HABER-BASLIGI-UZUN"),
        para("İZMİR'DE DEPREM TATBİKATI YAPILDI"),
        para("   "),
    ]
    .concat();
    let preview = preview_docx_bytes(&docx(&body)).unwrap();
    assert!(!preview.truncated);
    assert_eq!(
        marks(&preview),
        vec![
            ("İSTANBUL'DA ŞİDDETLİ KAR YAĞIŞI", false, true),
            // Tümü büyük harf gövde metni başlık değildir.
            (
                "KAR YAĞIŞI ŞEHİR GENELİNDE ULAŞIMI OLUMSUZ ETKİLEDİ.",
                false,
                false
            ),
            ("Muhabir: Ayşe Yılmaz", false, false),
            ("KJ: IĞDIR'DA KAR - ULAŞIM AKSADI", true, false),
            // KJ'den sonra gelen kalın büyük harf satır yeni bloğun başlığıdır.
            ("ANKARA'DA YENİ METRO HATTI AÇILDI", false, true),
            (
                "ANKARA'DA YENİ METRO HATTI BUGÜN HİZMETE GİRDİ",
                false,
                false
            ),
            ("ÜST_KJ: ŞEHİT", true, false),
            ("ALT_KJ: ANILDI", true, false),
            ("1. kj: küçük harfli ve liste işaretli", true, false),
            ("***", false, false),
            ("https://ornek.com/HABER-BASLIGI-UZUN", false, false),
            ("İZMİR'DE DEPREM TATBİKATI YAPILDI", false, true),
        ]
    );
}

#[test]
fn short_or_unemphasized_lines_are_not_new_headings() {
    let body = [
        bold("SPOR"),
        para("İLK BAŞLIK SATIRI BURADA YER ALIR"),
        para("KJ: A - B"),
        para("BU SATIR KALIN DEĞİL AMA BÜYÜK HARF"),
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Gündem</w:t></w:r></w:p>"
            .into(),
    ]
    .concat();
    let preview = preview_docx_bytes(&docx(&body)).unwrap();
    assert_eq!(
        marks(&preview)[..4],
        [
            ("SPOR", false, false),
            ("İLK BAŞLIK SATIRI BURADA YER ALIR", false, true),
            ("KJ: A - B", true, false),
            ("BU SATIR KALIN DEĞİL AMA BÜYÜK HARF", false, false),
        ]
    );
}

#[test]
fn txt_uses_turkish_encodings_and_nfc() {
    // Windows-1254: "ŞEHİT AİLELERİ ZİYARET EDİLDİ" + KJ satırı.
    let mut bytes: Vec<u8> = vec![0xDE];
    bytes.extend_from_slice(b"EH");
    bytes.push(0xDD);
    bytes.extend_from_slice(b"T A");
    bytes.push(0xDD);
    bytes.extend_from_slice(b"LELER");
    bytes.push(0xDD);
    bytes.extend_from_slice(b" Z");
    bytes.push(0xDD);
    bytes.extend_from_slice(b"YARET ED");
    bytes.push(0xDD);
    bytes.extend_from_slice(b"LD");
    bytes.push(0xDD);
    bytes.extend_from_slice(b"\r\nKJ: I");
    bytes.push(0xD0);
    bytes.extend_from_slice(b"DIR - KAR\r\n");
    let preview = preview_txt_bytes(&bytes);
    assert_eq!(
        marks(&preview),
        vec![
            ("ŞEHİT AİLELERİ ZİYARET EDİLDİ", false, true),
            ("KJ: IĞDIR - KAR", true, false),
        ]
    );

    // NFD girdi NFC'ye döner; UTF-8 BOM atlanır.
    let nfd = "\u{feff}KJ: S\u{0327}EHI\u{0307}T - ANILDI\n";
    let preview = preview_txt_bytes(nfd.as_bytes());
    assert_eq!(preview.lines[0].text, "KJ: ŞEHİT - ANILDI");
    assert!(preview.lines[0].is_kj);
}

#[test]
fn long_documents_are_cut_and_long_lines_clipped() {
    let text: String = (0..PREVIEW_LINE_LIMIT + 5)
        .map(|index| format!("satır {index}\n\n"))
        .collect();
    let preview = preview_txt_bytes(text.as_bytes());
    assert!(preview.truncated);
    let content: Vec<_> = preview
        .lines
        .iter()
        .filter(|line| !line.text.is_empty())
        .collect();
    assert_eq!(content.len(), PREVIEW_LINE_LIMIT);
    assert_eq!(content.last().unwrap().text, "satır 1999");

    let exact: String = (0..PREVIEW_LINE_LIMIT).map(|i| format!("{i}\n")).collect();
    assert!(!preview_txt_bytes(exact.as_bytes()).truncated);

    let long = "ğ".repeat(PREVIEW_LINE_CHARS + 10);
    let preview = preview_txt_bytes(long.as_bytes());
    assert_eq!(
        preview.lines[0].text.chars().count(),
        PREVIEW_LINE_CHARS + 1
    );
    assert!(preview.lines[0].text.ends_with('…'));

    assert_eq!(preview_txt_bytes(b""), DocumentPreview::default());
}

#[test]
fn corrupt_docx_is_an_error_and_sample_document_previews() {
    assert!(preview_docx_bytes(b"zip degil").is_err());

    let dir = common::crate_dir().join("../../samples/word");
    let sample = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("04 ") && name.ends_with("2026.docx")
        })
        .unwrap();
    let preview = preview_docx_bytes(&fs::read(sample).unwrap()).unwrap();
    assert!(preview.lines.iter().any(|line| line.is_kj));
    assert!(preview.lines.iter().any(|line| line.is_heading));
    assert!(!preview.truncated);
}
