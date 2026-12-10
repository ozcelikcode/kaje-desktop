use std::{
    cell::{Ref, RefCell},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc},
    thread,
    time::Duration,
};

use arboard::Clipboard;
use chrono::{Datelike, NaiveDateTime};
use kaje_core::{
    schedule::{Clock, ScheduleConfig, SystemClock, expected_bulletin},
    session::Suggestion as CoreSuggestion,
};
use kaje_platform::{Settings, config_dir};
use rfd::FileDialog;
use slint::{
    ComponentHandle, DataTransfer, Model, ModelRc, SharedString, Timer, TimerMode,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};

use crate::{
    AppWindow,
    automation::{self, Snapshot},
    home::RankingData,
    ranking_view::{Filter, View, banner, model, slint_index},
    state::{Change, ChangeOutcome, LoadKind, Notice, Split, State},
};

#[derive(Default)]
struct UiState {
    revision: u64,
    filter: Filter,
    rows: Vec<usize>,
    filtered_blocks: Option<Vec<usize>>,
    selected: Option<usize>,
    automation: Option<Arc<Snapshot>>,
    home_ranking: Option<RankingData>,
    toast_revision: u64,
    pending_result: ChangeOutcome,
    /// Kullanıcının X ile kapattığı uyarılar (metne göre); yeni dosya yüklenince sıfırlanır.
    dismissed: std::collections::HashSet<String>,
}

type Ui = Arc<Mutex<UiState>>;

fn ui_state(ui: &Ui) -> MutexGuard<'_, UiState> {
    ui.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Job {
    revision: u64,
    change: Option<Change>,
    filter: Filter,
    selected: Option<usize>,
}

#[derive(Clone)]
pub(crate) struct Actions {
    ui: Ui,
    worker: mpsc::Sender<Job>,
}

struct ResultView {
    view: View,
    saved_label: String,
    saved_path: String,
    selected: Option<usize>,
    suggestions: Vec<CoreSuggestion>,
    manual_pairs: Vec<(String, String)>,
    manual_error: Option<String>,
    notices: Vec<Notice>,
    outcome: ChangeOutcome,
    automation: Arc<Snapshot>,
    home_ranking: Option<RankingData>,
    home_xml_time: Option<String>,
}

impl Actions {
    fn start(
        window: &AppWindow,
        initialize: impl FnOnce() -> (State, Vec<Notice>) + Send + 'static,
    ) -> io::Result<Self> {
        let ui = Ui::default();
        let (worker, jobs) = mpsc::channel::<Job>();
        let weak = window.as_weak();
        let shared_ui = ui.clone();
        thread::Builder::new()
            .name("sıralama".into())
            .spawn(move || {
                let (mut state, startup_notices) = initialize();
                for job in jobs {
                    if job.change.is_none() && job.revision != ui_state(&shared_ui).revision {
                        continue;
                    }
                    let revision = job.revision;
                    let filter = job.filter;
                    let result = run_job(
                        &mut state,
                        job.change,
                        &filter,
                        job.selected,
                        &startup_notices,
                    );
                    let ui = shared_ui.clone();
                    let weak = weak.clone();
                    if let Err(error) = slint::invoke_from_event_loop(move || {
                        if let Some(window) = weak.upgrade() {
                            apply_view(&window, &ui, revision, filter, result);
                        }
                    }) {
                        // The event loop has shut down, so there is no view left to update.
                        eprintln!("Sıralama sonucu pencereye iletilemedi: {error}");
                        break;
                    }
                }
            })?;
        Ok(Self { ui, worker })
    }

    pub(crate) fn request(&self, window: &AppWindow, change: Option<Change>) {
        if window.get_busy() {
            return;
        }
        self.queue(window, change);
    }

