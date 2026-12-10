//! Depo dosyalarından KJ kayıtlarını çıkarır (port-notes §2.7, §2.8, §3.1, §3.7).

use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read},
    path::Path,
};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use super::{SearchError, index::fold};
use crate::{
    docx::read_docx_with_line_breaks,
    error::CoreError,
    extract::is_ignored_metadata_line,
    repo::FileKind,
    text::{is_js_whitespace, js_trim, split_pipe},
};

/// Arama için okunacak en büyük dosya.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// Etiket (`ÜST_KJ`, `ALT KJ`, `BAŞLIK`) iki noktadan önce en fazla bu kadar karakter olabilir.
const MAX_LABEL_CHARS: usize = 12;

/// Bir KJ kaydı. Metinler dosyadaki biçimiyle (yalnız NFC'ye çevrilmiş) saklanır; büyütülmez.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KjEntry {
    pub upper: String,
    /// Tek metinli KJ'de ve alt KJ'si olmayan `ÜST_KJ`/`BAŞLIK` satırında boştur.
    pub lower: String,
    pub heading: Option<String>,
    /// Kaydın alındığı paragrafın (TXT'de satırın) sıfırdan başlayan sırası.
    pub paragraph: usize,
}

#[derive(Clone, Copy)]
pub(super) enum Label {
    Upper,
    Lower,
}

struct PendingUpper {
    text: String,
    paragraph: usize,
    has_lower: bool,
}

struct Parser {
    entries: Vec<KjEntry>,
    seen: BTreeSet<(String, String)>,
    heading: Option<String>,
    kj_since_heading: bool,
    uses_separators: bool,
    pending: Option<PendingUpper>,
}

impl Parser {
    fn push(&mut self, upper: String, lower: String, paragraph: usize) {
        if upper.is_empty() && lower.is_empty() {
            return;
        }
        if !self.seen.insert((upper.clone(), lower.clone())) {
            return;
        }
        self.entries.push(KjEntry {
            upper,
            lower,
            heading: self.heading.clone(),
            paragraph,
        });
    }

    fn flush_pending(&mut self) {
        if let Some(pending) = self.pending.take()
            && !pending.has_lower
        {
            self.push(pending.text, String::new(), pending.paragraph);
        }
    }

    fn line(&mut self, paragraph: usize, text: &str) {
        if text.contains("***") {
            self.flush_pending();
            self.heading = None;
            self.kj_since_heading = false;
            return;
        }
        let body = strip_list_marker(text);
        if let Some((label, value)) = label_value(body) {
            match label {
                Label::Upper => {
                    self.flush_pending();
                    self.pending = Some(PendingUpper {
                        text: value.to_owned(),
                        paragraph,
                        has_lower: false,
                    });
                }
                Label::Lower if value.is_empty() => {}
                Label::Lower => {
                    let upper = match self.pending.as_mut() {
                        Some(pending) => {
                            pending.has_lower = true;
                            pending.text.clone()
                        }
                        None => String::new(),
                    };
                    self.push(upper, value.to_owned(), paragraph);
                }
            }
            return;
        }
        if let Some(rest) = kj_rest(body) {
            self.flush_pending();
            let (upper, lower) = if rest.contains('|') {
                split_pipe(rest)
            } else {
                split_spaced_dash(rest)
            };
            self.push(upper, lower, paragraph);
            self.kj_since_heading = true;
            return;
        }
        let may_replace =
            self.heading.is_none() || (self.kj_since_heading && !self.uses_separators);
        if may_replace && is_heading_like(text) {
            self.heading = Some(text.to_owned());
            self.kj_since_heading = false;
        }
    }
}

/// Paragraflardan KJ kayıtlarını çıkarır. Dört düzen tanınır (port-notes §3.7):
///
/// - `KJ: ÜST - ALT` / `KJ: ÜST | ALT` (legacy `splitKJ` ve `|` kuralları);
/// - başlık satırı + `KJ: <tek metin>` (ayraç yoksa alt boş);
/// - `ÜST_KJ: X` + bir veya daha çok `ALT_KJ: Y`;
/// - `BAŞLIK: X` + `ALT_KJ: Y`.
///
/// Aynı (üst, alt) çifti bir kez alınır. `KJ` öneki ve etiketlerin önündeki elle yazılmış
/// liste işareti (`1.`, `2)`, `•`, `-`) yok sayılır; `KJ`'den sonra `:`, `-`, `–`, `—`,
/// `.` ya da boşluk gelebilir.
pub fn parse_paragraphs(paras: &[&str]) -> Vec<KjEntry> {
    parse_lines(paras.iter().copied().enumerate())
}

