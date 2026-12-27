//! Spoken punctuation, English only.
//!
//! - Marks: "comma", "period" or "full stop", "question mark", "exclamation
//!   point" or "exclamation mark", "colon" and "semicolon" (Wispr Flow's list),
//!   plus "ellipsis" ("...") from Windows voice typing and a bare "dash"
//!   between two words ("passed dash we" → "passed—we"). "Open quote … close
//!   quote" (or "quote", "begin quote" … "end quote", "unquote") wraps the
//!   words between in straight quotes when both are said; an empty pair
//!   ("quote unquote") stays. A spoken mark replaces the recognizer's own
//!   beside it ("milk, comma, eggs").
//! - The recognizer's spellings: "Kama" or "Kamma" for "comma", "semicol and"
//!   for "semicolon", "well-hyphen known" for "well hyphen known", a glued
//!   "m-" ("issue m-we") for "em dash" and "tomorrow-I" for "tomorrow dash I";
//!   Cohere Transcribe's "M-We" (a capital "M-" before a capitalized word that
//!   opens a clause) for "em dash we", which counts on its own ("M-Pesa" stays);
//!   a common word it capitalized after its own break at "Kama." is lowercased
//!   again.
//! - What stays a word: a word naming the mark ("remove the comma", "a question
//!   mark", "colon cancer", "an ellipsis", "double question mark", the technical
//!   formatter's `??`), and "dash" after "a", "to" or "mad" or before "of",
//!   "to", "cam" or a short flag ("a dash of salt", "had to dash", "commit
//!   dash m").
//! - Weak cues: "period", "Kama", "Kamma", "dash" and the glued "m-" and "-I"
//!   count only when the dictation speaks marks some other way, so "the trial
//!   period ends" and "m-commerce" stay. Speaking marks means a strong cue, two
//!   different weak ones ("Hi Sam Kama can you send the report period"), a
//!   spoken hyphen, quote pair or "open parenthesis … close parenthesis", two
//!   weak cues beside a layout command ("done period new paragraph … tomorrow
//!   period"), or a "period" that ends the dictation or comes before a word
//!   opening a clause ("I", "we", "please", …), after a word that cannot make
//!   it a noun ("Thanks for the update period I will review it", "install
//!   TypeScript period", but not "the grace period", "a busy period", "the
//!   Jurassic period" or "a two-week period").
//! - Spoken marks win: a spoken "period" keeps the app's question rule from
//!   turning its sentence into a question, and a comma spoken just before "new
//!   line" or another layout command is kept by the technical formatter.

use once_cell::sync::Lazy;
use regex::Regex;

use super::technical_formatter::{is_short_flag, layout_command_starts};

const MARKS: &str = ",.;:!?";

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

/// "M-We" as Cohere Transcribe writes "em dash we", having turned the
/// dictation's other spoken marks into marks itself; it needs no other cue.
/// Only a word that opens a clause follows, so "M-Pesa" stays.
fn is_capital_glued_dash(token: &str) -> bool {
    let Some(word) = token.strip_prefix("M-") else {
        return false;
    };
    let word_core = core(word);
    word.starts_with(|c: char| c.is_ascii_uppercase())
        && (CLAUSE_START.contains(&word_core.as_str())
            || DASH_CLAUSE_START.contains(&word_core.as_str()))
}

/// Further words that open a clause after an em dash: "issue—but we fixed it".
const DASH_CLAUSE_START: &[&str] = &["but", "so", "and", "that", "this", "there", "then", "the"];

/// A spoken "dash" or the recognizer's glued "-I": an em dash between words.
fn dash_at(tokens: &[&str], at: usize) -> bool {
    let token = tokens[at];
    let before = core(tokens[at - 1]);
    if token == "dash" {
        let Some(next) = tokens.get(at + 1) else {
            return false;
        };
        let after = core(next);
        return !tokens[at - 1].ends_with(|c| MARKS.contains(c))
            && !NAMING_BEFORE.contains(&before.as_str())
            && !DASH_VERB_OR_NOUN_BEFORE.contains(&before.as_str())
            && !DASH_NOUN_AFTER.contains(&after.as_str())
            && after.starts_with(|c: char| c.is_ascii_alphabetic())
            && !is_short_flag(&after);
    }
    // "tomorrow-I am" as the recognizer writes "tomorrow dash I am".
    let bare = token.trim_end_matches(|c| MARKS.contains(c));
    bare.strip_suffix("-I")
        .is_some_and(|word| word.len() > 2 && word.chars().all(|c| c.is_ascii_lowercase()))
}

