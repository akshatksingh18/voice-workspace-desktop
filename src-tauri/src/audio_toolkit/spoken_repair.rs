//! Spoken self-correction within one recording, without a language model.
//!
//! "Let's meet at 7 pm. Sorry, let's meet at 6 pm." becomes "Let's meet at
//! 6 pm." Only a clear, explicit repair changes anything:
//!
//! - A sentence that opens with a cue ("Sorry,", "I mean,", "Actually,", "No
//!   wait,", "Correction:") replaces the sentence before it only when it
//!   restates it: both share at least two words at the start and end, and the
//!   words that differ are short. "Actually" also needs the change to be a
//!   number or a negation, because it so often just starts a sentence.
//! - "Scratch that." on its own removes the sentence before it, and "Scratch
//!   that, book the train." replaces it, as does "Scratch that book the
//!   train." without the comma when it opens like the sentence. "Never mind."
//!   and "Forget that." on their own remove it too, but only with more said
//!   after them and not after a question ("Can you send it? Never mind. I
//!   found it." stays).
//! - Inside a sentence, a value and the value meant swap in place: a number
//!   ("7 pm, sorry, 6 pm", "coffee at 2 actually 3"; "5 pm, actually 6" keeps
//!   the "pm"), a weekday ("Tuesday, actually Wednesday", "Tuesday no actually
//!   Wednesday") or a name ("flying
//!   to Boston, sorry, Denver", "invite Priya, or rather Maya, to the call").
//!   A name is a capitalized word after a lowercase one, and only "I mean",
//!   "or rather", "no wait", "correction" and "sorry" with a comma swap it,
//!   so "Thanks John, sorry I missed it" stays.
//! - A number said again on its own after a cue ("Actually, wait, 11:30." or
//!   "No, 6.") replaces the last number of the sentence before (after a
//!   question only with a cue that is no answer, such as "Sorry"). Numbers said as words count too ("five thousand", the
//!   recognizer's "eleven: thirty").
//!   Clock times count whole ("quarter to 2 p.m. today. Sorry, quarter to 3
//!   p.m. today."), and words after the new number are fine when they repeat
//!   the sentence's own or only say when ("3 p.m. tomorrow").
//! - A greeting or lead-in before a comma does not hide a restatement: "Hi
//!   Sam, let's meet at 2. Sorry, let's meet at 3." keeps "Hi Sam,".
//! - A false start with no cue, "Let's meet at the, let's meet in the lobby."
//!   or "I want to, I want to ship it today.", keeps only the restart: the
//!   sentence's first two words come again within eight words, right after a
//!   word that cannot end a thought ("the", "to", "of", …), and nothing before
//!   that is followed by a comma ("The same Sydney, with the same luck."
//!   stays). Words the restart repeats keep the fragment's lowercase spelling
//!   when the recognizer capitalizes them ("the Let's Meet in").
//!   "I am" and "I'm" count as the same words. When the restart says more of
//!   the start again, the start may also end in a word like "like" or, where
//!   the recognizer wrote a capital, in any word ("So I am looking for
//!   something like So I'm looking for a pattern"), and it may be a sentence of
//!   its own ("Let's meet at the. Let's meet in the lobby.").
//! - A phrase said twice in a row mid-sentence keeps one copy: "we need to we
//!   need to finish" → "we need to finish". Only three or four words ending
//!   in a word that cannot end a thought ("to", "the", "of", …), or two such
//!   small words ("in the in the"), and no mark inside either copy, so "from
//!   time to time to see" and "a coward, a coward" stay. Over the same 43,164
//!   book sentences it changed none.
//!
//! - Other corrections that line up with the words before them ("on Tuesday.
//!   Sorry, Wednesday.", "$50. No, $60.") are in `aligned_repair.rs`.
//!
//! A cue without punctuation after it ("Sorry I missed it"), one inside a
//! sentence ("She said sorry, …") or a sentence about something else stays as
//! spoken. The unedited recognition stays in History for recovery.

use super::aligned_repair::{repair_inside, repair_with_fragment};
use once_cell::sync::Lazy;
use regex::{Captures, Regex};

/// Cues that open a repair. Longer ones first so "no wait" wins over "no".
const STRONG_CUES: &[&str] = &[
    "let me rephrase",
    "or rather",
    "correction",
    "no wait",
    "wait no",
    "i mean",
    "sorry",
    "whoops",
    "oops",
    "my bad",
    "rather",
    "wait",
];
const WEAK_CUES: &[&str] = &["actually"];
/// Cues that withdraw the previous sentence without a replacement.
const DROP_CUES: &[&str] = &["scratch that", "strike that", "delete that"];
/// Cues that withdraw it only as a sentence of their own with more after it.
const SOFT_DROP_CUES: &[&str] = &["never mind", "nevermind", "forget that"];
/// Cues that may follow the first one ("Actually, wait, …", "Wait, no, …").
const FOLLOW_CUES: &[&str] = &["no", "wait", "sorry", "actually", "i mean"];

/// Cues that may stand as a sentence of their own before the number meant.
const LONE_CUES: &[&str] = &["sorry", "i mean", "no wait", "wait no", "or rather"];

const NEGATIONS: &[&str] = &[
    "not", "don't", "dont", "never", "no", "doesn't", "isn't", "won't", "can't", "cannot",
];

const NUMBER_WORDS: &[&str] = &[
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
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "half",
    "noon",
    "midnight",
];

/// Most words that may differ between a sentence and its restatement.
const MAX_CHANGED_WORDS: usize = 4;

/// A number with an optional unit, then a cue, then the number meant instead.
/// Number words may run together ("five thousand", "twenty-five", and the
/// recognizer's "eleven: thirty" for a time).
pub(super) const NUMBER: &str = r"(?:(?:\d{3}[\s-])?\d{3}[\s-]\d{4}\b|\d[\d:.,]*\d|\d|(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|thousand|million)\b(?:(?:\s+|-|:\s*)(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|thousand|million)\b)*)";
pub(super) const UNIT: &str = r"(?:\s*(?:a\.m\.|p\.m\.|am|pm)|\s+(?:o'clock|percent|milliseconds?|seconds?|minutes?|hours?|days?|weeks?|months?|years?|dollars?|rupees?|euros?|cents?|kilometers?|kilometres?|meters?|metres?|miles?|feet|inches|gigabytes?|megabytes?|items?|people))?%?";

/// "7 pm, sorry, 6 pm," or "7 pm—sorry, 6 pm—", and without commas for the
/// clearer cues: "at 2 actually 3", "four actually make it six".
static INLINE_REPAIR: Lazy<Regex> =
    Lazy::new(|| inline_repair(&clock(), NUMBER, UNIT, &format!(r"\s+{WHEN}")));

/// What may stand before the hour, or before a range's second number: "quarter
/// to", "half past", "ten past", "2 to".
pub(super) fn clock() -> String {
    format!(
        r"(?:(?:a\s+)?(?:quarter|half)\s+(?:to|past|after|before|till|of)|{NUMBER}\s+(?:minutes?\s+)?(?:to|past|till|until))\s+"
    )
}

/// The day or part of the day said after a time.
const WHEN: &str = r"(?:(?:on\s+)?(?:today|tomorrow|tonight|monday|tuesday|wednesday|thursday|friday|saturday|sunday)(?:\s+(?:morning|afternoon|evening|night))?|(?:this|in the)\s+(?:morning|afternoon|evening)|at night)\b";

/// A small word said again before the new value: "at 2, sorry, at 3".
const PREPOSITION: &str = r"(?:at|on|by|for|around)\s+";

/// "…, no one", "…, no two people": no comma after "no".
static NO_ONE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)[,—–-]\s*no\s+(?:one|two|three)\b[^,]*$").unwrap());
/// Another correction right after the last one.
static CUE_FOLLOWS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:no|sorry|i mean|or rather|wait|actually)\s*,?\s+(?:no\s*,?\s+)?(?:\w+\s+)?(?:\d|[a-z]+day\b)").unwrap()
});

/// The days of the week, which a repair swaps like numbers.
pub(super) const DAY: &str = r"(?:monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b";

/// "Tuesday, actually Wednesday" or "Tuesday sorry, Wednesday".
static DAY_REPAIR: Lazy<Regex> = Lazy::new(|| inline_repair("", DAY, "", ""));

/// "to Boston, sorry, Denver" or "invite Priya, or rather Maya, to": a name in
/// mid-sentence (after a lowercase word), a clear cue, then the name meant.
/// "Thanks John, sorry I missed it" and "told Maya, sorry, that" stay.
static NAME_REPAIR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?P<before>\b[a-z][\w']*,?\s+)[A-Z][a-z]+(?:\s+[A-Z][a-z]+)?\s*(?:,|—|–|\s-)\s*(?i:sorry\s*,|i mean|or rather|no wait|wait no|correction\s*[,:]?)\s*,?\s+(?P<new>[A-Z][a-z]+(?:\s+[A-Z][a-z]+)?)\b(?P<end>\s*(?:,|—|–|\s-\s?)\s*)?",
    )
    .unwrap()
});

/// A value with its unit, a cue, then the value meant instead.
fn inline_repair(clock: &str, value: &str, unit: &str, when: &str) -> Regex {
    // "no" before or after another cue makes it clear too: "Tuesday no
    // actually Wednesday", "at 7 no wait 8", "Tuesday wait no Thursday".
    let clear = r"(?:no\s*,?\s+)?(?:(?:actually\s*,?\s+)?(?:make (?:it|that)|sorry|i mean|or rather|wait(?:\s*,?\s+no)?)|(?:or\s+)?actually)";
    Regex::new(&format!(
        r"(?i)\b(?P<old_clock>{clock})?(?P<old>{value})(?P<old_unit>{unit})(?P<old_when>{when})?(?:\s*(?:,|—|–|\s-)\s*(?:{clear}|no|rather)|\s+(?:{clear}))\s*,?\s+(?P<again>{PREPOSITION})?(?P<new_cur>[$€£₹])?(?P<new_clock>{clock})?(?P<new>{value})(?P<new_unit>{unit})(?P<new_when>{when})?(?P<end>\s*(?:,|—|–|\s-\s?)\s*)?"
    ))
    .unwrap()
}

/// A sentence that is only cues and a number, with at most four words after it:
/// "Actually, wait, 11:30.", "No, 6 pm." or "Sorry, quarter to 3 p.m. today."
static NUMBER_FRAGMENT: Lazy<Regex> = Lazy::new(|| {
    let clock = clock();
    Regex::new(&format!(
        r"(?i)^(?:(?:actually|sorry|i meant|i mean|no|wait|or rather|rather|make (?:it|that)|oops|whoops|my bad|correction)\b\s*[,:;—–-]?\s*)+(?P<again>{PREPOSITION})?(?P<clock>{clock})?(?P<number>{NUMBER})(?P<unit>{UNIT})(?P<tail>(?:\s+[\w']+){{0,4}})\s*[.!?]?$"
    ))
    .unwrap()
});

/// Cues that correct a question instead of answering it: "At 2? Sorry, 3."
/// but not "Is it 9? No, 10."
pub(super) static CORRECTS_A_QUESTION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:sorry|i mean|i meant|or rather|no,?\s+wait|wait,?\s+no|make|oops|whoops|my bad|correction)\b").unwrap()
});

/// A number with its clock words and unit, anywhere in a sentence.
static NUMBER_IN_TEXT: Lazy<Regex> = Lazy::new(|| {
    let clock = clock();
    Regex::new(&format!(
        r"(?i)\b(?P<clock>{clock})?(?P<number>{NUMBER})(?P<unit>{UNIT})"
    ))
    .unwrap()
});

/// Words that only say when, at the start of the text.
static WHEN_AT_START: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"(?i)^\s+{WHEN}")).unwrap());

