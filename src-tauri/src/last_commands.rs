//! Short spoken commands that change the dictation just pasted: "Scratch the
//! last sentence", "Correct Maria to Priya", "Wednesday, not Tuesday", "Make
//! that a list". Pure text rules; `correct_last.rs` finds the text.
//!
//! The command is the whole new recording. "Delete that", "Undo that" and
//! "Replace axios with fetch" are left out on purpose: people say those to a
//! coding assistant, right after a sentence that names the same thing.

use once_cell::sync::Lazy;
use regex::Regex;
use std::ops::Range;

/// The longest a replacement or the words it replaces may be.
const MAX_WORDS: usize = 8;
const NUMBERS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];
/// Words that point at something instead of quoting the last dictation
/// ("Correct the spelling to …", "Fix this, not that").
const POINTERS: &[&str] = &[
    "the", "a", "an", "this", "that", "these", "those", "it", "its", "my", "your", "our", "their",
    "his", "her", "me", "you", "him", "them", "us", "all", "any", "every", "each", "to", "if",
];
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "vs", "etc", "e.g", "i.e", "jr", "sr", "inc", "no",
    "approx",
];

static REMOVE_LAST: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:scratch|delete|remove) (?:the|that) last (?:(\w+) )?(sentence|word|words)$")
        .expect("remove last pattern")
});
static MAKE_LIST: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"^(?:make|turn) that (?:into )?(?:(?:a )?(?:(numbered)|bullet|bulleted|bullet point) list|a list|bullet points|bullets)$",
    )
    .expect("make list pattern")
});
/// A weekday, month, or time of day: what "Change … to …" may swap.
static DATE_OR_TIME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?ix)^(?:
            (?P<day>(?:(?:next|this)\s)?(?:mon|tues|wednes|thurs|fri|satur|sun)day|today|tomorrow|tonight)
          | (?P<month>january|february|march|april|may|june|july|august|september|october|november|december)
          | (?P<time>noon|midnight
              | (?:quarter|half|five|ten|twenty)\s(?:to|past)\s[\w:]+(?:\s?[ap]\.?m\.?)?
              | \w+(?::\d\d)?\s?(?:[ap]\.?m\.?|o'clock)
              | \d{1,2}:\d\d)
        )$",
    )
    .expect("date or time pattern")
});

/// `last` as the command in `said` changes it (empty when nothing is left),
/// or `None` when `said` is no command for it.
pub fn apply(last: &str, said: &str) -> Option<String> {
    let said = said.trim();
    if last.trim().is_empty() || said.is_empty() || said.contains('\n') {
        return None;
    }
    let phrase = said
        .to_lowercase()
        .replace('-', " ")
        .replace(['.', ',', '!', '?', '"', '“', '”'], "");
    let phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    // "That" is the last line of what was pasted.
    let (above, line) = last.split_at(last.rfind(['\n', '\r']).map_or(0, |at| at + 1));

    if let Some(caps) = REMOVE_LAST.captures(&phrase) {
        let count = match caps.get(1).map(|word| word.as_str()) {
            None => 1,
            Some(word) => word
                .parse()
                .ok()
                .or_else(|| NUMBERS.iter().position(|n| *n == word).map(|at| at + 1))?,
        };
        return if &caps[2] == "sentence" {
            (count == 1).then(|| without_last_sentence(last))
        } else {
            // "The last words" does not say how many.
            (caps.get(1).is_some() || &caps[2] == "word").then(|| without_last_words(last, count))
        };
    }
    if let Some(caps) = MAKE_LIST.captures(&phrase) {
        let items = sentences(line);
        if items.len() < 2 {
            return None;
        }
        let rows: Vec<String> = items
            .iter()
            .enumerate()
            .map(|(at, item)| match caps.get(1) {
                Some(_) => format!("{}. {item}", at + 1),
                None => format!("- {item}"),
            })
            .collect();
        return Some(format!("{above}{}", rows.join("\n")));
    }
    let changed = match phrase.as_str() {
        "make that all caps"
        | "put that in all caps"
        | "all caps that"
        | "make that uppercase"
        | "uppercase that" => line.to_uppercase(),
        "make that lowercase"
        | "make that lower case"
        | "put that in lowercase"
        | "lowercase that" => line.to_lowercase(),
        "put that in quotes" | "put that in quotation marks" | "put quotes around that" => {
            format!("\"{line}\"")
        }
        "make that a question" => {
            format!("{}?", line.trim_end_matches(['.', '!', '?', ',', '…', ' ']))
        }
        _ => return swap(last, said).or_else(|| capitalize(last, said)),
    };
    (changed != line).then(|| format!("{above}{changed}"))
}

