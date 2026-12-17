//! "Check for updates" on the About page: asks GitHub for this project's
//! latest release, only when the button is clicked. Nothing is downloaded or
//! installed; the page opens the release so the user installs it the usual
//! way (the lab's `install-desktop.ps1`), after checking its attestation.

use serde::Serialize;
use serde_json::Value;
use specta::Type;
use std::time::Duration;
use tauri::AppHandle;

const LATEST: &str =
    "https://api.github.com/repos/akshatksingh18/voice-workspace-desktop/releases/latest";
const RELEASES: &str = "https://github.com/akshatksingh18/voice-workspace-desktop/releases";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Type)]
pub struct UpdateCheck {
    pub current: String,
    pub latest: String,
    /// The latest release is newer than this app.
    pub newer: bool,
    /// The release page to open; always on this project's GitHub.
    pub url: String,
}

/// The numbers of a version such as "0.13.1" or "v0.14.0".
fn parts(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .take(3)
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    parts(latest) > parts(current)
}

#[tauri::command]
#[specta::specta]
pub async fn check_for_update(app: AppHandle) -> Result<UpdateCheck, String> {
    let current = app.package_info().version.to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("voice-workspace-update-check")
        .build()
        .map_err(|e| format!("Could not check for updates: {e}"))?;
    let reply: Value = client
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Could not reach GitHub: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GitHub's answer was unreadable: {e}"))?;
    let latest = reply
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or("GitHub's answer had no version")?
        .trim_start_matches('v')
        .to_string();
    // Only a page of this project's releases is opened.
    let url = reply
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with(&format!("{RELEASES}/")))
        .unwrap_or(RELEASES)
        .to_string();
    Ok(UpdateCheck {
        newer: is_newer(&latest, &current),
        current,
        latest,
        url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.13.2", "0.13.1"));
        assert!(is_newer("v0.14.0", "0.13.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.13.10", "0.13.9"));
        assert!(!is_newer("0.13.1", "0.13.1"));
        assert!(!is_newer("0.13.0", "0.13.1"));
        assert!(!is_newer("not a version", "0.13.1"));
    }
}
