//! Does what a command says, and says how it went.

use super::apps::App;
use super::files::{self, File};
use super::lists::{self, ListCommand};
use super::media::{Control, Outcome};
use super::names::{find, is_name, Found};
use super::parse::{parse, Command};
use super::reminders::{Reminder, When};
use super::sites::{self, Site};
use super::songs::{Player, Song};
use super::timers::{Cancelled, Kind, Which};
use super::volume::{Change, Level};
use serde::Serialize;
use std::time::Duration;

/// The line the bar shows afterwards.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Report {
    /// The wake phrase was heard, and the command is awaited.
    Listening,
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
    /// The bar fills in the time and the date.
    TheTime,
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
    ReminderSet {
        name: String,
        at_ms: i64,
    },
    AlarmSet {
        at_ms: i64,
    },
    /// The words were clear, but not when.
    NeedsTime,
    TimePassed,
    ReminderCancelled {
        name: String,
    },
    RemindersCancelled {
        count: usize,
    },
    AlarmsCancelled {
        count: usize,
    },
    NoReminder,
    NoAlarm,
    /// The default browser has the address.
    OpeningSite {
        name: String,
    },
    NoSite {
        name: String,
    },
    /// The player or the browser has the search; the user picks there.
    SearchingSong {
        name: String,
        player: &'static str,
    },
    ItemAdded {
        name: String,
        list: String,
    },
    ItemDone {
        name: String,
    },
    /// Nothing like it is still to do.
    NoItem {
        name: String,
    },
    /// Several fit, and none is ticked.
    WhichItem {
        name: String,
    },
    NoList {
        name: String,
    },
    ListFailed,
    /// A page of the app opened, so the bar shows nothing.
    PageOpened,
    /// The window to draw a box in opened, so the bar shows nothing.
    ScreenAsked,
    /// The step-by-step helper's card shows, so the bar shows nothing.
    HelperStarted,
    /// Questions about the screen need their model first.
    NoScreenModel,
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
    /// False without the model.
    fn ask_screen(&self) -> bool;
    /// Starts the step-by-step helper; false where there is none.
    fn work_in_window(&self, request: &str) -> bool;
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
    fn remind(&self, text: &str, when: When) -> Reminded;
    fn cancel(&self, which: &Which) -> Cancelled;
    /// How many there were.
    fn cancel_all(&self, kind: Kind) -> usize;
    /// False when nothing of this kind rings.
    fn stop_ringing(&self, kind: Option<Kind>) -> bool;
    /// False when no browser took it.
    fn open_site(&self, site: &Site) -> bool;
    /// Searches for the words in the player, or in Spotify's own app or
    /// YouTube Music without one. `None` when nothing took it.
    fn search_song(&self, words: &str, player: Option<Player>) -> Option<Player>;
    /// The notes that are to-do lists, the last changed first.
    fn lists(&self) -> Result<Vec<List>, String>;
    /// Changes the list's text, or starts the list with it.
    fn write_list(&self, title: &str, change: &dyn Fn(&str) -> String) -> Result<(), String>;
    fn open_list(&self, list: &List);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminded {
    /// In Unix milliseconds.
    At(i64),
    Passed,
    TooMany,
}

