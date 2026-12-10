mod actions;
mod edit;
mod preview;
mod view;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use actions::{Binding, bind, reload_settings};

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};

use kaje_core::{
    error::CoreError,
    lock::{self, EditingStatus, LockOutcome},
    repo::{
        self, Entry, FileKind, FolderKind, FolderTemplate, MonthFormat, RepoError, RepoRoot,
        RepoRootKind, TrashItem,
    },
    schedule::{Clock, ScheduleConfig, SystemClock, expected_bulletin},
};
use kaje_platform::{PlatformError, Settings, convert_doc_to_docx, open_with_default};
use thiserror::Error;

use crate::actions::log_failure;
use edit::{Draft, EditError, User};
use preview::{PdfPreview, Preview, PreviewError};

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// Geri yükleme tamamlandı ama öğe yarıda kalmış bir kalıcı silmeden kurtarılmıştı.
const PARTIAL_RESTORE: &str = "Öğe geri yüklendi. Bazı dosyalar kalıcı silme sırasında silinmişti.";

#[derive(Debug, Error)]
enum Error {
    #[error(transparent)]
    Repo(#[from] RepoError),
    #[error(transparent)]
    Document(#[from] CoreError),
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Lock(#[from] lock::LockError),
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error(transparent)]
    Preview(#[from] PreviewError),
    #[error("{path} üzerinde {operation} işlemi tamamlanamadı.")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    Invalid(&'static str),
}

impl Error {
    fn io(operation: &'static str, path: &Path, source: io::Error) -> Self {
        Self::Io {
            operation,
            path: path.to_owned(),
            source,
        }
    }
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, Error> {
    checked_entry(path)?;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|source| Error::io("dosya okuma", path, source))?;
    if bytes.len() as u64 > limit {
        return Err(Error::Invalid(
            "Dosya uygulama içindeki boyut sınırını aşıyor.",
        ));
    }
    Ok(bytes)
}

fn checked_entry(path: &Path) -> Result<fs::Metadata, Error> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|source| Error::io("dosya bilgisi okuma", path, source))?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    };
    #[cfg(not(windows))]
    let linked = metadata.is_symlink();
    if linked || !(metadata.is_file() || metadata.is_dir()) {
        return Err(Error::Invalid(
            "İşlem yalnızca normal dosya ve klasörlerde yapılabilir.",
        ));
    }
    Ok(metadata)
}

enum Command {
    SelectRoot(String),
    Toggle(String),
    OpenFolder(String),
    SelectEntry(i32),
    OpenEntry(i32),
    Add(Vec<PathBuf>),
    NewFolder(String),
    Rename(i32, String),
    Delete(i32),
    Restore(String),
    Purge(String),
    OpenDefault(i32),
    Convert(i32),
    Edit(i32, String),
    Insert(i32),
    DeleteLine(i32),
    Save,
    Discard,
    PdfStep(i32),
    Retry,
    Refresh,
    ListTrash,
    /// Arama sonucundan gelen dosyanın klasörünü açar ve dosyayı seçer.
    Reveal(PathBuf),
    ReloadSettings(Settings),
}

impl Command {
    /// KJ aramasının yeniden taranmasını gerektiren işlem. Boş klasör, çöp kutusu
    /// (aramada atlanır) ve gezinme dosya içeriğini değiştirmez.
    fn changes_files(&self) -> bool {
        matches!(
            self,
            Self::Add(_)
                | Self::Rename(..)
                | Self::Delete(_)
                | Self::Restore(_)
                | Self::Convert(_)
                | Self::Save
                | Self::Refresh
                | Self::Retry
        )
    }
}

struct RootState {
    root: RepoRoot,
    problem: Option<String>,
}

impl RootState {
    fn probe(&mut self) {
        if !self.root.path.is_absolute() {
            self.problem = Some("Windows ağ yolu bu sistemde açılamıyor.".into());
            return;
        }
        let result = if Settings::is_default_repo_path(&self.root.path) {
            repo::probe_root_with(&self.root, PROBE_TIMEOUT, |path| {
                fs::create_dir_all(path)?;
                fs::read_dir(path).map(|_| ())
            })
        } else {
            repo::probe_root(&self.root, PROBE_TIMEOUT)
        };
        self.problem = result.err().map(|error| {
            log_failure(&format!("Depo kökü: {error:?}"));
            error.to_string()
        });
    }
}

