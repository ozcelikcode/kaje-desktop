use std::{
    fs,
    path::{Path, PathBuf},
};

use kaje_core::schedule::{PlanError, ScheduleConfig, to_toml};

use super::{
    ConfigError, ConfigStore, Settings, SettingsError, TagCaseSetting, ThemeSetting, cache_dir,
    write_atomic,
};

#[test]
fn atomik_yazma_hedefi_olusturur_ve_var_olani_degistirir() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("yeni").join("çıktı.xml");
    write_atomic(&output, b"<news/>").unwrap();
    write_atomic(&output, "<news>İ ı I i Ş Ğ Ü Ö Ç</news>".as_bytes()).unwrap();

    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        "<news>İ ı I i Ş Ğ Ü Ö Ç</news>"
    );
    assert_eq!(fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn atomik_yazma_hatasinda_hedef_korunur_ve_gecici_dosya_kalmaz() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("ci\u{0327}kti.xml");
    fs::create_dir(&output).unwrap();
    fs::write(output.join("koru"), b"original").unwrap();
    assert!(write_atomic(&output, b"test").is_err());
    assert_eq!(fs::read(output.join("koru")).unwrap(), b"original");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn eksik_ayar_varsayilanla_acilir_ve_toml_turkceyi_korur() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    assert_eq!(Settings::load(&path).unwrap(), Settings::default());
    let settings = Settings {
        tag_case: TagCaseSetting::Upper,
        output_path: Some(dir.path().join("I\u{0307}ĞÜÖÇ.xml")),
        type_: "İ ı I i Ş Ğ Ü Ö Ç".into(),
        ..Settings::default()
    };
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn eski_ayar_depo_varsayilani_ve_yeni_depo_ayarlari() {
    use crate::settings::RepoRootSetting;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, "tag_case = 'upper'\ntype = 'NEWS'\n").unwrap();
    let mut settings = Settings::load(&path).unwrap();
    assert_eq!(settings.tag_case, TagCaseSetting::Upper);
    assert!(
        settings.repo_roots[0]
            .path
            .ends_with(Path::new("KajeDesktop").join("Depo"))
    );
    settings.repo_roots = vec![RepoRootSetting {
        label: "İş Paylaşımı".into(),
        path: dir.path().join("I\u{307}ĞÜÖÇ"),
    }];
    settings.folder_template = "{yıl}/{ay}/{tür}".into();
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn config_missing_and_empty_settings_use_defaults_without_warning() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    for empty in [false, true] {
        if empty {
            fs::write(dir.path().join("settings.toml"), "").unwrap();
        }
        let settings = store.load_settings();
        assert_eq!(settings.value, Settings::default());
        assert_eq!(settings.warning, None);
        let schedule = store.load_schedule();
        assert_eq!(schedule.value, ScheduleConfig::default());
        assert_eq!(schedule.warning, None);
    }
}

#[test]
fn config_moves_corrupt_settings_and_schedule_to_timestamped_backups() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    for stem in ["settings", "schedule"] {
        let path = dir.path().join(format!("{stem}.toml"));
        let invalid = b"version = [";
        for _ in 0..2 {
            fs::write(&path, invalid).unwrap();
            let warning = if stem == "settings" {
                let loaded = store.load_settings();
                assert_eq!(loaded.value, Settings::default());
                loaded.warning.unwrap()
            } else {
                let loaded = store.load_schedule();
                assert_eq!(loaded.value, ScheduleConfig::default());
                loaded.warning.unwrap()
            };
            assert!(!path.exists());
            assert!(warning.contains("olarak saklandı"));
            let backup = fs::read_dir(dir.path())
                .unwrap()
                .map(|item| item.unwrap())
                .find(|item| warning.contains(item.file_name().to_str().unwrap()))
                .unwrap();
            let name = backup.file_name();
            let stamp = name
                .to_str()
                .unwrap()
                .strip_prefix(&format!("{stem}.bozuk-"))
                .unwrap()
                .strip_suffix(".toml")
                .unwrap();
            assert!(chrono::NaiveDateTime::parse_from_str(&stamp[..15], "%Y%m%d-%H%M%S").is_ok());
            assert_eq!(fs::read(backup.path()).unwrap(), invalid);
        }
    }
    assert_eq!(
        fs::read_dir(dir.path())
            .unwrap()
            .filter(|item| item
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".bozuk-"))
            .count(),
        4
    );
}

