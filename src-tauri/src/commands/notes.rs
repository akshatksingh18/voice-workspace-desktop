use crate::actions::{note_source, NOTE_BINDING};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::notes::{
    export_file_name, Note, NoteDictation, NoteFilter, NotePage, NoteSave, NotesStore, Removed,
    EXPORT_FOLDER,
};
use crate::settings::KeepFor;
use crate::TranscriptionCoordinator;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

type Notes<'a> = State<'a, Arc<NotesStore>>;

fn message(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// Deletes what the "keep for" settings no longer keep. Logs counts only.
pub fn apply_retention(app: &AppHandle, notes: &NotesStore) -> anyhow::Result<()> {
    let settings = crate::settings::get_settings(app);
    let removed = notes.apply_retention(
        crate::managers::notes::now_ms(),
        settings.meeting_retention.days(),
        settings.note_retention.days(),
        settings.note_trash_retention.days(),
    )?;
    if removed != Removed::default() {
        log::info!(
            "Retention: deleted {} meeting(s), moved {} note(s) to the trash, deleted {} from the trash",
            removed.meetings,
            removed.notes_trashed,
            removed.notes_deleted
        );
    }
    Ok(())
}

/// Sets how long meetings (`target` "meetings"), notes ("notes") or the notes
/// trash ("trash") are kept, and applies it at once.
#[tauri::command]
#[specta::specta]
pub async fn update_content_retention(
    app: AppHandle,
    notes: Notes<'_>,
    target: String,
    keep: KeepFor,
) -> Result<(), String> {
    let mut settings = crate::settings::get_settings(&app);
    match target.as_str() {
        "meetings" => settings.meeting_retention = keep,
        "notes" => settings.note_retention = keep,
        "trash" => settings.note_trash_retention = keep,
        _ => return Err(format!("Unknown retention target: {target}")),
    }
    crate::settings::write_settings(&app, settings);
    apply_retention(&app, &notes).map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn create_note(
    notes: Notes<'_>,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Result<Note, String> {
    notes.create(&title, &body, &tags).map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn get_note(notes: Notes<'_>, id: i64) -> Result<Note, String> {
    notes.get(id).map_err(message)
}

/// Saves the note if it is still at `base_revision`; otherwise changes nothing
/// and returns the stored note.
#[tauri::command]
#[specta::specta]
pub async fn save_note(
    notes: Notes<'_>,
    id: i64,
    base_revision: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Result<NoteSave, String> {
    notes
        .save(id, base_revision, &title, &body, &tags)
        .map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn list_notes(
    notes: Notes<'_>,
    filter: NoteFilter,
    offset: u32,
    limit: u32,
) -> Result<NotePage, String> {
    notes.list(&filter, offset, limit).map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn list_note_tags(notes: Notes<'_>) -> Result<Vec<String>, String> {
    notes.tags().map_err(message)
}

/// Starts recording a dictation into the note, until `stop_note_dictation` or
/// a cancel. Its text goes into the note and is never pasted anywhere.
#[tauri::command]
#[specta::specta]
pub async fn start_note_dictation(
    notes: Notes<'_>,
    recorder: State<'_, Arc<AudioRecordingManager>>,
    coordinator: State<'_, TranscriptionCoordinator>,
    id: i64,
) -> Result<(), String> {
    if notes.get(id).map_err(message)?.deleted_at.is_some() {
        return Err("The note is in the trash".to_string());
    }
    // The coordinator's press toggles, so one sent now could stop a recording.
    if recorder.is_recording() {
        return Err("A recording is already running".to_string());
    }
    coordinator.send_external_input(NOTE_BINDING, &note_source(id));
    Ok(())
}

/// Stops a running note dictation and transcribes it. Does nothing while any
/// other recording, or none, is running.
#[tauri::command]
#[specta::specta]
pub async fn stop_note_dictation(
    recorder: State<'_, Arc<AudioRecordingManager>>,
    coordinator: State<'_, TranscriptionCoordinator>,
) -> Result<(), String> {
    // With another binding recording, the coordinator ignores this press.
    if recorder.is_recording() {
        coordinator.send_external_input(NOTE_BINDING, "");
    }
    Ok(())
}

/// What was dictated into the note, as transcribed and as inserted.
#[tauri::command]
#[specta::specta]
pub async fn get_note_dictations(notes: Notes<'_>, id: i64) -> Result<Vec<NoteDictation>, String> {
    notes.dictations(id).map_err(message)
}

/// Moves the note to the trash; true when it was pinned, for an Undo.
#[tauri::command]
#[specta::specta]
pub async fn trash_note(notes: Notes<'_>, id: i64) -> Result<bool, String> {
    notes.trash(id).map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn restore_note(notes: Notes<'_>, id: i64) -> Result<(), String> {
    notes.restore(id).map_err(message)
}

/// Keeps a note at the top of the list, or lets it go.
#[tauri::command]
#[specta::specta]
pub async fn pin_note(notes: Notes<'_>, id: i64, pinned: bool) -> Result<(), String> {
    notes.pin(id, pinned).map_err(message)
}

/// The user's own notes in a meeting, if there are any yet.
#[tauri::command]
#[specta::specta]
pub async fn get_meeting_note(notes: Notes<'_>, meeting_id: i64) -> Result<Option<Note>, String> {
    let found = notes.meeting_notes(meeting_id).map_err(message)?;
    Ok(found.into_iter().next())
}

#[tauri::command]
#[specta::specta]
pub async fn create_meeting_note(
    notes: Notes<'_>,
    meeting_id: i64,
    title: String,
    body: String,
    tags: Vec<String>,
) -> Result<Note, String> {
    notes
        .create_meeting_note(meeting_id, &title, &body, &tags)
        .map_err(message)
}

/// Deletes a note in the trash for good.
#[tauri::command]
#[specta::specta]
pub async fn delete_note_forever(notes: Notes<'_>, id: i64) -> Result<(), String> {
    notes.delete_forever(id).map_err(message)
}

#[tauri::command]
#[specta::specta]
pub async fn count_trashed_notes(notes: Notes<'_>) -> Result<u32, String> {
    notes.count_trash().map_err(message)
}

/// Deletes every note in the trash for good. False, with nothing deleted, when
/// there are not the `expected` number the user said yes to.
#[tauri::command]
#[specta::specta]
pub async fn empty_notes_trash(notes: Notes<'_>, expected: u32) -> Result<bool, String> {
    notes.empty_trash(expected).map_err(message)
}

/// Asks where to save the note and writes it there as Markdown. Returns whether
/// it was saved; the interface never chooses the path itself.
#[tauri::command]
#[specta::specta]
pub async fn export_note(app: AppHandle, notes: Notes<'_>, id: i64) -> Result<bool, String> {
    let note = notes.get(id).map_err(message)?;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Markdown", &["md"])
        .set_file_name(export_file_name(&note.title))
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    notes.export_markdown(id, &path).map_err(message)?;
    Ok(true)
}

/// Asks for a folder and writes every note outside the trash, as Markdown,
/// into its "Voice Workspace notes" folder. Returns how many were written, or
/// nothing when the user cancels.
#[tauri::command]
#[specta::specta]
pub async fn export_all_notes(app: AppHandle, notes: Notes<'_>) -> Result<Option<u32>, String> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let folder = folder.into_path().map_err(|e| e.to_string())?;
    let count = notes
        .export_all(&folder.join(EXPORT_FOLDER))
        .map_err(message)?;
    Ok(Some(u32::try_from(count).unwrap_or(u32::MAX)))
}