struct Repository {
    roots: Vec<RootState>,
    root_index: Option<usize>,
    current: Option<PathBuf>,
    folders: BTreeMap<PathBuf, Vec<PathBuf>>,
    entries: Vec<(Entry, String)>,
    selected: Option<PathBuf>,
    listing_ready: bool,
    trash: Vec<TrashItem>,
    preview: Preview,
    pdf: PdfPreview,
    draft: Option<Draft>,
    editing_banner: String,
    leases: BTreeSet<PathBuf>,
    page_active: bool,
    user: User,
    template_preview: String,
    start_error: String,
    pending_roots: Option<Vec<RepoRoot>>,
}

impl Repository {
    fn from_settings(settings: Settings) -> Self {
        Self::new(
            configured_roots(&settings),
            &settings.folder_template,
            month_format(&settings),
            User::current(),
            PdfPreview::installed(),
        )
    }

    fn new(
        roots: Vec<RepoRoot>,
        pattern: &str,
        month_format: MonthFormat,
        user: User,
        pdf: PdfPreview,
    ) -> Self {
        let roots = probe_roots(roots);
        let first = first_root(&roots);
        let mut state = Self {
            roots,
            root_index: None,
            current: None,
            folders: BTreeMap::new(),
            entries: Vec::new(),
            selected: None,
            listing_ready: false,
            trash: Vec::new(),
            preview: Preview::None,
            pdf,
            draft: None,
            editing_banner: String::new(),
            leases: BTreeSet::new(),
            page_active: true,
            user,
            template_preview: String::new(),
            start_error: String::new(),
            pending_roots: None,
        };
        state.update_template(pattern, month_format);
        if let Some(first) = first
            && let Err(error) = state.activate_root(first)
        {
            log_failure(&format!("Depo açılışı: {error:?}"));
            state.start_error = error.to_string();
        }
        if state.roots.is_empty() {
            state.start_error =
                "Depo kökü bulunamadı. Ayar dosyasına bir depo kökü ekleyin.".into();
        }
        state
    }

    fn update_template(&mut self, pattern: &str, month_format: MonthFormat) {
        let now = SystemClock.now();
        let schedule = ScheduleConfig::default();
        let bulletin = expected_bulletin(now, &schedule.week, &schedule.exceptions)
            .map_or_else(|| "Bülten".to_owned(), |slot| slot.bulletin.name.clone());
        let template = FolderTemplate::new(pattern, month_format);
        let (template_preview, start_error) = match template {
            Ok(template) => (
                repo::render(&template, now.date(), &bulletin, FolderKind::News)
                    .display()
                    .to_string(),
                String::new(),
            ),
            Err(error) => {
                log_failure(&format!("Klasör şablonu: {error:?}"));
                (String::new(), error.to_string())
            }
        };
        self.template_preview = template_preview;
        if !start_error.is_empty() {
            self.start_error = start_error;
        }
    }

    fn reload_roots(&mut self, roots: Vec<RepoRoot>) -> Result<(), Error> {
        let active = self.active_root().ok().map(|root| root.root.path.clone());
        let retained = active.and_then(|path| roots.iter().position(|root| root.path == path));
        if retained.is_none()
            && let Err(error) = self.leave_selection()
        {
            self.pending_roots = Some(roots);
            return Err(error);
        }
        if roots.iter().eq(self.roots.iter().map(|root| &root.root)) {
            self.pending_roots = None;
            return Ok(());
        }
        let mut previous = std::mem::take(&mut self.roots);
        let mut replacement = Vec::with_capacity(roots.len());
        let mut new = Vec::new();
        for root in roots {
            if let Some(index) = previous.iter().position(|item| item.root.path == root.path) {
                let mut cached = previous.swap_remove(index);
                cached.root = root;
                replacement.push(Some(cached));
            } else {
                new.push(root);
                replacement.push(None);
            }
        }
        let mut probed = probe_roots(new).into_iter();
        self.roots = replacement
            .into_iter()
            .filter_map(|cached| cached.or_else(|| probed.next()))
            .collect();
        self.pending_roots = None;
        if let Some(index) = retained {
            self.root_index = Some(index);
            return Ok(());
        }
        self.root_index = None;
        self.current = None;
        self.folders.clear();
        self.entries.clear();
        self.trash.clear();
        self.listing_ready = false;
        if let Some(index) = first_root(&self.roots) {
            self.activate_root(index)?;
        } else {
            self.start_error = "Depo kökü bulunamadı. Ayarlardan bir depo kökü ekleyin.".into();
        }
        Ok(())
    }