    fn queue(&self, window: &AppWindow, change: Option<Change>) {
        let mut ui = ui_state(&self.ui);
        ui.revision = ui.revision.wrapping_add(1);
        if matches!(change, Some(Change::Load(..) | Change::Scheduled(..))) {
            ui.dismissed.clear();
        }
        let busy = change.is_some();
        let job = Job {
            revision: ui.revision,
            selected: model_index(&ui.rows, window.get_selected_row()),
            filter: Filter {
                rows: window.get_row_search_query().into(),
                only_missing: window.get_only_missing(),
                blocks: window.get_block_filter_query().into(),
            },
            change,
        };
        drop(ui);
        if self.worker.send(job).is_err() {
            show_notice(
                window,
                Notice::danger("Sıralama işlemi başlatılamadı. Uygulamayı yeniden açın."),
            );
        } else if busy {
            window.set_busy(true);
        }
    }

    pub(crate) fn automation_snapshot(&self) -> Option<(u64, Arc<Snapshot>)> {
        let ui = ui_state(&self.ui);
        Some((ui.revision, ui.automation.clone()?))
    }

    pub(crate) fn automation_is_current(&self, revision: u64) -> bool {
        ui_state(&self.ui).revision == revision
    }

    pub(crate) fn toast(&self, window: &AppWindow, text: String) {
        set_ranking_toast(window, &self.ui, text);
    }

    fn selected(&self, index: i32) -> Option<usize> {
        model_index(&ui_state(&self.ui).rows, index)
    }
}

fn model_index(model: &[usize], index: i32) -> Option<usize> {
    model.get(usize::try_from(index).ok()?).copied()
}

pub(crate) fn config_notice(warning: String) -> Notice {
    log_failure(&warning);
    Notice::warning(warning)
}

fn run_job(
    state: &mut State,
    change: Option<Change>,
    filter: &Filter,
    selected: Option<usize>,
    startup_notices: &[Notice],
) -> ResultView {
    let mut manual_error = None;
    let mut outcome = ChangeOutcome::default();
    if let Some(change) = change {
        let previous_save_error = state.save_error.as_ref().map(|notice| notice.text.clone());
        let manual = matches!(change, Change::Manual(..));
        match state.change(change) {
            Ok(result) => outcome = result,
            Err(error) if manual => manual_error = Some(error.to_string()),
            Err(error) => state.notices.push(Notice::danger(error)),
        }
        if let Some(message) = outcome.log.take() {
            log_failure(&message);
        }
        for notice in &state.notices {
            if notice.kind == "danger" {
                log_failure(&notice.text);
            }
        }
        if let Some(error) = &state.save_error
            && previous_save_error.as_ref() != Some(&error.text)
        {
            log_failure(&error.text);
        }
    }

    let session = &state.session;
    let view = View::new(session, filter);
    let selected = selected
        .filter(|index| !outcome.replaced_ranking && view.rows.iter().any(|(row, _)| row == index));
    let automation = Arc::new(state.automation_snapshot());
    ResultView {
        home_ranking: RankingData::from_session(
            session,
            view.summary,
            automation.tracker.active.as_ref(),
        ),
        home_xml_time: state
            .saved
            .as_ref()
            .map(|saved| saved.at.format("%H:%M").to_string()),
        view,
        saved_label: state.saved.as_ref().map_or_else(String::new, |saved| {
            format!("Kaydedildi {}", saved.at.format("%H:%M"))
        }),
        saved_path: state
            .saved
            .as_ref()
            .map_or_else(String::new, |saved| saved.path.display().to_string()),
        selected,
        suggestions: selected.map_or_else(Vec::new, |row| session.suggestions(row, 5)),
        manual_pairs: selected
            .and_then(|row| session.manual_pairs(row))
            .unwrap_or_default()
            .to_vec(),
        manual_error,
        notices: startup_notices
            .iter()
            .chain(&state.notices)
            .chain(&state.save_error)
            .cloned()
            .collect(),
        outcome,
        automation,
    }
}

