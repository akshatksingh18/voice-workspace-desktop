//! The step-by-step helper: the user says what they want done in the window in
//! front, and the app does it one visible step at a time. The rules are in
//! `architecture.md`: `rules.rs` decides what is allowed, `steps.rs` goes from
//! step to step, `said.rs` reads what was asked, `ask.rs` asks the model when
//! that is not enough, `window.rs` reads and uses the
//! window, and `hands.rs` notices the user, whose hands stop it.
//!
//! The card's window covers the screen but is cut down to the card and the
//! frame around the control in use. What was asked, what the window holds and
//! the steps live only in [`SESSION`]: never logged or saved, and gone when
//! the card closes.

#![cfg_attr(not(windows), allow(dead_code))]

mod ask;
mod hands;
mod rules;
mod said;
mod steps;
#[cfg(windows)]
mod window;

use crate::local_cleanup_server::STEPS;
use crate::local_model::{LocalModel, LocalModelStatus};
use crate::managers::transcription::TranscriptionManager;
use crate::pinned_download::Pin;
use crate::screen_ask::{self, Area, AreaShare};
use crate::target_window::TargetWindow;
use crate::voice_command::run::Report;
use crate::{overlay, tray};
use hands::Hands;
use log::{info, warn};
use serde::Serialize;
use specta::Type;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use steps::{Change, End, Step};
use tauri::{AppHandle, Emitter, Manager};

/// The model's folder under the app's data folder.
pub const FOLDER: &str = "step-helper";
pub const MODEL_FILE: &str = "Qwen3.5-4B-Q4_K_M.gguf";
/// Qwen3.5 4B (Apache-2.0). The 2B that answers questions about the screen
/// carried out almost none of the lab's tasks (`scripts/agent-steps`).
const PINS: [Pin; 1] = [Pin {
    url: concat!(
        "https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/resolve/",
        "8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf"
    ),
    file: MODEL_FILE,
    size: 3_032_091_584,
    sha256: "217002fa8008ef4fc6d548353a3aebef055a96e6ff8e0e2c0953ef8254a89c14",
}];
static LOCAL: LocalModel = LocalModel::new(
    "Step helper",
    FOLDER,
    &PINS,
    &STEPS,
    "step-helper-download-progress",
    ask::nothing,
);

/// The shortcut; it has no keys until the user picks some.
pub const BINDING: &str = "step_helper";
const WINDOW: &str = "step_helper";
/// Tells the page that [`StepHelperView`] changed.
const CHANGED: &str = "step-helper-changed";

/// A step is shown this long before it is done, so that it can be stopped.
const SHOWN: Duration = Duration::from_millis(250);
/// A window takes a moment to show what a step changed.
const SETTLES: Duration = Duration::from_millis(600);
/// How often it looks whether what was asked for next is there already.
const LOOKS_AGAIN: Duration = Duration::from_millis(100);
/// Before that the window can still be the one from before a press.
const CHANGES_WITHIN: Duration = Duration::from_millis(300);
const APPEARS_WITHIN: Duration = Duration::from_secs(2);
/// A dialog that closes leaves no window in front for a moment.
const LOOKS: usize = 4;
/// Per answer, with the model still loading.
const LIMIT: Duration = Duration::from_secs(120);
const ANSWERS_WITHIN: Duration = Duration::from_secs(60);
/// The hands are off once nothing moved for this long.
const RESTS: Duration = Duration::from_millis(250);
const RESTS_WITHIN: Duration = Duration::from_secs(6);
/// What stops it can be the key or the click that would then close the list of
/// what it did.
const SAME_PRESS: Duration = Duration::from_millis(600);
const CLOSES_AFTER: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "stage", rename_all = "kebab-case")]
pub enum StepHelperStage {
    Listening,
    Thinking,
    Doing { step: Step },
    Asking { step: Step },
    Finished { end: End },
}

/// What the page shows.
#[derive(Debug, Clone, Serialize, Type)]
pub struct StepHelperView {
    stage: StepHelperStage,
    /// Empty until it was heard.
    request: String,
    /// What it did so far.
    steps: Vec<Step>,
    /// Where the window it works in is.
    place: Option<AreaShare>,
    /// The control in use.
    frame: Option<AreaShare>,
    /// What it changed can be put back.
    can_put_back: bool,
    /// What it could use here, when nothing fitted.
    names: Vec<String>,
}

