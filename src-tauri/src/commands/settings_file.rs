//! Moving the settings between computers as one JSON file: how dictation
//! behaves, the shortcuts, Styles, saved edits and the Dictionary.
//!
//! Only what [`CARRIED`] lists travels. Left out on purpose: keys to online
//! services, microphones and models, which belong to one computer, and how
//! long things are kept, because a shorter time would delete what is there.

use super::dictionary::{export_file, merge_dictionary, DictionaryFile};
use crate::cursor_text::clean_excluded_apps;
use crate::settings::{get_settings, write_settings, AppSettings, OverlayStyle, SavedEdit};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use specta::Type;
use std::collections::{BTreeMap, HashSet};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

const FILE_KIND: &str = "voice-workspace-settings";
const FILE_NAME: &str = "Voice Workspace settings.json";
const FILE_VERSION: u32 = 1;
/// A settings file larger than this is refused rather than read.
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const NOT_SETTINGS: &str = "This is not a Voice Workspace settings file";

/// The settings that mean the same on every computer.
const CARRIED: &[&str] = &[
    "shortcut_activation",
    "hold_threshold_ms",
    "audio_feedback",
    "audio_feedback_volume",
    "overlay_style",
    "overlay_position",
    "theme",
    "app_styles_enabled",
    "app_styles",
    "fit_cursor_text_enabled",
    "learn_fixes_enabled",
    "box_names_enabled",
    "clipboard_handling",
    "auto_submit",
    "auto_submit_key",
    "spoken_send_enabled",
    "paste_to_start_enabled",
    "silence_stop_seconds",
    "resting_bar",
    "bar_along",
    "review_before_paste",
    "mute_while_recording",
    "lower_while_recording",
    "append_trailing_space",
    "filler_word_removal_enabled",
    "custom_filler_words",
    "technical_formatting_enabled",
    "spoken_corrections_enabled",
    "correct_last_enabled",
    "daily_word_goal",
    "structured_paragraphs_enabled",
];
/// Its shortcut exists only while online cleanup is set up.
const POST_PROCESS_BINDING: &str = "transcribe_with_post_process";

#[derive(Serialize, Deserialize, Default, Debug)]
struct SettingsFile {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    version: u32,
    #[serde(default)]
    settings: Map<String, Value>,
    /// Shortcut id to its keys.
    #[serde(default)]
    shortcuts: BTreeMap<String, String>,
    #[serde(default)]
    saved_edits: Vec<SavedEdit>,
    /// Apps whose text is never read, and apps that keep the shortcuts.
    #[serde(default)]
    unread_apps: Vec<String>,
    #[serde(default)]
    shortcut_free_apps: Vec<String>,
    #[serde(default)]
    dictionary: DictionaryFile,
}

/// What loading a settings file did.
#[derive(Serialize, Debug, Clone, Default, PartialEq, Type)]
pub struct SettingsImport {
    /// New Dictionary entries and saved edits.
    pub added: u32,
    /// Settings and shortcuts this computer could not take.
    pub skipped: u32,
}

fn settings_file(settings: &AppSettings) -> Result<SettingsFile, String> {
    let all = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    Ok(SettingsFile {
        kind: FILE_KIND.to_string(),
        version: FILE_VERSION,
        settings: CARRIED
            .iter()
            .filter_map(|key| Some((key.to_string(), all.get(key)?.clone())))
            .collect(),
        shortcuts: settings
            .bindings
            .iter()
            .filter(|(id, _)| *id != POST_PROCESS_BINDING)
            .map(|(id, binding)| (id.clone(), binding.current_binding.clone()))
            .collect(),
        saved_edits: settings.saved_edits.clone(),
        unread_apps: settings.cursor_text_excluded_apps.clone(),
        shortcut_free_apps: settings.shortcut_excluded_apps.clone(),
        dictionary: export_file(settings),
    })
}

fn parse(text: &str) -> Result<SettingsFile, String> {
    let file: SettingsFile = serde_json::from_str(text).map_err(|_| NOT_SETTINGS.to_string())?;
    if file.kind != FILE_KIND {
        return Err(NOT_SETTINGS.to_string());
    }
    if file.version > FILE_VERSION {
        return Err("This file is from a newer Voice Workspace; update this one first".to_string());
    }
    Ok(file)
}

/// `current` with the file's settings; lists only gain entries. A setting this
/// version does not take keeps its value and counts as skipped. Shortcuts are
/// the caller's to change.
fn apply(
    current: &AppSettings,
    file: SettingsFile,
) -> Result<(AppSettings, SettingsImport), String> {
    let mut result = SettingsImport::default();
    let mut merged = serde_json::to_value(current).map_err(|e| e.to_string())?;
    let mut settings = current.clone();
    for key in CARRIED {
        let Some(value) = file.settings.get(*key) else {
            continue;
        };
        let previous = merged[*key].take();
        merged[*key] = value.clone();
        match serde_json::from_value(merged.clone()) {
            Ok(accepted) => settings = accepted,
            Err(_) => {
                merged[*key] = previous;
                result.skipped += 1;
            }
        }
    }

    let dictionary = merge_dictionary(&mut settings, file.dictionary);
    result.added = dictionary.words + dictionary.rules + dictionary.snippets + dictionary.apps;

    let name_key = |edit: &SavedEdit| crate::voice_write::name_key(&edit.name);
    let mut names: HashSet<String> = settings.saved_edits.iter().map(name_key).collect();
    for edit in file.saved_edits {
        let edit = SavedEdit {
            name: edit.name.trim().to_string(),
            instruction: edit.instruction.trim().to_string(),
        };
        let key = name_key(&edit);
        if !key.is_empty() && !edit.instruction.is_empty() && names.insert(key) {
            settings.saved_edits.push(edit);
            result.added += 1;
        }
    }

    let joined = |mine: &[String], theirs: Vec<String>| {
        clean_excluded_apps(mine.iter().cloned().chain(theirs).collect())
    };
    settings.cursor_text_excluded_apps =
        joined(&settings.cursor_text_excluded_apps, file.unread_apps);
    settings.shortcut_excluded_apps =
        joined(&settings.shortcut_excluded_apps, file.shortcut_free_apps);
    Ok((settings, result))
}