/// A note that is a to-do list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub id: i64,
    pub title: String,
    pub body: String,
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
        Some(AskScreen) if computer.ask_screen() => Report::ScreenAsked,
        Some(InWindow(request)) if computer.work_in_window(&request) => Report::HelperStarted,
        Some(AskScreen | InWindow(_)) => Report::NoScreenModel,
        Some(Open(name)) => open(name, computer),
        Some(FindFile(name)) => find_file(name, computer, true),
        Some(SwitchTo(name)) => find_app(&name, computer, true),
        Some(GoTo(name)) => match sites::find(&name) {
            Some(site) if !has_app_window(&name, computer) => open_site(&site, computer),
            _ => find_app(&name, computer, true),
        },
        Some(OpenSite(name)) => match sites::find(&name) {
            Some(site) => open_site(&site, computer),
            None => Report::NoSite { name },
        },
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
        Some(WhatTime) => Report::TheTime,
        Some(Remind(reminder)) => remind(reminder, computer),
        Some(Stop) if computer.stop_ringing(None) => Report::TimerStopped,
        Some(Cancel(which)) => cancel(which, computer),
        Some(CancelAll(kind)) => match (computer.cancel_all(kind), kind) {
            (0, _) => none_of(kind),
            (count, Kind::Timer) => Report::TimersCancelled { count },
            (count, Kind::Alarm) => Report::AlarmsCancelled { count },
            (count, Kind::Reminder) => Report::RemindersCancelled { count },
        },
        Some(ShowTimers) => {
            computer.open_commands_page();
            Report::PageOpened
        }
        Some(PlaySong(Song { words, player })) => match computer.search_song(&words, player) {
            Some(player) => Report::SearchingSong {
                name: words,
                player: player.name(),
            },
            None => Report::NotOpened { name: words },
        },
        Some(List(command)) => list(command, computer).unwrap_or_else(|error| {
            log::warn!("The to-do list could not be read or changed: {error}");
            Report::ListFailed
        }),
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

fn none_of(kind: Kind) -> Report {
    match kind {
        Kind::Timer => Report::NoTimer { length_ms: None },
        Kind::Alarm => Report::NoAlarm,
        Kind::Reminder => Report::NoReminder,
    }
}

fn cancel(which: Which, computer: &impl Computer) -> Report {
    // Without a length or a name, the one that rings is meant.
    let any_of = match which {
        Which::Timer(None) => Some(Kind::Timer),
        Which::Alarm => Some(Kind::Alarm),
        Which::Reminder(None) => Some(Kind::Reminder),
        _ => None,
    };
    if any_of.is_some_and(|kind| computer.stop_ringing(Some(kind))) {
        return Report::TimerStopped;
    }
    match (computer.cancel(&which), which) {
        (Cancelled::One(timer), _) => match timer.text() {
            None => Report::TimerCancelled {
                length_ms: millis(timer.length()),
            },
            Some("") => Report::AlarmsCancelled { count: 1 },
            Some(text) => Report::ReminderCancelled {
                name: text.to_string(),
            },
        },
        (Cancelled::Unclear, _) => {
            // The page lists them, each with its own button.
            computer.open_commands_page();
            Report::PageOpened
        }
        (Cancelled::Nothing, Which::Timer(length)) => Report::NoTimer {
            length_ms: length.map(millis),
        },
        (Cancelled::Nothing, Which::Alarm) => Report::NoAlarm,
        (Cancelled::Nothing, Which::Reminder(_)) => Report::NoReminder,
    }
}

fn remind(reminder: Reminder, computer: &impl Computer) -> Report {
    let Reminder { text, when } = reminder;
    let Some(when) = when else {
        return Report::NeedsTime;
    };
    match computer.remind(&text, when) {
        Reminded::At(at_ms) if text.is_empty() => Report::AlarmSet { at_ms },
        Reminded::At(at_ms) => Report::ReminderSet { name: text, at_ms },
        Reminded::Passed => Report::TimePassed,
        Reminded::TooMany => Report::TooManyTimers,
    }
}

/// An app of exactly this name, then a website, an app that has the name in
/// it, a to-do list and a file.
fn open(name: String, computer: &impl Computer) -> Report {
    if let Some(site) = sites::find(&name) {
        // "logo.ai" can also be a drawing.
        let is_file = || name.contains('.') && files::fitting(&name, &computer.files()).clear;
        if !computer.apps().iter().any(|app| is_name(&name, &app.name)) && !is_file() {
            return open_site(&site, computer);
        }
    }
    let list = lists::title(&name).and_then(|title| {
        let lists = computer.lists().ok()?;
        lists.into_iter().find(|list| is_name(&title, &list.title))
    });
    if let Some(list) = list {
        computer.open_list(&list);
        return Report::PageOpened;
    }
    match find_app(&name, computer, false) {
        Report::NoApp { name } => find_file(name, computer, false),
        report => report,
    }
}

