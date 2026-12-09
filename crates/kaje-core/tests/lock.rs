//! Görev 018: düzenleme kilidi ve Word sahip dosyası. Kilit yalnız bilgi verir.
mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Barrier},
    thread,
};

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use common::{crate_dir, nfc, sample_docx_by_nfc_name};
use kaje_core::{
    docx::read_docx_file,
    lock::{
        DEFAULT_STALE_AFTER, EditingStatus, LockOutcome, REFRESH_INTERVAL, WordOwner, acquire,
        acquire_with, editing_status, lock_path, refresh, release, word_owner,
    },
    schedule::{Clock, ScheduleConfig, default_week_plan},
    session::{RankingSession, SessionSettings},
    xml::TagCase,
};

fn at(h: u32, m: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 2, 4)
        .and_then(|d| d.and_time(NaiveTime::from_hms_opt(h, m, 0)?).into())
        .expect("geçerli test zamanı")
}

fn news_file(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, b"icerik").unwrap();
    path
}

fn holder(outcome: &LockOutcome) -> Option<&str> {
    match outcome {
        LockOutcome::HeldBy(info) | LockOutcome::Stale(info) => Some(&info.user),
        LockOutcome::Acquired => None,
    }
}

/// Word sahip dosyası: ad uzunluğu + ANSI ad (54 bayta kadar), 54'te u16 uzunluk,
/// 56'dan itibaren UTF-16LE ad.
fn owner_bytes(name: &str) -> Vec<u8> {
    let ansi: Vec<u8> = name
        .chars()
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect();
    let mut bytes = vec![0u8; 54];
    bytes[0] = ansi.len() as u8;
    bytes[1..1 + ansi.len()].copy_from_slice(&ansi);
    let units: Vec<u16> = name.encode_utf16().collect();
    bytes.extend((units.len() as u16).to_le_bytes());
    bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    bytes.resize(162, 0);
    bytes
}

#[test]
fn kilit_dosyasi_dosyanin_yaninda_gizli_adla() {
    let path = Path::new("paylasim").join("04 ŞUBAT 2026.docx");
    assert_eq!(
        lock_path(&path).unwrap(),
        Path::new("paylasim").join(".04 ŞUBAT 2026.docx.kaje-lock")
    );
    assert!(lock_path(Path::new("")).is_err());
}

#[test]
fn edinme_baskasinda_yenileme_ve_birakma() {
    let dir = tempfile::tempdir().unwrap();
    let path = news_file(dir.path(), "haber.docx");
    let lock = lock_path(&path).unwrap();

    assert_eq!(
        acquire(&path, "Ayşe", "PC-1", at(10, 0)).unwrap(),
        LockOutcome::Acquired
    );
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&lock).unwrap()).unwrap();
    for field in [
        "user",
        "machine",
        "started_at",
        "refreshed_at",
        "app_version",
    ] {
        assert!(json.get(field).is_some(), "{field} eksik: {json}");
    }
    assert_eq!(json["user"], "Ayşe");

    // Başkası: bilgi alır, kilit değişmez.
    let other = acquire(&path, "İsmail", "PC-2", at(10, 5)).unwrap();
    assert_eq!(holder(&other), Some("Ayşe"));
    assert!(matches!(other, LockOutcome::HeldBy(_)));
    match editing_status(&path, at(10, 5)).unwrap() {
        EditingStatus::App(info) => {
            assert!(info.is_owned_by("Ayşe", "PC-1"));
            assert_eq!(info.started_at, at(10, 0));
        }
        status => panic!("uygulama kilidi bekleniyordu: {status:?}"),
    }

    // Yenileme: başlangıç korunur, son yenileme ilerler.
    let later = at(10, 0) + REFRESH_INTERVAL * 4;
    assert_eq!(
        refresh(&path, "Ayşe", "PC-1", later).unwrap(),
        LockOutcome::Acquired
    );
    let EditingStatus::App(info) = editing_status(&path, later).unwrap() else {
        panic!("uygulama kilidi bekleniyordu");
    };
    assert_eq!((info.started_at, info.refreshed_at), (at(10, 0), later));
    // Yenilenen kilit 9 dk sonra hâlâ güncel.
    assert!(matches!(
        acquire(&path, "İsmail", "PC-2", later + TimeDelta::minutes(9)).unwrap(),
        LockOutcome::HeldBy(_)
    ));

    // Başkası bırakamaz; sahibi bırakır.
    assert!(!release(&path, "İsmail", "PC-2").unwrap());
    assert!(lock.exists());
    assert!(release(&path, "Ayşe", "PC-1").unwrap());
    assert!(!lock.exists());
    assert!(!release(&path, "Ayşe", "PC-1").unwrap());
    assert_eq!(editing_status(&path, later).unwrap(), EditingStatus::Free);
}

