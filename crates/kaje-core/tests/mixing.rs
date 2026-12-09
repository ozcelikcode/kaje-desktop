//! D20 (görev 016): karışan haber tespiti, bölme ve oturum kararları.
mod common;

use std::{fs, path::PathBuf};

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use common::{crate_dir, golden_dir, nfc, sample_docx_by_nfc_name};
use kaje_core::{
    docx::{Document, Paragraph, ParagraphKind, read_docx_file},
    extract::extract_many,
    mixing::{MixFinding, MixFindingId, MixLevel, apply_splits, detect_mixing},
    ranking::{build_display_rows, extract_lines},
    schedule::{Clock, ScheduleConfig, default_week_plan},
    session::{MixStatus, RankingSession, SessionError, SessionSettings, SessionWarning},
    xml::TagCase,
};
use serde_json::Value;

const NEWS_NAME: &str = "04 ŞUBAT 2026.docx";
const FAS_KJ: &str = "FAS’TA SEL FELAKETİ – ŞİDDETLİ YAĞIŞLAR SONRASI KASR EL-KEBİR KENTİ SULAR ALTINDA KALDI: 40 ÖLÜ";
const JAPAN_KJ: &str = "JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU - ÜLKEDE REKOR KAR YAĞIŞI SONRASI 30 KİŞİ ÖLDÜ, EN AZ 290 KİŞİ YARALANDI";
const JAPAN_HEADLINE: &str = "JAPONYA'DA REKOR KAR YAĞIŞI SONRASI CAN KAYBI ARTIYOR…";
const FAS_ROW: usize = 1;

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

fn sample(name: &str) -> Document {
    read_docx_file(&sample_docx_by_nfc_name()[&nfc(name)]).unwrap()
}

/// Örnek dosya adı depoda bozuk kodlanmış (`Ş` → `û`); `tests/session.rs` ile aynı anahtar.
const NEWS_SAMPLE: &str = "04 ûUBAT 2026.docx";

fn news_doc() -> Document {
    sample(NEWS_SAMPLE)
}

fn ranking_doc() -> Document {
    sample("04-SUBAT-SIRALAMA.docx")
}

fn fixture_path(slug: &str) -> PathBuf {
    crate_dir().join(format!(
        "tests/fixtures/{}{slug}.haber.docx",
        if slug.starts_with("karisma-") {
            "karisma/"
        } else {
            ""
        }
    ))
}

fn fixture(slug: &str) -> Document {
    read_docx_file(&fixture_path(slug)).unwrap()
}

fn paragraph(text: &str) -> Paragraph {
    Paragraph {
        text: text.to_owned(),
        kind: ParagraphKind::Normal,
        has_bold_run: false,
        runs: Vec::new(),
    }
}

/// 04 Şubat sıralaması + sona Japonya satırı.
fn ranking_with_japan() -> Document {
    let mut doc = ranking_doc();
    doc.paragraphs
        .push(paragraph("JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU"));
    doc
}

fn headers(ranking: &Document) -> Vec<String> {
    build_display_rows(&extract_lines(ranking))
        .into_iter()
        .filter_map(|row| row.text)
        .collect()
}

fn detect(name: &str, doc: Document, ranking: Option<&Document>) -> Vec<MixFinding> {
    let docs = vec![(name.to_owned(), doc)];
    let extract = extract_many(&docs);
    let headers = ranking.map(headers).unwrap_or_default();
    detect_mixing(&docs, &extract, &headers)
}

fn visible(findings: &[MixFinding]) -> Vec<&MixFinding> {
    findings
        .iter()
        .filter(|f| f.level != MixLevel::None)
        .collect()
}

fn session_with(name: &str, doc: Document) -> RankingSession {
    let mut session = RankingSession::new(settings(), Box::new(FixedClock(at(12, 32))));
    session.add_news(name, doc);
    session
}

fn kj_counts(session: &RankingSession) -> Vec<usize> {
    session
        .all_blocks()
        .iter()
        .map(|block| block.kj_lines.len())
        .collect()
}

