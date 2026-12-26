use crate::bar::{self, BarView};
use crate::input;
use crate::settings;
use crate::settings::{OverlayPosition, OverlayStyle};
use crate::voice_command::run::Report;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

#[cfg(not(target_os = "macos"))]
use log::debug;

#[cfg(not(target_os = "macos"))]
use tauri::WebviewWindowBuilder;

#[cfg(target_os = "macos")]
use tauri::WebviewUrl;

#[cfg(target_os = "macos")]
use tauri_nspanel::{tauri_panel, CollectionBehavior, PanelBuilder, PanelLevel, StyleMask};

#[cfg(target_os = "linux")]
use crate::utils;

#[cfg(target_os = "linux")]
use gtk_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

#[cfg(target_os = "macos")]
tauri_panel! {
    panel!(RecordingOverlayPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

// Native overlay window sizes (logical points). One window is reused for every
// state and resized in `show_overlay_state`; each size need only be at least as
// large as the card it hosts (the `--ov-*` vars in RecordingOverlay.css). The
// card is CSS-anchored flush to the screen edge, so window height doesn't move
// where the card sits — only OVERLAY_TOP_OFFSET / OVERLAY_BOTTOM_OFFSET do. Keep
// these in sync with the CSS card geometry.
//
// On Windows these sizes are additionally multiplied by the accessibility text
// scale (see windows_text_scale_factor), which WebView2 applies as a zoom.
//
// Compact overlay (Minimal / transcribing / processing): the 40h pill animates
// width from 172 (--ov-rest-w) to 216 (--ov-work-w) and expands from center, so
// the window must fit the widest state plus a little slack.
const OVERLAY_WIDTH: f64 = 256.0;
const OVERLAY_HEIGHT: f64 = 50.0;

// Actual is 394x118, just a little extra
const OVERLAY_STREAM_WIDTH: f64 = 400.0;
const OVERLAY_STREAM_HEIGHT: f64 = 120.0;

/// The states shown in the larger panel: live text and the voice edit's preview.
fn is_large(state: &str) -> bool {
    state == "streaming" || state == VOICE_EDIT_STATE
}

/// The line that says how a spoken command went.
const COMMAND_STATE: &str = "command";
/// Wide, for the words heard when they were not understood.
const OVERLAY_COMMAND_WIDTH: f64 = 340.0;

/// The list to choose from when several names fit a spoken command.
const CHOICE_STATE: &str = "command-choice";
/// Room for its heading and five rows.
const OVERLAY_CHOICE_HEIGHT: f64 = 240.0;

/// The card of a timer or an alarm that rings.
const TIME_UP_STATE: &str = "time-up";
/// The same for a reminder, with room for its words.
const REMINDER_STATE: &str = "reminder-up";
const OVERLAY_REMINDER_HEIGHT: f64 = 156.0;

/// The overlay state of the voice edit's preview card.
pub const VOICE_EDIT_STATE: &str = "voice-edit";

/// The voice edit's card: the instruction, the marked change and the keys.
const OVERLAY_EDIT_HEIGHT: f64 = 176.0;

/// The bar between dictations (see `bar.rs`). Its hint and menu are the same
/// state in a larger window; their names start with this one.
pub const RESTING_STATE: &str = "resting";

/// The resting pill with some room around it, so it is easy to hit.
const OVERLAY_REST_WIDTH: f64 = 72.0;
const OVERLAY_REST_HEIGHT: f64 = 22.0;

/// The resting bar's menu: five rows and its padding.
const OVERLAY_MENU_WIDTH: f64 = 256.0;
const OVERLAY_MENU_HEIGHT: f64 = 208.0;

/// Its list of microphones: six rows; more of them scroll.
const OVERLAY_MICROPHONES_WIDTH: f64 = 320.0;
const OVERLAY_MICROPHONES_HEIGHT: f64 = 208.0;

/// The card a dictation waits on before it is pasted (see `review.rs`).
pub const REVIEW_STATE: &str = "review";
const OVERLAY_REVIEW_HEIGHT: f64 = 190.0;

/// Overlay window size (logical) for a given UI state.
fn overlay_dimensions(state: &str) -> (f64, f64) {
    if state == RESTING_STATE {
        (OVERLAY_REST_WIDTH, OVERLAY_REST_HEIGHT)
    } else if state == BarView::Menu.state() {
        (OVERLAY_MENU_WIDTH, OVERLAY_MENU_HEIGHT)
    } else if state == BarView::Microphones.state() {
        (OVERLAY_MICROPHONES_WIDTH, OVERLAY_MICROPHONES_HEIGHT)
    } else if state == REVIEW_STATE {
        (OVERLAY_STREAM_WIDTH, OVERLAY_REVIEW_HEIGHT)
    } else if state == VOICE_EDIT_STATE {
        (OVERLAY_STREAM_WIDTH, OVERLAY_EDIT_HEIGHT)
    } else if matches!(state, COMMAND_STATE | TIME_UP_STATE) {
        (OVERLAY_COMMAND_WIDTH, OVERLAY_HEIGHT)
    } else if state == CHOICE_STATE {
        (OVERLAY_COMMAND_WIDTH, OVERLAY_CHOICE_HEIGHT)
    } else if state == REMINDER_STATE {
        (OVERLAY_COMMAND_WIDTH, OVERLAY_REMINDER_HEIGHT)
    } else if is_large(state) {
        (OVERLAY_STREAM_WIDTH, OVERLAY_STREAM_HEIGHT)
    } else {
        (OVERLAY_WIDTH, OVERLAY_HEIGHT)
    }
}

/// The state the window shows; empty while it is hidden.
static OVERLAY_STATE: Mutex<String> = Mutex::new(String::new());

fn shown_state() -> String {
    OVERLAY_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn set_shown_state(state: &str) {
    *OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner()) = state.to_string();
}

/// Whether the bar shows a dictation, a notice or a preview.
pub fn is_busy() -> bool {
    let state = shown_state();
    !state.is_empty() && !state.starts_with(RESTING_STATE)
}

static LAST_MIC_LEVEL_EMIT: AtomicU64 = AtomicU64::new(0);
const EMIT_THROTTLE_MS: u64 = 33; // ~30 FPS

#[cfg(target_os = "macos")]
const OVERLAY_TOP_OFFSET: f64 = 46.0;
#[cfg(any(target_os = "windows", target_os = "linux"))]
const OVERLAY_TOP_OFFSET: f64 = 4.0;

#[cfg(target_os = "macos")]
const OVERLAY_BOTTOM_OFFSET: f64 = 15.0;

#[cfg(target_os = "linux")]
const OVERLAY_BOTTOM_OFFSET: f64 = 40.0;

/// Above the taskbar, or the screen's edge where the taskbar hides itself.
#[cfg(target_os = "windows")]
const OVERLAY_BOTTOM_OFFSET: f64 = 10.0;

/// Configures the edge and offset of a GTK layer surface. gtk-layer-shell
/// commits anchor and margin changes itself, including while the surface is
/// mapped, so changing position does not require a manual hide/show cycle.
#[cfg(target_os = "linux")]
fn configure_layer_shell_position(gtk_window: &gtk::ApplicationWindow, position: OverlayPosition) {
    let (edge, opposite_edge, margin) = match position {
        OverlayPosition::Top => (Edge::Top, Edge::Bottom, OVERLAY_TOP_OFFSET),
        OverlayPosition::Bottom => (Edge::Bottom, Edge::Top, OVERLAY_BOTTOM_OFFSET),
    };

    gtk_window.set_anchor(edge, true);
    gtk_window.set_anchor(opposite_edge, false);
    gtk_window.set_layer_shell_margin(edge, margin.round() as i32);
    gtk_window.set_layer_shell_margin(opposite_edge, 0);
}

/// Configures a GTK layer surface before it is shown.
///
/// Tauri's normal `set_size` path calls `gtk_window_resize`, but layer surfaces
/// derive their dimensions from GTK's size request. gtk-layer-shell documents
/// the `set_size_request` + `resize(1, 1)` sequence for forcing a new size.
#[cfg(target_os = "linux")]
fn configure_layer_shell_surface(
    gtk_window: &gtk::ApplicationWindow,
    position: OverlayPosition,
    width: f64,
    height: f64,
) {
    use gtk::prelude::{GtkWindowExt, WidgetExt};

    configure_layer_shell_position(gtk_window, position);

    gtk_window.set_size_request(
        width.round().max(1.0) as i32,
        height.round().max(1.0) as i32,
    );
    gtk_window.resize(1, 1);
}

/// Initializes GTK layer shell for Linux overlay window
/// Returns true if layer shell was successfully initialized, false otherwise
#[cfg(target_os = "linux")]
fn init_gtk_layer_shell(overlay_window: &tauri::webview::WebviewWindow) -> bool {
    if utils::env_flag_enabled("HANDY_NO_GTK_LAYER_SHELL") {
        debug!("Skipping GTK layer shell init (HANDY_NO_GTK_LAYER_SHELL is enabled)");
        return false;
    }

    if !gtk_layer_shell::is_supported() {
        return false;
    }

    // Try to get the GTK window from the Tauri webview
    if let Ok(gtk_window) = overlay_window.gtk_window() {
        gtk_window.init_layer_shell();
        gtk_window.set_layer(Layer::Overlay);
        gtk_window.set_keyboard_mode(KeyboardMode::None);
        gtk_window.set_exclusive_zone(0);

        let overlay_position = settings::get_settings(overlay_window.app_handle()).overlay_position;
        configure_layer_shell_surface(&gtk_window, overlay_position, OVERLAY_WIDTH, OVERLAY_HEIGHT);

        let initialized = gtk_window.is_layer_window();
        LAYER_SHELL_ACTIVE.store(initialized, Ordering::SeqCst);
        return initialized;
    }
    false
}

/// Forces a window to be topmost using Win32 API (Windows only)
/// This is more reliable than Tauri's set_always_on_top which can be overridden
#[cfg(target_os = "windows")]
fn force_overlay_topmost(overlay_window: &tauri::webview::WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    // Clone because run_on_main_thread takes 'static
    let overlay_clone = overlay_window.clone();

    // Make sure the Win32 call happens on the UI thread
    let _ = overlay_clone.clone().run_on_main_thread(move || {
        if let Ok(hwnd) = overlay_clone.hwnd() {
            unsafe {
                // Force Z-order: make this window topmost without changing size/pos or stealing focus
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    });
}

/// A window without a frame over everything else that never takes the
/// keyboard, for a page of its own. Hidden until it is shown.
pub fn page_window<'a>(
    app: &'a AppHandle,
    label: &str,
    page: &str,
    title: &str,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let mut builder =
        tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App(page.into()))
            .title(title)
            .resizable(false)
            .shadow(false)
            .maximizable(false)
            .minimizable(false)
            .accept_first_mouse(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focusable(false)
            .focused(false)
            .visible(false);
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(true);
    }
    if let Some(data_dir) = crate::portable::data_dir() {
        builder = builder.data_directory(data_dir.join("webview"));
    }
    builder
}

/// The screen this physical pixel is on.
pub fn get_monitor_at(app_handle: &AppHandle, at: (i32, i32)) -> Option<tauri::Monitor> {
    let monitors = app_handle.available_monitors().ok()?;
    monitors
        .into_iter()
        .find(|monitor| is_mouse_within_monitor(at, monitor.position(), monitor.size()))
}

pub fn get_monitor_with_cursor(app_handle: &AppHandle) -> Option<tauri::Monitor> {
    if let Some(mouse_location) = input::get_cursor_position(app_handle) {
        if let Ok(monitors) = app_handle.available_monitors() {
            for monitor in monitors {
                // On Windows both the cursor (enigo -> GetCursorPos) and the
                // monitor bounds are physical pixels, so compare them directly.
                #[cfg(target_os = "windows")]
                if is_mouse_within_monitor(mouse_location, monitor.position(), monitor.size()) {
                    return Some(monitor);
                }

                // macOS/Linux: enigo returns logical coords, so scale the bounds down.
                #[cfg(not(target_os = "windows"))]
                {
                    let scale = monitor.scale_factor();
                    let pos = PhysicalPosition::new(
                        (monitor.position().x as f64 / scale) as i32,
                        (monitor.position().y as f64 / scale) as i32,
                    );
                    let size = PhysicalSize::new(
                        (monitor.size().width as f64 / scale) as u32,
                        (monitor.size().height as f64 / scale) as u32,
                    );
                    if is_mouse_within_monitor(mouse_location, &pos, &size) {
                        return Some(monitor);
                    }
                }
            }
        }
    }

    app_handle.primary_monitor().ok().flatten()
}

fn is_mouse_within_monitor(
    mouse_pos: (i32, i32),
    monitor_pos: &PhysicalPosition<i32>,
    monitor_size: &PhysicalSize<u32>,
) -> bool {
    let (mouse_x, mouse_y) = mouse_pos;
    let PhysicalPosition {
        x: monitor_x,
        y: monitor_y,
    } = *monitor_pos;
    let PhysicalSize {
        width: monitor_width,
        height: monitor_height,
    } = *monitor_size;

    mouse_x >= monitor_x
        && mouse_x < (monitor_x + monitor_width as i32)
        && mouse_y >= monitor_y
        && mouse_y < (monitor_y + monitor_height as i32)
}

/// Returns overlay position in logical coordinates (points on macOS).
///
/// The Bottom anchor uses the macOS work area (visibleFrame) so the overlay
/// tracks the Dock — above it when shown, at the screen edge when hidden.
/// This relies on tauri 2.11's work_area.position.y fix (#14655), the same
/// bug that led PR #969 to abandon work_area for full monitor bounds. Top and
/// the other platforms keep full monitor bounds plus the fixed offsets
/// (work_area is unreliable on Wayland).
///
/// We must use LogicalPosition (not PhysicalPosition) because Tauri/tao
/// converts PhysicalPosition using the scale factor of the monitor the window
/// is *currently* on, which is wrong when moving cross-monitor. Windows uses
/// `place_windows_overlay` instead (no single logical space across mixed DPI).
fn calculate_overlay_position(
    app_handle: &AppHandle,
    width: f64,
    height: f64,
) -> Option<(f64, f64)> {
    let monitor = get_monitor_with_cursor(app_handle)?;
    let scale = monitor.scale_factor();
    let monitor_x = monitor.position().x as f64 / scale;
    let monitor_y = monitor.position().y as f64 / scale;
    let monitor_width = monitor.size().width as f64 / scale;

    let settings = settings::get_settings(app_handle);

    let x = monitor_x + (monitor_width - width) / 2.0;
    let y = match settings.overlay_position {
        OverlayPosition::Top => monitor_y + OVERLAY_TOP_OFFSET,
        OverlayPosition::Bottom => {
            // work_area.position shares monitor.position's global coordinate
            // space, so no monitor offset is added.
            #[cfg(target_os = "macos")]
            let bottom = {
                let wa = monitor.work_area();
                (wa.position.y as f64 + wa.size.height as f64) / scale
            };
            #[cfg(not(target_os = "macos"))]
            let bottom = monitor_y + monitor.size().height as f64 / scale;

            bottom - height - OVERLAY_BOTTOM_OFFSET
        }
    };

    Some((x, y))
}

/// Current overlay window size in logical units (points), for repositioning
/// without assuming a fixed size (compact vs. streaming).
#[cfg(not(target_os = "windows"))]
fn current_overlay_logical_size(window: &tauri::webview::WebviewWindow) -> Option<(f64, f64)> {
    let size = window.inner_size().ok()?;
    let scale = window.scale_factor().ok()?;
    Some((size.width as f64 / scale, size.height as f64 / scale))
}

/// Windows accessibility text size (Settings > Accessibility > Text size), a
/// separate axis from display scaling that WebView2 applies as a document zoom.
#[cfg(target_os = "windows")]
pub fn windows_text_scale_factor() -> f64 {
    // Absent until the user moves the slider off 100%; stored as a percentage.
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Accessibility")
        .and_then(|key| key.get_value::<u32, _>("TextScaleFactor"))
        .map(|percent| (percent as f64 / 100.0).clamp(1.0, 2.25))
        .unwrap_or(1.0)
}

/// Where the bar sits: at which edge, and how far along it (0 is the left end,
/// 1 the right one).
pub type BarPlace = (OverlayPosition, f32);

/// The place under the mouse while the bar is being dragged.
#[cfg(target_os = "windows")]
static DRAGGED_TO: Mutex<Option<BarPlace>> = Mutex::new(None);

#[cfg(target_os = "windows")]
fn dragged_to() -> std::sync::MutexGuard<'static, Option<BarPlace>> {
    DRAGGED_TO.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(target_os = "windows")]
fn bar_place(app_handle: &AppHandle) -> BarPlace {
    dragged_to().unwrap_or_else(|| {
        let settings = settings::get_settings(app_handle);
        (settings.overlay_position, settings.bar_along)
    })
}

/// The middle holds the bar a little, so it is easy to put back.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const MIDDLE_HOLDS: f32 = 0.03;

/// The place nearest to the mouse, on the part of the screen that is free.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn place_at(
    mouse: (i32, i32),
    area_position: PhysicalPosition<i32>,
    area_size: PhysicalSize<u32>,
) -> BarPlace {
    let part = |at: i32, start: i32, length: u32| {
        ((at - start) as f32 / length.max(1) as f32).clamp(0.0, 1.0)
    };
    let along = part(mouse.0, area_position.x, area_size.width);
    let edge = if part(mouse.1, area_position.y, area_size.height) < 0.5 {
        OverlayPosition::Top
    } else {
        OverlayPosition::Bottom
    };
    if (along - 0.5).abs() < MIDDLE_HOLDS {
        (edge, 0.5)
    } else {
        (edge, along)
    }
}

