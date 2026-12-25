//! Undo for a cancelled dictation. For a few seconds after Escape or the
//! bar's X, the recording stays in memory, and the notice offers to transcribe
//! it after all. Nothing is written to disk unless it is taken back.

use crate::actions::{QUICK_NOTE_BINDING, WORD_FOR_WORD_BINDING};
use crate::managers::audio::CancelledRecording;
use crate::overlay::{self, OverlayNotice};
use crate::settings::{self, OverlayStyle};
use crate::TranscriptionCoordinator;
use log::info;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// One second: a shorter recording is a slip, not something to take back.
const WORTH_KEEPING: usize = 16_000;

struct Kept {
    number: u64,
    recording: CancelledRecording,
}

/// The last cancelled recording, and how many there were.
static KEPT: Mutex<(u64, Option<Kept>)> = Mutex::new((0, None));

/// A note dictation and a voice edit are tied to what was open or selected
/// then, and a command is quickly said again, so only the plain dictations
/// come back.
fn can_undo(binding_id: &str, samples: usize) -> bool {
    samples >= WORTH_KEEPING
        && (matches!(binding_id, "transcribe" | "transcribe_with_post_process")
            || binding_id == QUICK_NOTE_BINDING
            || binding_id == WORD_FOR_WORD_BINDING)
}

/// Keeps `recording` and offers to undo the cancel. False when it does not:
/// the caller then just hides the bar.
pub fn offer(app: &AppHandle, recording: CancelledRecording) -> bool {
    if !can_undo(&recording.binding_id, recording.samples.len())
        || settings::get_settings(app).overlay_style == OverlayStyle::None
    {
        return false;
    }
    let number = {
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        kept.0 += 1;
        kept.1 = Some(Kept {
            number: kept.0,
            recording,
        });
        kept.0
    };
    overlay::show_notice_overlay(app, OverlayNotice::Cancelled);
    std::thread::spawn(move || {
        std::thread::sleep(OverlayNotice::Cancelled.duration());
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if kept.1.as_ref().is_some_and(|k| k.number == number) {
            kept.1 = None;
        }
    });
    true
}

/// The notice's Undo button: the cancelled recording is transcribed and typed.
#[tauri::command]
#[specta::specta]
pub fn undo_cancelled_dictation(app: AppHandle) {
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner()).1.take();
    if let (Some(kept), Some(coordinator)) = (kept, app.try_state::<TranscriptionCoordinator>()) {
        info!("Taking back a cancelled dictation");
        coordinator.redo(kept.recording);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_dictation_can_be_taken_back() {
        assert!(can_undo("transcribe", 16_000));
        assert!(can_undo(QUICK_NOTE_BINDING, 160_000));
        assert!(!can_undo("transcribe", 8_000));
        assert!(!can_undo(crate::actions::VOICE_EDIT_BINDING, 160_000));
        assert!(!can_undo(crate::actions::NOTE_BINDING, 160_000));
    }
}
