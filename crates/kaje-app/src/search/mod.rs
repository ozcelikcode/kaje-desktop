//! KJ Arama sayfasını `kaje_core::search`'e bağlar. Tarama ve arama arka plan
//! iş parçacıklarında çalışır; arayüz yalnız `invoke_from_event_loop` ile güncellenir.

mod engine;
mod view;

#[cfg(test)]
mod tests;

use std::{
    cell::{Cell, RefCell},
    io,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use arboard::Clipboard;
use chrono::Local;
use kaje_core::{
    repo::{RepoRoot, RepoRootKind},
    search::{KjIndex, fold},
};
use kaje_platform::cache_dir;
use slint::{ComponentHandle, Timer, TimerMode, Weak};

use crate::{
    AppWindow,
    actions::{load_settings, log_failure},
    ranking_view::model,
    repo::is_unc,
};
use engine::Engine;
use view::{CopyKind, HitRow, RECENT_LIMIT, RESULT_LIMIT};

const DEBOUNCE: Duration = Duration::from_millis(100);
const TOAST_DURATION: Duration = Duration::from_secs(2);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Her sorgu düzenlemesinde artan sürüm; geç gelen eski sonuç atılır.
#[derive(Clone, Default)]
struct QueryClock(Arc<AtomicU64>);

impl QueryClock {
    fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_current(&self, version: u64) -> bool {
        self.0.load(Ordering::SeqCst) == version
    }
}

type SharedIndex = Arc<RwLock<Arc<KjIndex>>>;
type Rows = Arc<Mutex<Vec<HitRow>>>;

struct Query {
    version: u64,
    text: String,
}

/// Arayüz iş parçacığından sorgu göndermek için (Send).
#[derive(Clone)]
struct Searcher {
    clock: QueryClock,
    queries: mpsc::Sender<Query>,
}

impl Searcher {
    fn send(&self, version: u64, text: String) {
        if self.queries.send(Query { version, text }).is_err() {
            log_failure("Arama iş parçacığı kapalı; sorgu gönderilemedi.");
        }
    }

    fn rerun(&self, window: &AppWindow) {
        let version = self.clock.next();
        self.send(version, window.get_query().into());
    }
}

/// İndeksi arar ve sonuç satırlarını üretir. Sürümü eskimiş sorgu `None` döner.
fn run_query(
    index: &KjIndex,
    roots: &[RepoRoot],
    clock: &QueryClock,
    query: &str,
    version: u64,
) -> Option<(Vec<HitRow>, String)> {
    if !clock.is_current(version) {
        return None;
    }
    let recent = fold(query).trim().is_empty();
    let limit = if recent { RECENT_LIMIT } else { RESULT_LIMIT };
    let rows: Vec<HitRow> = index
        .search(query, limit)
        .into_iter()
        .map(|hit| HitRow::new(hit, roots))
        .collect();
    let label = view::result_label(recent, rows.len());
    Some((rows, label))
}

/// Sonucu yalnız hâlâ güncel sürümse uygular.
fn apply_results(
    window: &AppWindow,
    rows_store: &Rows,
    clock: &QueryClock,
    version: u64,
    rows: Vec<HitRow>,
    label: String,
) -> bool {
    if !clock.is_current(version) {
        return false;
    }
    window.set_results(model(rows.iter().map(HitRow::item).collect()));
    window.set_result_label(label.into());
    window.set_selected_index(0);
    *rows_store.lock().unwrap_or_else(PoisonError::into_inner) = rows;
    true
}

enum ScanJob {
    Scan,
    Stop,
}

pub(crate) struct Binding {
    jobs: mpsc::Sender<ScanJob>,
    cancel: Arc<AtomicBool>,
    stopped: mpsc::Receiver<()>,
    _rescan: Timer,
}

impl Drop for Binding {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if self.jobs.send(ScanJob::Stop).is_ok()
            && let Err(error) = self.stopped.recv_timeout(Duration::from_secs(3))
        {
            eprintln!("Arama tarama işçisi kapanırken: {error}");
        }
    }
}

pub(crate) fn roots_from_settings() -> (Vec<RepoRoot>, u32) {
    let settings = load_settings().0;
    let roots = settings
        .repo_roots
        .into_iter()
        .enumerate()
        .map(|(index, item)| RepoRoot {
            id: index.to_string(),
            kind: if is_unc(&item.path) {
                RepoRootKind::Network
            } else {
                RepoRootKind::Local
            },
            label: item.label,
            path: item.path,
        })
        .collect();
    (roots, settings.search_rescan_minutes)
}

