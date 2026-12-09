use std::{
    collections::BTreeMap,
    env,
    io::{Cursor, Read, Write},
    path::PathBuf,
};

use kaje_core::{
    docx::{ParagraphKind, read_docx},
    docx_write::{
        DocxWriteError, ParagraphEdit, apply_text_edits, delete_paragraph, insert_paragraph_after,
        write_docx_atomic,
    },
    repo::{FileKind, RepoRoot, TrashUser, trash::copy_to_trash},
    text::{is_js_whitespace, js_trim},
};
use unicode_normalization::UnicodeNormalization;
use zip::{ZipArchive, ZipWriter, result::ZipError};

use super::{Error, read_limited};

const MAX_LINES: usize = 100_000;
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;
const BACKUP_REASON: &str = "Düzenleme öncesi yedek";
const DOCUMENT_PART: &str = "word/document.xml";

#[derive(Debug, thiserror::Error)]
pub(super) enum EditError {
    #[error("Bu metin dosyası UTF-8 olarak okunamadı.")]
    Encoding(#[from] std::str::Utf8Error),
    #[error(
        "Dosya düzenleme sırasında değişti. Güncel dosyayı açmadan önce taslağınızı kopyalayın."
    )]
    ChangedOnDisk,
    #[error("Bu dosya uygulama içinde düzenlenemiyor. Word'de açın.")]
    Unsupported(#[source] DocxWriteError),
    #[error("Bu dosya uygulama içinde düzenlenemiyor. Word'de açın.")]
    EmptyDocx(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("Belge kaydedilemedi. {0}")]
    Write(#[source] DocxWriteError),
}

impl From<DocxWriteError> for EditError {
    fn from(error: DocxWriteError) -> Self {
        match error {
            DocxWriteError::IndexMismatch | DocxWriteError::Unsupported { .. } => {
                Self::Unsupported(error)
            }
            _ => Self::Write(error),
        }
    }
}

#[derive(Clone)]
pub(super) struct User {
    pub name: String,
    pub machine: String,
}

impl User {
    pub fn new(name: &str, machine: &str) -> Self {
        let sanitize = |value: &str, fallback: &str| {
            let value: String = value
                .trim()
                .chars()
                .filter(|ch| !ch.is_control())
                .take(256)
                .collect();
            if value.trim().is_empty() {
                fallback.to_owned()
            } else {
                value
            }
        };
        Self {
            name: sanitize(name, "Kullanıcı"),
            machine: sanitize(machine, "Bilinmeyen bilgisayar"),
        }
    }

    pub fn current() -> Self {
        let name = env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default();
        let machine = env::var(if cfg!(windows) {
            "COMPUTERNAME"
        } else {
            "HOSTNAME"
        })
        .unwrap_or_else(|_| {
            #[cfg(target_os = "macos")]
            if let Ok(output) = std::process::Command::new("/bin/hostname").output()
                && output.status.success()
            {
                return String::from_utf8_lossy(&output.stdout).into_owned();
            }
            String::new()
        });
        Self::new(&name, &machine)
    }

    pub fn trash_user(&self) -> TrashUser<'_> {
        TrashUser {
            name: &self.name,
            machine: &self.machine,
        }
    }
}

#[derive(Clone)]
pub(super) struct Line {
    original: Option<usize>,
    pub text: String,
    emphasized: bool,
    inserted_kj: bool,
}

impl Line {
    pub fn kind(&self) -> (bool, bool) {
        let text = js_trim(&self.text);
        let kj = self.inserted_kj || has_kj_prefix(text);
        let len = text.nfc().count();
        let upper = text
            .nfc()
            .filter(|&ch| {
                matches!(ch,
                    'A'..='Z' | '0'..='9' | 'Ç' | 'Ğ' | 'İ' | 'Ö' | 'Ş' | 'Ü' | ' ' | '\''
                )
            })
            .count();
        (
            kj,
            !kj && (self.emphasized || (len > 15 && upper as f64 / len as f64 > 0.70)),
        )
    }
}

