//! Runs spoken commands in the app: the real computer behind them
//! (`voice_command/run.rs`), the line the bar shows, and the list to choose
//! from when several apps fit.

use crate::command_timers;
use crate::overlay;
use crate::voice_command::apps::{self, App};
use crate::voice_command::media::{self, Control, Outcome};
use crate::voice_command::run::{open_app, run, Computer, Report};
use crate::voice_command::timers::Cancelled;
use crate::voice_command::volume::{self, Change, Level};
use log::info;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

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

    fn start_timer(&self, length: Duration) -> bool {
        command_timers::start(self.0, length)
    }

    fn time_left(&self) -> Option<(Duration, usize)> {
        command_timers::left()
    }

    fn cancel_timer(&self, length: Option<Duration>) -> Cancelled {
        command_timers::cancel(self.0, length)
    }

    fn cancel_all_timers(&self) -> usize {
        command_timers::cancel_all(self.0)
    }

    fn stop_ringing(&self) -> bool {
        command_timers::stop_ringing(self.0)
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
        Report::PageOpened => overlay::hide_recording_overlay(app),
        Report::Choose {
            ref apps,
            only_switch,
            ..
        } => {
            let choice = Choice {
                id: CHOICE_ID.fetch_add(1, Ordering::SeqCst) + 1,
                apps: apps.clone(),
                only_switch,
            };
            ask(app, choice, report);
        }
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

struct Choice {
    /// Which list it is (a time limit ends only its own).
    id: u64,
    apps: Vec<App>,
    only_switch: bool,
}

static CHOICE: Mutex<Option<Choice>> = Mutex::new(None);
static CHOICE_ID: AtomicU64 = AtomicU64::new(0);
static KEYS_REGISTERED: Mutex<bool> = Mutex::new(false);

fn choice() -> std::sync::MutexGuard<'static, Option<Choice>> {
    CHOICE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ask(app: &AppHandle, asked: Choice, report: Report) {
    // Without the bar there is nothing to choose from, so nothing opens.
    if !overlay::show_command_choice(app, report) {
        return;
    }
    let id = asked.id;
    *choice() = Some(asked);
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

/// The app at `place` (from 0), when the list has that many. Any other number
/// leaves the list open.
fn pick(app: &AppHandle, place: usize) {
    if choice()
        .as_ref()
        .is_none_or(|shown| place >= shown.apps.len())
    {
        return;
    }
    let Some(chosen) = take(app) else { return };
    let app = app.clone();
    // Off the shortcut thread: finding a window takes a moment.
    std::thread::spawn(move || {
        if let Some(picked) = chosen.apps.get(place) {
            let report = open_app(picked, &ThisComputer(&app), chosen.only_switch);
            info!("Spoken command: {}", report.kind());
            show(&app, report);
        }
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
