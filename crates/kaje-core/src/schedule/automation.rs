//! Otomatik sıralamanın zaman penceresi ve ortak alandaki kaynak seçimi.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use chrono::{NaiveDateTime, Timelike};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

use super::{
    BulletinRecognition, BulletinSlot, ScheduleConfig, Token, day_bulletins, model::minute_of_day,
    normalize_filename, recognize_bulletin,
};
use crate::repo::{
    FileKind, FolderKind, FolderTemplate, RepoError, is_link_or_hidden, is_skipped_name, render,
};

const MAX_DEPTH: u8 = 2;
const MAX_ENTRIES: usize = 10_000;

pub fn due_slot(config: &ScheduleConfig, now: NaiveDateTime, lead: u32) -> Option<BulletinSlot> {
    due_slots(config, now, lead).next()
}

/// Çakışan hazırlık pencereleri başlangıç sırasındadır ve yalnız bugünü kapsar.
pub fn due_slots(
    config: &ScheduleConfig,
    now: NaiveDateTime,
    lead: u32,
) -> impl Iterator<Item = BulletinSlot> {
    let date = now.date();
    day_bulletins(date, &config.week, &config.exceptions)
        .into_iter()
        .map(move |bulletin| BulletinSlot { date, bulletin })
        .filter(move |slot| in_window(slot, now, lead))
}

pub fn in_window(slot: &BulletinSlot, now: NaiveDateTime, lead: u32) -> bool {
    let second = now.num_seconds_from_midnight();
    let start = slot
        .bulletin
        .start
        .num_seconds_from_midnight()
        .saturating_sub(lead.saturating_mul(60));
    let end = (minute_of_day(slot.bulletin.end) + 1) * 60;
    slot.date == now.date() && (start..end).contains(&second)
}

#[derive(Debug, Default)]
pub struct AutoFiles {
    pub ranking: Option<PathBuf>,
    pub news: Vec<PathBuf>,
    pub warnings: Vec<AutoFileWarning>,
}

#[derive(Debug, Error)]
pub enum AutoFileWarning {
    #[error(transparent)]
    Scan(#[from] RepoError),
    #[error("{count} sıralama dosyası bulundu. En yeni dosya seçildi: {selected}")]
    MultipleRanking { count: usize, selected: PathBuf },
}

pub fn collect_bulletin_files(
    root: &Path,
    template: &FolderTemplate,
    slot: &BulletinSlot,
) -> AutoFiles {
    match scan_bulletin(root, template, slot) {
        Ok(files) => files,
        Err(error) => AutoFiles {
            warnings: vec![error.into()],
            ..AutoFiles::default()
        },
    }
}

fn scan_bulletin(
    root: &Path,
    template: &FolderTemplate,
    slot: &BulletinSlot,
) -> Result<AutoFiles, RepoError> {
    let pattern: String = template.pattern().nfc().collect();
    let prefix = pattern
        .split('/')
        .take_while(|level| !level.contains("{tür}"))
        .collect::<Vec<_>>()
        .join("/");
    let mut folder = root.to_owned();
    if !prefix.is_empty() {
        let prefix = FolderTemplate::new(&prefix, template.month_format())?;
        let relative = render(&prefix, slot.date, &slot.bulletin.name, FolderKind::News);
        for level in relative.components() {
            folder.push(level);
            let metadata =
                fs::symlink_metadata(&folder).map_err(|error| scan_error(&folder, error))?;
            if !metadata.is_dir() || is_link_or_hidden(&metadata) {
                return Err(RepoError::Io {
                    operation: "bülten klasörü açma",
                    path: folder,
                    source: std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Normal bir bülten klasörü bekleniyor.",
                    )
                    .into(),
                });
            }
        }
    }

    let mut files = AutoFiles::default();
    let mut ranking = None::<(SystemTime, PathBuf)>;
    let mut ranking_count = 0;
    let mut dirs = vec![(folder, 0)];
    let mut visited = 0;

    while let Some((dir, depth)) = dirs.pop() {
        for entry in fs::read_dir(&dir).map_err(|error| scan_error(&dir, error))? {
            visited += 1;
            if visited > MAX_ENTRIES {
                return Err(RepoError::InvalidInput {
                    reason: "Bülten klasörü tarama sınırını (10.000 öğe) aşıyor.",
                });
            }
            let entry = entry.map_err(|error| scan_error(&dir, error))?;
            let name = entry.file_name();
            if is_skipped_name(&name) {
                continue;
            }
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|error| scan_error(&path, error))?;
            if is_link_or_hidden(&metadata) {
                continue;
            }
            if metadata.is_dir() && depth < MAX_DEPTH {
                dirs.push((path, depth + 1));
            } else if metadata.is_file() && FileKind::from_path(&path) == FileKind::Docx {
                if is_ranking(&name.to_string_lossy(), slot) {
                    let modified = metadata
                        .modified()
                        .map_err(|error| scan_error(&path, error))?;
                    ranking_count += 1;
                    let candidate = (modified, path);
                    if ranking
                        .as_ref()
                        .is_none_or(|previous| candidate > *previous)
                    {
                        ranking = Some(candidate);
                    }
                } else {
                    files.news.push(path);
                }
            }
        }
    }

    files.news.sort();
    files.ranking = ranking.map(|(_, path)| path);
    if let Some(selected) = &files.ranking
        && ranking_count > 1
    {
        files.warnings.push(AutoFileWarning::MultipleRanking {
            count: ranking_count,
            selected: selected.clone(),
        });
    }
    Ok(files)
}

fn scan_error(path: &Path, error: std::io::Error) -> RepoError {
    RepoError::io("bülten klasörü tarama", path, error)
}

fn is_ranking(name: &str, slot: &BulletinSlot) -> bool {
    if name.to_uppercase().contains("DSF") {
        return false;
    }
    normalize_filename(name).tokens.iter().any(
        |token| matches!(token, Token::Word(word) if matches!(word.as_str(), "SIRALAMA" | "SIRALAMASI")),
    ) || matches!(
        recognize_bulletin(name, std::slice::from_ref(&slot.bulletin)),
        BulletinRecognition::Recognized(_)
    )
}