    fn apply_pending_roots(&mut self) -> Result<(), Error> {
        if let Some(roots) = self.pending_roots.take() {
            self.reload_roots(roots)?;
        }
        Ok(())
    }

    fn run(&mut self, command: Command) -> Result<(), Error> {
        match command {
            Command::SelectRoot(id) => {
                let index = self
                    .roots
                    .iter()
                    .position(|root| root.root.id == id)
                    .ok_or(Error::Invalid("Geçerli bir depo kökü seçin."))?;
                if self.root_index == Some(index) {
                    return if self.roots[index].problem.is_none() {
                        self.navigate(self.roots[index].root.path.clone())
                    } else {
                        Ok(())
                    };
                }
                self.leave_selection()?;
                self.activate_root(index)
            }
            Command::Toggle(path) => self.toggle(&path),
            Command::OpenFolder(path) => {
                let path = self.folder(Path::new(&path))?;
                self.navigate(path)
            }
            Command::SelectEntry(index) => self.select(index, false),
            Command::OpenEntry(index) => self.select(index, true),
            Command::Add(paths) => {
                if paths.iter().any(|path| !path.is_absolute()) {
                    return Err(Error::Invalid(
                        "Depoya eklemek için mutlak dosya veya klasör yolları seçin.",
                    ));
                }
                let result = repo::copy_into(&paths, self.current_dir()?).map(|_| ());
                self.after_mutation(result)
            }
            Command::NewFolder(name) => {
                let result = repo::create_folder(self.current_dir()?, &name).map(|_| ());
                self.after_mutation(result)
            }
            Command::Rename(index, name) => {
                let path = self.entry(index)?.path.clone();
                self.prepare_mutation(&path)?;
                let result = repo::rename(&path, &name).map(|new| {
                    self.invalidate_tree(&path);
                    if self.selected.as_ref() == Some(&path) {
                        self.selected = Some(new);
                    }
                });
                self.after_mutation(result)
            }
            Command::Delete(index) => {
                let path = self.entry(index)?.path.clone();
                self.prepare_mutation(&path)?;
                let result =
                    repo::move_to_trash(&self.active_root()?.root, &path, &self.user.trash_user())
                        .map(|_| {
                            self.invalidate_tree(&path);
                        });
                self.after_mutation(result)
            }
            Command::Restore(id) => {
                let item = self.trash_item(&id)?;
                let original = self.active_root()?.root.path.join(item.original_path());
                let result = repo::restore(item);
                let partial = matches!(&result, Ok(restored) if restored.partial);
                let result = result.map(|_| ());
                for (path, children) in &mut self.folders {
                    if original.starts_with(path) && Some(path) != self.current.as_ref() {
                        match repo::list_dir(path) {
                            Ok(entries) => *children = directories(entries),
                            Err(error) => {
                                log_failure(&format!("Depo ağacı yenilenemedi: {error:?}"))
                            }
                        }
                    }
                }
                let outcome = self.after_mutation(result);
                if outcome.is_ok() && partial {
                    return Err(Error::Invalid(PARTIAL_RESTORE));
                }
                outcome
            }
            Command::Purge(id) => {
                let result = repo::purge(self.trash_item(&id)?);
                self.after_mutation(result)
            }
            Command::OpenDefault(index) => {
                let entry = self.entry(index)?;
                open_with_default(&entry.path)?;
                Ok(())
            }
            Command::Convert(index) => {
                let path = self.entry(index)?.path.clone();
                let result = convert_doc_to_docx(&path, &path.with_extension("docx"));
                self.refresh_after(result.map_err(Into::into))
            }
            Command::Edit(index, text) => {
                self.draft_mut()?.edit(index, text)?;
                Ok(())
            }
            Command::Insert(index) => self.draft_mut()?.insert(index),
            Command::DeleteLine(index) => self.draft_mut()?.delete(index),
            Command::Save => {
                let Some(draft) = &self.draft else {
                    return Err(Error::Invalid("Kaydetmek için bir metin dosyası açın."));
                };
                // Düzenleyici açıkken bir klasör bağlantıyla değiştirilmiş olabilir.
                self.check_current()?;
                if let Err(error) = draft.save(&self.active_root()?.root, &self.user) {
                    return self.refresh_after(Err(error));
                }
                let released = self.finish_editor();
                self.refresh_after(released)?;
                self.preview_selected_document();
                self.apply_pending_roots()
            }
            Command::Discard => {
                self.finish_editor()?;
                self.preview_selected_document();
                self.apply_pending_roots()
            }
            Command::PdfStep(direction) => {
                if let (Some(path), Preview::Pdf { page, .. }) =
                    (self.selected.clone(), &self.preview)
                {
                    let requested = page.saturating_add(direction);
                    self.check_current()?;
                    self.preview = self.pdf.render(&path, requested)?;
                }
                Ok(())
            }
            Command::Retry => {
                let index = self
                    .root_index
                    .ok_or(Error::Invalid("Yeniden denemek için bir depo kökü seçin."))?;
                self.roots[index].probe();
                if self.roots[index].problem.is_some() {
                    self.listing_ready = false;
                    self.entries.clear();
                    self.trash.clear();
                    return Ok(());
                }
                self.refresh()
            }
            Command::Refresh => self.refresh(),
            Command::ListTrash => self.list_trash(),
            Command::Reveal(path) => self.reveal(&path),
            Command::ReloadSettings(settings) => {
                self.start_error.clear();
                self.update_template(&settings.folder_template, month_format(&settings));
                self.reload_roots(configured_roots(&settings))
            }
        }
    }

