use std::{fs, path::Path};

use super::{Settings, TagCaseSetting, write_atomic};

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
