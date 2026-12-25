//! Running timers: kept by the time they end, so a restart or a sleeping
//! computer does not lose or stretch one. Ringing and showing them is up to
//! the caller. Times are Unix milliseconds.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// More than anyone runs at once; stops a stuck key from filling the file.
const MAX_TIMERS: usize = 20;
/// Checks run about once a second, so a later ring was asleep or closed.
const LATE_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    ends_at: i64,
    length_ms: u64,
}

impl Timer {
    pub fn ends_at(&self) -> i64 {
        self.ends_at
    }

    pub fn length(&self) -> Duration {
        Duration::from_millis(self.length_ms)
    }

    pub fn left(&self, now: i64) -> Duration {
        Duration::from_millis(u64::try_from(self.ends_at.saturating_sub(now)).unwrap_or(0))
    }
}

/// A timer that has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ringing {
    pub length: Duration,
    /// How late it rings, when it is late enough to say so.
    pub late: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cancelled {
    One(Timer),
    /// More than one fits.
    Unclear,
    Nothing,
}

/// The next to end comes first.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timers {
    running: Vec<Timer>,
}

impl Timers {
    pub const fn new() -> Self {
        Self {
            running: Vec::new(),
        }
    }

    /// What an earlier run saved; a damaged file counts as no timers.
    pub fn from_json(saved: &str) -> Self {
        let mut timers: Self = serde_json::from_str(saved).unwrap_or_default();
        timers.running.sort_by_key(|timer| timer.ends_at);
        timers.running.truncate(MAX_TIMERS);
        timers
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// `None` when too many are running already.
    pub fn start(&mut self, length: Duration, now: i64) -> Option<Timer> {
        if self.running.len() >= MAX_TIMERS {
            return None;
        }
        let length_ms = u64::try_from(length.as_millis()).ok()?;
        let timer = Timer {
            ends_at: now.checked_add(i64::try_from(length_ms).ok()?)?,
            length_ms,
        };
        let place = self
            .running
            .partition_point(|other| other.ends_at <= timer.ends_at);
        self.running.insert(place, timer);
        Some(timer)
    }

    pub fn running(&self) -> &[Timer] {
        &self.running
    }

    /// Takes out the timers that have ended.
    pub fn take_ended(&mut self, now: i64) -> Vec<Ringing> {
        let ended = self.running.partition_point(|timer| timer.ends_at <= now);
        self.running
            .drain(..ended)
            .map(|timer| {
                let late = Duration::from_millis(now.abs_diff(timer.ends_at));
                Ringing {
                    length: timer.length(),
                    late: (late >= LATE_AFTER).then_some(late),
                }
            })
            .collect()
    }

    /// The one set for `length`, or the only one there is.
    pub fn cancel(&mut self, length: Option<Duration>) -> Cancelled {
        let fits: Vec<usize> = (0..self.running.len())
            .filter(|i| length.is_none_or(|length| self.running[*i].length() == length))
            .collect();
        match fits[..] {
            [] => Cancelled::Nothing,
            [one] => Cancelled::One(self.running.remove(one)),
            _ => Cancelled::Unclear,
        }
    }

    /// Takes out the one that ends then; false when it already did.
    pub fn remove(&mut self, ends_at: i64) -> bool {
        let place = self
            .running
            .iter()
            .position(|timer| timer.ends_at == ends_at);
        place.map(|place| self.running.remove(place)).is_some()
    }

    /// How many there were.
    pub fn cancel_all(&mut self) -> usize {
        std::mem::take(&mut self.running).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn timers_end_in_order_and_once() {
        let mut timers = Timers::default();
        timers.start(MINUTE * 10, 0).unwrap();
        timers.start(MINUTE, 0).unwrap();
        assert_eq!(timers.running()[0].left(15_000), Duration::from_secs(45));
        assert!(timers.take_ended(59_999).is_empty());
        let ringing = Ringing {
            length: MINUTE,
            late: None,
        };
        assert_eq!(timers.take_ended(60_400), [ringing]);
        assert!(timers.take_ended(60_400).is_empty());
        assert_eq!(timers.running().len(), 1);
    }

    #[test]
    fn a_restart_keeps_timers_and_says_how_late_one_is() {
        let mut timers = Timers::default();
        timers.start(MINUTE, 1_000).unwrap();
        timers.start(MINUTE * 60, 1_000).unwrap();
        let mut after = Timers::from_json(&timers.to_json());
        assert_eq!(after, timers);
        let ended = after.take_ended(1_000 + 180_000);
        assert_eq!(ended[0].late, Some(MINUTE * 2));
        assert_eq!(after.running().len(), 1);
        for damaged in ["", "{", "[]", r#"{"running":[{"ends_at":"soon"}]}"#] {
            assert_eq!(Timers::from_json(damaged), Timers::default(), "{damaged}");
        }
    }

    #[test]
    fn cancelling_never_guesses() {
        let mut timers = Timers::default();
        assert_eq!(timers.cancel(None), Cancelled::Nothing);
        let ten = timers.start(MINUTE * 10, 0).unwrap();
        let five = timers.start(MINUTE * 5, 0).unwrap();
        assert_eq!(timers.cancel(None), Cancelled::Unclear);
        assert_eq!(timers.cancel(Some(MINUTE)), Cancelled::Nothing);
        assert_eq!(timers.cancel(Some(MINUTE * 10)), Cancelled::One(ten));
        assert_eq!(timers.cancel(None), Cancelled::One(five));
        timers.start(MINUTE, 0).unwrap();
        timers.start(MINUTE, 0).unwrap();
        // Two alike: a click takes out one.
        assert!(timers.remove(60_000));
        assert!(!timers.remove(1));
        assert_eq!(timers.cancel_all(), 1);
        assert!(timers.running().is_empty());
    }

    #[test]
    fn a_full_list_takes_no_more() {
        let mut timers = Timers::default();
        for _ in 0..MAX_TIMERS {
            assert!(timers.start(MINUTE, 0).is_some());
        }
        assert_eq!(timers.start(MINUTE, 0), None);
    }
}
