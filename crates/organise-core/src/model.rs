//! To-dos, projects and areas. Each is one JSON file, and each keeps fields
//! it doesn't know (`extra`), so an older copy of the app doesn't drop what a
//! newer one wrote.

use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// When a to-do is meant to be done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    /// Not sorted yet.
    #[default]
    Inbox,
    Anytime,
    Someday,
    On(NaiveDate),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    pub const ALL: [Unit; 4] = [Unit::Day, Unit::Week, Unit::Month, Unit::Year];

    pub fn name(self) -> &'static str {
        match self {
            Unit::Day => "day",
            Unit::Week => "week",
            Unit::Month => "month",
            Unit::Year => "year",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub every: u32,
    pub unit: Unit,
    /// Count from the day it's ticked, not from the day it was due.
    #[serde(default)]
    pub after_done: bool,
}

impl Repeat {
    /// The date `n` repeats after `from`. Months and years keep the day of
    /// the month, or the month's last day if it's shorter.
    pub fn after(self, from: NaiveDate, n: u32) -> Option<NaiveDate> {
        let k = self.every.max(1).checked_mul(n)?;
        match self.unit {
            Unit::Day => from.checked_add_days(Days::new(k.into())),
            Unit::Week => from.checked_add_days(Days::new(u64::from(k) * 7)),
            Unit::Month => from.checked_add_months(Months::new(k)),
            Unit::Year => from.checked_add_months(Months::new(k.checked_mul(12)?)),
        }
    }

    /// The next date for a to-do that was due on `due` and ticked on `today`.
    pub fn next(self, due: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
        if self.after_done {
            return self.after(today, 1);
        }
        // Count from `due` each time, so the 31st stays the 31st.
        (1..100_000)
            .map_while(|n| self.after(due, n))
            .find(|d| *d > today && d.year() < 9999)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Todo {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub when: When,
    /// Under "This evening" when it's on Today.
    pub evening: bool,
    pub deadline: Option<NaiveDate>,
    pub tags: Vec<String>,
    pub checklist: Vec<Check>,
    pub project: Option<String>,
    pub area: Option<String>,
    pub repeat: Option<Repeat>,
    /// When it was ticked off.
    pub done: Option<DateTime<Utc>>,
    pub trashed: bool,
    pub order: f64,
    pub modified: DateTime<Utc>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub area: Option<String>,
    pub deadline: Option<NaiveDate>,
    pub done: Option<DateTime<Utc>>,
    pub trashed: bool,
    pub order: f64,
    pub modified: DateTime<Utc>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Area {
    pub id: String,
    pub title: String,
    pub trashed: bool,
    pub order: f64,
    pub modified: DateTime<Utc>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A new id, unique across computers: the time, this process and a count.
pub fn new_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let t = Utc::now().timestamp_nanos_opt().unwrap_or_default() as u64;
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    format!(
        "{t:016x}{:04x}{:02x}",
        std::process::id() & 0xffff,
        n & 0xff
    )
}