/// Moves the resting bar to the mouse, along the nearest edge; `done` keeps it
/// there.
#[cfg(target_os = "windows")]
pub fn drag_bar(app_handle: &AppHandle, done: bool) {
    let app = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        if !is_busy() {
            if let (Some(mouse), Some(monitor)) = (
                input::get_cursor_position(&app),
                get_monitor_with_cursor(&app),
            ) {
                let area = monitor.work_area();
                *dragged_to() = Some(place_at(mouse, area.position, area.size));
                update_overlay_position_on_main(&app);
            }
        }
        if done {
            drop_bar(&app);
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn drag_bar(_app_handle: &AppHandle, _done: bool) {}

/// Ends a drag: the bar stays where it is, also after a restart.
#[cfg(target_os = "windows")]
fn drop_bar(app_handle: &AppHandle) {
    let Some((edge, along)) = dragged_to().take() else {
        return;
    };
    let mut settings = settings::get_settings(app_handle);
    settings.overlay_position = edge;
    settings.bar_along = along;
    settings::write_settings(app_handle, settings);
    let _ = app_handle.emit(
        "settings-changed",
        serde_json::json!({ "setting": "bar_along", "value": along }),
    );
    if !is_busy() {
        show_overlay_state_on_main(app_handle, RESTING_STATE);
    }
}

/// Whether a mouse button is down (either: they may be swapped).
#[cfg(target_os = "windows")]
fn mouse_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    [VK_LBUTTON, VK_RBUTTON]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// Overlay rectangle in the destination monitor's physical pixels, so nothing
/// is converted through the window's previous-monitor DPI. `area` is the part
/// of that monitor the taskbar leaves free.
#[cfg(target_os = "windows")]
fn windows_overlay_bounds(
    area_position: PhysicalPosition<i32>,
    area_size: PhysicalSize<u32>,
    scale: f64,
    text_scale: f64,
    logical_width: f64,
    logical_height: f64,
    (overlay_position, along): BarPlace,
) -> (i32, i32, i32, i32) {
    // Grow the window with the text scale; offsets stay DPI-only since the
    // card sits flush against the window's screen-edge side.
    let content_scale = scale * text_scale;
    let width = (logical_width * content_scale).round().max(1.0) as i32;
    let height = (logical_height * content_scale).round().max(1.0) as i32;
    // The middle sits `along` the edge, but the whole window stays on screen.
    let room = (area_size.width as f64 - width as f64).max(0.0);
    let left = area_size.width as f64 * f64::from(along) - width as f64 / 2.0;
    let x = (area_position.x as f64 + left.clamp(0.0, room)).round() as i32;
    let y = match overlay_position {
        OverlayPosition::Top => {
            (area_position.y as f64 + OVERLAY_TOP_OFFSET * scale).round() as i32
        }
        OverlayPosition::Bottom => (area_position.y as f64 + area_size.height as f64
            - height as f64
            - OVERLAY_BOTTOM_OFFSET * scale)
            .round() as i32,
    };

    (x, y, width, height)
}

/// Moves and sizes the overlay in one native SetWindowPos, bypassing tao's
/// current-DPI logical conversion that mislands cross-monitor moves.
#[cfg(target_os = "windows")]
fn place_windows_overlay(
    app_handle: &AppHandle,
    overlay_window: &tauri::webview::WebviewWindow,
    logical_width: f64,
    logical_height: f64,
) -> Result<(), String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER,
    };

    let monitor = get_monitor_with_cursor(app_handle)
        .ok_or_else(|| "failed to determine the monitor containing the cursor".to_string())?;
    let text_scale = windows_text_scale_factor();
    let area = monitor.work_area();
    let (x, y, width, height) = windows_overlay_bounds(
        area.position,
        area.size,
        monitor.scale_factor(),
        text_scale,
        logical_width,
        logical_height,
        bar_place(app_handle),
    );
    let hwnd = overlay_window
        .hwnd()
        .map_err(|error| format!("failed to get overlay window handle: {error}"))?;

    // The resting bar asks every second; it is nearly always in place already.
    let mut at = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut at) }.is_ok()
        && (at.left, at.top, at.right, at.bottom) == (x, y, x + width, y + height)
    {
        return Ok(());
    }

    unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .map_err(|error| format!("failed to set overlay bounds: {error}"))?;
    }

    log::debug!(
        "windows overlay bounds: x={} y={} width={} height={} scale={} text_scale={}",
        x,
        y,
        width,
        height,
        monitor.scale_factor(),
        text_scale
    );
    Ok(())
}

