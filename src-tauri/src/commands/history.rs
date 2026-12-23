use crate::managers::{
    history::{
        history_markdown, HistoryEntry, HistoryManager, PaginatedHistory, UsageStats, UsageTotals,
    },
    transcription_jobs::TranscriptionJobManager,
};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// How many entries the History page shows for this search and Saved filter,
/// for the "Delete shown" confirmation.
#[tauri::command]
#[specta::specta]
pub fn count_history_entries(
    history_manager: State<'_, Arc<HistoryManager>>,
    search: Option<String>,
    saved_only: bool,
) -> Result<u32, String> {
    history_manager
        .matching_entries(search.as_deref(), saved_only)
        .map(|entries| u32::try_from(entries.len()).unwrap_or(u32::MAX))
        .map_err(|e| e.to_string())
}

/// Deletes every entry the History page shows for this search and Saved
/// filter, with its recording, stopping any transcription of them first.
/// `expected` is the count the confirmation named: if a dictation arrived
/// (or one was deleted) since, nothing is deleted and `None` comes back, so
/// the user is never asked about one number and loses another. Otherwise
/// returns how many were deleted.
#[tauri::command]
#[specta::specta]
pub fn delete_history_entries(
    history_manager: State<'_, Arc<HistoryManager>>,
    jobs: State<'_, Arc<TranscriptionJobManager>>,
    search: Option<String>,
    saved_only: bool,
    expected: u32,
) -> Result<Option<u32>, String> {
    let entries = history_manager
        .matching_entries(search.as_deref(), saved_only)
        .map_err(|e| e.to_string())?;
    if u32::try_from(entries.len()).ok() != Some(expected) {
        return Ok(None);
    }
    for entry in &entries {
        jobs.cancel(entry.id);
    }
    history_manager
        .delete_entries(&entries)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Asks where to save, then writes the History entries matching the page's
/// search and Saved filter as Markdown, with local times
/// (`utc_offset_minutes`, east positive). Returns how many were written;
/// `Some(0)` without asking when none match, `None` when the user cancels.
#[tauri::command]
#[specta::specta]
pub async fn export_history(
    app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    search: Option<String>,
    saved_only: bool,
    utc_offset_minutes: i32,
) -> Result<Option<u32>, String> {
    let entries = history_manager
        .matching_entries(search.as_deref(), saved_only)
        .map_err(|e| e.to_string())?;
    let (markdown, count) = history_markdown(&entries, i64::from(utc_offset_minutes) * 60);
    if count == 0 {
        return Ok(Some(0));
    }
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md"])
        .set_file_name("Voice Workspace history.md")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, markdown).map_err(|e| e.to_string())?;
    Ok(Some(count))
}

#[tauri::command]
#[specta::specta]
pub async fn get_history_entries(
    _app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    cursor: Option<i64>,
    limit: Option<usize>,
    search: Option<String>,
    saved_only: Option<bool>,
) -> Result<PaginatedHistory, String> {
    history_manager
        .get_history_entries(cursor, limit, search, saved_only.unwrap_or(false))
        .await
        .map_err(|e| e.to_string())
}

/// Replace an entry's delivered text with the user's fix; History keeps the
/// original as `uncorrected_text`.
#[tauri::command]
#[specta::specta]
pub fn edit_history_entry_text(
    history_manager: State<'_, Arc<HistoryManager>>,
    id: i64,
    text: String,
) -> Result<HistoryEntry, String> {
    history_manager
        .edit_entry_text(id, &text)
        .map_err(|e| e.to_string())
}

/// All-time words and the day streak. `utc_offset_minutes` is the local
/// offset from UTC (east positive), so days end at local midnight.
#[tauri::command]
#[specta::specta]
pub fn get_usage_totals(
    history_manager: State<'_, Arc<HistoryManager>>,
    utc_offset_minutes: i32,
) -> Result<UsageTotals, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();
    history_manager
        .usage_totals(now, i64::from(utc_offset_minutes) * 60)
        .map_err(|e| e.to_string())
}

