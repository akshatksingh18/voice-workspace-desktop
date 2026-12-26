//! "Hey Bhoji": a command without a key. Off until the user turns it on.
//!
//! While it is on, the microphone stays open and the speech model on this
//! computer reads the start of whatever is said. Unless that is the wake
//! phrase, the text and the sound are forgotten at once: neither is ever
//! logged, saved or shown. What follows the phrase can only be a command.
//! It does not listen during a meeting or on the lock screen, and what is said
//! into a dictation is left alone.

use crate::managers::audio::create_detector;
use crate::managers::transcription::TranscriptionManager;
use crate::meeting::runtime::MeetingManager;
use crate::meeting::segmenter::UtteranceAudio;
use crate::meeting::system_audio::CaptureEvent;
use crate::near_voice::{same_sound, NearVoice};
use crate::settings::{get_settings, write_settings, VadBackend};
use crate::voice_command::run::Report;
use crate::voice_command::wake;
use crate::{command_runner, overlay, tray};
use log::{error, info, warn};
use serde::Serialize;
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// The first piece read of what is said: long enough for the phrase, with the
/// 0.3 s the segmenter keeps from before it.
const FIRST_PIECE_MS: u64 = 1_900;
/// The model reads a clip better when it ends in silence.
const TAIL_SAMPLES: usize = 4_800;
/// How long after "Hey Bhoji" alone a command may start; the bar says
/// "Listening" for that long.
pub const COMMAND_WITHIN: Duration = Duration::from_secs(8);
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// Before a microphone that could not be opened is tried again.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// The setting, for the listening thread.
static ON: AtomicBool = AtomicBool::new(false);
/// The microphone is open for the wake phrase right now.
static LISTENING: AtomicBool = AtomicBool::new(false);
static RUNNING: Mutex<bool> = Mutex::new(false);

/// What the bar shows of it.
#[derive(Clone, Copy, Debug, Serialize, Type)]
pub struct WakeState {
    on: bool,
    listening: bool,
}

#[tauri::command]
#[specta::specta]
pub fn wake_state() -> WakeState {
    WakeState {
        on: ON.load(Ordering::Acquire),
        listening: LISTENING.load(Ordering::Acquire),
    }
}

#[tauri::command]
#[specta::specta]
pub fn change_wake_phrase_setting(app: AppHandle, enabled: bool) {
    set(&app, enabled);
}

/// Turns it on or off, also from the bar's menu and the tray.
pub fn set(app: &AppHandle, enabled: bool) {
    let mut settings = get_settings(app);
    settings.wake_phrase_enabled = enabled;
    write_settings(app, settings);
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "wake_phrase_enabled" }),
    );
    sync(app);
    tray::update_tray_menu(app);
}

/// Starts or ends the listening thread to match the setting.
pub fn sync(app: &AppHandle) {
    let on = cfg!(target_os = "windows") && get_settings(app).wake_phrase_enabled;
    ON.store(on, Ordering::Release);
    let _ = app.emit("wake-changed", ());
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    if !on || *running {
        return;
    }
    let handle = app.clone();
    match std::thread::Builder::new()
        .name("wake".into())
        .spawn(move || run(&handle))
    {
        Ok(_) => *running = true,
        Err(e) => error!("Failed to start the wake thread: {e}"),
    }
}

fn set_listening(app: &AppHandle, listening: bool) {
    if LISTENING.swap(listening, Ordering::AcqRel) != listening {
        info!(
            "Wake phrase: {}",
            if listening {
                "listening"
            } else {
                "not listening"
            }
        );
        let _ = app.emit("wake-changed", ());
    }
}

