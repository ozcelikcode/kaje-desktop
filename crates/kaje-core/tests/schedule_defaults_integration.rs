//! Varsayılan haftalık plan ile dosya adı tanımanın birlikte çalıştığını doğrular.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use kaje_core::schedule::{
    BulletinRecognition, DateRecognition, FileKind, ScheduleWarning, check_ranking_file,
    day_bulletins, default_week_plan, recognize_bulletin, recognize_date,
};

fn at(h: u32, m: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 2, 4)
        .and_then(|d| d.and_time(NaiveTime::from_hms_opt(h, m, 0)?).into())
        .expect("geçerli test zamanı")
}

fn recognized(name: &str) -> String {
    let plan = default_week_plan();
    let bulletins = day_bulletins(at(9, 0).date(), &plan, &[]);
    match recognize_bulletin(name, &bulletins) {
        BulletinRecognition::Recognized(id) => id.0,
        other => format!("{other:?}"),
    }
}

#[test]
fn varsayilan_alias_lar_ile_tanima() {
    for (name, id) in [
        ("HAYIRLI SABAHLAR.docx", "hayirli-sabahlar"),
        ("ÖĞLEN SIRALAMA.docx", "ogle-arasi"),
        ("12 BÜLTENİ.docx", "ogle-arasi"),
        ("13 SIRALAMA.docx", "gunun-icinden"),
        ("15 BÜLTENİ.docx", "gun-ortasi"),
        ("5 BÜLTENİ.docx", "bes-bulteni"),
        ("ANA HABER'E DOĞRU.docx", "ana-habere-dogru"),
        ("ANA HABER'E.docx", "ana-habere-dogru"),
        ("ANA HABER SIRALAMA.docx", "ana-haber"),
    ] {
        assert_eq!(recognized(name), id, "{name}");
    }
}

#[test]
fn yanlis_bulten_yalniz_uyari_uretir() {
    let plan = default_week_plan();
    let bulletins = day_bulletins(at(14, 45).date(), &plan, &[]);
    let rec = recognize_bulletin("16 SIRALAMA.docx", &bulletins);
    let date = recognize_date("16 SIRALAMA.docx", FileKind::Ranking, at(14, 45).date());
    assert_eq!(date, DateRecognition::Unknown);
    let check = check_ranking_file(&rec, &date, at(14, 45), &plan, &[]);
    assert!(
        check
            .warnings
            .iter()
            .any(|w| matches!(w, ScheduleWarning::WrongBulletin { .. }))
    );
    let slot = check.slot_for_xml.expect("16:00 slotu");
    assert_eq!(slot.bulletin.id.0, "dunya-bulteni");
}

#[test]
fn saatsiz_tarihli_sira_dosyasi_beklenen_bulteni_kullanir() {
    let plan = default_week_plan();
    let now = at(12, 32);
    let bulletins = day_bulletins(now.date(), &plan, &[]);
    let rec = recognize_bulletin("04-SUBAT-SIRALAMA.docx", &bulletins);
    assert_eq!(rec, BulletinRecognition::Unknown);
    let date = recognize_date("04-SUBAT-SIRALAMA.docx", FileKind::Ranking, now.date());
    assert_eq!(date, DateRecognition::Recognized(now.date()));
    let check = check_ranking_file(&rec, &date, now, &plan, &[]);
    let slot = check.slot_for_xml.expect("beklenen slot");
    assert_eq!(slot.bulletin.id.0, "gunun-icinden");
    assert!(
        !check
            .warnings
            .iter()
            .any(|w| matches!(w, ScheduleWarning::WrongDate { .. }))
    );
}