/// Creates the recording overlay window and keeps it hidden by default
#[cfg(not(target_os = "macos"))]
pub fn create_recording_overlay(app_handle: &AppHandle) {
    // On Linux (Wayland), monitor detection often fails, but we don't need exact coordinates
    // for Layer Shell as we use anchors. On other platforms, we require a monitor.
    #[cfg(not(target_os = "linux"))]
    {
        let position = calculate_overlay_position(app_handle, OVERLAY_WIDTH, OVERLAY_HEIGHT);
        if position.is_none() {
            debug!("Failed to determine overlay position, not creating overlay window");
            return;
        }
    }

    // Position starts unset — update_overlay_position() sets the correct
    // LogicalPosition before the overlay is shown.
    let mut builder = WebviewWindowBuilder::new(
        app_handle,
        "recording_overlay",
        tauri::WebviewUrl::App("src/overlay/index.html".into()),
    )
    .title("Recording")
    .resizable(false)
    .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT)
    .shadow(false)
    .maximizable(false)
    .minimizable(false)
    .closable(false)
    .accept_first_mouse(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .transparent(true)
    .focusable(false)
    .focused(false)
    .visible(false);

    if let Some(data_dir) = crate::portable::data_dir() {
        builder = builder.data_directory(data_dir.join("webview"));
    }

    #[allow(unused_variables)]
    match builder.build() {
        Ok(window) => {
            #[cfg(target_os = "linux")]
            {
                // Try to initialize GTK layer shell, ignore errors if compositor doesn't support it
                if init_gtk_layer_shell(&window) {
                    debug!("GTK layer shell initialized for overlay window");
                } else {
                    debug!("GTK layer shell not available, falling back to regular window");
                }
            }

            debug!("Recording overlay window created successfully (hidden)");
        }
        Err(e) => {
            debug!("Failed to create recording overlay window: {}", e);
        }
    }
}