struct Session {
    id: u64,
    target: Option<TargetWindow>,
    stage: StepHelperStage,
    request: String,
    steps: Vec<Step>,
    /// What it changed; until a request is known, what the one before did.
    changes: Vec<Change>,
    names: Vec<String>,
    /// The screen it is on.
    screen: Option<Area>,
    /// These three within that screen.
    place: Option<Area>,
    frame: Option<Area>,
    card: Option<Area>,
    /// While it works; none while it listens or asks.
    hands: Option<Hands>,
    /// The answer to what it asks.
    yes: Option<bool>,
    stopped: bool,
    finished: Option<Instant>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static IDS: AtomicU64 = AtomicU64::new(0);

fn session() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Its card shows.
pub fn is_open() -> bool {
    session().is_some()
}

/// It listens or works, so nothing else said now is a command.
pub fn is_busy() -> bool {
    session()
        .as_ref()
        .is_some_and(|open| open.finished.is_none())
}

/// Changes the session `id`, unless it was closed or replaced meanwhile.
fn change(app: &AppHandle, id: u64, change: impl FnOnce(&mut Session)) -> bool {
    let cut = {
        let mut open = session();
        let Some(open) = open.as_mut().filter(|open| open.id == id) else {
            return false;
        };
        let before = (open.frame, open.card);
        change(open);
        let after = (open.frame, open.card);
        (before != after).then_some(after)
    };
    if let Some((frame, Some(card))) = cut {
        screen_ask::cut_window(app, WINDOW, Some((frame, card)));
    }
    let _ = app.emit_to(WINDOW, CHANGED, ());
    true
}

/// What a key or a click for the helper does now.
#[derive(Debug, PartialEq, Eq)]
enum Press {
    Nothing,
    EndListening,
    Stop,
    Close,
    Start,
}

fn on_escape(stage: &StepHelperStage, finished_for: Option<Duration>) -> Press {
    match (stage, finished_for) {
        (_, Some(time)) if time < SAME_PRESS => Press::Nothing,
        (_, Some(_)) | (StepHelperStage::Listening, None) => Press::Close,
        _ => Press::Stop,
    }
}

fn on_shortcut(stage: &StepHelperStage, finished_for: Option<Duration>) -> Press {
    match (stage, finished_for) {
        (StepHelperStage::Listening, None) => Press::EndListening,
        _ => match on_escape(stage, finished_for) {
            Press::Close => Press::Start,
            press => press,
        },
    }
}

fn press(app: &AppHandle, meaning: fn(&StepHelperStage, Option<Duration>) -> Press) -> Press {
    let (press, id) = {
        let mut open = session();
        let Some(open) = open.as_mut() else {
            return Press::Start;
        };
        let press = meaning(&open.stage, open.finished.map(|at| at.elapsed()));
        if press == Press::Stop {
            open.stopped = true;
        }
        (press, open.id)
    };
    match press {
        Press::EndListening => {
            change(app, id, |open| open.stage = StepHelperStage::Thinking);
        }
        Press::Close => close(app),
        _ => {}
    }
    press
}

/// Escape, and the card's Stop and Close buttons.
pub fn escape(app: &AppHandle) {
    press(app, on_escape);
}

/// The shortcut: starts it, ends what is being said, or stops it.
pub fn shortcut(app: &AppHandle) {
    // A dictation has the microphone and Escape until it is done.
    if press(app, on_shortcut) != Press::Start || tray::dictation_in_progress(app) {
        return;
    }
    if !start(app, None) {
        overlay::show_command_report(app, Report::NoScreenModel);
    }
}

/// Works in the window that is in front now; without a request it listens for
/// one first. False where the app cannot do it.
pub fn start(app: &AppHandle, request: Option<String>) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let target = TargetWindow::front();
    screen_ask::close(app);
    let id = IDS.fetch_add(1, Ordering::SeqCst) + 1;
    let mut open = session();
    let before = open.take();
    // "Undo that" can only be about the same window.
    let changes = match &before {
        Some(before) if before.target == target => before.changes.clone(),
        _ => Vec::new(),
    };
    *open = Some(Session {
        id,
        target,
        stage: match request {
            Some(_) => StepHelperStage::Thinking,
            None => StepHelperStage::Listening,
        },
        request: request.clone().unwrap_or_default(),
        steps: Vec::new(),
        changes,
        names: Vec::new(),
        screen: None,
        place: None,
        frame: None,
        card: None,
        hands: None,
        yes: None,
        stopped: false,
        finished: None,
    });
    drop(open);
    if before.is_some() {
        LOCAL.forget_soon(app);
    }
    screen_ask::take_escape(app);
    if request.is_none() {
        app.state::<Arc<TranscriptionManager>>()
            .initiate_model_load();
    }
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = open_window(&app, id, target) {
            warn!("Step helper: no window ({error})");
            close(&app);
            return;
        }
        #[cfg(windows)]
        work::work(&app, id, target, request);
    });
    true
}