    fn active_root(&self) -> Result<&RootState, Error> {
        self.root_index
            .and_then(|index| self.roots.get(index))
            .ok_or(Error::Invalid("Bir depo kökü seçin."))
    }

    fn activate_root(&mut self, index: usize) -> Result<(), Error> {
        self.root_index = Some(index);
        self.current = Some(self.roots[index].root.path.clone());
        self.folders.clear();
        self.entries.clear();
        self.trash.clear();
        self.listing_ready = false;
        if self.roots[index].problem.is_none() {
            self.refresh()?;
        }
        Ok(())
    }

    fn current_dir(&self) -> Result<&Path, Error> {
        if !self.listing_ready {
            return Err(Error::Invalid("Önce erişilebilir bir depo klasörü seçin."));
        }
        self.check_current()
    }

    fn check_current(&self) -> Result<&Path, Error> {
        let path = self
            .current
            .as_deref()
            .ok_or(Error::Invalid("Bir depo klasörü seçin."))?;
        self.check_folder(path)?;
        Ok(path)
    }

    fn check_folder(&self, path: &Path) -> Result<(), Error> {
        let root = &self.active_root()?.root.path;
        let relative = path
            .strip_prefix(root)
            .map_err(|_| Error::Invalid("Klasör depo kökünün içinde olmalıdır."))?;
        let mut parent = root.clone();
        for component in relative.components() {
            let std::path::Component::Normal(name) = component else {
                return Err(Error::Invalid("Geçerli bir depo klasörü seçin."));
            };
            parent.push(name);
            if !checked_entry(&parent)?.is_dir() {
                return Err(Error::Invalid("Geçerli bir depo klasörü seçin."));
            }
        }
        Ok(())
    }

    fn entry(&self, index: i32) -> Result<&Entry, Error> {
        self.current_dir()?;
        let entry = usize::try_from(index)
            .ok()
            .and_then(|i| self.entries.get(i))
            .map(|(entry, _)| entry)
            .ok_or(Error::Invalid("İşlem için bir dosya veya klasör seçin."))?;
        if checked_entry(&entry.path)?.is_dir() != entry.is_dir {
            return Err(Error::Invalid(
                "Seçilen öğe değişti. Depo listesini yenileyin.",
            ));
        }
        Ok(entry)
    }

    fn trash_item(&self, id: &str) -> Result<&TrashItem, Error> {
        self.trash
            .iter()
            .find(|item| item.id() == id)
            .ok_or(Error::Invalid("Çöp kutusu öğesi artık bulunamadı."))
    }

