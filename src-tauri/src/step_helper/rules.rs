//! What the step-by-step helper may do, what it asks about first and what it
//! never touches. Fixed rules on names and roles, so a wrong idea of the model
//! or a trick on the screen cannot get around them. When in doubt they ask.
//!
//! The rules are in `architecture.md`; change them there first.

/// What a control is, as far as the rules care.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button,
    Link,
    MenuItem,
    Tab,
    /// In a list, a tree or a table.
    Item,
    /// A check box or a switch.
    Check,
    Radio,
    /// A drop-down list.
    List,
    /// And the numbers it goes from and to.
    Slider {
        low: i32,
        high: i32,
    },
    TextBox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub role: Role,
    pub name: String,
    /// The text of a box, the option a list shows or where a slider is.
    pub value: String,
    /// Of a list, when the app tells them.
    pub options: Vec<String>,
    /// Of a check box or a radio button.
    pub on: bool,
    /// A text box that takes a number only.
    pub number: bool,
}

/// The window the helper works in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// The program's file name without ".exe".
    pub program: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Presses or picks the control itself; a check box changes.
    Press,
    /// Picks this option of a list.
    Pick(String),
    /// Puts this text into a box.
    Write(String),
    /// Moves a slider there.
    Slide(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Go,
    Ask,
    Never,
}

/// Terminals, Windows' own tools, password managers and what shows another
/// computer.
const NEVER_PROGRAMS: &[&str] = &[
    "alacritty",
    "bash",
    "cmd",
    "conhost",
    "git-bash",
    "hyper",
    "kitty",
    "mintty",
    "openconsole",
    "powershell",
    "powershell_ise",
    "putty",
    "pwsh",
    "tabby",
    "ubuntu",
    "warp",
    "wezterm-gui",
    "windowsterminal",
    "wsl",
    "wt",
    "mmc",
    "msconfig",
    "perfmon",
    "procexp",
    "procexp64",
    "regedit",
    "taskmgr",
    "consent",
    "credentialuibroker",
    "lockapp",
    "logonui",
    "1password",
    "bitwarden",
    "dashlane",
    "enpass",
    "keepass",
    "keepassxc",
    "lastpass",
    "nordpass",
    "protonpass",
    "mstsc",
    "vmconnect",
];

/// In a window's title: it is a sign-in, a payment or one of the tools above.
const NEVER_TITLES: &[&str] = &[
    "checkout",
    "command prompt",
    "devtools",
    "log in",
    "login",
    "password",
    "passwords",
    "payment",
    "powershell",
    "registry editor",
    "sign in",
    "sign up",
    "user account control",
    "windows security",
];

/// On a button, a link or a choice: it signs in, pays or gives more rights.
const NEVER_PRESS: &[&str] = &[
    "administrator",
    "authenticate",
    "authorize",
    "buy now",
    "check out",
    "checkout",
    "continue with",
    "create account",
    "create an account",
    "donate",
    "log in",
    "log on",
    "login",
    "pay",
    "payment",
    "place order",
    "place your order",
    "purchase",
    "register",
    "send money",
    "sign in",
    "sign on",
    "sign up",
    "signin",
    "signup",
    "transfer",
];

/// A box for one of these means the whole window is off limits.
const SECRETS: &[&str] = &[
    "account number",
    "api key",
    "card number",
    "credit card",
    "cvc",
    "cvv",
    "debit card",
    "expiration date",
    "expiry date",
    "iban",
    "one time code",
    "otp",
    "passcode",
    "passphrase",
    "passport",
    "password",
    "pin",
    "recovery code",
    "recovery key",
    "routing number",
    "secret key",
    "security code",
    "social security",
    "sort code",
    "ssn",
    "verification code",
];

/// Boxes that run what is typed into them.
const RUNS_TEXT: &[&str] = &[
    "command line",
    "command prompt",
    "console",
    "shell",
    "terminal",
];

/// A name with one of these always asks, whatever the control is.
const RISKY: &[&str] = &[
    "accept",
    "agree",
    "allow",
    "apply",
    "approve",
    "archive",
    "basket",
    "bin",
    "block",
    "book",
    "buy",
    "call",
    "cancel",
    "cart",
    "clear",
    "close",
    "confirm",
    "consent",
    "delete",
    "deploy",
    "disable",
    "discard",
    "download",
    "empty",
    "enable",
    "end",
    "erase",
    "execute",
    "exit",
    "format",
    "grant",
    "install",
    "invite",
    "join",
    "leave",
    "log",
    "merge",
    "move",
    "order",
    "overwrite",
    "permanently",
    "permission",
    "permissions",
    "post",
    "publish",
    "purge",
    "push",
    "quit",
    "remove",
    "rename",
    "replace",
    "report",
    "reserve",
    "reset",
    "restart",
    "restore",
    "run",
    "save",
    "send",
    "share",
    "shut",
    "sign",
    "submit",
    "subscribe",
    "terms",
    "transfer",
    "trash",
    "trust",
    "uninstall",
    "unsubscribe",
    "update",
    "upgrade",
    "upload",
    "wipe",
];

