//! Asking about a part of the screen: the user presses their keys (or asks for
//! it by voice), draws a box, says a question and gets the answer on a card
//! beside the box. The rules are in `architecture.md`, the model in
//! `screen_question.rs`.
//!
//! One window covers the screen while the box is drawn. After that it is cut
//! down to the box's frame and the card, so the rest of the screen works as
//! usual. The picture is taken once, when the box is finished. It, the
//! question and the answer live only in [`SESSION`]: never logged or saved,
//! and gone when the card closes.

mod screen;

use crate::local_model;
use crate::managers::audio::create_detector;
use crate::managers::transcription::TranscriptionManager;
use crate::meeting::segmenter::UtteranceAudio;
use crate::meeting::system_audio::CaptureEvent;
use crate::near_voice::NearVoice;
use crate::screen_question::{self, LOCAL};
use crate::settings::{get_settings, VadBackend};
use crate::voice_command::run::Report;
use crate::{overlay, tray, wake_listener};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// The shortcut; it has no keys until the user picks some.
pub const BINDING: &str = "ask_screen";
/// Escape, only while something of this shows.
pub const CLOSE_KEYS: [(&str, &str); 1] = [("ask_screen_close", "escape")];
const WINDOW: &str = "screen_ask";
/// Tells the page that [`ScreenAskView`] changed.
const CHANGED: &str = "screen-ask-changed";
/// How loud the microphone is, 0 to 1.
const LEVEL: &str = "screen-ask-level";

/// Nobody said anything until then.
const SPEAK_WITHIN: Duration = Duration::from_secs(12);
/// A longer question is cut here.
const LONGEST: Duration = Duration::from_secs(40);
/// People stop to think in the middle of a question: this much silence, after
/// the 0.7 s that ends an utterance, ends the question.
const ENDS_AFTER: Duration = Duration::from_millis(700);
/// The same for a voice over other sound in the room.
const NEAR_ENDS_AFTER: Duration = Duration::from_millis(1_500);
/// That voice stands out only after its first words.
const BEFORE_NEAR_MS: u64 = 700;
const LEVEL_EVERY: Duration = Duration::from_millis(80);

/// A part of the screen or of the window, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The same as shares of the window's width and height: what the page knows,
/// whatever the display's scale and the text size are.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize, Type)]
pub struct AreaShare {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl AreaShare {
    /// What `area` takes up of a window of this size.
    pub fn from_area(area: Area, width: u32, height: u32) -> Self {
        let share = |part: i32, whole: u32| f64::from(part) / f64::from(whole.max(1));
        Self {
            x: share(area.x, width),
            y: share(area.y, height),
            width: share(area.width, width),
            height: share(area.height, height),
        }
    }