    fn folder(&self, requested: &Path) -> Result<PathBuf, Error> {
        let current = self
            .current
            .as_ref()
            .ok_or(Error::Invalid("Bir depo klasörü seçin."))?;
        let root = &self.active_root()?.root.path;
        let ancestors = current
            .ancestors()
            .take_while(|path| path.starts_with(root.as_path()));
        let children = self
            .entries
            .iter()
            .filter(|(entry, _)| entry.is_dir)
            .map(|(entry, _)| entry.path.as_path());
        let cached = self.folders.values().flatten().map(PathBuf::as_path);
        ancestors
            .chain(children)
            .chain(cached)
            .find(|&path| path == requested)
            .map(Path::to_owned)
            .ok_or(Error::Invalid("Klasör artık depo listesinde bulunamadı."))
    }

    fn toggle(&mut self, path: &str) -> Result<(), Error> {
        let path = self.folder(Path::new(path))?;
        self.check_folder(&path)?;
        if self.folders.remove(&path).is_none() {
            self.folders
                .insert(path.clone(), directories(repo::list_dir(&path)?));
        }
        Ok(())
    }

    fn navigate(&mut self, path: PathBuf) -> Result<(), Error> {
        if self.current.as_ref() != Some(&path) {
            self.leave_selection()?;
            self.check_folder(&path)?;
            self.current = Some(path);
        }
        self.list_current()
    }

    fn select(&mut self, index: i32, open: bool) -> Result<(), Error> {
        let entry = self.entry(index)?.clone();
        if open && entry.is_dir {
            return self.navigate(entry.path);
        }
        let same = self.selected.as_ref() == Some(&entry.path);
        if !same {
            self.leave_selection()?;
            self.selected = Some(entry.path.clone());
        } else if self.draft.is_some() {
            return Ok(());
        }
        match entry.kind {
            FileKind::Docx | FileKind::Txt if open => {
                self.preview = Preview::None;
                self.draft = Some(Draft::load(entry.path)?);
                if self.page_active {
                    self.update_lock(false);
                }
            }
            FileKind::Docx | FileKind::Txt if !same || matches!(self.preview, Preview::None) => {
                self.apply_preview(preview::document(&entry.path, entry.kind));
            }
            FileKind::Pdf if !same || open => {
                let result = self.pdf.render(&entry.path, 1);
                self.apply_preview(result);
            }
            FileKind::Image if !same || open => self.apply_preview(preview::image(&entry.path)),
            FileKind::Other if !entry.is_dir => self.preview = Preview::Unsupported(String::new()),
            _ => {}
        }
        Ok(())
    }

    /// Düzenleyici kapandıktan sonra seçili `.docx` / `.txt` içeriğini yeniden okur.
    fn preview_selected_document(&mut self) {
        if self.draft.is_some() {
            return;
        }
        let selected = self.selected.as_ref().and_then(|path| {
            self.entries
                .iter()
                .map(|(entry, _)| entry)
                .find(|entry| {
                    &entry.path == path && matches!(entry.kind, FileKind::Docx | FileKind::Txt)
                })
                .map(|entry| (entry.path.clone(), entry.kind))
        });
        if let Some((path, kind)) = selected {
            self.apply_preview(preview::document(&path, kind));
        }
    }

    fn apply_preview(&mut self, result: Result<Preview, Error>) {
        self.preview = result.unwrap_or_else(|error| {
            log_failure(&format!("Depo önizlemesi: {error:?}"));
            Preview::Unsupported(error.to_string())
        });
    }

    fn draft_mut(&mut self) -> Result<&mut Draft, Error> {
        self.draft
            .as_mut()
            .ok_or(Error::Invalid("Önce bir metin dosyası açın."))
    }

    fn leave_selection(&mut self) -> Result<(), Error> {
        if self.draft.as_ref().is_some_and(Draft::changed) {
            return Err(Error::Invalid(
                "Başka bir öğeye geçmeden önce taslağı kaydedin veya Vazgeç'i seçin.",
            ));
        }
        self.finish_editor()?;
        self.preview = Preview::None;
        self.selected = None;
        Ok(())
    }

    fn finish_editor(&mut self) -> Result<(), Error> {
        let result = self.release_lock();
        self.draft = None;
        self.editing_banner.clear();
        result
    }

