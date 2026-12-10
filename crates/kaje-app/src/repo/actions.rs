use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use kaje_core::lock::REFRESH_INTERVAL;
use kaje_platform::Settings;
use rfd::AsyncFileDialog;
use slint::{ComponentHandle, Model, Timer, TimerMode, Weak, winit_030::WinitWindowAccessor};

use super::{
    Command, Repository,
    view::{View, edit_line},
};
use crate::{AppWindow, actions::log_failure, ranking_view::slint_index};

enum Job {
    Command(Command),
    /// Sayfa görünürlüğü değişti; istenen durum `Pending::page_active`'tedir.
    Page,
    RefreshLock,
    Stop,
}

#[derive(Clone)]
struct Sender(mpsc::Sender<Job>, Arc<Pending>);

type Listener = Box<dyn Fn() + Send>;

#[derive(Default)]
struct Pending {
    selection: AtomicI32,
    reloads: AtomicUsize,
    /// Pencerenin fiziksel boyutu (genişlik << 32 | yükseklik); PDF çözünürlüğü için.
    viewport: AtomicU64,
    files_changed: Mutex<Option<Listener>>,
    /// Depo sayfasının istenen görünürlüğü (son değer geçerli).
    page_active: AtomicBool,
    /// Kuyrukta işlenmemiş bir `Job::Page` var mı (034: hızlı geçişte tek iş).
    page_queued: AtomicBool,
}

impl Pending {
    /// Arayüz iş parçacığından: yalnız atomik yazar; kuyrukta zaten bir sayfa
    /// işi varsa yenisini eklemez. Gönderilmesi gerekiyorsa `true`.
    fn page_changed(&self, active: bool) -> bool {
        self.page_active.store(active, Ordering::SeqCst);
        !self.page_queued.swap(true, Ordering::SeqCst)
    }

    /// İşçiden: kuyruk işaretini temizler ve en son istenen durumu döndürür.
    fn take_page(&self) -> bool {
        self.page_queued.store(false, Ordering::SeqCst);
        self.page_active.load(Ordering::SeqCst)
    }

    fn notify_files_changed(&self) {
        if let Some(listener) = self
            .files_changed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            listener();
        }
    }
}

// Slint aynı çift tıklamada hem select-entry hem open-entry gönderebilir.
const NO_SELECTION_JOB: i32 = -1;
const PROMOTED_TO_OPEN: i32 = -2;

impl Sender {
    fn send(&self, window: &AppWindow, job: Job) {
        if self.0.send(job).is_err() {
            window.set_repo_busy(false);
            window.set_error_text("Depo işlemi başlatılamadı. Uygulamayı yeniden açın.".into());
        }
    }

    fn request(&self, window: &AppWindow, command: Command) {
        if window.get_repo_busy()
            && !matches!(command, Command::OpenEntry(index) if index >= 0
                && self.1.selection.compare_exchange(index, PROMOTED_TO_OPEN, Ordering::Relaxed, Ordering::Relaxed).is_ok())
        {
            return;
        }
        if let Command::SelectEntry(index) = command {
            self.1.selection.store(index, Ordering::Relaxed);
        }
        let size = window.window().size();
        self.1.viewport.store(
            (u64::from(size.width) << 32) | u64::from(size.height),
            Ordering::Relaxed,
        );
        if !matches!(command, Command::Edit(..)) {
            window.set_repo_busy(true);
            window.set_busy_label(
                match command {
                    Command::Convert(_) => "Word ile dönüştürülüyor…",
                    Command::Add(_) => "Depoya kopyalanıyor…",
                    Command::Save => "Belge kaydediliyor…",
                    Command::SelectEntry(_) | Command::OpenEntry(_) | Command::PdfStep(_) => {
                        "Dosya açılıyor…"
                    }
                    _ => "Depo güncelleniyor…",
                }
                .into(),
            );
        }
        self.send(window, Job::Command(command));
    }
}

pub(crate) struct Binding {
    sender: Sender,
    stopped: mpsc::Receiver<()>,
    timer: Timer,
}

