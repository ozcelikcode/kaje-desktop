use std::{
    fs,
    time::{Duration, SystemTime},
};

use chrono::{NaiveDate, NaiveDateTime};
use kaje_core::{
    repo::{FolderKind, FolderTemplate, MonthFormat, render},
    schedule::{
        Bulletin, BulletinId, DateChange, DateException, ScheduleConfig,
        automation::{collect_bulletin_files, due_slot},
    },
};
use tempfile::tempdir;

fn at(hour: u32, minute: u32, second: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 2, 4)
        .unwrap()
        .and_hms_opt(hour, minute, second)
        .unwrap()
}

#[test]
fn due_window_includes_lead_and_the_entire_final_minute() {
    let plan = ScheduleConfig::default();
    assert!(due_slot(&plan, at(12, 44, 59), 15).is_none());
    for now in [at(12, 45, 0), at(13, 0, 0), at(14, 40, 59)] {
        assert_eq!(
            due_slot(&plan, now, 15).unwrap().bulletin.id.0,
            "gunun-icinden"
        );
    }
    assert!(due_slot(&plan, at(14, 41, 0), 15).is_none());
    assert!(due_slot(&plan, at(12, 59, 59), 0).is_none());
    assert!(due_slot(&plan, at(13, 0, 0), 0).is_some());
}

#[test]
fn due_window_uses_exceptions_and_does_not_cross_midnight() {
    let mut plan = ScheduleConfig::default();
    let start = at(0, 5, 0);
    plan.exceptions.push(DateException {
        date: start.date(),
        changes: vec![
            DateChange::Add(Bulletin {
                id: BulletinId("gece".into()),
                name: "Gece".into(),
                start: start.time(),
                end: at(0, 15, 0).time(),
                aliases: vec![],
            }),
            DateChange::Remove(BulletinId("gunun-icinden".into())),
        ],
    });
    assert!(
        due_slot(
            &plan,
            start
                .date()
                .pred_opt()
                .unwrap()
                .and_hms_opt(23, 59, 59)
                .unwrap(),
            15
        )
        .is_none()
    );
    assert_eq!(
        due_slot(&plan, at(0, 0, 0), 15).unwrap().bulletin.id.0,
        "gece"
    );
    assert!(due_slot(&plan, at(13, 0, 0), 15).is_none());
}

#[test]
fn collects_news_and_newest_ranking_from_the_bulletin_folder() {
    let root = tempdir().unwrap();
    let slot = due_slot(&ScheduleConfig::default(), at(12, 45, 0), 15).unwrap();
    let template = FolderTemplate::new(
        "{yıl}/{ay}/{gu\u{308}n}/{bülten}/{tu\u{308}r}/Alt",
        MonthFormat::TurkishName,
    )
    .unwrap();
    let prefix =
        FolderTemplate::new("{yıl}/{ay}/{gün}/{bülten}", MonthFormat::TurkishName).unwrap();
    let folder = root.path().join(render(
        &prefix,
        slot.date,
        &slot.bulletin.name,
        FolderKind::News,
    ));
    let old = folder.join("KJ").join("13 SIRALAMA.docx");
    let newest = folder.join("Haber").join("SIRALAMA.docx");
    let news = [
        folder.join("İ ı I i Ş Ğ Ü Ö Ç.docx"),
        folder
            .join("Haber")
            .join("Gu\u{308}ndem")
            .join("Haber 2.DOCX"),
        folder.join("KJ").join("Haber 3.docx"),
        folder.join("Haber").join("13 DSF.docx"),
    ];
    let ignored = [
        folder.join("~$13 SIRALAMA.docx"),
        folder
            .join("Haber")
            .join("Alt")
            .join("Uzak")
            .join("Derin.docx"),
        folder.join("sıralama.txt"),
    ];
    for path in [&old, &newest].into_iter().chain(&news).chain(&ignored) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, []).unwrap();
    }
    fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
        .unwrap();

    let files = collect_bulletin_files(root.path(), &template, &slot);
    assert_eq!(files.ranking.as_deref(), Some(newest.as_path()));
    assert_eq!(files.news.len(), news.len());
    for expected in news {
        let expected = fs::canonicalize(expected).unwrap();
        assert!(
            files
                .news
                .iter()
                .any(|path| fs::canonicalize(path).unwrap() == expected)
        );
    }
    assert_eq!(files.warnings.len(), 1);
    let missing = collect_bulletin_files(&root.path().join("Yok"), &template, &slot);
    assert!(missing.ranking.is_none());
    assert!(missing.news.is_empty());
    assert!(!missing.warnings.is_empty());
}