/// The sentences of `text`, without the spaces between them.
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if !matches!(c, '.' | '!' | '?')
            || !text[end..].chars().next().is_none_or(char::is_whitespace)
        {
            continue;
        }
        let word = text[start..at]
            .split_whitespace()
            .next_back()
            .unwrap_or("")
            .to_lowercase();
        let goes_on = text[end..]
            .trim_start()
            .starts_with(|next: char| next.is_lowercase() || next.is_ascii_digit());
        if c == '.'
            && (ABBREVIATIONS.contains(&word.as_str())
                || (matches!(word.as_str(), "a.m" | "p.m") && goes_on))
        {
            continue;
        }
        found.push(text[start..end].trim());
        start = end;
    }
    found.push(text[start..].trim());
    found.retain(|sentence| !sentence.is_empty());
    found
}

fn without_last_sentence(text: &str) -> String {
    let line = text.rfind(['\n', '\r']).map_or(0, |at| at + 1);
    let Some(sentence) = sentences(&text[line..]).last().copied() else {
        return String::new();
    };
    let at = text.rfind(sentence).unwrap_or(0);
    text[..at].trim_end().to_string()
}

/// Without its last words; no end mark is left, so the next dictation goes on
/// from there.
fn without_last_words(text: &str, count: usize) -> String {
    let mut rest = text.trim_end();
    for _ in 0..count {
        rest = rest
            .trim_end_matches(|c: char| !c.is_whitespace())
            .trim_end();
    }
    rest.trim_end_matches([',', ';', ':']).to_string()
}

/// A word as compared: lowercase, no marks around it, numbers as digits.
fn key(word: &str) -> String {
    let word = word.to_lowercase().replace('’', "'");
    let core = word.trim_matches(|c: char| !c.is_alphanumeric() && !"$€£%+#&@/".contains(c));
    if let Some(at) = NUMBERS.iter().position(|number| *number == core) {
        return (at + 1).to_string();
    }
    match core {
        "a.m" => "am".to_string(),
        "p.m" => "pm".to_string(),
        _ => core.to_string(),
    }
}

/// Where the words of `phrase` stand in `text`, when they do exactly once.
fn find_once(text: &str, phrase: &str) -> Option<Range<usize>> {
    let wanted: Vec<String> = phrase
        .split_whitespace()
        .map(key)
        .filter(|word| !word.is_empty())
        .collect();
    if wanted.is_empty() || wanted.len() > MAX_WORDS || POINTERS.contains(&wanted[0].as_str()) {
        return None;
    }
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let from = word.as_ptr() as usize - text.as_ptr() as usize;
        words.push((from, word, key(word)));
    }
    let mut hits = words.windows(wanted.len()).filter(|window| {
        window
            .iter()
            .zip(&wanted)
            .all(|((_, _, key), wanted)| key == wanted)
    });
    let hit = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    let (first_at, first, _) = &hit[0];
    let (last_at, last, last_key) = &hit[hit.len() - 1];
    let mark = |c: char| !c.is_alphanumeric() && !"$€£%+#&@/".contains(c);
    let start = first_at + (first.len() - first.trim_start_matches(mark).len());
    let mut end = last_at + last.trim_end_matches(mark).len();
    // The period of "p.m." belongs to it.
    if matches!(last_key.as_str(), "am" | "pm")
        && last.contains('.')
        && text[end..].starts_with('.')
    {
        end += 1;
    }
    (start < end).then_some(start..end)
}

fn is_dotted_meridiem(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.ends_with("a.m.") || lower.ends_with("p.m.")
}

/// `said` without the period the recognizer ends it with.
fn unended(said: &str) -> &str {
    if is_dotted_meridiem(said) {
        said
    } else {
        said.trim_end_matches(['.', '!', '?', ',', ' '])
    }
}

/// Which kind of date or time `words` are, if any.
fn date_kind(words: &str) -> Option<&'static str> {
    let caps = DATE_OR_TIME.captures(words.trim())?;
    ["day", "month", "time"]
        .into_iter()
        .find(|kind| caps.name(kind).is_some())
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    let rest = &text[word.len()..];
    (head.eq_ignore_ascii_case(word) && rest.starts_with([' ', ',']))
        .then(|| rest.trim_start_matches([' ', ',']))
}

