//! Per-app Styles, after Wispr Flow's: the app in front when dictation stops
//! picks a kind (personal messages, work messages, email or other), and that
//! kind's style decides the final period and sentence-start capitals.
//!
//! The app name and window title are read only on this machine to choose the
//! kind. History keeps the program's name with each dictation (never the
//! window title); neither is logged.

use crate::settings::{AppStyleApp, AppStyles, DictationStyle, StyleKind};

/// The kinds of app a style can be set for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Personal,
    Work,
    Email,
    Other,
}

impl From<StyleKind> for AppKind {
    fn from(kind: StyleKind) -> Self {
        match kind {
            StyleKind::Personal => AppKind::Personal,
            StyleKind::Work => AppKind::Work,
            StyleKind::Email => AppKind::Email,
            StyleKind::Other => AppKind::Other,
        }
    }
}

impl From<AppKind> for StyleKind {
    fn from(kind: AppKind) -> Self {
        match kind {
            AppKind::Personal => StyleKind::Personal,
            AppKind::Work => StyleKind::Work,
            AppKind::Email => StyleKind::Email,
            AppKind::Other => StyleKind::Other,
        }
    }
}

/// How many apps and sites the user can assign, and how long a name can be.
pub const MAX_OWN_APPS: usize = 50;
pub const MAX_APP_NAME: usize = 60;

/// An app or site name as it is matched: no folder, no `.exe`, lowercase,
/// single spaces.
pub fn normalize_app_name(name: &str) -> String {
    let base = name.trim().rsplit(['\\', '/']).next().unwrap_or_default();
    let lower = base
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let bare = lower.strip_suffix(".exe").unwrap_or(&lower).trim_end();
    bare.chars().take(MAX_APP_NAME).collect()
}

/// Whether the app in front is one of `names` (as `normalize_app_name` leaves
/// them).
pub fn front_is_one_of(names: &[String]) -> bool {
    !names.is_empty()
        && foreground_app()
            .is_some_and(|(executable, _)| names.contains(&normalize_app_name(&executable)))
}

/// A program's name as History shows it: no folder and no `.exe`, its case
/// kept ("Slack", "WINWORD"); `None` when nothing is left.
pub fn app_display_name(executable: &str) -> Option<String> {
    let base = executable
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or_default();
    let bare = if base.to_lowercase().ends_with(".exe") {
        &base[..base.len() - 4]
    } else {
        base
    };
    let name: String = bare.trim().chars().take(MAX_APP_NAME).collect();
    (!name.is_empty()).then_some(name)
}