fn apply_view(window: &AppWindow, ui: &Ui, revision: u64, filter: Filter, result: ResultView) {
    // XML kaydı, işin görünümü daha yeni bir istekle geçersiz kılınsa da gerçekleşti.
    if let Some(time) = &result.home_xml_time {
        window.set_home_xml_time(time.as_str().into());
        window.set_home_xml_path(result.saved_path.as_str().into());
    }
    let shared_ui = ui;
    let mut ui = ui_state(shared_ui);
    let ResultView {
        view,
        saved_label,
        saved_path,
        selected,
        suggestions,
        manual_pairs,
        manual_error,
        notices,
        outcome,
        automation,
        home_ranking,
        ..
    } = result;
    let current = revision == ui.revision;
    let pending = &mut ui.pending_result;
    pending.changed |= outcome.changed;
    pending.replaced_ranking |= outcome.replaced_ranking;
    pending.xml = outcome.xml.or(pending.xml.take());
    pending.auto_status = outcome.auto_status.or(pending.auto_status.take());
    pending.toast = outcome.toast.or(pending.toast.take());
    if !current {
        return;
    }
    let outcome = std::mem::take(pending);
    let selected = (!outcome.replaced_ranking).then_some(selected).flatten();
    let refresh_rows = outcome.changed
        || ui.filter.rows != filter.rows
        || ui.filter.only_missing != filter.only_missing;
    let refresh_blocks = outcome.changed || ui.filter.blocks != filter.blocks;
    let refresh_selection = ui.selected != selected || outcome.changed;
    ui.automation = Some(automation);
    ui.home_ranking = home_ranking;
    ui.rows = view.rows.iter().map(|(index, _)| *index).collect();
    ui.filtered_blocks.clone_from(&view.filtered_blocks);
    ui.selected = selected;
    ui.filter = filter;
    let displayed_row =
        selected.and_then(|selected| ui.rows.iter().position(|&row| row == selected));
    let dismissed = ui.dismissed.clone();
    drop(ui);

    if outcome.changed {
        window.set_news_files(view.news_model());
        window.set_blocks(view.blocks_model(false));
        window.set_ranking_file_name(view.ranking_name.as_str().into());
        window.set_ranking_status(view.ranking_status.into());
        window.set_summary_title(view.summary_title.as_str().into());
        window.set_missing_count(slint_index(view.summary.missing));
        window.set_review_count(slint_index(view.summary.review));
        window.set_mix_findings(view.findings_model());
        window.set_blocks_with_mix(view.blocks_with_mix());
        window.set_mix_suggestion_count(slint_index(view.mix_suggestion_count()));
        window.set_expanded_mix_id(-1);
        window.set_focused_block_index(-1);
        window.set_copied_feedback(false);
    }
    if refresh_rows {
        window.set_rows(view.rows_model());
    }
    if refresh_blocks {
        window.set_has_filtered_blocks(view.filtered_blocks.is_some());
        window.set_filtered_blocks(if view.filtered_blocks.is_some() {
            view.blocks_model(true)
        } else {
            ModelRc::default()
        });
    }
    window.set_selected_row(displayed_row.map_or(-1, slint_index));
    if displayed_row.is_none() {
        window.set_side_panel_open(false);
        window.set_all_blocks_open(false);
    }
    if refresh_selection {
        window.set_selected_suggestion(-1);
        window.set_suggestions(view.suggestions_model(suggestions));
        set_manual(window, &manual_pairs);
    } else if window.get_suggestions().row_count() == 0 && !suggestions.is_empty() {
        window.set_suggestions(view.suggestions_model(suggestions));
    }
    if let Some(error) = manual_error {
        window.set_manual_error(error.into());
    }
    if let Some(xml) = outcome.xml {
        window.set_xml_text(xml.into());
    }
    window.set_saved_label(saved_label.into());
    window.set_saved_path(saved_path.into());
    window.set_banners(model(
        notices
            .iter()
            .chain(&view.banners)
            .filter(|notice| !dismissed.contains(&notice.text))
            .map(banner)
            .collect(),
    ));
    if let Some(status) = outcome.auto_status {
        window.set_auto_schedule_status(status.into());
    }
    if let Some(toast) = outcome.toast {
        set_ranking_toast(window, shared_ui, toast);
    }
    window.set_busy(false);
}