/// Closes the card, stops what is under way and forgets it.
pub fn close(app: &AppHandle) {
    if session().take().is_none() {
        return;
    }
    LOCAL.forget_soon(app);
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
    screen_ask::take_escape(app);
}

fn finish(app: &AppHandle, id: u64, end: End) {
    let mut done = 0;
    let shown = change(app, id, |open| {
        done = open.steps.len();
        open.stage = StepHelperStage::Finished { end };
        open.frame = None;
        open.hands = None;
        open.finished = Some(Instant::now());
    });
    // Never what was asked or done.
    info!("Step helper: {done} steps, {end:?}");
    if !shown {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(CLOSES_AFTER);
        if session().as_ref().is_some_and(|open| open.id == id) {
            close(&app);
        }
    });
}

/// Puts the card's window over the screen that `target` is on. The page asks
/// for [`step_helper_view`] once it is there, and that shows it.
fn open_window(app: &AppHandle, id: u64, target: Option<TargetWindow>) -> Result<(), String> {
    let place = target.and_then(area_of);
    let monitor = place
        .and_then(|place| {
            let middle = (place.x + place.width / 2, place.y + place.height / 2);
            overlay::get_monitor_at(app, middle)
        })
        .or_else(|| overlay::get_monitor_with_cursor(app))
        .ok_or("no screen")?;
    let window = match app.get_webview_window(WINDOW) {
        Some(window) => window,
        None => overlay::page_window(
            app,
            WINDOW,
            "src/step-helper/index.html",
            "Step-by-step helper",
        )
        .build()
        .map_err(|e| e.to_string())?,
    };
    let (at, size) = (*monitor.position(), *monitor.size());
    let _ = window.set_position(at);
    // Twice: moving to a screen with another scale changes the size.
    let _ = window.set_size(size);
    let _ = window.set_size(size);
    // Until the page tells where the card is, every click goes through.
    let nothing = Area {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    screen_ask::cut_window(app, WINDOW, Some((None, nothing)));
    let screen = Area {
        x: at.x,
        y: at.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    let open = change(app, id, |open| {
        open.screen = Some(screen);
        open.place = place.map(|place| within(place, screen));
    });
    if !open {
        // Closed while its window was being made.
        let replaced = is_open();
        if !replaced {
            let _ = window.destroy();
        }
        return Err("closed".into());
    }
    Ok(())
}

/// The same place, counted from the screen's corner.
fn within(area: Area, screen: Area) -> Area {
    Area {
        x: area.x - screen.x,
        y: area.y - screen.y,
        ..area
    }
}

#[cfg(windows)]
fn area_of(window: TargetWindow) -> Option<Area> {
    window::area_of(window)
}

#[cfg(not(windows))]
fn area_of(_: TargetWindow) -> Option<Area> {
    None
}

/// The thread that hears the request and carries it out.
#[cfg(windows)]
mod work {
    use super::ask::{self, Plan};
    use super::hands::{self, LOOK_EVERY};
    use super::rules::{judge, off_limits, Act, Control, Verdict};
    use super::steps::{self, Blocked, Desk, Seen};
    use super::window::{self, Window};
    use super::*;

    pub fn work(app: &AppHandle, id: u64, target: Option<TargetWindow>, request: Option<String>) {
        let end = match carry_out(app, id, target, request) {
            Ok(end) | Err(end) => end,
        };
        finish(app, id, end);
    }

    fn carry_out(
        app: &AppHandle,
        id: u64,
        target: Option<TargetWindow>,
        request: Option<String>,
    ) -> Result<End, End> {
        let target = allowed(target)?;
        let (request, unsure) = match request {
            Some(request) => (request, false),
            None => {
                let reader = app.clone();
                std::thread::spawn(move || read_ahead(&reader, id, target));
                listen(app, id)?
            }
        };
        let before = take_changes(id);
        let request = said::in_digits(&request);
        let mut helper = Helper::new(app, id, target, request)?;
        helper.unsure = unsure;
        if !before.is_empty() && said::asks_to_put_back(&helper.request) {
            return Ok(steps::put_back(&mut helper, &before));
        }
        Ok(steps::run(&mut helper))
    }

    /// Puts back what the session's request had changed.
    pub fn put_back(app: &AppHandle, id: u64, target: Option<TargetWindow>) {
        let changes = take_changes(id);
        let end = allowed(target)
            .and_then(|target| Helper::new(app, id, target, String::new()))
            .map(|mut helper| steps::put_back(&mut helper, &changes));
        let (Ok(end) | Err(end)) = end;
        finish(app, id, end);
    }

    fn take_changes(id: u64) -> Vec<steps::Change> {
        let mut open = session();
        let open = open.as_mut().filter(|open| open.id == id);
        open.map(|open| std::mem::take(&mut open.changes))
            .unwrap_or_default()
    }

    fn allowed(target: Option<TargetWindow>) -> Result<TargetWindow, End> {
        let target = target.ok_or(End::NothingToUse)?;
        if target.process() == std::process::id()
            || crate::target_window::front_blocks_input()
            || off_limits(&window::place_of(target), &[])
        {
            return Err(End::OffLimits);
        }
        Ok(target)
    }

    /// The model reads the window while the user still speaks, so that only
    /// the request is new to it then. Not while it is not loaded: loading takes
    /// the memory and the processor that the speech needs.
    fn read_ahead(app: &AppHandle, id: u64, target: TargetWindow) {
        if STEPS.endpoint().is_none() || !LOCAL.ready(app) {
            return;
        }
        let Ok(seen) = Window::new(target).map(|mut window| window.look()) else {
            return;
        };
        let (Ok(seen), Ok(data_dir)) = (seen, crate::local_model::data_dir(app)) else {
            return;
        };
        if off_limits(&seen.place, &seen.controls) || is_stopped(id) {
            return;
        }
        let started = Instant::now();
        let body = ask::ahead(&seen);
        let read = tauri::async_runtime::block_on(LOCAL.send(&data_dir, &body, LIMIT));
        info!(
            "Step helper: {} controls, {} in {} ms",
            seen.controls.len(),
            if read.is_ok() {
                "read ahead"
            } else {
                "not read"
            },
            started.elapsed().as_millis()
        );
        if is_stopped(id) {
            // The card's closing may have come before it.
            LOCAL.forget_soon(app);
        }
    }

    /// What was said, and whether it was heard over other sound.
    fn listen(app: &AppHandle, id: u64) -> Result<(String, bool), End> {
        let listening = || {
            let open = session();
            let open = open.as_ref().filter(|open| open.id == id)?;
            Some(open.stage == StepHelperStage::Listening)
        };
        let heard = || {
            change(app, id, |open| open.stage = StepHelperStage::Thinking);
        };
        // The microphone sets its thread up in a way that reading windows
        // cannot use, so it gets a thread of its own.
        let said = std::thread::scope(|scope| {
            scope
                .spawn(|| screen_ask::hear(app, WINDOW, listening, heard))
                .join()
        });
        let said = said
            .unwrap_or_else(|_| Err("listening failed".into()))
            .map_err(|error| {
                warn!("Step helper: no microphone ({error})");
                End::NoMicrophone
            })?
            .ok_or(End::NothingHeard)?;
        change(app, id, |open| open.request = said.words.clone());
        Ok((said.words, said.over_sound))
    }

    /// Stopped, closed or replaced; also looks at the hands right now.
    fn is_stopped(id: u64) -> bool {
        let mut open = session();
        let Some(open) = open.as_mut().filter(|open| open.id == id) else {
            return true;
        };
        if let Some(hands) = &mut open.hands {
            open.stopped |= hands.moved(&hands::input());
        }
        open.stopped
    }

    /// Notices a short press or click between the steps' own checks.
    fn watch(id: u64) {
        loop {
            std::thread::sleep(LOOK_EVERY);
            let over = is_stopped(id);
            let finished = session()
                .as_ref()
                .is_none_or(|open| open.finished.is_some());
            if over || finished {
                return;
            }
        }
    }

    /// False when it was stopped meanwhile.
    fn wait(id: u64, time: Duration) -> bool {
        let started = Instant::now();
        while started.elapsed() < time {
            if is_stopped(id) {
                return false;
            }
            std::thread::sleep(LOOK_EVERY);
        }
        true
    }

    /// Waits until the hands rest; from then on they stop it.
    fn take_hands_off(id: u64) -> bool {
        let started = Instant::now();
        let mut hands = Hands::new(hands::input());
        let mut still_since = started;
        while started.elapsed() < RESTS_WITHIN {
            if is_stopped(id) {
                return false;
            }
            let now = hands::input();
            if hands.moved(&now) {
                hands = Hands::new(now);
                still_since = Instant::now();
            } else if still_since.elapsed() >= RESTS {
                return match session().as_mut().filter(|open| open.id == id) {
                    Some(open) => {
                        open.hands = Some(hands);
                        true
                    }
                    None => false,
                };
            }
            std::thread::sleep(LOOK_EVERY);
        }
        false
    }

    struct Helper<'a> {
        app: &'a AppHandle,
        id: u64,
        request: String,
        /// It was heard over other sound, so its words may be wrong.
        unsure: bool,
        /// What is left of the request while it needs no model.
        unread: Option<String>,
        target: TargetWindow,
        window: Window,
        /// Something was done since the window was last looked at.
        acted: bool,
    }

    impl<'a> Helper<'a> {
        /// From here on the user's hands stop it.
        fn new(
            app: &'a AppHandle,
            id: u64,
            target: TargetWindow,
            request: String,
        ) -> Result<Self, End> {
            // `watch` only looks while there are hands to compare with.
            std::thread::spawn(move || watch(id));
            if !take_hands_off(id) {
                return Err(End::Stopped);
            }
            let window = Window::new(target).map_err(|error| {
                warn!("Step helper: no access to windows ({:?})", error.code());
                End::NothingToUse
            })?;
            Ok(Self {
                app,
                id,
                unread: Some(request.clone()),
                request,
                unsure: false,
                target,
                window,
                acted: false,
            })
        }

        fn stage(&self, stage: StepHelperStage, index: Option<usize>) {
            let frame = index.and_then(|index| self.window.area(index));
            change(self.app, self.id, |open| {
                open.frame = frame
                    .zip(open.screen)
                    .map(|(frame, screen)| within(frame, screen));
                open.stage = stage;
            });
        }

        /// Opens a list for a moment, framed, to see what can be picked.
        fn open_to_read(&self, index: usize, seen: &mut Seen) -> bool {
            let pick = Act::Pick(String::new());
            if is_stopped(self.id)
                || judge(&seen.place, &seen.controls[index], &pick, false) == Verdict::Never
            {
                return false;
            }
            self.stage(StepHelperStage::Thinking, Some(index));
            let options = self.window.open_to_read(index);
            let found = !options.is_empty();
            seen.controls[index].options = options;
            found
        }

        fn ask(&self, seen: &Seen, settled: &[bool], done: &[String]) -> Option<Plan> {
            let body = ask::body(&self.request, seen, settled, done);
            let data_dir = crate::local_model::data_dir(self.app).ok()?;
            let id = self.id;
            let started = Instant::now();
            // Dropping the request makes the server give up on it.
            let reply = tauri::async_runtime::block_on(async {
                let asked = async {
                    // The rules on their own first: the server can then go back
                    // to where they end, and never reads them again.
                    if STEPS.endpoint().is_none() {
                        LOCAL.begin(&data_dir, LIMIT).await?;
                    }
                    LOCAL.send(&data_dir, &body, LIMIT).await
                };
                tokio::select! {
                    reply = asked => Some(reply),
                    () = async {
                        while !is_stopped(id) {
                            tokio::time::sleep(LOOK_EVERY).await;
                        }
                    } => None,
                }
            })?;
            info!(
                "Step helper: {} controls, answered in {} ms",
                seen.controls.len(),
                started.elapsed().as_millis()
            );
            match reply {
                Ok(reply) => ask::plan(&reply, &self.request, seen),
                Err(error) => {
                    warn!("{error}");
                    None
                }
            }
        }
    }

    impl Desk for Helper<'_> {
        fn look(&mut self) -> Result<Seen, Blocked> {
            let place = window::area_of(self.target);
            change(self.app, self.id, |open| {
                open.stage = StepHelperStage::Thinking;
                open.frame = None;
                if let (Some(place), Some(screen)) = (place, open.screen) {
                    open.place = Some(within(place, screen));
                }
            });
            if std::mem::take(&mut self.acted) {
                let acted = Instant::now();
                if self.unread.is_some() {
                    wait(self.id, CHANGES_WITHIN);
                }
                while let Some(unread) = &self.unread {
                    if acted.elapsed() > APPEARS_WITHIN || !wait(self.id, LOOKS_AGAIN) {
                        break;
                    }
                    if let Ok(seen) = self.window.look() {
                        if said::read(unread, &seen).is_some() {
                            return Ok(seen);
                        }
                    }
                }
                if self.unread.is_none() {
                    wait(self.id, SETTLES);
                }
            }
            let mut looks = 1;
            loop {
                match self.window.look() {
                    Err(Blocked::OtherWindow | Blocked::NothingToUse)
                        if looks < LOOKS && wait(self.id, SETTLES) =>
                    {
                        looks += 1
                    }
                    seen => return seen,
                }
            }
        }

        fn is_own_text(&self, index: usize) -> bool {
            self.window.is_own_text(index)
        }

        fn think(&mut self, seen: &Seen, settled: &[bool], done: &[String]) -> Result<Plan, End> {
            let names = steps::names(seen);
            change(self.app, self.id, |open| open.names = names);
            let mut seen = seen.clone();
            let unread = self.unread.take();
            let mut read = unread.as_ref().and_then(|unread| said::read(unread, &seen));
            if let Some(unread) = unread.filter(|_| read.is_none()) {
                let mut opened = said::lists_to_open(&unread, &seen);
                opened.retain(|index| self.open_to_read(*index, &mut seen));
                if !opened.is_empty() {
                    read = said::read(&unread, &seen);
                    for index in opened {
                        // Too long for the model, which may still say one.
                        let options = &mut seen.controls[index].options;
                        if options.len() > window::MAX_OPTIONS {
                            options.clear();
                        }
                    }
                }
            }
            if let Some((plan, rest)) = read {
                info!(
                    "Step helper: {} controls, no model needed",
                    seen.controls.len()
                );
                self.unread = Some(rest);
                return Ok(plan);
            }
            // The model would only guess at other boxes for it.
            if said::names_a_date(&self.request, &seen) {
                return Err(End::DateBox);
            }
            if !LOCAL.ready(self.app) {
                return Err(End::NeedsModel);
            }
            self.ask(&seen, settled, done).ok_or(End::NoAnswer)
        }

        fn show(&mut self, index: Option<usize>, step: &Step) {
            let step = step.clone();
            self.stage(StepHelperStage::Doing { step }, index);
            wait(self.id, SHOWN);
        }

        fn may(&mut self, index: usize, step: &Step) -> bool {
            // The answer takes the mouse.
            change(self.app, self.id, |open| {
                open.hands = None;
                open.yes = None;
            });
            let step = step.clone();
            self.stage(StepHelperStage::Asking { step: step.clone() }, Some(index));
            let asked = Instant::now();
            let yes = loop {
                if is_stopped(self.id) || asked.elapsed() > ANSWERS_WITHIN {
                    break false;
                }
                if let Some(yes) = session().as_ref().and_then(|open| open.yes) {
                    break yes;
                }
                std::thread::sleep(LOOK_EVERY);
            };
            if yes {
                self.stage(StepHelperStage::Doing { step }, Some(index));
            }
            yes && take_hands_off(self.id)
        }

        fn stopped(&self) -> bool {
            is_stopped(self.id)
        }

        fn is_unsure(&self) -> bool {
            self.unsure
        }

        fn act(&mut self, index: usize, control: &Control, act: &Act) -> Result<(), String> {
            self.acted = true;
            let done = self.window.act(index, control, act);
            match done {
                Ok(back) => {
                    change(self.app, self.id, |open| {
                        steps::remember(&mut open.changes, control, act, back);
                    });
                    Ok(())
                }
                Err(error) => {
                    self.unread = None;
                    Err(error)
                }
            }
        }

        fn scroll(&mut self) -> Result<(), String> {
            self.acted = true;
            self.window.scroll()
        }

        fn did(&mut self, step: Step) {
            change(self.app, self.id, |open| open.steps.push(step));
        }
    }
}

