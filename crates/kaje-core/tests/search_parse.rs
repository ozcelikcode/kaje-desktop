//! KJ Arama ayrıştırıcısı: örnek DOCX sayımları, dört düzen, TXT kodlamaları.

mod common;

use std::{fs, path::PathBuf};

use kaje_core::{
    repo::FileKind,
    search::{KjEntry, SearchError, decode_txt, parse_file, parse_paragraphs},
};

/// Örnek dosya adları checkout'a göre NFC/NFD ya da bozuk kodlamalı gelebilir;
/// yalnız ASCII parçalarla eşleştir.
fn sample(start: &str, end: &str) -> PathBuf {
    let dir = common::crate_dir().join("../../samples/word");
    let found: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with(start) && name.ends_with(end)
        })
        .collect();
    assert_eq!(found.len(), 1, "{start}…{end}: {found:?}");
    found.into_iter().next().unwrap()
}

fn entry(upper: &str, lower: &str, heading: Option<&str>, paragraph: usize) -> KjEntry {
    KjEntry {
        upper: upper.into(),
        lower: lower.into(),
        heading: heading.map(Into::into),
        paragraph,
    }
}

/// Elle sayım: her dosyadaki `KJ:` ve `ALT_KJ` satırları; `ÜST_KJ`/`BAŞLIK` yalnız
/// alt KJ'si yoksa kayıt üretir (örneklerde hepsinin altı var). Hiçbir dosyada
/// tekrar eden (üst, alt) çifti yok.
#[test]
fn sample_docx_entry_counts() {
    let cases = [
        ("04 ", "UBAT 2026.docx", 64),
        ("05 ", "UBAT 2026.docx", 17),
        ("D", "NYA AJANDASI KJ'LER.docx", 18),
        ("HAFTA BA", "I 13.07.2026.docx", 18),
        ("REHBER'DE G", "NDEM 03.07.2026.docx", 23),
        ("REHBER'DE G", "NDEM 17.07.2026.docx", 19),
        ("04-SUBAT-SIRALAMA", ".docx", 0),
    ];
    for (start, end, expected) in cases {
        let entries = parse_file(&sample(start, end), FileKind::Docx).unwrap();
        assert_eq!(entries.len(), expected, "{start}…{end}");
    }
}

#[test]
fn sample_layouts_have_expected_fields() {
    let legacy = parse_file(&sample("04 ", "UBAT 2026.docx"), FileKind::Docx).unwrap();
    assert_eq!(legacy[0].upper, "EGE'DE GÖÇMEN FACİASI");
    assert_eq!(
        legacy[0].lower,
        "YUNANİSTAN SAHİL GÜVENLİK GEMİSİ, GÖÇMENLERİ TAŞIYAN BOTLA ÇARPIŞTI: 14 ÖLÜ"
    );
    assert_eq!(legacy[0].heading.as_deref(), Some("EGE'DE GÖÇMEN FACİASI"));
    assert_eq!(legacy[1].heading.as_deref(), Some("FAS’TA SEL FELAKETİ"));

    let single = parse_file(&sample("D", "NYA AJANDASI KJ'LER.docx"), FileKind::Docx).unwrap();
    assert_eq!(
        single[0],
        entry(
            "RESMİ ANLAŞMA'NIN İMZASI 19 HAZİRAN'DA İSVİÇRE'DE ATILACAK",
            "",
            Some("ABD VE İRAN ANLAŞTI"),
            1
        )
    );
    assert_eq!(
        single[2].upper,
        "ABD–İRAN ANLAŞMASI KALICI MI, YOKSA GEÇİCİ BİR ATEŞKES Mİ?"
    );
    assert_eq!(single[2].lower, "");
    assert_eq!(
        single[7].heading.as_deref(),
        Some("ANLAŞMA, İŞGAL REJİMİNİ SARSTI!")
    );

    let upper_lower = parse_file(&sample("HAFTA BA", "I 13.07.2026.docx"), FileKind::Docx).unwrap();
    assert_eq!(upper_lower[0].upper, "ABD GERİLİMİ ARTIRIYOR");
    assert_eq!(upper_lower[1].upper, "ABD GERİLİMİ ARTIRIYOR");
    assert_eq!(
        upper_lower[1].lower,
        "ABD SALDIRGANLIĞININ BÖLGESEL VE KÜRESEL YANSIMALARI NASIL OLUR?"
    );
    assert_eq!(
        upper_lower[3].lower,
        "ÖNCESİ-SONRASIYLA 15 TEMMUZ DARBE GİRİŞİMİ VE YAŞANANLAR"
    );

    let title = parse_file(
        &sample("REHBER'DE G", "NDEM 17.07.2026.docx"),
        FileKind::Docx,
    )
    .unwrap();
    assert_eq!(title[0].upper, "AHBAP SORUŞTURMASI YENİDEN SORGULATTI");
    assert_eq!(
        title[0].lower,
        "\"DOĞRULUK\" VE \"DÜRÜSTLÜK\" GİBİ KAVRAMLAR BİR KEZ DAHA GÜNDEM OLDU"
    );
}

