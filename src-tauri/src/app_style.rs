//! Per-app Styles, after Wispr Flow's: the app in front when dictation stops
//! picks a kind (personal messages, work messages, email or other), and that
//! kind's style decides the final period and sentence-start capitals.
//!
//! The app name and window title are read only on this machine to choose the
//! kind; neither is stored or logged.

use crate::settings::{AppStyles, DictationStyle};

/// The kinds of app a style can be set for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Personal,
    Work,
    Email,
    Other,
}

impl AppKind {
    pub fn style(self, styles: &AppStyles) -> DictationStyle {
        match self {
            AppKind::Personal => styles.personal,
            AppKind::Work => styles.work,
            AppKind::Email => styles.email,
            AppKind::Other => styles.other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppKind::Personal => "personal messages",
            AppKind::Work => "work messages",
            AppKind::Email => "email",
            AppKind::Other => "other",
        }
    }
}

const PERSONAL_APPS: &[&str] = &[
    "whatsapp",
    "whatsapp.root",
    "telegram",
    "signal",
    "messenger",
    "discord",
];
const WORK_APPS: &[&str] = &["slack", "ms-teams", "teams", "mattermost", "zoom"];
const EMAIL_APPS: &[&str] = &[
    "outlook",
    "olk",
    "hxoutlook",
    "thunderbird",
    "mailspring",
    "mailclient",
];
const BROWSERS: &[&str] = &[
    "chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc",
];

// Site names as they appear in a browser tab title.
const PERSONAL_SITES: &[&str] = &[
    "whatsapp",
    "messenger",
    "telegram",
    "discord",
    "instagram",
    "signal",
];
const WORK_SITES: &[&str] = &["slack", "microsoft teams", "google chat", "teams"];
const EMAIL_SITES: &[&str] = &["gmail", "outlook", "yahoo mail", "proton mail", "fastmail"];

/// The kind of app from its executable name (with or without a path or
/// `.exe`) and, for browsers, the window title.
pub fn app_kind(executable: &str, title: &str) -> AppKind {
    let name = executable
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    if PERSONAL_APPS.contains(&name) {
        AppKind::Personal
    } else if WORK_APPS.contains(&name) {
        AppKind::Work
    } else if EMAIL_APPS.contains(&name) {
        AppKind::Email
    } else if BROWSERS.contains(&name) {
        site_kind(title)
    } else {
        AppKind::Other
    }
}

/// A browser tab's kind from the parts of its title ("Inbox - Gmail",
/// "(3) WhatsApp", "general - Team - Slack"). The last part names the browser.
fn site_kind(title: &str) -> AppKind {
    let lower = title
        .to_lowercase()
        .replace(" | ", " - ")
        .replace(" — ", " - ");
    let mut parts: Vec<&str> = lower.split(" - ").map(str::trim).collect();
    if parts.len() > 1 {
        parts.pop();
    }
    let starts = |sites: &[&str]| {
        parts.iter().any(|part| {
            // Drop an unread count such as "(3) ".
            let part = match part.strip_prefix('(') {
                Some(rest) => rest
                    .split_once(") ")
                    .map(|(_, after)| after)
                    .unwrap_or(part),
                None => part,
            };
            sites.iter().any(|site| {
                part == *site
                    || part
                        .strip_prefix(site)
                        .is_some_and(|rest| rest.starts_with(' '))
            })
        })
    };
    if starts(EMAIL_SITES) {
        AppKind::Email
    } else if starts(WORK_SITES) {
        AppKind::Work
    } else if starts(PERSONAL_SITES) {
        AppKind::Personal
    } else {
        AppKind::Other
    }
}

/// Words never lowercased at a sentence start: "I" and its contractions.
fn keeps_capital(word: &str, keep: &[String]) -> bool {
    let bare: String = word
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'' || *c == '’')
        .collect();
    if bare == "I" || bare.starts_with("I'") || bare.starts_with("I’") {
        return true;
    }
    // Mixed or all capitals (iPhone, NASA, McDonald) are names, not sentence case.
    let letters: Vec<char> = bare.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.iter().skip(1).any(|c| c.is_uppercase()) {
        return true;
    }
    keep.iter().any(|kept| kept.eq_ignore_ascii_case(&bare))
}

fn lowercase_sentence_starts(text: &str, keep: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_start = true;
    let mut words = text.split_inclusive(char::is_whitespace).peekable();
    while let Some(chunk) = words.next() {
        let word = chunk.trim_end();
        let list_marker = word == "-";
        if at_start && !list_marker && !word.is_empty() && !keeps_capital(word, keep) {
            let mut chars = chunk.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_lowercase());
                out.push_str(chars.as_str());
            }
        } else {
            out.push_str(chunk);
        }
        if word.is_empty() {
            // Only whitespace: a line break opens a sentence.
            at_start = at_start || chunk.contains('\n');
        } else if !list_marker {
            at_start = word.ends_with(['.', '!', '?']) || chunk.contains('\n');
        }
    }
    out
}

