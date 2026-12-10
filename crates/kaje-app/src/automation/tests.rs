use std::time::{Duration, Instant, SystemTime};

use chrono::NaiveDate;
use kaje_core::schedule::ScheduleConfig;

use super::{FileChanges, ScheduleTracker, Stamp};

#[test]
fn file_size_and_mtime_must_settle_and_failures_can_retry() {
    let at = Instant::now();
    let stamp = |size, seconds| Stamp {
        size,
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
    };
    let original = [stamp(10, 0), stamp(50, 1)];
    let edited = [stamp(11, 0), stamp(50, 1)];
    let still_writing = [stamp(11, 1), stamp(50, 1)];
    let mut changes = FileChanges::default();
    assert!(!changes.observe(&original, Some(&original), at));
    assert!(!changes.observe(&original, Some(&edited), at));
    assert!(!changes.observe(&original, Some(&still_writing), at + Duration::from_secs(5)));
    assert!(!changes.observe(&original, Some(&still_writing), at + Duration::from_secs(6)));
    assert!(changes.observe(&original, Some(&still_writing), at + Duration::from_secs(7)));
    assert!(changes.observe(
        &original,
        Some(&still_writing),
        at + Duration::from_secs(10)
    ));
    assert!(!changes.observe(
        &still_writing,
        Some(&still_writing),
        at + Duration::from_secs(15)
    ));
    assert!(!changes.observe(&original, Some(&edited), at + Duration::from_secs(20)));
    assert!(!changes.observe(&original, None, at + Duration::from_secs(25)));
    assert!(!changes.observe(&original, Some(&edited), at + Duration::from_secs(30)));
}

#[test]
fn schedule_retries_waiting_and_loads_each_slot_once_per_date() {
    let now = NaiveDate::from_ymd_opt(2026, 2, 4)
        .unwrap()
        .and_hms_opt(12, 45, 0)
        .unwrap();
    let schedule = ScheduleConfig::default();
    let mut tracker = ScheduleTracker::default();
    let slot = tracker.pending(&schedule, now, 15).next().unwrap();
    assert_eq!(
        tracker.pending(&schedule, now, 15).next(),
        Some(slot.clone())
    );
    tracker.loaded(slot);
    assert!(tracker.pending(&schedule, now, 15).next().is_none());
    assert!(tracker.watches(now));
    assert!(!tracker.watches(now.date().and_hms_opt(14, 41, 0).unwrap()));
    assert!(
        tracker
            .pending(
                &schedule,
                now.date().succ_opt().unwrap().and_time(now.time()),
                15
            )
            .next()
            .is_some()
    );
}
