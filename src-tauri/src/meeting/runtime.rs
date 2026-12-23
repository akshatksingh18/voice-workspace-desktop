//! A running meeting: one capture thread per source (the microphone, system
//! audio) cuts speech into utterances, and one worker transcribes them with
//! the dictation engine, behind dictation, saving each block as it changes
//! and sending it to the window. One meeting runs at a time; stopping
//! finishes the transcripts already queued, then closes the meeting record.
//!
//! With the diarizer model installed, system audio also goes to a live
//! diarizer, and each final "Others" utterance moves to "Speaker N" once the
//! diarizer's turns cover it (about ten seconds later).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use log::{error, info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use super::blocks::{BlockChange, BlockEngine, Source};
use super::diarize::{self, Live};
use super::segmenter::{Segmenter, UtteranceAudio};
use super::session::{run_job, Job, JobOutcome, JobQueue, Transcriber};
use super::speaker_model;
use super::speakers::{Heard, Waiting};
use super::system_audio::{CaptureEvent, LevelMeter, TARGET_RATE};
use crate::audio_toolkit::VoiceActivityDetector;
use crate::managers::audio::create_detector;
use crate::managers::meetings::{Gap, Meeting};
use crate::managers::model::ModelManager;
use crate::managers::notes::NotesStore;
use crate::managers::transcription::TranscriptionManager;
use crate::settings::{get_settings, VadBackend};

/// How often a waiting job checks whether dictation has finished.
const DICTATION_POLL: Duration = Duration::from_millis(200);
/// How long a capture thread waits for audio before checking for Stop.
const CAPTURE_POLL: Duration = Duration::from_millis(100);
/// How long the worker sleeps between checks when nothing is queued.
const WORKER_POLL: Duration = Duration::from_millis(500);

