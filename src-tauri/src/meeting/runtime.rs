//! A running meeting: one capture thread per source (the microphone, system
//! audio) cuts speech into utterances, and one worker transcribes them with
//! the dictation engine, behind dictation, saving each block as it changes
//! and sending it to the window. One meeting runs at a time; stopping
//! finishes the transcripts already queued, then closes the meeting record.
//!
//! With the diarizer model installed, system audio also goes to a live
//! diarizer, and each final "Others" utterance moves to "Speaker N" once the
//! diarizer's turns cover it (about ten seconds later).
//!
//! A recording opened as a meeting goes the same way: its audio is read in
//! place of a device, as fast as it is transcribed.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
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
use crate::managers::audio::{create_detector, AudioRecordingManager};
use crate::managers::meetings::{Gap, Meeting};
use crate::managers::model::ModelManager;
use crate::managers::notes::NotesStore;
use crate::managers::transcription::TranscriptionManager;
use crate::overlay::{show_notice_overlay, OverlayNotice};
use crate::settings::{get_settings, VadBackend};

/// How often a waiting job checks whether dictation has finished.
const DICTATION_POLL: Duration = Duration::from_millis(200);
/// How long a capture thread waits for audio before checking for Stop.
const CAPTURE_POLL: Duration = Duration::from_millis(100);
/// How long to wait between tries to open a lost device again.
const REOPEN_POLL: Duration = Duration::from_secs(1);
/// How long a lost device is waited for; the meeting goes on without it after.
const REOPEN_LIMIT: Duration = Duration::from_secs(10 * 60);
/// A source lost again this soon after it came back continues the same gap.
const SAME_GAP_MS: u64 = 5_000;
/// How long the worker sleeps between checks when nothing is queued.
const WORKER_POLL: Duration = Duration::from_millis(500);
/// Nothing said for this long: the user may have forgotten the meeting.
const QUIET_LIMIT: Duration = Duration::from_secs(10 * 60);
/// A recording is read in pieces this long (one second)...
const FILE_PIECE: usize = TARGET_RATE as usize;
/// ...while fewer utterances than this wait for the transcriber.
const FILE_BACKLOG: usize = 4;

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
    /// A block was marked as important, with the shortcut.
    Marked {
        block_id: u64,
    },
    /// How much of a recording opened as a meeting is transcribed.
    Progress {
        done_ms: u64,
    },
    /// The meeting is closed: stopped, or every source was lost for good.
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
    /// For a recording opened as a meeting: its length, and how much of it is
    /// transcribed.
    pub file_ms: Option<u64>,
    pub done_ms: u64,
}

/// What marking the latest words did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marked {
    Yes,
    NothingSaid,
    NoMeeting,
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

impl Shared {
    /// What the worker can do now, if anything. A recording has nothing to
    /// catch up with: while it is paused its utterances wait, and once it is
    /// stopped they are dropped. A live meeting always finishes what was said.
    fn next(&mut self, recording: bool, paused: bool, stopped: bool) -> Option<Next> {
        if recording && stopped {
            self.queue = JobQueue::default();
        }
        if recording && paused && !self.queue.is_empty() {
            return None;
        }
        match self.queue.pop() {
            Some(job) => Some(Next::Job(job)),
            None if self.feeding == 0 => Some(Next::Done),
            None => None,
        }
    }
}

type SharedQueue = Arc<(Mutex<Shared>, Condvar)>;

/// Where a source's audio comes from.
enum Input {
    Device(Capture, mpsc::Receiver<CaptureEvent>),
    File(Vec<f32>),
}

/// When a quiet meeting is worth a reminder: every `QUIET_LIMIT` without a
/// word, not counting the time it was paused.
struct Quiet {
    since: Instant,
}

impl Quiet {
    fn due(&mut self, now: Instant, paused: bool) -> bool {
        let due = !paused && now.duration_since(self.since) >= QUIET_LIMIT;
        if paused || due {
            self.since = now;
        }
        due
    }
}

struct Running {
    meeting: Meeting,
    file_ms: Option<u64>,
    done_ms: Arc<AtomicU64>,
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
    /// The meeting that was stopped and is not closed yet, or 0.
    closing: AtomicI64,
}

