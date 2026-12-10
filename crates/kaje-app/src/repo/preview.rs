use std::{
    env,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::Arc,
};

use image::{ImageReader, Limits, RgbaImage};
use kaje_core::{
    repo::FileKind,
    search::{self, PreviewLine},
};
use pdfium_render::prelude::{PdfRenderConfig, Pdfium, PdfiumError};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::{Error, read_limited};

const PREVIEW_EDGE: u32 = 1400;
/// PDF sayfasının uzun kenarı için piksel sınırları (pencere boyutuna göre seçilir).
const PDF_MIN_EDGE: f32 = 1000.0;
const PDF_MAX_EDGE: f32 = 3200.0;
const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Default)]
pub(super) enum Preview {
    #[default]
    None,
    Unsupported(String),
    Image(SharedPixelBuffer<Rgba8Pixel>),
    Pdf {
        pixels: SharedPixelBuffer<Rgba8Pixel>,
        page: i32,
        count: i32,
    },
    /// `.docx` / `.txt` salt okunur içerik satırları.
    Document(Arc<Vec<PreviewLine>>),
}

impl Preview {
    pub fn error(&self) -> &str {
        match self {
            Self::Unsupported(error) => error,
            _ => "",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum PreviewError {
    #[error("PDF önizlemesi için pdfium bulunamadı")]
    PdfiumMissing(#[source] io::Error),
    #[error("PDF önizlemesi hazırlanamadı.")]
    Pdf(#[from] PdfiumError),
    #[error("Görsel önizlemesi hazırlanamadı.")]
    Image(#[from] image::ImageError),
    #[error("PDF geçerli bir sayfa içermiyor.")]
    InvalidPage,
}

pub(super) struct PdfPreview {
    candidates: Vec<PathBuf>,
    pdfium: Option<Pdfium>,
    /// Pencerenin fiziksel piksel boyutu; 0 ise bilinmiyor.
    viewport: (u32, u32),
}

impl PdfPreview {
    pub fn installed() -> Self {
        let mut candidates = Vec::new();
        if let Some(path) = env::var_os("KAJE_PDFIUM_PATH").filter(|path| !path.is_empty())
            && let Ok(path) = std::path::absolute(path)
        {
            candidates.push(if path.is_dir() {
                Pdfium::pdfium_platform_library_name_at_path(&path)
            } else {
                path
            });
        }
        if let Ok(exe) = env::current_exe()
            && let Some(dir) = exe.parent()
        {
            candidates.push(Pdfium::pdfium_platform_library_name_at_path(dir));
        }
        Self::new(candidates)
    }

    pub fn new(candidates: Vec<PathBuf>) -> Self {
        Self {
            candidates,
            pdfium: None,
            viewport: (0, 0),
        }
    }

    pub fn set_viewport(&mut self, width: u32, height: u32) {
        self.viewport = (width, height);
    }

    fn bind(&mut self) -> Result<&Pdfium, PreviewError> {
        let mut errors = Vec::new();
        if self.pdfium.is_none() {
            for path in &self.candidates {
                match Pdfium::bind_to_library(path) {
                    Ok(bindings) => {
                        self.pdfium = Some(Pdfium::new(bindings));
                        break;
                    }
                    Err(error) => errors.push(format!("{}: {error}", path.display())),
                }
            }
        }
        self.pdfium
            .as_ref()
            .ok_or_else(|| PreviewError::PdfiumMissing(io::Error::other(errors.join("\n"))))
    }

    pub fn render(&mut self, path: &Path, requested: i32) -> Result<Preview, Error> {
        let viewport = self.viewport;
        let pdfium = self.bind()?;
        let bytes = read_limited(path, MAX_FILE_BYTES)?;
        let document = pdfium
            .load_pdf_from_byte_vec(bytes, None)
            .map_err(PreviewError::from)?;
        let count = document.pages().len();
        if count <= 0 {
            return Err(PreviewError::InvalidPage.into());
        }
        let page = requested.clamp(1, count);
        let source = document.pages().get(page - 1).map_err(PreviewError::from)?;
        let width = source.width().value;
        let height = source.height().value;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(PreviewError::InvalidPage.into());
        }
        let (pixel_width, pixel_height) = render_size(width, height, viewport);
        let config = PdfRenderConfig::new().set_fixed_size(pixel_width, pixel_height);
        let bitmap = source
            .render_with_config(&config)
            .map_err(PreviewError::from)?;
        let pixels = pixel_buffer(bitmap.as_image().map_err(PreviewError::from)?.into_rgba8());
        Ok(Preview::Pdf {
            pixels,
            page,
            count,
        })
    }
}

/// Sayfanın çizim boyutu. Önizleme alanı pencerenin en çok yarı genişliği ve tam
/// yüksekliğidir; sayfa bu kutuya sığacak çözünürlükte çizilir, böylece yüksek DPI'da
/// bulanık kalmaz. Uzun kenar [`PDF_MIN_EDGE`]–[`PDF_MAX_EDGE`] arasındadır.
pub(super) fn render_size(width: f32, height: f32, viewport: (u32, u32)) -> (i32, i32) {
    let (view_width, view_height) = viewport;
    let edge = width.max(height);
    let target = if view_width == 0 || view_height == 0 {
        PREVIEW_EDGE as f32
    } else {
        let scale = (view_width as f32 / 2.0 / width).min(view_height as f32 / height);
        (edge * scale).clamp(PDF_MIN_EDGE, PDF_MAX_EDGE)
    };
    let pixels = |side: f32| ((side / edge * target).round() as i32).max(1);
    (pixels(width), pixels(height))
}

/// `.docx` / `.txt` içeriği. Sınırı aşan belgenin sonuna devam notu eklenir.
pub(super) fn document(path: &Path, kind: FileKind) -> Result<Preview, Error> {
    let bytes = read_limited(path, search::MAX_FILE_BYTES)?;
    let preview = match kind {
        FileKind::Docx => search::preview_docx_bytes(&bytes)?,
        _ => search::preview_txt_bytes(&bytes),
    };
    Ok(Preview::Document(Arc::new(document_lines(preview, kind))))
}

pub(super) fn document_lines(preview: search::DocumentPreview, kind: FileKind) -> Vec<PreviewLine> {
    let mut lines = preview.lines;
    if preview.truncated {
        let note = if kind == FileKind::Docx {
            "Devamı için Word'de açın."
        } else {
            "Devamı için dosyayı uygulamada açın."
        };
        for text in ["", note] {
            lines.push(PreviewLine {
                text: text.to_owned(),
                is_kj: false,
                is_heading: false,
            });
        }
    }
    lines
}

pub(super) fn image(path: &Path) -> Result<Preview, Error> {
    let bytes = read_limited(path, MAX_FILE_BYTES)?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|source| Error::io("görsel türünü belirleme", path, source))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(24_000);
    limits.max_image_height = Some(24_000);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoded = reader.decode().map_err(PreviewError::from)?;
    if decoded.width() > PREVIEW_EDGE || decoded.height() > PREVIEW_EDGE {
        decoded = decoded.thumbnail(PREVIEW_EDGE, PREVIEW_EDGE);
    }
    Ok(Preview::Image(pixel_buffer(decoded.into_rgba8())))
}

fn pixel_buffer(image: RgbaImage) -> SharedPixelBuffer<Rgba8Pixel> {
    SharedPixelBuffer::clone_from_slice(image.as_raw(), image.width(), image.height())
}