pub(crate) fn bind(
    window: &AppWindow,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) -> io::Result<Binding> {
    let (roots, minutes) = roots_from_settings();
    let dir = cache_dir()
        .inspect_err(|error| log_failure(&format!("Arama önbellek klasörü: {error:?}")))
        .ok();
    bind_engine(window, Engine::new(roots, dir), minutes, reveal)
}

fn bind_engine(
    window: &AppWindow,
    mut engine: Engine,
    rescan_minutes: u32,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) -> io::Result<Binding> {
    let roots: Arc<Vec<RepoRoot>> = Arc::new(engine.roots.clone());
    let index: SharedIndex = Arc::default();
    let rows: Rows = Arc::default();
    let clock = QueryClock::default();
    let (queries, query_rx) = mpsc::channel::<Query>();
    let searcher = Searcher {
        clock: clock.clone(),
        queries,
    };

    {
        let weak = window.as_weak();
        let index = index.clone();
        let roots = roots.clone();
        let rows = rows.clone();
        let clock = clock.clone();
        thread::Builder::new()
            .name("kaje-arama".into())
            .spawn(move || {
                while let Ok(mut query) = query_rx.recv() {
                    while let Ok(newer) = query_rx.try_recv() {
                        query = newer;
                    }
                    let current = index.read().unwrap_or_else(PoisonError::into_inner).clone();
                    let Some((found, label)) =
                        run_query(&current, &roots, &clock, &query.text, query.version)
                    else {
                        continue;
                    };
                    let rows = rows.clone();
                    let clock = clock.clone();
                    let version = query.version;
                    if !deliver(&weak, move |window| {
                        apply_results(window, &rows, &clock, version, found, label);
                    }) {
                        break;
                    }
                }
            })?;
    }

    let (jobs, job_rx) = mpsc::channel::<ScanJob>();
    let (done, stopped) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let weak = window.as_weak();
        let index = index.clone();
        let cancel = cancel.clone();
        let searcher = searcher.clone();
        window.set_indexing(true);
        window.set_index_progress(-1.0);
        window.set_index_progress_label("Arama önbelleği yükleniyor…".into());
        thread::Builder::new()
            .name("kaje-arama-tarama".into())
            .spawn(move || {
                let loaded = engine.load();
                let summary = loaded.saved_at.map(|at| {
                    view::summary(
                        loaded.index.len(),
                        loaded.files,
                        view::local_time(at),
                        Local::now().date_naive(),
                    )
                });
                let empty = loaded.index.is_empty();
                *index.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(loaded.index);
                let warning = loaded.warning.unwrap_or_default();
                let rerun = searcher.clone();
                let mut connected = deliver(&weak, move |window| {
                    window.set_index_summary(summary.unwrap_or_default().into());
                    window.set_index_warning(warning.into());
                    window.set_index_empty(empty && !window.get_indexing());
                    rerun.rerun(window);
                });
                while connected {
                    match job_rx.recv() {
                        Ok(ScanJob::Scan) => {
                            let mut stop = false;
                            while let Ok(job) = job_rx.try_recv() {
                                stop |= matches!(job, ScanJob::Stop);
                            }
                            if stop {
                                break;
                            }
                            connected = run_scan(&mut engine, &index, &weak, &searcher, &cancel);
                        }
                        Ok(ScanJob::Stop) | Err(_) => break,
                    }
                }
                let _ = done.send(());
            })?;
    }
    if jobs.send(ScanJob::Scan).is_err() {
        log_failure("Arama taraması başlatılamadı.");
    }

    let toast = Rc::new(Timer::default());
    bind_query(window, &searcher);
    bind_copy(window, &rows, &toast);
    bind_open(window, &rows, &toast, roots, reveal);
    {
        let jobs = jobs.clone();
        window.on_refresh_index(move || {
            if jobs.send(ScanJob::Scan).is_err() {
                log_failure("Arama taraması başlatılamadı.");
            }
        });
    }
    let rescan = Timer::default();
    if rescan_minutes > 0 {
        let jobs = jobs.clone();
        rescan.start(
            TimerMode::Repeated,
            Duration::from_secs(u64::from(rescan_minutes) * 60),
            move || {
                let _ = jobs.send(ScanJob::Scan);
            },
        );
    }
    Ok(Binding {
        jobs,
        cancel,
        stopped,
        _rescan: rescan,
    })
}

