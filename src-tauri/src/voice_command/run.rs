//! Does what a command says, and says how it went.

use super::apps::App;
use super::files::{self, File};
use super::media::{Control, Outcome};
use super::names::{find, Found};
use super::parse::{parse, Command};
use super::timers::Cancelled;
use super::volume::{Change, Level};
use serde::Serialize;
use std::time::Duration;

/// The line the bar shows afterwards.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Report {
    Volume {
        percent: u8,
    },
    Muted,
    Unmuted {
        percent: u8,
    },
    VolumeFailed,
    Playing,
    Paused,
    Next,
    Previous,
    NothingPlaying,
    CannotSkip,
    NoAnswer,
    /// Asked to start; how that went follows.
    Opening {
        name: String,
    },
    /// Its window is there.
    Opened {
        name: String,
    },
    /// Started, but no window came in time.
    Started {
        name: String,
    },
    NotOpened {
        name: String,
    },
    InFront {
        name: String,
    },
    /// Windows kept another window in front.
    StaysBehind {
        name: String,
    },
    NotRunning {
        name: String,
    },
    NoApp {
        name: String,
    },
    /// "Open" with a name that no app and no file has.
    NothingCalled {
        name: String,
    },
    NoFile {
        name: String,
    },
    /// Handed to its program, which shows it when it can.
    OpeningFile {
        name: String,
    },
    /// Of a kind that is never opened by voice.
    ShownInFolder {
        name: String,
    },
    /// Which file is not clear, and the user picks it.
    ChooseFile {
        name: String,
        files: Vec<File>,
    },
    /// Several fit, and the user picks one.
    Choose {
        name: String,
        apps: Vec<App>,
        #[serde(skip)]
        only_switch: bool,
    },
    TimerSet {
        length_ms: u64,
    },
    TooManyTimers,
    /// Of the next to end.
    TimeLeft {
        left_ms: u64,
        count: usize,
    },
    TimerCancelled {
        length_ms: u64,
    },
    TimersCancelled {
        count: usize,
    },
    TimerStopped,
    /// None runs, or none of this length.
    NoTimer {
        length_ms: Option<u64>,
    },
    /// The Commands page opened, so the bar shows nothing.
    PageOpened,
    /// Nothing was done.
    NotUnderstood {
        heard: String,
    },
}

/// What a command can do to the computer; tests use a stand-in.
pub trait Computer {
    fn volume(&self, change: Change) -> Result<Level, String>;
    fn media(&self, control: Control) -> Outcome;
    fn open_commands_page(&self);
    fn apps(&self) -> Vec<App>;
    fn has_window(&self, app: &App) -> bool;
    fn bring_front(&self, app: &App) -> bool;
    /// Starts the app without waiting for it.
    fn start(&self, app: &App);
    /// The files in the user's folders, the last changed first.
    fn files(&self) -> Vec<File>;
    /// False when Windows could not open it.
    fn open_file(&self, file: &File) -> bool;
    fn show_in_folder(&self, file: &File) -> bool;
    /// False when too many are running already.
    fn start_timer(&self, length: Duration) -> bool;
    /// What is left of the next to end, and how many run.
    fn time_left(&self) -> Option<(Duration, usize)>;
    fn cancel_timer(&self, length: Option<Duration>) -> Cancelled;
    /// How many there were.
    fn cancel_all_timers(&self) -> usize;
    /// False when no timer rings.
    fn stop_ringing(&self) -> bool;
}

