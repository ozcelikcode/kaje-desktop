use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use chrono::{NaiveDate, NaiveDateTime};
use kaje_core::schedule::Clock;
use kaje_platform::Settings;
use slint::Model;
use tempfile::{TempDir, tempdir};

use crate::{
    ranking_view::{Filter, View},
    state::{Change, LoadKind, State},
};

struct FixedClock(NaiveDateTime);

impl Clock for FixedClock {
    fn now(&self) -> NaiveDateTime {
        self.0
    }
}

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples/word")
}

fn at_load() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 2, 4)
        .unwrap()
        .and_hms_opt(12, 32, 0)
        .unwrap()
}

fn fixture(ranking_name: &str) -> (TempDir, State, PathBuf, PathBuf) {
    let dir = tempdir().unwrap();
    let output = dir.path().join("çıktı.xml");
    let settings = Settings {
        output_path: Some(output.clone()),
        ..Settings::default()
    };
    let state = State::new(settings, Box::new(FixedClock(at_load())));
    let news = dir.path().join("04 S\u{0327}UBAT 2026.docx");
    let original = fs::read_dir(samples())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            // Dosya adı checkout'a göre NFC ("û") veya NFD ("u" + U+0302) gelebilir;
            // yalnız Unicode biçiminden bağımsız kısımlarla eşleştir.
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            name.starts_with("04 ") && name.ends_with("UBAT 2026.docx")
        })
        .unwrap();
    fs::copy(original, &news).unwrap();
    let ranking = dir.path().join(ranking_name);
    fs::copy(samples().join("04-SUBAT-SIRALAMA.docx"), &ranking).unwrap();
    (dir, state, news, ranking)
}

#[test]
fn subat_dosyalari_arayuze_ve_ayni_xml_dosyasina_gider() {
    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    state
        .change(Change::Load(LoadKind::News, vec![news]))
        .unwrap();
    let output = dir.path().join("çıktı.xml");
    assert!(!output.exists());
    state
        .change(Change::Load(LoadKind::Ranking, vec![ranking]))
        .unwrap();

    let view = View::new(&state.session, &Filter::default());
    assert_eq!(view.rows.len(), 23);
    assert_eq!(view.summary.transferred, 23);
    assert_eq!(view.summary.kj_count, 64);
    assert_eq!(view.summary.review, 3);
    assert_eq!(view.ranking_status, "Uyumlu");
    let mapped = view
        .rows
        .iter()
        .find(|(_, row)| row.header.contains("GÖÇMEN FACİASI"))
        .unwrap();
    let model = view.rows_model();
    assert_eq!(model.row_count(), 23);
    let mapped_row = model.row_data(mapped.0).unwrap();
    assert_eq!(mapped_row.quality.as_str(), "review");
    assert!(model.iter().any(|row| row.quality == "exact"));
    assert_eq!(mapped.1.header_tokens.last(), Some(&("OLDU".into(), false)));
    assert!(
        mapped.1.header_tokens[..mapped.1.header_tokens.len() - 1]
            .iter()
            .all(|(_, matched)| *matched)
    );
    let findings = view.findings_model();
    assert!(
        findings
            .iter()
            .any(|finding| { finding.level == "suggest" && finding.detail.contains("JAPONYA") })
    );
    assert_eq!(
        fs::read(output).unwrap(),
        state.session.xml_text().as_bytes()
    );
    assert!(
        state
            .session
            .xml_text()
            .contains("<bulletin>13:00:00</bulletin>")
    );
}

#[test]
fn yanlis_bulten_banneri_var_ve_xml_yazilir() {
    let (dir, mut state, news, ranking) = fixture("16 SIRALAMA.docx");
    state
        .change(Change::Load(LoadKind::Dropped, vec![news, ranking]))
        .unwrap();
    let view = View::new(&state.session, &Filter::default());
    assert_eq!(view.rows.len(), 23);
    assert_eq!(view.ranking_status, "Saat uyumsuz");
    assert!(view.banners.iter().any(|item| {
        item.kind == "warning"
            && item.text.contains("13:00 Günün İçinden")
            && item.text.contains("16:00 Dünya Bülteni")
    }));
    // Haber dosyası adında "SIRALAMA" olmadığı için bildirim gerekmeden haber sayılır.
    assert_eq!(state.session.news_ids().len(), 1);
    assert!(
        fs::read_to_string(dir.path().join("çıktı.xml"))
            .unwrap()
            .contains("<bulletin>16:00:00</bulletin>")
    );
}

#[test]
fn bozuk_docx_diger_dosyalari_ve_onceki_siralamayi_etkilemez() {
    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    let corrupt = dir.path().join("16 SIRALAMA.docx");
    fs::write(&corrupt, []).unwrap();
    state
        .change(Change::Load(
            LoadKind::Dropped,
            vec![ranking, corrupt.clone(), news],
        ))
        .unwrap();
    assert_eq!(state.session.summary().transferred, 23);
    assert_eq!(state.session.ranking_name(), Some("13 SIRALAMA.docx"));
    assert!(state.notices.iter().any(|item| {
        item.kind == "danger"
            && item.text.contains("16 SIRALAMA.docx okunamadı")
            && item.text.contains("Word'de")
    }));
    let output = dir.path().join("çıktı.xml");
    let bytes = fs::read(&output).unwrap();
    state
        .change(Change::Load(LoadKind::Ranking, vec![corrupt]))
        .unwrap();
    assert_eq!(fs::read(output).unwrap(), bytes);
    assert_eq!(state.session.ranking_name(), Some("13 SIRALAMA.docx"));
}