fn run_scan(
    engine: &mut Engine,
    index: &SharedIndex,
    weak: &Weak<AppWindow>,
    searcher: &Searcher,
    cancel: &AtomicBool,
) -> bool {
    if !deliver(weak, |window| {
        window.set_indexing(true);
        window.set_index_empty(false);
        window.set_index_progress(-1.0);
        window.set_index_progress_label("Depo taranıyor…".into());
    }) {
        return false;
    }
    let last = Cell::new(None::<Instant>);
    let progress = |step: kaje_core::search::ScanProgress| {
        let now = Instant::now();
        if step.done < step.total
            && last
                .get()
                .is_some_and(|at| now.duration_since(at) < PROGRESS_INTERVAL)
        {
            return;
        }
        last.set(Some(now));
        let ratio = step.done as f32 / step.total.max(1) as f32;
        let label = view::progress_label(step.done, step.total);
        deliver(weak, move |window| {
            window.set_index_progress(ratio);
            window.set_index_progress_label(label.into());
        });
    };
    let scanned = engine.scan(&progress, cancel);
    if cancel.load(Ordering::Relaxed) {
        return false;
    }
    let summary = view::summary(
        scanned.index.len(),
        scanned.files,
        Local::now().naive_local(),
        Local::now().date_naive(),
    );
    let (warning, skipped) = view::scan_warning(&engine.roots, &scanned.report, &scanned.warnings);
    let empty = scanned.index.is_empty();
    *index.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(scanned.index);
    let searcher = searcher.clone();
    deliver(weak, move |window| {
        window.set_indexing(false);
        window.set_index_progress(-1.0);
        window.set_index_progress_label("".into());
        window.set_index_summary(summary.into());
        window.set_index_warning(warning.into());
        window.set_skipped_files(model(skipped.into_iter().map(Into::into).collect()));
        window.set_index_empty(empty);
        searcher.rerun(window);
    })
}

fn bind_query(window: &AppWindow, searcher: &Searcher) {
    let timer = Rc::new(Timer::default());
    let searcher = searcher.clone();
    window.on_query_edited(move |text| {
        let version = searcher.clock.next();
        let searcher = searcher.clone();
        timer.start(TimerMode::SingleShot, DEBOUNCE, move || {
            searcher.send(version, text.to_string());
        });
    });
}

fn bind_copy(window: &AppWindow, rows: &Rows, toast: &Rc<Timer>) {
    let clipboard = Rc::new(RefCell::new(None::<Clipboard>));
    let copy = |kind: CopyKind| {
        let weak = window.as_weak();
        let rows = rows.clone();
        let clipboard = clipboard.clone();
        let toast = toast.clone();
        move |index: i32| {
            let Some(window) = weak.upgrade() else { return };
            let row = usize::try_from(index).ok().and_then(|index| {
                rows.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(index)
                    .cloned()
            });
            let Some(row) = row else { return };
            let message = match view::copy_text(kind, &row.upper, &row.lower) {
                Ok((text, message)) => {
                    let result = (|| {
                        let mut clipboard = clipboard.borrow_mut();
                        let clipboard = match clipboard.as_mut() {
                            Some(clipboard) => clipboard,
                            None => clipboard.insert(Clipboard::new()?),
                        };
                        clipboard.set_text(text)
                    })();
                    match result {
                        Ok(()) => message.to_owned(),
                        Err(error) => {
                            log_failure(&format!("Arama panoya kopyalama: {error:?}"));
                            format!("Panoya kopyalanamadı: {error}")
                        }
                    }
                }
                Err(message) => message.to_owned(),
            };
            show_toast(&window, &toast, message);
        }
    };
    window.on_copy_upper(copy(CopyKind::Upper));
    window.on_copy_lower(copy(CopyKind::Lower));
    window.on_copy_both(copy(CopyKind::Both));
}

fn show_toast(window: &AppWindow, timer: &Timer, message: String) {
    window.set_toast(message.into());
    let weak = window.as_weak();
    timer.start(TimerMode::SingleShot, TOAST_DURATION, move || {
        if let Some(window) = weak.upgrade() {
            window.set_toast("".into());
        }
    });
}

fn bind_open(
    window: &AppWindow,
    rows: &Rows,
    toast: &Rc<Timer>,
    roots: Arc<Vec<RepoRoot>>,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) {
    let weak = window.as_weak();
    let rows = rows.clone();
    let toast = toast.clone();
    window.on_open_source(move |index| {
        let Some(window) = weak.upgrade() else { return };
        let source = usize::try_from(index).ok().and_then(|index| {
            rows.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(index)
                .map(|row| row.source.clone())
        });
        let Some(source) = source else { return };
        if roots.iter().any(|root| source.starts_with(&root.path)) {
            reveal(&window, source);
        } else {
            log_failure(&format!(
                "Arama sonucu depo kökü dışında: {}",
                source.display()
            ));
            show_toast(
                &window,
                &toast,
                "Dosya artık bir depo kökünün içinde değil; Ayarlar'daki depo köklerini denetleyin."
                    .to_owned(),
            );
        }
    });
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
