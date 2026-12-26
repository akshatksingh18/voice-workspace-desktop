//! Checks that nothing in the app talks to a server it should not. Every web
//! address in the Rust and TypeScript source must be on the list below, with
//! the reason it may be reached; a new host fails the test until it is added
//! here on purpose. Speech, notes, meetings and history stay on this computer:
//! the only outside hosts are downloads and the update check the user clicks
//! for, and the opt-in AI cleanup providers, which are off by default and need
//! the user's own key. A spoken command can also open a page in the browser.

use regex::Regex;
use std::path::{Path, PathBuf};

/// Hosts the app may reach, and why.
const ALLOWED: &[(&str, &str)] = &[
    // This computer.
    ("127.0.0.1", "loopback: Local Cleanup and local AI servers"),
    ("localhost", "loopback: the dev server and a local Ollama"),
    // Downloads, only when the user clicks Download; each is checksum-pinned.
    (
        "huggingface.co",
        "speech, speaker, cleanup, edit and vision model downloads",
    ),
    ("github.com", "llama.cpp download and links to this project"),
    (
        "raw.githubusercontent.com",
        "llama.cpp license, shown before download",
    ),
    // About's Check for updates, only when clicked; nothing is downloaded.
    ("api.github.com", "this project's latest release version"),
    // AI cleanup providers: off by default, Experimental, the user's own key.
    ("api.openai.com", "AI cleanup provider (opt-in)"),
    ("api.anthropic.com", "AI cleanup provider (opt-in)"),
    ("openrouter.ai", "AI cleanup provider (opt-in)"),
    ("api.groq.com", "AI cleanup provider (opt-in)"),
    ("api.cerebras.ai", "AI cleanup provider (opt-in)"),
    ("api.z.ai", "AI cleanup provider (opt-in)"),
    ("api.deepseek.com", "AI cleanup provider (opt-in)"),
    (
        "bedrock-mantle.us-east-1.api.aws",
        "AI cleanup provider (opt-in)",
    ),
    // Opened in the user's browser, only by "Play Yellow by Coldplay": the
    // address holds the song's words. The app itself never contacts them.
    ("open.spotify.com", "song search, in the browser"),
    ("www.youtube.com", "song search, in the browser"),
    ("music.youtube.com", "song search, in the browser"),
    // Never contacted: documentation links, XML names and test addresses.
    ("api-docs.deepseek.com", "a comment's documentation link"),
    ("schema.tauri.app", "the config file's schema name"),
    // The web view's own schemes in the CSP; they never leave the app.
    ("asset.localhost", "the asset protocol, in the CSP"),
    ("ipc.localhost", "the app's IPC, in the CSP"),
    ("www.w3.org", "SVG namespace"),
    ("example.com", "test address"),
    ("example.test", "test address"),
    ("example.invalid", "test address"),
];

/// Package names of analytics and crash-report services. None may be used.
const TRACKERS: &[&str] = &[
    "sentry",
    "posthog",
    "aptabase",
    "mixpanel",
    "amplitude",
    "segment-analytics",
    "@segment/",
    "datadog",
    "bugsnag",
    "rollbar",
    "telemetry",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn source_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, found);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e, "rs" | "ts" | "tsx" | "json"))
        {
            found.push(path);
        }
    }
}

#[test]
fn every_web_address_in_the_source_is_allowed() {
    let url = Regex::new(r#"https?://(?:[^/@\s"'`]+@)?([A-Za-z0-9.-]+)"#).unwrap();
    let mut files = Vec::new();
    source_files(&root().join("src-tauri").join("src"), &mut files);
    source_files(&root().join("src"), &mut files);
    files.push(root().join("src-tauri").join("tauri.conf.json"));
    assert!(files.len() > 100, "the source was not found");

    let mut unknown = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for host in url.captures_iter(&text).map(|c| c[1].to_lowercase()) {
            let host = host.trim_end_matches('.');
            if !ALLOWED.iter().any(|(allowed, _)| *allowed == host) {
                unknown.push(format!("{host} in {}", file.display()));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "hosts not on the allowed list in egress_check.rs (add one only on purpose, \
         with its reason): {unknown:#?}"
    );
}

#[test]
fn no_analytics_or_crash_report_packages() {
    for lock in ["src-tauri/Cargo.lock", "bun.lock", "package.json"] {
        let text = std::fs::read_to_string(root().join(lock))
            .unwrap_or_else(|e| panic!("{lock}: {e}"))
            .to_lowercase();
        for tracker in TRACKERS {
            assert!(!text.contains(tracker), "{lock} names {tracker}");
        }
    }
}

#[test]
fn nothing_is_sent_out_by_default() {
    let settings = crate::settings::get_default_settings();
    assert!(!settings.post_process_enabled, "AI cleanup must be opt-in");
    assert!(!settings.local_cleanup_enabled);
    assert!(settings
        .post_process_api_keys
        .values()
        .all(|key| key.is_empty()));
}

/// What the windows may ask Tauri for directly. A page never needs to read or
/// change the settings file, register shortcuts, switch autostart or open any
/// address but this project's: the app's own commands do that, with their checks.
#[test]
fn windows_hold_only_the_permissions_they_use() {
    const ALLOWED: &[(&str, &[&str])] = &[
        (
            "default",
            &[
                "core:event:default",
                "core:app:allow-version",
                "core:webview:allow-set-webview-zoom",
                "dialog:allow-ask",
                "dialog:allow-open",
                "process:allow-restart",
                "macos-permissions:default",
                "opener:allow-open-url",
            ],
        ),
        ("overlay", &["core:event:default"]),
        ("linux", &["fs:allow-read-file"]),
    ];
    let project = "https://github.com/akshatksingh18/voice-workspace-desktop";
    let folder = root().join("src-tauri").join("capabilities");
    let mut seen = 0;
    for file in std::fs::read_dir(folder).expect("the capabilities folder") {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let capability: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let name = capability["identifier"].as_str().unwrap();
        let (_, allowed) = ALLOWED
            .iter()
            .find(|(known, _)| *known == name)
            .unwrap_or_else(|| panic!("{name}: list what it may do in egress_check.rs"));
        for permission in capability["permissions"].as_array().unwrap() {
            let id = permission.as_str().or(permission["identifier"].as_str());
            let id = id.expect("a permission's name");
            assert!(allowed.contains(&id), "{name} may not have {id}");
            if id == "opener:allow-open-url" {
                for scope in permission["allow"].as_array().expect("a list of addresses") {
                    let url = scope["url"].as_str().unwrap();
                    assert!(url == project || url == format!("{project}/*"), "{url}");
                }
            }
        }
        seen += 1;
    }
    assert_eq!(seen, ALLOWED.len());
}