#[test]
fn yazma_hatasi_oturumu_korumali_ve_sonraki_islemde_kayit_yenilenmeli() {
    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    let output = dir.path().join("çıktı.xml");
    fs::create_dir(&output).unwrap();
    state
        .change(Change::Load(LoadKind::Dropped, vec![news, ranking]))
        .unwrap();
    assert_eq!(state.session.summary().transferred, 23);
    assert_eq!(state.save_error.as_ref().unwrap().kind, "danger");
    assert!(state.saved.is_none());

    fs::remove_dir(&output).unwrap();
    state.change(Change::Remove(0)).unwrap();
    assert!(state.save_error.is_none());
    assert_eq!(state.saved.as_ref().unwrap().path, output);
    assert_eq!(
        fs::read(output).unwrap(),
        state.session.xml_text().as_bytes()
    );
}

#[test]
fn bolmeden_sonra_oneri_dogru_blogu_gosterir() {
    let (_dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    let auto = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../kaje-core/tests/fixtures/karisma/karisma-acik.haber.docx");
    state
        .change(Change::Load(LoadKind::News, vec![auto, news]))
        .unwrap();
    state
        .change(Change::Load(LoadKind::Ranking, vec![ranking]))
        .unwrap();
    let view = View::new(&state.session, &Filter::default());
    let findings = view.findings_model();
    assert!(findings.iter().any(|finding| finding.level == "auto"));
    let japan = findings
        .iter()
        .find(|finding| finding.detail.contains("JAPONYA"))
        .unwrap();
    let index = usize::try_from(japan.block_index).unwrap();
    assert!(view.blocks[index].headline.contains("FAS"));
    assert_eq!(view.blocks_with_mix().row_data(index), Some(true));
}

pub(crate) type UiEvents = std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>;

#[derive(Clone)]
struct Headless {
    events: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
    elapsed: Arc<AtomicU64>,
}

impl slint::platform::Platform for Headless {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }

    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(self.elapsed.load(Ordering::Relaxed))
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(self.clone()))
    }
}

impl slint::platform::EventLoopProxy for Headless {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.events
            .send(event)
            .map_err(|_| slint::EventLoopError::EventLoopTerminated)
    }
}

pub(crate) fn wait_for_view(events: &UiEvents, ready: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !ready() {
        events
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("Slint iş döngüsünden sonuç gelmedi")();
    }
}

#[test]
fn slint_siralama_ve_depo_geri_cagri_akislari() {
    use slint::{ComponentHandle, DataTransfer, PhysicalSize, SharedString};

    let (dir, state, news, ranking) = fixture("13 SIRALAMA.docx");
    let (event_sender, events) = std::sync::mpsc::channel();
    let elapsed = Arc::new(AtomicU64::new(0));
    slint::platform::set_platform(Box::new(Headless {
        events: event_sender,
        elapsed: elapsed.clone(),
    }))
    .unwrap();
    let window = crate::AppWindow::new().unwrap();
    let _clock = crate::actions::bind_session(&window, || (state, None), at_load).unwrap();
    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1440, 900));

    let drop = |paths: Vec<PathBuf>| {
        let mut payload = DataTransfer::default();
        payload.set_file_paths(paths);
        assert!(window.invoke_can_drop_files(payload.clone()));
        window.invoke_files_dropped("ranking".into(), payload);
        assert!(window.get_busy());
        wait_for_view(&events, || !window.get_busy());
    };
    drop(vec![news, ranking.clone()]);
    let output = dir.path().join("çıktı.xml");
    assert_eq!(window.get_rows().row_count(), 23);
    assert_eq!(window.get_blocks().row_count(), 23);
    assert_eq!(window.get_ranking_status().as_str(), "Uyumlu");
    assert_eq!(window.get_saved_label().as_str(), "Kaydedildi 12:32");
    assert_eq!(window.get_clock().as_str(), "12:32");
    assert_eq!(window.get_next_bulletin().as_str(), "13:00 Günün İçinden");
    let xml = fs::read(&output).unwrap();
    assert_eq!(xml, window.get_xml_text().as_bytes());

    // Optional screenshot from the real Slint window and worker results.
    if let Some(path) = std::env::var_os("KAJE_014_CAPTURE_DIR") {
        let path = PathBuf::from(path);
        let frame = window.window().take_snapshot().unwrap();
        let mut ppm = format!("P6\n{} {}\n255\n", frame.width(), frame.height()).into_bytes();
        ppm.extend(frame.as_slice().iter().flat_map(|p| [p.r, p.g, p.b]));
        fs::write(path.join("014-render.ppm"), ppm).unwrap();
        fs::write(path.join("cikti.xml"), &xml).unwrap();
    }

    window.invoke_search_rows("insan hakları".into());
    wait_for_view(&events, || window.get_rows().row_count() == 1);
    let visible = window.get_rows().row_data(0).unwrap();
    let original = fs::read(&output).unwrap();
    window.invoke_select_row(0);
    wait_for_view(&events, || window.get_suggestions().row_count() == 5);

    window.invoke_save_manual(
        0,
        crate::ranking_view::model(vec![SharedString::from("şğüöç")]),
        crate::ranking_view::model(vec![SharedString::default()]),
    );
    wait_for_view(&events, || !window.get_busy());
    assert!(!window.get_manual_error().is_empty());
    assert_eq!(fs::read(&output).unwrap(), original);
    let long = "i I ı İ ş ğ ü o\u{0308} ç ".repeat(400);
    window.invoke_save_manual(
        0,
        crate::ranking_view::model(vec![long.into()]),
        crate::ranking_view::model(vec!["İ ÇÖZÜMÜ İNCELEDİ".into()]),
    );
    wait_for_view(&events, || !window.get_busy());
    assert!(window.get_manual_error().is_empty());
    let edited = window.get_rows().row_data(0).unwrap();
    assert_eq!(edited.order, visible.order);
    assert_eq!(edited.quality.as_str(), "manual");
    assert_eq!(fs::read(&output).unwrap(), window.get_xml_text().as_bytes());
    assert!(window.get_xml_text().contains("İ I I İ Ş Ğ Ü Ö Ç"));

    window.invoke_show_all_blocks(0);
    let desired = window.get_blocks().row_data(1).unwrap();
    window.invoke_filter_blocks(desired.headline);
    wait_for_view(&events, || window.get_filtered_blocks().row_count() == 1);
    window.invoke_pick_suggestion(0, 0);
    window.set_all_blocks_open(false);
    wait_for_view(&events, || !window.get_busy());
    assert_eq!(window.get_rows().row_data(0).unwrap().block_index, 1);
    window.invoke_search_rows("".into());
    window.invoke_toggle_only_missing(true);
    wait_for_view(&events, || {
        window.get_rows().row_count() == 1
            && window
                .get_rows()
                .row_data(0)
                .is_some_and(|row| row.quality == "missing")
    });
    window.invoke_toggle_only_missing(false);
    wait_for_view(&events, || window.get_rows().row_count() == 23);

    let wrong = dir.path().join("16 SIRALAMA.docx");
    fs::copy(ranking, &wrong).unwrap();
    drop(vec![wrong]);
    assert_eq!(window.get_rows().row_count(), 23);
    assert!(
        window
            .get_banners()
            .iter()
            .any(|banner| banner.kind == "warning"
                && banner.text.contains("13:00 Günün İçinden")
                && banner.text.contains("16:00 Dünya Bülteni"))
    );
    assert_eq!(fs::read(&output).unwrap(), window.get_xml_text().as_bytes());
    assert!(
        window
            .get_xml_text()
            .contains("<bulletin>16:00:00</bulletin>")
    );
    crate::repo::tests::slint_callbacks_route_drop_edit_save_trash_and_pdf_fallback(
        &window, &events,
    );
    slint_settings_and_plan_refresh_live_workers(&events);
    slint_automation_waits_then_replaces_files_and_writes_xml_once(&events, &elapsed);
    slint_info_page_opens_only_allowed_links();
}

