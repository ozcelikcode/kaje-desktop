use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use chrono::NaiveDate;
use kaje_core::repo::{
    Entry, FileKind, FolderKind, FolderTemplate, MonthFormat, RepoError, RepoRoot, RepoRootKind,
    TrashUser, copy_into, create_folder, ensure_dir_for, list_dir, list_trash, move_to_trash,
    probe_root, probe_root_with, purge, purge_older_than, rename, render, restore,
};

fn root(path: &Path, kind: RepoRootKind) -> RepoRoot {
    RepoRoot {
        id: "sınama".into(),
        label: "Haber Merkezi".into(),
        path: path.to_owned(),
        kind,
    }
}

#[test]
fn lists_directories_first_with_turkish_collation_and_hides_system_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    for name in ["Z", "C", "Ç", "Ğ", "G", ".kaje-cop"] {
        fs::create_dir(dir.join(name))?;
    }
    for name in [
        "I.DOCX",
        "i.doc",
        "I\u{307}stanbul.TXT",
        "Ö.PdF",
        "O.PNG",
        "Ş.WEBP",
        "S.gif",
        "U.tiff",
        "Ü.bmp",
        "~$Word.doc",
        "iş.KAJE-LOCK",
    ] {
        fs::write(dir.join(name), b"veri")?;
    }

    let entries = list_dir(dir)?;
    let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(&names[..7], ["C", "Ç", "G", "Ğ", "Z", "I.DOCX", "i.doc"]);
    // macOS normalizasyonu dosya adının saklanan biçimini değiştirebilir.
    assert_eq!(
        names[8..],
        ["O.PNG", "Ö.PdF", "S.gif", "Ş.WEBP", "U.tiff", "Ü.bmp"].map(|name| dir
            .join(name)
            .canonicalize()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned())
    );
    let kinds: Vec<_> = entries[5..].iter().map(|entry| entry.kind).collect();
    use FileKind::*;
    assert_eq!(
        kinds,
        [Docx, Doc, Txt, Image, Pdf, Image, Image, Image, Image]
    );
    let Entry {
        path, is_dir, size, ..
    } = &entries[5];
    assert_eq!(path, &dir.join("I.DOCX"));
    assert!(!is_dir);
    assert_eq!(*size, 4);
    for ext in ["png", "jpg", "JPEG", "BMP", "tif", "TIFF", "GIF", "webp"] {
        assert_eq!(
            FileKind::from_path(&Path::new("resim").with_extension(ext)),
            Image
        );
    }
    assert_eq!(FileKind::from_path(Path::new("tasarım.psd")), Other);
    Ok(())
}

#[test]
fn copies_recursively_and_preserves_existing_names_under_contention()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let from = create_folder(temp.path(), "Kaynak")?;
    let dest = create_folder(temp.path(), "Hedef")?;
    let folder = create_folder(&from, "bülten.1")?;
    fs::write(folder.join("İçerik.txt"), "şğüöç")?;
    let file = from.join("Gündem.docx");
    fs::write(&file, "yeni")?;
    fs::write(dest.join("Gündem.docx"), "eski")?;
    create_folder(&dest, "bülten.1")?;

    let copied = copy_into(&[file.clone(), folder.clone()], &dest)?;
    assert_eq!(
        copied,
        [dest.join("Gündem (2).docx"), dest.join("bülten.1 (2)")]
    );
    assert_eq!(fs::read_to_string(copied[1].join("İçerik.txt"))?, "şğüöç");

    thread::scope(|scope| {
        let one = scope.spawn(|| copy_into(std::slice::from_ref(&file), &dest));
        let two = scope.spawn(|| copy_into(std::slice::from_ref(&file), &dest));
        let mut paths = [one.join().unwrap().unwrap(), two.join().unwrap().unwrap()];
        paths.sort();
        assert_eq!(
            paths,
            [
                vec![dest.join("Gündem (3).docx")],
                vec![dest.join("Gündem (4).docx")]
            ]
        );
    });
    assert_eq!(fs::read_to_string(dest.join("Gündem.docx"))?, "eski");
    assert!(copy_into(std::slice::from_ref(&from), &folder).is_err());
    assert!(copy_into(&[], &dest)?.is_empty());
    assert!(rename(&copied[0], "Gündem.docx").is_err());
    let renamed = rename(&copied[0], "Yeni.docx")?;
    assert_eq!(fs::read_to_string(renamed)?, "yeni");
    let long_stem = "a".repeat(251);
    let long_name = format!("{long_stem}.txt");
    let long_source = from.join(&long_name);
    fs::write(&long_source, "yeni")?;
    fs::write(dest.join(long_name), "eski")?;
    let long_copy = copy_into(&[long_source], &dest)?;
    assert_eq!(
        long_copy,
        [dest.join(format!("{} (2).txt", "a".repeat(247)))]
    );
    assert_eq!(fs::read_to_string(&long_copy[0])?, "yeni");
    assert!(create_folder(&dest, "../kaçış").is_err());
    assert!(create_folder(&dest, "").is_err());
    assert!(create_folder(&dest, &"ş".repeat(256)).is_err());
    Ok(())
}