impl Binding {
    /// Depo dosyaları değiştiğinde (ekleme, yeniden adlandırma, silme, geri yükleme,
    /// dönüştürme, kaydetme, yenileme) depo işçisinden çağrılır.
    pub(crate) fn on_files_changed(&self, listener: impl Fn() + Send + 'static) {
        *self
            .sender
            .1
            .files_changed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Box::new(listener));
    }

    /// Arama sayfasının "Dosyaya git" girişi: Depo sayfasına geçer, dosyanın
    /// klasörünü açar ve dosyayı seçer. Depo meşgulse iş sıraya alınır.
    pub(crate) fn revealer(&self) -> impl Fn(&AppWindow, PathBuf) + 'static {
        let sender = self.sender.clone();
        move |window, path| {
            window.set_current_page(2);
            window.set_repo_busy(true);
            window.set_busy_label("Dosya açılıyor…".into());
            sender.send(window, Job::Command(Command::Reveal(path)));
        }
    }
}

impl Drop for Binding {
    fn drop(&mut self) {
        self.timer.stop();
        if self.sender.0.send(Job::Stop).is_ok()
            && let Err(error) = self.stopped.recv_timeout(Duration::from_secs(3))
        {
            eprintln!("Depo çalışma işçisi kapanırken: {error}");
        }
    }
}

pub(crate) fn bind(window: &AppWindow, settings: Settings) -> io::Result<Binding> {
    bind_repository(window, || Repository::from_settings(settings))
}

pub(crate) fn reload_settings(binding: &Binding, window: &AppWindow, settings: Settings) {
    binding.sender.1.reloads.fetch_add(1, Ordering::Relaxed);
    window.set_repo_busy(true);
    window.set_busy_label("Depo ayarları güncelleniyor…".into());
    binding
        .sender
        .send(window, Job::Command(Command::ReloadSettings(settings)));
}

pub(super) fn bind_repository(
    window: &AppWindow,
    initialize: impl FnOnce() -> Repository + Send + 'static,
) -> io::Result<Binding> {
    let (worker, jobs) = mpsc::channel();
    let (done, stopped) = mpsc::channel();
    let pending = Arc::new(Pending {
        selection: AtomicI32::new(NO_SELECTION_JOB),
        ..Pending::default()
    });
    let sender = Sender(worker, pending.clone());
    let weak = window.as_weak();
    window.set_repo_busy(true);
    window.set_busy_label("Depo kökleri denetleniyor…".into());
    thread::Builder::new()
        .name("kaje-depo".into())
        .spawn(move || {
            let mut repo = initialize();
            let view = View::new(&repo, &repo.start_error);
            let startup = pending.clone();
            let mut connected = deliver(&weak, move |window| {
                view.apply(window);
                window.set_repo_busy(startup.reloads.load(Ordering::Relaxed) != 0);
            });
            while connected {
                match jobs.recv() {
                    Ok(Job::Command(command)) => {
                        connected = run(&mut repo, &weak, &pending, command)
                    }
                    Ok(Job::Page) => {
                        let active = pending.take_page();
                        if let Err(error) = repo.change_page(active) {
                            log_failure(&format!("Depo sayfası değişimi: {error:?}"));
                            let message = error.to_string();
                            connected =
                                deliver(&weak, move |window| window.set_error_text(message.into()));
                        } else {
                            connected = publish_editing_banner(&repo, &weak);
                        }
                    }
                    Ok(Job::RefreshLock) => {
                        repo.update_lock(true);
                        connected = publish_editing_banner(&repo, &weak);
                    }
                    Ok(Job::Stop) | Err(_) => break,
                }
            }
            repo.shutdown();
            let _ = done.send(());
        })?;

    bind_navigation(window, &sender);
    bind_file_actions(window, &sender);
    bind_editor(window, &sender);
    let weak = window.as_weak();
    let refresh = sender.clone();
    let timer = Timer::default();
    timer.start(
        TimerMode::Repeated,
        Duration::from_secs(REFRESH_INTERVAL.num_seconds().unsigned_abs()),
        move || {
            if let Some(window) = weak.upgrade()
                && window.get_current_page() == 2
                && window.get_preview_kind() == "text"
            {
                refresh.send(&window, Job::RefreshLock);
            }
        },
    );
    Ok(Binding {
        sender,
        stopped,
        timer,
    })
}

