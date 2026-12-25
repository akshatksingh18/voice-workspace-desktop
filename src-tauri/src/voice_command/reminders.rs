//! "Remind me at 5 to call the bank" and "set an alarm for 7": when, and the
//! words to show then. An hour without "am" or "pm" is worked out by fixed
//! rules, and the bar says which time was set.

use super::parse::{closing_words, duration, number_word, whole, Word, LONGEST_TIMER};
use chrono::{
    DateTime, Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Weekday,
};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    /// Empty for an alarm.
    pub text: String,
    /// `None` when no time was said.
    pub when: Option<When>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    In(Duration),
    At(Option<Day>, Clock),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Today,
    Tonight,
    Tomorrow,
    On(Weekday),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    hour: u32,
    minute: u32,
    half: Option<Half>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Am,
    Pm,
}

/// What was said of the time in one place: "tomorrow", "at 5" or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Said {
    day: Option<Day>,
    clock: Option<Clock>,
    length: Option<Duration>,
    half: Option<Half>,
}

/// A sentence that sets a reminder or an alarm.
pub(super) fn parse(words: &[Word]) -> Option<Reminder> {
    let keys: Vec<&str> = words.iter().map(|word| word.key.as_str()).collect();
    alarm(&keys).or_else(|| reminder(words, &keys))
}

fn alarm(keys: &[&str]) -> Option<Reminder> {
    let rest = match keys {
        ["set" | "create" | "make", rest @ ..] => rest,
        ["wake", "me", "up", rest @ ..] | ["wake", "me", rest @ ..] => {
            let when = said(rest)?.when()?;
            return Some(Reminder {
                text: String::new(),
                when: Some(when.in_the_morning()),
            });
        }
        _ => keys,
    };
    let rest = match rest {
        ["an" | "a" | "the" | "my", rest @ ..] => rest,
        _ => rest,
    };
    let when = match rest {
        ["alarm", rest @ ..] => rest,
        [rest @ .., "alarm"] => rest,
        _ => return None,
    };
    let when = if when.is_empty() {
        None
    } else {
        Some(said(when)?.when()?)
    };
    Some(Reminder {
        text: String::new(),
        when,
    })
}

fn reminder(words: &[Word], keys: &[&str]) -> Option<Reminder> {
    // "tomorrow at 9 remind me to …"
    let asks = |keys: &[&str]| match keys {
        ["remind", "me", ..] => Some(2),
        ["set" | "create" | "make" | "add", "a" | "the", "reminder", ..] => Some(3),
        ["set" | "create" | "make" | "add", "reminder", ..] => Some(2),
        ["reminder", ..] => Some(1),
        _ => None,
    };
    let (start, used) = (0..keys.len()).find_map(|at| asks(&keys[at..]).map(|used| (at, used)))?;
    let mut time = said(&keys[..start])?;
    let (words, keys) = (&words[start + used..], &keys[start + used..]);

    // The time in front ends where "to", "that" or "about" starts the words.
    let text_at = (0..keys.len()).rev().find_map(|end| {
        let starts = matches!(keys[end], "to" | "that" | "about");
        let front = said(&keys[..end]).filter(|_| starts)?;
        Some((end + 1, front))
    });
    let Some((from, front)) = text_at else {
        // "Set a reminder for 5 pm": nothing to be reminded of.
        return None;
    };
    time = time.and(front)?;
    let (words, keys) = (&words[from..], &keys[from..]);

    // The longest ending that is a time.
    let mut end = keys.len();
    if let Some((at, back)) =
        (1..keys.len()).find_map(|at| said(&keys[at..]).map(|back| (at, back)))
    {
        // "send it by 5 pm" says when it is due, not when to remind.
        let due = matches!(
            keys[at - 1],
            "by" | "before" | "after" | "until" | "till" | "from" | "around" | "about" | "since"
        );
        if let Some(both) = time.and(back).filter(|_| !due) {
            time = both;
            end = at;
        }
    }
    // Every day is not once, and only once can be done.
    let repeats = keys.windows(2).any(|pair| {
        pair[0] == "every"
            && matches!(
                pair[1],
                "day"
                    | "morning"
                    | "afternoon"
                    | "evening"
                    | "night"
                    | "week"
                    | "weekday"
                    | "month"
                    | "year"
                    | "hour"
            )
            || pair[0] == "every" && weekday(pair[1]).is_some()
    });
    if repeats || matches!(keys[..end].last(), Some(&("daily" | "weekly" | "monthly"))) {
        return None;
    }
    let text = closing_words(&words[..end]);
    if text.is_empty() {
        return None;
    }
    Some(Reminder {
        text,
        when: time.when(),
    })
}

