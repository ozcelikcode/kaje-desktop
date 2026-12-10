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
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use arboard::Clipboard;
use chrono::Local;
use kaje_core::{
    repo::RepoRoot,
    search::{KjIndex, fold},
};
use kaje_platform::{Settings, cache_dir};
use slint::{ComponentHandle, Timer, TimerMode, Weak};

use crate::{
    AppWindow,
    actions::{copy_to_clipboard, log_failure},
    ranking_view::model,
    repo::configured_roots,
};
use engine::Engine;
use view::{CopyKind, HitModel, HitRow, RESULT_LIMIT};

const DEBOUNCE: Duration = Duration::from_millis(100);
const TOAST_DURATION: Duration = Duration::from_secs(2);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// Sayfa açılışındaki artımlı taramanın en kısa aralığı (034): son tarama bundan
/// yeniyse ya da bir tarama sürüyor/kuyruktaysa sayfa açılışı tarama istemez.
pub(crate) const PAGE_OPEN_MIN_INTERVAL: Duration = Duration::from_secs(30);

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

#[derive(Clone, Default)]
struct Snapshot {
    revision: u64,
    index: Arc<KjIndex>,
    roots: Arc<Vec<RepoRoot>>,
}

type SharedIndex = Arc<RwLock<Snapshot>>;
type Rows = Arc<Mutex<Arc<Vec<HitRow>>>>;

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

/// İndeksi arar ve sonuç satırlarını üretir. Boş sorgu tüm KJ'leri (yeni→eski)
/// döndürür; sorguda en çok [`RESULT_LIMIT`] sonuç. Sürümü eskimiş sorgu `None` döner.
fn run_query(
    index: &KjIndex,
    roots: &[RepoRoot],
    clock: &QueryClock,
    query: &str,
    version: u64,
) -> Option<(Arc<Vec<HitRow>>, String)> {
    if !clock.is_current(version) {
        return None;
    }
    let all = fold(query).trim().is_empty();
    let limit = if all { usize::MAX } else { RESULT_LIMIT };
    let (hits, total) = index.search_counted(query, limit);
    let rows: Vec<HitRow> = hits
        .into_iter()
        .map(|hit| HitRow::new(hit, roots))
        .collect();
    let label = view::result_label(all, rows.len(), total);
    Some((Arc::new(rows), label))
}

/// Sonucu yalnız hâlâ güncel sürümse uygular.
fn apply_results(
    window: &AppWindow,
    rows_store: &Rows,
    clock: &QueryClock,
    version: u64,
    rows: Arc<Vec<HitRow>>,
    label: String,
) -> bool {
    if !clock.is_current(version) {
        return false;
    }
    // Tembel model: satır yalnız ListView görünür satırı istediğinde oluşturulur.
    window.set_results(slint::ModelRc::new(HitModel::new(rows.clone())));
    window.set_result_label(label.into());
    window.set_selected_index(0);
    *rows_store.lock().unwrap_or_else(PoisonError::into_inner) = rows;
    true
}

enum ScanJob {
    Scan,
    Reload {
        revision: u64,
        roots: Arc<Vec<RepoRoot>>,
    },
    Stop,
}

/// Sayfa açılışında tarama isteğinin sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageScan {
    /// Yeni artımlı tarama kuyruğa girdi.
    Queued,
    /// Bir tarama zaten kuyrukta veya sürüyor; yeni iş eklenmedi.
    Pending,
    /// Son tarama [`PAGE_OPEN_MIN_INTERVAL`]'dan yeni; tarama yapılmadı.
    Recent,
    /// Tarama işçisi kapalı.
    Closed,
}

/// Tarama kuyruğunun kilitsiz durumu: arayüz iş parçacığı yalnız atomik okur/yazar,
/// hiçbir kilit veya kanal alımı beklemez (034).
struct ScanState {
    epoch: Instant,
    /// Gönderilmiş ama taraması bitmemiş istek sayısı (kuyruktaki + süren).
    in_flight: AtomicUsize,
    /// Son biten taramanın `epoch`'tan beri milisaniyesi; `u64::MAX` = hiç.
    last_done_ms: AtomicU64,
    page_interval_ms: AtomicU64,
}

/// Tarama isteklerini işçiye gönderir. Ardışık istekler işçide tek taramada
/// birleşir; sayfa açılışı ise sürmekte olan ya da yeni biten taramayı tekrarlamaz.
#[derive(Clone)]
pub(crate) struct ScanRequests {
    jobs: mpsc::Sender<ScanJob>,
    state: Arc<ScanState>,
}

impl ScanRequests {
    fn new(jobs: mpsc::Sender<ScanJob>) -> Self {
        Self {
            jobs,
            state: Arc::new(ScanState {
                epoch: Instant::now(),
                in_flight: AtomicUsize::new(0),
                last_done_ms: AtomicU64::new(u64::MAX),
                page_interval_ms: AtomicU64::new(millis(PAGE_OPEN_MIN_INTERVAL)),
            }),
        }
    }

