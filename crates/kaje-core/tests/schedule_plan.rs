use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use kaje_core::schedule::expected::expected_bulletin;
use kaje_core::schedule::gate::{ScheduleWarning, check_news_file, check_ranking_file};
use kaje_core::schedule::model::{
    PlanError, ScheduleConfig, day_bulletins, default_week_plan, from_toml, to_toml, validate,
};
use kaje_core::schedule::{
    Bulletin, BulletinId, BulletinRecognition, DateChange, DateException, DateRecognition, DayPlan,
    WeekPlan,
};

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 2, day).unwrap()
}

fn time(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
}

fn at(day: u32, hour: u32, minute: u32, second: u32) -> NaiveDateTime {
    date(day).and_hms_opt(hour, minute, second).unwrap()
}

fn id(value: &str) -> BulletinId {
    BulletinId(value.into())
}

fn bulletin(value: &str, hour: u32) -> Bulletin {
    Bulletin {
        id: id(value),
        name: value.into(),
        start: time(hour, 0),
        end: time(hour, 25),
        aliases: vec![],
    }
}

fn day_mut(week: &mut WeekPlan, weekday: Weekday) -> &mut DayPlan {
    &mut week.days.iter_mut().find(|day| day.0 == weekday).unwrap().1
}

fn config(week: WeekPlan, exceptions: Vec<DateException>) -> ScheduleConfig {
    ScheduleConfig {
        version: 1,
        week,
        exceptions,
    }
}

fn empty_week() -> WeekPlan {
    let mut week = default_week_plan();
    for (_, day) in &mut week.days {
        day.bulletins.clear();
    }
    week
}

#[test]
fn default_week_matches_product_table_and_aliases() {
    let week = default_week_plan();
    validate(&week, &[]).unwrap();
    let table: [(_, _, _, _, &[_]); 8] = [
        (
            "hayirli-sabahlar",
            "Hayırlı Sabahlar",
            8,
            (10, 50),
            &["SABAH"],
        ),
        ("ogle-arasi", "Öğle Arası", 12, (12, 25), &["OGLE"]),
        ("gunun-icinden", "Günün İçinden", 13, (14, 40), &[]),
        ("gun-ortasi", "Gün Ortası", 15, (15, 25), &[]),
        ("dunya-bulteni", "Dünya Bülteni", 16, (16, 25), &["DUNYA"]),
        (
            "bes-bulteni",
            "5 Bülteni",
            17,
            (17, 25),
            &["5 BULTENI", "5 BULTEN"],
        ),
        (
            "ana-habere-dogru",
            "Ana Haber'e Doğru",
            18,
            (18, 25),
            &["ANA HABERE DOGRU"],
        ),
        ("ana-haber", "Ana Haber", 19, (19, 50), &["ANA HABER"]),
    ];
    for day in 2..=8 {
        let bulletins = day_bulletins(date(day), &week, &[]);
        assert_eq!(bulletins.len(), table.len());
        for (actual, (key, name, hour, (end_hour, end_minute), extra)) in
            bulletins.iter().zip(table)
        {
            assert_eq!(actual.id, id(key));
            assert_eq!(actual.name, name);
            assert_eq!(actual.start, time(hour, 0));
            assert_eq!(actual.end, time(end_hour, end_minute));
            let required = [
                name.to_string(),
                format!("{hour:02}"),
                hour.to_string(),
                format!("{hour:02}00"),
                format!("{hour:02}.00"),
                format!("{hour:02}:00"),
            ];
            for alias in required
                .iter()
                .map(String::as_str)
                .chain(extra.iter().copied())
            {
                assert!(
                    actual.aliases.iter().any(|value| value == alias),
                    "{key}: {alias}"
                );
            }
        }
    }
}

