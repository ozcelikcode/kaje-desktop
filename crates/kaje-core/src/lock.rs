//! Ortak alandaki dosyalar için düzenleme bilgisi (plan.md 5.3, productContext §3).
//!
//! Kilit yalnız **bilgi** verir: başkasında olsa bile düzenleme ve sıralama sürer
//! (AGENTS.md kural 7). İki kaynak okunur:
//! - Uygulama kilidi: dosyanın yanında `.<ad>.kaje-lock` (JSON).
//! - Word sahip dosyası: dosya Word'de açıkken yanında duran `~$…` dosyası.
//!
//! Zamanlar çağıranın saatiyle (`now`, yerel `NaiveDateTime`) yazılır ve karşılaştırılır.

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use chrono::{NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Uygulama kilidini bu aralıkla yenilemeli (`refresh`).
pub const REFRESH_INTERVAL: TimeDelta = TimeDelta::minutes(2);
/// Bu süredir yenilenmeyen kilit bayattır (çöken uygulama, kopan ağ).
pub const DEFAULT_STALE_AFTER: TimeDelta = TimeDelta::minutes(10);

const LOCK_SUFFIX: &str = ".kaje-lock";
const MAX_LOCK_BYTES: u64 = 64 * 1024;
const MAX_OWNER_BYTES: u64 = 4 * 1024;
const MAX_ATTEMPTS: usize = 4;
/// Geçici çekişme hatası (Windows `PermissionDenied`) için en fazla yeniden deneme.
const MAX_TRANSIENT_RETRIES: usize = 20;

#[derive(Debug, Error)]
pub enum LockError {
    #[error("Dosya adı yok: {0}")]
    NoFileName(PathBuf),
    #[error("Kilit dosyası işlenemedi ({path}): {source}")]
    Io { path: PathBuf, source: io::Error },
}

/// Uygulama kilidinin içeriği.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockInfo {
    pub user: String,
    pub machine: String,
    pub started_at: NaiveDateTime,
    pub refreshed_at: NaiveDateTime,
    pub app_version: String,
    /// Yarışta kimin yazdığını doğrulamak için; arayüzde gösterilmez.
    #[serde(default)]
    token: String,
}

impl LockInfo {
    pub fn is_owned_by(&self, user: &str, machine: &str) -> bool {
        self.user == user && self.machine == machine
    }

    pub fn is_stale(&self, now: NaiveDateTime, stale_after: TimeDelta) -> bool {
        now - self.refreshed_at > stale_after
    }
}

/// `acquire`/`refresh` sonucu; hiçbiri düzenlemeyi engellemez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockOutcome {
    /// Kilit bizde (yeni alındı ya da zaten bizdeydi ve yenilendi).
    Acquired,
    /// Başkası düzenliyor; kilit ona bırakıldı.
    HeldBy(LockInfo),
    /// Başkasının bayat kilidi devralındı; eski sahip bilgisi döner.
    Stale(LockInfo),
}

/// Word sahip dosyası; ad okunamazsa `name: None` ("Şu anda birisi düzenliyor").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordOwner {
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditingStatus {
    Free,
    /// Güncel uygulama kilidi (çağıranın kendi kilidi de olabilir: `is_owned_by`).
    App(LockInfo),
    Word(WordOwner),
    /// Bayat uygulama kilidi; düzenleyen büyük olasılıkla artık yok.
    Stale(LockInfo),
}

/// `.<ad>.kaje-lock` yolu.
pub fn lock_path(path: &Path) -> Result<PathBuf, LockError> {
    let name = path
        .file_name()
        .ok_or_else(|| LockError::NoFileName(path.to_path_buf()))?;
    let mut lock_name = OsString::from(".");
    lock_name.push(name);
    lock_name.push(LOCK_SUFFIX);
    Ok(path.with_file_name(lock_name))
}

/// Kilidi almayı dener ([`DEFAULT_STALE_AFTER`] ile).
pub fn acquire(
    path: &Path,
    user: &str,
    machine: &str,
    now: NaiveDateTime,
) -> Result<LockOutcome, LockError> {
    acquire_with(path, user, machine, now, DEFAULT_STALE_AFTER)
}

