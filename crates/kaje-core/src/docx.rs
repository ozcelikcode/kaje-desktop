//! DOCX belgelerindeki paragrafları, metin parçalarını ve biçim bilgilerini okur.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, Cursor, Read},
    path::Path,
};

use roxmltree::{Node, ParsingOptions};
use zip::{ZipArchive, result::ZipError};

use crate::{error::CoreError, text::js_trim};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_XML_NODES: u32 = 1_000_000;
const DOCUMENT_PART: &str = "word/document.xml";
const STYLES_PART: &str = "word/styles.xml";
const WORD_XML: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_WORD_XML: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
const COMPATIBILITY_XML: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const VML_XML: &str = "urn:schemas-microsoft-com:vml";

#[derive(Debug, PartialEq, Eq)]
pub struct Document {
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Paragraph {
    pub text: String,
    pub kind: ParagraphKind,
    pub has_bold_run: bool,
    pub runs: Vec<Run>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParagraphKind {
    Normal,
    Heading(u8),
    ListItem { num_id: String, ilvl: u8 },
    TableCell,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub color: Option<String>,
    pub underline: bool,
    pub highlight: Option<String>,
}

/// Bellekteki DOCX verisini okur. `w:br` legacy paritesi için hiçbir karakter üretmez
/// (port-notes §1, D7).
pub fn read_docx(bytes: &[u8]) -> Result<Document, CoreError> {
    read_document(bytes, false)
}

/// [`read_docx`] gibi; ancak satır içi satır sonu (`w:br`, `w:cr`) paragraf metninde
/// `\n` olur. Sıralama yolu değil, yalnız KJ araması kullanır.
pub fn read_docx_with_line_breaks(bytes: &[u8]) -> Result<Document, CoreError> {
    read_document(bytes, true)
}

fn read_document(bytes: &[u8], line_breaks: bool) -> Result<Document, CoreError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(size_error("DOCX arşivi"));
    }

    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| CoreError::InvalidDocx(format!("ZIP arşivi okunamadı: {error}")))?;
    let document_bytes = read_part(&mut archive, DOCUMENT_PART)?
        .ok_or_else(|| CoreError::InvalidDocx(format!("{DOCUMENT_PART} eksik.")))?;
    let document = parse_xml(&document_bytes, DOCUMENT_PART, "document")?;
    let body = word_child(document.root_element(), "body").ok_or_else(|| {
        CoreError::InvalidDocx(format!("{DOCUMENT_PART} içinde belge gövdesi eksik."))
    })?;

    let styles_bytes = read_part(&mut archive, STYLES_PART)?;
    let styles_xml = styles_bytes
        .as_deref()
        .map(|bytes| parse_xml(bytes, STYLES_PART, "styles"))
        .transpose()?;
    let styles = styles_xml
        .as_ref()
        .map(|xml| Styles::read(xml.root_element()))
        .unwrap_or_default();
    Ok(read_paragraphs(body, &styles, line_breaks))
}

/// Dosya yolundaki DOCX verisini okur.
pub fn read_docx_file(path: &Path) -> Result<Document, CoreError> {
    let file = File::open(path)?;
    let bytes = read_limited(file)?.ok_or_else(|| size_error("DOCX arşivi"))?;
    read_docx(&bytes)
}

fn read_limited(reader: impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= MAX_BYTES).then_some(bytes))
}

fn read_part(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    part: &str,
) -> Result<Option<Vec<u8>>, CoreError> {
    let entry = match archive.by_name(part) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(part_error(part, error)),
    };
    let size = entry.size();
    if size > MAX_BYTES {
        return Err(size_error(part));
    }
    let bytes = read_limited(entry)
        .map_err(|error| part_error(part, error))?
        .ok_or_else(|| size_error(part))?;
    if bytes.len() as u64 != size {
        return Err(part_error(
            part,
            "XML parçasının boyutu ZIP kaydıyla uyuşmuyor",
        ));
    }
    Ok(Some(bytes))
}

fn size_error(part: &str) -> CoreError {
    CoreError::InvalidDocx(format!("{part} 64 MiB sınırını aşıyor."))
}

fn part_error(part: &str, error: impl std::fmt::Display) -> CoreError {
    CoreError::InvalidDocx(format!("{part} okunamadı: {error}"))
}

