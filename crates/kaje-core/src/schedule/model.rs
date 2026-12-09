//! Haftalık bülten planı, tarihe özel istisnalar ve TOML yapılandırması.

use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike, Weekday};
use serde::{Deserialize, Deserializer};
use thiserror::Error;
use toml::{Table, Value};

use super::{Bulletin, BulletinId, DateChange, DateException, DayPlan, WeekPlan};

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];
const MAX_TOML_CHARS: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScheduleConfig {
    pub version: u32,
    #[serde(deserialize_with = "deserialize_week")]
    pub week: WeekPlan,
    pub exceptions: Vec<DateException>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            version: 1,
            week: default_week_plan(),
            exceptions: Vec::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum PlanError {
    #[error("Haftalık planda {} günü eksik.", weekday_name(*.day))]
    MissingWeekday { day: Weekday },
    #[error("Haftalık planda {} günü birden fazla kez tanımlanmış.", weekday_name(*.day))]
    DuplicateWeekday { day: Weekday },
    #[error("{day} planında «{}» bülteninin başlangıcı ({start}) bitişinden ({end}) önce olmalıdır.", .id.0)]
    InvalidTimeRange {
        day: String,
        id: BulletinId,
        start: NaiveTime,
        end: NaiveTime,
    },
    #[error("{day} planında «{}» bülten kimliği birden fazla kez kullanılmış.", .id.0)]
    DuplicateBulletinId { day: String, id: BulletinId },
    #[error("{day} planında «{}» ve «{}» bültenleri çakışıyor.", .first.0, .second.0)]
    OverlappingBulletins {
        day: String,
        first: BulletinId,
        second: BulletinId,
    },
    #[error("{} istisnasında «{}» bülteni bulunamadı.", .date.format("%d.%m.%Y"), .id.0)]
    UnknownBulletinId { date: NaiveDate, id: BulletinId },
    #[error("Bülten planı TOML metni {MAX_TOML_CHARS} karakter sınırını aşıyor.")]
    TomlTooLong,
    #[error("Bülten planı TOML yapılandırması okunamadı.")]
    InvalidToml(#[source] toml::de::Error),
    #[error("Bülten planı geçersiz. {}", plan_error_details(.0))]
    InvalidPlan(Vec<PlanError>),
}

pub fn default_week_plan() -> WeekPlan {
    let mut bulletins = Vec::new();
    for (id, name, start, end, extra) in const {
        [
            (
                "hayirli-sabahlar",
                "Hayırlı Sabahlar",
                hm(8, 0),
                hm(10, 50),
                &["SABAH"] as &[_],
            ),
            (
                "ogle-arasi",
                "Öğle Arası",
                hm(12, 0),
                hm(12, 25),
                &["OGLE", "OGLEN"],
            ),
            ("gunun-icinden", "Günün İçinden", hm(13, 0), hm(14, 40), &[]),
            ("gun-ortasi", "Gün Ortası", hm(15, 0), hm(15, 25), &[]),
            (
                "dunya-bulteni",
                "Dünya Bülteni",
                hm(16, 0),
                hm(16, 25),
                &["DUNYA"],
            ),
            (
                "bes-bulteni",
                "5 Bülteni",
                hm(17, 0),
                hm(17, 25),
                &["5 BULTENI", "5 BULTEN"],
            ),
            (
                "ana-habere-dogru",
                "Ana Haber'e Doğru",
                hm(18, 0),
                hm(18, 25),
                &["ANA HABERE DOGRU", "ANA HABERE"],
            ),
            (
                "ana-haber",
                "Ana Haber",
                hm(19, 0),
                hm(19, 50),
                &["ANA HABER"],
            ),
        ]
    } {
        let hour = start.hour();
        let mut aliases = vec![
            name.to_owned(),
            format!("{hour:02}"),
            format!("{hour:02}00"),
            format!("{hour:02}.00"),
            format!("{hour:02}:00"),
        ];
        if hour < 10 {
            aliases.push(hour.to_string());
        }
        aliases.extend(extra.iter().map(|alias| (*alias).to_owned()));
        bulletins.push(Bulletin {
            id: BulletinId(id.into()),
            name: name.into(),
            start,
            end,
            aliases,
        });
    }

    WeekPlan {
        days: WEEKDAYS
            .into_iter()
            .map(|day| {
                (
                    day,
                    DayPlan {
                        bulletins: bulletins.clone(),
                    },
                )
            })
            .collect(),
    }
}

const fn hm(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).expect("varsayılan bülten saati geçerli olmalı")
}

fn weekday_name(day: Weekday) -> &'static str {
    [
        "Pazartesi",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
    ][day.num_days_from_monday() as usize]
}