/// What changed in the running meeting.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MeetingUpdateKind {
    Block {
        change: BlockChange,
    },
    Gap {
        gap: Gap,
    },
    Paused {
        paused: bool,
    },
    /// A source's loudness for its meter, 0 to 1, about ten times a second.
    Level {
        source: Source,
        level: f32,
    },
    /// The meeting is closed: stopped, or every source failed.
    Ended {
        meeting: Meeting,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct MeetingUpdate {
    pub meeting_id: i64,
    pub update: MeetingUpdateKind,
}

/// The meeting in progress, for a window opened mid-meeting.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct MeetingStatus {
    pub meeting: Meeting,
    pub paused: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn emit(app: &AppHandle, meeting_id: i64, update: MeetingUpdateKind) {
    if let Err(e) = (MeetingUpdate { meeting_id, update }).emit(app) {
        error!("Failed to emit meeting update: {e}");
    }
}

#[cfg(windows)]
type Capture = super::system_audio::SystemAudio;

/// Meetings capture audio on Windows only for now.
#[cfg(not(windows))]
#[allow(dead_code)]
struct Capture;

#[cfg(windows)]
fn open_capture(
    source: Source,
    microphones: Vec<String>,
    events: mpsc::Sender<CaptureEvent>,
) -> Result<Capture, String> {
    use super::system_audio::{Endpoint, SystemAudio};
    let endpoint = match source {
        Source::Mic => Endpoint::Microphone,
        Source::System => Endpoint::Speakers,
    };
    let capture = SystemAudio::start(endpoint, microphones, events).map_err(|e| e.to_string())?;
    info!("Meeting capture {source:?} started");
    Ok(capture)
}

#[cfg(not(windows))]
fn open_capture(
    _source: Source,
    _microphones: Vec<String>,
    _events: mpsc::Sender<CaptureEvent>,
) -> Result<Capture, String> {
    Err("Meeting transcripts need Windows for now".to_string())
}

/// Utterances waiting for the worker, and how many capture threads still run.
struct Shared {
    queue: JobQueue,
    feeding: usize,
}

type SharedQueue = Arc<(Mutex<Shared>, Condvar)>;

struct Running {
    meeting: Meeting,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    feeders: Vec<JoinHandle<()>>,
    worker: JoinHandle<Option<Meeting>>,
}

impl Running {
    /// Stops capture and waits for the queued transcripts and the record.
    fn finish(self) -> Option<Meeting> {
        self.stop.store(true, Ordering::Release);
        for feeder in self.feeders {
            let _ = feeder.join();
        }
        self.worker.join().ok().flatten()
    }
}

pub struct MeetingManager {
    app: AppHandle,
    running: Mutex<Option<Running>>,
}

impl MeetingManager {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            app: app.clone(),
            running: Mutex::new(None),
        }
    }

    pub fn status(&self) -> Option<MeetingStatus> {
        lock(&self.running)
            .as_ref()
            .filter(|running| !running.worker.is_finished())
            .map(|running| MeetingStatus {
                meeting: running.meeting.clone(),
                paused: running.paused.load(Ordering::Acquire),
            })
    }

    /// Whether meeting `id` is still being recorded.
    pub fn is_recording(&self, id: i64) -> bool {
        self.status().is_some_and(|status| status.meeting.id == id)
    }

    pub fn start(
        &self,
        title: &str,
        microphone: bool,
        system_audio: bool,
    ) -> Result<Meeting, String> {
        let mut running = lock(&self.running);
        if let Some(previous) = running.take() {
            if !previous.worker.is_finished() {
                *running = Some(previous);
                return Err("A meeting is already running".to_string());
            }
            // Every source of the last meeting failed and it closed itself.
            previous.finish();
        }
        if !microphone && !system_audio {
            return Err("Choose the microphone, system audio or both".to_string());
        }
        let settings = get_settings(&self.app);
        let model = settings.selected_model.clone();
        if model.is_empty() {
            return Err("Choose a speech model first".to_string());
        }
        let transcription = self
            .app
            .state::<Arc<TranscriptionManager>>()
            .inner()
            .clone();
        let notes = self.app.state::<Arc<NotesStore>>().inner().clone();

        // Open the devices first, so a missing one fails before a meeting is
        // recorded. A capture stops when it is dropped.
        let mut captures = Vec::new();
        for (wanted, source) in [(microphone, Source::Mic), (system_audio, Source::System)] {
            if wanted {
                let (sender, receiver) = mpsc::channel();
                // The microphones ranked in Settings, as dictation uses them.
                let microphones = settings.wanted_microphones();
                captures.push((source, open_capture(source, microphones, sender)?, receiver));
            }
        }
        let sources: Vec<Source> = captures.iter().map(|(source, _, _)| *source).collect();
        let meeting = notes
            .start_meeting(title, &sources, &model)
            .map_err(|e| format!("{e:#}"))?;
        transcription.set_meeting_active(true);
        if !transcription.is_model_loaded() {
            transcription.initiate_model_load();
        }
        info!("Meeting {} started with {sources:?}", meeting.id);

        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let gaps = Arc::new(Mutex::new(Vec::new()));
        let shared: SharedQueue = Arc::new((
            Mutex::new(Shared {
                queue: JobQueue::default(),
                feeding: captures.len(),
            }),
            Condvar::new(),
        ));
        let started = Instant::now();
        // Speakers in system audio, when the speaker model is downloaded and
        // its switch is on.
        let mut live = (sources.contains(&Source::System) && settings.meeting_speakers_enabled)
            .then(|| self.app.state::<Arc<ModelManager>>().models_dir())
            .map(|dir| diarize::model_path(&dir))
            .filter(|path| speaker_model::installed(path))
            .map(diarize::start_live);
        let feeders = captures
            .into_iter()
            .map(|(source, capture, receiver)| {
                let diarizer = match (source, &live) {
                    (Source::System, Some(live)) => Some(live.audio.clone()),
                    _ => None,
                };
                let feed = Feed {
                    app: self.app.clone(),
                    meeting_id: meeting.id,
                    source,
                    stop: stop.clone(),
                    paused: paused.clone(),
                    shared: shared.clone(),
                    gaps: gaps.clone(),
                    started,
                    diarizer,
                };
                thread::Builder::new()
                    .name(format!("meeting-feed-{source:?}"))
                    .spawn(move || feed.run(capture, receiver))
                    .expect("failed to start a meeting capture thread")
            })
            .collect();
        let worker = {
            // Only the system feed holds the audio sender now, so the stream
            // ends when that feed does.
            let (heard, diarizer) = match live.take() {
                Some(Live { heard, thread, .. }) => (Some(heard), Some(thread)),
                None => (None, None),
            };
            let work = Work {
                app: self.app.clone(),
                meeting_id: meeting.id,
                shared,
                gaps,
                transcription,
                notes,
                heard,
                diarizer,
            };
            thread::Builder::new()
                .name("meeting-transcriber".into())
                .spawn(move || work.run())
                .expect("failed to start the meeting transcriber")
        };
        *running = Some(Running {
            meeting: meeting.clone(),
            stop,
            paused,
            feeders,
            worker,
        });
        Ok(meeting)
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        let running = lock(&self.running);
        let running = running
            .as_ref()
            .filter(|running| !running.worker.is_finished())
            .ok_or_else(|| "No meeting is running".to_string())?;
        running.paused.store(paused, Ordering::Release);
        emit(
            &self.app,
            running.meeting.id,
            MeetingUpdateKind::Paused { paused },
        );
        Ok(())
    }

    /// Stops the meeting and returns it closed, once its queued speech is
    /// transcribed. Blocks; call it off the event loop.
    pub fn stop(&self) -> Result<Meeting, String> {
        let running = lock(&self.running)
            .take()
            .ok_or_else(|| "No meeting is running".to_string())?;
        running
            .finish()
            .ok_or_else(|| "The meeting could not be closed; it is closed on the next start".into())
    }
}

