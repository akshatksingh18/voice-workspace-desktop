//! The notch: a small tab at the top of the screen while music plays, a timer
//! runs or something rings. The mouse over it opens the player's buttons, the
//! timers and what is on the to-do list. It has a window only while there is
//! something to show, and leaves full-screen apps alone. Windows only.
//!
//! What is playing is shown and nothing else: never logged, saved or sent.

use crate::managers::notes::NotesStore;
use crate::settings::{get_settings, write_settings};
use crate::voice_command::media::{self, Control, Playing};
use crate::voice_command::{lists, names::same_name};
use crate::{bar, command_runner, command_timers, overlay};
use log::{error, warn};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

const WINDOW: &str = "notch";
/// Tells the page that what plays changed.
const CHANGED: &str = "notch-changed";
/// How often the players and the mouse are looked at.
const WATCH_EVERY: Duration = Duration::from_millis(1500);
/// After a pause the notch stays this long, to play on from it.
const AFTER_PAUSE: Duration = Duration::from_secs(60);
const HIDE_FOR: Duration = Duration::from_secs(60 * 60);
/// More of the to-do list is in Notes.
const MAX_ITEMS: usize = 5;

struct State {
    playing: Option<Playing>,
    /// When something was last heard playing.
    played_at: Option<Instant>,
    /// "Hide for 1 hour"; not kept over a restart.
    hidden_until: Option<Instant>,
    /// Loading the page takes a moment.
    opening: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    playing: None,
    played_at: None,
    hidden_until: None,
    opening: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn enabled(app: &AppHandle) -> bool {
    let settings = get_settings(app);
    cfg!(target_os = "windows") && settings.notch_enabled && settings.onboarding_completed
}

/// Shows and hides the notch for as long as the app runs.
pub fn watch(app: &AppHandle) {
    if !cfg!(target_os = "windows") {
        return;
    }
    let app = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("notch".into())
        .spawn(move || loop {
            std::thread::sleep(WATCH_EVERY);
            look(&app);
        })
    {
        error!("Failed to start the notch thread: {e}");
    }
}

fn look(app: &AppHandle) {
    let enabled = enabled(app);
    read_player(app, enabled);
    let hidden = state()
        .hidden_until
        .is_some_and(|until| Instant::now() < until);
    let (timer_runs, rings) = command_timers::at_work();
    let wanted = enabled
        && (rings
            || !hidden
                && (timer_runs || state().playing.is_some())
                && !bar::full_screen_in_front());
    if !wanted {
        close(app);
    } else if app.get_webview_window(WINDOW).is_none() {
        open(app);
    } else if !overlay::mouse_over(app, WINDOW) {
        // The page does not always notice that the mouse left.
        let _ = app.emit_to(WINDOW, "notch-close", ());
        // To the screen the mouse is on.
        place(app, None);
    }
}

fn read_player(app: &AppHandle, enabled: bool) {
    let found = if enabled { media::now_playing() } else { None };
    let mut state = state();
    if found.as_ref().is_some_and(|playing| !playing.paused) {
        state.played_at = Some(Instant::now());
    }
    let recent = state.played_at.is_some_and(|at| at.elapsed() < AFTER_PAUSE);
    let playing = found.filter(|_| recent);
    if state.playing != playing {
        state.playing = playing;
        drop(state);
        let _ = app.emit_to(WINDOW, CHANGED, ());
    }
}

/// Shows what rings, also over a full-screen app; false when the notch is off
/// or has no window, and the bar has to do it.
pub fn shows_ringing(app: &AppHandle) -> bool {
    enabled(app) && (app.get_webview_window(WINDOW).is_some() || open(app))
}

/// Loads the page, which then says how large it is; false when it cannot.
fn open(app: &AppHandle) -> bool {
    if std::mem::replace(&mut state().opening, true) {
        return true;
    }
    let built = overlay::page_window(app, WINDOW, "src/notch/index.html", "Music and timers")
        .inner_size(1.0, 1.0)
        .build();
    state().opening = false;
    if let Err(e) = &built {
        warn!("The notch could not be shown: {e}");
    }
    built.is_ok()
}

fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
}

/// Puts the window in the middle of the screen's upper edge, in a new size if
/// there is one.
fn place(app: &AppHandle, size: Option<PhysicalSize<u32>>) {
    let (Some(window), Some(monitor)) = (
        app.get_webview_window(WINDOW),
        overlay::get_monitor_with_cursor(app),
    ) else {
        return;
    };
    if let Some(size) = size {
        let _ = window.set_size(size);
    }
    let Some(size) = size.or_else(|| window.outer_size().ok()) else {
        return;
    };
    let (screen, whole) = (*monitor.position(), *monitor.size());
    let left = screen.x + (whole.width as i32 - size.width as i32) / 2;
    let there = PhysicalPosition::new(left, screen.y);
    if window.outer_position().ok() != Some(there) {
        let _ = window.set_position(there);
    }
}

/// What is playing, for the page.
#[tauri::command]
#[specta::specta]
pub fn notch_playing() -> Option<Playing> {
    state().playing.clone()
}

/// The page's size in physical pixels. The window is never larger, so clicks
/// beside it reach what is there.
#[tauri::command]
#[specta::specta]
pub fn notch_fit(app: AppHandle, width: u32, height: u32) {
    let Some(window) = app.get_webview_window(WINDOW) else {
        return;
    };
    if width == 0 || height == 0 {
        let _ = window.hide();
        return;
    }
    place(&app, Some(PhysicalSize::new(width, height)));
    let _ = window.show();
}

/// A button of the player.
#[tauri::command]
#[specta::specta]
pub async fn notch_control(app: AppHandle, control: Control) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        media::control(control);
        read_player(&app, true);
    })
    .await;
}

/// What is still on the to-do list, the first few.
#[tauri::command]
#[specta::specta]
pub async fn notch_items(app: AppHandle) -> Vec<String> {
    let notes = app.state::<Arc<NotesStore>>();
    let found = notes.titled(|title| same_name(title, lists::USUAL));
    let mut items = found
        .ok()
        .and_then(|notes| notes.into_iter().next())
        .map(|note| lists::open_items(&note.body))
        .unwrap_or_default();
    items.truncate(MAX_ITEMS);
    items
}

/// Ticks one of them.
#[tauri::command]
#[specta::specta]
pub async fn notch_done(app: AppHandle, item: String) -> Result<(), String> {
    command_runner::change_list(&app, lists::USUAL, &|body| lists::ticked(body, &item))
}

#[tauri::command]
#[specta::specta]
pub fn notch_hide(app: AppHandle) {
    state().hidden_until = Some(Instant::now() + HIDE_FOR);
    close(&app);
}

#[tauri::command]
#[specta::specta]
pub fn change_notch_setting(app: AppHandle, enabled: bool) {
    let mut settings = get_settings(&app);
    settings.notch_enabled = enabled;
    write_settings(&app, settings);
    state().hidden_until = None;
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "notch_enabled" }),
    );
}
