//! Çekirdek işlemlerin döndürdüğü hata türlerini tanımlar.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Girdi/çıktı hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("Geçersiz DOCX: {0}")]
    InvalidDocx(String),
}