fn slint_info_page_opens_only_allowed_links() {
    use std::{cell::RefCell, rc::Rc};

    let window = crate::AppWindow::new().unwrap();
    let opened: Rc<RefCell<Vec<String>>> = Rc::default();
    let files: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let (seen, seen_files) = (opened.clone(), files.clone());
    crate::info::bind_with(
        &window,
        move |url| {
            seen.borrow_mut().push(url.to_owned());
            Ok(())
        },
        move |path| {
            seen_files.borrow_mut().push(path.to_owned());
            Ok(())
        },
    );
    assert_eq!(
        window.get_version_label().as_str(),
        concat!("Kaje Desktop ", env!("CARGO_PKG_VERSION"))
    );
    for url in crate::info::ALLOWED_URLS {
        window.invoke_open_url(url.into());
        assert_eq!(window.get_info_error(), "");
    }
    for url in [
        "https://ozcelikstudio.com.kotu.example",
        "https://ozcelikstudio.com/../x",
        "http://ozcelikstudio.com",
        "file:///etc/passwd",
        "mailto:baska@ornek.com",
        "",
        "HTTPS://SLINT.DEV",
    ] {
        window.invoke_open_url(url.into());
        assert_eq!(
            window.get_info_error(),
            "Bu bağlantı uygulama içinden açılamaz."
        );
    }
    assert_eq!(*opened.borrow(), crate::info::ALLOWED_URLS.to_vec());
    // Test ikilisinin yanında lisans dosyası yoktur: açıcı çağrılmaz, hata görünür.
    window.invoke_open_licenses();
    assert!(files.borrow().is_empty());
    assert!(window.get_info_error().contains("lisans"));
}

#[test]
fn settings_draft_validates_fields_and_discards_edits() {
    use crate::settings::Draft;

    let saved = Settings::default();
    let mut draft = Draft::from(&saved);
    assert_eq!(draft, Draft::from(&saved));
    draft.settings.folder_template = "{bozuk}/..".into();
    draft.settings.output_path = Some("göreli.xml".into());
    draft.rescan = "1441".into();
    assert_ne!(draft, Draft::from(&saved));
    let errors = draft.validate();
    assert!(errors.template.is_err());
    assert!(!errors.output.is_empty());
    assert!(errors.rescan.is_err());
    for invalid in ["", "-1", "1441", "9999999999999999999999999"] {
        draft.rescan = invalid.into();
        assert!(draft.validate().rescan.is_err());
    }
    for valid in ["0", "1440"] {
        draft.rescan = valid.into();
        assert!(draft.validate().rescan.is_ok());
    }
    draft.settings.folder_template = "{yıl}/{gu\u{308}n}/İ ı I i Ş Ğ Ü Ö Ç".into();
    assert!(draft.validate().template.is_ok());
    draft.settings.folder_template = "Ş".repeat(4097);
    assert!(draft.validate().template.is_err());
    assert!(kaje_platform::is_unc(std::path::Path::new(
        r"\\sunucu\paylasim"
    )));
}