/// "p.m. Monday." goes on after the period of "p.m."
static DAY_ENDS_CLAUSE: Lazy<Regex> =
    Lazy::new(|| Regex::new(&format!(r"(?i)^\s+{DAY}\s*[.,!?]")).unwrap());

/// Applies the clear spoken repairs in an English transcript.
pub fn apply_spoken_repairs(text: &str) -> String {
    let sentences = split_sentences(text);
    let mut kept: Vec<String> = Vec::new();
    let mut skip = false;
    for (index, sentence) in sentences.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        if sentences
            .get(index + 1)
            .is_some_and(|next| is_false_start_of(sentence, next))
        {
            continue;
        }
        let sentence = repair_inside(&repair_mid_sentence(&repair_inline(&drop_mid_sentence(
            &repair_unmarked(&drop_false_start(&drop_restarts(&drop_repeated_phrase(
                sentence,
            )))),
        ))));
        let more = index + 1 < sentences.len();
        if let Some(repaired) = kept
            .last()
            .and_then(|previous| repair_number_fragment(previous, &sentence))
        {
            *kept.last_mut().unwrap() = repaired;
            continue;
        }
        // "At 2 p.m. Sorry. Quarter to 3.": the cue as a sentence of its own.
        if let Some(repaired) = kept.last().and_then(|previous| {
            let cue = sentence.strip_suffix('.')?;
            let next = sentences.get(index + 1)?;
            LONE_CUES
                .iter()
                .any(|word| cue.eq_ignore_ascii_case(word))
                .then(|| {
                    let joined = format!("Sorry, {next}");
                    repair_number_fragment(previous, &joined)
                        .or_else(|| repair_with_fragment(previous, &joined))
                })?
        }) {
            *kept.last_mut().unwrap() = repaired;
            skip = true;
            continue;
        }
        let previous = kept.last().map(String::as_str);
        match (previous, match_cue(&sentence)) {
            (Some(_), Some((Cue::Drop, rest))) if rest.trim().is_empty() => {
                kept.pop();
            }
            // "Scratch that, book the train."
            (Some(_), Some((Cue::Drop, rest))) => {
                *kept.last_mut().unwrap() = capitalize_first(rest);
            }
            (Some(previous), Some((Cue::SoftDrop, _)))
                if more && !previous.trim_end().ends_with('?') =>
            {
                kept.pop();
            }
            (Some(previous), Some((cue @ (Cue::Strong | Cue::Weak), rest)))
                if restated_from(previous, rest, cue).is_some() =>
            {
                let start = restated_from(previous, rest, cue).unwrap_or_default();
                *kept.last_mut().unwrap() = replace_from(previous, start, rest);
            }
            // "Scratch that book the train." as the recognizer writes it,
            // without the comma: only when the rest opens like the sentence
            // before ("Scratch that book off the list." stays).
            (Some(previous), None)
                if unpunctuated_drop(&sentence).is_some_and(|rest| opens_alike(previous, rest)) =>
            {
                let rest = unpunctuated_drop(&sentence).unwrap_or_default();
                *kept.last_mut().unwrap() = capitalize_first(rest);
            }
            (Some(previous), _) => match repair_with_fragment(previous, &sentence) {
                Some(repaired) => *kept.last_mut().unwrap() = repaired,
                None => kept.push(sentence),
            },
            _ => kept.push(sentence),
        }
    }
    kept.join(" ")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cue {
    Strong,
    Weak,
    Drop,
    SoftDrop,
}

/// Sentences with their end punctuation. A period followed by a letter or
/// digit ("3.30", "p.m") does not end one, nor does the one in "2 p.m. today".
fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut start = 0;
    for (index, c) in text.char_indices() {
        let end = index + c.len_utf8();
        let rest = &text[end..];
        if matches!(c, '.' | '!' | '?')
            && rest.chars().next().map_or(true, char::is_whitespace)
            && !goes_on_after_am_pm(&text[start..end], rest)
        {
            sentences.push(text[start..end].trim().to_string());
            start = end;
        }
    }
    sentences.push(text[start..].trim().to_string());
    sentences.retain(|sentence| !sentence.is_empty());
    sentences
}

/// Whether the period that ends `before` belongs to "a.m." or "p.m." with the
/// sentence going on: a lowercase word that is not a cue, or a closing weekday.
fn goes_on_after_am_pm(before: &str, rest: &str) -> bool {
    let lowered = before.to_lowercase();
    if !lowered.ends_with("a.m.") && !lowered.ends_with("p.m.") {
        return false;
    }
    let next = rest.trim_start();
    let opens_with_cue = [
        STRONG_CUES,
        WEAK_CUES,
        DROP_CUES,
        SOFT_DROP_CUES,
        &["no", "make"],
    ]
    .iter()
    .flat_map(|cues| cues.iter())
    .any(|cue| next.starts_with(cue));
    (next.starts_with(char::is_lowercase) && !opens_with_cue) || DAY_ENDS_CLAUSE.is_match(rest)
}

/// The cue a sentence opens with and the text after it. A repair cue must be
/// followed by punctuation ("Sorry, …"); "Sorry I missed it" is an apology.
fn match_cue(sentence: &str) -> Option<(Cue, &str)> {
    let lists = [
        (Cue::Drop, DROP_CUES),
        (Cue::SoftDrop, SOFT_DROP_CUES),
        (Cue::Strong, STRONG_CUES),
        (Cue::Weak, WEAK_CUES),
    ];
    for (cue, words) in lists {
        for word in words.iter() {
            let Some(head) = sentence.get(..word.len()) else {
                continue;
            };
            if !head.eq_ignore_ascii_case(word) {
                continue;
            }
            let after = &sentence[word.len()..];
            let next = after.chars().next();
            let punctuated = next.is_some_and(|c| matches!(c, ',' | ':' | ';' | '—' | '–' | '-'));
            let whole = after
                .trim_matches(|c: char| c.is_ascii_punctuation())
                .is_empty();
            let drop = matches!(cue, Cue::Drop | Cue::SoftDrop);
            if cue == Cue::SoftDrop && !whole {
                continue;
            }
            if punctuated || (drop && whole) {
                let rest = skip_follow_cues(after);
                let rest = if drop && whole { "" } else { rest };
                return Some((cue, rest));
            }
        }
    }
    None
}

/// The text after a drop cue that has no punctuation after it: "Scratch that
/// book the train." → "book the train."
fn unpunctuated_drop(sentence: &str) -> Option<&str> {
    DROP_CUES.iter().find_map(|word| {
        let head = sentence.get(..word.len())?;
        let after = &sentence[word.len()..];
        (head.eq_ignore_ascii_case(word) && after.starts_with(char::is_whitespace))
            .then(|| after.trim_start())
    })
}

/// Whether two sentences open with the same two words ("Book the flight" and
/// "book the train").
fn opens_alike(previous: &str, repair: &str) -> bool {
    let (old, new) = (words(previous), words(repair));
    old.len() >= 2 && new.len() >= 2 && old[..2] == new[..2]
}

/// The text after a cue, without the punctuation and any further cues:
/// ", wait, no, send it" → "send it".
fn skip_follow_cues(after: &str) -> &str {
    let separator = |c: char| c.is_whitespace() || ",:;—–-".contains(c);
    let mut rest = after.trim_start_matches(separator);
    'more: loop {
        for word in FOLLOW_CUES {
            let Some(head) = rest.get(..word.len()) else {
                continue;
            };
            let next = rest[word.len()..].chars().next();
            if head.eq_ignore_ascii_case(word)
                && next.is_some_and(|c| matches!(c, ',' | ':' | ';' | '—' | '–' | '-'))
            {
                rest = rest[word.len()..].trim_start_matches(separator);
                continue 'more;
            }
        }
        return rest;
    }
}

/// "The call is at 9." then "Actually, wait, 11:30." → "The call is at 11:30."
/// The new number keeps the old unit unless it brings its own. Words after it
/// must repeat the sentence's own ("today") or only say when.
fn repair_number_fragment(previous: &str, sentence: &str) -> Option<String> {
    if previous.trim_end().ends_with('?') && !CORRECTS_A_QUESTION.is_match(sentence) {
        return None;
    }
    let fragment = NUMBER_FRAGMENT.captures(sentence.trim())?;
    let last = NUMBER_IN_TEXT
        .captures_iter(previous)
        .filter(|caps| {
            let end = caps.get(0).unwrap().end();
            !previous[end..].starts_with(char::is_alphanumeric)
        })
        .last()?;
    let whole = last.get(0).unwrap();
    let before = &previous[..whole.start()];
    if !says_again(before, group(&fragment, "again")) {
        return None;
    }

    let after = &previous[whole.end()..];
    let tail = &fragment["tail"];
    let (when, after) = if words(after).starts_with(&words(tail)) {
        ("", after)
    } else if WHEN_AT_START
        .find(tail)
        .is_some_and(|m| m.end() == tail.len())
    {
        // "at 2 p.m. today. Sorry, 3 p.m. tomorrow."
        match WHEN_AT_START.find(after) {
            Some(old) => (tail, &after[old.end()..]),
            None if words(after).is_empty() => (tail, after),
            None => return None,
        }
    } else {
        return None;
    };

    let new_unit = &fragment["unit"];
    // "5 kilos. Sorry, 5 dollars.": the old unit is one not known here, so
    // the new one would land beside it.
    let half_a_day = |unit: &str| unit.ends_with(['m', '.', '%']);
    if !new_unit.trim().is_empty()
        && !half_a_day(&new_unit.to_lowercase())
        && last["unit"].trim().is_empty()
        && !words(after).is_empty()
        && WHEN_AT_START.find(after).is_none()
    {
        return None;
    }
    let unit = if new_unit.trim().is_empty() {
        &last["unit"]
    } else {
        new_unit
    };
    let clock = clock_words(before, group(&last, "clock"), group(&fragment, "clock"));
    let mut value = format!("{clock}{}", &fragment["number"]);
    if !before.trim().is_empty() {
        value = lowercase_first(&value);
    }
    let mut repaired = format!("{before}{value}{unit}{when}{after}");
    if !repaired.ends_with(['.', '!', '?']) && previous.ends_with(['.', '!']) {
        repaired.push('.');
    }
    Some(repaired)
}

/// The text of an optional group, empty when it took no part.
fn group<'a>(caps: &'a Captures, name: &str) -> &'a str {
    caps.name(name).map_or("", |found| found.as_str())
}

/// Whether a small word said again before the new value is the one before the
/// old value ("at 2, sorry, at 3"), or none was said.
fn says_again(before: &str, again: &str) -> bool {
    again.is_empty() || words(before).last() == words(again).first()
}

/// The clock words for the new value: its own ("quarter to"), else the old
/// ones. "From 2 to 3, sorry, quarter to 4" keeps where the range starts.
fn clock_words(before: &str, old: &str, new: &str) -> String {
    let lowered = new.to_lowercase();
    let part_of_hour = lowered.contains("quarter") || lowered.contains("half");
    let in_range = words(before).last().is_some_and(|word| word == "from");
    if new.is_empty() || (in_range && part_of_hour) {
        format!("{old}{new}")
    } else {
        new.to_string()
    }
}

/// Words that cannot end a thought, so a fragment ending in one was abandoned.
const DANGLING: &[&str] = &[
    "the", "a", "an", "my", "our", "your", "their", "to", "at", "of", "for", "with", "from", "into",
];

/// Small words that may open a repeated two-word phrase ("in the in the").
const SMALL_WORDS: &[&str] = &[
    "in", "on", "at", "to", "of", "for", "with", "from", "into", "the", "a", "an", "is", "it's",
    "i", "we", "you", "they", "it", "he", "she", "and", "but", "so", "that", "i'm", "we're",
    "you're", "they're", "there's",
];