fn deliver(weak: &Weak<AppWindow>, update: impl FnOnce(&AppWindow) + Send + 'static) -> bool {
    let weak = weak.clone();
    slint::invoke_from_event_loop(move || {
        if let Some(window) = weak.upgrade() {
            update(&window);
        }
    })
    .is_ok()
}

fn publish_editing_banner(repo: &Repository, weak: &Weak<AppWindow>) -> bool {
    let banner = repo.editing_banner.clone();
    deliver(weak, move |window| window.set_editing_banner(banner.into()))
}

fn run(
    repo: &mut Repository,
    weak: &Weak<AppWindow>,
    pending: &Arc<Pending>,
    command: Command,
) -> bool {
    let selects_entry = matches!(command, Command::SelectEntry(_));
    let edit = match &command {
        Command::Edit(index, text) => usize::try_from(*index)
            .ok()
            .map(|index| (index, text.clone())),
        _ => None,
    };
    let rename = if let Command::Rename(index, _) = command {
        Some(index)
    } else {
        None
    };
    let closes_rename = matches!(
        command,
        Command::SelectRoot(_)
            | Command::SelectEntry(_)
            | Command::OpenEntry(_)
            | Command::OpenFolder(_)
            | Command::Refresh
            | Command::Retry
            | Command::Reveal(_)
            | Command::ReloadSettings(_)
    );
    let renamed_path = rename
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| repo.entries.get(index))
        .map(|(entry, _)| entry.path.clone());

    let reload = matches!(command, Command::ReloadSettings(_));
    let changes_files = command.changes_files();
    // Başarısız çoklu kopyalamada önceki kopyalar depoda kalır.
    let partial_copy = matches!(command, Command::Add(_));
    let viewport = pending.viewport.load(Ordering::Relaxed);
    repo.pdf
        .set_viewport((viewport >> 32) as u32, viewport as u32);
    let result = repo.run(command);
    if changes_files && (result.is_ok() || partial_copy) {
        pending.notify_files_changed();
    }
    let error = result.err().map_or_else(
        || {
            if reload {
                repo.start_error.clone()
            } else {
                String::new()
            }
        },
        |error| {
            log_failure(&format!("Depo işlemi: {error:?}"));
            error.to_string()
        },
    );
    if let Some((index, requested)) = edit {
        let row = repo
            .draft
            .as_ref()
            .and_then(|draft| edit_line(draft, index));
        let dirty_count = repo
            .draft
            .as_ref()
            .map_or(0, |draft| slint_index(draft.dirty_count()));
        return deliver(weak, move |window| {
            if !error.is_empty() {
                window.set_error_text(error.into());
            }
            let lines = window.get_edit_lines();
            if lines
                .row_data(index)
                .is_some_and(|current| current.text.as_str() == requested)
                && let Some(row) = row
            {
                lines.set_row_data(index, row);
                window.set_repo_edit_dirty_count(dirty_count);
            }
        });
    }

    let rename_row = renamed_path.as_ref().and_then(|path| {
        repo.entries
            .iter()
            .position(|(entry, _)| &entry.path == path)
    });
    let inline_error = if rename_row.is_some() {
        error.as_str()
    } else {
        ""
    };
    let view = View::new(repo, if inline_error.is_empty() { &error } else { "" });
    let inline_error = inline_error.to_owned();
    let preview_error = repo.preview.error().to_owned();
    let pending = pending.clone();
    deliver(weak, move |window| {
        if selects_entry
            && pending.selection.swap(NO_SELECTION_JOB, Ordering::Relaxed) == PROMOTED_TO_OPEN
        {
            return;
        }
        view.apply(window);
        window.set_repo_preview_error(preview_error.into());
        if rename.is_some() || closes_rename {
            window.set_rename_index(if inline_error.is_empty() {
                -1
            } else {
                rename_row.map_or(-1, slint_index)
            });
            window.set_repo_rename_error(inline_error.into());
        }
        if reload {
            pending.reloads.fetch_sub(1, Ordering::Relaxed);
        }
        window.set_repo_busy(pending.reloads.load(Ordering::Relaxed) != 0);
    })
}