#[test]
fn validates_and_renders_templates() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = root(temp.path(), RepoRootKind::Local);
    let date = NaiveDate::from_ymd_opt(2026, 2, 4).unwrap();
    let text = "{yıl}/{ay}/{gün}/{bülten}/{tür}";
    let sayısal = FolderTemplate::new(text, MonthFormat::Number)?;
    let ay_adı = FolderTemplate::new(text, MonthFormat::TurkishName)?;
    let bulletin = "I\u{307} ı I i Ş Ğ Ü Ö Ç";
    let expected: PathBuf = ["2026", "02", "04", "İ ı I i Ş Ğ Ü Ö Ç", "KJ"]
        .iter()
        .collect();
    assert_eq!(render(&sayısal, date, bulletin, FolderKind::Kj), expected);
    let dir = ensure_dir_for(&root, &ay_adı, date, bulletin, FolderKind::Design)?;
    assert!(dir.is_dir());
    assert!(dir.ends_with(Path::new("2026/ŞUBAT/04/İ ı I i Ş Ğ Ü Ö Ç/Tasarım")));
    assert_eq!(
        render(&ay_adı, date, "Bülten", FolderKind::News)
            .file_name()
            .unwrap(),
        "Haber"
    );

    for invalid in [
        "",
        "/",
        "/{ay}",
        "{ay}/",
        "{ay}//{gün}",
        "../{ay}",
        "./{gün}",
        "{zaman}",
        "{yıl",
        "ay}",
        "{{ay}}",
        "C:/KJ",
        "D:\\KJ",
        ".kaje-cop/KJ",
    ] {
        assert!(
            FolderTemplate::new(invalid, MonthFormat::Number).is_err(),
            "{invalid:?}"
        );
    }
    assert!(FolderTemplate::new(&"ğ".repeat(4097), MonthFormat::Number).is_err());
    assert!(FolderTemplate::new(&"ğ".repeat(256), MonthFormat::Number).is_err());

    let label = FolderTemplate::new("{bülten}", MonthFormat::Number)?;
    assert_eq!(
        render(&label, date, &"ğ".repeat(50_000), FolderKind::Kj),
        PathBuf::from("ğ".repeat(255))
    );
    let decomposed = FolderTemplate::new("{gu\u{308}n}", MonthFormat::Number)?;
    assert_eq!(
        render(&decomposed, date, "", FolderKind::Kj),
        Path::new("04")
    );
    for (input, expected) in [
        ("İ ı I i Ş Ğ Ü Ö Ç", "İ ı I i Ş Ğ Ü Ö Ç"),
        ("I\u{307}", "İ"),
        ("A<B>C:D\"E/F\\G|H?I*J", "A_B_C_D_E_F_G_H_I_J"),
        ("a\0\x1f\u{7f}b", "a___b"),
        ("Öğle.  . ", "Öğle"),
        ("a.b", "a.b"),
        ("CON", "_CON"),
        ("PRN.txt", "_PRN.txt"),
        ("aux", "_aux"),
        ("Nul", "_Nul"),
        ("COM1", "_COM1"),
        ("CoM9.doc", "_CoM9.doc"),
        ("LPT1", "_LPT1"),
        ("lpt9", "_lpt9"),
        ("LPT²", "_LPT²"),
        ("COM0", "COM0"),
        ("LPT10", "LPT10"),
        ("CON .txt", "_CON .txt"),
        ("...", "_"),
        ("", "_"),
        (" ", "_"),
        (".kaje-cop", "_.kaje-cop"),
        ("~$dosya", "_~$dosya"),
        ("a.kaje-lock", "a.kaje-lock_"),
    ] {
        assert_eq!(
            render(&label, date, input, FolderKind::Kj),
            Path::new(expected),
            "{input:?}"
        );
    }
    Ok(())
}