// extract::kj_prefix_rest crate içi. Editörde yetim/boş ALT içeren KJ satırları da görünür.
fn has_kj_prefix(text: &str) -> bool {
    let Some(after_j) = text
        .strip_prefix(['k', 'K'])
        .map(|rest| rest.trim_start_matches(is_js_whitespace))
        .and_then(|rest| rest.strip_prefix(['j', 'J']))
    else {
        return false;
    };
    let rest = after_j.trim_start_matches(is_js_whitespace);
    let content = match rest.strip_prefix(':') {
        Some(content) if !js_trim(content).is_empty() => js_trim(content),
        _ if after_j.starts_with(is_js_whitespace) => rest,
        _ => return false,
    };
    !content.is_empty() && !content.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Ending {
    #[default]
    None,
    Lf,
    CrLf,
    Cr,
}

impl Ending {
    fn text(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }
}

enum Format {
    Docx,
    Txt { bom: bool, endings: Vec<Ending> },
}

pub(super) struct Draft {
    pub path: PathBuf,
    pub lines: Vec<Line>,
    original_text: Vec<String>,
    bytes: Vec<u8>,
    text_bytes: usize,
    format: Format,
}

impl Draft {
    pub fn load(path: PathBuf) -> Result<Self, Error> {
        let bytes = read_limited(&path, MAX_DOCUMENT_BYTES)?;
        let mut endings = Vec::new();
        let (original, format) = match FileKind::from_path(&path) {
            FileKind::Docx => {
                let document = read_docx(&bytes)?;
                if document.paragraphs.len() > MAX_LINES {
                    return Err(Error::Invalid("Belge en fazla 100.000 satır içerebilir."));
                }
                let paragraphs = document
                    .paragraphs
                    .into_iter()
                    .map(|paragraph| {
                        (
                            paragraph.text,
                            paragraph.has_bold_run
                                || matches!(paragraph.kind, ParagraphKind::Heading(_)),
                        )
                    })
                    .collect();
                (paragraphs, Format::Docx)
            }
            FileKind::Txt => {
                let source = std::str::from_utf8(&bytes).map_err(EditError::from)?;
                let bom = source.starts_with('\u{feff}');
                let mut text = source.strip_prefix('\u{feff}').unwrap_or(source);
                let mut paragraphs = Vec::new();
                while let Some(at) = text.find(['\n', '\r']) {
                    let (line, suffix) = text.split_at(at);
                    let ending = if suffix.starts_with("\r\n") {
                        Ending::CrLf
                    } else if suffix.starts_with('\n') {
                        Ending::Lf
                    } else {
                        Ending::Cr
                    };
                    if paragraphs.len() == MAX_LINES {
                        return Err(Error::Invalid("Belge en fazla 100.000 satır içerebilir."));
                    }
                    paragraphs.push((line.to_owned(), false));
                    endings.push(ending);
                    text = &suffix[ending.text().len()..];
                }
                if !text.is_empty() {
                    if paragraphs.len() == MAX_LINES {
                        return Err(Error::Invalid("Belge en fazla 100.000 satır içerebilir."));
                    }
                    paragraphs.push((text.to_owned(), false));
                    endings.push(Ending::None);
                }
                (paragraphs, Format::Txt { bom, endings })
            }
            _ => return Err(Error::Invalid("Bu dosya türü düzenlenemiyor.")),
        };
        let text_bytes = original.iter().map(|(text, _)| text.len()).sum();
        let (original_text, lines) = original
            .into_iter()
            .enumerate()
            .map(|(index, (text, emphasized))| {
                let line = Line {
                    original: Some(index),
                    text: text.clone(),
                    emphasized,
                    inserted_kj: false,
                };
                (text, line)
            })
            .unzip();
        Ok(Self {
            path,
            lines,
            original_text,
            bytes,
            text_bytes,
            format,
        })
    }

    pub fn line_dirty(&self, line: &Line) -> bool {
        line.original
            .is_none_or(|index| self.original_text[index] != line.text)
    }

    pub fn changed(&self) -> bool {
        self.lines.len() != self.original_text.len()
            || self.lines.iter().any(|line| self.line_dirty(line))
    }

    pub fn dirty_count(&self) -> usize {
        let removed = self.original_text.len().saturating_sub(
            self.lines
                .iter()
                .filter(|line| line.original.is_some())
                .count(),
        );
        removed
            + self
                .lines
                .iter()
                .filter(|line| self.line_dirty(line))
                .count()
    }

    pub fn edit(&mut self, index: i32, text: String) -> Result<usize, Error> {
        let index = self.index(index)?;
        let total = self.text_bytes - self.lines[index].text.len() + text.len();
        self.check_size(total)?;
        self.text_bytes = total;
        self.lines[index].text = text;
        Ok(index)
    }

    pub fn insert(&mut self, after: i32) -> Result<(), Error> {
        if self.lines.len() == MAX_LINES {
            return Err(Error::Invalid("Belge en fazla 100.000 satır içerebilir."));
        }
        let index = if after == -1 && self.lines.is_empty() {
            0
        } else {
            self.index(after)? + 1
        };
        let text = "KJ: ";
        self.check_size(self.text_bytes + text.len())?;
        self.text_bytes += text.len();
        self.lines.insert(
            index,
            Line {
                original: None,
                text: text.into(),
                emphasized: false,
                inserted_kj: true,
            },
        );
        Ok(())
    }

    pub fn delete(&mut self, index: i32) -> Result<(), Error> {
        let index = self.index(index)?;
        self.text_bytes -= self.lines.remove(index).text.len();
        Ok(())
    }

    fn check_size(&self, bytes: usize) -> Result<(), Error> {
        if bytes as u64 > MAX_DOCUMENT_BYTES {
            return Err(Error::Invalid("Düzenlenen belge 64 MiB sınırını aşıyor."));
        }
        Ok(())
    }

    fn index(&self, index: i32) -> Result<usize, Error> {
        usize::try_from(index)
            .ok()
            .filter(|&index| index < self.lines.len())
            .ok_or(Error::Invalid("Düzenlemek için geçerli bir satır seçin."))
    }

    pub fn save(&self, root: &RepoRoot, user: &User) -> Result<(), Error> {
        if !self.changed() {
            return Ok(());
        }
        let contents = match &self.format {
            Format::Txt { bom, endings } => self.txt_bytes(*bom, endings),
            Format::Docx => self.docx_bytes()?,
        };
        self.check_size(contents.len())?;
        self.check_disk()?;
        copy_to_trash(root, &self.path, user.trash_user(), BACKUP_REASON)?;
        self.check_disk()?;
        match self.format {
            Format::Docx => write_docx_atomic(&self.path, &contents).map_err(EditError::from)?,
            Format::Txt { .. } => kaje_platform::write_atomic(&self.path, &contents)
                .map_err(|source| Error::io("metin dosyasını kaydetme", &self.path, source))?,
        }
        Ok(())
    }

    fn check_disk(&self) -> Result<(), Error> {
        if read_limited(&self.path, MAX_DOCUMENT_BYTES)? != self.bytes {
            return Err(EditError::ChangedOnDisk.into());
        }
        Ok(())
    }

    fn txt_bytes(&self, bom: bool, endings: &[Ending]) -> Vec<u8> {
        let default = endings
            .iter()
            .copied()
            .find(|&ending| ending != Ending::None)
            .unwrap_or(if cfg!(windows) {
                Ending::CrLf
            } else {
                Ending::Lf
            });
        let trailing = endings.last().is_some_and(|&end| end != Ending::None);
        let mut output = Vec::new();
        if bom {
            output.extend_from_slice(b"\xef\xbb\xbf");
        }
        for (i, line) in self.lines.iter().enumerate() {
            output.extend_from_slice(line.text.as_bytes());
            if i + 1 < self.lines.len() || trailing {
                let ending = line
                    .original
                    .map(|original| endings[original])
                    .filter(|&end| end != Ending::None)
                    .unwrap_or(default);
                output.extend_from_slice(ending.text().as_bytes());
            }
        }
        output
    }

    fn docx_bytes(&self) -> Result<Vec<u8>, EditError> {
        let count = self.original_text.len();
        let mut inserted = BTreeMap::<usize, Vec<&str>>::new();
        let mut retained = vec![false; count];
        let mut edits = Vec::new();
        let mut anchor = 0;
        for line in &self.lines {
            if let Some(index) = line.original {
                anchor = index;
                retained[index] = true;
                if self.line_dirty(line) {
                    edits.push(ParagraphEdit {
                        index,
                        new_text: line.text.clone(),
                    });
                }
            } else {
                inserted.entry(anchor).or_default().push(&line.text);
            }
        }
        if count == 0 {
            let seeded = seed_empty_docx(&self.bytes).map_err(EditError::EmptyDocx)?;
            let mut bytes = seeded;
            if let Some((first, rest)) = self.lines.split_first() {
                bytes = apply_text_edits(
                    &bytes,
                    &[ParagraphEdit {
                        index: 0,
                        new_text: first.text.clone(),
                    }],
                )?;
                for (index, line) in rest.iter().enumerate() {
                    bytes = insert_paragraph_after(&bytes, index, &line.text, 0)?;
                }
            }
            return Ok(bytes);
        }
        let mut bytes = if edits.is_empty() {
            self.bytes.clone()
        } else {
            apply_text_edits(&self.bytes, &edits)?
        };
        // Sondan başlamak, henüz işlenmemiş özgün paragraf indekslerini korur.
        for (index, keep) in retained.into_iter().enumerate().rev() {
            if let Some(lines) = inserted.remove(&index) {
                let style = (0..=index)
                    .rev()
                    .find(|&candidate| has_kj_prefix(js_trim(&self.original_text[candidate])))
                    .unwrap_or(index);
                for text in lines.into_iter().rev() {
                    bytes = insert_paragraph_after(&bytes, index, text, style)?;
                }
            }
            if !keep {
                bytes = delete_paragraph(&bytes, index)?;
            }
        }
        Ok(bytes)
    }
}

// docx_write requires an addressable paragraph. Seed only when the reader found none,
// leaving the existing empty paragraphs, section settings, and other ZIP parts intact.
fn seed_empty_docx(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.name()? != DOCUMENT_PART {
            output.raw_copy_file(entry)?;
            continue;
        }

        let mut xml = String::new();
        (&mut entry)
            .take(MAX_DOCUMENT_BYTES + 1)
            .read_to_string(&mut xml)?;
        if xml.len() as u64 > MAX_DOCUMENT_BYTES {
            return Err(
                ZipError::InvalidArchive("Belge XML'i 64 MiB sınırını aşıyor".into()).into(),
            );
        }
        let parsed = roxmltree::Document::parse_with_options(
            &xml,
            roxmltree::ParsingOptions {
                nodes_limit: 1_000_000,
                ..Default::default()
            },
        )?;
        let root = parsed.root_element();
        let namespace = root
            .tag_name()
            .namespace()
            .filter(|ns| {
                matches!(
                    *ns,
                    "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                        | "http://purl.oclc.org/ooxml/wordprocessingml/main"
                )
            })
            .ok_or(ZipError::InvalidArchive("Word XML alanı bulunamadı".into()))?;
        let body = root
            .children()
            .find(|node| node.has_tag_name((namespace, "body")))
            .ok_or(ZipError::InvalidArchive(
                "Word belge gövdesi bulunamadı".into(),
            ))?;
        let range = body.range();
        let tag = xml[range.clone()][1..]
            .split(['/', '>', ' ', '\r', '\n', '\t'])
            .next()
            .ok_or(ZipError::InvalidArchive(
                "Word belge gövdesi açılamadı".into(),
            ))?;
        let prefix = tag.strip_suffix("body").unwrap_or_default();
        let seed =
            format!("<{prefix}p><{prefix}r><{prefix}t>KAJE</{prefix}t></{prefix}r></{prefix}p>");
        if let Some(first) = body.first_child() {
            xml.insert_str(first.range().start, &seed);
        } else if let Some(close) = xml[range.clone()].rfind("</") {
            xml.insert_str(range.start + close, &seed);
        } else {
            let expanded = format!(">{seed}</{tag}>");
            xml.replace_range(range.end - 2..range.end, &expanded);
        }
        output.start_file(DOCUMENT_PART, entry.options())?;
        output.write_all(xml.as_bytes())?;
    }
    Ok(output.finish()?.into_inner())
}
