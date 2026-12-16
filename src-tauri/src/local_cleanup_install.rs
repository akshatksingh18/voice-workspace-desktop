//! The opt-in download of Local Cleanup's files into `Data/local-cleanup/`:
//! llama.cpp's CPU build for this Windows laptop (from its GitHub release) and
//! Spokenly Cleanup 1 by Spokenly with its LICENSE and NOTICE (from Hugging
//! Face), each pinned to a revision, size and SHA-256. Nothing is in the
//! release zip, and nothing downloads until the user asks.
//!
//! Each file goes to a `.part` file, hashed as it arrives, and is renamed only
//! when its size and hash match. llama.cpp's zip is unpacked with Windows'
//! own `tar.exe` into a temporary folder that becomes `llama/` once it holds
//! `llama-server.exe`. Other platforms get no download (a server started by
//! hand still works there).

use crate::local_cleanup_server::{self, FOLDER, MODEL_FILE};
use futures_util::StreamExt;
use log::{info, warn};
use serde::Serialize;
use sha2::{Digest, Sha256};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

/// The event that carries download progress to the settings page.
pub const PROGRESS_EVENT: &str = "local-cleanup-download-progress";

struct Asset {
    url: &'static str,
    /// Where it goes, relative to `Data/local-cleanup/`.
    file: &'static str,
    size: u64,
    sha256: &'static str,
}

#[cfg(test)]
const SPOKENLY: &str =
    "https://huggingface.co/spokenly/cleanup-1-gguf/resolve/79936c95e5c0ea9162ae7a435e64cb3127020e36";

static MODEL: Asset = Asset {
    url: concat!(
        "https://huggingface.co/spokenly/cleanup-1-gguf/resolve/",
        "79936c95e5c0ea9162ae7a435e64cb3127020e36/cleanup-1-q8_0.gguf"
    ),
    file: MODEL_FILE,
    size: 639_442_784,
    sha256: "66509e0fe1578d2ac4b0773c79a6c83e8d6f218618dfe11e4532beacd999b6e8",
};
static MODEL_LICENSE: Asset = Asset {
    url: concat!(
        "https://huggingface.co/spokenly/cleanup-1-gguf/resolve/",
        "79936c95e5c0ea9162ae7a435e64cb3127020e36/LICENSE"
    ),
    file: "LICENSE",
    size: 11_358,
    sha256: "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
};
static MODEL_NOTICE: Asset = Asset {
    url: concat!(
        "https://huggingface.co/spokenly/cleanup-1-gguf/resolve/",
        "79936c95e5c0ea9162ae7a435e64cb3127020e36/NOTICE"
    ),
    file: "NOTICE",
    size: 554,
    sha256: "c8c2a5b22187685c78261d15938882f1fa91ba75d05d6c469f3b7cb4162fb769",
};
/// llama.cpp's MIT license (its Windows zip carries only OpenMP's).
static LLAMA_LICENSE: Asset = Asset {
    url: "https://raw.githubusercontent.com/ggml-org/llama.cpp/b13341/LICENSE",
    file: "LICENSE-llama.cpp",
    size: 1_078,
    sha256: "94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d",
};

#[cfg(all(windows, target_arch = "aarch64"))]
static LLAMA_ZIP: Option<Asset> = Some(Asset {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13341/llama-b13341-bin-win-cpu-arm64.zip",
    file: "llama.zip",
    size: 15_260_028,
    sha256: "b4d75076a9f73e64a8a3f64f5af13e056c7e3d88ee430f285ccfa4b984f6f7de",
});
#[cfg(all(windows, target_arch = "x86_64"))]
static LLAMA_ZIP: Option<Asset> = Some(Asset {
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13341/llama-b13341-bin-win-cpu-x64.zip",
    file: "llama.zip",
    size: 27_317_176,
    sha256: "c00f39acc246b7496b137217024e7bb8bc1d6d916a5c40b3b618336b3860b326",
});
#[cfg(not(all(windows, any(target_arch = "aarch64", target_arch = "x86_64"))))]
static LLAMA_ZIP: Option<Asset> = None;

static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, Type)]
pub struct LocalCleanupStatus {
    /// This platform has a download.
    pub supported: bool,
    /// llama.cpp and the model are in place.
    pub installed: bool,
    pub downloading: bool,
    /// Bytes the download fetches in all.
    pub download_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct LocalCleanupProgress {
    pub downloaded: u64,
    pub total: u64,
}

fn assets() -> Vec<&'static Asset> {
    let mut all = vec![&MODEL_NOTICE, &MODEL_LICENSE, &LLAMA_LICENSE];
    if let Some(zip) = LLAMA_ZIP.as_ref() {
        all.push(zip);
    }
    all.push(&MODEL);
    all
}

fn total_bytes() -> u64 {
    assets().iter().map(|asset| asset.size).sum()
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::app_data_dir(app)
        .map(|dir| dir.join(FOLDER))
        .map_err(|e| format!("no data folder: {e}"))
}

pub fn status(app: &AppHandle) -> LocalCleanupStatus {
    let installed = crate::portable::app_data_dir(app)
        .map(|dir| local_cleanup_server::installed(&dir).is_some())
        .unwrap_or(false);
    LocalCleanupStatus {
        supported: LLAMA_ZIP.is_some(),
        installed,
        downloading: DOWNLOADING.load(Ordering::SeqCst),
        download_bytes: total_bytes(),
    }
}

/// Downloads, checks and unpacks everything, then starts the server if the
/// setting is on.
pub async fn download(app: &AppHandle) -> Result<(), String> {
    if LLAMA_ZIP.is_none() {
        return Err("Local Cleanup has no download for this platform".into());
    }
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err("Local Cleanup is already downloading".into());
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let result = download_all(app).await;
    DOWNLOADING.store(false, Ordering::SeqCst);
    match &result {
        Ok(()) => {
            info!("Local cleanup files downloaded and verified");
            local_cleanup_server::sync(app);
        }
        Err(error) => warn!("Local cleanup download failed: {error}"),
    }
    result
}

