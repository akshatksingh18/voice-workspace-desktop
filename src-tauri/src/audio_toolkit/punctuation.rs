//! English punctuation the recognizer often gets wrong, fixed without a model.
//!
//! - A question it ends with a period gets a question mark: "Did the build
//!   pass." → "Did the build pass?". Only clear question openings count: an
//!   auxiliary before its subject ("Can you", "Is it", "Did the"), a question
//!   word before an auxiliary ("What is", "How do", "What time is"), a few
//!   fixed phrases ("Why not", "What about") and tag endings (", right",
//!   ", isn't it"). "Do it now.", "Have a good day.", "What I mean is …",
//!   "So do I.", conditions ("Should you need help, call me"), orders ("Don't
//!   you worry") and wishes ("May we never …") stay as spoken. Checked on two
//!   million everyday sentences (features.md).
//! - A clock time written as a decimal gets a colon: "at 3.30" → "at 3:30"
//!   when am, pm or o'clock follows, or when "at", "around", "until", "till",
//!   "before" or "after" comes first and the sentence names a day, a part of
//!   the day or a meeting. Versions, amounts with a unit or "$", and
//!   percentages stay; a bare price in a sentence with a day ("closed at
//!   2.30 on Monday") would still change, so no other cue word is used.
//! - A time joined to am or pm gets a space, as the recognizer writes "10 am":
//!   "5:30pm" → "5:30 pm", "10AM" → "10 AM".
//! - "but" joining two clauses gets a comma before it: "The budget is fine
//!   but we need to cut costs." → "fine, but we". Only when a subject
//!   pronoun follows ("I", "we", "you", "they", "he", "she", "it", "there")
//!   and at least four words come before it in the clause. In eight
//!   public-domain books 598 of 606 such places have the comma; "nothing but
//!   it", "not but" and "Done but it" stay.
//! - An opening "If", "When", "Once", "Unless" or "As soon as" clause gets a
//!   comma before the main clause: "If the build passes we can merge it" →
//!   "passes, we can". Only when a subject pronoun and a modal ("can",
//!   "will", "should", "'ll", …) start the main clause three to ten words in,
//!   no mark comes before, and the word before is not one that takes the
//!   pronoun into the first clause ("If you think we can", "If I or she
//!   should"). "all you have to do is", "maybe" and a question's "would"
//!   take the comma before them; "If there's anything I can do" takes none.
//!   In the same books 93 of 133 such clauses have the comma, and
//!   the other 40 read as well with one. "When can we meet?" and "When do you
//!   think we can meet?" stay.
//! - "otherwise" joining a new clause starts a sentence: "merge it otherwise
//!   we wait" → "merge it. Otherwise, we wait". "but otherwise I", "which
//!   otherwise he" and "think otherwise" stay.
//! - A run-on after a word that ends a thought starts a new sentence: "I'm
//!   gonna be late there's a lot of traffic" → "late. There's a lot". Only
//!   after a word such as "late", "today", "done", "home", "good" or a
//!   weekday, before "there's" (or "there is/are/was/were"), "it's", "I'm",
//!   "I'll", "I've", "we're", "we'll", "they're", "that's", "I think" and a
//!   pronoun, or a closing "what do you think", in a sentence that opens with
//!   a subject pronoun (or "The", "My", … when the word is "good", "fine",
//!   "ready", …), has no comma yet and has three or more words before it; not
//!   right after "and", "until", … ("and soon there was"). It changes none of
//!   43,157 sentences in the same books. "At that time there was", "I'm sure
//!   there's", "I'm feeling good I think." and "So in the end what do you
//!   think?" stay.
//! - A question and a statement that run on are split: "… because I'm sick
//!   can we move it?" → "sick. Can we", "Do you want lunch tomorrow I'm free"
//!   → "tomorrow? I'm free"; so are "Thanks for your help I really …" and
//!   "when you get a chance also …".

use once_cell::sync::Lazy;
use regex::{Captures, Regex};

/// Applies all the fixes; English text only.
pub fn fix_english_punctuation(text: &str) -> String {
    let sentences = split_run_ons(&split_at_otherwise(&fix_clock_times(text)));
    let sentences = split_question_run_ons(&split_phrase_run_ons(&sentences));
    let clauses = comma_after_condition(&sentences);
    comma_before_but(&mark_questions(&clauses))
}

/// Clock times only, for a dictation that spoke its own "period": a spoken
/// mark wins over the question rule ("Can you send the report period").
pub fn fix_english_punctuation_keeping_periods(text: &str) -> String {
    fix_clock_times(text)
}

// ---------------------------------------------------------------- questions

const MODALS: &[&str] = &[
    "can",
    "could",
    "would",
    "will",
    "should",
    "can't",
    "couldn't",
    "wouldn't",
    "won't",
    "shouldn't",
];
const BE: &[&str] = &[
    "is", "are", "was", "were", "am", "isn't", "aren't", "wasn't", "weren't",
];
const DOES: &[&str] = &["does", "did", "doesn't", "didn't"];
/// Words that can follow an auxiliary as its subject in a question.
const SUBJECTS: &[&str] = &[
    "i",
    "you",
    "we",
    "they",
    "he",
    "she",
    "it",
    "this",
    "that",
    "these",
    "those",
    "there",
    "someone",
    "somebody",
    "anyone",
    "anybody",
    "everyone",
    "everybody",
    "the",
    "a",
    "an",
    "my",
    "your",
    "our",
    "his",
    "her",
    "their",
    "its",
    "all",
];
/// Auxiliaries a question word can come before ("What is", "How do").
const WH_AUX: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "do",
    "does",
    "did",
    "can",
    "could",
    "would",
    "will",
    "should",
    "shall",
    "have",
    "has",
    "may",
    "might",
    "isn't",
    "aren't",
    "don't",
    "doesn't",
    "didn't",
    "can't",
    "won't",
    "wouldn't",
    "shouldn't",
];
const WH_CONTRACTIONS: &[&str] = &[
    "what's", "where's", "when's", "who's", "how's", "why's", "what're", "where're", "who're",
    "how're", "how'd", "what'd", "where'd", "why'd",
];
/// Words a question may open with before its question part ("So can you …",
/// "Hey John, is it …").
const LEADS: &[&str] = &[
    "so", "and", "but", "also", "okay", "ok", "oh", "well", "alright", "hey", "hi", "hello",
    "sorry", "then", "now",
];
/// Verbs that make "Don't you …" an order.
const ORDERED: &[&str] = &[
    "dare",
    "worry",
    "forget",
    "go",
    "try",
    "touch",
    "tell",
    "move",
    "even",
    "lie",
    "quit",
    "hang",
    "disrespect",
    "threaten",
];
/// Verbs that make "Don't you ever …" one.
const ORDERED_EVER: &[&str] = &[
    "speak", "talk", "hang", "touch", "call", "come", "say", "tell", "do", "forget", "dare",
    "threaten", "let", "try", "lie", "leave", "raise", "put", "use",
];
/// Past and present verbs that make "Who …" a question on their own.
const WHO_VERBS: &[&str] = &[
    "told", "gave", "wants", "said", "wrote", "taught", "made", "took", "has", "needs", "won",
    "broke", "left", "put", "paid", "called", "sent", "else",
];
static CONTRACTED_SUBJECT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:i|you|we|they|he|she|it|that|there)['’](?:ll|d|s|m|re)\b")
        .expect("contracted subject pattern")
});
/// Words with a period that do not end a sentence ("e.g.", "Dr.", "J.").
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "st", "vs", "etc", "jr", "sr", "inc", "ltd", "co", "no", "mt",
];
const BE_LATER: &[&str] = &[
    "is", "are", "was", "were", "isn't", "aren't", "wasn't", "weren't",
];
/// Whole sentences that are questions on their own ("Any questions.").
const CHECK_INS: &[&str] = &[
    "any questions",
    "any thoughts",
    "any updates",
    "any ideas",
    "any feedback",
    "anything else",
    "sound good",
    "make sense",
];

static TAG_ENDING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i),\s+(right|correct|isn't it|aren't (you|they|we)|don't (you|they|we)|doesn't it|didn't (you|it|they|we)|won't (you|it|they)|can't (you|we)|wasn't it|weren't (you|they)|shouldn't (we|i)|haven't (you|we|they))$",
    )
    .expect("tag ending pattern")
});

/// A word as compared: lowercase, curly apostrophes made straight, and the
/// punctuation around it dropped.
fn plain(word: &str) -> String {
    word.replace('\u{2019}', "'")
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
        .to_lowercase()
}

