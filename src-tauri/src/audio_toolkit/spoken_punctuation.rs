//! Spoken punctuation words, as Wispr Flow documents them: "comma", "period"
//! or "full stop", "question mark", "exclamation point" or "exclamation mark",
//! "colon" and "semicolon" become the mark. English only. "Open quote … close
//! quote" (or "end quote", "unquote") wraps the words between in straight
//! quotes when both are said.
//!
//! The recognizer writes these as words, sometimes with its own marks around
//! them ("milk, comma, eggs"); those give way to the spoken mark. A word that
//! names the mark stays: "remove the comma", "a question mark", "colon
//! cancer", "double question mark" (the technical formatter's `??`). "Period"
//! counts only when the dictation also speaks another mark, so "the trial
//! period ends" and "extend the trial period" stay. The recognizer often
//! writes "comma" as "Kama" or "Kamma"; those count on the same terms, and a
//! "Kama" and a "period" in one dictation count each other ("Hi Sam Kama can
//! you send the report period"). A spoken quote pair or "open parenthesis …
//! close parenthesis" (written by the technical formatter) counts as speaking
//! marks too. It sometimes writes "semicolon" as "semicol and", which is
//! never English. A spoken "period" also keeps the app's question rule from
//! turning its sentence into a question, and a common word the recognizer
//! capitalized after its own break at "Kama." is lowercased again.
//!
//! Marks Windows voice typing has beyond Wispr's list: "ellipsis" writes
//! "..." ("an ellipsis" stays); the recognizer's "well-hyphen known" is
//! "well-known"; and its "issue m-we" for "issue em dash we" is "issue—we",
//! but only beside another spoken mark, as "m-commerce" is a word. A layout
//! command ("new line", "new paragraph", "bullet point") with two "period"s
//! also counts, and a comma spoken just before a command is kept.

use once_cell::sync::Lazy;
use regex::Regex;

use super::technical_formatter::layout_command_starts;

const MARKS: &str = ",.;:!?";

/// Internal marks for "ellipsis" (written "...") and the recognizer's glued
/// "m-" for a spoken em dash.
const ELLIPSIS: char = '\u{2026}';
const GLUED_DASH: char = '\u{2014}';

/// The recognizer's "well-hyphen known" for "well hyphen known".
static GLUED_HYPHEN: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b([a-z]+)-hyphen\s+([a-z])").unwrap());

/// "m-we" as the recognizer writes "em dash we".
fn is_glued_dash(token: &str) -> bool {
    let mut chars = token.chars();
    matches!(chars.next(), Some('m' | 'M'))
        && chars.next() == Some('-')
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
}

/// Internal marks for spoken quotes; both are written as a straight quote.
const OPEN_QUOTE: char = '\u{201C}';
const CLOSE_QUOTE: char = '\u{201D}';

/// Spoken cues and their marks, longest first.
const CUES: &[(&[&str], char)] = &[
    (&["question", "mark"], '?'),
    (&["open", "quote"], OPEN_QUOTE),
    (&["open", "quotes"], OPEN_QUOTE),
    (&["begin", "quote"], OPEN_QUOTE),
    (&["close", "quote"], CLOSE_QUOTE),
    (&["close", "quotes"], CLOSE_QUOTE),
    (&["end", "quote"], CLOSE_QUOTE),
    (&["end", "quotes"], CLOSE_QUOTE),
    (&["unquote"], CLOSE_QUOTE),
    (&["exclamation", "point"], '!'),
    (&["exclamation", "mark"], '!'),
    (&["full", "stop"], '.'),
    (&["semi", "colon"], ';'),
    (&["semicol", "and"], ';'),
    (&["semicolon"], ';'),
    (&["semicol"], ';'),
    (&["colon"], ':'),
    (&["ellipsis"], ELLIPSIS),
    (&["comma"], ','),
    (&["period"], '.'),
    (&["kama"], ','),
    (&["kamma"], ','),
];

/// Cues that count only beside another spoken mark: they are ordinary words
/// too ("the trial period", the names Kama and Kamma).
const WEAK_CUES: &[&str] = &["period", "kama", "kamma"];

/// Words before a cue that make it the name of the mark.
const NAMING_BEFORE: &[&str] = &[
    "the", "a", "an", "this", "that", "these", "those", "each", "every", "no", "any", "one",
    "another", "extra", "missing", "double", "triple", "of", "my", "your", "his", "her", "our",
    "their", "its", "colon",
];

/// Words after a cue that make it a noun.
const NOUN_AFTER: &[&str] = &[
    "is",
    "was",
    "are",
    "were",
    "ends",
    "ended",
    "of",
    "cancer",
    "surgery",
    "health",
    "screening",
    "separated",
    "delimited",
    "key",
    "sign",
    "splice",
    "colon",
];