    /// Koşulsuz tarama isteği (yenile düğmesi, zamanlayıcı, Depo değişikliği, ayar).
    fn send(&self, job: ScanJob) -> bool {
        self.state.in_flight.fetch_add(1, Ordering::SeqCst);
        if self.jobs.send(job).is_ok() {
            return true;
        }
        self.state.in_flight.fetch_sub(1, Ordering::SeqCst);
        false
    }

    /// KJ Arama sayfası açıldı. Engelleyen çağrı yok: yalnız atomikler ve
    /// sınırsız kanala gönderim.
    pub(crate) fn page_opened(&self) -> PageScan {
        if self.state.in_flight.load(Ordering::SeqCst) > 0 {
            return PageScan::Pending;
        }
        let last = self.state.last_done_ms.load(Ordering::SeqCst);
        let interval = self.state.page_interval_ms.load(Ordering::SeqCst);
        if last != u64::MAX && self.now_ms().saturating_sub(last) < interval {
            return PageScan::Recent;
        }
        if self.send(ScanJob::Scan) {
            PageScan::Queued
        } else {
            PageScan::Closed
        }
    }

    /// İşçi `count` isteği tek taramada bitirdi (iptal dahil).
    fn finished(&self, count: usize) {
        self.state
            .last_done_ms
            .store(self.now_ms(), Ordering::SeqCst);
        self.state.in_flight.fetch_sub(count, Ordering::SeqCst);
    }

    fn now_ms(&self) -> u64 {
        millis(self.state.epoch.elapsed())
    }

    #[cfg(test)]
    pub(crate) fn set_page_open_interval(&self, interval: Duration) {
        self.state
            .page_interval_ms
            .store(millis(interval), Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(crate) fn in_flight(&self) -> usize {
        self.state.in_flight.load(Ordering::SeqCst)
    }
}

/// Kuyruktaki ilk işi bekler ve arkasından birikmiş olanları tek işte birleştirir:
/// `Reload` sonraki `Scan`'leri kapsar, `Stop` her şeyi keser. Dönen sayı birleşen
/// (sayılmış) istek sayısıdır; kanal kapandıysa `None`.
fn next_batch(jobs: &mpsc::Receiver<ScanJob>) -> Option<(ScanJob, usize)> {
    let mut job = jobs.recv().ok()?;
    let mut merged = usize::from(!matches!(job, ScanJob::Stop));
    while !matches!(job, ScanJob::Stop) {
        match jobs.try_recv() {
            Ok(ScanJob::Scan) => merged += 1,
            Ok(ScanJob::Stop) => job = ScanJob::Stop,
            Ok(newer) => {
                merged += 1;
                job = newer;
            }
            Err(_) => break,
        }
    }
    Some((job, merged))
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX - 1)
}

pub(crate) struct Binding {
    jobs: ScanRequests,
    cancel: Arc<AtomicBool>,
    stopped: mpsc::Receiver<()>,
    rescan: Timer,
    index: SharedIndex,
    rows: Rows,
    searcher: Searcher,
}

impl Binding {
    fn reset_timer(&self, window: &AppWindow, minutes: u32) {
        self.rescan.stop();
        if minutes > 0 {
            let jobs = self.jobs.clone();
            let weak = window.as_weak();
            self.rescan.start(
                TimerMode::Repeated,
                Duration::from_secs(u64::from(minutes) * 60),
                move || {
                    if let Some(window) = weak.upgrade() {
                        request_scan(&window, &jobs, ScanJob::Scan);
                    }
                },
            );
        }
    }

