//! When a local cleanup model may touch a dictation, and what of its answer
//! to keep. Ported from the lab's `scripts/asr-compare/cleanup_gate.py`,
//! where Spokenly Cleanup 1 (and Superwhisper's S1-mini) behind this gate and
//! guard made 17 of 28 messy synthetic clips exact (7 for the rules alone) and
//! left clean text alone.
//!
//! - The gate ([`cleanup_reasons`]) sends a text to the model only when it
//!   looks messy: a hesitation or filler phrase ("um", "you know",
//!   "basically"), a correction cue ("no actually", "scratch that"), a two- or
//!   three-word phrase said twice in a row, a small word said again as after a
//!   broken-off try ([`starts_again`]), "gonna"-style words, a sentence of
//!   12 or more words with no inner punctuation, or a greeting and sign-off not
//!   yet laid out ([`is_unlaid_email`]). A greeting alone is not enough: it
//!   made a casual message an email.
//! - The guard ([`guard_cleanup`]) puts back the app's own time, number-word
//!   and digit-grouping style ("6 pm", "ten minutes", "2000") and returns
//!   `None`, keeping the app's text, when the model added a word the speaker
//!   never said or lowercased a name ("Priya" → "priya").
//!
//! `crate::local_cleanup` calls these around the model.

use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use std::collections::HashSet;

static HESITATION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:um+|uh+|uhm|erm|hmm+)\b|\byou know\b|\bi mean\b|\bbasically\b").unwrap()
});
static CUE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:no|sorry|wait|oops),? (?:actually|wait|i mean|sorry)\b|\bscratch that\b")
        .unwrap()
});
static SLANG: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(?:gonna|wanna|gotta|kinda)\b").unwrap());
static GREETING: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(?:hi|hello|hey|dear)\b").unwrap());
static SIGN_OFF: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:thanks|thank you|regards|cheers|best|sincerely)\b[^.?!]{0,30}[.!]?$")
        .unwrap()
});
static SENTENCE_END: Lazy<Regex> = Lazy::new(|| Regex::new(r"[.?!]\s+").unwrap());
/// "6 pm", "6pm", "7 p.m.", "5:30 PM": "p.m." keeps both its periods.
static TIME: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(\d{1,2})(?::(\d{2}))?\s?([ap])(?:\.\s?m\.|\s?m\b)").unwrap());
static LONG_NUMBER: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b\d{4,}\b").unwrap());
static WORD: Lazy<Regex> = Lazy::new(|| Regex::new(r"[a-z0-9@.'-]+").unwrap());

/// A sentence this long with no comma, semicolon, colon or dash is a run-on.
const RUN_ON_WORDS: usize = 12;

/// A second try comes this many words after the first, at most.
const RESTART_REACH: usize = 12;
/// One small word again counts only this soon after a comma.
const PAUSE_REACH: usize = 6;

/// Words a second try starts with ("we need the, we have to …").
const SMALL_WORDS: &[&str] = &[
    "i", "we", "you", "he", "she", "it", "they", "there", "this", "that", "the", "a", "an", "my",
    "our", "your", "in", "on", "at", "to", "of", "for", "with", "is", "are", "was", "were", "do",
    "does", "did", "have", "has", "had", "can", "could", "would", "should", "will", "and", "but",
    "so", "if", "what", "how", "when", "where", "which", "who", "because",
];

const NUMBER_WORDS: &[(&str, u32)] = &[
    ("zero", 0),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("fifteen", 15),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("hundred", 100),
];

/// Words a cleanup may add without changing what was said ("gonna" → "going
/// to", a dropped "I" put back).
const ALLOWED_ADDED: &[&str] = &["i", "going", "to", "want", "got", "kind", "of"];

/// Why a text looks messy enough for the cleanup model; empty means leave it.
pub fn cleanup_reasons(text: &str) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if HESITATION.is_match(text) {
        reasons.push("filler");
    }
    if CUE.is_match(text) {
        reasons.push("cue");
    }
    if SLANG.is_match(text) {
        reasons.push("slang");
    }
    let tokens = words(text);
    let repeated = [2, 3].iter().any(|&size| {
        tokens.len() >= 2 * size
            && (0..=tokens.len() - 2 * size)
                .any(|i| tokens[i..i + size] == tokens[i + size..i + 2 * size])
    });
    if repeated {
        reasons.push("repeat");
    }
    if SENTENCE_END.split(text).any(starts_again) {
        reasons.push("restart");
    }
    let run_on = SENTENCE_END.split(text).any(|sentence| {
        sentence.split_whitespace().count() >= RUN_ON_WORDS
            && !sentence.contains(|c| matches!(c, ',' | ';' | ':' | '—' | '\n'))
    });
    if run_on {
        reasons.push("run-on");
    }
    if is_unlaid_email(text) {
        reasons.push("email");
    }
    reasons
}

