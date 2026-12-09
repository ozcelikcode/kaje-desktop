use std::{
    collections::hash_map::RandomState,
    fs,
    hash::BuildHasher,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use chrono::NaiveDateTime;
use kaje_core::{
    docx::{Document, read_docx_file},
    error::CoreError,
    schedule::{BulletinRecognition, Clock, ScheduleConfig, day_bulletins, recognize_bulletin},
    session::{RankingSession, SessionError, SessionSettings},
    xml::{TagCase, new_template_id},
};
use kaje_platform::{Settings, SettingsError, TagCaseSetting, write_atomic};
use thiserror::Error;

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
        }
    }

    pub fn change(&mut self, change: Change) -> Result<ChangeOutcome, ChangeError> {
        if !matches!(change, Change::Settings(_) | Change::Schedule(_)) {
            self.notices.clear();
        }
        let mut outcome = match change {
            Change::Load(kind, paths) => self.load(kind, &paths),
            Change::Remove(index) => {
                self.session.remove_news(index)?;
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
                self.session.set_settings(session);
                self.settings = *settings;
                ChangeOutcome::edited()
            }
            Change::Schedule(schedule) => {
                let mut session = self.session.settings().clone();
                session.schedule = *schedule;
                self.session.set_settings(session);
                ChangeOutcome::edited()
            }
            Change::Split(index, action) => {
                self.split(index, action)?;
                ChangeOutcome::edited()
            }
        };
        if outcome.changed && self.session.ranking_name().is_some() {
            let xml = self.session.xml_text();
            match self.save_xml(&xml) {
                Ok(saved) => {
                    self.saved = Some(saved);
                    self.save_error = None;
                }
                Err(error) => {
                    self.saved = None;
                    self.save_error = Some(Notice::danger(error));
                }
            }
            outcome.xml = Some(xml);
        }
        Ok(outcome)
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
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let document = match read_document(path) {
                Ok(document) => document,
                Err(error) => {
                    self.notices.push(Notice::danger(format!(
                        "{name} okunamadı: {error}. Dosyayı Word'de açıp .docx olarak yeniden kaydedin."
                    )));
                    continue;
                }
            };

            let is_ranking = match kind {
                LoadKind::News => false,
                LoadKind::Ranking => true,
                LoadKind::Dropped => {
                    let recognized = matches!(
                        recognize_bulletin(&name, &bulletins),
                        BulletinRecognition::Recognized(_)
                    );
                    if !recognized {
                        self.notices.push(Notice::info(format!(
                            "«{name}» dosyasının adı bir bülteni göstermiyor. Haber dosyası olarak eklendi."
                        )));
                    }
                    recognized
                }
            };
            if is_ranking {
                self.session.set_ranking(name, document, now);
                outcome.replaced_ranking = true;
            } else {
                self.session.add_news(name, document);
            }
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

fn read_document(path: &Path) -> Result<Document, CoreError> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(CoreError::InvalidDocx(
            "yalnız .docx dosyaları desteklenir".into(),
        ));
    }
    if !fs::metadata(path)?.is_file() {
        return Err(CoreError::InvalidDocx("normal bir dosya bekleniyor".into()));
    }
    read_docx_file(path)
}