fn parse_xml<'input>(
    bytes: &'input [u8],
    part: &str,
    root: &str,
) -> Result<roxmltree::Document<'input>, CoreError> {
    let text = std::str::from_utf8(bytes).map_err(|error| part_error(part, error))?;
    let options = ParsingOptions {
        nodes_limit: MAX_XML_NODES,
        ..ParsingOptions::default()
    };
    let xml = roxmltree::Document::parse_with_options(text, options)
        .map_err(|error| part_error(part, error))?;
    if word_name(xml.root_element()) != Some(root) {
        return Err(part_error(part, "WordprocessingML kök öğesi geçersiz"));
    }
    Ok(xml)
}

fn word_name<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    let tag = node.tag_name();
    matches!(tag.namespace(), Some(WORD_XML | STRICT_WORD_XML)).then_some(tag.name())
}

fn word_child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| word_name(*child) == Some(name))
}

fn word_attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute((node.tag_name().namespace()?, name))
}

fn child_value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    word_attr(word_child(node, name)?, "val")
}

fn toggle(node: Node<'_, '_>) -> bool {
    !matches!(word_attr(node, "val"), Some("0" | "false" | "off"))
}

#[derive(Default)]
struct Styles<'a> {
    paragraph: StyleGroup<'a>,
    character: StyleGroup<'a>,
}

impl<'a> Styles<'a> {
    fn read(root: Node<'a, '_>) -> Self {
        Self {
            paragraph: StyleGroup::read(root, "paragraph"),
            character: StyleGroup::read(root, "character"),
        }
    }
}

#[derive(Default)]
struct StyleGroup<'a> {
    names: HashMap<&'a str, &'a str>,
    bold: HashMap<&'a str, Option<bool>>,
    default_id: Option<&'a str>,
}

impl<'a> StyleGroup<'a> {
    fn read(root: Node<'a, '_>, kind: &str) -> Self {
        let mut group = Self::default();
        let mut definitions = HashMap::new();
        for node in root
            .children()
            .filter(|node| word_name(*node) == Some("style"))
        {
            if word_attr(node, "type") != Some(kind) {
                continue;
            }
            let Some(id) = word_attr(node, "styleId") else {
                continue;
            };
            if word_attr(node, "default").is_some_and(|value| matches!(value, "1" | "true" | "on"))
            {
                group.default_id = Some(id);
            }
            let name = child_value(node, "name");
            if let Some(name) = name {
                group.names.insert(id, name);
            }
            let bold = word_child(node, "rPr")
                .and_then(|properties| word_child(properties, "b"))
                .map(toggle)
                .or((kind == "character" && name == Some("Strong")).then_some(true));
            definitions.insert(id, (bold, child_value(node, "basedOn")));
        }

        let mut chain = Vec::new();
        for &id in definitions.keys() {
            let mut current = id;
            let bold = loop {
                if let Some(&resolved) = group.bold.get(current) {
                    break resolved;
                }
                let Some(&(bold, parent)) = definitions.get(current) else {
                    break None;
                };
                // İşlenmekte olan bir kimliğe dönülürse stil zinciri döngülüdür.
                group.bold.insert(current, None);
                chain.push(current);
                match (bold, parent) {
                    (None, Some(parent)) => current = parent,
                    _ => break bold,
                }
            };
            for id in chain.drain(..) {
                group.bold.insert(id, bold);
            }
        }
        group
    }

    fn bold(&self, id: Option<&str>) -> Option<bool> {
        self.bold.get(id.or(self.default_id)?).copied().flatten()
    }
}

fn read_paragraphs(body: Node<'_, '_>, styles: &Styles<'_>, line_breaks: bool) -> Document {
    let mut paragraphs = Vec::new();
    let mut pending = vec![(body, false)];
    while let Some((node, in_cell)) = pending.pop() {
        let name = word_name(node);
        let in_cell = in_cell || name == Some("tc");
        if name == Some("p")
            && let Some(paragraph) = read_paragraph(node, in_cell, styles, line_breaks)
        {
            paragraphs.push(paragraph);
        }

        let content = match name {
            Some("body" | "p" | "r" | "tbl" | "tr" | "tc" | "object" | "pict" | "txbxContent") => {
                Some(node)
            }
            _ if node.tag_name().namespace() == Some(VML_XML)
                && matches!(
                    node.tag_name().name(),
                    "shape" | "roundrect" | "group" | "textbox"
                ) =>
            {
                Some(node)
            }
            _ => inline_container(node),
        };
        if let Some(content) = content {
            pending.extend(
                content
                    .children()
                    .rev()
                    .filter(Node::is_element)
                    .map(|child| (child, in_cell)),
            );
        }
    }
    Document { paragraphs }
}

