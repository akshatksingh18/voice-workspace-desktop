//! Spoken numbered lists, as Wispr Flow documents them: dictating numbers or
//! sequence words makes a list, the spoken markers are dropped and the list
//! starts on its own line.
//!
//! "Shopping list number one milk number two eggs" becomes
//! "Shopping list:\n1. Milk\n2. Eggs". Three marker kinds count, each in order
//! from one: "number one" / "number 1" (two items or more), digits the
//! recognizer wrote ("1 Review the budget 2 Plan …", three or more) and
//! "first … second … third" (three or more). Spoken number words alone ("one
//! apple, two pears") and a lone "number one" or "first" stay as prose.

/// Marks the recognizer puts around words.
const MARKS: &[char] = &[',', '.', ';', ':', '!', '?'];

const NUMBER_WORDS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

const ORDINALS: &[&[&str]] = &[
    &["first", "firstly"],
    &["second", "secondly"],
    &["third", "thirdly"],
    &["fourth", "fourthly"],
    &["fifth", "fifthly"],
    &["sixth"],
    &["seventh"],
    &["eighth"],
    &["ninth"],
    &["tenth"],
];

/// Words before "number" or an ordinal that make it prose ("the first day",
/// "a number two pencil", "finished first").
const PROSE_BEFORE: &[&str] = &[
    "the", "a", "my", "your", "his", "her", "our", "their", "its", "this", "that", "each", "every",
    "of", "came", "finished", "placed", "ranked", "rated", "be", "become", "became", "becoming",
    "than", "am", "i'm", "he's", "she's", "we're", "you're", "they're",
];

/// Words after "number one" that make it a rank ("number one in sales",
/// "number one priority").
const NUMBER_PROSE_AFTER: &[&str] = &[
    "in", "on", "priority", "choice", "reason", "fan", "seller", "spot", "rule", "cause", "team",
    "among", "than",
];

/// Words after an ordinal that make it prose ("first of all", "first time").
const ORDINAL_PROSE_AFTER: &[&str] = &[
    "of", "time", "times", "place", "half", "hand", "and", "or", "to", "thing", "came", "is",
    "was", "are", "were",
];

/// First words that make "1 apple, 2 pears and 3 plums" amounts in a sentence.
const SENTENCE_OPENERS: &[&str] = &[
    "i", "we", "you", "he", "she", "they", "it", "there", "in", "on", "at", "after", "with",
    "i've", "we've",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// "number one", "number 1".
    Number,
    /// "1", "2", "3" as the recognizer writes them.
    Digit,
    /// "first", "second", "third".
    Ordinal,
}

impl Kind {
    fn min_items(self) -> usize {
        match self {
            Self::Number => 2,
            Self::Digit | Self::Ordinal => 3,
        }
    }
}

#[derive(Clone, Copy)]
struct Marker {
    kind: Kind,
    value: usize,
    /// First token of the marker.
    start: usize,
    /// Tokens the marker takes.
    len: usize,
}

/// A token without surrounding marks or quotes, lowercased.
fn core(token: &str) -> String {
    token
        .trim_matches(|c: char| MARKS.contains(&c) || "\"'()“”‘’".contains(c))
        .to_lowercase()
}

fn digit_value(word: &str) -> Option<usize> {
    if word.is_empty() || !word.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    word.parse().ok().filter(|value| (1..=20).contains(value))
}

fn number_value(word: &str) -> Option<usize> {
    digit_value(word).or_else(|| {
        NUMBER_WORDS
            .iter()
            .position(|number| *number == word)
            .map(|index| index + 1)
    })
}

fn ordinal_value(word: &str) -> Option<usize> {
    ORDINALS
        .iter()
        .position(|forms| forms.contains(&word))
        .map(|index| index + 1)
}