/// Whether a sentence (without its final period) asks a question.
fn is_question(sentence: &str) -> bool {
    let body = sentence
        .trim()
        .trim_start_matches("- ")
        .trim_start_matches(['"', '\u{201c}', '(', '\'']);
    if TAG_ENDING.is_match(body) {
        return true;
    }
    let raw: Vec<&str> = body.split_whitespace().collect();
    let words: Vec<String> = raw.iter().map(|word| plain(word)).collect();
    if words.len() < 2 {
        return false;
    }
    // Skip a lead word ("So", "Hey,") and a name after it ("Hey John,").
    let mut start = 0;
    if LEADS.contains(&words[0].as_str()) {
        start = 1;
        if !raw[0].ends_with(',') && raw.len() > 2 && raw[1].ends_with(',') {
            start = 2;
        }
    } else if words.len() > 3 && words[0] == "excuse" && words[1] == "me" {
        start = 2;
    }
    // "Now is the time." is a statement, "Now, is it ready" a question.
    if words[0] == "now" && !raw[0].ends_with(',') && BE.contains(&words[1].as_str()) {
        return false;
    }
    let rest = &words[start..];
    let at = |i: usize| rest.get(i).map(String::as_str).unwrap_or("");
    let (first, second) = (at(0), at(1));

    // Fixed phrases, and check-ins that make up the whole sentence.
    if CHECK_INS.contains(&rest.join(" ").as_str()) {
        return true;
    }
    if matches!(
        (first, second),
        ("why", "not") | ("how", "come") | ("what", "about") | ("how", "about") | ("what", "if")
    ) {
        return true;
    }
    // Inversions need a third word, so "So do I." and "Is it." stay.
    if rest.len() < 3 {
        return false;
    }
    // A name ("Is John coming") or a number ("Is 5 enough") can be the
    // subject too, though not after "Will", which is also a name.
    let raw_second = raw.get(start + 1).copied().unwrap_or("");
    let named = second != "i"
        && first != "will"
        && raw_second.chars().next().is_some_and(char::is_uppercase);
    let numbered = second.chars().next().is_some_and(|c| c.is_ascii_digit());
    let subject = SUBJECTS.contains(&second) || named || numbered;
    // "Were I younger I would go", "Would that it were so", "How times have
    // changed".
    if matches!(
        (first, second, at(2)),
        ("were", "i", _) | ("would", "that", "i" | "it" | "we" | "he" | "she" | "they")
    ) || rest.join(" ") == "how times have changed"
    {
        return false;
    }
    if (MODALS.contains(&first) || BE.contains(&first) || DOES.contains(&first)) && subject {
        return !(matches!(first, "should" | "were") && states_a_condition(&raw[start..]));
    }
    match first {
        // "Do Sam a favor." asks nothing.
        "do" => {
            return named && !matches!(at(2), "a" | "the" | "this" | "that")
                || matches!(second, "i" | "you" | "we" | "they")
        }
        // "Don't you dare." orders; "Don't you agree." asks.
        "don't" => {
            return matches!(second, "i" | "you" | "we" | "they")
                && !(second == "you"
                    && (ORDERED.contains(&at(2))
                        || at(2) == "ever" && ORDERED_EVER.contains(&at(3))))
        }
        "have" | "haven't" => return matches!(second, "i" | "you" | "we" | "they"),
        "has" | "hasn't" => return subject && !matches!(second, "a" | "an"),
        // "May we never forget." is a wish.
        "shall" | "may" | "might" => {
            return matches!(second, "i" | "we")
                && !(first == "may" && matches!(at(2), "all" | "never" | "always" | "both"))
        }
        _ => {}
    }

    // "What is …", "How do …", "What time is …", "Where's …"; not "What is
    // done is done" or "What I mean is …".
    let be_later = |from: usize| rest[from..].iter().any(|w| BE_LATER.contains(&w.as_str()));
    // "What is written cannot be undone", "What's true for one may not be
    // true for another".
    let state = at(if first == "what's" { 1 } else { 2 });
    if (first == "what's" || first == "what" && matches!(second, "is" | "was"))
        && (matches!(state, "true" | "done" | "right" | "good")
            || state.ends_with("ing")
            || state.ends_with("en"))
        && rest[2..].windows(2).any(|pair| {
            matches!(
                pair[0].as_str(),
                "cannot" | "can't" | "may" | "might" | "won't" | "must"
            ) && matches!(pair[1].as_str(), "be" | "not")
        })
    {
        return false;
    }
    if WH_CONTRACTIONS.contains(&first) {
        // "What's more, …" and "What's worse, …" add a point.
        let adds_a_point = first == "what's" && matches!(second, "more" | "worse");
        return !adds_a_point && !be_later(1);
    }
    let wh = matches!(
        first,
        "what" | "where" | "when" | "why" | "who" | "how" | "whose"
    );
    if wh && WH_AUX.contains(&second) {
        // "How do you know he is here" asks, whatever comes later.
        let subject_next = SUBJECTS.contains(&at(2))
            || raw
                .get(start + 2)
                .is_some_and(|word| word.starts_with(char::is_uppercase));
        let asked = !BE.contains(&second) && subject_next;
        // "What doesn't kill you makes you stronger."
        let subject_clause = first == "what"
            && matches!(second, "doesn't" | "didn't" | "can't" | "won't")
            && !subject_next;
        return asked || !(subject_clause || be_later(2));
    }
    // "Where exactly is it", "Who else did you ask".
    if wh && matches!(second, "else" | "exactly") && WH_AUX.contains(&at(2)) {
        return true;
    }
    if first == "who" && WHO_VERBS.contains(&second) {
        return !be_later(2);
    }
    // "What kind of plan is it", "How many good people do we need".
    let counted = match (first, second) {
        ("what", "kind" | "kinds" | "sort" | "sorts" | "type" | "types") => at(2) == "of",
        ("how", "many" | "much") => !SUBJECTS.contains(&at(2)),
        _ => false,
    };
    if counted {
        let aux = (2..=5).find(|&i| WH_AUX.contains(&at(i)));
        return aux.is_some_and(|i| !be_later(i + 1));
    }
    // "What time is it", "Which file did you change", "How old are you"; not
    // "When I was young, …", "What Tom did helped" or "How it is made".
    if matches!(first, "what" | "which" | "whose" | "how")
        && !SUBJECTS.contains(&second)
        && !matches!(second, "happened" | "matters" | "followed" | "remained")
        && !named
        && WH_AUX.contains(&at(2))
    {
        return !be_later(3);
    }
    if first == "which" && WH_AUX.contains(&second) && !BE.contains(&second) {
        return true;
    }
    first == "how"
        && matches!(second, "many" | "much" | "long" | "often" | "far" | "old")
        && WH_AUX.contains(&at(3))
}

/// Whether "Should …" or "Were …" sets a condition: "Should you need help,
/// call me", "Were I you, I would wait". The main clause follows a comma.
fn states_a_condition(raw: &[&str]) -> bool {
    // "Should you change your mind let me know", without the comma.
    if raw.len() > 4 && !matches!(plain(raw[1]).as_str(), "i" | "we") {
        let promised = raw[3..].windows(2).any(|pair| {
            matches!(
                (plain(pair[0]).as_str(), plain(pair[1]).as_str()),
                ("let", "me" | "us") | ("i" | "we", "will") | ("call" | "contact", "me" | "us")
            ) || matches!(plain(pair[0]).as_str(), "i'll" | "we'll" | "please")
        });
        if promised {
            return true;
        }
    }
    raw.windows(2).any(|pair| {
        pair[0].ends_with(',')
            && (SUBJECTS.contains(&plain(pair[1]).as_str())
                || matches!(plain(pair[1]).as_str(), "please" | "just" | "do" | "don't")
                || CONTRACTED_SUBJECT.is_match(pair[1]))
    })
}

/// The word just before byte `end`, without its final period.
fn word_before(text: &str, end: usize) -> &str {
    text[..end].rsplit(char::is_whitespace).next().unwrap_or("")
}

/// The byte where the sentence holding byte `at` starts: just after the last
/// end mark or line break before it.
fn sentence_start(text: &str, at: usize) -> usize {
    text[..at].rfind(['.', '!', '?', '\n']).map_or(0, |i| i + 1)
}

