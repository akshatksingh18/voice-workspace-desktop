//! Spoken self-corrections whose new words line up with the old ones.
//!
//! "Let's meet on Tuesday at 2 p.m. Sorry, Wednesday at 3 p.m." says a weekday,
//! "at" and a time, just as the sentence before does, so the new words take the
//! place of the old ones. `spoken_repair.rs` handles restated sentences and
//! single numbers first; this covers what it leaves:
//!
//! - Values of one kind stand in for each other: days ("Tuesday", "tomorrow"),
//!   parts of the day, times ("noon", "2 p.m."), numbers, dates ("March 3rd",
//!   "the fifth"), amounts ("$50") and, next to a word both have, names and
//!   pronouns ("to John, no, to Jane"). All other words must be the same.
//! - One ordinary word may differ when the words around it agree ("the red one,
//!   sorry, the blue one") or after the same article ("the report, I mean, the
//!   invoice,"), and only after a cue that is no plain "no" or "actually".
//! - A short thing named again after its article or preposition ("the design
//!   doc, sorry, the test plan", "at the office. No, at the cafe.") when that
//!   is all the correction says; "left" and "right" stand in for each other.
//! - As a sentence of its own the correction must be nothing but the new words
//!   ("Sorry, Wednesday."), with the last matching place replaced. "Sorry,
//!   Wednesday works better." stays.
//! - Inside a sentence the old words must stand right before the cue.
//! - "Not 2, 3." changes the 2 when the sentence has one.

use super::spoken_repair::{clock, CORRECTS_A_QUESTION, DAY, NUMBER, UNIT};
use once_cell::sync::Lazy;
use regex::Regex;

/// Cues that clearly correct what was just said.
const CLEAR: &str = r"sorry|i mean|i meant(?:\s+to\s+say)?|or rather|no,?\s+wait|wait,?\s+no|oops|whoops|my bad|correction";

/// The cues a sentence of its own may open with, and the words that lead to
/// the new value ("Actually, let's make it …").
static OPENING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)^(?:(?P<clear>{CLEAR})|(?:actually|no|wait|rather))\b\s*[,:;—–-]?\s*(?:(?:{CLEAR}|actually|no|wait)\b\s*[,:;—–-]?\s*)*"
    ))
    .unwrap()
});

/// Cues that cannot be an apology to the person named: "I mean Jane."
static NAMES_ANOTHER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:i mean|i meant|or rather|no,?\s+wait|wait,?\s+no|correction)\b").unwrap()
});

/// "Let's make it 3", "make that Wednesday": only before a day or a time.
static LEAD: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)^(?:(?:let's|let us|we'll|can we|could we)\s+)?(?:do|say|make (?:it|that)|change (?:it|that) to|move (?:it|that) to)\s+",
    )
    .unwrap()
});

/// A cue inside a sentence, set off by a comma or a dash.
static INLINE_CUE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)\s*(?:,|—|–|\s-)\s*(?:(?P<clear>{CLEAR})|no|actually)\b\s*,?\s+"
    ))
    .unwrap()
});

const ORDINAL: &str = r"(?:\d{1,2}(?:st|nd|rd|th)|(?:twenty|thirty)[\s-](?:first|second|third|fourth|fifth|sixth|seventh|eighth|ninth)|first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|tenth|eleventh|twelfth|thirteenth|fourteenth|fifteenth|sixteenth|seventeenth|eighteenth|nineteenth|twentieth|thirtieth)\b";
const MONTH: &str =
    r"(?:January|February|March|April|May|June|July|August|September|October|November|December)\b";

