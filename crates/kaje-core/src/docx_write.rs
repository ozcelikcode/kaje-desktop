//! DOCX'te biçimi koruyan metin düzenleme (plan.md 5.3, Q14).
//!
//! Yalnız `word/document.xml` içindeki hedef paragrafların metin öğeleri değişir; XML'in
//! geri kalanı bayt olarak aynen kalır, diğer ZIP girdileri sıkıştırılmış halleriyle
//! kopyalanır. Paragraf indeksleri [`crate::docx::read_docx`] ile birebir aynıdır
//! (her işlemde karşılaştırılır).

use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, Cursor, Read, Write},
    ops::Range,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use roxmltree::{Node, ParsingOptions};
use thiserror::Error;
use zip::{ZipArchive, ZipWriter};

use crate::{docx::read_docx, error::CoreError, text::js_trim};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_XML_NODES: u32 = 1_000_000;
const DOCUMENT_PART: &str = "word/document.xml";
const WORD_XML: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_WORD_XML: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
const COMPATIBILITY_XML: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const VML_XML: &str = "urn:schemas-microsoft-com:vml";

#[derive(Debug, Error)]
pub enum DocxWriteError {
    #[error(transparent)]
    Read(#[from] CoreError),
    #[error("{index}. paragraf yok (toplam {count})")]
    IndexOutOfRange { index: usize, count: usize },
    #[error("{0}. paragraf birden çok kez düzenleniyor")]
    DuplicateEdit(usize),
    #[error("{index}. paragrafın yeni metni boş; silmek için paragraf silinmeli")]
    EmptyText { index: usize },
    #[error("{index}. paragrafın yeni metninde yazılamayan karakter var: U+{code:04X}")]
    InvalidText { index: usize, code: u32 },
    #[error("{index}. paragraf uygulama içinde düzenlenemiyor ({reason}); Word'de açın")]
    Unsupported { index: usize, reason: &'static str },
    #[error("Paragraf indeksleri okuyucuyla uyuşmuyor; belge değiştirilmedi")]
    IndexMismatch,
    #[error("DOCX yazılamadı: {0}")]
    Zip(String),
    #[error("Dosya yazılamadı ({path}): {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// Bir paragrafın yeni düz metni (`\t` sekme olarak yazılır).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphEdit {
    pub index: usize,
    pub new_text: String,
}

/// Hedef paragrafların metnini değiştirir: ilk metin run'ının `w:rPr`'si korunur ve metin
/// oraya yazılır; paragrafın diğer metin öğeleri boşaltılır. `w:pPr`, tablolar, görseller
/// ve diğer parçalar değişmez.
pub fn apply_text_edits(docx: &[u8], edits: &[ParagraphEdit]) -> Result<Vec<u8>, DocxWriteError> {
    let mut seen = BTreeSet::new();
    for edit in edits {
        if !seen.insert(edit.index) {
            return Err(DocxWriteError::DuplicateEdit(edit.index));
        }
    }
    transform(docx, |xml, paragraphs| {
        let mut patches = Vec::new();
        for edit in edits {
            let paragraph = get(paragraphs, edit.index)?;
            paragraph.check_editable(edit.index)?;
            let text = text_xml(&paragraph.prefix, &edit.new_text, edit.index)?;
            // Metin ilk metin öğesinin yerine (ilk metin run'ının içine) yazılır.
            for (position, range) in paragraph.text_children().enumerate() {
                let replacement = if position == 0 {
                    text.clone()
                } else {
                    String::new()
                };
                patches.push((range.clone(), replacement));
            }
        }
        Ok(apply_patches(xml, patches))
    })
}

/// `like` paragrafının `w:pPr`'si ve ilk metin run'ının `w:rPr`'si ile yeni bir paragrafı
/// `index` paragrafından hemen sonra ekler. Yeni paragraf `index + 1` olur.
pub fn insert_paragraph_after(
    docx: &[u8],
    index: usize,
    text: &str,
    like: usize,
) -> Result<Vec<u8>, DocxWriteError> {
    transform(docx, |xml, paragraphs| {
        let after = get(paragraphs, index)?;
        let model = get(paragraphs, like)?;
        let prefix = &model.prefix;
        let properties = model
            .properties
            .as_ref()
            .map(|props| props.copy(xml))
            .unwrap_or_default();
        let run_properties = model
            .runs
            .first()
            .and_then(|run| run.properties.as_ref())
            .map(|props| props.copy(xml))
            .unwrap_or_default();
        let content = text_xml(prefix, text, index + 1)?;
        let paragraph = format!(
            "<{prefix}p>{properties}<{prefix}r>{run_properties}{content}</{prefix}r></{prefix}p>"
        );
        let end = after.range.end;
        Ok(apply_patches(xml, vec![(end..end, paragraph)]))
    })
}

/// Paragrafı siler. Bölüm sonu taşıyan, görsel/metin kutusu içeren ya da bulunduğu
/// hücrenin tek bloğu olan paragraf yapıyı bozmamak için yalnız metninden boşaltılır;
/// her iki durumda da okuyucuda paragraf artık yoktur.
pub fn delete_paragraph(docx: &[u8], index: usize) -> Result<Vec<u8>, DocxWriteError> {
    transform(docx, |xml, paragraphs| {
        let paragraph = get(paragraphs, index)?;
        paragraph.check_editable(index)?;
        let patches = if paragraph.keep_element {
            paragraph
                .text_children()
                .map(|range| (range.clone(), String::new()))
                .collect()
        } else {
            vec![(paragraph.range.clone(), String::new())]
        };
        Ok(apply_patches(xml, patches))
    })
}

/// Aynı klasörde geçici dosyaya yazıp yeniden adlandırır; yarım dosya görünmez.
pub fn write_docx_atomic(path: &Path, bytes: &[u8]) -> Result<(), DocxWriteError> {
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| DocxWriteError::Io { path, source }
    };
    let name = path.file_name().ok_or_else(|| DocxWriteError::Io {
        path: path.to_path_buf(),
        source: io::Error::new(io::ErrorKind::InvalidInput, "dosya adı yok"),
    })?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".{}-{nanos}.tmp", std::process::id()));
    let temp = path.with_file_name(temp_name);

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(io_error(&temp))?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(io_error(&temp))
        .and_then(|()| {
            drop(file);
            // Windows'ta std::fs::rename, MoveFileExW(MOVEFILE_REPLACE_EXISTING) ile hedefi
            // değiştirir; hedef o anda paylaşımsız açıksa geçici olarak reddedilir.
            crate::fs_retry::retry(|| fs::rename(&temp, path)).map_err(io_error(path))
        });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Paragraftaki bir öğenin XML aralığı ve kopyalarken çıkarılacak alt öğeleri.