/// Whether the period at byte `at` belongs to an abbreviation or an initial.
fn is_abbreviation(text: &str, at: usize) -> bool {
    let word = word_before(text, at);
    let bare = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    bare.contains('.')
        || ABBREVIATIONS.contains(&bare.to_lowercase().as_str())
        || (bare.chars().count() == 1 && bare.chars().all(|c| c.is_alphabetic()))
}

/// Ends each sentence that asks a question with "?" instead of ".".
fn mark_questions(text: &str) -> String {
    // (sentence start, period position) for each sentence ending in a period.
    let mut periods: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next = chars.peek().map(|(_, next)| *next);
        if c == '\n' {
            start = i + 1;
        } else if matches!(c, '.' | '!' | '?') && next.is_none_or(char::is_whitespace) {
            let ends_text = next.is_none_or(|next| next == '\n');
            if c == '.' && !ends_text && is_abbreviation(text, i) {
                continue;
            }
            // "Well, yes ..." trails off and asks nothing.
            if c == '.' && !text[..i].ends_with('.') {
                periods.push((start, i));
            }
            start = i + 1;
        } else if matches!(c, '.' | '!' | '?')
            && matches!(next, Some('"' | '\u{201d}'))
            && text[i + 1..]
                .chars()
                .nth(1)
                .is_some_and(char::is_whitespace)
        {
            // "Are you there?" "I'm on my way.": a new speaker.
            start = i + 1 + next.map_or(0, char::len_utf8);
        }
    }

    let mut out = String::with_capacity(text.len() + 4);
    let mut copied = 0;
    for (start, period) in periods {
        if !is_question(&text[start..period]) {
            continue;
        }
        out.push_str(&text[copied..period]);
        // "3 p.m." keeps its period: "3 p.m.?".
        if word_before(text, period).contains('.') {
            out.push_str(".?");
        } else {
            out.push('?');
        }
        copied = period + 1;
    }
    out.push_str(&text[copied..]);
    out
}

// ------------------------------------------------------------ "but" commas

static BUT_CLAUSE: Lazy<Regex> = Lazy::new(|| {
    // A word must follow: "I've loved no one but you." has no clause.
    Regex::new(
        r"(?P<prev>[\w'’%)]+)\s+but\s+(?:I|(?i:we|you|they|he|she|it|there))(?:['’]\w+)?\s+\w",
    )
    .expect("but clause pattern")
});

/// Words before "but" that make it mean "except" or "than" ("nothing but").
const NOT_A_CLAUSE: &[&str] = &[
    "not", "no", "nothing", "anything", "all", "none", "cannot", "can't", "couldn't",
];

/// Adds the comma before a "but" that starts a new clause.
fn comma_before_but(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut copied = 0;
    for caps in BUT_CLAUSE.captures_iter(text) {
        let prev = caps.name("prev").unwrap();
        if NOT_A_CLAUSE.contains(&plain(prev.as_str()).as_str()) {
            continue;
        }
        // The clause starts after the last comma, colon, dash, bracket, line
        // break or sentence end.
        let before = &text[..prev.end()];
        let start = before
            .char_indices()
            .filter(|&(i, c)| {
                matches!(
                    c,
                    ',' | ';' | ':' | '—' | '–' | '(' | ')' | '\n' | '"' | '“' | '”'
                ) || (matches!(c, '.' | '!' | '?')
                    && before[i + 1..].starts_with(char::is_whitespace))
            })
            .map(|(i, c)| i + c.len_utf8())
            .last()
            .unwrap_or(0);
        if before[start..].split_whitespace().count() < 4 {
            continue;
        }
        out.push_str(&text[copied..prev.end()]);
        out.push(',');
        copied = prev.end();
    }
    out.push_str(&text[copied..]);
    out
}

// ------------------------------------------------- condition clause commas

static CONDITION_OPENING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?:^|[.!?]\s+|\n)(?:If|When|Once|Unless|As soon as)\s").expect("condition pattern")
});

/// Modals (and contractions) that start the main clause after its subject.
const MODALS_AFTER_SUBJECT: &[&str] = &[
    "can",
    "will",
    "should",
    "could",
    "would",
    "may",
    "might",
    "must",
    "shall",
    "need",
    "have",
    "can't",
    "won't",
    "couldn't",
    "shouldn't",
    "wouldn't",
];
/// Words after which a pronoun still belongs to the opening clause.
const KEEPS_CLAUSE: &[&str] = &[
    "or", "and", "that", "think", "know", "hope", "say", "said", "believe", "mean", "feel",
    "guess", "if", "than", "whether", "because", "so", "but", "what", "where", "how", "why",
    "when", "who", "which", "as", "tell", "told", "see", "wish", "sure", "suppose", "afraid",
    "find", "found", "ask", "asked", "then", "to", "for", "with", "of",
];
/// Nouns that "there is" leaves open: "If there's anything I can do".
const OPEN_NOUNS: &[&str] = &[
    "anything",
    "something",
    "nothing",
    "anyone",
    "anybody",
    "someone",
    "somebody",
    "anywhere",
    "way",
    "chance",
    "thing",
    "one",
    "place",
    "reason",
];
/// Auxiliaries that make "When …" a question ("When can we meet?").
const QUESTION_AUX: &[&str] = &[
    "is", "are", "was", "were", "do", "does", "did", "can", "could", "will", "would", "should",
    "have", "has", "had", "shall", "may", "might",
];

/// Adds the comma after an opening condition clause.
fn comma_after_condition(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut copied = 0;
    for opening in CONDITION_OPENING.find_iter(text) {
        let start = opening.end();
        if start < copied {
            continue;
        }
        let Some(at) = main_clause_start(text, opening.start(), start) else {
            continue;
        };
        out.push_str(&text[copied..at]);
        out.push(',');
        copied = at;
    }
    out.push_str(&text[copied..]);
    out
}

/// Where the main clause's subject begins: the byte after the word before
/// it, or `None` when the sentence does not look like "If …, we can …".
fn main_clause_start(text: &str, sentence: usize, start: usize) -> Option<usize> {
    let opener = text[sentence..start]
        .trim()
        .trim_start_matches(['.', '!', '?'])
        .trim();
    let rest = &text[start..];
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut offset = 0;
    for word in rest.split(' ') {
        if !word.is_empty() {
            words.push((start + offset, word));
        }
        offset += word.len() + 1;
        if words.len() > 11 {
            break;
        }
    }
    if opener == "When"
        && words
            .first()
            .is_some_and(|(_, w)| QUESTION_AUX.contains(&plain(w).as_str()))
    {
        return None;
    }
    let opener_words = opener.split_whitespace().count();
    for index in 0..words.len().saturating_sub(1) {
        let (_, word) = words[index];
        // A mark inside the clause means the recognizer punctuated it.
        if word.contains([',', ';', ':', '.', '!', '?', '—', '–', '"', '(', ')', '\n']) {
            return None;
        }
        let position = opener_words + index;
        if position < 3 {
            continue;
        }
        if position > 10 {
            return None;
        }
        let lower = plain(word);
        let subject = word == "I"
            || matches!(lower.as_str(), "we" | "you" | "they" | "he" | "she" | "it")
            || [
                "i'll", "we'll", "you'll", "they'll", "he'll", "she'll", "it'll",
            ]
            .contains(&lower.as_str());
        if !subject {
            continue;
        }
        let contracted = lower.ends_with("'ll");
        let modal = plain(words[index + 1].1);
        if !contracted && !MODALS_AFTER_SUBJECT.contains(&modal.as_str()) {
            continue;
        }
        let before = if index == 0 {
            opener.rsplit(' ').next().unwrap_or("")
        } else {
            words[index - 1].1
        };
        let before = plain(before);
        if KEEPS_CLAUSE.contains(&before.as_str()) {
            return None;
        }
        let clause: Vec<String> = words[..index].iter().map(|(_, w)| plain(w)).collect();
        let said = |word: &str| clause.iter().any(|w| w == word);
        let earlier = |back: usize| index.checked_sub(back).map_or("", |i| clause[i].as_str());
        // "If you need help all you have to do is call": the comma goes
        // before "all".
        if before == "all" && !matches!(earlier(2), "at" | "your" | "it" | "them") {
            let tail = text[words[index].0..].split(['.', '?', '!']).next();
            return (position > 4 && tail.is_some_and(|tail| tail.contains(" do is ")))
                .then(|| text[..words[index - 1].0].trim_end().len());
        }
        // "If you had the job would you have taken it", "If you're cold maybe
        // you should …": the comma goes before "would" or "maybe".
        let asks = matches!(
            before.as_str(),
            "would" | "could" | "can" | "will" | "should" | "do" | "did"
        ) && matches!(modal.as_str(), "have" | "need")
            && !SUBJECTS.contains(&earlier(2))
            && !matches!(earlier(2), "to" | "not")
            && !earlier(2).ends_with("n't")
            && index > 1
            && !words[index - 2].1.starts_with(char::is_uppercase);
        if position > 3 && index > 1 && (asks || matches!(before.as_str(), "maybe" | "perhaps")) {
            let back = if asks && matches!(earlier(2), "what" | "why" | "how" | "where") {
                2
            } else {
                1
            };
            return Some(text[..words[index - back].0].trim_end().len());
        }
        // "If there's anything I can do", "the first thing you should say",
        // "how much time I have", "everything you can": the clause goes on.
        let there = said("there") || said("there's");
        if there && OPEN_NOUNS.contains(&before.as_str())
            || matches!(before.as_str(), "thing" | "one" | "way")
                && matches!(earlier(2), "first" | "only" | "last" | "best")
            || said("how") && (said("much") || said("many"))
            || before == "everything" && lower == "you" && matches!(modal.as_str(), "can" | "could")
        {
            return None;
        }
        let (at, _) = words[index];
        // The comma goes right after the previous word.
        return Some(text[..at].trim_end().len());
    }
    None
}

