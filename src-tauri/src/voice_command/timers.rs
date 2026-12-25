//! Running timers, alarms and reminders: kept by the time they end, so a restart or a sleeping
//! computer does not lose or stretch one. Ringing and showing them is up to
//! the caller. Times are Unix milliseconds.

use super::names::has_words;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// More than anyone runs at once; stops a stuck key from filling the file.
const MAX_TIMERS: usize = 50;
/// Checks run about once a second, so a later ring was asleep or closed.
const LATE_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Timer,
    Alarm,
    Reminder,
}

/// The one to cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Which {
    /// Set for this long, or the only one.
    Timer(Option<Duration>),
    Alarm,
    /// With these words in it, or the only one.
    Reminder(Option<String>),
}

fn kind_of(text: &Option<String>) -> Kind {
    match text.as_deref() {
        None => Kind::Timer,
        Some("") => Kind::Alarm,
        Some(_) => Kind::Reminder,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    ends_at: i64,
    length_ms: u64,
    /// What to be reminded of; empty for an alarm, `None` for a timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

impl Timer {
    pub fn kind(&self) -> Kind {
        kind_of(&self.text)
    }

    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ringing {
    pub length: Duration,
    /// When it was to ring.
    pub ends_at: i64,
    /// As in `Timer`.
    pub text: Option<String>,
    /// How late it rings, when it is late enough to say so.
    pub late: Option<Duration>,
}

impl Ringing {
    pub fn kind(&self) -> Kind {
        kind_of(&self.text)
    }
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
        let ends_at = now.checked_add(i64::try_from(length.as_millis()).ok()?)?;
        self.add(ends_at, None, now)
    }

    /// The same for a reminder, or an alarm without text.
    pub fn remind(&mut self, text: &str, at: i64, now: i64) -> Option<Timer> {
        self.add(at, Some(text.to_string()), now)
    }

    fn add(&mut self, ends_at: i64, text: Option<String>, now: i64) -> Option<Timer> {
        if self.running.len() >= MAX_TIMERS {
            return None;
        }
        let timer = Timer {
            ends_at,
            length_ms: u64::try_from(ends_at.saturating_sub(now)).unwrap_or(0),
            text,
        };
        let place = self
            .running
            .partition_point(|other| other.ends_at <= timer.ends_at);
        self.running.insert(place, timer.clone());
        Some(timer)
    }

    pub fn running(&self) -> &[Timer] {
        &self.running
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Timer> {
        self.running
            .iter()
            .filter(move |timer| timer.kind() == kind)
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
                    ends_at: timer.ends_at,
                    text: timer.text,
                    late: (late >= LATE_AFTER).then_some(late),
                }
            })
            .collect()
    }

    pub fn cancel(&mut self, which: &Which) -> Cancelled {
        let is_meant = |timer: &Timer| match (which, timer.kind()) {
            (Which::Timer(length), Kind::Timer) => {
                length.is_none_or(|length| timer.length() == length)
            }
            (Which::Alarm, Kind::Alarm) => true,
            (Which::Reminder(words), Kind::Reminder) => words
                .as_deref()
                .is_none_or(|words| timer.text().is_some_and(|text| has_words(text, words))),
            _ => false,
        };
        let fits: Vec<usize> = (0..self.running.len())
            .filter(|i| is_meant(&self.running[*i]))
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
    pub fn cancel_all(&mut self, kind: Kind) -> usize {
        let before = self.running.len();
        self.running.retain(|timer| timer.kind() != kind);
        before - self.running.len()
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
            ends_at: 60_000,
            text: None,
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
        timers.remind("Call Sam", 7_200_000, 1_000).unwrap();
        let mut after = Timers::from_json(&timers.to_json());
        assert_eq!(after, timers);
        let ended = after.take_ended(1_000 + 180_000);
        assert_eq!(ended[0].late, Some(MINUTE * 2));
        assert_eq!(after.running()[1].text(), Some("Call Sam"));
        // As 0.33.0 saved it.
        let old = Timers::from_json(r#"{"running":[{"ends_at":5,"length_ms":4}]}"#);
        assert_eq!(old.running()[0].kind(), Kind::Timer);
        for damaged in ["", "{", "[]", r#"{"running":[{"ends_at":"soon"}]}"#] {
            assert_eq!(Timers::from_json(damaged), Timers::default(), "{damaged}");
        }
    }

    #[test]
    fn cancelling_never_guesses() {
        let mut timers = Timers::default();
        assert_eq!(timers.cancel(&Which::Timer(None)), Cancelled::Nothing);
        let ten = timers.start(MINUTE * 10, 0).unwrap();
        let five = timers.start(MINUTE * 5, 0).unwrap();
        assert_eq!(timers.cancel(&Which::Timer(None)), Cancelled::Unclear);
        let of = |minutes| Which::Timer(Some(MINUTE * minutes));
        assert_eq!(timers.cancel(&of(1)), Cancelled::Nothing);
        assert_eq!(timers.cancel(&of(10)), Cancelled::One(ten));
        assert_eq!(timers.cancel(&Which::Timer(None)), Cancelled::One(five));
        timers.start(MINUTE, 0).unwrap();
        timers.start(MINUTE, 0).unwrap();
        // Two alike: a click takes out one.
        assert!(timers.remove(60_000));
        assert!(!timers.remove(1));
        assert_eq!(timers.cancel_all(Kind::Timer), 1);
        assert!(timers.running().is_empty());
    }

    #[test]
    fn a_timer_an_alarm_and_a_reminder_are_kept_apart() {
        let mut timers = Timers::default();
        let timer = timers.start(MINUTE, 0).unwrap();
        let alarm = timers.remind("", 90_000, 0).unwrap();
        let bank = timers.remind("Call the bank", 70_000, 0).unwrap();
        timers.remind("Water the plants", 80_000, 0).unwrap();
        let about = |words: &str| Which::Reminder(Some(words.to_string()));
        assert_eq!(timers.cancel(&Which::Timer(None)), Cancelled::One(timer));
        assert_eq!(timers.cancel(&Which::Reminder(None)), Cancelled::Unclear);
        assert_eq!(timers.cancel(&about("the")), Cancelled::Unclear);
        assert_eq!(timers.cancel(&about("rent")), Cancelled::Nothing);
        assert_eq!(timers.cancel(&about("call the bank")), Cancelled::One(bank));
        assert_eq!(timers.cancel(&Which::Alarm), Cancelled::One(alarm));
        assert_eq!(timers.cancel_all(Kind::Timer), 0);
        assert_eq!(timers.take_ended(80_000)[0].kind(), Kind::Reminder);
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