#[test]
fn schedule_draft_strict_time_row_errors_and_exception_round_trip() {
    use crate::schedule_view::{Draft, parse_date, parse_time};
    use kaje_core::schedule::{DateChange, DateException, ScheduleConfig};

    for invalid in [
        "",
        "7:00",
        "24:00",
        "00:60",
        "00:00:00",
        "İ".repeat(10000).as_str(),
    ] {
        assert!(parse_time(invalid).is_err());
    }
    for valid in ["00:00", "23:59"] {
        assert!(parse_time(valid).is_ok());
    }
    assert!(parse_date("29.02.2025").is_err());
    assert!(parse_date("1.02.2026").is_err());
    let date = parse_date("12.12.2026").unwrap();
    let mut saved = ScheduleConfig::default();
    let bulletin = saved.week.days[5].1.bulletins[0].clone();
    let mut added = bulletin.clone();
    added.id.0 = "özel".into();
    added.name = "İ ı I i Ş Ğ Ü Ö Ç S\u{0327}".into();
    added.start = parse_time("00:00").unwrap();
    added.end = parse_time("00:30").unwrap();
    saved.exceptions.push(DateException {
        date,
        changes: vec![
            DateChange::Add(added),
            DateChange::Remove(bulletin.id.clone()),
            DateChange::Reschedule {
                id: saved.week.days[5].1.bulletins[1].id.clone(),
                start: parse_time("11:00").unwrap(),
                end: parse_time("11:40").unwrap(),
            },
        ],
    });
    let mut draft = Draft::from(&saved);
    assert_eq!(draft.validate().plan.unwrap(), saved);
    draft.edit_bulletin(0, 1, "start", "10:50");
    let validation = draft.validate();
    assert!(!validation.day_errors(0, 0).is_empty());
    assert!(!validation.day_errors(0, 1).is_empty());
    assert!(validation.day_errors(1, 1).is_empty());
    assert!(validation.plan.is_none());
}

