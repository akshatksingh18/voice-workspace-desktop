//! Spoken timers, alarms and reminders in the app: keeps the running ones in
//! `timers.json`, rings when one ends, and tells the bar and the Commands page.

use crate::meeting::runtime::MeetingManager;
use crate::overlay;
use crate::voice_command::reminders::When;
use crate::voice_command::run::Reminded;
use crate::voice_command::timers::{Cancelled, Kind, Ringing, Timer, Timers, Which};
use log::{debug, error, warn};
use serde::Serialize;
use specta::Type;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// The sound stops after this; what has ended stays on the screen.
const SOUNDS_FOR: Duration = Duration::from_secs(60);
/// Between two chimes.
const PAUSE: Duration = Duration::from_secs(1);
/// A computer that slept is noticed this soon.
const LOOK_EVERY: Duration = Duration::from_secs(1);
const ONE_MORE: Duration = Duration::from_secs(60);
/// An alarm or a reminder put off.
const LATER: Duration = Duration::from_secs(10 * 60);

struct State {
    timers: Timers,
    /// The ones that ended and were not answered yet, the oldest first.
    ringing: VecDeque<Ringing>,
}

static STATE: Mutex<State> = Mutex::new(State {
    timers: Timers::new(),
    ringing: VecDeque::new(),
});
/// Wakes the watching thread when something changed.
static CHANGED: Condvar = Condvar::new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn millis(length: Duration) -> u64 {
    u64::try_from(length.as_millis()).unwrap_or(u64::MAX)
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    crate::portable::app_data_dir(app)
        .map(|folder| folder.join("timers.json"))
        .ok()
}

/// Saves, unless the change was only to what rings, and tells everyone.
fn changed(app: &AppHandle, state: MutexGuard<'static, State>, save: bool) {
    if save {
        let written = file(app).map(|path| std::fs::write(path, state.timers.to_json()));
        if !matches!(written, Some(Ok(()))) {
            warn!("The timers could not be saved, so a restart loses them");
        }
    }
    drop(state);
    CHANGED.notify_all();
    let _ = app.emit("timers-changed", ());
}

/// Loads the saved timers and rings them for as long as the app runs.
pub fn watch(app: &AppHandle) {
    if !cfg!(target_os = "windows") {
        return;
    }
    if let Some(saved) = file(app).and_then(|path| std::fs::read_to_string(path).ok()) {
        state().timers = Timers::from_json(&saved);
    }
    let app = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("timers".into())
        .spawn(move || {
            let mut sounding = None;
            loop {
                look(&app, &mut sounding);
            }
        })
    {
        error!("Failed to start the timers thread: {e}");
    }
}

/// One turn of the thread: takes out what has ended, rings, or waits.
/// `sounding` is the one that rings and when its first chime began.
fn look(app: &AppHandle, sounding: &mut Option<(Ringing, Instant)>) {
    let mut state = state();
    let ended = state.timers.take_ended(now());
    if !ended.is_empty() {
        debug!("Timers ended: {}", ended.len());
        state.ringing.extend(ended);
        return changed(app, state, true);
    }
    let Some(ringing) = state.ringing.front().cloned() else {
        *sounding = None;
        let next = state
            .timers
            .running()
            .first()
            .map(|timer| timer.left(now()));
        // Woken by any change; without a timer there is nothing to wait for.
        match next {
            Some(left) => drop(CHANGED.wait_timeout(state, left.min(LOOK_EVERY))),
            None => drop(CHANGED.wait(state)),
        }
        return;
    };
    drop(state);

    // The microphone would hear it, and the bar is in use.
    if crate::tray::dictation_in_progress(app) {
        return std::thread::sleep(PAUSE / 4);
    }
    if !crate::notch::shows_ringing(app) {
        overlay::show_time_up(app, ringing.kind() == Kind::Reminder);
    }
    // Each one sounds for its own minute.
    let began = match sounding {
        Some((rung, began)) if *rung == ringing => *began,
        _ => Instant::now(),
    };
    *sounding = Some((ringing.clone(), began));
    let goes_on = || {
        self::state().ringing.front() == Some(&ringing) && !crate::tray::dictation_in_progress(app)
    };
    // A meeting records what the computer plays, so it hears one chime only.
    let sounds = if in_meeting(app) {
        began.elapsed() < PAUSE
    } else {
        began.elapsed() < SOUNDS_FOR
    };
    if sounds {
        if let Err(e) = crate::audio_feedback::play_chime(app, goes_on) {
            debug!("The timer could not sound: {e}");
        }
    }
    let state = self::state();
    if state.ringing.front() == Some(&ringing) {
        drop(CHANGED.wait_timeout(state, PAUSE));
    }
}

