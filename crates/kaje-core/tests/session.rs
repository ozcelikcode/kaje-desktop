//! Sıralama oturum modeli senaryoları (04 Şubat örneği).
mod common;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use common::{crate_dir, nfc, sample_docx_by_nfc_name};
use kaje_core::{
    docx::{Document, Paragraph, ParagraphKind, read_docx_file},
    ranking::MatchQuality,
    schedule::{Clock, ScheduleConfig, ScheduleWarning, default_week_plan},
    session::{RankingSession, SessionError, SessionSettings, SessionWarning, Summary},
    text::tr_upper,
    xml::{ManualKjError, TagCase},
};

const NEWS_NAME: &str = "04 ŞUBAT 2026.docx";

fn at(h: u32, m: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 2, 4)
        .and_then(|d| d.and_time(NaiveTime::from_hms_opt(h, m, 0)?).into())
        .expect("geçerli test zamanı")
}

struct FixedClock(NaiveDateTime);

impl Clock for FixedClock {
    fn now(&self) -> NaiveDateTime {
        self.0
    }
}

fn settings() -> SessionSettings {
    SessionSettings {
        schedule: ScheduleConfig {
            version: 1,
            week: default_week_plan(),
            exceptions: Vec::new(),
        },
        tag_case: TagCase::Lower,
        type_: "NEWS".to_owned(),
        template_id: "00007".to_owned(),
    }
}

fn news_doc() -> Document {
    read_docx_file(&sample_docx_by_nfc_name()[&nfc("04 ûUBAT 2026.docx")]).unwrap()
}

fn ranking_doc() -> Document {
    read_docx_file(&crate_dir().join("../../samples/word/04-SUBAT-SIRALAMA.docx")).unwrap()
}

fn session_at(now: NaiveDateTime) -> RankingSession {
    let mut session = RankingSession::new(settings(), Box::new(FixedClock(now)));
    session.add_news(NEWS_NAME, news_doc());
    session
}

fn loaded(name: &str) -> RankingSession {
    let mut session = session_at(at(12, 32));
    session.set_ranking(name, ranking_doc(), at(12, 32));
    session
}

fn ranking_warnings(session: &RankingSession) -> Vec<ScheduleWarning> {
    session
        .warnings()
        .into_iter()
        .filter_map(|warning| match warning {
            SessionWarning::Ranking(warning) => Some(warning),
            _ => None,
        })
        .collect()
}

fn paragraph(text: &str) -> Paragraph {
    Paragraph {
        text: text.to_owned(),
        kind: ParagraphKind::Normal,
        has_bold_run: false,
        runs: Vec::new(),
    }
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(u, l)| ((*u).to_owned(), (*l).to_owned()))
        .collect()
}

#[test]
fn beklenen_bulten_adiyla_yukleme_uyarisiz() {
    let mut session = session_at(at(12, 32));
    let check = session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 32));
    assert!(check.warnings.is_empty(), "{:?}", check.warnings);
    assert!(session.warnings().is_empty(), "{:?}", session.warnings());
    let xml = session.xml_text();
    assert!(xml.contains("<date>2026-02-04</date>"));
    assert!(xml.contains("<bulletin>13:00:00</bulletin>"));
    assert!(xml.contains("<id>00007</id>"));
}

#[test]
fn yanlis_bulten_uyarir_ama_yukler() {
    let mut session = session_at(at(12, 32));
    let check = session.set_ranking("16 SIRALAMA.docx", ranking_doc(), at(12, 32));
    assert!(matches!(
        check.warnings.as_slice(),
        [ScheduleWarning::WrongBulletin { expected, got }]
            if expected.bulletin.id.0 == "gunun-icinden" && got.bulletin.id.0 == "dunya-bulteni"
    ));
    assert_eq!(session.summary().rows, 23);
    assert!(session.xml_text().contains("<bulletin>16:00:00</bulletin>"));
    assert_eq!(ranking_warnings(&session), check.warnings);
}

#[test]
fn bulten_tanimayan_ad_beklenen_bulteni_kullanir() {
    let session = loaded("04-SUBAT-SIRALAMA.docx");
    assert!(matches!(
        ranking_warnings(&session).as_slice(),
        [ScheduleWarning::BulletinUnknown { expected: Some(slot) }]
            if slot.bulletin.id.0 == "gunun-icinden"
    ));
    let xml = session.xml_text();
    assert!(xml.contains("<bulletin>13:00:00</bulletin>"));
    assert!(xml.contains("<date>2026-02-04</date>"));
}