fn slint_settings_and_plan_refresh_live_workers(events: &UiEvents) {
    use std::{rc::Rc, time::Duration};

    use kaje_core::schedule::ScheduleConfig;
    use kaje_platform::{ConfigStore, RepoRootSetting, ThemeSetting};
    use slint::{ComponentHandle, DataTransfer, PhysicalSize};

    let (dir, _, news, ranking_file) = fixture("13 SIRALAMA.docx");
    let original_root = dir.path().join("Önceki");
    let new_root = dir.path().join("İş S\u{0327}ubesi");
    fs::create_dir(&original_root).unwrap();
    fs::create_dir(&new_root).unwrap();
    fs::copy(&news, original_root.join("04 ŞUBAT 2026.docx")).unwrap();
    fs::copy(&news, new_root.join("04 ŞUBAT 2026.docx")).unwrap();
    let previous_output = dir.path().join("ilk.xml");
    let initial = Settings {
        repo_roots: vec![RepoRootSetting {
            label: "Önceki Depo".into(),
            path: original_root,
        }],
        search_rescan_minutes: 0,
        output_path: Some(previous_output.clone()),
        ..Settings::default()
    };
    let store = Rc::new(ConfigStore::at(dir.path().join("config")));
    store.save_settings(&initial).unwrap();

    let window = crate::AppWindow::new().unwrap();
    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1440, 900));
    let initial_session = initial.clone();
    let ranking = Rc::new(
        crate::actions::bind_session(
            &window,
            move || {
                (
                    State::new(initial_session, Box::new(FixedClock(at_load()))),
                    None,
                )
            },
            at_load,
        )
        .unwrap(),
    );
    let repository = Rc::new(crate::repo::bind(&window, initial.clone()).unwrap());
    let search = Rc::new(
        crate::search::bind_without_cache(&window, &initial, repository.revealer()).unwrap(),
    );
    crate::bind_configuration_views(
        &window,
        Some(store.clone()),
        store.load_settings(),
        ranking,
        repository,
        search.clone(),
    );
    let initial_ready = || {
        !window.get_repo_busy()
            && !window.get_indexing()
            && window
                .get_results()
                .row_data(0)
                .is_some_and(|row| row.source_folder.contains("Önceki Depo"))
    };
    wait_for_view(events, initial_ready);
    assert_eq!(search.rescan_interval(), None);

    let mut files = DataTransfer::default();
    files.set_file_paths(vec![news, ranking_file]);
    window.invoke_files_dropped("ranking".into(), files);
    wait_for_view(events, || !window.get_busy());
    assert!(
        fs::read_to_string(&previous_output)
            .unwrap()
            .contains("<type>NEWS</type>")
    );
    window.set_current_page(4);
    slint::platform::update_timers_and_animations();
    window.set_folder_template("..".into());
    window.set_xml_output_path("göreli.xml".into());
    window.set_rescan_minutes("1441".into());
    window.set_auto_lead_minutes("121".into());
    window.invoke_template_edited();
    assert!(window.get_settings_dirty());
    assert!(!window.get_template_error().is_empty());
    assert!(!window.get_xml_output_error().is_empty());
    assert!(!window.get_rescan_error().is_empty());
    assert!(!window.get_auto_lead_error().is_empty());
    window.invoke_save_settings();
    assert!(window.get_settings_status_danger());
    assert_eq!(store.load_settings().value, initial);
    window.invoke_discard_settings();
    assert!(!window.get_settings_dirty());
    assert_eq!(
        window.get_folder_template().as_str(),
        initial.folder_template
    );

    window.invoke_add_network_root();
    window.invoke_edit_repo_root_path(1, r"\\sunucu\paylasim".into());
    let network = window.get_repo_roots().row_data(1).unwrap();
    assert!(network.network && network.error.is_empty());
    window.invoke_remove_repo_root(1);

    window.invoke_edit_repo_root_path(0, new_root.to_string_lossy().as_ref().into());
    window.invoke_edit_repo_root_label(0, "Yeni Depo".into());
    window.set_folder_template("{yıl}/{ay}/{gu\u{308}n}/{tür}".into());
    window.set_month_names(true);
    let new_output = dir.path().join("İ ı I i Ş Ğ Ü Ö Ç.xml");
    window.set_xml_output_path(new_output.to_string_lossy().as_ref().into());
    window.set_xml_type("İ ı I i Ş Ğ Ü Ö Ç".into());
    window.set_tag_uppercase(true);
    window.set_rescan_minutes("7".into());
    window.set_auto_lead_minutes("0".into());
    window.set_auto_root_index(0);
    window.set_theme_index(2);
    window.invoke_template_edited();
    assert!(window.get_settings_template_preview().ends_with("KJ"));
    window.invoke_save_settings();
    assert!(!window.get_settings_dirty());
    assert!(window.get_settings_status_text().starts_with("Kaydedildi "));
    assert_eq!(search.rescan_interval(), Some(Duration::from_secs(420)));

    wait_for_view(events, || {
        !window.get_busy()
            && !window.get_repo_busy()
            && !window.get_indexing()
            && window
                .get_results()
                .row_data(0)
                .is_some_and(|row| row.source_folder.contains("Yeni Depo"))
    });
    assert_eq!(
        window.get_roots().row_data(0).unwrap().label.as_str(),
        "Yeni Depo"
    );
    assert_eq!(
        window.get_current_path().as_str(),
        new_root.to_string_lossy()
    );
    assert!(window.get_template_preview().ends_with("Haber"));
    assert!(
        window
            .get_results()
            .iter()
            .all(|row| row.source_folder.contains("Yeni Depo"))
    );
    let xml = fs::read_to_string(&new_output).unwrap();
    assert!(xml.contains("<type>İ ı I i Ş Ğ Ü Ö Ç</type>"));
    assert!(xml.contains("<NEWS>\n<NO>"));
    assert!(store.load_settings().value.month_names);
    assert_eq!(store.load_settings().value.theme, ThemeSetting::Dark);
    assert_eq!(store.load_settings().value.auto_lead_minutes, 0);
    assert_eq!(
        store.load_settings().value.auto_source_root.as_deref(),
        Some("Yeni Depo")
    );
    window.invoke_auto_resort_toggled(true);
    assert!(window.get_auto_resort());
    assert!(store.load_settings().value.auto_resort);
    window.invoke_auto_schedule_toggled(true);
    assert!(window.get_auto_schedule());
    assert!(store.load_settings().value.auto_schedule_enabled);
    window.invoke_auto_schedule_toggled(false);
    window.invoke_auto_resort_toggled(false);
    wait_for_view(events, || !window.get_busy());

    slint::platform::update_timers_and_animations();
    assert!(window.get_dark());
    window.set_dark(false);
    slint::platform::update_timers_and_animations();
    assert_eq!(store.load_settings().value.theme, ThemeSetting::Light);
    assert_eq!(window.get_theme_index(), 1);

    if let Some(path) = std::env::var_os("KAJE_025_CAPTURE_DIR") {
        capture_settings_window(&window, &PathBuf::from(path).join("025-settings.png"));
    }

    window.set_current_page(3);
    assert_eq!(window.get_today_index(), 2);
    window.invoke_select_day(2);
    window.invoke_edit_bulletin(2, "start".into(), "12:25".into());
    assert!(
        !window
            .get_day_bulletins()
            .row_data(2)
            .unwrap()
            .error
            .is_empty()
    );
    assert!(!window.get_plan_error().is_empty());
    window.invoke_save_plan();
    assert!(!store.dir().join("schedule.toml").exists());
    assert_eq!(window.get_next_bulletin().as_str(), "13:00 Günün İçinden");

    window.invoke_add_exception("31.02.2026".into());
    assert!(!window.get_schedule_new_exception_error().is_empty());
    window.invoke_discard_plan();
    assert!(!window.get_schedule_dirty());
    window.invoke_edit_bulletin(2, "start".into(), "13:05".into());
    window.invoke_add_exception("12.12.2026".into());
    window.invoke_add_exception_change(0, "add".into());
    window.invoke_edit_exception_change(0, 0, "bulletin".into(), "Özel Yayın".into());
    window.invoke_edit_exception_change(0, 0, "start".into(), "23:00".into());
    window.invoke_edit_exception_change(0, 0, "end".into(), "23:59".into());
    let exception = window.get_exceptions().row_data(0).unwrap();
    assert_eq!(exception.weekday_label.as_str(), "Cumartesi");
    assert!(exception.changes.row_data(0).unwrap().error.is_empty());
    assert!(window.get_plan_error().is_empty());
    window.invoke_save_plan();
    wait_for_view(events, || !window.get_busy());
    assert_eq!(window.get_next_bulletin().as_str(), "13:05 Günün İçinden");
    assert!(
        fs::read_to_string(&new_output)
            .unwrap()
            .contains("<bulletin>13:05:00</bulletin>")
    );
    let reopened = ConfigStore::at(store.dir()).load_schedule().value;
    assert_eq!(
        reopened.week.days[2].1.bulletins[2]
            .start
            .format("%H:%M")
            .to_string(),
        "13:05"
    );
    assert_eq!(reopened.exceptions[0].changes.len(), 1);
    let reopened_window = crate::AppWindow::new().unwrap();
    crate::schedule_view::bind(
        &reopened_window,
        Some(store.clone()),
        reopened.clone(),
        |_, _| {},
    );
    reopened_window.invoke_select_day(2);
    assert_eq!(
        reopened_window
            .get_day_bulletins()
            .row_data(2)
            .unwrap()
            .start
            .as_str(),
        "13:05"
    );
    assert_eq!(reopened_window.get_exceptions().row_count(), 1);
    assert!(!window.get_schedule_dirty());
    if let Some(path) = std::env::var_os("KAJE_025_CAPTURE_DIR") {
        capture_settings_window(&window, &PathBuf::from(path).join("025-schedule.png"));
    }
    window.invoke_copy_day_to_weekdays();
    window.invoke_select_day(0);
    assert_eq!(
        window
            .get_day_bulletins()
            .row_data(2)
            .unwrap()
            .start
            .as_str(),
        "13:05"
    );
    window.invoke_select_day(5);
    assert_eq!(
        window
            .get_day_bulletins()
            .row_data(2)
            .unwrap()
            .start
            .as_str(),
        "13:00"
    );
    window.invoke_add_bulletin();
    let rows = window.get_day_bulletins();
    let new_id = rows.row_data(8).unwrap().id;
    assert_eq!(rows.iter().filter(|row| row.id == new_id).count(), 1);
    window.invoke_remove_bulletin(8);
    window.invoke_reset_defaults();
    assert!(window.get_schedule_dirty());
    assert_eq!(store.load_schedule().value, reopened);
    window.invoke_save_plan();
    assert_eq!(store.load_schedule().value, ScheduleConfig::default());
    wait_for_view(events, || !window.get_busy());
}

