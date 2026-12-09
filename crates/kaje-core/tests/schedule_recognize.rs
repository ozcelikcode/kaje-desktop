//! Dosya adından bülten ve tarih tanıma (brief 011).

mod common;

use chrono::{NaiveDate, NaiveTime};
use kaje_core::schedule::{
    Bulletin, BulletinId, BulletinRecognition, DateRecognition, FileKind, recognize_bulletin,
    recognize_date,
};
use unicode_normalization::UnicodeNormalization;

fn bulletin(id: &str, name: &str, hour: u32, end: (u32, u32), extra: &[&str]) -> Bulletin {
    let mut aliases: Vec<String> = [
        format!("{hour:02}"),
        format!("{hour}"),
        format!("{hour:02}00"),
        format!("{hour:02}.00"),
        format!("{hour:02}:00"),
    ]
    .into_iter()
    .collect();
    aliases.extend(extra.iter().map(|s| (*s).to_owned()));
    Bulletin {
        id: BulletinId(id.to_owned()),
        name: name.to_owned(),
        start: NaiveTime::from_hms_opt(hour, 0, 0).unwrap(),
        end: NaiveTime::from_hms_opt(end.0, end.1, 0).unwrap(),
        aliases,
    }
}

/// productContext §2 tablosu + 010 brief'indeki varsayılan alias'lar + müdür kararı 3
/// (`ANA HABERE`, `OGLEN`).
fn default_bulletins() -> Vec<Bulletin> {
    vec![
        bulletin(
            "hayirli-sabahlar",
            "Hayırlı Sabahlar",
            8,
            (10, 50),
            &["SABAH"],
        ),
        bulletin("ogle-arasi", "Öğle Arası", 12, (12, 25), &["OGLE", "OGLEN"]),
        bulletin("gunun-icinden", "Günün İçinden", 13, (14, 40), &[]),
        bulletin("gun-ortasi", "Gün Ortası", 15, (15, 25), &[]),
        bulletin("dunya-bulteni", "Dünya Bülteni", 16, (16, 25), &["DUNYA"]),
        bulletin(
            "bes-bulteni",
            "5 Bülteni",
            17,
            (17, 25),
            &["5 BULTENI", "5 BULTEN"],
        ),
        bulletin(
            "ana-habere-dogru",
            "Ana Haber'e Doğru",
            18,
            (18, 25),
            &["ANA HABERE DOGRU", "ANA HABERE"],
        ),
        bulletin("ana-haber", "Ana Haber", 19, (19, 50), &["ANA HABER"]),
    ]
}

fn rec(id: &str) -> BulletinRecognition {
    BulletinRecognition::Recognized(BulletinId(id.to_owned()))
}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn today() -> NaiveDate {
    ymd(2026, 2, 4)
}

