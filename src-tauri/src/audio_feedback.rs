use crate::audio_toolkit::audio::output_device_name;
use crate::settings::SoundTheme;
use crate::settings::{self, AppSettings};
use log::{debug, error, warn};
use rodio::cpal::traits::HostTrait;
use rodio::DeviceSinkBuilder;
use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::thread;
use tauri::{AppHandle, Manager};

pub enum SoundType {
    Start,
    Stop,
}

fn resolve_sound_path(
    app: &AppHandle,
    settings: &AppSettings,
    sound_type: SoundType,
) -> Option<PathBuf> {
    let sound_file = get_sound_path(settings, sound_type);
    let base_dir = get_sound_base_dir(settings);
    match base_dir {
        tauri::path::BaseDirectory::AppData => {
            crate::portable::resolve_app_data(app, &sound_file).ok()
        }
        _ => app.path().resolve(&sound_file, base_dir).ok(),
    }
}

fn get_sound_path(settings: &AppSettings, sound_type: SoundType) -> String {
    match (settings.sound_theme, sound_type) {
        (SoundTheme::Custom, SoundType::Start) => "custom_start.wav".to_string(),
        (SoundTheme::Custom, SoundType::Stop) => "custom_stop.wav".to_string(),
        (_, SoundType::Start) => settings.sound_theme.to_start_path(),
        (_, SoundType::Stop) => settings.sound_theme.to_stop_path(),
    }
}

fn get_sound_base_dir(settings: &AppSettings) -> tauri::path::BaseDirectory {
    match settings.sound_theme {
        SoundTheme::Custom => tauri::path::BaseDirectory::AppData,
        _ => tauri::path::BaseDirectory::Resource,
    }
}

pub fn play_feedback_sound(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if !settings.audio_feedback {
        return;
    }
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_async(app, path);
    }
}

pub fn play_feedback_sound_blocking(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if !settings.audio_feedback {
        return;
    }
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_blocking(app, &path);
    }
}

pub fn play_test_sound(app: &AppHandle, sound_type: SoundType) {
    let settings = settings::get_settings(app);
    if let Some(path) = resolve_sound_path(app, &settings, sound_type) {
        play_sound_blocking(app, &path);
    }
}

fn play_sound_async(app: &AppHandle, path: PathBuf) {
    let app_handle = app.clone();
    thread::spawn(move || {
        if let Err(e) = play_sound_at_path(&app_handle, path.as_path()) {
            error!("Failed to play sound '{}': {}", path.display(), e);
        }
    });
}

fn play_sound_blocking(app: &AppHandle, path: &Path) {
    if let Err(e) = play_sound_at_path(app, path) {
        error!("Failed to play sound '{}': {}", path.display(), e);
    }
}

fn play_sound_at_path(app: &AppHandle, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let settings = settings::get_settings(app);
    let volume = settings.audio_feedback_volume;
    let selected_device = settings.selected_output_device.clone();
    play_audio_file(path, selected_device, volume)
}

const CHIME_RATE: rodio::SampleRate = NonZero::new(44_100).unwrap();

/// Two bell notes, a fourth apart, that fade out: 1.2 seconds.
fn chime() -> Vec<f32> {
    let note = |at: f32, starts: f32, pitch: f32| {
        let t = at - starts;
        if t < 0.0 {
            return 0.0;
        }
        // The first 5 ms fade in, or the note clicks.
        let loud = (t / 0.005).min(1.0) * (-5.0 * t).exp();
        let turn = std::f32::consts::TAU * pitch * t;
        loud * (0.8 * turn.sin() + 0.2 * (2.0 * turn).sin())
    };
    let rate = CHIME_RATE.get();
    (0..rate * 6 / 5)
        .map(|sample| {
            let at = sample as f32 / rate as f32;
            0.5 * (note(at, 0.0, 659.3) + note(at, 0.18, 880.0))
        })
        .collect()
}

/// Rings once, for a timer, while `goes_on` holds; also with sound feedback off.
pub fn play_chime(
    app: &AppHandle,
    goes_on: impl Fn() -> bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let settings = settings::get_settings(app);
    let device_sink = open_sink(settings.selected_output_device)?;
    let player = rodio::Player::connect_new(device_sink.mixer());
    // Heard even when the feedback sounds are turned right down.
    player.set_volume(settings.audio_feedback_volume.max(0.3));
    player.append(rodio::buffer::SamplesBuffer::new(
        NonZero::<u16>::MIN, // one channel
        CHIME_RATE,
        chime(),
    ));
    while !player.empty() && goes_on() {
        thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

fn play_audio_file(
    path: &std::path::Path,
    selected_device: Option<String>,
    volume: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    let device_sink = open_sink(selected_device)?;
    let mixer = device_sink.mixer();

    let file = File::open(path)?;
    let buf_reader = BufReader::new(file);

    let player = rodio::play(mixer, buf_reader)?;
    player.set_volume(volume);
    player.sleep_until_end();

    Ok(())
}

fn open_sink(
    selected_device: Option<String>,
) -> Result<rodio::MixerDeviceSink, Box<dyn std::error::Error>> {
    let sink_builder = if let Some(device_name) = selected_device {
        if device_name == "Default" {
            debug!("Using default device");
            DeviceSinkBuilder::from_default_device()?
        } else {
            let host = crate::audio_toolkit::get_cpal_host();
            let found_device = host
                .output_devices()?
                .find(|device| output_device_name(device).as_deref() == Some(&device_name));

            match found_device {
                Some(device) => DeviceSinkBuilder::from_device(device)?,
                None => {
                    warn!("Device '{}' not found, using default device", device_name);
                    DeviceSinkBuilder::from_default_device()?
                }
            }
        }
    } else {
        debug!("Using default device");
        DeviceSinkBuilder::from_default_device()?
    };

    Ok(sink_builder.open_stream()?)
}

#[cfg(test)]
mod tests {
    use super::chime;

    #[test]
    fn the_chime_fades_and_does_not_distort() {
        let chime = chime();
        let loudest = |part: &[f32]| part.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
        assert!(loudest(&chime) > 0.3 && loudest(&chime) <= 1.0);
        assert!(loudest(&chime[chime.len() - 441..]) < 0.02);
    }
}