impl When {
    /// Nobody is woken at 7 in the evening, unless they say so.
    fn in_the_morning(self) -> Self {
        match self {
            Self::At(day, mut clock)
                if day != Some(Day::Tonight) && (1..=11).contains(&clock.hour) =>
            {
                clock.half = clock.half.or(Some(Half::Am));
                Self::At(day, clock)
            }
            when => when,
        }
    }

    /// The moment meant, in Unix milliseconds; `None` when it has passed.
    pub fn moment<Tz: TimeZone>(self, now: &DateTime<Tz>) -> Option<i64> {
        match self {
            Self::In(length) => now
                .timestamp_millis()
                .checked_add(i64::try_from(length.as_millis()).ok()?),
            Self::At(day, clock) => {
                let local = resolve(day, clock, now.naive_local())?;
                // An hour the clocks skip in spring is the one after it.
                now.timezone()
                    .from_local_datetime(&local)
                    .earliest()
                    .or_else(|| {
                        let later = local.checked_add_signed(TimeDelta::hours(1))?;
                        now.timezone().from_local_datetime(&later).earliest()
                    })
                    .map(|moment| moment.timestamp_millis())
            }
        }
    }
}

impl Said {
    /// Both together; nothing may be said twice.
    fn and(self, other: Self) -> Option<Self> {
        fn one<T>(a: Option<T>, b: Option<T>) -> Option<Option<T>> {
            match (a, b) {
                (Some(_), Some(_)) => None,
                (a, b) => Some(a.or(b)),
            }
        }
        Some(Self {
            day: one(self.day, other.day)?,
            clock: one(self.clock, other.clock)?,
            length: one(self.length, other.length)?,
            half: one(self.half, other.half)?,
        })
    }

    fn when(self) -> Option<When> {
        match (self.length, self.clock) {
            (Some(length), None) if self.day.is_none() && self.half.is_none() => {
                Some(When::In(length))
            }
            (None, Some(mut clock)) => {
                match (clock.half, self.half) {
                    (Some(said), Some(part)) if said != part => return None,
                    (None, Some(_)) if clock.hour > 12 || clock.hour == 0 => return None,
                    (half, part) => clock.half = half.or(part),
                }
                Some(When::At(self.day, clock))
            }
            _ => None,
        }
    }
}

/// `keys` when all of them say when, and nothing when there are none.
fn said(keys: &[&str]) -> Option<Said> {
    let mut all = Said::default();
    let mut rest = keys;
    while !rest.is_empty() {
        let (one, used) = one_said(rest)?;
        all = all.and(one)?;
        rest = &rest[used..];
    }
    Some(all)
}