/// A token without surrounding punctuation or quotes, lowercased.
fn core(token: &str) -> String {
    token
        .trim_matches(|c: char| MARKS.contains(c) || "\"'()“”‘’".contains(c))
        .to_lowercase()
}

/// The cue starting at `at`, if any: (number of tokens, mark). Inside a
/// two-word cue the first word carries no punctuation ("question. Mark" is
/// two sentences).
fn cue_at(tokens: &[&str], at: usize) -> Option<(usize, char)> {
    CUES.iter().find_map(|(words, mark)| {
        let end = at + words.len();
        if end > tokens.len() {
            return None;
        }
        let matches = words.iter().enumerate().all(|(k, word)| {
            let token = tokens[at + k];
            core(token) == *word
                && (k + 1 == words.len() || !token.ends_with(|c| MARKS.contains(c)))
        });
        matches.then_some((words.len(), *mark))
    })
}

fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Words the recognizer may capitalize after a sentence break it put where a
/// comma was spoken ("Hi Omar Kama. The tests"); names are never in it.
const LOWER_AFTER_COMMA: &[&str] = &[
    "the", "a", "an", "it", "its", "we", "our", "you", "your", "they", "their", "he", "she",
    "this", "that", "these", "those", "there", "and", "but", "so", "or", "then", "can", "could",
    "will", "would", "please", "let's", "is", "are", "was",
];

/// Replaces spoken punctuation words with their marks.
pub fn apply_spoken_punctuation(text: &str) -> String {
    spoken_marks(text).text
}

/// A dictation with its spoken marks written.
pub struct SpokenMarks {
    pub text: String,
    /// A "period" or "full stop" was spoken: the pipeline skips its question
    /// rule.
    pub period: bool,
    /// A spoken comma or semicolon comes just before "new line" or another
    /// layout command: the technical formatter keeps it.
    pub comma_before_layout: bool,
}