/// Small words nobody means to say twice in a row. "In in", "is is", "that
/// that" and "had had" can be meant.
const SAID_ONCE: &[&str] = &[
    "the", "a", "an", "to", "of", "and", "we", "i", "my", "our", "your", "their", "with", "from",
    "he", "she", "they", "i'm", "it's", "we're", "he's", "she's", "they're", "there's",
];

/// "The problem is is that …": after these the second "is" is a slip, unlike
/// "What it is is …".
const SLIPS_BEFORE_IS: &[&str] = &[
    "problem", "thing", "issue", "question", "point", "reason", "fact", "truth", "idea", "goal",
    "plan", "trouble", "answer", "concern",
];

/// What a question opens with.
const ASKING: &[&str] = &[
    "did", "do", "does", "can", "could", "would", "will", "should", "is", "are", "has", "have",
];

/// Openings people say twice on purpose.
const SAID_TWICE: &[&str] = &[
    "i know", "let's go", "i do", "i am", "it is", "we are", "you are",
];

/// Openings that say nothing yet, so a comma or period after one is only the
/// pause before it is said again ("I think, I think we should go").
const CUT_SHORT: &[&str] = &[
    "i think",
    "i want",
    "i need",
    "we should",
    "we need",
    "can you",
    "can we",
    "could you",
    "could we",
    "do you",
    "did you",
    "would you",
    "what if",
    "how do",
];

/// "a friend of a friend of a friend", "a guy who knows a guy who knows": a
/// noun with its "a" said round and round is a chain, not a slip.
fn chained(phrase: &[&str]) -> bool {
    let small = |word: &str| {
        [SMALL_WORDS, OPENERS, UNFINISHED]
            .iter()
            .any(|list| list.contains(&word))
    };
    phrase.iter().any(|word| ["a", "an"].contains(word))
        && (["a", "an"].contains(&phrase[0]) || !small(phrase[0]))
}

/// "we need to we need to finish" → "we need to finish": an unfinished phrase
/// said again right away keeps its first copy.
fn drop_repeated_phrase(sentence: &str) -> String {
    let mut tokens: Vec<&str> = sentence.split_whitespace().collect();
    let bare = |token: &str| {
        token
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
            .to_lowercase()
    };
    let unfinished = |phrase: &[String]| {
        DANGLING.contains(&phrase[phrase.len() - 1].as_str())
            && (phrase.len() > 2 || SMALL_WORDS.contains(&phrase[0].as_str()))
            && !chained(&phrase.iter().map(String::as_str).collect::<Vec<_>>())
    };
    // "I think I think we should go", "can we can we move it": the start of a
    // thought said twice, with the rest of it to come. Only where a sentence
    // starts: "if we fall we fall" is meant.
    let stuttered = |phrase: &[String], rest: &[String]| {
        OPENERS.contains(&phrase[0].as_str())
            && rest.len() >= 2
            && !SAID_TWICE.contains(&phrase.join(" ").as_str())
    };
    // "Did the build, did the build pass?": three or more words of a question.
    let asked_again = |phrase: &[String], rest: &[String]| {
        phrase.len() >= 3 && ASKING.contains(&phrase[0].as_str()) && !rest.is_empty()
    };
    let starts_sentence = |before: &[String]| {
        before.iter().all(|word| {
            [LEAD_INS, HESITATIONS]
                .iter()
                .any(|list| list.contains(&word.as_str()))
        })
    };
    let mut changed = false;
    // "we we need to to fix the the bug", "two two thousand": a small word said
    // twice, or a number before "hundred" or "thousand".
    let mut index = 0;
    while index + 1 < tokens.len() {
        let (one, two) = (bare(tokens[index]), bare(tokens[index + 1]));
        let plain = tokens[index].ends_with(char::is_alphanumeric);
        let counts = tokens
            .get(index + 2)
            .is_some_and(|next| ["hundred", "thousand", "million"].contains(&bare(next).as_str()));
        let slip =
            one == "is" && index > 0 && SLIPS_BEFORE_IS.contains(&bare(tokens[index - 1]).as_str());
        if plain
            && one == two
            // "My my! Don't you look handsome!"
            && !(one == "my" && tokens[index + 1].ends_with(['!', ',']))
            && (SAID_ONCE.contains(&one.as_str())
                || slip
                || (counts && NUMBER_WORDS.contains(&one.as_str())))
        {
            tokens.remove(index + 1);
            changed = true;
        } else {
            index += 1;
        }
    }
    'search: loop {
        let lowered: Vec<String> = tokens.iter().map(|token| bare(token)).collect();
        for n in [4usize, 3, 2] {
            if tokens.len() < 2 * n {
                continue;
            }
            for i in 0..=tokens.len() - 2 * n {
                let (first, second) = (&lowered[i..i + n], &lowered[i + n..i + 2 * n]);
                if first != second
                    || first.iter().any(String::is_empty)
                    || first.iter().all(|word| word == &first[0])
                    || !(unfinished(first)
                        || (starts_sentence(&lowered[..i])
                            && (stuttered(first, &lowered[i + 2 * n..])
                                || asked_again(first, &lowered[i + 2 * n..]))))
                {
                    continue;
                }
                // A mark inside either copy means it was said on purpose.
                let marked = tokens[i..i + 2 * n - 1]
                    .iter()
                    .any(|token| token.ends_with(|c: char| !c.is_alphanumeric() && c != '\''));
                let paused = starts_sentence(&lowered[..i])
                    && tokens[i + n - 1].ends_with(',')
                    && !tokens[i..i + n - 1]
                        .iter()
                        .any(|token| ends_with_mark(token))
                    && !tokens[i + n..i + 2 * n]
                        .iter()
                        .any(|token| ends_with_mark(token))
                    && ((CUT_SHORT.contains(&first.join(" ").as_str())
                        && tokens.len() > i + 2 * n + 1)
                        || asked_again(first, &lowered[i + 2 * n..]));
                if marked && !paused {
                    continue;
                }
                if paused {
                    tokens[i + n - 1] = tokens[i + n - 1].trim_end_matches(',');
                }
                for _ in 0..n {
                    tokens.remove(i + n);
                }
                changed = true;
                continue 'search;
            }
        }
        break;
    }
    if changed {
        tokens.join(" ")
    } else {
        sentence.to_string()
    }
}

/// What a preposition can lead to: "It depends on how you …".
const ASKED_ABOUT: &[&str] = &["what", "how", "why", "where", "when", "who", "which"];

/// Words a "like" hangs after: "something like", "it was like".
const LIKE_AFTER: &[&str] = &[
    "something",
    "anything",
    "things",
    "stuff",
    "is",
    "was",
    "are",
    "were",
    "be",
    "it",
    "looks",
    "look",
    "feels",
    "feel",
    "seems",
    "sounds",
    "just",
    "and",
    "but",
    "so",
    "know",
    "of",
];

/// The longest fragment a false start may leave before the restart.
const MAX_FALSE_START_WORDS: usize = 8;

/// The longest one when the restart says four or more of its words again.
const MAX_LONG_FALSE_START_WORDS: usize = 12;

/// Words that also leave a fragment hanging, but only when the restart says
/// three of its words again ("I am looking for something like I'm looking for").
const HANGING: &[&str] = &[
    "like", "about", "in", "on", "by", "some", "any", "every", "very", "really", "should", "would",
    "could", "might", "must",
];

/// The ones a comma may follow: "something like, …" was left there, "… that he
/// writes on; …" was not.
const PAUSED_ON: &[&str] = &["like", "should", "would", "could", "might", "must"];

/// Determiners: a sentence of its own never ends in one ("Let's meet at the.").
const DETERMINERS: &[&str] = &["the", "a", "an", "my", "our", "your", "their"];

/// Words that tie more to a noun: "a feature where", "someone who".
const TYING: &[&str] = &["where", "which", "who", "whose", "whom", "that", "when"];

/// Nouns that need no "a" or "the" before them.
const BARE_NOUNS: &[&str] = &[
    "something",
    "someone",
    "somebody",
    "anything",
    "anyone",
    "everything",
    "everyone",
    "people",
    "things",
    "one",
    "ones",
];

/// Words a thought is still on its way after, unlike "it" or "on" ("I love
/// it, I love it so much", "turn it on, turn it on now").
const UNFINISHED: &[&str] = &[
    "the", "a", "an", "my", "our", "your", "their", "its", "some", "any", "every", "to", "of",
    "for", "with", "from", "into", "during", "within", "between", "at", "about", "like", "as",
    "than", "where", "which", "who", "whose", "that", "when", "because", "if", "and", "or", "but",
    "so", "while", "is", "are", "was", "were", "am", "be", "been", "has", "have", "had", "will",
    "would", "can", "could", "should", "might", "must", "not", "i", "we", "he", "she", "they",
];

/// Of those, the ones that also end a clause: "What we need to do is, we need
/// to …", "the way it was, …".
const ENDS_A_CLAUSE: &[&str] = &[
    "will", "is", "are", "was", "were", "am", "be", "been", "has", "have", "had", "that", "so",
    "i", "we", "he", "she", "they",
];

/// Small words nobody says twice on purpose, even with a pause between.
/// "Whatever it is, is fine", "come on, on you go" and "you, you" can be meant.
const STUTTERED: &[&str] = &[
    "the", "a", "an", "my", "our", "your", "their", "to", "of", "for", "with", "from", "into",
    "at", "in", "and", "but", "or", "because", "if", "which", "i", "we", "he", "she", "they",
    "have", "can", "could", "would", "should", "will", "i'm", "it's", "that's", "there's", "we're",
    "you're", "they're", "he's", "she's", "i've", "we've", "you've", "they've", "i'll", "don't",
    "didn't", "can't",
];

/// Small words that complete a thought ("I love him, I love him so much").
const COMPLETING: &[&str] = &["him", "her", "me", "us", "them", "up", "out", "off", "down"];

/// Words that open a clause of their own: "such as it is, it is true".
const OF_ITS_OWN: &[&str] = &[
    "as", "what", "whatever", "wherever", "however", "how", "though", "than", "said", "says", "nor",
];

/// Who a clause is about. Right after a noun it describes that noun: "the
/// product I sell, I sell mostly to shops".
const SUBJECTS: &[&str] = &["i", "we", "you", "he", "she", "they", "it"];

/// What a clause may follow without describing it ("I think it was, it was").
const THINKING: &[&str] = &[
    "think",
    "thought",
    "know",
    "knew",
    "guess",
    "say",
    "said",
    "mean",
    "hope",
    "believe",
    "feel",
    "see",
    "suppose",
    "sure",
    "wish",
    "bet",
    "then",
    "now",
    "well",
    "yeah",
    "yes",
    "no",
    "okay",
    "actually",
    "maybe",
    "basically",
];

/// What says more about a thing just named.
const STATING: &[&str] = &[
    "is", "are", "was", "were", "has", "have", "had", "will", "would", "can", "could", "should",
    "does", "did",
];

/// Further words that go on about a thing just named: "the mirror, the mirror
/// looks", "the beach, the beach comes to you".
const GOES_ON: &[&str] = &[
    "may", "might", "must", "shall", "do", "just", "always", "never", "also", "still", "often",
    "then", "said", "says", "comes", "came", "goes", "went", "looks", "chose", "became", "becomes",
    "makes", "made", "took", "takes", "gave", "gives", "got", "gets", "keeps", "kept", "needs",
    "wants", "knows", "knew", "thinks", "thought", "told", "ran", "runs", "fell", "began", "left",
    "saw", "sees", "works", "seems", "feels", "felt", "found", "lost", "won", "broke", "stood",
];

/// Words that open a clause the main one follows after a comma: "When it
/// rains, it rains", "If we lose the war, the war goes on".
const SUBORDINATE: &[&str] = &[
    "when", "whenever", "if", "as", "while", "after", "before", "once", "wherever", "where",
    "since", "until", "unless", "because", "though", "although", "time", "that", "whatever",
    "whoever",
];