fn one_said(keys: &[&str]) -> Option<(Said, usize)> {
    let day = |day, half, used| {
        let said = Said {
            day: Some(day),
            half,
            ..Said::default()
        };
        Some((said, used))
    };
    let part = |word: &str| match word {
        "morning" => Some(Half::Am),
        "afternoon" | "evening" | "night" => Some(Half::Pm),
        _ => None,
    };
    match keys {
        ["in", rest @ ..] => {
            if let ["the", name, ..] = rest {
                let half = Some(part(name)?);
                return Some((
                    Said {
                        half,
                        ..Said::default()
                    },
                    3,
                ));
            }
            // The longest length, so "an hour and a half" stays whole.
            let (length, used) = (1..=rest.len())
                .rev()
                .find_map(|end| duration(&rest[..end]).map(|length| (length, end)))?;
            let length = Some(length).filter(|length| *length <= LONGEST_TIMER)?;
            return Some((
                Said {
                    length: Some(length),
                    ..Said::default()
                },
                used + 1,
            ));
        }
        // "for tomorrow", "this Friday"
        ["for" | "this", rest @ ..]
            if matches!(rest, ["today" | "tonight" | "tomorrow", ..])
                || rest.first().is_some_and(|name| weekday(name).is_some()) =>
        {
            return one_said(rest).map(|(said, used)| (said, used + 1));
        }
        ["today", ..] => return day(Day::Today, None, 1),
        ["tonight", ..] => return day(Day::Tonight, None, 1),
        ["this", name @ ("morning" | "afternoon" | "evening"), ..] => {
            return day(Day::Today, part(name), 2)
        }
        ["tomorrow", name, ..] if part(name).is_some() => return day(Day::Tomorrow, part(name), 2),
        ["tomorrow", ..] => return day(Day::Tomorrow, None, 1),
        ["on", name, ..] if weekday(name).is_some() => {
            return day(Day::On(weekday(name)?), None, 2)
        }
        [name, ..] if weekday(name).is_some() => return day(Day::On(weekday(name)?), None, 1),
        _ => {}
    }
    let (clock, used) = match keys {
        ["at" | "for", rest @ ..] => {
            let (clock, used, _) = clock(rest)?;
            (clock, used + 1)
        }
        // Without "at", a bare number is no time: "watch channel 5".
        _ => {
            let (clock, used, plain) = clock(keys)?;
            if plain {
                return None;
            }
            (clock, used)
        }
    };
    let said = Said {
        clock: Some(clock),
        ..Said::default()
    };
    Some((said, used))
}

fn weekday(word: &str) -> Option<Weekday> {
    // The whole name: "sun" and "sat" are words too.
    (word.len() >= 6)
        .then(|| word.parse().ok())
        .flatten()
        .filter(|_| word.ends_with("day"))
}

/// The time at the start, how many words it took, and whether it is only a
/// number that could mean anything.
fn clock(keys: &[&str]) -> Option<(Clock, usize, bool)> {
    let at = |hour, minute, half| Clock { hour, minute, half };
    match keys {
        ["noon" | "midday", ..] => return Some((at(12, 0, Some(Half::Pm)), 1, false)),
        ["midnight", ..] => return Some((at(12, 0, Some(Half::Am)), 1, false)),
        _ => {}
    }
    let (hour, minute, mut used, mut plain) =
        around_the_hour(keys).or_else(|| digits(keys.first()?))?;
    // "five thirty", "five oh five", "five o'clock"
    if plain && used == 1 && hour <= 12 && hour > 0 {
        if let Some((minute, more)) = spoken_minutes(&keys[1..]) {
            return finish(keys, hour, minute, 1 + more, false);
        }
        if keys.get(1) == Some(&"o'clock") {
            (used, plain) = (2, false);
        }
    }
    finish(keys, hour, minute, used, plain)
}

/// Reads "am" or "pm" behind the time.
fn finish(
    keys: &[&str],
    hour: u32,
    minute: u32,
    used: usize,
    plain: bool,
) -> Option<(Clock, usize, bool)> {
    let half = match keys.get(used).copied() {
        Some("am" | "a.m") => Some(Half::Am),
        Some("pm" | "p.m") => Some(Half::Pm),
        _ => half_in(keys[used - 1]),
    };
    let behind = usize::from(matches!(
        keys.get(used),
        Some(&("am" | "a.m" | "pm" | "p.m"))
    ));
    if minute > 59 || hour > 23 || (half.is_some() && !(1..=12).contains(&hour)) {
        return None;
    }
    let clock = Clock { hour, minute, half };
    Some((clock, used + behind, plain && half.is_none()))
}