fn in_meeting(app: &AppHandle) -> bool {
    app.try_state::<MeetingManager>()
        .is_some_and(|meetings| meetings.status().is_some())
}

/// False when too many are running already.
pub fn start(app: &AppHandle, length: Duration) -> bool {
    let mut state = state();
    let started = state.timers.start(length, now()).is_some();
    changed(app, state, started);
    started
}

/// Sets a reminder, or an alarm without text.
pub fn remind(app: &AppHandle, text: &str, when: When) -> Reminded {
    let Some(at) = when.moment(&chrono::Local::now()) else {
        return Reminded::Passed;
    };
    let mut state = state();
    let set = state.timers.remind(text, at, now()).is_some();
    changed(app, state, set);
    if set {
        Reminded::At(at)
    } else {
        Reminded::TooMany
    }
}

/// What is left of the next timer to end, and how many run.
pub fn left() -> Option<(Duration, usize)> {
    let state = state();
    let next = state.timers.of(Kind::Timer).next()?;
    Some((next.left(now()), state.timers.of(Kind::Timer).count()))
}

/// Whether a timer runs, and whether anything rings.
pub fn at_work() -> (bool, bool) {
    let state = state();
    let runs = state.timers.of(Kind::Timer).next().is_some();
    (runs, !state.ringing.is_empty())
}

pub fn cancel(app: &AppHandle, which: &Which) -> Cancelled {
    let mut state = state();
    let cancelled = state.timers.cancel(which);
    let save = matches!(cancelled, Cancelled::One(_));
    changed(app, state, save);
    cancelled
}

/// How many there were, with the ones that rang.
pub fn cancel_all(app: &AppHandle, kind: Kind) -> usize {
    let mut state = state();
    let mut count = state.timers.cancel_all(kind);
    while take_ringing(app, &mut state, Some(kind)).is_some() {
        count += 1;
    }
    changed(app, state, true);
    count
}

/// Stops the one that rings; false when none of this kind does.
pub fn stop_ringing(app: &AppHandle, kind: Option<Kind>) -> bool {
    stop(app, kind).is_some()
}

fn stop(app: &AppHandle, kind: Option<Kind>) -> Option<Ringing> {
    let mut state = state();
    let stopped = take_ringing(app, &mut state, kind)?;
    changed(app, state, false);
    Some(stopped)
}

/// Takes out the oldest that rings, and its card when that is the one shown.
fn take_ringing(app: &AppHandle, state: &mut State, kind: Option<Kind>) -> Option<Ringing> {
    let mut all = state.ringing.iter();
    let place = all.position(|one| kind.is_none_or(|kind| one.kind() == kind))?;
    if place == 0 {
        overlay::hide_time_up(app);
    }
    state.ringing.remove(place)
}

/// A running timer, for the interface.
#[derive(Clone, Debug, Serialize, Type)]
pub struct RunningTimer {
    /// Unix milliseconds.
    ends_at: i64,
    length_ms: u64,
    /// What to be reminded of; empty for an alarm, nothing for a timer.
    text: Option<String>,
}

/// A timer that has ended.
#[derive(Clone, Debug, Serialize, Type)]
pub struct EndedTimer {
    ends_at: i64,
    length_ms: u64,
    text: Option<String>,
    /// How late it rings, after a restart or a sleep.
    late_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Type)]
pub struct TimerList {
    /// The next to end first.
    running: Vec<RunningTimer>,
    ringing: Option<EndedTimer>,
}

#[tauri::command]
#[specta::specta]
pub fn timers() -> TimerList {
    let state = state();
    TimerList {
        running: state
            .timers
            .running()
            .iter()
            .map(|timer: &Timer| RunningTimer {
                ends_at: timer.ends_at(),
                length_ms: millis(timer.length()),
                text: timer.text().map(str::to_string),
            })
            .collect(),
        ringing: state.ringing.front().map(|ringing| EndedTimer {
            ends_at: ringing.ends_at,
            length_ms: millis(ringing.length),
            text: ringing.text.clone(),
            late_ms: ringing.late.map(millis),
        }),
    }
}

/// Cancels the running timer that ends then.
#[tauri::command]
#[specta::specta]
pub fn cancel_timer(app: AppHandle, ends_at: i64) {
    let mut state = state();
    let save = state.timers.remove(ends_at);
    changed(&app, state, save);
}

/// The answer to a timer that rings: stop, or again a little later.
#[tauri::command]
#[specta::specta]
pub fn answer_timer(app: AppHandle, later: bool) {
    let Some(rang) = stop(&app, None).filter(|_| later) else {
        return;
    };
    match rang.text {
        None => drop(start(&app, ONE_MORE)),
        Some(text) => drop(remind(&app, &text, When::In(LATER))),
    }
}