/// Kilidi almayı dener. Kilit başkasındaysa ve güncelse dokunmaz (`HeldBy`); bayatsa
/// devralır (`Stale`); bizdeyse yeniler (`Acquired`). Yarışta yalnız bir taraf `Acquired`
/// ya da `Stale` alır, diğeri `HeldBy` görür.
pub fn acquire_with(
    path: &Path,
    user: &str,
    machine: &str,
    now: NaiveDateTime,
    stale_after: TimeDelta,
) -> Result<LockOutcome, LockError> {
    let lock = lock_path(path)?;
    let mut info = LockInfo {
        user: user.to_owned(),
        machine: machine.to_owned(),
        started_at: now,
        refreshed_at: now,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        token: new_token(),
    };
    // Kilit yalnız atomik oluşturmayla alınır; bayat kilit önce kaldırılır.
    let mut replaced = None;
    let mut attempts = 0;
    let mut transient = 0;
    while attempts < MAX_ATTEMPTS {
        match try_acquire(
            &lock,
            &mut info,
            user,
            machine,
            now,
            stale_after,
            &mut replaced,
        ) {
            Ok(Some(outcome)) => return Ok(outcome),
            Ok(None) => attempts += 1,
            Err(error) if is_transient(&error) && transient < MAX_TRANSIENT_RETRIES => {
                transient += 1;
                backoff(transient);
            }
            Err(error) => return Err(error),
        }
    }
    let stored = loop {
        match read_lock(&lock) {
            Err(error) if is_transient(&error) && transient < MAX_TRANSIENT_RETRIES => {
                transient += 1;
                backoff(transient);
            }
            other => break other?,
        }
    };
    match stored {
        Stored::Valid(existing) if existing.token == info.token => Ok(LockOutcome::Acquired),
        Stored::Valid(existing) => Ok(LockOutcome::HeldBy(existing)),
        Stored::Missing | Stored::Corrupt => Err(LockError::Io {
            path: lock,
            source: io::Error::other("kilit sürekli değişiyor"),
        }),
    }
}

/// Tek deneme: sonuç kesinse `Some`, kilit arada değiştiyse `None` (yeniden dene).
fn try_acquire(
    lock: &Path,
    info: &mut LockInfo,
    user: &str,
    machine: &str,
    now: NaiveDateTime,
    stale_after: TimeDelta,
    replaced: &mut Option<LockInfo>,
) -> Result<Option<LockOutcome>, LockError> {
    if create_with_content(lock, info)? {
        return Ok(Some(
            replaced
                .take()
                .map_or(LockOutcome::Acquired, LockOutcome::Stale),
        ));
    }
    match read_lock(lock)? {
        Stored::Missing => {}
        Stored::Valid(existing) if existing.is_owned_by(user, machine) => {
            info.started_at = existing.started_at;
            replace_with_content(lock, info)?;
            return Ok(Some(LockOutcome::Acquired));
        }
        Stored::Valid(existing) if !existing.is_stale(now, stale_after) => {
            return Ok(Some(LockOutcome::HeldBy(existing)));
        }
        Stored::Valid(existing) => {
            if take_away(lock, Some(&existing.token))? {
                *replaced = Some(existing);
            }
        }
        Stored::Corrupt => {
            take_away(lock, None)?;
        }
    }
    Ok(None)
}

/// Windows'ta başka bir süreç kilit dosyasını o anda yeniden adlandırırken ya da silerken
/// (silme beklemede) açma/oluşturma `PermissionDenied` döner; bu bir çekişmedir, kısa
/// beklemeyle yeniden denenir.
fn is_transient(error: &LockError) -> bool {
    matches!(error, LockError::Io { source, .. } if source.kind() == io::ErrorKind::PermissionDenied)
}

fn backoff(attempt: usize) {
    std::thread::sleep(std::time::Duration::from_millis(5 * attempt as u64));
}

/// Bayat ya da bozuk kilidi atomik olarak kenara alır ve siler. Bu arada başkası yeni bir
/// kilit oluşturduysa (beklenen içerik değilse) onu geri koyar ve `false` döner.
fn take_away(lock: &Path, expected_token: Option<&str>) -> Result<bool, LockError> {
    let aside = temp_path(lock, &new_token());
    match fs::rename(lock, &aside) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => return Err(io_error(lock)(source)),
    }
    let stolen = read_lock(&aside);
    let _ = fs::remove_file(&aside);
    match stolen? {
        Stored::Valid(info) if Some(info.token.as_str()) != expected_token => {
            create_with_content(lock, &info)?;
            Ok(false)
        }
        _ => Ok(true),
    }
}