// ------------------------------------------------------- "otherwise" breaks

static OTHERWISE_CLAUSE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?P<prev>[\w'’%)]+) otherwise (?P<subject>I|we|you|they|he|she|it)\b")
        .expect("otherwise pattern")
});

/// Words before "otherwise" that keep it inside the clause.
const KEEPS_OTHERWISE: &[&str] = &[
    "but", "for", "which", "that", "and", "or", "who", "not", "than", "think", "thinks", "thought",
    "say", "said", "decide", "decided", "know", "knew", "do", "did", "because", "since", "if",
    "when",
];

/// Starts a new sentence at an "otherwise" that joins two clauses.
fn split_at_otherwise(text: &str) -> String {
    OTHERWISE_CLAUSE
        .replace_all(text, |caps: &Captures| {
            let prev = &caps["prev"];
            let whole = caps.get(0).unwrap();
            let words_before = text[sentence_start(text, whole.start())..whole.start()]
                .split_whitespace()
                .count()
                + 1;
            if KEEPS_OTHERWISE.contains(&plain(prev).as_str()) || words_before < 3 {
                return whole.as_str().to_string();
            }
            format!("{prev}. Otherwise, {}", &caps["subject"])
        })
        .into_owned()
}

// ------------------------------------------------------------ run-on breaks

static RUN_ON: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?P<prev>[A-Za-z]+) (?P<next>there(?:'s|’s| is| are| was| were)|it(?:'s|’s)",
        r"|I(?:'m|’m|'ll|’ll|'ve|’ve)|we(?:'re|’re|'ll|’ll)|they(?:'re|’re)|that(?:'s|’s)",
        r"|I think (?:we|it|you|they|that|he|she|I|there)|what do you think)\b"
    ))
    .expect("run-on pattern")
});

/// Words that end a thought, after which a new clause starts a sentence.
const ENDS_A_THOUGHT: &[&str] = &[
    "late",
    "early",
    "today",
    "tonight",
    "tomorrow",
    "yesterday",
    "already",
    "again",
    "anymore",
    "soon",
    "ready",
    "done",
    "busy",
    "home",
    "too",
    "lately",
    "outside",
    "downstairs",
    "upstairs",
    "asleep",
    "awake",
    "away",
    "back",
    "good",
    "fine",
    "great",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Ending words that also end a clause whose subject is a noun ("The
/// results look good"); time words do not ("The day before yesterday").
const ENDS_A_DESCRIPTION: &[&str] = &["good", "fine", "great", "ready", "done", "busy"];

/// Determiners that open a noun subject.
const NOUN_OPENINGS: &[&str] = &["the", "this", "my", "our", "your", "his", "her", "their"];

/// Openings of a sentence whose first clause has its own subject.
const SUBJECT_OPENINGS: &[&str] = &[
    "i", "i'm", "i'll", "i've", "i'd", "we", "we're", "we'll", "we've", "you", "you're", "you'll",
    "it", "it's", "he", "she", "he's", "she's", "they", "they're", "that's",
];

/// Words before the ending word that keep the next clause attached.
const LINKS_BEFORE: &[&str] = &[
    "and", "but", "or", "so", "until", "since", "because", "if", "when", "that", "how", "think",
    "thought", "guess", "hope", "say", "a",
];

/// Whether a clause `before` (split into `words`) ends on a word that ends a
/// thought, with no mark in it, three or more words and no link word right
/// before that last word ("and soon").
fn ends_a_thought(before: &str, words: &[&str]) -> bool {
    words.len() >= 3
        && ENDS_A_THOUGHT.contains(&plain(words[words.len() - 1]).as_str())
        && !before.contains([',', ';', ':'])
        && !LINKS_BEFORE.contains(&plain(words[words.len() - 2]).as_str())
}

/// Starts a new sentence where a clause runs on after a word that ends one,
/// again on the result, so a later run-on sees the sentence the earlier
/// split started.
fn split_run_ons(text: &str) -> String {
    let mut text = text.to_string();
    for _ in 0..4 {
        let next = split_run_ons_once(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text
}

fn split_run_ons_once(text: &str) -> String {
    RUN_ON
        .replace_all(text, |caps: &Captures| {
            let whole = caps.get(0).unwrap();
            let prev = caps.name("prev").unwrap();
            let before = &text[sentence_start(text, whole.start())..prev.end()];
            let words: Vec<&str> = before.split_whitespace().collect();
            let ending = plain(prev.as_str());
            let next = &caps["next"];
            // "what do you think" only as the sentence's last words.
            let ends_sentence = text[whole.end()..]
                .chars()
                .next()
                .is_none_or(|c| matches!(c, '.' | '?' | '!' | '\n'));
            let opening = words.first().map(|w| plain(w)).unwrap_or_default();
            let has_subject = SUBJECT_OPENINGS.contains(&opening.as_str())
                || (NOUN_OPENINGS.contains(&opening.as_str())
                    && ENDS_A_DESCRIPTION.contains(&ending.as_str()));
            let runs_on = ends_a_thought(before, &words)
                && has_subject
                && (next != "what do you think" || ends_sentence);
            // "… that if I die today I'll haunt you": the clause "if" needs.
            let promised = next.ends_with("ll")
                && words
                    .iter()
                    .any(|w| matches!(plain(w).as_str(), "if" | "when" | "once" | "unless"));
            if !runs_on || promised {
                return whole.as_str().to_string();
            }
            format!("{}. {}", prev.as_str(), capitalized(next))
        })
        .into_owned()
}

// ------------------------------------------------- run-ons around questions

/// "… because I'm sick can we move it to Friday?": a question run on after a
/// statement.
static QUESTION_AFTER_STATEMENT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"\b(?P<prev>[A-Za-z'’]+) (?P<next>(?i:can|could|should|would|will|do|did|are|shall)",
        r" (?i:we|you|I|they) (?P<after>[A-Za-z'’]+) [A-Za-z])"
    ))
    .expect("question after statement pattern")
});

/// Words before an inverted "can we" that keep it inside the sentence ("I
/// wonder how can we", "and so would you").
const KEEPS_QUESTION: &[&str] = &[
    "and", "but", "or", "so", "until", "since", "because", "if", "when", "what", "how", "why",
    "where", "who", "whether", "that", "which", "than", "as", "nor", "though", "wonder", "ask",
    "asked", "know", "see", "tell", "say", "not", "would", "could", "should", "will", "can", "do",
    "did", "must", "might", "may",
];

/// Auxiliaries that open a question before its subject.
const QUESTION_OPENINGS: &[&str] = &[
    "do", "does", "did", "can", "could", "would", "will", "are", "is", "should", "have", "has",
];
const QUESTION_SUBJECTS: &[&str] = &["you", "we", "i", "they", "he", "she", "it"];

/// The end mark of the sentence that goes on at byte `at`, with its byte: the
/// first "?" or "!", or a period before a space or the end ("a.m." goes on).
fn sentence_end_mark(text: &str, at: usize) -> Option<(usize, char)> {
    let mut chars = text[at..].char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '?' | '!' => return Some((at + i, c)),
            '\n' => return None,
            '.' if chars.peek().is_none_or(|(_, next)| next.is_whitespace()) => {
                return Some((at + i, c))
            }
            _ => {}
        }
    }
    None
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