fn auto_split_warnings(session: &RankingSession) -> Vec<MixFindingId> {
    session
        .warnings()
        .into_iter()
        .filter_map(|warning| match warning {
            SessionWarning::AutoSplit { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

#[test]
fn japonya_karismasi_oneri_olarak_bulunur() {
    for ranking in [None, Some(ranking_doc())] {
        let findings = detect(NEWS_NAME, news_doc(), ranking.as_ref());
        let shown = visible(&findings);
        assert_eq!(shown.len(), 1, "{findings:#?}");
        let japan = shown[0];
        assert_eq!(japan.level, MixLevel::Suggest, "{japan:#?}");
        assert_eq!(japan.block_index, 1);
        assert_eq!(japan.headline, "FAS’TA SEL FELAKETİ");
        assert_eq!(japan.split_at_paragraph, 28);
        assert_eq!(japan.new_headline, JAPAN_HEADLINE);
        assert_eq!(japan.moved_kj_lines, [JAPAN_KJ]);
        assert!((0.70..0.80).contains(&japan.confidence), "{japan:#?}");
        assert!(
            japan
                .reasons
                .iter()
                .any(|r| r.contains("Bağlantı satırlarından sonra")),
            "{japan:#?}"
        );
        if ranking.is_some() {
            assert!(
                japan.reasons.iter().any(|r| r.contains("sıralamada yok")),
                "{japan:#?}"
            );
        }
    }
}

#[test]
fn japonya_siralamada_ayri_satirsa_otomatik_bolunur() {
    let ranking = ranking_with_japan();
    let findings = detect(NEWS_NAME, news_doc(), Some(&ranking));
    let shown = visible(&findings);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].level, MixLevel::Auto, "{:#?}", shown[0]);
    assert!(
        shown[0]
            .reasons
            .iter()
            .any(|r| r.contains("ayrı bir satırla eşleşiyor"))
    );

    let mut session = session_with(NEWS_NAME, news_doc());
    session.set_ranking("13 SIRALAMA.docx", ranking, at(12, 32));
    let id = shown[0].id.clone();
    assert_eq!(auto_split_warnings(&session), std::slice::from_ref(&id));
    let rows = session.rows();
    assert_eq!(rows[FAS_ROW].kj_preview.len(), 1);
    let japan_row = rows.last().unwrap();
    assert_eq!(japan_row.kj_preview.len(), 1);
    assert!(japan_row.kj_preview[0].0.starts_with("JAPONYA"));
    assert!(
        session
            .xml_text()
            .contains("JAPONYA'DA KAR YAĞIŞI 3 METREYİ BULDU")
    );
    let warning = session
        .warnings()
        .into_iter()
        .find(|w| matches!(w, SessionWarning::AutoSplit { .. }))
        .unwrap()
        .to_string();
    assert!(warning.contains("Geri alınabilir"), "{warning}");

    // Geri alma: blok yeniden birleşir, Japonya KJ'si tekrar FAS satırına düşer.
    session.undo_auto_split(&id).unwrap();
    assert!(auto_split_warnings(&session).is_empty());
    assert_eq!(session.rows()[FAS_ROW].kj_preview.len(), 2);
    let view = &session.mix_findings()[0];
    assert_eq!(view.status, MixStatus::Undone);
    assert_eq!(view.blocks, None);
    assert_eq!(
        session.undo_auto_split(&id),
        Err(SessionError::NotAutoSplit(id.clone()))
    );
    session.apply_split(&id).unwrap();
    assert_eq!(session.rows()[FAS_ROW].kj_preview.len(), 1);
    assert_eq!(session.mix_findings()[0].status, MixStatus::Applied);
}

/// Legacy golden FAS bloğunda iki KJ kaydeder; D20 onaylanan bölmeyle bunu ayırır.
#[test]
fn degisiklik_d20_fas_ve_japonya_ayri_bloklar() {
    let golden: Value = serde_json::from_str(
        &fs::read_to_string(golden_dir().join("04-subat-haber.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        golden["blocks"][1]["kjBlock"],
        serde_json::json!([FAS_KJ, JAPAN_KJ])
    );

    let mut session = session_with(NEWS_NAME, news_doc());
    session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 32));
    // Öneri uygulanmadan legacy ile aynı.
    assert_eq!(session.all_blocks().len(), 23);
    assert_eq!(session.all_blocks()[1].kj_lines, [FAS_KJ, JAPAN_KJ]);
    assert!(session.xml_text().contains("JAPONYA"));
    assert!(auto_split_warnings(&session).is_empty());
    let views = session.mix_findings();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].status, MixStatus::Pending);
    let id = views[0].finding.id.clone();

    session.apply_split(&id).unwrap();
    let blocks = session.all_blocks();
    assert_eq!(blocks.len(), 24);
    assert_eq!(blocks[1].headline, "FAS’TA SEL FELAKETİ");
    assert_eq!(blocks[1].kj_lines, [FAS_KJ]);
    assert_eq!(blocks[2].headline, JAPAN_HEADLINE);
    assert_eq!(blocks[2].kj_lines, [JAPAN_KJ]);
    assert_eq!(blocks[2].used_by, None);
    assert_eq!(session.mix_findings()[0].blocks, Some((1, 2)));
    assert_eq!(session.mix_findings()[0].status, MixStatus::Applied);

    // FAS satırı yine FAS bloğuyla eşleşir; Japonya sıralamada olmadığı için XML'de yok.
    let fas = &session.rows()[FAS_ROW];
    assert_eq!(fas.matched_block, Some(1));
    assert_eq!(fas.kj_preview.len(), 1);
    assert!(fas.kj_preview[0].0.starts_with("FAS"));
    let xml = session.xml_text();
    assert!(!xml.contains("JAPONYA"), "{xml}");
    let summary = session.summary();
    assert_eq!((summary.block_count, summary.kj_count), (24, 63));
    assert_eq!(summary.missing, 0);
    // Uygulanan öneri otomatik bölme uyarısı üretmez.
    assert!(auto_split_warnings(&session).is_empty());
}