    /// Başka bir iş parçacığından (ör. Depo işçisi) tarama ister. Tarama önbellekle
    /// artımlıdır; kuyruktaki ardışık istekler tek taramada birleşir.
    pub(crate) fn rescan_requester(&self) -> impl Fn() + Send + 'static {
        let jobs = self.jobs.clone();
        move || {
            if !jobs.send(ScanJob::Scan) {
                log_failure("Arama tarama işçisi kapalı; Depo değişikliği taranamadı.");
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn scan_requests(&self) -> ScanRequests {
        self.jobs.clone()
    }

    #[cfg(test)]
    pub(crate) fn rescan_interval(&self) -> Option<Duration> {
        self.rescan.running().then(|| self.rescan.interval())
    }
}

impl Drop for Binding {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if self.jobs.jobs.send(ScanJob::Stop).is_ok()
            && let Err(error) = self.stopped.recv_timeout(Duration::from_secs(3))
        {
            eprintln!("Arama tarama işçisi kapanırken: {error}");
        }
    }
}

pub(crate) fn bind(
    window: &AppWindow,
    settings: &Settings,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) -> io::Result<Binding> {
    let dir = cache_dir()
        .inspect_err(|error| log_failure(&format!("Arama önbellek klasörü: {error:?}")))
        .ok();
    bind_engine(
        window,
        Engine::new(configured_roots(settings), dir),
        settings.search_rescan_minutes,
        reveal,
    )
}

#[cfg(test)]
pub(crate) fn bind_without_cache(
    window: &AppWindow,
    settings: &Settings,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) -> io::Result<Binding> {
    bind_engine(
        window,
        Engine::new(configured_roots(settings), None),
        settings.search_rescan_minutes,
        reveal,
    )
}

pub(crate) fn reload_settings(binding: &Binding, window: &AppWindow, settings: &Settings) {
    let roots = configured_roots(settings);
    binding.reset_timer(window, settings.search_rescan_minutes);

    let mut snapshot = binding
        .index
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    let mut stale = None;
    let job = if *snapshot.roots == roots {
        ScanJob::Scan
    } else {
        snapshot.revision = snapshot.revision.wrapping_add(1);
        stale = Some(std::mem::take(&mut snapshot.index));
        snapshot.roots = Arc::new(roots);
        binding.searcher.clock.next();
        *binding.rows.lock().unwrap_or_else(PoisonError::into_inner) = Arc::default();
        window.set_results(Default::default());
        window.set_result_label("".into());
        window.set_index_summary("".into());
        window.set_index_warning("".into());
        window.set_scan_detail("".into());
        window.set_skipped_files(Default::default());
        window.set_source_summary(view::source_summary(&snapshot.roots, &[]).into());
        ScanJob::Reload {
            revision: snapshot.revision,
            roots: snapshot.roots.clone(),
        }
    };
    drop(snapshot);
    drop_in_background(stale);
    window.set_indexing(true);
    window.set_index_empty(false);
    window.set_index_progress(-1.0);
    window.set_index_progress_label("Depo taranıyor…".into());
    request_scan(window, &binding.jobs, job);
}

fn request_scan(window: &AppWindow, jobs: &ScanRequests, job: ScanJob) {
    if !jobs.send(job) {
        let message = "Arama taraması başlatılamadı.";
        log_failure(message);
        window.set_indexing(false);
        window.set_index_warning(message.into());
    }
}

fn bind_engine(
    window: &AppWindow,
    mut engine: Engine,
    rescan_minutes: u32,
    reveal: impl Fn(&AppWindow, PathBuf) + 'static,
) -> io::Result<Binding> {
    let index: SharedIndex = Arc::new(RwLock::new(Snapshot {
        roots: Arc::new(engine.roots.clone()),
        ..Snapshot::default()
    }));
    let rows: Rows = Arc::default();
    let clock = QueryClock::default();
    window.set_source_summary(view::source_summary(&engine.roots, &[]).into());
    window.set_scan_detail("".into());
    let (queries, query_rx) = mpsc::channel::<Query>();
    let searcher = Searcher {
        clock: clock.clone(),
        queries,
    };

    {
        let weak = window.as_weak();
        let index = index.clone();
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
                    let Some((found, label)) = run_query(
                        &current.index,
                        &current.roots,
                        &clock,
                        &query.text,
                        query.version,
                    ) else {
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

    let (job_tx, job_rx) = mpsc::channel::<ScanJob>();
    let jobs = ScanRequests::new(job_tx);
    let (done, stopped) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let weak = window.as_weak();
        let index = index.clone();
        let cancel = cancel.clone();
        let searcher = searcher.clone();
        let requests = jobs.clone();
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
                publish_index(&index, 0, loaded.index);
                let warning = loaded.warning.unwrap_or_default();
                let rerun = searcher.clone();
                let mut connected = deliver_scan(&weak, &index, 0, move |window| {
                    window.set_index_summary(summary.unwrap_or_default().into());
                    window.set_index_warning(warning.into());
                    window.set_index_empty(empty && !window.get_indexing());
                    rerun.rerun(window);
                });
                let mut revision = 0;
                while connected {
                    let Some((job, merged)) = next_batch(&job_rx) else {
                        break;
                    };
                    match job {
                        ScanJob::Scan => {}
                        ScanJob::Reload {
                            revision: current,
                            roots,
                        } => {
                            revision = current;
                            engine.roots.clone_from(&roots);
                        }
                        ScanJob::Stop => break,
                    }
                    connected = run_scan(
                        &mut engine,
                        &index,
                        &weak,
                        &searcher,
                        &cancel,
                        revision,
                        || requests.finished(merged),
                    );
                }
                let _ = done.send(());
            })?;
    }
    request_scan(window, &jobs, ScanJob::Scan);