fn inline_container<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    match word_name(node) {
        Some("ins" | "hyperlink" | "fldSimple" | "smartTag") => Some(node),
        Some("sdt") => word_child(node, "sdtContent"),
        _ if node.has_tag_name((COMPATIBILITY_XML, "AlternateContent")) => node
            .children()
            .find(|child| child.has_tag_name((COMPATIBILITY_XML, "Fallback"))),
        _ => None,
    }
}

fn inline_elements<'a, 'input: 'a>(
    node: Node<'a, 'input>,
) -> impl Iterator<Item = Node<'a, 'input>> {
    let mut pending = vec![node.children()];
    std::iter::from_fn(move || {
        loop {
            if let Some(child) = pending.last_mut()?.find(Node::is_element) {
                if let Some(container) = inline_container(child) {
                    pending.push(container.children());
                } else {
                    return Some(child);
                }
            } else {
                pending.pop();
            }
        }
    })
}

fn read_paragraph(
    node: Node<'_, '_>,
    in_cell: bool,
    styles: &Styles<'_>,
    line_breaks: bool,
) -> Option<Paragraph> {
    let properties = word_child(node, "pPr");
    let style_id = properties.and_then(|props| child_value(props, "pStyle"));
    let paragraph_bold = styles.paragraph.bold(style_id);
    let runs: Vec<_> = inline_elements(node)
        .filter(|run| word_name(*run) == Some("r"))
        .filter_map(|run| read_run(run, paragraph_bold, &styles.character, line_breaks))
        .collect();
    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    if js_trim(&text).is_empty() {
        return None;
    }

    let style_name = style_id
        .or(styles.paragraph.default_id)
        .and_then(|id| styles.paragraph.names.get(id).copied());
    let kind = paragraph_kind(properties, style_name, in_cell);
    let has_bold_run = runs.iter().any(|run| run.bold);
    Some(Paragraph {
        text,
        kind,
        has_bold_run,
        runs,
    })
}

fn paragraph_kind(
    properties: Option<Node<'_, '_>>,
    style_name: Option<&str>,
    in_cell: bool,
) -> ParagraphKind {
    if let Some((label, level)) = style_name.and_then(|name| name.rsplit_once(' '))
        && (label.eq_ignore_ascii_case("Heading")
            || matches!(label, "Başlık" | "başlık" | "BAŞLIK"))
        && let [digit @ b'1'..=b'6'] = level.as_bytes()
    {
        return ParagraphKind::Heading(digit - b'0');
    }

    if let Some(numbering) = properties.and_then(|props| word_child(props, "numPr"))
        && let Some(num_id) = child_value(numbering, "numId")
        && !matches!(num_id, "" | "0")
        && let Ok(ilvl) = child_value(numbering, "ilvl").unwrap_or("0").parse()
    {
        return ParagraphKind::ListItem {
            num_id: num_id.into(),
            ilvl,
        };
    }

    if in_cell {
        ParagraphKind::TableCell
    } else {
        ParagraphKind::Normal
    }
}