#[test]
fn bulten_vakalari() {
    let bs = default_bulletins();
    let cases: &[(&str, BulletinRecognition)] = &[
        ("HAYIRLI SABAHLAR.docx", rec("hayirli-sabahlar")),
        ("SABAH-SIRALAMA", rec("hayirli-sabahlar")),
        ("HAYIRLI SABAHLR", rec("hayirli-sabahlar")),
        ("8 SIRALAMA", rec("hayirli-sabahlar")),
        ("08 SIRALAMA", rec("hayirli-sabahlar")),
        ("12 BÜLTENİ", rec("ogle-arasi")),
        ("13 SIRALAMA", rec("gunun-icinden")),
        ("15 SIRALAMA", rec("gun-ortasi")),
        ("15 BÜLTENİ", rec("gun-ortasi")),
        ("15 bulteni", rec("gun-ortasi")),
        ("15 BULTNI", rec("gun-ortasi")),
        ("15.00 sıralama", rec("gun-ortasi")),
        ("15:00 SIRALAMA", rec("gun-ortasi")),
        ("15 00 SIRALAMA", rec("gun-ortasi")),
        ("1500", rec("gun-ortasi")),
        ("15_SIRALAMA", rec("gun-ortasi")),
        ("15 SIRALMA", rec("gun-ortasi")),
        ("16 SIRALAMA", rec("dunya-bulteni")),
        ("17 SIRALAMA", rec("bes-bulteni")),
        ("5 BÜLTENİ", rec("bes-bulteni")),
        ("18 SIRALAMA", rec("ana-habere-dogru")),
        ("ANA HABER'E DOĞRU", rec("ana-habere-dogru")),
        ("ANA HABERE DOGRU", rec("ana-habere-dogru")),
        ("ANA HABER SIRALAMA", rec("ana-haber")),
        ("04-SUBAT-SIRALAMA", BulletinRecognition::Unknown),
        ("08 ŞUBAT SIRALAMA", BulletinRecognition::Unknown),
        ("13.07.2026 15 SIRALAMA", rec("gun-ortasi")),
        (
            "12 ve 13 SIRALAMA",
            BulletinRecognition::Ambiguous(vec![
                BulletinId("ogle-arasi".into()),
                BulletinId("gunun-icinden".into()),
            ]),
        ),
        ("5", BulletinRecognition::Unknown),
        ("", BulletinRecognition::Unknown),
    ];
    let mut failures = Vec::new();
    for (name, want) in cases {
        let got = recognize_bulletin(name, &bs);
        println!("BULTEN | `{name}` | {got:?}");
        let nfd: String = name.nfd().collect();
        let got_nfd = recognize_bulletin(&nfd, &bs);
        if &got != want || got_nfd != got {
            failures.push(format!(
                "{name}: want {want:?}, got {got:?}, nfd {got_nfd:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn tarih_vakalari() {
    use FileKind::{News, Ranking};
    let cases: &[(&str, FileKind, Option<NaiveDate>)] = &[
        ("04-SUBAT-SIRALAMA", Ranking, Some(ymd(2026, 2, 4))),
        ("04 ŞUBAT 2026.docx", News, Some(ymd(2026, 2, 4))),
        ("04 \u{fb}UBAT 2026.docx", News, Some(ymd(2026, 2, 4))),
        ("4-Şubat.docx", News, Some(ymd(2026, 2, 4))),
        ("4 Şubat.docx", News, Some(ymd(2026, 2, 4))),
        ("4 SUBT.docx", News, Some(ymd(2026, 2, 4))),
        ("4.docx", News, Some(ymd(2026, 2, 4))),
        ("04", News, Some(ymd(2026, 2, 4))),
        ("4.docx", Ranking, None),
        ("13.07.2026", News, Some(ymd(2026, 7, 13))),
        ("04-02-2026.docx", News, Some(ymd(2026, 2, 4))),
        ("HAFTA BAŞI 13.07.2026", News, Some(ymd(2026, 7, 13))),
        ("31 ŞUBAT", News, None),
        ("05 ŞUBAT 2026", News, Some(ymd(2026, 2, 5))),
        ("REHBER'DE GÜNDEM 03.07.2026", News, Some(ymd(2026, 7, 3))),
        ("13.07.2026 15 SIRALAMA", Ranking, Some(ymd(2026, 7, 13))),
        ("15 SIRALAMA", Ranking, None),
        ("15.00 SIRALAMA", Ranking, None),
        ("10 AĞUSTOS", News, Some(ymd(2025, 8, 10))),
        ("10 TEMMUZ", News, Some(ymd(2026, 7, 10))),
        ("04.02", News, Some(ymd(2026, 2, 4))),
        ("04 ŞUBAT 05 ŞUBAT", News, None),
        ("4 haber 5", News, None),
        ("", News, None),
    ];
    let mut failures = Vec::new();
    for (name, kind, want) in cases {
        let want = want.map_or(DateRecognition::Unknown, DateRecognition::Recognized);
        let got = recognize_date(name, *kind, today());
        println!("TARIH | `{name}` | {kind:?} | {got:?}");
        let nfd: String = name.nfd().collect();
        let got_nfd = recognize_date(&nfd, *kind, today());
        if got != want || got_nfd != got {
            failures.push(format!(
                "{name} {kind:?}: want {want:?}, got {got:?}, nfd {got_nfd:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn ornek_dosya_adlari_diskten() {
    let bs = default_bulletins();
    let expected: &[(&str, Option<NaiveDate>, BulletinRecognition)] = &[
        (
            "04 \u{fb}UBAT 2026",
            Some(ymd(2026, 2, 4)),
            BulletinRecognition::Unknown,
        ),
        (
            "04-SUBAT-SIRALAMA",
            Some(ymd(2026, 2, 4)),
            BulletinRecognition::Unknown,
        ),
        (
            "05 \u{fb}UBAT 2026",
            Some(ymd(2026, 2, 5)),
            BulletinRecognition::Unknown,
        ),
        ("D\u{f6}NYA AJANDASI KJ'LER", None, rec("dunya-bulteni")),
        (
            "HAFTA BA\u{fb}I 13.07.2026",
            Some(ymd(2026, 7, 13)),
            BulletinRecognition::Unknown,
        ),
        (
            "REHBER'DE G\u{f6}NDEM 03.07.2026",
            Some(ymd(2026, 7, 3)),
            BulletinRecognition::Unknown,
        ),
        (
            "REHBER'DE G\u{f6}NDEM 17.07.2026",
            Some(ymd(2026, 7, 17)),
            BulletinRecognition::Unknown,
        ),
    ];
    let root = common::crate_dir().join("../../samples");
    let mut seen = 0;
    for dir in ["word", "pdf"] {
        let entries = std::fs::read_dir(root.join(dir)).expect("samples okunur");
        for entry in entries {
            let path = entry.expect("dizin girdisi").path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !matches!(ext, "docx" | "pdf") {
                continue;
            }
            let raw = path.file_name().and_then(|n| n.to_str()).expect("UTF-8 ad");
            let stem = path.file_stem().and_then(|n| n.to_str()).expect("UTF-8 ad");
            let stem_nfc: String = stem.nfc().collect();
            let (_, want_date, want_bulletin) = expected
                .iter()
                .find(|(n, _, _)| *n == stem_nfc)
                .unwrap_or_else(|| panic!("beklenmeyen örnek: {stem_nfc}"));
            let want_date = want_date.map_or(DateRecognition::Unknown, DateRecognition::Recognized);
            for variant in [raw.to_owned(), raw.nfd().collect(), raw.nfc().collect()] {
                assert_eq!(
                    recognize_date(&variant, FileKind::News, today()),
                    want_date,
                    "{variant}"
                );
                assert_eq!(
                    recognize_bulletin(&variant, &bs),
                    *want_bulletin,
                    "{variant}"
                );
            }
            println!(
                "ORNEK | {dir}/`{raw}` | {:?} | {:?}",
                recognize_date(raw, FileKind::News, today()),
                recognize_bulletin(raw, &bs)
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 9, "samples/word (7) + samples/pdf (2)");
}

/// Müdür kararları 1 ve 3: çelişen bilgi her zaman Ambiguous; tam eşleşme benzerlikten önce.
#[test]
fn mudur_kararlari_bulten() {
    let bs = default_bulletins();
    let amb = |ids: &[&str]| {
        BulletinRecognition::Ambiguous(ids.iter().map(|i| BulletinId((*i).to_owned())).collect())
    };
    let cases: &[(&str, BulletinRecognition)] = &[
        (
            "HAYIRLI SABAHLAR 15",
            amb(&["hayirli-sabahlar", "gun-ortasi"]),
        ),
        ("ANA HABER 18", amb(&["ana-habere-dogru", "ana-haber"])),
        ("HAYIRLI SABAHLAR 08", rec("hayirli-sabahlar")),
        ("ANA HABER'E", rec("ana-habere-dogru")),
        ("ANA HABER'E SIRALAMA", rec("ana-habere-dogru")),
        ("ANA HABER", rec("ana-haber")),
        ("ANA HABER SIRALAMA", rec("ana-haber")),
        ("ANA HABERE DOGRU", rec("ana-habere-dogru")),
        // Uzunluk önce: 3 token'lık benzerlik, 2 token'lık tam `ANA HABER`'i yener.
        ("ANA HABER DOĞRU", rec("ana-habere-dogru")),
        ("ÖĞLEN SIRALAMA", rec("ogle-arasi")),
        ("ÖĞLE SIRALAMA", rec("ogle-arasi")),
    ];
    for (name, want) in cases {
        let got = recognize_bulletin(name, &bs);
        println!("KARAR | `{name}` | {got:?}");
        assert_eq!(&got, want, "{name}");
    }
}

/// Müdür kararı 2: yılsız tarihte today'e en yakın yıl (önceki/aynı/sonraki).
#[test]
fn mudur_karari_yil_simetrik() {
    use FileKind::News;
    let cases: &[(&str, NaiveDate, Option<NaiveDate>)] = &[
        ("02 OCAK", ymd(2026, 12, 30), Some(ymd(2027, 1, 2))),
        ("30 ARALIK", ymd(2026, 1, 2), Some(ymd(2025, 12, 30))),
        ("02.01", ymd(2026, 12, 30), Some(ymd(2027, 1, 2))),
        ("10 AĞUSTOS", ymd(2026, 2, 4), Some(ymd(2025, 8, 10))),
        ("10 TEMMUZ", ymd(2026, 2, 4), Some(ymd(2026, 7, 10))),
        ("04 ŞUBAT", ymd(2026, 2, 4), Some(ymd(2026, 2, 4))),
        ("02 OCAK 2026", ymd(2026, 12, 30), Some(ymd(2026, 1, 2))),
        ("29 ŞUBAT", ymd(2028, 3, 1), Some(ymd(2028, 2, 29))),
        ("29 ŞUBAT", ymd(2026, 2, 4), None),
    ];
    for (name, today, want) in cases {
        let want = want.map_or(DateRecognition::Unknown, DateRecognition::Recognized);
        let got = recognize_date(name, News, *today);
        println!("YIL | `{name}` | today {today} | {got:?}");
        assert_eq!(got, want, "{name} @ {today}");
    }
}

#[test]
fn kotu_girdide_panik_yok() {
    let bs = default_bulletins();
    let long = "ŞUBAT 15 ".repeat(20_000);
    let inputs = [
        "",
        ".",
        "...",
        "!!!---___",
        "📰🎉",
        "15 📰 SIRALAMA",
        "İıIiŞşĞğÜüÖöÇç",
        "99999999999999999999999 ŞUBAT",
        "31.13.2026",
        "00.00.0000",
        "0 ŞUBAT",
        long.as_str(),
    ];
    for input in inputs {
        let _ = recognize_bulletin(input, &bs);
        let _ = recognize_bulletin(input, &[]);
        let _ = recognize_date(input, FileKind::News, today());
        let _ = recognize_date(input, FileKind::Ranking, today());
    }
    assert_eq!(
        recognize_bulletin("15 SIRALAMA", &[]),
        BulletinRecognition::Unknown
    );
    assert_eq!(
        recognize_date("31.13.2026", FileKind::News, today()),
        DateRecognition::Unknown
    );
}

/// Benzerlik eşiğinin bilinen yan etkileri (rapordaki risk listesi). Davranış
/// değişirse bilinçli karar verilsin diye sabitlenir.
#[test]
fn benzerlik_riskleri_belgelenir() {
    let bs = default_bulletins();
    let cases: &[(&str, BulletinRecognition)] = &[
        ("SABAHA KADAR", rec("hayirli-sabahlar")),
        ("DÜNYA AJANDASI", rec("dunya-bulteni")),
        ("DUNYADA BUGUN", BulletinRecognition::Unknown),
        (
            "SABAH 15",
            BulletinRecognition::Ambiguous(vec![
                BulletinId("hayirli-sabahlar".into()),
                BulletinId("gun-ortasi".into()),
            ]),
        ),
        ("HAFTA BAŞI 2026", BulletinRecognition::Unknown),
        ("2000 SIRALAMA", BulletinRecognition::Unknown),
    ];
    for (name, want) in cases {
        let got = recognize_bulletin(name, &bs);
        println!("RISK | `{name}` | {got:?}");
        assert_eq!(&got, want, "{name}");
    }
}