    pub fn of(self, width: u32, height: u32) -> Area {
        let at = |share: f64, whole: u32| (share.clamp(0.0, 1.0) * f64::from(whole)).round() as i32;
        let (x, y) = (at(self.x, width), at(self.y, height));
        Area {
            x,
            y,
            width: at(self.x + self.width, width) - x,
            height: at(self.y + self.height, height) - y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum ScreenAskProblem {
    NothingHeard,
    NoMicrophone,
    NoAnswer,
}

/// What the page shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "step", rename_all = "kebab-case")]
pub enum ScreenAskView {
    /// Waiting for a box.
    Mark,
    Listening,
    /// Empty while the words are still being read.
    Thinking {
        question: String,
    },
    Answer {
        question: String,
        answer: String,
    },
    Problem {
        problem: ScreenAskProblem,
    },
}

struct Session {
    /// Counts up, also when the same box is asked about again: what an earlier
    /// question still brings is dropped.
    id: u64,
    view: ScreenAskView,
    /// Within the window.
    frame: Option<Area>,
    picture: Option<Arc<Vec<u8>>>,
    /// The model looking at the picture.
    reading: Option<tauri::async_runtime::JoinHandle<()>>,
    /// Escape belongs to a dictation that started while the answer showed.
    leaves_escape: bool,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static IDS: AtomicU64 = AtomicU64::new(0);
static ESCAPE_TAKEN: Mutex<bool> = Mutex::new(false);

fn session() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(PoisonError::into_inner)
}

fn new_id() -> u64 {
    IDS.fetch_add(1, Ordering::SeqCst) + 1
}

/// A box is being drawn or a question asked: what is said now is for this.
pub fn is_asking() -> bool {
    session()
        .as_ref()
        .is_some_and(|open| matches!(open.view, ScreenAskView::Mark | ScreenAskView::Listening))
}

/// Changes the question `id`, unless it was closed or replaced meanwhile.
fn change(app: &AppHandle, id: u64, change: impl FnOnce(&mut Session)) -> bool {
    {
        let mut open = session();
        let Some(open) = open.as_mut().filter(|open| open.id == id) else {
            return false;
        };
        change(open);
    }
    let _ = app.emit_to(WINDOW, CHANGED, ());
    true
}

fn show(app: &AppHandle, id: u64, view: ScreenAskView) -> bool {
    change(app, id, |open| open.view = view)
}

/// The shortcut. While a question is being spoken it ends it; otherwise it
/// starts a new one. Says so when the model is missing.
pub fn shortcut(app: &AppHandle) {
    let listening = {
        let mut open = session();
        open.as_mut()
            .filter(|open| open.view == ScreenAskView::Listening)
            .map(|open| {
                open.view = ScreenAskView::Thinking {
                    question: String::new(),
                }
            })
            .is_some()
    };
    if listening {
        let _ = app.emit_to(WINDOW, CHANGED, ());
        return;
    }
    // A dictation has the microphone and Escape until it is done.
    if tray::dictation_in_progress(app) {
        return;
    }
    if !start(app) {
        overlay::show_command_report(app, Report::NoScreenModel);
    }
}

/// Shows the window to draw a box in; false when the model is not there.
pub fn start(app: &AppHandle) -> bool {
    if !LOCAL.ready(app) {
        return false;
    }
    crate::step_helper::close(app);
    let forgets = {
        let mut open = session();
        let before = open.take();
        *open = Some(Session {
            id: new_id(),
            view: ScreenAskView::Mark,
            frame: None,
            picture: None,
            reading: None,
            leaves_escape: false,
        });
        before.is_some_and(drop_reading)
    };
    if forgets {
        LOCAL.forget_soon(app);
    }
    take_escape(app);
    // Both load while the box is drawn.
    LOCAL.load_soon(app);
    app.state::<Arc<TranscriptionManager>>()
        .initiate_model_load();
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = open_window(&app) {
            warn!("Screen question: no window ({error})");
            close(&app);
        }
    });
    true
}

/// Stops the model from looking at the picture; true when it was given one.
fn drop_reading(closed: Session) -> bool {
    closed
        .reading
        .inspect(tauri::async_runtime::JoinHandle::abort)
        .is_some()
}

/// Closes the card and forgets the picture, the question and the answer.
pub fn close(app: &AppHandle) {
    let Some(closed) = session().take() else {
        return;
    };
    if drop_reading(closed) {
        LOCAL.forget_soon(app);
    }
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
    take_escape(app);
}

/// A dictation starts: a question under way ends, but an answer stays in
/// sight, since it may be what the dictation is about.
pub fn step_aside(app: &AppHandle) {
    let stays = {
        let mut open = session();
        let Some(open) = open.as_mut() else { return };
        open.leaves_escape = matches!(open.view, ScreenAskView::Answer { .. });
        open.leaves_escape
    };
    if stays {
        take_escape(app);
    } else {
        close(app);
    }
}

/// Holds Escape while something of this or of the step-by-step helper shows.
/// Spawned passes may run in any order, so each applies the current state.
pub fn take_escape(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut taken = ESCAPE_TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = session().as_ref().is_some_and(|open| !open.leaves_escape)
            || crate::step_helper::is_open();
        if wanted != *taken {
            crate::shortcut::set_temporary_keys(&app, &CLOSE_KEYS, wanted);
            *taken = wanted;
        }
    });
}

