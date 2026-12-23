//! Fits a dictation to the text already around the cursor: a space where one
//! is missing, a lowercase start when it continues a sentence, and no final
//! period in the middle of one.
//!
//! The text is read through Windows UI Automation (`reader.rs`) just before
//! the paste, on this computer only. It is used for that one paste and never
//! logged, saved or sent anywhere; password boxes, terminals, password
//! managers and the user's excluded apps are never read. Any doubt or failure
//! pastes the dictation as it is.
//!
//! `learn_fixes.rs` reads the same way, under the same limits, with its own
//! switch: it looks at the box again after the paste (`HeldBox`).
//! `box_names.rs` reads the box when recording starts, with its own switch.

#[cfg(target_os = "windows")]
mod reader;
#[cfg(target_os = "windows")]
pub use reader::HeldBox;

/// No box can be read on this system.
#[cfg(not(target_os = "windows"))]
pub enum HeldBox {}

#[cfg(not(target_os = "windows"))]
impl HeldBox {
    pub fn focused() -> Option<Self> {
        None
    }

    pub fn text(&self) -> Option<String> {
        match *self {}
    }
}

use crate::app_style::{keeps_capital, normalize_app_name, without_final_period};
use crate::audio_toolkit::text::is_common_word;
use crate::settings::{AppSettings, PasteMethod};

/// The text on each side of the cursor (or of the selection the paste will
/// replace), in the focused box only.
#[derive(Default, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub struct CursorText {
    pub before: String,
    pub after: String,
}

/// At most this many excluded apps are kept.
const MAX_EXCLUDED_APPS: usize = 50;

/// Never read: a terminal's screen is not a text box, and a password
/// manager's boxes are secrets even when they are not marked as passwords.
const NEVER_READ: &[&str] = &[
    "windowsterminal",
    "openconsole",
    "conhost",
    "cmd",
    "powershell",
    "powershell_ise",
    "pwsh",
    "wezterm-gui",
    "alacritty",
    "kitty",
    "mintty",
    "putty",
    "hyper",
    "tabby",
    "warp",
    "mstsc",
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "dashlane",
    "lastpass",
    "enpass",
    "nordpass",
    "proton pass",
    "protonpass",
];

/// The user's excluded apps, cleaned like the Style page's app names.
pub fn clean_excluded_apps(apps: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    apps.iter()
        .map(|app| normalize_app_name(app))
        .filter(|name| !name.is_empty() && seen.insert(name.clone()))
        .take(MAX_EXCLUDED_APPS)
        .collect()
}

fn may_read(executable: &str, excluded: &[String]) -> bool {
    let name = normalize_app_name(executable);
    !NEVER_READ.contains(&name.as_str()) && !excluded.contains(&name)
}

/// Whether the text of the app in front may be read, for this module and for
/// `learn_fixes.rs`.
#[cfg(target_os = "windows")]
pub fn may_read_front(settings: &AppSettings) -> bool {
    crate::app_style::foreground_app()
        .is_some_and(|(executable, _)| may_read(&executable, &settings.cursor_text_excluded_apps))
}

#[cfg(not(target_os = "windows"))]
pub fn may_read_front(settings: &AppSettings) -> bool {
    let _ = may_read("", &settings.cursor_text_excluded_apps);
    false
}

/// The text around the cursor of the app in front, when the setting and the
/// app allow it.
#[cfg(target_os = "windows")]
fn read(settings: &AppSettings) -> Option<CursorText> {
    if !settings.fit_cursor_text_enabled || settings.paste_method == PasteMethod::None {
        return None;
    }
    if !may_read_front(settings) {
        return None;
    }
    let started = std::time::Instant::now();
    let found = reader::read();
    log::debug!(
        "Text at the cursor: {} in {} ms",
        if found.is_some() { "read" } else { "none" },
        started.elapsed().as_millis()
    );
    found
}

