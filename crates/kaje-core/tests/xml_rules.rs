//! XML yazma kuralları, render biçimi, manuel KJ ve D16 testleri.
use kaje_core::{
    docx::{Document, Paragraph, ParagraphKind},
    pipeline::build_bulletin,
    ranking::MatchQuality,
    text::js_trim,
    xml::{
        BulletinXml, ManualKjError, RowOutput, TagCase, XmlHeader, XmlItem, manual_items,
        new_template_id, render,
    },
};

fn header(tag_case: TagCase) -> XmlHeader {
    XmlHeader {
        id: "00042".to_owned(),
        date: "2026-02-04".to_owned(),
        type_: "NEWS".to_owned(),
        bulletin_time: "13:00:00".to_owned(),
        tag_case,
    }
}

fn bulletin(tag_case: TagCase, rows: Vec<RowOutput>) -> BulletinXml {
    BulletinXml {
        header: header(tag_case),
        rows,
    }
}

fn item(no: &str, upper: &str, lower: &str) -> XmlItem {
    XmlItem::new(no, upper, lower).unwrap()
}

fn p(text: &str) -> Paragraph {
    Paragraph {
        text: text.to_owned(),
        kind: ParagraphKind::Normal,
        has_bold_run: false,
        runs: Vec::new(),
    }
}

fn doc(lines: &[&str]) -> Document {
    Document {
        paragraphs: lines.iter().map(|line| p(line)).collect(),
    }
}

/// Ayrıştırılmış XML'den `(no, üst, alt)` listesi.
fn parsed_items(xml: &str, news: &str, no: &str) -> Vec<(String, String, String)> {
    let doc = roxmltree::Document::parse(xml).expect("iyi biçimli XML");
    doc.descendants()
        .filter(|n| n.has_tag_name(news))
        .map(|n| {
            let text = |tag: &str| {
                n.children()
                    .find(|c| c.has_tag_name(tag))
                    .and_then(|c| c.text())
                    .unwrap_or_default()
                    .to_owned()
            };
            (text(no), text("ÜST_KJ"), text("ALT_KJ"))
        })
        .collect()
}

#[test]
fn render_tam_metin_kucuk_etiket() {
    let xml = bulletin(
        TagCase::Lower,
        vec![
            RowOutput::Items(vec![item("1", "üst başlık", "alt metin")]),
            RowOutput::Missing {
                order: "2".into(),
                header: "YOK".into(),
            },
            RowOutput::Items(vec![item("3", "ikinci üst", "ikinci alt")]),
        ],
    );
    assert_eq!(
        render(&xml),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bulletin>\n<id>00042</id>\n<date>2026-02-04</date>\n<type>NEWS</type>\n<bulletin>13:00:00</bulletin>\n<items>\n\n\n\
<news>\n<no>1</no>\n<ÜST_KJ>ÜST BAŞLIK</ÜST_KJ>\n<ALT_KJ>ALT METİN</ALT_KJ>\n</news>\n\n\
<news>\n<no>3</no>\n<ÜST_KJ>İKİNCİ ÜST</ÜST_KJ>\n<ALT_KJ>İKİNCİ ALT</ALT_KJ>\n</news>\n\n\
</items>\n</bulletin>\n"
    );
}