/// Does what `heard` asks for, or nothing. Can take seconds, so never call it
/// on the main thread.
pub fn run(heard: &str, computer: &impl Computer) -> Report {
    use Command::*;
    let report = match parse(heard) {
        Some(SetVolume(percent)) => change_volume(computer, Change::To(percent)),
        Some(ChangeVolume(points)) => change_volume(computer, Change::By(points)),
        Some(Mute) => change_volume(computer, Change::Mute),
        Some(Unmute) => change_volume(computer, Change::Unmute),
        Some(Play) => play(computer, Control::Play),
        Some(Pause) => play(computer, Control::Pause),
        Some(NextTrack) => play(computer, Control::Next),
        Some(PreviousTrack) => play(computer, Control::Previous),
        Some(WhatCanISay) => {
            computer.open_commands_page();
            Report::PageOpened
        }
        Some(Open(name)) => match find_app(&name, computer, false) {
            Report::NoApp { name } => find_file(name, computer, false),
            report => report,
        },
        Some(FindFile(name)) => find_file(name, computer, true),
        Some(SwitchTo(name)) => find_app(&name, computer, true),
        Some(StartTimer(length)) if computer.start_timer(length) => Report::TimerSet {
            length_ms: millis(length),
        },
        Some(StartTimer(_)) => Report::TooManyTimers,
        Some(TimeLeft) => match computer.time_left() {
            Some((left, count)) => Report::TimeLeft {
                left_ms: millis(left),
                count,
            },
            None => Report::NoTimer { length_ms: None },
        },
        Some(Stop | CancelTimer(None)) if computer.stop_ringing() => Report::TimerStopped,
        Some(CancelTimer(length)) => cancel_timer(length, computer),
        Some(CancelAllTimers) => match computer.cancel_all_timers() {
            0 => Report::NoTimer { length_ms: None },
            count => Report::TimersCancelled { count },
        },
        Some(Stop) | None => Report::NotUnderstood {
            heard: heard.trim().to_string(),
        },
    };
    // Never the words themselves.
    log::info!("Spoken command: {}", report.kind());
    report
}

fn millis(length: Duration) -> u64 {
    u64::try_from(length.as_millis()).unwrap_or(u64::MAX)
}

fn cancel_timer(length: Option<Duration>, computer: &impl Computer) -> Report {
    match computer.cancel_timer(length) {
        Cancelled::One(timer) => Report::TimerCancelled {
            length_ms: millis(timer.length()),
        },
        Cancelled::Unclear => {
            // The page lists them, each with its own button.
            computer.open_commands_page();
            Report::PageOpened
        }
        Cancelled::Nothing => Report::NoTimer {
            length_ms: length.map(millis),
        },
    }
}

fn find_app(spoken: &str, computer: &impl Computer, only_switch: bool) -> Report {
    let apps = computer.apps();
    let names: Vec<String> = apps.iter().map(|app| app.name.clone()).collect();
    let mut fitting: Vec<App> = match find(spoken, &names) {
        Found::One(index) => vec![apps[index].clone()],
        Found::Several(places) => places.iter().map(|place| apps[*place].clone()).collect(),
        Found::Nothing => {
            return Report::NoApp {
                name: spoken.to_string(),
            }
        }
    };
    if only_switch && fitting.len() > 1 {
        fitting.retain(|app| computer.has_window(app));
    }
    match fitting.as_slice() {
        [] => Report::NotRunning {
            name: spoken.to_string(),
        },
        [app] => open_app(app, computer, only_switch),
        _ => Report::Choose {
            name: spoken.to_string(),
            apps: fitting,
            only_switch,
        },
    }
}

/// `a_file` when the words asked for one; else the name alone must say so.
fn find_file(name: String, computer: &impl Computer, a_file: bool) -> Report {
    let files::Fitting { files, clear } = files::fitting(&name, &computer.files());
    match files.as_slice() {
        [] if a_file => Report::NoFile { name },
        [] => Report::NothingCalled { name },
        [file] if a_file || clear => open_file(file, computer),
        _ => Report::ChooseFile { name, files },
    }
}

/// Opens a document, picture, sound or video. Any other file, such as a
/// program or a script, is only shown where it is.
pub fn open_file(file: &File, computer: &impl Computer) -> Report {
    let name = file.name.clone();
    if file.opens() {
        if computer.open_file(file) {
            return Report::OpeningFile { name };
        }
    } else if computer.show_in_folder(file) {
        return Report::ShownInFolder { name };
    }
    Report::NotOpened { name }
}

/// Brings the app's window forward, or starts the app when it has none.
pub fn open_app(app: &App, computer: &impl Computer, only_switch: bool) -> Report {
    let name = app.name.clone();
    if computer.has_window(app) {
        if computer.bring_front(app) {
            Report::InFront { name }
        } else {
            Report::StaysBehind { name }
        }
    } else if only_switch {
        Report::NotRunning { name }
    } else {
        computer.start(app);
        Report::Opening { name }
    }
}

