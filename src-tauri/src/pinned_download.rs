//! Downloads of files pinned to a URL, size and SHA-256, shared by the opt-in
//! downloads (Local Cleanup's files, the meeting speaker model). Each file
//! goes to a `.part` file, is hashed as it arrives and is renamed only when
//! its size and hash match; a file already in place with the pinned size and
//! hash is not fetched again.

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub struct Pin {
    pub url: &'static str,
    /// Its file name in the download's folder.
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

/// Whether `path` holds the pinned file (size and hash).
pub fn matches(path: &Path, pin: &Pin) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() != pin.size {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).is_ok() && hex(&hasher.finalize()) == pin.sha256
}

/// Fetches `pin` to `target`. `progress` gets the bytes received so far,
/// about four times a second; `cancelled` stops the download between chunks.
pub async fn fetch(
    client: &reqwest::Client,
    pin: &Pin,
    target: &Path,
    cancelled: &AtomicBool,
    progress: impl FnMut(u64),
) -> Result<(), String> {
    let part = target.with_extension("part");
    match fetch_to(client, pin, &part, cancelled, progress).await {
        Ok(()) => std::fs::rename(&part, target).map_err(|e| e.to_string()),
        Err(error) => {
            let _ = std::fs::remove_file(&part);
            Err(error)
        }
    }
}

async fn fetch_to(
    client: &reqwest::Client,
    pin: &Pin,
    part: &Path,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let response = client
        .get(pin.url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("{} could not be fetched: {e}", pin.file))?;
    let mut file = tokio::fs::File::create(part)
        .await
        .map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut last = Instant::now();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancelled.load(Ordering::SeqCst) {
            return Err("Download cancelled".into());
        }
        let chunk = chunk.map_err(|e| format!("{} broke off: {e}", pin.file))?;
        got += chunk.len() as u64;
        if got > pin.size {
            return Err(format!("{} is larger than expected", pin.file));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        if last.elapsed() >= Duration::from_millis(250) {
            last = Instant::now();
            progress(got);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if got != pin.size || hex(&hasher.finalize()) != pin.sha256 {
        return Err(format!("{} did not match its published checksum", pin.file));
    }
    Ok(())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// For each download's own test: every pin is an https URL with a size and
/// a SHA-256.
#[cfg(test)]
pub fn assert_well_formed(pins: &[&Pin]) {
    for pin in pins {
        assert_eq!(pin.sha256.len(), 64, "{}", pin.file);
        assert!(pin.sha256.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(pin.size > 0);
        assert!(pin.url.starts_with("https://"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static PIN: Pin = Pin {
        url: "https://example.invalid/file",
        file: "NOTICE",
        size: 4,
        sha256: "88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589",
    };

    #[test]
    fn a_file_with_the_wrong_size_or_hash_is_fetched_again() {
        let dir = std::env::temp_dir().join(format!("vw-pin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("NOTICE");
        std::fs::write(&path, b"abcd").unwrap();
        assert!(matches(&path, &PIN));
        std::fs::write(&path, b"abce").unwrap();
        assert!(!matches(&path, &PIN));
        std::fs::write(&path, b"abc").unwrap();
        assert!(!matches(&path, &PIN));
        assert!(!matches(&dir.join("missing"), &PIN));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hex_is_lowercase() {
        assert_eq!(hex(&[0x0a, 0xff]), "0aff");
    }
}