#[test]
fn empty_and_long_template_inputs_are_safe() {
    assert!(FolderTemplate::new("", MonthFormat::Number).is_err());
    assert!(FolderTemplate::new(&"Ş".repeat(4097), MonthFormat::Number).is_err());
    let root = tempdir().unwrap();
    let slot = due_slot(&ScheduleConfig::default(), at(12, 45, 0), 15).unwrap();
    let template = FolderTemplate::new("{tür}", MonthFormat::Number).unwrap();
    let files = collect_bulletin_files(root.path(), &template, &slot);
    assert!(files.ranking.is_none());
    assert!(files.news.is_empty());
    assert!(files.warnings.is_empty());
}

#[test]
fn confirmed_split_survives_paragraph_insert_and_manual_kj_follows_its_row() {
    use std::path::Path;

    use kaje_core::{
        docx::{Document, Paragraph, ParagraphKind, read_docx_file},
        schedule::Clock,
        session::{MixStatus, RankingSession, SessionSettings},
        xml::TagCase,
    };

    struct ClockAtLoad;
    impl Clock for ClockAtLoad {
        fn now(&self) -> NaiveDateTime {
            at(12, 45, 0)
        }
    }

    let news_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/karisma/karisma-acik.haber.docx");
    let settings = SessionSettings {
        schedule: ScheduleConfig::default(),
        template_id: "00001".into(),
        type_: "NEWS".into(),
        tag_case: TagCase::Lower,
    };
    let mut session = RankingSession::new(settings, Box::new(ClockAtLoad));
    let news_id = session.add_news("ŞĞÜÖÇ.docx", read_docx_file(&news_path).unwrap());
    let paragraph = |text: &str| Paragraph {
        text: text.into(),
        kind: ParagraphKind::Normal,
        has_bold_run: false,
        runs: Vec::new(),
    };
    let ranking = |headlines: &[&str]| Document {
        paragraphs: headlines.iter().map(|title| paragraph(title)).collect(),
    };
    session.set_ranking(
        "13 SIRALAMA.docx",
        ranking(&["İzmir", "Işık"]),
        at(12, 45, 0),
    );
    session
        .assign_manual(0, vec![("İzmir'de".into(), "Yeni gelişme".into())])
        .unwrap();
    let finding = session.mix_findings()[0].key.clone();
    session.undo_auto_split_by_key(&finding).unwrap();

    let mut updated_news = read_docx_file(&news_path).unwrap();
    updated_news.paragraphs.insert(0, paragraph("EDİTÖR:"));
    let changed = session
        .reload_documents(vec![updated_news], Some(ranking(&["Işık", "I\u{307}zmir"])))
        .unwrap();
    assert_eq!(changed, 2);
    assert_eq!(session.news_ids(), &[news_id]);
    assert!(session.manual_pairs(0).is_none());
    assert!(session.manual_pairs(1).is_some());
    let updated = &session.mix_findings()[0];
    assert_ne!(updated.key, finding);
    assert_eq!(updated.status, MixStatus::Undone);

    session
        .reload_documents(
            vec![read_docx_file(&news_path).unwrap()],
            Some(ranking(&["Işık"])),
        )
        .unwrap();
    session
        .reload_documents(
            vec![read_docx_file(&news_path).unwrap()],
            Some(ranking(&["İzmir"])),
        )
        .unwrap();
    assert!(session.manual_pairs(0).is_none());
}