/// The pieces of a sentence: values of a known kind, else single words.
static PIECE: Lazy<Regex> = Lazy::new(|| {
    let clock = clock();
    Regex::new(&format!(
        r"(?P<ordinal>(?i:\b{ORDINAL}))|(?P<money>[$€£₹]\d[\d,.]*\d|[$€£₹]\d)|(?P<noon>(?i:\b(?:noon|midnight)\b))|(?P<value>(?i:\b(?:{clock})?{NUMBER}(?P<unit>{UNIT})))|(?P<day>(?i:\b(?:{DAY}|(?:today|tomorrow|tonight)\b)))|(?P<month>\b{MONTH})|(?P<part>(?i:\b(?:morning|afternoon|evening)\b))|(?P<word>[\w'’]+)"
    ))
    .unwrap()
});

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Ordinal,
    Money,
    Noon,
    /// A number; true with a unit or clock words.
    Value,
    Day,
    Month,
    Part,
    Pronoun,
    Name,
    Word,
}

struct Piece<'a> {
    kind: Kind,
    text: &'a str,
    unit: &'a str,
    start: usize,
    end: usize,
}

const PRONOUNS: &[&str] = &["i", "you", "he", "she", "it", "we", "they"];
const ARTICLES: &[&str] = &["the", "a", "an", "my", "our", "your", "his", "her", "their"];
/// Small words that lead to a place or a person.
const PREPOSITIONS: &[&str] = &["at", "in", "on", "to", "from", "with", "for", "by"];
/// Opposites that stand in for each other like values.
const DIRECTIONS: &[&[&str]] = &[&["left", "right"], &["north", "south", "east", "west"]];
/// Verbs that make "the test …" a clause instead of the thing meant.
const VERBS: &[&str] = &[
    "is", "are", "was", "were", "broke", "works", "fails", "went", "came", "left", "ran", "has",
    "had", "will", "can", "did", "does", "looks", "seems", "said", "again", "too", "now",
];
const NEGATIVE: &[&str] = &["not", "no", "never", "cannot"];
/// Words that may follow a lone new value inside a sentence. Anything else may
/// start a clause of its own: "I can't today, sorry, tomorrow works".
const MAY_FOLLOW: &[&str] = &[
    "at",
    "in",
    "on",
    "for",
    "with",
    "and",
    "by",
    "because",
    "before",
    "after",
    "from",
    "to",
    "morning",
    "afternoon",
    "evening",
    "night",
    "so",
    "but",
    "or",
    "if",
    "when",
];

fn pieces(text: &str) -> Vec<Piece<'_>> {
    PIECE
        .captures_iter(text)
        .map(|caps| {
            let whole = caps.get(0).unwrap();
            let has = |name: &str| caps.name(name).is_some();
            let lowered = whole.as_str().to_lowercase();
            let kind = if has("ordinal") {
                Kind::Ordinal
            } else if has("money") {
                Kind::Money
            } else if has("noon") {
                Kind::Noon
            } else if has("value") {
                Kind::Value
            } else if has("day") {
                Kind::Day
            } else if has("month") {
                Kind::Month
            } else if has("part") {
                Kind::Part
            } else if PRONOUNS.contains(&lowered.as_str()) {
                Kind::Pronoun
            } else if whole.start() > 0 && lowered.chars().next() != whole.as_str().chars().next() {
                Kind::Name
            } else {
                Kind::Word
            };
            Piece {
                kind,
                text: whole.as_str(),
                unit: caps.name("unit").map_or("", |unit| unit.as_str()),
                start: whole.start(),
                end: whole.end(),
            }
        })
        .collect()
}

/// A capitalized word that opens a correction counts as a name.
fn new_name<'a>(piece: &Piece<'a>) -> Piece<'a> {
    let named = piece.kind == Kind::Word && piece.text.starts_with(char::is_uppercase);
    Piece {
        kind: if named { Kind::Name } else { piece.kind },
        ..*piece
    }
}

/// How two pieces compare.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Pair {
    Same,
    /// Two values of one kind.
    Swap,
    /// Two names or two pronouns: only with a word both sides share.
    Weak,
    /// Two different ordinary words.
    Other,
    No,
}

