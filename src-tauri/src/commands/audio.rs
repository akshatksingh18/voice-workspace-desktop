use crate::audio_feedback;
use crate::audio_toolkit::audio::list_output_devices;
use crate::managers::audio::{AudioRecordingManager, MicrophoneMode};
use crate::settings::{get_settings, write_settings};
use log::warn;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(target_os = "windows")]
use winreg::{
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    RegKey, HKEY,
};

#[derive(Serialize, Type)]
pub struct CustomSounds {
    start: bool,
    stop: bool,
}

fn custom_sound_exists(app: &AppHandle, sound_type: &str) -> bool {
    crate::portable::resolve_app_data(app, &format!("custom_{}.wav", sound_type))
        .is_ok_and(|path| path.exists())
}

#[tauri::command]
#[specta::specta]
pub fn check_custom_sounds(app: AppHandle) -> CustomSounds {
    CustomSounds {
        start: custom_sound_exists(&app, "start"),
        stop: custom_sound_exists(&app, "stop"),
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Type)]
pub struct AudioDevice {
    pub index: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Type)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAccess {
    Allowed,
    Denied,
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone, Type)]
pub struct WindowsMicrophonePermissionStatus {
    pub supported: bool,
    pub overall_access: PermissionAccess,
    pub device_access: PermissionAccess,
    pub app_access: PermissionAccess,
    pub desktop_app_access: PermissionAccess,
}

#[cfg(target_os = "windows")]
fn read_registry_permission_access(root_hkey: HKEY, path: &str) -> PermissionAccess {
    let root = RegKey::predef(root_hkey);
    let Ok(key) = root.open_subkey(path) else {
        return PermissionAccess::Unknown;
    };

    let Ok(value) = key.get_value::<String, _>("Value") else {
        return PermissionAccess::Unknown;
    };

    match value.to_ascii_lowercase().as_str() {
        "allow" => PermissionAccess::Allowed,
        "deny" => PermissionAccess::Denied,
        _ => PermissionAccess::Unknown,
    }
}

