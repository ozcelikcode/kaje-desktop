use std::{fs, path::PathBuf};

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
    assert!(
        state
            .notices
            .iter()
            .any(|item| item.kind == "info" && item.text.contains("Haber dosyası"))
    );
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

struct Headless(std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>);

impl slint::platform::Platform for Headless {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(Self(self.0.clone())))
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
        self.0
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
    slint::platform::set_platform(Box::new(Headless(event_sender))).unwrap();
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
}
