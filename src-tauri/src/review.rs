//! "Check the text before it is pasted": the finished dictation waits on a card
//! where it can be read and changed. Enter pastes it, Escape leaves it in
//! History only. The card takes the keyboard while it shows, which the bar
//! otherwise never does, and then gives it back to the window the text is for.
//! Windows only; elsewhere the text is pasted at once.

use crate::overlay;
use crate::settings::{AppSettings, OverlayStyle};
use crate::target_window::TargetWindow;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// A card left alone goes away; the text is in History.
const LIMIT: Duration = Duration::from_secs(10 * 60);
const LOOK_EVERY: Duration = Duration::from_millis(100);

struct Waiting {
    answer: Sender<Option<String>>,
    /// Where the text goes.
    target: Option<TargetWindow>,
}

static WAITING: Mutex<Option<Waiting>> = Mutex::new(None);

fn waiting() -> std::sync::MutexGuard<'static, Option<Waiting>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn wanted(settings: &AppSettings) -> bool {
    cfg!(target_os = "windows")
        && settings.review_before_paste
        && settings.overlay_style != OverlayStyle::None
}

/// The window behind the card: a dictation started while the card shows is
/// meant for that one.
pub fn target() -> Option<TargetWindow> {
    waiting().as_ref().and_then(|waiting| waiting.target)
}

/// Shows `text` and waits for the answer: the text to paste, or `None` to
/// leave it. Something else on the bar (a new dictation, another notice) leaves
/// it too. Call from a worker thread.
pub fn ask(app: &AppHandle, text: &str, target: Option<TargetWindow>) -> Option<String> {
    let (answer, answers) = channel();
    *waiting() = Some(Waiting { answer, target });
    overlay::show_review_overlay(app, text);

    let end = Instant::now() + LIMIT;
    let answer = loop {
        match answers.recv_timeout(LOOK_EVERY) {
            Ok(answer) => break answer.and_then(|text| usable(&text)),
            Err(RecvTimeoutError::Timeout) if overlay::is_reviewing() && Instant::now() < end => {}
            Err(_) => break None,
        }
    };
    *waiting() = None;
    overlay::stop_typing(app);
    if let Some(target) = target {
        target.bring_front();
    }
    answer
}

/// Nothing left on the card means there is nothing to paste.
fn usable(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The card's answer: the text as it stands there, or nothing.
#[tauri::command]
#[specta::specta]
pub fn answer_review(text: Option<String>) {
    if let Some(waiting) = waiting().as_ref() {
        let _ = waiting.answer.send(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emptied_card_pastes_nothing() {
        assert_eq!(
            usable(" See you at 3. \n").as_deref(),
            Some("See you at 3.")
        );
        assert_eq!(usable(" \n"), None);
    }

    #[test]
    fn it_waits_only_when_asked_to() {
        let mut settings = crate::settings::get_default_settings();
        settings.overlay_style = OverlayStyle::Live;
        assert!(!wanted(&settings));
        settings.review_before_paste = true;
        assert_eq!(wanted(&settings), cfg!(target_os = "windows"));
        settings.overlay_style = OverlayStyle::None;
        assert!(!wanted(&settings));
    }
}
