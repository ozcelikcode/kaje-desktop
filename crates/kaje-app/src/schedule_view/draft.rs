use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};
use kaje_core::schedule::{
    Bulletin, BulletinId, DateChange, DateException, DayPlan, PlanError, ScheduleConfig, WeekPlan,
    validate,
};
use thiserror::Error;

pub(super) const DAYS: [&str; 7] = [
    "Pazartesi",
    "Salı",
    "Çarşamba",
    "Perşembe",
    "Cuma",
    "Cumartesi",
    "Pazar",
];
const TIME_FORMAT: &str = "%H:%M";
pub(super) const DATE_FORMAT: &str = "%d.%m.%Y";

#[derive(Debug, Error)]
pub(crate) enum InputError {
    #[error("Saati SS:DD biçiminde girin (00:00–23:59).")]
    Time,
    #[error("Geçerli bir tarihi GG.AA.YYYY biçiminde girin.")]
    Date,
    #[error("Bu tarih için zaten bir istisna var.")]
    DuplicateDate,
}

pub(crate) fn parse_time(text: &str) -> Result<NaiveTime, InputError> {
    let time = NaiveTime::parse_from_str(text, TIME_FORMAT).map_err(|_| InputError::Time)?;
    (time.format(TIME_FORMAT).to_string() == text)
        .then_some(time)
        .ok_or(InputError::Time)
}