/// Splits a question from the statement it runs on from, either way round:
/// "I can't make it today because I'm sick can we move it to Friday?" →
/// "… sick. Can we move it to Friday?", and "Do you want to grab lunch
/// tomorrow I'm free after 12?" → "… tomorrow? I'm free after 12." Only with
/// no comma before, and for a question after a statement only in a sentence
/// the recognizer already ended with "?"; one that opens as a question may
/// end with "." (the question mark comes later).
fn split_question_run_ons(text: &str) -> String {
    let mut text = split_question_after_statement(text);
    for _ in 0..4 {
        match statement_after_question(&text) {
            Some(next) => text = next,
            None => break,
        }
    }
    text
}

fn split_question_after_statement(text: &str) -> String {
    QUESTION_AFTER_STATEMENT
        .replace_all(text, |caps: &Captures| {
            let whole = caps.get(0).unwrap();
            let prev = caps.name("prev").unwrap();
            let before = &text[sentence_start(text, whole.start())..prev.end()];
            let words: Vec<&str> = before.split_whitespace().collect();
            let opening = words.first().map(|w| plain(w)).unwrap_or_default();
            let asks = sentence_end_mark(text, whole.end()).is_some_and(|(_, c)| c == '?');
            let splits = asks
                && words.len() >= 3
                && SUBJECT_OPENINGS.contains(&opening.as_str())
                && !before.contains([',', ';', ':'])
                && !prev.as_str().starts_with(char::is_uppercase)
                && !KEEPS_QUESTION.contains(&plain(prev.as_str()).as_str())
                && plain(&caps["after"]) != "not";
            if splits {
                format!("{}. {}", prev.as_str(), capitalized(&caps["next"]))
            } else {
                whole.as_str().to_string()
            }
        })
        .into_owned()
}

fn statement_after_question(text: &str) -> Option<String> {
    RUN_ON.captures_iter(text).find_map(|caps| {
        let whole = caps.get(0).unwrap();
        let prev = caps.name("prev").unwrap();
        let next = caps.name("next").unwrap();
        let before = &text[sentence_start(text, whole.start())..prev.end()];
        let words: Vec<&str> = before.split_whitespace().collect();
        let (end, mark) = sentence_end_mark(text, whole.end())?;
        let splits = matches!(mark, '?' | '.')
            && ends_a_thought(before, &words)
            && QUESTION_OPENINGS.contains(&plain(words[0]).as_str())
            && QUESTION_SUBJECTS.contains(&plain(words[1]).as_str())
            && next.as_str() != "what do you think";
        splits.then(|| {
            format!(
                "{}? {}{}.{}",
                &text[..prev.end()],
                capitalized(next.as_str()),
                &text[next.end()..end],
                &text[end + 1..]
            )
        })
    })
}

/// In an email's body, a question run on after a statement gets its own
/// sentence even without the recognizer's "?": "follow up on the proposal
/// can you send the numbers." → "… proposal. Can you send the numbers?"
pub(crate) fn split_questions_in_body(body: &str) -> String {
    let split = QUESTION_AFTER_STATEMENT.replace_all(body, |caps: &Captures| {
        let whole = caps.get(0).unwrap();
        let prev = caps.name("prev").unwrap();
        let before = &body[sentence_start(body, whole.start())..prev.end()];
        let splits = before.split_whitespace().count() >= 3
            && !before.contains([',', ';', ':'])
            && !prev.as_str().starts_with(char::is_uppercase)
            && !KEEPS_QUESTION.contains(&plain(prev.as_str()).as_str())
            && plain(&caps["after"]) != "not";
        if splits {
            format!("{}. {}", prev.as_str(), capitalized(&caps["next"]))
        } else {
            whole.as_str().to_string()
        }
    });
    if split == body {
        body.to_string()
    } else {
        mark_questions(&split)
    }
}

// ------------------------------------------------------ phrases that end one

/// "Thanks for your help I really appreciate it." → "… help. I really …".
static THANKS_RUN_ON: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?P<lead>^|[.!?]\s+)(?P<thanks>(?i:thanks|thank you)(?i: so much| very much| a lot)?",
        r" for\b[^,;:.!?\n]*?) (?P<next>I really|I appreciate|I owe|I(?:'|’)ll|I(?:'|’)m|I hope",
        r"|it means|that means|it was|that was|this was)\b"
    ))
    .expect("thanks run-on pattern")
});

/// "… when you get a chance also check the test." → "… chance. Also check …".
static CHANCE_RUN_ON: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?P<chance>when you (?:get|have) a (?:chance|minute|moment|second|sec))",
        r" (?P<next>also|please|thanks|thank you|let me|I(?:'|’)ll|I(?:'|’)m|I|we|it(?:'|’)s",
        r"|there(?:'|’)s)\b"
    ))
    .expect("chance run-on pattern")
});

/// Starts a new sentence after a thanks or "when you get a chance" that a
/// new clause runs on from.
fn split_phrase_run_ons(text: &str) -> String {
    let thanked = THANKS_RUN_ON.replace_all(text, |caps: &Captures| {
        // "Thanks for telling me that it was you."
        if matches!(
            word_before(&caps["thanks"], caps["thanks"].len()),
            "that" | "what" | "how"
        ) {
            return caps[0].to_string();
        }
        format!(
            "{}{}. {}",
            &caps["lead"],
            &caps["thanks"],
            capitalized(&caps["next"])
        )
    });
    CHANCE_RUN_ON
        .replace_all(&thanked, |caps: &Captures| {
            format!("{}. {}", &caps["chance"], capitalized(&caps["next"]))
        })
        .into_owned()
}

// ------------------------------------------------------------- clock times

static SUFFIXED_TIME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(\d{1,2})\.([0-5]\d)(\s?)(a\.m\.|p\.m\.|am\b|pm\b|o'clock\b)")
        .expect("suffixed time pattern")
});
static CUED_TIME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(at|around|until|till|before|after)(\s+)(\d{1,2})\.([0-5]\d)\b")
        .expect("cued time pattern")
});
static JOINED_MERIDIEM: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(\d{1,2})(:[0-5]\d)?(am|pm)\b").expect("joined am/pm pattern"));
/// An hour in words before a.m. or p.m. ("three p.m.", "three thirty pm"), as
/// the recognizer writes some short recordings. A bare "am" is a verb, and a
/// capital "PM" a job, so those need a time cue before the hour.
static WORD_MERIDIEM: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"\b(?:(?P<cue>(?i:at|around|until|till|before|after|by|from|to|past)\s+))?(?P<hour>(?i:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve))(?:[\s:]+(?P<minutes>(?i:oh\s+(?:one|two|three|four|five|six|seven|eight|nine)|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|(?:twenty|thirty|forty|fifty)(?:[\s-](?:one|two|three|four|five|six|seven|eight|nine))?)))?(?P<space>\s+)(?P<half>a\.m\.|p\.m\.|pm\b|am\b|AM\b|PM\b|A\.M\.|P\.M\.)",
    )
    .expect("word a.m./p.m. pattern")
});
/// "From one to 3 p.m.": the first hour of a range, once the second has digits.
static RANGE_START: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(from|between)(\s+)(one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)(\s+(?:to|and|until|till)\s+\d{1,2}(?::\d\d)?\s?[ap]\.?m\b)",
    )
    .expect("range start pattern")
});
/// An hour and minutes said as words with the recognizer's colon between them
/// ("eleven: thirty"): the colon shows it is a time.
static WORD_TIME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve):\s*(oh\s+(?:one|two|three|four|five|six|seven|eight|nine)|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|(?:twenty|thirty|forty|fifty)(?:[\s-](?:one|two|three|four|five|six|seven|eight|nine)\b)?)\b",
    )
    .expect("word time pattern")
});
/// An hour and minutes said as words with no colon, right after a time cue
/// ("at eleven thirty"), as Cohere Transcribe 2 Nano writes them; only in a
/// sentence about a time of day.
static SPACED_WORD_TIME: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(at|around|until|till|before|after|by|from)(\s+)(one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\s+(oh\s+(?:one|two|three|four|five|six|seven|eight|nine)|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|(?:twenty|thirty|forty|fifty)(?:[\s-](?:one|two|three|four|five|six|seven|eight|nine)\b)?)\b",
    )
    .expect("spaced word time pattern")
});
const DIGIT_WORDS: &[&str] = &[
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
const TENS_WORDS: &[&str] = &["twenty", "thirty", "forty", "fifty"];
/// Words right before a time ("at eleven: thirty").
const TIME_CUES: &[&str] = &[
    "at", "around", "until", "till", "before", "after", "by", "from",
];

/// The value of a number said in words up to fifty-nine ("oh five", "thirty
/// five", "twenty-one").
fn word_value(words: &str) -> Option<u32> {
    let lower = words.to_lowercase();
    let mut total = 0;
    for word in lower.split(|c: char| c.is_whitespace() || c == '-') {
        if word.is_empty() || word == "oh" {
            continue;
        }
        if let Some(value) = DIGIT_WORDS.iter().position(|w| *w == word) {
            total += value as u32;
        } else if let Some(value) = TENS_WORDS.iter().position(|w| *w == word) {
            total += 20 + 10 * value as u32;
        } else {
            return None;
        }
    }
    Some(total)
}

/// Words that show a sentence is about a time of day.
const TIME_WORDS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "today",
    "tomorrow",
    "tonight",
    "yesterday",
    "morning",
    "afternoon",
    "evening",
    "noon",
    "midnight",
    "meeting",
    "meet",
    "call",
    "lunch",
    "dinner",
    "breakfast",
    "appointment",
    "standup",
    "class",
    "flight",
    "train",
];
/// Words after a number that make it a quantity, not a time.
const UNIT_WORDS: &[&str] = &[
    "dollars",
    "dollar",
    "euros",
    "euro",
    "pounds",
    "percent",
    "million",
    "billion",
    "thousand",
    "kilos",
    "kg",
    "km",
    "miles",
    "meters",
    "seconds",
    "minutes",
    "hours",
    "ms",
    "milliseconds",
    "gb",
    "mb",
    "points",
    "version",
];

