//! Runs spoken commands in the app: the real computer behind them
//! (`voice_command/run.rs`), the line the bar shows, and the list to choose
//! from when several apps or files fit.

use crate::command_timers;
use crate::managers::notes::NotesStore;
use crate::overlay;
use crate::voice_command::apps::{self, App};
use crate::voice_command::files::{self, File};
use crate::voice_command::lists;
use crate::voice_command::media::{self, Control, Outcome};
use crate::voice_command::reminders::When;
use crate::voice_command::run::{open_app, open_file, run, Computer, List, Reminded, Report};
use crate::voice_command::sites::Site;
use crate::voice_command::songs::Player;
use crate::voice_command::timers::{Cancelled, Kind, Which};
use crate::voice_command::volume::{self, Change, Level};
use log::info;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_specta::Event;

/// How long the bar says "Opening" before it stops waiting for a window.
pub const OPENS_WITHIN: Duration = Duration::from_secs(15);
/// The list goes away when nothing is chosen: it holds the number keys.
const CHOICE_LIMIT: Duration = Duration::from_secs(15);

struct ThisComputer<'a>(&'a AppHandle);

impl Computer for ThisComputer<'_> {
    fn volume(&self, change: Change) -> Result<Level, String> {
        volume::change(change)
    }

    fn media(&self, control: Control) -> Outcome {
        media::control(control)
    }

    fn open_commands_page(&self) {
        crate::show_main_window(self.0);
        let _ = self.0.emit("show-commands", ());
    }

    fn ask_screen(&self) -> bool {
        crate::screen_ask::start(self.0)
    }

    fn work_in_window(&self, request: &str) -> bool {
        crate::step_helper::start(self.0, Some(request.to_string()))
    }

    fn apps(&self) -> Vec<App> {
        apps::known()
    }

    #[cfg(target_os = "windows")]
    fn has_window(&self, app: &App) -> bool {
        apps::window(app, &apps::known()).is_some()
    }

    #[cfg(target_os = "windows")]
    fn bring_front(&self, app: &App) -> bool {
        apps::window(app, &apps::known()).is_some_and(|window| window.bring_front())
    }

    #[cfg(target_os = "windows")]
    fn start(&self, app: &App) {
        let handle = self.0.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let report = start_and_wait(&app);
            info!("Spoken command: {}", report.kind());
            overlay::show_late_command_report(&handle, report);
        });
    }

    fn files(&self) -> Vec<File> {
        files::known()
    }

    #[cfg(target_os = "windows")]
    fn open_file(&self, file: &File) -> bool {
        apps::open(file.path.as_os_str())
            .inspect_err(|error| log::warn!("A file could not be opened: {error}"))
            .is_ok()
    }

    fn show_in_folder(&self, file: &File) -> bool {
        use tauri_plugin_opener::OpenerExt;
        // The error can name the file, so it is not logged.
        self.0.opener().reveal_item_in_dir(&file.path).is_ok()
    }

    fn start_timer(&self, length: Duration) -> bool {
        command_timers::start(self.0, length)
    }

    fn time_left(&self) -> Option<(Duration, usize)> {
        command_timers::left()
    }

    fn remind(&self, text: &str, when: When) -> Reminded {
        command_timers::remind(self.0, text, when)
    }

    fn cancel(&self, which: &Which) -> Cancelled {
        command_timers::cancel(self.0, which)
    }

    fn cancel_all(&self, kind: Kind) -> usize {
        command_timers::cancel_all(self.0, kind)
    }

    fn stop_ringing(&self, kind: Option<Kind>) -> bool {
        command_timers::stop_ringing(self.0, kind)
    }

    fn open_site(&self, site: &Site) -> bool {
        use tauri_plugin_opener::OpenerExt;
        // The error can hold the address, so it is not logged.
        let address = format!("https://{}", site.address);
        self.0.opener().open_url(address, None::<&str>).is_ok()
    }

    fn search_song(&self, words: &str, player: Option<Player>) -> Option<Player> {
        use tauri_plugin_opener::OpenerExt;
        let in_app = takes_spotify_links();
        let player = player.unwrap_or(if in_app {
            Player::Spotify
        } else {
            Player::YouTubeMusic
        });
        // The error can hold the words, so it is not logged.
        let address = player.search(words, in_app);
        let opened = self.0.opener().open_url(address, None::<&str>);
        opened.is_ok().then_some(player)
    }

    fn lists(&self) -> Result<Vec<List>, String> {
        let notes = self.0.state::<Arc<NotesStore>>();
        let lists = notes.titled(lists::is_list).map_err(|e| e.to_string())?;
        let list = |note: crate::managers::notes::Note| List {
            id: note.id,
            title: note.title,
            body: note.body,
        };
        Ok(lists.into_iter().map(list).collect())
    }

    fn write_list(&self, title: &str, change: &dyn Fn(&str) -> String) -> Result<(), String> {
        change_list(self.0, title, change)
    }

    fn open_list(&self, list: &List) {
        crate::show_main_window(self.0);
        let _ = self.0.emit("show-note", list.id);
    }

    // Commands are for Windows only.
    #[cfg(not(target_os = "windows"))]
    fn has_window(&self, _app: &App) -> bool {
        false
    }

    #[cfg(not(target_os = "windows"))]
    fn bring_front(&self, _app: &App) -> bool {
        false
    }

    #[cfg(not(target_os = "windows"))]
    fn start(&self, _app: &App) {}

    #[cfg(not(target_os = "windows"))]
    fn open_file(&self, _file: &File) -> bool {
        false
    }
}