#[test]
fn layout_legacy_dash_pipe_and_empty_lower() {
    let entries = parse_paragraphs(&[
        "***",
        "İSTANBUL'DA ŞİDDETLİ YAĞIŞ",
        "SPOT METNİ DE BÜYÜK HARFLE YAZILIR",
        "Gövde metni.",
        "KJ: İSTANBUL'DA YAĞIŞ - ışıklar söndü",
        "kj : SEL | ALT METİN | ATILIR",
        "KJ: BOŞ ALTLI KJ -",
        "KJmetin AYRAÇSIZ ALINMAZ",
        "KJ: İSTANBUL'DA YAĞIŞ - ışıklar söndü",
        "***",
        "IĞDIR'DA KAR KALINLIĞI ARTTI",
        "KJ: IĞDIR – KAR",
    ]);
    let heading = Some("İSTANBUL'DA ŞİDDETLİ YAĞIŞ");
    assert_eq!(
        entries,
        vec![
            entry("İSTANBUL'DA YAĞIŞ", "ışıklar söndü", heading, 4),
            entry("SEL", "ALT METİN", heading, 5),
            entry("BOŞ ALTLI KJ", "", heading, 6),
            entry("IĞDIR", "KAR", Some("IĞDIR'DA KAR KALINLIĞI ARTTI"), 11),
        ]
    );
}

#[test]
fn dash_splits_only_when_spaced_on_at_least_one_side() {
    let cases = [
        (
            "KJ: ABD–İRAN ANLAŞMASI KALICI MI?",
            "ABD–İRAN ANLAŞMASI KALICI MI?",
            "",
        ),
        ("KJ: F-15 İDAMESİ—ONAY", "F-15 İDAMESİ—ONAY", ""),
        ("KJ: X - Y", "X", "Y"),
        ("KJ: X -Y", "X", "Y"),
        ("KJ: X- Y", "X", "Y"),
        ("KJ: X – Y", "X", "Y"),
        ("KJ: X —Y", "X", "Y"),
        (
            "KJ: TÜRK-ALMAN İLİŞKİLERİ - BAKAN KONUŞTU",
            "TÜRK-ALMAN İLİŞKİLERİ",
            "BAKAN KONUŞTU",
        ),
        (
            "KJ: KASR EL-KEBİR- SULAR ALTINDA",
            "KASR EL-KEBİR",
            "SULAR ALTINDA",
        ),
        ("KJ: A -B - C", "A -B", "C"),
        ("KJ: - BAŞTAKİ TİRE", "- BAŞTAKİ TİRE", ""),
        ("KJ: BOŞ ALT -", "BOŞ ALT", ""),
        ("KJ: İRAN-ABD | ALT-METİN", "İRAN-ABD", "ALT-METİN"),
        (
            "KJ: ÇİFT  BOŞLUK   -   ALT  METİN",
            "ÇİFT BOŞLUK",
            "ALT METİN",
        ),
    ];
    for (line, upper, lower) in cases {
        let entries = parse_paragraphs(&[line]);
        assert_eq!(entries, vec![entry(upper, lower, None, 0)], "{line}");
    }
}

