//! KJ Arama indeksi: katlama, sıralama ve vurgu aralıkları.

use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

use kaje_core::search::{KjEntry, KjIndex, SearchHit, SourceFile, fold};

#[test]
fn fold_table() {
    let cases = [
        ("ŞEHİT", "sehit"),
        ("sehit", "sehit"),
        ("ISTANBUL", "istanbul"),
        ("İstanbul", "istanbul"),
        ("ıspanak", "ispanak"),
        ("ÇĞIÖŞÜ çğıöşü", "cgiosu cgiosu"),
        ("Kâzım îmân ûmran", "kazim iman umran"),
        ("EGE'DE GÖÇMEN", "ege de gocmen"),
        (
            "  \"DOĞRULUK\" – ve…  DÜRÜSTLÜK!  ",
            "dogruluk ve durustluk",
        ),
        ("S\u{0327}EHI\u{0307}T", "sehit"),
        ("F-15 İDAMESİ, 3 MİLYAR $", "f 15 idamesi 3 milyar"),
        ("a_b/c\\d|e", "a b c d e"),
        ("", ""),
        ("  ...  ", ""),
        ("UNICEF UNİCEF", "unicef unicef"),
        ("Ğ\u{FEFF}Ü\u{00A0}Ş", "g u s"),
    ];
    for (input, expected) in cases {
        assert_eq!(fold(input), expected, "{input:?}");
    }
}

fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
}

fn source(path: &str, secs: u64) -> SourceFile {
    SourceFile {
        path: PathBuf::from(path),
        modified: at(secs),
        size: 1,
        root_label: "Ortak".into(),
    }
}

fn kj(upper: &str, lower: &str, paragraph: usize) -> KjEntry {
    KjEntry {
        upper: upper.into(),
        lower: lower.into(),
        heading: None,
        paragraph,
    }
}

fn uppers(hits: &[SearchHit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.entry.upper.as_str()).collect()
}

fn sample_index() -> KjIndex {
    let mut index = KjIndex::new();
    index.add_file(
        source("eski.docx", 100),
        [
            kj("ŞEHİD ATIF HOCA ANILDI", "İSKİLİPLİ ATIF HOCA", 3),
            kj("GAZZE AÇIKLAMASI", "BM'DEN ATIF YAPILDI", 7),
            kj("MATIFLAR", "", 9),
        ],
    );
    index.add_file(
        source("yeni.docx", 200),
        [
            kj("İSTANBUL'DA YAĞIŞ", "ATIF HOCA SÖZLERİ", 1),
            kj("HABER", "ŞEHİD ATIF HOCA ANILDI", 2),
        ],
    );
    index
}

#[test]
fn ranking_phrase_then_prefix_then_substring() {
    let index = sample_index();

    // "atif hoca" tam ifade: üç kayıt; ÜST'te eşleşen önde, sonra yeni dosya.
    let hits = index.search("atıf hoca", 10);
    assert_eq!(
        uppers(&hits),
        ["ŞEHİD ATIF HOCA ANILDI", "İSTANBUL'DA YAĞIŞ", "HABER"]
    );

    // Tek token: kelime öneki alt dizeden önce.
    let hits = index.search("ATIF", 10);
    assert_eq!(
        uppers(&hits),
        [
            "ŞEHİD ATIF HOCA ANILDI",
            "İSTANBUL'DA YAĞIŞ",
            "HABER",
            "GAZZE AÇIKLAMASI",
            "MATIFLAR",
        ]
    );

    // Tam ifade, sırası karışık token'lardan önce.
    let hits = index.search("hoca atif", 10);
    assert_eq!(hits.len(), 3);
    let hits = index.search("şehid anıldı", 10);
    assert_eq!(uppers(&hits), ["ŞEHİD ATIF HOCA ANILDI", "HABER"]);
}

#[test]
fn short_tokens_only_match_word_starts() {
    let index = sample_index();
    assert_eq!(uppers(&index.search("at", 10)).len(), 4);
    assert!(index.search("ti", 10).is_empty());
    assert_eq!(uppers(&index.search("tif", 10)).len(), 5);
    assert!(index.search("yok", 10).is_empty());
    assert!(index.search("gazze yok", 10).is_empty());
}

#[test]
fn empty_query_returns_newest_files_first() {
    let index = sample_index();
    let hits = index.search("   ", 3);
    assert_eq!(
        uppers(&hits),
        ["İSTANBUL'DA YAĞIŞ", "HABER", "ŞEHİD ATIF HOCA ANILDI"]
    );
    assert!(hits.iter().all(|hit| hit.upper_ranges.is_empty()));
    assert!(index.search("", 0).is_empty());
    assert!(KjIndex::new().search("atif", 10).is_empty());
}

#[test]
fn hit_carries_source_info() {
    let index = sample_index();
    let hit = &index.search("istanbul", 1)[0];
    assert_eq!(hit.source, PathBuf::from("yeni.docx"));
    assert_eq!(hit.root_label, "Ortak");
    assert_eq!(hit.modified, at(200));
    assert_eq!(hit.entry.paragraph, 1);
}

#[test]
fn highlight_ranges_are_original_char_indices() {
    let mut index = KjIndex::new();
    index.add_file(
        source("a.txt", 1),
        [
            kj("ŞEHİT İSTANBUL'DA", "İŞÇİLER ŞEHİTLER İÇİN", 0),
            kj("S\u{0327}EHI\u{0307}T", "", 1),
        ],
    );

    let hits = index.search("sehit", 10);
    assert_eq!(hits.len(), 2);
    let hit = &hits[0];
    assert_eq!(hit.upper_ranges, vec![0..5]);
    assert_eq!(hit.lower_ranges, vec![8..13]);
    let chars: Vec<char> = hit.entry.lower.chars().collect();
    assert_eq!(chars[8..13].iter().collect::<String>(), "ŞEHİT");

    // NFD orijinal: birleşik işaretler aralığa dahil.
    assert_eq!(hits[1].upper_ranges, vec![0..7]);

    let hit = &index.search("istanbul işçi", 10)[0];
    assert_eq!(hit.upper_ranges, vec![6..14]);
    assert_eq!(hit.lower_ranges, vec![0..4]);

    // Bitişik/çakışan aralıklar birleşir.
    let hit = &index.search("şehi ehit", 10)[0];
    assert_eq!(hit.upper_ranges, vec![0..5]);
}