impl Report {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Volume { .. } => "volume changed",
            Self::Muted => "muted",
            Self::Unmuted { .. } => "unmuted",
            Self::VolumeFailed => "volume could not be changed",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Next => "next track",
            Self::Previous => "previous track",
            Self::NothingPlaying => "nothing is playing",
            Self::CannotSkip => "the player cannot skip",
            Self::NoAnswer => "the player did not answer",
            Self::Opening { .. } => "opening an app",
            Self::Opened { .. } => "app opened",
            Self::Started { .. } => "app started without a window",
            Self::NotOpened { .. } => "could not be opened",
            Self::InFront { .. } => "app brought forward",
            Self::StaysBehind { .. } => "app stays behind",
            Self::NotRunning { .. } => "app is not running",
            Self::NoApp { .. } => "no such app",
            Self::Choose { .. } => "several apps fit",
            Self::NothingCalled { .. } => "no such app or file",
            Self::NoFile { .. } => "no such file",
            Self::OpeningFile { .. } => "opening a file",
            Self::ShownInFolder { .. } => "file shown in its folder",
            Self::ChooseFile { .. } => "asking which file",
            Self::TimerSet { .. } => "timer set",
            Self::TooManyTimers => "too many timers",
            Self::TimeLeft { .. } => "time left",
            Self::TimerCancelled { .. } => "timer cancelled",
            Self::TimersCancelled { .. } => "timers cancelled",
            Self::TimerStopped => "timer stopped",
            Self::NoTimer { .. } => "no such timer",
            Self::PageOpened => "commands page opened",
            Self::NotUnderstood { .. } => "not understood",
        }
    }
}

fn change_volume(computer: &impl Computer, change: Change) -> Report {
    match computer.volume(change) {
        Ok(Level { muted: true, .. }) => Report::Muted,
        Ok(Level { percent, .. }) if change == Change::Unmute => Report::Unmuted { percent },
        Ok(Level { percent, .. }) => Report::Volume { percent },
        Err(error) => {
            log::warn!("The volume could not be changed: {error}");
            Report::VolumeFailed
        }
    }
}