/// The sentence around bytes `start..end`.
fn sentence_around(text: &str, start: usize, end: usize) -> &str {
    let is_end = |(i, c): &(usize, char)| {
        *c == '\n'
            || (matches!(*c, '.' | '!' | '?')
                && text[i + c.len_utf8()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace))
    };
    let from = text[..start]
        .char_indices()
        .filter(|item| is_end(item))
        .last()
        .map_or(0, |(i, c)| i + c.len_utf8());
    let to = text[end..]
        .char_indices()
        .map(|(i, c)| (end + i, c))
        .find(|item| is_end(item))
        .map_or(text.len(), |(i, _)| i);
    &text[from..to]
}

/// Whether the number ending at byte `end` goes on as a longer number, a
/// percentage or a quantity ("2.10.5", "2.30%", "2.30 dollars").
fn continues_as_quantity(text: &str, end: usize) -> bool {
    let after = &text[end..];
    let mut chars = after.chars();
    match chars.next() {
        Some('%') => return true,
        Some('.') if chars.next().is_some_and(|c| c.is_ascii_digit()) => return true,
        _ => {}
    }
    after
        .split_whitespace()
        .next()
        .is_some_and(|word| UNIT_WORDS.contains(&plain(word).as_str()))
}

/// Whether the character before byte `start` makes the number part of a
/// longer one or an amount ("1.2.30", "$2.30").
fn follows_number(text: &str, start: usize) -> bool {
    text[..start]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | '$' | '€' | '£'))
}

fn valid_time(hour: &str, max_hour: u32) -> bool {
    hour.parse::<u32>().is_ok_and(|hour| hour <= max_hour)
}