fn bind_navigation(window: &AppWindow, sender: &Sender) {
    window.on_select_root(request(window, sender, Command::SelectRoot));
    window.on_open_folder(request(window, sender, Command::OpenFolder));
    window.on_select_entry(request(window, sender, Command::SelectEntry));
    window.on_open_entry(request(window, sender, Command::OpenEntry));
    window.on_retry_root(request_unit(window, sender, || Command::Retry));
    window.on_refresh(request_unit(window, sender, || Command::Refresh));

    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_toggle_node(move |path| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_repo_busy()) {
            let tree = window.get_tree();
            if let Some((row, mut node)) =
                tree.iter().enumerate().find(|(_, item)| item.path == path)
                && !node.expanded
            {
                node.loading = true;
                tree.set_row_data(row, node);
            }
            tx.request(&window, Command::Toggle(path.into()));
        }
    });

    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_repo_page_changed(move |active| {
        // 034: hızlı sayfa geçişlerinde kilit dosyası (ağ paylaşımı) her geçişte
        // alınıp bırakılmaz; işçi yalnız en son durumu uygular.
        if tx.1.page_changed(active)
            && let Some(window) = weak.upgrade()
        {
            tx.send(&window, Job::Page);
        }
    });
    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_repo_trash_changed(move |open| {
        if open
            && let Some(window) = weak.upgrade()
            && window.get_current_page() == 2
            && window.get_repo_folder_ready()
        {
            tx.request(&window, Command::ListTrash);
        }
    });
}

fn bind_file_actions(window: &AppWindow, sender: &Sender) {
    window.on_new_folder(request(window, sender, Command::NewFolder));
    window.on_delete_entry(request(window, sender, Command::Delete));
    window.on_restore_trash(request(window, sender, Command::Restore));
    window.on_purge_trash(request(window, sender, Command::Purge));
    window.on_open_in_word(request(window, sender, Command::OpenDefault));
    window.on_open_default(request(window, sender, Command::OpenDefault));
    window.on_convert_doc(request(window, sender, Command::Convert));

    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_rename_entry(move |index, name| {
        if let Some(window) = weak.upgrade() {
            tx.request(&window, Command::Rename(index, name.into()));
        }
    });
    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_add_files(move || open_dialog(&weak, &tx, false));
    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_add_folder(move || open_dialog(&weak, &tx, true));

    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_repo_files_dropped(move |paths| {
        if let Some(window) = weak.upgrade().filter(can_add) {
            let paths: Vec<_> = paths
                .iter()
                .map(|path| PathBuf::from(path.as_str()))
                .collect();
            submit_paths(&window, &tx, paths);
        }
    });
    let weak = window.as_weak();
    window.on_can_drop_repo_files(move |data| {
        weak.upgrade().filter(can_add).is_some() && data.has_file_paths()
    });
    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_drop_repo_transfer(move |data| {
        if let Some(window) = weak.upgrade().filter(can_add) {
            match data.file_paths() {
                Ok(paths) => submit_paths(&window, &tx, paths.map(ToOwned::to_owned).collect()),
                Err(error) => window.set_error_text(
                    format!("Bırakılan dosyaların yolları alınamadı: {error}").into(),
                ),
            }
        }
    });
}

fn can_add(window: &AppWindow) -> bool {
    window.get_current_page() == 2
        && window.get_repo_folder_ready()
        && !window.get_repo_busy()
        && !window.get_trash_open()
}

