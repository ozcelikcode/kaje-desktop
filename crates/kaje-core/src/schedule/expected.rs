//! Yerel saate göre beklenen bülten.

use chrono::{Local, NaiveDateTime};

use super::model::{day_bulletins, minute_of_day};
use super::{BulletinSlot, Clock, DateException, WeekPlan};

const MAX_LOOKAHEAD_DAYS: usize = 14;

pub fn expected_bulletin(
    now: NaiveDateTime,
    plan: &WeekPlan,
    exceptions: &[DateException],
) -> Option<BulletinSlot> {
    let today = now.date();
    let current_minute = minute_of_day(now.time());
    let dates = std::iter::successors(Some(today), |date| date.succ_opt());
    for date in dates.take(MAX_LOOKAHEAD_DAYS + 1) {
        let bulletin = day_bulletins(date, plan, exceptions)
            .into_iter()
            .find(|bulletin| date != today || minute_of_day(bulletin.end) >= current_minute);
        if let Some(bulletin) = bulletin {
            return Some(BulletinSlot { date, bulletin });
        }
    }
    None
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> NaiveDateTime {
        Local::now().naive_local()
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveTime;

    use super::*;
    use crate::schedule::{BulletinId, DateChange, default_week_plan};

    #[test]
    fn last_representable_minute_can_still_have_a_bulletin() {
        let now = NaiveDateTime::MAX;
        let id = BulletinId("ana-haber".into());
        let exceptions = [DateException {
            date: now.date(),
            changes: vec![DateChange::Reschedule {
                id: id.clone(),
                start: NaiveTime::from_hms_opt(19, 0, 0).unwrap(),
                end: NaiveTime::from_hms_opt(23, 59, 0).unwrap(),
            }],
        }];
        let slot = expected_bulletin(now, &default_week_plan(), &exceptions).unwrap();
        assert_eq!(slot.date, now.date());
        assert_eq!(slot.bulletin.id, id);
    }
}