#[test]
fn gercek_orneklerde_otomatik_yanlis_pozitif_yok() {
    let ranking = ranking_doc();
    for (name, path) in sample_docx_by_nfc_name() {
        if name.contains("SIRALAMA") {
            continue;
        }
        let doc = read_docx_file(&path).unwrap();
        let findings = detect(&name, doc, Some(&ranking));
        let shown = visible(&findings);
        assert!(
            shown.iter().all(|f| f.level != MixLevel::Auto),
            "{name}: {shown:#?}"
        );
        if name == nfc(NEWS_SAMPLE) {
            assert_eq!(shown.len(), 1);
            assert_eq!(shown[0].block_index, 1);
            // Aynı habere ait çoklu KJ'ler (HÜDA PAR, BATI'DAN İTHAL…) aday bile değildir.
            assert!(findings.iter().all(|f| f.block_index == 1), "{findings:#?}");
        } else {
            assert!(findings.is_empty(), "{name}: {findings:#?}");
        }
    }
}

#[test]
fn sentetik_senaryolar_beklenen_seviyede() {
    for (slug, expected) in [
        ("karisma-acik", vec![MixLevel::Auto]),
        ("karisma-belirsiz", vec![MixLevel::Suggest]),
        ("karisma-devam", vec![MixLevel::None]),
        ("karisma-kalin-degil", vec![MixLevel::Suggest]),
        ("karisma-uclu", vec![MixLevel::Auto, MixLevel::Auto]),
    ] {
        let findings = detect(slug, fixture(slug), None);
        let levels: Vec<MixLevel> = findings.iter().map(|f| f.level).collect();
        assert_eq!(levels, expected, "{slug}: {findings:#?}");
    }
    // Aynı konunun devamı: üç KJ de blokta kalır.
    let mut session = session_with("devam.docx", fixture("karisma-devam"));
    assert!(session.mix_findings().is_empty());
    assert_eq!(kj_counts(&session), [3]);
    // Legacy sentetik senaryolarında hiçbir bulgu yok.
    for slug in [
        "eksik-ayrac",
        "blok-ici-tekrar",
        "basliksiz-blok",
        "kj-onekleri",
    ] {
        assert!(detect(slug, fixture(slug), None).is_empty(), "{slug}");
    }
    session.clear_news();
}