/// "Correct Maria to Priya", "Change Tuesday to Wednesday" and "Wednesday,
/// not Tuesday".
fn swap(last: &str, said: &str) -> Option<String> {
    let said = unended(said);
    for (verb, dates_only) in [("correct", false), ("change", true)] {
        let Some(rest) = strip_word(said, verb) else {
            continue;
        };
        // "quarter to 2 to quarter to 3": the longest wording that is there.
        return rest
            .rmatch_indices(" to ")
            .filter(|(at, to)| {
                !dates_only
                    || date_kind(&rest[..*at])
                        .is_some_and(|kind| date_kind(&rest[at + to.len()..]) == Some(kind))
            })
            .find_map(|(at, to)| replace(last, &rest[..at], &rest[at + to.len()..], false));
    }
    let said = ["no", "sorry", "oops"]
        .iter()
        .find_map(|cue| strip_word(said, cue))
        .unwrap_or(said);
    let (new, old) = said.split_once(", not ")?;
    // Longer ones are sentences of their own.
    if new.split_whitespace().count() > 4
        || old.split_whitespace().count() > 4
        || new.contains(',')
        || POINTERS.contains(&key(new.split_whitespace().next()?).as_str())
    {
        return None;
    }
    replace(last, old, new, true)
}

fn replace(last: &str, old: &str, new: &str, opened: bool) -> Option<String> {
    let new = new.trim().trim_matches(['"', '“', '”']);
    if new.is_empty() || new.split_whitespace().count() > MAX_WORDS {
        return None;
    }
    let at = find_once(last, old)?;
    let was = &last[at.clone()];
    let first = |text: &str| text.chars().next().unwrap_or(' ');
    let opens = last[..at.start]
        .trim_end_matches(['"', '“', '\'', '-', ' '])
        .chars()
        .next_back()
        .is_none_or(|c| matches!(c, '.' | '!' | '?' | '\n' | '\r'));
    let word = new.split_whitespace().next()?;
    let new = if opens && first(was).is_uppercase() {
        first(new)
            .to_uppercase()
            .chain(new.chars().skip(1))
            .collect()
    } else if opened
        && first(was).is_lowercase()
        && crate::audio_toolkit::text::is_common_word(&word.to_lowercase())
        && !word.chars().skip(1).any(char::is_uppercase)
        && word != "I"
        && date_kind(word).is_none()
    {
        // Its capital came from opening the new recording.
        first(new)
            .to_lowercase()
            .chain(new.chars().skip(1))
            .collect()
    } else {
        new.to_string()
    };
    let after = &last[at.end..];
    // "p.m." ends a sentence with its own period, and "noon" needs one.
    let ends = after.is_empty() || after.trim_start().starts_with(char::is_uppercase);
    let after = match (is_dotted_meridiem(was), is_dotted_meridiem(&new)) {
        (true, false) if ends => format!(".{after}"),
        (_, true) => after.strip_prefix('.').unwrap_or(after).to_string(),
        _ => after.to_string(),
    };
    let changed = format!("{}{new}{after}", &last[..at.start]);
    (changed != last).then_some(changed)
}

/// "Capitalize project falcon".
fn capitalize(last: &str, said: &str) -> Option<String> {
    let rest = strip_word(unended(said), "capitalize")?;
    let at = find_once(last, rest)?;
    let mut start = true;
    let words: String = last[at.clone()]
        .chars()
        .map(|c| {
            let upper = start && c.is_lowercase();
            start = c.is_whitespace();
            if upper {
                c.to_uppercase().next().unwrap_or(c)
            } else {
                c
            }
        })
        .collect();
    let changed = format!("{}{words}{}", &last[..at.start], &last[at.end..]);
    (changed != last).then_some(changed)
}

#[cfg(test)]
mod tests {
    use super::apply;

    fn check(cases: &[(&str, &str, &str)]) {
        for (last, said, expected) in cases {
            assert_eq!(
                apply(last, said).as_deref(),
                Some(*expected),
                "{last} | {said}"
            );
        }
    }

    #[test]
    fn the_last_words_or_sentence_go() {
        check(&[
            (
                "Let's meet on Tuesday. Bring the report.",
                "Scratch the last sentence.",
                "Let's meet on Tuesday.",
            ),
            (
                "Call Dr. Lee at 2 p.m. today. Bring the report",
                "Delete that last sentence",
                "Call Dr. Lee at 2 p.m. today.",
            ),
            (
                "let's meet at 2 pm. bring it",
                "Remove the last sentence.",
                "let's meet at 2 pm.",
            ),
            ("Bring the report.", "Scratch the last sentence.", ""),
            (
                "Hi Sam,\n\nBring it.",
                "Scratch the last sentence.",
                "Hi Sam,",
            ),
            (
                "Let's meet on Tuesday.",
                "Scratch the last word.",
                "Let's meet on",
            ),
            (
                "Let's meet, on Tuesday.",
                "Delete the last two words.",
                "Let's meet",
            ),
            (
                "Let's meet on Tuesday.",
                "Scratch the last 3 words.",
                "Let's",
            ),
            ("Thanks.", "Scratch the last word.", ""),
        ]);
    }

