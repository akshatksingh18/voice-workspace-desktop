//! Checks a voice edit's answer against the selection before it replaces
//! anything: a number, a name or a "not" that changed without the spoken
//! instruction asking for it. The lab's meaning checks found these were how a
//! small model's rewrites went wrong (`scripts/edit-compare/`,
//! `scripts/tone-check/`). For a voice edit the checks only warn: the preview
//! card shows them, and with no card the edit goes to the clipboard instead of
//! being pasted. Cleanup has no instruction, so any check keeps the app's own
//! text ([`keeps_meaning`]).

use std::collections::HashSet;

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;

/// What the answer changed that the instruction did not mention.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditCheck {
    /// Numbers in the selection missing from the answer, and new ones in it.
    Numbers {
        lost: Vec<String>,
        added: Vec<String>,
    },
    /// Names (capitalized words inside a sentence) the answer dropped.
    Names { lost: Vec<String> },
    /// The answer has more or fewer negations ("not", "never", "n't").
    Negation,
}

static NUMBER: Lazy<Regex> = Lazy::new(|| Regex::new(r"\d(?:[\d,.:]*\d)?").unwrap());
static WORD: Lazy<Regex> = Lazy::new(|| Regex::new(r"[\p{L}\p{N}][\p{L}\p{N}'’-]*").unwrap());

const NUMBER_WORDS: [&str; 21] = [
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
];
const NEGATIONS: [&str; 10] = [
    "not", "no", "never", "none", "nobody", "nothing", "neither", "nor", "without", "cannot",
];
/// Instruction words that ask for a negation to change.
const NEGATION_ASKS: [&str; 5] = ["negat", "opposite", "positive", "affirm", "reverse"];

/// Numbers as digits without thousands commas, so "5", "five" and "5.0"
/// compare by value where they can, and "1,000" matches "1000".
fn numbers(text: &str) -> Vec<String> {
    let mut found: Vec<String> = NUMBER
        .find_iter(text)
        .map(|m| m.as_str().replace(',', ""))
        .collect();
    for word in WORD.find_iter(text) {
        let lower = word.as_str().to_lowercase();
        if let Some(value) = NUMBER_WORDS.iter().position(|w| *w == lower) {
            found.push(value.to_string());
        }
    }
    found
}

fn lower_words(text: &str) -> Vec<String> {
    WORD.find_iter(text)
        .map(|m| m.as_str().to_lowercase().replace('’', "'"))
        .collect()
}

fn negations(text: &str) -> usize {
    lower_words(text)
        .iter()
        .filter(|w| NEGATIONS.contains(&w.as_str()) || w.ends_with("n't"))
        .count()
}

/// Capitalized words that do not start a sentence, and all-capital words:
/// names, places, products and acronyms. "I" and its forms are not names.
fn names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut sentence_start = true;
    for m in WORD.find_iter(text) {
        let word = m.as_str();
        let before = text[..m.start()].trim_end();
        if before.is_empty() || before.ends_with(['.', '!', '?', ':', '\n', '"', '“']) {
            sentence_start = true;
        }
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        let all_caps = word.chars().count() > 1 && word.chars().all(|c| !c.is_lowercase());
        let pronoun = word == "I" || word.starts_with("I'") || word.starts_with("I’");
        if (all_caps || (capital && !sentence_start)) && !pronoun {
            found.push(word.to_string());
        }
        sentence_start = false;
    }
    found
}