#[test]
fn bulten_bulunamazsa_gece_yarisi_ve_uyari() {
    let mut settings = settings();
    settings
        .schedule
        .week
        .days
        .iter_mut()
        .for_each(|(_, day)| day.bulletins.clear());
    let mut session = RankingSession::new(settings, Box::new(FixedClock(at(12, 32))));
    session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 32));
    assert!(session.warnings().contains(&SessionWarning::NoBulletinSlot));
    assert!(session.xml_text().contains("<bulletin>00:00:00</bulletin>"));
    assert!(session.xml_text().contains("<date>2026-02-04</date>"));
}

#[test]
fn ozet_sayilari() {
    let session = loaded("13 SIRALAMA.docx");
    assert_eq!(
        session.summary(),
        Summary {
            news_count: 1,
            block_count: 23,
            kj_count: 64,
            rows: 23,
            transferred: 23,
            missing: 0,
            review: 3,
            duplicate: 0,
            empty_alt: 0,
        }
    );
    let rows = session.rows();
    assert_eq!(rows[0].quality, MatchQuality::Review);
    assert_eq!(rows[2].quality, MatchQuality::Exact);
    assert_eq!(rows[3].matched_block, Some(7));
}

#[test]
fn ortak_kelimeler_isaretlenir() {
    let session = loaded("13 SIRALAMA.docx");
    let row = session.row(0).unwrap();
    assert_eq!(row.header, "EGE'DE GÖÇMEN FACİASI OLDU");
    assert_eq!(
        row.header_tokens,
        vec![
            ("EGE'DE".to_owned(), true),
            ("GÖÇMEN".to_owned(), true),
            ("FACİASI".to_owned(), true),
            ("OLDU".to_owned(), false),
        ]
    );
    assert!(!row.kj_preview.is_empty());
}

#[test]
fn elle_eksik_satir_onerileri_ve_bloku_baska_satirdan_alma() {
    let mut session = loaded("13 SIRALAMA.docx");
    let outcome = session.pick_block(1, 0).unwrap();
    assert_eq!(outcome.taken_from, Some(0));

    let rows = session.rows();
    assert_eq!(rows[0].quality, MatchQuality::Missing);
    assert_eq!(rows[0].matched_block, None);
    assert!(rows[0].kj_preview.is_empty());
    assert_eq!(rows[1].matched_block, Some(0));
    assert_eq!(rows[1].quality, MatchQuality::Manual);
    assert_eq!(session.summary().missing, 1);
    assert!(session.filter_rows("", true) == vec![0]);

    let suggestions = session.suggestions(0, 5);
    assert_eq!(suggestions.len(), 5);
    assert_eq!(suggestions[0].block_index, 0);
    assert_eq!(suggestions[0].used_by, Some(1));
    assert!((suggestions[0].score - 0.75).abs() < 1e-9);
    assert!(suggestions.windows(2).all(|w| w[0].score >= w[1].score));
    // Eşik altı dahil bütün bloklar.
    assert_eq!(session.suggestions(0, usize::MAX).len(), 23);

    let blocks = session.all_blocks();
    assert_eq!(blocks.len(), 23);
    assert_eq!(blocks[0].used_by, Some(1));
    assert_eq!(blocks[1].used_by, None);

    // Kural 6: blok geri alınınca 1. satırın seçimi kalkar; boşta kalan kendi bloğuna döner.
    let outcome = session.pick_block(0, 0).unwrap();
    assert_eq!(outcome.taken_from, Some(1));
    assert_eq!(session.row(1).unwrap().matched_block, Some(1));
    assert_eq!(session.row(0).unwrap().quality, MatchQuality::Manual);

    // Otomatik eşleşmiş satırdan alınan blok: o satır eksik kalır.
    assert_eq!(session.pick_block(4, 2).unwrap().taken_from, Some(2));
    assert_eq!(session.row(2).unwrap().quality, MatchQuality::Missing);
    let used: Vec<_> = session
        .rows()
        .iter()
        .filter_map(|r| r.matched_block)
        .collect();
    let mut unique = used.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(used.len(), unique.len());
}

#[test]
fn ayni_satira_ayni_blok_etkisiz() {
    let mut session = loaded("13 SIRALAMA.docx");
    let before = session.rows();
    assert_eq!(session.pick_block(2, 2).unwrap().taken_from, None);
    assert_eq!(session.rows(), before);
}

#[test]
fn hatali_secimler_tipli_hata_doner() {
    let mut session = session_at(at(12, 32));
    assert_eq!(session.pick_block(0, 0), Err(SessionError::NoRanking));
    session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 32));
    assert_eq!(
        session.pick_block(99, 0),
        Err(SessionError::RowOutOfRange { row: 99, count: 23 })
    );
    assert_eq!(
        session.pick_block(0, 99),
        Err(SessionError::BlockOutOfRange {
            block: 99,
            count: 23
        })
    );
    assert_eq!(
        session.assign_manual(0, pairs(&[("ÜST KJ", "")])),
        Err(SessionError::Manual(ManualKjError::IncompletePairs {
            rows: vec![0]
        }))
    );
    assert_eq!(
        session.assign_manual(0, pairs(&[("", "")])),
        Err(SessionError::Manual(ManualKjError::NoValidPair))
    );
    assert_eq!(
        session.remove_news(5),
        Err(SessionError::NewsOutOfRange { index: 5, count: 1 })
    );
}

