use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use chrono::NaiveDateTime;
use kaje_core::{
    docx::{Document, read_docx_file},
    error::CoreError,
    schedule::{
        BulletinRecognition, BulletinSlot, Clock, ScheduleConfig,
        automation::{AutoFiles, in_window},
        day_bulletins, is_ranking_name, recognize_bulletin,
    },
    session::{RankingSession, SessionError, SessionSettings},
    xml::{TagCase, new_template_id},
};
use kaje_platform::{Settings, SettingsError, TagCaseSetting, write_atomic};
use thiserror::Error;

use crate::automation::{FileError, LoadedFile, ScheduleTracker, Snapshot, Sources, Stamp};

#[derive(Clone)]
struct SharedClock(Arc<dyn Clock + Send + Sync>);

impl Clock for SharedClock {
    fn now(&self) -> NaiveDateTime {
        self.0.now()
    }
}

#[cfg(test)]
pub fn default_schedule() -> ScheduleConfig {
    ScheduleConfig::default()
}

pub struct State {
    pub session: RankingSession,
    pub notices: Vec<Notice>,
    pub saved: Option<Saved>,
    pub save_error: Option<Notice>,
    settings: Settings,
    clock: SharedClock,
    sources: Sources,
    tracker: ScheduleTracker,
    auto_error: Option<String>,
    retry_xml: bool,
}

pub struct Saved {
    pub path: PathBuf,
    pub at: NaiveDateTime,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub kind: &'static str,
    pub text: String,
}

impl Notice {
    pub fn danger(message: impl ToString) -> Self {
        Self {
            kind: "danger",
            text: message.to_string(),
        }
    }

    pub fn info(message: impl ToString) -> Self {
        Self {
            kind: "info",
            text: message.to_string(),
        }
    }

    pub fn warning(text: String) -> Self {
        Self {
            kind: "warning",
            text,
        }
    }
}

#[derive(Clone, Copy)]
pub enum LoadKind {
    News,
    Ranking,
    Dropped,
}

pub enum Change {
    Load(LoadKind, Vec<PathBuf>),
    Resort,
    Reset,
    AutoResort(Vec<Stamp>),
    RetryAutoXml,
    Scheduled(BulletinSlot, AutoFiles, bool),
    Remove(usize),
    Pick(usize, usize),
    Manual(usize, Vec<(String, String)>),
    Split(usize, Split),
    Settings(Box<Settings>),
    Schedule(Box<ScheduleConfig>),
}

#[derive(Clone, Copy)]
pub enum Split {
    Apply,
    Reject,
    Undo,
}

#[derive(Default)]
pub struct ChangeOutcome {
    pub changed: bool,
    pub replaced_ranking: bool,
    pub xml: Option<String>,
    pub toast: Option<String>,
    pub auto_status: Option<String>,
    pub log: Option<String>,
}

#[derive(Debug, Error)]
pub enum ChangeError {
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("Karışma bulgusu artık görünümde yok")]
    StaleFinding,
}

#[derive(Debug, Error)]
enum SaveError {
    #[error("XML çıktı yolu belirlenemedi: {0}")]
    Path(#[from] SettingsError),
    #[error("XML «{path}» dosyasına kaydedilemedi: {source}")]
    Write { path: PathBuf, source: io::Error },
}

impl State {
    #[cfg(test)]
    pub fn new(settings: Settings, clock: Box<dyn Clock + Send + Sync>) -> Self {
        Self::with_schedule(settings, default_schedule(), clock)
    }

    pub fn with_schedule(
        settings: Settings,
        schedule: ScheduleConfig,
        clock: Box<dyn Clock + Send + Sync>,
    ) -> Self {
        let clock = SharedClock(clock.into());
        let session = RankingSession::new(
            SessionSettings {
                schedule,
                tag_case: tag_case(settings.tag_case),
                type_: settings.type_.clone(),
                template_id: new_template_id((RandomState::new().hash_one(()) % 100_000) as u32),
            },
            Box::new(clock.clone()),
        );
        Self {
            session,
            notices: Vec::new(),
            saved: None,
            save_error: None,
            settings,
            clock,
            sources: Sources::default(),
            tracker: ScheduleTracker::default(),
            auto_error: None,
            retry_xml: false,
        }
    }