fn trash_round_trip(kind: RepoRootKind) -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = root(temp.path(), kind);
    let actor = TrashUser {
        name: "Gökçe",
        machine: "KJ-01",
    };
    let folder = create_folder(temp.path(), "Haberler")?;
    let original = folder.join("Gündem.docx");
    assert!(list_trash(&root)?.is_empty());
    assert!(move_to_trash(&root, temp.path(), &actor).is_err());

    fs::write(&original, "birinci")?;
    let first = move_to_trash(&root, &original, &actor)?;
    fs::write(&original, "ikinci")?;
    let second = move_to_trash(&root, &original, &actor)?;
    assert_ne!(first.id(), second.id());
    assert!(!original.exists());
    let list = list_trash(&root)?;
    assert_eq!(list.len(), 2);
    for item in &list {
        assert_eq!(item.original_path(), Path::new("Haberler/Gündem.docx"));
        assert_eq!(item.deleted_by(), "Gökçe");
        assert_eq!(item.machine(), "KJ-01");
        assert!(!item.is_dir());
    }
    fs::write(&original, "üçüncü")?;
    let restored = restore(&first)?.path;
    assert_eq!(restored, folder.join("Gündem (2).docx"));
    assert_eq!(fs::read_to_string(&restored)?, "birinci");
    assert_eq!(fs::read_to_string(&original)?, "üçüncü");
    purge(&second)?;
    assert!(list_trash(&root)?.is_empty());

    let directory = move_to_trash(&root, &folder, &actor)?;
    assert!(directory.is_dir());
    assert!(!folder.exists());
    let recreated = restore(&directory)?.path;
    assert_eq!(fs::read_to_string(recreated.join("Gündem.docx"))?, "üçüncü");

    let file_again = move_to_trash(&root, &original, &actor)?;
    fs::remove_dir_all(&folder)?;
    assert_eq!(restore(&file_again)?.path, original);

    let old = move_to_trash(&root, &original, &actor)?;
    assert_eq!(purge_older_than(&root, 7)?, 0);
    let metadata = temp
        .path()
        .join(".kaje-cop")
        .join(old.id())
        .join("meta.json");
    let mut json: serde_json::Value = serde_json::from_reader(fs::File::open(&metadata)?)?;
    json["deleted_at"] = "2000-01-01T00:00:00Z".into();
    fs::write(metadata, serde_json::to_vec(&json)?)?;
    assert_eq!(purge_older_than(&root, 7)?, 1);
    assert!(list_trash(&root)?.is_empty());
    Ok(())
}

#[test]
fn trash_on_local_root() -> Result<(), Box<dyn std::error::Error>> {
    trash_round_trip(RepoRootKind::Local)
}

#[test]
fn trash_on_mock_network_root() -> Result<(), Box<dyn std::error::Error>> {
    trash_round_trip(RepoRootKind::Network)
}