    let toast = Rc::new(Timer::default());
    bind_query(window, &searcher);
    bind_copy(window, &rows, &toast);
    bind_open(window, &rows, &toast, index.clone(), reveal);
    {
        let jobs = jobs.clone();
        let weak = window.as_weak();
        window.on_refresh_index(move || {
            if let Some(window) = weak.upgrade() {
                request_scan(&window, &jobs, ScanJob::Scan);
            }
        });
    }
    {
        // Sayfa açılışında artımlı tarama (032): Explorer'dan kopyalanan dosyalar
        // görünür. 034: tarama sürüyorsa veya son tarama 30 sn'den yeniyse yeni
        // iş eklenmez; geri çağrı yalnız atomik okur ve kanala gönderir.
        let jobs = jobs.clone();
        let weak = window.as_weak();
        window.on_search_page_opened(move || {
            if jobs.page_opened() == PageScan::Closed
                && let Some(window) = weak.upgrade()
            {
                let message = "Arama taraması başlatılamadı.";
                log_failure(message);
                window.set_indexing(false);
                window.set_index_warning(message.into());
            }
        });
    }
    let binding = Binding {
        jobs,
        cancel,
        stopped,
        rescan: Timer::default(),
        index,
        rows,
        searcher,
    };
    binding.reset_timer(window, rescan_minutes);
    Ok(binding)
}

/// Yeni indeksi yayımlar. Yazma kilidi yalnız `Arc` takası kadar tutulur; eski
/// (büyük) indeks kilit dışında bırakılır, çünkü arayüz iş parçacığı aynı kilidi
/// `deliver_scan` içinde okur (034).
fn publish_index(index: &SharedIndex, revision: u64, updated: KjIndex) -> bool {
    let updated = Arc::new(updated);
    let mut current = index.write().unwrap_or_else(PoisonError::into_inner);
    if current.revision != revision {
        drop(current);
        drop(updated);
        return false;
    }
    let previous = std::mem::replace(&mut current.index, updated);
    drop(current);
    drop(previous);
    true
}

/// Büyük bir değeri arayüz iş parçacığını meşgul etmeden bırakır.
fn drop_in_background<T: Send + 'static>(value: Option<T>) {
    if let Some(value) = value
        && let Err(error) = thread::Builder::new()
            .name("kaje-arama-birak".into())
            .spawn(move || drop(value))
    {
        log_failure(&format!(
            "Arama: eski indeks arka planda bırakılamadı: {error:?}"
        ));
    }
}

fn deliver_scan(
    weak: &Weak<AppWindow>,
    index: &SharedIndex,
    revision: u64,
    update: impl FnOnce(&AppWindow) + Send + 'static,
) -> bool {
    let index = index.clone();
    deliver(weak, move |window| {
        let current = index
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .revision;
        if current == revision {
            update(window);
        }
    })
}

fn run_scan(
    engine: &mut Engine,
    index: &SharedIndex,
    weak: &Weak<AppWindow>,
    searcher: &Searcher,
    cancel: &AtomicBool,
    revision: u64,
    finished: impl FnOnce(),
) -> bool {
    if !deliver_scan(weak, index, revision, |window| {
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
        deliver_scan(weak, index, revision, move |window| {
            window.set_index_progress(ratio);
            window.set_index_progress_label(label.into());
        });
    };
    let scanned = engine.scan(&progress, cancel);
    // Arayüz `indexing = false` görmeden önce kuyruk durumu güncellenir; böylece
    // tarama biter bitmez açılan sayfa "sürüyor" sanıp isteği atlamaz.
    finished();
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
    let unreachable = view::unreachable_roots(&engine.roots, &scanned.report);
    let source = view::source_summary(&engine.roots, &unreachable);
    let detail = view::scan_detail(&engine.roots, &scanned.report, empty);
    if !publish_index(index, revision, scanned.index) {
        return true;
    }
    let searcher = searcher.clone();
    deliver_scan(weak, index, revision, move |window| {
        window.set_indexing(false);
        window.set_index_progress(-1.0);
        window.set_index_progress_label("".into());
        window.set_index_summary(summary.into());
        window.set_index_warning(warning.into());
        window.set_skipped_files(model(skipped.into_iter().map(Into::into).collect()));
        window.set_index_empty(empty);
        window.set_source_summary(source.into());
        window.set_scan_detail(detail.into());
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
                Ok((text, message)) => match copy_to_clipboard(&clipboard, &text) {
                    Ok(()) => message.to_owned(),
                    Err(error) => {
                        log_failure(&format!("Arama panoya kopyalama: {error:?}"));
                        format!("Panoya kopyalanamadı: {error}")
                    }
                },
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
    snapshot: SharedIndex,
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
        let current = snapshot.read().unwrap_or_else(PoisonError::into_inner);
        if current
            .roots
            .iter()
            .any(|root| source.starts_with(&root.path))
        {
            drop(current);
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