fn compare(old: &Piece, new: &Piece) -> Pair {
    use Kind::*;
    if old.text.eq_ignore_ascii_case(new.text) {
        return Pair::Same;
    }
    let direction = |piece: &Piece| {
        let word = piece.text.to_lowercase();
        DIRECTIONS
            .iter()
            .position(|group| group.contains(&word.as_str()))
    };
    if direction(old).is_some() && direction(old) == direction(new) {
        return Pair::Swap;
    }
    match (old.kind, new.kind) {
        (Value | Noon, Value | Noon) => {
            let clock_time = |piece: &Piece| {
                let unit = piece.unit.trim().to_lowercase();
                piece.kind == Noon || unit.is_empty() || unit.ends_with(['m', '.', 'k'])
            };
            // "Noon" is a time, so "5 people" cannot stand in for it.
            if (old.kind == Noon || new.kind == Noon) && !(clock_time(old) && clock_time(new)) {
                Pair::No
            } else {
                Pair::Swap
            }
        }
        (a, b) if a == b => match a {
            Ordinal | Money | Day | Month | Part => Pair::Swap,
            Pronoun | Name => Pair::Weak,
            _ => Pair::Other,
        },
        _ => Pair::No,
    }
}

/// What is known about a correction besides its words.
#[derive(Clone, Copy)]
struct Setting {
    /// The cue is more than "no" or "actually".
    clear: bool,
    /// A plain "no" or "actually" after a statement without a "not".
    plain: bool,
    /// Inside the sentence, right after the words it corrects.
    inside: bool,
    /// The cue cannot be an apology ("I mean").
    names: bool,
    /// Nothing follows the new words.
    closed: bool,
}

/// "the design doc" → "the test plan", "at the office" → "at the cafe", "in
/// downloads" → "in documents": a thing of one or two words named again after
/// the same small words.
fn names_again(pairs: &[Pair], new: &[Piece], how: Setting) -> bool {
    let is = |index: usize, list: &[&str]| {
        pairs.get(index) == Some(&Pair::Same)
            && list.contains(&new[index].text.to_lowercase().as_str())
    };
    let placed = is(0, PREPOSITIONS);
    let start = usize::from(placed);
    let article = is(start, ARTICLES);
    let thing = start + usize::from(article);
    let last = new[new.len() - 1].text.to_lowercase();
    if !how.closed
        || thing >= pairs.len()
        || !pairs[thing..]
            .iter()
            .all(|pair| matches!(pair, Pair::Same | Pair::Other))
        || pairs[pairs.len() - 1] != Pair::Other
        || VERBS.contains(&last.as_str())
        || last.ends_with("ed")
    {
        return false;
    }
    match (placed, article, pairs.len() - thing) {
        (true, true, 1) => how.clear || how.plain,
        (false, true, 1) => how.inside && how.plain,
        (_, true, 2) => how.clear && (how.inside || how.names),
        (true, false, 1) => how.clear && (how.inside || how.names),
        _ => false,
    }
}

/// Whether the sentence already denies something ("It's not in the car. No, in
/// the house." answers it).
fn denies(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let word = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        NEGATIVE.contains(&word.as_str()) || word.ends_with("n't") || word.ends_with("n’t")
    })
}

/// Whether the new pieces may replace the old ones, piece for piece.
fn lines_up(old: &[Piece], new: &[Piece], how: Setting) -> bool {
    let (clear, closed) = (how.clear, how.closed);
    let pairs: Vec<Pair> = old.iter().zip(new).map(|(a, b)| compare(a, b)).collect();
    let count = |kind: Pair| pairs.iter().filter(|pair| **pair == kind).count();
    let (same, swap, weak, other) = (
        count(Pair::Same),
        count(Pair::Swap),
        count(Pair::Weak),
        count(Pair::Other),
    );
    if old.len() != new.len() || count(Pair::No) > 0 || swap + weak + other == 0 {
        return false;
    }
    if other > 0 {
        let framed =
            pairs.len() >= 3 && pairs[0] == Pair::Same && pairs[pairs.len() - 1] == Pair::Same;
        let after_article = pairs.len() == 2
            && closed
            && pairs[0] == Pair::Same
            && ARTICLES.contains(&new[0].text.to_lowercase().as_str());
        return (clear && other == 1 && swap + weak == 0 && (framed || after_article))
            || names_again(&pairs, new, how);
    }
    weak == 0 || (same > 0 && weak == 1)
}

