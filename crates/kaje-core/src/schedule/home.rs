//! Ana sayfanın yayın durumu ve yaklaşan bülten eşikleri.

use std::collections::BTreeSet;

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

use super::{BulletinId, BulletinSlot, ScheduleConfig, day_bulletins, model::minute_of_day};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Past,
    Live,
    Next,
    Waiting,
}

pub fn next_bulletin(
    config: &ScheduleConfig,
    now: NaiveDateTime,
) -> Option<(BulletinSlot, Status)> {
    let dates = std::iter::successors(Some(now.date()), |date| date.succ_opt());
    // Her istisna en fazla bir planlı günü boşaltabilir. Haftalık plan boşsa
    // aradaki boş günleri dolaşmadan yalnızca istisna tarihlerini değerlendir.
    if config
        .week
        .days
        .iter()
        .any(|(_, plan)| !plan.bulletins.is_empty())
    {
        let days = config.exceptions.len().saturating_add(1).saturating_mul(7);
        return dates
            .take(days.saturating_add(1))
            .find_map(|date| first_remaining(config, now, date));
    }

    let dates: BTreeSet<_> = config
        .exceptions
        .iter()
        .map(|exception| exception.date)
        .filter(|&date| date >= now.date())
        .collect();
    dates
        .into_iter()
        .find_map(|date| first_remaining(config, now, date))
}

fn first_remaining(
    config: &ScheduleConfig,
    now: NaiveDateTime,
    date: NaiveDate,
) -> Option<(BulletinSlot, Status)> {
    day_bulletins(date, &config.week, &config.exceptions)
        .into_iter()
        .map(|bulletin| BulletinSlot { date, bulletin })
        .find_map(|slot| {
            let status = bulletin_status(&slot, now, Some(&slot));
            (status != Status::Past).then_some((slot, status))
        })
}

