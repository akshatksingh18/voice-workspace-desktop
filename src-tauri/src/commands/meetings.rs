use crate::managers::meetings::{Meeting, MeetingPage, MeetingTranscript};
use crate::managers::notes::NotesStore;
use crate::meeting::blocks::transcript_text;
use crate::meeting::runtime::{MeetingManager, MeetingStatus};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

type Notes<'a> = State<'a, Arc<NotesStore>>;
type Meetings<'a> = State<'a, MeetingManager>;

fn message(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// Starts transcribing a meeting from the microphone, system audio or both.
/// An empty title becomes the start time.
#[tauri::command]
#[specta::specta]
pub async fn start_meeting(
    meetings: Meetings<'_>,
    title: String,
    microphone: bool,
    system_audio: bool,
) -> Result<Meeting, String> {
    meetings.start(&title, microphone, system_audio)
}

/// Whether meetings tell the voices in "Others" apart (with the speaker
/// model downloaded); read when a meeting starts.
#[tauri::command]
#[specta::specta]
pub fn change_meeting_speakers_setting(app: AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    settings.meeting_speakers_enabled = enabled;
    crate::settings::write_settings(&app, settings);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn pause_meeting(meetings: Meetings<'_>, paused: bool) -> Result<(), String> {
    meetings.set_paused(paused)
}

/// Stops the meeting; returns once the speech already heard is transcribed.
#[tauri::command]
#[specta::specta]
pub async fn stop_meeting(app: AppHandle) -> Result<Meeting, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<MeetingManager>().stop())
        .await
        .map_err(|e| format!("Stopping the meeting failed: {e}"))?
}

#[tauri::command]
#[specta::specta]
pub async fn current_meeting(meetings: Meetings<'_>) -> Result<Option<MeetingStatus>, String> {
    Ok(meetings.status())
}

#[tauri::command]
#[specta::specta]
pub async fn list_meetings(
    notes: Notes<'_>,
    search: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<MeetingPage, String> {
    notes
        .list_meetings(search.as_deref(), offset, limit)
        .map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn get_meeting(notes: Notes<'_>, id: i64) -> Result<MeetingTranscript, String> {
    notes.meeting_transcript(id).map_err(message)
}

/// The transcript as plain text (`Name [time]: text`), for copying.
#[tauri::command]
#[specta::specta]
pub async fn get_meeting_text(notes: Notes<'_>, id: i64) -> Result<String, String> {
    let transcript = notes.meeting_transcript(id).map_err(message)?;
    Ok(transcript_text(&transcript.blocks, &transcript.names))
}

#[tauri::command]
#[specta::specta]
pub async fn rename_meeting(notes: Notes<'_>, id: i64, title: String) -> Result<Meeting, String> {
    notes.rename_meeting(id, &title).map_err(message)
}

/// Names a speaker ("you", "others", "speaker-1") in one meeting; an empty
/// name goes back to the default.
#[tauri::command]
#[specta::specta]
pub async fn name_meeting_speaker(
    notes: Notes<'_>,
    meeting_id: i64,
    speaker_key: String,
    name: String,
) -> Result<(), String> {
    notes
        .name_speaker(meeting_id, &speaker_key, &name)
        .map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_meeting(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    id: i64,
) -> Result<(), String> {
    if meetings.is_recording(id) {
        return Err("Stop the meeting before deleting it".to_string());
    }
    notes.delete_meeting(id).map_err(message)
}