/// The new words, with the old unit where only the old number had one.
fn new_words(text: &str, old: &[Piece], new: &[Piece]) -> String {
    let mut out = String::new();
    let mut at = new[0].start;
    for (old, new) in old.iter().zip(new) {
        out.push_str(&text[at..new.start]);
        // "The fifth." as a sentence of its own: the "the" said before stays.
        let same = old.text.eq_ignore_ascii_case(new.text);
        out.push_str(if same { old.text } else { new.text });
        if old.kind == Kind::Value && new.kind == Kind::Value && new.unit.trim().is_empty() {
            out.push_str(old.unit);
        }
        at = new.end;
    }
    out
}

/// `before` + `middle` + `after` with one period where two would meet.
fn join(before: &str, middle: &str, after: &str) -> String {
    let after = match after.strip_prefix('.') {
        Some(rest) if middle.ends_with('.') => rest,
        _ => after,
    };
    format!("{before}{middle}{after}")
}

/// "Let's meet on Tuesday." then "Sorry, Wednesday." → "Let's meet on
/// Wednesday."
pub(super) fn repair_with_fragment(previous: &str, sentence: &str) -> Option<String> {
    let question = previous.trim_end().ends_with('?');
    if question && !CORRECTS_A_QUESTION.is_match(sentence) {
        return None;
    }
    let old = pieces(previous);
    let (new_text, clear) = match OPENING.captures(sentence) {
        Some(cue) => (
            &sentence[cue.get(0).unwrap().end()..],
            cue.name("clear").is_some(),
        ),
        None if sentence.get(..4)?.eq_ignore_ascii_case("not ") => (sentence, true),
        None => return None,
    };
    let repaired = if let Some(rest) = strip_not(new_text) {
        replace_denied(previous, &old, rest)?
    } else {
        let lead = LEAD.find(new_text).map_or(0, |lead| lead.end());
        let new_text = &new_text[lead..];
        let new = pieces(new_text);
        let timed = |kind| matches!(kind, Kind::Value | Kind::Noon | Kind::Day | Kind::Part);
        if new.is_empty() || new[0].start > 0 || (lead > 0 && !timed(new[0].kind)) {
            return None;
        }
        // A comma or a second thought means more than the new value.
        if new_text[..new[new.len() - 1].end].contains(", ") {
            return None;
        }
        let cue = &sentence[..sentence.len() - new_text.len()];
        let how = |closed: bool| Setting {
            clear,
            plain: !clear
                && !question
                && !denies(previous)
                && !cue.to_lowercase().starts_with(['w', 'r']),
            inside: false,
            names: NAMES_ANOTHER.is_match(cue),
            closed,
        };
        let whole = (0..=old.len().checked_sub(new.len()).unwrap_or(0))
            .rev()
            .filter(|&start| start + new.len() <= old.len())
            .find(|&start| lines_up(&old[start..start + new.len()], &new, how(true)))
            .map(|start| (start, new.len()))
            .or_else(|| {
                // "Send it to John. I mean Jane."
                let last = old.last()?;
                (new.len() == 1
                    && last.kind == Kind::Name
                    && compare(last, &new_name(&new[0])) == Pair::Weak
                    && NAMES_ANOTHER.is_match(cue))
                .then_some((old.len() - 1, 1))
            });
        // "We need 5 chairs. Sorry, 6 chairs for the room." goes on past the end.
        let (start, len) = whole.or_else(|| {
            (2..new.len().min(old.len() + 1)).rev().find_map(|len| {
                let start = old.len() - len;
                let ends_same = compare(&old[old.len() - 1], &new[len - 1]) == Pair::Same;
                (ends_same && lines_up(&old[start..], &new[..len], how(false)))
                    .then_some((start, len))
            })
        })?;
        let (old, matched) = (&old[start..start + len], &new[..len]);
        // "5 kilos. Sorry, 5 dollars.": the new unit would land beside the old.
        let (last, meant) = (&old[len - 1], &matched[len - 1]);
        let word_unit = meant.unit.trim().chars().count() > 2 && !meant.unit.ends_with('.');
        let next = previous[last.end..].split_whitespace().next();
        if word_unit && last.unit.trim().is_empty() && next.is_some_and(is_plain_word) {
            return None;
        }
        let mut middle = new_words(new_text, old, matched);
        middle.push_str(new_text[matched[len - 1].end..].trim_end_matches(['.', '!', '?', ' ']));
        join(
            &previous[..old[0].start],
            &middle,
            &previous[old[len - 1].end..],
        )
    };
    let mut repaired = capitalize_like(previous, repaired);
    if !repaired.ends_with(['.', '!', '?']) && previous.ends_with(['.', '!']) {
        repaired.push('.');
    }
    Some(repaired)
}

