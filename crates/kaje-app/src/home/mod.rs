use std::{
    cell::Cell,
    collections::VecDeque,
    rc::Rc,
    time::{Duration, Instant},
};

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use kaje_core::{
    schedule::{
        BulletinSlot, Clock, NotificationHistory, ScheduleConfig, ScheduleWarning, Status,
        SystemClock, bulletin_status, day_bulletins, next_bulletin, notifications_due,
    },
    session::{RankingSession, Summary},
};
use kaje_platform::Settings;
use slint::{ComponentHandle, Model, Timer, TimerMode};

use crate::{AppWindow, HomeBulletinRow, HomeSpotlight, actions::Binding, ranking_view::model};

const HOME_REFRESH: Duration = Duration::from_secs(30);
const TOAST_DURATION: Duration = Duration::from_secs(4);
const SHORT_LEAD_MINUTES: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct NotificationSettings {
    enabled: bool,
    minutes: u32,
}

impl From<&Settings> for NotificationSettings {
    fn from(settings: &Settings) -> Self {
        Self {
            enabled: settings.bulletin_notify_enabled,
            minutes: settings.bulletin_notify_minutes,
        }
    }
}

#[derive(Clone)]
pub(crate) struct RankingData {
    slot: Option<BulletinSlot>,
    summary: Summary,
}

impl RankingData {
    pub(crate) fn from_session(
        session: &RankingSession,
        summary: Summary,
        scheduled: Option<&BulletinSlot>,
    ) -> Option<Self> {
        let check = session.ranking_check()?;
        let uncertain = check.warnings.iter().any(|warning| {
            matches!(
                warning,
                ScheduleWarning::BulletinUnknown { .. } | ScheduleWarning::Ambiguous(_)
            )
        });
        let mut slot = scheduled
            .cloned()
            .or_else(|| (!uncertain).then(|| check.slot_for_xml.clone()).flatten());
        if let Some(slot) = &mut slot
            && let Some(date) = check.warnings.iter().find_map(|warning| match warning {
                ScheduleWarning::WrongDate { got, .. } => Some(*got),
                _ => None,
            })
        {
            slot.date = date;
        }
        Some(Self { slot, summary })
    }

    fn label(&self, focus: &BulletinSlot) -> String {
        let label = match &self.slot {
            None => "Sıralama dosyasının bülteni doğrulanamadı",
            Some(slot) if slot.date != focus.date || slot.bulletin.id != focus.bulletin.id => {
                "Yüklü sıralama başka bir bültene ait"
            }
            Some(_) if self.summary.transferred == 0 => "Bu bültenin sıralaması yüklü",
            Some(_) => "Sıralama hazır",
        };
        format!(
            "{label} · {}/{} satır aktarıldı · {} eksik",
            self.summary.transferred, self.summary.rows, self.summary.missing,
        )
    }
}

pub(crate) fn bind(
    window: &AppWindow,
    ranking: Rc<Binding>,
    preferences: Rc<Cell<NotificationSettings>>,
    started_at: NaiveDateTime,
) -> Timer {
    let mut schedule = ranking.schedule();
    let now = SystemClock.now();
    let mut next = render_schedule(window, &schedule, now);
    let mut refreshed_at = Instant::now();
    let mut history = NotificationHistory::new(started_at);
    let mut settings = preferences.get();
    let mut messages = VecDeque::new();
    let mut shown_at: Option<Instant> = None;
    publish_status(window, &ranking, next.as_ref());

    let weak = window.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(window) = weak.upgrade() else { return };
        let now = SystemClock.now();
        let updated = preferences.get();
        let schedule_changed = *ranking.schedule_ref() != schedule;
        if schedule_changed {
            schedule = ranking.schedule();
        }
        let due = if schedule_changed || updated != settings || !updated.enabled {
            Vec::new()
        } else {
            notifications_due(
                &schedule,
                now,
                &history,
                &[updated.minutes, SHORT_LEAD_MINUTES],
            )
        };
        settings = updated;
        history.advance(now, &due);

        if schedule_changed || refreshed_at.elapsed() >= HOME_REFRESH {
            next = render_schedule(&window, &schedule, now);
            refreshed_at = Instant::now();
        }
        publish_status(&window, &ranking, next.as_ref());

        let new_messages: Vec<_> = due
            .iter()
            .map(|notice| {
                let slot = &notice.slot;
                let day = if slot.date == now.date() {
                    "bugün".into()
                } else {
                    date_label(slot.date)
                };
                format!(
                    "{} · {day}, başlangıç {}",
                    slot.bulletin.name,
                    slot.bulletin.start.format("%H:%M")
                )
            })
            .collect();
        #[cfg(windows)]
        if !new_messages.is_empty() {
            show_system_notifications(new_messages.clone());
        }
        messages.extend(new_messages);

        if shown_at.is_none_or(|at| at.elapsed() >= TOAST_DURATION) {
            if let Some(message) = messages.pop_front() {
                window.set_bulletin_toast(message.into());
                shown_at = Some(Instant::now());
            } else if shown_at.take().is_some() {
                window.set_bulletin_toast("".into());
            }
        }
    });
    timer
}