/// One source's capture thread: audio → voice detection → utterances.
struct Feed {
    app: AppHandle,
    meeting_id: i64,
    source: Source,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    shared: SharedQueue,
    gaps: Arc<Mutex<Vec<Gap>>>,
    started: Instant,
    /// The live diarizer's audio, for system audio when it runs.
    diarizer: Option<mpsc::Sender<Vec<f32>>>,
}

impl Feed {
    fn run(self, capture: Capture, events: mpsc::Receiver<CaptureEvent>) {
        // Capture runs until this thread ends.
        let _capture = capture;
        match create_detector(VadBackend::Silero, &self.app) {
            Ok(mut detector) => {
                let mut segmenter = Segmenter::new(detector.frame_samples());
                self.listen(&events, &mut segmenter, |frame| {
                    detector.is_voice(frame).unwrap_or(false)
                });
                self.queue(segmenter.finish().into_iter().collect());
            }
            Err(e) => self.gap(format!("Voice detection could not start: {e:#}")),
        }
        let (shared, wake) = &*self.shared;
        lock(shared).feeding -= 1;
        wake.notify_all();
    }

    fn listen(
        &self,
        events: &mpsc::Receiver<CaptureEvent>,
        segmenter: &mut Segmenter,
        mut is_voice: impl FnMut(&[f32]) -> bool,
    ) {
        let mut meter = LevelMeter::default();
        while !self.stop.load(Ordering::Acquire) {
            let utterances = match events.recv_timeout(CAPTURE_POLL) {
                Ok(CaptureEvent::Audio(chunk)) => {
                    let paused = self.paused.load(Ordering::Acquire);
                    if let Some(level) = meter.push(&chunk) {
                        let level = if paused { 0.0 } else { level };
                        let source = self.source;
                        emit(
                            &self.app,
                            self.meeting_id,
                            MeetingUpdateKind::Level { source, level },
                        );
                    }
                    if let Some(diarizer) = &self.diarizer {
                        // Silence while paused keeps both clocks together.
                        let audio = if paused {
                            vec![0.0; chunk.len()]
                        } else {
                            chunk.clone()
                        };
                        let _ = diarizer.send(audio);
                    }
                    if paused {
                        // Nothing is heard, but the clock keeps time.
                        segmenter.skip(chunk.len() as u64 * 1000 / u64::from(TARGET_RATE))
                    } else {
                        segmenter.push(&chunk, &mut is_voice)
                    }
                }
                Ok(CaptureEvent::Glitch) => Vec::new(),
                Ok(CaptureEvent::Rerouted) => segmenter.skip(0),
                Ok(CaptureEvent::Failed(reason)) => {
                    self.gap(reason);
                    return;
                }
                Err(RecvTimeoutError::Timeout) => Vec::new(),
                Err(RecvTimeoutError::Disconnected) => {
                    self.gap("Capture stopped".to_string());
                    return;
                }
            };
            self.queue(utterances);
        }
    }

    fn queue(&self, utterances: Vec<UtteranceAudio>) {
        if utterances.is_empty() {
            return;
        }
        let (shared, wake) = &*self.shared;
        let mut shared = lock(shared);
        for audio in utterances {
            shared.queue.push(Job {
                source: self.source,
                audio,
            });
        }
        wake.notify_all();
    }

    /// This source stopped; the rest of the meeting goes on without it.
    fn gap(&self, reason: String) {
        warn!("Meeting capture {:?} stopped: {reason}", self.source);
        let at = self.started.elapsed().as_millis() as u64;
        let gap = Gap {
            source: self.source,
            start_ms: at,
            end_ms: at,
            reason,
        };
        lock(&self.gaps).push(gap.clone());
        emit(&self.app, self.meeting_id, MeetingUpdateKind::Gap { gap });
    }
}

struct Engine(Arc<TranscriptionManager>);

impl Transcriber for Engine {
    fn transcribe(&self, audio: Vec<f32>) -> anyhow::Result<String> {
        self.0.transcribe(audio)
    }
}

