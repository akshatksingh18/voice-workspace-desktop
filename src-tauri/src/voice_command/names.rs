//! Which app or file a spoken name means.
//!
//! One name is chosen only when nothing else fits as well; otherwise the
//! fitting ones come back, for the user to choose from.

use crate::audio_toolkit::text::sounds_alike;
use strsim::normalized_levenshtein;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// The place in the list of the one that fits.
    One(usize),
    /// Those that fit equally well, at most `MAX_CHOICES`, in the list's order.
    Several(Vec<usize>),
    Nothing,
}

const MAX_CHOICES: usize = 5;
/// Shorter names have too few letters to be compared by sound.
const MIN_HEARD_LETTERS: usize = 4;
/// How alike a misheard name's letters must still be.
const MIN_ALIKE: f64 = 0.6;
/// How far the best misheard match must lead the next one.
const CLEAR_LEAD: f64 = 0.15;

/// Left out by people when they say an app's name.
const MAKERS: &[&str] = &[
    "microsoft",
    "google",
    "adobe",
    "mozilla",
    "apple",
    "windows",
];

pub fn find(spoken: &str, names: &[String]) -> Found {
    let mut spoken = name_words(spoken);
    if spoken.first().is_some_and(|word| word == "vs") {
        spoken.splice(..1, ["visual", "studio"].map(String::from));
    }
    if spoken.is_empty() {
        return Found::Nothing;
    }
    let names: Vec<Vec<String>> = names.iter().map(|name| name_words(name)).collect();
    let heard = spoken.concat();

    let fits: [&dyn Fn(&[String]) -> bool; 3] = [
        // "one note" for OneNote
        &|name| name.concat() == heard,
        // "excel" for Microsoft Excel 2016
        &|name| core(name).concat() == heard,
        // "chrome" for Chrome Remote Desktop
        &|name| has_run(name, &heard),
    ];
    for fits in fits {
        let matches: Vec<usize> = (0..names.len()).filter(|i| fits(&names[*i])).collect();
        match matches.len() {
            0 => {}
            1 => return Found::One(matches[0]),
            _ => return several(matches),
        }
    }
    by_sound(&heard, &names)
}

/// Whether `spoken` is the whole of `name`, give or take a maker or a number.
pub fn is_name(spoken: &str, name: &str) -> bool {
    let heard = name_words(spoken).concat();
    same_name(spoken, name) || (!heard.is_empty() && core(&name_words(name)).concat() == heard)
}

/// Whether both are the same words, however they are written.
pub fn same_name(spoken: &str, name: &str) -> bool {
    let heard = name_words(spoken).concat();
    !heard.is_empty() && name_words(name).concat() == heard
}

/// Whether `spoken` is some words next to each other in `name`.
pub fn has_words(name: &str, spoken: &str) -> bool {
    let heard = name_words(spoken).concat();
    !heard.is_empty() && has_run(&name_words(name), &heard)
}

pub fn word_count(spoken: &str) -> usize {
    name_words(spoken).len()
}

fn several(mut matches: Vec<usize>) -> Found {
    matches.truncate(MAX_CHOICES);
    Found::Several(matches)
}

/// A misheard name: it sounds the same and most of its letters agree.
fn by_sound(heard: &str, names: &[Vec<String>]) -> Found {
    let letters = |text: &str| text.chars().all(|c| c.is_ascii_lowercase());
    if heard.len() < MIN_HEARD_LETTERS || !letters(heard) {
        return Found::Nothing;
    }
    let mut scores: Vec<(usize, f64)> = names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            [name.concat(), core(name).concat()]
                .iter()
                .filter(|name| !name.is_empty() && letters(name) && sounds_alike(heard, name))
                .map(|name| normalized_levenshtein(heard, name))
                .filter(|score| *score >= MIN_ALIKE)
                .max_by(f64::total_cmp)
                .map(|score| (index, score))
        })
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(best) = scores.first().copied() else {
        return Found::Nothing;
    };
    let close: Vec<usize> = scores
        .iter()
        .filter(|(_, score)| best.1 - score < CLEAR_LEAD)
        .map(|(index, _)| *index)
        .collect();
    if close.len() == 1 {
        Found::One(best.0)
    } else {
        several(close)
    }
}