#[test]
fn bayat_kilit_bildirilir_ve_devralinir() {
    let dir = tempfile::tempdir().unwrap();
    let path = news_file(dir.path(), "bayat.docx");
    acquire(&path, "Ayşe", "PC-1", at(9, 0)).unwrap();
    let stale_time = at(9, 0) + DEFAULT_STALE_AFTER + TimeDelta::seconds(1);

    match editing_status(&path, stale_time).unwrap() {
        EditingStatus::Stale(info) => assert_eq!(info.user, "Ayşe"),
        status => panic!("bayat kilit bekleniyordu: {status:?}"),
    }
    // Eşik tam sınırda henüz bayat değil.
    assert!(matches!(
        editing_status(&path, at(9, 0) + DEFAULT_STALE_AFTER).unwrap(),
        EditingStatus::App(_)
    ));

    let outcome = acquire(&path, "İsmail", "PC-2", stale_time).unwrap();
    assert!(matches!(&outcome, LockOutcome::Stale(info) if info.user == "Ayşe"));
    let EditingStatus::App(info) = editing_status(&path, stale_time).unwrap() else {
        panic!("yeni kilit bekleniyordu");
    };
    assert!(info.is_owned_by("İsmail", "PC-2"));
    // Eski sahip geri dönünce bilgi alır.
    assert!(matches!(
        acquire(&path, "Ayşe", "PC-1", stale_time).unwrap(),
        LockOutcome::HeldBy(_)
    ));

    // Eşik parametresi.
    let short = TimeDelta::minutes(1);
    assert!(matches!(
        acquire_with(&path, "Ayşe", "PC-1", stale_time + short * 2, short).unwrap(),
        LockOutcome::Stale(_)
    ));
}

#[test]
fn bozuk_kilit_sahipsiz_sayilir() {
    let dir = tempfile::tempdir().unwrap();
    let path = news_file(dir.path(), "bozuk.docx");
    fs::write(lock_path(&path).unwrap(), b"{yarim").unwrap();
    assert_eq!(
        editing_status(&path, at(9, 0)).unwrap(),
        EditingStatus::Free
    );
    assert_eq!(
        acquire(&path, "Ayşe", "PC-1", at(9, 0)).unwrap(),
        LockOutcome::Acquired
    );
    assert!(matches!(
        editing_status(&path, at(9, 0)).unwrap(),
        EditingStatus::App(_)
    ));
}