fn capture_settings_window(window: &crate::AppWindow, path: &std::path::Path) {
    use slint::ComponentHandle;

    let frame = window.window().take_snapshot().unwrap();
    let mut image = image::RgbImage::new(frame.width(), frame.height());
    for (pixel, source) in image.pixels_mut().zip(frame.as_slice()) {
        *pixel = image::Rgb([source.r, source.g, source.b]);
    }
    image.save(path).unwrap();
}

#[test]
fn resort_preserves_manual_kj_and_confirmed_splits_and_keeps_output_on_bad_docx() {
    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    state
        .change(Change::Load(LoadKind::Dropped, vec![news.clone(), ranking]))
        .unwrap();
    state
        .change(Change::Manual(
            0,
            vec![("İzmir ışık".into(), "Şğüöç haber".into())],
        ))
        .unwrap();
    let japan = state
        .session
        .mix_findings()
        .iter()
        .position(|view| view.finding.new_headline.contains("JAPONYA"))
        .unwrap();
    state
        .change(Change::Split(japan, crate::state::Split::Apply))
        .unwrap();
    let before = state.session.xml_text();
    let output = dir.path().join("çıktı.xml");

    let unchanged = state.change(Change::Resort).unwrap();
    assert!(unchanged.toast.unwrap().contains("0 satır"));
    assert_eq!(state.session.xml_text(), before);
    assert!(
        state
            .session
            .mix_findings()
            .iter()
            .any(|view| view.status == kaje_core::session::MixStatus::Applied)
    );
    assert_eq!(state.session.manual_pairs(0).unwrap().len(), 1);

    fs::write(&news, b"half-written").unwrap();
    let failed = state.change(Change::Resort).unwrap();
    assert!(!failed.changed);
    assert_eq!(state.session.xml_text(), before);
    assert_eq!(fs::read_to_string(output).unwrap(), before);
    assert!(
        state
            .notices
            .iter()
            .any(|notice| notice.kind == "warning" && notice.text.contains("okunamadı"))
    );
}

fn slint_automation_waits_then_replaces_files_and_writes_xml_once(
    events: &UiEvents,
    elapsed: &AtomicU64,
) {
    use std::rc::Rc;

    use kaje_core::{
        repo::{FolderKind, FolderTemplate, MonthFormat, render},
        schedule::{ScheduleConfig, automation::due_slot},
    };
    use kaje_platform::{ConfigStore, RepoRootSetting};
    use slint::{ComponentHandle, DataTransfer, PhysicalSize};

    let (dir, _, news, manual_ranking) = fixture("16 SIRALAMA.docx");
    let now = at_load().date().and_hms_opt(12, 45, 0).unwrap();
    let root = dir.path().join("Ortak Alan");
    let output = dir.path().join("otomatik.xml");
    let settings = Settings {
        auto_schedule_enabled: true,
        auto_source_root: Some("Ortak Alan".into()),
        output_path: Some(output.clone()),
        repo_roots: vec![RepoRootSetting {
            label: "Ortak Alan".into(),
            path: root.clone(),
        }],
        ..Settings::default()
    };
    let plan = ScheduleConfig::default();
    let slot = due_slot(&plan, now, settings.auto_lead_minutes).unwrap();
    let template = FolderTemplate::new(&settings.folder_template, MonthFormat::Number).unwrap();
    let folder = root.join(render(
        &template,
        slot.date,
        &slot.bulletin.name,
        FolderKind::News,
    ));
    fs::create_dir_all(&folder).unwrap();
    fs::copy(&news, folder.join("04 ŞUBAT DSF.docx")).unwrap();
    let dir_settings = settings.clone();
    let window = crate::AppWindow::new().unwrap();
    let binding = Rc::new(
        crate::actions::bind_session(
            &window,
            move || (State::new(dir_settings, Box::new(FixedClock(now))), None),
            move || now,
        )
        .unwrap(),
    );
    let store = Rc::new(ConfigStore::at(dir.path().join("config")));
    store.save_settings(&settings).unwrap();
    let schedule = binding.clone();
    crate::settings::bind(
        &window,
        Some(store),
        settings,
        None,
        move || schedule.schedule(),
        {
            let binding = binding.clone();
            move |window, _, new| binding.reload_settings(window, new.clone())
        },
    );

    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1440, 900));
    let mut transfer = DataTransfer::default();
    transfer.set_file_paths(vec![news, manual_ranking.clone()]);
    window.invoke_files_dropped("ranking".into(), transfer);
    wait_for_view(events, || !window.get_busy());
    assert!(
        window
            .get_xml_text()
            .contains("<bulletin>16:00:00</bulletin>")
    );

    window.invoke_resort_now();
    wait_for_view(events, || !window.get_busy());
    assert!(window.get_ranking_toast().contains("0 satır değişti"));
    let advance = |millis| {
        elapsed.fetch_add(millis, Ordering::Relaxed);
        slint::platform::update_timers_and_animations();
    };
    advance(3_999);
    assert!(!window.get_ranking_toast().is_empty());
    advance(1);
    assert!(window.get_ranking_toast().is_empty());

    advance(26_000);
    wait_for_view(events, || {
        window
            .get_auto_schedule_status()
            .contains("sıralama dosyası bekleniyor")
    });
    let scheduled_file = folder.join("SIRALAMA.docx");
    fs::copy(&manual_ranking, &scheduled_file).unwrap();
    advance(30_000);
    wait_for_view(events, || window.get_ranking_toast().contains("yerine"));
    assert_eq!(window.get_ranking_file_name(), "16 SIRALAMA.docx");
    advance(4_000);
    wait_for_view(events, || {
        window
            .get_auto_schedule_status()
            .starts_with("Otomatik sıralandı")
    });
    assert_eq!(window.get_ranking_file_name(), "SIRALAMA.docx");
    assert!(window.get_news_files().row_data(0).unwrap().dsf);
    let xml = fs::read_to_string(&output).unwrap();
    assert_eq!(xml, window.get_xml_text().as_str());
    assert!(xml.contains("<bulletin>13:00:00</bulletin>"));

    // The next schedule tick sees a completed slot even after a second candidate appears.
    fs::copy(&manual_ranking, folder.join("13 SIRALAMA.docx")).unwrap();
    advance(30_000);
    assert!(!window.get_busy());
    assert_eq!(fs::read_to_string(&output).unwrap(), xml);
    assert!(window.get_ranking_toast().is_empty());
    if let Some(path) = std::env::var_os("KAJE_030_CAPTURE_DIR") {
        capture_settings_window(&window, &PathBuf::from(path).join("030-ranking.png"));
    }
    window.hide().unwrap();
}