/// A small word said again as after a broken-off try: two words again ("we
/// need the big one we need the small one"), or one right after a comma ("they
/// have, they go for"). Among real phone calls this finds 81% of the longer
/// restarts and 9% of the clean sentences; the model then decides.
fn starts_again(sentence: &str) -> bool {
    let tokens: Vec<&str> = sentence.split_whitespace().collect();
    let said: Vec<String> = tokens
        .iter()
        .map(|token| bare(token).to_lowercase())
        .collect();
    (1..said.len().saturating_sub(1)).any(|again| {
        let small = SMALL_WORDS.contains(&said[again].as_str()) || said[again].contains('\'');
        let paused = tokens[again - 1].ends_with(',');
        small
            && (again.saturating_sub(RESTART_REACH)..again).any(|first| {
                said[first] == said[again]
                    && (paused && again - first <= PAUSE_REACH
                        || again - first >= 2 && said[first + 1] == said[again + 1])
            })
    })
}

/// A greeting and a sign-off on one line, not yet laid out as an email.
pub fn is_unlaid_email(text: &str) -> bool {
    GREETING.is_match(text) && SIGN_OFF.is_match(text) && !text.contains('\n')
}

/// The model's text in the app's number and time style, or `None` when the
/// model added a word the speaker never said or lowercased a name (keep the
/// app's text).
pub fn guard_cleanup(app_text: &str, model_text: &str) -> Option<String> {
    let time_key = |caps: &Captures| {
        (
            caps[1].parse::<u32>().unwrap_or(0),
            caps.get(2)
                .map_or("00".to_string(), |m| m.as_str().to_string()),
            caps[3].to_lowercase(),
        )
    };
    let times: Vec<_> = TIME
        .captures_iter(app_text)
        .map(|caps| (time_key(&caps), caps[0].to_string()))
        .collect();
    let mut out = String::new();
    let mut rest = 0;
    for caps in TIME.captures_iter(model_text) {
        let found = caps.get(0).unwrap();
        out.push_str(&model_text[rest..found.start()]);
        rest = found.end();
        let key = time_key(&caps);
        match times.iter().find(|(seen, _)| *seen == key) {
            Some((_, written)) => {
                out.push_str(written);
                // "7pm." becomes "7 p.m.", not "7 p.m..".
                if written.ends_with('.') && model_text[rest..].starts_with('.') {
                    rest += 1;
                }
            }
            None => out.push_str(found.as_str()),
        }
    }
    out.push_str(&model_text[rest..]);

    // "2,000" back to "2000" when the app wrote it without the comma.
    for plain in LONG_NUMBER.find_iter(app_text) {
        let grouped = group_thousands(plain.as_str());
        let pattern = Regex::new(&format!(r"\b{}\b", regex::escape(&grouped))).unwrap();
        out = pattern.replace_all(&out, plain.as_str()).into_owned();
    }

    // "10 minutes" back to "ten minutes" when the app wrote the word.
    for (word, value) in NUMBER_WORDS {
        let spelled = Regex::new(&format!(r"(?i)\b{word}\b")).unwrap();
        let digits = Regex::new(&format!(r"\b{value}\b")).unwrap();
        if let Some(written) = spelled.find(app_text) {
            if !digits.is_match(app_text) {
                out = digits.replace_all(&out, written.as_str()).into_owned();
            }
        }
    }

    let before: HashSet<String> = words(app_text).into_iter().collect();
    let added = words(&out)
        .into_iter()
        .any(|word| !before.contains(&word) && !ALLOWED_ADDED.contains(&word.as_str()));
    let lowered_name = names_inside(app_text).iter().any(|name| {
        let lowered = name.to_lowercase();
        out.split_whitespace().any(|token| bare(token) == lowered)
    });
    (!added && !lowered_name).then_some(out)
}

/// Capitalized words that do not start a sentence: names the model must keep.
fn names_inside(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut sentence_start = true;
    for token in text.split_whitespace() {
        let word = bare(token);
        let mut chars = word.chars();
        if !sentence_start
            && chars.next().is_some_and(char::is_uppercase)
            && chars.any(char::is_lowercase)
        {
            names.push(word.to_string());
        }
        sentence_start = token.ends_with(|c| matches!(c, '.' | '?' | '!'));
    }
    names
}

/// A token without the punctuation around it.
fn bare(token: &str) -> &str {
    token.trim_matches(|c: char| !c.is_alphanumeric())
}