/// The last seven local days of dictation for the Status panel: counts,
/// words per day and speaking speed. `utc_offset_minutes` is the local offset
/// from UTC (east positive). Reads recording lengths, so it runs off the main
/// thread.
#[tauri::command]
#[specta::specta]
pub async fn get_usage_stats(
    history_manager: State<'_, Arc<HistoryManager>>,
    utc_offset_minutes: i32,
) -> Result<UsageStats, String> {
    let manager = Arc::clone(&history_manager);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();
    tokio::task::spawn_blocking(move || {
        manager.usage_week(now, i64::from(utc_offset_minutes) * 60, |file_name| {
            wav_duration_seconds(&manager.get_audio_file_path(file_name))
        })
    })
    .await
    .map_err(|e| format!("usage task join failed: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn toggle_history_entry_saved(
    _app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    id: i64,
) -> Result<(), String> {
    history_manager
        .toggle_saved_status(id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn get_audio_file_path(
    _app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    file_name: String,
) -> Result<String, String> {
    // A name such as `..\notes.db` must not point outside the recordings.
    if !is_recording_name(&file_name) {
        return Err("Invalid file name".to_string());
    }
    let path = history_manager.get_audio_file_path(&file_name);
    path.to_str()
        .ok_or_else(|| "Invalid file path".to_string())
        .map(|s| s.to_string())
}

/// Length of a saved recording in seconds, read from its WAV header, so
/// History can show it before the audio is loaded. `None` if unreadable.
#[tauri::command]
#[specta::specta]
pub async fn get_recording_duration(
    history_manager: State<'_, Arc<HistoryManager>>,
    file_name: String,
) -> Result<Option<f64>, String> {
    if !is_recording_name(&file_name) {
        return Err("Invalid file name".to_string());
    }
    let path = history_manager.get_audio_file_path(&file_name);
    tokio::task::spawn_blocking(move || wav_duration_seconds(&path))
        .await
        .map_err(|e| format!("duration task join failed: {e}"))
}

/// A plain file name from the webview: no folder, drive or parent part.
fn is_recording_name(file_name: &str) -> bool {
    !file_name.is_empty() && !file_name.contains(['/', '\\', ':']) && !file_name.contains("..")
}

fn wav_duration_seconds(path: &std::path::Path) -> Option<f64> {
    let reader = hound::WavReader::open(path).ok()?;
    let rate = reader.spec().sample_rate;
    (rate > 0).then(|| f64::from(reader.duration()) / f64::from(rate))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_history_entry(
    _app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    jobs: State<'_, Arc<TranscriptionJobManager>>,
    id: i64,
) -> Result<(), String> {
    jobs.cancel(id);
    history_manager
        .delete_entry(id)
        .await
        .map_err(|e| e.to_string())
}

/// Queues the entry to be transcribed again with the current model. Its
/// progress and outcome arrive as `TranscriptionJob` events.
#[tauri::command]
#[specta::specta]
pub fn retry_history_entry_transcription(jobs: State<'_, Arc<TranscriptionJobManager>>, id: i64) {
    jobs.retry(id);
}

/// Stops the entry's background transcription: a queued one is dropped, a
/// running one stops after the chunk it is on. The entry keeps the text it
/// had before.
#[tauri::command]
#[specta::specta]
pub fn cancel_history_entry_transcription(jobs: State<'_, Arc<TranscriptionJobManager>>, id: i64) {
    jobs.cancel(id);
}

/// How long the file's audio is, from its header; nothing when that does not say.
#[tauri::command]
#[specta::specta]
pub async fn audio_file_seconds(path: String) -> Option<u32> {
    // A malformed file may panic the reader; its length is then unknown.
    tauri::async_runtime::spawn_blocking(move || {
        crate::audio_toolkit::audio_file_seconds(&PathBuf::from(path))
    })
    .await
    .ok()
    .flatten()
    .and_then(|seconds| u32::try_from(seconds).ok())
}

/// Adds an audio or video file to History and queues its transcription.
/// Fails without adding anything if the file has no audio Handy can read.
#[tauri::command]
#[specta::specta]
pub async fn transcribe_file(
    jobs: State<'_, Arc<TranscriptionJobManager>>,
    path: String,
) -> Result<HistoryEntry, String> {
    let jobs = Arc::clone(&jobs);
    tauri::async_runtime::spawn_blocking(move || jobs.transcribe_file(PathBuf::from(path)))
        .await
        .map_err(|e| format!("Failed to read the file: {}", e))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn update_history_limit(
    app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    limit: usize,
) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    settings.history_limit = limit;
    crate::settings::write_settings(&app, settings);

    history_manager
        .cleanup_old_entries()
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn update_recording_retention_period(
    app: AppHandle,
    history_manager: State<'_, Arc<HistoryManager>>,
    period: String,
) -> Result<(), String> {
    use crate::settings::RecordingRetentionPeriod;

    let retention_period = match period.as_str() {
        "never" => RecordingRetentionPeriod::Never,
        "preserve_limit" => RecordingRetentionPeriod::PreserveLimit,
        "days3" => RecordingRetentionPeriod::Days3,
        "weeks2" => RecordingRetentionPeriod::Weeks2,
        "months3" => RecordingRetentionPeriod::Months3,
        _ => return Err(format!("Invalid retention period: {}", period)),
    };

    let mut settings = crate::settings::get_settings(&app);
    settings.recording_retention_period = retention_period;
    crate::settings::write_settings(&app, settings);

    history_manager
        .cleanup_old_entries()
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_recording_name;

    #[test]
    fn only_a_plain_recording_name_is_accepted() {
        assert!(is_recording_name("handy-1765000000.wav"));
        for name in ["", "../notes.db", "..\\history.db", "C:\\x.wav", "a/b.wav"] {
            assert!(!is_recording_name(name), "{name}");
        }
    }
}
