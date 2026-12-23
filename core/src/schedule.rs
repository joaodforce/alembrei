use std::collections::BTreeMap;

use jiff::{civil::Time, tz::TimeZone, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

const MINUTE_MS: i64 = 60_000;
/// How many days ahead daily reminders are planned.
const DAYS_AHEAD: i32 = 14;
/// When the system can't hold every alert, a repeat gives way to first alerts up to
/// this much later. That way a phone left alone for a week still rings every day.
const REPEAT_HANDICAP_MS: i64 = 7 * 24 * 60 * MINUTE_MS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum Repeat {
    Once {
        at_ms: i64,
    },
    /// Local time, so it stays at the same clock time after travel or a clock change.
    Daily {
        hour: u8,
        minute: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Strength {
    Normal,
    /// Rings like an alarm where the system allows it.
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Reminder {
    pub id: u32,
    pub title: String,
    pub repeat: Repeat,
    pub strength: Strength,
    /// Minutes between repeated alerts while the reminder is unanswered.
    pub nag_minutes: u32,
    /// How many times to repeat an unanswered alert.
    pub nag_count: u32,
    /// Occurrences due before this moment are ignored.
    pub created_ms: i64,
}

/// One alert for the system to fire.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlannedAlert {
    /// Stable: planning again gives the same alert the same id.
    pub id: String,
    pub reminder_id: u32,
    pub title: String,
    pub fire_at_ms: i64,
    pub strength: Strength,
    /// False for the first alert of a round, true when it repeats an unanswered one.
    pub is_repeat: bool,
}

/// What the person has done about a reminder so far.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// Everything due up to and including this moment is answered.
    pub answered_until_ms: Option<i64>,
    pub snoozed: Option<Snooze>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snooze {
    pub due_ms: i64,
    pub until_ms: i64,
}

/// The parts of an alert id: `reminder:due:start:nag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertKey {
    pub reminder_id: u32,
    pub due_ms: i64,
    /// When this round of alerts starts: the due time, or the end of a snooze.
    pub start_ms: i64,
    pub nag: u32,
}

impl AlertKey {
    pub fn parse(id: &str) -> Option<Self> {
        let mut parts = id.split(':');
        let key = Self {
            reminder_id: parts.next()?.parse().ok()?,
            due_ms: parts.next()?.parse().ok()?,
            start_ms: parts.next()?.parse().ok()?,
            nag: parts.next()?.parse().ok()?,
        };
        parts.next().is_none().then_some(key)
    }
}

impl std::fmt::Display for AlertKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { reminder_id, due_ms, start_ms, nag } = self;
        write!(f, "{reminder_id}:{due_ms}:{start_ms}:{nag}")
    }
}

/// Lists the alerts due after `now_ms`, soonest first.
///
/// Over `limit`, first alerts are kept in preference to repeats.
pub fn plan(
    reminders: &[Reminder],
    progress: &BTreeMap<u32, Progress>,
    now_ms: i64,
    zone: &TimeZone,
    limit: usize,
) -> Vec<PlannedAlert> {
    let none = Progress::default();
    let mut alerts: Vec<PlannedAlert> = reminders
        .iter()
        .flat_map(|reminder| {
            let progress = progress.get(&reminder.id).unwrap_or(&none);
            plan_one(reminder, progress, now_ms, zone)
        })
        .collect();
    alerts.sort_by_key(|alert| {
        alert.fire_at_ms + if alert.is_repeat { REPEAT_HANDICAP_MS } else { 0 }
    });
    alerts.truncate(limit);
    alerts.sort_by(|a, b| (a.fire_at_ms, &a.id).cmp(&(b.fire_at_ms, &b.id)));
    alerts
}

fn plan_one(
    reminder: &Reminder,
    progress: &Progress,
    now_ms: i64,
    zone: &TimeZone,
) -> Vec<PlannedAlert> {
    let due: Vec<i64> = due_times(reminder, now_ms, zone)
        .into_iter()
        .filter(|due| *due >= reminder.created_ms)
        .filter(|due| progress.answered_until_ms.is_none_or(|until| *due > until))
        .collect();

    let mut alerts = Vec::new();
    for (index, &due_ms) in due.iter().enumerate() {
        let start_ms = match &progress.snoozed {
            Some(snooze) if snooze.due_ms == due_ms => snooze.until_ms,
            // Snoozing one occurrence also quiets the older ones.
            Some(snooze) if due_ms < snooze.due_ms => continue,
            _ => due_ms,
        };
        // A newer occurrence takes over from an unanswered older one.
        let ends_ms = due.get(index + 1).copied().unwrap_or(i64::MAX);
        for nag in 0..=reminder.nag_count {
            let fire_at_ms =
                start_ms + i64::from(nag) * i64::from(reminder.nag_minutes) * MINUTE_MS;
            if fire_at_ms <= now_ms || (nag > 0 && fire_at_ms >= ends_ms) {
                continue;
            }
            let key = AlertKey { reminder_id: reminder.id, due_ms, start_ms, nag };
            alerts.push(PlannedAlert {
                id: key.to_string(),
                reminder_id: reminder.id,
                title: reminder.title.clone(),
                fire_at_ms,
                strength: reminder.strength,
                is_repeat: nag > 0,
            });
        }
    }
    alerts
}

/// Occurrences from yesterday on, so reminders still being repeated are included.
fn due_times(reminder: &Reminder, now_ms: i64, zone: &TimeZone) -> Vec<i64> {
    match reminder.repeat {
        Repeat::Once { at_ms } => vec![at_ms],
        Repeat::Daily { hour, minute } => {
            let Ok(time) = Time::new(hour as i8, minute as i8, 0, 0) else {
                return Vec::new();
            };
            let Ok(now) = Timestamp::from_millisecond(now_ms) else {
                return Vec::new();
            };
            let today = now.to_zoned_datetime(zone.clone()).date();
            (-1..=DAYS_AHEAD)
                .filter_map(|days| {
                    let date = today.checked_add(days.days()).ok()?;
                    // A time skipped by a clock change moves forward to one that exists.
                    let zoned = date.to_datetime(time).to_zoned_datetime(zone.clone()).ok()?;
                    Some(zoned.timestamp().as_millisecond())
                })
                .collect()
        }
    }
}