/// Creates the recording overlay panel and keeps it hidden by default (macOS)
#[cfg(target_os = "macos")]
pub fn create_recording_overlay(app_handle: &AppHandle) {
    if let Some((x, y)) = calculate_overlay_position(app_handle, OVERLAY_WIDTH, OVERLAY_HEIGHT) {
        // PanelBuilder creates a Tauri window then converts it to NSPanel.
        // The window remains registered, so get_webview_window() still works.
        match PanelBuilder::<_, RecordingOverlayPanel>::new(app_handle, "recording_overlay")
            .url(WebviewUrl::App("src/overlay/index.html".into()))
            .title("Recording")
            .position(tauri::Position::Logical(tauri::LogicalPosition { x, y }))
            .level(PanelLevel::Status)
            .size(tauri::Size::Logical(tauri::LogicalSize {
                width: OVERLAY_WIDTH,
                height: OVERLAY_HEIGHT,
            }))
            .has_shadow(false)
            .transparent(true)
            .no_activate(true)
            .corner_radius(0.0)
            .style_mask(StyleMask::empty().borderless().nonactivating_panel())
            .with_window(|w| w.decorations(false).transparent(true).focusable(false))
            .collection_behavior(
                CollectionBehavior::new()
                    .can_join_all_spaces()
                    .full_screen_auxiliary(),
            )
            .build()
        {
            Ok(panel) => {
                panel.hide();
            }
            Err(e) => {
                log::error!("Failed to create recording overlay panel: {}", e);
            }
        }
    }
}

fn show_overlay_state(app_handle: &AppHandle, state: &str) {
    // Whether the overlay shows at all is governed by overlay_style; position
    // only chooses Top vs Bottom placement. Checked here (off the main thread)
    // so the common overlay-disabled case never pays for a main-thread hop.
    let settings = settings::get_settings(app_handle);
    if settings.overlay_style == OverlayStyle::None {
        return;
    }

    // The rest queries monitors and the cursor and mutates window geometry. On
    // Linux the monitor/cursor lookups hit GDK/Xlib on the process's shared X11
    // connection, which is only safe from the GTK main thread — running them on
    // a background thread corrupts the connection and hard-crashes the app
    // (issue #227). Hop to the main thread on every platform to keep the
    // geometry path uniform (a no-op cost on Windows, and it also keeps macOS's
    // NSScreen access main-thread-correct). run_on_main_thread runs the closure
    // inline when already on the main thread, so this never deadlocks.
    let handle = app_handle.clone();
    let state = state.to_string();
    let _ = app_handle.run_on_main_thread(move || show_overlay_state_on_main(&handle, &state));
}