#[test]
fn tag_case_buyuk_yalniz_news_ve_no() {
    let xml = bulletin(
        TagCase::Upper,
        vec![RowOutput::Items(vec![item("1", "üst başlık", "alt metin")])],
    );
    let out = render(&xml);
    assert!(out.contains("<NEWS>\n<NO>1</NO>\n<ÜST_KJ>"));
    assert!(out.contains("</ALT_KJ>\n</NEWS>\n"));
    assert!(!out.contains("<news>") && !out.contains("<no>"));
    assert!(out.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bulletin>\n<id>"));
    assert_eq!(parsed_items(&out, "NEWS", "NO").len(), 1);
    assert_eq!(TagCase::default(), TagCase::Lower);
}

#[test]
fn kacis_ve_ayristirma() {
    let xml = bulletin(
        TagCase::Lower,
        vec![RowOutput::Items(vec![item(
            "1",
            "a&b <c> ünlü",
            "x > y & z < w",
        )])],
    );
    let out = render(&xml);
    assert!(out.contains("<ÜST_KJ>A&amp;B &lt;C&gt; ÜNLÜ</ÜST_KJ>"));
    assert!(out.contains("<ALT_KJ>X &gt; Y &amp; Z &lt; W</ALT_KJ>"));
    assert_eq!(
        parsed_items(&out, "news", "no"),
        [(
            "1".to_owned(),
            "A&B <C> ÜNLÜ".to_owned(),
            "X > Y & Z < W".to_owned()
        )]
    );
}

#[test]
fn baslik_degerleri_kacirilir() {
    let mut h = header(TagCase::Lower);
    h.type_ = "A&B<".into();
    let out = render(&BulletinXml {
        header: h,
        rows: vec![],
    });
    assert!(out.contains("<type>A&amp;B&lt;</type>"));
    roxmltree::Document::parse(&out).unwrap();
}

#[test]
fn tr_upper_uygulanir_nfd_dahil() {
    let it = item("1", "istanbul ılık", "şiğüöç ve iı");
    assert_eq!(it.upper(), "İSTANBUL ILIK");
    assert_eq!(it.lower(), "ŞİĞÜÖÇ VE İI");
    // NFD "Ş" (S + U+0327) NFC'ye çevrilip korunur.
    let nfd = item("1", "S\u{0327}ehir merkezi", "alt metin");
    assert_eq!(nfd.upper(), "ŞEHİR MERKEZİ");
}

#[test]
fn kj_satiri_bolme_kurallari() {
    let it = XmlItem::from_kj_line("5", "ÜST BAŞLIK - ALT METİN").unwrap();
    assert_eq!(
        (it.no(), it.upper(), it.lower()),
        ("5", "ÜST BAŞLIK", "ALT METİN")
    );
    let it = XmlItem::from_kj_line("5", "ÜST KJ | ALT METNİ | ATILAN").unwrap();
    assert_eq!((it.upper(), it.lower()), ("ÜST KJ", "ALT METNİ"));
    // ÜST 3 karakter → yazılmaz.
    assert!(XmlItem::from_kj_line("5", "ABC - ALT METİN").is_none());
    for empty_alt in [
        "ÜST BAŞLIK -",
        "ÜST BAŞLIK |",
        "ÜST BAŞLIK | ",
        "AYRAÇSIZ UZUN KJ",
        "ÜST BAŞLIK - ab",
        "ÜST BAŞLIK - 1234",
        "ÜST BAŞLIK - ...!",
        "ÜST BAŞLIK - ââââ",
        "",
        "   ",
    ] {
        assert!(
            XmlItem::from_kj_line("1", empty_alt).is_none(),
            "{empty_alt:?}"
        );
    }
}

#[test]
fn nfd_girdi_nfc_sonrasi_sayilir() {
    // NFD'de 4 karakter, NFC'de "!?Ş" 3 karakter → yazılmaz.
    assert!(XmlItem::new("1", "GEÇERLİ ÜST", "!?S\u{0327}").is_none());
    assert!(XmlItem::new("1", "GEÇERLİ ÜST", "ab S\u{0327}").is_some());
}

#[test]
fn template_id() {
    assert_eq!(new_template_id(7), "00007");
    assert_eq!(new_template_id(0), "00000");
    assert_eq!(new_template_id(100_000), "00000");
    assert_eq!(new_template_id(123_456), "23456");
    assert_eq!(new_template_id(u32::MAX), "67295");
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(u, l)| ((*u).to_owned(), (*l).to_owned()))
        .collect()
}

#[test]
fn manuel_kj_kurallari() {
    let items = manual_items(
        "7",
        &pairs(&[
            ("", "  "),
            ("istanbul gündemi", " yağış uyarısı "),
            ("KISA", "ab"),
            ("1234", "harfsiz üst"),
        ]),
    )
    .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        (items[0].no(), items[0].upper(), items[0].lower()),
        ("7", "İSTANBUL GÜNDEMİ", "YAĞIŞ UYARISI")
    );

    let err = manual_items(
        "7",
        &pairs(&[
            ("ÜST DOLU", ""),
            ("GEÇERLİ ÜST", "GEÇERLİ ALT"),
            (" ", "ALT DOLU"),
        ]),
    )
    .unwrap_err();
    assert_eq!(err, ManualKjError::IncompletePairs { rows: vec![0, 2] });
    assert_eq!(
        err.to_string(),
        "Her KJ satırında ÜST KJ ve ALT KJ birlikte doldurulmalı"
    );

    for input in [vec![], pairs(&[("", "")]), pairs(&[("KISA", "ab")])] {
        let err = manual_items("1", &input).unwrap_err();
        assert_eq!(err, ManualKjError::NoValidPair);
        assert_eq!(
            err.to_string(),
            "Lütfen en az bir ÜST KJ ve ALT KJ çifti girin"
        );
    }
}

/// Basit LCG (Numerical Recipes sabitleri); harici crate gerekmez.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 33) as u32
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.next() as usize % items.len()]
    }
}

fn is_legacy_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || "çÇğĞıİöÖşŞüÜ".contains(c)
}