    pub fn automation_snapshot(&self) -> Snapshot {
        Snapshot {
            settings: self.settings.clone(),
            schedule: self.session.settings().schedule.clone(),
            sources: self.sources.clone(),
            tracker: self.tracker.clone(),
            retry_xml: self.retry_xml,
        }
    }

    pub fn change(&mut self, change: Change) -> Result<ChangeOutcome, ChangeError> {
        let automatic = matches!(change, Change::AutoResort(_) | Change::RetryAutoXml);
        let retrying = matches!(change, Change::RetryAutoXml) && self.retry_xml && self.watches();
        if !automatic
            && !matches!(
                change,
                Change::Settings(_) | Change::Schedule(_) | Change::Scheduled(..)
            )
        {
            self.notices.clear();
        }
        let mut outcome = match change {
            Change::Load(kind, paths) => self.load(kind, &paths),
            Change::Resort => self.resort(None)?,
            Change::Reset => {
                // Oturum temizlenir; XML çıktı dosyasına dokunulmaz (sıralama dosyası
                // olmadığı için aşağıdaki kayıt adımı da çalışmaz): yayındaki grafik sistemi
                // boş bülten okumasın.
                let settings = self.session.settings().clone();
                self.session = RankingSession::new(settings, Box::new(self.clock.clone()));
                self.sources = Sources::default();
                self.tracker.active = None;
                self.retry_xml = false;
                self.notices.push(Notice::info(
                    "Sıralama sıfırlandı. XML çıktı dosyası değiştirilmedi; yeni dosyalar yüklenince yeniden yazılır.",
                ));
                ChangeOutcome {
                    changed: true,
                    replaced_ranking: true,
                    xml: Some(self.session.xml_text()),
                    ..ChangeOutcome::default()
                }
            }
            Change::AutoResort(stamps) => self.resort(Some(&stamps))?,
            Change::RetryAutoXml => ChangeOutcome::default(),
            Change::Scheduled(slot, files, replacing) => {
                return self.load_scheduled(slot, files, replacing);
            }
            Change::Remove(index) => {
                self.session.remove_news(index)?;
                self.sources.news.remove(index);
                self.tracker.active = None;
                ChangeOutcome::edited()
            }
            Change::Pick(row, block) => {
                let picked = self.session.pick_block(row, block)?;
                if let Some(previous) = picked.taken_from {
                    self.notices.push(Notice::info(format!(
                        "KJ bloğu {}. satırdan {}. satıra taşındı.",
                        previous + 1,
                        row + 1
                    )));
                }
                ChangeOutcome::edited()
            }
            Change::Manual(row, pairs) => {
                self.session.assign_manual(row, pairs)?;
                ChangeOutcome::edited()
            }
            Change::Settings(settings) => {
                let mut session = self.session.settings().clone();
                session.type_.clone_from(&settings.type_);
                session.tag_case = tag_case(settings.tag_case);
                let session_changed = &session != self.session.settings();
                if session_changed {
                    self.session.set_settings(session);
                }
                let output_changed = self.settings.output_path != settings.output_path;
                let schedule_disabled = !settings.auto_schedule_enabled;
                self.settings = *settings;
                ChangeOutcome {
                    changed: session_changed || output_changed,
                    auto_status: schedule_disabled.then(String::new),
                    ..ChangeOutcome::default()
                }
            }
            Change::Schedule(schedule) => {
                let mut session = self.session.settings().clone();
                if let Some(active) = &mut self.tracker.active {
                    let bulletins =
                        day_bulletins(active.date, &schedule.week, &schedule.exceptions);
                    if let Some(bulletin) = bulletins
                        .into_iter()
                        .find(|bulletin| bulletin.id == active.bulletin.id)
                    {
                        active.bulletin = bulletin;
                    } else {
                        self.tracker.active = None;
                    }
                }
                session.schedule = *schedule;
                self.session.set_settings(session);
                ChangeOutcome::edited()
            }
            Change::Split(index, action) => {
                self.split(index, action)?;
                ChangeOutcome::edited()
            }
        };
        if (outcome.changed || retrying) && self.session.ranking_name().is_some() {
            let scheduled = automatic && self.scheduled_watch();
            let xml = self.session.xml_text();
            match self.save_xml(&xml) {
                Ok(saved) => {
                    self.saved = Some(saved);
                    self.save_error = None;
                    self.retry_xml = false;
                    if scheduled {
                        outcome.auto_status = self.tracker.sorted(self.clock.now());
                    }
                }
                Err(error) => {
                    self.saved = None;
                    self.save_error = Some(Notice::danger(&error));
                    self.retry_xml |= automatic;
                    if scheduled {
                        outcome.auto_status = Some(error.to_string());
                    }
                }
            }
            outcome.xml = Some(xml);
        }
        Ok(outcome)
    }