/// Puts the window over the whole screen the mouse is on. The page asks for
/// [`screen_ask_view`] once it is there, and that shows it.
fn open_window(app: &AppHandle) -> Result<(), String> {
    let monitor = overlay::get_monitor_with_cursor(app).ok_or("no screen")?;
    let window = match app.get_webview_window(WINDOW) {
        Some(window) => window,
        None => build_window(app)?,
    };
    let _ = window.set_position(*monitor.position());
    // Twice: moving to a screen with another scale changes the size.
    let _ = window.set_size(*monitor.size());
    let _ = window.set_size(*monitor.size());
    cut_window(app, WINDOW, None);
    let _ = app.emit_to(WINDOW, CHANGED, ());
    Ok(())
}

fn build_window(app: &AppHandle) -> Result<tauri::WebviewWindow, String> {
    overlay::page_window(
        app,
        WINDOW,
        "src/screen-ask/index.html",
        "Ask about the screen",
    )
    // Leaves the dimming and the frame out of the picture.
    .content_protected(true)
    .build()
    .map_err(|e| e.to_string())
}

/// Leaves only the frame, if there is one, and the card of the window, or all
/// of it.
pub fn cut_window(app: &AppHandle, label: &str, parts: Option<(Option<Area>, Area)>) {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.clone().run_on_main_thread(move || {
            let Ok(handle) = window.hwnd() else { return };
            let scale = window.scale_factor().unwrap_or(1.0);
            screen::let_clicks_through(handle, parts.map(|(frame, card)| (frame, card, scale)));
        });
    }
    #[cfg(not(windows))]
    let _ = (app, label, parts);
}

/// What to show; the first call also shows the window.
#[tauri::command]
#[specta::specta]
pub fn screen_ask_view(app: AppHandle) -> Option<ScreenAskView> {
    let view = session().as_ref().map(|open| open.view.clone())?;
    if let Some(window) = app.get_webview_window(WINDOW) {
        if !window.is_visible().unwrap_or(true) {
            let _ = window.show();
        }
    }
    Some(view)
}

/// The box is drawn: takes the picture, and listens to the question while the
/// model looks at it.
#[tauri::command]
#[specta::specta]
pub async fn screen_ask_box(app: AppHandle, area: AreaShare) -> Result<(), String> {
    let window = app.get_webview_window(WINDOW).ok_or("no window")?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let origin = window.inner_position().map_err(|e| e.to_string())?;
    let frame = area.of(size.width, size.height);
    let id = {
        let mut open = session();
        let open = open.as_mut().ok_or("closed")?;
        if open.view != ScreenAskView::Mark || open.frame.is_some() {
            return Err("there is a box already".into());
        }
        open.frame = Some(frame);
        open.id
    };
    let on_screen = Area {
        x: origin.x + frame.x,
        y: origin.y + frame.y,
        ..frame
    };
    let picture = match screen::capture(on_screen) {
        Ok(picture) => Arc::new(picture),
        Err(error) => {
            warn!("Screen question: {error}");
            let problem = ScreenAskProblem::NoAnswer;
            show(&app, id, ScreenAskView::Problem { problem });
            return Ok(());
        }
    };
    let reading = {
        let (app, picture) = (app.clone(), picture.clone());
        tauri::async_runtime::spawn(async move {
            // The question then finds out that it does not answer.
            let read = match local_model::data_dir(&app) {
                Ok(data_dir) => screen_question::read(&data_dir, &picture).await,
                Err(error) => Err(error),
            };
            if let Err(error) = read {
                warn!("Screen question: {error}");
            }
        })
    };
    let mut reading = Some(reading);
    change(&app, id, |open| {
        open.picture = Some(picture);
        open.reading = reading.take();
        open.view = ScreenAskView::Listening;
    });
    match reading {
        // Closed meanwhile.
        Some(unused) => {
            unused.abort();
            LOCAL.forget_soon(&app);
        }
        None => listen_soon(&app, id),
    }
    Ok(())
}

