//! The dictation bar between dictations: a small pill at the screen's edge.
//! A click starts dictating, a right-click opens a short menu. It follows the
//! mouse to another screen and leaves full-screen apps alone. Windows only;
//! elsewhere the bar shows only while it has something to say.

use crate::overlay;
use crate::settings::{self, OverlayStyle};
use crate::TranscriptionCoordinator;
use log::{debug, error};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// How often the bar checks which screen the mouse is on, and what is in front.
const WATCH_EVERY: Duration = Duration::from_secs(1);
const HIDE_FOR: Duration = Duration::from_secs(60 * 60);

/// The bar's page listens; a state sent earlier would be lost.
static PAGE_READY: AtomicBool = AtomicBool::new(false);

pub fn page_ready() -> bool {
    PAGE_READY.load(Ordering::Relaxed)
}

/// "Hide for 1 hour", in seconds since 1970. Not kept over a restart.
static HIDDEN_UNTIL: AtomicU64 = AtomicU64::new(0);

/// What the bar shows between dictations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum BarView {
    /// Only the pill.
    Small,
    /// What a click does, while the mouse is over it.
    Hint,
    Menu,
    /// The menu's list of microphones.
    Microphones,
}

impl BarView {
    /// The overlay state whose window size fits this view.
    pub fn state(self) -> &'static str {
        match self {
            Self::Small => overlay::RESTING_STATE,
            Self::Hint => "resting-hint",
            Self::Menu => "resting-menu",
            Self::Microphones => "resting-microphones",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BarAction {
    PasteLast,
    QuickNote,
    HideForHour,
    OpenApp,
    /// For the wake phrase.
    StopListening,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Whether the pill belongs on the screen when nothing is being dictated.
pub fn wanted(app: &AppHandle) -> bool {
    if !cfg!(target_os = "windows") || !page_ready() || HIDDEN_UNTIL.load(Ordering::Relaxed) > now()
    {
        return false;
    }
    let settings = settings::get_settings(app);
    settings.resting_bar
        && settings.overlay_style != OverlayStyle::None
        && settings.onboarding_completed
        && !full_screen_in_front()
}

/// Ends "Hide for 1 hour".
pub fn unhide() {
    HIDDEN_UNTIL.store(0, Ordering::Relaxed);
}

/// Keeps the pill where it belongs for as long as the app runs.
pub fn watch(app: &AppHandle) {
    if !cfg!(target_os = "windows") {
        return;
    }
    let app = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("bar".into())
        .spawn(move || loop {
            std::thread::sleep(WATCH_EVERY);
            if !overlay::is_busy() {
                overlay::settle(&app, wanted(&app));
            }
        })
    {
        error!("Failed to start the bar thread: {e}");
    }
}

/// Whether a window with these edges (left, top, right, bottom) covers the
/// whole screen.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn covers(window: (i32, i32, i32, i32), screen: (i32, i32, i32, i32)) -> bool {
    window.0 <= screen.0 && window.1 <= screen.1 && window.2 >= screen.2 && window.3 >= screen.3
}

/// Whether a video, a game or a slide show fills the screen the mouse is on.
/// A maximised window has a title bar, so it does not count even where the
/// taskbar hides itself.
#[cfg(target_os = "windows")]
pub fn full_screen_in_front() -> bool {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, GWL_STYLE,
        WS_CAPTION,
    };

    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return false;
        }
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        if style & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, &mut class).max(0) as usize;
        // The desktop itself also covers the screen.
        if matches!(
            String::from_utf16_lossy(&class[..length]).as_str(),
            "Progman" | "WorkerW"
        ) {
            return false;
        }
        let screen = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut mouse = POINT::default();
        if GetCursorPos(&mut mouse).is_ok()
            && MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST) != screen
        {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rect = RECT::default();
        if !GetMonitorInfoW(screen, &mut info).as_bool()
            || GetWindowRect(window, &mut rect).is_err()
        {
            return false;
        }
        let edges = |r: RECT| (r.left, r.top, r.right, r.bottom);
        covers(edges(rect), edges(info.rcMonitor))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn full_screen_in_front() -> bool {
    false
}

/// The bar's page is listening, so the pill may show.
#[tauri::command]
#[specta::specta]
pub fn bar_ready(app: AppHandle) {
    PAGE_READY.store(true, Ordering::Relaxed);
    if !overlay::is_busy() {
        overlay::settle(&app, wanted(&app));
    }
}

/// Makes the resting bar's window fit what it is about to show. False when a
/// dictation took the bar over in the meantime.
#[tauri::command]
#[specta::specta]
pub fn set_bar_view(app: AppHandle, view: BarView) -> bool {
    overlay::resize_resting(&app, view)
}

/// The resting bar follows the mouse along the screen's edge while it is
/// dragged; `done` when the button came up.
#[tauri::command]
#[specta::specta]
pub fn drag_bar(app: AppHandle, done: bool) {
    overlay::drag_bar(&app, done);
}

/// A click on the resting bar: dictates until the finish button, or the
/// dictation shortcut, is pressed.
#[tauri::command]
#[specta::specta]
pub fn bar_dictate(app: AppHandle) {
    if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
        coordinator.send_external_input("transcribe", "bar");
    }
}

/// The bar's finish button: ends the recording and types it.
#[tauri::command]
#[specta::specta]
pub fn finish_dictation(app: AppHandle) {
    if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
        coordinator.finish();
    }
}

#[tauri::command]
#[specta::specta]
pub fn bar_action(app: AppHandle, action: BarAction) {
    debug!("Bar menu: {action:?}");
    match action {
        BarAction::PasteLast => {
            if let Err(e) = std::thread::Builder::new()
                .name("paste-last".into())
                .spawn(move || crate::actions::paste_last_dictation(&app))
            {
                error!("Failed to start the paste-last thread: {e}");
            }
        }
        BarAction::QuickNote => {
            if let Some(coordinator) = app.try_state::<TranscriptionCoordinator>() {
                coordinator.send_external_input(crate::actions::QUICK_NOTE_BINDING, "bar");
            }
        }
        BarAction::HideForHour => {
            HIDDEN_UNTIL.store(now() + HIDE_FOR.as_secs(), Ordering::Relaxed);
            if !overlay::is_busy() {
                overlay::settle(&app, false);
            }
        }
        BarAction::OpenApp => crate::show_main_window(&app),
        BarAction::StopListening => crate::wake_listener::set(&app, false),
    }
}

/// Tells the page that the mouse left, in case it did not notice.
pub fn close_view(app: &AppHandle) {
    let _ = app.emit_to("recording_overlay", "bar-close", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_window_over_the_whole_screen_covers_it() {
        let screen = (1920, 0, 5760, 2160);
        assert!(covers(screen, screen));
        assert!(covers((1912, -8, 5768, 2168), screen));
        // The taskbar is still visible.
        assert!(!covers((1920, 0, 5760, 2088), screen));
        // Another screen.
        assert!(!covers((0, 0, 1920, 1080), screen));
    }
}