#[test]
fn config_preserves_corrupt_file_when_backup_is_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let store = ConfigStore::at(dir.path());
    fs::write(&path, "version = [").unwrap();
    let lock = crate::config::lock_config(&path).unwrap();

    let loaded = store.load_settings();
    assert_eq!(loaded.value, Settings::default());
    assert!(loaded.warning.unwrap().contains("yedeklenemedi"));
    assert!(store.save_settings(&Settings::default()).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "version = [");

    drop(lock);
    assert!(
        store
            .load_settings()
            .warning
            .unwrap()
            .contains("olarak saklandı")
    );
    assert!(!path.exists());
    store.save_settings(&Settings::default()).unwrap();
}

#[test]
fn config_invalid_schedule_cannot_replace_saved_plan() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("schedule.toml");
    let store = ConfigStore::at(dir.path());
    let mut plan = ScheduleConfig::default();
    store.save_schedule(&plan).unwrap();
    let saved = fs::read(&path).unwrap();
    let day = &mut plan.week.days[0].1;
    day.bulletins[1].start = day.bulletins[0].start;
    assert!(matches!(
        store.save_schedule(&plan),
        Err(ConfigError::InvalidPlan(errors))
            if matches!(errors.as_slice(), [PlanError::OverlappingBulletins { .. }])
    ));
    assert_eq!(fs::read(&path).unwrap(), saved);

    let invalid_toml = to_toml(&plan);
    fs::write(&path, &invalid_toml).unwrap();
    assert!(store.save_schedule(&ScheduleConfig::default()).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), invalid_toml);
    let loaded = store.load_schedule();
    assert_eq!(loaded.value, ScheduleConfig::default());
    assert!(loaded.warning.unwrap().contains("çakışıyor"));
    assert!(!path.exists());
}

#[test]
fn config_migrates_v0_and_reads_settings_without_new_fields() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let settings_path = dir.path().join("settings.toml");
    let schedule_path = dir.path().join("schedule.toml");
    for old in ["tag_case = 'upper'", "version = 0\ntag_case = 'upper'"] {
        fs::write(&settings_path, old).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.value.version, 1);
        assert_eq!(loaded.value.tag_case, TagCaseSetting::Upper);
        assert_eq!(loaded.value.theme, ThemeSetting::System);
        assert_eq!(loaded.value.search_rescan_minutes, 10);
        assert_eq!(loaded.warning, None);
        store.save_settings(&loaded.value).unwrap();
        assert!(
            fs::read_to_string(&settings_path)
                .unwrap()
                .contains("version = 1")
        );
    }
    let plan = ScheduleConfig {
        version: 0,
        ..ScheduleConfig::default()
    };
    fs::write(&schedule_path, to_toml(&plan)).unwrap();
    let loaded = store.load_schedule();
    assert_eq!(loaded.value, ScheduleConfig::default());
    assert_eq!(loaded.warning, None);
    store.save_schedule(&loaded.value).unwrap();
    assert!(
        fs::read_to_string(schedule_path)
            .unwrap()
            .contains("version = 1")
    );
}

#[test]
fn config_future_versions_warn_and_refuse_both_future_and_downgrade_saves() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let settings_path = dir.path().join("settings.toml");
    let schedule_path = dir.path().join("schedule.toml");
    let future_settings = "version = 2\ntheme = 'dark'\nnew_field = 'koru'\n";
    fs::write(&settings_path, future_settings).unwrap();
    let current_plan = ScheduleConfig::default();
    let future_plan = ScheduleConfig {
        version: 2,
        ..current_plan.clone()
    };
    let future_schedule = to_toml(&future_plan);
    fs::write(&schedule_path, &future_schedule).unwrap();

    let settings = store.load_settings();
    assert_eq!(settings.value.version, 2);
    assert_eq!(settings.value.theme, ThemeSetting::Dark);
    assert_eq!(
        settings.warning.as_deref(),
        Some("Bu ayar dosyası daha yeni bir Kaje sürümüyle yazılmış.")
    );
    let schedule = store.load_schedule();
    assert_eq!(schedule.value, future_plan);
    assert!(
        schedule
            .warning
            .unwrap()
            .contains("daha yeni bir Kaje sürümüyle yazılmış")
    );
    for value in [settings.value, Settings::default()] {
        assert!(matches!(
            store.save_settings(&value),
            Err(SettingsError::FutureVersion)
        ));
    }
    for value in [schedule.value, current_plan] {
        assert!(matches!(
            store.save_schedule(&value),
            Err(ConfigError::FutureVersion)
        ));
    }
    assert_eq!(fs::read_to_string(&settings_path).unwrap(), future_settings);
    assert_eq!(fs::read_to_string(&schedule_path).unwrap(), future_schedule);

    let unrecognized = "version = 3\ntheme = 'automatic'\n";
    fs::write(&settings_path, unrecognized).unwrap();
    let loaded = store.load_settings();
    assert!(
        loaded
            .warning
            .unwrap()
            .contains("daha yeni bir Kaje sürümüyle yazılmış")
    );
    assert_eq!(fs::read_to_string(settings_path).unwrap(), unrecognized);
}