/// Where the card is, so that clicks beside it reach what is there.
#[tauri::command]
#[specta::specta]
pub fn screen_ask_card(app: AppHandle, card: AreaShare) {
    let frame = session().as_ref().and_then(|open| open.frame);
    let size = app
        .get_webview_window(WINDOW)
        .and_then(|window| window.inner_size().ok());
    if let (Some(frame), Some(size)) = (frame, size) {
        let card = card.of(size.width, size.height);
        cut_window(&app, WINDOW, Some((Some(frame), card)));
    }
}

/// Another question about the same box.
#[tauri::command]
#[specta::specta]
pub fn screen_ask_again(app: AppHandle) {
    let id = {
        let mut open = session();
        let Some(open) = open.as_mut().filter(|open| open.picture.is_some()) else {
            return;
        };
        if !matches!(
            open.view,
            ScreenAskView::Answer { .. } | ScreenAskView::Problem { .. }
        ) {
            return;
        }
        open.id = new_id();
        open.view = ScreenAskView::Listening;
        open.id
    };
    let _ = app.emit_to(WINDOW, CHANGED, ());
    listen_soon(&app, id);
}

/// The answer on the clipboard: the one way out of the card.
#[tauri::command]
#[specta::specta]
pub fn screen_ask_copy(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    let answer = match session().as_ref().map(|open| open.view.clone()) {
        Some(ScreenAskView::Answer { answer, .. }) => answer,
        _ => return Err("no answer".into()),
    };
    app.clipboard()
        .write_text(answer)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn screen_ask_close(app: AppHandle) {
    close(&app);
}

fn listen_soon(app: &AppHandle, id: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        let listening = || {
            let open = session();
            let open = open.as_ref().filter(|open| open.id == id)?;
            Some(open.view == ScreenAskView::Listening)
        };
        let heard = || {
            let question = String::new();
            show(&app, id, ScreenAskView::Thinking { question });
        };
        let view = match hear(&app, WINDOW, listening, heard) {
            Ok(Some(question)) => answer(&app, id, question.words),
            Ok(None) => ScreenAskView::Problem {
                problem: ScreenAskProblem::NothingHeard,
            },
            Err(error) => {
                warn!("Screen question: no microphone ({error})");
                ScreenAskView::Problem {
                    problem: ScreenAskProblem::NoMicrophone,
                }
            }
        };
        show(&app, id, view);
    });
}

fn answer(app: &AppHandle, id: u64, question: String) -> ScreenAskView {
    let mut picture = None;
    change(app, id, |open| {
        picture = open.picture.clone();
        open.view = ScreenAskView::Thinking {
            question: question.clone(),
        };
    });
    let no_answer = ScreenAskView::Problem {
        problem: ScreenAskProblem::NoAnswer,
    };
    let Some(picture) = picture else {
        return no_answer;
    };
    let answered = local_model::data_dir(app).and_then(|data_dir| {
        tauri::async_runtime::block_on(screen_question::ask(&data_dir, &picture, &question))
    });
    match answered {
        Ok(answer) => ScreenAskView::Answer { question, answer },
        Err(error) => {
            warn!("Screen question: {error}");
            no_answer
        }
    }
}

/// What was said.
pub struct Heard {
    pub words: String,
    /// Others went on talking: some of the words may be theirs, or wrong.
    pub over_sound: bool,
}