struct Properties {
    range: Range<usize>,
    skip: Vec<Range<usize>>,
}

impl Properties {
    fn read(node: Node<'_, '_>, skip: &[&str]) -> Self {
        Self {
            range: node.range(),
            skip: node
                .children()
                .filter(|child| word_name(*child).is_some_and(|name| skip.contains(&name)))
                .map(|child| child.range())
                .collect(),
        }
    }

    fn copy(&self, xml: &str) -> String {
        let mut out = String::new();
        let mut at = self.range.start;
        for skip in &self.skip {
            out.push_str(&xml[at..skip.start]);
            at = skip.end;
        }
        out.push_str(&xml[at..self.range.end]);
        out
    }
}

struct RunInfo {
    properties: Option<Properties>,
    /// `w:t`, `w:tab`, `w:noBreakHyphen`, satır sonu `w:br` öğeleri.
    texts: Vec<Range<usize>>,
}

struct ParagraphInfo {
    range: Range<usize>,
    prefix: String,
    text: String,
    properties: Option<Properties>,
    runs: Vec<RunInfo>,
    /// Metin `mc:AlternateContent` içinde: Word `Choice` dalını gösterir, düzenlenemez.
    alternate_text: bool,
    keep_element: bool,
}

impl ParagraphInfo {
    fn text_children(&self) -> impl Iterator<Item = &Range<usize>> {
        self.runs.iter().flat_map(|run| &run.texts)
    }

