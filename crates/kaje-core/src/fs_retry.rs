//! Paylaşılan klasörlerde geçici dosya sistemi çekişmesi için kısa yeniden deneme.
//!
//! Windows'ta başka bir işlem (Word, virüs tarayıcısı, dizinleyici, ağdaki başka bir
//! kullanıcı) bir dosyayı kısa süre açık tuttuğunda ya da dosya "silme beklemede"
//! durumundayken silme, yeniden adlandırma ve açma çağrıları kalıcı olmayan hatalar döner:
//! `ERROR_ACCESS_DENIED` (`PermissionDenied`), `ERROR_SHARING_VIOLATION`,
//! `ERROR_LOCK_VIOLATION`, `ERROR_DELETE_PENDING` (std bunları `Uncategorized` yapar) ve
//! içerik silinmeyi beklerken `ERROR_DIR_NOT_EMPTY` (`DirectoryNotEmpty`).

use std::{fs::File, io, path::Path, thread, time::Duration};

use tempfile::NamedTempFile;

/// En fazla yeniden deneme; toplam bekleme yaklaşık 1 saniyedir.
pub const MAX_RETRIES: usize = 20;

#[cfg(windows)]
const ERROR_SHARING_VIOLATION: i32 = 32;
#[cfg(windows)]
const ERROR_LOCK_VIOLATION: i32 = 33;
#[cfg(windows)]
const ERROR_DELETE_PENDING: i32 = 303;

/// Hata kısa bir beklemeden sonra kendiliğinden geçebilecek bir çekişme mi?
pub fn is_transient(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::DirectoryNotEmpty
    ) || is_sharing_error(error)
}

#[cfg(windows)]
fn is_sharing_error(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION | ERROR_DELETE_PENDING)
    )
}

#[cfg(not(windows))]
fn is_sharing_error(_: &io::Error) -> bool {
    false
}

/// `attempt`. yeniden denemeden önce artan süre bekler.
pub fn backoff(attempt: usize) {
    thread::sleep(Duration::from_millis(5 * attempt as u64));
}

/// İşlemi geçici çekişme hatalarında [`MAX_RETRIES`] kez yeniden dener.
pub fn retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut attempt = 0;
    loop {
        match operation() {
            Err(error) if is_transient(&error) && attempt < MAX_RETRIES => {
                attempt += 1;
                backoff(attempt);
            }
            other => return other,
        }
    }
}

/// Geçici dosyayı hedefin üzerine atomik olarak taşır. Windows'ta hedef o anda
/// `FILE_SHARE_DELETE` olmadan açıksa değiştirme reddedilir; kısa beklemeyle yeniden denenir.
pub fn persist(mut temporary: NamedTempFile, path: &Path) -> io::Result<File> {
    let mut attempt = 0;
    loop {
        match temporary.persist(path) {
            Ok(file) => return Ok(file),
            Err(error) if is_transient(&error.error) && attempt < MAX_RETRIES => {
                attempt += 1;
                backoff(attempt);
                temporary = error.file;
            }
            Err(error) => return Err(error.error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_only_transient_errors() {
        let mut calls = 0;
        let result = retry(|| {
            calls += 1;
            if calls < 3 {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            } else {
                Ok(calls)
            }
        });
        assert_eq!(result.unwrap(), 3);

        let mut calls = 0;
        let error = retry::<()>(|| {
            calls += 1;
            Err(io::Error::from(io::ErrorKind::NotFound))
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(calls, 1);
    }

    #[test]
    fn gives_up_after_the_retry_limit() {
        let mut calls = 0;
        let error = retry::<()>(|| {
            calls += 1;
            Err(io::Error::from(io::ErrorKind::DirectoryNotEmpty))
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::DirectoryNotEmpty);
        assert_eq!(calls, MAX_RETRIES + 1);
    }

    #[test]
    fn persist_replaces_an_existing_target() -> io::Result<()> {
        use std::io::Write;

        let dir = tempfile::tempdir()?;
        let target = dir.path().join("ayarlar-İş.json");
        std::fs::write(&target, "eski")?;
        let mut temporary = NamedTempFile::new_in(dir.path())?;
        temporary.write_all(b"yeni")?;
        persist(temporary, &target)?;
        assert_eq!(std::fs::read_to_string(&target)?, "yeni");
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }
}
