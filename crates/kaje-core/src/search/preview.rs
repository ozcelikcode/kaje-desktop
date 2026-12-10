//! Depo önizlemesi için salt okunur belge satırları. KJ satırları aramadaki
//! ayrıştırma kuralıyla, başlıklar çıkarımdaki başlık kuralıyla işaretlenir.

use unicode_normalization::UnicodeNormalization;

use super::parse::{decode_txt, kj_rest, label_value, strip_list_marker};
use crate::{
    docx::{ParagraphKind, read_docx_with_line_breaks},
    error::CoreError,
    extract::{is_emphasized, is_ignored_metadata_line, is_likely_headline},
    text::js_trim,
};

/// Önizlemede gösterilecek en çok satır; fazlası kesilir.
pub const PREVIEW_LINE_LIMIT: usize = 2_000;
/// Bir satırın en çok karakter sayısı; bozuk ya da tek satırlık dev dosyada arayüzü korur.
pub const PREVIEW_LINE_CHARS: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewLine {
    /// Boş metin paragraf aralığıdır.
    pub text: String,
    pub is_kj: bool,
    pub is_heading: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentPreview {
    pub lines: Vec<PreviewLine>,
    /// Belgede [`PREVIEW_LINE_LIMIT`] satırdan fazlası var.
    pub truncated: bool,
}

/// DOCX paragrafları; satır içi satır sonu ayrı satırdır. Başlık, sıralamadaki blok
/// çıkarımının başlık seçimidir (port-notes §3.1): `***` ile açılan bölümün ilk
/// "büyük harf başlık" satırı (`> 15` karakter, `> %70` büyük harf) ya da KJ'den sonra
/// gelen kalın / başlık stilli büyük harf satır. Word başlık stili de başlıktır.
/// Tümü büyük harf yazılmış gövde paragrafları başlık sayılmaz.
pub fn preview_docx_bytes(bytes: &[u8]) -> Result<DocumentPreview, CoreError> {
    let document = read_docx_with_line_breaks(bytes)?;
    let mut builder = Builder::default();
    'paragraphs: for paragraph in &document.paragraphs {
        let styled = matches!(paragraph.kind, ParagraphKind::Heading(_));
        let emphasized = is_emphasized(paragraph);
        for line in paragraph.text.split('\n') {
            if !builder.push(line, emphasized, styled) {
                break 'paragraphs;
            }
        }
    }
    Ok(builder.finish())
}

/// TXT baytları ([`decode_txt`] kodlama kuralıyla). Vurgu bilgisi olmadığından
/// başlık yalnız bölümün ilk büyük harf başlık satırıdır.
pub fn preview_txt_bytes(bytes: &[u8]) -> DocumentPreview {
    let text = decode_txt(bytes);
    let mut builder = Builder::default();
    for line in text.lines() {
        if !builder.push(line, false, false) {
            break;
        }
    }
    builder.finish()
}

/// Aramanın tanıdığı KJ satırı: `KJ:` öneki ya da `ÜST_KJ` / `ALT_KJ` / `BAŞLIK` etiketi.
fn is_kj_line(text: &str) -> bool {
    let body = strip_list_marker(text);
    kj_rest(body).is_some() || label_value(body).is_some()
}

#[derive(Default)]
struct Builder {
    preview: DocumentPreview,
    /// Boş olmayan satır sayısı.
    content: usize,
    /// Bu bölümde (`***` ayracından beri) başlık bulundu.
    headline_found: bool,
    /// Son başlıktan beri KJ satırı geldi (kalın yeni başlık bloğu böler).
    kj_since_headline: bool,
}

impl Builder {
    /// Satırı ekler; sınıra ulaşıldıysa `false` döner ve kesildi işaretlenir.
    fn push(&mut self, raw: &str, emphasized: bool, styled: bool) -> bool {
        let normalized: String = raw.nfc().collect();
        let text = js_trim(&normalized);
        if text.is_empty() {
            let lines = &mut self.preview.lines;
            if lines.last().is_some_and(|last| !last.text.is_empty()) {
                lines.push(PreviewLine {
                    text: String::new(),
                    is_kj: false,
                    is_heading: false,
                });
            }
            return true;
        }
        if self.content >= PREVIEW_LINE_LIMIT {
            self.preview.truncated = true;
            return false;
        }
        let is_kj = is_kj_line(text);
        let is_heading = self.heading(text, is_kj, emphasized, styled);
        self.content += 1;
        self.preview.lines.push(PreviewLine {
            text: clip(text),
            is_kj,
            is_heading,
        });
        true
    }

    /// `extract::Scanner::line` başlık seçiminin önizleme karşılığı.
    fn heading(&mut self, text: &str, is_kj: bool, emphasized: bool, styled: bool) -> bool {
        if text.contains("***") {
            self.headline_found = false;
            self.kj_since_headline = false;
            return false;
        }
        if is_kj {
            self.kj_since_headline = true;
            return false;
        }
        if is_ignored_metadata_line(text) {
            return false;
        }
        let likely = is_likely_headline(text);
        let heading = styled
            || (likely && !self.headline_found)
            || (likely && emphasized && self.kj_since_headline);
        if heading {
            self.headline_found = true;
            self.kj_since_headline = false;
        }
        heading
    }

    fn finish(mut self) -> DocumentPreview {
        while self
            .preview
            .lines
            .last()
            .is_some_and(|line| line.text.is_empty())
        {
            self.preview.lines.pop();
        }
        self.preview
    }
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(PREVIEW_LINE_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}