    fn watches(&self) -> bool {
        self.settings.auto_resort || self.scheduled_watch()
    }

    fn scheduled_watch(&self) -> bool {
        self.settings.auto_schedule_enabled && self.tracker.watches(self.clock.now())
    }

    fn resort(&mut self, observed: Option<&[Stamp]>) -> Result<ChangeOutcome, ChangeError> {
        if self.sources.is_empty() {
            return Ok(ChangeOutcome {
                toast: Some("Yeniden sıralamak için önce dosya yükleyin.".into()),
                ..ChangeOutcome::default()
            });
        }
        if observed.is_some() && !self.watches() {
            return Ok(ChangeOutcome::default());
        }

        let files = read_sources(
            self.sources.news.iter().map(|file| file.path.as_path()),
            self.sources
                .ranking
                .as_ref()
                .map(|file| file.path.as_path()),
            observed,
        );
        let (sources, news, ranking) = match files {
            Ok(files) => files,
            Err(error) if observed.is_some() => {
                return Ok(self.retry_later(error.to_string(), None));
            }
            Err(error) => {
                self.notices.push(Notice::warning(format!(
                    "Yeniden sıralama yapılamadı. {error} Önceki sonuç korundu."
                )));
                return Ok(ChangeOutcome {
                    log: Some(format!("Yeniden sıralama: {error:?}")),
                    ..ChangeOutcome::default()
                });
            }
        };
        if observed.is_some() && !self.watches() {
            return Ok(ChangeOutcome::default());
        }

        let changed_files: Vec<_> = if observed.is_some() {
            self.sources
                .files()
                .zip(sources.files())
                .filter(|(old, new)| old.stamp != new.stamp)
                .map(|(_, new)| file_name(&new.path))
                .collect()
        } else {
            Vec::new()
        };
        let changed = self.session.reload_documents(
            news.into_iter().map(|(_, document)| document).collect(),
            ranking.map(|(_, document)| document),
        )?;
        self.sources = sources;
        self.auto_error = None;
        let detail = match changed_files.as_slice() {
            [] => String::new(),
            [only] => format!("{only} değişti, "),
            files => format!("{} dosya değişti, ", files.len()),
        };
        Ok(ChangeOutcome {
            toast: Some(format!(
                "Sıralama güncellendi: {detail}{changed} satır değişti."
            )),
            replaced_ranking: true,
            ..ChangeOutcome::edited()
        })
    }