/// Kilidi yeniler; [`REFRESH_INTERVAL`] ile çağrılır. Kilit arada başkasına geçtiyse
/// ya da silindiyse `acquire` kuralları geçerlidir.
pub fn refresh(
    path: &Path,
    user: &str,
    machine: &str,
    now: NaiveDateTime,
) -> Result<LockOutcome, LockError> {
    acquire(path, user, machine, now)
}

/// Kilit bizdeyse siler; silindiyse `true`. Başkasının kilidine dokunmaz.
pub fn release(path: &Path, user: &str, machine: &str) -> Result<bool, LockError> {
    let lock = lock_path(path)?;
    match read_lock(&lock)? {
        Stored::Valid(info) if info.is_owned_by(user, machine) => match fs::remove_file(&lock) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(source) => Err(LockError::Io { path: lock, source }),
        },
        _ => Ok(false),
    }
}

/// Dosyanın düzenleme durumu ([`DEFAULT_STALE_AFTER`] ile). Öncelik: güncel uygulama
/// kilidi, Word sahip dosyası, bayat kilit.
pub fn editing_status(path: &Path, now: NaiveDateTime) -> Result<EditingStatus, LockError> {
    editing_status_with(path, now, DEFAULT_STALE_AFTER)
}

pub fn editing_status_with(
    path: &Path,
    now: NaiveDateTime,
    stale_after: TimeDelta,
) -> Result<EditingStatus, LockError> {
    let app = match read_lock(&lock_path(path)?)? {
        Stored::Valid(info) => Some(info),
        // Bozuk kilit bilgi taşımaz; sahipsiz sayılır ve ilk `acquire` onu kaldırır.
        Stored::Missing | Stored::Corrupt => None,
    };
    if let Some(info) = &app
        && !info.is_stale(now, stale_after)
    {
        return Ok(EditingStatus::App(info.clone()));
    }
    if let Some(owner) = word_owner(path) {
        return Ok(EditingStatus::Word(owner));
    }
    Ok(app.map_or(EditingStatus::Free, EditingStatus::Stale))
}

/// Word sahip dosyasını arar. Ad kuralı: uzantısız ad 8+ karakterse ilk 2 karakter,
/// 7 karakterse ilk karakter `~$` ile değişir; 1–6 karakterse `~$` başa eklenir.
/// 7 karakter durumu kaynakta doğrulanamadığı için iki aday da denenir.
pub fn word_owner(path: &Path) -> Option<WordOwner> {
    let name = path.file_name()?.to_str()?;
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let drops: &[usize] = match stem.chars().count() {
        0 => return None,
        1..=6 => &[0],
        7 => &[1, 2],
        _ => &[2],
    };
    drops.iter().find_map(|&drop| {
        let rest: String = stem.chars().skip(drop).collect();
        let owner = path.with_file_name(format!("~${rest}{extension}"));
        owner.is_file().then(|| WordOwner {
            name: read_owner_name(&owner),
        })
    })
}

/// Sahip dosyası biçimi: 0. bayt ad uzunluğu, 1.. ANSI ad; 54. baytta (u16 LE) uzunluk
/// tekrarı, 56.. UTF-16LE ad. UTF-16 ad tercih edilir; ANSI ad yalnız ASCII ise kullanılır
/// (kod sayfası bilinmez).
fn read_owner_name(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_OWNER_BYTES).read_to_end(&mut bytes).ok()?;
    parse_owner_name(&bytes)
}

pub(crate) fn parse_owner_name(bytes: &[u8]) -> Option<String> {
    const ANSI_FIELD: usize = 53;
    const WIDE_LENGTH: usize = 54;
    const WIDE_NAME: usize = 56;

    let clean = |name: String| {
        let name = name.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        (!name.is_empty()).then(|| name.to_owned())
    };

    let wide = bytes
        .get(WIDE_LENGTH..WIDE_NAME)
        .map(|length| usize::from(u16::from_le_bytes([length[0], length[1]])))
        .filter(|&length| length > 0)
        .and_then(|length| bytes.get(WIDE_NAME..WIDE_NAME + length * 2))
        .and_then(|raw| {
            let units: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16(&units).ok()
        })
        .and_then(clean);
    if wide.is_some() {
        return wide;
    }

    let length = usize::from(*bytes.first()?);
    if length == 0 || length >= ANSI_FIELD {
        return None;
    }
    let ansi = bytes.get(1..1 + length)?;
    ansi.is_ascii()
        .then(|| String::from_utf8_lossy(ansi).into_owned())
        .and_then(clean)
}

fn new_token() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> LockError + '_ {
    move |source| LockError::Io {
        path: path.to_path_buf(),
        source,
    }
}

