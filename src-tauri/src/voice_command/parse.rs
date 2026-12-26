//! From the words heard to one command, or none.
//!
//! The whole sentence has to be the command: words left over, a missing number
//! or a second command mean `None`, and nothing happens. Whether an app or a
//! file of that name exists is decided later.

use super::lists::{self, ListCommand};
use super::reminders::{self, Reminder};
use super::sites;
use super::songs::{self, Song};
use super::timers::{Kind, Which};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// 0 to 100.
    SetVolume(u8),
    /// Points up, or down when negative.
    ChangeVolume(i8),
    Mute,
    Unmute,
    Play,
    Pause,
    NextTrack,
    PreviousTrack,
    /// An app, a website, a list or a file, whichever has the name.
    Open(String),
    /// Only an app.
    SwitchTo(String),
    /// An app's window or a website.
    GoTo(String),
    /// Only a website.
    OpenSite(String),
    /// Only a file.
    FindFile(String),
    StartTimer(Duration),
    TimeLeft,
    Remind(Reminder),
    Cancel(Which),
    CancelAll(Kind),
    /// "Stop" alone: what rings.
    Stop,
    /// The timers, alarms and reminders.
    ShowTimers,
    List(ListCommand),
    PlaySong(Song),
    /// The time and the date.
    WhatTime,
    WhatCanISay,
    /// A question about a part of the screen; it is asked after the box.
    AskScreen,
    /// Something to do in the window in front, as it was said.
    InWindow(String),
}

/// What "up" and "down" move without a number.
const VOLUME_STEP: i8 = 10;
pub(super) const LONGEST_TIMER: Duration = Duration::from_secs(24 * 60 * 60);
/// A longer name is a sentence.
const MAX_NAME_WORDS: usize = 6;

const HESITATIONS: &[&str] = &["um", "uh", "uhm", "er", "erm", "hmm"];
const LEAD_INS: &[&[&str]] = &[
    &["please"],
    &["hey"],
    &["ok"],
    &["okay"],
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
];
const CLOSINGS: &[&[&str]] = &[&["please"], &["for", "me"], &["thanks"], &["thank", "you"]];

pub fn parse(heard: &str) -> Option<Command> {
    let spoken = spoken_words(heard);
    let words: Vec<&str> = spoken.iter().map(|word| word.key.as_str()).collect();
    if words.is_empty() {
        return None;
    }
    help(&words)
        .or_else(|| screen(&words))
        .or_else(|| in_window(&spoken).map(Command::InWindow))
        .or_else(|| volume(&words))
        .or_else(|| media(&words))
        .or_else(|| songs::parse(&spoken).map(Command::PlaySong))
        .or_else(|| timer(&words))
        .or_else(|| reminders::parse(&spoken).map(Command::Remind))
        .or_else(|| lists::parse(&spoken).map(Command::List))
        .or_else(|| site(&words))
        .or_else(|| names(&words))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    /// Lowercase, without marks.
    pub key: String,
    /// As heard; empty when the word before it shows both.
    pub shown: String,
}

/// The words as heard, for a reminder or a list: "call Dr. Lee." is
/// "Call Dr. Lee".
pub(super) fn closing_words(words: &[Word]) -> String {
    let shown: Vec<&str> = words
        .iter()
        .map(|word| word.shown.as_str())
        .filter(|shown| !shown.is_empty())
        .collect();
    let marks = |c: char| ".,!?;:-…\"“”".contains(c);
    lists::capital(shown.join(" ").trim_matches(marks).trim())
}

