//! The part of Alembrei that both apps share.
//!
//! This crate decides what fires and when. The iPhone and Android apps only
//! hand the resulting plan to the system, and report back what happened.

mod engine;
mod schedule;
mod store;
mod texts;

pub use engine::{CoreError, Engine};
pub use schedule::{PlannedAlert, Reminder, Repeat, Strength};
pub use store::Report;
pub use texts::{texts, Texts};

uniffi::setup_scaffolding!();
