//! A new dictation that corrects or takes back the one just pasted: "Sorry,
//! quarter to 3." said after "Let's meet at quarter to 2." changes that
//! sentence, and "Scratch that." on its own removes the last dictation. The
//! commands in `last_commands.rs` change it too.
//!
//! Windows only. The pasted text must still stand right before the cursor,
//! read under the same limits as `cursor_text.rs`; it is highlighted and
//! pasted over, so the app's own undo brings it back. In any doubt the new
//! dictation is pasted as said. The words are kept in memory until the
//! next dictation, used for two minutes at most and never logged.

use crate::audio_toolkit::apply_spoken_repairs;
use crate::settings::AppSettings;
use crate::target_window::TargetWindow;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const WITHIN: Duration = Duration::from_secs(120);
/// A longer dictation is not searched for in the box.
const MAX_CHARS: usize = 2_000;
const TAKE_BACK: &str = "scratch that";

struct Last {
    text: String,
    window: Option<TargetWindow>,
    at: Instant,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

fn enabled(settings: &AppSettings) -> bool {
    cfg!(target_os = "windows")
        && settings.spoken_corrections_enabled
        && settings.correct_last_enabled
}

/// Keeps what was just pasted, or forgets it when nothing was.
pub fn remember(settings: &AppSettings, pasted: &str) {
    let text = pasted.trim();
    let keep = enabled(settings) && !text.is_empty() && text.chars().count() <= MAX_CHARS;
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = keep.then(|| Last {
        text: text.to_string(),
        window: TargetWindow::front(),
        at: Instant::now(),
    });
}

/// The text to paste instead of `said` when it corrects the last dictation,
/// which is then highlighted; empty when that is only to be removed.
pub fn correct(settings: &AppSettings, said: &str) -> Option<String> {
    let last = LAST.lock().unwrap_or_else(PoisonError::into_inner).take()?;
    if !enabled(settings) || last.at.elapsed() > WITHIN || last.window != TargetWindow::front() {
        return None;
    }
    let corrected = decide(&last.text, said)?;
    let found = crate::cursor_text::select_before(settings, &last.text);
    log::info!(
        "The last dictation is {}",
        if found {
            "corrected"
        } else {
            "not at the cursor"
        }
    );
    found.then_some(corrected)
}

/// `last` as corrected by `said`, or `None` when `said` is no correction.
fn decide(last: &str, said: &str) -> Option<String> {
    let said = said.trim();
    if said
        .trim_end_matches(['.', '!', ','])
        .eq_ignore_ascii_case(TAKE_BACK)
    {
        return Some(String::new());
    }
    if let Some(changed) = crate::last_commands::apply(last, said) {
        return Some(changed);
    }
    // Only the last line: the rules read one paragraph.
    let (above, line) = last.split_at(last.rfind(['\n', '\r']).map_or(0, |at| at + 1));
    let bare = !line.ends_with(['.', '!', '?', '…']);
    let ended = format!("{line}{}", if bare { "." } else { "" });
    // Both were corrected on their own already, so whatever changes now
    // changes because the two belong together.
    if said.is_empty()
        || said.contains('\n')
        || apply_spoken_repairs(&ended) != ended
        || apply_spoken_repairs(said) != said
    {
        return None;
    }
    let both = format!("{ended} {said}");
    let mut corrected = apply_spoken_repairs(&both);
    if corrected == both || corrected.is_empty() {
        return None;
    }
    if bare && corrected.ends_with('.') {
        corrected.pop();
    }
    // A paste that went on in the middle of a sentence began in lowercase.
    let first = |text: &str| text.chars().next();
    if first(line).is_some_and(char::is_lowercase)
        && first(&corrected).map(|c| c.to_lowercase().to_string())
            == first(line).map(|c| c.to_string())
    {
        let rest = corrected.split_off(first(&corrected)?.len_utf8());
        corrected = corrected.to_lowercase() + &rest;
    }
    Some(format!("{above}{corrected}"))
}

#[cfg(test)]
mod tests {
    use super::decide;

    #[test]
    fn a_new_dictation_corrects_the_last_one() {
        for (last, said, expected) in [
            (
                "Let's meet at quarter to 2 p.m. today.",
                "Sorry, quarter to 3 p.m. today.",
                "Let's meet at quarter to 3 p.m. today.",
            ),
            (
                "Can we meet on Tuesday?",
                "Sorry, Wednesday.",
                "Can we meet on Wednesday?",
            ),
            // Pasted into the middle of a sentence, without a final period.
            (
                "let's meet at 2 p.m. today",
                "Sorry, 3 p.m.",
                "let's meet at 3 p.m. today",
            ),
            (
                "let's meet on Tuesday",
                "Sorry, let's meet on Friday",
                "let's meet on Friday",
            ),
            (
                "Hi Sam,\n\nLet's meet on Tuesday.",
                "No, Wednesday.",
                "Hi Sam,\n\nLet's meet on Wednesday.",
            ),
            // As the recognizer writes short recordings.
            (
                "Let's meet at quarter to 2 p.m. today.",
                "Sorry, quarter to three p.m. today.",
                "Let's meet at quarter to three p.m. today.",
            ),
            (
                "Let's meet on Tuesday.",
                "Sorry, Wednesday",
                "Let's meet on Wednesday.",
            ),
            (
                "Let's meet on Tuesday.",
                "Oops, Wednesday",
                "Let's meet on Wednesday.",
            ),
            (
                "Let's meet on Tuesday.",
                "I mean Friday.",
                "Let's meet on Friday.",
            ),
            ("Let's meet at 2 p.m.", "No, 3 p.m.", "Let's meet at 3 p.m."),
            (
                "Let's meet at 2 p.m.",
                "Actually, let's make it 3 p.m.",
                "Let's meet at 3 p.m.",
            ),
            // The casual style: lowercase, no final period.
            ("let's meet at 2 pm", "sorry, 3 pm", "let's meet at 3 pm"),
            (
                "see you on Tuesday",
                "sorry, Wednesday",
                "see you on Wednesday",
            ),
            (
                "Book the flight.",
                "Scratch that, book the train.",
                "Book the train.",
            ),
            ("Let's meet on Tuesday.", "Scratch that.", ""),
            ("Let's meet on Tuesday.", "scratch that", ""),
        ] {
            assert_eq!(
                decide(last, said).as_deref(),
                Some(expected),
                "{last} {said}"
            );
        }
    }

    #[test]
    fn anything_else_is_a_dictation_of_its_own() {
        for (last, said) in [
            ("Let's meet on Tuesday.", "Bring the report."),
            (
                "Let's meet on Tuesday.",
                "Sorry, Wednesday works better for me.",
            ),
            ("Is it Monday?", "No, Tuesday."),
            ("Let's meet on Tuesday.", "Sorry I missed your call."),
            ("Let's meet on Tuesday.", "I'll scratch that idea."),
            ("Let's meet on Tuesday.", "On Wednesday."),
            ("Let's meet on Tuesday.", ""),
        ] {
            assert_eq!(decide(last, said), None, "{said}");
        }
    }
}
