//! System audio for meetings: what the computer plays (everyone else on the
//! call), captured on Windows through WASAPI loopback on the default output
//! device, without a meeting bot and without a virtual audio driver. The
//! meeting's own microphone stream (the default input) is opened the same way,
//! beside dictation's recorder, so a meeting never takes over dictation's mic.
//!
//! Capture runs on its own thread, which owns the cpal stream, and hands out
//! 16 kHz mono chunks; the transcriber and the level meter read those. Stopping
//! ends the thread and the stream. Nothing is written to disk here.

use std::sync::mpsc::Sender;

/// The rate the speech engines take.
pub const TARGET_RATE: u32 = 16_000;

/// Interleaved device audio to 16 kHz mono: channels are averaged, then each
/// output sample is the mean of the input samples it covers (a box filter,
/// enough to keep speech clean when going down from 44.1 or 48 kHz).
#[derive(Debug)]
pub struct Downsampler {
    channels: usize,
    /// Input samples per output sample.
    step: f64,
    /// How far into the current output sample's window we are, in input samples.
    filled: f64,
    sum: f64,
    count: f64,
}

impl Downsampler {
    pub fn new(input_rate: u32, channels: u16) -> Self {
        Self {
            channels: usize::from(channels.max(1)),
            step: f64::from(input_rate.max(1)) / f64::from(TARGET_RATE),
            filled: 0.0,
            sum: 0.0,
            count: 0.0,
        }
    }

    pub fn push(&mut self, interleaved: &[f32], out: &mut Vec<f32>) {
        for frame in interleaved.chunks(self.channels) {
            let mono = frame.iter().map(|&s| f64::from(s)).sum::<f64>() / frame.len() as f64;
            if self.step <= 1.0 {
                // Already at or below 16 kHz: pass through (upsampling is not
                // needed for any real output device).
                out.push(mono as f32);
                continue;
            }
            let room = self.step - self.filled;
            if room > 1.0 {
                self.sum += mono;
                self.count += 1.0;
                self.filled += 1.0;
            } else {
                // This input sample straddles the window's end: its share
                // before the end closes this output sample, the rest opens the next.
                self.sum += mono * room;
                self.count += room;
                out.push((self.sum / self.count) as f32);
                let rest = 1.0 - room;
                self.sum = mono * rest;
                self.count = rest;
                self.filled = rest;
            }
        }
    }
}

/// Root-mean-square level of a chunk, 0.0–1.0, for the meter.
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    power.sqrt().min(1.0)
}

/// What a level meter shows, about ten times a second: the loudest chunk's
/// RMS in each 100 ms of audio.
#[derive(Debug, Default)]
pub struct LevelMeter {
    samples: usize,
    peak: f32,
}

impl LevelMeter {
    const EVERY: usize = TARGET_RATE as usize / 10;

    pub fn push(&mut self, chunk: &[f32]) -> Option<f32> {
        self.peak = self.peak.max(level(chunk));
        self.samples += chunk.len();
        if self.samples < Self::EVERY {
            return None;
        }
        self.samples = 0;
        Some(std::mem::take(&mut self.peak))
    }
}

/// Why system audio could not be captured, in words the app can show.
#[derive(Debug)]
pub struct CaptureError(pub String);

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CaptureError {}

/// Which default device a capture opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Endpoint {
    /// What the computer plays, through loopback.
    Speakers,
    Microphone,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Endpoint {
    fn what(self) -> &'static str {
        match self {
            Endpoint::Speakers => "system audio",
            Endpoint::Microphone => "the microphone",
        }
    }
}

/// What the capture thread sends.
#[derive(Debug)]
pub enum CaptureEvent {
    Audio(Vec<f32>),
    /// A buffer underrun or overrun: a few milliseconds may be missing, and
    /// capture goes on. Loopback reports these when playback starts or stops.
    Glitch,
    /// The default output changed (headphones plugged in); capture follows it.
    Rerouted,
    /// Capture stopped; the reason is for the user.
    Failed(String),
}

