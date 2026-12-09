mod draft;

use std::{cell::RefCell, rc::Rc};

use chrono::Datelike;
use kaje_core::schedule::{Clock, ScheduleConfig, SystemClock};
use kaje_platform::{ConfigError, ConfigStore};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use thiserror::Error;

use crate::{
    AppWindow, BulletinRow, ExceptionChangeRow, ExceptionRow, actions::log_failure,
    ranking_view::model,
};
pub(crate) use draft::Draft;
use draft::{ChangeDraft, DATE_FORMAT, DAYS};
#[cfg(test)]
pub(crate) use draft::{parse_date, parse_time};

#[derive(Debug, Error)]
enum Error {
    #[error("Yapılandırma klasörü bulunamadı.")]
    ConfigDirectory,
    #[error(transparent)]
    Save(#[from] ConfigError),
}

struct ExceptionModels {
    changes: Rc<VecModel<ExceptionChangeRow>>,
    choices: Rc<VecModel<SharedString>>,
}

impl Default for ExceptionModels {
    fn default() -> Self {
        Self {
            changes: Rc::new(VecModel::default()),
            choices: Rc::new(VecModel::default()),
        }
    }
}

struct Editor<S> {
    store: Option<Rc<ConfigStore>>,
    saved: RefCell<Draft>,
    draft: RefCell<Draft>,
    bulletins: Rc<VecModel<BulletinRow>>,
    exceptions: Rc<VecModel<ExceptionRow>>,
    exception_choices: Rc<VecModel<ModelRc<SharedString>>>,
    exception_models: RefCell<Vec<ExceptionModels>>,
    saved_plan: S,
}

fn sync_rows<T: Clone + PartialEq + 'static>(
    model: &VecModel<T>,
    rows: impl IntoIterator<Item = T>,
) {
    let mut count = 0;
    for row in rows {
        match model.row_data(count) {
            Some(previous) if previous != row => model.set_row_data(count, row),
            None => model.push(row),
            _ => {}
        }
        count += 1;
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

impl<S: Fn(&AppWindow, ScheduleConfig)> Editor<S> {
    fn render(&self, window: &AppWindow) {
        let draft = self.draft.borrow();
        let validation = draft.validate();
        let active_day = window.get_active_day().clamp(0, 6) as usize;
        let visible = draft.day(active_day);
        window.set_bulletin_choices(model(
            visible.iter().map(|row| row.name.as_str().into()).collect(),
        ));
        sync_rows(
            &self.bulletins,
            visible.iter().enumerate().map(|(index, row)| BulletinRow {
                id: row.id.0.as_str().into(),
                name: row.name.as_str().into(),
                start: row.times.start.text.as_str().into(),
                end: row.times.end.text.as_str().into(),
                aliases: row.aliases.as_str().into(),
                error: validation.day_errors(active_day, index).into(),
            }),
        );
        let mut exception_models = self.exception_models.borrow_mut();
        exception_models.resize_with(draft.exceptions.len(), ExceptionModels::default);
        sync_rows(
            &self.exception_choices,
            exception_models
                .iter()
                .map(|row| ModelRc::from(row.choices.clone())),
        );
        sync_rows(
            &self.exceptions,
            draft
                .exceptions
                .iter()
                .enumerate()
                .map(|(index, exception)| {
                    let choices = draft.choices(index);
                    let models = &exception_models[index];
                    sync_rows(
                        &models.choices,
                        choices.iter().map(|(_, label)| label.as_str().into()),
                    );
                    sync_rows(
                        &models.changes,
                        exception.changes.iter().enumerate().map(|(row, change)| {
                            let name = || {
                                choices
                                    .iter()
                                    .find(|(id, _)| id == change.id())
                                    .map_or(change.id().0.as_str(), |(_, label)| label.as_str())
                                    .into()
                            };
                            let mut rendered = match change {
                                ChangeDraft::Add(bulletin) => ExceptionChangeRow {
                                    kind: "add".into(),
                                    name: bulletin.name.as_str().into(),
                                    start: bulletin.times.start.text.as_str().into(),
                                    end: bulletin.times.end.text.as_str().into(),
                                    ..Default::default()
                                },
                                ChangeDraft::Remove(_) => ExceptionChangeRow {
                                    kind: "remove".into(),
                                    name: name(),
                                    ..Default::default()
                                },
                                ChangeDraft::Reschedule(_, times) => ExceptionChangeRow {
                                    kind: "reschedule".into(),
                                    name: name(),
                                    start: times.start.text.as_str().into(),
                                    end: times.end.text.as_str().into(),
                                    ..Default::default()
                                },
                            };
                            rendered.bulletin_id = change.id().0.as_str().into();
                            rendered.error = validation
                                .changes
                                .get(&(index, row))
                                .map_or("", String::as_str)
                                .into();
                            rendered
                        }),
                    );
                    ExceptionRow {
                        date: exception.date.format(DATE_FORMAT).to_string().into(),
                        weekday_label: DAYS
                            [exception.date.weekday().num_days_from_monday() as usize]
                            .into(),
                        changes: ModelRc::from(models.changes.clone()),
                        error: validation
                            .exceptions
                            .get(&index)
                            .map_or("", String::as_str)
                            .into(),
                    }
                }),
        );
        window.set_schedule_dirty(*draft != *self.saved.borrow());
        let errors =
            validation.count + usize::from(!window.get_schedule_new_exception_error().is_empty());
        window.set_plan_error(if errors == 0 {
            "".into()
        } else {
            format!("Kaydetmeden önce bülten planındaki {errors} hatayı düzeltin.").into()
        });
    }

    fn change(&self, window: &AppWindow, edit: impl FnOnce(&mut Draft)) {
        edit(&mut self.draft.borrow_mut());
        window.set_schedule_status_text("".into());
        window.set_schedule_status_danger(false);
        self.render(window);
    }

    fn save(&self, window: &AppWindow) -> Result<(), Error> {
        self.render(window);
        if !window.get_schedule_new_exception_error().is_empty() {
            return Ok(());
        }
        let Some(plan) = self.draft.borrow().validate().plan else {
            return Ok(());
        };
        self.store
            .as_deref()
            .ok_or(Error::ConfigDirectory)?
            .save_schedule(&plan)?;
        let draft = Draft::from(&plan);
        self.saved.replace(draft.clone());
        self.draft.replace(draft);
        (self.saved_plan)(window, plan);
        self.render(window);
        window.set_schedule_status_danger(false);
        window.set_schedule_status_text(
            format!("Kaydedildi {}", SystemClock.now().format("%H:%M")).into(),
        );
        Ok(())
    }
}

pub(crate) fn bind(
    window: &AppWindow,
    store: Option<Rc<ConfigStore>>,
    config: ScheduleConfig,
    saved_plan: impl Fn(&AppWindow, ScheduleConfig) + 'static,
) {
    let editor = Rc::new(Editor {
        store,
        draft: RefCell::new(Draft::from(&config)),
        saved: RefCell::new(Draft::from(&config)),
        bulletins: Rc::new(VecModel::default()),
        exceptions: Rc::new(VecModel::default()),
        exception_choices: Rc::new(VecModel::default()),
        exception_models: RefCell::new(Vec::new()),
        saved_plan,
    });
    window.set_active_day(window.get_today_index().clamp(0, 6));
    window.set_day_names(model(DAYS.into_iter().map(Into::into).collect()));
    window.set_day_bulletins(ModelRc::from(editor.bulletins.clone()));
    window.set_exceptions(ModelRc::from(editor.exceptions.clone()));
    window.set_exception_choices(ModelRc::from(editor.exception_choices.clone()));
    editor.render(window);

    macro_rules! on {
        ($callback:ident, |$editor:ident, $window:ident $(, $arg:ident)*| $body:block) => {{
            let $editor = editor.clone();
            let weak = window.as_weak();
            window.$callback(move |$($arg),*| {
                if let Some($window) = weak.upgrade() $body
            });
        }};
    }
    on!(on_schedule_exception_input_closed, |editor, window| {
        editor.render(&window);
    });
    on!(on_select_day, |editor, window, index| {
        if (0..7).contains(&index) {
            window.set_active_day(index);
            editor.render(&window);
        }
    });
    on!(on_edit_bulletin, |editor, window, index, field, text| {
        if let Ok(index) = usize::try_from(index) {
            editor.change(&window, |draft| {
                draft.edit_bulletin(
                    window.get_active_day().clamp(0, 6) as usize,
                    index,
                    field.as_str(),
                    text.as_str(),
                )
            });
        }
    });
    on!(on_add_bulletin, |editor, window| {
        editor.change(&window, |draft| {
            draft.add_bulletin(window.get_active_day().clamp(0, 6) as usize)
        });
    });
    on!(on_remove_bulletin, |editor, window, index| {
        if let Ok(index) = usize::try_from(index) {
            editor.change(&window, |draft| {
                draft.remove_bulletin(window.get_active_day().clamp(0, 6) as usize, index)
            });
        }
    });
    on!(on_copy_day_to_weekdays, |editor, window| {
        editor.change(&window, |draft| {
            draft.copy_to_weekdays(window.get_active_day().clamp(0, 6) as usize)
        });
    });
    on!(on_add_exception, |editor, window, date| {
        let result = editor.draft.borrow_mut().add_exception(date.as_str());
        match result {
            Ok(()) => {
                window.set_schedule_new_exception_date("".into());
                window.set_schedule_new_exception_error("".into());
                window.set_schedule_add_exception_open(false);
                editor.change(&window, |_| {});
            }
            Err(error) => {
                window.set_schedule_add_exception_open(true);
                window.set_schedule_new_exception_date(date);
                window.set_schedule_new_exception_error(error.to_string().into());
                editor.render(&window);
            }
        }
    });
    on!(on_remove_exception, |editor, window, index| {
        if let Ok(index) = usize::try_from(index) {
            editor.change(&window, |draft| {
                if index < draft.exceptions.len() {
                    draft.exceptions.remove(index);
                }
            });
        }
    });
    on!(on_add_exception_change, |editor, window, index, kind| {
        if let Ok(index) = usize::try_from(index) {
            editor.change(&window, |draft| draft.add_change(index, kind.as_str()));
        }
    });
    on!(
        on_edit_exception_change,
        |editor, window, index, row, field, text| {
            if let (Ok(index), Ok(row)) = (usize::try_from(index), usize::try_from(row)) {
                editor.change(&window, |draft| {
                    draft.edit_change(index, row, field.as_str(), text.as_str())
                });
            }
        }
    );
    on!(on_remove_exception_change, |editor, window, index, row| {
        if let (Ok(index), Ok(row)) = (usize::try_from(index), usize::try_from(row)) {
            editor.change(&window, |draft| {
                if let Some(exception) = draft.exceptions.get_mut(index)
                    && row < exception.changes.len()
                {
                    exception.changes.remove(row);
                }
            });
        }
    });
    on!(on_save_plan, |editor, window| {
        if let Err(error) = editor.save(&window) {
            log_failure(&format!("Bülten planı: {error:?}"));
            window.set_schedule_status_danger(true);
            window.set_schedule_status_text(error.to_string().into());
        }
    });
    on!(on_discard_plan, |editor, window| {
        window.set_schedule_add_exception_open(false);
        window.set_schedule_new_exception_date("".into());
        window.set_schedule_new_exception_error("".into());
        editor.change(&window, |draft| *draft = editor.saved.borrow().clone());
    });
    on!(on_reset_defaults, |editor, window| {
        window.set_schedule_add_exception_open(false);
        window.set_schedule_new_exception_date("".into());
        window.set_schedule_new_exception_error("".into());
        editor.change(&window, |draft| {
            *draft = Draft::from(&ScheduleConfig::default())
        });
    });
}
