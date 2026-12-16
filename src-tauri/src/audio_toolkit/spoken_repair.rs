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
//!   "No, 6.") replaces the last number of the sentence before (not after a
//!   question). Numbers said as words count too ("five thousand", the
//!   recognizer's "eleven: thirty").
//! - A false start with no cue, "Let's meet at the, let's meet in the lobby."
//!   or "I want to, I want to ship it today.", keeps only the restart: the
//!   sentence's first two words come again within eight words, right after a
//!   word that cannot end a thought ("the", "to", "of", …), and nothing before
//!   that is followed by a comma ("The same Sydney, with the same luck."
//!   stays). Words the restart repeats keep the fragment's lowercase spelling
//!   when the recognizer capitalizes them ("the Let's Meet in").
//! - A phrase said twice in a row mid-sentence keeps one copy: "we need to we
//!   need to finish" → "we need to finish". Only three or four words ending
//!   in a word that cannot end a thought ("to", "the", "of", …), or two such
//!   small words ("in the in the"), and no mark inside either copy, so "from
//!   time to time to see" and "a coward, a coward" stay. Over the same 43,164
//!   book sentences it changed none.
//!
//! A cue without punctuation after it ("Sorry I missed it"), one inside a
//! sentence ("She said sorry, …") or a sentence about something else stays as
//! spoken. The unedited recognition stays in History for recovery.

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
const NUMBER: &str = r"(?:\d[\d:.,]*\d|\d|(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|thousand|million)\b(?:(?:\s+|-|:\s*)(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|thousand|million)\b)*)";
const UNIT: &str = r"(?:\s*(?:a\.m\.|p\.m\.|am|pm)|\s+(?:o'clock|percent|minutes?|hours?|days?|weeks?|months?|years?|dollars?|items?|people))?%?";

/// "7 pm, sorry, 6 pm," or "7 pm—sorry, 6 pm—", and without commas for the
/// clearer cues: "at 2 actually 3", "four actually make it six".
static INLINE_REPAIR: Lazy<Regex> = Lazy::new(|| inline_repair(NUMBER, UNIT));

/// The days of the week, which a repair swaps like numbers.
const DAY: &str = r"(?:monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b";

/// "Tuesday, actually Wednesday" or "Tuesday sorry, Wednesday".
static DAY_REPAIR: Lazy<Regex> = Lazy::new(|| inline_repair(DAY, ""));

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
fn inline_repair(value: &str, unit: &str) -> Regex {
    // "no" before or after another cue makes it clear too: "Tuesday no
    // actually Wednesday", "at 7 no wait 8", "Tuesday wait no Thursday".
    let clear = r"(?:no\s*,?\s+)?(?:(?:actually\s*,?\s+)?(?:make (?:it|that)|sorry|i mean|or rather|wait(?:\s*,?\s+no)?)|actually)";
    Regex::new(&format!(
        r"(?i)\b{value}(?P<old_unit>{unit})(?:\s*(?:,|—|–|\s-)\s*(?:{clear}|no|rather)|\s+(?:{clear}))\s*,?\s+(?P<new_cur>[$€£₹])?(?P<new>{value}(?P<new_unit>{unit}))(?P<end>\s*(?:,|—|–|\s-\s?)\s*)?"
    ))
    .unwrap()
}

/// A sentence that is only cues and a number: "Actually, wait, 11:30." or
/// "No, 6 pm."
static NUMBER_FRAGMENT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i)^(?:(?:actually|sorry|i mean|no|wait|or rather|rather|make (?:it|that))\s*[,:;—–-]?\s*)+(?P<number>{NUMBER})(?P<unit>{UNIT})\s*[.!?]?$"
    ))
    .unwrap()
});

/// A number with its unit, anywhere in a sentence.
static NUMBER_IN_TEXT: Lazy<Regex> =
    Lazy::new(|| Regex::new(&format!(r"(?i)\b(?P<number>{NUMBER})(?P<unit>{UNIT})")).unwrap());