/// The first device called `wanted`, as dictation matches the microphone
/// chosen in Settings (by its name).
#[cfg_attr(not(windows), allow(dead_code))]
fn pick_by_name<I: IntoIterator<Item = String>>(names: I, wanted: &str) -> Option<usize> {
    names.into_iter().position(|name| name == wanted)
}

#[cfg(windows)]
pub use windows_capture::SystemAudio;

#[cfg(windows)]
mod windows_capture {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::mpsc;
    use std::thread::JoinHandle;

    /// A running capture; dropping it stops the capture.
    pub struct SystemAudio {
        stop: Option<mpsc::Sender<()>>,
        thread: Option<JoinHandle<()>>,
        pub device_name: String,
    }

    impl SystemAudio {
        /// Starts capturing the default output (loopback) or an input device
        /// (`microphone` by name, else the default) and sends 16 kHz mono
        /// chunks to `events` until stopped.
        pub fn start(
            endpoint: Endpoint,
            microphone: Option<String>,
            events: Sender<CaptureEvent>,
        ) -> Result<Self, CaptureError> {
            let (ready_tx, ready_rx) = mpsc::channel::<Result<String, CaptureError>>();
            let (stop_tx, stop_rx) = mpsc::channel::<()>();
            let thread = std::thread::Builder::new()
                .name(format!("meeting-capture-{endpoint:?}"))
                .spawn(move || {
                    let stream = match open(endpoint, microphone.as_deref(), events) {
                        Ok((stream, name)) => {
                            let _ = ready_tx.send(Ok(name));
                            stream
                        }
                        Err(error) => {
                            let _ = ready_tx.send(Err(error));
                            return;
                        }
                    };
                    // Held until Stop; the stream ends when it is dropped here.
                    let _ = stop_rx.recv();
                    drop(stream);
                })
                .map_err(|e| CaptureError(format!("Could not start {}: {e}", endpoint.what())))?;
            let device_name = ready_rx.recv().map_err(|_| {
                CaptureError(format!(
                    "Capturing {} stopped while starting",
                    endpoint.what()
                ))
            })??;
            Ok(Self {
                stop: Some(stop_tx),
                thread: Some(thread),
                device_name,
            })
        }

        pub fn stop(mut self) {
            self.finish();
        }