/// Her satır kendi paragraf sırasıyla gelir; bir paragraf birden çok satır olabilir.
fn parse_lines<'a>(lines: impl Iterator<Item = (usize, &'a str)>) -> Vec<KjEntry> {
    let lines: Vec<(usize, String)> = lines
        .map(|(paragraph, line)| (paragraph, line.nfc().collect()))
        .collect();
    let mut parser = Parser {
        entries: Vec::new(),
        seen: BTreeSet::new(),
        heading: None,
        kj_since_heading: false,
        uses_separators: lines.iter().any(|(_, line)| line.contains("***")),
        pending: None,
    };
    for (paragraph, line) in &lines {
        let text = js_trim(line);
        if !text.is_empty() {
            parser.line(*paragraph, text);
        }
    }
    parser.flush_pending();
    parser.entries
}

/// `KJ` öneki: `k`, boşluk, `j`, sonra boşluk ya da tek ayraç (`:` `-` `–` `—` `.`).
/// Önekten sonra metin yoksa ya da satır sonu içeriyorsa `None`.
pub(super) fn kj_rest(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(['k', 'K'])?;
    let rest = rest.trim_start_matches(is_js_whitespace);
    let after_j = rest.strip_prefix(['j', 'J'])?;
    let spaced = after_j.trim_start_matches(is_js_whitespace);
    let rest = match spaced.strip_prefix([':', '-', '–', '—', '.']) {
        Some(after) => after.trim_start_matches(is_js_whitespace),
        None if spaced.len() < after_j.len() => spaced,
        None => return None,
    };
    (!rest.is_empty() && !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}'])).then_some(rest)
}

/// Elle yazılmış liste işareti: en çok üç rakam + `.`/`)`, ya da `•`, `·`, `▪`, `-`,
/// `–`, `—`, `*`; ardından en az bir boşluk.
pub(super) fn strip_list_marker(text: &str) -> &str {
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = if (1..=3).contains(&digits) {
        text[digits..].strip_prefix(['.', ')'])
    } else {
        text.strip_prefix(['•', '·', '▪', '-', '–', '—', '*'])
    };
    match rest {
        Some(rest) if rest.starts_with(is_js_whitespace) => {
            rest.trim_start_matches(is_js_whitespace)
        }
        _ => text,
    }
}

/// Aramaya özgü ÜST/ALT ayrımı: tire (`-`, `–`, `—`) yalnız en az bir yanında boşluk
/// varsa ayraçtır; `ABD–İRAN` gibi bitişik tire metnin parçasıdır. İki yanı boşluklu
/// tire tek yanı boşluklu olandan önce gelir; aynı türde soldaki kazanır. Baştaki tire
/// ayraç sayılmaz. Sıralamadaki `split_kj` değişmez.
fn split_spaced_dash(text: &str) -> (String, String) {
    let trimmed = js_trim(text);
    let chars: Vec<(usize, char)> = trimmed.char_indices().collect();
    let spaced = |i: usize| {
        let before = i > 0 && is_js_whitespace(chars[i - 1].1);
        let after = chars.get(i + 1).is_some_and(|(_, c)| is_js_whitespace(*c));
        (before, after)
    };
    let dashes = || {
        chars
            .iter()
            .enumerate()
            .filter(|(i, (_, c))| *i > 0 && matches!(c, '-' | '–' | '—'))
    };
    let split = dashes()
        .find(|(i, _)| spaced(*i) == (true, true))
        .or_else(|| dashes().find(|(i, _)| spaced(*i) != (false, false)));
    match split {
        Some((_, &(at, dash))) => (
            collapse(&trimmed[..at]),
            collapse(&trimmed[at + dash.len_utf8()..]),
        ),
        None => (collapse(trimmed), String::new()),
    }
}