#[test]
fn auto_resort_retries_a_half_written_file_and_pending_xml() {
    use kaje_core::docx_write::{ParagraphEdit, apply_text_edits};

    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    let output = dir.path().join("çıktı.xml");
    let settings = Settings {
        output_path: Some(output.clone()),
        auto_resort: true,
        ..Settings::default()
    };
    state.change(Change::Settings(Box::new(settings))).unwrap();
    state
        .change(Change::Load(LoadKind::Dropped, vec![news, ranking.clone()]))
        .unwrap();
    let original_xml = state.session.xml_text();
    let ranking_bytes = fs::read(&ranking).unwrap();
    fs::write(&ranking, b"half").unwrap();
    let broken = state.automation_snapshot().sources.stamps().unwrap();
    assert!(
        state
            .change(Change::AutoResort(broken.clone()))
            .unwrap()
            .log
            .is_some()
    );
    let retry = state.change(Change::AutoResort(broken)).unwrap();
    assert!(retry.log.is_none() && retry.toast.is_none() && !retry.changed);
    assert_eq!(fs::read_to_string(&output).unwrap(), original_xml);

    let updated_ranking = apply_text_edits(
        &ranking_bytes,
        &[ParagraphEdit {
            index: 0,
            new_text: "İzmir ışık ŞĞÜÖÇ".into(),
        }],
    )
    .unwrap();
    fs::write(&ranking, &updated_ranking).unwrap();
    fs::remove_file(&output).unwrap();
    fs::create_dir(&output).unwrap();
    let stamps = state.automation_snapshot().sources.stamps().unwrap();
    let updated = state.change(Change::AutoResort(stamps)).unwrap();
    assert!(
        updated
            .toast
            .unwrap()
            .contains("13 SIRALAMA.docx değişti, 1 satır değişti")
    );
    assert!(state.automation_snapshot().retry_xml);

    fs::remove_dir(&output).unwrap();
    state.change(Change::RetryAutoXml).unwrap();
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        state.session.xml_text()
    );
    assert_ne!(state.session.xml_text(), original_xml);
    assert!(!state.automation_snapshot().retry_xml);
}

#[test]
fn scheduling_the_already_loaded_files_keeps_manual_kj_and_starts_watching() {
    use kaje_core::schedule::{
        ScheduleConfig,
        automation::{AutoFiles, due_slot},
    };

    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    let settings = Settings {
        output_path: Some(dir.path().join("çıktı.xml")),
        auto_schedule_enabled: true,
        auto_lead_minutes: 30,
        ..Settings::default()
    };
    state.change(Change::Settings(Box::new(settings))).unwrap();
    state
        .change(Change::Load(
            LoadKind::Dropped,
            vec![news.clone(), ranking.clone()],
        ))
        .unwrap();
    state
        .change(Change::Manual(0, vec![("İzmir".into(), "Gündem".into())]))
        .unwrap();
    let slot = due_slot(&ScheduleConfig::default(), at_load(), 30).unwrap();
    let scheduled = || {
        Change::Scheduled(
            slot.clone(),
            AutoFiles {
                ranking: Some(ranking.clone()),
                news: vec![news.clone()],
                warnings: Vec::new(),
            },
            false,
        )
    };
    let loaded = state.change(scheduled()).unwrap();
    assert!(
        loaded
            .auto_status
            .unwrap()
            .starts_with("Otomatik sıralandı")
    );
    assert!(state.session.manual_pairs(0).is_some());
    assert!(state.automation_snapshot().watches(at_load()));
    assert!(!state.change(scheduled()).unwrap().changed);
}