#[test]
fn expected_bulletin_uses_inclusive_end_minute_and_next_day() {
    let week = default_week_plan();
    for (hour, minute, second, expected_day, start_hour) in [
        (12, 32, 0, 4, 13),
        (13, 10, 0, 4, 13),
        (14, 45, 0, 4, 15),
        (12, 25, 0, 4, 12),
        (12, 25, 59, 4, 12),
        (12, 26, 0, 4, 13),
        (19, 50, 59, 4, 19),
        (19, 51, 0, 5, 8),
    ] {
        let now = at(4, hour, minute, second);
        let slot = expected_bulletin(now, &week, &[]).unwrap();
        assert_eq!(
            (slot.date, slot.bulletin.start),
            (date(expected_day), time(start_hour, 0)),
            "{now}"
        );
    }
}

#[test]
fn saturday_and_date_exceptions_change_only_their_own_days() {
    let mut week = default_week_plan();
    day_mut(&mut week, Weekday::Sat).bulletins = vec![bulletin("hafta-sonu", 10)];
    let exceptions = [
        DateException {
            date: date(4),
            changes: vec![
                DateChange::Remove(id("ogle-arasi")),
                DateChange::Reschedule {
                    id: id("gunun-icinden"),
                    start: time(11, 0),
                    end: time(12, 5),
                },
            ],
        },
        DateException {
            date: date(4),
            changes: vec![DateChange::Add(bulletin("özel", 6))],
        },
    ];
    validate(&week, &exceptions).unwrap();
    let adjusted = day_bulletins(date(4), &week, &exceptions);
    assert_eq!(adjusted[0].id, id("özel"));
    assert_eq!(adjusted[2].id, id("gunun-icinden"));
    assert_eq!(adjusted[2].start, time(11, 0));
    assert!(!adjusted.iter().any(|b| b.id == id("ogle-arasi")));
    assert_eq!(
        expected_bulletin(at(4, 12, 5, 59), &week, &exceptions)
            .unwrap()
            .bulletin
            .start,
        time(11, 0)
    );
    assert_eq!(
        expected_bulletin(at(4, 12, 6, 0), &week, &exceptions)
            .unwrap()
            .bulletin
            .start,
        time(15, 0)
    );
    assert_eq!(
        expected_bulletin(at(5, 12, 5, 0), &week, &exceptions)
            .unwrap()
            .bulletin
            .start,
        time(12, 0)
    );
    assert_eq!(
        expected_bulletin(at(6, 19, 51, 0), &week, &exceptions)
            .unwrap()
            .bulletin
            .start,
        time(10, 0)
    );
    assert_eq!(
        expected_bulletin(at(7, 19, 51, 0), &week, &exceptions)
            .unwrap()
            .bulletin
            .start,
        time(8, 0)
    );
}

#[test]
fn empty_days_stop_at_the_inclusive_fourteen_day_limit() {
    let week = empty_week();
    validate(&week, &[]).unwrap();
    assert!(day_bulletins(date(4), &week, &[]).is_empty());
    assert!(expected_bulletin(at(4, 14, 45, 0), &week, &[]).is_none());
    for (day, expected) in [(18, Some(date(18))), (19, None)] {
        let exceptions = [DateException {
            date: date(day),
            changes: vec![DateChange::Add(bulletin("özel", 8))],
        }];
        assert_eq!(
            expected_bulletin(at(4, 14, 45, 0), &week, &exceptions).map(|slot| slot.date),
            expected
        );
    }
    assert!(expected_bulletin(NaiveDateTime::MAX, &week, &[]).is_none());
}

#[test]
fn wrong_bulletin_warns_but_xml_uses_the_recognized_slot_today() {
    let week = default_week_plan();
    let result = check_ranking_file(
        &BulletinRecognition::Recognized(id("dunya-bulteni")),
        &DateRecognition::Unknown,
        at(4, 14, 45, 0),
        &week,
        &[],
    );
    assert_eq!(result.expected.unwrap().bulletin.start, time(15, 0));
    let xml = result.slot_for_xml.unwrap();
    assert_eq!((xml.date, xml.bulletin.start), (date(4), time(16, 0)));
    assert!(matches!(
        result.warnings.as_slice(),
        [ScheduleWarning::WrongBulletin { .. }]
    ));
    let message = result.warnings[0].to_string();
    assert!(message.contains("15:00 Gün Ortası"));
    assert!(message.contains("16:00 Dünya Bülteni"));
}

