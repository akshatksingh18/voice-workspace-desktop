use crate::managers::transcription::{apply_text_rules, TranscriptionManager};
use crate::settings::{get_settings, write_settings, ModelUnloadTimeout};
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, State};

#[derive(Serialize, Type)]
pub struct ModelLoadStatus {
    is_loaded: bool,
    current_model: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub fn set_model_unload_timeout(app: AppHandle, timeout: ModelUnloadTimeout) {
    let mut settings = get_settings(&app);
    settings.model_unload_timeout = timeout;
    write_settings(&app, settings);
}

#[tauri::command]
#[specta::specta]
pub fn get_model_load_status(
    transcription_manager: State<Arc<TranscriptionManager>>,
) -> Result<ModelLoadStatus, String> {
    Ok(ModelLoadStatus {
        is_loaded: transcription_manager.is_model_loaded(),
        current_model: transcription_manager.get_current_model(),
    })
}

#[tauri::command]
#[specta::specta]
pub fn unload_model_manually(
    transcription_manager: State<Arc<TranscriptionManager>>,
) -> Result<(), String> {
    transcription_manager.ensure_model_unlocked()?;
    transcription_manager.request_unload();
    Ok(())
}

/// `text` as the current text rules would write it, to try them without
/// speaking. Nothing is saved.
#[tauri::command]
#[specta::specta]
pub async fn try_text_rules(app: AppHandle, text: String) -> Result<String, String> {
    const MAX_CHARS: usize = 2_000;
    let text: String = text.chars().take(MAX_CHARS).collect();
    let settings = get_settings(&app);
    tauri::async_runtime::spawn_blocking(move || apply_text_rules(text, &settings))
        .await
        .map_err(|error| error.to_string())
}