#[test]
fn probe_times_out_without_waiting_for_io() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let local = root(temp.path(), RepoRootKind::Local);
    probe_root(&local, Duration::from_secs(2))?;
    let remote = root(Path::new(r"\\sunucu\paylasim"), RepoRootKind::Network);
    let (release, block) = mpsc::channel::<()>();
    let start = Instant::now();
    let error = probe_root_with(&remote, Duration::from_millis(25), move |_| {
        block
            .recv_timeout(Duration::from_secs(3))
            .map_err(io::Error::other)
    })
    .unwrap_err();
    assert!(matches!(error, RepoError::Unreachable { .. }));
    assert_eq!(
        error.to_string(),
        r"\\sunucu\paylasim şu anda erişilemiyor. Ağ bağlantısını kontrol edin."
    );
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(release);
    Ok(())
}

#[test]
fn does_not_restore_untrusted_or_oversized_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let base = create_folder(temp.path(), "Depo")?;
    let external = temp.path().join("dışarı.txt");
    fs::write(&external, "koru")?;
    let root = root(&base, RepoRootKind::Network);
    let actor = TrashUser {
        name: "Derya",
        machine: "KJ-02",
    };
    assert!(move_to_trash(&root, &external, &actor).is_err());

    let source = base.join("iç.txt");
    fs::write(&source, "sakla")?;
    let trashed = move_to_trash(&root, &source, &actor)?;
    let record = base.join(".kaje-cop").join(trashed.id()).join("meta.json");
    let valid = fs::read(&record)?;
    let mut data: serde_json::Value = serde_json::from_slice(&valid)?;
    data["original_path"] = "../dışarı.txt".into();
    fs::write(&record, serde_json::to_vec(&data)?)?;
    assert!(matches!(
        list_trash(&root),
        Err(RepoError::InvalidInput { .. })
    ));

    fs::write(&record, vec![b' '; 64 * 1024 + 1])?;
    assert!(matches!(
        list_trash(&root),
        Err(RepoError::InvalidInput { .. })
    ));
    fs::write(record, valid)?;
    assert_eq!(restore(&list_trash(&root)?[0])?.path, source);
    assert_eq!(fs::read_to_string(&external)?, "koru");
    Ok(())
}

const RACE_ROUNDS: usize = 50;

#[test]
fn simultaneous_restore_and_purge_have_one_winner() -> Result<(), Box<dyn std::error::Error>> {
    let actor = TrashUser {
        name: "Derya",
        machine: "KJ-02",
    };
    let (mut restores, mut purges) = (0, 0);
    for _ in 0..RACE_ROUNDS {
        let temp = tempfile::tempdir()?;
        let root = root(temp.path(), RepoRootKind::Network);
        let source = create_folder(temp.path(), "Haber İŞ")?;
        fs::write(source.join("iç.txt"), "haber ı İ ş ğ")?;
        fs::create_dir(source.join("alt"))?;
        fs::write(source.join("alt").join("Ölçü.txt"), "çok")?;
        let item = move_to_trash(&root, &source, &actor)?;
        let barrier = std::sync::Barrier::new(2);
        let (restored, purged) = thread::scope(|scope| {
            let restored = scope.spawn(|| {
                barrier.wait();
                restore(&item)
            });
            let purged = scope.spawn(|| {
                barrier.wait();
                purge(&item)
            });
            (restored.join().unwrap(), purged.join().unwrap())
        });
        match (restored, purged) {
            (Ok(restored), Err(loser)) => {
                restores += 1;
                assert!(matches!(loser, RepoError::Busy { .. }), "{loser:?}");
                assert_eq!(restored.path, source);
                assert!(!restored.partial);
                assert_eq!(
                    fs::read_to_string(restored.path.join("iç.txt"))?,
                    "haber ı İ ş ğ"
                );
                assert_eq!(
                    fs::read_to_string(restored.path.join("alt").join("Ölçü.txt"))?,
                    "çok"
                );
            }
            (Err(loser), Ok(())) => {
                purges += 1;
                assert!(matches!(loser, RepoError::Busy { .. }), "{loser:?}");
                assert_eq!(
                    loser.to_string(),
                    "Bu öğe üzerinde başka bir işlem sürüyor."
                );
                assert!(!source.exists());
            }
            other => panic!("tam bir kazanan bekleniyordu: {other:?}"),
        }
        assert!(list_trash(&root)?.is_empty());
        assert_eq!(fs::read_dir(temp.path().join(".kaje-cop"))?.count(), 0);
    }
    assert_eq!(restores + purges, RACE_ROUNDS);
    Ok(())
}

