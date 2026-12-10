mod files;
#[cfg(test)]
mod tests;

pub(crate) use files::{FileChanges, FileError, LoadedFile, Sources, Stamp};

use std::{
    collections::BTreeSet,
    io,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use kaje_core::{
    repo::{FolderTemplate, MonthFormat},
    schedule::{
        BulletinId, BulletinSlot, ScheduleConfig,
        automation::{AutoFiles, collect_bulletin_files, due_slots, in_window},
        expected_bulletin,
    },
};
use kaje_platform::Settings;
use slint::{ComponentHandle, Timer, TimerMode};

use crate::{
    AppWindow,
    actions::{Actions, log_failure},
    state::Change,
};

#[derive(Clone, Default)]
pub(crate) struct ScheduleTracker {
    completed: BTreeSet<(NaiveDate, BulletinId)>,
    pub active: Option<BulletinSlot>,
    sorted_at: Option<NaiveDateTime>,
}

impl ScheduleTracker {
    pub fn pending(
        &self,
        schedule: &ScheduleConfig,
        now: NaiveDateTime,
        lead: u32,
    ) -> impl Iterator<Item = BulletinSlot> {
        due_slots(schedule, now, lead).filter(|slot| {
            !self
                .completed
                .contains(&(slot.date, slot.bulletin.id.clone()))
        })
    }

    pub fn loaded(&mut self, slot: BulletinSlot) {
        self.completed.insert((slot.date, slot.bulletin.id.clone()));
        self.active = Some(slot);
    }

    pub fn sorted(&mut self, now: NaiveDateTime) -> Option<String> {
        self.sorted_at = Some(now);
        self.status()
    }

    fn status(&self) -> Option<String> {
        let slot = self.active.as_ref()?;
        let now = self.sorted_at?;
        Some(format!(
            "Otomatik sıralandı {} ({})",
            now.format("%H:%M"),
            slot.bulletin.name
        ))
    }

    pub fn watches(&self, now: NaiveDateTime) -> bool {
        self.active
            .as_ref()
            .is_some_and(|slot| in_window(slot, now, u32::MAX))
    }
}

pub(crate) struct Snapshot {
    pub settings: Settings,
    pub schedule: ScheduleConfig,
    pub sources: Sources,
    pub tracker: ScheduleTracker,
    pub retry_xml: bool,
}

impl Snapshot {
    pub fn watches(&self, now: NaiveDateTime) -> bool {
        !self.sources.is_empty()
            && (self.settings.auto_resort
                || (self.settings.auto_schedule_enabled && self.tracker.watches(now)))
    }
}

enum Probe {
    Watch,
    Scheduled {
        slots: Vec<BulletinSlot>,
        root: PathBuf,
        template: FolderTemplate,
    },
}

struct Job {
    revision: u64,
    snapshot: Arc<Snapshot>,
    probe: Probe,
}

enum Response {
    Resort(Vec<Stamp>),
    RetryXml,
    Scheduled(BulletinSlot, AutoFiles),
}

struct Watcher {
    sources: Sources,
    detector: FileChanges,
    error: Option<String>,
}

impl Watcher {
    fn observe(&mut self, snapshot: Arc<Snapshot>) -> Option<Response> {
        if snapshot.sources != self.sources {
            self.detector = FileChanges::default();
            self.error = None;
        }
        self.sources.clone_from(&snapshot.sources);
        let loaded = self
            .sources
            .files()
            .map(|file| file.stamp)
            .collect::<Vec<_>>();
        let observed = match self.sources.stamps() {
            Ok(stamps) => {
                self.error = None;
                Some(stamps)
            }
            Err(error) => {
                let message = format!("Otomatik dosya yoklaması: {error}");
                if self.error.as_ref() != Some(&message) {
                    log_failure(&message);
                    self.error = Some(message);
                }
                None
            }
        };
        let ready = self
            .detector
            .observe(&loaded, observed.as_deref(), Instant::now());
        if ready {
            observed.map(Response::Resort)
        } else {
            snapshot.retry_xml.then_some(Response::RetryXml)
        }
    }
}

pub(crate) struct Timers {
    _watch: Timer,
    _schedule: Timer,
}

pub(crate) fn bind(
    window: &AppWindow,
    actions: Actions,
    now: Rc<dyn Fn() -> NaiveDateTime>,
) -> io::Result<Timers> {
    let watch_submit = start_probe_worker(window, actions.clone())?;
    let schedule_submit = start_probe_worker(window, actions.clone())?;

    let watch = Timer::default();
    let schedule = Timer::default();
    let weak = window.as_weak();
    let schedule_actions = actions.clone();
    let schedule_now = now.clone();
    schedule.start(TimerMode::Repeated, Duration::from_secs(30), move || {
        if let Some(window) = weak.upgrade()
            && !window.get_busy()
            && let Some((revision, snapshot)) = schedule_actions.automation_snapshot()
            && let Some(probe) = schedule_probe(&window, &snapshot, schedule_now())
        {
            submit_probe(
                &window,
                &schedule_submit,
                Job {
                    revision,
                    snapshot,
                    probe,
                },
            );
        }
    });

    let weak = window.as_weak();
    watch.start(TimerMode::Repeated, Duration::from_secs(5), move || {
        if let Some(window) = weak.upgrade()
            && !window.get_busy()
            && let Some((revision, snapshot)) = actions.automation_snapshot()
            && snapshot.watches(now())
        {
            submit_probe(
                &window,
                &watch_submit,
                Job {
                    revision,
                    snapshot,
                    probe: Probe::Watch,
                },
            );
        }
    });
    Ok(Timers {
        _watch: watch,
        _schedule: schedule,
    })
}

fn start_probe_worker(window: &AppWindow, actions: Actions) -> io::Result<mpsc::SyncSender<Job>> {
    let (submit, jobs) = mpsc::sync_channel::<Job>(1);
    let weak = window.as_weak();
    let receiver = actions;
    thread::Builder::new()
        .name("sıralama-yoklama".into())
        .spawn(move || {
            let mut watcher = None;
            for Job {
                revision,
                snapshot,
                probe,
            } in jobs
            {
                if !receiver.automation_is_current(revision) {
                    continue;
                }
                let response = match probe {
                    Probe::Watch => watcher
                        .get_or_insert_with(|| Watcher {
                            sources: snapshot.sources.clone(),
                            detector: FileChanges::default(),
                            error: None,
                        })
                        .observe(snapshot.clone()),
                    Probe::Scheduled {
                        slots,
                        root,
                        template,
                    } => scan_due_slots(slots, &root, &template),
                };
                if let Some(response) = response {
                    let receiver = receiver.clone();
                    let weak = weak.clone();
                    if let Err(error) = slint::invoke_from_event_loop(move || {
                        if let Some(window) = weak.upgrade()
                            && !window.get_busy()
                            && receiver.automation_is_current(revision)
                        {
                            accept(&window, &receiver, revision, &snapshot, response);
                        }
                    }) {
                        eprintln!("Otomatik sıralama yoklaması pencereye iletilemedi: {error}");
                        break;
                    }
                }
            }
        })?;

    Ok(submit)
}

fn scan_due_slots(
    slots: Vec<BulletinSlot>,
    root: &std::path::Path,
    template: &FolderTemplate,
) -> Option<Response> {
    let mut waiting = None;
    for slot in slots {
        let files = collect_bulletin_files(root, template, &slot);
        if files.ranking.is_some() {
            return Some(Response::Scheduled(slot, files));
        }
        if waiting.is_none() {
            waiting = Some(Response::Scheduled(slot, files));
        }
    }
    waiting
}

fn submit_probe(window: &AppWindow, submit: &mpsc::SyncSender<Job>, job: Job) {
    let text = match submit.try_send(job) {
        Err(mpsc::TrySendError::Disconnected(_)) => {
            "Otomatik sıralama yoklaması durdu. Uygulamayı yeniden açın."
        }
        Err(mpsc::TrySendError::Full(Job {
            probe: Probe::Scheduled { .. },
            ..
        })) => "Ortak alan henüz yanıt vermedi. Ağ bağlantısını kontrol edin.",
        _ => return,
    };
    if window.get_auto_schedule_status() != text {
        window.set_auto_schedule_status(text.into());
        log_failure(text);
    }
}

fn schedule_probe(window: &AppWindow, snapshot: &Snapshot, now: NaiveDateTime) -> Option<Probe> {
    let settings = &snapshot.settings;
    if !settings.auto_schedule_enabled {
        window.set_auto_schedule_status("".into());
        return None;
    }
    let Some(root) = settings.auto_source() else {
        window.set_auto_schedule_status(
            "Otomatik sıralama için Ayarlar'dan bir depo kökü seçin.".into(),
        );
        return None;
    };
    let lead = settings.auto_lead_minutes;
    let slots: Vec<_> = snapshot
        .tracker
        .pending(&snapshot.schedule, now, lead)
        .collect();
    if slots.is_empty() {
        let status = if snapshot.tracker.watches(now) {
            snapshot.tracker.status()
        } else {
            expected_bulletin(now, &snapshot.schedule.week, &snapshot.schedule.exceptions).map(
                |slot| {
                    let minute =
                        (slot.bulletin.start.num_seconds_from_midnight() / 60).saturating_sub(lead);
                    let date = if now.date() == slot.date {
                        String::new()
                    } else {
                        format!("{} ", slot.date.format("%d.%m"))
                    };
                    format!(
                        "{} için {date}{:02}:{:02}'te otomatik sıralanacak.",
                        slot.bulletin.name,
                        minute / 60,
                        minute % 60
                    )
                },
            )
        };
        window.set_auto_schedule_status(
            status
                .unwrap_or_else(|| "Planlanmış bülten yok.".into())
                .into(),
        );
        return None;
    }
    let month_format = if settings.month_names {
        MonthFormat::TurkishName
    } else {
        MonthFormat::Number
    };
    match FolderTemplate::new(&settings.folder_template, month_format) {
        Ok(template) => Some(Probe::Scheduled {
            slots,
            root: root.path.clone(),
            template,
        }),
        Err(error) => {
            let message = format!("Otomatik sıralama: {error}");
            if window.get_auto_schedule_status() != message.as_str() {
                log_failure(&message);
                window.set_auto_schedule_status(message.into());
            }
            None
        }
    }
}

fn accept(
    window: &AppWindow,
    actions: &Actions,
    revision: u64,
    snapshot: &Snapshot,
    response: Response,
) {
    match response {
        Response::Resort(stamps) => actions.request(window, Some(Change::AutoResort(stamps))),
        Response::RetryXml => actions.request(window, Some(Change::RetryAutoXml)),
        Response::Scheduled(slot, files) => {
            if files.ranking.is_none() {
                let mut message = format!("{} sıralama dosyası bekleniyor.", slot.bulletin.name);
                for warning in &files.warnings {
                    message.push(' ');
                    message.push_str(&warning.to_string());
                }
                if window.get_auto_schedule_status() != message.as_str() {
                    for warning in &files.warnings {
                        log_failure(&format!("Otomatik sıralama: {warning:?}"));
                    }
                    window.set_auto_schedule_status(message.into());
                }
                return;
            }
            let replacing = snapshot.tracker.active.is_none()
                && !snapshot.sources.is_empty()
                && !snapshot
                    .sources
                    .same_paths(&files.news, files.ranking.as_deref());
            let change = Change::Scheduled(slot.clone(), files, replacing);
            if !replacing {
                actions.request(window, Some(change));
                return;
            }
            let notice = format!(
                "Otomatik sıralama {} için elle yüklenen dosyaların yerine ortak alan dosyalarını yükleyecek.",
                slot.bulletin.name
            );
            actions.toast(window, notice.clone());
            window.set_auto_schedule_status(notice.into());
            let actions = actions.clone();
            let weak = window.as_weak();
            // Bildirim, disk okuması hızlı bitse bile yüklemeden önce ekranda kalır.
            Timer::single_shot(Duration::from_secs(4), move || {
                if let Some(window) = weak.upgrade()
                    && actions.automation_is_current(revision)
                {
                    actions.request(&window, Some(change));
                }
            });
        }
    }
}