    fn load_scheduled(
        &mut self,
        slot: BulletinSlot,
        files: AutoFiles,
        replacing: bool,
    ) -> Result<ChangeOutcome, ChangeError> {
        let now = self.clock.now();
        let lead = self.settings.auto_lead_minutes;
        if !self.settings.auto_schedule_enabled
            || !self
                .tracker
                .pending(&self.session.settings().schedule, now, lead)
                .any(|pending| pending == slot)
        {
            return Ok(ChangeOutcome::default());
        }
        let same_sources = self
            .sources
            .same_paths(&files.news, files.ranking.as_deref());
        let news_paths: Vec<_> = if same_sources {
            self.sources
                .news
                .iter()
                .map(|file| file.path.as_path())
                .collect()
        } else {
            files.news.iter().map(PathBuf::as_path).collect()
        };
        let result = read_sources(news_paths.into_iter(), files.ranking.as_deref(), None);
        let (sources, news, ranking) = match result {
            Ok((sources, news, Some(ranking))) => (sources, news, ranking),
            Ok(_) => return Ok(ChangeOutcome::default()),
            Err(error) => {
                let status = format!(
                    "{} dosyaları yeniden denenecek. {error}",
                    slot.bulletin.name
                );
                return Ok(self.retry_later(error.to_string(), Some(status)));
            }
        };
        if !in_window(&slot, self.clock.now(), lead) {
            return Ok(ChangeOutcome::default());
        }
        let candidate = if same_sources {
            self.session.reload_documents(
                news.into_iter().map(|(_, document)| document).collect(),
                Some(ranking.1),
            )?;
            self.session.use_scheduled_slot(slot.clone())?;
            None
        } else {
            let mut candidate = RankingSession::new(
                self.session.settings().clone(),
                Box::new(self.clock.clone()),
            );
            candidate.load_scheduled_documents(news, ranking, slot.clone());
            Some(candidate)
        };
        let xml = candidate.as_ref().unwrap_or(&self.session).xml_text();
        let saved = match self.save_xml(&xml) {
            Ok(saved) => saved,
            Err(error) => {
                let mut outcome = self.retry_later(error.to_string(), Some(error.to_string()));
                if same_sources {
                    self.sources = sources;
                    self.saved = None;
                    self.save_error = Some(Notice::danger(&error));
                    outcome.changed = true;
                    outcome.replaced_ranking = true;
                    outcome.xml = Some(xml);
                    outcome.log = None;
                }
                return Ok(outcome);
            }
        };
        self.notices = files
            .warnings
            .into_iter()
            .map(|warning| Notice::warning(warning.to_string()))
            .collect();
        if replacing {
            self.notices.push(Notice::info(
                "Otomatik sıralama, elle yüklenen dosyaları ortak alan dosyalarıyla değiştirdi.",
            ));
        }
        self.tracker.loaded(slot);
        let status = self.tracker.sorted(saved.at);
        self.saved = Some(saved);
        self.save_error = None;
        self.retry_xml = false;
        if let Some(candidate) = candidate {
            self.session = candidate;
        }
        self.sources = sources;
        self.auto_error = None;
        Ok(ChangeOutcome {
            replaced_ranking: true,
            xml: Some(xml),
            toast: status.clone(),
            auto_status: status,
            ..ChangeOutcome::edited()
        })
    }

    fn retry_later(&mut self, error: String, status: Option<String>) -> ChangeOutcome {
        let log = (self.auto_error.as_ref() != Some(&error))
            .then(|| format!("Otomatik sıralama yeniden denenecek: {error}"));
        self.auto_error = Some(error);
        ChangeOutcome {
            auto_status: status,
            log,
            ..ChangeOutcome::default()
        }
    }

    fn split(&mut self, index: usize, action: Split) -> Result<(), ChangeError> {
        let key = self
            .session
            .mix_findings()
            .into_iter()
            .nth(index)
            .ok_or(ChangeError::StaleFinding)?
            .key;
        match action {
            Split::Apply => self.session.apply_split_by_key(&key)?,
            Split::Reject => self.session.reject_split_by_key(&key)?,
            Split::Undo => self.session.undo_auto_split_by_key(&key)?,
        }
        Ok(())
    }