/// What to show; the first call also shows the window.
#[tauri::command]
#[specta::specta]
pub fn step_helper_view(app: AppHandle) -> Option<StepHelperView> {
    let view = {
        let open = session();
        let open = open.as_ref()?;
        let share = |area: Option<Area>| {
            let screen = open.screen?;
            let (width, height) = (screen.width as u32, screen.height as u32);
            Some(AreaShare::from_area(area?, width, height))
        };
        StepHelperView {
            stage: open.stage.clone(),
            request: open.request.clone(),
            steps: open.steps.clone(),
            place: share(open.place),
            frame: share(open.frame),
            can_put_back: open.finished.is_some() && !open.changes.is_empty(),
            names: open.names.clone(),
        }
    };
    if let Some(window) = app.get_webview_window(WINDOW) {
        if !window.is_visible().unwrap_or(true) {
            let _ = window.show();
        }
    }
    Some(view)
}

/// Where the card is, so that clicks beside it reach what is there.
#[tauri::command]
#[specta::specta]
pub fn step_helper_card(app: AppHandle, card: AreaShare) {
    let cut = {
        let mut open = session();
        let Some(open) = open.as_mut() else { return };
        let Some(screen) = open.screen else { return };
        let card = card.of(screen.width as u32, screen.height as u32);
        open.card = Some(card);
        (open.frame, card)
    };
    screen_ask::cut_window(&app, WINDOW, Some(cut));
}