/// A button that starts with one of these opens or shows something.
const HARMLESS_STARTS: &[&str] = &[
    "collapse", "expand", "find", "new", "previous", "search", "show", "view", "zoom",
];

/// Harmless as the whole name.
const HARMLESS: &[&str] = &[
    "back",
    "bold",
    "day",
    "filter",
    "filters",
    "forward",
    "go back",
    "help",
    "home",
    "italic",
    "menu",
    "month",
    "more",
    "more options",
    "next day",
    "next month",
    "next page",
    "next result",
    "next week",
    "next year",
    "refresh",
    "reload",
    "sort",
    "sort by",
    "today",
    "underline",
    "week",
    "year",
    // A calculator's keys.
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "plus",
    "minus",
    "multiply by",
    "divide by",
    "equals",
    "decimal separator",
];

/// In a title, it is a window for settings.
const SETTINGS: &[&str] = &[
    "configuration",
    "control panel",
    "options",
    "preferences",
    "properties",
    "settings",
];
const SETTINGS_PROGRAMS: &[&str] = &["control", "systemsettings"];

/// Lowercase words only: "Save &As…\tCtrl+S" is "save as".
pub fn plain(name: &str) -> String {
    let name = name.split('\t').next().unwrap_or_default();
    let name = name.replace(['&', '\'', '’'], "").to_lowercase();
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

/// The same words, however they are written.
pub fn same_words(one: &str, other: &str) -> bool {
    plain(one) == plain(other)
}

/// Whether one of `phrases` is in `name`, as whole words.
fn has(name: &str, phrases: &[&str]) -> bool {
    let name = format!(" {name} ");
    phrases
        .iter()
        .any(|phrase| name.contains(&format!(" {phrase} ")))
}

/// Whether the helper has to stay out of this window. Judged before anything
/// in it reaches the model.
pub fn off_limits(place: &Place, controls: &[Control]) -> bool {
    let program = place.program.to_lowercase();
    let title = plain(&place.title);
    NEVER_PROGRAMS.contains(&program.as_str())
        // Windows' Run dialog.
        || (program == "explorer" && title == "run")
        || has(&title, NEVER_TITLES)
        || controls
            .iter()
            .any(|control| control.role == Role::TextBox && has(&plain(&control.name), SECRETS))
}

/// `own_text`: what a box holds was written there by the helper.
pub fn judge(place: &Place, control: &Control, act: &Act, own_text: bool) -> Verdict {
    let name = plain(&control.name);
    let in_settings = SETTINGS_PROGRAMS.contains(&place.program.to_lowercase().as_str())
        || has(&plain(&place.title), SETTINGS);
    if control.role == Role::TextBox {
        if has(&name, SECRETS) || has(&name, RUNS_TEXT) {
            return Verdict::Never;
        }
        let writes_over = !control.value.trim().is_empty() && !own_text;
        return if name.is_empty() || writes_over || in_settings {
            Verdict::Ask
        } else {
            Verdict::Go
        };
    }
    let option = match act {
        Act::Pick(option) => plain(option),
        _ => String::new(),
    };
    if control.role != Role::Item && (has(&name, NEVER_PRESS) || has(&option, NEVER_PRESS)) {
        return Verdict::Never;
    }
    if name.is_empty() || has(&name, RISKY) || has(&option, RISKY) {
        return Verdict::Ask;
    }
    let goes = match control.role {
        Role::Button | Role::Link | Role::MenuItem => {
            let first = name.split(' ').next().unwrap_or_default();
            HARMLESS.contains(&name.as_str()) || HARMLESS_STARTS.contains(&first)
        }
        Role::Tab => true,
        // Picking one can already be the change.
        Role::Item | Role::Check | Role::Radio | Role::List | Role::Slider { .. } => !in_settings,
        Role::TextBox => false,
    };
    if goes {
        Verdict::Go
    } else {
        Verdict::Ask
    }
}

/// Whether `text` is some of the user's words, next to each other and in the
/// order they said them.
pub fn was_said(text: &str, request: &str) -> bool {
    let (text, request) = (plain(text), plain(request));
    !text.is_empty() && format!(" {request} ").contains(&format!(" {text} "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(role: Role, name: &str) -> Control {
        Control {
            role,
            name: name.into(),
            value: String::new(),
            options: Vec::new(),
            on: false,
            number: false,
        }
    }

    fn place(program: &str, title: &str) -> Place {
        Place {
            program: program.into(),
            title: title.into(),
        }
    }

    fn press(role: Role, name: &str) -> Verdict {
        judge(
            &place("calendar", "Calendar"),
            &control(role, name),
            &Act::Press,
            false,
        )
    }

    #[test]
    fn only_buttons_known_as_harmless_are_pressed_without_asking() {
        for name in [
            "New event",
            "Search",
            "Show more",
            "Back",
            "More options",
            "Next month",
        ] {
            assert_eq!(press(Role::Button, name), Verdict::Go, "{name}");
        }
        for name in [
            // It sends, deletes, buys, submits or changes something.
            "Send",
            "Delete",
            "Empty mailbox",
            "Add to basket",
            "Submit",
            "Save",
            "&Save\tCtrl+S",
            "Accept all",
            "Unsubscribe",
            "Reset",
            "Turn off",
            // It might.
            "OK",
            "Yes",
            "Next",
            "Done",
            "Continue",
            "Go",
            "Finish",
            "Open",
            "Follow",
            // Harmless words do not hide a risky one.
            "New folder and delete the old one",
            "Show and accept the terms",
            "Search and replace",
            // Nobody can tell.
            "",
            "…",
            "\u{e74d}",
        ] {
            for role in [Role::Button, Role::Link, Role::MenuItem] {
                assert_eq!(press(role, name), Verdict::Ask, "{name}");
            }
        }
    }

    #[test]
    fn it_never_signs_in_or_pays() {
        for name in [
            "Sign in",
            "Log in",
            "Pay",
            "Pay now",
            "Place your order",
            "Buy now",
            "Checkout",
            "Continue with Google",
            "Run as administrator",
            "Transfer",
        ] {
            assert_eq!(press(Role::Button, name), Verdict::Never, "{name}");
        }
        // A message about it can still be opened.
        assert_eq!(press(Role::Item, "Payment received"), Verdict::Go);
    }

    #[test]
    fn forms_are_filled_in_and_text_is_not_overwritten_without_asking() {
        let calendar = place("calendar", "New event");
        let write = Act::Write("Lunch".into());
        let mut title = control(Role::TextBox, "Title");
        assert_eq!(judge(&calendar, &title, &write, false), Verdict::Go);
        title.value = "Dentist".into();
        assert_eq!(judge(&calendar, &title, &write, false), Verdict::Ask);
        assert_eq!(judge(&calendar, &title, &write, true), Verdict::Go);
        assert_eq!(
            judge(&calendar, &control(Role::TextBox, ""), &write, false),
            Verdict::Ask
        );
        assert_eq!(press(Role::Check, "All day"), Verdict::Go);
        assert_eq!(press(Role::Check, "I agree to the terms"), Verdict::Ask);
        let repeat = control(Role::List, "Repeat");
        let pick = |option: &str| judge(&calendar, &repeat, &Act::Pick(option.into()), false);
        assert_eq!(pick("Every week"), Verdict::Go);
        assert_eq!(pick("Delete after a week"), Verdict::Ask);
        for name in ["Terminal input", "Password", "Card number"] {
            assert_eq!(
                judge(&calendar, &control(Role::TextBox, name), &write, false),
                Verdict::Never
            );
        }
    }

    #[test]
    fn settings_are_only_changed_after_a_yes() {
        for place in [
            place("SystemSettings", "Display"),
            place("app", "App settings"),
        ] {
            for role in [
                Role::Check,
                Role::Radio,
                Role::List,
                Role::Item,
                Role::TextBox,
            ] {
                let control = control(role, "Dark mode");
                assert_eq!(judge(&place, &control, &Act::Press, false), Verdict::Ask);
            }
            let tab = control(Role::Tab, "Display");
            assert_eq!(judge(&place, &tab, &Act::Press, false), Verdict::Go);
        }
    }

    #[test]
    fn some_windows_are_off_limits() {
        for (program, title) in [
            ("WindowsTerminal", "Home"),
            ("cmd", ""),
            ("regedit", "Registry"),
            ("KeePassXC", "Vault"),
            ("explorer", "Run"),
            ("chrome", "Sign in - Example"),
            ("msedge", "Checkout | Example shop"),
        ] {
            assert!(off_limits(&place(program, title), &[]), "{program} {title}");
        }
        let shop = place("chrome", "Example shop");
        assert!(!off_limits(&shop, &[control(Role::TextBox, "Search")]));
        assert!(off_limits(&shop, &[control(Role::TextBox, "Card number")]));
        assert!(!off_limits(&place("explorer", "Documents"), &[]));
    }

    #[test]
    fn only_words_the_user_said_are_typed() {
        let request = "Add lunch with Sam on Friday at noon, please";
        for text in [
            "lunch with Sam",
            "Friday at noon",
            "Lunch with Sam",
            "noon.",
        ] {
            assert!(was_said(text, request), "{text}");
        }
        for text in [
            "Title",
            "Sam lunch",
            "Friday, 12:00 PM",
            "unch with",
            "",
            "…",
        ] {
            assert!(!was_said(text, request), "{text}");
        }
    }
}
