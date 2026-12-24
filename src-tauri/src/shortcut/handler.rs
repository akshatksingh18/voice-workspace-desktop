//! Shared shortcut event handling logic
//!
//! This module contains the common logic for handling shortcut events,
//! used by both the Tauri and handy-keys implementations.

use log::{debug, warn};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

use crate::actions::ACTION_MAP;
use crate::managers::audio::AudioRecordingManager;
use crate::settings::{get_settings, SECOND_TRANSCRIBE_BINDING};
use crate::transcription_coordinator::is_transcribe_binding;
use crate::TranscriptionCoordinator;

/// The bindings whose press was ignored: their release is ignored too, since
/// some actions run on the release.
#[derive(Default)]
struct IgnoredPresses(Vec<String>);

impl IgnoredPresses {
    const fn new() -> Self {
        Self(Vec::new())
    }

    /// Whether to ignore this event; `excluded` is asked for presses only.
    fn ignores(
        &mut self,
        binding_id: &str,
        is_pressed: bool,
        excluded: impl FnOnce() -> bool,
    ) -> bool {
        let before = self.0.len();
        self.0.retain(|id| id != binding_id);
        if !is_pressed {
            return self.0.len() < before;
        }
        let ignore = excluded();
        if ignore {
            self.0.push(binding_id.to_string());
        }
        ignore
    }
}

static IGNORED_PRESSES: Mutex<IgnoredPresses> = Mutex::new(IgnoredPresses::new());

/// Whether the app in front keeps this shortcut to itself. A running
/// recording can still be stopped there, and cancelled.
fn kept_by_front_app(
    app: &AppHandle,
    excluded_apps: &[String],
    binding_id: &str,
    is_pressed: bool,
) -> bool {
    if binding_id == "cancel" {
        return false;
    }
    IGNORED_PRESSES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .ignores(binding_id, is_pressed, || {
            !excluded_apps.is_empty()
                && !app.state::<Arc<AudioRecordingManager>>().is_recording()
                && crate::app_style::front_is_one_of(excluded_apps)
        })
}

/// The binding whose action this one runs: the second dictation shortcut is
/// the first with other keys, so either can end what the other began.
fn same_action(binding_id: &str) -> &str {
    if binding_id == SECOND_TRANSCRIBE_BINDING {
        "transcribe"
    } else {
        binding_id
    }
}

/// Handle a shortcut event from either implementation.
///
/// This function contains the shared logic for:
/// - Doing nothing while an app the user excluded is in front
/// - Looking up the action in ACTION_MAP
/// - Handling the cancel binding (only fires when recording)
/// - Routing transcribe bindings to the coordinator, which applies the
///   configured activation mode (toggle / push-to-talk / hold-or-toggle)
///
/// # Arguments
/// * `app` - The Tauri app handle
/// * `binding_id` - The ID of the binding (e.g., "transcribe", "cancel")
/// * `hotkey_string` - The string representation of the hotkey
/// * `is_pressed` - Whether this is a key press (true) or release (false)
pub fn handle_shortcut_event(
    app: &AppHandle,
    binding_id: &str,
    hotkey_string: &str,
    is_pressed: bool,
) {
    let settings = get_settings(app);
    let binding_id = same_action(binding_id);

    if kept_by_front_app(
        app,
        &settings.shortcut_excluded_apps,
        binding_id,
        is_pressed,
    ) {
        debug!("Ignoring '{binding_id}': the app in front is excluded");
        return;
    }

    // Transcribe bindings are handled by the coordinator.
    if is_transcribe_binding(binding_id) {
        if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
            coordinator.send_input(
                binding_id,
                hotkey_string,
                is_pressed,
                settings.shortcut_activation,
                std::time::Duration::from_millis(settings.hold_threshold_ms),
            );
        } else {
            warn!("TranscriptionCoordinator is not initialized");
        }
        return;
    }

    let Some(action) = ACTION_MAP.get(binding_id) else {
        warn!(
            "No action defined in ACTION_MAP for shortcut ID '{}'. Shortcut: '{}', Pressed: {}",
            binding_id, hotkey_string, is_pressed
        );
        return;
    };

    // Cancel binding: only fires when recording and key is pressed
    if binding_id == "cancel" {
        let audio_manager = app.state::<Arc<AudioRecordingManager>>();
        if audio_manager.is_recording() && is_pressed {
            action.start(app, binding_id, hotkey_string);
        }
        return;
    }

    // Remaining bindings (e.g. "test") use simple start/stop on press/release.
    if is_pressed {
        action.start(app, binding_id, hotkey_string);
    } else {
        action.stop(app, binding_id, hotkey_string);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_dictation_shortcut_dictates() {
        assert_eq!(same_action(SECOND_TRANSCRIBE_BINDING), "transcribe");
        assert!(is_transcribe_binding(same_action(
            SECOND_TRANSCRIBE_BINDING
        )));
        assert_eq!(same_action("paste_last"), "paste_last");
    }

    #[test]
    fn an_ignored_press_takes_its_release_with_it() {
        let mut ignored = IgnoredPresses::new();
        // Pressed in a game, released after switching away.
        assert!(ignored.ignores("transcribe", true, || true));
        assert!(ignored.ignores("transcribe", false, || false));
        // The next press elsewhere works, and so does its release in a game.
        assert!(!ignored.ignores("transcribe", true, || false));
        assert!(!ignored.ignores("transcribe", false, || true));
        // One binding does not hold back another.
        assert!(ignored.ignores("paste_last", true, || true));
        assert!(!ignored.ignores("transcribe", false, || true));
        assert!(ignored.ignores("paste_last", false, || true));
    }
}
