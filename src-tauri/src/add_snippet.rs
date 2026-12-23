//! The "Save as Snippet" shortcut: the text highlighted in any app opens as a
//! new snippet on the Dictionary page, where the user gives it a cue. It is
//! copied as the voice edit copies its selection, and the clipboard is put
//! back. Nothing is saved until the user saves the snippet.

use crate::overlay::{show_notice_overlay, OverlayNotice};
use std::sync::{Mutex, PoisonError};
use tauri::{AppHandle, Emitter};

pub const BINDING: &str = "add_snippet";
/// Tells the window a draft waits; it carries no text.
const EVENT: &str = "snippet-draft";
/// The longest snippet the Dictionary page takes (`Snippets.tsx`), counted as
/// JavaScript counts.
const MAX_TEXT: usize = 4_000;

static DRAFT: Mutex<Option<String>> = Mutex::new(None);

/// The snippet text for a selection, or the notice that says why not.
fn draft(selection: &str) -> Result<String, OverlayNotice> {
    let text = selection.replace("\r\n", "\n");
    let text = text.trim_end().trim_start_matches(['\n', '\r']);
    if text.trim().is_empty() {
        Err(OverlayNotice::NothingSelected)
    } else if text.encode_utf16().count() > MAX_TEXT {
        Err(OverlayNotice::SelectionTooLong)
    } else {
        Ok(text.to_string())
    }
}

/// Runs on a worker thread, once the shortcut's keys are up.
pub fn open_selection_as_snippet(app: &AppHandle) {
    let copied = crate::clipboard::copy_selection(app).unwrap_or_else(|error| {
        log::warn!("Could not copy the highlighted text: {error}");
        None
    });
    match draft(copied.as_deref().unwrap_or_default()) {
        Ok(text) => {
            *DRAFT.lock().unwrap_or_else(PoisonError::into_inner) = Some(text);
            crate::show_main_window(app);
            let _ = app.emit(EVENT, ());
        }
        Err(notice) => show_notice_overlay(app, notice),
    }
}

/// The highlighted text waiting to become a snippet, handed over once.
#[tauri::command]
#[specta::specta]
pub fn take_snippet_draft() -> Option<String> {
    DRAFT.lock().unwrap_or_else(PoisonError::into_inner).take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_keeps_its_lines_but_not_the_space_around_them() {
        assert_eq!(
            draft("\r\n  Best,\r\nDana\r\n\r\n"),
            Ok("  Best,\nDana".to_string())
        );
    }

    #[test]
    fn an_empty_or_huge_selection_says_so() {
        assert_eq!(draft(" \r\n"), Err(OverlayNotice::NothingSelected));
        assert!(draft(&"a".repeat(MAX_TEXT)).is_ok());
        assert_eq!(
            draft(&"a".repeat(MAX_TEXT + 1)),
            Err(OverlayNotice::SelectionTooLong)
        );
    }
}