#[test]
fn uc_haber_uc_bloga_ayrilir() {
    let docs = vec![("uclu.docx".to_owned(), fixture("karisma-uclu"))];
    let extract = extract_many(&docs);
    assert_eq!(extract.blocks.len(), 1);
    let findings = detect_mixing(&docs, &extract, &[]);
    let refs: Vec<&MixFinding> = findings.iter().collect();
    let (split, placements) = apply_splits(extract, &refs);
    assert_eq!(placements, [Some((0, 1)), Some((0, 2))]);
    let summary: Vec<(&str, &str)> = split
        .blocks
        .iter()
        .map(|b| (b.headline.as_str(), b.match_headline.as_str()))
        .collect();
    assert_eq!(
        summary,
        [
            ("ŞEHİRDE YENİ ULAŞIM PLANI", "ULAŞIM PLANI"),
            ("KIYIDA FIRTINA ÖNLEMİ ALINDI", "FIRTINA ÖNLEMİ"),
            ("DOĞUDA DEPREM TATBİKATI YAPILDI", "DEPREM TATBİKATI"),
        ]
    );
    assert!(split.blocks.iter().all(|b| b.kj_lines.len() == 1));
    assert_eq!(split.layouts.len(), 3);
    assert_eq!(
        split.layouts[0].end_paragraph,
        split.layouts[1].headline_paragraph
    );
    assert_eq!(
        split.layouts[1].end_paragraph,
        split.layouts[2].headline_paragraph
    );
}

#[test]
fn otomatik_bolme_geri_alinir_ve_karar_korunur() {
    let mut session = session_with("acik.docx", fixture("karisma-acik"));
    assert_eq!(kj_counts(&session), [1, 1]);
    let views = session.mix_findings();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].status, MixStatus::AutoApplied);
    assert_eq!(views[0].blocks, Some((0, 1)));
    let id = views[0].finding.id.clone();
    assert_eq!(auto_split_warnings(&session), std::slice::from_ref(&id));

    session.undo_auto_split(&id).unwrap();
    assert_eq!(kj_counts(&session), [2]);
    assert!(auto_split_warnings(&session).is_empty());

    // Başka dosya eklenip çıkarılsa da karar korunur.
    session.add_news("kalin.docx", fixture("karisma-kalin-degil"));
    assert_eq!(kj_counts(&session), [2, 2]);
    session.remove_news(1).unwrap();
    assert_eq!(kj_counts(&session), [2]);
    assert_eq!(session.mix_findings()[0].status, MixStatus::Undone);

    // Dosya kaldırılınca karar silinir; yeniden yüklenince yine otomatik bölünür.
    session.remove_news(0).unwrap();
    session.add_news("acik.docx", fixture("karisma-acik"));
    assert_eq!(kj_counts(&session), [1, 1]);
    assert_eq!(session.mix_findings()[0].status, MixStatus::AutoApplied);
}

#[test]
fn reddedilen_oneri_tekrar_gosterilmez() {
    let mut session = session_with("kalin.docx", fixture("karisma-kalin-degil"));
    let views = session.mix_findings();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].status, MixStatus::Pending);
    assert_eq!(views[0].blocks, None);
    assert_eq!(kj_counts(&session), [2]);
    let id = views[0].finding.id.clone();
    assert_eq!(
        session.undo_auto_split(&id),
        Err(SessionError::NotAutoSplit(id.clone()))
    );

    session.reject_split(&id).unwrap();
    assert!(session.mix_findings().is_empty());
    assert_eq!(kj_counts(&session), [2]);
    // Yeniden hesaplamalarda da gösterilmez.
    session.add_news("acik.docx", fixture("karisma-acik"));
    assert_eq!(session.mix_findings().len(), 1);
    assert!(
        session
            .mix_findings()
            .iter()
            .all(|view| view.finding.id.source == "acik.docx")
    );
    assert_eq!(kj_counts(&session), [2, 1, 1]);

    let unknown = MixFindingId {
        source: "yok.docx".to_owned(),
        split_at_paragraph: 3,
    };
    assert_eq!(
        session.apply_split(&unknown),
        Err(SessionError::MixFindingNotFound(unknown.clone()))
    );
}

#[test]
fn bolme_sonrasi_secimler_sifirlanir_manuel_kj_kalir() {
    let mut session = session_with(NEWS_NAME, news_doc());
    session.set_ranking("13 SIRALAMA.docx", ranking_doc(), at(12, 32));
    session.pick_block(0, 5).unwrap();
    session
        .assign_manual(3, vec![("ÜST BAŞLIK".into(), "ALT METİN".into())])
        .unwrap();
    let id = session.mix_findings()[0].finding.id.clone();
    session.apply_split(&id).unwrap();
    assert_ne!(session.rows()[0].matched_block, Some(5));
    assert!(session.manual_pairs(3).is_some());
}