/// Changes the list with this title, a note, and tells the Notes page.
pub fn change_list(
    app: &AppHandle,
    title: &str,
    change: &dyn Fn(&str) -> String,
) -> Result<(), String> {
    let notes = app.state::<Arc<NotesStore>>();
    let note = notes
        .find_or_create(title)
        .and_then(|note| notes.change_body(note.id, change))
        .map_err(|e| e.to_string())?;
    if let Err(e) = (crate::actions::NoteDictatedEvent { note }).emit(app) {
        log::warn!("Failed to tell that a list changed: {e}");
    }
    Ok(())
}

/// Whether Spotify's own app is installed: Windows then knows its links.
#[cfg(target_os = "windows")]
fn takes_spotify_links() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT)
        .open_subkey("spotify")
        .is_ok_and(|links| links.get_raw_value("URL Protocol").is_ok())
}

#[cfg(not(target_os = "windows"))]
fn takes_spotify_links() -> bool {
    false
}

/// Where files are looked for: the folders the user picked, or to start with
/// the desktop, the documents and the downloads.
pub fn folders(app: &AppHandle) -> Vec<PathBuf> {
    let picked = crate::settings::get_settings(app).command_folders;
    picked.unwrap_or_else(|| {
        let path = app.path();
        [path.desktop_dir(), path.document_dir(), path.download_dir()]
            .into_iter()
            .flatten()
            .collect()
    })
}