/// The user's assignments, cleaned: names normalized, empty ones dropped,
/// the first of each name kept, at most [`MAX_OWN_APPS`].
pub fn clean_own_apps(apps: Vec<AppStyleApp>) -> Vec<AppStyleApp> {
    let mut seen = std::collections::HashSet::new();
    apps.into_iter()
        .filter_map(|app| {
            let name = normalize_app_name(&app.name);
            (!name.is_empty() && seen.insert(name.clone())).then_some(AppStyleApp {
                name,
                kind: app.kind,
            })
        })
        .take(MAX_OWN_APPS)
        .collect()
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
    "messages",
];
const WORK_APPS: &[&str] = &[
    "slack",
    "ms-teams",
    "teams",
    "msteams",
    "microsoft teams",
    "mattermost",
    "zoom",
    "zoom.us",
];
const EMAIL_APPS: &[&str] = &[
    "outlook",
    "olk",
    "hxoutlook",
    "thunderbird",
    "mailspring",
    "mailclient",
    "microsoft outlook",
    "mail",
];
const BROWSERS: &[&str] = &[
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
    "arc",
    "google chrome",
    "microsoft edge",
    "brave browser",
    "safari",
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
#[cfg(test)]
pub fn app_kind(executable: &str, title: &str) -> AppKind {
    app_kind_with(executable, title, &[])
}

/// The kind a program (as History shows it) is sorted into now, and whether
/// it is a browser, whose kind follows the site in the tab instead.
pub fn program_kind(name: &str, own: &[AppStyleApp]) -> (AppKind, bool) {
    let browser = BROWSERS.contains(&normalize_app_name(name).as_str());
    (app_kind_with(name, "", own), browser)
}

/// Like `app_kind`, but the user's own assignments (`own`, already cleaned)
/// come first: an app by its executable name, a site by its tab title.
pub fn app_kind_with(executable: &str, title: &str, own: &[AppStyleApp]) -> AppKind {
    let name = normalize_app_name(executable);
    let name = name.as_str();
    let browser = BROWSERS.contains(&name);
    let parts = if browser {
        title_parts(title)
    } else {
        Vec::new()
    };
    if let Some(app) = own
        .iter()
        .find(|app| app.name == name || names_site(&parts, &app.name))
    {
        return app.kind.into();
    }
    if PERSONAL_APPS.contains(&name) {
        AppKind::Personal
    } else if WORK_APPS.contains(&name) {
        AppKind::Work
    } else if EMAIL_APPS.contains(&name) {
        AppKind::Email
    } else if browser {
        site_kind(&parts)
    } else {
        AppKind::Other
    }
}

/// The parts of a browser tab title ("Inbox - Gmail", "(3) WhatsApp",
/// "general - Team - Slack"), lowercase, without an unread count; the last
/// part names the browser and is dropped.
fn title_parts(title: &str) -> Vec<String> {
    let lower = title
        .to_lowercase()
        .replace(" | ", " - ")
        .replace(" — ", " - ");
    let mut parts: Vec<&str> = lower.split(" - ").map(str::trim).collect();
    if parts.len() > 1 {
        parts.pop();
    }
    parts
        .into_iter()
        .map(|part| match part.strip_prefix('(') {
            // Drop an unread count such as "(3) ".
            Some(rest) => rest
                .split_once(") ")
                .map(|(_, after)| after)
                .unwrap_or(part),
            None => part,
        })
        .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// Whether a title part is the site or starts with it as a whole word.
fn names_site(parts: &[String], site: &str) -> bool {
    !site.is_empty()
        && parts.iter().any(|part| {
            part == site
                || part
                    .strip_prefix(site)
                    .is_some_and(|rest| rest.starts_with(' '))
        })
}

/// A browser tab's kind from the parts of its title.
fn site_kind(parts: &[String]) -> AppKind {
    let starts = |sites: &[&str]| sites.iter().any(|site| names_site(parts, site));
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
pub fn keeps_capital(word: &str, keep: &[String]) -> bool {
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
pub fn without_final_period(text: &str) -> String {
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

/// Words the user taught the app (Custom Words and replacement targets),
/// which keep their capital wherever they stand.
pub fn taught_names(settings: &crate::settings::AppSettings) -> Vec<String> {
    settings
        .custom_words
        .iter()
        .map(String::as_str)
        .chain(
            settings
                .word_replacements
                .iter()
                .map(|rule| rule.to.as_str()),
        )
        .flat_map(str::split_whitespace)
        .map(str::to_string)
        .collect()
}

/// Applies a style to finished dictation text. `keep` lists words that keep
/// their capital at a sentence start (Custom Words and replacement targets).
pub fn apply_style(text: &str, style: DictationStyle, keep: &[String]) -> String {
    match style {
        DictationStyle::Formal => text.to_string(),
        DictationStyle::Casual => without_final_period(text),
        DictationStyle::VeryCasual => without_final_period(&lowercase_sentence_starts(text, keep)),
        DictationStyle::Excited => {
            let dropped = without_final_period(text);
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
    app_of(crate::target_window::TargetWindow::front()?)
}

#[cfg(not(target_os = "windows"))]
pub fn app_of(_window: crate::target_window::TargetWindow) -> Option<(String, String)> {
    None
}

/// The executable path and title of `window`; nothing for this app's own.
#[cfg(target_os = "windows")]
pub fn app_of(window: crate::target_window::TargetWindow) -> Option<(String, String)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

    let pid = window.process();
    if pid == std::process::id() {
        return None;
    }
    unsafe {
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
        let length = GetWindowTextW(window.handle(), &mut title).max(0) as usize;
        Some((executable, String::from_utf16_lossy(&title[..length])))
    }
}

/// The executable name and window title of the app in front, on macOS. The
/// title comes from Accessibility (which pasting already needs) and gets the
/// app's name appended, as Windows browsers show it, so tab titles parse the
/// same way; without that permission it is empty.
#[cfg(target_os = "macos")]
pub fn foreground_app() -> Option<(String, String)> {
    use objc2_app_kit::NSWorkspace;

    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = app.processIdentifier();
    if pid <= 0 || pid as u32 == std::process::id() {
        return None;
    }
    let executable = app
        .executableURL()
        .and_then(|url| url.lastPathComponent())
        .or_else(|| app.localizedName())?
        .to_string();
    let title = match macos_window_title(pid) {
        Some(title) if !title.trim().is_empty() => format!("{title} - {executable}"),
        _ => String::new(),
    };
    Some((executable, title))
}

/// The focused window's title through the Accessibility API.
#[cfg(target_os = "macos")]
fn macos_window_title(pid: libc::pid_t) -> Option<String> {
    use objc2::rc::Retained;
    use objc2_foundation::NSString;
    use std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXUIElementCreateApplication(pid: libc::pid_t) -> *const c_void;
        fn AXUIElementCopyAttributeValue(
            element: *const c_void,
            attribute: *const c_void,
            value: *mut *const c_void,
        ) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFGetTypeID(cf: *const c_void) -> usize;
        fn CFStringGetTypeID() -> usize;
    }

    let focused_window = NSString::from_str("AXFocusedWindow");
    let title_attribute = NSString::from_str("AXTitle");
    // SAFETY: NSString is toll-free bridged to CFString; every value copied
    // out ("Copy" rule) or created is released once, and the title is read
    // as a string only after its type is checked.
    unsafe {
        let element = AXUIElementCreateApplication(pid);
        if element.is_null() {
            return None;
        }
        let mut window = std::ptr::null();
        let found = AXUIElementCopyAttributeValue(
            element,
            Retained::as_ptr(&focused_window).cast(),
            &mut window,
        );
        CFRelease(element);
        if found != 0 || window.is_null() {
            return None;
        }
        let mut title = std::ptr::null();
        let named = AXUIElementCopyAttributeValue(
            window,
            Retained::as_ptr(&title_attribute).cast(),
            &mut title,
        );
        CFRelease(window);
        if named != 0 || title.is_null() {
            return None;
        }
        let text = (CFGetTypeID(title) == CFStringGetTypeID())
            .then(|| (*title.cast::<NSString>()).to_string());
        CFRelease(title);
        text
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn foreground_app() -> Option<(String, String)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_apps_are_sorted_by_their_executable_names() {
        let kind = |exe: &str, title: &str| app_kind(exe, title);
        assert_eq!(kind("Microsoft Outlook", ""), AppKind::Email);
        assert_eq!(kind("Mail", ""), AppKind::Email);
        assert_eq!(kind("MSTeams", ""), AppKind::Work);
        assert_eq!(kind("zoom.us", ""), AppKind::Work);
        assert_eq!(kind("Messages", ""), AppKind::Personal);
        assert_eq!(
            kind(
                "Google Chrome",
                "Inbox (3) - someone - Gmail - Google Chrome"
            ),
            AppKind::Email
        );
        assert_eq!(kind("Safari", "WhatsApp - Safari"), AppKind::Personal);
        assert_eq!(kind("Safari", ""), AppKind::Other);
    }

    #[test]
    fn a_program_from_history_reports_its_kind() {
        let own = clean_own_apps(vec![AppStyleApp {
            name: "Notion".to_string(),
            kind: StyleKind::Work,
        }]);
        assert_eq!(program_kind("Slack", &[]), (AppKind::Work, false));
        assert_eq!(program_kind("Notion", &own), (AppKind::Work, false));
        assert_eq!(program_kind("Notion", &[]), (AppKind::Other, false));
        assert_eq!(program_kind("chrome", &own), (AppKind::Other, true));
        assert_eq!(StyleKind::from(AppKind::Email), StyleKind::Email);
    }

    #[test]
    fn history_shows_the_program_name() {
        assert_eq!(
            app_display_name(r"C:\Program Files\Slack\Slack.exe").as_deref(),
            Some("Slack")
        );
        assert_eq!(
            app_display_name("C:/Office/WINWORD.EXE").as_deref(),
            Some("WINWORD")
        );
        assert_eq!(app_display_name("code").as_deref(), Some("code"));
        assert_eq!(app_display_name(r"C:\Tools\.exe"), None);
        assert_eq!(app_display_name("  "), None);
    }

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
    fn own_assignments_come_first_and_are_cleaned() {
        let own = clean_own_apps(vec![
            AppStyleApp {
                name: r"C:\Program Files\Notion\Notion.EXE".into(),
                kind: StyleKind::Work,
            },
            AppStyleApp {
                name: "  Google   Docs ".into(),
                kind: StyleKind::Email,
            },
            AppStyleApp {
                name: "slack".into(),
                kind: StyleKind::Personal,
            },
            AppStyleApp {
                name: "notion".into(),
                kind: StyleKind::Personal,
            },
            AppStyleApp {
                name: " .exe ".into(),
                kind: StyleKind::Work,
            },
        ]);
        let names: Vec<&str> = own.iter().map(|app| app.name.as_str()).collect();
        // ".exe" alone is no name, and the second "notion" is dropped.
        assert_eq!(names, ["notion", "google docs", "slack"]);
        let kind = |exe: &str, title: &str| app_kind_with(exe, title, &own);
        assert_eq!(kind("Notion.exe", "Roadmap"), AppKind::Work);
        assert_eq!(kind("slack.exe", "general - Slack"), AppKind::Personal);
        assert_eq!(
            kind("chrome.exe", "Plan - Google Docs - Google Chrome"),
            AppKind::Email
        );
        // A site name never matches outside a browser, and built-ins still work.
        assert_eq!(kind("docs.exe", "google docs"), AppKind::Other);
        assert_eq!(kind("OUTLOOK.EXE", ""), AppKind::Email);
        assert_eq!(normalize_app_name(&"x".repeat(80)).len(), MAX_APP_NAME);
        let many = (0..60)
            .map(|i| AppStyleApp {
                name: format!("app{i}"),
                kind: StyleKind::Other,
            })
            .collect();
        assert_eq!(clean_own_apps(many).len(), MAX_OWN_APPS);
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