fn read_run(
    run: Node<'_, '_>,
    paragraph_bold: Option<bool>,
    styles: &StyleGroup<'_>,
    line_breaks: bool,
) -> Option<Run> {
    let mut text = String::new();
    let mut line_break = false;
    for child in inline_elements(run) {
        match word_name(child) {
            Some("t") => text.extend(
                child
                    .children()
                    .filter(Node::is_text)
                    .filter_map(|n| n.text()),
            ),
            Some("tab") => text.push('\t'),
            Some("noBreakHyphen") => text.push('\u{2011}'),
            Some("br") if matches!(word_attr(child, "type"), None | Some("textWrapping")) => {
                line_break = true;
                if line_breaks {
                    text.push('\n');
                }
            }
            Some("cr") if line_breaks => {
                line_break = true;
                text.push('\n');
            }
            _ => {}
        }
    }
    if text.is_empty() && !line_break {
        return None;
    }

    let props = word_child(run, "rPr");
    let style_id = props.and_then(|node| child_value(node, "rStyle"));
    let bold = props
        .and_then(|node| word_child(node, "b"))
        .map(toggle)
        .or_else(|| styles.bold(style_id))
        .or(paragraph_bold)
        .unwrap_or(false);
    let underline = props
        .and_then(|node| word_child(node, "u"))
        .is_some_and(|node| toggle(node) && word_attr(node, "val") != Some("none"));
    let color = props
        .and_then(|node| child_value(node, "color"))
        .map(str::to_owned);
    let highlight = props
        .and_then(|node| child_value(node, "highlight"))
        .map(str::to_owned);
    Some(Run {
        text,
        bold,
        color,
        underline,
        highlight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    const NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

    fn archive(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, xml) in parts {
            zip.start_file(*name, options).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn document_xml(body: &str) -> String {
        format!(
            r#"<w:document xmlns:w="{NAMESPACE}"
                xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
                xmlns:v="urn:schemas-microsoft-com:vml"><w:body>{body}</w:body></w:document>"#
        )
    }

    fn read_body(body: &str) -> Document {
        read_docx(&archive(&[("word/document.xml", &document_xml(body))])).unwrap()
    }

    fn assert_invalid(bytes: &[u8], message: &str) {
        assert!(
            matches!(read_docx(bytes), Err(CoreError::InvalidDocx(details)) if details.contains(message)),
            "Beklenen hata ayrıntısı: {message}"
        );
    }

    #[test]
    fn rejects_empty_and_broken_zip() {
        assert_invalid(&[], "ZIP");
        assert_invalid(b"PK\x03\x04", "ZIP");
    }

    #[test]
    fn rejects_missing_document_part() {
        assert_invalid(&archive(&[]), "word/document.xml eksik");
    }

    #[test]
    fn rejects_invalid_xml_and_wrong_root() {
        for xml in ["<w:document>", "<a/><b/>", "<a/>", "<!DOCTYPE a><a/>"] {
            assert_invalid(&archive(&[("word/document.xml", xml)]), "word/document.xml");
        }
        let document = document_xml("");
        assert_invalid(
            &archive(&[
                ("word/document.xml", &document),
                ("word/styles.xml", "<bad"),
            ]),
            "word/styles.xml",
        );
    }

    #[test]
    fn keeps_visible_text_and_preserves_run_formatting() {
        let document = read_body(
            r#"<w:p>
                <w:r><w:rPr><w:b w:val="0"/><w:color w:val="FF0000"/><w:u w:val="single"/><w:highlight w:val="yellow"/></w:rPr><w:t>İ ı I i Ş Ğ Ü Ö Ç </w:t><w:br/><w:tab/></w:r>
                <w:del><w:r><w:t>silinen</w:t><w:delText>silinen</w:delText></w:r></w:del>
                <w:r><w:delText>silinen</w:delText><w:instrText>alan kodu</w:instrText></w:r>
                <w:ins><w:hyperlink w:anchor="local"><w:r><w:t>S&#x327;&amp;&lt; </w:t></w:r></w:hyperlink></w:ins>
            </w:p>"#,
        );
        let [paragraph] = document.paragraphs.as_slice() else {
            panic!("Bir paragraf bekleniyordu");
        };
        assert_eq!(paragraph.text, "İ ı I i Ş Ğ Ü Ö Ç \tS\u{327}&< ");
        assert_eq!(paragraph.kind, ParagraphKind::Normal);
        assert!(!paragraph.has_bold_run);
        assert_eq!(paragraph.runs.len(), 2);
        assert_eq!(
            paragraph.runs[0],
            Run {
                text: "İ ı I i Ş Ğ Ü Ö Ç \t".into(),
                bold: false,
                color: Some("FF0000".into()),
                underline: true,
                highlight: Some("yellow".into()),
            }
        );
    }

    #[test]
    fn degisiklik_yok_nel_paritesi() {
        let document = read_body(
            "<w:p/><w:p><w:r><w:t>&#xFEFF;</w:t></w:r></w:p><w:p><w:r><w:t>&#x85;</w:t></w:r></w:p>",
        );
        let texts: Vec<_> = document
            .paragraphs
            .iter()
            .map(|p| p.text.as_str())
            .collect();
        assert_eq!(texts, ["\u{85}"]);
    }

    #[test]
    fn skips_empty_paragraphs_and_keeps_long_text() {
        assert!(read_body("").paragraphs.is_empty());
        let long_text = "İşıĞüÖç".repeat(20_000);
        let body = format!(
            "<w:p/><w:p><w:r><w:t>  </w:t><w:tab/><w:br/></w:r></w:p><w:p><w:r><w:t>{long_text} </w:t></w:r></w:p>"
        );
        let document = read_body(&body);
        assert_eq!(document.paragraphs.len(), 1);
        assert_eq!(document.paragraphs[0].text, format!("{long_text} "));
    }

    #[test]
    fn detects_styles_by_name_and_resolves_inherited_bold() {
        let styles = format!(
            r#"<w:styles xmlns:w="{NAMESPACE}">
                <w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="Gövde"/></w:style>
                <w:style w:type="paragraph" w:styleId="custom"><w:name w:val="Başlık 2"/><w:rPr><w:b/></w:rPr></w:style>
                <w:style w:type="paragraph" w:styleId="english"><w:name w:val="heading 6"/></w:style>
                <w:style w:type="character" w:styleId="em"><w:rPr><w:b/></w:rPr></w:style>
                <w:style w:type="character" w:styleId="child"><w:basedOn w:val="em"/></w:style>
                <w:style w:type="character" w:styleId="cycle"><w:basedOn w:val="cycle"/></w:style>
            </w:styles>"#
        );
        let xml = document_xml(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading3"/></w:pPr><w:r><w:rPr><w:rStyle w:val="child"/></w:rPr><w:t>Kalın</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="custom"/></w:pPr><w:r><w:t>Başlık</w:t></w:r>
                <w:r><w:rPr><w:b w:val="false"/></w:rPr><w:t> düz</w:t></w:r>
                <w:r><w:rPr><w:b w:val="off"/></w:rPr><w:t> düz</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="english"/></w:pPr><w:r><w:rPr><w:rStyle w:val="cycle"/></w:rPr><w:t>Heading</w:t></w:r></w:p>"#,
        );
        let document = read_docx(&archive(&[
            ("word/document.xml", &xml),
            ("word/styles.xml", &styles),
        ]))
        .unwrap();
        let [normal, turkish, english] = document.paragraphs.as_slice() else {
            panic!("Üç paragraf bekleniyordu");
        };
        assert_eq!(normal.kind, ParagraphKind::Normal);
        assert!(normal.has_bold_run);
        assert_eq!(turkish.kind, ParagraphKind::Heading(2));
        assert_eq!(
            turkish.runs.iter().map(|run| run.bold).collect::<Vec<_>>(),
            [true, false, false]
        );
        assert_eq!(english.kind, ParagraphKind::Heading(6));
        assert!(!english.has_bold_run);
    }

    #[test]
    fn preserves_table_and_fallback_text_box_order() {
        let xml = document_xml(
            r#"<w:p><w:r><w:t>önce</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:br/></w:r>
                <w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:t>seçim</w:t></mc:Choice>
                    <mc:Fallback><w:pict><v:shape><v:textbox><w:txbxContent>
                        <w:p><w:r><w:t>kutu</w:t></w:r></w:p>
                    </w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r>
                <w:r><w:t>sonra</w:t><w:footnoteReference w:id="2"/></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>hücre</w:t></w:r></w:p></w:tc>
                <w:tc><w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="42"/></w:numPr></w:pPr>
                   <w:r><w:t>liste</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        );
        let document = read_docx(&archive(&[
            ("word/document.xml", &xml),
            ("word/footnotes.xml", "okunmayan parça"),
        ]))
        .unwrap();
        let paragraphs: Vec<_> = document
            .paragraphs
            .into_iter()
            .map(|p| (p.text, p.kind, p.has_bold_run))
            .collect();
        assert_eq!(
            paragraphs,
            [
                ("öncesonra".into(), ParagraphKind::Normal, true),
                ("kutu".into(), ParagraphKind::Normal, false),
                ("hücre".into(), ParagraphKind::TableCell, false),
                (
                    "liste".into(),
                    ParagraphKind::ListItem {
                        num_id: "42".into(),
                        ilvl: 1
                    },
                    false
                ),
            ]
        );
    }

    #[test]
    fn rejects_oversized_xml_entry() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file("word/document.xml", options).unwrap();
        let chunk = vec![b' '; 1024 * 1024];
        for _ in 0..MAX_BYTES / chunk.len() as u64 {
            zip.write_all(&chunk).unwrap();
        }
        zip.write_all(b" ").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert_invalid(&bytes, "64 MiB");
    }
}