/// "The more you have, the more you want."
const COMPARED: &[&str] = &[
    "more", "less", "fewer", "better", "longer", "faster", "bigger", "harder", "older", "higher",
    "sooner", "closer",
];

/// Hedges a restart may follow: "We should probably, we should ask first".
const HEDGES: &[&str] = &[
    "probably",
    "definitely",
    "really",
    "just",
    "basically",
    "maybe",
    "also",
    "always",
    "still",
];

/// Said between other words; the words after them are no second try.
const ASIDES: &[&str] = &["you know", "i mean"];

/// Words that join two like clauses on purpose ("I want to eat and I want to
/// sleep", "what you see is what you get"), so what follows is no restart.
const JOINING: &[&str] = &[
    "and", "or", "but", "nor", "so", "because", "as", "than", "if", "that", "what", "when",
    "while", "until", "before", "after", "is", "are", "was", "were", "not", "then",
];

/// Lead-ins a restart may leave out or add ("So I am looking for a, I'm
/// looking for the lobby").
const LEAD_INS: &[&str] = &[
    "so", "and", "but", "well", "okay", "ok", "now", "yeah", "yes",
];

/// What a restarted thought opens with. "The top of the hill to the top of the
/// tree" is no restart.
const OPENERS: &[&str] = &[
    "i", "we", "you", "he", "she", "it", "they", "this", "that", "there", "let's", "can", "could",
    "would", "should", "will", "do", "does", "did", "is", "are", "what", "how", "why", "where",
    "when", "who", "please", "maybe", "if",
];

/// A word as it is compared: bare, lowercase, and a contraction in full ("I'm"
/// and "I am" are the same start).
fn said_words(token: &str) -> Vec<String> {
    let word = token
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .to_lowercase()
        .replace('’', "'");
    match word.as_str() {
        "i'm" => return vec!["i".into(), "am".into()],
        "can't" | "cannot" => return vec!["can".into(), "not".into()],
        "won't" => return vec!["will".into(), "not".into()],
        "let's" => return vec![word],
        _ => {}
    }
    for (ending, full) in [
        ("n't", "not"),
        ("'re", "are"),
        ("'ve", "have"),
        ("'ll", "will"),
    ] {
        if let Some(stem) = word.strip_suffix(ending).filter(|stem| !stem.is_empty()) {
            return vec![stem.to_string(), full.into()];
        }
    }
    if let Some(stem) = word
        .strip_suffix("'s")
        .filter(|stem| OPENERS.contains(stem))
    {
        return vec![stem.to_string(), "is".into()];
    }
    vec![word]
}

/// How many words two starts share, and over how many tokens each says them
/// (the shorter of the two counts).
fn shared_start(one: &[Vec<String>], other: &[Vec<String>]) -> (usize, usize) {
    let count = one
        .iter()
        .flatten()
        .zip(other.iter().flatten())
        .take_while(|(a, b)| a == b)
        .count();
    let tokens = |side: &[Vec<String>]| {
        let mut left = count;
        side.iter()
            .take_while(|words| {
                let whole = words.len() <= left;
                left = left.saturating_sub(words.len());
                whole
            })
            .count()
    };
    (count, tokens(one).min(tokens(other)))
}

/// Whether these words stop at a word that ties more to a noun ("a new feature
/// where"), so what it ties never came.
fn stops_at_tie(words: &[&str]) -> bool {
    let Some((last, rest)) = words.split_last() else {
        return false;
    };
    TYING.contains(last)
        && (rest.last().is_some_and(|word| BARE_NOUNS.contains(word))
            || rest
                .iter()
                .rev()
                .skip(1)
                .take(2)
                .any(|word| DETERMINERS.contains(word)))
}

/// A thought broken off and said again anywhere in a sentence: "it was during
/// the, during the war", "I need a plan that I need a plan which works".
fn drop_restarts(sentence: &str) -> String {
    let mut tokens: Vec<String> = sentence.split_whitespace().map(str::to_string).collect();
    let mut changed = false;
    while let Some((start, said, again)) = find_restart(&tokens) {
        // "at the, At The door": the first try's small letters stay.
        for (one, other) in said.iter().zip(&again) {
            if !tokens[*one].chars().any(char::is_uppercase) {
                tokens[*other] = tokens[*other].to_lowercase();
            }
        }
        tokens.drain(start..again[0]);
        changed = true;
    }
    if !changed {
        return sentence.to_string();
    }
    let text = tokens.join(" ");
    if sentence.starts_with(char::is_uppercase) {
        capitalize_first(&text)
    } else {
        text
    }
}

/// The first try that was broken off: where to cut from, where its words
/// stand, and where the same words are said again. They must go on after that, and something must
/// show the break: a comma or a hesitation, or without one a longer repeat.
/// Measured on real phone calls and on books (features.md).
fn find_restart(tokens: &[String]) -> Option<(usize, Vec<usize>, Vec<usize>)> {
    // Hesitations are looked past.
    let (mut words, mut at, mut broken) = (Vec::new(), Vec::new(), Vec::new());
    let mut hesitated = false;
    for (index, token) in tokens.iter().enumerate() {
        let word = token
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
            .replace('’', "'");
        if HESITATIONS.contains(&word.as_str()) {
            hesitated = true;
            continue;
        }
        broken.push(hesitated || index > 0 && tokens[index - 1].ends_with([',', '—', '–']));
        hesitated = false;
        words.push(word);
        at.push(index);
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is = |index: usize, list: &[&str]| list.contains(&words[index]);
    let plain = |index: usize| tokens[at[index]].ends_with(char::is_alphanumeric);
    // "we", "in", "it's", but not "Peter's".
    let small = |index: usize| {
        is(index, UNFINISHED)
            || is(index, OPENERS)
            || is(index, SMALL_WORDS)
            || is(index, STUTTERED)
    };
    let goes_on = |index: usize| {
        index < words.len()
            && (is(index, STATING)
                || is(index, GOES_ON)
                || words[index].ends_with("n't")
                || (words[index].ends_with("ed") && words[index].len() > 4))
    };
    // "Sometimes they want to, sometimes they don't."
    let own_words = |index: usize| is(index, &["sometimes"]);
    for restart in 1..words.len() {
        for first in (restart.saturating_sub(MAX_LONG_FALSE_START_WORDS)..restart).rev() {
            if words[first].is_empty() || words[first] != words[restart] {
                continue;
            }
            let same = (first..restart)
                .zip(restart..words.len())
                .take_while(|&(one, other)| words[one] == words[other])
                .count();
            let (left, before) = (restart - first - same, restart - 1);
            if restart + same >= words.len()
                || !plain(restart + same - 1)
                || !(first..before).all(plain)
                || (restart + 1..restart + same).any(|index| broken[index])
                || !(plain(before) || tokens[at[before]].ends_with([',', '—', '–']))
            {
                continue;
            }
            let phrase = words[first..restart].join(" ");
            let subject = words[first].split('\'').next().unwrap_or_default();
            let own = first > 0
                && (is(first - 1, OF_ITS_OWN)
                    || SUBJECTS.contains(&subject)
                        && same > 1
                        && !is(before, DANGLING)
                        && !words[before].ends_with("n't")
                        && !is(first - 1, COMPLETING)
                        && plain(first - 1)
                        && !small(first - 1)
                        && !is(first - 1, THINKING));
            // "I got an A, I got …": a grade, not an article.
            let grade = before > 0
                && words[before - 1] == "an"
                && tokens[at[before]].starts_with('A')
                && words[before] == "a";
            let open = !grade && (is(before, UNFINISHED) || words[before].ends_with("n't"));
            // "Take the big one, the big one is better": told more about.
            let own = own
                || first > 0
                    && same > 1
                    && is(first, DETERMINERS)
                    && !small(before)
                    && !is(first - 1, JOINING)
                    && goes_on(restart + same);
            let content = !small(before) && !is(before, HANGING) && !is(before, COMPLETING);
            // A clause that "when" or "if" opens ends before the main one.
            let clause = (0..first)
                .rev()
                .take_while(|&index| plain(index))
                .find(|&index| is(index, SUBORDINATE));
            // "Not only sports that I like", "Go where he will, he will …".
            let finished = content
                || same == 2
                    && is(first, SUBJECTS)
                    && is(
                        before,
                        &["like", "will", "would", "can", "could", "is", "are", "do"],
                    )
                    && clause
                        .is_some_and(|opener| first - opener == 1 && !is(opener, &["because"]));
            let own = own
                || finished
                    && !CUT_SHORT.contains(&phrase.as_str())
                    && clause
                        .is_some_and(|opener| first - opener > 1 || is(first, SUBJECTS))
                // "for tomorrow, for tomorrow will be"
                || content && first > 0 && same > 1 && !is(first, OPENERS) && goes_on(restart + same)
                // "The less you have, the less …"
                || same > 2 && words[first] == "the" && is(first + 1, COMPARED)
                // "…, as they have, have you?"
                || same == 1
                    && is(first, STATING)
                    && restart + 2 == words.len()
                    && is(restart + 1, SUBJECTS)
                || is(first, &["sometimes"])
                || content && is(first, &["some"]);
            let broken_off = match (broken[restart], left, same) {
                (true, 0, 1) => !own && is(first, STUTTERED),
                // "the store, uh, the grocery store".
                (true, 1, 1) => {
                    !own && is(first, DETERMINERS)
                        && at[restart] > at[before] + 1
                        && content
                        && restart + 2 < words.len()
                        && words[restart + 2] == words[before]
                }
                // "a rough, a rough situation", "have you, have you seen".
                (true, 0, 2) => {
                    !own && small(first)
                        && !SAID_TWICE.contains(&phrase.as_str())
                        && (open || content || is(first, UNFINISHED))
                }
                (true, 0, _) => !own && (open || content && small(first)),
                (true, 1 | 2, 2..) => {
                    !own_words(first)
                        && !(clause.is_some() && is(first, SUBJECTS) && is(before, DANGLING))
                        && (open || is(before, HEDGES))
                        && small(first)
                        && (same >= 4 || !is(before, ENDS_A_CLAUSE))
                        && !ASIDES.iter().any(|aside| phrase.starts_with(aside))
                }
                (false, 0, 2) => is(before, DETERMINERS),
                (false, 0, 3..) => {
                    // "a friend of a friend of a friend", "the more you have the more …"
                    !(chained(&words[first..restart])
                        || words[first] == "the" && is(first + 1, COMPARED))
                        && (open || same >= 5)
                        && (first + 1..restart).all(|index| words[index] != words[first])
                }
                // "We should probably we should definitely tell them."
                (false, 1, 2..4) => {
                    is(before, &["probably", "definitely", "basically"])
                        && is(first, SUBJECTS)
                        && clause.is_none()
                        && !own
                }
                (false, 1 | 2, 4..) => {
                    small(first)
                        && !is(first, DANGLING)
                        && (is(before, DANGLING)
                            // "We live in a world where we live in a bubble."
                            || (left == 1 || same >= 5) && stops_at_tie(&words[first..restart]))
                }
                _ => false,
            };
            if broken_off {
                return Some((
                    // An "Um" before it goes with it.
                    if first == 0 { 0 } else { at[first] },
                    at[first..first + same].to_vec(),
                    at[restart..restart + same].to_vec(),
                ));
            }
        }
    }
    None
}

fn ends_with_mark(token: &str) -> bool {
    token.ends_with(|c| matches!(c, ',' | ';' | ':'))
}

/// "Let's meet at the, let's meet in the lobby." → "Let's meet in the lobby."
/// Measured on published prose and the lab's outputs (features.md).
fn drop_false_start(sentence: &str) -> String {
    let tokens: Vec<&str> = sentence.split_whitespace().collect();
    let said: Vec<Vec<String>> = tokens.iter().map(|token| said_words(token)).collect();
    let is = |index: usize, list: &[&str]| {
        said.get(index)
            .is_some_and(|words| words.len() == 1 && list.contains(&words[0].as_str()))
    };
    let is_hesitation = |index: usize| is(index, HESITATIONS);
    let Some(first) = (0..tokens.len()).find(|&index| !is_hesitation(index)) else {
        return sentence.to_string();
    };
    if first + 1 >= tokens.len() || is_hesitation(first + 1) {
        return sentence.to_string();
    }
    // Where the thought itself starts, after "So" or "And".
    let thought = |start: usize| start + usize::from(is(start, LEAD_INS));
    let opens = |start: usize| {
        said.get(start)
            .is_some_and(|words| OPENERS.contains(&words[0].as_str()))
    };
    let last_start = (first + MAX_LONG_FALSE_START_WORDS).min(tokens.len().saturating_sub(3));
    for restart in first + 2..=last_start {
        let Some(before) = (first..restart).rev().find(|&index| !is_hesitation(index)) else {
            continue;
        };
        let short = restart - first <= MAX_FALSE_START_WORDS;
        let clean = |from: usize| {
            !tokens[from..before]
                .iter()
                .any(|token| ends_with_mark(token))
        };

        // A capital in mid-sentence is where the recognizer heard a break.
        let breaks = tokens[restart].starts_with(char::is_uppercase)
            && !tokens[restart].starts_with('I')
            && !ends_with_mark(tokens[before]);

        let (_, same) = shared_start(&said[first..restart], &said[restart..]);
        // "The top of the hill to the top of the tree": two things on purpose,
        // unless the recognizer heard a break.
        let named = tokens[restart].starts_with(char::is_uppercase)
            && tokens
                .get(restart + 1)
                .is_some_and(|token| token.starts_with(char::is_uppercase));
        let two_things = !opens(first)
            && !ends_with_mark(tokens[before])
            && (!is(before, DETERMINERS) || named || restart - first - same > 3);
        // "What he said fits with what he does", "Do it or ask her to do it",
        // "I don't know who he was with and I don't ask".
        let completed = !ends_with_mark(tokens[before])
            && !is(before, DETERMINERS)
            && ((is(before, DANGLING) || is(before, HANGING)) && is(restart, ASKED_ABOUT)
                || is(before, &["to"]) && is(restart, &["do"])
                || is(before, &["like"]) && !is(before - 1, LIKE_AFTER)
                || is(restart, &["and", "but"]) && thought(first) == first);
        // "Sometimes they want to, sometimes they don't."; "I got an A, I got
        // it in maths": a grade.
        if completed
            || before > first && said[before][0] == "a" && said[before - 1][0] == "an"
            || is(restart, &["sometimes"])
        {
            continue;
        }
        let strict = short && same >= 2 && is(before, DANGLING) && clean(first) && !two_things;

        // The same thought again with more of its words, so its first try may
        // end in more ways, and "So" may be said only once.
        let (from, again) = (thought(first), thought(restart));
        let loose = from < restart && opens(from) && clean(from) && {
            let (words, same) = shared_start(&said[from..restart], &said[again..]);
            let ties = words >= 5 && {
                let said: Vec<String> = said[from..=before].iter().map(|w| w.join(" ")).collect();
                stops_at_tie(&said.iter().map(String::as_str).collect::<Vec<_>>())
            };
            let hangs = is(before, DANGLING)
                || ties
                || (is(before, HANGING)
                    && (!ends_with_mark(tokens[before]) || is(before, PAUSED_ON)));
            same >= 2
                && (ties || !is(before, JOINING))
                && ((words >= 3 && short && hangs) || (words >= 4 && (hangs || breaks)))
                && tokens[from + 1..(from + same).min(restart)]
                    .iter()
                    .all(|token| !token.starts_with(char::is_uppercase) || token.starts_with('I'))
        };
        if !strict && !loose {
            continue;
        }
        // The recognizer may capitalize the restart as if a new title
        // began ("Let's meet at the Let's Meet in the lobby"): a word the
        // restart repeats takes the fragment's lowercase spelling.
        let lead_said_once = again == restart && from > first && !strict;
        let source = if lead_said_once { from } else { first };
        let kept = tokens[restart..].iter().enumerate().map(|(offset, token)| {
            let earlier = source + offset;
            let repeated = offset > 0
                && earlier < restart
                && said[earlier] == said[restart + offset]
                && !tokens[earlier].chars().any(char::is_uppercase);
            if repeated {
                token.to_lowercase()
            } else {
                token.to_string()
            }
        });
        let lead = lead_said_once.then(|| tokens[first].to_string());
        let kept: Vec<String> = lead.into_iter().chain(kept).collect();
        return capitalize_first(&kept.join(" "));
    }
    sentence.to_string()
}

/// "Let's meet at the. Let's meet in the lobby.": whether a whole sentence is
/// only the abandoned start of the next one. The recognizer ends it with a
/// period when the pause before the restart was long.
fn is_false_start_of(sentence: &str, next: &str) -> bool {
    let Some(fragment) = sentence.strip_suffix('.') else {
        return false;
    };
    let tokens: Vec<&str> = fragment.split_whitespace().collect();
    if let [one, two] = tokens[..] {
        let mut next = next.split_whitespace();
        return CUT_SHORT.contains(&format!("{one} {two}").to_lowercase().as_str())
            && next
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(one))
            && next
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(two))
            && next.count() >= 2;
    }
    if tokens.len() < 3 || tokens.len() > MAX_LONG_FALSE_START_WORDS {
        return false;
    }
    let Some(last) = tokens.last() else {
        return false;
    };
    // "We gave it an A." is a sentence.
    let hangs = DETERMINERS.contains(last);
    let something_like = tokens.ends_with(&["something", "like"]);
    let lower = fragment.to_lowercase();
    let ties = stops_at_tie(&lower.split_whitespace().collect::<Vec<_>>());
    let say = |tokens: &[&str]| -> Vec<Vec<String>> {
        let said: Vec<_> = tokens
            .iter()
            .map(|token| said_words(token))
            .filter(|words| !HESITATIONS.contains(&words[0].as_str()))
            .collect();
        let lead = said
            .first()
            .is_some_and(|words| words.len() == 1 && LEAD_INS.contains(&words[0].as_str()));
        said[usize::from(lead)..].to_vec()
    };
    let (one, other) = (
        say(&tokens),
        say(&next.split_whitespace().collect::<Vec<_>>()),
    );
    let opens = one
        .first()
        .is_some_and(|words| OPENERS.contains(&words[0].as_str()));
    // "I need a new plan. I need a new plan which works.": all of it is said
    // again and goes on.
    let (whole, longer) = (one.concat(), other.concat());
    if opens && whole.len() >= 5 && longer.len() > whole.len() && longer.starts_with(&whole) {
        return true;
    }
    if !hangs && !something_like && !ties {
        return false;
    }
    let (words, same) = shared_start(&one, &other);
    opens
        && same >= 2
        && words
            >= if hangs {
                2
            } else if ties {
                4
            } else {
                3
            }
}