impl MeetingManager {
    pub fn new(app: &AppHandle) -> Self {
        Self {
            app: app.clone(),
            running: Mutex::new(None),
            closing: AtomicI64::new(0),
        }
    }

    pub fn status(&self) -> Option<MeetingStatus> {
        lock(&self.running)
            .as_ref()
            .filter(|running| !running.worker.is_finished())
            .map(|running| MeetingStatus {
                meeting: running.meeting.clone(),
                paused: running.paused.load(Ordering::Acquire),
                file_ms: running.file_ms,
                done_ms: running.done_ms.load(Ordering::Acquire),
            })
    }

    /// Marks what was said last in the running meeting.
    pub fn mark_latest(&self) -> Result<Marked, String> {
        let Some(status) = self.status() else {
            return Ok(Marked::NoMeeting);
        };
        let id = status.meeting.id;
        let marked = self
            .app
            .state::<Arc<NotesStore>>()
            .mark_latest_block(id)
            .map_err(|e| format!("{e:#}"))?;
        Ok(match marked {
            Some(block_id) => {
                emit(&self.app, id, MeetingUpdateKind::Marked { block_id });
                Marked::Yes
            }
            None => Marked::NothingSaid,
        })
    }

    /// Whether meeting `id` is still being recorded, or closing.
    pub fn is_recording(&self, id: i64) -> bool {
        self.status().is_some_and(|status| status.meeting.id == id)
            || self.closing.load(Ordering::Acquire) == id
    }

    pub fn start(
        &self,
        title: &str,
        microphone: bool,
        system_audio: bool,
    ) -> Result<Meeting, String> {
        let mut running = lock(&self.running);
        self.close_previous(&mut running)?;
        if !microphone && !system_audio {
            return Err("Choose the microphone, system audio or both".to_string());
        }
        // Open the devices first, so a missing one fails before a meeting is
        // recorded. A capture stops when it is dropped.
        let settings = get_settings(&self.app);
        let mut inputs = Vec::new();
        for (wanted, source) in [(microphone, Source::Mic), (system_audio, Source::System)] {
            if wanted {
                let (sender, receiver) = mpsc::channel();
                // The microphones ranked in Settings, as dictation uses them.
                let microphones = settings.wanted_microphones();
                let capture = open_capture(source, microphones, sender)?;
                inputs.push((source, Input::Device(capture, receiver)));
            }
        }
        self.launch(&mut running, title, inputs, None)
    }

    /// Transcribes a recording (16 kHz mono) as a meeting of its own.
    pub fn start_file(&self, title: &str, samples: Vec<f32>) -> Result<MeetingStatus, String> {
        {
            let mut running = lock(&self.running);
            self.close_previous(&mut running)?;
            let length = samples.len() as u64 * 1000 / u64::from(TARGET_RATE);
            let inputs = vec![(Source::System, Input::File(samples))];
            self.launch(&mut running, title, inputs, Some(length))?;
        }
        self.status()
            .ok_or_else(|| "The recording could not be read".to_string())
    }