/// The words without marks, hesitations and politeness.
pub(super) fn spoken_words(heard: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for shown in heard.split_whitespace() {
        let word = shown.to_lowercase().replace('’', "'");
        let word =
            word.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '%' | '+' | '#'));
        // "thirty-five" is two number words; "wi-fi" is one name.
        let parts: Vec<&str> = match word.split_once('-') {
            Some((tens, ones)) if number_word(tens).is_some() && number_word(ones).is_some() => {
                vec![tens, ones]
            }
            // "a 10-minute timer"
            Some((count, name))
                if (whole(count).is_some() || number_word(count).is_some())
                    && unit(name).is_some() =>
            {
                vec![count, name]
            }
            _ => vec![word],
        };
        let mut shown = shown;
        let mut push = |key: &str| {
            words.push(Word {
                key: key.to_string(),
                shown: std::mem::take(&mut shown).to_string(),
            })
        };
        for part in parts {
            if let Some(number) = part.strip_suffix('%').filter(|number| !number.is_empty()) {
                push(number);
                push("percent");
            } else if part == "%" {
                push("percent");
            } else if !part.is_empty() && !HESITATIONS.contains(&part) {
                push(part);
            }
        }
    }
    let starts = |words: &[Word], phrase: &[&str]| {
        words.len() >= phrase.len() && phrase.iter().zip(words).all(|(a, b)| *a == b.key)
    };
    while let Some(phrase) = LEAD_INS.iter().find(|phrase| starts(&words, phrase)) {
        words.drain(..phrase.len());
    }
    while let Some(phrase) = CLOSINGS.iter().find(|phrase| {
        words.len() >= phrase.len() && starts(&words[words.len() - phrase.len()..], phrase)
    }) {
        words.truncate(words.len() - phrase.len());
    }
    words
}

fn help(words: &[&str]) -> Option<Command> {
    matches!(
        words,
        ["help"]
            | ["what", "can", "i", "say"]
            | ["what", "can", "you", "do"]
            | ["show", "commands"]
            | ["show", "the" | "me", "commands"]
            | ["show", "me", "the", "commands"]
    )
    .then_some(Command::WhatCanISay)
}

fn screen(words: &[&str]) -> Option<Command> {
    let rest = match words {
        ["look", "at", rest @ ..]
        | ["ask", "about", rest @ ..]
        | ["ask", "a", "question", "about", rest @ ..]
        | ["what's", "on", rest @ ..]
        | ["what", "is", "on", rest @ ..] => rest,
        _ => return None,
    };
    matches!(rest, ["my" | "the" | "this", "screen"]).then_some(Command::AskScreen)
}

/// "In this window, …" or "… in this window": always with "this", so that
/// nothing meant for another command ends here.
fn in_window(words: &[Word]) -> Option<String> {
    let names_it = |words: &[Word]| {
        matches!(
            [0, 1, 2].map(|i| words.get(i).map_or("", |word| word.key.as_str())),
            [
                "in" | "on",
                "this",
                "window" | "app" | "page" | "program" | "form"
            ]
        )
    };
    let request = if names_it(words) {
        &words[3..]
    } else {
        let start = words.len().checked_sub(3)?;
        names_it(&words[start..]).then_some(&words[..start])?
    };
    let request = closing_words(request);
    (!request.is_empty()).then_some(request)
}

fn volume(words: &[&str]) -> Option<Command> {
    use Command::*;
    // "Mute" alone, or with the thing that makes the sound; never the microphone.
    if let [verb @ ("mute" | "unmute"), rest @ ..] = words {
        let sound = matches!(
            rest,
            [] | ["it"]
                | ["sound" | "audio" | "volume" | "speakers"]
                | [
                    "the" | "my",
                    "sound" | "audio" | "volume" | "speakers" | "computer"
                ]
        );
        return sound.then_some(if *verb == "mute" { Mute } else { Unmute });
    }
    match words {
        ["louder"] | ["make", "it", "louder"] => return Some(ChangeVolume(VOLUME_STEP)),
        ["quieter"] | ["make", "it", "quieter" | "softer"] => {
            return Some(ChangeVolume(-VOLUME_STEP))
        }
        ["full" | "maximum" | "max", "volume"] => return Some(SetVolume(100)),
        _ => {}
    }

    // Everything else names the volume, or turns "it" up or down.
    let words = match words {
        ["set" | "change" | "put" | "turn" | "raise" | "lower" | "increase" | "decrease"
        | "reduce", ..] => words,
        ["volume", ..] | ["the", "volume", ..] => words,
        _ => return None,
    };
    let (verb, rest) = match words {
        ["volume", rest @ ..] | ["the", "volume", rest @ ..] => ("set", rest),
        // "turn up the volume"
        ["turn", way @ ("up" | "down"), rest @ ..] => (*way, after_volume(rest)?),
        ["raise" | "increase", rest @ ..] => ("up", after_volume(rest)?),
        ["lower" | "decrease" | "reduce", rest @ ..] => ("down", after_volume(rest)?),
        ["turn", "it", rest @ ..] => ("set", rest),
        [_, rest @ ..] => ("set", after_volume(rest)?),
        [] => return None,
    };
    let (way, rest) = match (verb, rest) {
        ("set", [way @ ("up" | "down"), rest @ ..]) => (Some(*way), rest),
        ("set", rest) => (None, rest),
        (way, rest) => (Some(way), rest),
    };
    match (way, rest) {
        (Some(way), []) => Some(ChangeVolume(signed(way, VOLUME_STEP))),
        (Some(way), ["by", amount @ ..]) => {
            let points = percent(amount).filter(|points| *points > 0)?;
            Some(ChangeVolume(signed(way, points as i8)))
        }
        // "down to 20" names the level itself, whichever way that is.
        (_, ["to" | "at", level @ ..]) => percent(level).map(SetVolume),
        (None, level) => percent(level).map(SetVolume),
        _ => None,
    }
}