    fn check_editable(&self, index: usize) -> Result<(), DocxWriteError> {
        if self.alternate_text {
            return Err(DocxWriteError::Unsupported {
                index,
                reason: "metin alternatif içerikte",
            });
        }
        Ok(())
    }
}

fn get(paragraphs: &[ParagraphInfo], index: usize) -> Result<&ParagraphInfo, DocxWriteError> {
    paragraphs
        .get(index)
        .ok_or(DocxWriteError::IndexOutOfRange {
            index,
            count: paragraphs.len(),
        })
}

fn transform(
    docx: &[u8],
    edit: impl FnOnce(&str, &[ParagraphInfo]) -> Result<String, DocxWriteError>,
) -> Result<Vec<u8>, DocxWriteError> {
    if docx.len() as u64 > MAX_BYTES {
        return Err(invalid("DOCX arşivi 64 MiB sınırını aşıyor."));
    }
    let reference = read_docx(docx)?;
    let mut archive = ZipArchive::new(Cursor::new(docx)).map_err(zip_error)?;
    let xml_bytes = {
        let entry = archive.by_name(DOCUMENT_PART).map_err(zip_error)?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(zip_error)?;
        bytes
    };
    let xml = std::str::from_utf8(&xml_bytes)
        .map_err(|error| invalid(format!("{DOCUMENT_PART} UTF-8 değil: {error}")))?;
    let options = ParsingOptions {
        nodes_limit: MAX_XML_NODES,
        ..ParsingOptions::default()
    };
    let document = roxmltree::Document::parse_with_options(xml, options)
        .map_err(|error| invalid(format!("{DOCUMENT_PART} okunamadı: {error}")))?;
    let body = word_child(document.root_element(), "body")
        .ok_or_else(|| invalid(format!("{DOCUMENT_PART} içinde belge gövdesi eksik.")))?;
    let paragraphs = collect_paragraphs(body, xml);
    let same = paragraphs.len() == reference.paragraphs.len()
        && paragraphs
            .iter()
            .zip(&reference.paragraphs)
            .all(|(ours, theirs)| ours.text == theirs.text);
    if !same {
        return Err(DocxWriteError::IndexMismatch);
    }

    let new_xml = edit(xml, &paragraphs)?;
    rebuild(&mut archive, new_xml.as_bytes())
}

fn rebuild(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    document_xml: &[u8],
) -> Result<Vec<u8>, DocxWriteError> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    if let Ok(comment) = std::str::from_utf8(archive.comment()) {
        writer.set_comment(comment).map_err(zip_error)?;
    }
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        if entry.name().map_err(zip_error)? == DOCUMENT_PART {
            let options = entry.options();
            drop(entry);
            writer
                .start_file(DOCUMENT_PART, options)
                .map_err(zip_error)?;
            writer.write_all(document_xml).map_err(zip_error)?;
        } else {
            writer.raw_copy_file(entry).map_err(zip_error)?;
        }
    }
    Ok(writer.finish().map_err(zip_error)?.into_inner())
}

fn invalid(message: impl Into<String>) -> DocxWriteError {
    DocxWriteError::Read(CoreError::InvalidDocx(message.into()))
}

fn zip_error(error: impl std::fmt::Display) -> DocxWriteError {
    DocxWriteError::Zip(error.to_string())
}

/// `(aralık, yeni metin)` yamalarını uygular; aralıklar örtüşmez.
fn apply_patches(xml: &str, mut patches: Vec<(Range<usize>, String)>) -> String {
    patches.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(xml.len());
    let mut at = 0;
    for (range, replacement) in patches {
        out.push_str(&xml[at..range.start]);
        out.push_str(&replacement);
        at = range.end;
    }
    out.push_str(&xml[at..]);
    out
}