fn plan_error_details(errors: &[PlanError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn validate(week: &WeekPlan, exceptions: &[DateException]) -> Result<(), Vec<PlanError>> {
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for (day, plan) in &week.days {
        if !seen.insert(*day) {
            errors.push(PlanError::DuplicateWeekday { day: *day });
        }
        validate_day(&plan.bulletins, weekday_name(*day), &mut errors);
    }
    for day in WEEKDAYS {
        if !seen.contains(&day) {
            errors.push(PlanError::MissingWeekday { day });
        }
    }

    let mut changes_by_date = BTreeMap::<_, Vec<_>>::new();
    for exception in exceptions {
        if !exception.changes.is_empty() {
            changes_by_date
                .entry(exception.date)
                .or_default()
                .extend(&exception.changes);
        }
    }
    for (date, changes) in changes_by_date {
        let bulletins = resolve_day(date, week, changes, |id| {
            errors.push(PlanError::UnknownBulletinId {
                date,
                id: id.clone(),
            });
        });
        validate_day(
            &bulletins,
            &date.format("%d.%m.%Y").to_string(),
            &mut errors,
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_day(bulletins: &[Bulletin], day: &str, errors: &mut Vec<PlanError>) {
    let mut ordered: Vec<_> = bulletins.iter().collect();
    ordered.sort_by_key(|bulletin| bulletin.start);

    let mut seen = HashSet::new();
    let mut latest_ending: Option<&Bulletin> = None;
    for bulletin in ordered {
        if !seen.insert(&bulletin.id) {
            errors.push(PlanError::DuplicateBulletinId {
                day: day.into(),
                id: bulletin.id.clone(),
            });
        }
        if bulletin.start >= bulletin.end {
            errors.push(PlanError::InvalidTimeRange {
                day: day.into(),
                id: bulletin.id.clone(),
                start: bulletin.start,
                end: bulletin.end,
            });
            continue;
        }
        if let Some(previous) = latest_ending
            && minute_of_day(bulletin.start) <= minute_of_day(previous.end)
        {
            errors.push(PlanError::OverlappingBulletins {
                day: day.into(),
                first: previous.id.clone(),
                second: bulletin.id.clone(),
            });
        }
        if latest_ending.is_none_or(|previous| bulletin.end > previous.end) {
            latest_ending = Some(bulletin);
        }
    }
}

pub(super) fn minute_of_day(time: NaiveTime) -> u32 {
    time.num_seconds_from_midnight() / 60
}

pub fn day_bulletins(
    date: NaiveDate,
    week: &WeekPlan,
    exceptions: &[DateException],
) -> Vec<Bulletin> {
    let changes = exceptions
        .iter()
        .filter(|exception| exception.date == date)
        .flat_map(|exception| &exception.changes);
    resolve_day(date, week, changes, |_| {})
}

fn resolve_day<'a>(
    date: NaiveDate,
    week: &WeekPlan,
    changes: impl IntoIterator<Item = &'a DateChange>,
    mut unknown_bulletin: impl FnMut(&BulletinId),
) -> Vec<Bulletin> {
    let mut bulletins = week
        .days
        .iter()
        .find(|(day, _)| *day == date.weekday())
        .map(|(_, day)| day.bulletins.clone())
        .unwrap_or_default();

    for change in changes {
        match change {
            DateChange::Add(bulletin) => bulletins.push(bulletin.clone()),
            DateChange::Remove(id) | DateChange::Reschedule { id, .. } => {
                let Some(index) = bulletins.iter().position(|bulletin| bulletin.id == *id) else {
                    unknown_bulletin(id);
                    continue;
                };
                if let DateChange::Reschedule { start, end, .. } = change {
                    bulletins[index].start = *start;
                    bulletins[index].end = *end;
                } else {
                    bulletins.remove(index);
                }
            }
        }
    }
    bulletins.sort_by_key(|bulletin| bulletin.start);
    bulletins
}

pub fn to_toml(config: &ScheduleConfig) -> String {
    let days = config.week.days.iter().map(|(weekday, day)| {
        toml_table([
            ("weekday", weekday.to_string().into()),
            (
                "bulletins",
                Value::Array(day.bulletins.iter().map(bulletin_toml).collect()),
            ),
        ])
    });
    let exceptions = config.exceptions.iter().map(|exception| {
        toml_table([
            ("date", exception.date.to_string().into()),
            (
                "changes",
                Value::Array(exception.changes.iter().map(change_toml).collect()),
            ),
        ])
    });
    let table: Table = [
        ("version".into(), Value::Integer(i64::from(config.version))),
        (
            "week".into(),
            toml_table([("days", Value::Array(days.collect()))]),
        ),
        ("exceptions".into(), Value::Array(exceptions.collect())),
    ]
    .into_iter()
    .collect();
    table.to_string()
}

fn toml_table<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Table(
        entries
            .into_iter()
            .map(|(key, value)| (key.into(), value))
            .collect(),
    )
}

fn bulletin_toml(bulletin: &Bulletin) -> Value {
    toml_table([
        ("id", bulletin.id.0.as_str().into()),
        ("name", bulletin.name.as_str().into()),
        ("start", bulletin.start.to_string().into()),
        ("end", bulletin.end.to_string().into()),
        (
            "aliases",
            Value::Array(
                bulletin
                    .aliases
                    .iter()
                    .map(|alias| alias.as_str().into())
                    .collect(),
            ),
        ),
    ])
}

fn change_toml(change: &DateChange) -> Value {
    let entry = match change {
        DateChange::Add(bulletin) => ("Add", bulletin_toml(bulletin)),
        DateChange::Remove(id) => ("Remove", id.0.as_str().into()),
        DateChange::Reschedule { id, start, end } => (
            "Reschedule",
            toml_table([
                ("id", id.0.as_str().into()),
                ("start", start.to_string().into()),
                ("end", end.to_string().into()),
            ]),
        ),
    };
    toml_table([entry])
}

fn deserialize_week<'de, D: Deserializer<'de>>(deserializer: D) -> Result<WeekPlan, D::Error> {
    #[derive(Deserialize)]
    struct TomlDay {
        weekday: Weekday,
        bulletins: Vec<Bulletin>,
    }
    #[derive(Deserialize)]
    struct TomlWeek {
        days: Vec<TomlDay>,
    }
    let week = TomlWeek::deserialize(deserializer)?;
    Ok(WeekPlan {
        days: week
            .days
            .into_iter()
            .map(|day| {
                (
                    day.weekday,
                    DayPlan {
                        bulletins: day.bulletins,
                    },
                )
            })
            .collect(),
    })
}

pub fn from_toml(input: &str) -> Result<ScheduleConfig, PlanError> {
    if input.chars().take(MAX_TOML_CHARS + 1).count() > MAX_TOML_CHARS {
        return Err(PlanError::TomlTooLong);
    }
    let config: ScheduleConfig = toml::from_str(input).map_err(PlanError::InvalidToml)?;
    validate(&config.week, &config.exceptions).map_err(PlanError::InvalidPlan)?;
    Ok(config)
}