fn after_volume<'a>(words: &'a [&'a str]) -> Option<&'a [&'a str]> {
    match words {
        ["the" | "my", "volume" | "sound", rest @ ..] | ["volume" | "sound", rest @ ..] => {
            Some(rest)
        }
        _ => None,
    }
}

fn signed(way: &str, points: i8) -> i8 {
    if way == "up" {
        points
    } else {
        -points
    }
}

fn percent(words: &[&str]) -> Option<u8> {
    let words = match words {
        [rest @ .., "percent"] => rest,
        ["half"] => return Some(50),
        ["full" | "maximum" | "max"] => return Some(100),
        _ => words,
    };
    let (value, used) = count(words)?;
    (used == words.len() && value <= 100).then_some(value as u8)
}

fn media(words: &[&str]) -> Option<Command> {
    const THING: &[&str] = &["music", "song", "track", "video", "podcast"];
    // Nothing, "it", or "(the|this) song".
    let playing = |rest: &[&str]| match rest {
        [] | ["it"] => true,
        [thing] | ["the" | "this" | "my" | "some", thing] => THING.contains(thing),
        _ => false,
    };
    let one = |rest: &[&str]| match rest {
        [] | ["one"] => true,
        [thing] => THING.contains(thing),
        _ => false,
    };
    match words {
        ["pause", rest @ ..] if playing(rest) => Some(Command::Pause),
        // "Stop" alone could mean anything.
        ["stop", rest @ ..] if !rest.is_empty() && *rest != ["it"] && playing(rest) => {
            Some(Command::Pause)
        }
        ["stop", "playing"] => Some(Command::Pause),
        ["play" | "resume" | "unpause", rest @ ..] if playing(rest) => Some(Command::Play),
        ["skip", rest @ ..] if playing(rest) => Some(Command::NextTrack),
        ["next", rest @ ..] if one(rest) => Some(Command::NextTrack),
        ["previous", rest @ ..] if one(rest) => Some(Command::PreviousTrack),
        ["go" | "skip", "back", "a" | "one", thing] if THING.contains(thing) => {
            Some(Command::PreviousTrack)
        }
        ["play" | "skip", "the", way @ ("next" | "previous"), rest @ ..]
        | ["go" | "skip", "to", "the", way @ ("next" | "previous"), rest @ ..]
            if one(rest) && !rest.is_empty() =>
        {
            Some(if *way == "next" {
                Command::NextTrack
            } else {
                Command::PreviousTrack
            })
        }
        _ => None,
    }
}

fn timer(words: &[&str]) -> Option<Command> {
    match words {
        ["how", "long" | "much", rest @ ..] => {
            let rest = match rest {
                ["time", rest @ ..] => rest,
                _ => rest,
            };
            let rest = match rest {
                ["is", rest @ ..] | ["do", "i", "have", rest @ ..] => rest,
                _ => rest,
            };
            return matches!(
                rest,
                ["left"]
                    | ["left", "on", "the" | "my", "timer"]
                    | ["left", "on", "timer"]
                    | ["left", "in", "the" | "my", "timer"]
            )
            .then_some(Command::TimeLeft);
        }
        ["time", "left"] => return Some(Command::TimeLeft),
        ["what", "time" | "day", "is", "it"]
        | ["what", "time" | "day", "is", "it", "now" | "today"]
        | ["what's" | "whats", "the", "time" | "date"]
        | ["what", "is", "the", "time" | "date"]
        | ["what's" | "whats", "today's", "date"]
        | ["what", "is", "today's", "date"]
        | ["tell", "me", "the", "time" | "date"] => return Some(Command::WhatTime),
        ["stop"] | ["stop", "it" | "ringing"] => return Some(Command::Stop),
        ["cancel" | "stop" | "delete" | "clear" | "end" | "remove", rest @ ..] => {
            return cancel(rest);
        }
        ["what", "timers" | "alarms" | "reminders", "do", "i", "have"] => {
            return Some(Command::ShowTimers)
        }
        ["what", "are", rest @ ..] | ["show" | "list", rest @ ..] if all_of(rest).is_some() => {
            return Some(Command::ShowTimers)
        }
        _ => {}
    }
    let rest = match words {
        ["set" | "start" | "create" | "make", rest @ ..] => rest,
        _ => words,
    };
    let rest = match rest {
        // "an hour timer" keeps its "an": that is the hour's count.
        ["a" | "the" | "another", rest @ ..] => rest,
        _ => rest,
    };
    let length = match rest {
        ["timer", "for" | "of" | "to", length @ ..] | ["timer", length @ ..] => length,
        [length @ .., "timer"] => length,
        _ => return None,
    };
    let length = duration(length)?;
    (length <= LONGEST_TIMER).then_some(Command::StartTimer(length))
}

/// "my timers", "all the alarms"
fn all_of(words: &[&str]) -> Option<Kind> {
    let name = match words {
        ["all", "the" | "my", name] | ["all" | "the" | "my", name] => name,
        ["me", "my" | "the", name] | ["me", "all", "my" | "the", name] => name,
        _ => return None,
    };
    match *name {
        "timers" => Some(Kind::Timer),
        "alarms" => Some(Kind::Alarm),
        "reminders" => Some(Kind::Reminder),
        _ => None,
    }
}

fn cancel(words: &[&str]) -> Option<Command> {
    if let Some(kind) = all_of(words) {
        return Some(Command::CancelAll(kind));
    }
    let words = match words {
        ["the" | "my", rest @ ..] => rest,
        _ => words,
    };
    let which = match words {
        ["timer"] => Which::Timer(None),
        ["alarm"] => Which::Alarm,
        ["reminder"] => Which::Reminder(None),
        [length @ .., "timer"] => Which::Timer(Some(duration(length)?)),
        ["reminder", "to" | "about" | "for", name @ ..] | [name @ .., "reminder"]
            if !name.is_empty() =>
        {
            Which::Reminder(Some(name.join(" ")))
        }
        _ => return None,
    };
    Some(Command::Cancel(which))
}

/// "Open the GitHub website": nothing but a website.
fn site(words: &[&str]) -> Option<Command> {
    let rest = match words {
        [word] => return sites::glued(word).map(|it| Command::OpenSite(it.to_string())),
        ["open" | "launch" | "visit", rest @ ..] | ["go", "to", rest @ ..] => rest,
        _ => return None,
    };
    let rest = match rest {
        ["the" | "my", rest @ ..] => rest,
        _ => rest,
    };
    let name = match rest {
        ["website" | "site" | "webpage", "for" | "of" | "called", name @ ..]
        | ["website" | "site" | "webpage", name @ ..]
        | [name @ .., "website" | "site" | "webpage"] => name,
        _ if words[0] == "visit" => rest,
        _ => return None,
    };
    spoken_name(name).map(Command::OpenSite)
}

fn names(words: &[&str]) -> Option<Command> {
    // An app that starts with "file", not a file.
    if let ["open" | "launch" | "start", rest @ ..] | ["switch" | "go", "to", rest @ ..] = words {
        if let ["file", "explorer" | "manager"] | ["the", "file", "explorer" | "manager"] = rest {
            let name = rest[rest.len() - 2..].join(" ");
            return Some(if matches!(words[0], "switch" | "go") {
                Command::SwitchTo(name)
            } else {
                Command::Open(name)
            });
        }
    }
    let (make, name): (fn(String) -> Command, &[&str]) = match words {
        ["open" | "launch" | "start", "the" | "my", "file", rest @ ..]
        | ["open", "file", rest @ ..]
        | ["find" | "locate", "the" | "my", "file", rest @ ..]
        | ["find", "me", rest @ ..]
        | ["find" | "locate", rest @ ..]
        | ["look", "for", rest @ ..]
        | ["where", "is", rest @ ..] => (Command::FindFile, rest),
        ["open", "up", rest @ ..] | ["open" | "launch" | "start", rest @ ..] => {
            (Command::Open, rest)
        }
        ["go", "to", rest @ ..] => (Command::GoTo, rest),
        ["switch", "to" | "over", "to", rest @ ..]
        | ["switch", "to", rest @ ..]
        | ["go", "back", "to", rest @ ..] => (Command::SwitchTo, rest),
        _ => return None,
    };
    spoken_name(name).map(make)
}

/// The name in "the Settings app" or "the file called schema.json".
fn spoken_name(words: &[&str]) -> Option<String> {
    let words = match words {
        ["called" | "named", rest @ ..] => rest,
        _ => words,
    };
    let words = match words {
        ["the" | "my" | "a" | "an", rest @ ..] => rest,
        _ => words,
    };
    let words = match words {
        [name @ .., "app" | "application" | "program" | "file"] if !name.is_empty() => name,
        _ => words,
    };
    const NOT_A_NAME: &[&str] = &[
        "it",
        "this",
        "that",
        "them",
        "these",
        "those",
        "with",
        "to",
        "for",
        "by",
        "at",
        "in",
        "on",
        "of",
        "and",
        "or",
        "from",
        "about",
        "if",
        "when",
        "out",
        "up",
        "down",
        "i",
        "me",
        "you",
        "he",
        "him",
        "she",
        "her",
        "we",
        "us",
        "they",
        "here",
        "there",
        "everyone",
        "everybody",
        "everything",
        "someone",
        "something",
    ];
    if words.is_empty() || words.len() > MAX_NAME_WORDS || NOT_A_NAME.contains(&words[0]) {
        return None;
    }
    Some(words.join(" "))
}

pub(super) fn number_word(word: &str) -> Option<u32> {
    const SMALL: &[&str] = &[
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: &[&str] = &[
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if let Some(value) = SMALL.iter().position(|small| *small == word) {
        return Some(value as u32);
    }
    TENS.iter()
        .position(|tens| *tens == word)
        .map(|index| (index as u32 + 2) * 10)
}

pub(super) fn whole(word: &str) -> Option<u32> {
    // Four digits are plenty, and never overflow what follows.
    if word.is_empty() || word.len() > 4 || !word.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    word.parse().ok()
}

/// A whole number at the start, and how many words it took.
fn count(words: &[&str]) -> Option<(u32, usize)> {
    let first = *words.first()?;
    if let Some(value) = whole(first) {
        return Some((value, 1));
    }
    let next = words.get(1).copied().unwrap_or("");
    if next == "hundred" {
        let hundreds = if first == "a" {
            1
        } else {
            number_word(first).filter(|value| (1..=9).contains(value))?
        };
        let rest = &words[2..];
        let joined = usize::from(rest.first() == Some(&"and"));
        return Some(match below_hundred(&rest[joined..]) {
            Some((value, used)) => (hundreds * 100 + value, 2 + joined + used),
            None => (hundreds * 100, 2),
        });
    }
    below_hundred(words)
}

fn below_hundred(words: &[&str]) -> Option<(u32, usize)> {
    let value = number_word(words.first()?)?;
    if value >= 20 {
        let ones = words.get(1).and_then(|word| number_word(word));
        if let Some(ones) = ones.filter(|ones| (1..=9).contains(ones)) {
            return Some((value + ones, 2));
        }
    }
    Some((value, 1))
}

fn unit(word: &str) -> Option<u32> {
    match word {
        "hour" | "hours" | "hr" | "hrs" => Some(3600),
        "minute" | "minutes" | "min" | "mins" => Some(60),
        "second" | "seconds" | "sec" | "secs" => Some(1),
        _ => None,
    }
}

/// "10 minutes", "an hour and a half", "2 hours and 15 minutes", "1.5 hours".
pub(super) fn duration(words: &[&str]) -> Option<Duration> {
    let mut seconds = 0u32;
    let mut smallest = u32::MAX;
    let mut rest = words;
    while !rest.is_empty() {
        if smallest != u32::MAX {
            if let ["and", after @ ..] = rest {
                rest = after;
            }
        }
        let (length, size, used) = one_length(rest)?;
        // Hours, then minutes, then seconds, each once.
        if size >= smallest {
            return None;
        }
        seconds = seconds.checked_add(length)?;
        smallest = size;
        rest = &rest[used..];
    }
    (seconds > 0).then(|| Duration::from_secs(seconds.into()))
}

/// One amount with its unit: seconds, the unit's own size, words used.
fn one_length(words: &[&str]) -> Option<(u32, u32, usize)> {
    match words {
        ["half", "an" | "a", name, ..] => {
            let size = unit(name).filter(|size| *size > 1)?;
            return Some((size / 2, size, 3));
        }
        ["half", name @ "hour", ..] => return Some((unit(name)? / 2, unit(name)?, 2)),
        ["a", "quarter", "of", "an", "hour", ..] => return Some((900, 3600, 5)),
        ["quarter", "of", "an", "hour", ..] => return Some((900, 3600, 4)),
        ["three", "quarters", "of", "an", "hour", ..] => return Some((2700, 3600, 5)),
        _ => {}
    }
    // "1.5 hours"
    if let Some((whole_part, tenths)) = words.first().and_then(|word| word.split_once('.')) {
        let size = unit(words.get(1)?).filter(|size| *size > 1)?;
        let tenth = whole(tenths).filter(|_| tenths.len() == 1)?;
        return Some((whole(whole_part)? * size + tenth * size / 10, size, 2));
    }
    let (value, used) = match words {
        // "an hour" and "hour" in "for hour and a half"
        ["a" | "an", name, ..] if unit(name).is_some() => (1, 1),
        [name, ..] if *name == "hour" => (1, 0),
        _ => count(words)?,
    };
    // "two and a half hours"
    if let ["and", "a", "half", name, ..] = &words[used..] {
        let size = unit(name).filter(|size| *size > 1)?;
        return Some((value * size + size / 2, size, used + 4));
    }
    let size = unit(words.get(used)?)?;
    // "an hour and a half"
    if let ["and", "a", "half", rest @ ..] = &words[used + 1..] {
        if size > 1 && rest.first().and_then(|word| unit(word)).is_none() {
            return Some((value * size + size / 2, size, used + 4));
        }
    }
    Some((value * size, size, used + 1))
}

#[cfg(test)]
mod tests {
    use super::Command::*;
    use super::{parse, Command, Kind, Which};
    use std::time::Duration;

    fn check(cases: &[(&str, Command)]) {
        for (heard, command) in cases {
            assert_eq!(parse(heard).as_ref(), Some(command), "{heard}");
        }
    }

    fn timer(seconds: u64) -> Command {
        StartTimer(Duration::from_secs(seconds))
    }

    #[test]
    fn volume() {
        check(&[
            ("Volume 30.", SetVolume(30)),
            ("Set the volume to 30%.", SetVolume(30)),
            ("Set the volume to thirty-five percent.", SetVolume(35)),
            ("Please turn the volume down to twenty.", SetVolume(20)),
            ("Volume to zero", SetVolume(0)),
            ("Volume one hundred.", SetVolume(100)),
            ("Set volume at half", SetVolume(50)),
            ("Volume up.", ChangeVolume(10)),
            ("Turn it down, please.", ChangeVolume(-10)),
            ("Turn up the volume", ChangeVolume(10)),
            ("Can you turn the volume up by 20?", ChangeVolume(20)),
            ("Lower the volume by five percent.", ChangeVolume(-5)),
            ("Louder.", ChangeVolume(10)),
            ("Mute.", Mute),
            ("Unmute the sound", Unmute),
        ]);
    }

    #[test]
    fn media() {
        check(&[
            ("Pause.", Pause),
            ("Um, pause the music.", Pause),
            ("Stop the music", Pause),
            ("Play.", Play),
            ("Resume the video.", Play),
            ("Next song.", NextTrack),
            ("Skip this song", NextTrack),
            ("Go to the next track.", NextTrack),
            ("Previous track.", PreviousTrack),
            ("Go back a song.", PreviousTrack),
        ]);
    }

    #[test]
    fn apps_and_files() {
        check(&[
            ("Open Excel.", Open("excel".into())),
            (
                "Hey, can you open the Settings app for me?",
                Open("settings".into()),
            ),
            (
                "Launch Visual Studio Code",
                Open("visual studio code".into()),
            ),
            (
                "Open the budget spreadsheet.",
                Open("budget spreadsheet".into()),
            ),
            ("Switch to Chrome.", SwitchTo("chrome".into())),
            ("Switch over to Word", SwitchTo("word".into())),
            ("Go back to Outlook.", SwitchTo("outlook".into())),
            ("Find my resume.", FindFile("resume".into())),
            ("Find me the tax return.", FindFile("tax return".into())),
            (
                "Open the file called schema.json.",
                FindFile("schema.json".into()),
            ),
            ("Open the File Explorer.", Open("file explorer".into())),
            ("Switch to File Explorer.", SwitchTo("file explorer".into())),
            ("Open Notepad++.", Open("notepad++".into())),
        ]);
    }

    #[test]
    fn timers() {
        check(&[
            ("Set a timer for 10 minutes.", timer(600)),
            ("Set a ten-minute timer", timer(600)),
            ("Set a 10-minute timer", timer(600)),
            ("Timer for an hour and a half.", timer(5400)),
            ("Start a timer for one and a half hours", timer(5400)),
            ("Set a timer for 1.5 hours.", timer(5400)),
            ("Half an hour timer", timer(1800)),
            ("Set a timer for half an hour", timer(1800)),
            ("Set an hour timer", timer(3600)),
            ("Set a timer for 1 hour and 20 minutes.", timer(4800)),
            ("Set a timer for two minutes, thirty seconds.", timer(150)),
            ("Set a timer for 90 seconds", timer(90)),
            ("Set a timer for twenty-five minutes.", timer(1500)),
            ("Timer for a hundred and twenty minutes", timer(7200)),
            ("Set a timer for 24 hours", timer(86400)),
            ("How long is left?", TimeLeft),
            ("How much time is left on the timer?", TimeLeft),
            ("What time is it?", WhatTime),
            ("What's the date?", WhatTime),
            ("What is today's date?", WhatTime),
            ("Cancel the timer.", Cancel(Which::Timer(None))),
            (
                "Cancel the ten minute timer",
                Cancel(Which::Timer(Some(Duration::from_secs(600)))),
            ),
            ("Cancel all timers", CancelAll(Kind::Timer)),
            ("Stop.", Stop),
            ("Stop it!", Stop),
            ("What can I say?", WhatCanISay),
            ("Look at my screen.", AskScreen),
            ("What’s on the screen?", AskScreen),
            ("Ask a question about my screen", AskScreen),
            (
                "In this window, add an event called Team Lunch on Friday.",
                InWindow("Add an event called Team Lunch on Friday".into()),
            ),
            (
                "Please turn on dark mode in this app.",
                InWindow("Turn on dark mode".into()),
            ),
        ]);
    }

    #[test]
    fn anything_else_does_nothing() {
        for heard in [
            "",
            "Please.",
            "I'll open with the budget.",
            "The volume was low.",
            "The volume of the box is 30 liters.",
            "Volume 130.",
            "Volume 30 40",
            "Volume 3.5",
            "Turn it.",
            "Turn it off.",
            "Turn up at nine.",
            "Mute the microphone.",
            "Set the table for 10.",
            "Raise the price by 10 percent.",
            "Next week.",
            "Next, we need the budget.",
            "Pause before the last slide.",
            "Set a timer.",
            "Set a timer for ten.",
            "Set a timer for 25 hours.",
            "Set a timer for zero minutes.",
            "Set a timer for five or six minutes.",
            "Set a timer for 10 minutes and 5 minutes.",
            "Set a timer for tomorrow.",
            "The timer went off after 10 minutes.",
            "How long is the meeting?",
            "Cancel the meeting.",
            "Cancel the order for 10 minutes.",
            "Don't open Excel.",
            "Open it.",
            "Open with the good news.",
            "Close Excel.",
            "Delete my resume.",
            "Shut down the computer.",
            "Where is he?",
            "Open the door and then tell them we are coming in a minute.",
            "Can you?",
            "In this window.",
            "It is in this window somewhere.",
        ] {
            assert_eq!(parse(heard), None, "{heard}");
        }
    }

    #[test]
    fn an_address_heard_as_one_word_still_opens() {
        let site = |address: &str| Some(Command::OpenSite(address.into()));
        assert_eq!(parse("Openwikipedia.org"), site("wikipedia.org"));
        // Not "ai.com".
        assert_eq!(parse("Openai.com"), None);
        assert_eq!(parse("Wikipedia.org"), None);
    }
}