#[test]
fn layout_heading_with_single_text_kj() {
    let entries = parse_paragraphs(&[
        "ABD VE İRAN ANLAŞTI",
        "KJ: 60 GÜN İÇERİSİNDE DİĞER KONULAR MÜZAKERE EDİLECEK",
        "KJ: SMOTRİCH: ANLAŞMA KÖTÜDÜR",
        "BÖLGEYİ NE BEKLİYOR?",
        "Kj metin boşlukla ayrılmış",
    ]);
    assert_eq!(
        entries,
        vec![
            entry(
                "60 GÜN İÇERİSİNDE DİĞER KONULAR MÜZAKERE EDİLECEK",
                "",
                Some("ABD VE İRAN ANLAŞTI"),
                1
            ),
            entry(
                "SMOTRİCH: ANLAŞMA KÖTÜDÜR",
                "",
                Some("ABD VE İRAN ANLAŞTI"),
                2
            ),
            entry(
                "metin boşlukla ayrılmış",
                "",
                Some("BÖLGEYİ NE BEKLİYOR?"),
                4
            ),
        ]
    );
}

#[test]
fn layout_upper_with_many_lowers_and_tolerant_labels() {
    let entries = parse_paragraphs(&[
        "ÜST_KJ: ABD GERİLİMİ ARTIRIYOR",
        "ALT_KJ:BOŞLUKSUZ ALT",
        "alt kj :  küçük etiketli alt",
        "UST_KJ: TEK BAŞINA ÜST",
        "Üst_Kj: İKİNCİ ÜST",
        "ALT-KJ: TİRELİ ETİKET",
        "ALT_KJ: BOŞLUKSUZ ALT",
        "ÜST_KJ: SON ÜST",
    ]);
    assert_eq!(
        entries,
        vec![
            entry("ABD GERİLİMİ ARTIRIYOR", "BOŞLUKSUZ ALT", None, 1),
            entry("ABD GERİLİMİ ARTIRIYOR", "küçük etiketli alt", None, 2),
            entry("TEK BAŞINA ÜST", "", None, 3),
            entry("İKİNCİ ÜST", "TİRELİ ETİKET", None, 5),
            entry("İKİNCİ ÜST", "BOŞLUKSUZ ALT", None, 6),
            entry("SON ÜST", "", None, 7),
        ]
    );
}

#[test]
fn layout_title_with_lower() {
    let entries = parse_paragraphs(&[
        "BAŞLIK: AHLAKİ YOZLAŞMANIN NEDENLERİ",
        "ALT_KJ: AHLAKİ KAVRAMLARIN İÇİ NASIL BOŞALTILIYOR?",
        "ALT KJ: GÜVEN DUYGUSU ZEDELENİYOR",
        "***",
        "baslik: ASCII ETİKET",
        "ALT_KJ: İKİNCİ",
        "ALT_KJ: İKİNCİ",
    ]);
    assert_eq!(
        entries,
        vec![
            entry(
                "AHLAKİ YOZLAŞMANIN NEDENLERİ",
                "AHLAKİ KAVRAMLARIN İÇİ NASIL BOŞALTILIYOR?",
                None,
                1
            ),
            entry(
                "AHLAKİ YOZLAŞMANIN NEDENLERİ",
                "GÜVEN DUYGUSU ZEDELENİYOR",
                None,
                2
            ),
            entry("ASCII ETİKET", "İKİNCİ", None, 5),
        ]
    );
}

#[test]
fn nfd_input_is_stored_as_nfc() {
    let entries = parse_paragraphs(&[
        "S\u{0327}EHI\u{0307}T HABERI\u{0307}",
        "U\u{0308}ST_KJ: S\u{0327}EHI\u{0307}T",
        "ALT_KJ:I\u{0307}STANBUL",
    ]);
    assert_eq!(
        entries,
        vec![entry("ŞEHİT", "İSTANBUL", Some("ŞEHİT HABERİ"), 2)]
    );
}

