//! Moving the Dictionary (Custom Words, Word Replacements and Snippets) and
//! Style's own apps and sites between computers as one JSON file, and taking
//! in word lists from other apps (CSV or plain text).

use crate::app_style::{normalize_app_name, MAX_OWN_APPS};
use crate::audio_toolkit::{cue_can_be_inline, cue_key};
use crate::settings::{
    get_settings, write_settings, AppSettings, AppStyleApp, Snippet, WordReplacement,
};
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
    /// Style's "Your own apps and sites" (version 2; older files have none).
    #[serde(default)]
    pub app_style_apps: Vec<AppStyleApp>,
}

/// What an import added, and how many entries it skipped as repeats or
/// unusable.
#[derive(Serialize, Debug, Clone, Default, PartialEq, Type)]
pub struct DictionaryImport {
    pub words: u32,
    pub rules: u32,
    pub snippets: u32,
    pub apps: u32,
    pub skipped: u32,
}

pub fn export_file(settings: &AppSettings) -> DictionaryFile {
    DictionaryFile {
        kind: FILE_KIND.to_string(),
        version: 2,
        custom_words: settings.custom_words.clone(),
        word_replacements: settings.word_replacements.clone(),
        snippets: settings.snippets.clone(),
        app_style_apps: settings.app_style_apps.clone(),
    }
}

/// A word as the Custom Words box cleans what is typed; nothing when it is
/// empty or too long.
pub(crate) fn clean_word(word: &str) -> Option<String> {
    let word = word
        .replace(['<', '>', '"', '\''], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!word.is_empty() && word.chars().count() <= MAX_WORD).then_some(word)
}

/// Adds the file's entries that are new, keeping everything already there.
/// Words compare ignoring case, rules by the phrase heard, snippets by cue,
/// own apps and sites by their cleaned name (the kind already set wins).
pub fn merge_dictionary(settings: &mut AppSettings, file: DictionaryFile) -> DictionaryImport {
    let mut result = DictionaryImport::default();

    let mut words: HashSet<String> = settings
        .custom_words
        .iter()
        .map(|word| word.trim().to_lowercase())
        .collect();
    for word in file.custom_words {
        match clean_word(&word) {
            Some(word) if words.insert(word.to_lowercase()) => {
                settings.custom_words.push(word);
                result.words += 1;
            }
            _ => result.skipped += 1,
        }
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

    let mut names: HashSet<String> = settings
        .app_style_apps
        .iter()
        .map(|app| normalize_app_name(&app.name))
        .collect();
    for app in file.app_style_apps {
        let name = normalize_app_name(&app.name);
        if name.is_empty()
            || settings.app_style_apps.len() >= MAX_OWN_APPS
            || !names.insert(name.clone())
        {
            result.skipped += 1;
            continue;
        }
        settings.app_style_apps.push(AppStyleApp {
            name,
            kind: app.kind,
        });
        result.apps += 1;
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

/// Asks for a dictionary file or a word list and adds its new entries. Nothing
/// when the user cancels.
#[tauri::command]
#[specta::specta]
pub async fn import_dictionary(app: AppHandle) -> Result<Option<DictionaryImport>, String> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Dictionary", &["json", "csv", "txt"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err("This file is too large to be a dictionary".to_string());
    }
    let text = decode(&std::fs::read(&path).map_err(|e| e.to_string())?);
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let file = if is_json {
        parse_dictionary(&text)?
    } else {
        parse_word_list(&text)
    };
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

/// The file's text: UTF-8, UTF-16 with its byte order mark (Excel's "Unicode
/// Text"), else Latin-1, as older spreadsheets save.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| unit([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => bytes.iter().copied().map(char::from).collect(),
        },
    }
}

/// The cells of one line; a quoted cell may hold the separator, and `""` in it
/// is a quote.
fn cells(line: &str, separator: char) -> Vec<String> {
    let mut cells = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let cell = cells.last_mut().expect("starts with one cell");
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            c if c == separator && !quoted => cells.push(String::new()),
            c => cell.push(c),
        }
    }
    cells.iter().map(|cell| cell.trim().to_string()).collect()
}