fn show_overlay_state_on_main(app_handle: &AppHandle, state: &str) {
    // Size the overlay for this state (compact vs. streaming), then position it.
    let (width, height) = overlay_dimensions(state);
    if let Some(overlay_window) = app_handle.get_webview_window("recording_overlay") {
        // Invalidate any delayed hide still in flight from a previous session
        // (see `hide_recording_overlay`).
        OVERLAY_SHOW_GENERATION.fetch_add(1, Ordering::SeqCst);
        set_shown_state(state);

        #[cfg(target_os = "linux")]
        let shown_with_layer_shell = if LAYER_SHELL_ACTIVE.load(Ordering::SeqCst) {
            let position = settings::get_settings(app_handle).overlay_position;
            match overlay_window.gtk_window() {
                Ok(gtk_window) => {
                    configure_layer_shell_surface(&gtk_window, position, width, height)
                }
                Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
            }
            let _ = overlay_window.show();
            true
        } else {
            false
        };
        #[cfg(not(target_os = "linux"))]
        let shown_with_layer_shell = false;

        if !shown_with_layer_shell {
            let size_started = std::time::Instant::now();
            #[cfg(not(target_os = "windows"))]
            let _ =
                overlay_window.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
            let size_elapsed = size_started.elapsed();

            let pos_started = std::time::Instant::now();
            #[cfg(not(target_os = "windows"))]
            let set_pos_elapsed =
                if let Some((x, y)) = calculate_overlay_position(app_handle, width, height) {
                    let set_pos_started = std::time::Instant::now();
                    let _ = overlay_window
                        .set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
                    set_pos_started.elapsed()
                } else {
                    std::time::Duration::ZERO
                };
            #[cfg(target_os = "windows")]
            let set_pos_elapsed = {
                let set_pos_started = std::time::Instant::now();
                if let Err(error) =
                    place_windows_overlay(app_handle, &overlay_window, width, height)
                {
                    log::error!("Failed to place recording overlay: {error}");
                }
                set_pos_started.elapsed()
            };
            let pos_calc_elapsed = pos_started.elapsed() - set_pos_elapsed;

            let show_started = std::time::Instant::now();
            let _ = overlay_window.show();
            let show_elapsed = show_started.elapsed();

            // On Windows, aggressively re-assert "topmost" in the native Z-order after showing
            #[cfg(target_os = "windows")]
            force_overlay_topmost(&overlay_window);

            // Re-assert bounds after show(): the pre-show move crosses the DPI
            // boundary, and tao's WM_DPICHANGED reflow clobbers the first placement.
            #[cfg(target_os = "windows")]
            if let Err(error) = place_windows_overlay(app_handle, &overlay_window, width, height) {
                log::error!("Failed to re-assert recording overlay position: {error}");
            }

            log::debug!(
                "overlay '{}': set_size={:?} pos_calc={:?} set_pos={:?} show={:?}",
                state,
                size_elapsed,
                pos_calc_elapsed,
                set_pos_elapsed,
                show_elapsed
            );
        }

        let _ = overlay_window.emit("show-overlay", state);
    }
}

/// Notify the visible recording overlay that the input stream has delivered its
/// first sample chunk. Audio feedback uses the same backend readiness signal,
/// but this targeted event is skipped when overlays are disabled.
pub fn emit_recording_ready(app_handle: &AppHandle) {
    if !OVERLAY_ENABLED.load(Ordering::Relaxed) {
        return;
    }

    // Showing the overlay is also queued onto the main thread. Queue readiness
    // there as well so a very fast always-on stream cannot overtake show-overlay
    // and then get reset back to the arming state by the frontend.
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let _ = handle.emit_to("recording_overlay", "recording-ready", ());
    });
}

/// Shows the recording overlay window with fade-in animation
pub fn show_recording_overlay(app_handle: &AppHandle) {
    show_overlay_state(app_handle, "recording");
}

/// Shows the larger streaming overlay that displays live transcription text
pub fn show_streaming_overlay(app_handle: &AppHandle) {
    show_overlay_state(app_handle, "streaming");
}

/// Shows the transcribing overlay window
pub fn show_transcribing_overlay(app_handle: &AppHandle) {
    show_overlay_state(app_handle, "transcribing");
}

/// Shows the processing overlay window
pub fn show_processing_overlay(app_handle: &AppHandle) {
    show_overlay_state(app_handle, "processing");
}

/// How long an overlay notice (a failed paste, recording or transcription)
/// stays up.
const NOTICE_DURATION: std::time::Duration = std::time::Duration::from_millis(3000);

/// A short message where the user is looking: the overlay, not the (usually
/// hidden) main window. Failures still also show the window's toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayNotice {
    /// The text is on the clipboard instead.
    PasteFailed,
    /// Microphone access is turned off.
    MicBlocked,
    /// No microphone was found.
    MicMissing,
    /// The recording could not start for another reason.
    RecordingFailed,
    /// Recognition failed; the recording is kept in History to retry.
    TranscriptionFailed,
    /// The dictation could not be added to its note.
    NoteFailed,
    /// A quick note was added (nothing was pasted).
    NoteAdded,
    /// The voice edit found no selected text.
    NothingSelected,
    /// The voice edit needs its model (or Local Cleanup Files' llama.cpp).
    EditUnavailable,
    /// The voice edit's model failed, was too slow or changed nothing.
    EditFailed,
    /// The selection is longer than the voice edit takes.
    SelectionTooLong,
    /// The window in front runs as administrator, so Windows keeps this app
    /// from typing there; the text is on the clipboard instead.
    AdminWindow,
    /// The highlighted word is a Custom Word now.
    WordAdded,
    /// It already was one.
    WordKnown,
    /// More than a name or term was highlighted.
    NotAWord,
    /// The one-key fix found nothing wrong.
    NothingToFix,
    /// The microphone delivered much less sound than time passed.
    SoundLost,
    /// The latest words of the running meeting are marked.
    MomentMarked,
    /// The mark shortcut found no meeting, or one where nothing was said yet.
    NothingToMark,
    /// A meeting still runs, though nobody spoke for a while.
    MeetingQuiet,
    /// A new recording changed the dictation just pasted.
    LastChanged,
    /// The recording was cancelled; for a moment it can be taken back.
    Cancelled,
}

impl OverlayNotice {
    /// The overlay state name the frontend renders.
    pub fn state(self) -> &'static str {
        match self {
            Self::PasteFailed => "paste-failed",
            Self::MicBlocked => "mic-blocked",
            Self::MicMissing => "mic-missing",
            Self::RecordingFailed => "recording-failed",
            Self::TranscriptionFailed => "transcription-failed",
            Self::NoteFailed => "note-failed",
            Self::NoteAdded => "note-added",
            Self::NothingSelected => "nothing-selected",
            Self::EditUnavailable => "edit-unavailable",
            Self::EditFailed => "edit-failed",
            Self::SelectionTooLong => "selection-too-long",
            Self::AdminWindow => "admin-window",
            Self::WordAdded => "word-added",
            Self::WordKnown => "word-known",
            Self::NotAWord => "not-a-word",
            Self::NothingToFix => "nothing-to-fix",
            Self::SoundLost => "sound-lost",
            Self::MomentMarked => "moment-marked",
            Self::NothingToMark => "nothing-to-mark",
            Self::MeetingQuiet => "meeting-quiet",
            Self::LastChanged => "last-changed",
            Self::Cancelled => "cancelled",
        }
    }

    /// How long it stays up: longer when it has a button to reach.
    pub fn duration(self) -> std::time::Duration {
        match self {
            Self::Cancelled => NOTICE_DURATION * 2,
            _ => NOTICE_DURATION,
        }
    }
}