#[test]
fn empty_and_long_input() {
    assert!(parse_paragraphs(&[]).is_empty());
    assert!(parse_paragraphs(&["", "   ", "KJ:", "KJ:   ", "ALT_KJ:"]).is_empty());
    let long = "Ş".repeat(100_000);
    let line = format!("KJ: {long} - {long}");
    let entries = parse_paragraphs(&[line.as_str()]);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].upper.chars().count(), 100_000);
}

#[test]
fn txt_encodings() {
    let text = "KJ: ŞEHİT ATIF HOCA - IĞDIR'DA ANILDI\r\nÜST_KJ: ÇIĞ\r\nALT_KJ:ÖĞÜT\r\n";
    let expected = vec![
        entry("ŞEHİT ATIF HOCA", "IĞDIR'DA ANILDI", None, 0),
        entry("ÇIĞ", "ÖĞÜT", None, 2),
    ];

    let utf8 = text.as_bytes().to_vec();
    let mut utf8_bom = b"\xEF\xBB\xBF".to_vec();
    utf8_bom.extend_from_slice(text.as_bytes());
    let mut utf16_le = vec![0xFF, 0xFE];
    utf16_le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let mut utf16_be = vec![0xFE, 0xFF];
    utf16_be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    let cp1254: Vec<u8> = text
        .chars()
        .map(|c| match c {
            'Ş' => 0xDE,
            'İ' => 0xDD,
            'Ğ' => 0xD0,
            'Ç' => 0xC7,
            'Ö' => 0xD6,
            'Ü' => 0xDC,
            ascii => u8::try_from(ascii).unwrap(),
        })
        .collect();
    let nfd = "KJ: S\u{0327}EHI\u{0307}T ATIF HOCA - IG\u{0306}DIR'DA ANILDI\r\nU\u{0308}ST_KJ: C\u{0327}IG\u{0306}\r\nALT_KJ:O\u{0308}G\u{0306}U\u{0308}T\r\n";

    let dir = tempfile::tempdir().unwrap();
    for (name, bytes) in [
        ("utf8.txt", utf8),
        ("utf8-bom.txt", utf8_bom),
        ("utf16-le.txt", utf16_le),
        ("utf16-be.txt", utf16_be),
        ("cp1254.txt", cp1254),
        ("nfd.txt", nfd.as_bytes().to_vec()),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, &bytes).unwrap();
        assert_eq!(decode_txt(&bytes).lines().count(), 3, "{name}");
        assert_eq!(
            parse_file(&path, FileKind::Txt).unwrap(),
            expected,
            "{name}"
        );
    }
}

#[test]
fn decode_txt_edge_cases() {
    assert_eq!(decode_txt(b""), "");
    assert_eq!(decode_txt(b"\xFF\xFE"), "");
    assert_eq!(decode_txt(b"\xFF\xFEA\x00\x00"), "A\u{FFFD}");
    assert_eq!(decode_txt(b"\xFE\xFF\xD8\x00"), "\u{FFFD}");
    assert_eq!(decode_txt(b"\x80\xFD\xFE"), "€ış");
}

#[test]
fn file_size_limit_and_errors() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("büyük.txt");
    let file = fs::File::create(&big).unwrap();
    file.set_len(20 * 1024 * 1024 + 1).unwrap();
    assert!(matches!(
        parse_file(&big, FileKind::Txt),
        Err(SearchError::TooLarge { size, .. }) if size == 20 * 1024 * 1024 + 1
    ));

    let broken = dir.path().join("bozuk.docx");
    fs::write(&broken, b"zip degil").unwrap();
    let error = parse_file(&broken, FileKind::Docx).unwrap_err();
    assert!(matches!(error, SearchError::Docx { .. }));
    assert!(error.to_string().contains("Word belgesi"));

    assert!(matches!(
        parse_file(&broken, FileKind::Doc),
        Err(SearchError::Unsupported { .. })
    ));
    assert!(matches!(
        parse_file(&dir.path().join("yok.txt"), FileKind::Txt),
        Err(SearchError::Io { .. })
    ));
}