/// Writes "3.30 pm" as "3:30 pm", and "at 3.30" as "at 3:30" when the
/// sentence is about a time of day.
fn fix_clock_times(text: &str) -> String {
    let halved = WORD_MERIDIEM.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("match");
        let half = &caps["half"];
        let cue = caps.name("cue").map_or("", |cue| cue.as_str());
        // "Twenty-one p.m." goes on from another number.
        let in_number = cue.is_empty()
            && (text[..whole.start()].ends_with('-')
                || text[..whole.start()]
                    .split_whitespace()
                    .next_back()
                    .is_some_and(|word| word_value(&plain(word)).is_some_and(|value| value > 0)));
        if in_number || (cue.is_empty() && matches!(half, "am" | "AM" | "PM")) {
            return whole.as_str().to_string();
        }
        let hour = word_value(&caps["hour"]).unwrap_or_default();
        let minutes = caps
            .name("minutes")
            .and_then(|words| word_value(words.as_str()))
            .map_or(String::new(), |minutes| format!(":{minutes:02}"));
        format!("{cue}{hour}{minutes}{}{half}", &caps["space"])
    });
    let ranged = RANGE_START.replace_all(&halved, |caps: &Captures| {
        let hour = word_value(&caps[3]).unwrap_or_default();
        format!("{}{}{hour}{}", &caps[1], &caps[2], &caps[4])
    });
    let text: &str = ranged.as_ref();
    let worded = WORD_TIME.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("match");
        let cued = text[..whole.start()]
            .split_whitespace()
            .next_back()
            .is_some_and(|word| TIME_CUES.contains(&plain(word).as_str()));
        let about_time = cued
            || sentence_around(text, whole.start(), whole.end())
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| TIME_WORDS.contains(&word.to_lowercase().as_str()));
        match (word_value(&caps[1]), word_value(&caps[2])) {
            (Some(hour), Some(minutes))
                if about_time && !continues_as_quantity(text, whole.end()) =>
            {
                format!("{hour}:{minutes:02}")
            }
            _ => whole.as_str().to_string(),
        }
    });
    let text: &str = worded.as_ref();
    let spaced = SPACED_WORD_TIME.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("match");
        let about_time = sentence_around(text, whole.start(), whole.end())
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| TIME_WORDS.contains(&word.to_lowercase().as_str()));
        match (word_value(&caps[3]), word_value(&caps[4])) {
            (Some(hour), Some(minutes))
                if about_time && !continues_as_quantity(text, whole.end()) =>
            {
                format!("{}{}{hour}:{minutes:02}", &caps[1], &caps[2])
            }
            _ => whole.as_str().to_string(),
        }
    });
    let text: &str = spaced.as_ref();
    let suffixed = SUFFIXED_TIME.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("match");
        let hour = &caps[1];
        if follows_number(text, whole.start())
            || !valid_time(hour, 12)
            || hour.parse::<u32>() == Ok(0)
        {
            return whole.as_str().to_string();
        }
        format!("{hour}:{}{}{}", &caps[2], &caps[3], &caps[4])
    });
    let text: &str = suffixed.as_ref();
    let cued = CUED_TIME.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("match");
        let about_time = sentence_around(text, whole.start(), whole.end())
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| TIME_WORDS.contains(&word.to_lowercase().as_str()));
        if !about_time || !valid_time(&caps[3], 23) || continues_as_quantity(text, whole.end()) {
            return whole.as_str().to_string();
        }
        format!("{}{}{}:{}", &caps[1], &caps[2], &caps[3], &caps[4])
    });
    let text: &str = cued.as_ref();
    JOINED_MERIDIEM
        .replace_all(text, |caps: &Captures| {
            let hour = &caps[1];
            if !valid_time(hour, 12) || hour.parse::<u32>() == Ok(0) {
                return caps[0].to_string();
            }
            let minutes = caps.get(2).map_or("", |m| m.as_str());
            format!("{hour}{minutes} {}", &caps[3])
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_get_a_question_mark() {
        let cases = [
            (
                "Did the build pass. If not, check the logs.",
                "Did the build pass? If not, check the logs.",
            ),
            ("Can you send me the file.", "Can you send me the file?"),
            (
                "Hey John, can you send me the file.",
                "Hey John, can you send me the file?",
            ),
            ("Hey, is it ready yet.", "Hey, is it ready yet?"),
            (
                "So what is the plan for tomorrow.",
                "So what is the plan for tomorrow?",
            ),
            ("What time is it now.", "What time is it now?"),
            ("How are you doing today.", "How are you doing today?"),
            (
                "Are we still meeting at 3 pm.",
                "Are we still meeting at 3 pm?",
            ),
            (
                "Would you like coffee or tea.",
                "Would you like coffee or tea?",
            ),
            ("Should I send it now.", "Should I send it now?"),
            (
                "Do you know what time it is.",
                "Do you know what time it is?",
            ),
            ("Why not.", "Why not?"),
            ("What about tomorrow.", "What about tomorrow?"),
            ("Where's the report.", "Where's the report?"),
            ("How many people are coming.", "How many people are coming?"),
            ("Which file did you change.", "Which file did you change?"),
            ("Has the deploy finished.", "Has the deploy finished?"),
            ("Haven't you seen it yet.", "Haven't you seen it yet?"),
            ("That works for you, right.", "That works for you, right?"),
            ("It's ready, isn't it.", "It's ready, isn't it?"),
            ("Can we meet at 3 p.m.", "Can we meet at 3 p.m.?"),
            ("Did you email J. Smith.", "Did you email J. Smith?"),
            (
                "We're done. Are you coming. See you there.",
                "We're done. Are you coming? See you there.",
            ),
            ("Shall we start now.", "Shall we start now?"),
            ("Is there a fix for it.", "Is there a fix for it?"),
            (
                "Is it ready.\nShip it today.",
                "Is it ready?\nShip it today.",
            ),
            ("Can\u{2019}t you see it.", "Can\u{2019}t you see it?"),
            ("Is John coming tonight.", "Is John coming tonight?"),
            ("Did Sarah send the deck.", "Did Sarah send the deck?"),
            ("Can Alex join the call.", "Can Alex join the call?"),
            ("Has GitHub fixed it yet.", "Has GitHub fixed it yet?"),
            ("Is 5 enough for the team.", "Is 5 enough for the team?"),
            ("Any questions.", "Any questions?"),
            ("Okay, anything else.", "Okay, anything else?"),
            ("Sound good.", "Sound good?"),
            (
                "Thanks for the update. Make sense.",
                "Thanks for the update. Make sense?",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(fix_english_punctuation(input), expected, "{input}");
        }
    }

    #[test]
    fn statements_keep_their_period() {
        let prose = [
            "Do it now.",
            "Sounds good.",
            "Makes sense.",
            "Any questions can go to me.",
            "May June be warm for you.",
            "Will Smith is here today.",
            "Do John a favor tomorrow.",
            "Do the dishes later.",
            "Have a good day.",
            "Have the team review it.",
            "Had I known, I would have called.",
            "May the best team win.",
            "What I mean is we need more time.",
            "What's done is done.",
            "What is important is the timeline.",
            "When you get there, call me.",
            "How long it takes depends on the load.",
            "Where we go next is up to you.",
            "Will Smith is here.",
            "Turn right.",
            "So do I.",
            "Is it.",
            "Which is why we left early.",
            "I wonder whether it is ready.",
            "Is it ready!",
            "Is it ready?",
            "Use version 2.10, not 2.1.",
            "That is how it works.",
            "Thanks, see you at 3 p.m. tomorrow.",
            "Can",
            "Who knows what happens next.",
            "Ask him whether you can come.",
            "Run cargo build --release",
            "Please review the e.g. section today.",
        ];
        for sentence in prose {
            assert_eq!(fix_english_punctuation(sentence), sentence, "{sentence}");
        }
    }

    #[test]
    fn clock_times_get_a_colon() {
        let cases = [
            (
                "Please move the planning call to Thursday at 3.30, not Friday.",
                "Please move the planning call to Thursday at 3:30, not Friday.",
            ),
            ("Let's meet at 7.15 pm.", "Let's meet at 7:15 pm."),
            (
                "It starts at 10.45 a.m. sharp.",
                "It starts at 10:45 a.m. sharp.",
            ),
            (
                "Call me tomorrow around 4.30.",
                "Call me tomorrow around 4:30.",
            ),
            (
                "The flight lands at 18.05 tonight.",
                "The flight lands at 18:05 tonight.",
            ),
            ("Dinner is at 8.00 PM.", "Dinner is at 8:00 PM."),
            ("Wake me at 6.30 o'clock.", "Wake me at 6:30 o'clock."),
            (
                "Let's meet at 5:30pm tomorrow.",
                "Let's meet at 5:30 pm tomorrow.",
            ),
            ("Standup is at 10AM.", "Standup is at 10 AM."),
            ("Let's meet at 7.15pm.", "Let's meet at 7:15 pm."),
            ("The 24pm code and 0am stay.", "The 24pm code and 0am stay."),
            ("The call is at eleven: thirty.", "The call is at 11:30."),
            ("Lunch at twelve: oh five today.", "Lunch at 12:05 today."),
            ("We start at nine: forty-five.", "We start at 9:45."),
            ("The call is at eleven thirty.", "The call is at 11:30."),
            (
                "Let's meet tomorrow around nine fifteen.",
                "Let's meet tomorrow around 9:15.",
            ),
            ("Lunch at twelve oh five today.", "Lunch at 12:05 today."),
            (
                "At one twenty people joined.",
                "At one twenty people joined.",
            ),
            (
                "The meeting had eleven thirty people.",
                "The meeting had eleven thirty people.",
            ),
            (
                "Lunch is at nine fifty dollars.",
                "Lunch is at nine fifty dollars.",
            ),
            ("Steps: one, two, three.", "Steps: one, two, three."),
            (
                "Phase one: twenty people joined.",
                "Phase one: twenty people joined.",
            ),
            (
                "Call at two: thirty minutes max.",
                "Call at two: thirty minutes max.",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(fix_english_punctuation(input), expected, "{input}");
        }
    }

    #[test]
    fn hours_in_words_before_am_or_pm_become_digits() {
        for (input, expected) in [
            ("Let's meet at one p.m.", "Let's meet at 1 p.m."),
            (
                "Let's meet at quarter to three p.m. today.",
                "Let's meet at quarter to 3 p.m. today.",
            ),
            ("The call is three thirty pm.", "The call is 3:30 pm."),
            ("Wake me at six oh five a.m.", "Wake me at 6:05 a.m."),
            ("Three p.m. works.", "3 p.m. works."),
            (
                "I'm free from one to three p.m.",
                "I'm free from 1 to 3 p.m.",
            ),
            ("It's ten to three p.m.", "It's ten to 3 p.m."),
            ("Call me at eight AM.", "Call me at 8 AM."),
            // A verb, a job and a longer number.
            ("Which one am I?", "Which one am I?"),
            ("We have one PM per team.", "We have one PM per team."),
            ("Of the two, one am I.", "Of the two, one am I."),
            (
                "Page twenty-one p.m. edition.",
                "Page twenty-one p.m. edition.",
            ),
        ] {
            assert_eq!(fix_english_punctuation(input), expected, "{input}");
        }
    }

    #[test]
    fn decimals_that_are_not_times_stay() {
        let prose = [
            "Use version 2.1, not 2.10. The timeout is 15 milliseconds.",
            "The price went up by 2.30 today.",
            "Raise it by 2.30 percent tomorrow.",
            "We pay $2.30 at lunch.",
            "Upgrade to 3.30 at the meeting.",
            "The ratio is at 1.25.",
            "Version 3.30 ships tomorrow at noon.",
            "Set it to 2.10.5 at the meeting.",
            "Lunch is at 3.75 dollars.",
            "Meet at 25.30 tomorrow.",
            "The rate was at 2.30% on Monday.",
        ];
        for sentence in prose {
            let fixed = fix_english_punctuation(sentence);
            assert!(!fixed.contains(':'), "{sentence} → {fixed}");
        }
    }

    #[test]
    fn but_between_clauses_gets_a_comma() {
        for (spoken, written) in [
            // The lab's M03 clips as the recognizer wrote them.
            (
                "I talked to Sarah and she said the budget is fine but we need to cut the travel costs.",
                "I talked to Sarah and she said the budget is fine, but we need to cut the travel costs.",
            ),
            (
                "It was all very ridiculous but I did not feel comfortable.",
                "It was all very ridiculous, but I did not feel comfortable.",
            ),
            (
                "Ship it today. The tests look good but there is one flaky case.",
                "Ship it today. The tests look good, but there is one flaky case.",
            ),
            (
                "I wanted to come but I was sick.",
                "I wanted to come, but I was sick.",
            ),
        ] {
            assert_eq!(fix_english_punctuation(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn other_buts_stay() {
        for text in [
            "The budget is fine, but we need to cut costs.",
            "Done but it works.",
            "Yes, it works but it is slow.",
            "I want nothing but it to work.",
            "I doubt not but you will be honoured.",
            "Everyone but me came to the party.",
            "The budget is fine but the deadline slipped.",
            "Send the report to the team but don't forget the slides.",
            "We tried\nbut it failed.",
        ] {
            assert_eq!(fix_english_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn opening_conditions_get_a_comma() {
        for (spoken, written) in [
            // The lab's M12 clips as the recognizer wrote them.
            (
                "If the build passes we can merge it otherwise we wait until tomorrow.",
                "If the build passes, we can merge it. Otherwise, we wait until tomorrow.",
            ),
            (
                "When the meeting ends I'll send the notes.",
                "When the meeting ends, I'll send the notes.",
            ),
            (
                "Once the tests pass we should ship it.",
                "Once the tests pass, we should ship it.",
            ),
            (
                "Ship it today. If they put our candles out it will be an awful fix.",
                "Ship it today. If they put our candles out, it will be an awful fix.",
            ),
            (
                "Unless the client objects we will launch on Monday.",
                "Unless the client objects, we will launch on Monday.",
            ),
            (
                "As soon as it lands we can test it.",
                "As soon as it lands, we can test it.",
            ),
            (
                "Unless you say otherwise I will come.",
                "Unless you say otherwise, I will come.",
            ),
            (
                "Call me first otherwise I will worry.",
                "Call me first. Otherwise, I will worry.",
            ),
        ] {
            assert_eq!(fix_english_punctuation(spoken), written, "{spoken}");
        }
    }

    #[test]
    fn other_conditions_and_otherwise_stay() {
        for text in [
            "If the build passes, we can merge it.",
            "If you think we can do it, go ahead.",
            "If I or she should chance to be involved.",
            "When can we meet?",
            "When do you think we can meet?",
            "When will we know?",
            "If it works we ship.",
            "If so we can go.",
            "If this goes on then we should stop.",
            "I would not otherwise have known.",
            "It looked fine but otherwise I see no issue.",
            "I think otherwise.",
            "We can merge it if the build passes.",
        ] {
            assert_eq!(fix_english_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn run_ons_after_an_ending_word_split() {
        for (text, expected) in [
            (
                "I'm gonna be late there's a lot of traffic on the highway.",
                "I'm gonna be late. There's a lot of traffic on the highway.",
            ),
            (
                "I can't come today there was a meeting.",
                "I can't come today. There was a meeting.",
            ),
            ("I'm all done it's yours.", "I'm all done. It's yours."),
            (
                "We're running late we'll start without you.",
                "We're running late. We'll start without you.",
            ),
            (
                "I'll call you when I'm done that's a promise.",
                "I'll call you when I'm done. That's a promise.",
            ),
            (
                "I know it's late it’s fine.",
                "I know it's late. It’s fine.",
            ),
            (
                "I came back there's no one.",
                "I came back. There's no one.",
            ),
            (
                "We stayed at home there was nothing to do.",
                "We stayed at home. There was nothing to do.",
            ),
            (
                "The results look good I think we should ship it on Monday what do you think?",
                "The results look good. I think we should ship it on Monday. What do you think?",
            ),
            (
                "That's all fine what do you think?",
                "That's all fine. What do you think?",
            ),
        ] {
            assert_eq!(fix_english_punctuation(text), expected, "{text}");
        }
    }

    #[test]
    fn a_question_and_a_statement_run_on_split() {
        for (text, expected) in [
            (
                "I can't make it today because I'm sick can we move it to Friday?",
                "I can't make it today because I'm sick. Can we move it to Friday?",
            ),
            (
                "Do you want to grab lunch tomorrow I'm free after 12?",
                "Do you want to grab lunch tomorrow? I'm free after 12.",
            ),
            (
                "Do you want to grab lunch tomorrow I'm free after 12.",
                "Do you want to grab lunch tomorrow? I'm free after 12.",
            ),
            (
                "Are you coming home it's late?",
                "Are you coming home? It's late.",
            ),
            (
                "Thanks for your help I really appreciate it.",
                "Thanks for your help. I really appreciate it.",
            ),
            (
                "Thank you so much for the call it was great.",
                "Thank you so much for the call. It was great.",
            ),
            (
                "Please review the pull request when you get a chance also check the failing test.",
                "Please review the pull request when you get a chance. Also check the failing test.",
            ),
        ] {
            assert_eq!(fix_english_punctuation(text), expected, "{text}");
        }
    }

    #[test]
    fn questions_and_thanks_that_do_not_run_on_stay() {
        for text in [
            // No "?" from the recognizer, a comma, a link word or a tag.
            "We should check how can we fix it.",
            "I'm sick, can we move it to Friday?",
            "I wonder how can we fix it?",
            "You will give me your hand will you not?",
            "Miss Bennet do you know who I am?",
            "Do you know when I'm free?",
            "Can you check if it's ready?",
            "Thanks for the help I got.",
            "Thanks, I really appreciate it.",
            "Call me when you get a chance to talk.",
        ] {
            assert_eq!(fix_english_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn other_clauses_after_ending_words_stay() {
        for text in [
            "At that time there was a war.",
            "I'm sure there's a way.",
            "Today there's a meeting.",
            "It broke and now there's a fire.",
            "The day before yesterday there was rain.",
            "I'm feeling good I think.",
            "So in the end what do you think?",
            "Tell me what do you think?",
            "It looks good what do you think of it?",
            "I'll see you Monday I think.",
            "I'm late, there's traffic.",
            "If you're done there's cake.",
            "Late there's traffic.",
            "I'm done it's yours.",
            "I think there's time.",
        ] {
            assert_eq!(fix_english_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn the_labs_fixtures_come_out_right() {
        // E01 and T07 as the recognizer wrote them.
        assert_eq!(
            fix_english_punctuation(
                "Please move the planning call to Thursday at 3.30, not Friday."
            ),
            "Please move the planning call to Thursday at 3:30, not Friday."
        );
        assert_eq!(
            fix_english_punctuation(
                "Did the build pass. If not, check the logs, fix the test, and run it again."
            ),
            "Did the build pass? If not, check the logs, fix the test, and run it again."
        );
    }

    // Kinds of sentences found in the everyday sentences of tatoeba.org.
    #[test]
    fn everyday_statements_get_no_question_mark() {
        for text in [
            "Now is a good time to stop.",
            "Should you need a ride, call me.",
            "Should you need a ride let me know.",
            "Were I you, I would wait.",
            "Were I you I would wait.",
            "Would that it were true.",
            "Don't you ever touch my bike again.",
            "Don't you worry about the cake.",
            "Don't you threaten my brother.",
            "May we never lose this.",
            "What's more, the rent is lower.",
            "What doesn't break you makes you tougher.",
            "What's done cannot be undone.",
            "How times have changed.",
            "\"Where are you?\" \"I'm on my way. See you soon.\"",
            "Well, yes ... it could be.",
        ] {
            assert_eq!(fix_english_punctuation(text), text, "{text}");
        }
    }

    #[test]
    fn everyday_questions_get_their_mark() {
        for text in [
            "What kind of bread is this",
            "How many good people do we need",
            "Where exactly is the shop",
            "Who else was invited",
            "What time is the bus leaving",
            "Excuse me, where is the station",
            "Do Sam and Priya know",
            "What do you think is wrong",
            "Should I tell her",
        ] {
            let spoken = format!("{text}.");
            assert_eq!(
                fix_english_punctuation(&spoken),
                format!("{text}?"),
                "{text}"
            );
        }
    }

    #[test]
    fn the_comma_after_a_condition_finds_its_place() {
        for (spoken, written) in [
            (
                "If you need help all you have to do is call.",
                "If you need help, all you have to do is call.",
            ),
            (
                "If you had won the prize would you have shared it?",
                "If you had won the prize, would you have shared it?",
            ),
            (
                "If the shop is shut maybe we should go home.",
                "If the shop is shut, maybe we should go home.",
            ),
            (
                "If there were no time we would skip it.",
                "If there were no time, we would skip it.",
            ),
            (
                "If there's anything I can do let me know.",
                "If there's anything I can do let me know.",
            ),
            (
                "If it is late the first thing you should do is rest.",
                "If it is late the first thing you should do is rest.",
            ),
            (
                "I have liked no one but you.",
                "I have liked no one but you.",
            ),
            (
                "I hope that if I leave today I'll be there by noon.",
                "I hope that if I leave today I'll be there by noon.",
            ),
            (
                "I'm sure that tomorrow I'll be fine.",
                "I'm sure that tomorrow I'll be fine.",
            ),
            (
                "Thank you for telling me that it was you.",
                "Thank you for telling me that it was you.",
            ),
        ] {
            assert_eq!(fix_english_punctuation(spoken), written, "{spoken}");
        }
    }
}