#[test]
fn manuel_kj_haber_yeniden_yuklenince_korunur_yeni_siralamada_sifirlanir() {
    let mut session = loaded("13 SIRALAMA.docx");
    session.pick_block(1, 0).unwrap();
    session
        .assign_manual(
            0,
            pairs(&[
                ("ege'de göçmen faciası", "ıslak botta 14 kişi öldü"),
                ("", ""),
            ]),
        )
        .unwrap();
    let row = session.row(0).unwrap();
    assert_eq!(row.quality, MatchQuality::Manual);
    assert_eq!(
        row.kj_preview,
        vec![(
            "EGE'DE GÖÇMEN FACİASI".to_owned(),
            "ISLAK BOTTA 14 KİŞİ ÖLDÜ".to_owned()
        )]
    );
    assert!(session.xml_text().contains(
        "<no>1</no>\n<ÜST_KJ>EGE'DE GÖÇMEN FACİASI</ÜST_KJ>\n<ALT_KJ>ISLAK BOTTA 14 KİŞİ ÖLDÜ</ALT_KJ>"
    ));

    // Haber dosyası yeniden yüklenir: seçimler sıfırlanır, manuel giriş kalır (D9).
    session.clear_news();
    assert_eq!(session.summary().block_count, 0);
    assert_eq!(session.row(0).unwrap().quality, MatchQuality::Manual);
    session.add_news(NEWS_NAME, news_doc());
    let row = session.row(0).unwrap();
    assert_eq!(row.quality, MatchQuality::Manual);
    assert_eq!(row.matched_block, None);
    assert_eq!(session.row(1).unwrap().matched_block, Some(1));
    assert_eq!(session.manual_pairs(0).map(<[_]>::len), Some(2));
    assert_eq!(session.summary().missing, 0);

    session.clear_manual(0).unwrap();
    assert_eq!(session.row(0).unwrap().matched_block, Some(0));
    session
        .assign_manual(0, pairs(&[("QXMANUEL ÜST", "QXMANUEL ALT")]))
        .unwrap();

    // Yeni sıralama dosyası: manuel girişler sıfırlanır.
    session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 40));
    assert_eq!(session.manual_pairs(0), None);
    assert_eq!(session.row(0).unwrap().quality, MatchQuality::Review);
    assert!(!session.xml_text().contains("QXMANUEL"));
}

#[test]
fn xml_kj_alanlari_buyuk_harf() {
    let session = loaded("13 SIRALAMA.docx");
    let xml = session.xml_text();
    let mut fields = 0;
    for tag in ["ÜST_KJ", "ALT_KJ"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        for part in xml.split(&open).skip(1) {
            let value = &part[..part.find(&close).unwrap()];
            assert_eq!(value, tr_upper(value));
            fields += 1;
        }
    }
    assert_eq!(fields, 128);
}

#[test]
fn ust_harf_etiket_ayari_uygulanir() {
    let mut session = loaded("13 SIRALAMA.docx");
    let mut settings = session.settings().clone();
    settings.tag_case = TagCase::Upper;
    settings.template_id = "12345".to_owned();
    session.set_settings(settings);
    let xml = session.xml_text();
    assert!(xml.contains("<NEWS>\n<NO>1</NO>"));
    assert!(xml.contains("<id>12345</id>"));
    assert!(xml.contains("<bulletin>13:00:00</bulletin>"));
}

#[test]
fn panel_aramasi_turkce_harf_duyarsiz() {
    let session = loaded("13 SIRALAMA.docx");
    assert_eq!(session.filter_rows("insan hakları", false), vec![3]);
    assert_eq!(session.filter_rows("İNSAN  HAKLARI", false), vec![3]);
    assert_eq!(session.filter_rows("", false).len(), 23);
    assert!(session.filter_rows("", true).is_empty());
    assert!(session.filter_rows("yokboylebirsey", false).is_empty());
}

#[test]
fn haber_dosyasi_tarih_uyarisi_tutulur() {
    let mut session = RankingSession::new(settings(), Box::new(FixedClock(at(12, 32))));
    session.add_news("05 ŞUBAT 2026.docx", news_doc());
    assert!(matches!(
        session.warnings().as_slice(),
        [SessionWarning::News { file, warning: ScheduleWarning::WrongDate { .. } }]
            if file == "05 ŞUBAT 2026.docx"
    ));
    session.remove_news(0).unwrap();
    assert!(session.warnings().is_empty());
    assert_eq!(session.xml_text(), "");
}