/// Drops one final period, keeping an ellipsis and abbreviations such as
/// "p.m." whose other dots show the period belongs to the word.
fn drop_final_period(text: &str) -> String {
    let trimmed = text.trim_end();
    let Some(body) = trimmed.strip_suffix('.') else {
        return text.to_string();
    };
    let last_word = body.rsplit(char::is_whitespace).next().unwrap_or_default();
    if body.ends_with('.') || last_word.contains('.') {
        return text.to_string();
    }
    body.to_string()
}

/// Applies a style to finished dictation text. `keep` lists words that keep
/// their capital at a sentence start (Custom Words and replacement targets).
pub fn apply_style(text: &str, style: DictationStyle, keep: &[String]) -> String {
    match style {
        DictationStyle::Formal => text.to_string(),
        DictationStyle::Casual => drop_final_period(text),
        DictationStyle::VeryCasual => drop_final_period(&lowercase_sentence_starts(text, keep)),
        DictationStyle::Excited => {
            let dropped = drop_final_period(text);
            if dropped.len() < text.trim_end().len() {
                format!("{dropped}!")
            } else {
                text.to_string()
            }
        }
    }
}

/// The executable path and title of the window in front, on Windows.
#[cfg(target_os = "windows")]
pub fn foreground_app() -> Option<(String, String)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid as *mut u32));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let named = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(process);
        named.ok()?;
        let executable = String::from_utf16_lossy(&path[..size as usize]);
        let mut title = [0u16; 512];
        let length = GetWindowTextW(window, &mut title).max(0) as usize;
        Some((executable, String::from_utf16_lossy(&title[..length])))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn foreground_app() -> Option<(String, String)> {
    None
}

/// The kind of the app in front now; Other when it cannot be read.
pub fn foreground_kind() -> AppKind {
    foreground_app()
        .map(|(executable, title)| app_kind(&executable, &title))
        .unwrap_or(AppKind::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_and_sites_map_to_kinds() {
        let kind = |exe: &str, title: &str| app_kind(exe, title);
        assert_eq!(
            kind(r"C:\Program Files\WindowsApps\WhatsApp.exe", ""),
            AppKind::Personal
        );
        assert_eq!(kind("slack.exe", "general - Acme - Slack"), AppKind::Work);
        assert_eq!(kind("ms-teams.exe", ""), AppKind::Work);
        assert_eq!(kind("OUTLOOK.EXE", ""), AppKind::Email);
        assert_eq!(kind("olk.exe", ""), AppKind::Email);
        assert_eq!(
            kind("Code.exe", "main.rs - Visual Studio Code"),
            AppKind::Other
        );
        assert_eq!(
            kind("chrome.exe", "Inbox (3) - someone - Gmail - Google Chrome"),
            AppKind::Email
        );
        assert_eq!(
            kind("msedge.exe", "(2) WhatsApp - Microsoft Edge"),
            AppKind::Personal
        );
        assert_eq!(
            kind("firefox.exe", "Chat | Microsoft Teams — Mozilla Firefox"),
            AppKind::Work
        );
        // A page that only mentions a site is not that site.
        assert_eq!(
            kind("chrome.exe", "Why Slack is slow - Blog - Google Chrome"),
            AppKind::Other
        );
        assert_eq!(kind("chrome.exe", "Google Chrome"), AppKind::Other);
        assert_eq!(kind("", ""), AppKind::Other);
    }

    #[test]
    fn styles_change_the_final_period_and_capitals() {
        let none: Vec<String> = Vec::new();
        let text = "Are you free tomorrow? Let's get lunch.";
        assert_eq!(apply_style(text, DictationStyle::Formal, &none), text);
        assert_eq!(
            apply_style(text, DictationStyle::Casual, &none),
            "Are you free tomorrow? Let's get lunch"
        );
        assert_eq!(
            apply_style(text, DictationStyle::VeryCasual, &none),
            "are you free tomorrow? let's get lunch"
        );
        assert_eq!(
            apply_style(text, DictationStyle::Excited, &none),
            "Are you free tomorrow? Let's get lunch!"
        );
        // A question keeps its mark; Excited leaves it alone.
        assert_eq!(
            apply_style("Is it done?", DictationStyle::Excited, &none),
            "Is it done?"
        );
    }

    #[test]
    fn very_casual_keeps_names_and_i() {
        let keep = vec!["Kubernetes".to_string()];
        assert_eq!(
            apply_style(
                "I think so. Kubernetes is up. NASA called. iPhone works.\nSee you.",
                DictationStyle::VeryCasual,
                &keep
            ),
            "I think so. Kubernetes is up. NASA called. iPhone works.\nsee you"
        );
        assert_eq!(
            apply_style("- Milk\n- Eggs", DictationStyle::VeryCasual, &keep),
            "- milk\n- eggs"
        );
    }

    #[test]
    fn abbreviations_and_ellipses_keep_their_dots() {
        let none: Vec<String> = Vec::new();
        assert_eq!(
            apply_style("See you at 5 p.m.", DictationStyle::Casual, &none),
            "See you at 5 p.m."
        );
        assert_eq!(
            apply_style("Well...", DictationStyle::Casual, &none),
            "Well..."
        );
        assert_eq!(
            apply_style("Well...", DictationStyle::Excited, &none),
            "Well..."
        );
    }
}