/// 032 ekran görüntüleri: gerçek Arama, Depo ve Bilgi bağlamaları, `samples/word`
/// kopyası kök olarak, yazılım çizicisinde 1280×720. Ayrı çalıştırılır:
/// `KAJE_032_CAPTURE_DIR=… cargo test -p kaje-app beta2_capture -- --ignored --nocapture`
#[test]
#[ignore = "ekran görüntüsü için; KAJE_032_CAPTURE_DIR ile ayrı çalıştırın"]
fn beta2_capture() {
    use slint::{ComponentHandle, PhysicalSize, platform::update_timers_and_animations};
    use std::time::Instant;

    let out = PathBuf::from(std::env::var_os("KAJE_032_CAPTURE_DIR").unwrap());
    // Kısa yol: köşedeki kaynak satırı Windows'taki "C:\…" uzunluğuna yakın olsun.
    let temp = tempfile::Builder::new()
        .prefix("kaje")
        .tempdir_in("/tmp")
        .unwrap();
    let depo = temp.path().join("Haber Deposu");
    fs::create_dir_all(&depo).unwrap();
    for item in fs::read_dir(samples()).unwrap() {
        let path = item.unwrap().path();
        fs::copy(&path, depo.join(path.file_name().unwrap())).unwrap();
    }
    let long: String = (0..2_400)
        .map(|index| {
            if index % 6 == 0 {
                format!("KJ: UZUN BELGE {index} - ALT SATIR\n")
            } else {
                format!("Satır {index}: haber metni devam ediyor.\n")
            }
        })
        .collect();
    let settings = Settings {
        repo_roots: vec![
            kaje_platform::RepoRootSetting {
                label: "Yerel Depo".into(),
                path: depo.clone(),
            },
            kaje_platform::RepoRootSetting {
                label: "Ağ deposu".into(),
                path: PathBuf::from(r"\\sunucu\paylasim"),
            },
        ],
        search_rescan_minutes: 0,
        ..Settings::default()
    };

    let (event_sender, events) = std::sync::mpsc::channel();
    let elapsed = Arc::new(AtomicU64::new(0));
    slint::platform::set_platform(Box::new(Headless {
        events: event_sender,
        elapsed: elapsed.clone(),
    }))
    .unwrap();
    let window = crate::AppWindow::new().unwrap();
    window.set_dark(false);
    crate::info::bind_with(&window, |_| Ok(()), |_| Ok(()));
    let repository = crate::repo::bind(&window, settings.clone()).unwrap();
    let _search =
        crate::search::bind_without_cache(&window, &settings, repository.revealer()).unwrap();
    window.show().unwrap();
    window.window().set_size(PhysicalSize::new(1280, 720));
    let pump = |ready: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !ready() {
            assert!(Instant::now() < deadline, "zaman aşımı");
            elapsed.fetch_add(20, Ordering::Relaxed);
            update_timers_and_animations();
            if let Ok(event) = events.recv_timeout(Duration::from_millis(20)) {
                event();
            }
        }
    };
    let snap = |name: &str| {
        update_timers_and_animations();
        let started = Instant::now();
        let frame = window.window().take_snapshot().unwrap();
        let took = started.elapsed();
        let mut image = image::RgbImage::new(frame.width(), frame.height());
        for (pixel, source) in image.pixels_mut().zip(frame.as_slice()) {
            *pixel = image::Rgb([source.r, source.g, source.b]);
        }
        image.save(out.join(name)).unwrap();
        took
    };

    window.set_current_page(1);
    update_timers_and_animations();
    pump(&|| !window.get_indexing() && window.get_results().row_count() > 0);
    eprintln!(
        "arama: {} | {} | {} | {}",
        window.get_result_label(),
        window.get_source_summary(),
        window.get_index_summary(),
        window.get_index_warning()
    );
    eprintln!("arama çizimi: {:?}", snap("032-search-all-1280x720.png"));

    // Kesme örneği yalnız Depo'da: Explorer'dan kopyalanmış gibi sonradan eklenir.
    fs::write(depo.join("zz-uzun.txt"), long).unwrap();
    window.set_current_page(2);
    update_timers_and_animations();
    pump(&|| !window.get_repo_busy());
    window.invoke_refresh();
    pump(&|| !window.get_repo_busy() && window.get_entries().row_count() > 0);
    let entries = window.get_entries();
    let docx = entries
        .iter()
        .position(|entry| entry.name.starts_with("04 ") && entry.kind == "docx")
        .unwrap() as i32;
    window.invoke_select_entry(docx);
    pump(&|| !window.get_repo_busy());
    assert_eq!(window.get_preview_kind(), "document");
    eprintln!(
        "depo docx: {} satır; çizim {:?}",
        window.get_preview_lines().row_count(),
        snap("032-repo-docx-preview-1280x720.png")
    );
    let long = entries
        .iter()
        .position(|entry| entry.name == "zz-uzun.txt")
        .unwrap() as i32;
    let started = Instant::now();
    window.invoke_select_entry(long);
    pump(&|| !window.get_repo_busy());
    let read = started.elapsed();
    let draw = snap("032-repo-long-txt-1280x720.png");
    eprintln!(
        "depo uzun txt: {} satır; okuma+model {read:?}; ilk çizim {draw:?}",
        window.get_preview_lines().row_count()
    );

    window.set_current_page(5);
    update_timers_and_animations();
    eprintln!("bilgi: {}", window.get_version_label());
    snap("032-info-1280x720.png");
}

#[test]
fn bulten_adli_haber_dosyasi_birakilinca_siralama_sayilmaz() {
    let (dir, mut state, news, ranking) = fixture("SABAH SIRALAMA.docx");
    let named_news = dir.path().join("SABAH.docx");
    fs::copy(&news, &named_news).unwrap();
    state
        .change(Change::Load(LoadKind::Dropped, vec![named_news, ranking]))
        .unwrap();
    assert_eq!(state.session.news_ids().len(), 1);
    assert_eq!(state.session.ranking_name(), Some("SABAH SIRALAMA.docx"));
}

#[test]
fn sifirla_oturumu_temizler_xml_dosyasina_dokunmaz() {
    let (dir, mut state, news, ranking) = fixture("13 SIRALAMA.docx");
    state
        .change(Change::Load(LoadKind::Dropped, vec![news, ranking]))
        .unwrap();
    let output = dir.path().join("çıktı.xml");
    let before = fs::read(&output).unwrap();
    let outcome = state.change(Change::Reset).unwrap();
    assert!(outcome.changed);
    assert!(state.session.news_ids().is_empty());
    assert_eq!(state.session.ranking_name(), None);
    assert_eq!(fs::read(&output).unwrap(), before);
}