/// Hesitation sounds, left out when comparing: repairs run before filler
/// removal, so "Um, let's meet at 7" must still match "let's meet at 6".
const HESITATIONS: &[&str] = &["um", "uh", "uhm", "umm", "er", "erm", "ah", "hmm", "mm"];

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .to_lowercase()
        })
        .filter(|word| !word.is_empty() && !HESITATIONS.contains(&word.as_str()))
        .collect()
}

fn is_number(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_digit()) || NUMBER_WORDS.contains(&word)
}

/// Whether `repair` clearly restates `previous` with a small change.
fn restates(previous: &str, repair: &str, cue: Cue) -> bool {
    let (old, new) = (words(previous), words(repair));
    if old.is_empty() || new.is_empty() {
        return false;
    }
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    let shared = prefix + suffix;
    let old_span = &old[prefix..old.len() - suffix];
    let new_span = &new[prefix..new.len() - suffix];
    if shared < 2 || old_span.len() > MAX_CHANGED_WORDS || new_span.len() > MAX_CHANGED_WORDS {
        return false;
    }
    let negated = new_span.iter().any(|w| NEGATIONS.contains(&w.as_str()))
        != old_span.iter().any(|w| NEGATIONS.contains(&w.as_str()));
    if old_span.is_empty() {
        // Only words were added: a repair only if they negate ("do not …").
        return negated;
    }
    if new_span.is_empty() {
        // "We should not deploy. I mean, we should deploy.": only the "not" went.
        return negated && old_span.len() == 1;
    }
    if shared * 2 < old.len() {
        return false;
    }
    cue == Cue::Strong || negated || old_span.iter().chain(new_span).any(|w| is_number(w))
}

/// Where in `previous` the part that `repair` restates begins: its start, or
/// after a lead-in and a comma ("Hi Sam, let's meet at 2.") when that part
/// opens with the same two words. There, without a changed number or negation,
/// as many words must change as were said ("Hi Sam, thanks for the notes.
/// Sorry, thanks for the slides too." stays).
fn restated_from(previous: &str, repair: &str, cue: Cue) -> Option<usize> {
    if restates(previous, repair, cue) {
        return Some(0);
    }
    previous
        .match_indices(", ")
        .map(|(comma, _)| comma + 2)
        .find(|&start| {
            let part = &previous[start..];
            opens_alike(part, repair)
                && (restates(part, repair, Cue::Weak)
                    || (restates(part, repair, cue) && words(part).len() == words(repair).len()))
        })
}

/// `previous` up to `start`, then the restatement.
fn replace_from(previous: &str, start: usize, repair: &str) -> String {
    if start == 0 {
        capitalize_first(repair)
    } else {
        format!("{}{repair}", &previous[..start])
    }
}

/// A cue inside a sentence, with no full stop before it: "7pm sorry, let's …".
static MID_SENTENCE_CUE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)[,;]?\s+(sorry|i mean|no wait|or rather|actually)\s*,\s+").unwrap()
});

/// "scratch that" in the middle of a sentence, with or without commas.
static MID_SENTENCE_DROP: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s*[,;—–]?\s+(?:scratch|strike|delete) that\s*[,;:—–]?\s+").unwrap()
});

/// Words after which "scratch that" is meant literally ("go to scratch that
/// off", "please scratch that").
const BEFORE_LITERAL_DROP: &[&str] = &[
    "to", "will", "can", "could", "should", "must", "would", "please", "just", "and", "or", "i'll",
    "we'll", "you'll", "let's", "don't", "didn't", "not", "never",
];

/// "Send the report to Mark scratch that send it to Lisa." → "Send it to
/// Lisa.": the part after the cue starts over with the sentence's first word.
fn drop_mid_sentence(sentence: &str) -> String {
    let Some(cue) = MID_SENTENCE_DROP.find(sentence) else {
        return sentence.to_string();
    };
    let (before, after) = (
        words(&sentence[..cue.start()]),
        words(&sentence[cue.end()..]),
    );
    let starts_over = before.len() >= 2
        && after.len() >= 2
        && before[0] == after[0]
        && !BEFORE_LITERAL_DROP.contains(&before[before.len() - 1].as_str());
    if starts_over {
        capitalize_first(&sentence[cue.end()..])
    } else {
        sentence.to_string()
    }
}

/// "Let's meet at 7pm sorry, let's meet at 6 pm." → "Let's meet at 6 pm." The
/// part after the cue must restate the part before it, and change a number or
/// a negation.
fn repair_mid_sentence(sentence: &str) -> String {
    let mut current = sentence.to_string();
    loop {
        let found = MID_SENTENCE_CUE.captures_iter(&current).find_map(|caps| {
            let whole = caps.get(0).unwrap();
            // Without a full stop before the cue, only a number or a negation
            // changes, as for "actually".
            let cue = Cue::Weak;
            let (before, after) = (&current[..whole.start()], &current[whole.end()..]);
            restated_from(before, clause(after), cue)
                .map(|start| replace_from(before, start, after))
        });
        match found {
            Some(repaired) => current = repaired,
            None => return current,
        }
    }
}