/// The answer to the step it asks about.
#[tauri::command]
#[specta::specta]
pub fn step_helper_answer(yes: bool) {
    if let Some(open) = session().as_mut() {
        if matches!(open.stage, StepHelperStage::Asking { .. }) {
            open.yes = Some(yes);
        }
    }
}

/// The card's "Say more": the same as the shortcut.
#[tauri::command]
#[specta::specta]
pub fn step_helper_more(app: AppHandle) {
    shortcut(&app);
}

/// Puts back what it changed.
#[tauri::command]
#[specta::specta]
pub fn step_helper_put_back(app: AppHandle) {
    let (id, target) = {
        let mut open = session();
        let changed = open
            .as_mut()
            .filter(|open| open.finished.is_some() && !open.changes.is_empty());
        let Some(open) = changed else { return };
        // Another number, or the end of the work before would close the card.
        open.id = IDS.fetch_add(1, Ordering::SeqCst) + 1;
        open.stage = StepHelperStage::Thinking;
        open.request.clear();
        open.steps.clear();
        open.stopped = false;
        open.finished = None;
        (open.id, open.target)
    };
    change(&app, id, |_| {});
    #[cfg(windows)]
    std::thread::spawn(move || work::put_back(&app, id, target));
    #[cfg(not(windows))]
    let _ = target;
}