#[test]
fn yarista_tek_kazanan() {
    for round in 0..20 {
        let dir = tempfile::tempdir().unwrap();
        let path = news_file(dir.path(), &format!("yaris-{round}.docx"));
        let threads = 8;
        let barrier = Arc::new(Barrier::new(threads));
        let results: Vec<_> = (0..threads)
            .map(|index| {
                let (path, barrier) = (path.clone(), barrier.clone());
                thread::spawn(move || {
                    barrier.wait();
                    let user = format!("kullanıcı-{index}");
                    (
                        user.clone(),
                        acquire(&path, &user, "PC", at(10, 0)).unwrap(),
                    )
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        let winners: Vec<_> = results
            .iter()
            .filter(|(_, outcome)| *outcome == LockOutcome::Acquired)
            .map(|(user, _)| user.clone())
            .collect();
        assert_eq!(winners.len(), 1, "{results:?}");
        for (_, outcome) in &results {
            if let Some(user) = holder(outcome) {
                assert_eq!(user, winners[0]);
            }
        }
    }
}

#[test]
fn bayat_kilit_yarisinda_tek_kazanan() {
    for round in 0..20 {
        let dir = tempfile::tempdir().unwrap();
        let path = news_file(dir.path(), &format!("bayat-yaris-{round}.docx"));
        acquire(&path, "Eski", "PC-0", at(8, 0)).unwrap();
        let barrier = Arc::new(Barrier::new(2));
        let results: Vec<_> = (0..2)
            .map(|index| {
                let (path, barrier) = (path.clone(), barrier.clone());
                thread::spawn(move || {
                    barrier.wait();
                    let user = format!("kullanıcı-{index}");
                    (
                        user.clone(),
                        acquire(&path, &user, "PC", at(10, 0)).unwrap(),
                    )
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        let winners: Vec<_> = results
            .iter()
            .filter(|(_, outcome)| !matches!(outcome, LockOutcome::HeldBy(_)))
            .collect();
        assert_eq!(winners.len(), 1, "{results:?}");
        let EditingStatus::App(info) = editing_status(&path, at(10, 0)).unwrap() else {
            panic!("kilit bekleniyordu");
        };
        assert_eq!(info.user, winners[0].0);
        let loser = results.iter().find(|r| r.0 != winners[0].0).unwrap();
        assert_eq!(holder(&loser.1), Some(winners[0].0.as_str()));
    }
}

#[test]
fn word_sahip_dosyasi_ad_kurali_ve_ad() {
    let dir = tempfile::tempdir().unwrap();
    let cases = [
        // (belge, sahip dosyası)
        ("Document.docx", "~$cument.docx"),
        ("04 ŞUBAT 2026.docx", "~$ ŞUBAT 2026.docx"),
        ("ŞÜKRÜ.docx", "~$ŞÜKRÜ.docx"),
        ("a.docx", "~$a.docx"),
        ("Gündem1.docx", "~$ündem1.docx"),
    ];
    for (document, owner) in cases {
        let path = news_file(dir.path(), document);
        assert_eq!(word_owner(&path), None, "{document}");
        fs::write(dir.path().join(owner), owner_bytes("Şükrü Öztürk")).unwrap();
        assert_eq!(
            word_owner(&path),
            Some(WordOwner {
                name: Some("Şükrü Öztürk".into())
            }),
            "{document}"
        );
        fs::remove_file(dir.path().join(owner)).unwrap();
    }

    // Ad okunamazsa yine de "birisi düzenliyor".
    let path = news_file(dir.path(), "Bilinmeyen.docx");
    fs::write(dir.path().join("~$linmeyen.docx"), [0u8; 3]).unwrap();
    assert_eq!(
        editing_status(&path, at(9, 0)).unwrap(),
        EditingStatus::Word(WordOwner { name: None })
    );
}

#[test]
fn guncel_uygulama_kilidi_word_bilgisinden_once_gelir() {
    let dir = tempfile::tempdir().unwrap();
    let path = news_file(dir.path(), "Oncelik.docx");
    fs::write(dir.path().join("~$celik.docx"), owner_bytes("Ali")).unwrap();
    acquire(&path, "Ayşe", "PC-1", at(9, 0)).unwrap();
    assert!(matches!(
        editing_status(&path, at(9, 1)).unwrap(),
        EditingStatus::App(_)
    ));
    // Kilit bayatlayınca Word bilgisi gösterilir.
    assert_eq!(
        editing_status(&path, at(10, 0)).unwrap(),
        EditingStatus::Word(WordOwner {
            name: Some("Ali".into())
        })
    );
}

struct FixedClock(NaiveDateTime);

impl Clock for FixedClock {
    fn now(&self) -> NaiveDateTime {
        self.0
    }
}

/// Kural 7: kilitli ve Word'de açık dosyalar sıralamaya yine yüklenir, XML üretilir.
#[test]
fn kilit_siralamayi_asla_engellemez() {
    let dir = tempfile::tempdir().unwrap();
    let samples = sample_docx_by_nfc_name();
    let news = dir.path().join(nfc("04 ŞUBAT 2026.docx"));
    fs::copy(&samples[&nfc("04 ûUBAT 2026.docx")], &news).unwrap();
    let ranking = dir.path().join("04-SUBAT-SIRALAMA.docx");
    fs::copy(
        crate_dir().join("../../samples/word/04-SUBAT-SIRALAMA.docx"),
        &ranking,
    )
    .unwrap();

    for path in [&news, &ranking] {
        acquire(path, "Başkası", "PC-9", at(12, 30)).unwrap();
    }
    fs::write(
        dir.path().join(nfc("~$ ŞUBAT 2026.docx")),
        owner_bytes("Word Kullanıcısı"),
    )
    .unwrap();
    assert!(matches!(
        editing_status(&news, at(12, 32)).unwrap(),
        EditingStatus::App(_)
    ));
    assert!(matches!(
        acquire(&news, "Ben", "PC-1", at(12, 32)).unwrap(),
        LockOutcome::HeldBy(_)
    ));

    let settings = SessionSettings {
        schedule: ScheduleConfig {
            version: 1,
            week: default_week_plan(),
            exceptions: Vec::new(),
        },
        tag_case: TagCase::Lower,
        type_: "NEWS".to_owned(),
        template_id: "00007".to_owned(),
    };
    let mut session = RankingSession::new(settings, Box::new(FixedClock(at(12, 32))));
    session.add_news("04 ŞUBAT 2026.docx", read_docx_file(&news).unwrap());
    session.set_ranking(
        "13 SIRALAMA.docx",
        read_docx_file(&ranking).unwrap(),
        at(12, 32),
    );
    assert!(session.summary().transferred > 0);
    assert!(session.xml_text().to_uppercase().contains("ÜST_KJ>"));
}
