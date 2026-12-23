use std::{collections::BTreeMap, fs, io, path::Path};

use serde::{Deserialize, Serialize};

use crate::schedule::{PlannedAlert, Progress, Reminder};

/// Everything the app remembers, kept in one file.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Store {
    pub next_id: u32,
    pub reminders: Vec<Reminder>,
    pub progress: BTreeMap<u32, Progress>,
    /// Alerts handed to the system, and when each one was seen.
    pub ledger: BTreeMap<String, LedgerEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub fire_at_ms: i64,
    pub delivered_ms: Option<i64>,
}

/// How reliably alerts have arrived.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Report {
    pub delivered: u32,
    /// Past alerts the app has no sign of. Clearing a notification on iPhone hides it too.
    pub missing: u32,
    pub worst_delay_ms: i64,
}

impl Store {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Writes to a second file first, so a crash can't leave a half-written one.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let draft = path.with_extension("tmp");
        let file = fs::File::create(&draft)?;
        serde_json::to_writer(&file, self)?;
        file.sync_all()?;
        fs::rename(draft, path)
    }

    /// Replaces the future part of the ledger with a new plan. The past stays as it is.
    pub fn record_plan(&mut self, alerts: &[PlannedAlert], now_ms: i64) {
        self.ledger.retain(|_, entry| entry.fire_at_ms <= now_ms || entry.delivered_ms.is_some());
        for alert in alerts {
            self.ledger
                .entry(alert.id.clone())
                .or_insert(LedgerEntry { fire_at_ms: alert.fire_at_ms, delivered_ms: None });
        }
    }

    /// Records the first time an alert was seen. Later sightings don't change it.
    pub fn record_delivered(&mut self, alert_id: &str, at_ms: i64) {
        if let Some(entry) = self.ledger.get_mut(alert_id) {
            entry.delivered_ms.get_or_insert(at_ms);
        }
    }

    pub fn report(&self, now_ms: i64) -> Report {
        /// An alert this recent may still be on its way.
        const GRACE_MS: i64 = 60_000;
        let mut report = Report { delivered: 0, missing: 0, worst_delay_ms: 0 };
        for entry in self.ledger.values() {
            match entry.delivered_ms {
                Some(at) => {
                    report.delivered += 1;
                    report.worst_delay_ms = report.worst_delay_ms.max(at - entry.fire_at_ms);
                }
                None if entry.fire_at_ms + GRACE_MS < now_ms => report.missing += 1,
                None => {}
            }
        }
        report
    }
}