fn find_markers(tokens: &[&str]) -> Vec<Marker> {
    let words: Vec<String> = tokens.iter().map(|token| core(token)).collect();
    let mut markers = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let word = words[at].as_str();
        let before = at.checked_sub(1).map_or("", |i| words[i].as_str());
        if word == "number" && !tokens[at].ends_with(MARKS) && !PROSE_BEFORE.contains(&before) {
            let after = words.get(at + 2).map_or("", String::as_str);
            if let Some(value) = words
                .get(at + 1)
                .and_then(|next| number_value(next))
                .filter(|_| !NUMBER_PROSE_AFTER.contains(&after))
            {
                markers.push(Marker {
                    kind: Kind::Number,
                    value,
                    start: at,
                    len: 2,
                });
                at += 2;
                continue;
            }
        }
        if let Some(value) = digit_value(word) {
            markers.push(Marker {
                kind: Kind::Digit,
                value,
                start: at,
                len: 1,
            });
        } else if let Some(value) = ordinal_value(word) {
            let after = words.get(at + 1).map_or("", String::as_str);
            if !PROSE_BEFORE.contains(&before) && !ORDINAL_PROSE_AFTER.contains(&after) {
                markers.push(Marker {
                    kind: Kind::Ordinal,
                    value,
                    start: at,
                    len: 1,
                });
            }
        }
        at += 1;
    }
    markers
}

/// The first run of one kind counting up from one, long enough to be a list.
fn find_run(markers: &[Marker]) -> Option<Vec<Marker>> {
    let mut best: Option<Vec<Marker>> = None;
    for kind in [Kind::Number, Kind::Digit, Kind::Ordinal] {
        let mut run: Vec<Marker> = Vec::new();
        for marker in markers.iter().filter(|marker| marker.kind == kind) {
            if marker.value == 1 {
                if run.len() >= kind.min_items() {
                    break;
                }
                run = vec![*marker];
            } else if run
                .last()
                .is_some_and(|last| marker.value == last.value + 1)
            {
                run.push(*marker);
            }
        }
        if run.len() >= kind.min_items()
            && best
                .as_ref()
                .is_none_or(|best| run[0].start < best[0].start)
        {
            best = Some(run);
        }
    }
    best
}

/// An item's words without the recognizer's joining marks and a trailing
/// "and" / "or", with a capital first letter.
fn clean_item(tokens: &[&str]) -> Option<String> {
    let mut words: Vec<String> = tokens.iter().map(|token| token.to_string()).collect();
    loop {
        let last = words.last_mut()?;
        let trimmed = last.trim_end_matches([',', ';', ':']);
        let trimmed = trimmed.strip_suffix('.').unwrap_or(trimmed).to_string();
        if trimmed.eq_ignore_ascii_case("and") || trimmed.eq_ignore_ascii_case("or") {
            words.pop();
            continue;
        }
        if trimmed.is_empty() {
            words.pop();
            continue;
        }
        *last = trimmed;
        break;
    }
    if !words
        .iter()
        .any(|word| word.chars().any(char::is_alphanumeric))
    {
        return None;
    }
    let first = &mut words[0];
    if !first.chars().skip(1).any(char::is_uppercase) {
        let mut chars = first.chars();
        if let Some(letter) = chars.next() {
            *first = letter.to_uppercase().chain(chars).collect();
        }
    }
    Some(words.join(" "))
}

/// Whether digits name parts or amounts in a sentence rather than items:
/// "Chapter 1 is long, chapter 2 …", "I ate 1 apple, 2 pears and 3 plums".
fn counts_things(tokens: &[&str], run: &[Marker]) -> bool {
    if run[0].kind != Kind::Digit {
        return false;
    }
    let before = |marker: &Marker| marker.start.checked_sub(1).map(|i| core(tokens[i]));
    let label = before(&run[0]);
    let labelled =
        label.is_some() && run.iter().all(|marker| before(marker) == label) && run[0].start < 4;
    let plural = |marker: &Marker| {
        tokens.get(marker.start + 1).is_some_and(|word| {
            let word = core(word);
            word.ends_with('s') || matches!(word.as_str(), "people" | "men" | "women" | "children")
        })
    };
    let amounts = SENTENCE_OPENERS.contains(&core(tokens[0]).as_str())
        && run[0].start > 0
        && !plural(&run[0])
        && run[1..].iter().all(plural);
    labelled || amounts
}