/// Düz metni WordprocessingML run içeriğine çevirir.
fn text_xml(prefix: &str, text: &str, index: usize) -> Result<String, DocxWriteError> {
    if js_trim(text).is_empty() {
        return Err(DocxWriteError::EmptyText { index });
    }
    if let Some(bad) = text
        .chars()
        .find(|&c| (c < ' ' && c != '\t') || matches!(c, '\u{FFFE}' | '\u{FFFF}'))
    {
        return Err(DocxWriteError::InvalidText {
            index,
            code: u32::from(bad),
        });
    }
    let mut out = String::new();
    for (position, segment) in text.split('\t').enumerate() {
        if position > 0 {
            out.push_str(&format!("<{prefix}tab/>"));
        }
        if segment.is_empty() {
            continue;
        }
        let preserve = segment.starts_with(char::is_whitespace)
            || segment.ends_with(char::is_whitespace)
            || segment.contains("  ");
        let space = if preserve {
            r#" xml:space="preserve""#
        } else {
            ""
        };
        out.push_str(&format!("<{prefix}t{space}>"));
        for c in segment.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                _ => out.push(c),
            }
        }
        out.push_str(&format!("</{prefix}t>"));
    }
    Ok(out)
}

// --- Okuyucuyla aynı paragraf gezintisi (`docx::read_paragraphs`). ---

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

fn is_alternate(node: Node<'_, '_>) -> bool {
    node.has_tag_name((COMPATIBILITY_XML, "AlternateContent"))
}

fn collect_paragraphs(body: Node<'_, '_>, xml: &str) -> Vec<ParagraphInfo> {
    let mut paragraphs = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        let name = word_name(node);
        if name == Some("p")
            && let Some(paragraph) = read_paragraph(node, xml)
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
            pending.extend(content.children().rev().filter(Node::is_element));
        }
    }
    paragraphs
}

fn inline_container<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    match word_name(node) {
        Some("ins" | "hyperlink" | "fldSimple" | "smartTag") => Some(node),
        Some("sdt") => word_child(node, "sdtContent"),
        _ if is_alternate(node) => node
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

fn element_prefix(node: Node<'_, '_>, xml: &str) -> String {
    let start = &xml[node.range().start + 1..];
    let tag_end = start
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(start.len());
    match start[..tag_end].split_once(':') {
        Some((prefix, _)) => format!("{prefix}:"),
        None => String::new(),
    }
}

fn read_paragraph(node: Node<'_, '_>, xml: &str) -> Option<ParagraphInfo> {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut alternate_text = false;
    for run in inline_elements(node).filter(|run| word_name(*run) == Some("r")) {
        let mut run_text = String::new();
        let mut texts = Vec::new();
        let mut text_nodes = Vec::new();
        for child in inline_elements(run) {
            let counted = match word_name(child) {
                Some("t") => {
                    run_text.extend(
                        child
                            .children()
                            .filter(Node::is_text)
                            .filter_map(|n| n.text()),
                    );
                    true
                }
                Some("tab") => {
                    run_text.push('\t');
                    true
                }
                Some("noBreakHyphen") => {
                    run_text.push('\u{2011}');
                    true
                }
                Some("br") => matches!(word_attr(child, "type"), None | Some("textWrapping")),
                _ => false,
            };
            if counted {
                texts.push(child.range());
                text_nodes.push(child);
            }
        }
        if run_text.is_empty() && texts.is_empty() {
            continue;
        }
        alternate_text |= text_nodes.iter().any(|child| {
            child
                .ancestors()
                .take_while(|ancestor| *ancestor != node)
                .any(is_alternate)
        });
        text.push_str(&run_text);
        runs.push(RunInfo {
            properties: word_child(run, "rPr").map(|props| Properties::read(props, &["rPrChange"])),
            texts,
        });
    }
    if js_trim(&text).is_empty() {
        return None;
    }

    let properties = word_child(node, "pPr");
    let section_break = properties.is_some_and(|props| word_child(props, "sectPr").is_some());
    let has_objects = node.descendants().any(|child| {
        is_alternate(child)
            || matches!(
                word_name(child),
                Some("drawing" | "pict" | "object" | "txbxContent")
            )
    });
    let sole_block = node.parent().is_some_and(|parent| {
        parent
            .children()
            .filter(|sibling| matches!(word_name(*sibling), Some("p" | "tbl")))
            .count()
            == 1
    });
    Some(ParagraphInfo {
        range: node.range(),
        prefix: element_prefix(node, xml),
        text,
        properties: properties.map(|props| Properties::read(props, &["sectPr", "pPrChange"])),
        runs,
        alternate_text,
        keep_element: section_break || has_objects || sole_block,
    })
}