/// Asks where to save and writes the settings as JSON. False when the user
/// cancels.
#[tauri::command]
#[specta::specta]
pub async fn export_settings(app: AppHandle) -> Result<bool, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Settings", &["json"])
        .set_file_name(FILE_NAME)
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&settings_file(&get_settings(&app))?)
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Asks for a settings file and uses it at once. Nothing when the user
/// cancels.
#[tauri::command]
#[specta::specta]
pub async fn import_settings(app: AppHandle) -> Result<Option<SettingsImport>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Settings", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > MAX_FILE_BYTES {
        return Err(NOT_SETTINGS.to_string());
    }
    let text = std::fs::read_to_string(&path).map_err(|_| NOT_SETTINGS.to_string())?;
    let mut file = parse(&text)?;
    let shortcuts = std::mem::take(&mut file.shortcuts);

    let (settings, mut result) = apply(&get_settings(&app), file)?;
    let (theme, overlay) = (settings.theme, settings.overlay_style);
    let bindings = settings.bindings.clone();
    write_settings(&app, settings);

    for (id, keys) in shortcuts {
        // One this version does not have is left alone.
        let Some(binding) = bindings.get(&id) else {
            continue;
        };
        if id == POST_PROCESS_BINDING || binding.current_binding == keys {
            continue;
        }
        let changed = crate::shortcut::change_binding(app.clone(), id, keys);
        if !changed.is_ok_and(|response| response.success) {
            result.skipped += 1;
        }
    }

    // The rest is read when it is used.
    crate::overlay::update_overlay_enabled_cache(overlay != OverlayStyle::None);
    crate::utils::update_overlay_position(&app);
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    crate::shortcut::apply_window_theme(&app, theme);
    let _ = app.emit("theme-changed", theme);
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{get_default_settings, KeepFor, Theme};

    fn moved(from: &AppSettings) -> SettingsFile {
        parse(&serde_json::to_string(&settings_file(from).unwrap()).unwrap()).unwrap()
    }

    #[test]
    fn every_carried_setting_exists() {
        let file = settings_file(&get_default_settings()).unwrap();
        assert_eq!(file.settings.len(), CARRIED.len());
    }

    #[test]
    fn settings_move_and_lists_only_grow() {
        let mut old = get_default_settings();
        old.theme = Theme::Dark;
        old.append_trailing_space = true;
        old.custom_words = vec!["Redis".into(), "Kubernetes".into()];
        old.saved_edits = vec![SavedEdit {
            name: "Polish".into(),
            instruction: "Make it clear".into(),
        }];
        old.shortcut_excluded_apps = vec!["game.exe".into()];
        let mut new = get_default_settings();
        new.custom_words = vec!["redis".into(), "Tailwind".into()];

        let (settings, result) = apply(&new, moved(&old)).unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert!(settings.append_trailing_space);
        assert_eq!(settings.custom_words, ["redis", "Tailwind", "Kubernetes"]);
        assert_eq!(settings.saved_edits.len(), 1);
        assert_eq!(settings.shortcut_excluded_apps.len(), 1);
        let expected = SettingsImport {
            added: 2,
            skipped: 0,
        };
        assert_eq!(result, expected);
        // Loading it again adds nothing.
        let (_, again) = apply(&settings, moved(&old)).unwrap();
        assert_eq!(again, SettingsImport::default());
    }

    #[test]
    fn what_belongs_to_one_computer_stays_there() {
        let mut old = get_default_settings();
        old.selected_microphone = Some("Desk microphone".into());
        old.selected_model = "some-model".into();
        old.meeting_retention = KeepFor::Days30;
        old.post_process_api_keys
            .insert("openai".into(), "not-a-real-key".into());
        let file = settings_file(&old).unwrap();
        let text = serde_json::to_string(&file).unwrap();
        for private in ["Desk microphone", "some-model", "not-a-real-key"] {
            assert!(!text.contains(private), "{private}");
        }
        // Nor does a file put together by hand set them.
        let mut file = file;
        for (key, value) in [
            ("selected_model", "other"),
            ("external_script_path", "run.exe"),
            ("meeting_retention", "days7"),
        ] {
            file.settings.insert(key.into(), value.into());
        }
        let (settings, _) = apply(&get_default_settings(), file).unwrap();
        assert_eq!(settings.selected_model, "");
        assert_eq!(settings.external_script_path, None);
        assert_eq!(settings.meeting_retention, KeepFor::Forever);
    }

    #[test]
    fn a_setting_that_does_not_fit_keeps_its_value() {
        let mut file = moved(&get_default_settings());
        file.settings.insert("theme".into(), "plaid".into());
        file.settings
            .insert("append_trailing_space".into(), true.into());
        let (settings, result) = apply(&get_default_settings(), file).unwrap();
        assert_eq!(settings.theme, get_default_settings().theme);
        assert!(settings.append_trailing_space);
        assert_eq!(result.skipped, 1);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(parse("not json").is_err());
        assert!(parse("{}").is_err());
        assert!(parse(r#"{"kind":"voice-workspace-dictionary"}"#).is_err());
        assert!(parse(r#"{"kind":"voice-workspace-settings","version":2}"#).is_err());
        assert!(parse(r#"{"kind":"voice-workspace-settings","version":1}"#).is_ok());
    }
}