    fn load(&mut self, kind: LoadKind, paths: &[PathBuf]) -> ChangeOutcome {
        let now = self.clock.now();
        let schedule = &self.session.settings().schedule;
        let bulletins = day_bulletins(now.date(), &schedule.week, &schedule.exceptions);
        let mut outcome = ChangeOutcome::default();
        for path in paths {
            let name = file_name(path);
            let (file, document) = match read_document(path) {
                Ok(file) => file,
                Err(error) => {
                    self.notices.push(Notice::danger(format!(
                        "{name} okunamadı: {}. Dosyayı Word'de açıp .docx olarak yeniden kaydedin.",
                        error.source,
                    )));
                    continue;
                }
            };

            let is_ranking = match kind {
                LoadKind::News => false,
                LoadKind::Ranking => true,
                LoadKind::Dropped => {
                    // Yalnız adında "SIRALAMA" geçen dosya sıralamadır; bülten adı geçmesi
                    // yetmez (haber dosyaları da "SABAH.docx" gibi adlandırılır).
                    let ranking = is_ranking_name(&name);
                    if ranking
                        && !matches!(
                            recognize_bulletin(&name, &bulletins),
                            BulletinRecognition::Recognized(_)
                        )
                    {
                        self.notices.push(Notice::info(format!(
                            "«{name}» sıralama dosyası olarak eklendi; adı bir bülteni göstermiyor."
                        )));
                    }
                    ranking
                }
            };
            if is_ranking {
                self.session.set_ranking(name, document, now);
                self.sources.ranking = Some(file);
                outcome.replaced_ranking = true;
            } else {
                self.session.add_news(name, document);
                self.sources.news.push(file);
            }
            self.tracker.active = None;
            outcome.changed = true;
        }
        outcome
    }

    fn save_xml(&self, xml: &str) -> Result<Saved, SaveError> {
        let path = self.settings.resolved_output_path()?;
        write_atomic(&path, xml.as_bytes()).map_err(|source| SaveError::Write {
            path: path.clone(),
            source,
        })?;
        Ok(Saved {
            path,
            at: self.clock.now(),
        })
    }
}

impl ChangeOutcome {
    fn edited() -> Self {
        Self {
            changed: true,
            ..Self::default()
        }
    }
}

fn tag_case(setting: TagCaseSetting) -> TagCase {
    match setting {
        TagCaseSetting::Lower => TagCase::Lower,
        TagCaseSetting::Upper => TagCase::Upper,
    }
}

type NamedDocument = (String, Document);
type ReadSources = (Sources, Vec<NamedDocument>, Option<NamedDocument>);

fn read_sources<'a>(
    news: impl Iterator<Item = &'a Path>,
    ranking: Option<&Path>,
    observed: Option<&[Stamp]>,
) -> Result<ReadSources, FileError> {
    let mut sources = Sources::default();
    let mut documents = Vec::new();
    for path in news {
        let (file, document) = read_document(path)?;
        sources.news.push(file);
        documents.push((file_name(path), document));
    }
    let ranking = match ranking {
        Some(path) => {
            let (file, document) = read_document(path)?;
            sources.ranking = Some(file);
            Some((file_name(path), document))
        }
        None => None,
    };
    let current = sources.stamps()?;
    for (index, (file, stamp)) in sources.files().zip(current).enumerate() {
        if file.stamp != stamp || observed.is_some_and(|stamps| stamps.get(index) != Some(&stamp)) {
            return Err(FileError::changed(&file.path));
        }
    }
    Ok((sources, documents, ranking))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn read_document(path: &Path) -> Result<(LoadedFile, Document), FileError> {
    let file_error = |source| FileError {
        path: path.to_owned(),
        source,
    };
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(file_error(CoreError::InvalidDocx(
            "yalnız .docx dosyaları desteklenir".into(),
        )));
    }
    let stamp = Stamp::read(path).map_err(file_error)?;
    let document = read_docx_file(path).map_err(file_error)?;
    if Stamp::read(path).map_err(file_error)? != stamp {
        return Err(FileError::changed(path));
    }
    Ok((
        LoadedFile {
            path: path.to_owned(),
            stamp,
        },
        document,
    ))
}