/// "5pm"
fn half_in(word: &str) -> Option<Half> {
    let starts = word.starts_with(|c: char| c.is_ascii_digit());
    match word {
        _ if !starts => None,
        _ if word.ends_with("pm") || word.ends_with("p.m") => Some(Half::Pm),
        _ if word.ends_with("am") || word.ends_with("a.m") => Some(Half::Am),
        _ => None,
    }
}

/// "5", "five", "17:30", "5pm", "530": hour, minute, words, and whether it is
/// only a number.
fn digits(word: &str) -> Option<(u32, u32, usize, bool)> {
    let number = word.trim_end_matches(|c: char| matches!(c, 'a' | 'p' | 'm' | '.'));
    let number = if half_in(word).is_some() {
        number
    } else {
        word
    };
    if let Some((hour, minute)) = number.split_once([':', '.']) {
        let minute = whole(minute).filter(|_| minute.len() == 2)?;
        return Some((whole(hour)?, minute, 1, false));
    }
    let value = number_word(number).or_else(|| whole(number))?;
    if number.len() >= 3 && whole(number).is_some() {
        return Some((value / 100, value % 100, 1, true));
    }
    Some((value, 0, 1, true))
}

/// "thirty", "forty five", "oh five", "15"
fn spoken_minutes(keys: &[&str]) -> Option<(u32, usize)> {
    let value = |word: &str| number_word(word).or_else(|| whole(word).filter(|_| word.len() == 2));
    match keys {
        ["oh" | "o", ones, ..] => number_word(ones)
            .filter(|ones| (1..=9).contains(ones))
            .map(|ones| (ones, 2)),
        [tens, ones, ..]
            if number_word(tens).is_some_and(|tens| tens >= 20)
                && number_word(ones).is_some_and(|ones| (1..=9).contains(&ones)) =>
        {
            Some((number_word(tens)? + number_word(ones)?, 2))
        }
        [one, ..] => value(one)
            .filter(|minutes| (10..=59).contains(minutes))
            .map(|minutes| (minutes, 1)),
        [] => None,
    }
}

/// "half past five", "quarter to 6", "ten past 5"
fn around_the_hour(keys: &[&str]) -> Option<(u32, u32, usize, bool)> {
    let (keys, article) = match keys {
        ["a", rest @ ..] => (rest, 1),
        _ => (keys, 0),
    };
    let [amount, way, hour, ..] = keys else {
        return None;
    };
    let minutes = match *amount {
        "half" => 30,
        "quarter" => 15,
        word => number_word(word)
            .or_else(|| whole(word))
            .filter(|minutes| (1..=29).contains(minutes))?,
    };
    let (hour, minute, _, _) = digits(hour)?;
    if minute != 0 || !(1..=12).contains(&hour) {
        return None;
    }
    let used = article + 3;
    match *way {
        "past" | "after" => Some((hour, minutes, used, false)),
        "to" | "till" if *amount != "half" => Some((
            if hour == 1 { 12 } else { hour - 1 },
            60 - minutes,
            used,
            false,
        )),
        _ => None,
    }
}