fn render_schedule(
    window: &AppWindow,
    schedule: &ScheduleConfig,
    now: NaiveDateTime,
) -> Option<BulletinSlot> {
    let focus = next_bulletin(schedule, now);
    let today = day_bulletins(now.date(), &schedule.week, &schedule.exceptions);
    // Yayın sürerken liste sıradaki yayını da işaretler.
    let upcoming = today
        .iter()
        .find(|bulletin| now.date().and_time(bulletin.start) > now)
        .cloned()
        .map(|bulletin| BulletinSlot {
            date: now.date(),
            bulletin,
        });
    let rows = today
        .into_iter()
        .map(|bulletin| {
            let slot = BulletinSlot {
                date: now.date(),
                bulletin,
            };
            let (status, tone) = match bulletin_status(&slot, now, upcoming.as_ref()) {
                Status::Past => ("Geçti", "past"),
                Status::Live => ("Yayında", "live"),
                Status::Next => ("Sıradaki", "next"),
                Status::Waiting => ("Bekliyor", "waiting"),
            };
            HomeBulletinRow {
                start: slot.bulletin.start.format("%H:%M").to_string().into(),
                name: slot.bulletin.name.into(),
                status: status.into(),
                tone: tone.into(),
            }
        })
        .collect();
    window.set_home_date(date_label(now.date()).into());
    window.set_home_spotlight(
        focus
            .as_ref()
            .map_or_else(HomeSpotlight::default, |(slot, status)| {
                spotlight(slot, *status, now)
            }),
    );
    window.set_home_bulletins(model(rows));
    focus.map(|(slot, _)| slot)
}

fn spotlight(slot: &BulletinSlot, status: Status, now: NaiveDateTime) -> HomeSpotlight {
    let start = slot.bulletin.start;
    let end = slot.bulletin.end;
    let times = format!("{}–{}", start.format("%H:%M"), end.format("%H:%M"));
    let (countdown, tone) = if status == Status::Live {
        ("Yayında".to_owned(), "live")
    } else {
        let remaining = slot.date.and_time(start) - now;
        let minutes = (remaining.num_milliseconds() + 59_999) / 60_000;
        let countdown = match minutes {
            0 | 1 => "1 dk içinde".into(),
            2..=59 => format!("{minutes} dk sonra"),
            60..=1439 => format!("{} sa {} dk sonra", minutes / 60, minutes % 60),
            _ => format!("{} gün {} sa sonra", minutes / 1440, minutes % 1440 / 60),
        };
        (
            countdown,
            if remaining < chrono::TimeDelta::minutes(15) {
                "warning"
            } else {
                ""
            },
        )
    };
    HomeSpotlight {
        name: slot.bulletin.name.as_str().into(),
        time_range: if slot.date == now.date() {
            times.into()
        } else {
            format!("{} · {times}", date_label(slot.date)).into()
        },
        countdown: countdown.into(),
        tone: tone.into(),
    }
}

