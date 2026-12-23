//! Voice Edit's requests: whether words said with nothing selected ask for new
//! text ("write a short reply to Dana"), tidying what the model wrote, and the
//! user's saved edits, said by name ("polish this").

use once_cell::sync::Lazy;
use regex::Regex;

use crate::audio_toolkit::cue_key;
use crate::settings::SavedEdit;

/// The lab's better prompt of two: 9 of 12 requests right, the others only
/// left a placeholder [`tidy`] takes out (`scripts/edit-compare/writes.txt`).
pub const SYSTEM: &str = "You write the text the user asks for, in the user's own voice. Use \
only the facts in the request: never invent names, dates, reasons or details, and leave no \
placeholders such as [Your Name]. Keep it as short as the request allows. No subject line and \
no signature unless asked for. Output only the text itself, ready to paste: no explanation, no \
preamble, no quotes around it.";

/// Room for the new text: about 200 words.
pub const MAX_TOKENS: usize = 300;

static ASKS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?ix)^(?:(?:um+|uh+|okay|ok|hey|so|please|now|can\ you|could\ you|would\ you)[\s,.]+)*
          (?:write|draft|compose|create|generate|reply|respond|ask|tell|invite|thank|remind
            |say|list|give\ me|make\ (?:me\ )?an?)\s+(?P<rest>.+)",
    )
    .unwrap()
});
/// Words that point at text the user meant to select.
static POINTS_AT_TEXT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?ix)^(?:this|it|these|that|them)\b
          |\b(?:of|to|for|from|in|with)\ (?:this|it|these|that)(?:[\s.,!?]*$|\ text\b)
          |\b(?:selection|selected|highlighted)\b
          |\bthis\ (?:text|paragraph|sentence|email|message|list|code)\b",
    )
    .unwrap()
});

/// Whether the words ask for new text rather than a change to a selection.
pub fn asks_for_new_text(said: &str) -> bool {
    ASKS.captures(said.trim())
        .and_then(|found| found.name("rest"))
        .is_some_and(|rest| !POINTS_AT_TEXT.is_match(rest.as_str()))
}

static SUBJECT: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^subject:[^\n]*\n\s*").unwrap());
static GREETS_NOBODY: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?im)^(?:dear|hello|hi|hey) \[[^\]\n]+\]").unwrap());
static PLACEHOLDER_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?im)^[ \t]*\[(?:your|the|insert|name|sender|recipient|company|contact|phone|title|position)[^\]\n]*\][ \t]*(?:\r?\n|$)",
    )
    .unwrap()
});

/// The model's text without what it adds unasked: a subject line, a greeting
/// to "[Recipient's Name]" and lines that are only a placeholder.
pub fn tidy(said: &str, answer: &str) -> String {
    let mut text = answer.trim().to_string();
    if !said.to_lowercase().contains("subject") {
        text = SUBJECT.replace(&text, "").into_owned();
    }
    text = GREETS_NOBODY.replace_all(&text, "Hello").into_owned();
    PLACEHOLDER_LINE.replace_all(&text, "").trim().to_string()
}

static LIST_MARKER: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?m)^\s*\d+[.)]\s+").unwrap());

/// The text without its list numbers, which nobody has to have said.
pub fn without_list_numbers(text: &str) -> String {
    LIST_MARKER.replace_all(text, "").into_owned()
}

/// Words around a saved edit's name that do not change which one is meant.
const BEFORE_NAME: &[&str] = &["please", "now", "do", "run", "apply", "use", "the", "my"];
const AFTER_NAME: &[&str] = &["please", "edit", "this", "it", "that", "text", "the", "now"];

/// A name as compared: "Please polish this." is "polish".
pub fn name_key(name: &str) -> String {
    let key = cue_key(name);
    let mut words: Vec<&str> = key.split(' ').filter(|word| !word.is_empty()).collect();
    while words.len() > 1 && BEFORE_NAME.contains(&words[0]) {
        words.remove(0);
    }
    while words.len() > 1 && AFTER_NAME.contains(&words[words.len() - 1]) {
        words.pop();
    }
    words.join(" ")
}

/// The saved edit whose name is all the user said, if any.
pub fn saved_edit<'a>(said: &str, saved: &'a [SavedEdit]) -> Option<&'a SavedEdit> {
    let key = name_key(said);
    (!key.is_empty())
        .then(|| saved.iter().find(|edit| name_key(&edit.name) == key))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_for_new_text_are_told_from_edits() {
        for said in [
            "Write a short email to Dana saying I can't make it Thursday.",
            "Um, please draft a reply that the build is broken and I'm looking into it.",
            "Make a list of three things to pack.",
            "Ask Sam whether the 3 PM call is still on.",
            "Could you write a commit message for fixing the crash?",
        ] {
            assert!(asks_for_new_text(said), "{said}");
        }
        for said in [
            "Make it shorter.",
            "Write this more politely.",
            "Create a summary of this.",
            "Reply to this",
            "Make a table from the selected text.",
            "Fix the spelling.",
            "Change Tuesday to Friday.",
            "Write",
            "",
        ] {
            assert!(!asks_for_new_text(said), "{said}");
        }
    }

    #[test]
    fn placeholders_and_an_unasked_subject_are_taken_out() {
        assert_eq!(
            tidy(
                "Write an email to Dana",
                "Subject: Meeting\n\nHi Dana,\n\nMonday works.\n\nThanks,\n[Your Name]"
            ),
            "Hi Dana,\n\nMonday works.\n\nThanks,"
        );
        assert_eq!(
            tidy(
                "Tell the landlord",
                "Dear [Landlord's Name],\n\nThe sink leaks."
            ),
            "Hello,\n\nThe sink leaks."
        );
        assert_eq!(
            tidy("Write an email with a subject", "Subject: Hi\n\nHello."),
            "Subject: Hi\n\nHello."
        );
        // Brackets that belong to the text stay.
        for text in ["[0-9]{5}", "- [ ] Buy milk", "[docs](https://example.com)"] {
            assert_eq!(tidy("Write it down", text), text);
        }
    }

    #[test]
    fn list_numbers_are_not_checked_as_numbers() {
        assert_eq!(
            without_list_numbers("1. Boots\n2) 3 socks"),
            "Boots\n3 socks"
        );
    }

    #[test]
    fn a_saved_edit_is_found_by_its_name_alone() {
        let saved = vec![
            SavedEdit {
                name: "Polish".into(),
                instruction: "Make it clear and friendly.".into(),
            },
            SavedEdit {
                name: "Release notes".into(),
                instruction: "Turn it into release notes.".into(),
            },
        ];
        for said in ["Polish.", "Um, polish this", "please polish it", "POLISH"] {
            assert_eq!(saved_edit(said, &saved), Some(&saved[0]), "{said}");
        }
        assert_eq!(
            saved_edit("Do my release notes, please.", &saved),
            Some(&saved[1])
        );
        assert_eq!(saved_edit("Polish the first sentence", &saved), None);
        assert_eq!(saved_edit("", &saved), None);
        assert_eq!(saved_edit("this", &saved), None);
    }
}