/// A cue the recognizer wrote with commas around it or no mark at all.
static UNMARKED_CUE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s+(?:i mean|sorry|no wait|wait no|or rather)\s*,?\s+").unwrap());

/// Words after which "I mean" or "sorry" belongs to the sentence ("you know
/// what I mean", "I am sorry").
const BEFORE_LITERAL_CUE: &[&str] = &[
    "what", "whatever", "that", "which", "who", "if", "how", "when", "than", "as", "because", "am",
    "i'm", "are", "is", "was", "were", "be", "been", "feel", "felt", "so", "very", "really", "say",
    "said", "you're", "we're", "they're", "not", "and", "but", "or",
];

/// "Send it to John I mean Sarah." and "on Monday no Tuesday.": a name or a
/// day right before the new one, which ends its clause.
static UNMARKED_NAME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?P<before>\b[a-z][\w']*\s+)[A-Z][a-z]+\s+(?i:i mean|or rather|no wait)\s+(?P<new>[A-Z][a-z]+)(?P<end>[.,!?]|$)",
    )
    .unwrap()
});
static UNMARKED_DAY: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)\b(?:{DAY})\s+no\s+(?P<new>{DAY})(?P<end>[.,!?]|$)"
    ))
    .unwrap()
});

/// "I need three copies, actually four.": the number a word or two before the
/// cue, and nothing but the new number after it.
static COUNT_AT_END: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i),\s+(?P<cue>(?:actually|sorry|no|i mean|or rather)\s*,?\s+{NUMBER}[.!]?)$"
    ))
    .unwrap()
});

fn repair_count_at_end(sentence: &str) -> Option<String> {
    let caps = COUNT_AT_END.captures(sentence)?;
    let before = &sentence[..caps.get(0)?.start()];
    let old = NUMBER_IN_TEXT.find_iter(before).last()?;
    let counted = &before[old.end()..];
    if !(1..=2).contains(&words(counted).len()) || counted.contains(',') {
        return None;
    }
    repair_number_fragment(&format!("{before}."), &caps["cue"])
}

/// "Deploy to production I mean deploy to staging." → "Deploy to staging.":
/// with no full stop to go by, the words after the cue must be the words before it
/// again with only the last one changed.
fn repair_unmarked(sentence: &str) -> String {
    let sentence = UNMARKED_NAME.replace_all(sentence, "${before}${new}${end}");
    let sentence = UNMARKED_DAY.replace_all(&sentence, "${new}${end}");
    let sentence = sentence.as_ref();
    if let Some(repaired) = repair_count_at_end(sentence) {
        return repaired;
    }
    for cue in UNMARKED_CUE.find_iter(sentence) {
        let (before, after) = (&sentence[..cue.start()], &sentence[cue.end()..]);
        let restated = words(clause(after));
        // Hesitations are not in `words`, so count from the text's own tokens.
        let tokens: Vec<&str> = before.split_whitespace().collect();
        let count = restated.len();
        if count < 3 || tokens.len() < count {
            continue;
        }
        let first = tokens[tokens.len() - count];
        let old = words(&tokens[tokens.len() - count..].join(" "));
        if old.len() == count
            && old[..count - 1] == restated[..count - 1]
            && old[count - 1] != restated[count - 1]
            && !BEFORE_LITERAL_CUE.contains(&old[count - 1].as_str())
        {
            let start = first.as_ptr() as usize - sentence.as_ptr() as usize;
            return replace_from(sentence, start, after);
        }
    }
    sentence.to_string()
}

/// The restated clause: up to the next comma, so "6 pm, but …" compares "6 pm".
fn clause(text: &str) -> &str {
    text.split(',').next().unwrap_or(text)
}

/// "7 pm, sorry, 6 pm, and …" → "6 pm and …"; "5 pm, actually 6" → "6 pm";
/// then weekdays, then names ("to Boston, sorry, Denver" → "to Denver").
fn repair_inline(sentence: &str) -> String {
    // Again on the result: "Monday, no, Tuesday, no, Wednesday".
    let mut swapped = sentence.to_string();
    for _ in 0..3 {
        let next = swap_inline(&DAY_REPAIR, &swap_inline(&INLINE_REPAIR, &swapped));
        if next == swapped {
            break;
        }
        swapped = next;
    }
    NAME_REPAIR
        .replace_all(&swapped, |caps: &Captures| {
            let end = if caps.name("end").is_some() { " " } else { "" };
            format!("{}{}{end}", &caps["before"], &caps["new"])
        })
        .into_owned()
}