        fn finish(&mut self) {
            if let Some(stop) = self.stop.take() {
                let _ = stop.send(());
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    impl Drop for SystemAudio {
        fn drop(&mut self) {
            self.finish();
        }
    }

    /// The microphone chosen in Settings, if it is plugged in.
    fn named_input(host: &cpal::Host, wanted: &str) -> Option<cpal::Device> {
        let mut devices: Vec<cpal::Device> = host.input_devices().ok()?.collect();
        let names = devices.iter().map(|device| {
            device
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_default()
        });
        let index = pick_by_name(names, wanted)?;
        Some(devices.swap_remove(index))
    }

    fn open(
        endpoint: Endpoint,
        microphone: Option<&str>,
        events: Sender<CaptureEvent>,
    ) -> Result<(cpal::Stream, String), CaptureError> {
        let host = cpal::default_host();
        let device = match endpoint {
            Endpoint::Speakers => host.default_output_device().ok_or_else(|| {
                CaptureError("No speakers or headphones are set as the default output".into())
            })?,
            Endpoint::Microphone => {
                let chosen = microphone.and_then(|wanted| {
                    let found = named_input(&host, wanted);
                    if found.is_none() {
                        log::warn!(
                            "The chosen microphone is not connected; the meeting uses the default"
                        );
                    }
                    found
                });
                match chosen {
                    Some(device) => device,
                    None => host.default_input_device().ok_or_else(|| {
                        CaptureError("No microphone is set as the default input".into())
                    })?,
                }
            }
        };
        let name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "Default device".to_string());
        let supported = match endpoint {
            Endpoint::Speakers => device.default_output_config(),
            Endpoint::Microphone => device.default_input_config(),
        }
        .map_err(|e| CaptureError(format!("Could not read the audio format: {e}")))?;
        let config: cpal::StreamConfig = supported.config();
        let mut downsampler = Downsampler::new(config.sample_rate, config.channels);
        let audio_events = events.clone();
        let on_error = move |error: cpal::Error| {
            let event = match error.kind() {
                cpal::ErrorKind::Xrun => CaptureEvent::Glitch,
                cpal::ErrorKind::DeviceChanged => CaptureEvent::Rerouted,
                _ => CaptureEvent::Failed(error.to_string()),
            };
            let _ = events.send(event);
        };
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let mut out = Vec::with_capacity(data.len() / 2);
                    downsampler.push(data, &mut out);
                    if !out.is_empty() {
                        let _ = audio_events.send(CaptureEvent::Audio(out));
                    }
                },
                on_error,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    let floats: Vec<f32> = data.iter().map(|&s| f32::from(s) / 32_768.0).collect();
                    let mut out = Vec::with_capacity(floats.len() / 2);
                    downsampler.push(&floats, &mut out);
                    if !out.is_empty() {
                        let _ = audio_events.send(CaptureEvent::Audio(out));
                    }
                },
                on_error,
                None,
            ),
            other => {
                return Err(CaptureError(format!(
                    "The device uses an audio format this app cannot read yet ({other})"
                )))
            }
        }
        .map_err(|e| CaptureError(format!("Could not capture {}: {e}", endpoint.what())))?;
        stream
            .play()
            .map_err(|e| CaptureError(format!("Could not start {}: {e}", endpoint.what())))?;
        Ok((stream, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_microphone_is_found_by_name() {
        let names = || ["Speakers".to_string(), "Headset".into(), "Headset".into()];
        assert_eq!(pick_by_name(names(), "Headset"), Some(1));
        assert_eq!(pick_by_name(names(), "USB mic"), None);
    }

    #[test]
    fn the_meter_reports_the_loudest_chunk_ten_times_a_second() {
        let mut meter = LevelMeter::default();
        let reports: Vec<f32> = (0..20)
            .filter_map(|i| meter.push(&[if i == 3 { 0.5 } else { 0.1 }; 160]))
            .collect();
        assert_eq!(reports.len(), 2);
        assert!((reports[0] - 0.5).abs() < 1e-6);
        assert!((reports[1] - 0.1).abs() < 1e-6);
    }

    #[test]
    fn stereo_48k_becomes_a_third_as_many_mono_samples() {
        let mut down = Downsampler::new(48_000, 2);
        let input: Vec<f32> = (0..48_000).flat_map(|_| [0.5_f32, -0.5]).collect();
        let mut out = Vec::new();
        down.push(&input, &mut out);
        assert!((15_999..=16_000).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|s| s.abs() < 1e-6), "left and right cancel");
    }

    #[test]
    fn rates_that_do_not_divide_evenly_keep_the_level_and_the_length() {
        let mut down = Downsampler::new(44_100, 1);
        let mut out = Vec::new();
        for _ in 0..10 {
            down.push(&vec![0.25_f32; 4_410], &mut out);
        }
        assert!((15_999..=16_001).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|s| (s - 0.25).abs() < 1e-4));
    }

    #[test]
    fn a_tone_keeps_its_loudness() {
        let mut down = Downsampler::new(48_000, 1);
        let tone: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 300.0 / 48_000.0).sin() * 0.5)
            .collect();
        let mut out = Vec::new();
        down.push(&tone, &mut out);
        let rms = level(&out);
        assert!((rms - 0.5 / 2f32.sqrt()).abs() < 0.01, "{rms}");
        assert_eq!(level(&[]), 0.0);
    }
}