/// Shows a short notice, then hides it unless a new session has taken the
/// overlay over. With the overlay turned off it just hides the overlay.
pub fn show_notice_overlay(app_handle: &AppHandle, notice: OverlayNotice) {
    if settings::get_settings(app_handle).overlay_style == OverlayStyle::None {
        hide_recording_overlay(app_handle);
        return;
    }
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        show_for(&handle, notice.state(), notice.duration());
    });
}

/// Shows `state`, and hides it after `duration` unless something newer shows.
fn show_for(app_handle: &AppHandle, state: &str, duration: std::time::Duration) {
    show_overlay_state_on_main(app_handle, state);
    let shown = OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst);
    let handle = app_handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(duration);
        if OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst) == shown {
            hide_recording_overlay(&handle);
        }
    });
}

/// Shows how a spoken command went, as a notice does. "Opening" stays until the
/// app's window is there.
pub fn show_command_report(app_handle: &AppHandle, report: Report) {
    if settings::get_settings(app_handle).overlay_style == OverlayStyle::None {
        hide_recording_overlay(app_handle);
        return;
    }
    let duration = match report {
        Report::Opening { .. } => crate::command_runner::OPENS_WITHIN,
        Report::Listening => crate::wake_listener::COMMAND_WITHIN,
        _ => NOTICE_DURATION,
    };
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let _ = handle.emit_to("recording_overlay", "command-report", report);
        show_for(&handle, COMMAND_STATE, duration);
    });
}

/// The same for a result that comes later: a dictation or a card started
/// meanwhile keeps the overlay.
pub fn show_late_command_report(app_handle: &AppHandle, report: Report) {
    if !keeps_overlay(app_handle) {
        show_command_report(app_handle, report);
    }
}

/// Shows the list to choose from, or returns false with the overlay turned off.
pub fn show_command_choice(app_handle: &AppHandle, report: Report) -> bool {
    if settings::get_settings(app_handle).overlay_style == OverlayStyle::None {
        hide_recording_overlay(app_handle);
        return false;
    }
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let _ = handle.emit_to("recording_overlay", "command-report", report);
        show_overlay_state_on_main(&handle, CHOICE_STATE);
    });
    true
}

/// Shows that a timer ended, once nothing else uses the overlay; also with the
/// overlay turned off, because a timer must not pass unnoticed.
pub fn show_time_up(app_handle: &AppHandle, reminder: bool) {
    let handle = app_handle.clone();
    let state = if reminder {
        REMINDER_STATE
    } else {
        TIME_UP_STATE
    };
    let _ = app_handle.run_on_main_thread(move || {
        // A late timer rings while the app still starts; the next call shows it.
        if !is_busy() && crate::bar::page_ready() {
            show_overlay_state_on_main(&handle, state);
        }
    });
}

pub fn hide_time_up(app_handle: &AppHandle) {
    if matches!(shown_state().as_str(), TIME_UP_STATE | REMINDER_STATE) {
        hide_recording_overlay(app_handle);
    }
}

/// Whether `state` is a card that waits for a key or a click.
fn waits_for_answer(state: &str) -> bool {
    matches!(
        state,
        REVIEW_STATE | VOICE_EDIT_STATE | CHOICE_STATE | TIME_UP_STATE | REMINDER_STATE
    )
}

/// Whether the bar shows text the user is still deciding about.
pub fn holds_a_draft() -> bool {
    matches!(shown_state().as_str(), REVIEW_STATE | VOICE_EDIT_STATE)
}

fn keeps_overlay(app_handle: &AppHandle) -> bool {
    waits_for_answer(&shown_state()) || crate::tray::dictation_in_progress(app_handle)
}

/// A notice about something beside the dictation (a word added, a meeting still
/// running): a dictation, or a card waiting for an answer, keeps the overlay.
pub fn show_side_notice(app_handle: &AppHandle, notice: OverlayNotice) {
    if keeps_overlay(app_handle) {
        log::debug!("Not shown over the dictation: {}", notice.state());
        return;
    }
    show_notice_overlay(app_handle, notice);
}

/// Shows the voice edit's preview card: `payload` (the text before and after)
/// first, then the panel. With the overlay turned off nothing shows, and the
/// caller keeps the original.
pub fn show_voice_edit_overlay<P: serde::Serialize + Clone + Send + 'static>(
    app_handle: &AppHandle,
    payload: P,
) -> bool {
    if settings::get_settings(app_handle).overlay_style == OverlayStyle::None {
        return false;
    }
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        let _ = handle.emit_to("recording_overlay", "voice-edit-preview", payload);
        show_overlay_state_on_main(&handle, VOICE_EDIT_STATE);
    });
    true
}

/// Shows the card with a finished dictation and gives it the keyboard. Call
/// from a worker thread.
pub fn show_review_overlay(app_handle: &AppHandle, text: &str) {
    let (shown, wait) = std::sync::mpsc::channel();
    let handle = app_handle.clone();
    let text = text.to_string();
    let _ = app_handle.run_on_main_thread(move || {
        let _ = handle.emit_to("recording_overlay", "review-text", text);
        show_overlay_state_on_main(&handle, REVIEW_STATE);
        set_typing(&handle, true);
        let _ = shown.send(());
    });
    let _ = wait.recv_timeout(std::time::Duration::from_secs(2));
    #[cfg(target_os = "windows")]
    if let Some(window) = app_handle.get_webview_window("recording_overlay") {
        if let Ok(handle) = window.hwnd() {
            crate::target_window::TargetWindow::of(handle).bring_front();
        }
        let webview: &tauri::Webview = window.as_ref();
        let _ = webview.set_focus();
    }
}

/// Whether the card is still up; a new dictation or another notice takes its place.
pub fn is_reviewing() -> bool {
    shown_state() == REVIEW_STATE
}

/// The bar never takes the keyboard again.
pub fn stop_typing(app_handle: &AppHandle) {
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || set_typing(&handle, false));
}

fn set_typing(app_handle: &AppHandle, typing: bool) {
    if let Some(window) = app_handle.get_webview_window("recording_overlay") {
        if let Err(error) = window.set_focusable(typing) {
            log::error!("Failed to change whether the bar takes the keyboard: {error}");
        }
    }
}

/// Updates the overlay window position based on current settings
pub fn update_overlay_position(app_handle: &AppHandle) {
    // Positioning queries monitors/cursor (GDK/Xlib on Linux) and moves the
    // window, so it must run on the main thread — see show_overlay_state.
    let handle = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || update_overlay_position_on_main(&handle));
}