fn swap_inline(pattern: &Regex, sentence: &str) -> String {
    pattern
        .replace_all(sentence, |caps: &Captures| {
            let whole = caps.get(0).unwrap();
            // "six" must not be the start of "sixteen".
            let ends_word = whole.as_str().ends_with(|c: char| !c.is_alphanumeric())
                || !sentence[whole.end()..].starts_with(char::is_alphanumeric);
            if !ends_word {
                return whole.as_str().to_string();
            }
            let before = &sentence[..whole.start()];
            let rest = &sentence[whole.end()..];
            // "After 8 pm, no one answers", "At 5, no two people agree".
            if NO_ONE.is_match(whole.as_str())
                && caps["new_unit"]
                    .trim()
                    .chars()
                    .next()
                    .is_none_or(|c| c == 'p')
                && !caps["new_unit"].trim().to_lowercase().starts_with("pm")
                && !caps["new_unit"].trim().to_lowercase().starts_with("p.m")
                && (!caps["new_unit"].trim().is_empty()
                    || rest.trim_start().starts_with(char::is_alphabetic))
            {
                return whole.as_str().to_string();
            }
            let (old_when, new_when) = (group(caps, "old_when"), group(caps, "new_when"));
            let new_unit = &caps["new_unit"];
            // "5 today, sorry, 6 people called" is no repair: across "today"
            // the new value must end the clause or be a time.
            let closes = caps.name("end").is_some()
                || rest
                    .chars()
                    .next()
                    .map_or(true, |c| c.is_ascii_punctuation())
                || !new_when.is_empty()
                || new_unit.to_lowercase().ends_with(['m', '.']);
            // "At 5, sorry, 5 is too early" says something new about the 5.
            let said_again = caps["old"].eq_ignore_ascii_case(&caps["new"])
                && caps.name("end").is_none()
                && rest.trim_start().starts_with(char::is_alphabetic);
            if said_again && new_unit.is_empty() {
                return whole.as_str().to_string();
            }
            if !says_again(before, group(caps, "again")) || (!old_when.is_empty() && !closes) {
                return whole.as_str().to_string();
            }
            // The new value keeps the old unit unless it brings its own; a
            // carried "p.m." takes the place of the sentence's period.
            let when = if new_when.is_empty() {
                old_when
            } else {
                new_when
            };
            let unit = if new_unit.trim().is_empty() {
                let unit = &caps["old_unit"];
                match unit.strip_suffix('.') {
                    Some(bare) if when.is_empty() && rest.starts_with('.') => bare,
                    _ => unit,
                }
            } else {
                new_unit
            };
            let clock = clock_words(before, group(caps, "old_clock"), group(caps, "new_clock"));
            // "3 p.m." ended the sentence, and now "today" does.
            let period = if rest.is_empty() && new_when.is_empty() && new_unit.ends_with('.') {
                if old_when.is_empty() {
                    ""
                } else {
                    "."
                }
            } else {
                ""
            };
            let new = format!("{clock}{}{unit}{when}{period}", &caps["new"]);
            // "$50 sorry $60": the old "$" stays and covers the new value; a
            // symbol only the new value has comes along.
            let new = match caps.name("new_cur") {
                Some(symbol) if !sentence[..whole.start()].ends_with(symbol.as_str()) => {
                    format!("{}{new}", symbol.as_str())
                }
                _ => new,
            };
            match caps.name("end") {
                Some(_) if CUE_FOLLOWS.is_match(rest) => format!("{new}, "),
                Some(_) => format!("{new} "),
                None => new,
            }
        })
        .into_owned()
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lab's C01–C08 fixtures (test-cases.md), as the recognizer writes them.
    #[test]
    fn lab_fixtures() {
        for (spoken, written) in [
            (
                "Let's meet at 7 pm. Sorry, let's meet at 6 pm.",
                "Let's meet at 6 pm.",
            ),
            (
                "Let's meet at 7 pm, sorry, 6 pm, and bring the report.",
                "Let's meet at 6 pm and bring the report.",
            ),
            (
                "Let's meet at 7 pm—sorry, 6 pm—and bring the report.",
                "Let's meet at 6 pm and bring the report.",
            ),
            (
                "Deploy to production. I mean, deploy to staging.",
                "Deploy to staging.",
            ),
            (
                "Let's meet at 7 pm. Sorry, let's meet at 6 pm. Actually, let's meet at 5 pm.",
                "Let's meet at 5 pm.",
            ),
            (
                "Deploy today. Actually, do not deploy today.",
                "Do not deploy today.",
            ),
            (
                "Sorry I missed the meeting. Let's meet at 7 pm.",
                "Sorry I missed the meeting. Let's meet at 7 pm.",
            ),
            (
                "She said sorry, let's meet at 6 pm, but our meeting is still at 7 pm.",
                "She said sorry, let's meet at 6 pm, but our meeting is still at 7 pm.",
            ),
            (
                "Let's meet at seven. Sorry, six tasks are still pending.",
                "Let's meet at seven. Sorry, six tasks are still pending.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
    }

    /// C01–C08 as the recognizer actually wrote them from synthetic speech.
    #[test]
    fn recognizer_output() {
        for (spoken, written) in [
            (
                "Let's meet at 7 p.m. Sorry, let's meet at 6 p.m.",
                "Let's meet at 6 p.m.",
            ),
            (
                "Let's meet at 7 p.m., sorry, 6 p.m., and bring the report.",
                "Let's meet at 6 p.m. and bring the report.",
            ),
            (
                "Let's meet at 7pm sorry, let's meet at 6 p.m. Actually, let's meet at 5 p.m.",
                "Let's meet at 5 p.m.",
            ),
            (
                "Sorry, I missed the meeting. Let's meet at 7 p.m.",
                "Sorry, I missed the meeting. Let's meet at 7 p.m.",
            ),
            (
                "She said sorry, let's meet at 6 p.m., but our meeting is still at 7 p.m.",
                "She said sorry, let's meet at 6 p.m., but our meeting is still at 7 p.m.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn other_repairs() {
        for (spoken, written) in [
            (
                "Um, let's meet at 7 pm. Sorry, let's meet at 6 pm.",
                "Let's meet at 6 pm.",
            ),
            (
                "Let's meet at, uh, 7 pm. I mean, let's meet at 6 pm.",
                "Let's meet at 6 pm.",
            ),
            (
                "Send it to Priya. No wait, send it to Omar.",
                "Send it to Omar.",
            ),
            (
                "Book the flight. Scratch that. Book the train.",
                "Book the train.",
            ),
            (
                "The total is 40 dollars, I mean, 45 dollars.",
                "The total is 45 dollars.",
            ),
            (
                "Water the plants. Move the call to 3.30. Sorry, move the call to 4.30.",
                "Water the plants. Move the call to 4.30.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
    }

    /// Wispr Flow's Backtrack examples and others like them.
    #[test]
    fn backtrack_repairs() {
        for (spoken, written) in [
            ("Let's do coffee at 2 actually 3.", "Let's do coffee at 3."),
            ("Let's do coffee at 2, actually 3.", "Let's do coffee at 3."),
            (
                "Order four actually make it six pizzas.",
                "Order six pizzas.",
            ),
            ("We need 2 sorry 3 chairs.", "We need 3 chairs."),
            (
                "The call is at 9. Actually, wait, 11:30. Please keep the same meeting link.",
                "The call is at 11:30. Please keep the same meeting link.",
            ),
            ("Coffee at 2. Actually, 3.", "Coffee at 3."),
            ("Let's meet at 7 pm. No, 6.", "Let's meet at 6 pm."),
            ("Let's meet at 7 pm. No, 6 am.", "Let's meet at 6 am."),
            ("Order 4. Make it 6.", "Order 6."),
            (
                "Book the flight. Never mind. Book the train.",
                "Book the train.",
            ),
            (
                "Book the flight. Forget that. Book the train.",
                "Book the train.",
            ),
            (
                "Book the flight. Scratch that, book the train.",
                "Book the train.",
            ),
            (
                "Send it to Priya. Wait, send it to Omar.",
                "Send it to Omar.",
            ),
            (
                "Send it to Priya. Wait, no, send it to Omar.",
                "Send it to Omar.",
            ),
            // The recognizer's output for the lab's F42, F46 and F50 clips.
            (
                "Book the flight for Monday. Scratch that book the train for Tuesday.",
                "Book the train for Tuesday.",
            ),
            (
                "The call is at nine. Actually, wait, eleven: thirty.",
                "The call is at eleven: thirty.",
            ),
            (
                "The budget is five thousand. No, six thousand.",
                "The budget is six thousand.",
            ),
            (
                "We need 6, sorry, sixteen chairs.",
                "We need sixteen chairs.",
            ),
            ("Invite twenty-five. No, thirty.", "Invite thirty."),
            ("Let's meet at 5 pm, actually 6.", "Let's meet at 6 pm."),
            // The recognizer's output for the lab's F56 clips.
            ("Let's meet at 5 p.m., actually 6.", "Let's meet at 6 p.m."),
            (
                "Let's meet at 5 p.m., actually 6 with the team.",
                "Let's meet at 6 p.m. with the team.",
            ),
            (
                "Book it for Tuesday, actually Wednesday.",
                "Book it for Wednesday.",
            ),
            (
                "Move standup to Monday sorry, Tuesday, and tell the team.",
                "Move standup to Tuesday and tell the team.",
            ),
            // The lab's M01 clips as the recognizer wrote them.
            (
                "Um so I was thinking we could um meet on Tuesday no actually Wednesday at the office.",
                "Um so I was thinking we could um meet on Wednesday at the office.",
            ),
            (
                "Book it for Tuesday, no actually, Wednesday.",
                "Book it for Wednesday.",
            ),
            ("Coffee at 7 no wait 8 works.", "Coffee at 8 works."),
            ("We need 4 no sorry 5 chairs.", "We need 5 chairs."),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn a_thought_started_again_in_other_words_keeps_the_restart() {
        for (said, meant) in [
            // Reported from real use: a pause before the restart.
            (
                "So I am looking for something like So I'm looking for a pattern where it repeats.",
                "So I'm looking for a pattern where it repeats.",
            ),
            (
                "So I am looking for something like I'm looking for a pattern.",
                "So I'm looking for a pattern.",
            ),
            (
                "I'm looking for something like, so I am looking for a pattern.",
                "So I am looking for a pattern.",
            ),
            (
                "So I am looking for something like. So I'm looking for a pattern.",
                "So I'm looking for a pattern.",
            ),
            (
                "Thanks. We are going to the We're going to the beach on Sunday.",
                "Thanks. We're going to the beach on Sunday.",
            ),
            (
                "Can you send me the report Can you send me the slides?",
                "Can you send me the slides?",
            ),
            (
                "Let's meet at the. Let's meet in the lobby.",
                "Let's meet in the lobby.",
            ),
            (
                "And we need to look at some and we need to look at the numbers.",
                "And we need to look at the numbers.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), meant, "{said:?}");
        }
    }

    #[test]
    fn an_opening_said_twice_keeps_one_copy() {
        for (said, meant) in [
            (
                "I think I think we should go now.",
                "I think we should go now.",
            ),
            (
                "I think, I think we should leave now.",
                "I think we should leave now.",
            ),
            (
                "Thanks. I think. I think we should leave now.",
                "Thanks. I think we should leave now.",
            ),
            (
                "I think we should, I think we could wait until Monday.",
                "I think we could wait until Monday.",
            ),
            (
                "Can we can we move it to Friday?",
                "Can we move it to Friday?",
            ),
            (
                "So what I want what I want is a list of names.",
                "So what I want is a list of names.",
            ),
            (
                "I think we should I think we could wait until Monday.",
                "I think we could wait until Monday.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), meant, "{said:?}");
        }
    }

    #[test]
    fn a_thought_broken_off_anywhere_keeps_the_second_try() {
        for (said, meant) in [
            // Reported from real use, in other words.
            (
                "I need a plan where I need a plan which is about money.",
                "I need a plan which is about money.",
            ),
            (
                "I am looking for a plan where I'm looking for a plan which is about money.",
                "I'm looking for a plan which is about money.",
            ),
            (
                "I'm looking for a plan where. I'm looking for a plan which is about money.",
                "I'm looking for a plan which is about money.",
            ),
            (
                "I need a new plan. I need a new plan which is about money.",
                "I need a new plan which is about money.",
            ),
            (
                "Then she said we need a new button that we need a new button which opens it.",
                "Then she said we need a new button which opens it.",
            ),
            (
                "So yesterday I was talking to the, I was talking to the bank about it.",
                "So yesterday I was talking to the bank about it.",
            ),
            (
                "It was busy during the, during the week before the launch.",
                "It was busy during the week before the launch.",
            ),
            (
                "The build is, uh, the build is green and we can, we can ship it.",
                "The build is green and we can ship it.",
            ),
            (
                "It was busy during the during the week, and he told me he doesn't, he doesn't care.",
                "It was busy during the week, and he told me he doesn't care.",
            ),
            (
                "The problem with this page is that, the problem with this page is the color.",
                "The problem with this page is the color.",
            ),
            (
                "Put it with the rest of the, uh, rest of the files.",
                "Put it with the rest of the files.",
            ),
            (
                "Some of the, some of the tests are slow, and he doesn't, he doesn't care.",
                "Some of the tests are slow, and he doesn't care.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), meant, "{said:?}");
        }
        for text in [
            "We live in a world where we live in a bubble.",
            "I am working on a project where I am working on the backend.",
            "The more I see, the more I like it.",
            "The product I sell, I sell mostly to shops.",
            "Whatever it is, it is fine.",
            "What we need to do is, we need to wait.",
            "It is very, very good, and no, no, it is not late.",
            "Take the big one, the big one is better.",
            "I like that. I like that a lot.",
            "I want to go home because I want to go to bed.",
            "From the top of the hill to the top of the tree.",
            "Where there's a will, there's a way.",
            "I love him, I love him so much.",
        ] {
            assert_eq!(apply_spoken_repairs(text), text);
        }
    }

    #[test]
    fn like_clauses_said_on_purpose_stay() {
        for text in [
            "I know I know it's late.",
            "I want, I want!",
            "Do you? Do you want to come?",
            "I love you, I love you so much.",
            "Let's go let's go we're late.",
            "Like them, if we fall we fall in good cause.",
            "What I have said I have said to everyone.",
            "I love it, I love it, I love it!",
            "He will have paper that he can write on; he will have his book of cheques.",
            "I want to eat and I want to sleep.",
            "What you see is what you get.",
            "We do what we do because we do what we love.",
            "It is what it is.",
            "She is as tall as she is strong.",
            "The top of the hill to the top of the tree is a long way.",
            "I feel like I should go.",
            "I like it. I like it a lot.",
            "This is the one I was looking for. This is the one I want.",
            "We have a plan. We have a plan that works.",
            "We gave it an A. We gave it a gold star too.",
            "Can you send me the report? Can you send me the slides?",
            "You can go there, you can go anywhere.",
            "I know it's in the car. I know it's in there.",
            "If you want to go, if you want to stay, tell me.",
            "He said he would come and he said he would help.",
        ] {
            assert_eq!(apply_spoken_repairs(text), text);
        }
    }

    #[test]
    fn repeated_phrases_keep_one_copy() {
        for (spoken, expected) in [
            // The lab's M02 clips as the recognizer wrote them.
            (
                "So basically the thing is we need to we need to finish the deck before the client call.",
                "So basically the thing is we need to finish the deck before the client call.",
            ),
            (
                "Put it in the in the shared folder.",
                "Put it in the shared folder.",
            ),
            (
                "Can you send me the the report and I want to I want to read it.",
                "Can you send me the report and I want to read it.",
            ),
            (
                "She said it was one of the one of the best talks.",
                "She said it was one of the best talks.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), expected, "{spoken}");
        }
        for prose in [
            "Drop in from time to time to see that all is well.",
            "A coward, a coward, a coward!",
            "My God, my God, my sins have overtaken me.",
            "Turn it on turn it on now.",
            "We went round and round and round.",
            "It got better and better.",
            "I want to, I want to see it.",
        ] {
            let kept = apply_spoken_repairs(prose);
            assert!(
                kept == prose || prose.contains(", I want"),
                "{prose} became {kept}"
            );
        }
    }

    #[test]
    fn false_starts_keep_the_restart() {
        // Lab F59–F64, as the recognizer writes them.
        for (spoken, expected) in [
            (
                "Let's meet at the let's meet in the lobby at noon.",
                "Let's meet in the lobby at noon.",
            ),
            (
                "I want to, I want to ship it today.",
                "I want to ship it today.",
            ),
            (
                "Can you send the can you send me the report?",
                "Can you send me the report?",
            ),
            (
                "We should move the, we should cancel the call.",
                "We should cancel the call.",
            ),
            (
                "Please add A, please add two tests for this.",
                "Please add two tests for this.",
            ),
            (
                "The build failed because of, the build failed because the cache was stale.",
                "The build failed because the cache was stale.",
            ),
            (
                "Um, let's meet at the, uh, let's meet in the lobby.",
                "Let's meet in the lobby.",
            ),
            (
                "Send it. I want to, I want to ship it.",
                "Send it. I want to ship it.",
            ),
            // Lab M05: the recognizer capitalizes the restart.
            (
                "Let's meet at the Let's Meet in the lobby at noon.",
                "Let's meet in the lobby at noon.",
            ),
            (
                "Can you send the Can You Send me the report?",
                "Can you send me the report?",
            ),
            (
                "Ask the team to, ask the Team about Priya.",
                "Ask the team about Priya.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), expected, "{spoken}");
        }
        for prose in [
            "Check the logs, check the metrics, then restart.",
            "We went to the park and we went to the zoo.",
            "Turn it on, turn it on now.",
            "Look at the sky, look at the stars.",
            "He has little time, for he has heard the news.",
            "The same Sydney, with the same luck.",
            "I want to go to I want.",
            "Talk to the team about the team plan.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    #[test]
    fn names_swap_inline() {
        for (spoken, written) in [
            // Lab F100–F103, as the recognizer writes them.
            (
                "Send the file to John, I mean Jane, before lunch.",
                "Send the file to Jane before lunch.",
            ),
            (
                "We are flying to Boston, sorry, Denver on Friday.",
                "We are flying to Denver on Friday.",
            ),
            (
                "Please invite Priya, or rather Maya, to the call.",
                "Please invite Maya to the call.",
            ),
            (
                "The launch moves to March, I mean April.",
                "The launch moves to April.",
            ),
            (
                "We land in New York, no wait, Boston.",
                "We land in Boston.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
        for prose in [
            // Lab F104, F105.
            "Thanks John, sorry I missed your call.",
            "I told Maya, sorry, that the meeting moved.",
            "We met Sam, sorry Ann could not come.",
            "Oh no, Joe, you'll feel better by and by.",
            "Hi Sam, I mean it, thanks.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    #[test]
    fn ordinary_speech_stays() {
        for prose in [
            "Actually, that sounds great.",
            "Thanks for the notes. Actually, thanks for the slides too.",
            "Let's meet at 7 pm. Actually, let's meet in the lobby.",
            "I mean it. Sorry, I was late.",
            "The plan is fine. Sorry, the plan is fine but late and over budget by a lot.",
            "Scratch that itch.",
            "No, that is wrong.",
            "I need 2, no more.",
            "Version 3.30 shipped. Sorry for the delay.",
            "I was busy sorry, I was out all day.",
            "It is actually, quite good.",
            "We had 2 actually.",
            "I'll scratch that idea from the list.",
            "We expected 10. Actually twenty people came.",
            "No, thanks.",
            "Wait for the build to finish.",
            "I sent it. Wait, what happened?",
            "Can you send the file? Never mind. I found it.",
            "Never mind.",
            "That's fine. Never mind.",
            "Is it ready? Never mind, it's fine.",
            "Is it 9? No, 10.",
            "Room 2 is actually 3 floors up.",
            "It costs 5 dollars. Actually, that's cheap.",
            "Forget that movie. Let's watch something else.",
            "Buy the book. Scratch that book off the list.",
            "Add the book to the list. Scratch that book off the list.",
            "We have twenty-five seats. No, thanks.",
            "Order seventeen. Wait for the build.",
            "Tuesday actually works for me.",
            "I work Monday and Tuesday, actually.",
            "We met on Tuesday no matter what.",
            "I need 2 no actually.",
            "Monday no actually works better than Friday.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    #[test]
    fn wait_no_and_a_new_currency_value_repair_inline() {
        for (said, expected) in [
            (
                "The call is on Tuesday wait no Thursday at 10.",
                "The call is on Thursday at 10.",
            ),
            ("Meet at 5 wait, no, 6 pm.", "Meet at 6 pm."),
            ("The price is $50 sorry $60.", "The price is $60."),
            ("It costs 50 sorry $60.", "It costs $60."),
            // A wait that is not a repair stays.
            ("Wait no one told me.", "Wait no one told me."),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
    }

    #[test]
    fn scratch_that_in_mid_sentence_starts_the_sentence_over() {
        for (said, expected) in [
            (
                "Send the report to Mark Scratch that send it to Lisa.",
                "Send it to Lisa.",
            ),
            (
                "Book the flight for Monday, scratch that, book the train.",
                "Book the train.",
            ),
            // Meant literally, or not a restart: it stays.
            (
                "We should scratch that off the list.",
                "We should scratch that off the list.",
            ),
            (
                "Send the draft and scratch that send it later.",
                "Send the draft and scratch that send it later.",
            ),
            (
                "Call Sam scratch that email him.",
                "Call Sam scratch that email him.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
    }

    /// Reported from real use: "quarter to 2" was not swapped for "quarter to 3".
    #[test]
    fn clock_times_and_the_words_after_them() {
        for (said, expected) in [
            (
                "Hi Sam, let's meet at quarter to 2 p.m. today. Sorry, quarter to 3 p.m. today.",
                "Hi Sam, let's meet at quarter to 3 p.m. today.",
            ),
            (
                "Let's meet at quarter to 2 p.m. today, sorry, quarter to 3 p.m. today.",
                "Let's meet at quarter to 3 p.m. today.",
            ),
            (
                "Let's meet at a quarter to two today. Sorry. Quarter to three today.",
                "Let's meet at quarter to three today.",
            ),
            (
                "Meet at 2 p.m. today. Sorry, 3 p.m.",
                "Meet at 3 p.m. today.",
            ),
            (
                "Meet at 2 p.m. today, sorry, 3 p.m.",
                "Meet at 3 p.m. today.",
            ),
            (
                "Meet at 2 p.m. today. Sorry, 3 p.m. tomorrow.",
                "Meet at 3 p.m. tomorrow.",
            ),
            (
                "Meet at 2 p.m. Sorry, 3 p.m. tomorrow.",
                "Meet at 3 p.m. tomorrow.",
            ),
            (
                "Meet at 2 p.m. Monday. Sorry, 3 p.m. Monday.",
                "Meet at 3 p.m. Monday.",
            ),
            (
                "Meet at half past 2. No, quarter past 3.",
                "Meet at quarter past 3.",
            ),
            (
                "Can we move it to half past two? Sorry, quarter past three.",
                "Can we move it to quarter past three?",
            ),
            ("Meet at 2, sorry, quarter to 3.", "Meet at quarter to 3."),
            ("Meet at quarter to 2, sorry, 3.", "Meet at quarter to 3."),
            ("Meet at ten to 3, sorry, ten to 4.", "Meet at ten to 4."),
            (
                "I'm free 2 to 3 p.m., sorry, 3 to 4 p.m.",
                "I'm free 3 to 4 p.m.",
            ),
            ("I'm free from 2 to 3, sorry, 4.", "I'm free from 2 to 4."),
            (
                "I'm free from 2 to 3, sorry, quarter to 4.",
                "I'm free from 2 to quarter to 4.",
            ),
            ("Meet at 2, sorry, at 3.", "Meet at 3."),
            ("Meet at 2. Sorry, at 3.", "Meet at 3."),
            (
                "Meet on Tuesday, sorry, on Wednesday.",
                "Meet on Wednesday.",
            ),
            (
                "We have 5 open tasks. Sorry, 6 open tasks.",
                "We have 6 open tasks.",
            ),
            (
                "Hi Sam, let's meet at 2 p.m. Sorry, let's meet at 3 p.m.",
                "Hi Sam, let's meet at 3 p.m.",
            ),
            (
                "Hi Sam, send it to Priya. Sorry, send it to Omar.",
                "Hi Sam, send it to Omar.",
            ),
            (
                "Hi Sam, let's meet at 2 p.m., sorry, let's meet at 3 p.m.",
                "Hi Sam, let's meet at 3 p.m.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
        for prose in [
            "Meet at 2 p.m. today. Sorry for the short notice.",
            "Meet at 2 p.m. today and bring the report. Thanks.",
            "We ran 5 today, sorry, 6 people called.",
            "We leave at 5, sorry, 5 is too early.",
            "We have 5 chairs. Sorry, 6 tables are missing.",
            "Meet at 2 in the lobby. Sorry, 3 tomorrow.",
            "Is it at 2? Actually, 3.",
            "Meet by 2. Sorry, at 3.",
            "Hi Sam, thanks for the notes. Sorry, thanks for the slides too.",
            "It's a quarter to 2. Sorry. I'm late.",
            "I work from 9 to 5. Actually, it varies.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    /// Ways of correcting oneself collected after the first spoken test.
    #[test]
    fn everyday_corrections() {
        for (said, expected) in [
            ("Send it to John I mean Sarah.", "Send it to Sarah."),
            (
                "The meeting is on Monday no Tuesday.",
                "The meeting is on Tuesday.",
            ),
            ("I need three copies, actually four.", "I need four copies."),
            (
                "Set the timeout to 5 seconds. Sorry, 5 minutes.",
                "Set the timeout to 5 minutes.",
            ),
            (
                "Set the timeout to 5 seconds, I mean 5 minutes.",
                "Set the timeout to 5 minutes.",
            ),
            (
                "Please review the design doc. I mean the test plan.",
                "Please review the test plan.",
            ),
            (
                "Please review the design doc, sorry, the test plan.",
                "Please review the test plan.",
            ),
            (
                "Meet me at the office. No, at the cafe.",
                "Meet me at the cafe.",
            ),
            (
                "Meet me at the office, no, the cafe.",
                "Meet me at the cafe.",
            ),
            (
                "The file is in downloads, or rather in documents.",
                "The file is in documents.",
            ),
            ("Turn left, I mean right.", "Turn right."),
            (
                "Turn left at the light, no, right at the light.",
                "Turn right at the light.",
            ),
            (
                "We should not deploy today. I mean, we should deploy today.",
                "We should deploy today.",
            ),
            (
                "We we need to to fix the the bug.",
                "We need to fix the bug.",
            ),
            (
                "The budget is two two thousand rupees.",
                "The budget is two thousand rupees.",
            ),
            ("Did the build, did the build pass?", "Did the build pass?"),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
        for prose in [
            "Check the error logs. Sorry, the test failed.",
            "Check the error logs, sorry, the test failed.",
            "It's not in the car. No, in the house.",
            "Is it at the office? No, at the cafe.",
            "He said that that is fine.",
            "I had had enough.",
            "We ran it two two times.",
            "I have 5 kilos. Sorry, 5 dollars.",
            "There are no, I repeat no, exceptions.",
            "Put it on the table. Wait, the phone.",
            "I like tea, no, really I do.",
            "There is no news of Sam, no news of Omar.",
            "Is it good, is it bad, or neither?",
            "Turn right. Sorry, left my phone at home.",
            "She brought two bags, sorry, I dropped four.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    /// The recognizer often writes a short cue with no mark around it.
    #[test]
    fn a_restatement_without_marks_replaces_the_first_try() {
        for (said, expected) in [
            (
                "Deploy to production I mean deploy to staging.",
                "Deploy to staging.",
            ),
            (
                "Deploy to production, I mean, deploy to staging.",
                "Deploy to staging.",
            ),
            (
                "We should send it to Sam sorry send it to Omar, then close the ticket.",
                "We should send it to Omar, then close the ticket.",
            ),
            (
                "Open the first tab no wait open the first window.",
                "Open the first window.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(said), expected, "{said}");
        }
        for prose in [
            "You know what I mean you know what I say.",
            "I am sorry I am late.",
            "Deploy to production I mean it.",
            "I like the blue one I mean I like the blue one a lot.",
            "Deploy to production I mean roll out to everyone.",
            "Tell them I am sorry tell them I am busy.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }

    // Kinds of sentences found in the everyday sentences of tatoeba.org.
    #[test]
    fn sentences_that_repeat_on_purpose_keep_their_words() {
        for text in [
            "After 8 pm, no one picks up.",
            "At 5 pm, no two clocks agree.",
            "When it snows, it snows for days.",
            "When you win, you win together.",
            "If we lose the house, the house goes to the bank.",
            "Go where he will, he will find friends.",
            "Sometimes they want to, sometimes they don't.",
            "What he said today is not in line with what he said.",
            "How calm you are depends on how calm you feel.",
            "Bake it yourself or ask your sister to bake it for you.",
            "She is a friend of a friend of a friend.",
            "I know a guy who knows a guy who fixes bikes.",
            "The more you have, the more you want.",
            "The more you have the more you have to clean.",
            "Do you swear to tell the truth, the whole truth, and nothing else?",
            "I got an A, I got it in maths.",
            "It's not only tea that I like, I like coffee, too.",
            "Whatever tools they worked with, they worked hard.",
            "My my! What a hat.",
            "What it is is a mess.",
        ] {
            assert_eq!(apply_spoken_repairs(text), text, "{text}");
        }
    }

    #[test]
    fn more_kinds_of_messy_speech_come_out_clean() {
        for (spoken, written) in [
            (
                "Let's meet on Monday, no, Tuesday, no, Wednesday.",
                "Let's meet on Wednesday.",
            ),
            (
                "My number is 555 0123, sorry, 555 0124.",
                "My number is 555 0124.",
            ),
            (
                "The budget is $5,000, or actually $15,000.",
                "The budget is $15,000.",
            ),
            (
                "The problem is is that nobody replied.",
                "The problem is that nobody replied.",
            ),
            ("He he said he would come.", "He said he would come."),
            ("It's it's not working.", "It's not working."),
            (
                "We went to the store, uh, the grocery store.",
                "We went to the grocery store.",
            ),
            (
                "We should probably we should definitely tell them.",
                "We should definitely tell them.",
            ),
            (
                "We should probably, we should definitely tell them.",
                "We should definitely tell them.",
            ),
        ] {
            assert_eq!(apply_spoken_repairs(spoken), written, "{spoken}");
        }
    }
}