#[cfg(not(target_os = "windows"))]
fn read(settings: &AppSettings) -> Option<CursorText> {
    let _ = settings.paste_method == PasteMethod::None || may_read_front(settings);
    None
}

/// Asks once when recording starts and drops the answer: browsers and other
/// Chromium apps only build their accessibility tree after a first request.
pub fn warm_up(settings: &AppSettings) {
    if cfg!(target_os = "windows") && settings.fit_cursor_text_enabled {
        let settings = settings.clone();
        std::thread::spawn(move || drop(read(&settings)));
    }
}

/// All the text of the box in front, or its first part when it is long, for
/// `box_names.rs`; the caller checks its own setting.
#[cfg(target_os = "windows")]
pub fn box_text(settings: &AppSettings) -> Option<String> {
    if !may_read_front(settings) {
        return None;
    }
    let held = HeldBox::focused()?;
    held.start_text().or_else(|| {
        // A browser's first answer can come before its tree is built.
        std::thread::sleep(std::time::Duration::from_millis(400));
        held.start_text()
    })
}

#[cfg(not(target_os = "windows"))]
pub fn box_text(settings: &AppSettings) -> Option<String> {
    let _ = may_read_front(settings);
    None
}

/// The cursor's line up to the cursor, for Local Cleanup.
pub fn line_before(settings: &AppSettings) -> Option<String> {
    last_line(&read(settings)?.before)
}

fn last_line(before: &str) -> Option<String> {
    let line = before.rsplit(is_break).next()?;
    let line: String = line.chars().filter(|c| !is_invisible(*c)).collect();
    let line = line.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The dictation as it should be pasted at the cursor.
pub fn fit_for_paste(settings: &AppSettings, text: String) -> String {
    // A snippet is written exactly as saved.
    if settings.snippets.iter().any(|s| s.text == text) {
        return text;
    }
    let Some(around) = read(settings) else {
        return text;
    };
    let keep = crate::app_style::taught_names(settings);
    let fitted = fit(&text, &around, &keep, settings.append_trailing_space);
    if fitted != text {
        log::info!("Fitted the dictation to the text at the cursor");
    }
    fitted
}

/// Highlights `text` when it stands right before the cursor of the app in
/// front, for `correct_last.rs`. False when it does not, or the app or its box
/// may not be read; nothing is highlighted then.
#[cfg(target_os = "windows")]
pub fn select_before(settings: &AppSettings, text: &str) -> bool {
    settings.paste_method != PasteMethod::None
        && settings.paste_method != PasteMethod::ExternalScript
        && may_read_front(settings)
        && reader::select_before(text, settings.append_trailing_space)
}

#[cfg(not(target_os = "windows"))]
pub fn select_before(settings: &AppSettings, _text: &str) -> bool {
    may_read_front(settings)
}

fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{2028}' | '\u{2029}')
}

/// Characters editors keep in an empty box; they are not text.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
}

/// How the dictation joins what is before it on the same line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Join {
    /// A new sentence, or unclear: the dictation's own capital stays.
    Fresh,
    /// The middle of a sentence.
    Continues,
}

fn join_after(line: &str) -> Join {
    // Nothing yet, or only a bullet, a quote mark or a heading sign.
    if !line.chars().any(char::is_alphanumeric) {
        return Join::Fresh;
    }
    let end = line
        .trim_end()
        .trim_end_matches(['"', '”', '\'', '’', ')', ']']);
    let last_word = end.rsplit(char::is_whitespace).next().unwrap_or_default();
    if ["e.g.", "i.e.", "vs."].contains(&last_word.to_lowercase().as_str()) {
        return Join::Continues;
    }
    match end.chars().last() {
        Some(c) if c.is_alphanumeric() => Join::Continues,
        Some(',' | ';' | '-' | '–' | '—' | '%' | '&') => Join::Continues,
        _ => Join::Fresh,
    }
}

/// Whether a quote mark ending `line` opens a quotation rather than closing it.
fn opens_quote(line: &str) -> bool {
    let mut chars = line.chars().rev();
    matches!(chars.next(), Some('"' | '\''))
        && chars
            .next()
            .is_none_or(|c| c.is_whitespace() || "([{".contains(c))
}

