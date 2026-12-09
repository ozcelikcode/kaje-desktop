//! 10.000 KJ'de sorgu süresi. Çalıştırma:
//! `cargo test --release -p kaje-core search_perf -- --ignored --nocapture`

use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use kaje_core::search::{KjEntry, KjIndex, SourceFile};

const WORDS: &[&str] = &[
    "ŞEHİT",
    "İSTANBUL",
    "GAZZE",
    "AÇIKLAMA",
    "ÇAĞRI",
    "SOYKIRIM",
    "IĞDIR",
    "ÖĞRENCİ",
    "KÜRESEL",
    "EKONOMİ",
    "ANLAŞMA",
    "MÜZAKERE",
    "BÖLGESEL",
    "DEĞERLENDİRME",
    "YAĞIŞ",
    "SEL",
    "FELAKET",
    "HÜKÜMET",
    "MECLİS",
    "TEKLİF",
    "DÜZENLEME",
    "SAĞLIK",
    "RAPOR",
    "ÇOCUK",
];

fn text(seed: usize, words: usize) -> String {
    (0..words)
        .map(|i| WORDS[(seed * 7 + i * 13 + seed / 3) % WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
#[ignore = "release ölçümü"]
fn search_perf() {
    let mut index = KjIndex::new();
    for file in 0..500 {
        let entries = (0..20).map(|i| {
            let seed = file * 20 + i;
            KjEntry {
                upper: format!("{} {seed}", text(seed, 5)),
                lower: text(seed + 1, 12),
                heading: None,
                paragraph: i,
            }
        });
        index.add_file(
            SourceFile {
                path: PathBuf::from(format!("depo/{file:03}.docx")),
                modified: SystemTime::UNIX_EPOCH + Duration::from_secs(file as u64),
                size: 1,
                root_label: "Ortak".into(),
            },
            entries,
        );
    }
    assert_eq!(index.len(), 10_000);

    for query in [
        "",
        "s",
        "sehit",
        "ist gazze",
        "değerlendirme çağrı",
        "oğren",
        "yokboyle",
    ] {
        let mut worst = Duration::ZERO;
        let mut hits = 0;
        for _ in 0..20 {
            let start = Instant::now();
            hits = index.search(query, 50).len();
            worst = worst.max(start.elapsed());
        }
        println!("search_perf query={query:?} hits={hits} worst={worst:?}");
        assert!(worst < Duration::from_millis(20), "{query:?}: {worst:?}");
    }
}
