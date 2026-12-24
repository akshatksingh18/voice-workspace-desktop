use crate::managers::meeting_folders::{MeetingFolder, MeetingFolders, MeetingTitle};
use crate::managers::meeting_trash::TrashedMeeting;
use crate::managers::meetings::{
    meeting_file_name, Meeting, MeetingPage, MeetingTranscript, MeetingUse,
};
use crate::managers::notes::NotesStore;
use crate::managers::transcription_jobs::read_media_file;
use crate::meeting::blocks::{transcript_text, Block};
use crate::meeting::export;
use crate::meeting::runtime::{MeetingManager, MeetingStatus};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// The folder "Export all" makes inside the one the user picks.
const EXPORT_FOLDER: &str = "Voice Workspace meetings";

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

/// Transcribes a recording the user picked or dropped as a meeting of its own,
/// named after the file. Returns once its audio is read.
#[tauri::command]
#[specta::specta]
pub async fn start_meeting_from_file(
    app: AppHandle,
    path: String,
) -> Result<MeetingStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let meetings = app.state::<MeetingManager>();
        // Reading a long file takes a while; say so at once.
        if meetings.status().is_some() {
            return Err("A meeting is already running".to_string());
        }
        let path = std::path::PathBuf::from(path);
        let samples = read_media_file(&path).map_err(message)?;
        let title = path.file_stem().unwrap_or_default().to_string_lossy();
        meetings.start_file(&title, samples)
    })
    .await
    .map_err(|e| format!("Reading the recording failed: {e}"))?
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
    tag: Option<String>,
    folder: Option<i64>,
    before: Option<i64>,
    offset: u32,
    limit: u32,
) -> Result<MeetingPage, String> {
    notes
        .list_meetings(
            search.as_deref(),
            tag.as_deref(),
            folder,
            before,
            offset,
            limit,
        )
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

/// Asks where to save the meeting and writes it there: Markdown, or SubRip
/// subtitles. Returns whether it was saved; the interface never chooses the
/// path itself.
#[tauri::command]
#[specta::specta]
pub async fn export_meeting(
    app: AppHandle,
    notes: Notes<'_>,
    id: i64,
    subtitles: bool,
) -> Result<bool, String> {
    let transcript = notes.meeting_transcript(id).map_err(message)?;
    let name = meeting_file_name(&transcript.meeting);
    let (filter, extension, name, contents) = if subtitles {
        let stem = name.strip_suffix(".md").unwrap_or(&name);
        (
            "Subtitles",
            "srt",
            format!("{stem}.srt"),
            export::srt(&transcript.blocks, &transcript.names),
        )
    } else {
        (
            "Markdown",
            "md",
            name,
            notes.meeting_markdown(&transcript).map_err(message)?,
        )
    };
    let Some(path) = app
        .dialog()
        .file()
        .add_filter(filter, &[extension])
        .set_file_name(name)
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, contents).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Asks where to and writes every finished meeting, or only those in the
/// meeting folder `folder` (0 for those in none), as Markdown into a "Voice
/// Workspace meetings" folder there. Returns how many were written, or nothing
/// when the user cancels.
#[tauri::command]
#[specta::specta]
pub async fn export_all_meetings(
    app: AppHandle,
    notes: Notes<'_>,
    folder: Option<i64>,
    ids: Option<Vec<i64>>,
) -> Result<Option<u32>, String> {
    let Some(target) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let target = target.into_path().map_err(|e| e.to_string())?;
    let count = notes
        .export_all_meetings(&target.join(EXPORT_FOLDER), folder, ids.as_deref())
        .map_err(message)?;
    Ok(Some(u32::try_from(count).unwrap_or(u32::MAX)))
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

/// Replaces the words of one block in a finished meeting; returns them as
/// saved.
#[tauri::command]
#[specta::specta]
pub async fn correct_meeting_block(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    meeting_id: i64,
    block_id: u64,
    text: String,
) -> Result<String, String> {
    if meetings.is_recording(meeting_id) {
        return Err("Stop the meeting before correcting it".to_string());
    }
    notes
        .correct_block(meeting_id, block_id, &text)
        .map_err(message)
}

/// Gives one block of a finished meeting to another speaker ("you", "others",
/// "speaker-1").
#[tauri::command]
#[specta::specta]
pub async fn move_meeting_block(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    meeting_id: i64,
    block_id: u64,
    speaker_key: String,
) -> Result<(), String> {
    if meetings.is_recording(meeting_id) {
        return Err("Stop the meeting before correcting it".to_string());
    }
    notes
        .move_block(meeting_id, block_id, &speaker_key)
        .map_err(message)
}

/// Deletes one block of a finished meeting for good.
#[tauri::command]
#[specta::specta]
pub async fn delete_meeting_block(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    meeting_id: i64,
    block_id: u64,
) -> Result<(), String> {
    if meetings.is_recording(meeting_id) {
        return Err("Stop the meeting before correcting it".to_string());
    }
    notes.remove_block(meeting_id, block_id).map_err(message)
}

/// Cuts one block of a finished meeting in two; `first` and `second` are its
/// words before and after the cursor. Returns the second block.
#[tauri::command]
#[specta::specta]
pub async fn split_meeting_block(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    meeting_id: i64,
    block_id: u64,
    first: String,
    second: String,
) -> Result<Block, String> {
    if meetings.is_recording(meeting_id) {
        return Err("Stop the meeting before correcting it".to_string());
    }
    notes
        .split_block(meeting_id, block_id, &first, &second)
        .map_err(message)
}

/// Joins one block of a finished meeting to the one above it; returns the
/// joined block.
#[tauri::command]
#[specta::specta]
pub async fn join_meeting_block(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    meeting_id: i64,
    block_id: u64,
) -> Result<Block, String> {
    if meetings.is_recording(meeting_id) {
        return Err("Stop the meeting before correcting it".to_string());
    }
    notes.join_block(meeting_id, block_id).map_err(message)
}

/// Marks a block as important, or takes the mark off, in any meeting.
#[tauri::command]
#[specta::specta]
pub async fn mark_meeting_block(
    notes: Notes<'_>,
    meeting_id: i64,
    block_id: u64,
    marked: bool,
) -> Result<(), String> {
    notes
        .mark_block(meeting_id, block_id, marked)
        .map_err(message)
}

/// Replaces a meeting's tags; returns them as saved.
#[tauri::command]
#[specta::specta]
pub async fn tag_meeting(
    notes: Notes<'_>,
    id: i64,
    tags: Vec<String>,
) -> Result<Vec<String>, String> {
    notes.tag_meeting(id, &tags).map_err(message)
}

/// Every tag on any meeting, in alphabetical order.
#[tauri::command]
#[specta::specta]
pub async fn list_meeting_tags(notes: Notes<'_>) -> Result<Vec<String>, String> {
    notes.meeting_tags().map_err(message)
}

/// Every meeting folder, in alphabetical order, and how many meetings are in
/// none.
#[tauri::command]
#[specta::specta]
pub async fn list_meeting_folders(notes: Notes<'_>) -> Result<MeetingFolders, String> {
    notes.meeting_folders().map_err(message)
}

/// The titles of earlier meetings, the latest first, each with its folder.
#[tauri::command]
#[specta::specta]
pub async fn list_meeting_titles(notes: Notes<'_>) -> Result<Vec<MeetingTitle>, String> {
    notes.meeting_titles().map_err(message)
}

/// Makes a meeting folder; a name already in use gives that folder instead.
#[tauri::command]
#[specta::specta]
pub async fn create_meeting_folder(
    notes: Notes<'_>,
    name: String,
) -> Result<MeetingFolder, String> {
    notes.create_meeting_folder(&name).map_err(message)
}

/// Renames a meeting folder; returns its name as saved.
#[tauri::command]
#[specta::specta]
pub async fn rename_meeting_folder(
    notes: Notes<'_>,
    id: i64,
    name: String,
) -> Result<String, String> {
    notes.rename_meeting_folder(id, &name).map_err(message)
}

/// Deletes a meeting folder; its meetings stay.
#[tauri::command]
#[specta::specta]
pub async fn delete_meeting_folder(notes: Notes<'_>, id: i64) -> Result<(), String> {
    notes.delete_meeting_folder(id).map_err(message)
}

/// Moves meetings into a folder, or out of any.
#[tauri::command]
#[specta::specta]
pub async fn file_meetings(
    notes: Notes<'_>,
    ids: Vec<i64>,
    folder: Option<i64>,
) -> Result<(), String> {
    notes.file_meetings(&ids, folder).map_err(message)
}

/// Names given to speakers in any meeting, the latest first.
#[tauri::command]
#[specta::specta]
pub async fn list_speaker_names(notes: Notes<'_>) -> Result<Vec<String>, String> {
    notes.speaker_names().map_err(message)
}

/// Several meetings as one Markdown text, in the order given, for Copy.
#[tauri::command]
#[specta::specta]
pub async fn get_meetings_text(notes: Notes<'_>, ids: Vec<i64>) -> Result<String, String> {
    notes.meetings_markdown(&ids).map_err(message)
}

/// How many finished meetings started at `since` (ms) or later, and for how
/// long they ran together.
#[tauri::command]
#[specta::specta]
pub async fn get_meeting_use(notes: Notes<'_>, since: i64) -> Result<MeetingUse, String> {
    notes.meeting_use(since).map_err(message)
}

/// Moves finished meetings to the trash.
#[tauri::command]
#[specta::specta]
pub async fn trash_meetings(
    notes: Notes<'_>,
    meetings: Meetings<'_>,
    ids: Vec<i64>,
) -> Result<(), String> {
    if ids.iter().any(|id| meetings.is_recording(*id)) {
        return Err("Stop the meeting before deleting it".to_string());
    }
    notes.trash_meetings(&ids).map_err(message)
}

/// The meetings in the trash, the last deleted first.
#[tauri::command]
#[specta::specta]
pub async fn list_trashed_meetings(notes: Notes<'_>) -> Result<Vec<TrashedMeeting>, String> {
    notes.trashed_meetings().map_err(message)
}

/// Takes meetings back out of the trash.
#[tauri::command]
#[specta::specta]
pub async fn restore_meetings(notes: Notes<'_>, ids: Vec<i64>) -> Result<(), String> {
    notes.restore_meetings(&ids).map_err(message)
}

/// Deletes meetings in the trash for good.
#[tauri::command]
#[specta::specta]
pub async fn delete_trashed_meetings(notes: Notes<'_>, ids: Vec<i64>) -> Result<(), String> {
    notes.delete_trashed_meetings(&ids).map_err(message)
}