/// Words before "dash" that make it a verb or a noun: "had to dash", "a mad dash".
const DASH_VERB_OR_NOUN_BEFORE: &[&str] = &[
    "to", "mad", "quick", "little", "double", "dash", "will", "can", "must", "should", "and",
];

/// Words after "dash" that make it a noun or a verb, or a CLI flag.
const DASH_NOUN_AFTER: &[&str] = &[
    "of",
    "to",
    "cam",
    "cams",
    "board",
    "boards",
    "for",
    "off",
    "into",
    "out",
    "away",
    "back",
    "home",
    "across",
    "through",
    "dash",
    "case",
    "and",
    "or",
    "by",
    "with",
    "at",
    "against",
    "past",
    "over",
    "upon",
    "themselves",
    "himself",
    "herself",
    "itself",
    "the",
    "his",
    "her",
    "their",
];

/// Internal marks: spoken quotes (both written as a straight quote),
/// "ellipsis" (written "...") and the recognizer's glued "m-" for "em dash".
const OPEN_QUOTE: char = '\u{201C}';
const CLOSE_QUOTE: char = '\u{201D}';
const ELLIPSIS: char = '\u{2026}';
const GLUED_DASH: char = '\u{2014}';
const DASH: char = '\u{2015}';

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
    // Mac and iPhone's bare "quote … end quote"; kept only in a pair.
    (&["quote"], OPEN_QUOTE),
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
    "their", "its", "colon", "or",
];

/// Everyday adjectives that, after "a" or "the", promise a noun: "a wonderful
/// period", "a big question mark". Endings cover many more
/// ([`promises_a_noun`]).
const ADJECTIVES: &[&str] = &[
    "quick",
    "fast",
    "slow",
    "new",
    "old",
    "big",
    "large",
    "huge",
    "small",
    "tiny",
    "great",
    "good",
    "bad",
    "nice",
    "whole",
    "strange",
    "weird",
    "damn",
    "single",
    "giant",
    "bold",
    "red",
    "mature",
    "delicate",
    "intense",
    "indefinite",
    "definite",
    "separate",
    "japanese",
    "chinese",
    "greek",
    "spanish",
    "arabic",
    "english",
    "french",
    "latin",
    "final",
    "first",
    "second",
    "last",
    "next",
    "extra",
    "sad",
    "dark",
    "rough",
    "wild",
    "stable",
    "calm",
    "strong",
    "weak",
    "narrow",
    "wide",
    "sweet",
];
/// Adverbs that can stand between "a" and such an adjective.
const DEGREES: &[&str] = &[
    "very", "so", "quite", "rather", "really", "pretty", "most", "more",
];
/// Nouns that share an adjective's ending ("the red table comma").
const NOT_ADJECTIVES: &[&str] = &[
    "table",
    "cable",
    "variable",
    "vegetable",
    "deliverable",
    "timetable",
    "drive",
    "archive",
    "executive",
    "initiative",
    "objective",
    "alternative",
    "representative",
    "detective",
    "directive",
    "narrative",
    "perspective",
    "incentive",
    "collective",
    "relative",
    "derivative",
    "negative",
    "positive",
    "native",
    "motive",
    "professional",
    "national",
    "international",
    "priest",
    "periodical",
    "hundred",
    "medical",
    "musical",
    "technical",
    "chemical",
];