#[test]
fn concurrent_restores_and_purges_of_one_item_have_one_winner()
-> Result<(), Box<dyn std::error::Error>> {
    let actor = TrashUser {
        name: "Ilgın",
        machine: "KJ-03",
    };
    for _ in 0..RACE_ROUNDS {
        let temp = tempfile::tempdir()?;
        let root = root(temp.path(), RepoRootKind::Network);
        let source = temp.path().join("Gündem.docx");
        fs::write(&source, "içerik")?;
        let item = move_to_trash(&root, &source, &actor)?;
        let barrier = std::sync::Barrier::new(4);
        let results = thread::scope(|scope| {
            let workers: Vec<_> = (0..4)
                .map(|index| {
                    let (item, barrier) = (&item, &barrier);
                    scope.spawn(move || {
                        barrier.wait();
                        if index % 2 == 0 {
                            restore(item).map(Some)
                        } else {
                            purge(item).map(|()| None)
                        }
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap())
                .collect::<Vec<_>>()
        });
        let winners: Vec<_> = results.iter().filter(|result| result.is_ok()).collect();
        assert_eq!(winners.len(), 1, "{results:?}");
        for result in &results {
            if let Err(error) = result {
                assert!(matches!(error, RepoError::Busy { .. }), "{error:?}");
            }
        }
        match winners[0] {
            Ok(Some(restored)) => {
                assert_eq!(restored.path, source);
                assert_eq!(fs::read_to_string(&source)?, "içerik");
            }
            _ => assert!(!source.exists()),
        }
        assert!(list_trash(&root)?.is_empty());
    }
    Ok(())
}

/// Silinemeyen bir alt klasörle kalıcı silmeyi yarıda bırakır: kalan içerik çöp kutusuna
/// döner, kayıt `partial` olur ve geri yükleme bunu bildirir.
#[cfg(unix)]
#[test]
fn interrupted_purge_is_recovered_and_reported_as_partial() -> Result<(), Box<dyn std::error::Error>>
{
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir()?;
    let root = root(temp.path(), RepoRootKind::Network);
    let actor = TrashUser {
        name: "Şule",
        machine: "KJ-04",
    };
    let source = create_folder(temp.path(), "Bülten")?;
    fs::write(source.join("silinir.txt"), "geçici")?;
    let locked = source.join("kilitli");
    fs::create_dir(&locked)?;
    fs::write(locked.join("kalır.txt"), "kalıcı")?;
    let item = move_to_trash(&root, &source, &actor)?;
    assert!(!item.is_partial());
    let payload_locked = temp
        .path()
        .join(".kaje-cop")
        .join(item.id())
        .join("payload")
        .join("kilitli");
    fs::set_permissions(&payload_locked, fs::Permissions::from_mode(0o555))?;
    if fs::remove_file(payload_locked.join("kalır.txt")).is_ok() {
        // Yönetici olarak çalışırken izinler uygulanmaz; senaryo kurulamaz.
        return Ok(());
    }

    let error = purge(&item).unwrap_err();
    assert!(matches!(error, RepoError::Io { .. }), "{error:?}");
    let listed = list_trash(&root)?;
    assert_eq!(listed.len(), 1);
    assert!(listed[0].is_partial());
    assert!(listed[0].is_dir());

    let restored = restore(&listed[0])?;
    fs::set_permissions(source.join("kilitli"), fs::Permissions::from_mode(0o755))?;
    assert_eq!(restored.path, source);
    assert!(restored.partial);
    assert_eq!(
        fs::read_to_string(source.join("kilitli").join("kalır.txt"))?,
        "kalıcı"
    );
    assert!(list_trash(&root)?.is_empty());
    Ok(())
}

#[test]
fn operations_on_a_finished_item_report_busy() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = root(temp.path(), RepoRootKind::Local);
    let actor = TrashUser {
        name: "Ümit",
        machine: "KJ-05",
    };
    let source = temp.path().join("ı.txt");
    fs::write(&source, "x")?;
    let item = move_to_trash(&root, &source, &actor)?;
    purge(&item)?;
    assert!(matches!(restore(&item), Err(RepoError::Busy { .. })));
    assert!(matches!(purge(&item), Err(RepoError::Busy { .. })));
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_cannot_escape_a_root_during_restore_or_template_creation()
-> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir()?;
    let base = create_folder(temp.path(), "Depo")?;
    let outside = create_folder(temp.path(), "Dış")?;
    let parent = create_folder(&base, "Haber")?;
    let source = parent.join("iç.txt");
    fs::write(&source, "haber")?;
    let root = root(&base, RepoRootKind::Local);
    let actor = TrashUser {
        name: "Derya",
        machine: "KJ-02",
    };
    let item = move_to_trash(&root, &source, &actor)?;
    fs::remove_dir(&parent)?;
    symlink(&outside, &parent)?;
    assert!(restore(&item).is_err());
    let date = NaiveDate::from_ymd_opt(2026, 2, 4).unwrap();
    let template = FolderTemplate::new("Haber/{tür}", MonthFormat::Number)?;
    assert!(ensure_dir_for(&root, &template, date, "", FolderKind::Kj).is_err());
    assert!(fs::read_dir(outside)?.next().is_none());
    assert_eq!(list_trash(&root)?.len(), 1);
    Ok(())
}

#[test]
fn trash_copy_keeps_original_and_records_reason() -> Result<(), Box<dyn std::error::Error>> {
    use kaje_core::repo::trash::copy_to_trash;

    let storage = tempfile::tempdir()?;
    let root = root(storage.path(), RepoRootKind::Local);
    let path = root.path.join("İş.txt");
    fs::write(&path, "özgün")?;
    let user = TrashUser {
        name: "Ayşe",
        machine: "Masa",
    };
    let first = copy_to_trash(&root, &path, user, "Düzenleme öncesi yedek")?;
    let second = copy_to_trash(&root, &path, user, "İkinci yedek")?;
    assert_ne!(first.id(), second.id());
    assert_eq!(fs::read_to_string(&path)?, "özgün");
    let listed = list_trash(&root)?;
    assert!(listed.contains(&first) && listed.contains(&second));
    assert_eq!(first.original_path(), Path::new("İş.txt"));
    assert_eq!(first.reason(), Some("Düzenleme öncesi yedek"));
    assert_eq!(first.deleted_by(), "Ayşe");
    let restored = restore(&first)?.path;
    assert_eq!(restored, root.path.join("İş (2).txt"));
    assert_eq!(fs::read_to_string(restored)?, "özgün");
    assert!(copy_to_trash(&root, Path::new("../İş.txt"), user, "yedek").is_err());
    assert!(copy_to_trash(&root, &path, user, &"ş".repeat(65_536)).is_err());
    assert_eq!(list_trash(&root)?, [second]);
    Ok(())
}

#[test]
fn trash_move_reads_metadata_without_reason() -> Result<(), Box<dyn std::error::Error>> {
    let storage = tempfile::tempdir()?;
    let root = root(storage.path(), RepoRootKind::Local);
    let path = root.path.join("haber.txt");
    fs::write(&path, "özgün")?;
    let item = move_to_trash(
        &root,
        &path,
        &TrashUser {
            name: "Ayşe",
            machine: "Masa",
        },
    )?;
    assert!(!path.exists());
    assert_eq!(item.reason(), None);
    let meta = root
        .path
        .join(".kaje-cop")
        .join(item.id())
        .join("meta.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&meta)?)?;
    old.as_object_mut().expect("JSON nesnesi").remove("reason");
    fs::write(meta, serde_json::to_vec(&old)?)?;
    assert_eq!(list_trash(&root)?, [item]);
    Ok(())
}