/// A word that could be a unit: not "today", "at" or a day.
fn is_plain_word(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    pieces(word)
        .first()
        .is_some_and(|piece| piece.kind == Kind::Word)
        && !MAY_FOLLOW.contains(&word.to_lowercase().as_str())
}

fn strip_not(text: &str) -> Option<&str> {
    let head = text.get(..4)?;
    head.eq_ignore_ascii_case("not ").then(|| &text[4..])
}

/// "Not 2, 3." or "Not Tuesday but Wednesday.": the denied value must be in the
/// sentence before.
fn replace_denied(previous: &str, old: &[Piece], rest: &str) -> Option<String> {
    let (denied, meant) = rest.split_once(", ").or_else(|| rest.split_once(" but "))?;
    let (denied, meant) = (pieces(denied), (pieces(meant), meant));
    let (new, new_text) = meant;
    if denied.len() != new.len() || denied.is_empty() || new[0].start > 0 {
        return None;
    }
    let ends = new_text[new[new.len() - 1].end..].trim_matches(['.', '!', ' ']);
    let same = |a: &Piece, b: &Piece| {
        let number =
            |piece: &Piece| piece.text[..piece.text.len() - piece.unit.len()].to_lowercase();
        number(a) == number(b)
    };
    let start = (0..=old.len().checked_sub(denied.len())?)
        .rev()
        .find(|&start| {
            old[start..start + denied.len()]
                .iter()
                .zip(&denied)
                .all(|(a, b)| same(a, b))
        })?;
    let old = &old[start..start + new.len()];
    let how = Setting {
        clear: true,
        plain: false,
        inside: false,
        names: false,
        closed: true,
    };
    if !ends.is_empty() || !lines_up(old, &new, how) {
        return None;
    }
    Some(join(
        &previous[..old[0].start],
        &new_words(new_text, old, &new),
        &previous[old[old.len() - 1].end..],
    ))
}

/// The most pieces a correction inside a sentence may replace.
const MAX_INLINE: usize = 6;

/// "The deadline is March 3rd, sorry, March 5th, at noon." → "The deadline is
/// March 5th at noon."
pub(super) fn repair_inside(sentence: &str) -> String {
    let mut current = sentence.to_string();
    let mut from = 0;
    while let Some(cue) = INLINE_CUE.captures_at(&current, from) {
        let whole = cue.get(0).unwrap();
        let clear = cue.name("clear").is_some();
        let (before, after) = (&current[..whole.start()], &current[whole.end()..]);
        match replace_inside(before, after, clear) {
            Some(repaired) => {
                from = 0;
                current = capitalize_like(sentence, repaired);
            }
            None => from = whole.end(),
        }
    }
    current
}