/// The text with its spoken marks written.
pub fn spoken_marks(text: &str) -> SpokenMarks {
    let joined = GLUED_HYPHEN.replace_all(text, "${1}-${2}");
    // A spoken hyphen shows the dictation speaks its marks.
    let spoke_hyphen = joined != text;
    let text = joined.as_ref();
    let tokens: Vec<&str> = text.split_whitespace().collect();

    // A cue never opens the dictation: there is nothing to attach it to.
    let mut found: Vec<(usize, usize, char)> = Vec::new();
    let mut at = 1;
    while at < tokens.len() {
        if is_glued_dash(tokens[at]) && !NAMING_BEFORE.contains(&core(tokens[at - 1]).as_str()) {
            found.push((at, 1, GLUED_DASH));
            at += 1;
            continue;
        }
        if let Some((len, mark)) = cue_at(&tokens, at) {
            let before = core(tokens[at - 1]);
            let after = tokens.get(at + len).map(|t| core(t)).unwrap_or_default();
            if !NAMING_BEFORE.contains(&before.as_str()) && !NOUN_AFTER.contains(&after.as_str()) {
                found.push((at, len, mark));
                at += len;
                continue;
            }
        }
        at += 1;
    }

    let is_weak = |&(at, len, mark): &(usize, usize, char)| {
        mark == GLUED_DASH || (len == 1 && WEAK_CUES.contains(&core(tokens[at]).as_str()))
    };
    // Quotes only in pairs: an opening one before a closing one.
    let found: Vec<(usize, usize, char)> = found
        .iter()
        .enumerate()
        .filter(|&(index, cue)| match cue.2 {
            OPEN_QUOTE => found[index..].iter().any(|later| later.2 == CLOSE_QUOTE),
            CLOSE_QUOTE => found[..index].iter().any(|earlier| earlier.2 == OPEN_QUOTE),
            _ => true,
        })
        .map(|(_, cue)| *cue)
        .collect();

    let weak_marks: std::collections::BTreeSet<char> = found
        .iter()
        .filter(|cue| is_weak(cue))
        .map(|cue| cue.2)
        .collect();
    let speaks_marks = found.iter().any(|cue| !is_weak(cue))
        || weak_marks.len() > 1
        || spoke_hyphen
        || speaks_parentheses(&tokens)
        // "done period new paragraph … tomorrow period"; a lone "period"
        // beside a command stays a word.
        || (found.iter().filter(|cue| is_weak(cue)).count() > 1
            && !layout_command_starts(text).is_empty());
    let mut found = found;
    found.retain(|cue| speaks_marks || !is_weak(cue));
    if found.is_empty() {
        return SpokenMarks {
            text: text.to_string(),
            period: false,
            comma_before_layout: false,
        };
    }
    let spoke_period = found.iter().any(|cue| cue.2 == '.');
    let comma_before_layout = found.iter().any(|&(at, len, mark)| {
        matches!(mark, ',' | ';')
            && layout_command_starts(&tokens[at + len..].join(" ")).first() == Some(&0)
    });

    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut capitalize = false;
    let mut open_quote = false;
    let mut lower_next = false;
    let mut cues = found.into_iter().peekable();
    let mut index = 0;
    while index < tokens.len() {
        if let Some(&(at, len, mark)) = cues.peek() {
            if at == index {
                cues.next();
                index += len;
                if mark == OPEN_QUOTE {
                    open_quote = true;
                    // "Open quote fine" at a sentence start: "Fine".
                    capitalize |= tokens[at].starts_with(char::is_uppercase);
                    continue;
                }
                if mark == CLOSE_QUOTE {
                    if let Some(last) = out.last_mut() {
                        // "it close quote." keeps the recognizer's period
                        // after the quote unless a mark is already there.
                        let ends_marked = last.ends_with(|c| MARKS.contains(c));
                        last.push('"');
                        let said = tokens[at + len - 1];
                        let trailing = &said[said.trim_end_matches(|c| MARKS.contains(c)).len()..];
                        if !ends_marked {
                            last.push_str(trailing);
                        }
                    }
                    continue;
                }
                if mark == GLUED_DASH {
                    // "issue m-we" → "issue—we".
                    if let Some(last) = out.last_mut() {
                        last.push('—');
                        last.push_str(&tokens[at][2..]);
                    }
                    capitalize = false;
                    lower_next = false;
                    continue;
                }
                if let Some(last) = out.last_mut() {
                    // The spoken mark replaces the recognizer's own.
                    let kept = last.trim_end_matches(|c| MARKS.contains(c)).len();
                    last.truncate(kept);
                    if mark == ELLIPSIS {
                        last.push_str("...");
                    } else {
                        last.push(mark);
                    }
                }
                capitalize = matches!(mark, '.' | '?' | '!');
                // "Kama." with the recognizer's own sentence break.
                lower_next = matches!(mark, ',' | ';' | ':')
                    && tokens[at + len - 1].ends_with(|c| matches!(c, '.' | '?' | '!'));
                continue;
            }
        }
        let token = tokens[index];
        let word = if capitalize {
            capitalize_first(token)
        } else if lower_next && LOWER_AFTER_COMMA.contains(&core(token).as_str()) {
            token.to_lowercase()
        } else {
            token.to_string()
        };
        lower_next = false;
        out.push(if open_quote {
            format!("\"{word}")
        } else {
            word
        });
        capitalize = false;
        open_quote = false;
        index += 1;
    }
    SpokenMarks {
        text: out.join(" "),
        period: spoke_period,
        comma_before_layout,
    }
}