fn set_ranking_toast(window: &AppWindow, ui: &Ui, text: String) {
    let revision = {
        let mut state = ui_state(ui);
        state.toast_revision = state.toast_revision.wrapping_add(1);
        state.toast_revision
    };
    window.set_ranking_toast(text.into());
    let weak = window.as_weak();
    let ui = ui.clone();
    Timer::single_shot(Duration::from_secs(4), move || {
        if let Some(window) = weak.upgrade()
            && ui_state(&ui).toast_revision == revision
        {
            window.set_ranking_toast(SharedString::default());
        }
    });
}

fn set_manual(window: &AppWindow, pairs: &[(String, String)]) {
    let pair = |index| {
        pairs
            .get(index)
            .map(|(upper, lower): &(String, String)| (upper.into(), lower.into()))
            .unwrap_or_default()
    };
    let (upper0, lower0) = pair(0);
    let (upper1, lower1) = pair(1);
    let (upper2, lower2) = pair(2);
    let (upper3, lower3) = pair(3);
    window.set_manual_pair_count(slint_index(pairs.len().clamp(1, 4)));
    window.set_manual_ust_0(upper0);
    window.set_manual_alt_0(lower0);
    window.set_manual_ust_1(upper1);
    window.set_manual_alt_1(lower1);
    window.set_manual_ust_2(upper2);
    window.set_manual_alt_2(lower2);
    window.set_manual_ust_3(upper3);
    window.set_manual_alt_3(lower3);
    window.set_manual_error(SharedString::default());
}

pub(crate) struct Binding {
    actions: Actions,
    schedule: Rc<RefCell<ScheduleConfig>>,
    now: Rc<dyn Fn() -> NaiveDateTime>,
    _clock: Timer,
    _automation: automation::Timers,
}

impl Binding {
    pub(crate) fn reload_settings(&self, window: &AppWindow, settings: Settings) {
        self.actions
            .queue(window, Some(Change::Settings(Box::new(settings))));
    }

    pub(crate) fn reload_schedule(&self, window: &AppWindow, schedule: ScheduleConfig) {
        update_clock(window, (self.now)(), &schedule);
        self.schedule.replace(schedule.clone());
        self.actions
            .queue(window, Some(Change::Schedule(Box::new(schedule))));
    }

    pub(crate) fn schedule(&self) -> ScheduleConfig {
        self.schedule_ref().clone()
    }

    pub(crate) fn schedule_ref(&self) -> Ref<'_, ScheduleConfig> {
        self.schedule.borrow()
    }

    pub(crate) fn home_ranking(&self) -> Option<RankingData> {
        ui_state(&self.actions.ui).home_ranking.clone()
    }
}

pub(crate) fn bind(
    window: &AppWindow,
    settings: Settings,
    schedule: ScheduleConfig,
    notices: Vec<Notice>,
) -> io::Result<Binding> {
    let session_schedule = schedule.clone();
    bind_with_schedule(
        window,
        move || {
            (
                State::with_schedule(settings, session_schedule, Box::new(SystemClock)),
                notices,
            )
        },
        schedule,
        || SystemClock.now(),
    )
}

#[cfg(test)]
pub(super) fn bind_session(
    window: &AppWindow,
    initialize: impl FnOnce() -> (State, Option<Notice>) + Send + 'static,
    now: impl Fn() -> NaiveDateTime + 'static,
) -> io::Result<Binding> {
    bind_with_schedule(
        window,
        || {
            let (state, notice) = initialize();
            (state, notice.into_iter().collect())
        },
        ScheduleConfig::default(),
        now,
    )
}

fn bind_with_schedule(
    window: &AppWindow,
    initialize: impl FnOnce() -> (State, Vec<Notice>) + Send + 'static,
    schedule: ScheduleConfig,
    now: impl Fn() -> NaiveDateTime + 'static,
) -> io::Result<Binding> {
    let actions = Actions::start(window, initialize)?;
    bind_loading(window, &actions);
    bind_editing(window, &actions);
    bind_view(window, &actions);
    bind_clipboard(window);

    actions.request(window, None);
    update_clock(window, now(), &schedule);
    let schedule = Rc::new(RefCell::new(schedule));
    let now: Rc<dyn Fn() -> NaiveDateTime> = Rc::new(now);
    let clock = Timer::default();
    let weak = window.as_weak();
    let clock_now = now.clone();
    let clock_schedule = schedule.clone();
    clock.start(TimerMode::Repeated, Duration::from_secs(30), move || {
        if let Some(window) = weak.upgrade() {
            update_clock(&window, clock_now(), &clock_schedule.borrow());
        }
    });
    let automation = automation::bind(window, actions.clone(), now.clone())?;
    Ok(Binding {
        actions,
        schedule,
        now,
        _clock: clock,
        _automation: automation,
    })
}