/// Turns a spoken numbered list into "1. …" lines after its lead-in.
pub fn format_numbered_list(text: &str) -> String {
    if text.contains('\n') {
        return text.to_string();
    }
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let Some(run) = find_run(&find_markers(&tokens)) else {
        return text.to_string();
    };
    if counts_things(&tokens, &run) {
        return text.to_string();
    }

    let mut lines = Vec::with_capacity(run.len() + 1);
    let lead = tokens[..run[0].start].join(" ");
    let lead = lead.trim_end_matches([',', ';', ':']);
    if !lead.is_empty() {
        if lead.ends_with(['.', '!', '?']) {
            lines.push(lead.to_string());
        } else {
            lines.push(format!("{lead}:"));
        }
    }
    for (index, marker) in run.iter().enumerate() {
        let from = marker.start + marker.len;
        let to = run.get(index + 1).map_or(tokens.len(), |next| next.start);
        let Some(item) = clean_item(&tokens[from..to]) else {
            return text.to_string();
        };
        lines.push(format!("{}. {item}", index + 1));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inputs are the recognizer's actual output for the lab's spoken list
    /// clips.
    #[test]
    fn spoken_lists_are_numbered() {
        for (heard, written) in [
            (
                "Shopping list number 1 Milk number 2 Eggs Number 3 Bread.",
                "Shopping list:\n1. Milk\n2. Eggs\n3. Bread",
            ),
            (
                "Agenda for tomorrow 1 Review the budget 2 Plan the launch 3 Hire a designer.",
                "Agenda for tomorrow:\n1. Review the budget\n2. Plan the launch\n3. Hire a designer",
            ),
            (
                "Here are the steps. First, install the app second sign in third start dictating.",
                "Here are the steps.\n1. Install the app\n2. Sign in\n3. Start dictating",
            ),
            (
                "3 things to remember Number 1 Be early, number 2 bring the badge and number 3 smile.",
                "3 things to remember:\n1. Be early\n2. Bring the badge\n3. Smile",
            ),
            (
                "Three things to remember number one be early, number two bring the badge, and number three smile.",
                "Three things to remember:\n1. Be early\n2. Bring the badge\n3. Smile",
            ),
            (
                "My priorities are first the launch, second, the hiring, and third, the budget.",
                "My priorities are:\n1. The launch\n2. The hiring\n3. The budget",
            ),
            (
                "Steps number one, open settings. Number two, turn on sync. Number three, restart.",
                "Steps:\n1. Open settings\n2. Turn on sync\n3. Restart",
            ),
            (
                "Number one call the bank number two email iPhone support",
                "1. Call the bank\n2. Email iPhone support",
            ),
        ] {
            assert_eq!(format_numbered_list(heard), written, "{heard}");
        }
    }

    #[test]
    fn prose_with_numbers_stays() {
        for text in [
            "We finished number one in the rankings.",
            "First we need to talk, then we can decide.",
            "I have two dogs and one cat.",
            "He came in first and she came in second.",
            "I bought one apple, two pears and three plums.",
            "The first day was slow, the second was busy.",
            "First of all, second of all, third of all.",
            "Room 1 is on floor 2.",
            "Version 2 replaced version 1 last week.",
            "Our number one goal is a number two pencil.",
            "Number one number two",
            "He is number one in maths and number two in science.",
            "Better number one in a village than number two in a city.",
            "I ate 1 apple, 2 pears and 3 plums.",
            "In 1 week, 2 people did 3 tasks.",
            "Chapter 1 is long, chapter 2 is short, chapter 3 is fine.",
            "First came Tom, second came Ann, third came Bob.",
            "The plan is to rank number one first.",
            "Line one\nline two",
        ] {
            assert_eq!(format_numbered_list(text), text, "{text}");
        }
    }
}
