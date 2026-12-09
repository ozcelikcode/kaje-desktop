use std::io;

use kaje_core::error::CoreError;

#[test]
fn core_error_supports_io_and_invalid_docx() {
    let error = CoreError::from(io::Error::from(io::ErrorKind::NotFound));
    assert!(matches!(error, CoreError::Io(source) if source.kind() == io::ErrorKind::NotFound));

    let error = CoreError::InvalidDocx("belge gövdesi eksik".into());
    assert_eq!(error.to_string(), "Geçersiz DOCX: belge gövdesi eksik");
}