fn play(computer: &impl Computer, control: Control) -> Report {
    match (computer.media(control), control) {
        (Outcome::Done, Control::Play) => Report::Playing,
        (Outcome::Done, Control::Pause) => Report::Paused,
        (Outcome::Done, Control::Next) => Report::Next,
        (Outcome::Done, Control::Previous) => Report::Previous,
        (Outcome::NothingPlaying, _) => Report::NothingPlaying,
        (Outcome::CannotSkip, _) => Report::CannotSkip,
        (Outcome::NoAnswer, _) => Report::NoAnswer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice_command::files::tests::file;
    use crate::voice_command::timers::Timers;
    use std::cell::{Cell, RefCell};

    /// Notes what it was asked to do.
    struct StandIn {
        asked: RefCell<Vec<String>>,
        level: Result<Level, String>,
        player: Outcome,
        /// The apps with a window.
        open: Vec<&'static str>,
        comes_front: bool,
        files: Vec<&'static str>,
        timers: RefCell<Timers>,
        rings: Cell<bool>,
    }

    fn app(name: &str) -> App {
        App {
            name: name.to_string(),
            id: name.to_string(),
            program: None,
        }
    }

    impl Default for StandIn {
        fn default() -> Self {
            Self {
                asked: RefCell::default(),
                level: Ok(Level {
                    percent: 30,
                    muted: false,
                }),
                player: Outcome::Done,
                open: vec![],
                comes_front: true,
                files: vec![
                    "Excel tips.pdf",
                    "Resume.pdf",
                    "Setup.exe",
                    "Window sizes.txt",
                ],
                timers: RefCell::default(),
                rings: Cell::new(false),
            }
        }
    }

    impl StandIn {
        fn hears(&self, words: &str) -> (Report, Vec<String>) {
            let report = run(words, self);
            (report, self.asked.take())
        }
    }

    impl Computer for StandIn {
        fn volume(&self, change: Change) -> Result<Level, String> {
            self.asked.borrow_mut().push(format!("{change:?}"));
            self.level.clone()
        }
        fn media(&self, control: Control) -> Outcome {
            self.asked.borrow_mut().push(format!("{control:?}"));
            self.player
        }
        fn open_commands_page(&self) {
            self.asked.borrow_mut().push("page".to_string());
        }
        fn apps(&self) -> Vec<App> {
            [
                "Excel",
                "Outlook (classic)",
                "Outlook (new)",
                "Google Chrome",
            ]
            .map(app)
            .to_vec()
        }
        fn has_window(&self, app: &App) -> bool {
            self.open.contains(&app.name.as_str())
        }
        fn bring_front(&self, app: &App) -> bool {
            self.asked.borrow_mut().push(format!("front {}", app.name));
            self.comes_front
        }
        fn start(&self, app: &App) {
            self.asked.borrow_mut().push(format!("start {}", app.name));
        }
        fn files(&self) -> Vec<File> {
            self.files.iter().map(|name| file(name)).collect()
        }
        fn open_file(&self, file: &File) -> bool {
            self.asked.borrow_mut().push(format!("open {}", file.name));
            true
        }
        fn show_in_folder(&self, file: &File) -> bool {
            self.asked.borrow_mut().push(format!("show {}", file.name));
            true
        }
        fn start_timer(&self, length: Duration) -> bool {
            self.timers.borrow_mut().start(length, 0).is_some()
        }
        fn time_left(&self) -> Option<(Duration, usize)> {
            let timers = self.timers.borrow();
            let next = timers.running().first()?;
            Some((next.left(18_000), timers.running().len()))
        }
        fn cancel_timer(&self, length: Option<Duration>) -> Cancelled {
            self.timers.borrow_mut().cancel(length)
        }
        fn cancel_all_timers(&self) -> usize {
            self.timers.borrow_mut().cancel_all()
        }
        fn stop_ringing(&self) -> bool {
            self.rings.take()
        }
    }

    #[test]
    fn a_command_does_one_thing_and_says_so() {
        let computer = StandIn::default();
        for (words, asked, report) in [
            ("Volume 30.", "To(30)", Report::Volume { percent: 30 }),
            ("Turn it up", "By(10)", Report::Volume { percent: 30 }),
            ("Unmute", "Unmute", Report::Unmuted { percent: 30 }),
            ("Pause the music.", "Pause", Report::Paused),
            ("Play", "Play", Report::Playing),
            ("Next song", "Next", Report::Next),
            ("Previous track", "Previous", Report::Previous),
            ("What can I say?", "page", Report::PageOpened),
        ] {
            let heard = computer.hears(words);
            assert_eq!(heard, (report, vec![asked.to_string()]), "{words}");
        }
    }

    #[test]
    fn anything_else_does_nothing_and_shows_what_was_heard() {
        let computer = StandIn::default();
        for words in ["the volume was low", "fetch the door", "send it"] {
            let report = Report::NotUnderstood {
                heard: words.to_string(),
            };
            assert_eq!(computer.hears(&format!(" {words} ")), (report, vec![]));
        }
    }

    #[test]
    fn an_app_is_started_or_brought_forward() {
        let named = |name: &str| name.to_string();
        let computer = StandIn {
            open: vec!["Google Chrome", "Outlook (new)"],
            ..StandIn::default()
        };
        for (words, asked, report) in [
            (
                "Open Excel.",
                vec!["start Excel"],
                Report::Opening {
                    name: named("Excel"),
                },
            ),
            (
                "Open Chrome",
                vec!["front Google Chrome"],
                Report::InFront {
                    name: named("Google Chrome"),
                },
            ),
            // Only one of the two is running.
            (
                "Switch to Outlook",
                vec!["front Outlook (new)"],
                Report::InFront {
                    name: named("Outlook (new)"),
                },
            ),
            (
                "Switch to Excel",
                vec![],
                Report::NotRunning {
                    name: named("Excel"),
                },
            ),
            (
                "Switch to the window",
                vec![],
                Report::NoApp {
                    name: named("window"),
                },
            ),
            (
                "Open Outlook",
                vec![],
                Report::Choose {
                    name: named("outlook"),
                    apps: vec![app("Outlook (classic)"), app("Outlook (new)")],
                    only_switch: false,
                },
            ),
        ] {
            let asked = asked.into_iter().map(str::to_string).collect::<Vec<_>>();
            assert_eq!(computer.hears(words), (report, asked), "{words}");
        }
        let behind = StandIn {
            comes_front: false,
            ..computer
        };
        assert_eq!(
            behind.hears("open chrome").0,
            Report::StaysBehind {
                name: named("Google Chrome")
            }
        );
        let none = StandIn::default();
        assert_eq!(
            none.hears("switch to outlook").0,
            Report::NotRunning {
                name: named("outlook")
            }
        );
    }

    #[test]
    fn a_file_opens_and_a_program_is_only_shown() {
        let name = |name: &str| name.to_string();
        for (words, report, asked) in [
            (
                "Find my resume",
                Report::OpeningFile {
                    name: name("Resume.pdf"),
                },
                &["open Resume.pdf"][..],
            ),
            (
                "Open my resume",
                Report::OpeningFile {
                    name: name("Resume.pdf"),
                },
                &["open Resume.pdf"],
            ),
            (
                "Find setup",
                Report::ShownInFolder {
                    name: name("Setup.exe"),
                },
                &["show Setup.exe"],
            ),
            // An app comes before a file, and one word of a name is asked about.
            (
                "Open Excel",
                Report::Opening {
                    name: name("Excel"),
                },
                &["start Excel"],
            ),
            (
                "Open the window",
                Report::ChooseFile {
                    name: name("window"),
                    files: vec![file("Window sizes.txt")],
                },
                &[],
            ),
            (
                "Open the front door",
                Report::NothingCalled {
                    name: name("front door"),
                },
                &[],
            ),
            (
                "Where is the child?",
                Report::NoFile {
                    name: name("child"),
                },
                &[],
            ),
            (
                "Switch to resume",
                Report::NoApp {
                    name: name("resume"),
                },
                &[],
            ),
        ] {
            let computer = StandIn::default();
            let (got, did) = computer.hears(words);
            assert_eq!(got, report, "{words}");
            assert_eq!(did, asked, "{words}");
        }
    }

    #[test]
    fn timers_are_set_asked_about_and_cancelled() {
        const MINUTE: u64 = 60_000;
        let computer = StandIn::default();
        let none = |length_ms| Report::NoTimer { length_ms };
        for (words, report) in [
            ("How long is left?", none(None)),
            ("Cancel the timer", none(None)),
            ("Cancel all timers", none(None)),
            (
                "Set a timer for 10 minutes.",
                Report::TimerSet {
                    length_ms: 10 * MINUTE,
                },
            ),
            (
                "How long is left?",
                Report::TimeLeft {
                    left_ms: 582_000,
                    count: 1,
                },
            ),
            (
                "Set a timer for 5 minutes",
                Report::TimerSet {
                    length_ms: 5 * MINUTE,
                },
            ),
            // Two fit, so the page lists them.
            ("Cancel the timer", Report::PageOpened),
            ("Cancel the two minute timer", none(Some(2 * MINUTE))),
            (
                "Cancel the ten minute timer",
                Report::TimerCancelled {
                    length_ms: 10 * MINUTE,
                },
            ),
            ("Cancel all timers", Report::TimersCancelled { count: 1 }),
        ] {
            assert_eq!(computer.hears(words).0, report, "{words}");
        }
        for _ in 0..20 {
            computer.hears("One minute timer");
        }
        assert_eq!(computer.hears("One minute timer").0, Report::TooManyTimers);
    }

    #[test]
    fn stop_ends_the_ringing_and_nothing_else() {
        let computer = StandIn::default();
        computer.hears("Set a timer for 5 minutes");
        for words in ["Stop.", "Cancel the timer"] {
            computer.rings.set(true);
            assert_eq!(computer.hears(words).0, Report::TimerStopped, "{words}");
        }
        assert!(matches!(
            computer.hears("Stop.").0,
            Report::NotUnderstood { .. }
        ));
        assert_eq!(computer.timers.borrow().running().len(), 1);
    }

    #[test]
    fn a_failure_is_never_reported_as_done() {
        let broken = StandIn {
            level: Err("no speakers".to_string()),
            player: Outcome::NoAnswer,
            ..StandIn::default()
        };
        assert_eq!(broken.hears("mute").0, Report::VolumeFailed);
        assert_eq!(broken.hears("play").0, Report::NoAnswer);
        let quiet = StandIn {
            level: Ok(Level {
                percent: 40,
                muted: true,
            }),
            player: Outcome::NothingPlaying,
            ..StandIn::default()
        };
        // Turned down while muted: still no sound.
        assert_eq!(quiet.hears("volume down").0, Report::Muted);
        assert_eq!(quiet.hears("pause").0, Report::NothingPlaying);
        let single = StandIn {
            player: Outcome::CannotSkip,
            ..StandIn::default()
        };
        assert_eq!(single.hears("next song").0, Report::CannotSkip);
    }
}