/// Those folders, for the interface.
#[tauri::command]
#[specta::specta]
pub fn command_folders(app: AppHandle) -> Vec<String> {
    folders(&app)
        .iter()
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
#[specta::specta]
pub fn set_command_folders(app: AppHandle, folders: Vec<String>) {
    let mut picked: Vec<PathBuf> = folders.into_iter().map(PathBuf::from).collect();
    picked.retain(|folder| folder.is_absolute());
    let mut settings = crate::settings::get_settings(&app);
    settings.command_folders = Some(picked);
    crate::settings::write_settings(&app, settings);
}

/// "Opened" only once the window is there.
#[cfg(target_os = "windows")]
fn start_and_wait(app: &App) -> Report {
    use crate::target_window::TargetWindow;
    let name = app.name.clone();
    let in_front = TargetWindow::front();
    if let Err(error) = apps::start(app) {
        log::warn!("An app could not be started: {error}");
        return Report::NotOpened { name };
    }
    let known = apps::known();
    let end = std::time::Instant::now() + OPENS_WITHIN;
    while std::time::Instant::now() < end {
        if let Some(window) = apps::window(app, &known) {
            // Windows can leave a new window behind; the user may also have
            // moved on meanwhile, and then keeps the window they are in.
            if TargetWindow::front() == in_front {
                window.bring_front();
            }
            return Report::Opened { name };
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Report::Started { name }
}

/// Does what `heard` asks for and shows how it went. Not for the main thread.
pub fn hear(app: &AppHandle, heard: &str) {
    let report = run(heard, &ThisComputer(app));
    show(app, report);
}

fn show(app: &AppHandle, report: Report) {
    match report {
        Report::PageOpened | Report::ScreenAsked | Report::HelperStarted => {
            overlay::hide_recording_overlay(app)
        }
        Report::Choose {
            ref apps,
            only_switch,
            ..
        } => ask(app, Offered::Apps(apps.clone(), only_switch), report),
        Report::ChooseFile { ref files, .. } => ask(app, Offered::Files(files.clone()), report),
        report => overlay::show_command_report(app, report),
    }
}

// The list: a number key or a click picks, Escape closes it.

const CANCEL_CHOICE: &str = "command_choice_cancel";
/// Registered only while the list shows.
pub const CHOICE_KEYS: [(&str, &str); 6] = [
    ("command_choice_1", "1"),
    ("command_choice_2", "2"),
    ("command_choice_3", "3"),
    ("command_choice_4", "4"),
    ("command_choice_5", "5"),
    (CANCEL_CHOICE, "escape"),
];

enum Offered {
    /// With whether a picked one is only switched to, never started.
    Apps(Vec<App>, bool),
    Files(Vec<File>),
}

impl Offered {
    fn count(&self) -> usize {
        match self {
            Self::Apps(apps, _) => apps.len(),
            Self::Files(files) => files.len(),
        }
    }
}

struct Choice {
    /// Which list it is (a time limit ends only its own).
    id: u64,
    offered: Offered,
}

static CHOICE: Mutex<Option<Choice>> = Mutex::new(None);
static CHOICE_ID: AtomicU64 = AtomicU64::new(0);
static KEYS_REGISTERED: Mutex<bool> = Mutex::new(false);

fn choice() -> std::sync::MutexGuard<'static, Option<Choice>> {
    CHOICE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ask(app: &AppHandle, offered: Offered, report: Report) {
    // Without the bar there is nothing to choose from, so nothing opens.
    if !overlay::show_command_choice(app, report) {
        return;
    }
    let id = CHOICE_ID.fetch_add(1, Ordering::SeqCst) + 1;
    *choice() = Some(Choice { id, offered });
    reconcile_keys(app);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(CHOICE_LIMIT);
        if choice().as_ref().is_some_and(|shown| shown.id == id) {
            close_choice(&app);
        }
    });
}

/// Closes the list, when one shows, without opening anything.
pub fn close_choice(app: &AppHandle) {
    let _ = take(app);
}

fn take(app: &AppHandle) -> Option<Choice> {
    let taken = choice().take();
    if taken.is_some() {
        reconcile_keys(app);
        overlay::hide_recording_overlay(app);
    }
    taken
}

/// Opens the one at `place` (from 0), when the list has that many. Any other number
/// leaves the list open.
fn pick(app: &AppHandle, place: usize) {
    if choice()
        .as_ref()
        .is_none_or(|shown| place >= shown.offered.count())
    {
        return;
    }
    let Some(chosen) = take(app) else { return };
    let app = app.clone();
    // Off the shortcut thread: finding a window takes a moment.
    std::thread::spawn(move || {
        let computer = ThisComputer(&app);
        let report = match &chosen.offered {
            Offered::Apps(apps, only_switch) => open_app(&apps[place], &computer, *only_switch),
            Offered::Files(files) => open_file(&files[place], &computer),
        };
        info!("Spoken command: {}", report.kind());
        show(&app, report);
    });
}

/// One of `CHOICE_KEYS` was pressed.
pub fn choice_key(app: &AppHandle, binding: &str) {
    match CHOICE_KEYS.iter().position(|(id, _)| *id == binding) {
        Some(place) if binding != CANCEL_CHOICE => pick(app, place),
        _ => close_choice(app),
    }
}

/// A click on the list, or on its close button.
#[tauri::command]
#[specta::specta]
pub fn answer_command_choice(app: AppHandle, place: Option<u32>) {
    match place {
        Some(place) => pick(&app, place as usize),
        None => close_choice(&app),
    }
}

/// Spawned passes may run in any order, so each applies the current state.
fn reconcile_keys(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut registered = KEYS_REGISTERED
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let wanted = choice().is_some();
        if wanted != *registered {
            crate::shortcut::set_temporary_keys(&app, &CHOICE_KEYS, wanted);
            *registered = wanted;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::CHOICE_KEYS;

    #[test]
    fn the_list_keys_register_on_both_keyboards() {
        for (id, key) in CHOICE_KEYS {
            assert!(
                crate::shortcut::tauri_impl::validate_shortcut(key).is_ok(),
                "{key}"
            );
            assert!(key.parse::<handy_keys::Hotkey>().is_ok(), "{key}");
            assert!(crate::actions::ACTION_MAP.contains_key(id), "{id}");
        }
    }
}