fn run(app: &AppHandle) {
    loop {
        while ON.load(Ordering::Acquire) {
            if away(app) {
                std::thread::sleep(CHECK_EVERY);
            } else if let Err(reason) = listen(app) {
                set_listening(app, false);
                warn!("The wake phrase has no microphone: {reason}");
                let again = Instant::now() + RETRY_AFTER;
                while ON.load(Ordering::Acquire) && Instant::now() < again {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            set_listening(app, false);
        }
        let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
        // Turned on again meanwhile: `sync` counted on this thread.
        if !ON.load(Ordering::Acquire) {
            *running = false;
            return;
        }
    }
}

/// Times when nobody can be asking this app for something.
fn away(app: &AppHandle) -> bool {
    app.state::<MeetingManager>().status().is_some()
        || crate::screen_lock::locked()
        || get_settings(app).selected_model.is_empty()
}

#[cfg(windows)]
pub fn open_microphone(
    microphones: Vec<String>,
    events: mpsc::Sender<CaptureEvent>,
) -> Result<crate::meeting::system_audio::SystemAudio, String> {
    use crate::meeting::system_audio::{Endpoint, SystemAudio};
    SystemAudio::start(Endpoint::Microphone, microphones, events).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
pub fn open_microphone(
    _microphones: Vec<String>,
    _events: mpsc::Sender<CaptureEvent>,
) -> Result<(), String> {
    Err("Windows only".to_string())
}

/// Listens until it is turned off, the user is away or another microphone is
/// chosen; `Err` when the microphone is lost.
fn listen(app: &AppHandle) -> Result<(), String> {
    let mut detector = create_detector(VadBackend::Silero, app)
        .map_err(|e| format!("no voice detector: {e:#}"))?;
    let microphones = get_settings(app).wanted_microphones();
    let (sender, events) = mpsc::channel();
    let _capture = open_microphone(microphones.clone(), sender)?;
    set_listening(app, true);

    let mut voice = NearVoice::new(detector.frame_samples(), FIRST_PIECE_MS);
    let mut ear = Ear::default();
    let mut checked = Instant::now();
    while ON.load(Ordering::Acquire) {
        if checked.elapsed() >= CHECK_EVERY {
            checked = Instant::now();
            if away(app) || get_settings(app).wanted_microphones() != microphones {
                return Ok(());
            }
        }
        let chunk = match events.recv_timeout(Duration::from_millis(200)) {
            Ok(CaptureEvent::Audio(chunk)) => chunk,
            Ok(CaptureEvent::Glitch) | Err(RecvTimeoutError::Timeout) => continue,
            Ok(CaptureEvent::Rerouted) => {
                voice.skip();
                continue;
            }
            Ok(CaptureEvent::Failed(reason)) => return Err(reason),
            Err(RecvTimeoutError::Disconnected) => return Err("capture stopped".to_string()),
        };
        // A draft or an edit on the bar is waiting for its own answer, and what
        // is said to a question about the screen or to the helper is no command.
        if tray::dictation_in_progress(app)
            || overlay::holds_a_draft()
            || crate::screen_ask::is_asking()
            || crate::step_helper::is_busy()
        {
            voice.skip();
            ear = Ear::default();
            continue;
        }
        let heard = voice.push(&chunk, |frame| detector.is_voice(frame).unwrap_or(false));
        let near = heard.near.into_iter().map(|one| (Of::Near, one));
        let all = heard.all.into_iter().map(|one| (Of::Any, one));
        for (of, utterance) in near.chain(all) {
            let done = ear.take(of, &utterance, |samples| read(app, samples));
            match done {
                Heard::Nothing => {}
                Heard::Phrase => {
                    info!("Wake phrase heard");
                    crate::voice_command::apps::read_soon();
                    crate::voice_command::files::read_soon(command_runner::folders(app));
                    overlay::show_late_command_report(app, Report::Listening);
                }
                Heard::Command(words) => {
                    command_runner::close_choice(app);
                    command_runner::hear(app, &words);
                    // What was said while it ran is old by now.
                    while events.try_recv().is_ok() {}
                    voice.skip();
                    break;
                }
            }
        }
    }
    Ok(())
}

/// The words in a short clip, neither logged nor kept.
pub fn read(app: &AppHandle, samples: &[f32]) -> Option<String> {
    let mut audio = samples.to_vec();
    audio.resize(audio.len() + TAIL_SAMPLES, 0.0);
    app.state::<Arc<TranscriptionManager>>()
        .read_quietly(audio)
        .inspect_err(|e| warn!("A short clip could not be read: {e:#}"))
        .ok()
}

#[derive(Debug, PartialEq)]
enum Heard {
    Nothing,
    /// The phrase; a command may follow.
    Phrase,
    Command(String),
}

/// Whose utterance it is; with other sound in the room only the near voice is
/// cut where the user starts and stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Near,
    Any,
}

/// Follows what is said, one utterance after another.
#[derive(Default)]
struct Ear {
    /// The utterance that did not start with the phrase, of each voice.
    ignored: [u64; 2],
    /// The utterance that did, and still goes on.
    called: [u64; 2],
    /// The last of the near voice. In a quiet room the other brings the same
    /// sound, which is read only once.
    near: Option<UtteranceAudio>,
    /// The phrase was said alone: a command may start from its end until then,
    /// on the segmenter's clock.
    command_within: Option<(u64, u64)>,
}

impl Ear {
    fn take(
        &mut self,
        of: Of,
        utterance: &UtteranceAudio,
        read: impl FnOnce(&[f32]) -> Option<String>,
    ) -> Heard {
        let at = of as usize;
        if of == Of::Near {
            self.near = Some(utterance.clone());
        } else if (self.near.as_ref()).is_some_and(|near| same_sound(near, utterance)) {
            return Heard::Nothing;
        }
        if utterance.id == self.ignored[at] {
            return Heard::Nothing;
        }
        let expected = self
            .command_within
            .is_some_and(|(from, until)| (from..=until).contains(&utterance.start_ms));
        // Known to be for this app: only the whole of it matters now.
        if !utterance.is_final && (expected || utterance.id == self.called[at]) {
            return Heard::Nothing;
        }
        let text = read(&utterance.samples).unwrap_or_default();
        let rest = wake::after(&text);
        if !utterance.is_final {
            return if rest.is_some() {
                self.called[at] = utterance.id;
                Heard::Phrase
            } else {
                self.ignored[at] = utterance.id;
                Heard::Nothing
            };
        }
        self.command_within = None;
        let words = match rest {
            Some(rest) => rest,
            None if expected => text.trim(),
            None => return Heard::Nothing,
        };
        if words.is_empty() {
            if rest.is_none() {
                return Heard::Nothing;
            }
            let until = utterance.end_ms + COMMAND_WITHIN.as_millis() as u64;
            self.command_within = Some((utterance.end_ms, until));
            return Heard::Phrase;
        }
        Heard::Command(words.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(id: u64, start_ms: u64, is_final: bool) -> UtteranceAudio {
        UtteranceAudio {
            id,
            samples: Vec::new(),
            start_ms,
            end_ms: start_ms + 1_000,
            is_final,
        }
    }

    fn reads(text: &str) -> impl FnOnce(&[f32]) -> Option<String> + '_ {
        move |_| Some(text.to_string())
    }

    fn never(_: &[f32]) -> Option<String> {
        panic!("read although it cannot matter")
    }

    #[test]
    fn talk_in_the_room_hides_neither_the_phrase_nor_the_command() {
        let mut ear = Ear::default();
        let sound = |id, start_ms, is_final, length| UtteranceAudio {
            samples: vec![0.1; length],
            ..said(id, start_ms, is_final)
        };
        let talk = sound(1, 0, false, 30_000);
        assert_eq!(ear.take(Of::Any, &talk, reads("and then")), Heard::Nothing);
        let phrase = sound(1, 5_000, true, 16_000);
        assert_eq!(
            ear.take(Of::Near, &phrase, reads("Hey Boji.")),
            Heard::Phrase
        );
        let talk = sound(1, 0, true, 90_000);
        assert_eq!(ear.take(Of::Any, &talk, reads("they left")), Heard::Nothing);
        let command = sound(2, 7_000, true, 16_000);
        assert_eq!(
            ear.take(Of::Near, &command, reads("Pause.")),
            Heard::Command("Pause.".into())
        );
        // A quiet room: the same sound twice, read once.
        let words = sound(3, 20_000, true, 16_000);
        assert_eq!(ear.take(Of::Near, &words, reads("So")), Heard::Nothing);
        let same = sound(2, 20_000, true, 16_500);
        assert_eq!(ear.take(Of::Any, &same, never), Heard::Nothing);
    }

    #[test]
    fn a_command_in_one_breath_runs_once_it_is_whole() {
        let mut ear = Ear::default();
        assert_eq!(
            ear.take(Of::Any, &said(1, 0, false), reads("Hey Boji, set a")),
            Heard::Phrase
        );
        assert_eq!(ear.take(Of::Any, &said(1, 0, false), never), Heard::Nothing);
        assert_eq!(
            ear.take(Of::Any, &said(1, 0, true), reads("Hey Boji, set a timer.")),
            Heard::Command("set a timer.".into())
        );
    }

    #[test]
    fn the_phrase_alone_waits_for_a_command() {
        let mut ear = Ear::default();
        assert_eq!(
            ear.take(Of::Any, &said(1, 0, true), reads("Hey Boji.")),
            Heard::Phrase
        );
        assert_eq!(
            ear.take(Of::Any, &said(2, 3_000, false), never),
            Heard::Nothing
        );
        assert_eq!(
            ear.take(Of::Any, &said(2, 3_000, true), reads("Pause.")),
            Heard::Command("Pause.".into())
        );
        // Only the next thing said, not all that follow.
        assert_eq!(
            ear.take(Of::Any, &said(3, 5_000, true), reads("Pause.")),
            Heard::Nothing
        );
    }

    #[test]
    fn it_does_not_wait_forever() {
        let mut ear = Ear::default();
        ear.take(Of::Any, &said(1, 0, true), reads("Hey Boji."));
        assert_eq!(
            ear.take(Of::Any, &said(2, 9_500, true), reads("Pause.")),
            Heard::Nothing
        );
    }

    #[test]
    fn other_talk_is_read_once_and_forgotten() {
        let mut ear = Ear::default();
        assert_eq!(
            ear.take(Of::Any, &said(1, 0, false), reads("So I told them")),
            Heard::Nothing
        );
        assert_eq!(ear.take(Of::Any, &said(1, 0, false), never), Heard::Nothing);
        assert_eq!(ear.take(Of::Any, &said(1, 0, true), never), Heard::Nothing);
    }
}