/// Lowercase words, with the marks people say out loud written as words.
fn name_words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .replace('+', " plus ")
        .replace('#', " sharp ")
        .replace('&', " and ")
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// The name without its maker in front and its version behind.
fn core(name: &[String]) -> &[String] {
    let mut core = name;
    if core.len() > 1 && MAKERS.contains(&core[0].as_str()) {
        core = &core[1..];
    }
    while core.len() > 1 && core[core.len() - 1].bytes().all(|b| b.is_ascii_digit()) {
        core = &core[..core.len() - 1];
    }
    core
}

/// Whether some words next to each other in `name` spell `heard`.
fn has_run(name: &[String], heard: &str) -> bool {
    (0..name.len()).any(|start| {
        let mut rest = heard;
        for word in &name[start..] {
            match rest.strip_prefix(word.as_str()) {
                Some("") => return true,
                Some(after) => rest = after,
                None => return false,
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::{find, Found};

    const APPS: &[&str] = &[
        "Google Chrome",
        "Chrome Remote Desktop",
        "Microsoft Edge",
        "Excel",
        "Word",
        "WordPad",
        "OneNote",
        "Visual Studio 2022",
        "Visual Studio Code",
        "Notepad",
        "Notepad++",
        "Outlook (classic)",
        "Outlook (new)",
        "Spotify",
        "7-Zip File Manager",
        "Calculator",
        "Discord",
    ];

    fn found(spoken: &str) -> Vec<&'static str> {
        let names: Vec<String> = APPS.iter().map(|name| name.to_string()).collect();
        match find(spoken, &names) {
            Found::One(index) => vec![APPS[index]],
            Found::Several(all) => all.into_iter().map(|index| APPS[index]).collect(),
            Found::Nothing => vec![],
        }
    }

    #[test]
    fn a_name_as_people_say_it() {
        for (spoken, app) in [
            ("excel", "Excel"),
            ("microsoft edge", "Microsoft Edge"),
            ("edge", "Microsoft Edge"),
            // Not Chrome Remote Desktop, which has more to its name.
            ("chrome", "Google Chrome"),
            ("remote desktop", "Chrome Remote Desktop"),
            ("word", "Word"),
            ("word pad", "WordPad"),
            ("one note", "OneNote"),
            ("visual studio", "Visual Studio 2022"),
            ("visual studio code", "Visual Studio Code"),
            ("vs code", "Visual Studio Code"),
            ("notepad", "Notepad"),
            ("notepad plus plus", "Notepad++"),
            ("7 zip", "7-Zip File Manager"),
        ] {
            assert_eq!(found(spoken), [app], "{spoken}");
        }
    }

    #[test]
    fn two_that_fit_are_a_choice() {
        assert_eq!(found("outlook"), ["Outlook (classic)", "Outlook (new)"]);
        assert_eq!(found("visual").len(), 2);
        let many: Vec<String> = (0..9).map(|n| format!("Report {n} final")).collect();
        assert_eq!(find("final", &many), Found::Several(vec![0, 1, 2, 3, 4]));
    }

    #[test]
    fn a_misheard_name_still_fits() {
        assert_eq!(found("spotifi"), ["Spotify"]);
        assert_eq!(found("diskord"), ["Discord"]);
        assert_eq!(found("calculater"), ["Calculator"]);
    }

    #[test]
    fn other_names_find_nothing() {
        for spoken in [
            "",
            "child",
            "door",
            "without me",
            "world",
            "ledger",
            "disk",
            "calendar",
            "spot",
            "note",
        ] {
            let found = found(spoken);
            assert!(found.is_empty(), "{spoken}: {found:?}");
        }
    }
}