/// Listens until what is said is over and reads it; `None` when nobody spoke
/// or it was closed, `Err` without a microphone. `window` gets how loud it is.
/// `listening` is false once the user ended it and `None` once it was closed;
/// `heard` runs before the words are read.
pub fn hear(
    app: &AppHandle,
    window: &str,
    listening: impl Fn() -> Option<bool>,
    heard: impl FnOnce(),
) -> Result<Option<Heard>, String> {
    let mut detector = create_detector(VadBackend::Silero, app)
        .map_err(|e| format!("no voice detector: {e:#}"))?;
    let (sender, events) = mpsc::channel();
    let capture = wake_listener::open_microphone(get_settings(app).wanted_microphones(), sender)?;
    let mut voice = NearVoice::new(detector.frame_samples(), 200);
    let mut said = Said::default();
    // With other sound in the room, `said` may never be over.
    let mut near = Said::default();
    // All of it since the start, so that nothing between two parts is lost.
    let mut sound: Vec<f32> = Vec::new();
    let mut over_sound = false;
    let started = Instant::now();
    let mut level_sent = started;
    loop {
        let Some(listening) = listening() else {
            return Ok(None);
        };
        if !listening {
            break;
        }
        if said.is_over(Instant::now(), started) {
            over_sound = said.speaking;
            break;
        }
        if near.went_quiet(Instant::now()) {
            info!("Heard one voice over the room");
            said.samples = near.stretch(&sound).to_vec();
            over_sound = true;
            voice.skip();
            break;
        }
        let chunk = match events.recv_timeout(Duration::from_millis(100)) {
            Ok(CaptureEvent::Audio(chunk)) => chunk,
            Ok(CaptureEvent::Failed(reason)) => return Err(reason),
            Ok(_) | Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Err("capture stopped".into()),
        };
        if level_sent.elapsed() >= LEVEL_EVERY {
            level_sent = Instant::now();
            let _ = app.emit_to(window, LEVEL, loudness(&chunk));
        }
        sound.extend_from_slice(&chunk);
        let heard = voice.push(&chunk, |frame| detector.is_voice(frame).unwrap_or(false));
        for utterance in heard.near {
            near.take(utterance, Instant::now());
        }
        for utterance in heard.all {
            said.take(utterance, Instant::now());
        }
    }
    drop(capture);
    if let Some(rest) = voice.finish() {
        said.take(rest, Instant::now());
    }
    if said.samples.is_empty() {
        return Ok(None);
    }
    heard();
    let words = wake_listener::read(app, &said.samples).unwrap_or_default();
    let words = words.trim();
    info!("Heard {} characters", words.chars().count());
    Ok((!words.is_empty()).then(|| Heard {
        words: words.to_string(),
        over_sound,
    }))
}

fn loudness(chunk: &[f32]) -> f32 {
    let mean = chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len().max(1) as f32;
    // -55 dB and below is silence, -15 dB is loud.
    ((20.0 * mean.sqrt().max(1e-6).log10() + 55.0) / 40.0).clamp(0.0, 1.0)
}

/// The question so far.
#[derive(Default)]
struct Said {
    samples: Vec<f32>,
    speaking: bool,
    /// When the last utterance ended.
    quiet_since: Option<Instant>,
    /// Where the first utterance started and the last one ended.
    from_to_ms: Option<(u64, u64)>,
}

impl Said {
    fn take(&mut self, utterance: UtteranceAudio, now: Instant) {
        self.speaking = !utterance.is_final;
        if utterance.is_final {
            self.samples.extend(utterance.samples);
            self.quiet_since = Some(now);
            let from = self.from_to_ms.map_or(utterance.start_ms, |(from, _)| from);
            self.from_to_ms = Some((from, utterance.end_ms));
        }
    }