#[cfg(target_os = "windows")]
fn get_windows_microphone_permission_status_impl() -> WindowsMicrophonePermissionStatus {
    const MICROPHONE_PATH: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone";
    const DESKTOP_APPS_PATH: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged";

    let device_access = read_registry_permission_access(HKEY_LOCAL_MACHINE, MICROPHONE_PATH);
    let app_access = read_registry_permission_access(HKEY_CURRENT_USER, MICROPHONE_PATH);
    let desktop_app_access = read_registry_permission_access(HKEY_CURRENT_USER, DESKTOP_APPS_PATH);

    // Handy is a desktop app, so the NonPackaged key (desktop_app_access) is
    // the relevant permission scope. The UWP master key (app_access) can be
    // "deny" on systems with debloaters (e.g. O&O ShutUp10) without actually
    // blocking desktop app microphone access.
    let overall_access = if device_access == PermissionAccess::Denied {
        PermissionAccess::Denied
    } else if desktop_app_access == PermissionAccess::Denied {
        PermissionAccess::Denied
    } else if desktop_app_access == PermissionAccess::Allowed {
        PermissionAccess::Allowed
    } else if app_access == PermissionAccess::Denied {
        PermissionAccess::Denied
    } else if device_access == PermissionAccess::Allowed && app_access == PermissionAccess::Allowed
    {
        PermissionAccess::Allowed
    } else {
        PermissionAccess::Unknown
    };

    WindowsMicrophonePermissionStatus {
        supported: true,
        overall_access,
        device_access,
        app_access,
        desktop_app_access,
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_windows_microphone_permission_status() -> WindowsMicrophonePermissionStatus {
    #[cfg(target_os = "windows")]
    {
        get_windows_microphone_permission_status_impl()
    }

    #[cfg(not(target_os = "windows"))]
    {
        WindowsMicrophonePermissionStatus {
            supported: false,
            overall_access: PermissionAccess::Unknown,
            device_access: PermissionAccess::Unknown,
            app_access: PermissionAccess::Unknown,
            desktop_app_access: PermissionAccess::Unknown,
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn open_microphone_privacy_settings() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:privacy-microphone"])
            .spawn()
            .map_err(|e| format!("Failed to open Windows microphone privacy settings: {}", e))?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            .spawn()
            .map_err(|e| format!("Failed to open macOS microphone privacy settings: {}", e))?;
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Err(
            "Opening microphone privacy settings is only supported on Windows and macOS"
                .to_string(),
        )
    }
}

#[tauri::command]
#[specta::specta]
pub async fn update_microphone_mode(app: AppHandle, always_on: bool) -> Result<(), String> {
    // Update settings (fast, stays inline)
    let mut settings = get_settings(&app);
    settings.always_on_microphone = always_on;
    write_settings(&app, settings);

    // Update the audio manager mode. update_mode can stop/start the cpal stream
    // (blocking CoreAudio) and takes the manager std mutexes — run it on a
    // blocking thread, NOT inline on the webview/main run loop (a slow device
    // open/close would freeze the UI).
    let rm = app.state::<Arc<AudioRecordingManager>>().inner().clone();
    let new_mode = if always_on {
        MicrophoneMode::AlwaysOn
    } else {
        MicrophoneMode::OnDemand
    };

    tokio::task::spawn_blocking(move || rm.update_mode(new_mode))
        .await
        .map_err(|e| format!("audio task join failed: {}", e))?
        .map_err(|e| format!("Failed to update microphone mode: {}", e))
}

#[tauri::command]
#[specta::specta]
pub fn get_microphone_mode(app: AppHandle) -> Result<bool, String> {
    let settings = get_settings(&app);
    Ok(settings.always_on_microphone)
}

#[tauri::command]
#[specta::specta]
pub async fn get_available_microphones() -> Result<Vec<AudioDevice>, String> {
    // cpal device enumeration can stall — run it off the webview/main run loop.
    tokio::task::spawn_blocking(|| {
        let devices = handy_recorder::list_input_devices()
            .map_err(|e| format!("Failed to list audio devices: {}", e))?;

        let mut result = vec![AudioDevice {
            index: "default".to_string(),
            name: "Default".to_string(),
            is_default: true,
        }];

        // PulseAudio monitor sources record a speaker's output, not a microphone.
        // `is_default` marks the system's current default, so "Default" can be
        // shown with the microphone it actually uses.
        result.extend(
            devices
                .into_iter()
                .filter(|d| !d.is_monitor)
                .map(|d| AudioDevice {
                    index: d.id,
                    name: d.name,
                    is_default: d.is_default,
                }),
        );

        Ok::<_, String>(result)
    })
    .await
    .map_err(|e| format!("audio task join failed: {}", e))?
}

#[tauri::command]
#[specta::specta]
pub async fn set_selected_microphone(app: AppHandle, device_name: String) -> Result<(), String> {
    let mut settings = get_settings(&app);
    settings.selected_microphone = if device_name == "default" {
        None
    } else {
        Some(device_name)
    };
    write_settings(&app, settings);
    // The bar's menu changes it too; the window shows what is chosen.
    let _ = app.emit(
        "settings-changed",
        serde_json::json!({ "setting": "selected_microphone" }),
    );

    // Update the audio manager to use the new device. update_selected_device
    // can restart the cpal stream (blocking CoreAudio) — run it on a blocking
    // thread, not inline on the webview/main run loop.
    let rm = app.state::<Arc<AudioRecordingManager>>().inner().clone();
    tokio::task::spawn_blocking(move || rm.update_selected_device())
        .await
        .map_err(|e| format!("audio task join failed: {}", e))?
        .map_err(|e| format!("Failed to update selected device: {}", e))
}

/// More than this are not worth ranking.
const MAX_BACKUP_MICROPHONES: usize = 5;

/// Saves the microphones to use, in order, while the selected one is not
/// connected, and returns the list as saved.
#[tauri::command]
#[specta::specta]
pub async fn update_backup_microphones(
    app: AppHandle,
    names: Vec<String>,
) -> Result<Vec<String>, String> {
    let mut settings = get_settings(&app);
    let mut saved: Vec<String> = Vec::new();
    for name in names {
        if !name.is_empty() && !name.eq_ignore_ascii_case("default") && !saved.contains(&name) {
            saved.push(name);
        }
    }
    saved.truncate(MAX_BACKUP_MICROPHONES);
    settings.backup_microphones = saved.clone();
    write_settings(&app, settings);
    Ok(saved)
}

#[tauri::command]
#[specta::specta]
pub fn get_selected_microphone(app: AppHandle) -> Result<String, String> {
    let settings = get_settings(&app);
    Ok(settings
        .selected_microphone
        .unwrap_or_else(|| "default".to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn get_available_output_devices() -> Result<Vec<AudioDevice>, String> {
    // cpal device enumeration can stall — run it off the webview/main run loop.
    tokio::task::spawn_blocking(|| {
        let devices =
            list_output_devices().map_err(|e| format!("Failed to list output devices: {}", e))?;

        let mut result = vec![AudioDevice {
            index: "default".to_string(),
            name: "Default".to_string(),
            is_default: true,
        }];

        result.extend(devices.into_iter().map(|d| AudioDevice {
            index: d.index,
            name: d.name,
            is_default: false, // The explicit default is handled separately
        }));

        Ok::<_, String>(result)
    })
    .await
    .map_err(|e| format!("audio task join failed: {}", e))?
}

#[tauri::command]
#[specta::specta]
pub fn set_selected_output_device(app: AppHandle, device_name: String) -> Result<(), String> {
    let mut settings = get_settings(&app);
    settings.selected_output_device = if device_name == "default" {
        None
    } else {
        Some(device_name)
    };
    write_settings(&app, settings);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_selected_output_device(app: AppHandle) -> Result<String, String> {
    let settings = get_settings(&app);
    Ok(settings
        .selected_output_device
        .unwrap_or_else(|| "default".to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn play_test_sound(app: AppHandle, sound_type: String) {
    let sound = match sound_type.as_str() {
        "start" => audio_feedback::SoundType::Start,
        "stop" => audio_feedback::SoundType::Stop,
        _ => {
            warn!("Unknown sound type: {}", sound_type);
            return;
        }
    };
    audio_feedback::play_test_sound(&app, sound);
}

#[tauri::command]
#[specta::specta]
pub fn set_clamshell_microphone(app: AppHandle, device_name: String) -> Result<(), String> {
    let mut settings = get_settings(&app);
    settings.clamshell_microphone = if device_name == "default" {
        None
    } else {
        Some(device_name)
    };
    write_settings(&app, settings);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn get_clamshell_microphone(app: AppHandle) -> Result<String, String> {
    let settings = get_settings(&app);
    Ok(settings
        .clamshell_microphone
        .unwrap_or_else(|| "default".to_string()))
}

#[tauri::command]
#[specta::specta]
pub fn is_recording(app: AppHandle) -> bool {
    let audio_manager = app.state::<Arc<AudioRecordingManager>>();
    audio_manager.is_recording()
}

#[tauri::command]
#[specta::specta]
pub async fn get_microphone_channels(device_name: String) -> Result<u16, String> {
    // Device enumeration can stall, so keep it off the webview/main run loop.
    tokio::task::spawn_blocking(move || {
        let devices = handy_recorder::list_input_devices()
            .map_err(|e| format!("Failed to list audio devices: {e}"))?;
        let device = if device_name.eq_ignore_ascii_case("default") {
            devices.into_iter().find(|device| device.is_default)
        } else {
            devices
                .into_iter()
                .find(|device| device.name == device_name)
        };
        // `channels` is unknown only on ALSA, where reading it opens the device.
        Ok(device.and_then(|device| device.channels).unwrap_or(1))
    })
    .await
    .map_err(|e| format!("audio task join failed: {e}"))?
}

#[tauri::command]
#[specta::specta]
pub async fn set_selected_channel(app: AppHandle, channel: Option<u16>) -> Result<(), String> {
    // Restarting cpal can block, so keep it off the webview/main run loop. Apply
    // the runtime change before persisting it so a rejected active-recording
    // change does not become effective on the next launch.
    let manager = app.state::<Arc<AudioRecordingManager>>().inner().clone();
    tokio::task::spawn_blocking(move || manager.update_selected_channel(channel))
        .await
        .map_err(|e| format!("audio task join failed: {e}"))?
        .map_err(|e| format!("Failed to update channel selection: {e}"))?;

    let mut settings = get_settings(&app);
    settings.selected_channel = channel;
    write_settings(&app, settings);
    Ok(())
}

/// What a short microphone test heard.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Type)]
pub struct MicrophoneTest {
    /// Loudest sample, in dB below full scale (0 is the maximum).
    pub peak_db: f32,
    /// Average loudness, in dB below full scale.
    pub average_db: f32,
    /// The device sent only digital silence (muted or blocked).
    pub silent: bool,
}

/// Binding id the test records under, so it never matches a real shortcut.
const MIC_TEST_BINDING: &str = "microphone_test";
/// How long the test listens.
const MIC_TEST_SECONDS: u64 = 3;
/// Floor for the dB values, so silence reads as a number rather than -inf.
const MIC_TEST_FLOOR_DB: f32 = -100.0;

fn to_db(level: f32) -> f32 {
    if level > 0.0 {
        (20.0 * level.log10()).max(MIC_TEST_FLOOR_DB)
    } else {
        MIC_TEST_FLOOR_DB
    }
}

/// Peak and RMS loudness of `samples`, in dBFS.
fn measure_levels(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (MIC_TEST_FLOOR_DB, MIC_TEST_FLOOR_DB);
    }
    let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
    let mean_square = samples
        .iter()
        .map(|s| f64::from(*s) * f64::from(*s))
        .sum::<f64>()
        / samples.len() as f64;
    (to_db(peak), to_db(mean_square.sqrt() as f32))
}

/// Records the selected microphone for a few seconds, with voice detection
/// off and nothing saved, and reports how loud it was.
#[tauri::command]
#[specta::specta]
pub async fn test_microphone(app: AppHandle) -> Result<MicrophoneTest, String> {
    let rm = app.state::<Arc<AudioRecordingManager>>().inner().clone();
    tokio::task::spawn_blocking(move || {
        if rm.is_recording() {
            return Err("A recording is already running".to_string());
        }
        let generation = rm.cancel_generation();
        rm.try_start_recording(MIC_TEST_BINDING, crate::audio_toolkit::VadPolicy::Disabled)
            .map_err(|e| format!("{e:#}"))?;
        std::thread::sleep(std::time::Duration::from_secs(MIC_TEST_SECONDS));
        let samples = rm
            .stop_recording(MIC_TEST_BINDING, generation)
            .ok_or_else(|| "The test was cancelled".to_string())?;
        let (peak_db, average_db) = measure_levels(&samples);
        Ok(MicrophoneTest {
            peak_db,
            average_db,
            silent: rm.last_input_silent(),
        })
    })
    .await
    .map_err(|e| format!("audio task join failed: {e}"))?
}

#[cfg(test)]
mod mic_test_tests {
    use super::*;

    #[test]
    fn levels_of_silence_and_a_tone() {
        assert_eq!(measure_levels(&[]), (MIC_TEST_FLOOR_DB, MIC_TEST_FLOOR_DB));
        assert_eq!(
            measure_levels(&[0.0; 160]),
            (MIC_TEST_FLOOR_DB, MIC_TEST_FLOOR_DB)
        );

        let (peak, average) = measure_levels(&[0.5, -0.5, 0.5, -0.5]);
        assert!((peak - -6.02).abs() < 0.01, "{peak}");
        assert!((average - -6.02).abs() < 0.01, "{average}");

        let (peak, average) = measure_levels(&[1.0, 0.0, 0.0, 0.0]);
        assert!(peak.abs() < 0.001, "{peak}");
        assert!((average - -6.02).abs() < 0.01, "{average}");
    }
}