fn replace_inside(before: &str, after: &str, clear: bool) -> Option<String> {
    let (old, new) = (pieces(before), pieces(after));
    if new.is_empty() || new[0].start > 0 {
        return None;
    }
    (1..=MAX_INLINE.min(old.len()).min(new.len()))
        .rev()
        .find_map(|len| {
            // "No news of Sam, no news of Omar" lists, it does not correct.
            let listed = old.len() > len
                && ["no", "not"].contains(&old[old.len() - len - 1].text.to_lowercase().as_str());
            if !clear && listed {
                return None;
            }
            let (old, matched) = (&old[old.len() - len..], &new[..len]);
            // The old words touch the cue and have no comma among them.
            let adjacent = before[old[len - 1].end..].trim().is_empty();
            let comma = before[old[0].start..].contains(", ")
                || after[..matched[len - 1].end].contains(", ");
            let rest = &after[matched[len - 1].end..];
            let closed = rest
                .trim_start()
                .chars()
                .next()
                .map_or(true, |c| ",.!?;:—–-".contains(c));
            let goes_on = new
                .get(len)
                .is_some_and(|next| MAY_FOLLOW.contains(&next.text.to_lowercase().as_str()));
            let how = Setting {
                clear,
                plain: !clear && !denies(before),
                inside: true,
                names: false,
                closed,
            };
            if !adjacent
                || comma
                || (len == 1 && !closed && !goes_on)
                || !lines_up(old, matched, how)
            {
                return None;
            }
            // The comma that closed the correction goes with it.
            let rest = match rest.trim_start().strip_prefix([',', '—', '–']) {
                Some(rest) => format!(" {}", rest.trim_start()),
                None => rest.to_string(),
            };
            Some(join(
                &before[..old[0].start],
                &new_words(after, old, matched),
                rest.trim_end(),
            ))
        })
}