/// The card's Stop and Close.
#[tauri::command]
#[specta::specta]
pub fn step_helper_close(app: AppHandle) {
    escape(&app);
}

#[tauri::command]
#[specta::specta]
pub fn step_helper_model_status(app: AppHandle) -> LocalModelStatus {
    LOCAL.status(&app)
}

#[tauri::command]
#[specta::specta]
pub async fn download_step_helper_model(app: AppHandle) -> Result<(), String> {
    LOCAL.download(&app).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_step_helper_download() {
    LOCAL.cancel_download();
}

/// Stops the server and deletes the model.
#[tauri::command]
#[specta::specta]
pub fn remove_step_helper_model(app: AppHandle) -> Result<(), String> {
    LOCAL.remove(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_download_is_pinned() {
        crate::pinned_download::assert_well_formed(&PINS.each_ref());
        assert!(crate::actions::ACTION_MAP.contains_key(BINDING));
    }

    #[test]
    fn a_press_stops_it_and_never_hides_what_it_did() {
        let finished = StepHelperStage::Finished { end: End::Stopped };
        let at_once = Some(Duration::from_millis(100));
        let later = Some(Duration::from_secs(3));
        use StepHelperStage::{Listening, Thinking};
        for (stage, since, escape, shortcut) in [
            (Listening, None, Press::Close, Press::EndListening),
            (Thinking, None, Press::Stop, Press::Stop),
            // The hands stopped it before the key itself arrived.
            (finished.clone(), at_once, Press::Nothing, Press::Nothing),
            (finished, later, Press::Close, Press::Start),
        ] {
            assert_eq!(on_escape(&stage, since), escape, "{stage:?}");
            assert_eq!(on_shortcut(&stage, since), shortcut, "{stage:?}");
        }
    }
}
