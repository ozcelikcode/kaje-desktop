use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

use kaje_core::{
    repo::{FolderKind, FolderTemplate, MonthFormat, RepoError, render},
    schedule::{Clock, ScheduleConfig, SystemClock, day_bulletins},
};
use kaje_platform::{
    ConfigStore, PlatformError, RepoRootSetting, Settings, SettingsError, TagCaseSetting,
    ThemeSetting, is_unc, open_with_default,
};
use rfd::FileDialog;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use thiserror::Error;

use crate::{
    AppWindow, RepoRootRow,
    actions::{log_failure, parented_dialog, show_notice},
    ranking_view::{model, slint_index},
    state::Notice,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Draft {
    pub(super) settings: Settings,
    pub(super) rescan: String,
    pub(super) auto_lead: String,
}

impl From<&Settings> for Draft {
    fn from(saved: &Settings) -> Self {
        Self {
            settings: saved.clone(),
            rescan: saved.search_rescan_minutes.to_string(),
            auto_lead: saved.auto_lead_minutes.to_string(),
        }
    }
}

pub(super) struct Validation {
    pub(super) template: Result<FolderTemplate, RepoError>,
    pub(super) output: String,
    pub(super) rescan: Result<u32, SettingsError>,
    pub(super) auto_lead: Result<u32, SettingsError>,
}

impl Draft {
    pub(super) fn validate(&self) -> Validation {
        let month_format = if self.settings.month_names {
            MonthFormat::TurkishName
        } else {
            MonthFormat::Number
        };
        Validation {
            template: FolderTemplate::new(&self.settings.folder_template, month_format),
            output: self
                .settings
                .output_path
                .as_deref()
                .map_or_else(String::new, |path| {
                    if Settings::valid_output_path(path) {
                        String::new()
                    } else {
                        "Dosya adı içeren mutlak bir XML yolu girin.".into()
                    }
                }),
            rescan: self
                .rescan
                .trim()
                .parse()
                .ok()
                .filter(|&minutes| Settings::valid_rescan_minutes(minutes))
                .ok_or(SettingsError::SearchRescanMinutes),
            auto_lead: self
                .auto_lead
                .trim()
                .parse()
                .ok()
                .filter(|&minutes| Settings::valid_auto_lead_minutes(minutes))
                .ok_or(SettingsError::AutoLeadMinutes),
        }
    }

    fn validated_settings(&self) -> Result<Settings, Error> {
        let validation = self.validate();
        validation.template?;
        if !validation.output.is_empty() {
            return Err(SettingsError::OutputPath.into());
        }
        let mut settings = self.settings.clone();
        settings.search_rescan_minutes = validation.rescan?;
        settings.auto_lead_minutes = validation.auto_lead?;
        settings.validate()?;
        Ok(settings)
    }
}

#[derive(Debug, Error)]
enum Error {
    #[error("Yapılandırma klasörü bulunamadı.")]
    ConfigDirectory,
    #[error("Dosya işlemi tamamlanamadı: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Open(#[from] PlatformError),
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Template(#[from] RepoError),
}

fn theme_index(theme: ThemeSetting) -> i32 {
    match theme {
        ThemeSetting::System => 0,
        ThemeSetting::Light => 1,
        ThemeSetting::Dark => 2,
    }
}

struct Editor<S, P> {
    store: Option<Rc<ConfigStore>>,
    saved: RefCell<Settings>,
    draft: RefCell<Draft>,
    rows: Rc<VecModel<RepoRootRow>>,
    saved_settings: S,
    schedule: P,
}

impl<S, P> Editor<S, P>
where
    S: Fn(&AppWindow, &Settings, &Settings),
    P: Fn() -> ScheduleConfig,
{
    fn render(&self, window: &AppWindow) {
        let draft = self.draft.borrow();
        let validation = draft.validate();
        let preview = validation.template.as_ref().map_or_else(
            |_| String::new(),
            |template| {
                let today = SystemClock.now().date();
                let schedule = (self.schedule)();
                let bulletins = day_bulletins(today, &schedule.week, &schedule.exceptions);
                let name = bulletins.first().map_or("Bülten", |row| row.name.as_str());
                render(template, today, name, FolderKind::Kj)
                    .display()
                    .to_string()
            },
        );
        window.set_settings_template_preview(preview.into());
        window.set_template_error(error_text(&validation.template).into());
        window.set_xml_output_error(validation.output.into());
        window.set_rescan_error(error_text(&validation.rescan).into());
        window.set_auto_lead_error(error_text(&validation.auto_lead).into());
        window.set_settings_dirty(*draft != Draft::from(&*self.saved.borrow()));
        window.set_auto_root_choices(model(
            draft
                .settings
                .repo_roots
                .iter()
                .map(|root| root.label.as_str().into())
                .collect(),
        ));
        window.set_auto_root_index(draft.settings.auto_source_index().map_or(-1, slint_index));

        let roots = &draft.settings.repo_roots;
        while self.rows.row_count() > roots.len() {
            self.rows.remove(self.rows.row_count() - 1);
        }
        for (index, root) in roots.iter().enumerate() {
            let row = RepoRootRow {
                label: root.label.as_str().into(),
                path: root.path.to_string_lossy().as_ref().into(),
                network: is_unc(&root.path),
                error: if root.valid() {
                    "".into()
                } else {
                    "Bir etiket ve mutlak klasör yolu girin.".into()
                },
            };
            match self.rows.row_data(index) {
                Some(previous) if previous != row => self.rows.set_row_data(index, row),
                None => self.rows.push(row),
                _ => {}
            }
        }
    }

    fn read_fields(&self, window: &AppWindow) {
        let mut draft = self.draft.borrow_mut();
        let path = window.get_xml_output_path();
        let original = draft
            .settings
            .output_path
            .as_deref()
            .map(Path::to_string_lossy);
        if original.as_deref().unwrap_or_default() != path.as_str() {
            draft.settings.output_path =
                (!path.trim().is_empty()).then(|| PathBuf::from(path.as_str()));
        }
        draft.settings.folder_template = window.get_folder_template().into();
        draft.settings.month_names = window.get_month_names();
        draft.settings.type_ = window.get_xml_type().into();
        draft.settings.tag_case = if window.get_tag_uppercase() {
            TagCaseSetting::Upper
        } else {
            TagCaseSetting::Lower
        };
        draft.settings.theme = match window.get_theme_index() {
            1 => ThemeSetting::Light,
            2 => ThemeSetting::Dark,
            _ => ThemeSetting::System,
        };
        draft.rescan = window.get_rescan_minutes().into();
        draft.auto_lead = window.get_auto_lead_minutes().into();
        let index = usize::try_from(window.get_auto_root_index()).ok();
        if index != draft.settings.auto_source_index() {
            draft.settings.auto_source_root = index
                .and_then(|index| draft.settings.repo_roots.get(index))
                .map(|root| root.label.clone());
        }
    }

    fn restore_notifications(&self, window: &AppWindow, settings: &Settings) {
        window.set_bulletin_notify_enabled(settings.bulletin_notify_enabled);
        window.set_bulletin_notify_minutes(
            i32::try_from(settings.bulletin_notify_minutes).unwrap_or(i32::MAX),
        );
    }

    fn save_notifications(
        &self,
        window: &AppWindow,
        enabled: bool,
        minutes: u32,
    ) -> Result<(), Error> {
        let mut candidate = self.saved.borrow().clone();
        candidate.bulletin_notify_enabled = enabled;
        candidate.bulletin_notify_minutes = minutes;
        if candidate != *self.saved.borrow() {
            self.store()?.save_settings(&candidate)?;
            let previous = self.saved.replace(candidate.clone());
            let mut draft = self.draft.borrow_mut();
            draft.settings.bulletin_notify_enabled = enabled;
            draft.settings.bulletin_notify_minutes = minutes;
            drop(draft);
            (self.saved_settings)(window, &previous, &candidate);
        }
        Ok(())
    }

    fn restore(&self, window: &AppWindow) {
        let draft = Draft::from(&*self.saved.borrow());
        window.set_folder_template(draft.settings.folder_template.as_str().into());
        window.set_month_names(draft.settings.month_names);
        window.set_xml_output_path(
            draft
                .settings
                .output_path
                .as_deref()
                .map_or_else(Default::default, |path| {
                    path.to_string_lossy().as_ref().into()
                }),
        );
        window.set_xml_type(draft.settings.type_.as_str().into());
        window.set_tag_uppercase(draft.settings.tag_case == TagCaseSetting::Upper);
        window.set_theme_index(theme_index(draft.settings.theme));
        window.set_rescan_minutes(draft.rescan.as_str().into());
        window.set_auto_lead_minutes(draft.auto_lead.as_str().into());
        window.set_auto_resort(draft.settings.auto_resort);
        window.set_auto_schedule(draft.settings.auto_schedule_enabled);
        self.restore_notifications(window, &draft.settings);
        self.draft.replace(draft);
        self.render(window);
    }

    fn store(&self) -> Result<&ConfigStore, Error> {
        self.store.as_deref().ok_or(Error::ConfigDirectory)
    }

    fn save(&self, window: &AppWindow) -> Result<(), Error> {
        self.read_fields(window);
        self.render(window);
        let candidate = self.draft.borrow().validated_settings()?;
        self.store()?.save_settings(&candidate)?;
        let previous = self.saved.replace(candidate.clone());
        window.set_saved_theme_index(theme_index(candidate.theme));
        window.set_dark(window.get_effective_dark());
        self.restore(window);
        (self.saved_settings)(window, &previous, &candidate);
        saved_status(window);
        Ok(())
    }

    fn save_sidebar_theme(&self, window: &AppWindow, dark: bool) -> Result<(), Error> {
        let mut candidate = self.saved.borrow().clone();
        candidate.theme = if dark {
            ThemeSetting::Dark
        } else {
            ThemeSetting::Light
        };
        let result = self
            .store()
            .and_then(|store| Ok(store.save_settings(&candidate)?));
        if result.is_ok() {
            window.set_saved_theme_index(theme_index(candidate.theme));
            window.set_theme_index(theme_index(candidate.theme));
            self.saved.replace(candidate.clone());
            self.draft.borrow_mut().settings.theme = candidate.theme;
            self.render(window);
            saved_status(window);
        } else {
            window.set_dark(window.get_effective_dark());
        }
        result
    }

    fn save_automation_toggle(
        &self,
        window: &AppWindow,
        field: AutoToggle,
        enabled: bool,
    ) -> Result<(), Error> {
        let mut candidate = self.saved.borrow().clone();
        match field {
            AutoToggle::Resort => candidate.auto_resort = enabled,
            AutoToggle::Schedule => candidate.auto_schedule_enabled = enabled,
        }
        if candidate != *self.saved.borrow() {
            self.store()?.save_settings(&candidate)?;
            let previous = self.saved.replace(candidate.clone());
            let mut draft = self.draft.borrow_mut();
            draft.settings.auto_resort = candidate.auto_resort;
            draft.settings.auto_schedule_enabled = candidate.auto_schedule_enabled;
            drop(draft);
            (self.saved_settings)(window, &previous, &candidate);
        }
        Ok(())
    }

    fn edit_root(&self, window: &AppWindow, index: i32, edit: impl FnOnce(&mut RepoRootSetting)) {
        self.read_fields(window);
        let mut draft = self.draft.borrow_mut();
        if let Ok(index) = usize::try_from(index) {
            let selected = draft.settings.auto_source_root.is_some()
                && draft.settings.auto_source_index() == Some(index);
            if let Some(root) = draft.settings.repo_roots.get_mut(index) {
                edit(root);
                if selected {
                    draft.settings.auto_source_root = Some(root.label.clone());
                }
            }
        }
        drop(draft);
        clear_status(window);
        self.render(window);
    }
}

#[derive(Clone, Copy)]
enum AutoToggle {
    Resort,
    Schedule,
}

fn error_text<T, E: ToString>(result: &Result<T, E>) -> String {
    result
        .as_ref()
        .err()
        .map_or_else(String::new, ToString::to_string)
}

fn clear_status(window: &AppWindow) {
    window.set_settings_status_danger(false);
    window.set_settings_status_text("".into());
}

fn saved_status(window: &AppWindow) {
    window.set_settings_status_danger(false);
    window.set_settings_status_text(
        format!("Kaydedildi {}", SystemClock.now().format("%H:%M")).into(),
    );
}

fn show_error(window: &AppWindow, error: Error) {
    log_failure(&format!("Ayarlar: {error:?}"));
    window.set_settings_status_danger(true);
    window.set_settings_status_text(error.to_string().into());
}

pub(crate) fn bind(
    window: &AppWindow,
    store: Option<Rc<ConfigStore>>,
    saved: Settings,
    warning: Option<String>,
    schedule: impl Fn() -> ScheduleConfig + 'static,
    saved_settings: impl Fn(&AppWindow, &Settings, &Settings) + 'static,
) {
    let rows = Rc::new(VecModel::default());
    window.set_repo_roots(ModelRc::from(rows.clone()));
    let editor = Rc::new(Editor {
        store,
        draft: RefCell::new(Draft::from(&saved)),
        saved: RefCell::new(saved),
        rows,
        saved_settings,
        schedule,
    });
    window.set_config_warning(warning.unwrap_or_default().into());
    window.set_saved_theme_index(theme_index(editor.saved.borrow().theme));
    window.set_dark(window.get_effective_dark());
    editor.restore(window);

    macro_rules! on {
        ($callback:ident, |$editor:ident, $window:ident $(, $arg:ident)*| $body:block) => {{
            let $editor = editor.clone();
            let weak = window.as_weak();
            window.$callback(move |$($arg),*| {
                if let Some($window) = weak.upgrade() $body
            });
        }};
    }

    on!(on_settings_page_opened, |editor, window| {
        editor.restore(&window);
    });
    let toggle = |field| {
        let editor = editor.clone();
        let weak = window.as_weak();
        move |enabled| {
            if let Some(window) = weak.upgrade() {
                if let Err(error) = editor.save_automation_toggle(&window, field, enabled) {
                    show_notice(
                        &window,
                        Notice::danger(format!("Otomatik sıralama ayarı kaydedilemedi. {error}")),
                    );
                }
                let saved = editor.saved.borrow();
                window.set_auto_resort(saved.auto_resort);
                window.set_auto_schedule(saved.auto_schedule_enabled);
            }
        }
    };
    window.on_auto_resort_toggled(toggle(AutoToggle::Resort));
    window.on_auto_schedule_toggled(toggle(AutoToggle::Schedule));

    on!(
        on_bulletin_notify_changed,
        |editor, window, enabled, minutes| {
            match u32::try_from(minutes) {
                Ok(minutes) => {
                    if let Err(error) = editor.save_notifications(&window, enabled, minutes) {
                        show_error(&window, error);
                    }
                }
                Err(_) => {
                    let message =
                        "Bülten bildirimi için sıfır veya daha büyük bir dakika değeri girin.";
                    window.set_settings_status_text(message.into());
                    window.set_settings_status_danger(true);
                }
            }
            editor.restore_notifications(&window, &editor.saved.borrow());
        }
    );

    on!(on_template_edited, |editor, window| {
        editor.read_fields(&window);
        clear_status(&window);
        editor.render(&window);
    });
    on!(on_save_settings, |editor, window| {
        if let Err(error) = editor.save(&window) {
            show_error(&window, error);
        }
    });
    on!(on_discard_settings, |editor, window| {
        clear_status(&window);
        editor.restore(&window);
    });
    on!(on_sidebar_theme_changed, |editor, window, dark| {
        if let Err(error) = editor.save_sidebar_theme(&window, dark) {
            show_error(&window, error);
        }
    });
    on!(on_edit_repo_root_label, |editor, window, index, text| {
        editor.edit_root(&window, index, |root| root.label = text.into());
    });
    on!(on_edit_repo_root_path, |editor, window, index, text| {
        editor.edit_root(&window, index, |root| {
            root.path = PathBuf::from(text.as_str())
        });
    });
    on!(on_remove_repo_root, |editor, window, index| {
        editor.read_fields(&window);
        let mut draft = editor.draft.borrow_mut();
        if let Ok(index) = usize::try_from(index)
            && index < draft.settings.repo_roots.len()
        {
            if draft.settings.auto_source_index() == Some(index) {
                draft.settings.auto_source_root = None;
            }
            draft.settings.repo_roots.remove(index);
            editor.rows.remove(index);
        }
        drop(draft);
        clear_status(&window);
        editor.render(&window);
    });
    on!(on_add_repo_root, |editor, window| {
        if let Some(path) =
            parented_dialog(&window, FileDialog::new().set_title("Depo klasörü seçin"))
                .pick_folder()
        {
            let label = path
                .file_name()
                .map_or_else(|| "Depo".into(), |name| name.to_string_lossy().into_owned());
            editor
                .draft
                .borrow_mut()
                .settings
                .repo_roots
                .push(RepoRootSetting { label, path });
            clear_status(&window);
            editor.render(&window);
        }
    });
    on!(on_add_network_root, |editor, window| {
        editor
            .draft
            .borrow_mut()
            .settings
            .repo_roots
            .push(RepoRootSetting {
                label: "Ağ Deposu".into(),
                path: PathBuf::new(),
            });
        clear_status(&window);
        editor.render(&window);
    });
    on!(on_browse_repo_root, |editor, window, index| {
        if let Some(path) =
            parented_dialog(&window, FileDialog::new().set_title("Depo klasörü seçin"))
                .pick_folder()
        {
            editor.edit_root(&window, index, |root| root.path = path);
        }
    });
    on!(on_browse_xml_output, |editor, window| {
        let dialog = FileDialog::new()
            .set_title("XML çıktı dosyasını seçin")
            .add_filter("XML", &["xml"])
            .set_file_name("cikti.xml");
        if let Some(path) = parented_dialog(&window, dialog).save_file() {
            window.set_xml_output_path(path.to_string_lossy().as_ref().into());
            editor.draft.borrow_mut().settings.output_path = Some(path);
            clear_status(&window);
            editor.render(&window);
        }
    });
    on!(on_open_config_folder, |editor, window| {
        let open = || -> Result<(), Error> {
            let path = editor.store()?.dir();
            fs::create_dir_all(path)?;
            Ok(open_with_default(path)?)
        };
        if let Err(error) = open() {
            show_error(&window, error);
        }
    });
}