#[test]
fn ranking_same_bulletin_uses_expected_slot_even_on_the_next_day() {
    let result = check_ranking_file(
        &BulletinRecognition::Recognized(id("hayirli-sabahlar")),
        &DateRecognition::Recognized(date(4)),
        at(4, 19, 51, 0),
        &default_week_plan(),
        &[],
    );
    assert_eq!(result.slot_for_xml, result.expected);
    assert_eq!(result.slot_for_xml.unwrap().date, date(5));
    assert!(result.warnings.is_empty());
}

#[test]
fn ranking_unknown_and_ambiguous_use_expected_slot_and_warn() {
    let week = default_week_plan();
    for bulletin in [
        BulletinRecognition::Unknown,
        BulletinRecognition::Ambiguous(vec![id("gunun-icinden"), id("gun-ortasi")]),
    ] {
        let result = check_ranking_file(
            &bulletin,
            &DateRecognition::Unknown,
            at(4, 12, 32, 0),
            &week,
            &[],
        );
        assert_eq!(result.slot_for_xml, result.expected);
        assert_eq!(result.slot_for_xml.unwrap().bulletin.start, time(13, 0));
        match bulletin {
            BulletinRecognition::Unknown => {
                assert!(matches!(
                    result.warnings.as_slice(),
                    [ScheduleWarning::BulletinUnknown { .. }]
                ));
                assert!(
                    result.warnings[0]
                        .to_string()
                        .contains("13:00 Günün İçinden")
                );
            }
            _ => {
                assert!(matches!(
                    result.warnings.as_slice(),
                    [ScheduleWarning::Ambiguous(_)]
                ));
                let message = result.warnings[0].to_string();
                assert!(message.contains("13:00 Günün İçinden"));
                assert!(message.contains("15:00 Gün Ortası"));
            }
        }
    }
}

#[test]
fn absent_recognized_slot_warns_and_date_warnings_are_independent() {
    let mut week = default_week_plan();
    let exceptions = [DateException {
        date: date(4),
        changes: vec![DateChange::Remove(id("dunya-bulteni"))],
    }];
    let recognized = BulletinRecognition::Recognized(id("dunya-bulteni"));
    let wrong_date = DateRecognition::Recognized(date(3));
    let result = check_ranking_file(
        &recognized,
        &wrong_date,
        at(4, 14, 45, 0),
        &week,
        &exceptions,
    );
    assert!(result.expected.is_some());
    assert!(result.slot_for_xml.is_none());
    assert!(result.warnings.iter().any(|warning| matches!(warning, ScheduleWarning::NoBulletinToday { got } if *got == id("dunya-bulteni"))));
    assert!(result.warnings.iter().any(|warning| matches!(warning, ScheduleWarning::WrongDate { today, got } if (*today, *got) == (date(4), date(3)))));
    let warnings = check_news_file(&wrong_date, date(4));
    assert_eq!(
        warnings,
        vec![ScheduleWarning::WrongDate {
            today: date(4),
            got: date(3)
        }]
    );
    assert!(
        warnings[0]
            .to_string()
            .contains("dosya: 03.02, bugün: 04.02")
    );
    assert!(check_news_file(&DateRecognition::Unknown, date(4)).is_empty());
    assert!(check_news_file(&DateRecognition::Recognized(date(4)), date(4)).is_empty());

    week.days.clear();
    for recognition in [
        recognized,
        BulletinRecognition::Unknown,
        BulletinRecognition::Ambiguous(vec![]),
    ] {
        let result = check_ranking_file(
            &recognition,
            &wrong_date,
            NaiveDateTime::MAX,
            &week,
            &exceptions,
        );
        assert!(result.expected.is_none());
        assert!(result.slot_for_xml.is_none());
        assert_eq!(result.warnings.len(), 2);
        assert!(
            result
                .warnings
                .iter()
                .all(|warning| !warning.to_string().is_empty())
        );
    }
}