/// Whether the word before a cue, with "a", "the" or a name's "'s" shortly
/// before it, is an adjective still waiting for its noun: then the cue is
/// that noun ("It was a wonderful period.", "the inverted question mark").
fn promises_a_noun(tokens: &[&str], at: usize) -> bool {
    let adjective = |token: &str| {
        let word = core(token);
        let ends = |end: &str, least: usize| word.len() >= least && word.ends_with(end);
        !token.ends_with(|c| MARKS.contains(c))
            && !NOT_ADJECTIVES.contains(&word.as_str())
            && (ADJECTIVES.contains(&word.as_str())
                || ends("ous", 5)
                || ends("ful", 6)
                || ends("less", 6)
                || ends("able", 6)
                || ends("ible", 6)
                || ends("ive", 6)
                || ends("ional", 7)
                || ends("ical", 7)
                || ends("iest", 6)
                || ends("ddest", 6)
                || ends("ttest", 6)
                || (ends("ed", 6) && !word.ends_with("eed")))
    };
    if !adjective(tokens[at - 1]) {
        return false;
    }
    let mut start = at - 1;
    while start > 0 && at - start < 4 {
        let before = core(tokens[start - 1]);
        if tokens[start - 1].ends_with(|c| MARKS.contains(c)) {
            return false;
        }
        if matches!(
            before.as_str(),
            "a" | "an"
                | "the"
                | "this"
                | "that"
                | "my"
                | "your"
                | "his"
                | "her"
                | "our"
                | "their"
                | "its"
                | "one"
                | "another"
        ) || before.ends_with("'s")
            || before.ends_with("\u{2019}s")
        {
            return true;
        }
        if !adjective(tokens[start - 1])
            && !DEGREES.contains(&before.as_str())
            && !before.ends_with("ly")
        {
            return false;
        }
        start -= 1;
    }
    false
}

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
    "splices",
    "polyp",
    "polyps",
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
/// comma was spoken ("Hi Omar Kama. The tests", "Sounds good comma. See
/// you"); names are never in it.
const LOWER_AFTER_COMMA: &[&str] = &[
    "the", "a", "an", "it", "its", "we", "our", "you", "your", "they", "their", "he", "she",
    "this", "that", "these", "those", "there", "and", "but", "so", "or", "then", "can", "could",
    "will", "would", "please", "let's", "is", "are", "was", "see", "talk", "thanks", "thank",
    "just", "also", "not", "if", "when", "as", "for", "to", "in", "on", "at", "with", "from", "my",
    "me", "us", "them", "his", "her", "here", "now", "today", "tomorrow", "tonight", "maybe", "do",
    "does", "did", "have", "has", "had", "should", "might", "must", "what", "how", "why", "where",
    "who", "which", "all", "some", "yes", "okay", "sure", "send", "call", "let", "make", "take",
    "get", "go", "check", "keep", "meet", "hope", "speak",
];

/// Words before a last "period" that make it a noun ("the grace period").
const PERIOD_NOUN_BEFORE: &[&str] = &[
    "trial",
    "grace",
    "waiting",
    "time",
    "notice",
    "probation",
    "probationary",
    "cooling",
    "holding",
    "billing",
    "reporting",
    "fiscal",
    "transition",
    "transitional",
    "same",
    "given",
    "short",
    "shorter",
    "long",
    "longer",
    "extended",
    "brief",
    "limited",
    "certain",
    "set",
    "specified",
    "fixed",
    "agreed",
    "day",
    "week",
    "month",
    "year",
    "hour",
    "minute",
    "quarter",
    "semester",
    "term",
    "menstrual",
    "refractory",
    "incubation",
    "rest",
    "test",
    "testing",
    "review",
    "evaluation",
    "adjustment",
    "introductory",
    "initial",
    "final",
    "previous",
    "current",
    "next",
    "last",
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "economic",
    "healing",
    "gestation",
    "rotation",
    "postpartum",
    "interwar",
    "difficult",
    "hard",
    "tough",
    "busy",
    "quiet",
    "slow",
    "peak",
    "holiday",
    "summer",
    "winter",
    "spring",
    "autumn",
    "historical",
    "colonial",
    "early",
    "late",
    "later",
    "earlier",
    "critical",
    "sensitive",
    "free",
    "warranty",
    "contract",
    "rental",
    "lease",
    "payment",
    "pay",
    "assessment",
    "observation",
    "recovery",
    "training",
    "honeymoon",
    "lunch",
    "class",
    "study",
    "exam",
    "sales",
    "tax",
    "election",
    "campaign",
    "enrollment",
    "enrolment",
    "open",
    "comment",
    "appeal",
    "redemption",
    "vesting",
    "cliff",
    "blackout",
    "quarantine",
    "isolation",
    "settling",
    "ramp",
    "onboarding",
    "return",
    "refund",
    "retention",
    "accounting",
    "trading",
    "voting",
    "filing",
    "booking",
    "sampling",
    "measurement",
    "survey",
    "recording",
    "sleep",
    "feeding",
    "growth",
    "play",
    "transfer",
    "renewal",
    "cycle",
    "reign",
    "whole",
    "entire",
    "what",
    "lockout",
    "dark",
    "golden",
    "classical",
    "modern",
    "medieval",
    "ancient",
    "romantic",
    "baroque",
    "formative",
];

