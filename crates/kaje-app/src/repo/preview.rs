use std::{
    env,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

use image::{ImageReader, Limits, RgbaImage};
use pdfium_render::prelude::{PdfRenderConfig, Pdfium, PdfiumError};
use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::{Error, read_limited};

const PREVIEW_EDGE: u32 = 1400;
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
        }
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
        let edge = width.max(height);
        let pixels = |side| ((side / edge * PREVIEW_EDGE as f32) as i32).max(1);
        let config = PdfRenderConfig::new().set_fixed_size(pixels(width), pixels(height));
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