#[test]
fn toml_round_trips_empty_lists_and_each_change_with_unicode() {
    let empty = config(empty_week(), vec![]);
    assert_eq!(from_toml(&to_toml(&empty)).unwrap(), empty);
    let mut special = bulletin("İ ı I i Ş Ğ Ü Ö Ç", 6);
    special.name = "I\u{307} S\u{327} G\u{306} U\u{308} O\u{308} C\u{327}".into();
    special.aliases = vec!["".into(), "İıIiŞĞÜÖÇ".repeat(12_000), "\0\n\"\\\t".into()];
    let configured = config(
        default_week_plan(),
        vec![
            DateException {
                date: date(4),
                changes: vec![
                    DateChange::Add(special),
                    DateChange::Remove(id("ogle-arasi")),
                    DateChange::Reschedule {
                        id: id("gunun-icinden"),
                        start: time(12, 0),
                        end: time(14, 0),
                    },
                ],
            },
            DateException {
                date: date(5),
                changes: vec![],
            },
        ],
    );
    assert_eq!(from_toml(&to_toml(&configured)).unwrap(), configured);
    let extremes = config(
        empty_week(),
        vec![DateException {
            date: NaiveDate::MAX,
            changes: vec![],
        }],
    );
    assert_eq!(from_toml(&to_toml(&extremes)).unwrap(), extremes);
}

#[test]
fn validation_reports_weekday_and_bulletin_errors_in_turkish() {
    let mut week = default_week_plan();
    week.days.retain(|(weekday, _)| *weekday != Weekday::Sun);
    week.days.push((Weekday::Mon, DayPlan::default()));
    let wednesday = &mut day_mut(&mut week, Weekday::Wed).bulletins;
    wednesday.push(Bulletin {
        end: time(1, 0),
        ..bulletin("gece", 23)
    });
    wednesday.push(Bulletin {
        end: time(11, 0),
        ..bulletin("sıfır", 11)
    });
    wednesday.push(bulletin("gun-ortasi", 11));
    wednesday.push(Bulletin {
        start: time(15, 25),
        end: time(15, 50),
        ..bulletin("çakışan", 15)
    });
    let errors = validate(&week, &[]).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::MissingWeekday { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::DuplicateWeekday { .. }))
    );
    assert!(
        errors
            .iter()
            .filter(|error| matches!(error, PlanError::InvalidTimeRange { .. }))
            .count()
            >= 2
    );
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::DuplicateBulletinId { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::OverlappingBulletins { .. }))
    );
    let error = from_toml(&to_toml(&config(week, vec![])))
        .unwrap_err()
        .to_string();
    assert!(error.contains("Pazar"));
    assert!(error.contains("çakış"));
    assert!(error.contains("bitiş"));
}

#[test]
fn validation_applies_changes_in_order_and_checks_the_effective_day() {
    let week = default_week_plan();
    let first = DateException {
        date: date(4),
        changes: vec![
            DateChange::Remove(id("yok")),
            DateChange::Reschedule {
                id: id("başka-yok"),
                start: time(4, 0),
                end: time(5, 0),
            },
            DateChange::Add(bulletin("geçici", 6)),
        ],
    };
    let second = DateException {
        date: date(4),
        changes: vec![
            DateChange::Remove(id("geçici")),
            DateChange::Add(bulletin("gun-ortasi", 7)),
            DateChange::Add(bulletin("çakışma", 8)),
            DateChange::Reschedule {
                id: id("ogle-arasi"),
                start: time(23, 0),
                end: time(1, 0),
            },
        ],
    };
    let errors = validate(&week, &[first, second]).unwrap_err();
    let missing: Vec<_> = errors
        .iter()
        .filter_map(|error| match error {
            PlanError::UnknownBulletinId { id, .. } => Some(id.0.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(missing, ["yok", "başka-yok"]);
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::DuplicateBulletinId { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::OverlappingBulletins { .. }))
    );
    assert!(
        errors
            .iter()
            .any(|error| matches!(error, PlanError::InvalidTimeRange { .. }))
    );
}

#[test]
fn toml_rejects_empty_malformed_and_oversized_text() {
    for input in ["", "version = [", &"İ".repeat(1024 * 1024 + 1)] {
        let message = from_toml(input).unwrap_err().to_string();
        assert!(message.contains("TOML"));
    }
}