pub fn cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
}

/// Stops the server and deletes the downloaded files.
pub fn remove(app: &AppHandle) -> Result<(), String> {
    if DOWNLOADING.load(Ordering::SeqCst) {
        return Err("Cancel the download first".into());
    }
    local_cleanup_server::stop();
    let dir = folder(app)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("could not delete {FOLDER}: {e}"))?;
    }
    info!("Local cleanup files removed");
    Ok(())
}

async fn download_all(app: &AppHandle) -> Result<(), String> {
    // A running server holds the model open; it restarts afterwards.
    local_cleanup_server::stop();
    let dir = folder(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {FOLDER}: {e}"))?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let total = total_bytes();
    let mut done = 0;
    for asset in assets() {
        let target = dir.join(asset.file);
        let fresh = asset.file == "llama.zip" || !matches_pin(&target, asset);
        if fresh {
            fetch(&client, asset, &target, app, done, total).await?;
        }
        done += asset.size;
        let _ = app.emit(
            PROGRESS_EVENT,
            LocalCleanupProgress {
                downloaded: done,
                total,
            },
        );
    }
    let zip = dir.join("llama.zip");
    let unpacked = unpack(&zip, &dir);
    let _ = std::fs::remove_file(&zip);
    unpacked?;
    let license = dir.join(LLAMA_LICENSE.file);
    let _ = std::fs::rename(&license, dir.join("llama").join("LICENSE"));
    Ok(())
}

/// A file already in place with the pinned size and hash is not fetched again.
fn matches_pin(path: &Path, asset: &Asset) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() != asset.size {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).is_ok() && hex(&hasher.finalize()) == asset.sha256
}

async fn fetch(
    client: &reqwest::Client,
    asset: &Asset,
    target: &Path,
    app: &AppHandle,
    before: u64,
    total: u64,
) -> Result<(), String> {
    let part = target.with_extension("part");
    let result = fetch_to(client, asset, &part, app, before, total).await;
    match result {
        Ok(()) => std::fs::rename(&part, target).map_err(|e| e.to_string()),
        Err(error) => {
            let _ = std::fs::remove_file(&part);
            Err(error)
        }
    }
}

async fn fetch_to(
    client: &reqwest::Client,
    asset: &Asset,
    part: &Path,
    app: &AppHandle,
    before: u64,
    total: u64,
) -> Result<(), String> {
    let response = client
        .get(asset.url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("{} could not be fetched: {e}", asset.file))?;
    let mut file = tokio::fs::File::create(part)
        .await
        .map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut last = Instant::now();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if CANCELLED.load(Ordering::SeqCst) {
            return Err("Download cancelled".into());
        }
        let chunk = chunk.map_err(|e| format!("{} broke off: {e}", asset.file))?;
        got += chunk.len() as u64;
        if got > asset.size {
            return Err(format!("{} is larger than expected", asset.file));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        if last.elapsed() >= Duration::from_millis(250) {
            last = Instant::now();
            let _ = app.emit(
                PROGRESS_EVENT,
                LocalCleanupProgress {
                    downloaded: before + got,
                    total,
                },
            );
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if got != asset.size || hex(&hasher.finalize()) != asset.sha256 {
        return Err(format!(
            "{} did not match its published checksum",
            asset.file
        ));
    }
    Ok(())
}

/// Unpacks llama.cpp's zip into `llama/`, replacing an older copy only once
/// the new one holds `llama-server.exe`.
#[cfg(windows)]
fn unpack(zip: &Path, dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let staging = dir.join("llama.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let tar = Path::new(&system).join("System32").join("tar.exe");
    let status = std::process::Command::new(tar)
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(&staging)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("could not unpack llama.cpp: {e}"))?;
    if !status.success() || !staging.join("llama-server.exe").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("llama.cpp's zip did not unpack to llama-server.exe".into());
    }
    let target = dir.join("llama");
    local_cleanup_server::stop();
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&staging, &target).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn unpack(_zip: &Path, _dir: &Path) -> Result<(), String> {
    Err("Local Cleanup has no download for this platform".into())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[tauri::command]
#[specta::specta]
pub fn local_cleanup_status(app: AppHandle) -> LocalCleanupStatus {
    status(&app)
}

#[tauri::command]
#[specta::specta]
pub async fn download_local_cleanup(app: AppHandle) -> Result<(), String> {
    download(&app).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_local_cleanup_download() {
    cancel();
}

#[tauri::command]
#[specta::specta]
pub fn remove_local_cleanup(app: AppHandle) -> Result<(), String> {
    remove(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pin_is_a_sha256_and_a_size() {
        for asset in assets() {
            assert_eq!(asset.sha256.len(), 64, "{}", asset.file);
            assert!(asset.sha256.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(asset.size > 0);
            assert!(asset.url.starts_with("https://"));
        }
        assert!(MODEL.url.starts_with(SPOKENLY));
        assert!(MODEL_NOTICE.url.starts_with(SPOKENLY));
    }

    #[test]
    fn a_file_with_the_wrong_hash_is_fetched_again() {
        let dir = std::env::temp_dir().join(format!("vw-pin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("NOTICE");
        std::fs::write(&path, vec![b'x'; MODEL_NOTICE.size as usize]).unwrap();
        assert!(!matches_pin(&path, &MODEL_NOTICE));
        assert!(!matches_pin(&dir.join("missing"), &MODEL_NOTICE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hex_is_lowercase() {
        assert_eq!(hex(&[0x0a, 0xff]), "0aff");
    }
}