    fn prepare_mutation(&mut self, path: &Path) -> Result<(), Error> {
        if self.draft.as_ref().is_some_and(|draft| draft.path == path) {
            if self.draft.as_ref().is_some_and(Draft::changed) {
                return Err(Error::Invalid(
                    "Dosyayı değiştirmeden önce taslağı kaydedin veya Vazgeç'i seçin.",
                ));
            }
            self.finish_editor()?;
        }
        Ok(())
    }

    fn invalidate_tree(&mut self, entry: &Path) {
        self.folders.retain(|path, _| !path.starts_with(entry));
    }

    fn after_mutation(&mut self, result: Result<(), RepoError>) -> Result<(), Error> {
        self.refresh_after(result.map_err(Into::into))
    }

    fn refresh_after(&mut self, operation: Result<(), Error>) -> Result<(), Error> {
        let refresh = self.refresh();
        if let (Err(_), Err(refresh)) = (&operation, &refresh) {
            log_failure(&format!("Depo listesini yenileme: {refresh:?}"));
        }
        operation.and(refresh)
    }

    fn refresh(&mut self) -> Result<(), Error> {
        let entries = self.list_current();
        let trash = self.list_trash();
        if let (Err(_), Err(error)) = (&entries, &trash) {
            log_failure(&format!("Çöp kutusu listeleme: {error:?}"));
        }
        entries.and(trash)
    }

    fn list_current(&mut self) -> Result<(), Error> {
        self.listing_ready = false;
        let entries = self
            .check_current()
            .and_then(|path| repo::list_dir(path).map_err(Into::into));
        let entries = match entries {
            Ok(entries) => entries,
            Err(error) => {
                self.entries.clear();
                return Err(error);
            }
        };
        let folder = self
            .current
            .as_ref()
            .ok_or(Error::Invalid("Bir depo klasörü seçin."))?;
        self.folders
            .insert(folder.clone(), directories(entries.iter().cloned()));
        let now = SystemClock.now();
        let mut failures = 0;
        let mut first_error = None;
        self.entries = entries
            .into_iter()
            .map(|entry| {
                let editing = if entry.is_dir {
                    String::new()
                } else {
                    match lock::editing_status(&entry.path, now) {
                        Ok(status) => view::editing_label(status, &self.user),
                        Err(error) => {
                            failures += 1;
                            first_error.get_or_insert(error);
                            String::new()
                        }
                    }
                };
                (entry, editing)
            })
            .collect();
        if let Some(error) = first_error {
            log_failure(&format!(
                "{failures} depo öğesinin düzenleme bilgisi okunamadı. İlk hata: {error:?}"
            ));
        }
        if self.draft.is_none()
            && !self
                .entries
                .iter()
                .any(|(entry, _)| Some(&entry.path) == self.selected.as_ref())
        {
            self.selected = None;
            self.preview = Preview::None;
        }
        self.listing_ready = true;
        Ok(())
    }

    fn list_trash(&mut self) -> Result<(), Error> {
        let result = repo::list_trash(&self.active_root()?.root);
        match result {
            Ok(trash) => {
                self.trash = trash;
                Ok(())
            }
            Err(error) => {
                self.trash.clear();
                Err(error.into())
            }
        }
    }

    fn reveal(&mut self, path: &Path) -> Result<(), Error> {
        let outside = Error::Invalid("Dosya hiçbir depo kökünün içinde değil.");
        let index = self
            .roots
            .iter()
            .enumerate()
            .filter(|(_, root)| path.starts_with(&root.root.path))
            .max_by_key(|(_, root)| root.root.path.components().count())
            .map(|(index, _)| index)
            .ok_or(outside)?;
        if self.roots[index].problem.is_some() {
            self.roots[index].probe();
            if self.roots[index].problem.is_some() {
                return Err(Error::Invalid(
                    "Dosyanın bulunduğu depo köküne şu an erişilemiyor. Yeniden deneyin.",
                ));
            }
        }
        let folder = path
            .parent()
            .ok_or(Error::Invalid("Dosyanın klasörü bulunamadı."))?
            .to_owned();
        if self.root_index != Some(index) {
            self.leave_selection()?;
            self.activate_root(index)?;
        }
        self.check_folder(&folder)?;
        let root = self.roots[index].root.path.clone();
        let mut chain: Vec<PathBuf> = folder
            .ancestors()
            .take_while(|ancestor| ancestor.starts_with(&root))
            .map(Path::to_owned)
            .collect();
        chain.reverse();
        for ancestor in chain {
            if let std::collections::btree_map::Entry::Vacant(slot) = self.folders.entry(ancestor) {
                let children = directories(repo::list_dir(slot.key())?);
                slot.insert(children);
            }
        }
        self.navigate(folder)?;
        let row = self
            .entries
            .iter()
            .position(|(entry, _)| entry.path == path)
            .ok_or(Error::Invalid(
                "Dosya artık depoda bulunamadı. Arama indeksini yenileyin.",
            ))?;
        self.select(crate::ranking_view::slint_index(row), false)
    }

