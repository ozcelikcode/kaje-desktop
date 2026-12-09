use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Component, Path, PathBuf},
};

use super::RepoError;

pub(super) const TRASH_DIR: &str = ".kaje-cop";
pub(super) const MAX_NAME_CHARS: usize = 255;

pub(super) fn is_system_name(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.eq_ignore_ascii_case(TRASH_DIR)
        || name.starts_with("~$")
        || name.to_ascii_lowercase().ends_with(".kaje-lock")
        || name.to_ascii_lowercase().starts_with(".kaje-copy-")
}

pub(super) fn invalid_name_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

pub(super) fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            matches!(
                stem.strip_prefix(prefix),
                Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            )
        })
}

pub(super) fn checked_name(name: &str) -> Result<&OsStr, RepoError> {
    if name.trim().is_empty()
        || name.ends_with(['.', ' '])
        || name.chars().take(MAX_NAME_CHARS + 1).count() > MAX_NAME_CHARS
        || name.chars().any(invalid_name_char)
        || is_reserved_windows_name(name)
        || is_system_name(OsStr::new(name))
    {
        return Err(RepoError::invalid(
            "Geçerli bir dosya veya klasör adı girin.",
        ));
    }
    Ok(OsStr::new(name))
}

pub(super) fn file_name(path: &Path) -> Result<&OsStr, RepoError> {
    path.file_name()
        .filter(|name| !is_system_name(name))
        .ok_or_else(|| RepoError::invalid("İşlem için bir dosya veya klasör seçin."))
}

pub(super) fn parent_dir(path: &Path) -> Result<&Path, RepoError> {
    path.parent()
        .map(|parent| {
            if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            }
        })
        .ok_or_else(|| RepoError::invalid("Üst klasör bulunamadı."))
}

pub(super) fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        metadata.is_symlink()
    }
}

pub(super) fn entry_metadata(path: &Path) -> Result<fs::Metadata, RepoError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| RepoError::io("dosya bilgisi okuma", path, error))?;
    if is_link(&metadata) || !(metadata.is_dir() || metadata.is_file()) {
        return Err(RepoError::invalid(
            "İşlem yalnızca normal dosya ve klasörlerde yapılabilir.",
        ));
    }
    Ok(metadata)
}

pub(super) fn directory_path(path: &Path) -> Result<PathBuf, RepoError> {
    // Windows'ta canonicalize uzun yollar için \\?\ ve \\?\UNC\ biçimini döndürür.
    let resolved =
        fs::canonicalize(path).map_err(|error| RepoError::io("klasör yolu çözme", path, error))?;
    if !entry_metadata(&resolved)?.is_dir() {
        return Err(RepoError::invalid("İşlem için bir klasör seçin."));
    }
    Ok(resolved)
}

pub(super) fn relative_components(path: &Path) -> Result<impl Iterator<Item = &OsStr>, RepoError> {
    // components() baştaki CurDir'ü ve kök/önek/üst klasörleri ayırır.
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(RepoError::invalid("Yol depo kökü içinde olmalıdır."));
    }
    Ok(path.iter())
}

pub(super) fn walk_dirs(base: &Path, relative: &Path, create: bool) -> Result<PathBuf, RepoError> {
    let mut path = base.to_owned();
    for name in relative_components(relative)? {
        path.push(name);
        if create {
            match fs::create_dir(&path) {
                Ok(()) => continue,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(RepoError::io("klasör oluşturma", &path, error)),
            }
        }
        if !entry_metadata(&path)?.is_dir() {
            return Err(RepoError::invalid(
                "Depo yolunun bir bölümü klasör olmalıdır.",
            ));
        }
    }
    Ok(path)
}

pub(super) fn copy_tree(source: &Path, dest: &Path, is_dir: bool) -> Result<(), RepoError> {
    if !is_dir {
        return fs::copy(source, dest)
            .map(|_| ())
            .map_err(|error| RepoError::io("dosya kopyalama", source, error));
    }

    let mut pending = vec![(source.to_owned(), dest.to_owned())];
    while let Some((source, dest)) = pending.pop() {
        fs::create_dir(&dest)
            .map_err(|error| RepoError::io("kopyalanan klasörü oluşturma", &dest, error))?;
        let items = fs::read_dir(&source)
            .map_err(|error| RepoError::io("klasör kopyalama", &source, error))?;
        for item in items {
            let item = item.map_err(|error| RepoError::io("klasör kopyalama", &source, error))?;
            let name = item.file_name();
            if is_system_name(&name) {
                continue;
            }
            let path = item.path();
            let target = dest.join(name);
            if entry_metadata(&path)?.is_dir() {
                pending.push((path, target));
            } else {
                fs::copy(&path, target)
                    .map_err(|error| RepoError::io("dosya kopyalama", &path, error))?;
            }
        }
    }
    Ok(())
}

pub(super) fn move_unique(
    source: &Path,
    parent: &Path,
    name: &OsStr,
    is_dir: bool,
) -> Result<OsString, RepoError> {
    let name_path = Path::new(name);
    let extension = if is_dir { None } else { name_path.extension() };
    let stem = if extension.is_some() {
        name_path.file_stem().unwrap_or(name)
    } else {
        name
    };
    let extension_chars = extension.map_or(0, |ext| ext.to_string_lossy().chars().count() + 1);

    for number in 1..=10_000 {
        let mut candidate = name.to_owned();
        if number > 1 {
            let suffix = format!(" ({number})");
            let available = MAX_NAME_CHARS.saturating_sub(extension_chars + suffix.chars().count());
            if available == 0 {
                return Err(RepoError::invalid(
                    "Dosya uzantısı çakışma eki için çok uzun.",
                ));
            }
            candidate = if let Some(stem) = stem.to_str() {
                stem.chars().take(available).collect::<String>().into()
            } else {
                stem.to_owned()
            };
            candidate.push(suffix);
            if let Some(extension) = extension {
                candidate.push(".");
                candidate.push(extension);
            }
        }
        let target = parent.join(&candidate);
        match rename_new(source, &target) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            // Bazı Windows paylaşım sağlayıcıları var olan klasör için erişim hatası döndürür.
            Err(error)
                if cfg!(windows)
                    && error.kind() == io::ErrorKind::PermissionDenied
                    && fs::symlink_metadata(&target).is_ok() =>
            {
                continue;
            }
            Err(error) => return Err(RepoError::io("dosyayı taşıma", &target, error)),
        }
    }
    Err(RepoError::invalid("Boş bir hedef adı bulunamadı."))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};

    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(Into::into)
}

#[cfg(windows)]
pub(super) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut result: Vec<u16> = path.as_os_str().encode_wide().collect();
        if result.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Yol NUL içeriyor",
            ));
        }
        result.push(0);
        Ok(result)
    }
    let from = wide(from)?;
    let to = wide(to)?;
    // Her iki işaretçi de çağrı boyunca geçerli, NUL ile sonlanan dizilere aittir.
    // Bayrak 0, var olan hedefin değiştirilemeyeceğini ve taşımanın aynı birimde kalacağını belirtir.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(super) fn rename_new(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Üzerine yazmadan taşıma desteklenmiyor",
    ))
}
