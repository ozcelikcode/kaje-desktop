//! 029: DSF (VTR'siz haber) dosyası haber dosyasıyla aynı biçimdedir; sıralamada tam
//! eşleşmeli ("Benzer" değil). Fixture: `tests/fixtures/dsf/make_dsf.py`.

mod common;

use chrono::NaiveDate;
use kaje_core::{
    docx::{Document, Paragraph, ParagraphKind, read_docx_file},
    extract::{extract_blocks, is_dsf_name},
    pipeline::build_bulletin,
    ranking::MatchQuality,
    schedule::{BulletinRecognition, ScheduleConfig, day_bulletins, recognize_bulletin},
    xml::{TagCase, XmlHeader},
};

const DSF_HEADLINES: [&str; 3] = [
    "DSÖ'DEN KANSER RAPORU",
    "SUÇA KARIŞAN ÇOCUKLAR!",
    "İSPANYA'DA SOSYAL MEDYA YASAĞI",
];

fn dsf() -> Document {
    read_docx_file(&common::crate_dir().join("tests/fixtures/dsf/DSF.docx")).unwrap()
}

fn ranking(lines: &[&str]) -> Document {
    Document {
        paragraphs: lines
            .iter()
            .map(|line| Paragraph {
                text: (*line).to_owned(),
                kind: ParagraphKind::Normal,
                has_bold_run: false,
                runs: Vec::new(),
            })
            .collect(),
    }
}

fn header() -> XmlHeader {
    XmlHeader {
        id: "00001".into(),
        date: "2026-02-04".into(),
        type_: "NEWS".into(),
        bulletin_time: "13:00:00".into(),
        tag_case: TagCase::Lower,
    }
}

/// Her satır için (tam eşleşme mi, kalite, eşleşen bloğun kaynağı).
fn outcome(news: Vec<(String, Document)>, lines: &[&str]) -> Vec<(bool, MatchQuality, String)> {
    let output = build_bulletin(&news, &ranking(lines), header());
    output
        .rows
        .iter()
        .map(|row| {
            let matched = row.matched.as_ref();
            (
                matched.is_some_and(|m| m.exact_match),
                row.quality,
                matched.map_or_else(String::new, |m| {
                    output.extract.blocks[m.item_index].source.clone()
                }),
            )
        })
        .collect()
}

#[test]
fn dsf_file_names_are_news_not_ranking() {
    let schedule = ScheduleConfig::default();
    let date = NaiveDate::from_ymd_opt(2026, 2, 4).unwrap();
    let bulletins = day_bulletins(date, &schedule.week, &schedule.exceptions);
    for name in [
        "DSF.docx",
        "dsf.docx",
        "Dsf.docx",
        "DSF 2.docx",
        "04 ŞUBAT DSF.docx",
    ] {
        assert_eq!(
            recognize_bulletin(name, &bulletins),
            BulletinRecognition::Unknown,
            "{name}"
        );
        assert!(is_dsf_name(name), "{name}");
    }
    assert!(!is_dsf_name("04 ŞUBAT 2026.docx"));
}

#[test]
fn dsf_blocks_are_extracted_like_news() {
    let result = extract_blocks(&dsf(), "DSF.docx");
    let headlines: Vec<_> = result.blocks.iter().map(|b| b.headline.as_str()).collect();
    assert_eq!(headlines.len(), 3, "{headlines:?}");
    assert_eq!(&headlines[..2], &DSF_HEADLINES[..2]);
    // Kısa başlık (≤ 15 karakter) legacy kuralıyla başlık sayılmaz; ilk büyük harfli
    // uzun satır başlık olur, ilk KJ alıntıdır.
    assert!(headlines[2].starts_with("İSPANYA'DA 16 YAŞIN"));
    assert_eq!(
        result.blocks[2].match_headline,
        "\"BU DURUM GÖRMEZDEN GELİNEMEZ\""
    );
    assert!(result.blocks.iter().all(|block| block.is_dsf()));
    assert_eq!(
        result
            .blocks
            .iter()
            .map(|b| b.kj_lines.len())
            .sum::<usize>(),
        9
    );
}

#[test]
fn dsf_stories_match_exactly_even_with_short_headline() {
    let rows = outcome(vec![("DSF.docx".into(), dsf())], &DSF_HEADLINES);
    for (index, (exact, quality, source)) in rows.iter().enumerate() {
        assert!(*exact, "satır {index}: {rows:?}");
        assert_eq!(*quality, MatchQuality::Exact, "satır {index}");
        assert_eq!(source, "DSF.docx");
    }
}