    /// All of `sound` from the first utterance to the last, in one piece.
    fn stretch<'a>(&self, sound: &'a [f32]) -> &'a [f32] {
        let (from, to) = self.from_to_ms.unwrap_or_default();
        let at = |ms: u64| ((ms * 16) as usize).min(sound.len());
        &sound[at(from.saturating_sub(BEFORE_NEAR_MS))..at(to)]
    }

    /// Nothing more from a voice that is louder than the room. It waits longer
    /// than for silence, as a softer word may not have been heard.
    fn went_quiet(&self, now: Instant) -> bool {
        !self.speaking
            && self
                .quiet_since
                .is_some_and(|since| now >= since + NEAR_ENDS_AFTER)
    }

    fn is_over(&self, now: Instant, started: Instant) -> bool {
        if now >= started + LONGEST {
            return true;
        }
        if self.speaking {
            return false;
        }
        match self.quiet_since {
            Some(since) => now >= since + ENDS_AFTER,
            None => now >= started + SPEAK_WITHIN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(is_final: bool) -> UtteranceAudio {
        UtteranceAudio {
            id: 1,
            samples: vec![0.5; 10],
            start_ms: 0,
            end_ms: 1_000,
            is_final,
        }
    }

    #[test]
    fn a_box_is_the_same_part_of_the_screen_at_any_scale() {
        let share = AreaShare {
            x: 0.1,
            y: 0.5,
            width: 0.25,
            height: 0.6,
        };
        // It ends at the window's edge.
        assert_eq!(
            share.of(2880, 1800),
            Area {
                x: 288,
                y: 900,
                width: 720,
                height: 900
            }
        );
        let area = Area {
            x: 288,
            y: 900,
            width: 720,
            height: 900,
        };
        assert_eq!(
            AreaShare::from_area(area, 2880, 1800).of(2880, 1800),
            area,
            "and back"
        );
    }

    #[test]
    fn a_question_may_pause_and_then_ends_by_itself() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut question = Said::default();
        assert!(!question.is_over(at(11_000), start));
        assert!(question.is_over(at(12_000), start));

        question.take(said(false), at(1_000));
        assert!(!question.is_over(at(13_000), start), "still speaking");
        question.take(said(true), at(14_000));
        assert!(!question.is_over(at(14_600), start), "a pause");
        question.take(said(false), at(14_650));
        assert!(!question.is_over(at(16_000), start), "it went on");
        question.take(said(true), at(17_000));
        assert!(question.is_over(at(17_700), start));
        assert!(!question.went_quiet(at(18_000)));
        assert!(question.went_quiet(at(18_500)));
        assert_eq!(question.samples.len(), 20);
    }

    #[test]
    fn a_voice_over_other_sound_is_read_in_one_piece() {
        let sound: Vec<f32> = (0..10_000 * 16).map(|at| (at / 16) as f32).collect();
        let mut near = Said::default();
        assert!(near.stretch(&sound).is_empty());
        for (start_ms, end_ms) in [(3_000, 4_000), (5_000, 6_000)] {
            let one = UtteranceAudio {
                start_ms,
                end_ms,
                ..said(true)
            };
            near.take(one, Instant::now());
        }
        let read = near.stretch(&sound);
        assert_eq!((read[0], read[read.len() - 1]), (2_300.0, 5_999.0));
    }

    #[test]
    fn nobody_can_talk_forever() {
        let start = Instant::now();
        let mut question = Said::default();
        question.take(said(false), start);
        assert!(question.is_over(start + LONGEST, start));
    }

    #[test]
    fn silence_is_flat_and_speech_moves_the_bars() {
        assert_eq!(loudness(&[]), 0.0);
        assert_eq!(loudness(&[0.0; 100]), 0.0);
        assert!(loudness(&[0.05; 100]) > 0.5);
        assert_eq!(loudness(&[1.0; 100]), 1.0);
    }

    #[test]
    fn the_close_key_registers_on_both_keyboards() {
        for (id, key) in CLOSE_KEYS {
            assert!(crate::shortcut::tauri_impl::validate_shortcut(key).is_ok());
            assert!(key.parse::<handy_keys::Hotkey>().is_ok());
            assert!(crate::actions::ACTION_MAP.contains_key(id));
        }
        assert!(crate::actions::ACTION_MAP.contains_key(BINDING));
    }
}