    fn change_page(&mut self, active: bool) -> Result<(), Error> {
        if active != self.page_active {
            self.page_active = active;
            if active {
                self.update_lock(false);
            } else {
                self.release_lock()?;
            }
        }
        Ok(())
    }

    fn update_lock(&mut self, refresh: bool) {
        let Some(draft) = &self.draft else { return };
        let path = &draft.path;
        let now = SystemClock.now();
        if refresh && !self.page_active {
            return;
        }
        let word = lock::word_owner(path);
        let result = if refresh {
            lock::refresh(path, &self.user.name, &self.user.machine, now)
        } else {
            lock::acquire(path, &self.user.name, &self.user.machine, now)
        };
        self.editing_banner = match result {
            Ok(LockOutcome::HeldBy(info)) => {
                self.leases.remove(path);
                view::editing_label(EditingStatus::App(info), &self.user)
            }
            Ok(LockOutcome::Acquired | LockOutcome::Stale(_)) => {
                self.leases.insert(path.clone());
                word.map_or_else(String::new, |owner| {
                    view::editing_label(EditingStatus::Word(owner), &self.user)
                })
            }
            Err(error) => {
                log_failure(&format!("Depo düzenleme kilidi: {error:?}"));
                "Düzenleme bilgisi güncellenemedi. Düzenlemeye devam edebilirsiniz.".into()
            }
        };
    }

    fn release_lock(&mut self) -> Result<(), Error> {
        if let Some(draft) = &self.draft
            && self.leases.contains(&draft.path)
        {
            lock::release(&draft.path, &self.user.name, &self.user.machine)?;
            self.leases.remove(&draft.path);
        }
        Ok(())
    }

    fn shutdown(&mut self) {
        for path in std::mem::take(&mut self.leases) {
            if let Err(error) = lock::release(&path, &self.user.name, &self.user.machine) {
                log_failure(&format!("Çıkışta depo kilidi bırakılamadı: {error:?}"));
            }
        }
    }
}

fn directories(entries: impl IntoIterator<Item = Entry>) -> Vec<PathBuf> {
    entries
        .into_iter()
        .filter(|entry| entry.is_dir)
        .map(|entry| entry.path)
        .collect()
}

fn month_format(settings: &Settings) -> MonthFormat {
    if settings.month_names {
        MonthFormat::TurkishName
    } else {
        MonthFormat::Number
    }
}

pub(crate) fn configured_roots(settings: &Settings) -> Vec<RepoRoot> {
    settings
        .repo_roots
        .iter()
        .enumerate()
        .map(|(index, item)| RepoRoot {
            id: index.to_string(),
            label: item.label.clone(),
            path: item.path.clone(),
            kind: if kaje_platform::is_unc(&item.path) {
                RepoRootKind::Network
            } else {
                RepoRootKind::Local
            },
        })
        .collect()
}

fn first_root(roots: &[RootState]) -> Option<usize> {
    roots
        .iter()
        .position(|root| root.problem.is_none())
        .or_else(|| (!roots.is_empty()).then_some(0))
}

fn probe_roots(roots: Vec<RepoRoot>) -> Vec<RootState> {
    let mut roots: Vec<_> = roots
        .into_iter()
        .map(|root| RootState {
            root,
            problem: Some("Depo kökü yoklanamadı. Yeniden deneyin.".into()),
        })
        .collect();
    // Bir UNC yoklamasının zaman aşımı diğer kökleri geciktirmesin.
    for batch in roots.chunks_mut(8) {
        std::thread::scope(|scope| {
            for root in batch {
                if let Err(error) = std::thread::Builder::new().spawn_scoped(scope, || root.probe())
                {
                    log_failure(&format!("Depo yoklaması başlatılamadı: {error:?}"));
                }
            }
        });
    }
    roots
}