/// The first letter stays a capital when the sentence began with one.
fn capitalize_like(original: &str, text: String) -> String {
    let mut chars = text.chars();
    match (original.chars().next(), chars.next()) {
        (Some(was), Some(first)) if was.is_uppercase() && first.is_lowercase() => {
            first.to_uppercase().chain(chars).collect()
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::super::spoken_repair::apply_spoken_repairs;

    #[test]
    fn a_correction_replaces_the_words_it_lines_up_with() {
        for (said, expected) in [
            // Days, parts of the day and times.
            (
                "Let's meet on Tuesday. Sorry, Wednesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "Let's meet on Tuesday. No, Wednesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "Can we meet on Tuesday? Sorry, Wednesday.",
                "Can we meet on Wednesday?",
            ),
            ("Let's meet today, sorry, tomorrow.", "Let's meet tomorrow."),
            ("Let's meet today. Sorry, tomorrow.", "Let's meet tomorrow."),
            (
                "Let's meet on Tuesday at 2 p.m. Sorry, Wednesday at 3 p.m.",
                "Let's meet on Wednesday at 3 p.m.",
            ),
            (
                "Let's meet on Tuesday at 2 p.m., sorry, Wednesday at 3 p.m., in the lobby.",
                "Let's meet on Wednesday at 3 p.m. in the lobby.",
            ),
            (
                "Let's meet on Tuesday at 2 p.m. Sorry, Wednesday.",
                "Let's meet on Wednesday at 2 p.m.",
            ),
            (
                "Let's meet tomorrow at 2. Sorry, today at 3.",
                "Let's meet today at 3.",
            ),
            (
                "Let's meet in the morning, sorry, in the afternoon.",
                "Let's meet in the afternoon.",
            ),
            ("Let's meet at noon, sorry, 1 p.m.", "Let's meet at 1 p.m."),
            ("Let's meet at 2 p.m., sorry, noon.", "Let's meet at noon."),
            ("Let's meet at 2 p.m. Sorry, noon.", "Let's meet at noon."),
            (
                "Let's meet on Tuesday. Sorry. Wednesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "The deadline is the third. Sorry. The fifth.",
                "The deadline is the fifth.",
            ),
            // More ways to say it.
            (
                "Let's meet at 2 p.m. I meant 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            (
                "Let's meet at 2 p.m. No, I meant 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            ("Let's meet at 2 p.m. Oops, 3 p.m.", "Let's meet at 3 p.m."),
            ("Let's meet at 2 p.m., oops, 3 p.m.", "Let's meet at 3 p.m."),
            (
                "Let's meet at 2 p.m. My bad, 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            (
                "Let's meet at 2 p.m. today. Sorry, I meant quarter to 3.",
                "Let's meet at quarter to 3 p.m. today.",
            ),
            (
                "Let's meet at 2 p.m. Actually, let's do 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            (
                "Let's meet at 2 p.m. Actually, let's make it Wednesday at 3 p.m.",
                "Let's meet at 2 p.m. Actually, let's make it Wednesday at 3 p.m.",
            ),
            (
                "Let's meet on Monday. Actually, make that Friday.",
                "Let's meet on Friday.",
            ),
            (
                "Let's meet at 2 p.m. Sorry, not 2, 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            ("Let's meet at 2 p.m. Not 2, 3.", "Let's meet at 3 p.m."),
            (
                "Call me on Monday at 2. Not Monday but Friday.",
                "Call me on Friday at 2.",
            ),
            // Dates, amounts and numbered things.
            (
                "The deadline is March 3rd. Sorry, March 5th.",
                "The deadline is March 5th.",
            ),
            (
                "The deadline is March 3rd, sorry, March 5th, at noon.",
                "The deadline is March 5th at noon.",
            ),
            (
                "The deadline is March 3, sorry, April 5.",
                "The deadline is April 5.",
            ),
            (
                "The deadline is the third. Sorry, the fifth.",
                "The deadline is the fifth.",
            ),
            ("It costs $50. Sorry, $60.", "It costs $60."),
            ("It costs $1,250. No, $1,300.", "It costs $1,300."),
            (
                "The meeting is in room 5, sorry, room 6.",
                "The meeting is in room 6.",
            ),
            (
                "We need 5 chairs. Sorry, 6 chairs for the room.",
                "We need 6 chairs for the room.",
            ),
            ("Send it to John. I mean Jane.", "Send it to Jane."),
            // Names and other words, with words around them that agree.
            ("Send it to John, no, to Jane.", "Send it to Jane."),
            (
                "I think he is, sorry, she is coming.",
                "I think she is coming.",
            ),
            (
                "Send the red one, sorry, the blue one.",
                "Send the blue one.",
            ),
            (
                "Send the report, I mean, the invoice, to Sam.",
                "Send the invoice to Sam.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
    }

    #[test]
    fn words_that_only_look_like_a_correction_stay() {
        for prose in [
            "Let's meet on Tuesday. Sorry, Wednesday works better for the team.",
            "I can't come today, sorry, tomorrow works.",
            "I gave it to John. Sorry, Jane.",
            "I gave it to John. I mean it.",
            "I gave it to John. No, Jane.",
            "Is it Monday? No, Tuesday.",
            "I missed the call, sorry, the baby was asleep.",
            "I read the report. No, the invoice.",
            "The font size is 12. Change that to 14.",
            "We met at noon. Sorry, 5 people were late.",
            "She left on Monday. Actually, that was fine.",
            "I am free on Friday. Sorry, I meant to call you.",
            "He said no, he said it twice.",
            "I like it, actually, I love it.",
            "He was late, no, he was early for the next one.",
            "Not Monday, Tuesday.",
            "The office is closed on Monday. Not a problem, thanks.",
            "The first draft is done. Sorry, the second page is missing.",
            "Thank you, sorry, you first.",
            "Oops, my bad.",
            "I can't do Tuesday. Sorry. Wednesday is fine.",
            "Thanks for today. Sorry. The train was late.",
            "We may go in May, or rather not.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }
}
