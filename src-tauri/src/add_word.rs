//! The "Add to Custom Words" shortcut: the text highlighted in any app becomes
//! a Custom Word. It is copied as the voice edit copies its selection, and the
//! clipboard is put back.

use crate::commands::dictionary::clean_word;
use crate::overlay::{show_notice_overlay, OverlayNotice};
use crate::settings::{get_settings, write_settings, AppSettings};
use tauri::{AppHandle, Emitter};

pub const BINDING: &str = "add_word";
/// A longer selection is a sentence, not a name or term.
const MAX_SELECTED_WORDS: usize = 4;

/// Adds the selection to `settings`; the notice says what happened.
fn add(settings: &mut AppSettings, selection: &str) -> OverlayNotice {
    // With nothing selected some editors copy the whole line, its line break
    // included.
    if selection.trim().is_empty() || selection.contains('\n') {
        return OverlayNotice::NothingSelected;
    }
    let selection = selection
        .trim_matches(|c: char| c.is_whitespace() || ".,;:!?()[]{}\u{201c}\u{201d}`*".contains(c));
    let word = match clean_word(selection) {
        Some(word) if word.split(' ').count() <= MAX_SELECTED_WORDS => word,
        _ => return OverlayNotice::NotAWord,
    };
    let lower = word.to_lowercase();
    if settings
        .custom_words
        .iter()
        .any(|known| known.trim().to_lowercase() == lower)
    {
        return OverlayNotice::WordKnown;
    }
    // Adding it also answers a suggestion of it.
    settings
        .suggested_words
        .retain(|suggested| suggested.word.to_lowercase() != lower);
    settings.custom_words.push(word);
    OverlayNotice::WordAdded
}

/// Runs on a worker thread, once the shortcut's keys are up.
pub fn add_selected_word(app: &AppHandle) {
    let notice = match crate::clipboard::copy_selection(app) {
        Ok(selection) => {
            let mut settings = get_settings(app);
            let notice = add(&mut settings, selection.as_deref().unwrap_or_default());
            if notice == OverlayNotice::WordAdded {
                write_settings(app, settings);
                let _ = app.emit(
                    "settings-changed",
                    serde_json::json!({ "setting": "custom_words" }),
                );
            }
            notice
        }
        Err(error) => {
            log::warn!("Could not copy the highlighted word: {error}");
            OverlayNotice::NothingSelected
        }
    };
    show_notice_overlay(app, notice);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SuggestedWord;

    #[test]
    fn a_highlighted_name_becomes_a_custom_word() {
        let mut settings = AppSettings {
            custom_words: vec!["Redis".to_string()],
            suggested_words: vec![SuggestedWord {
                word: "Kubernetes".to_string(),
                heard: "cuba ernets".to_string(),
            }],
            ..Default::default()
        };
        // As a double-click selects it, and with the punctuation around it.
        assert_eq!(add(&mut settings, "Kubernetes "), OverlayNotice::WordAdded);
        assert_eq!(
            add(&mut settings, "(Tailwind  CSS),"),
            OverlayNotice::WordAdded
        );
        assert_eq!(
            settings.custom_words,
            ["Redis", "Kubernetes", "Tailwind CSS"]
        );
        assert!(settings.suggested_words.is_empty());
        assert_eq!(add(&mut settings, "redis"), OverlayNotice::WordKnown);
        assert_eq!(settings.custom_words.len(), 3);
    }

    #[test]
    fn other_selections_add_nothing() {
        let mut settings = AppSettings::default();
        for (selection, notice) in [
            ("", OverlayNotice::NothingSelected),
            ("  ", OverlayNotice::NothingSelected),
            // A whole line, copied by an editor with nothing selected.
            ("let x = 1;\n", OverlayNotice::NothingSelected),
            ("...", OverlayNotice::NotAWord),
            ("this is a whole sentence", OverlayNotice::NotAWord),
            (
                "supercalifragilisticexpialidocious-supercalifragilistic",
                OverlayNotice::NotAWord,
            ),
        ] {
            assert_eq!(add(&mut settings, selection), notice, "{selection:?}");
        }
        assert!(settings.custom_words.is_empty());
    }
}