fn bind_loading(window: &AppWindow, actions: &Actions) {
    let weak = window.as_weak();
    let sender = actions.clone();
    let dismiss = actions.clone();
    let dismiss_weak = window.as_weak();
    window.on_dismiss_banner(move |text| {
        ui_state(&dismiss.ui).dismissed.insert(text.to_string());
        if let Some(window) = dismiss_weak.upgrade() {
            let banners: Vec<_> = window
                .get_banners()
                .iter()
                .filter(|item| item.text != text)
                .collect();
            window.set_banners(model(banners));
        }
    });
    let reset_weak = window.as_weak();
    let reset = actions.clone();
    window.on_reset_ranking(move || {
        if let Some(window) = reset_weak.upgrade() {
            reset.request(&window, Some(Change::Reset));
        }
    });
    window.on_resort_now(move || {
        if let Some(window) = weak.upgrade() {
            sender.request(&window, Some(Change::Resort));
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_add_news_files(move || {
        if let Some(window) = weak.upgrade()
            && !window.get_busy()
            && let Some(paths) = file_dialog(&window, "Haber dosyalarını seçin").pick_files()
        {
            sender.request(&window, Some(Change::Load(LoadKind::News, paths)));
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_add_ranking_file(move || {
        if let Some(window) = weak.upgrade()
            && !window.get_busy()
            && let Some(path) = file_dialog(&window, "Sıralama dosyasını seçin").pick_file()
        {
            sender.request(&window, Some(Change::Load(LoadKind::Ranking, vec![path])));
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_remove_news(move |index| {
        if let Some(window) = weak.upgrade()
            && let Ok(index) = usize::try_from(index)
        {
            sender.request(&window, Some(Change::Remove(index)));
        }
    });

    let weak = window.as_weak();
    window.on_can_drop_files(move |data| {
        weak.upgrade()
            .is_some_and(|window| !window.get_busy() && data.has_file_paths())
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_files_dropped(move |_, data| {
        let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) else {
            return;
        };
        match data.file_paths() {
            Ok(paths) => {
                let paths: Vec<_> = paths.map(ToOwned::to_owned).collect();
                if !paths.is_empty() {
                    sender.request(&window, Some(Change::Load(LoadKind::Dropped, paths)));
                }
            }
            Err(error) => show_notice(
                &window,
                Notice::danger(format!("Bırakılan dosyaların yolları alınamadı: {error}")),
            ),
        }
    });
    bind_native_drop(window);
}

fn file_dialog(window: &AppWindow, title: &str) -> FileDialog {
    parented_dialog(
        window,
        FileDialog::new()
            .set_title(title)
            .add_filter("Word (.docx)", &["docx"]),
    )
}

pub(crate) fn parented_dialog(window: &AppWindow, dialog: FileDialog) -> FileDialog {
    window
        .window()
        .with_winit_window(|parent| dialog.clone().set_parent(parent))
        .unwrap_or(dialog)
}

fn bind_native_drop(window: &AppWindow) {
    let weak = window.as_weak();
    let pending = Rc::new(RefCell::new((0, Vec::<PathBuf>::new())));
    let timer = Timer::default();
    // Winit supplies one event per OS file and does not pass those events to Slint's DropArea.
    window.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::DroppedFile(path) = event
            && let Some(window) = weak.upgrade()
            && ((window.get_current_page() == 0 && !window.get_busy())
                || (window.get_current_page() == 2 && !window.get_repo_busy()))
        {
            {
                let mut pending = pending.borrow_mut();
                let page = window.get_current_page();
                if pending.0 != page {
                    pending.1.clear();
                    pending.0 = page;
                }
                pending.1.push(path.clone());
            }
            let pending = pending.clone();
            let weak = weak.clone();
            timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(25),
                move || {
                    let (page, paths) = {
                        let mut pending = pending.borrow_mut();
                        (pending.0, std::mem::take(&mut pending.1))
                    };
                    if let Some(window) = weak
                        .upgrade()
                        .filter(|window| window.get_current_page() == page)
                    {
                        let mut data = DataTransfer::default();
                        data.set_file_paths(paths);
                        match window.get_current_page() {
                            0 if window.invoke_can_drop_files(data.clone()) => {
                                window.invoke_files_dropped("native".into(), data);
                            }
                            2 if window.invoke_can_drop_repo_files(data.clone()) => {
                                window.invoke_drop_repo_transfer(data);
                            }
                            _ => {}
                        }
                    }
                },
            );
            return EventResult::PreventDefault;
        }
        EventResult::Propagate
    });
}

fn bind_view(window: &AppWindow, actions: &Actions) {
    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_select_row(move |row| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) {
            window.set_selected_row(row);
            let selected = sender.selected(row);
            let mut ui = ui_state(&sender.ui);
            let changed = ui.selected != selected;
            if changed {
                ui.selected = None;
            }
            drop(ui);
            if changed {
                window.set_suggestions(ModelRc::default());
                set_manual(&window, &[]);
            }
            sender.request(&window, None);
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_show_all_blocks(move |row| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy())
            && sender.selected(row).is_some()
        {
            window.set_all_blocks_open(true);
            window.set_block_filter_query(SharedString::default());
            window.set_has_filtered_blocks(false);
            sender.request(&window, None);
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_search_rows(move |query| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) {
            window.set_row_search_query(query);
            sender.request(&window, None);
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_toggle_only_missing(move |only| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) {
            window.set_only_missing(only);
            sender.request(&window, None);
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_filter_blocks(move |query| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) {
            window.set_block_filter_query(query);
            sender.request(&window, None);
        }
    });
}

fn bind_editing(window: &AppWindow, actions: &Actions) {
    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_pick_suggestion(move |row, block| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_busy())
            && let Some(row) = sender.selected(row)
        {
            let block = if window.get_all_blocks_open() && window.get_has_filtered_blocks() {
                ui_state(&sender.ui)
                    .filtered_blocks
                    .as_deref()
                    .and_then(|list| model_index(list, block))
            } else {
                usize::try_from(block).ok()
            };
            if let Some(block) = block {
                sender.request(&window, Some(Change::Pick(row, block)));
            }
        }
    });

    let weak = window.as_weak();
    let sender = actions.clone();
    window.on_save_manual(move |row, uppers, lowers| {
        let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) else {
            return;
        };
        let Some(row) = sender.selected(row) else {
            return;
        };
        if uppers.row_count() != lowers.row_count() || !(1..=4).contains(&uppers.row_count()) {
            window.set_manual_error("Bir ile dört ÜST ve ALT KJ çifti girin.".into());
            return;
        }
        let pairs = uppers
            .iter()
            .zip(lowers.iter())
            .map(|(upper, lower)| (upper.into(), lower.into()))
            .collect();
        sender.request(&window, Some(Change::Manual(row, pairs)));
    });

    let split = |action| {
        let weak = window.as_weak();
        let sender = actions.clone();
        move |id| {
            if let Some(window) = weak.upgrade()
                && let Ok(id) = usize::try_from(id)
            {
                sender.request(&window, Some(Change::Split(id, action)));
            }
        }
    };
    window.on_apply_split(split(Split::Apply));
    window.on_reject_split(split(Split::Reject));
    window.on_undo_split(split(Split::Undo));
}

fn bind_clipboard(window: &AppWindow) {
    let weak = window.as_weak();
    let timer = Timer::default();
    let clipboard = RefCell::new(None::<Clipboard>);
    window.on_copy_xml(move || {
        let Some(window) = weak.upgrade().filter(|window| !window.get_busy()) else {
            return;
        };
        let xml = window.get_xml_text();
        if xml.is_empty() {
            return;
        }
        match copy_to_clipboard(&clipboard, xml.as_str()) {
            Ok(()) => {
                window.set_copied_feedback(true);
                let weak = weak.clone();
                timer.start(TimerMode::SingleShot, Duration::from_secs(2), move || {
                    if let Some(window) = weak.upgrade() {
                        window.set_copied_feedback(false);
                    }
                });
            }
            Err(error) => {
                window.set_copied_feedback(false);
                show_notice(
                    &window,
                    Notice::danger(format!("XML panoya kopyalanamadı: {error}")),
                );
            }
        }
    });
}

pub(crate) fn copy_to_clipboard(
    clipboard: &RefCell<Option<Clipboard>>,
    text: &str,
) -> Result<(), arboard::Error> {
    let mut clipboard = clipboard.borrow_mut();
    let clipboard = match clipboard.as_mut() {
        Some(clipboard) => clipboard,
        None => clipboard.insert(Clipboard::new()?),
    };
    clipboard.set_text(text)
}

fn update_clock(window: &AppWindow, now: NaiveDateTime, schedule: &ScheduleConfig) {
    let next = expected_bulletin(now, &schedule.week, &schedule.exceptions);
    window.set_today_index(now.weekday().num_days_from_monday() as i32);
    window.set_clock(now.format("%H:%M").to_string().into());
    window.set_next_bulletin(
        next.map_or_else(
            || "Beklenen bülten yok".into(),
            |slot| {
                let day = if slot.date == now.date() {
                    String::new()
                } else {
                    format!("{} · ", slot.date.format("%d.%m"))
                };
                format!(
                    "{day}{} {}",
                    slot.bulletin.start.format("%H:%M"),
                    slot.bulletin.name
                )
            },
        )
        .into(),
    );
}

pub(crate) fn show_notice(window: &AppWindow, notice: Notice) {
    log_failure(&notice.text);
    let banner = banner(&notice);
    let mut banners: Vec<_> = window.get_banners().iter().collect();
    if !banners.iter().any(|item| item.text == banner.text) {
        banners.insert(0, banner);
        window.set_banners(model(banners));
    }
}

/// Günlüğe bir satır yazar. Arayüz (ana) iş parçacığında dosyaya dokunmaz:
/// `%APPDATA%` kurumsal Windows'ta ağ paylaşımına yönlendirilmiş olabilir ve
/// orada açma/yazma saniyelerce bloklayabilir (034). Ana iş parçacığının
/// satırları tek bir günlük iş parçacığına kuyruklanır; işçi iş parçacıkları
/// (zaten arka planda) doğrudan ve kalıcı olarak yazar.
pub(crate) fn log_failure(message: &str) {
    if cfg!(test) {
        eprintln!("{message}");
        return;
    }
    let line = format!(
        "{} {message}",
        SystemClock.now().format("%Y-%m-%d %H:%M:%S")
    );
    if thread::current().name() == Some("main")
        && let Some(logger) = background_logger()
        && logger.send(line.clone()).is_ok()
    {
        return;
    }
    write_log_lines(&[line]);
}

fn background_logger() -> Option<&'static mpsc::Sender<String>> {
    static LOGGER: OnceLock<Option<mpsc::Sender<String>>> = OnceLock::new();
    LOGGER
        .get_or_init(|| {
            let (sender, lines) = mpsc::channel::<String>();
            thread::Builder::new()
                .name("kaje-gunluk".into())
                .spawn(move || {
                    while let Ok(first) = lines.recv() {
                        let mut batch = vec![first];
                        batch.extend(lines.try_iter());
                        write_log_lines(&batch);
                    }
                })
                .inspect_err(|error| eprintln!("Günlük iş parçacığı başlatılamadı: {error}"))
                .ok()
                .map(|_| sender)
        })
        .as_ref()
}

fn write_log_lines(lines: &[String]) {
    let result = config_dir().and_then(|dir| {
        fs::create_dir_all(&dir)?;
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("kaje.log"))?;
        for line in lines {
            writeln!(log, "{line}")?;
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("{}\nKaje günlüğüne yazılamadı: {error}", lines.join("\n"));
    }
}