fn words(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase().replace('\n', " ");
    WORD.find_iter(&lowered)
        .map(|m| {
            m.as_str()
                .trim_matches(|c| matches!(c, '.' | '\'' | '-'))
                .to_string()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

fn group_thousands(digits: &str) -> String {
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lab's messy clips (messy.txt), as the app writes them.
    #[test]
    fn messy_text_goes_to_the_model() {
        for (text, reason) in [
            (
                "Um so I was thinking we could um meet on Tuesday no actually Wednesday at the office.",
                "filler",
            ),
            (
                "Um so I was thinking we could um meet on Tuesday no actually Wednesday at the office.",
                "cue",
            ),
            (
                "So basically the thing is we need to we need to finish the deck before the client call.",
                "repeat",
            ),
            (
                "I talked to Sarah and she said the budget is fine but we need to cut the travel costs.",
                "run-on",
            ),
            (
                "I'm gonna be late there's a lot of traffic on the highway.",
                "slang",
            ),
            (
                "Hey Sarah just wanted to follow up on the proposal can you send the numbers by end of week thanks John.",
                "email",
            ),
            (
                "I think, um, we could use the smaller model, but let's not change it yet.",
                "filler",
            ),
            ("Scratch that, send it tomorrow.", "cue"),
            ("They have the, they go for the small one.", "restart"),
            ("We need the big one we need the small one.", "restart"),
        ] {
            assert!(cleanup_reasons(text).contains(&reason), "{text}: {reason}");
        }
    }

    /// Lab clean clips that the model would only restyle.
    #[test]
    fn clean_text_is_left_alone() {
        for text in [
            "Please move the meeting to tomorrow, and do not deploy today. First test the API on staging.",
            "Hey Maria, are you free for lunch tomorrow? I was thinking we could try the new place downtown.",
            "Use OAuth with the JWT and store session data in readies.",
            "We need eggs milk bread and butter.",
            "The meeting is at 4 p.m.",
            "Hi Sam,\n\nThe report is attached.\n\nThanks,\nAlex",
            "I know you mean well.",
        ] {
            assert!(cleanup_reasons(text).is_empty(), "{text}: {:?}", cleanup_reasons(text));
        }
    }

    #[test]
    fn email_needs_a_greeting_and_a_sign_off() {
        assert!(is_unlaid_email(
            "Hi Sam, the report is attached. Thanks, Alex."
        ));
        assert!(!is_unlaid_email("Hi Sam, the report is attached."));
        assert!(!is_unlaid_email("Thanks for the report."));
        assert!(!is_unlaid_email(
            "Hi Sam,\n\nThe report is attached.\n\nThanks,\nAlex"
        ));
    }

    /// A cleanup model's house style on the lab's clean clips, put back.
    #[test]
    fn the_app_style_comes_back() {
        for (app, model, expected) in [
            ("Let's meet at 6 pm.", "Let's meet at 6pm.", "Let's meet at 6 pm."),
            (
                "The meeting is at 7 p.m.",
                "The meeting is at 7pm.",
                "The meeting is at 7 p.m.",
            ),
            (
                "Wait ten minutes, then retry.",
                "Wait 10 minutes, then retry.",
                "Wait ten minutes, then retry.",
            ),
            ("We sold 2000 units.", "We sold 2,000 units.", "We sold 2000 units."),
            (
                "um so we sold 2000 units at 5:30 PM",
                "So we sold 2,000 units at 5:30pm.",
                "So we sold 2000 units at 5:30 PM.",
            ),
            (
                "We land at 9 a.m. on Friday.",
                "We land at 9am on Friday.",
                "We land at 9 a.m. on Friday.",
            ),
            (
                "I'm gonna be late there's a lot of traffic on the highway.",
                "I'm going to be late. There's a lot of traffic on the highway.",
                "I'm going to be late. There's a lot of traffic on the highway.",
            ),
            (
                "Um so I was thinking we could um meet on Tuesday no actually Wednesday at the office.",
                "So I was thinking we could meet on Wednesday at the office.",
                "So I was thinking we could meet on Wednesday at the office.",
            ),
            (
                "Hey Sarah just wanted to follow up thanks John.",
                "Hey Sarah,\n\nJust wanted to follow up.\n\nThanks,\nJohn",
                "Hey Sarah,\n\nJust wanted to follow up.\n\nThanks,\nJohn",
            ),
        ] {
            assert_eq!(guard_cleanup(app, model).as_deref(), Some(expected), "{app}");
        }
    }

    #[test]
    fn a_lowercased_name_keeps_the_app_text() {
        assert_eq!(
            guard_cleanup(
                "Send it to Priya dacharma@gmail.com",
                "Send it to priya dacharma@gmail.com."
            ),
            None
        );
        // A name at the start of a sentence, or kept as written, is fine.
        assert_eq!(
            guard_cleanup(
                "um Priya said the deck is done",
                "Priya said the deck is done."
            )
            .as_deref(),
            Some("Priya said the deck is done.")
        );
        assert_eq!(
            guard_cleanup("Ask Sam about it um", "Ask Sam about it.").as_deref(),
            Some("Ask Sam about it.")
        );
    }

    #[test]
    fn added_words_keep_the_app_text() {
        assert_eq!(
            guard_cleanup("Send the report.", "Send the final report."),
            None
        );
        assert_eq!(
            guard_cleanup(
                "Can you send me the file",
                "Could you please send me the file?"
            ),
            None
        );
    }
}
