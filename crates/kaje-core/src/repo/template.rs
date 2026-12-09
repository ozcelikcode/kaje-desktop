use std::{ffi::OsStr, path::PathBuf};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use super::{
    RepoError, RepoRoot,
    filesystem::{
        MAX_NAME_CHARS, directory_path, invalid_name_char, is_reserved_windows_name,
        is_system_name, walk_dirs,
    },
};

const MAX_TEMPLATE_CHARS: usize = 4096;
const MONTHS: [&str; 12] = [
    "OCAK", "ŞUBAT", "MART", "NİSAN", "MAYIS", "HAZİRAN", "TEMMUZ", "AĞUSTOS", "EYLÜL", "EKİM",
    "KASIM", "ARALIK",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonthFormat {
    Number,
    TurkishName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    Kj,
    News,
    Design,
}

/// Doğrulanmış göreli klasör düzeni. Klasör seviyeleri eğik çizgiyle ayrılır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTemplate {
    pattern: String,
    levels: Vec<Vec<Part>>,
    month_format: MonthFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Literal(String),
    Year,
    Month,
    Day,
    Bulletin,
    Kind,
}

impl FolderTemplate {
    pub fn new(pattern: &str, month_format: MonthFormat) -> Result<Self, RepoError> {
        if pattern.chars().take(MAX_TEMPLATE_CHARS + 1).count() > MAX_TEMPLATE_CHARS {
            return Err(invalid("Şablon en fazla 4096 karakter olabilir."));
        }
        if pattern.starts_with('\\')
            || matches!(pattern.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])
        {
            return Err(invalid("Şablon depo köküne göre göreli bir yol olmalıdır."));
        }
        let levels = pattern
            .split('/')
            .map(parse_level)
            .collect::<Result<_, _>>()?;
        Ok(Self {
            levels,
            month_format,
            pattern: pattern.to_owned(),
        })
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn month_format(&self) -> MonthFormat {
        self.month_format
    }
}

fn invalid(reason: &'static str) -> RepoError {
    RepoError::InvalidTemplate { reason }
}

fn parse_level(level: &str) -> Result<Vec<Part>, RepoError> {
    let trimmed = level.trim();
    if matches!(trimmed, "" | "." | "..") || is_system_name(OsStr::new(trimmed)) {
        return Err(invalid(
            "Şablon boş, ayrılmış veya göreli üst klasör adı içeriyor.",
        ));
    }
    let mut parts = Vec::new();
    let mut rest = level;
    while let Some((literal, after_brace)) = rest.split_once('{') {
        push_literal(&mut parts, literal)?;
        let (token, tail) = after_brace
            .split_once('}')
            .ok_or_else(|| invalid("Yer tutucunun kapanış ayracı eksik."))?;
        let token: String = token.nfc().collect();
        let part = match token.as_str() {
            "yıl" => Part::Year,
            "ay" => Part::Month,
            "gün" => Part::Day,
            "bülten" => Part::Bulletin,
            "tür" => Part::Kind,
            _ => {
                return Err(invalid(
                    "Yer tutucu yıl, ay, gün, bülten veya tür olmalıdır.",
                ));
            }
        };
        parts.push(part);
        rest = tail;
    }
    push_literal(&mut parts, rest)?;
    if let [Part::Literal(literal)] = parts.as_slice()
        && literal.nfc().take(MAX_NAME_CHARS + 1).count() > MAX_NAME_CHARS
    {
        return Err(invalid("Sabit klasör adı en fazla 255 karakter olabilir."));
    }
    Ok(parts)
}

fn push_literal(parts: &mut Vec<Part>, literal: &str) -> Result<(), RepoError> {
    if literal.contains('}') {
        return Err(invalid("Yer tutucunun açılış ayracı eksik."));
    }
    if !literal.is_empty() {
        parts.push(Part::Literal(literal.to_owned()));
    }
    Ok(())
}

fn sanitize(value: &str) -> String {
    let mut name: String = value
        .nfc()
        .map(|ch| if invalid_name_char(ch) { '_' } else { ch })
        .take(MAX_NAME_CHARS)
        .collect();
    name = name.trim_end_matches([' ', '.']).to_owned();
    if name.is_empty() {
        name.push('_');
    }
    if is_reserved_windows_name(&name)
        || name.starts_with("~$")
        || name.eq_ignore_ascii_case(super::filesystem::TRASH_DIR)
        || name.to_ascii_lowercase().starts_with(".kaje-copy-")
    {
        if name.chars().count() == MAX_NAME_CHARS {
            name.pop();
            name = name.trim_end_matches([' ', '.']).to_owned();
        }
        name.insert(0, '_');
    }
    if name.to_ascii_lowercase().ends_with(".kaje-lock") {
        if name.chars().count() == MAX_NAME_CHARS {
            name.pop();
        }
        name.push('_');
    }
    name
}

/// Şablonu göreli yola dönüştürür. Değişken adlar en fazla 255 karaktere sığdırılır.
pub fn render(
    template: &FolderTemplate,
    date: NaiveDate,
    bulletin: &str,
    kind: FolderKind,
) -> PathBuf {
    let year = format!("{:04}", date.year());
    let month_number = format!("{:02}", date.month());
    let month = match template.month_format {
        MonthFormat::Number => month_number.as_str(),
        MonthFormat::TurkishName => MONTHS[date.month0() as usize],
    };
    let day = format!("{:02}", date.day());
    let kind = match kind {
        FolderKind::Kj => "KJ",
        FolderKind::News => "Haber",
        FolderKind::Design => "Tasarım",
    };
    let mut result = PathBuf::new();
    for level in &template.levels {
        let value = level
            .iter()
            .flat_map(|part| {
                match part {
                    Part::Literal(value) => value.as_str(),
                    Part::Year => &year,
                    Part::Month => month,
                    Part::Day => &day,
                    Part::Bulletin => bulletin,
                    Part::Kind => kind,
                }
                .chars()
            })
            .take(MAX_TEMPLATE_CHARS)
            .collect::<String>();
        result.push(sanitize(&value));
    }
    result
}

pub fn ensure_dir_for(
    root: &RepoRoot,
    template: &FolderTemplate,
    date: NaiveDate,
    bulletin: &str,
    kind: FolderKind,
) -> Result<PathBuf, RepoError> {
    let relative = render(template, date, bulletin, kind);
    let base = directory_path(&root.path)?;
    walk_dirs(&base, &relative, true)?;
    Ok(root.path.join(relative))
}