/// A word list from another app: one word a line, or what is misheard and what
/// to write instead. Lines with more cells are left for the skipped count.
fn parse_word_list(text: &str) -> DictionaryFile {
    const HEARD: [&str; 6] = [
        "misspelling",
        "misheard",
        "heard",
        "wrong",
        "from",
        "original",
    ];
    const WRITTEN: [&str; 9] = [
        "word",
        "words",
        "phrase",
        "term",
        "correction",
        "correct",
        "to",
        "replacement",
        "dictionary",
    ];
    let separator = ['\t', ',', ';']
        .into_iter()
        .find(|separator| text.contains(*separator))
        .unwrap_or(',');
    let mut rows: Vec<Vec<String>> = text
        .lines()
        .map(|line| {
            let mut row = cells(line, separator);
            while row.last().is_some_and(String::is_empty) {
                row.pop();
            }
            row
        })
        .filter(|row| !row.is_empty())
        .collect();

    let is = |cell: &String, names: &[&str]| names.contains(&cell.to_lowercase().as_str());
    let mut written_first = false;
    if rows.first().is_some_and(|row| {
        row.iter()
            .all(|cell| is(cell, &HEARD) || is(cell, &WRITTEN))
    }) {
        let header = rows.remove(0);
        written_first = header.len() == 2 && is(&header[0], &WRITTEN) && is(&header[1], &HEARD);
    }

    let mut file = DictionaryFile::default();
    for row in rows {
        match row.as_slice() {
            [word] => file.custom_words.push(word.clone()),
            [word, same] if word == same => file.custom_words.push(word.clone()),
            [first, second] => {
                let (from, to) = if written_first {
                    (second, first)
                } else {
                    (first, second)
                };
                file.word_replacements.push(WordReplacement {
                    from: from.clone(),
                    to: to.clone(),
                });
            }
            // An empty word is what the merge counts as skipped.
            _ => file.custom_words.push(String::new()),
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::StyleKind;

    fn own(name: &str, kind: StyleKind) -> AppStyleApp {
        AppStyleApp {
            name: name.to_string(),
            kind,
        }
    }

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
            app_style_apps: vec![
                own("notion", StyleKind::Work),
                own("google docs", StyleKind::Email),
            ],
            ..Default::default()
        };
        let json = serde_json::to_string(&export_file(&first)).unwrap();

        let mut second = AppSettings {
            custom_words: vec!["kubernetes".to_string()],
            word_replacements: vec![rule("Cuba Ernets", "K8s")],
            app_style_apps: vec![own("Notion.exe", StyleKind::Personal)],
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
                apps: 1,
                skipped: 3
            }
        );
        assert_eq!(second.word_replacements, vec![rule("Cuba Ernets", "K8s")]);
        assert_eq!(
            second.app_style_apps,
            vec![
                own("Notion.exe", StyleKind::Personal),
                own("google docs", StyleKind::Email)
            ]
        );
        assert_eq!(
            second.snippets,
            vec![snippet("my address", "1 Main Street", true)]
        );

        // Importing the same file twice adds nothing.
        let again = merge_dictionary(&mut first, parse_dictionary(&json).unwrap());
        assert_eq!(again.words + again.rules + again.snippets + again.apps, 0);
        assert_eq!(again.skipped, 5);
    }

    #[test]
    fn word_lists_from_other_apps_import() {
        let list = parse_word_list("Kubernetes\r\n\r\n  Tailwind CSS \nO\u{2019}Brien\n");
        assert_eq!(
            list.custom_words,
            ["Kubernetes", "Tailwind CSS", "O\u{2019}Brien"]
        );
        assert!(list.word_replacements.is_empty());

        let csv = parse_word_list(
            "Misspelling,Correction\ncuba ernets,Kubernetes\n\"doe, jane\",\"Jane \"\"JD\"\" Doe\"\n\
             Redis,\nRedis,Redis\na,b,c\n",
        );
        assert_eq!(
            csv.word_replacements,
            vec![
                rule("cuba ernets", "Kubernetes"),
                rule("doe, jane", "Jane \"JD\" Doe")
            ]
        );
        assert_eq!(csv.custom_words, ["Redis", "Redis", ""]);
        let result = merge_dictionary(&mut AppSettings::default(), csv);
        // The repeat and the three-cell line.
        assert_eq!((result.words, result.rules, result.skipped), (1, 2, 2));

        // The columns the other way round, as Excel saves them in Europe.
        let swapped = parse_word_list("Word;Misspelling\nJSON;jay son\n");
        assert_eq!(swapped.word_replacements, vec![rule("jay son", "JSON")]);
        // A first line that is no header stays.
        assert_eq!(parse_word_list("Word\nExcel").custom_words, ["Excel"]);
        assert_eq!(parse_word_list("Redis\nExcel").custom_words.len(), 2);
    }

    #[test]
    fn word_lists_are_read_in_the_encodings_spreadsheets_save() {
        assert_eq!(decode(b"\xEF\xBB\xBFRedis"), "Redis");
        assert_eq!(decode("Zo\u{eb}".as_bytes()), "Zo\u{eb}");
        assert_eq!(decode(b"Zo\xEB"), "Zo\u{eb}");
        assert_eq!(decode(b"\xFF\xFEZ\0o\0\xEB\0"), "Zo\u{eb}");
        assert_eq!(decode(b"\xFE\xFF\0Z\0o\0\xEB"), "Zo\u{eb}");
    }

    #[test]
    fn a_version_one_file_still_imports_and_own_apps_are_capped() {
        let old =
            format!("{{\"kind\": \"{FILE_KIND}\", \"version\": 1, \"custom_words\": [\"Redis\"]}}");
        let mut settings = AppSettings::default();
        let result = merge_dictionary(&mut settings, parse_dictionary(&old).unwrap());
        assert_eq!((result.words, result.apps, result.skipped), (1, 0, 0));

        let mut full = AppSettings {
            app_style_apps: (0..MAX_OWN_APPS)
                .map(|i| own(&format!("app{i}"), StyleKind::Other))
                .collect(),
            ..Default::default()
        };
        let file = DictionaryFile {
            kind: FILE_KIND.to_string(),
            version: 2,
            app_style_apps: vec![own("slack", StyleKind::Work), own("  ", StyleKind::Work)],
            ..Default::default()
        };
        let result = merge_dictionary(&mut full, file);
        assert_eq!((result.apps, result.skipped), (0, 2));
        assert_eq!(full.app_style_apps.len(), MAX_OWN_APPS);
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
            ..Default::default()
        };
        let mut settings = AppSettings::default();
        let result = merge_dictionary(&mut settings, file);
        assert_eq!(
            result,
            DictionaryImport {
                words: 1,
                rules: 1,
                snippets: 1,
                apps: 0,
                skipped: 4
            }
        );
        assert_eq!(settings.snippets, vec![snippet("sig", "Best, Sam", false)]);
    }
}