/// Words that open a clause, after which a bare "period" ends the sentence
/// before ("update period I will review it").
const CLAUSE_START: &[&str] = &[
    "i", "i'm", "i'll", "i've", "i'd", "we", "we're", "we'll", "you", "you're", "you'll", "they",
    "they're", "he", "she", "it", "it's", "let's", "please", "thanks", "thank", "also", "can",
    "could", "would", "should", "will",
];

/// Spoken "period"s that count on their own: the dictation's last word, or a
/// bare "period" before a word that opens a clause ("update period I will"),
/// in both cases after a word that cannot make it a noun ("update period",
/// not "grace period", "two-week period" or "Jurassic period").
fn lone_spoken_periods(tokens: &[&str]) -> Vec<usize> {
    (1..tokens.len())
        .filter(|&at| period_counts_alone(tokens, at))
        .collect()
}

fn period_counts_alone(tokens: &[&str], at: usize) -> bool {
    let said = tokens[at].trim_end_matches(|c| MARKS.contains(c));
    if !said.eq_ignore_ascii_case("period") {
        return false;
    }
    let placed = match tokens.get(at + 1) {
        None => at >= 2,
        Some(next) => tokens[at] == "period" && CLAUSE_START.contains(&core(next).as_str()),
    };
    let before = tokens[at - 1].trim_end_matches([',', '.']);
    let word = core(before);
    // A capital at a sentence start is not a name ("Done period we ship"),
    // nor is a product name with an inner capital ("TypeScript period").
    let opens_sentence = at == 1 || tokens[at - 2].ends_with(['.', '?', '!']);
    let product =
        before.chars().skip(1).any(char::is_uppercase) && before.chars().any(char::is_lowercase);
    let noun = NAMING_BEFORE.contains(&word.as_str())
        || PERIOD_NOUN_BEFORE.contains(&word.as_str())
        || promises_a_noun(tokens, at)
        || word.contains(|c: char| c.is_ascii_digit() || c == '-')
        || (before.starts_with(char::is_uppercase) && word != "i" && !opens_sentence && !product)
        || !word.chars().all(|c| c.is_alphabetic() || c == '\'');
    placed && !noun
}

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

    // Only an opening quote can start the dictation: other marks have nothing
    // to attach to.
    let mut found: Vec<(usize, usize, char)> = Vec::new();
    let mut at = 1;
    if let Some((len, OPEN_QUOTE)) = cue_at(&tokens, 0) {
        let after = tokens.get(len).map(|t| core(t)).unwrap_or_default();
        if !NOUN_AFTER.contains(&after.as_str()) {
            found.push((0, len, OPEN_QUOTE));
            at = len;
        }
    }
    while at < tokens.len() {
        if dash_at(&tokens, at) {
            found.push((at, 1, DASH));
            at += 1;
            continue;
        }
        if (is_glued_dash(tokens[at]) || is_capital_glued_dash(tokens[at]))
            && !NAMING_BEFORE.contains(&core(tokens[at - 1]).as_str())
        {
            found.push((at, 1, GLUED_DASH));
            at += 1;
            continue;
        }
        if let Some((len, mark)) = cue_at(&tokens, at) {
            let before = core(tokens[at - 1]);
            let after = tokens.get(at + len).map(|t| core(t)).unwrap_or_default();
            // "the open quote" leaves its bare "quote" alone too.
            let bare_quote_after_cue_word = mark == OPEN_QUOTE
                && len == 1
                && matches!(before.as_str(), "open" | "begin" | "end" | "close");
            // "the patient's colon": only a colon can belong to someone.
            let owned = mark == ':'
                && (before.ends_with("'s") || before.ends_with("\u{2019}s"))
                && at >= 2
                && core(tokens[at - 2]) == "the";
            if !NAMING_BEFORE.contains(&before.as_str())
                && !owned
                && !promises_a_noun(&tokens, at)
                && !NOUN_AFTER.contains(&after.as_str())
                && !bare_quote_after_cue_word
            {
                found.push((at, len, mark));
                at += len;
                continue;
            }
        }
        at += 1;
    }

    let lone_periods = lone_spoken_periods(&tokens);
    let is_weak = |&(at, len, mark): &(usize, usize, char)| {
        !lone_periods.contains(&at)
            && ((mark == GLUED_DASH && !is_capital_glued_dash(tokens[at]))
                || mark == DASH
                || (len == 1 && WEAK_CUES.contains(&core(tokens[at]).as_str())))
    };
    let found = paired_quotes(found);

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
    // After a spoken "dash", the next word joins the dash: "passed—we".
    let mut glue_next = false;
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
                if mark == DASH {
                    if tokens[at] == "dash" {
                        if let Some(last) = out.last_mut() {
                            last.truncate(last.trim_end_matches(|c| MARKS.contains(c)).len());
                            last.push('—');
                            glue_next = true;
                        }
                    } else {
                        out.push(tokens[at].replacen("-I", "—I", 1));
                    }
                    capitalize = false;
                    lower_next = false;
                    continue;
                }
                if mark == GLUED_DASH {
                    // "issue m-we" → "issue—we"; "issue M-We" too, but "M-I" keeps "I".
                    if let Some(last) = out.last_mut() {
                        last.push('—');
                        let word = &tokens[at][2..];
                        let word_core = core(word);
                        if word_core == "i" || word_core.starts_with("i'") {
                            last.push_str(word);
                        } else {
                            let mut chars = word.chars();
                            if let Some(first) = chars.next() {
                                last.extend(first.to_lowercase());
                                last.push_str(chars.as_str());
                            }
                        }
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
        let word = if open_quote {
            format!("\"{word}")
        } else {
            word
        };
        match out.last_mut() {
            Some(last) if glue_next => last.push_str(&word),
            _ => out.push(word),
        }
        glue_next = false;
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

/// Keeps quote cues only in pairs, each opening quote with the next closing
/// one; a later opening quote replaces an unclosed one, and a pair with no
/// words between ("quote unquote") stays as words.
fn paired_quotes(found: Vec<(usize, usize, char)>) -> Vec<(usize, usize, char)> {
    let mut keep = vec![true; found.len()];
    let mut open: Option<usize> = None;
    for (index, &(at, _, mark)) in found.iter().enumerate() {
        match mark {
            OPEN_QUOTE => {
                if let Some(earlier) = open.replace(index) {
                    keep[earlier] = false;
                }
            }
            CLOSE_QUOTE => match open.take() {
                Some(start) if found[start].0 + found[start].1 < at => {}
                Some(start) => {
                    keep[start] = false;
                    keep[index] = false;
                }
                None => keep[index] = false,
            },
            _ => {}
        }
    }
    if let Some(start) = open {
        keep[start] = false;
    }
    found
        .into_iter()
        .zip(keep)
        .filter_map(|(cue, kept)| kept.then_some(cue))
        .collect()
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
            // Lab F95–F99: Mac and iPhone's bare "quote".
            (
                "She said quote see you soon end quote and left period.",
                "She said \"see you soon\" and left.",
            ),
            (
                "The sign read quote no parking end quote.",
                "The sign read \"no parking\".",
            ),
            (
                "Quote we ship on Friday end quote said the manager period.",
                "\"We ship on Friday\" said the manager.",
            ),
            (
                "He called it quote unquote a success, quote fine end quote.",
                "He called it quote unquote a success, \"fine\".",
            ),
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
            "He called it quote unquote a success.",
            "He called it quote-unquote a success.",
            "Send me a quote for the repair by Friday.",
            "I quote the report often.",
            "Quote of the day, end quote.",
            "Find the open quote and the end quote.",
            "Please remove the comma after the name.",
            "Type a period at the end of the line.",
            "The trial period ends on Friday.",
            "Let's extend the trial period.",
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
            // "m-learning" stays; the last "period" counts alone.
            (
                "The m-learning app works period.",
                "The m-learning app works.",
            ),
            // Lab F79, F106, F107: a bare "dash", and the glued "-I".
            (
                "It is a well-known issue dash we fixed it period.",
                "It is a well-known issue—we fixed it.",
            ),
            (
                "The build passed dash we can ship it today period.",
                "The build passed—we can ship it today.",
            ),
            (
                "Call me tomorrow-I am busy tonight period.",
                "Call me tomorrow—I am busy tonight.",
            ),
            (
                "Hi Sam comma the build passed dash we ship today.",
                "Hi Sam, the build passed—we ship today.",
            ),
            // Lab F81, F82 with Cohere Transcribe 2 Nano: it writes the other
            // marks itself, so its capital "M-" counts alone.
            (
                "It is a known issue M-We fixed it.",
                "It is a known issue—we fixed it.",
            ),
            (
                "The build passed M-But the tests failed.",
                "The build passed—but the tests failed.",
            ),
            (
                "Call me tomorrow M-I am busy.",
                "Call me tomorrow—I am busy.",
            ),
        ] {
            assert_eq!(apply_spoken_punctuation(heard), written, "{heard}");
        }
        for text in [
            "The essay used an ellipsis to cut the quote.",
            "Remove the ellipsis.",
            "We grew m-commerce sales.",
            // A capital "M-" brand, and a capital word that opens no clause.
            "Pay with M-Pesa today.",
            "The M-Audio interface works.",
            "We bought an M-Series laptop.",
            "Add a hyphen here.",
            // A lone "dash" with no other spoken mark.
            "The build passed dash we can ship it today.",
        ] {
            assert_eq!(apply_spoken_punctuation(text), text, "{text}");
        }
        // The guards keep "dash" a word even beside a spoken mark (the last
        // "period"): lab F108–F110.
        for text in [
            "Hi Sam, I had to dash to the store period.",
            "Add a dash of salt, then stir period.",
            "Run git commit dash m and push period.",
            "Read it dash dash verbose period.",
            "He made a mad dash home period.",
            "The dash cam recorded it period.",
            "My co-I and I met period.",
        ] {
            let written = text.replace(" period.", ".");
            assert_eq!(apply_spoken_punctuation(text), written, "{text}");
        }
    }

    #[test]
    fn a_last_spoken_period_counts_alone() {
        for (heard, written) in [
            // Lab F111, F112, F114.
            ("I will be there soon period.", "I will be there soon."),
            ("I will be there soon, period.", "I will be there soon."),
            ("Thanks for the update period.", "Thanks for the update."),
            (
                "Please review the pull request period.",
                "Please review the pull request.",
            ),
            ("Send the report period", "Send the report."),
            (
                "Add a dash of salt, then stir period.",
                "Add a dash of salt, then stir.",
            ),
            // It makes the dictation speak marks: an earlier "period" counts too.
            (
                "Thanks for the update period. I will review it tomorrow period.",
                "Thanks for the update. I will review it tomorrow.",
            ),
            // Lab F117, F118: a bare "period" before a word that opens a clause.
            (
                "Thanks for the update period I will review it tomorrow.",
                "Thanks for the update. I will review it tomorrow.",
            ),
            (
                "The tests pass period we can merge now.",
                "The tests pass. We can merge now.",
            ),
            ("Done period we ship today.", "Done. We ship today."),
            // Lab F121: a product name is no era ("the Jurassic period").
            (
                "Run npm install-g TypeScript period.",
                "Run npm install-g TypeScript.",
            ),
            ("I prefer GitHub period", "I prefer GitHub."),
            // Lab F113: the recognizer's break at a spoken comma.
            (
                "Sounds good comma. See you tomorrow period.",
                "Sounds good, see you tomorrow.",
            ),
        ] {
            assert_eq!(apply_spoken_punctuation(heard), written, "{heard}");
        }
        for text in [
            // Lab F115, F116, F119, F120.
            "Your trial ends after the grace period.",
            "It was a busy period for the whole team.",
            "After the trial period we will decide.",
            "During that period we grew fast.",
            "The period ends soon.",
            "Period.",
            "We are in a busy period.",
            "It happened in the Jurassic period.",
            "It dates from the USA period.",
            "Returns are free for a two-week period.",
            "Fees are due each billing period.",
            "Refunds take one period.",
            "It was a 30 day period.",
            "The trial period ends on Friday.",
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

    // Kinds of sentences found in the everyday sentences of tatoeba.org.
    #[test]
    fn marks_named_in_everyday_sentences_stay_words() {
        for text in [
            "It was a wonderful period.",
            "It has a slow rotational period.",
            "The trial period or the full version.",
            "The doctor looked at the colon.",
            "It was a very long dash to the station.",
        ] {
            assert_eq!(spoken_marks(text).text, text, "{text}");
        }
    }
}