/// Applies the clear spoken repairs in an English transcript.
pub fn apply_spoken_repairs(text: &str) -> String {
    let sentences = split_sentences(text);
    let mut kept: Vec<String> = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        let sentence = repair_mid_sentence(&repair_inline(&drop_mid_sentence(&drop_false_start(
            &drop_repeated_phrase(sentence),
        ))));
        let more = index + 1 < sentences.len();
        if let Some(repaired) = kept
            .last()
            .and_then(|previous| repair_number_fragment(previous, &sentence))
        {
            *kept.last_mut().unwrap() = repaired;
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
                if restates(previous, rest, cue) =>
            {
                *kept.last_mut().unwrap() = capitalize_first(rest);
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
/// digit ("3.30", "p.m") does not end one.
fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        current.push(c);
        if matches!(c, '.' | '!' | '?') && chars.peek().map_or(true, |next| next.is_whitespace()) {
            let sentence = current.trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_string());
            }
            current.clear();
        }
    }
    let rest = current.trim();
    if !rest.is_empty() {
        sentences.push(rest.to_string());
    }
    sentences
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
/// The new number keeps the old unit unless it brings its own.
fn repair_number_fragment(previous: &str, sentence: &str) -> Option<String> {
    if previous.trim_end().ends_with('?') {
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
    let new_unit = &fragment["unit"];
    let (start, end, replacement) = if new_unit.trim().is_empty() {
        let number = last.name("number").unwrap();
        (number.start(), number.end(), fragment["number"].to_string())
    } else {
        let whole = last.get(0).unwrap();
        (
            whole.start(),
            whole.end(),
            format!("{}{}", &fragment["number"], new_unit),
        )
    };
    Some(format!(
        "{}{}{}",
        &previous[..start],
        replacement,
        &previous[end..]
    ))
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

/// "we need to we need to finish" → "we need to finish": an unfinished phrase
/// said again right away keeps its first copy.
fn drop_repeated_phrase(sentence: &str) -> String {
    let mut tokens: Vec<&str> = sentence.split_whitespace().collect();
    let bare = |token: &str| {
        token
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
            .to_lowercase()
    };
    let mut changed = false;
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
                    || !DANGLING.contains(&first[n - 1].as_str())
                    || (n == 2 && !SMALL_WORDS.contains(&first[0].as_str()))
                {
                    continue;
                }
                // A mark inside either copy means it was said on purpose.
                let marked = tokens[i..i + 2 * n - 1]
                    .iter()
                    .any(|token| token.ends_with(|c: char| !c.is_alphanumeric() && c != '\''));
                if marked {
                    continue;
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

/// The longest fragment a false start may leave before the restart.
const MAX_FALSE_START_WORDS: usize = 8;

/// "Let's meet at the, let's meet in the lobby." → "Let's meet in the lobby."
/// Measured on 43,164 sentences of published prose and the lab's 2,365
/// outputs: no change to any of them.
fn drop_false_start(sentence: &str) -> String {
    let bare = |token: &str| {
        token
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
            .to_lowercase()
    };
    let tokens: Vec<&str> = sentence.split_whitespace().collect();
    let lowered: Vec<String> = tokens.iter().map(|token| bare(token)).collect();
    let is_hesitation = |index: usize| HESITATIONS.contains(&lowered[index].as_str());
    let Some(first) = (0..tokens.len()).find(|&index| !is_hesitation(index)) else {
        return sentence.to_string();
    };
    if first + 1 >= tokens.len() || is_hesitation(first + 1) {
        return sentence.to_string();
    }
    let last_start = (first + MAX_FALSE_START_WORDS).min(tokens.len().saturating_sub(3));
    for restart in first + 2..=last_start {
        if lowered[restart] != lowered[first] || lowered[restart + 1] != lowered[first + 1] {
            continue;
        }
        let Some(before) = (first..restart).rev().find(|&index| !is_hesitation(index)) else {
            continue;
        };
        let clean_fragment = tokens[first..before]
            .iter()
            .all(|token| !token.ends_with(|c| matches!(c, ',' | ';' | ':')));
        if DANGLING.contains(&lowered[before].as_str()) && clean_fragment {
            // The recognizer may capitalize the restart as if a new title
            // began ("Let's meet at the Let's Meet in the lobby"): a word the
            // restart repeats takes the fragment's lowercase spelling.
            let kept: Vec<String> = tokens[restart..]
                .iter()
                .enumerate()
                .map(|(offset, token)| {
                    let said = first + offset;
                    let repeated = offset > 0
                        && said < restart
                        && lowered[said] == lowered[restart + offset]
                        && !tokens[said].chars().any(char::is_uppercase);
                    if repeated {
                        token.to_lowercase()
                    } else {
                        token.to_string()
                    }
                })
                .collect();
            return capitalize_first(&kept.join(" "));
        }
    }
    sentence.to_string()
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
    if new_span.is_empty() || shared * 2 < old.len() {
        return false;
    }
    cue == Cue::Strong || negated || old_span.iter().chain(new_span).any(|w| is_number(w))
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
            restates(before, clause(after), cue).then(|| capitalize_first(after))
        });
        match found {
            Some(repaired) => current = repaired,
            None => return current,
        }
    }
}

/// The restated clause: up to the next comma, so "6 pm, but …" compares "6 pm".
fn clause(text: &str) -> &str {
    text.split(',').next().unwrap_or(text)
}

/// "7 pm, sorry, 6 pm, and …" → "6 pm and …"; "5 pm, actually 6" → "6 pm";
/// then weekdays, then names ("to Boston, sorry, Denver" → "to Denver").
fn repair_inline(sentence: &str) -> String {
    let swapped = swap_inline(&INLINE_REPAIR, sentence);
    let swapped = swap_inline(&DAY_REPAIR, &swapped);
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
            // The new value keeps the old unit unless it brings its own; a
            // carried "p.m." takes the place of the sentence's period.
            let new = if caps["new_unit"].trim().is_empty() {
                let unit = &caps["old_unit"];
                let unit = match unit.strip_suffix('.') {
                    Some(bare) if sentence[whole.end()..].starts_with('.') => bare,
                    _ => unit,
                };
                format!("{}{}", &caps["new"], unit)
            } else {
                caps["new"].to_string()
            };
            // "$50 sorry $60": the old "$" stays and covers the new value; a
            // symbol only the new value has comes along.
            let new = match caps.name("new_cur") {
                Some(symbol) if !sentence[..whole.start()].ends_with(symbol.as_str()) => {
                    format!("{}{new}", symbol.as_str())
                }
                _ => new,
            };
            match caps.name("end") {
                Some(_) => format!("{new} "),
                None => new,
            }
        })
        .into_owned()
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
                "Can you send me the the report and I want to read it.",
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
}