fn publish_status(window: &AppWindow, ranking: &Binding, next: Option<&BulletinSlot>) {
    if window.get_current_page() != 6 {
        return;
    }
    let ranking_detail = next.map_or_else(String::new, |slot| {
        ranking.home_ranking().map_or_else(
            || "Bu bülten için sıralama dosyası yüklenmedi".into(),
            |ranking| ranking.label(slot),
        )
    });
    if window.get_home_ranking_detail() != ranking_detail {
        window.set_home_ranking_detail(ranking_detail.into());
    }

    let roots = window.get_roots();
    let ready = roots.iter().filter(|root| root.reachable).count();
    let summary = if roots.row_count() > 0 {
        format!(
            "{ready} erişilebilir / {} erişilemez",
            roots.row_count() - ready
        )
    } else if window.get_repo_busy() {
        "Kökler denetleniyor".into()
    } else {
        "Depo kökü tanımlanmamış".into()
    };
    if window.get_home_repo_summary() != summary {
        window.set_home_repo_summary(summary.into());
    }
}

fn date_label(date: NaiveDate) -> String {
    const DAYS: [&str; 7] = [
        "Pazartesi",
        "Salı",
        "Çarşamba",
        "Perşembe",
        "Cuma",
        "Cumartesi",
        "Pazar",
    ];
    const MONTHS: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    format!(
        "{} {} {}",
        DAYS[date.weekday().num_days_from_monday() as usize],
        date.day(),
        MONTHS[date.month0() as usize]
    )
}

#[cfg(windows)]
fn show_system_notifications(messages: Vec<String>) {
    use crate::actions::log_failure;

    if let Err(error) = std::thread::Builder::new()
        .name("bülten bildirimi".into())
        .spawn(move || {
            for message in messages {
                if let Err(error) = kaje_platform::notification::show_bulletin(&message) {
                    log_failure(&format!("Windows bülten bildirimi gönderilemedi: {error}"));
                }
            }
        })
    {
        log_failure(&format!("Windows bülten bildirimi başlatılamadı: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use kaje_platform::ConfigStore;
    use slint::platform::{
        Key, Platform, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    };

    use super::*;

    struct Headless;

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
        }
    }

    #[test]
    fn home_starts_first_shortcuts_work_and_preferences_survive_other_saves() {
        slint::platform::set_platform(Box::new(Headless)).unwrap();
        let window = AppWindow::new().unwrap();
        window
            .window()
            .set_size(slint::PhysicalSize::new(1280, 720));
        window.show().unwrap();
        assert_eq!(window.get_current_page(), 6);

        let config = ScheduleConfig::default();
        let now =
            NaiveDateTime::parse_from_str("2026-12-10 18:48:00", "%Y-%m-%d %H:%M:%S").unwrap();
        render_schedule(&window, &config, now);
        let focus = window.get_home_spotlight();
        assert_eq!(focus.name, "Ana Haber");
        assert_eq!(focus.time_range, "19:00–19:50");
        assert_eq!(focus.tone, "warning");
        assert_eq!(window.get_home_bulletins().row_count(), 8);

        let press = |text| {
            window
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text })
        };
        press(Key::Control.into());
        for (digit, page) in [
            ("2", 0),
            ("3", 1),
            ("4", 2),
            ("5", 3),
            ("6", 4),
            ("7", 5),
            ("1", 6),
        ] {
            press(digit.into());
            window
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: digit.into() });
            assert_eq!(window.get_current_page(), page, "Ctrl+{digit}");
        }
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });

        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(ConfigStore::at(dir.path()));
        crate::settings::bind(
            &window,
            Some(store.clone()),
            Settings::default(),
            None,
            ScheduleConfig::default,
            |_, _, _| {},
        );
        window.invoke_bulletin_notify_changed(false, 20);
        assert!(!window.get_bulletin_notify_enabled());
        assert_eq!(window.get_bulletin_notify_minutes(), 20);
        window.invoke_sidebar_theme_changed(true);
        window.invoke_settings_page_opened();
        window.set_xml_type("TEST".into());
        window.invoke_save_settings();
        let settings = store.load_settings().value;
        assert!(!settings.bulletin_notify_enabled);
        assert_eq!(settings.bulletin_notify_minutes, 20);
        assert_eq!(settings.type_, "TEST");
        window.hide().unwrap();
    }
}