    /// Records the meeting and starts its threads.
    fn launch(
        &self,
        running: &mut Option<Running>,
        title: &str,
        inputs: Vec<(Source, Input)>,
        file_ms: Option<u64>,
    ) -> Result<Meeting, String> {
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

        let sources: Vec<Source> = inputs.iter().map(|(source, _)| *source).collect();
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
        let done_ms = Arc::new(AtomicU64::new(0));
        let gaps = Arc::new(Mutex::new(Vec::new()));
        let shared: SharedQueue = Arc::new((
            Mutex::new(Shared {
                queue: JobQueue::default(),
                feeding: inputs.len(),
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
        let feeders = inputs
            .into_iter()
            .map(|(source, input)| {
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
                    .spawn(move || feed.run(input))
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
                stop: stop.clone(),
                paused: paused.clone(),
                file_ms,
                done_ms: done_ms.clone(),
            };
            thread::Builder::new()
                .name("meeting-transcriber".into())
                .spawn(move || work.run())
                .expect("failed to start the meeting transcriber")
        };
        *running = Some(Running {
            meeting: meeting.clone(),
            file_ms,
            done_ms,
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
        let running = {
            let mut running = lock(&self.running);
            let running = running
                .take()
                .ok_or_else(|| "No meeting is running".to_string())?;
            self.closing.store(running.meeting.id, Ordering::Release);
            running
        };
        let closed = running.finish();
        self.closing.store(0, Ordering::Release);
        closed
            .ok_or_else(|| "The meeting could not be closed; it is closed on the next start".into())
    }

    /// Makes room for a new meeting: one still running or closing refuses it;
    /// one that closed itself because every source was lost is cleared away.
    fn close_previous(&self, running: &mut Option<Running>) -> Result<(), String> {
        if self.closing.load(Ordering::Acquire) != 0 {
            return Err("The last meeting is still being finished; try again shortly".to_string());
        }
        if running
            .as_ref()
            .is_some_and(|previous| !previous.worker.is_finished())
        {
            return Err("A meeting is already running".to_string());
        }
        if let Some(previous) = running.take() {
            previous.finish();
        }
        Ok(())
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
    fn run(self, input: Input) {
        match create_detector(VadBackend::Silero, &self.app) {
            Ok(mut detector) => {
                let mut segmenter = Segmenter::new(detector.frame_samples());
                let mut is_voice = |frame: &[f32]| detector.is_voice(frame).unwrap_or(false);
                let mut open = match input {
                    Input::Device(capture, events) => Some((capture, events)),
                    Input::File(samples) => {
                        self.read(&samples, &mut segmenter, &mut is_voice);
                        None
                    }
                };
                while let Some((capture, events)) = open.take() {
                    let ended = self.listen(&events, &mut segmenter, &mut is_voice);
                    // Closed before it is opened again.
                    drop(capture);
                    if let Err(reason) = ended {
                        open = self.reopen(reason, &mut segmenter);
                    }
                }
                self.queue(segmenter.finish().into_iter().collect());
            }
            Err(e) => {
                self.gap(&format!("Voice detection could not start: {e:#}"), None);
            }
        }
        let (shared, wake) = &*self.shared;
        lock(shared).feeding -= 1;
        wake.notify_all();
    }

    /// Reads a recording to its end, or until the meeting stops. Only finished
    /// utterances are worth transcribing: nobody waits for a sentence to end.
    fn read(
        &self,
        samples: &[f32],
        segmenter: &mut Segmenter,
        mut is_voice: impl FnMut(&[f32]) -> bool,
    ) {
        for piece in samples.chunks(FILE_PIECE) {
            while !self.stop.load(Ordering::Acquire)
                && (self.paused.load(Ordering::Acquire)
                    || lock(&self.shared.0).queue.len() >= FILE_BACKLOG)
            {
                thread::sleep(CAPTURE_POLL);
            }
            if self.stop.load(Ordering::Acquire) {
                return;
            }
            if let Some(diarizer) = &self.diarizer {
                let _ = diarizer.send(piece.to_vec());
            }
            let mut utterances = segmenter.push(piece, &mut is_voice);
            utterances.retain(|utterance| utterance.is_final);
            self.queue(utterances);
        }
    }

    /// Reads the capture until the meeting stops; `Err` is why the device was
    /// lost.
    fn listen(
        &self,
        events: &mpsc::Receiver<CaptureEvent>,
        segmenter: &mut Segmenter,
        mut is_voice: impl FnMut(&[f32]) -> bool,
    ) -> Result<(), String> {
        let mut meter = LevelMeter::default();
        while !self.stop.load(Ordering::Acquire) {
            let utterances = match events.recv_timeout(CAPTURE_POLL) {
                Ok(CaptureEvent::Audio(chunk)) => {
                    let paused = self.paused.load(Ordering::Acquire) || self.dictating();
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
                    self.queue(segmenter.skip(0));
                    return Err(reason);
                }
                Err(RecvTimeoutError::Timeout) => Vec::new(),
                Err(RecvTimeoutError::Disconnected) => {
                    self.queue(segmenter.skip(0));
                    return Err("Capture stopped".to_string());
                }
            };
            self.queue(utterances);
        }
        Ok(())
    }

    /// Words said into a dictation belong to the app they are typed in, not to
    /// the meeting.
    fn dictating(&self) -> bool {
        self.source == Source::Mic
            && self
                .app
                .try_state::<Arc<AudioRecordingManager>>()
                .is_some_and(|dictation| dictation.is_recording())
    }

    /// Opens the source again after its device was lost (a headset unplugged),
    /// on the default device if it does not come back. The missing time stays
    /// in the transcript as a gap, and both clocks keep time. `None` when the
    /// meeting stopped or the wait was too long.
    fn reopen(
        &self,
        reason: String,
        segmenter: &mut Segmenter,
    ) -> Option<(Capture, mpsc::Receiver<CaptureEvent>)> {
        warn!("Meeting capture {:?} was lost: {reason}", self.source);
        let lost = Instant::now();
        let start_ms = self.gap(&reason, None);
        let source = self.source;
        emit(
            &self.app,
            self.meeting_id,
            MeetingUpdateKind::Level { source, level: 0.0 },
        );
        let mut skipped = 0;
        while !self.stop.load(Ordering::Acquire) && lost.elapsed() < REOPEN_LIMIT {
            thread::sleep(CAPTURE_POLL);
            let missing = lost.elapsed().as_millis() as u64;
            if missing - skipped < REOPEN_POLL.as_millis() as u64 {
                continue;
            }
            let (sender, receiver) = mpsc::channel();
            let microphones = get_settings(&self.app).wanted_microphones();
            let opened = open_capture(source, microphones, sender);
            let missing = lost.elapsed().as_millis() as u64;
            segmenter.skip(missing - skipped);
            if let Some(diarizer) = &self.diarizer {
                let samples = (missing - skipped) * u64::from(TARGET_RATE) / 1000;
                let _ = diarizer.send(vec![0.0; samples as usize]);
            }
            skipped = missing;
            self.gap(&reason, Some(start_ms));
            if let Ok(capture) = opened {
                info!("Meeting capture {source:?} is back after {missing} ms");
                return Some((capture, receiver));
            }
        }
        None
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

    /// This source is missing up to now: a new gap, or more of the one that
    /// began at `since`. Returns when the gap began.
    fn gap(&self, reason: &str, since: Option<u64>) -> u64 {
        let at = self.started.elapsed().as_millis() as u64;
        let gap = note_gap(&mut lock(&self.gaps), self.source, at, reason, since);
        let start_ms = gap.start_ms;
        emit(&self.app, self.meeting_id, MeetingUpdateKind::Gap { gap });
        start_ms
    }
}

/// Lengthens the source's gap that began at `since`, or that ended a moment
/// ago (a loose plug), to `at`; else adds one.
fn note_gap(gaps: &mut Vec<Gap>, source: Source, at: u64, reason: &str, since: Option<u64>) -> Gap {
    // Others may follow it: a sentence that failed meanwhile is a gap too.
    let open = gaps.iter_mut().rev().find(|gap| {
        gap.source == source
            && match since {
                Some(start) => gap.start_ms == start,
                None => gap.reason == reason && at.saturating_sub(gap.end_ms) < SAME_GAP_MS,
            }
    });
    if let Some(gap) = open {
        gap.end_ms = at;
        return gap.clone();
    }
    let gap = Gap {
        source,
        start_ms: at,
        end_ms: at,
        reason: reason.to_string(),
    };
    gaps.push(gap.clone());
    gap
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
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    /// The length of a recording opened as a meeting, and how much is done.
    file_ms: Option<u64>,
    done_ms: Arc<AtomicU64>,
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
        let mut quiet = Quiet {
            since: Instant::now(),
        };
        loop {
            let job = match self.next_job() {
                Next::Job(job) => job,
                Next::Idle => {
                    self.remind(&mut quiet);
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
            quiet.since = Instant::now();
            if self.file_ms.is_some() {
                self.done_ms.fetch_max(end_ms, Ordering::AcqRel);
                let done_ms = self.done_ms.load(Ordering::Acquire);
                emit(
                    &self.app,
                    self.meeting_id,
                    MeetingUpdateKind::Progress { done_ms },
                );
            }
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
        // A recording stopped early is as long as what was transcribed.
        let length = self.file_ms.map(|length| {
            if self.stop.load(Ordering::Acquire) {
                self.done_ms.load(Ordering::Acquire)
            } else {
                length
            }
        });
        match self.notes.end_meeting(self.meeting_id, &gaps, length) {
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

    /// Says that the meeting still runs, once nothing was said for a while. It
    /// never stops the meeting, and a dictation keeps the overlay.
    fn remind(&self, quiet: &mut Quiet) {
        if self.file_ms.is_some() || crate::tray::dictation_in_progress(&self.app) {
            return;
        }
        if quiet.due(Instant::now(), self.paused.load(Ordering::Acquire)) {
            show_notice_overlay(&self.app, OverlayNotice::MeetingQuiet);
        }
    }

    /// The next utterance; `Idle` when none came within the poll.
    fn next_job(&self) -> Next {
        let (shared, wake) = &*self.shared;
        let mut shared = lock(shared);
        let next = |shared: &mut Shared| {
            shared.next(
                self.file_ms.is_some(),
                self.paused.load(Ordering::Acquire),
                self.stop.load(Ordering::Acquire),
            )
        };
        if let Some(next) = next(&mut shared) {
            return next;
        }
        shared = wake
            .wait_timeout(shared, WORKER_POLL)
            .map(|(guard, _)| guard)
            .unwrap_or_else(|poisoned| poisoned.into_inner().0);
        next(&mut shared).unwrap_or(Next::Idle)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_meeting_is_worth_a_reminder_every_ten_minutes() {
        let start = Instant::now();
        let minutes = |minutes: u64| start + Duration::from_secs(minutes * 60);
        let mut quiet = Quiet { since: start };
        assert!(!quiet.due(minutes(9), false));
        assert!(quiet.due(minutes(10), false));
        assert!(!quiet.due(minutes(15), false));
        assert!(quiet.due(minutes(20), false));
        // Paused time does not count.
        assert!(!quiet.due(minutes(40), true));
        assert!(!quiet.due(minutes(49), false));
        assert!(quiet.due(minutes(50), false));
    }

    #[test]
    fn a_paused_recording_waits_and_a_stopped_one_drops_what_is_left() {
        let said = |id| Job {
            source: Source::System,
            audio: UtteranceAudio {
                id,
                start_ms: 0,
                end_ms: 1_000,
                samples: Vec::new(),
                is_final: true,
            },
        };
        let mut shared = Shared {
            queue: JobQueue::default(),
            feeding: 1,
        };
        shared.queue.push(said(1));
        shared.queue.push(said(2));
        assert!(shared.next(true, true, false).is_none());
        assert!(matches!(
            shared.next(true, false, false),
            Some(Next::Job(_))
        ));
        shared.feeding = 0;
        assert!(shared.next(true, true, false).is_none());
        assert!(matches!(shared.next(true, true, true), Some(Next::Done)));
        // A live meeting finishes what was said, paused or stopped.
        shared.queue.push(said(3));
        assert!(matches!(shared.next(false, true, true), Some(Next::Job(_))));
        assert!(matches!(shared.next(false, true, true), Some(Next::Done)));
    }

    #[test]
    fn a_lost_device_is_one_gap_that_grows_until_it_is_back() {
        let failed = Gap {
            source: Source::Mic,
            start_ms: 9_000,
            end_ms: 10_500,
            reason: "Transcription failed".to_string(),
        };
        let mut gaps = Vec::new();
        note_gap(&mut gaps, Source::Mic, 10_000, "unplugged", None);
        gaps.push(failed);
        let mut note = |source, at, since| note_gap(&mut gaps, source, at, "unplugged", since);
        assert_eq!(note(Source::Mic, 12_000, Some(10_000)).end_ms, 12_000);
        // Lost again at once: the same gap; the other source has its own.
        assert_eq!(note(Source::Mic, 14_000, None).start_ms, 10_000);
        assert_eq!(note(Source::System, 14_500, None).start_ms, 14_500);
        // Much later: another one.
        assert_eq!(note(Source::Mic, 60_000, None).start_ms, 60_000);
        assert_eq!(gaps.len(), 4);
        assert_eq!((gaps[0].start_ms, gaps[0].end_ms), (10_000, 14_000));
    }
}