fn update_overlay_position_on_main(app_handle: &AppHandle) {
    if let Some(overlay_window) = app_handle.get_webview_window("recording_overlay") {
        #[cfg(target_os = "linux")]
        if LAYER_SHELL_ACTIVE.load(Ordering::SeqCst) {
            let position = settings::get_settings(app_handle).overlay_position;
            match overlay_window.gtk_window() {
                Ok(gtk_window) => configure_layer_shell_position(&gtk_window, position),
                Err(error) => log::error!("Failed to access GTK overlay window: {error}"),
            }
            return;
        }

        #[cfg(target_os = "windows")]
        {
            let (width, height) = overlay_dimensions(&shown_state());
            if let Err(error) = place_windows_overlay(app_handle, &overlay_window, width, height) {
                log::error!("Failed to update recording overlay position: {error}");
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            // Use the window's current size so centering stays correct whether the
            // overlay is in compact or streaming layout.
            let (width, height) = current_overlay_logical_size(&overlay_window)
                .unwrap_or((OVERLAY_WIDTH, OVERLAY_HEIGHT));
            if let Some((x, y)) = calculate_overlay_position(app_handle, width, height) {
                let _ = overlay_window
                    .set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
            }
        }
    }
}

/// Generation counter bumped every time the overlay is shown. The delayed
/// `hide()` below only unmaps the window if no show happened after it was
/// scheduled, so a hide left over from a finished transcription can never
/// take down the overlay of a session that started in the meantime — e.g. a
/// press the coordinator remembered while the pipeline was busy and started
/// the instant it drained, well inside the 300 ms hide delay.
static OVERLAY_SHOW_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Hides the recording overlay window with fade-out animation
pub fn hide_recording_overlay(app_handle: &AppHandle) {
    // Always hide the overlay regardless of settings - if setting was changed while recording,
    // we still want to hide it properly
    if let Some(overlay_window) = app_handle.get_webview_window("recording_overlay") {
        // Snapshot before doing anything observable, so any show that lands
        // after this point invalidates the delayed hide below.
        let scheduled_at = OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst);
        // Emit event to trigger fade-out animation
        let _ = overlay_window.emit("hide-overlay", ());
        // Hide the window after a short delay to allow animation to complete,
        // unless a newer session has shown the overlay again by then.
        let handle = app_handle.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let stale = move || OVERLAY_SHOW_GENERATION.load(Ordering::SeqCst) != scheduled_at;
            if stale() {
                log::debug!("Skipping stale overlay hide: a newer session is showing the overlay");
                return;
            }
            let rest = bar::wanted(&handle);
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                if stale() {
                    return;
                }
                if rest {
                    show_overlay_state_on_main(&app, RESTING_STATE);
                } else {
                    put_away(&app);
                }
            });
        });
    }
}

fn put_away(app_handle: &AppHandle) {
    set_shown_state("");
    if let Some(window) = app_handle.get_webview_window("recording_overlay") {
        let _ = window.hide();
    }
}

/// Shows or hides the bar between dictations, and keeps it on the screen the
/// mouse is on. Leaves a dictation or a notice alone.
pub fn settle(app_handle: &AppHandle, wanted: bool) {
    let app = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        if is_busy() {
            return;
        }
        #[cfg(target_os = "windows")]
        if dragged_to().is_some() {
            // The page did not see the button come up.
            if !mouse_held() {
                drop_bar(&app);
            }
            return;
        }
        let state = shown_state();
        if !wanted {
            if !state.is_empty() {
                put_away(&app);
            }
        } else if state.is_empty() {
            show_overlay_state_on_main(&app, RESTING_STATE);
        } else if state == RESTING_STATE {
            update_overlay_position_on_main(&app);
        } else if !mouse_over_overlay(&app) {
            bar::close_view(&app);
        }
    });
}

/// Whether the mouse is over the bar's window.
fn mouse_over_overlay(app_handle: &AppHandle) -> bool {
    mouse_over(app_handle, "recording_overlay")
}

/// Whether the mouse is over the window with this label.
pub fn mouse_over(app_handle: &AppHandle, label: &str) -> bool {
    let Some(window) = app_handle.get_webview_window(label) else {
        return false;
    };
    let (Some(mouse), Ok(position), Ok(size)) = (
        input::get_cursor_position(app_handle),
        window.outer_position(),
        window.outer_size(),
    ) else {
        return false;
    };
    is_mouse_within_monitor(mouse, &position, &size)
}

/// Fits the resting bar's window to `view`; false when a dictation took the
/// bar over.
pub fn resize_resting(app_handle: &AppHandle, view: BarView) -> bool {
    if !shown_state().starts_with(RESTING_STATE) {
        return false;
    }
    set_shown_state(view.state());
    update_overlay_position(app_handle);
    true
}

// Cached "overlay is enabled" flag, kept in sync with overlay_style. Avoids
// reading the Tauri store on every audio callback (~24 Hz during recording).
// Defaults to false so the audio path doesn't emit until lib.rs::setup
// populates the cache from initial settings.
static OVERLAY_ENABLED: AtomicBool = AtomicBool::new(false);