fn needs_space_before(line: &str, text: &str) -> bool {
    let Some(last) = line.chars().last() else {
        return false;
    };
    let starts_a_word = text
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || "\"“‘'([$€£#@".contains(c));
    starts_a_word
        && !last.is_whitespace()
        && !"([{<“‘@#/\\_-–—=$€£~`|^+*".contains(last)
        && !opens_quote(line)
}

/// First words that begin a name when the next word has a capital too
/// ("New York", "Mark Lee"), though they are common words by themselves.
const NAME_STARTS: &[&str] = &[
    "new", "united", "north", "south", "east", "west", "great", "grand", "golden", "silicon",
    "wall", "white", "black", "red", "mark", "will", "grace", "may", "bill", "jack", "rose",
    "frank", "max", "chase", "grant", "hunter", "summer", "dawn", "joy", "hope", "faith",
];
const TITLES: &[&str] = &["mr", "mrs", "ms", "dr", "prof", "st", "god"];

/// Whether the dictation's first word has its capital only because it starts
/// a sentence: a common English word that is not part of a name.
fn capital_is_only_position(text: &str, keep: &[String]) -> bool {
    let mut words = text.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    if keeps_capital(first, keep) {
        return false;
    }
    let bare: String = first
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
        .replace('’', "'");
    let stem = match bare.strip_suffix("n't") {
        Some(_) => return true,
        None => bare.split('\'').next().unwrap_or_default(),
    };
    if TITLES.contains(&stem) || !is_common_word(stem) {
        return false;
    }
    let next = words.next().unwrap_or_default();
    let next_is_name = next.chars().next().is_some_and(char::is_uppercase)
        && !matches!(next.split(['\'', '’', ',']).next(), Some("I"));
    let next_is_date = next.starts_with(|c: char| c.is_ascii_digit());
    !(NAME_STARTS.contains(&stem) && next_is_name || stem == "may" && next_is_date)
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Fits `text` between what is before and after the cursor. `keep` lists
/// taught words whose capital stays; `space_follows` is set when the paste
/// adds a space after the text anyway.
fn fit(text: &str, around: &CursorText, keep: &[String], space_follows: bool) -> String {
    let visible = |s: &str| -> String { s.chars().filter(|c| !is_invisible(*c)).collect() };
    let before = visible(&around.before);
    let after = visible(&around.after);
    let line = before.rsplit(is_break).next().unwrap_or_default();
    let rest = after.split(is_break).next().unwrap_or_default();

    let mut out = text.to_string();
    let one_line = !text.contains('\n');
    if one_line {
        if join_after(line) == Join::Continues && capital_is_only_position(&out, keep) {
            out = lowercase_first(&out);
        }
        let continues_after = rest
            .trim_start()
            .chars()
            .next()
            .is_some_and(|c| c.is_lowercase() || ",;:.!?)".contains(c));
        if continues_after {
            out = without_final_period(&out);
        }
    }
    if needs_space_before(line, &out) {
        out.insert(0, ' ');
    }
    let word_follows = rest
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || "([“‘$€£@#".contains(c));
    if word_follows && !space_follows && !out.ends_with(char::is_whitespace) {
        out.push(' ');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_gets_only_the_cursors_line() {
        assert_eq!(
            last_line("Hi Priya,\r\nI think we should "),
            Some("I think we should".to_string())
        );
        assert_eq!(last_line("Hi Priya,\n \u{200b}"), None);
        assert_eq!(last_line(""), None);
    }

    fn at(before: &str, after: &str, text: &str) -> String {
        let around = CursorText {
            before: before.into(),
            after: after.into(),
        };
        fit(text, &around, &["Quill".to_string()], false)
    }

    #[test]
    fn an_empty_box_or_a_new_line_changes_nothing() {
        for before in ["", "Hello there.\n", "Hello there\r", "\u{feff}", "  "] {
            assert_eq!(at(before, "", "The plan is set."), "The plan is set.");
        }
    }

    #[test]
    fn a_dictation_continues_the_sentence_before_it() {
        let cases = [
            ("I was thinking that", "We should go.", " we should go."),
            ("I was thinking that ", "We should go.", "we should go."),
            ("Hi Sam,", "Thanks for this.", " thanks for this."),
            ("Bring tools (hammer)", "And nails.", " and nails."),
            ("Some fruit, e.g.", "Apples.", " apples."),
            ("He said that", "It's fine.", " it's fine."),
            ("He knows", "Don't worry.", " don't worry."),
        ];
        for (before, text, expected) in cases {
            assert_eq!(at(before, "", text), expected, "after {before:?}");
        }
    }

    #[test]
    fn a_new_sentence_keeps_its_capital_and_gets_its_space() {
        for before in ["All done.", "Really?", "Great!", "He said \"go.\"", "Note:"] {
            assert_eq!(at(before, "", "The plan is set."), " The plan is set.");
        }
        assert_eq!(at("- ", "", "The plan."), "The plan.");
        assert_eq!(at("1. ", "", "The plan."), "The plan.");
    }

    #[test]
    fn names_and_taught_words_keep_their_capital() {
        for text in [
            "Sarah agreed.",
            "I agreed.",
            "I'm in.",
            "Monday works.",
            "NASA agreed.",
            "Quill agreed.",
            "New York is far.",
            "Mark Lee agreed.",
            "May 5 works.",
            "Dr. Lee agreed.",
        ] {
            assert_eq!(at("and then ", "", text), text);
        }
        assert_eq!(at("and then ", "", "Ask Sarah."), "ask Sarah.");
        assert_eq!(at("and then ", "", "New plans came."), "new plans came.");
        assert_eq!(at("and then ", "", "Maybe I will."), "maybe I will.");
    }

    #[test]
    fn text_in_the_middle_of_a_sentence_loses_its_period() {
        assert_eq!(at("I like ", "apples", "Green."), "green ");
        assert_eq!(at("I like ", " apples", "Green."), "green");
        assert_eq!(at("We meet", ", then eat.", "At noon."), " at noon");
        // Before a new sentence or at the end the period stays.
        assert_eq!(at("Done. ", " Next one.", "We ate."), "We ate.");
        assert_eq!(at("Done. ", "\nnext line", "We ate."), "We ate.");
        assert_eq!(at("We meet at ", " today", "4 p.m."), "4 p.m.");
    }

    #[test]
    fn openers_and_joined_characters_take_no_space() {
        for before in ["(", "see (", "say \"", "say “", "a/", "well-", "user@"] {
            assert!(!at(before, "", "Then").starts_with(' '), "{before:?}");
        }
        assert_eq!(at("the \"big\"", "", "One."), " one.");
        assert_eq!(at("Hello", "", ", and"), ", and");
    }

    #[test]
    fn a_trailing_space_setting_does_not_double_the_space() {
        let around = CursorText {
            before: "I like ".into(),
            after: "apples".into(),
        };
        assert_eq!(fit("Green.", &around, &[], true), "green");
    }

    #[test]
    fn laid_out_text_only_gets_its_space() {
        assert_eq!(
            at("As I said", " and so on", "First point.\n\nThen more."),
            " First point.\n\nThen more."
        );
    }

    #[test]
    fn terminals_password_managers_and_excluded_apps_are_not_read() {
        let excluded = clean_excluded_apps(vec!["Bank.exe".into(), " bank ".into(), "".into()]);
        assert_eq!(excluded, ["bank"]);
        assert!(!may_read("C:\\Apps\\Bank.exe", &excluded));
        assert!(!may_read("WindowsTerminal.exe", &[]));
        assert!(!may_read("KeePassXC.exe", &[]));
        assert!(may_read("msedge.exe", &excluded));
    }
}
