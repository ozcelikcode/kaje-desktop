//! Haber ve sıralama dosyaları için bilgi amaçlı bülten uyarıları.

use std::fmt;

use chrono::{Datelike, NaiveDate, NaiveDateTime};

use super::expected::expected_bulletin;
use super::model::day_bulletins;
use super::{
    Bulletin, BulletinId, BulletinRecognition, BulletinSlot, DateException, DateRecognition,
    WeekPlan,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankingCheck {
    pub expected: Option<BulletinSlot>,
    pub slot_for_xml: Option<BulletinSlot>,
    pub warnings: Vec<ScheduleWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleWarning {
    WrongBulletin {
        expected: BulletinSlot,
        got: BulletinSlot,
    },
    BulletinUnknown {
        expected: Option<BulletinSlot>,
    },
    /// Görünen aday adları; günlük planda bulunan adayların başlangıç saati de yazılır.
    Ambiguous(Vec<String>),
    WrongDate {
        today: NaiveDate,
        got: NaiveDate,
    },
    NoBulletinToday {
        got: BulletinId,
    },
}

fn bulletin_label(bulletin: &Bulletin) -> String {
    format!("{} {}", bulletin.start.format("%H:%M"), bulletin.name)
}

impl fmt::Display for ScheduleWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongBulletin { expected, got } => write!(
                f,
                "Şu an {} bülteninin sıralamasını almalısınız; yüklenen: {}",
                bulletin_label(&expected.bulletin),
                bulletin_label(&got.bulletin),
            ),
            Self::BulletinUnknown {
                expected: Some(expected),
            } => write!(
                f,
                "Dosya adından bülten tanınamadı; beklenen bülten ({}) kullanıldı",
                bulletin_label(&expected.bulletin),
            ),
            Self::BulletinUnknown { expected: None } => {
                f.write_str("Dosya adından bülten tanınamadı; beklenen bülten bulunamadı")
            }
            Self::Ambiguous(candidates) if candidates.is_empty() => {
                f.write_str("Dosya adındaki bülten belirsiz")
            }
            Self::Ambiguous(candidates) => {
                write!(
                    f,
                    "Dosya adı birden çok bülteni gösteriyor: {}",
                    candidates.join(", ")
                )
            }
            Self::WrongDate { today, got } => {
                let format = if today.year() == got.year() {
                    "%d.%m"
                } else {
                    "%d.%m.%Y"
                };
                write!(
                    f,
                    "Dosya tarihi bugünle uyuşmuyor (dosya: {}, bugün: {})",
                    got.format(format),
                    today.format(format),
                )
            }
            Self::NoBulletinToday { got } => write!(f, "«{}» bülteni bugünkü planda yok", got.0),
        }
    }
}

pub fn check_ranking_file(
    bulletin: &BulletinRecognition,
    date: &DateRecognition,
    now: NaiveDateTime,
    plan: &WeekPlan,
    exceptions: &[DateException],
) -> RankingCheck {
    let today = now.date();
    let expected = expected_bulletin(now, plan, exceptions);
    let mut warnings = Vec::new();
    let slot_for_xml = match bulletin {
        BulletinRecognition::Recognized(id)
            if expected
                .as_ref()
                .is_some_and(|slot| slot.bulletin.id == *id) =>
        {
            expected.clone()
        }
        BulletinRecognition::Recognized(id) => {
            let got = day_bulletins(today, plan, exceptions)
                .into_iter()
                .find(|bulletin| bulletin.id == *id)
                .map(|bulletin| BulletinSlot {
                    date: today,
                    bulletin,
                });

            match (&expected, &got) {
                (Some(expected), Some(got)) => warnings.push(ScheduleWarning::WrongBulletin {
                    expected: expected.clone(),
                    got: got.clone(),
                }),
                (_, None) => warnings.push(ScheduleWarning::NoBulletinToday { got: id.clone() }),
                (None, Some(_)) => {}
            }
            got
        }
        BulletinRecognition::Unknown => {
            warnings.push(ScheduleWarning::BulletinUnknown {
                expected: expected.clone(),
            });
            expected.clone()
        }
        BulletinRecognition::Ambiguous(ids) => {
            let today_bulletins = day_bulletins(today, plan, exceptions);
            let candidates = ids
                .iter()
                .map(|id| {
                    today_bulletins
                        .iter()
                        .find(|bulletin| bulletin.id == *id)
                        .map_or_else(|| id.0.clone(), bulletin_label)
                })
                .collect();
            warnings.push(ScheduleWarning::Ambiguous(candidates));
            expected.clone()
        }
    };
    warnings.extend(check_news_file(date, today));
    RankingCheck {
        expected,
        slot_for_xml,
        warnings,
    }
}

pub fn check_news_file(date: &DateRecognition, today: NaiveDate) -> Vec<ScheduleWarning> {
    match *date {
        DateRecognition::Recognized(got) if got != today => {
            vec![ScheduleWarning::WrongDate { today, got }]
        }
        _ => Vec::new(),
    }
}