/// Tracks whether gtk-layer-shell was successfully initialized (Linux only).
/// Used to skip layer-shell calls when the window is a regular fallback.
#[cfg(target_os = "linux")]
static LAYER_SHELL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Update the cached overlay-enabled flag. Called from `lib.rs` at
/// startup after settings load, and from `change_overlay_style_setting`
/// whenever the user changes whether the overlay is shown.
pub fn update_overlay_enabled_cache(enabled: bool) {
    OVERLAY_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn emit_levels(app_handle: &AppHandle, levels: &[f32]) {
    // Skip emission when the overlay is disabled. The recording_overlay
    // window is created at boot regardless of overlay_style, so without this
    // guard a hidden overlay's WebKit subprocess still
    // processes every event. Each event drives some kind of WebKit
    // C++ allocation that accumulates without bound (mechanism not
    // directly characterized; see issue #1279 for the investigation).
    // For users with `overlay_style: none` (the Linux default) this skip
    // eliminates the upstream driver of that accumulation.
    if !OVERLAY_ENABLED.load(Ordering::Relaxed) {
        return;
    }

    // Throttle to ~30 FPS. Even with the overlay enabled, the raw audio
    // callback fires far faster than the UI needs; capping emission rate
    // cuts the per-frame `eval_script`/IPC volume that drives the wry
    // memory growth in issue #1279 (upstream tauri-apps/wry#1489).
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let last = LAST_MIC_LEVEL_EMIT.load(Ordering::Relaxed);
    if now.saturating_sub(last) < EMIT_THROTTLE_MS {
        return;
    }
    LAST_MIC_LEVEL_EMIT.store(now, Ordering::Relaxed);

    // Target only the overlay window. In Tauri 2 both `AppHandle::emit`
    // and `WebviewWindow::emit` broadcast to all webviews; Tauri's
    // listener filter then skips webviews with no registered listener
    // for the event, so the settings webview never received `mic-level`.
    // But the previous dual-call pattern still produced two `eval_script`
    // calls to the overlay per audio callback (one from each .emit()).
    // `emit_to` with the overlay's window label produces a single
    // eval_script call per callback, cutting the per-callback WebKit
    // dispatch work in half.
    let _ = app_handle.emit_to("recording_overlay", "mic-level", levels);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voice_edit_card_gets_the_large_window() {
        assert!(is_large(VOICE_EDIT_STATE));
        assert!(is_large("streaming"));
        assert!(!is_large("recording"));
        let (width, height) = overlay_dimensions(VOICE_EDIT_STATE);
        assert_eq!(width, OVERLAY_STREAM_WIDTH);
        assert!(height > OVERLAY_STREAM_HEIGHT);
        assert_eq!(
            overlay_dimensions("transcribing"),
            (OVERLAY_WIDTH, OVERLAY_HEIGHT)
        );
    }

    #[test]
    fn only_a_card_waits_for_an_answer() {
        assert!(waits_for_answer(REVIEW_STATE));
        assert!(waits_for_answer(VOICE_EDIT_STATE));
        assert!(waits_for_answer(CHOICE_STATE));
        assert!(waits_for_answer(TIME_UP_STATE));
        assert!(waits_for_answer(REMINDER_STATE));
        for state in [
            "",
            "recording",
            RESTING_STATE,
            OverlayNotice::Cancelled.state(),
        ] {
            assert!(!waits_for_answer(state), "{state}");
        }
    }

    #[test]
    fn the_resting_bar_takes_little_room_until_the_mouse_is_there() {
        let area = |state: &str| {
            let (width, height) = overlay_dimensions(state);
            width * height
        };
        assert!(area(BarView::Small.state()) < area("recording") / 5.0);
        assert_eq!(
            overlay_dimensions(BarView::Hint.state()),
            overlay_dimensions("recording")
        );
        assert!(area(BarView::Menu.state()) > area("recording"));
        for view in [
            BarView::Small,
            BarView::Hint,
            BarView::Menu,
            BarView::Microphones,
        ] {
            assert!(view.state().starts_with(RESTING_STATE));
        }
    }

    #[test]
    fn a_dragged_bar_goes_to_the_nearest_edge() {
        let at = PhysicalPosition::new(-1920, 100);
        let size = PhysicalSize::new(1920, 1000);
        let place = |x: i32, y: i32| place_at((x, y), at, size);
        assert_eq!(place(-1920, 1090), (OverlayPosition::Bottom, 0.0));
        assert_eq!(place(-480, 120), (OverlayPosition::Top, 0.75));
        // Near enough to the middle is the middle.
        assert_eq!(place(-930, 900), (OverlayPosition::Bottom, 0.5));
        // The mouse may leave the free part, over the taskbar for one.
        assert_eq!(place(40, 1180), (OverlayPosition::Bottom, 1.0));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_bar_at_the_end_of_the_edge_stays_on_screen() {
        let bounds = |along: f32| {
            windows_overlay_bounds(
                PhysicalPosition::new(1920, 0),
                PhysicalSize::new(1920, 1040),
                1.0,
                1.0,
                400.0,
                120.0,
                (OverlayPosition::Bottom, along),
            )
            .0
        };
        assert_eq!(bounds(0.0), 1920);
        assert_eq!(bounds(0.25), 2200);
        assert_eq!(bounds(1.0), 3440);
    }

    #[test]
    fn monitor_hit_test_uses_half_open_physical_bounds() {
        let position = PhysicalPosition::new(-2560, -200);
        let size = PhysicalSize::new(2560, 1440);

        assert!(is_mouse_within_monitor((-2560, -200), &position, &size));
        assert!(is_mouse_within_monitor((-1, 1239), &position, &size));
        assert!(!is_mouse_within_monitor((0, 0), &position, &size));
        assert!(!is_mouse_within_monitor((-1, 1240), &position, &size));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_cursor_hit_test_does_not_scale_physical_monitor_bounds() {
        let position = PhysicalPosition::new(1920, 0);
        let size = PhysicalSize::new(3840, 2160);
        let cursor = (5000, 1000);

        assert!(is_mouse_within_monitor(cursor, &position, &size));

        // This is the old mixed-coordinate comparison. It excludes a cursor
        // that is visibly inside a secondary display running at 150%.
        let scale = 1.5;
        let logical_position = PhysicalPosition::new(
            (position.x as f64 / scale) as i32,
            (position.y as f64 / scale) as i32,
        );
        let logical_size = PhysicalSize::new(
            (size.width as f64 / scale) as u32,
            (size.height as f64 / scale) as u32,
        );
        assert!(!is_mouse_within_monitor(
            cursor,
            &logical_position,
            &logical_size
        ));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_use_destination_monitor_scale() {
        let monitor_position = PhysicalPosition::new(1920, 0);
        let monitor_size = PhysicalSize::new(3840, 2160);

        assert_eq!(
            windows_overlay_bounds(
                monitor_position,
                monitor_size,
                1.5,
                1.0,
                OVERLAY_WIDTH,
                OVERLAY_HEIGHT,
                (OverlayPosition::Bottom, 0.5),
            ),
            (3648, 2070, 384, 75)
        );
        assert_eq!(
            windows_overlay_bounds(
                monitor_position,
                monitor_size,
                1.5,
                1.0,
                OVERLAY_WIDTH,
                OVERLAY_HEIGHT,
                (OverlayPosition::Top, 0.5),
            ),
            (3648, 6, 384, 75)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_support_negative_monitor_origins() {
        assert_eq!(
            windows_overlay_bounds(
                PhysicalPosition::new(-2560, -200),
                PhysicalSize::new(2560, 1440),
                1.25,
                1.0,
                OVERLAY_STREAM_WIDTH,
                OVERLAY_STREAM_HEIGHT,
                (OverlayPosition::Bottom, 0.5),
            ),
            (-1530, 1078, 500, 150)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_overlay_bounds_grow_with_text_scale_without_moving_the_anchored_edge() {
        let monitor_position = PhysicalPosition::new(-2560, -200);
        let monitor_size = PhysicalSize::new(2560, 1440);

        let (x, y, width, height) = windows_overlay_bounds(
            monitor_position,
            monitor_size,
            1.25,
            1.1,
            OVERLAY_STREAM_WIDTH,
            OVERLAY_STREAM_HEIGHT,
            (OverlayPosition::Bottom, 0.5),
        );
        // 400x120 logical at 1.25 DPI x 1.1 text, still centered horizontally.
        assert_eq!((x, y, width, height), (-1555, 1063, 550, 165));
        // Bottom edge unchanged from the 1.0 case above (1078 + 150).
        assert_eq!(y + height, 1228);

        let (_, top_y, _, _) = windows_overlay_bounds(
            monitor_position,
            monitor_size,
            1.25,
            1.1,
            OVERLAY_STREAM_WIDTH,
            OVERLAY_STREAM_HEIGHT,
            (OverlayPosition::Top, 0.5),
        );
        // Top offset rides the DPI scale alone, so the top edge doesn't move.
        assert_eq!(top_y, -195);
    }
}