/// The moment meant, as the clock on the wall shows it.
///
/// Without "am" or "pm" the next time the clock shows that hour is meant. With
/// a later day, 7 to 11 are in the morning and the others after noon.
fn resolve(day: Option<Day>, clock: Clock, now: NaiveDateTime) -> Option<NaiveDateTime> {
    let today = now.date();
    let at = |date: NaiveDate, hour: u32| {
        NaiveTime::from_hms_opt(hour, clock.minute, 0).map(|time| date.and_time(time))
    };
    let on = |half: Half| match (clock.hour, half) {
        (12, Half::Am) => 0,
        (12, Half::Pm) => 12,
        (hour, Half::Am) => hour,
        (hour, Half::Pm) => hour + 12,
    };
    let sure = match clock.half {
        Some(half) => Some(on(half)),
        None if clock.hour == 0 || clock.hour > 12 => Some(clock.hour),
        None => None,
    };
    let tomorrow = today.checked_add_days(Days::new(1))?;
    // The next moment on that day, when it has one left.
    let next_on = |date: NaiveDate| {
        let hours = match sure {
            Some(hour) => vec![hour],
            None => vec![on(Half::Am), on(Half::Pm)],
        };
        let moments = hours.into_iter().filter_map(|hour| at(date, hour));
        moments.filter(|moment| *moment > now).min()
    };
    let usual = || {
        sure.unwrap_or_else(|| {
            on(if (7..=11).contains(&clock.hour) {
                Half::Am
            } else {
                Half::Pm
            })
        })
    };
    match day {
        None => next_on(today).or_else(|| next_on(tomorrow)),
        Some(Day::Today) => next_on(today),
        Some(Day::Tonight) => {
            let twelve = clock.half.is_none() && clock.hour == 12;
            let hour = sure.unwrap_or_else(|| on(if twelve { Half::Am } else { Half::Pm }));
            // The night goes on after midnight.
            at(if hour < 5 { tomorrow } else { today }, hour).filter(|moment| *moment > now)
        }
        Some(Day::Tomorrow) => at(tomorrow, usual()),
        Some(Day::On(weekday)) => {
            let ahead =
                (weekday.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
            let date = today.checked_add_days(Days::new(ahead.into()))?;
            at(date, usual())
                .filter(|moment| *moment > now)
                .or_else(|| at(date.checked_add_days(Days::new(7))?, usual()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_command::parse::spoken_words;

    /// Friday, 14:30.
    fn now() -> NaiveDateTime {
        "2027-01-01T14:30:00".parse().unwrap()
    }

    /// What is shown, and when: a moment, a length, or why not.
    fn asked(heard: &str) -> Option<(String, String)> {
        let reminder = parse(&spoken_words(heard))?;
        let when = match reminder.when {
            None => "no time".to_string(),
            Some(When::In(length)) => format!("{} s", length.as_secs()),
            Some(When::At(day, clock)) => match resolve(day, clock, now()) {
                Some(moment) => moment.format("%a %H:%M").to_string(),
                None => "passed".to_string(),
            },
        };
        Some((reminder.text, when))
    }

    #[test]
    fn reminders() {
        for (heard, text, when) in [
            (
                "Remind me at 5 p.m. to call the bank.",
                "Call the bank",
                "Fri 17:00",
            ),
            (
                "Remind me to call the bank at 5 PM.",
                "Call the bank",
                "Fri 17:00",
            ),
            (
                "Remind me to call the bank at five.",
                "Call the bank",
                "Fri 17:00",
            ),
            (
                "Remind me to call Dr. Lee at 9.",
                "Call Dr. Lee",
                "Fri 21:00",
            ),
            ("Remind me to stretch at 2", "Stretch", "Sat 02:00"),
            (
                "Please remind me tomorrow at 9 to water the plants.",
                "Water the plants",
                "Sat 09:00",
            ),
            (
                "Remind me to water the plants tomorrow at nine a.m.",
                "Water the plants",
                "Sat 09:00",
            ),
            (
                "Remind me tomorrow to water the plants at 6",
                "Water the plants",
                "Sat 18:00",
            ),
            (
                "Tomorrow at 9:15, remind me to join the call.",
                "Join the call",
                "Sat 09:15",
            ),
            ("Remind me tomorrow morning at 6 to run", "Run", "Sat 06:00"),
            (
                "Remind me about the meeting at 3:30 pm",
                "The meeting",
                "Fri 15:30",
            ),
            (
                "Remind me to take the bread out in 20 minutes.",
                "Take the bread out",
                "1200 s",
            ),
            (
                "Remind me in an hour and a half to stand up",
                "Stand up",
                "5400 s",
            ),
            (
                "In 10 minutes remind me to check the oven",
                "Check the oven",
                "600 s",
            ),
            (
                "Remind me on Monday at 10 to send the invoice",
                "Send the invoice",
                "Mon 10:00",
            ),
            (
                "Remind me to send it on Friday at 5 pm",
                "Send it",
                "Fri 17:00",
            ),
            (
                "Remind me to send it on Friday at 9 am",
                "Send it",
                "Fri 09:00",
            ),
            (
                "Remind me to lock the door tonight at 10",
                "Lock the door",
                "Fri 22:00",
            ),
            ("Remind me at half past four to leave", "Leave", "Fri 16:30"),
            ("Remind me at quarter to 5 to leave", "Leave", "Fri 16:45"),
            ("Remind me at five thirty to leave", "Leave", "Fri 17:30"),
            ("Remind me at 17:00 to leave", "Leave", "Fri 17:00"),
            ("Remind me at 6.45 to leave", "Leave", "Fri 18:45"),
            (
                "Set a reminder for tomorrow at 10 to call Dad",
                "Call Dad",
                "Sat 10:00",
            ),
            ("Remind me this Monday at 11 to pay", "Pay", "Mon 11:00"),
            ("Remind me at 530 pm to leave", "Leave", "Fri 17:30"),
            ("Remind me at noon to eat", "Eat", "Sat 12:00"),
            (
                "Remind me to read chapter 5 at 5 pm",
                "Read chapter 5",
                "Fri 17:00",
            ),
            (
                "Set a reminder to pay rent at 8 pm",
                "Pay rent",
                "Fri 20:00",
            ),
            (
                "Set a reminder for 8 pm to pay rent",
                "Pay rent",
                "Fri 20:00",
            ),
            (
                "Remind me to go to the shop at 6 in the evening",
                "Go to the shop",
                "Fri 18:00",
            ),
        ] {
            let expected = Some((text.to_string(), when.to_string()));
            assert_eq!(asked(heard), expected, "{heard}");
        }
    }

    #[test]
    fn alarms() {
        for (heard, when) in [
            ("Set an alarm for 7 am.", "Sat 07:00"),
            ("Set an alarm for 7", "Fri 19:00"),
            ("Wake me up at 6:30 tomorrow", "Sat 06:30"),
            ("Wake me up at 7 p.m.", "Fri 19:00"),
            ("Wake me up tomorrow morning at 6:30", "Sat 06:30"),
            ("Set a 7 a.m. alarm", "Sat 07:00"),
            ("Set an alarm.", "no time"),
        ] {
            let expected = Some((String::new(), when.to_string()));
            assert_eq!(asked(heard), expected, "{heard}");
        }
    }

    #[test]
    fn a_moment_is_told_in_the_time_of_this_place() {
        let place = chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        let now = place.from_local_datetime(&now()).unwrap();
        let when = |heard| parse(&spoken_words(heard)).unwrap().when.unwrap();
        for (heard, minutes) in [
            ("Remind me at 3:30 pm to leave", Some(60)),
            ("Remind me in 90 minutes to leave", Some(90)),
            ("Remind me today at 9 am to leave", None),
        ] {
            let expected = minutes.map(|minutes: i64| now.timestamp_millis() + minutes * 60_000);
            assert_eq!(when(heard).moment(&now), expected, "{heard}");
        }
    }

    #[test]
    fn without_a_time_it_asks_for_one() {
        for heard in [
            "Remind me to call the bank.",
            "Remind me to call the bank tomorrow",
            "Remind me to send the report by 5 pm",
            "Remind me to watch channel 5",
        ] {
            assert_eq!(asked(heard).expect(heard).1, "no time", "{heard}");
        }
        assert_eq!(asked("Remind me to eat today at 9 am").unwrap().1, "passed");
    }

    #[test]
    fn anything_else_is_none() {
        for heard in [
            "Remind me.",
            "Remind me at 5.",
            "Remind them to call at 5",
            "Remind me to stretch every day at 5",
            "Remind me to stretch every Monday at 5",
            "Set an alarm for 25",
            "Set an alarm for 13 pm",
            "The alarm went off at 7",
            "That reminds me to call at 5",
        ] {
            assert_eq!(asked(heard), None, "{heard}");
        }
    }
}
