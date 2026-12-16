//! `--diarize-file`: the lab's check of a diarization model (who spoke when)
//! on one recording, before any of it reaches meetings. It prints speaker
//! turns and timings only, never text, so its output is safe to keep.
//!
//! Each run reads the whole WAV once offline and then replays it as a live
//! stream at each low-latency preset, fed in 160 ms pieces as the meeting
//! capture delivers them, and reports how far the final turns trail the audio
//! and the turns final by the time the audio ended.
//!
//! [`start_live`] runs the same model beside a meeting's system audio, on the
//! HighLatency preset the check chose (affordable on a laptop CPU, turns about
//! ten seconds behind the audio).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use log::{info, warn};
use serde::Serialize;

use super::speakers::{Heard, Turn};
use transcribe_cpp::{
    Backend, DiarizeExtension, DiarizeOptions, Model, ModelOptions, Role, SortformerDiarizeOptions,
    SortformerPreset, SpeakerSegment,
};

/// 160 ms at 16 kHz: the size of the pieces a live stream is fed.
const PIECE: usize = 2_560;

/// The diarizer meetings use, in a folder of its own beside the speech
/// models, so the transcription model list never offers it.
pub const MODEL_FILE: &str = "diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf";

pub fn model_path(models_dir: &Path) -> PathBuf {
    models_dir.join("diarizer").join(MODEL_FILE)
}

/// A live diarizer: send it system audio (16 kHz, zeros while paused so its
/// clock keeps the segmenter's time) and read what it has heard. Dropping
/// the sender ends the stream; the thread then flushes, marks the turns
/// done and exits.
pub struct Live {
    pub audio: mpsc::Sender<Vec<f32>>,
    pub heard: Arc<Mutex<Heard>>,
    pub thread: JoinHandle<()>,
}

pub fn start_live(model_path: PathBuf) -> Live {
    let (audio, chunks) = mpsc::channel::<Vec<f32>>();
    let heard = Arc::new(Mutex::new(Heard::default()));
    let shared = heard.clone();
    let thread = thread::Builder::new()
        .name("meeting-diarizer".into())
        .spawn(move || {
            if let Err(e) = listen(&model_path, &chunks, &shared) {
                warn!("Meeting speakers stopped: {e}");
            }
            // Done either way: what was heard is final, the rest stays Others.
            shared.lock().unwrap_or_else(|p| p.into_inner()).done = true;
        })
        .expect("failed to start the meeting diarizer");
    Live {
        audio,
        heard,
        thread,
    }
}

fn listen(
    model_path: &Path,
    chunks: &mpsc::Receiver<Vec<f32>>,
    heard: &Mutex<Heard>,
) -> Result<(), String> {
    crate::audio_toolkit::vad::init_cpu_backends().map_err(|e| e.to_string())?;
    let model = Model::load_with(
        model_path,
        &ModelOptions {
            backend: Backend::Cpu,
            ..Default::default()
        },
    )
    .map_err(|e| format!("cannot load the diarizer: {e}"))?;
    let mut session = model.diarize_session().map_err(|e| e.to_string())?;
    let mut stream = session
        .stream(&options(SortformerPreset::HighLatency))
        .map_err(|e| e.to_string())?;
    info!("Meeting speakers started");
    let publish = |update: transcribe_cpp::DiarizeUpdate| {
        let mut heard = heard.lock().unwrap_or_else(|p| p.into_inner());
        heard.turns = turns(&update.segments);
        heard.covered_ms = update.processed_ms;
    };
    let mut pending: Vec<f32> = Vec::with_capacity(PIECE * 2);
    // Audio that arrived while the model loaded waits in the channel.
    for chunk in chunks.iter() {
        pending.extend_from_slice(&chunk);
        if pending.len() >= PIECE {
            publish(stream.feed(&pending).map_err(|e| e.to_string())?);
            pending.clear();
        }
    }
    if !pending.is_empty() {
        stream.feed(&pending).map_err(|e| e.to_string())?;
    }
    publish(stream.flush().map_err(|e| e.to_string())?);
    Ok(())
}

#[derive(Serialize)]
struct Run {
    mode: &'static str,
    compute_ms: u128,
    /// Audio covered by final turns when the stream ended (live runs only).
    covered_ms: Option<i64>,
    /// How far the end of the final turns trailed the audio fed, after each
    /// piece (live runs only).
    mean_lag_ms: Option<i64>,
    max_lag_ms: Option<i64>,
    turns: Vec<Turn>,
}

#[derive(Serialize)]
struct Report {
    audio_ms: i64,
    max_speakers: i32,
    runs: Vec<Run>,
}

