//! Names from the text box the user is dictating into, for one dictation: a
//! reply to "Hi Siobhan" can say the name and get its spelling. When recording
//! starts the box's text is read as `cursor_text.rs` reads it (same limits,
//! same excluded apps, on this computer only), the names in it join Custom
//! Words for that dictation, and nothing is saved or logged.

use crate::audio_toolkit::text::is_common_word;
use crate::settings::AppSettings;
use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

/// More names than this say little about what comes next; the lab saw no
/// change to ordinary dictations with 25.
const MAX_NAMES: usize = 40;
const MIN_LETTERS: usize = 3;
const MAX_LETTERS: usize = 24;
/// Longer words in capitals only are shouting, not names.
const MAX_CAPITALS: usize = 6;

struct Current {
    /// Which recording they were read for; a late answer is dropped.
    id: u64,
    names: Vec<String>,
}

static CURRENT: Mutex<Current> = Mutex::new(Current {
    id: 0,
    names: Vec::new(),
});

fn current() -> std::sync::MutexGuard<'static, Current> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts a recording without any names.
fn next_recording() -> u64 {
    let mut current = current();
    current.id += 1;
    current.names.clear();
    current.id
}

fn store(id: u64, names: Vec<String>) {
    let mut current = current();
    if current.id == id {
        current.names = names;
    }
}

/// Called when recording starts; `wanted` is false for a note or a voice
/// edit, which are not typed into the box in front.
pub fn read_for_recording(settings: &AppSettings, wanted: bool) {
    let id = next_recording();
    if !wanted || !settings.box_names_enabled {
        return;
    }
    let settings = settings.clone();
    let started = std::thread::Builder::new()
        .name("box-names".into())
        .spawn(move || {
            if let Some(text) = crate::cursor_text::box_text(&settings) {
                let names = names_in(&text);
                log::debug!("Names from the text box: {}", names.len());
                store(id, names);
            }
        });
    if let Err(error) = started {
        log::warn!("Could not read the text box for names: {error}");
    }
}

/// The names read for the recording that just stopped.
pub fn take() -> Vec<String> {
    std::mem::take(&mut current().names)
}

/// The words of `text` that look like names, the last ones first: a capital
/// or a mixed-case spelling, and not a common English word.
fn names_in(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.split_whitespace()
        .rev()
        .filter(|chunk| !is_address(chunk))
        .flat_map(|chunk| chunk.rsplit(|c: char| !(c.is_alphanumeric() || "'’-_".contains(c))))
        .filter_map(name)
        .filter(|name| seen.insert(name.to_lowercase()))
        .take(MAX_NAMES)
        .collect()
}

/// A link, path, email address or handle: its parts are not said as names.
fn is_address(chunk: &str) -> bool {
    chunk.contains("://")
        || chunk.contains('@')
        || chunk.contains('\\')
        || chunk.matches('/').count() > 1
}

fn name(word: &str) -> Option<String> {
    let word = word.trim_matches(['\'', '’', '-']);
    let word = word
        .strip_suffix("'s")
        .or_else(|| word.strip_suffix("’s"))
        .unwrap_or(word);
    // Digits and underscores make an ID, a password or code.
    if !word
        .chars()
        .all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '-'))
    {
        return None;
    }
    let letters = word.chars().filter(|c| c.is_alphabetic()).count();
    if !(MIN_LETTERS..=MAX_LETTERS).contains(&letters) {
        return None;
    }
    let capitals = word.chars().filter(|c| c.is_uppercase()).count();
    if capitals == 0 || (capitals == letters && letters > MAX_CAPITALS) {
        return None;
    }
    // "Follow-up": every part is a common word.
    let common = word
        .split('-')
        .all(|part| part.is_empty() || is_common_word(&part.to_lowercase().replace('’', "'")));
    (!common).then(|| word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_out_nearest_the_end_first() {
        assert_eq!(
            names_in("Hi Siobhan,\nOkonkwo asked about Kubeflow and PostgreSQL. Siobhan’s call"),
            ["Siobhan", "PostgreSQL", "Kubeflow", "Okonkwo"]
        );
    }

    #[test]
    fn ordinary_text_gives_no_names() {
        for text in [
            "",
            "Please send the report. Thanks for the follow-up, It's done.",
            "Follow-up: PLEASE READ THIS IMMEDIATELY",
            // Links, addresses, IDs and code.
            "https://example.com/Siobhan/Okonkwo siobhan@Okonkwo.example C:\\Okonkwo\\Kubeflow",
            "Xk29Qpz Okonkwo_id A1",
        ] {
            assert!(names_in(text).is_empty(), "{text:?}: {:?}", names_in(text));
        }
    }

    #[test]
    fn a_page_of_names_is_cut_to_the_nearest() {
        let text: String = (0..60)
            .map(|n| {
                let end: String = [n / 26, n % 26]
                    .map(|c| char::from(b'a' + c as u8))
                    .iter()
                    .collect();
                format!("Zqvx{end} ")
            })
            .collect();
        let names = names_in(&text);
        assert_eq!(names.len(), MAX_NAMES);
        assert_eq!(names[0], "Zqvxch");
    }

    #[test]
    fn a_late_answer_is_not_used_for_the_next_recording() {
        let first = next_recording();
        let second = next_recording();
        store(first, vec!["Okonkwo".into()]);
        assert!(take().is_empty());
        store(second, vec!["Siobhan".into()]);
        assert_eq!(take(), ["Siobhan"]);
        assert!(take().is_empty());
    }
}