    #[test]
    fn named_words_are_swapped() {
        check(&[
            (
                "Send it to Maria today.",
                "Correct Maria to Priya.",
                "Send it to Priya today.",
            ),
            (
                "Use the cube earnest cluster.",
                "Correct cube earnest to Kubernetes.",
                "Use the Kubernetes cluster.",
            ),
            (
                "Maria is out.",
                "Correct Maria to our lead.",
                "Our lead is out.",
            ),
            (
                "Let's meet on Tuesday.",
                "Change Tuesday to Wednesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "Let's meet at quarter to 2 p.m. today.",
                "Change quarter to 2 to quarter to 3.",
                "Let's meet at quarter to 3 p.m. today.",
            ),
            (
                "Let's meet at 2 p.m.",
                "Change 2 p.m. to 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            (
                "Let's meet at 2 p.m.",
                "Change two p.m. to noon.",
                "Let's meet at noon.",
            ),
            (
                "Meet at 2 p.m. today.",
                "Change 2 p.m. to noon.",
                "Meet at noon today.",
            ),
            ("Meet at noon.", "Change noon to 3 p.m.", "Meet at 3 p.m."),
            (
                "Let's meet on Tuesday.",
                "Wednesday, not Tuesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "Send Maria the notes.",
                "Sorry, Priya, not Maria.",
                "Send Priya the notes.",
            ),
            (
                "Send the report today.",
                "Invoice, not report.",
                "Send the invoice today.",
            ),
        ]);
    }

    #[test]
    fn the_last_line_is_reshaped() {
        check(&[
            (
                "Are you free on Friday.",
                "Make that a question.",
                "Are you free on Friday?",
            ),
            ("Do not ship.", "All caps that.", "DO NOT SHIP."),
            ("Do not ship.", "Make that all-caps.", "DO NOT SHIP."),
            ("DO NOT ship", "Make that lowercase.", "do not ship"),
            ("Ship it.", "Put that in quotes.", "\"Ship it.\""),
            (
                "Hi Sam,\n\nIt works",
                "Make that a question",
                "Hi Sam,\n\nIt works?",
            ),
            (
                "Fix the login. Update the docs. Ship it.",
                "Make that a list.",
                "- Fix the login.\n- Update the docs.\n- Ship it.",
            ),
            (
                "Fix the login. Ship it.",
                "Turn that into a numbered list.",
                "1. Fix the login.\n2. Ship it.",
            ),
            (
                "The project falcon launch is on.",
                "Capitalize project falcon.",
                "The Project Falcon launch is on.",
            ),
        ]);
    }

    #[test]
    fn other_dictations_are_no_commands() {
        for (last, said) in [
            ("The color is wrong.", "Change the color to blue."),
            ("The button is red.", "Change red to blue."),
            ("The timeout is 30.", "Change 30 to 60."),
            ("We use axios here.", "Replace axios with fetch."),
            ("There is a stale file.", "Delete that."),
            ("The last change broke it.", "Undo that."),
            (
                "Check the spelling.",
                "Correct the spelling to British English.",
            ),
            ("Fix that.", "Fix this, not that."),
            ("Tuesday or Tuesday night.", "Change Tuesday to Wednesday."),
            ("Let's meet on Tuesday.", "Change Tuesday to 3 p.m."),
            ("Let's meet on Friday.", "Change Tuesday to Wednesday."),
            ("Let's meet on Tuesday.", "Correct."),
            ("Let's meet on Tuesday.", "That is correct, thanks to you."),
            ("Let's meet on Tuesday.", "Make that a list."),
            ("Let's meet on Tuesday.", "Make that a priority."),
            ("Let's meet on Tuesday.", "Scratch the last words."),
            ("Let's meet on Tuesday.", "The last sentence is wrong."),
            (
                "Let's meet on Tuesday.",
                "I can do Wednesday but, sadly for all of us, not Tuesday.",
            ),
            ("Let's meet on Tuesday.", ""),
            ("", "Scratch the last word."),
        ] {
            assert_eq!(apply(last, said), None, "{last} | {said}");
        }
    }
}