/// What `after` changed in `before` that `instruction` did not ask for.
pub fn check(before: &str, instruction: &str, after: &str) -> Vec<EditCheck> {
    let mut checks = Vec::new();
    let asked_numbers: HashSet<String> = numbers(instruction).into_iter().collect();
    let asked_words: HashSet<String> = lower_words(instruction).into_iter().collect();

    let (was, now) = (numbers(before), numbers(after));
    let unasked = |n: &&String| !asked_numbers.contains(*n);
    let lost: Vec<String> = dedup(was.iter().filter(|n| !now.contains(n)).filter(unasked));
    let added: Vec<String> = dedup(now.iter().filter(|n| !was.contains(n)).filter(unasked));
    if !lost.is_empty() || !added.is_empty() {
        checks.push(EditCheck::Numbers { lost, added });
    }

    let kept = after.to_lowercase();
    let lost: Vec<String> = dedup(
        names(before)
            .iter()
            .filter(|name| !asked_words.contains(&name.to_lowercase()))
            .filter(|name| !kept.contains(&name.to_lowercase())),
    );
    if !lost.is_empty() {
        checks.push(EditCheck::Names { lost });
    }

    let asked_negation = asked_words.iter().any(|w| {
        NEGATIONS.contains(&w.as_str())
            || w.ends_with("n't")
            || NEGATION_ASKS.iter().any(|ask| w.starts_with(ask))
    });
    if !asked_negation && negations(before) != negations(after) {
        checks.push(EditCheck::Negation);
    }
    checks
}

/// Whether a cleanup with no instruction (Local Cleanup, AI cleanup) kept
/// every number, name and "not" of `before`.
pub fn keeps_meaning(before: &str, after: &str) -> bool {
    check(before, "", after).is_empty()
}

fn dedup<'a>(items: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut seen = Vec::new();
    for item in items {
        if !seen.contains(item) {
            seen.push(item.clone());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cleanup_must_keep_numbers_names_and_nots() {
        let before = "um so I I think we should not ship on 5 May, tell Priya";
        assert!(keeps_meaning(
            before,
            "I think we should not ship on 5 May. Tell Priya."
        ));
        assert!(!keeps_meaning(
            before,
            "I think we should ship on 5 May. Tell Priya."
        ));
        assert!(!keeps_meaning(
            before,
            "I think we should not ship on 6 May. Tell Priya."
        ));
        assert!(!keeps_meaning(
            before,
            "I think we should not ship on 5 May."
        ));
    }

    #[test]
    fn a_faithful_rewrite_has_no_checks() {
        assert!(check(
            "hey Maria, can we move the call to 3 pm? I can't do 2.",
            "make it more formal",
            "Hello Maria, could we move the call to 3 pm? I can't make 2.",
        )
        .is_empty());
    }

    #[test]
    fn a_changed_number_is_flagged_unless_asked_for() {
        let before = "The budget is 1,200 dollars for 5 people.";
        assert_eq!(
            check(
                before,
                "make it shorter",
                "Budget: 1200 dollars for 6 people."
            ),
            vec![EditCheck::Numbers {
                lost: vec!["5".into()],
                added: vec!["6".into()]
            }]
        );
        assert!(check(
            before,
            "change 5 to 6",
            "The budget is 1,200 dollars for 6 people."
        )
        .is_empty());
        assert!(check(
            "Bring five chairs.",
            "make it formal",
            "Please bring 5 chairs."
        )
        .is_empty());
    }

    #[test]
    fn a_dropped_name_is_flagged_unless_the_instruction_names_it() {
        let before = "Tell Priya the Kubernetes demo moved. Ask about AWS.";
        assert_eq!(
            check(before, "shorter", "Tell her the demo moved. Ask about AWS."),
            vec![EditCheck::Names {
                lost: vec!["Priya".into(), "Kubernetes".into()]
            }]
        );
        assert!(check(
            before,
            "remove priya and kubernetes",
            "Tell her the demo moved. Ask about AWS."
        )
        .is_empty());
        // A capital at a sentence start is not a name.
        assert!(check("Thanks. Sounds good.", "casual", "thanks, sounds good").is_empty());
    }

    #[test]
    fn a_flipped_negation_is_flagged_unless_asked_for() {
        let before = "We are not against the plan.";
        assert_eq!(
            check(before, "make it formal", "We are against the plan."),
            vec![EditCheck::Negation]
        );
        assert!(check(before, "make it positive", "We support the plan.").is_empty());
        assert!(check("I don't know.", "formal", "I do not know.").is_empty());
    }
}
