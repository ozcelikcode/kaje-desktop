//! Görev 018: biçimi koruyan DOCX metin düzenleme.
mod common;

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
};

use common::sample_docx_by_nfc_name;
use kaje_core::{
    docx::{Document, Paragraph, Run, read_docx},
    docx_write::{
        DocxWriteError, ParagraphEdit, apply_text_edits, delete_paragraph, insert_paragraph_after,
        write_docx_atomic,
    },
    extract::extract_blocks,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const NEW_KJ: &str = "YENİ KJ: İ ı I i Ş Ğ Ü Ö Ç & <ETİKET> \"TIRNAK\"  ÇİFT BOŞLUK";

/// Örnekler geçici klasöre kopyalanır; `samples/` yalnız okunur.
fn samples() -> Vec<(String, Vec<u8>)> {
    let dir = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    for (name, path) in sample_docx_by_nfc_name() {
        let copy = dir.path().join(format!("kopya-{}.docx", out.len()));
        fs::copy(&path, &copy).unwrap();
        out.push((name, fs::read(&copy).unwrap()));
    }
    assert_eq!(out.len(), 7);
    out
}

/// Ham (sıkıştırılmış) girdiler sırasıyla: ad → (yöntem, ham bayt).
fn raw_entries(bytes: &[u8]) -> Vec<(String, CompressionMethod, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index_raw(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let method = entry.compression();
            let mut raw = Vec::new();
            entry.read_to_end(&mut raw).unwrap();
            (name, method, raw)
        })
        .collect()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn assert_other_entries_identical(before: &[u8], after: &[u8]) {
    let before = raw_entries(before);
    let after = raw_entries(after);
    assert_eq!(
        before.iter().map(|e| &e.0).collect::<Vec<_>>(),
        after.iter().map(|e| &e.0).collect::<Vec<_>>()
    );
    for (old, new) in before.iter().zip(&after) {
        assert_eq!(old.1, new.1, "{} sıkıştırma yöntemi", old.0);
        if old.0 != "word/document.xml" {
            assert!(old.2 == new.2, "{} bayt bayt aynı değil", old.0);
        }
    }
}

fn format_of(run: &Run) -> (bool, Option<String>, bool, Option<String>) {
    (
        run.bold,
        run.color.clone(),
        run.underline,
        run.highlight.clone(),
    )
}

/// Bir KJ satırı (yoksa ortadaki paragraf) ve düzenlenebilir olması.
fn target(name: &str, document: &Document) -> usize {
    let layouts = extract_blocks(document, name).layouts;
    layouts
        .iter()
        .flat_map(|layout| layout.kj_paragraphs.iter().copied())
        .next()
        .unwrap_or(document.paragraphs.len() / 2)
}

/// `document.xml` yalnız hedef paragraf bölgesinde değişti: ortak önek + sonek, özgün
/// metnin paragraf dışındaki her baytını kapsar.
fn assert_xml_changed_locally(before: &str, after: &str, max_changed: usize) {
    let prefix = before
        .bytes()
        .zip(after.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = before
        .bytes()
        .rev()
        .zip(after.bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let unchanged = (prefix + suffix).min(before.len());
    assert!(
        before.len() - unchanged <= max_changed,
        "XML'de {} bayt değişti (sınır {max_changed})",
        before.len() - unchanged
    );
}

#[test]
fn indeksler_okuyucuyla_ayni_ve_bos_duzenleme_belgeyi_bozmaz() {
    for (name, bytes) in samples() {
        let document = read_docx(&bytes).unwrap();
        let rewritten = apply_text_edits(&bytes, &[]).unwrap();
        assert_eq!(read_docx(&rewritten).unwrap(), document, "{name}");
        assert_eq!(
            part(&rewritten, "word/document.xml"),
            part(&bytes, "word/document.xml"),
            "{name}"
        );
        assert_other_entries_identical(&bytes, &rewritten);
    }
}

#[test]
fn yedi_ornekte_kj_satiri_degisir_digerleri_aynen_kalir() {
    for (name, bytes) in samples() {
        let before = read_docx(&bytes).unwrap();
        let index = target(&name, &before);
        let edited = apply_text_edits(
            &bytes,
            &[ParagraphEdit {
                index,
                new_text: NEW_KJ.into(),
            }],
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let after = read_docx(&edited).unwrap();

        assert_eq!(after.paragraphs.len(), before.paragraphs.len(), "{name}");
        for (position, (old, new)) in before.paragraphs.iter().zip(&after.paragraphs).enumerate() {
            if position == index {
                assert_eq!(new.text, NEW_KJ, "{name}");
                assert_eq!(new.kind, old.kind, "{name}");
                assert_eq!(new.runs.len(), 1, "{name}");
                assert_eq!(format_of(&new.runs[0]), format_of(&old.runs[0]), "{name}");
            } else {
                assert_eq!(new, old, "{name} paragraf {position}");
            }
        }
        assert_other_entries_identical(&bytes, &edited);
        let old_xml = part(&bytes, "word/document.xml");
        let new_xml = part(&edited, "word/document.xml");
        assert_xml_changed_locally(&old_xml, &new_xml, 4096);
        assert!(new_xml.contains("&amp; &lt;ETİKET&gt;"), "{name}");
    }
}

#[test]
fn yedi_ornekte_ekle_ve_sil_indeksleri_kaydirir() {
    for (name, bytes) in samples() {
        let before = read_docx(&bytes).unwrap();
        let index = target(&name, &before);

        let inserted = insert_paragraph_after(&bytes, index, "EK KJ SATIRI – Ş", index).unwrap();
        let after = read_docx(&inserted).unwrap();
        assert_eq!(
            after.paragraphs.len(),
            before.paragraphs.len() + 1,
            "{name}"
        );
        assert_eq!(
            after.paragraphs[..=index],
            before.paragraphs[..=index],
            "{name}"
        );
        assert_eq!(
            after.paragraphs[index + 2..],
            before.paragraphs[index + 1..],
            "{name}"
        );
        let new: &Paragraph = &after.paragraphs[index + 1];
        assert_eq!(new.text, "EK KJ SATIRI – Ş", "{name}");
        assert_eq!(new.kind, before.paragraphs[index].kind, "{name}");
        assert_eq!(
            format_of(&new.runs[0]),
            format_of(&before.paragraphs[index].runs[0]),
            "{name}"
        );
        assert_other_entries_identical(&bytes, &inserted);

        let deleted = delete_paragraph(&bytes, index).unwrap();
        let after = read_docx(&deleted).unwrap();
        let mut expected = before.paragraphs.iter().collect::<Vec<_>>();
        expected.remove(index);
        assert_eq!(
            after.paragraphs.iter().collect::<Vec<_>>(),
            expected,
            "{name}"
        );
        assert_other_entries_identical(&bytes, &deleted);

        // Eklenen satır silinince özgün paragraflar geri gelir.
        let round_trip = delete_paragraph(&inserted, index + 1).unwrap();
        assert_eq!(read_docx(&round_trip).unwrap(), before, "{name}");
    }
}

// --- Sentetik belgeler ---

const NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn docx(body: &str) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="{NAMESPACE}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("[Content_Types].xml", deflated).unwrap();
    zip.write_all(b"<Types/>").unwrap();
    zip.start_file("word/document.xml", deflated).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.start_file("word/media/image1.png", stored).unwrap();
    zip.write_all(&[0x89, b'P', b'N', b'G', 0, 1, 2, 3])
        .unwrap();
    zip.finish().unwrap().into_inner()
}

fn texts(bytes: &[u8]) -> Vec<String> {
    read_docx(bytes)
        .unwrap()
        .paragraphs
        .into_iter()
        .map(|p| p.text)
        .collect()
}

fn edit(index: usize, text: &str) -> ParagraphEdit {
    ParagraphEdit {
        index,
        new_text: text.into(),
    }
}

#[test]
fn kacis_bosluk_ve_sekme_dogru_yazilir() {
    let bytes = docx(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/><w:color w:val="FF0000"/></w:rPr><w:t>ESKİ</w:t></w:r><w:r><w:t xml:space="preserve"> METİN</w:t></w:r></w:p>
<w:p><w:r><w:t>ikinci</w:t></w:r></w:p>"#,
    );
    for text in [
        "A & B < C > D \"e\" 'f'",
        "  baştaki ve sondaki boşluk  ",
        "sekme\tsonrası",
        "ı İ ş Ş ğ Ğ ü Ü ö Ö ç Ç",
        "S\u{0327}EHI\u{0307}R",
        &"UZUN ".repeat(5_000),
    ] {
        let edited = apply_text_edits(&bytes, &[edit(0, text)]).unwrap();
        let document = read_docx(&edited).unwrap();
        assert_eq!(document.paragraphs[0].text, text);
        assert!(document.paragraphs[0].runs[0].bold);
        assert_eq!(
            document.paragraphs[0].runs[0].color.as_deref(),
            Some("FF0000")
        );
        assert_eq!(document.paragraphs[1].text, "ikinci");
        let xml = part(&edited, "word/document.xml");
        assert!(xml.contains(r#"<w:pPr><w:jc w:val="center"/></w:pPr>"#));
        // İkinci run biçimiyle kalır, metni boşaltılır.
        assert!(xml.contains("<w:r></w:r>"), "{xml}");
    }
    let xml = part(
        &apply_text_edits(&bytes, &[edit(0, " x ")]).unwrap(),
        "word/document.xml",
    );
    assert!(
        xml.contains(r#"<w:t xml:space="preserve"> x </w:t>"#),
        "{xml}"
    );
}

#[test]
fn hatali_duzenlemeler_tipli_hata_doner() {
    let bytes = docx("<w:p><w:r><w:t>bir</w:t></w:r></w:p>");
    assert!(matches!(
        apply_text_edits(&bytes, &[edit(1, "x")]),
        Err(DocxWriteError::IndexOutOfRange { index: 1, count: 1 })
    ));
    assert!(matches!(
        apply_text_edits(&bytes, &[edit(0, "x"), edit(0, "y")]),
        Err(DocxWriteError::DuplicateEdit(0))
    ));
    for empty in ["", "   ", "\u{FEFF}"] {
        assert!(matches!(
            apply_text_edits(&bytes, &[edit(0, empty)]),
            Err(DocxWriteError::EmptyText { index: 0 })
        ));
    }
    assert!(matches!(
        apply_text_edits(&bytes, &[edit(0, "satır\nsonu")]),
        Err(DocxWriteError::InvalidText {
            index: 0,
            code: 0x0A
        })
    ));
    assert!(matches!(
        apply_text_edits(&bytes, &[edit(0, "boş\u{0}")]),
        Err(DocxWriteError::InvalidText { index: 0, code: 0 })
    ));
    assert!(matches!(
        insert_paragraph_after(&bytes, 0, "x", 3),
        Err(DocxWriteError::IndexOutOfRange { index: 3, .. })
    ));
    assert!(matches!(
        delete_paragraph(&bytes, 5),
        Err(DocxWriteError::IndexOutOfRange { index: 5, .. })
    ));
    assert!(matches!(
        apply_text_edits(b"zip degil", &[]),
        Err(DocxWriteError::Read(_))
    ));
}

#[test]
fn birden_cok_duzenleme_ve_kapsayici_runlar() {
    let bytes = docx(
        r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>bağ</w:t></w:r></w:hyperlink><w:r><w:t>lantı</w:t><w:tab/><w:br/></w:r></w:p>
<w:p/>
<w:p><w:ins w:id="1"><w:r><w:t>eklenen</w:t></w:r></w:ins></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>hücre</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    assert_eq!(texts(&bytes), ["bağlantı\t", "eklenen", "hücre"]);
    let edited = apply_text_edits(
        &bytes,
        &[
            edit(2, "YENİ HÜCRE"),
            edit(0, "YENİ BAĞ"),
            edit(1, "değişti"),
        ],
    )
    .unwrap();
    assert_eq!(texts(&edited), ["YENİ BAĞ", "değişti", "YENİ HÜCRE"]);
    let document = read_docx(&edited).unwrap();
    assert!(document.paragraphs[0].runs[0].underline);
    assert_other_entries_identical(&bytes, &edited);
}

#[test]
fn silme_yapiyi_korur() {
    let bytes = docx(
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>tek hücre</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:pPr><w:sectPr/></w:pPr><w:r><w:t>bölüm sonu</w:t></w:r></w:p>
<w:p><w:r><w:t>görselli</w:t><w:drawing/></w:r></w:p>
<w:p><w:r><w:t>silinir</w:t></w:r></w:p>"#,
    );
    let mut current = bytes.clone();
    for _ in 0..4 {
        current = delete_paragraph(&current, 0).unwrap();
    }
    assert!(texts(&current).is_empty());
    let xml = part(&current, "word/document.xml");
    assert!(
        xml.contains("<w:tc><w:p>"),
        "hücre paragrafsız kalmamalı: {xml}"
    );
    assert!(xml.contains("<w:pPr><w:sectPr/></w:pPr>"));
    assert!(xml.contains("<w:drawing/>"));
    assert!(!xml.contains("silinir"));
}

#[test]
fn eklenen_paragraf_bolum_sonu_ve_degisiklik_izi_kopyalamaz() {
    let bytes = docx(
        r#"<w:p><w:pPr><w:pStyle w:val="Liste"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="3"/></w:numPr><w:sectPr/><w:pPrChange w:id="9"/></w:pPr><w:r><w:rPr><w:b/><w:rPrChange w:id="8"/></w:rPr><w:t>madde</w:t></w:r></w:p>"#,
    );
    let inserted = insert_paragraph_after(&bytes, 0, "yeni & madde", 0).unwrap();
    let document = read_docx(&inserted).unwrap();
    assert_eq!(document.paragraphs.len(), 2);
    assert_eq!(document.paragraphs[1].kind, document.paragraphs[0].kind);
    assert!(document.paragraphs[1].runs[0].bold);
    let xml = part(&inserted, "word/document.xml");
    assert_eq!(
        xml.matches("<w:sectPr/>").count(),
        2,
        "gövde + özgün paragraf"
    );
    assert_eq!(xml.matches("pPrChange").count(), 1);
    assert_eq!(xml.matches("rPrChange").count(), 1);
}

#[test]
fn alternatif_icerikteki_metin_duzenlenmez() {
    let bytes = docx(
        r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:t>seçim</w:t></mc:Choice><mc:Fallback><w:t>yedek</w:t></mc:Fallback></mc:AlternateContent></w:r></w:p>"#,
    );
    assert_eq!(texts(&bytes), ["yedek"]);
    assert!(matches!(
        apply_text_edits(&bytes, &[edit(0, "x")]),
        Err(DocxWriteError::Unsupported { index: 0, .. })
    ));
}

#[test]
fn atomik_yazma_dosyayi_degistirir_ve_gecici_birakmaz() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Gündem Ş.docx");
    let first = docx("<w:p><w:r><w:t>bir</w:t></w:r></w:p>");
    write_docx_atomic(&path, &first).unwrap();
    let second = apply_text_edits(&first, &[edit(0, "iki")]).unwrap();
    write_docx_atomic(&path, &second).unwrap();
    assert_eq!(fs::read(&path).unwrap(), second);
    let names: BTreeMap<_, _> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| (entry.unwrap().file_name(), ()))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(write_docx_atomic(&dir.path().join("yok").join("a.docx"), &first).is_err());
}