pub(crate) fn parse_date(text: &str) -> Result<NaiveDate, InputError> {
    let date = NaiveDate::parse_from_str(text, DATE_FORMAT).map_err(|_| InputError::Date)?;
    (date.year() > 0 && date.year() <= 9999 && date.format(DATE_FORMAT).to_string() == text)
        .then_some(date)
        .ok_or(InputError::Date)
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct TimeField {
    pub text: String,
    value: Option<NaiveTime>,
}

impl TimeField {
    fn new(time: NaiveTime) -> Self {
        Self {
            text: time.format(TIME_FORMAT).to_string(),
            value: Some(time),
        }
    }

    fn edit(&mut self, text: &str) {
        if text != self.text {
            self.text = text.into();
            self.value = parse_time(text).ok();
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Times {
    pub start: TimeField,
    pub end: TimeField,
}

impl Times {
    fn new(start: NaiveTime, end: NaiveTime) -> Self {
        Self {
            start: TimeField::new(start),
            end: TimeField::new(end),
        }
    }

    fn blank() -> Self {
        let blank = TimeField {
            text: String::new(),
            value: None,
        };
        Self {
            start: blank.clone(),
            end: blank,
        }
    }

    fn edit(&mut self, field: &str, text: &str) {
        match field {
            "start" => self.start.edit(text),
            "end" => self.end.edit(text),
            _ => {}
        }
    }

    fn validate(&self, mut error: impl FnMut(String)) -> Option<(NaiveTime, NaiveTime)> {
        if self.start.value.is_none() {
            error(format!("Başlangıç: {}", InputError::Time));
        }
        if self.end.value.is_none() {
            error(format!("Bitiş: {}", InputError::Time));
        }
        self.start.value.zip(self.end.value)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct BulletinDraft {
    pub id: BulletinId,
    pub name: String,
    pub times: Times,
    pub aliases: String,
    saved_aliases: Vec<String>,
}

impl From<&Bulletin> for BulletinDraft {
    fn from(bulletin: &Bulletin) -> Self {
        Self {
            id: bulletin.id.clone(),
            name: bulletin.name.clone(),
            times: Times::new(bulletin.start, bulletin.end),
            aliases: bulletin.aliases.join(", "),
            saved_aliases: bulletin.aliases.clone(),
        }
    }
}

impl BulletinDraft {
    fn new(id: BulletinId) -> Self {
        Self {
            id,
            name: "Yeni bülten".into(),
            times: Times::blank(),
            aliases: String::new(),
            saved_aliases: Vec::new(),
        }
    }

    fn validate(&self, mut error: impl FnMut(String)) -> Option<Bulletin> {
        let valid_name = !self.name.trim().is_empty();
        if !valid_name {
            error("Bülten adını girin.".into());
        }
        let (start, end) = self.times.validate(error)?;
        valid_name.then(|| Bulletin {
            id: self.id.clone(),
            name: self.name.clone(),
            start,
            end,
            aliases: if self.aliases == self.saved_aliases.join(", ") {
                self.saved_aliases.clone()
            } else {
                self.aliases
                    .split(',')
                    .map(str::trim)
                    .filter(|alias| !alias.is_empty())
                    .map(str::to_owned)
                    .collect()
            },
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum ChangeDraft {
    Add(BulletinDraft),
    Remove(BulletinId),
    Reschedule(BulletinId, Times),
}

impl From<&DateChange> for ChangeDraft {
    fn from(change: &DateChange) -> Self {
        match change {
            DateChange::Add(bulletin) => Self::Add(bulletin.into()),
            DateChange::Remove(id) => Self::Remove(id.clone()),
            DateChange::Reschedule { id, start, end } => {
                Self::Reschedule(id.clone(), Times::new(*start, *end))
            }
        }
    }
}

impl ChangeDraft {
    pub fn id(&self) -> &BulletinId {
        match self {
            Self::Add(bulletin) => &bulletin.id,
            Self::Remove(id) | Self::Reschedule(id, _) => id,
        }
    }

    fn validate(&self, mut error: impl FnMut(String)) -> Option<DateChange> {
        if self.id().0.is_empty() {
            error("Değişiklik için bir bülten seçin.".into());
        }
        let change = match self {
            Self::Add(bulletin) => DateChange::Add(bulletin.validate(error)?),
            Self::Remove(id) => DateChange::Remove(id.clone()),
            Self::Reschedule(id, times) => {
                let (start, end) = times.validate(error)?;
                DateChange::Reschedule {
                    id: id.clone(),
                    start,
                    end,
                }
            }
        };
        (!self.id().0.is_empty()).then_some(change)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ExceptionDraft {
    pub date: NaiveDate,
    pub changes: Vec<ChangeDraft>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    version: u32,
    week: Vec<(Weekday, Vec<BulletinDraft>)>,
    pub(super) exceptions: Vec<ExceptionDraft>,
}

impl From<&ScheduleConfig> for Draft {
    fn from(plan: &ScheduleConfig) -> Self {
        Self {
            version: plan.version,
            week: plan
                .week
                .days
                .iter()
                .map(|(day, plan)| {
                    (
                        *day,
                        plan.bulletins.iter().map(BulletinDraft::from).collect(),
                    )
                })
                .collect(),
            exceptions: plan
                .exceptions
                .iter()
                .map(|exception| ExceptionDraft {
                    date: exception.date,
                    changes: exception.changes.iter().map(ChangeDraft::from).collect(),
                })
                .collect(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Validation {
    pub plan: Option<ScheduleConfig>,
    pub(super) count: usize,
    day: BTreeMap<(usize, usize), String>,
    pub(super) exceptions: BTreeMap<usize, String>,
    pub(super) changes: BTreeMap<(usize, usize), String>,
}

fn append_error<K: Ord>(errors: &mut BTreeMap<K, String>, key: K, text: &str) {
    let messages = errors.entry(key).or_default();
    if !messages.is_empty() {
        messages.push(' ');
    }
    messages.push_str(text);
}

impl Validation {
    pub fn day_errors(&self, day: usize, row: usize) -> &str {
        self.day.get(&(day, row)).map_or("", String::as_str)
    }

    fn domain_error(&mut self, draft: &Draft, error: PlanError) {
        self.count += 1;
        let (day, ids) = match &error {
            PlanError::InvalidTimeRange { day, id, .. }
            | PlanError::DuplicateBulletinId { day, id } => (day.clone(), vec![id]),
            PlanError::OverlappingBulletins { day, first, second } => {
                (day.clone(), vec![first, second])
            }
            PlanError::UnknownBulletinId { date, id } => {
                (date.format(DATE_FORMAT).to_string(), vec![id])
            }
            _ => return,
        };
        let message = error.to_string();
        if let Some(day_index) = DAYS.iter().position(|&name| name == day) {
            for (index, row) in draft.day(day_index).iter().enumerate() {
                if ids.contains(&&row.id) {
                    append_error(&mut self.day, (day_index, index), &message);
                }
            }
            return;
        }
        for (index, exception) in draft.exceptions.iter().enumerate() {
            if exception.date.format(DATE_FORMAT).to_string() == day {
                append_error(&mut self.exceptions, index, &message);
                for (change_index, change) in exception.changes.iter().enumerate() {
                    if ids.contains(&change.id()) {
                        append_error(&mut self.changes, (index, change_index), &message);
                    }
                }
            }
        }
    }
}

impl Draft {
    pub(super) fn day(&self, index: usize) -> &[BulletinDraft] {
        self.week
            .iter()
            .find(|(day, _)| day.num_days_from_monday() as usize == index)
            .map_or(&[], |(_, rows)| rows)
    }

    fn day_mut(&mut self, index: usize) -> Option<&mut Vec<BulletinDraft>> {
        self.week
            .iter_mut()
            .find(|(day, _)| day.num_days_from_monday() as usize == index)
            .map(|(_, rows)| rows)
    }

    pub(crate) fn edit_bulletin(&mut self, index: usize, row: usize, field: &str, text: &str) {
        if let Some(bulletin) = self.day_mut(index).and_then(|rows| rows.get_mut(row)) {
            match field {
                "name" => bulletin.name = text.into(),
                "aliases" => bulletin.aliases = text.into(),
                _ => bulletin.times.edit(field, text),
            }
        }
    }

    pub(super) fn add_bulletin(&mut self, index: usize) {
        let id = self.next_id();
        if let Some(day) = self.day_mut(index) {
            day.push(BulletinDraft::new(id));
        }
    }

    pub(super) fn remove_bulletin(&mut self, index: usize, row: usize) {
        if let Some(day) = self.day_mut(index)
            && row < day.len()
        {
            day.remove(row);
        }
    }

    pub(super) fn copy_to_weekdays(&mut self, index: usize) {
        let rows = self.day(index).to_vec();
        for (day, bulletins) in &mut self.week {
            if day.num_days_from_monday() < 5 {
                bulletins.clone_from(&rows);
            }
        }
    }

    pub(super) fn add_exception(&mut self, text: &str) -> Result<(), InputError> {
        let date = parse_date(text)?;
        if self
            .exceptions
            .iter()
            .any(|exception| exception.date == date)
        {
            return Err(InputError::DuplicateDate);
        }
        self.exceptions.push(ExceptionDraft {
            date,
            changes: Vec::new(),
        });
        Ok(())
    }

    pub(super) fn add_change(&mut self, index: usize, kind: &str) {
        let change = match kind {
            "add" => ChangeDraft::Add(BulletinDraft::new(self.next_id())),
            "remove" => ChangeDraft::Remove(BulletinId(String::new())),
            "reschedule" => ChangeDraft::Reschedule(BulletinId(String::new()), Times::blank()),
            _ => return,
        };
        if let Some(exception) = self.exceptions.get_mut(index) {
            exception.changes.push(change);
        }
    }

    pub(super) fn edit_change(&mut self, index: usize, row: usize, field: &str, text: &str) {
        let selected = (field == "bulletin")
            .then(|| {
                self.choices(index)
                    .into_iter()
                    .find(|(id, label)| label == text || id.0 == text)
                    .map(|(id, _)| id)
            })
            .flatten();
        if let Some(change) = self
            .exceptions
            .get_mut(index)
            .and_then(|exception| exception.changes.get_mut(row))
        {
            match (change, field) {
                (ChangeDraft::Add(bulletin), "bulletin") => bulletin.name = text.into(),
                (ChangeDraft::Add(bulletin), _) => bulletin.times.edit(field, text),
                (ChangeDraft::Remove(id) | ChangeDraft::Reschedule(id, _), "bulletin") => {
                    *id = selected.unwrap_or_else(|| BulletinId(text.into()));
                }
                (ChangeDraft::Reschedule(_, times), _) => times.edit(field, text),
                _ => {}
            }
        }
    }

    pub(super) fn choices(&self, index: usize) -> Vec<(BulletinId, String)> {
        let Some(exception) = self.exceptions.get(index) else {
            return Vec::new();
        };
        let mut names = BTreeMap::new();
        let day = exception.date.weekday().num_days_from_monday() as usize;
        for bulletin in self.day(day) {
            names.insert(bulletin.id.clone(), bulletin.name.as_str());
        }
        for change in self
            .exceptions
            .iter()
            .filter(|row| row.date == exception.date)
            .flat_map(|row| &row.changes)
        {
            if let ChangeDraft::Add(bulletin) = change {
                names.insert(bulletin.id.clone(), bulletin.name.as_str());
            }
        }
        let mut seen = BTreeSet::new();
        let mut duplicates = BTreeSet::new();
        for &name in names.values() {
            if !seen.insert(name) {
                duplicates.insert(name);
            }
        }
        let mut choices: Vec<_> = names
            .into_iter()
            .map(|(id, name)| {
                let label = if duplicates.contains(name) {
                    format!("{name} ({})", id.0)
                } else {
                    name.into()
                };
                (id, label)
            })
            .collect();
        choices.sort_by(|a, b| a.1.cmp(&b.1));
        choices
    }

    fn next_id(&self) -> BulletinId {
        let used: BTreeSet<_> = self
            .week
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|row| row.id.0.as_str()))
            .chain(
                self.exceptions
                    .iter()
                    .flat_map(|row| row.changes.iter().map(|change| change.id().0.as_str())),
            )
            .collect();
        let mut number = used.len() + 1;
        loop {
            let id = format!("bulten-{number}");
            if !used.contains(id.as_str()) {
                return BulletinId(id);
            }
            number += 1;
        }
    }

    pub(crate) fn validate(&self) -> Validation {
        let mut validation = Validation::default();
        let days = self
            .week
            .iter()
            .map(|(day, rows)| {
                let day_index = day.num_days_from_monday() as usize;
                let mut bulletins: Vec<_> = rows
                    .iter()
                    .enumerate()
                    .filter_map(|(row, bulletin)| {
                        bulletin.validate(|message| {
                            validation.count += 1;
                            append_error(&mut validation.day, (day_index, row), &message);
                        })
                    })
                    .collect();
                bulletins.sort_by_key(|bulletin| bulletin.start);
                (*day, DayPlan { bulletins })
            })
            .collect();
        let exceptions = self
            .exceptions
            .iter()
            .enumerate()
            .map(|(index, exception)| {
                let changes = exception
                    .changes
                    .iter()
                    .enumerate()
                    .filter_map(|(row, change)| {
                        change.validate(|message| {
                            validation.count += 1;
                            append_error(&mut validation.changes, (index, row), &message);
                        })
                    })
                    .collect();
                DateException {
                    date: exception.date,
                    changes,
                }
            })
            .collect::<Vec<_>>();
        let week = WeekPlan { days };
        if let Err(errors) = validate(&week, &exceptions) {
            for error in errors {
                validation.domain_error(self, error);
            }
        }
        if validation.count == 0 {
            validation.plan = Some(ScheduleConfig {
                version: self.version,
                week,
                exceptions,
            });
        }
        validation
    }
}