enum Stored {
    Missing,
    Corrupt,
    Valid(LockInfo),
}

fn read_lock(lock: &Path) -> Result<Stored, LockError> {
    let file = match File::open(lock) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Stored::Missing),
        Err(source) => return Err(io_error(lock)(source)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_LOCK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error(lock))?;
    if bytes.len() as u64 > MAX_LOCK_BYTES {
        return Ok(Stored::Corrupt);
    }
    Ok(serde_json::from_slice(&bytes).map_or(Stored::Corrupt, Stored::Valid))
}

fn temp_path(lock: &Path, token: &str) -> PathBuf {
    let mut name = lock.file_name().map(OsString::from).unwrap_or_default();
    name.push(format!(".{token}.tmp"));
    lock.with_file_name(name)
}

fn write_temp(lock: &Path, info: &LockInfo) -> Result<PathBuf, LockError> {
    let temp = temp_path(lock, &info.token);
    let json = serde_json::to_vec_pretty(info).map_err(|error| LockError::Io {
        path: lock.to_path_buf(),
        source: io::Error::other(error),
    })?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(io_error(&temp))?;
    let written = file.write_all(&json).and_then(|()| file.sync_all());
    if let Err(source) = written {
        let _ = fs::remove_file(&temp);
        return Err(LockError::Io { path: temp, source });
    }
    Ok(temp)
}

/// Kilit yoksa içeriğiyle birlikte atomik oluşturur; varsa `false`.
/// Önce sabit bağ (yarım dosya görünmez), desteklenmiyorsa `create_new`.
fn create_with_content(lock: &Path, info: &LockInfo) -> Result<bool, LockError> {
    let temp = write_temp(lock, info)?;
    let linked = fs::hard_link(&temp, lock);
    let _ = fs::remove_file(&temp);
    match linked {
        Ok(()) => return Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(_) => {}
    }
    let json = serde_json::to_vec_pretty(info).map_err(|error| LockError::Io {
        path: lock.to_path_buf(),
        source: io::Error::other(error),
    })?;
    match OpenOptions::new().write(true).create_new(true).open(lock) {
        Ok(mut file) => {
            file.write_all(&json)
                .and_then(|()| file.sync_all())
                .map_err(io_error(lock))?;
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(source) => Err(io_error(lock)(source)),
    }
}

/// Kilidi geçici dosya + yeniden adlandırma ile değiştirir.
fn replace_with_content(lock: &Path, info: &LockInfo) -> Result<(), LockError> {
    let temp = write_temp(lock, info)?;
    fs::rename(&temp, lock).map_err(|source| {
        let _ = fs::remove_file(&temp);
        LockError::Io {
            path: lock.to_path_buf(),
            source,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner_file(ansi: &[u8], wide: &str) -> Vec<u8> {
        let mut bytes = vec![0u8; 54];
        bytes[0] = ansi.len() as u8;
        bytes[1..1 + ansi.len()].copy_from_slice(ansi);
        let units: Vec<u16> = wide.encode_utf16().collect();
        bytes.extend((units.len() as u16).to_le_bytes());
        bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        bytes.resize(162, 0);
        bytes
    }

    #[test]
    fn sahip_dosyasi_utf16_adi_tercih_edilir() {
        let bytes = owner_file(b"Sukru Ozcan", "Şükrü Özcan");
        assert_eq!(parse_owner_name(&bytes).as_deref(), Some("Şükrü Özcan"));
    }

    #[test]
    fn sahip_dosyasi_yalniz_ansi_ascii_ise_okunur() {
        let mut bytes = vec![0u8; 54];
        bytes[0] = 5;
        bytes[1..6].copy_from_slice(b"Ayse ");
        assert_eq!(parse_owner_name(&bytes).as_deref(), Some("Ayse"));
        // Kod sayfası bilinmeyen ANSI (cp1254 "Ş") okunmaz.
        bytes[1] = 0xDE;
        assert_eq!(parse_owner_name(&bytes), None);
    }

    #[test]
    fn bozuk_ya_da_bos_sahip_dosyasi_ad_vermez() {
        assert_eq!(parse_owner_name(&[]), None);
        assert_eq!(parse_owner_name(&[0; 162]), None);
        assert_eq!(parse_owner_name(&[200, b'a']), None);
        let mut bytes = owner_file(b"", "x");
        bytes.truncate(57);
        assert_eq!(parse_owner_name(&bytes), None);
    }
}