#[test]
fn ozellik_bos_kisa_harfsiz_alt_kj_asla_yazilmaz() {
    const PIECES: &[&str] = &[
        "",
        " ",
        "  ",
        "\t",
        "\u{00A0}",
        "\u{FEFF}",
        "-",
        " - ",
        " – ",
        "—",
        "|",
        " | ",
        "a",
        "ı",
        "İ",
        "ş",
        "Ğ",
        "â",
        "îû",
        "1",
        "12",
        "...",
        "!?",
        "&",
        "<",
        ">",
        "ab",
        "abc",
        "abcd",
        "İSTANBUL",
        "çöğüş",
        "S\u{0327}",
        "I\u{0307}",
        "KJ",
        "x y",
    ];
    let mut rng = Lcg(0x5EED_2026);
    let mut rows = Vec::new();
    let mut written = 0;
    for case in 0..200 {
        let parts = 1 + rng.next() % 7;
        let line: String = (0..parts).map(|_| rng.pick(PIECES)).collect();
        let no = (case + 1).to_string();
        let item = XmlItem::from_kj_line(&no, &line);
        if let Some(item) = &item {
            for side in [item.upper(), item.lower()] {
                assert!(js_trim(side).chars().count() > 3, "{line:?} → {item:?}");
                assert!(side.chars().any(is_legacy_letter), "{line:?} → {item:?}");
            }
            written += 1;
        }
        rows.push(match item {
            Some(item) => RowOutput::Items(vec![item]),
            None => RowOutput::Missing {
                order: no,
                header: line,
            },
        });
    }
    assert!(written > 0 && written < 200, "dağılım anlamsız: {written}");

    let out = render(&bulletin(TagCase::Lower, rows));
    let parsed = parsed_items(&out, "news", "no");
    assert_eq!(parsed.len(), written);
    for (_, upper, lower) in parsed {
        for side in [upper, lower] {
            assert!(js_trim(&side).chars().count() > 3, "{side:?}");
            assert!(side.chars().any(is_legacy_letter), "{side:?}");
        }
    }
}

#[test]
fn d16_tekrar_satiri_ciktida_yok() {
    let news = doc(&[
        "***",
        "EGE'DE GÖÇMEN FACİASI YAŞANDI",
        "KJ: GÖÇMEN FACİASI - 14 KİŞİ HAYATINI KAYBETTİ",
        "***",
        "İSTANBUL'DA ŞİDDETLİ YAĞIŞ ÇÖKTÜ",
        "KJ: İSTANBUL'DA YAĞIŞ - BİRÇOK EV SULAR ALTINDA",
        "KJ: İSTANBUL'DA YAĞIŞ - ab",
    ]);
    let ranking = doc(&[
        "EGE'DE GÖÇMEN FACİASI YAŞANDI",
        "İSTANBUL'DA ŞİDDETLİ YAĞIŞ ÇÖKTÜ",
        "EGE'DE GÖÇMEN FACİASI YAŞANDI",
        "HİÇBİR BLOKLA EŞLEŞMEYEN SATIR",
    ]);
    let output = build_bulletin(
        &[("haber.docx".to_owned(), news)],
        &ranking,
        header(TagCase::Lower),
    );
    assert_eq!(output.duplicate_rows, [2]);
    assert_eq!(output.missing_rows, [3]);
    assert!(matches!(
        &output.xml.rows[2],
        RowOutput::Duplicate { first_row: 0, order, .. } if order == "3"
    ));
    assert_eq!(output.rows[2].quality, MatchQuality::Duplicate);
    assert_eq!(output.rows[3].quality, MatchQuality::Missing);
    assert_eq!(output.rows[1].skipped_kj_lines, ["İSTANBUL'DA YAĞIŞ - ab"]);

    let out = render(&output.xml);
    let parsed = parsed_items(&out, "news", "no");
    let nos: Vec<_> = parsed.iter().map(|(no, _, _)| no.as_str()).collect();
    assert_eq!(nos, ["1", "2"]);
    assert_eq!(out.matches("GÖÇMEN FACİASI</ÜST_KJ>").count(), 1);
    assert!(!out.contains("HABER BULUNAMADI"));
}

#[test]
fn bos_girdi_panik_yok() {
    let output = build_bulletin(&[], &doc(&[]), header(TagCase::Lower));
    assert!(output.xml.rows.is_empty() && output.rows.is_empty());
    let out = render(&output.xml);
    roxmltree::Document::parse(&out).unwrap();
    assert!(out.ends_with("<items>\n\n\n</items>\n</bulletin>\n"));
}

#[test]
fn cok_uzun_metin() {
    let long = "ÇOK UZUN ALT METİN ".repeat(5_000);
    let it = XmlItem::from_kj_line("1", &format!("UZUN ÜST - {long}")).unwrap();
    assert_eq!(it.lower(), js_trim(&long));
}

#[test]
fn degisiklik_kalite_missing_tum_satirlar_elenince() {
    let news = doc(&[
        "***",
        "EGE'DE GÖÇMEN FACİASI YAŞANDI",
        "KJ: GÖÇMEN FACİASI - ab",
        "KJ: GÖÇMEN FACİASI - 1234",
    ]);
    let ranking = doc(&["EGE'DE GÖÇMEN FACİASI YAŞANDI"]);
    let output = build_bulletin(
        &[("haber.docx".to_owned(), news)],
        &ranking,
        header(TagCase::Lower),
    );
    let row = &output.rows[0];
    assert!(row.matched.as_ref().is_some_and(|m| m.exact_match));
    assert_eq!(row.skipped_kj_lines.len(), 2);
    assert_eq!(output.missing_rows, [0]);
    assert!(matches!(output.xml.rows[0], RowOutput::Missing { .. }));
    assert_eq!(row.quality, MatchQuality::Missing);
}
