use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use jiff::tz::TimeZone;

use crate::{
    schedule::{self, AlertKey, PlannedAlert, Progress, Reminder, Repeat, Snooze, Strength},
    store::{Report, Store},
};

const MINUTE_MS: i64 = 60_000;

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum CoreError {
    #[error("could not read or save the reminders: {0}")]
    Storage(#[from] std::io::Error),
    #[error("unknown time zone: {0}")]
    UnknownTimeZone(String),
    #[error("not a valid time of day")]
    InvalidTime,
}

/// The app's data and rules. Each app keeps exactly one of these.
///
/// Every call saves before it returns, because the system may stop the app
/// at any moment after an alert is answered.
#[derive(uniffi::Object)]
pub struct Engine {
    path: PathBuf,
    state: Mutex<State>,
}

struct State {
    store: Store,
    zone: TimeZone,
}

#[uniffi::export]
impl Engine {
    /// Opens the data in `directory`, which must exist. `time_zone` is a name such as
    /// `America/Sao_Paulo`.
    #[uniffi::constructor]
    pub fn open(directory: String, time_zone: String) -> Result<Arc<Self>, CoreError> {
        let path = PathBuf::from(directory).join("alembrei.json");
        let store = Store::load(&path)?;
        let zone = find_zone(&time_zone)?;
        Ok(Arc::new(Self { path, state: Mutex::new(State { store, zone }) }))
    }

    /// Call when the phone's time zone changes, then plan again.
    pub fn set_time_zone(&self, time_zone: String) -> Result<(), CoreError> {
        self.state().zone = find_zone(&time_zone)?;
        Ok(())
    }

    pub fn reminders(&self) -> Vec<Reminder> {
        self.state().store.reminders.clone()
    }

    pub fn add(
        &self,
        title: String,
        repeat: Repeat,
        strength: Strength,
        now_ms: i64,
    ) -> Result<u32, CoreError> {
        if matches!(repeat, Repeat::Daily { hour, minute } if hour > 23 || minute > 59) {
            return Err(CoreError::InvalidTime);
        }
        let (nag_minutes, nag_count) = match strength {
            Strength::Normal => (10, 2),
            Strength::Critical => (5, 5),
        };
        self.change(|store| {
            store.next_id += 1;
            let id = store.next_id;
            store.reminders.push(Reminder {
                id,
                title,
                repeat,
                strength,
                nag_minutes,
                nag_count,
                created_ms: now_ms,
            });
            id
        })
    }

    pub fn remove(&self, reminder_id: u32) -> Result<(), CoreError> {
        self.change(|store| {
            store.reminders.retain(|reminder| reminder.id != reminder_id);
            store.progress.remove(&reminder_id);
        })
    }

    /// Adds six daily reminders spread over the day, two of them critical.
    pub fn start_week_test(&self, title: String, now_ms: i64) -> Result<(), CoreError> {
        for (hour, minute, strength) in [
            (3, 30, Strength::Normal),
            (8, 0, Strength::Critical),
            (11, 45, Strength::Normal),
            (15, 0, Strength::Normal),
            (19, 20, Strength::Critical),
            (22, 10, Strength::Normal),
        ] {
            let title = format!("{title} {hour:02}:{minute:02}");
            self.add(title, Repeat::Daily { hour, minute }, strength, now_ms)?;
        }
        Ok(())
    }

    /// Returns every alert the system should hold. Cancel any alert that isn't in this list.
    ///
    /// `limit` is how many the system accepts. iPhone keeps a small number.
    pub fn plan(&self, now_ms: i64, limit: u32) -> Result<Vec<PlannedAlert>, CoreError> {
        let mut state = self.state();
        let State { store, zone } = &mut *state;
        let alerts =
            schedule::plan(&store.reminders, &store.progress, now_ms, zone, limit as usize);
        store.record_plan(&alerts, now_ms);
        store.save(&self.path)?;
        Ok(alerts)
    }

    pub fn delivered(&self, alert_id: String, at_ms: i64) -> Result<(), CoreError> {
        self.change(|store| store.record_delivered(&alert_id, at_ms))
    }

    /// Marks the reminder behind an alert as done. Plan again afterwards.
    pub fn done(&self, alert_id: String) -> Result<(), CoreError> {
        self.answer(&alert_id, |progress, key| {
            let until = progress.answered_until_ms.unwrap_or(i64::MIN).max(key.due_ms);
            progress.answered_until_ms = Some(until);
            if progress.snoozed.as_ref().is_some_and(|snooze| snooze.due_ms <= until) {
                progress.snoozed = None;
            }
        })
    }

    /// Quiets the reminder behind an alert for a while. Plan again afterwards.
    pub fn snooze(&self, alert_id: String, minutes: u32, now_ms: i64) -> Result<(), CoreError> {
        self.answer(&alert_id, |progress, key| {
            let until_ms = now_ms + i64::from(minutes) * MINUTE_MS;
            progress.snoozed = Some(Snooze { due_ms: key.due_ms, until_ms });
        })
    }

    pub fn report(&self, now_ms: i64) -> Report {
        self.state().store.report(now_ms)
    }
}

impl Engine {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn change<T>(&self, change: impl FnOnce(&mut Store) -> T) -> Result<T, CoreError> {
        let mut state = self.state();
        let result = change(&mut state.store);
        state.store.save(&self.path)?;
        Ok(result)
    }

    /// Ignores alerts of reminders that were removed while the alert was on screen.
    fn answer(
        &self,
        alert_id: &str,
        answer: impl FnOnce(&mut Progress, AlertKey),
    ) -> Result<(), CoreError> {
        let Some(key) = AlertKey::parse(alert_id) else {
            return Ok(());
        };
        self.change(|store| {
            if store.reminders.iter().any(|reminder| reminder.id == key.reminder_id) {
                answer(store.progress.entry(key.reminder_id).or_default(), key);
            }
        })
    }
}

fn find_zone(name: &str) -> Result<TimeZone, CoreError> {
    TimeZone::get(name).map_err(|_| CoreError::UnknownTimeZone(name.to_owned()))
}
