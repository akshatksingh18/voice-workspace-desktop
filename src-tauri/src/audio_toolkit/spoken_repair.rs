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
//! - "Scratch that." on its own removes the sentence before it.
//! - "7 pm, sorry, 6 pm" inside a sentence swaps the number.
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
];
const WEAK_CUES: &[&str] = &["actually"];
/// Cues that withdraw the previous sentence without a replacement.
const DROP_CUES: &[&str] = &["scratch that", "strike that", "delete that"];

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

/// A number with an optional unit, then a cue, then the number meant instead:
/// "7 pm, sorry, 6 pm," or "7 pm—sorry, 6 pm—".
static INLINE_REPAIR: Lazy<Regex> = Lazy::new(|| {
    let number = r"(?:\d[\d:.,]*\d|\d|zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred)";
    let unit = r"(?:\s*(?:a\.m\.|p\.m\.|am|pm)|\s+(?:o'clock|percent|minutes?|hours?|days?|weeks?|months?|years?|dollars?|items?|people))?%?";
    Regex::new(&format!(
        r"(?i)\b{number}{unit}\s*(?:,|—|–|\s-)\s*(?:sorry|i mean|no|or rather|rather)\s*,?\s+(?P<new>{number}{unit})(?P<end>\s*(?:,|—|–|\s-\s?)\s*)?"
    ))
    .unwrap()
});

/// Applies the clear spoken repairs in an English transcript.
pub fn apply_spoken_repairs(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    for sentence in split_sentences(text) {
        let sentence = repair_mid_sentence(&repair_inline(&sentence));
        let previous = kept.last().map(String::as_str);
        match (previous, match_cue(&sentence)) {
            (Some(_), Some((Cue::Drop, rest))) if rest.trim().is_empty() => {
                kept.pop();
            }
            (Some(previous), Some((cue @ (Cue::Strong | Cue::Weak), rest)))
                if restates(previous, rest, cue) =>
            {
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
            if punctuated || (cue == Cue::Drop && whole) {
                let rest = sentence[word.len()..]
                    .trim_start_matches(|c: char| c.is_whitespace() || ",:;—–-".contains(c));
                let rest = if cue == Cue::Drop && whole { "" } else { rest };
                return Some((cue, rest));
            }
        }
    }
    None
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

/// "7 pm, sorry, 6 pm, and …" → "6 pm and …".
fn repair_inline(sentence: &str) -> String {
    INLINE_REPAIR
        .replace_all(sentence, |caps: &Captures| {
            let whole = caps.get(0).unwrap();
            // "six" must not be the start of "sixteen".
            let ends_word = whole.as_str().ends_with(|c: char| !c.is_alphanumeric())
                || !sentence[whole.end()..].starts_with(char::is_alphanumeric);
            if !ends_word {
                return whole.as_str().to_string();
            }
            let new = &caps["new"];
            match caps.name("end") {
                Some(_) => format!("{new} "),
                None => new.to_string(),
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
            "We need 6, sorry, sixteen chairs.",
        ] {
            assert_eq!(apply_spoken_repairs(prose), prose, "{prose}");
        }
    }
}
