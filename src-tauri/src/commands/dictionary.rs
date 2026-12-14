//! Moving the Dictionary (Custom Words, Word Replacements and Snippets)
//! between computers as one JSON file.

use crate::audio_toolkit::{cue_can_be_inline, cue_key};
use crate::settings::{get_settings, write_settings, AppSettings, Snippet, WordReplacement};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashSet;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

const FILE_KIND: &str = "voice-workspace-dictionary";
const FILE_NAME: &str = "Voice Workspace dictionary.json";
/// A dictionary file larger than this is refused rather than read.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_PHRASE: usize = 100;
/// The Custom Words box takes words up to this long.
const MAX_WORD: usize = 50;
const MAX_SNIPPET_TEXT: usize = 4000;

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct DictionaryFile {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub custom_words: Vec<String>,
    #[serde(default)]
    pub word_replacements: Vec<WordReplacement>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
}

/// What an import added, and how many entries it skipped as repeats or
/// unusable.
#[derive(Serialize, Debug, Clone, Default, PartialEq, Type)]
pub struct DictionaryImport {
    pub words: u32,
    pub rules: u32,
    pub snippets: u32,
    pub skipped: u32,
}

fn export_file(settings: &AppSettings) -> DictionaryFile {
    DictionaryFile {
        kind: FILE_KIND.to_string(),
        version: 1,
        custom_words: settings.custom_words.clone(),
        word_replacements: settings.word_replacements.clone(),
        snippets: settings.snippets.clone(),
    }
}

/// Adds the file's entries that are new, keeping everything already there.
/// Words compare ignoring case, rules by the phrase heard, snippets by cue.
pub fn merge_dictionary(settings: &mut AppSettings, file: DictionaryFile) -> DictionaryImport {
    let mut result = DictionaryImport::default();

    let mut words: HashSet<String> = settings
        .custom_words
        .iter()
        .map(|word| word.trim().to_lowercase())
        .collect();
    for word in file.custom_words {
        // Cleaned as the Custom Words box cleans what is typed.
        let word = word
            .replace(['<', '>', '"', '\''], "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if word.is_empty() || word.chars().count() > MAX_WORD || !words.insert(word.to_lowercase())
        {
            result.skipped += 1;
            continue;
        }
        settings.custom_words.push(word);
        result.words += 1;
    }

    let mut heard: HashSet<String> = settings
        .word_replacements
        .iter()
        .map(|rule| rule.from.trim().to_lowercase())
        .collect();
    for rule in file.word_replacements {
        let from = rule.from.trim().to_string();
        let to = rule.to.trim().to_string();
        if from.is_empty()
            || from.len() > MAX_PHRASE
            || to.len() > MAX_PHRASE
            || !heard.insert(from.to_lowercase())
        {
            result.skipped += 1;
            continue;
        }
        settings
            .word_replacements
            .push(WordReplacement { from, to });
        result.rules += 1;
    }

    let mut cues: HashSet<String> = settings
        .snippets
        .iter()
        .map(|snippet| cue_key(&snippet.cue))
        .collect();
    for snippet in file.snippets {
        let cue = snippet.cue.trim().to_string();
        let text = snippet.text.trim_end().to_string();
        let key = cue_key(&cue);
        if key.is_empty()
            || cue.len() > MAX_PHRASE
            || text.trim().is_empty()
            || text.len() > MAX_SNIPPET_TEXT
            || !cues.insert(key.clone())
        {
            result.skipped += 1;
            continue;
        }
        let inline = snippet.inline && cue_can_be_inline(&cue);
        settings.snippets.push(Snippet { cue, text, inline });
        result.snippets += 1;
    }
    result
}

/// Asks where to save and writes the Dictionary as JSON. False when the user
/// cancels.
#[tauri::command]
#[specta::specta]
pub async fn export_dictionary(app: AppHandle) -> Result<bool, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Dictionary", &["json"])
        .set_file_name(FILE_NAME)
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&export_file(&get_settings(&app)))
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Asks for a dictionary file and adds its new entries. Nothing when the user
/// cancels.
#[tauri::command]
#[specta::specta]
pub async fn import_dictionary(app: AppHandle) -> Result<Option<DictionaryImport>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Dictionary", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err("This file is too large to be a dictionary".to_string());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let file = parse_dictionary(&text)?;
    let mut settings = get_settings(&app);
    let result = merge_dictionary(&mut settings, file);
    write_settings(&app, settings);
    Ok(Some(result))
}

fn parse_dictionary(text: &str) -> Result<DictionaryFile, String> {
    let file: DictionaryFile = serde_json::from_str(text)
        .map_err(|_| "This is not a Voice Workspace dictionary file".to_string())?;
    if file.kind != FILE_KIND {
        return Err("This is not a Voice Workspace dictionary file".to_string());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(from: &str, to: &str) -> WordReplacement {
        WordReplacement {
            from: from.to_string(),
            to: to.to_string(),
        }
    }

    fn snippet(cue: &str, text: &str, inline: bool) -> Snippet {
        Snippet {
            cue: cue.to_string(),
            text: text.to_string(),
            inline,
        }
    }

    #[test]
    fn an_exported_dictionary_imports_into_another_computer() {
        let mut first = AppSettings {
            custom_words: vec!["Kubernetes".to_string()],
            word_replacements: vec![rule("cuba ernets", "Kubernetes")],
            snippets: vec![snippet("my address", "1 Main Street", true)],
            ..Default::default()
        };
        let json = serde_json::to_string(&export_file(&first)).unwrap();

        let mut second = AppSettings {
            custom_words: vec!["kubernetes".to_string()],
            word_replacements: vec![rule("Cuba Ernets", "K8s")],
            ..Default::default()
        };
        let result = merge_dictionary(&mut second, parse_dictionary(&json).unwrap());
        // What the second computer already had wins.
        assert_eq!(
            result,
            DictionaryImport {
                words: 0,
                rules: 0,
                snippets: 1,
                skipped: 2
            }
        );
        assert_eq!(second.word_replacements, vec![rule("Cuba Ernets", "K8s")]);
        assert_eq!(
            second.snippets,
            vec![snippet("my address", "1 Main Street", true)]
        );

        // Importing the same file twice adds nothing.
        let again = merge_dictionary(&mut first, parse_dictionary(&json).unwrap());
        assert_eq!(again.words + again.rules + again.snippets, 0);
        assert_eq!(again.skipped, 3);
    }

    #[test]
    fn unusable_entries_and_other_files_are_refused() {
        assert!(parse_dictionary("{\"custom_words\": [\"x\"]}").is_err());
        assert!(parse_dictionary("not json").is_err());

        let file = DictionaryFile {
            kind: FILE_KIND.to_string(),
            version: 1,
            custom_words: vec!["  ".to_string(), "Redis".to_string(), "redis".to_string()],
            word_replacements: vec![rule("", "x"), rule("jay son", "JSON")],
            // A one-word cue cannot expand inside a sentence.
            snippets: vec![snippet("sig", "Best, Sam", true), snippet("um", "x", false)],
        };
        let mut settings = AppSettings::default();
        let result = merge_dictionary(&mut settings, file);
        assert_eq!(
            result,
            DictionaryImport {
                words: 1,
                rules: 1,
                snippets: 1,
                skipped: 4
            }
        );
        assert_eq!(settings.snippets, vec![snippet("sig", "Best, Sam", false)]);
    }
}