fn has_app_window(name: &str, computer: &impl Computer) -> bool {
    let apps = computer.apps();
    let mut named = apps.iter().filter(|app| is_name(name, &app.name));
    named.any(|app| computer.has_window(app))
}

fn open_site(site: &Site, computer: &impl Computer) -> Report {
    let name = site.name.clone();
    if computer.open_site(site) {
        Report::OpeningSite { name }
    } else {
        Report::NotOpened { name }
    }
}

fn list(command: ListCommand, computer: &impl Computer) -> Result<Report, String> {
    let named = |title: &str| -> Result<Option<List>, String> {
        let lists = computer.lists()?;
        Ok(lists.into_iter().find(|list| is_name(title, &list.title)))
    };
    Ok(match command {
        ListCommand::Add { item, list } => {
            // "Shopping List" by hand is the same one.
            let title = named(&list)?.map_or(list, |found| found.title);
            computer.write_list(&title, &|body| lists::with_item(body, &item))?;
            Report::ItemAdded {
                name: item,
                list: title,
            }
        }
        ListCommand::Show(title) => match named(&title)? {
            Some(list) => {
                computer.open_list(&list);
                Report::PageOpened
            }
            None => Report::NoList { name: title },
        },
        ListCommand::Done { item, list } => {
            let lists = match list {
                None => computer.lists()?,
                Some(title) => match named(&title)? {
                    Some(list) => vec![list],
                    None => return Ok(Report::NoList { name: title }),
                },
            };
            let fits: Vec<(&List, String)> = lists
                .iter()
                .flat_map(|list| {
                    let items = lists::matching(&list.body, &item);
                    items.into_iter().map(move |item| (list, item))
                })
                .collect();
            match fits.as_slice() {
                [] => Report::NoItem { name: item },
                [(list, item)] => {
                    computer.write_list(&list.title, &|body| lists::ticked(body, item))?;
                    Report::ItemDone { name: item.clone() }
                }
                _ => Report::WhichItem { name: item },
            }
        }
    })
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
            Self::Listening => "listening",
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
            Self::TheTime => "time shown",
            Self::TimerCancelled { .. } => "timer cancelled",
            Self::TimersCancelled { .. } => "timers cancelled",
            Self::TimerStopped => "timer stopped",
            Self::NoTimer { .. } => "no such timer",
            Self::ReminderSet { .. } => "reminder set",
            Self::AlarmSet { .. } => "alarm set",
            Self::NeedsTime => "no time given",
            Self::TimePassed => "the time has passed",
            Self::ReminderCancelled { .. } => "reminder cancelled",
            Self::RemindersCancelled { .. } => "reminders cancelled",
            Self::AlarmsCancelled { .. } => "alarms cancelled",
            Self::NoReminder => "no such reminder",
            Self::NoAlarm => "no such alarm",
            Self::OpeningSite { .. } => "opening a website",
            Self::NoSite { .. } => "no such website",
            Self::SearchingSong { .. } => "searching for a song",
            Self::ItemAdded { .. } => "added to a list",
            Self::ItemDone { .. } => "ticked on a list",
            Self::NoItem { .. } => "not on a list",
            Self::WhichItem { .. } => "several on the lists fit",
            Self::NoList { .. } => "no such list",
            Self::ListFailed => "a list could not be changed",
            Self::PageOpened => "a page of the app opened",
            Self::ScreenAsked => "asking about the screen",
            Self::HelperStarted => "the step-by-step helper started",
            Self::NoScreenModel => "no model for the screen",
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
        rings: Cell<Option<Kind>>,
        lists: RefCell<Vec<List>>,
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
                rings: Cell::new(None),
                lists: RefCell::default(),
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
        fn ask_screen(&self) -> bool {
            self.asked.borrow_mut().push("screen".to_string());
            true
        }
        fn work_in_window(&self, request: &str) -> bool {
            self.asked.borrow_mut().push(format!("window {request}"));
            true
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
            let next = timers.of(Kind::Timer).next()?;
            Some((next.left(18_000), timers.of(Kind::Timer).count()))
        }
        fn remind(&self, text: &str, when: When) -> Reminded {
            // Friday, 1 January 2027, 14:30.
            let now = chrono::DateTime::from_timestamp(1_798_813_800, 0).unwrap();
            let Some(at) = when.moment(&now) else {
                return Reminded::Passed;
            };
            self.timers.borrow_mut().remind(text, at, 0).unwrap();
            Reminded::At(at)
        }
        fn cancel(&self, which: &Which) -> Cancelled {
            self.timers.borrow_mut().cancel(which)
        }
        fn cancel_all(&self, kind: Kind) -> usize {
            self.timers.borrow_mut().cancel_all(kind)
        }
        fn stop_ringing(&self, kind: Option<Kind>) -> bool {
            let rings = self.rings.get();
            let stops = rings.is_some() && (kind.is_none() || kind == rings);
            if stops {
                self.rings.set(None);
            }
            stops
        }
        fn open_site(&self, site: &Site) -> bool {
            self.asked
                .borrow_mut()
                .push(format!("site {}", site.address));
            true
        }
        fn search_song(&self, words: &str, player: Option<Player>) -> Option<Player> {
            let player = player.unwrap_or(Player::YouTubeMusic);
            let address = player.search(words, false);
            self.asked.borrow_mut().push(address);
            Some(player)
        }
        fn lists(&self) -> Result<Vec<List>, String> {
            Ok(self.lists.borrow().clone())
        }
        fn write_list(&self, title: &str, change: &dyn Fn(&str) -> String) -> Result<(), String> {
            let mut lists = self.lists.borrow_mut();
            let place = lists.iter().position(|list| list.title == title);
            let place = place.unwrap_or_else(|| {
                let id = lists.len() as i64;
                lists.push(List {
                    id,
                    title: title.to_string(),
                    body: String::new(),
                });
                lists.len() - 1
            });
            lists[place].body = change(&lists[place].body);
            Ok(())
        }
        fn open_list(&self, list: &List) {
            self.asked.borrow_mut().push(format!("list {}", list.title));
        }
    }

    #[test]
    fn a_named_song_opens_a_search() {
        let heard = StandIn::default().hears("Play Yellow on YouTube.");
        let report = Report::SearchingSong {
            name: "Yellow".into(),
            player: "YouTube",
        };
        let address = "https://www.youtube.com/results?search_query=Yellow";
        assert_eq!(heard, (report, vec![address.to_string()]));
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
            ("Look at my screen", "screen", Report::ScreenAsked),
            (
                "In this window, turn dark mode on.",
                "window Turn dark mode on",
                Report::HelperStarted,
            ),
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
        for _ in 0..50 {
            computer.hears("One minute timer");
        }
        assert_eq!(computer.hears("One minute timer").0, Report::TooManyTimers);
    }

    #[test]
    fn stop_ends_the_ringing_and_nothing_else() {
        let computer = StandIn::default();
        computer.hears("Set a timer for 5 minutes");
        for words in ["Stop.", "Cancel the timer"] {
            computer.rings.set(Some(Kind::Timer));
            assert_eq!(computer.hears(words).0, Report::TimerStopped, "{words}");
        }
        // The timer still runs while something else rings.
        computer.rings.set(Some(Kind::Reminder));
        assert_eq!(computer.hears("Cancel my alarm").0, Report::NoAlarm);
        assert_eq!(computer.hears("Stop").0, Report::TimerStopped);
        assert!(matches!(
            computer.hears("Stop.").0,
            Report::NotUnderstood { .. }
        ));
        assert_eq!(computer.timers.borrow().running().len(), 1);
    }

    #[test]
    fn a_reminder_is_set_and_cancelled() {
        let computer = StandIn::default();
        let set = |name: &str, at_ms| Report::ReminderSet {
            name: name.to_string(),
            at_ms,
        };
        for (words, report) in [
            (
                "Remind me at 5 p.m. to call the bank.",
                set("Call the bank", 1_798_822_800_000),
            ),
            (
                "Remind me to stretch in 20 minutes",
                set("Stretch", 1_798_815_000_000),
            ),
            (
                "Set an alarm for 7 a.m.",
                Report::AlarmSet {
                    at_ms: 1_798_873_200_000,
                },
            ),
            ("Remind me to call Sam", Report::NeedsTime),
            ("Remind me today at 9 a.m. to eat", Report::TimePassed),
            // Neither is a timer.
            ("How long is left?", Report::NoTimer { length_ms: None }),
            ("Cancel all timers", Report::NoTimer { length_ms: None }),
            ("Cancel the reminder to pay rent", Report::NoReminder),
            ("Cancel my reminder", Report::PageOpened),
            (
                "Cancel the reminder to call the bank",
                Report::ReminderCancelled {
                    name: "Call the bank".to_string(),
                },
            ),
            (
                "Cancel all my reminders",
                Report::RemindersCancelled { count: 1 },
            ),
            ("Cancel the alarm", Report::AlarmsCancelled { count: 1 }),
            ("Cancel the alarm", Report::NoAlarm),
            ("Show my reminders", Report::PageOpened),
        ] {
            assert_eq!(computer.hears(words).0, report, "{words}");
        }
    }

    #[test]
    fn a_website_opens_by_name_or_address() {
        let site = |name: &str| Report::OpeningSite {
            name: name.to_string(),
        };
        let computer = StandIn::default();
        for (words, asked, report) in [
            ("Open YouTube.", "site www.youtube.com", site("YouTube")),
            ("Go to github.com", "site github.com", site("github.com")),
            ("Go to Gmail", "site mail.google.com", site("Gmail")),
            // Not the browser, whose name only has "Google" in it.
            ("Open Google", "site www.google.com", site("Google")),
            (
                "Open the Reddit website",
                "site www.reddit.com",
                site("Reddit"),
            ),
            (
                "Visit example dot com",
                "site example.com",
                site("example.com"),
            ),
        ] {
            let heard = computer.hears(words);
            assert_eq!(heard, (report, vec![asked.to_string()]), "{words}");
        }
        let nothing = Report::NoSite {
            name: "bakery".to_string(),
        };
        assert_eq!(computer.hears("Open the bakery website"), (nothing, vec![]));
        // An app and a file of exactly the name come first.
        let both = StandIn {
            files: vec!["logo.ai"],
            ..StandIn::default()
        };
        assert_eq!(both.hears("Open logo.ai").1, ["show logo.ai"]);
        assert_eq!(both.hears("Go to Excel").1, Vec::<String>::new());
    }

    #[test]
    fn a_list_takes_things_and_ticks_them() {
        let computer = StandIn::default();
        let name = |name: &str| name.to_string();
        let added = |item: &str, list: &str| Report::ItemAdded {
            name: name(item),
            list: name(list),
        };
        for (words, report) in [
            (
                "What's on my to-do list?",
                Report::NoList {
                    name: name("To-do"),
                },
            ),
            (
                "Add milk to my shopping list",
                added("Milk", "Shopping list"),
            ),
            (
                "Add oat milk to the shopping list.",
                added("Oat milk", "Shopping list"),
            ),
            ("Add call Sam to my to-do list", added("Call Sam", "To-do")),
            ("Add call Ann to my list", added("Call Ann", "To-do")),
            ("Check off milk", Report::ItemDone { name: name("Milk") }),
            ("Check off call", Report::WhichItem { name: name("Call") }),
            (
                "Check off bread",
                Report::NoItem {
                    name: name("Bread"),
                },
            ),
            (
                "Cross call Sam off my to-do list",
                Report::ItemDone {
                    name: name("Call Sam"),
                },
            ),
        ] {
            assert_eq!(computer.hears(words), (report, vec![]), "{words}");
        }
        assert_eq!(computer.lists.borrow()[0].body, "☑ Milk\n☐ Oat milk");
        assert_eq!(computer.lists.borrow()[1].body, "☑ Call Sam\n☐ Call Ann");
        for words in ["Open my shopping list", "What's on the shopping list?"] {
            let heard = computer.hears(words);
            assert_eq!(
                heard,
                (Report::PageOpened, vec![name("list Shopping list")])
            );
        }
        assert!(matches!(
            computer.hears("Open the price list").0,
            Report::NothingCalled { .. }
        ));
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
