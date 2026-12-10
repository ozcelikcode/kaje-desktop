#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::{cell::Cell, process::ExitCode, rc::Rc};

use kaje_core::schedule::{Clock, SystemClock};

use kaje_platform::{ConfigStore, Loaded, Settings};

use slint::ComponentHandle;

slint::include_modules!();

mod actions;
mod automation;
mod home;
mod info;
mod ranking_view;
mod repo;
mod schedule_view;
mod search;
mod settings;
mod state;

#[cfg(test)]
mod tests;

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let started_at = SystemClock.now();
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()?;
    let window = AppWindow::new()?;
    info::bind(&window);
    let (store, loaded_settings, loaded_plan) = match ConfigStore::open_default() {
        Ok(store) => {
            let settings = store.load_settings();
            let plan = store.load_schedule();
            (Some(Rc::new(store)), settings, plan)
        }
        Err(error) => (
            None,
            Loaded {
                value: Settings::default(),
                warning: Some(format!(
                    "Ayarlar okunamadı: {error}. Varsayılan ayarlar kullanılıyor."
                )),
            },
            Loaded {
                value: Default::default(),
                warning: Some(format!(
                    "Bülten planı okunamadı: {error}. Varsayılan bülten planı kullanılıyor."
                )),
            },
        ),
    };
    let notices = loaded_settings
        .warning
        .iter()
        .cloned()
        .chain(loaded_plan.warning)
        .map(actions::config_notice)
        .collect();
    let ranking = Rc::new(actions::bind(
        &window,
        loaded_settings.value.clone(),
        loaded_plan.value,
        notices,
    )?);
    let repository = Rc::new(repo::bind(&window, loaded_settings.value.clone())?);
    let search = Rc::new(search::bind(
        &window,
        &loaded_settings.value,
        repository.revealer(),
    )?);
    let preferences = bind_configuration_views(
        &window,
        store,
        loaded_settings,
        ranking.clone(),
        repository,
        search,
    );
    let _home_timer = home::bind(&window, ranking, preferences, started_at);
    window.run()?;
    Ok(())
}

fn bind_configuration_views(
    window: &AppWindow,
    store: Option<Rc<ConfigStore>>,
    settings: Loaded<Settings>,
    ranking: Rc<actions::Binding>,
    repository: Rc<repo::Binding>,
    search: Rc<search::Binding>,
) -> Rc<Cell<home::NotificationSettings>> {
    let preferences = Rc::new(Cell::new(home::NotificationSettings::from(&settings.value)));
    let runtime_preferences = preferences.clone();
    // Depo'daki dosya değişiklikleri KJ Arama indeksini yeniler (029).
    repository.on_files_changed(search.rescan_requester());
    let settings_ranking = ranking.clone();
    let preview_schedule = ranking.clone();
    settings::bind(
        window,
        store.clone(),
        settings.value,
        settings.warning,
        move || preview_schedule.schedule(),
        move |window, old, new| {
            runtime_preferences.set(home::NotificationSettings::from(new));
            if old.repo_roots != new.repo_roots
                || old.folder_template != new.folder_template
                || old.month_names != new.month_names
            {
                repo::reload_settings(&repository, window, new.clone());
            }
            if old != new {
                settings_ranking.reload_settings(window, new.clone());
            }
            if old.repo_roots != new.repo_roots
                || old.search_rescan_minutes != new.search_rescan_minutes
            {
                search::reload_settings(&search, window, new);
            }
        },
    );
    schedule_view::bind(window, store, ranking.schedule(), move |window, plan| {
        ranking.reload_schedule(window, plan);
    });
    preferences
}

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("Kaje Desktop penceresi çalıştırılamadı: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