fn submit_paths(window: &AppWindow, sender: &Sender, paths: Vec<PathBuf>) {
    if !paths.is_empty() {
        sender.request(window, Command::Add(paths));
    }
}

fn open_dialog(weak: &Weak<AppWindow>, tx: &Sender, folder: bool) {
    let Some(window) = weak.upgrade().filter(can_add) else {
        return;
    };
    let title = if folder {
        "Eklenecek klasörü seçin"
    } else {
        "Eklenecek dosyaları seçin"
    };
    let dialog = window
        .window()
        .with_winit_window(|parent| AsyncFileDialog::new().set_parent(parent))
        .unwrap_or_else(AsyncFileDialog::new)
        .set_title(title);
    let future_weak = weak.clone();
    let tx = tx.clone();
    window.set_repo_busy(true);
    window.set_busy_label(title.into());
    if let Err(error) = slint::spawn_local(async move {
        // Yerel seçiciyi rfd, dosya kopyalarını depo işçisi çalıştırır.
        let files = if folder {
            dialog.pick_folder().await.into_iter().collect()
        } else {
            dialog.pick_files().await.unwrap_or_default()
        };
        if let Some(window) = future_weak.upgrade() {
            window.set_repo_busy(false);
            if can_add(&window) {
                submit_paths(
                    &window,
                    &tx,
                    files
                        .into_iter()
                        .map(|file| file.path().to_owned())
                        .collect(),
                );
            }
        }
    }) {
        window.set_repo_busy(false);
        window.set_error_text(format!("Dosya seçici açılamadı: {error}").into());
    }
}

fn bind_editor(window: &AppWindow, sender: &Sender) {
    window.on_add_kj_line_after(request(window, sender, Command::Insert));
    window.on_delete_line(request(window, sender, Command::DeleteLine));
    window.on_save_edits(request_unit(window, sender, || Command::Save));
    window.on_discard_edits(request_unit(window, sender, || Command::Discard));
    window.on_pdf_prev(request_unit(window, sender, || Command::PdfStep(-1)));
    window.on_pdf_next(request_unit(window, sender, || Command::PdfStep(1)));

    let weak = window.as_weak();
    let tx = sender.clone();
    window.on_edit_line(move |index, text| {
        if let Some(window) = weak.upgrade().filter(|window| !window.get_repo_busy())
            && let Ok(row) = usize::try_from(index)
        {
            let lines = window.get_edit_lines();
            if let Some(mut line) = lines.row_data(row) {
                line.text = text.clone();
                line.dirty = true;
                lines.set_row_data(row, line);
                tx.request(&window, Command::Edit(index, text.into()));
            }
        }
    });
}

fn request<Input, Value>(
    window: &AppWindow,
    sender: &Sender,
    command: impl Fn(Value) -> Command + 'static,
) -> impl Fn(Input) + 'static
where
    Input: Into<Value>,
{
    let weak = window.as_weak();
    let sender = sender.clone();
    move |value| {
        if let Some(window) = weak.upgrade() {
            sender.request(&window, command(value.into()));
        }
    }
}

fn request_unit(
    window: &AppWindow,
    sender: &Sender,
    command: impl Fn() -> Command + 'static,
) -> impl Fn() + 'static {
    let weak = window.as_weak();
    let sender = sender.clone();
    move || {
        if let Some(window) = weak.upgrade() {
            sender.request(&window, command());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pending;

    /// 034: hızlı sayfa geçişlerinde Depo işçisine tek iş gider ve işçi yalnız
    /// en son durumu uygular (kilit dosyası her geçişte alınıp bırakılmaz).
    #[test]
    fn rapid_page_switches_queue_one_job_with_the_latest_state() {
        let pending = Pending::default();
        let sent = (0..1_000)
            .filter(|step| pending.page_changed(step % 2 == 0))
            .count();
        assert_eq!(sent, 1);
        assert!(!pending.take_page(), "son durum: sayfa kapalı");
        assert!(pending.page_changed(true));
        assert!(!pending.page_changed(true));
        assert!(pending.take_page());
    }
}
