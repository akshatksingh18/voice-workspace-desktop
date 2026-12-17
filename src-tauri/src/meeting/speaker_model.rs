//! The opt-in download of the speaker model meetings use to tell the voices
//! in "Others" apart: Sortformer (4 speakers, streaming, v2.1) by NVIDIA,
//! converted to GGUF by handy-computer, with its LICENSE (NVIDIA Open Model
//! License) and NOTICE, from Hugging Face pinned to a revision, size and
//! SHA-256. It goes to `models/diarizer/` (see [`super::diarize::model_path`])
//! and nothing downloads until the user asks.

use super::diarize::{self, MODEL_FILE};
use super::runtime::MeetingManager;
use crate::managers::model::ModelManager;
use crate::pinned_download::{self, Pin};
use log::{info, warn};
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

/// The event that carries download progress to the Meetings page.
pub const PROGRESS_EVENT: &str = "speaker-model-download-progress";

#[cfg(test)]
const REVISION: &str = concat!(
    "https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/",
    "60ebab3ef7cae9869be0abcde13360347e96ba03/"
);

static NOTICE: Pin = Pin {
    url: concat!(
        "https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/",
        "60ebab3ef7cae9869be0abcde13360347e96ba03/NOTICE"
    ),
    file: "NOTICE",
    size: 461,
    sha256: "c9a1b620a7838e5b701d08a577ad51527672565795c53683830cca7a7671fb1f",
};
static LICENSE: Pin = Pin {
    url: concat!(
        "https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/",
        "60ebab3ef7cae9869be0abcde13360347e96ba03/LICENSE"
    ),
    file: "LICENSE",
    size: 10_597,
    sha256: "99d771ff4869fcddca4907a360e04d4c0a4627dcdc0d74f6618acabe64da5e75",
};
static MODEL: Pin = Pin {
    url: concat!(
        "https://huggingface.co/handy-computer/diar_streaming_sortformer_4spk-v2.1-gguf/resolve/",
        "60ebab3ef7cae9869be0abcde13360347e96ba03/diar_streaming_sortformer_4spk-v2.1-Q8_0.gguf"
    ),
    file: MODEL_FILE,
    size: 139_310_336,
    sha256: "a5dacdc650790266c7a362e54e6bf51952015487edaa606c4e11632bc32442a9",
};

/// The model last, so a folder holding it holds its licence too.
static PINS: [&Pin; 3] = [&NOTICE, &LICENSE, &MODEL];

static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, Type)]
pub struct SpeakerModelStatus {
    /// The model is in place (checked by size; the download checked its hash).
    pub installed: bool,
    pub downloading: bool,
    /// Bytes the download fetches in all.
    pub download_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SpeakerModelProgress {
    pub downloaded: u64,
    pub total: u64,
}

fn total_bytes() -> u64 {
    PINS.iter().map(|pin| pin.size).sum()
}

fn model_file(app: &AppHandle) -> PathBuf {
    diarize::model_path(&app.state::<Arc<ModelManager>>().models_dir())
}

/// Whether meetings can tell speakers apart: the model is in place.
pub fn installed(path: &std::path::Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.len() == MODEL.size)
}

pub fn status(app: &AppHandle) -> SpeakerModelStatus {
    SpeakerModelStatus {
        installed: installed(&model_file(app)),
        downloading: DOWNLOADING.load(Ordering::SeqCst),
        download_bytes: total_bytes(),
    }
}

pub async fn download(app: &AppHandle) -> Result<(), String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("The speaker model is already downloading".into());
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let result = download_all(app).await;
    DOWNLOADING.store(false, Ordering::SeqCst);
    match &result {
        Ok(()) => info!("Speaker model downloaded and verified"),
        Err(error) => warn!("Speaker model download failed: {error}"),
    }
    result
}

async fn download_all(app: &AppHandle) -> Result<(), String> {
    let model = model_file(app);
    let dir = model.parent().ok_or("no models folder")?.to_path_buf();
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create the folder: {e}"))?;
    let client = pinned_download::client()?;
    let total = total_bytes();
    let mut done = 0;
    for pin in PINS {
        let target = dir.join(pin.file);
        if !pinned_download::matches(&target, pin) {
            pinned_download::fetch(&client, pin, &target, &CANCELLED, |got| {
                let _ = app.emit(
                    PROGRESS_EVENT,
                    SpeakerModelProgress {
                        downloaded: done + got,
                        total,
                    },
                );
            })
            .await?;
        }
        done += pin.size;
        let _ = app.emit(
            PROGRESS_EVENT,
            SpeakerModelProgress {
                downloaded: done,
                total,
            },
        );
    }
    Ok(())
}

pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
}

/// Deletes the model and its licence files; not while a meeting runs, since
/// it may be using them.
pub fn remove(app: &AppHandle) -> Result<(), String> {
    if DOWNLOADING.load(Ordering::SeqCst) {
        return Err("Cancel the download first".into());
    }
    if app.state::<MeetingManager>().status().is_some() {
        return Err("Stop the meeting first".into());
    }
    let model = model_file(app);
    if let Some(dir) = model.parent().filter(|dir| dir.exists()) {
        std::fs::remove_dir_all(dir).map_err(|e| format!("could not delete the model: {e}"))?;
    }
    info!("Speaker model removed");
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn speaker_model_status(app: AppHandle) -> SpeakerModelStatus {
    status(&app)
}

#[tauri::command]
#[specta::specta]
pub async fn download_speaker_model(app: AppHandle) -> Result<(), String> {
    download(&app).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_speaker_model_download() {
    cancel();
}

#[tauri::command]
#[specta::specta]
pub fn remove_speaker_model(app: AppHandle) -> Result<(), String> {
    remove(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pin_is_on_one_revision_with_a_sha256_and_a_size() {
        pinned_download::assert_well_formed(&PINS);
        for pin in PINS {
            assert!(pin.url.starts_with(REVISION), "{}", pin.file);
            assert!(pin.url.ends_with(pin.file), "{}", pin.file);
        }
        assert_eq!(total_bytes(), 139_321_394);
    }

    #[test]
    fn a_model_of_the_wrong_size_is_not_installed() {
        let dir = std::env::temp_dir().join(format!("vw-speaker-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(MODEL_FILE);
        assert!(!installed(&path));
        std::fs::write(&path, b"partial").unwrap();
        assert!(!installed(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