#[test]
fn config_round_trips_turkish_paths_themes_and_search_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("İ ı I i Ş Ğ Ü Ö Ç S\u{0327}");
    let store = ConfigStore::at(&path);
    for (theme, minutes) in [(ThemeSetting::Light, 0), (ThemeSetting::Dark, 1440)] {
        let mut settings = Settings {
            output_path: Some(path.join("çıktı.xml")),
            theme,
            search_rescan_minutes: minutes,
            ..Settings::default()
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().value, settings);
        settings.search_rescan_minutes = 1441;
        assert!(matches!(
            store.save_settings(&settings),
            Err(SettingsError::SearchRescanMinutes)
        ));
        assert_eq!(store.load_settings().value.search_rescan_minutes, minutes);
    }
    let mut plan = ScheduleConfig::default();
    plan.week.days[5].1.bulletins[0].name = "İ ı I i Ş Ğ Ü Ö Ç S\u{0327}".into();
    plan.week.days[6].1.bulletins.clear();
    store.save_schedule(&plan).unwrap();
    assert_eq!(store.load_schedule().value, plan);
}

#[test]
fn config_limits_large_input_and_protects_non_file_targets() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let path = dir.path().join("settings.toml");
    let too_large = "Ş".repeat(32 * 1024 + 1);
    fs::write(&path, &too_large).unwrap();
    assert!(store.save_settings(&Settings::default()).is_err());
    assert!(store.load_settings().warning.unwrap().contains("64 KiB"));
    assert!(!path.exists());
    fs::create_dir(&path).unwrap();
    fs::write(path.join("koru"), "içerik").unwrap();
    assert!(
        store
            .load_settings()
            .warning
            .unwrap()
            .contains("Ayar dosyası okunamadı")
    );
    assert!(store.save_settings(&Settings::default()).is_err());
    assert_eq!(fs::read_to_string(path.join("koru")).unwrap(), "içerik");
}

#[test]
fn config_cache_path_is_absolute_and_platform_specific() {
    let cache = cache_dir().unwrap();
    assert!(cache.is_absolute());
    if cfg!(windows) {
        assert!(cache.ends_with(Path::new("KajeDesktop").join("cache")));
    } else {
        assert!(cache.ends_with(Path::new("Library").join("Caches").join("KajeDesktop")));
    }
}

#[test]
fn automation_settings_round_trip_with_old_defaults_and_selected_root() {
    use crate::settings::RepoRootSetting;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, "type = 'NEWS'\n").unwrap();
    let mut settings = Settings::load(&path).unwrap();
    assert!(!settings.auto_resort);
    assert!(!settings.auto_schedule_enabled);
    assert_eq!(settings.auto_lead_minutes, 15);
    assert!(settings.auto_source().is_none());
    settings.repo_roots.push(RepoRootSetting {
        label: "Ortak ŞĞÜÖÇ".into(),
        path: PathBuf::from(r"\\server\news"),
    });
    assert_eq!(settings.auto_source().unwrap().label, "Ortak ŞĞÜÖÇ");
    settings.auto_resort = true;
    settings.auto_schedule_enabled = true;
    settings.auto_lead_minutes = 120;
    settings.auto_source_root = Some(settings.repo_roots[0].label.clone());
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), settings);
    settings.auto_lead_minutes = 121;
    assert!(matches!(
        settings.save(&path),
        Err(SettingsError::AutoLeadMinutes)
    ));
    settings.auto_lead_minutes = 0;
    settings.auto_source_root = Some("Yok".into());
    assert!(matches!(
        settings.save(&path),
        Err(SettingsError::AutoSourceRoot)
    ));
}