#[test]
fn tekrar_bos_ve_nfd_basliklar() {
    let ranking = Document {
        paragraphs: vec![
            paragraph("1. ŞEHİR GÜNDEMİ"),
            paragraph("2. s\u{0327}ehir gu\u{0308}ndemi"),
            paragraph("3. ***"),
            paragraph(&format!("4. {}", "UZUN BAŞLIK ".repeat(500))),
        ],
    };
    let mut session = RankingSession::new(settings(), Box::new(FixedClock(at(12, 32))));
    session.set_ranking("13 SIRALAMA.docx", ranking, at(12, 32));
    let rows = session.rows();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1].duplicate_of, Some(0));
    assert_eq!(
        session.assign_manual(1, pairs(&[("ÜST KJ", "ALT KJ")])),
        Err(SessionError::DuplicateRow {
            row: 1,
            first_row: 0
        })
    );
    session
        .assign_manual(2, pairs(&[("yıldız", "çiçek dağı")]))
        .unwrap();
    session
        .assign_manual(0, pairs(&[("şehir", "gündem özeti")]))
        .unwrap();
    let xml = session.xml_text();
    assert!(xml.contains("<ÜST_KJ>YILDIZ</ÜST_KJ>"));
    assert!(xml.contains("<ÜST_KJ>ŞEHİR</ÜST_KJ>"));
    assert_eq!(session.summary().duplicate, 1);
    assert_eq!(session.summary().missing, 1);
    assert_eq!(session.suggestions(3, 3), Vec::new());
}

/// Görev 018: farklı klasörlerden gelen aynı adlı iki haber dosyası ayrı karışma kararları
/// taşır; dosya adına bağlı eski kimlik belirsizse hata döner, sessizce ikisini değiştirmez.
#[test]
fn ayni_adli_iki_haber_dosyasi_ayri_karisma_kararlari_tasir() {
    use kaje_core::session::{MixKey, MixStatus};

    let mut ranking = ranking_doc();
    ranking
        .paragraphs
        .push(paragraph("JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU"));
    let mut session = RankingSession::new(settings(), Box::new(FixedClock(at(12, 32))));
    let first = session.add_news(NEWS_NAME, news_doc());
    let second = session.add_news(NEWS_NAME, news_doc());
    assert_ne!(first, second);
    assert_eq!(session.news_ids(), [first, second]);
    session.set_ranking("13 SIRALAMA.docx", ranking, at(12, 32));

    let statuses = |session: &RankingSession| -> Vec<(MixKey, MixStatus)> {
        session
            .mix_findings()
            .into_iter()
            .map(|view| (view.key, view.status))
            .collect()
    };
    let views = session.mix_findings();
    assert_eq!(views.len(), 2, "{views:#?}");
    let (key_a, key_b) = (views[0].key.clone(), views[1].key.clone());
    assert_eq!(key_a.id, key_b.id, "dosya adına bağlı kimlik çakışıyor");
    assert_eq!((key_a.news, key_b.news), (first, second));
    assert!(
        views
            .iter()
            .all(|view| view.status == MixStatus::AutoApplied)
    );

    // Eski kimlik iki dosyada da var: belirsiz, hiçbir karar değişmez.
    assert_eq!(
        session.undo_auto_split(&key_a.id),
        Err(SessionError::MixFindingAmbiguous(key_a.id.clone()))
    );
    assert!(
        statuses(&session)
            .iter()
            .all(|(_, status)| *status == MixStatus::AutoApplied)
    );

    // Yalnız ilk dosyanın bölmesi geri alınır.
    session.undo_auto_split_by_key(&key_a).unwrap();
    assert_eq!(
        statuses(&session),
        [
            (key_a.clone(), MixStatus::Undone),
            (key_b.clone(), MixStatus::AutoApplied)
        ]
    );
    session.reject_split_by_key(&key_b).unwrap();
    assert_eq!(statuses(&session), [(key_a.clone(), MixStatus::Undone)]);

    // İlk dosya kaldırılınca kararı düşer; ikincinin reddi korunur.
    session.remove_news(0).unwrap();
    assert!(session.mix_findings().is_empty());
    // Aynı adla yeniden eklenen dosya yeni kimlik alır ve eski kararı devralmaz.
    let third = session.add_news(NEWS_NAME, news_doc());
    assert!(third != first && third != second);
    let views = session.mix_findings();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].key.news, third);
    assert_eq!(views[0].status, MixStatus::AutoApplied);
    // Tek eşleşmede eski (ada bağlı) API çalışmaya devam eder.
    session.undo_auto_split(&views[0].key.id).unwrap();
    assert_eq!(session.mix_findings()[0].status, MixStatus::Undone);
}