#[test]
fn dsf_and_vtr_markers_in_ranking_lines_are_ignored_for_matching() {
    let lines = [
        "DSÖ'DEN KANSER RAPORU (DSF)",
        "DSF: SUÇA KARIŞAN ÇOCUKLAR!",
        "İSPANYA'DA SOSYAL MEDYA YASAĞI - dsf",
    ];
    let rows = outcome(vec![("dsf.docx".into(), dsf())], &lines);
    assert!(
        rows.iter()
            .all(|(exact, quality, _)| *exact && *quality == MatchQuality::Exact),
        "{rows:?}"
    );
    for marked in [
        "[DSF] DSÖ'DEN KANSER RAPORU",
        "DSF - DSÖ'DEN KANSER RAPORU",
        "DSÖ'DEN KANSER RAPORU / VTR",
        "VTR: DSÖ'DEN KANSER RAPORU",
        "DSÖ'DEN KANSER RAPORU DSF",
    ] {
        let rows = outcome(vec![("DSF.docx".into(), dsf())], &[marked]);
        assert!(rows[0].0, "{marked}");
    }
    // İşaret başlığın içindeyse ya da başlığın kendisiyse dokunulmaz.
    let rows = outcome(vec![("DSF.docx".into(), dsf())], &["DSF", "DSFX RAPORU"]);
    assert!(rows.iter().all(|(exact, _, _)| !exact), "{rows:?}");
}

#[test]
fn dsf_next_to_main_news_file_matches_its_own_blocks() {
    let main = common::paths(&common::crate_dir().join("../../samples/word"), "docx")
        .into_iter()
        .find(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("04 ") && name.ends_with("UBAT 2026.docx")
        })
        .unwrap();
    let main = read_docx_file(&main).unwrap();
    // Ana dosyadan bu üç haberi çıkar: DSF dosyasındaki bloklar kullanılmalı.
    let mut paragraphs = Vec::new();
    let mut skip = false;
    for paragraph in main.paragraphs {
        if paragraph.text.contains("***") {
            skip = false;
        } else if DSF_HEADLINES.contains(&paragraph.text.trim()) {
            skip = true;
            paragraphs.pop();
            continue;
        }
        if !skip {
            paragraphs.push(paragraph);
        }
    }
    let main = Document { paragraphs };
    let golden: serde_json::Value =
        serde_json::from_str(include_str!("golden/04-subat-siralama-esleme.json")).unwrap();
    let lines: Vec<&str> = golden["panel3"]["news_lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect();
    let rows = outcome(
        vec![
            ("04 ŞUBAT 2026.docx".into(), main),
            ("DSF.docx".into(), dsf()),
        ],
        &lines,
    );
    for (line, (exact, quality, source)) in lines.iter().zip(&rows) {
        if DSF_HEADLINES.contains(line) {
            assert!(
                *exact && *quality == MatchQuality::Exact,
                "{line}: {quality:?}"
            );
            assert_eq!(source, "DSF.docx", "{line}");
        } else {
            assert_eq!(source, "04 ŞUBAT 2026.docx", "{line}");
        }
    }
}

#[test]
fn session_reports_dsf_news_files() {
    use kaje_core::{
        schedule::{Clock, ScheduleConfig},
        session::{RankingSession, SessionSettings},
    };

    struct Fixed;
    impl Clock for Fixed {
        fn now(&self) -> chrono::NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, 2, 4)
                .unwrap()
                .and_hms_opt(12, 30, 0)
                .unwrap()
        }
    }
    let settings = SessionSettings {
        schedule: ScheduleConfig::default(),
        tag_case: TagCase::Lower,
        type_: "NEWS".into(),
        template_id: "00001".into(),
    };
    let mut session = RankingSession::new(settings, Box::new(Fixed));
    session.add_news("04 ŞUBAT 2026.docx", ranking(&[]));
    session.add_news("dsf.docx", dsf());
    let files = session.news_files();
    assert_eq!(files.len(), 2);
    assert_eq!(files[1].name, "dsf.docx");
    assert_eq!(files[1].id, session.news_ids()[1]);
    assert_eq!(
        files.iter().map(|file| file.is_dsf()).collect::<Vec<_>>(),
        [false, true]
    );
    session.set_ranking("13 SIRALAMA.docx", ranking(&DSF_HEADLINES), Fixed.now());
    assert!(
        session
            .rows()
            .iter()
            .all(|row| row.quality == MatchQuality::Exact),
        "{:?}",
        session.rows()
    );
}