fn collapse(s: &str) -> String {
    s.split(is_js_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `ÜST_KJ:`, `UST KJ:`, `ALT_KJ:`, `BAŞLIK:` gibi etiketler; büyük/küçük harf ve
/// Türkçe/ASCII farkı gözetilmez. `KJ:` burada değil, legacy kuralıyla tanınır.
pub(super) fn label_value(text: &str) -> Option<(Label, &str)> {
    let colon = text.find(':')?;
    let head = &text[..colon];
    if head.chars().count() > MAX_LABEL_CHARS {
        return None;
    }
    let key: String = fold(head).chars().filter(|c| *c != ' ').collect();
    let label = match key.as_str() {
        "ustkj" | "baslik" => Label::Upper,
        "altkj" => Label::Lower,
        _ => return None,
    };
    Some((label, js_trim(&text[colon + 1..])))
}

/// Başlık adayı: üst veri satırı değil ve harflerinin çoğu büyük.
fn is_heading_like(text: &str) -> bool {
    if is_ignored_metadata_line(text) {
        return false;
    }
    let (letters, upper) = text
        .chars()
        .filter(|c| c.is_alphabetic())
        .fold((0usize, 0usize), |(letters, upper), c| {
            (letters + 1, upper + usize::from(c.is_uppercase()))
        });
    letters > 0 && upper * 10 > letters * 7
}

/// TXT baytlarını metne çevirir: UTF-8 BOM, UTF-16 LE/BE BOM, geçerli UTF-8,
/// aksi halde Windows-1254. Sonuç NFC'dir.
pub fn decode_txt(bytes: &[u8]) -> String {
    let text = if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        decode_utf16(rest, u16::from_le_bytes)
    } else if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        decode_utf16(rest, u16::from_be_bytes)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) => bytes.iter().map(|&b| windows_1254(b)).collect(),
        }
    };
    text.nfc().collect()
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| unit(*pair));
    let mut text: String = char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    if bytes.len() % 2 == 1 {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    text
}

/// Windows-1254 (Türkçe). Tanımsız baytlar WHATWG `windows-1254` dizini gibi
/// aynı numaralı C1 kontrol karakterine gider.
fn windows_1254(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{008E}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{009E}', '\u{0178}',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        0xD0 => 'Ğ',
        0xDD => 'İ',
        0xDE => 'Ş',
        0xF0 => 'ğ',
        0xFD => 'ı',
        0xFE => 'ş',
        other => char::from(other),
    }
}

/// Bir `.docx` veya `.txt` dosyasının KJ kayıtları. `.doc` önce DOCX'e dönüştürülmelidir.
pub fn parse_file(path: &Path, kind: FileKind) -> Result<Vec<KjEntry>, SearchError> {
    if !matches!(kind, FileKind::Docx | FileKind::Txt) {
        return Err(SearchError::Unsupported {
            path: path.to_owned(),
        });
    }
    let bytes = read_capped(path)?;
    match kind {
        FileKind::Docx => parse_docx_bytes(&bytes).map_err(|source| SearchError::Docx {
            path: path.to_owned(),
            source,
        }),
        _ => {
            let text = decode_txt(&bytes);
            let lines: Vec<&str> = text.lines().collect();
            Ok(parse_paragraphs(&lines))
        }
    }
}

/// Bellekteki DOCX verisinin KJ kayıtları. Satır içi satır sonu (Shift+Enter) ile
/// ayrılmış parçalar ayrı satır olarak okunur.
pub fn parse_docx_bytes(bytes: &[u8]) -> Result<Vec<KjEntry>, CoreError> {
    let document = read_docx_with_line_breaks(bytes)?;
    Ok(parse_lines(
        document
            .paragraphs
            .iter()
            .enumerate()
            .flat_map(|(paragraph, p)| p.text.split('\n').map(move |line| (paragraph, line))),
    ))
}

fn read_capped(path: &Path) -> Result<Vec<u8>, SearchError> {
    let io_error = |source: io::Error| SearchError::Io {
        path: path.to_owned(),
        source,
    };
    let file = File::open(path).map_err(io_error)?;
    let size = file.metadata().map_err(io_error)?.len();
    let too_large = |size| SearchError::TooLarge {
        path: path.to_owned(),
        size,
    };
    if size > MAX_FILE_BYTES {
        return Err(too_large(size));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(too_large(bytes.len() as u64));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_1254_turkish_letters() {
        let bytes = [
            0xD0, 0xDD, 0xDE, 0xF0, 0xFD, 0xFE, 0xC7, 0xE7, 0xD6, 0xF6, 0xDC, 0xFC,
        ];
        let text: String = bytes.iter().map(|&b| windows_1254(b)).collect();
        assert_eq!(text, "ĞİŞğışÇçÖöÜü");
        assert_eq!(windows_1254(0x80), '€');
        assert_eq!(windows_1254(0x9F), 'Ÿ');
        assert_eq!(windows_1254(b'A'), 'A');
    }
}