pub fn bulletin_status(
    slot: &BulletinSlot,
    now: NaiveDateTime,
    next: Option<&BulletinSlot>,
) -> Status {
    if slot.date < now.date()
        || (slot.date == now.date() && minute_of_day(slot.bulletin.end) < minute_of_day(now.time()))
    {
        Status::Past
    } else if slot.date.and_time(slot.bulletin.start) <= now {
        Status::Live
    } else if next == Some(slot) {
        Status::Next
    } else {
        Status::Waiting
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulletinNotification {
    pub slot: BulletinSlot,
    pub minutes: u32,
}

impl BulletinNotification {
    fn key(&self) -> (NaiveDate, BulletinId, u32) {
        (self.slot.date, self.slot.bulletin.id.clone(), self.minutes)
    }
}

pub struct NotificationHistory {
    checked_at: NaiveDateTime,
    fired: BTreeSet<(NaiveDate, BulletinId, u32)>,
}

impl NotificationHistory {
    pub fn new(started_at: NaiveDateTime) -> Self {
        Self {
            checked_at: started_at,
            fired: BTreeSet::new(),
        }
    }

    /// Bir sonraki kontrolde bu aralık yeniden değerlendirilmez.
    pub fn advance(&mut self, now: NaiveDateTime, fired: &[BulletinNotification]) {
        self.checked_at = self.checked_at.max(now);
        self.fired.retain(|(date, _, _)| *date >= now.date());
        self.fired
            .extend(fired.iter().map(BulletinNotification::key));
    }
}

/// Son kontrolden bu yana geçilen eşikler. Uygulama açıldığı andan önceki
/// eşikler ve artık yayına girmiş bültenlerin hatırlatmaları atlanır.
pub fn notifications_due(
    config: &ScheduleConfig,
    now: NaiveDateTime,
    last_fired: &NotificationHistory,
    thresholds: &[u32],
) -> Vec<BulletinNotification> {
    if now <= last_fired.checked_at {
        return Vec::new();
    }
    let thresholds: BTreeSet<_> = thresholds.iter().copied().collect();
    let mut due = Vec::new();
    for minutes in thresholds {
        let lead = TimeDelta::minutes(i64::from(minutes));
        // Eşik penceresini başlangıç penceresine kaydır. Böylece gece yarısının
        // ötesindeki yayınlar da bulunur ve tarama yalnız ilgili günleri kapsar.
        let Some(from) = last_fired.checked_at.checked_add_signed(lead) else {
            continue;
        };
        let latest = now.checked_add_signed(lead).unwrap_or(NaiveDateTime::MAX);
        let dates =
            std::iter::successors(Some(from.date().max(now.date())), |date| date.succ_opt());
        for date in dates.take_while(|date| *date <= latest.date()) {
            for bulletin in day_bulletins(date, &config.week, &config.exceptions) {
                let start = date.and_time(bulletin.start);
                let expired = if minutes == 0 {
                    now - start >= TimeDelta::minutes(1)
                } else {
                    start <= now
                };
                if start <= from || start > latest || expired {
                    continue;
                }
                let notice = BulletinNotification {
                    slot: BulletinSlot { date, bulletin },
                    minutes,
                };
                if !last_fired.fired.contains(&notice.key()) {
                    due.push(notice);
                }
            }
        }
    }
    due.sort_by_key(|notice| {
        (
            notice.slot.date.and_time(notice.slot.bulletin.start)
                - TimeDelta::minutes(i64::from(notice.minutes)),
            notice.slot.date,
            notice.slot.bulletin.start,
        )
    });
    due
}

#[cfg(test)]
mod tests {
    use chrono::{Days, NaiveTime};

    use super::*;
    use crate::schedule::{Bulletin, DateChange, DateException};

    fn at(day: u32, time: &str) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_time(NaiveTime::parse_from_str(time, "%H:%M:%S").unwrap())
    }

    fn special_plan(date: NaiveDate, bulletins: &[(&str, &str)]) -> ScheduleConfig {
        let mut config = ScheduleConfig::default();
        for (_, day) in &mut config.week.days {
            day.bulletins.clear();
        }
        config.exceptions.push(DateException {
            date,
            changes: bulletins
                .iter()
                .map(|&(id, start)| {
                    DateChange::Add(Bulletin {
                        id: BulletinId(id.into()),
                        name: id.into(),
                        start: NaiveTime::parse_from_str(start, "%H:%M").unwrap(),
                        end: NaiveTime::from_hms_opt(1, 0, 0).unwrap(),
                        aliases: Vec::new(),
                    })
                })
                .collect(),
        });
        config
    }

    #[test]
    fn live_includes_end_minute_and_tomorrow_is_next_after_last_airing() {
        let config = ScheduleConfig::default();
        let (slot, status) = next_bulletin(&config, at(10, "19:50:59")).unwrap();
        assert_eq!(slot.bulletin.id.0, "ana-haber");
        assert_eq!(status, Status::Live);
        let (slot, status) = next_bulletin(&config, at(10, "19:51:00")).unwrap();
        assert_eq!(slot.date, at(11, "00:00:00").date());
        assert_eq!(slot.bulletin.id.0, "hayirli-sabahlar");
        assert_eq!(status, Status::Next);
    }

    #[test]
    fn exception_only_plan_finds_a_distant_airing_and_handles_empty_plan() {
        let now = at(10, "23:59:59");
        let date = now.date() + Days::new(40);
        let mut config = special_plan(date, &[("Özel yayın", "00:01")]);
        assert_eq!(next_bulletin(&config, now).unwrap().0.date, date);
        config.exceptions.clear();
        assert!(next_bulletin(&config, now).is_none());
    }

    #[test]
    fn separate_thresholds_fire_once_across_midnight_and_restart_skips_past() {
        let config = special_plan(at(11, "00:00:00").date(), &[("Gece", "00:05")]);
        let mut history = NotificationHistory::new(at(10, "23:49:59"));
        let thresholds = [15, 5, 5];
        let now = at(10, "23:50:01");
        let due = notifications_due(&config, now, &history, &thresholds);
        assert_eq!(
            due.iter().map(|item| item.minutes).collect::<Vec<_>>(),
            [15]
        );
        history.advance(now, &due);
        assert!(notifications_due(&config, at(10, "23:50:30"), &history, &thresholds).is_empty());

        let mut restarted = NotificationHistory::new(at(10, "23:58:00"));
        let now = at(11, "00:00:01");
        let due = notifications_due(&config, now, &restarted, &thresholds);
        assert_eq!(due.iter().map(|item| item.minutes).collect::<Vec<_>>(), [5]);
        restarted.advance(now, &due);
        assert!(notifications_due(&config, at(11, "00:01:00"), &restarted, &thresholds).is_empty());
    }

    #[test]
    fn simultaneous_bulletins_are_not_deduplicated_against_each_other() {
        let config = special_plan(at(11, "00:00:00").date(), &[("A", "00:05"), ("B", "00:05")]);
        let mut history = NotificationHistory::new(at(10, "23:49:59"));
        let now = at(10, "23:50:00");
        let due = notifications_due(&config, now, &history, &[15]);
        assert_eq!(
            due.iter()
                .map(|item| item.slot.bulletin.id.0.as_str())
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
        history.advance(now, &due);
        assert!(notifications_due(&config, at(10, "23:50:01"), &history, &[15]).is_empty());

        let rescheduled =
            special_plan(at(11, "00:00:00").date(), &[("A", "00:06"), ("B", "00:06")]);
        assert!(notifications_due(&rescheduled, at(10, "23:51:00"), &history, &[15]).is_empty());
    }

    #[test]
    fn notifications_follow_removals_and_reschedules() {
        let mut config = ScheduleConfig::default();
        config.exceptions.push(DateException {
            date: at(10, "00:00:00").date(),
            changes: vec![
                DateChange::Remove(BulletinId("ana-habere-dogru".into())),
                DateChange::Reschedule {
                    id: BulletinId("ana-haber".into()),
                    start: at(10, "20:00:00").time(),
                    end: at(10, "20:30:00").time(),
                },
            ],
        });
        let history = NotificationHistory::new(at(10, "17:30:00"));
        assert!(notifications_due(&config, at(10, "19:30:00"), &history, &[15, 5]).is_empty());
        let due = notifications_due(&config, at(10, "19:45:00"), &history, &[15, 5]);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].slot.bulletin.id.0, "ana-haber");
        assert_eq!(
            next_bulletin(&config, at(10, "19:59:59")).unwrap().0,
            due[0].slot
        );
    }
}