/// Turns in time order, speaker ids as the model gives them (from 1).
pub fn turns(segments: &[SpeakerSegment]) -> Vec<Turn> {
    let mut turns: Vec<Turn> = segments
        .iter()
        .filter(|s| s.t1_ms > s.t0_ms)
        .map(|s| Turn {
            speaker: s.speaker_id,
            start_ms: s.t0_ms,
            end_ms: s.t1_ms,
        })
        .collect();
    turns.sort_by_key(|t| (t.start_ms, t.speaker));
    turns
}

fn options(preset: SortformerPreset) -> DiarizeOptions {
    DiarizeOptions {
        family: Some(DiarizeExtension::Sortformer(SortformerDiarizeOptions {
            preset: Some(preset),
        })),
    }
}

/// Runs the check and prints the JSON report. Returns the exit code: 0 ok,
/// 1 a model or runtime failure, 2 bad input.
pub fn run_file(wav: &Path, model_path: &Path) -> i32 {
    match report(wav, model_path) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string(&report).expect("the report is serializable")
            );
            0
        }
        Err((code, message)) => {
            eprintln!("error: {message}");
            code
        }
    }
}

fn report(wav: &Path, model_path: &Path) -> Result<Report, (i32, String)> {
    let spec = hound::WavReader::open(wav)
        .map_err(|e| (2, format!("cannot open {}: {e}", wav.display())))?
        .spec();
    if spec.sample_rate != 16_000 || spec.channels != 1 || spec.bits_per_sample != 16 {
        return Err((2, "expected 16 kHz mono 16-bit PCM WAV".to_string()));
    }
    let pcm = crate::audio_toolkit::read_wav_samples(wav)
        .map_err(|e| (2, format!("cannot read {}: {e}", wav.display())))?;

    crate::audio_toolkit::vad::init_cpu_backends().map_err(|e| (1, e.to_string()))?;
    let model = Model::load_with(
        model_path,
        &ModelOptions {
            backend: Backend::Cpu,
            ..Default::default()
        },
    )
    .map_err(|e| (1, format!("cannot load the diarizer: {e}")))?;
    if !model.roles().contains(Role::Diarize) {
        return Err((2, "this model does not diarize".to_string()));
    }
    let info = model.diarize_info().map_err(|e| (1, e.to_string()))?;
    let mut session = model.diarize_session().map_err(|e| (1, e.to_string()))?;
    let failed = |e: transcribe_cpp::Error| (1, e.to_string());

    let mut runs = Vec::new();
    let started = Instant::now();
    let segments = session
        .run(&pcm, &options(SortformerPreset::VeryHighLatency))
        .map_err(failed)?;
    runs.push(Run {
        mode: "offline",
        compute_ms: started.elapsed().as_millis(),
        covered_ms: None,
        mean_lag_ms: None,
        max_lag_ms: None,
        turns: turns(&segments),
    });

    if info.supports_streaming {
        for (mode, preset) in [
            ("live-low", SortformerPreset::LowLatency),
            ("live-high", SortformerPreset::HighLatency),
        ] {
            let started = Instant::now();
            let mut stream = session.stream(&options(preset)).map_err(failed)?;
            let mut fed = 0i64;
            let mut lags = Vec::new();
            let mut last = None;
            for piece in pcm.chunks(PIECE) {
                let update = stream.feed(piece).map_err(failed)?;
                fed += (piece.len() / 16) as i64;
                lags.push(fed - update.processed_ms);
                last = Some(update);
            }
            // The turns a live view would have shown once the audio ended,
            // not the flush, which equals an offline run of the same preset.
            let last = last.unwrap_or_default();
            runs.push(Run {
                mode,
                compute_ms: started.elapsed().as_millis(),
                covered_ms: Some(last.processed_ms),
                mean_lag_ms: Some(lags.iter().sum::<i64>() / lags.len().max(1) as i64),
                max_lag_ms: lags.iter().copied().max(),
                turns: turns(&last.segments),
            });
        }
    }

    Ok(Report {
        audio_ms: (pcm.len() / 16) as i64,
        max_speakers: info.max_speakers,
        runs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(speaker_id: i32, t0_ms: i64, t1_ms: i64) -> SpeakerSegment {
        SpeakerSegment {
            t0_ms,
            t1_ms,
            speaker_id,
            p: f32::NAN,
        }
    }

    #[test]
    fn turns_come_out_in_time_order_without_empty_ones() {
        let got = turns(&[
            segment(2, 3_000, 4_000),
            segment(1, 0, 1_500),
            segment(1, 5_000, 5_000),
            segment(1, 2_000, 2_800),
        ]);
        let starts: Vec<(i32, i64)> = got.iter().map(|t| (t.speaker, t.start_ms)).collect();
        assert_eq!(starts, vec![(1, 0), (1, 2_000), (2, 3_000)]);
    }
}