/// The transcriber thread: queued utterances → blocks, saved and sent.
struct Work {
    app: AppHandle,
    meeting_id: i64,
    shared: SharedQueue,
    gaps: Arc<Mutex<Vec<Gap>>>,
    transcription: Arc<TranscriptionManager>,
    notes: Arc<NotesStore>,
    /// What the live diarizer has heard, and its thread.
    heard: Option<Arc<Mutex<Heard>>>,
    diarizer: Option<JoinHandle<()>>,
}

/// What the worker does next.
enum Next {
    Job(Job),
    /// Nothing queued for a while: a moment to label speakers.
    Idle,
    /// Capture has ended and the queue is empty.
    Done,
}

impl Work {
    fn run(mut self) -> Option<Meeting> {
        let engine = Engine(self.transcription.clone());
        let mut blocks = BlockEngine::new();
        let mut waiting = Waiting::default();
        loop {
            let job = match self.next_job() {
                Next::Job(job) => job,
                Next::Idle => {
                    self.label(&mut waiting, &mut blocks);
                    continue;
                }
                Next::Done => break,
            };
            // Dictation goes first: wait out a recording and its transcription.
            while crate::tray::dictation_in_progress(&self.app) {
                thread::sleep(DICTATION_POLL);
            }
            let (source, start_ms, end_ms) = (job.source, job.audio.start_ms, job.audio.end_ms);
            if source == Source::System && job.audio.is_final && self.heard.is_some() {
                waiting.add(job.audio.id, start_ms, end_ms);
            }
            let outcome = catch_unwind(AssertUnwindSafe(|| run_job(job, &mut blocks, &engine)))
                .unwrap_or_else(|_| JobOutcome {
                    changes: Vec::new(),
                    failure: Some(Gap {
                        source,
                        start_ms,
                        end_ms,
                        reason: "Transcription crashed".to_string(),
                    }),
                });
            self.apply(outcome.changes);
            if let Some(gap) = outcome.failure {
                warn!("Meeting speech could not be transcribed: {}", gap.reason);
                lock(&self.gaps).push(gap.clone());
                emit(&self.app, self.meeting_id, MeetingUpdateKind::Gap { gap });
            }
            self.label(&mut waiting, &mut blocks);
        }
        // The diarizer flushes once system capture has ended; its last turns
        // label what is left before the blocks close.
        if let Some(diarizer) = self.diarizer.take() {
            let _ = diarizer.join();
            self.label(&mut waiting, &mut blocks);
        }
        self.apply(blocks.stop());
        self.transcription.set_meeting_active(false);
        self.transcription.maybe_unload_immediately("meeting");

        let gaps = lock(&self.gaps).clone();
        match self.notes.end_meeting(self.meeting_id, &gaps) {
            Ok(meeting) => {
                info!("Meeting {} ended", meeting.id);
                emit(
                    &self.app,
                    self.meeting_id,
                    MeetingUpdateKind::Ended {
                        meeting: meeting.clone(),
                    },
                );
                Some(meeting)
            }
            Err(e) => {
                error!("Failed to close meeting {}: {e:#}", self.meeting_id);
                None
            }
        }
    }

    /// The next utterance; `Idle` when none came within the poll.
    fn next_job(&self) -> Next {
        let (shared, wake) = &*self.shared;
        let mut shared = lock(shared);
        if let Some(job) = shared.queue.pop() {
            return Next::Job(job);
        }
        if shared.feeding == 0 {
            return Next::Done;
        }
        shared = wake
            .wait_timeout(shared, WORKER_POLL)
            .map(|(guard, _)| guard)
            .unwrap_or_else(|poisoned| poisoned.into_inner().0);
        match shared.queue.pop() {
            Some(job) => Next::Job(job),
            None if shared.feeding == 0 => Next::Done,
            None => Next::Idle,
        }
    }

    /// Moves the utterances the diarizer has covered to their speakers.
    fn label(&self, waiting: &mut Waiting, blocks: &mut BlockEngine) {
        let Some(heard) = &self.heard else {
            return;
        };
        if waiting.is_empty() {
            return;
        }
        let labelled = waiting.label(&lock(heard));
        for (utterance, speaker_key) in labelled {
            self.apply(blocks.relabel(Source::System, utterance, &speaker_key));
        }
    }

    fn apply(&self, changes: Vec<BlockChange>) {
        for change in changes {
            let saved = match &change {
                BlockChange::Upsert { block, .. } => self.notes.save_block(self.meeting_id, block),
                BlockChange::Retract { id, .. } => self.notes.remove_block(self.meeting_id, *id),
            };
            if let Err(e) = saved {
                error!("Failed to save a meeting block: {e:#}");
            }
            emit(
                &self.app,
                self.meeting_id,
                MeetingUpdateKind::Block { change },
            );
        }
    }
}