/// Whether "open paren(thesis)" is said and later closed.
fn speaks_parentheses(tokens: &[&str]) -> bool {
    let words: Vec<String> = tokens.iter().map(|token| core(token)).collect();
    let is_paren = |word: &str| matches!(word, "paren" | "parenthesis" | "parentheses");
    let said = |verb: &str| {
        words
            .windows(2)
            .position(|pair| pair[0] == verb && is_paren(&pair[1]))
    };
    matches!((said("open"), said("close")), (Some(open), Some(close)) if open < close)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inputs are the recognizer's actual output for the lab's spoken
    /// punctuation clips (or that output with "comma" heard right).
    #[test]
    fn spoken_marks_are_written() {
        for (heard, written) in [
            (
                "Hi Sam comma can you send the report period",
                "Hi Sam, can you send the report.",
            ),
            ("Did the build pass question mark?", "Did the build pass?"),
            (
                "Great news exclamation point we shipped it.",
                "Great news! We shipped it.",
            ),
            (
                "Three things: colon milk, comma, eggs, comma, and bread full stop.",
                "Three things: milk, eggs, and bread.",
            ),
            (
                "Three things colon milk comma eggs comma and bread full stop.",
                "Three things: milk, eggs, and bread.",
            ),
            (
                "It works semicolon the tests are green period.",
                "It works; the tests are green.",
            ),
            ("Thanks comma Priya exclamation mark.", "Thanks, Priya!"),
            ("Thanks Kama Priya exclamation mark.", "Thanks, Priya!"),
            ("Thanks, Kamma Priya exclamation mark.", "Thanks, Priya!"),
            (
                "It works semicol and the tests are green period.",
                "It works; the tests are green.",
            ),
            (
                "Can you call me back question mark I am free after 5 period?",
                "Can you call me back? I am free after 5.",
            ),
            ("Ship it full stop", "Ship it."),
            ("Wait semi colon then go.", "Wait; then go."),
            // Lab F01 and F69: a "Kama" and a "period" count each other.
            (
                "Hi Sam Kama can you send the report period?",
                "Hi Sam, can you send the report.",
            ),
            (
                "Hi Omar Kama the build passed period.",
                "Hi Omar, the build passed.",
            ),
            // The recognizer's own sentence break at "Kama." (F69, Zira).
            (
                "Hi Omar Kama. The tests are green period.",
                "Hi Omar, the tests are green.",
            ),
            ("Thanks Kama. Priya exclamation mark.", "Thanks, Priya!"),
            // Lab F74, F75 (parentheses are the technical formatter's).
            (
                "She said open quote ship it close quote and left period.",
                "She said \"ship it\" and left.",
            ),
            ("Reply open quote got it close quote.", "Reply \"got it\"."),
            (
                "He called it quote unquote done, end quote. Open quote fine, end quote.",
                "He called it quote unquote done, end quote. \"Fine,\"",
            ),
            (
                "The fix open parenthesis see the log close parenthesis is ready period.",
                "The fix open parenthesis see the log close parenthesis is ready.",
            ),
        ] {
            assert_eq!(apply_spoken_punctuation(heard), written, "{heard}");
        }
    }

    #[test]
    fn words_that_name_a_mark_stay() {
        for text in [
            "Please remove the comma after the name.",
            "Type a period at the end of the line.",
            "The trial period ends on Friday.",
            "Let's extend the trial period.",
            "Send the report period",
            "Is there a question mark on the form?",
            "Add an exclamation point at the end.",
            "He had colon cancer surgery last year.",
            "Use std colon colon fs.",
            "Value double question mark default value",
            "The values are comma separated.",
            "Insert a semicolon here.",
            "Grammar class covered the comma and the period.",
            "First line period new line second line",
            "Comma is my favourite mark.",
            "Kama Sutra",
            "Meet Kama at noon.",
            "Meet Kamma at noon.",
            "Send the report period",
            "He's a quote unquote expert.",
            "Open quote requests close on Friday.",
            "Close quote is the last step.",
        ] {
            assert_eq!(apply_spoken_punctuation(text), text, "{text}");
        }
    }

    /// Lab F88 and F89: a layout command with two "period"s counts.
    #[test]
    fn marks_beside_layout_commands() {
        let spoken = spoken_marks("Hi Sam comma new line thanks for the update.");
        assert_eq!(spoken.text, "Hi Sam, new line thanks for the update.");
        assert!(spoken.comma_before_layout);
        assert_eq!(
            apply_spoken_punctuation(
                "The first part is done period new paragraph the second part starts tomorrow period."
            ),
            "The first part is done. New paragraph the second part starts tomorrow."
        );
        for text in [
            "Start a new line of products for the trial period.",
            "Hi Sam, new line thanks.",
            "First line period new line second line",
        ] {
            assert_eq!(apply_spoken_punctuation(text), text, "{text}");
        }
        assert!(!spoken_marks("Hi Sam, new line thanks.").comma_before_layout);
    }

    /// Lab F81–F87, as the recognizer writes them.
    #[test]
    fn dashes_hyphens_and_ellipses() {
        for (heard, written) in [
            (
                "It is a known issue m-we fixed it period.",
                "It is a known issue—we fixed it.",
            ),
            (
                "I was thinking ellipsis maybe not period.",
                "I was thinking... maybe not.",
            ),
            (
                "I was thinking ellipsis, maybe not period.",
                "I was thinking... maybe not.",
            ),
            (
                "Use a well-hyphen known name period.",
                "Use a well-known name.",
            ),
            ("Use a well-hyphen known name.", "Use a well-known name."),
        ] {
            assert_eq!(apply_spoken_punctuation(heard), written, "{heard}");
        }
        for text in [
            "The essay used an ellipsis to cut the quote.",
            "Remove the ellipsis.",
            "We grew m-commerce sales.",
            "The m-learning app works period.",
            "Add a hyphen here.",
        ] {
            assert_eq!(apply_spoken_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn a_spoken_period_is_reported() {
        let speaks_a_period = |text: &str| spoken_marks(text).period;
        assert!(speaks_a_period(
            "Hi Sam Kama can you send the report period?"
        ));
        assert!(speaks_a_period("Ship it full stop"));
        assert!(!speaks_a_period("Did the build pass question mark?"));
        assert!(!speaks_a_period("The trial period ends on Friday."));
    }

    #[test]
    fn a_question_cue_split_by_a_full_stop_is_not_a_cue() {
        let text = "That was the question. Mark it as done.";
        assert_eq!(apply_spoken_punctuation(text), text);
    }
}
