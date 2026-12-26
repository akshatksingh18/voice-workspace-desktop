//! A language model the user may download for one feature: its files, its
//! download from pinned addresses, and the server it runs on. It uses Local
//! Cleanup's llama.cpp, which comes with it if missing.

use crate::local_cleanup_install::{install_llama, llama_bytes};
use crate::local_cleanup_server::{llama_server, Server};
use crate::pinned_download::{self, Pin};
use log::{info, warn};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use specta::Type;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// For the request that makes the server forget the one before.
const FORGETS_WITHIN: Duration = Duration::from_secs(90);

pub struct LocalModel {
    /// "Screen question", for the log and the errors.
    name: &'static str,
    /// The folder under the app's data folder that holds its files.
    folder: &'static str,
    pins: &'static [Pin],
    server: &'static Server,
    /// The event that carries download progress.
    progress_event: &'static str,
    /// A request without anything of the user's: it takes the place of the
    /// last one the server still holds.
    nothing: fn() -> Value,
    downloading: AtomicBool,
    cancelled: AtomicBool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct LocalModelStatus {
    /// The model and its llama.cpp.
    pub installed: bool,
    pub downloading: bool,
    /// Bytes still to fetch for this computer.
    pub download_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    downloaded: u64,
    total: u64,
}

pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    crate::portable::app_data_dir(app).map_err(|e| format!("no data folder: {e}"))
}

/// [`LocalModel::nothing`] for a model that is asked in chat turns.
pub fn no_question() -> Value {
    json!({
        "messages": [{ "role": "user", "content": "." }],
        "temperature": 0,
        "max_tokens": 1,
        "chat_template_kwargs": { "enable_thinking": false },
    })
}

/// Another model or other words need another file.
fn kept_name(body: &Value, pins: &[Pin]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(body.to_string());
    pins.iter().for_each(|pin| hasher.update(pin.sha256));
    let hash = pinned_download::hex(&hasher.finalize());
    format!("read-{}.bin", &hash[..16])
}

fn is_kept_name(name: &str) -> bool {
    name.starts_with("read-") && name.ends_with(".bin")
}

impl LocalModel {
    pub const fn new(
        name: &'static str,
        folder: &'static str,
        pins: &'static [Pin],
        server: &'static Server,
        progress_event: &'static str,
        nothing: fn() -> Value,
    ) -> Self {
        Self {
            name,
            folder,
            pins,
            server,
            progress_event,
            nothing,
            downloading: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
        }
    }

    fn bytes(&self) -> u64 {
        self.pins.iter().map(|pin| pin.size).sum()
    }

    /// Every file is in place (by size; the download checked their hashes).
    fn downloaded(&self, data_dir: &Path) -> bool {
        let folder = data_dir.join(self.folder);
        self.pins.iter().all(|pin| {
            std::fs::metadata(folder.join(pin.file)).is_ok_and(|meta| meta.len() == pin.size)
        })
    }

    /// The model and its llama.cpp are in place.
    pub fn ready(&self, app: &AppHandle) -> bool {
        data_dir(app)
            .is_ok_and(|dir| self.downloaded(&dir) && self.server.installed(&dir).is_some())
    }

    pub async fn send(
        &self,
        data_dir: &Path,
        body: &(impl Serialize + Sync),
        limit: Duration,
    ) -> Result<Value, String> {
        if !self.downloaded(data_dir) {
            return Err(format!("{}: the model is not downloaded", self.name));
        }
        match self.server.ask(data_dir, body, limit).await {
            Ok(Some(reply)) => Ok(reply),
            Ok(None) => Err("llama.cpp is not downloaded".into()),
            Err(why) => Err(format!("{}: the model did not answer ({why})", self.name)),
        }
    }

    /// Loads the model ahead of a request.
    pub fn load_soon(&'static self, app: &AppHandle) {
        let Ok(dir) = data_dir(app) else { return };
        if !self.downloaded(&dir) {
            return;
        }
        tauri::async_runtime::spawn(async move {
            if let Err(error) = self.server.load(&dir).await {
                warn!("{}: the model did not load ({error})", self.name);
            }
        });
    }

    /// Starts the server and has it read [`LocalModel::nothing`], which every
    /// request goes on from. That takes 20 seconds the first time; what it
    /// read is then kept in a file, which holds nothing of the user's.
    pub async fn begin(&self, data_dir: &Path, limit: Duration) -> Result<(), String> {
        if self.put_back(data_dir, limit).await {
            return Ok(());
        }
        let body = (self.nothing)();
        self.send(data_dir, &body, limit).await?;
        // Those of an earlier version, and one that could not be used.
        for old in std::fs::read_dir(data_dir.join(self.folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            if is_kept_name(&old.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let file = kept_name(&body, self.pins);
        if let Err(error) = self.server.keep("save", data_dir, &file, limit).await {
            warn!("{}: not kept ({error})", self.name);
        }
        Ok(())
    }

    /// Puts what [`LocalModel::begin`] kept in the place of all the server
    /// holds.
    async fn put_back(&self, data_dir: &Path, limit: Duration) -> bool {
        let file = kept_name(&(self.nothing)(), self.pins);
        if !data_dir.join(self.folder).join(&file).is_file() {
            return false;
        }
        let done = self.server.keep("restore", data_dir, &file, limit).await;
        if let Err(error) = &done {
            warn!("{}: not put back ({error})", self.name);
        }
        done.is_ok()
    }

    /// Makes a running server forget its last request.
    pub fn forget_soon(&'static self, app: &AppHandle) {
        if self.server.endpoint().is_none() {
            return;
        }
        let Ok(dir) = data_dir(app) else { return };
        tauri::async_runtime::spawn(async move {
            if self.put_back(&dir, FORGETS_WITHIN).await {
                info!("{}: forgotten", self.name);
                return;
            }
            match self.send(&dir, &(self.nothing)(), FORGETS_WITHIN).await {
                Ok(_) => info!("{}: forgotten", self.name),
                // It must not go on holding what it was given.
                Err(error) => {
                    warn!("{error}");
                    self.server.stop();
                }
            }
        });
    }

    pub fn status(&self, app: &AppHandle) -> LocalModelStatus {
        let dir = data_dir(app).ok();
        let llama = dir.as_deref().and_then(llama_server).is_some();
        let model = dir.as_deref().is_some_and(|dir| self.downloaded(dir));
        LocalModelStatus {
            installed: llama && model,
            downloading: self.downloading.load(Ordering::SeqCst),
            download_bytes: if llama { 0 } else { llama_bytes() }
                + if model { 0 } else { self.bytes() },
        }
    }

    pub async fn download(&self, app: &AppHandle) -> Result<(), String> {
        if self.downloading.swap(true, Ordering::SeqCst) {
            return Err("The model is already downloading".into());
        }
        self.cancelled.store(false, Ordering::SeqCst);
        let result = self.fetch(app).await;
        self.downloading.store(false, Ordering::SeqCst);
        match &result {
            Ok(()) => info!("{}: model downloaded and verified", self.name),
            Err(error) => warn!("{}: model download failed: {error}", self.name),
        }
        result
    }

    async fn fetch(&self, app: &AppHandle) -> Result<(), String> {
        let data_dir = data_dir(app)?;
        let dir = data_dir.join(self.folder);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("could not create {}: {e}", self.folder))?;
        // A running server holds its files open.
        self.server.stop();
        let client = pinned_download::client()?;
        let llama = llama_server(&data_dir).map_or_else(llama_bytes, |_| 0);
        let total = self.bytes() + llama;
        let report = |downloaded: u64| {
            let _ = app.emit(self.progress_event, Progress { downloaded, total });
        };
        let mut done = 0;
        if llama > 0 {
            install_llama(&data_dir, &client, &self.cancelled, report).await?;
            done = llama;
        }
        for pin in self.pins {
            let target = dir.join(pin.file);
            if !pinned_download::matches(&target, pin) {
                pinned_download::fetch(&client, pin, &target, &self.cancelled, |got| {
                    report(done + got)
                })
                .await?;
            }
            done += pin.size;
        }
        Ok(())
    }

    pub fn cancel_download(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Stops the server and deletes the model.
    pub fn remove(&self, app: &AppHandle) -> Result<(), String> {
        if self.downloading.load(Ordering::SeqCst) {
            return Err("Cancel the download first".into());
        }
        self.server.stop();
        let dir = data_dir(app)?.join(self.folder);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| format!("could not delete {}: {e}", self.folder))?;
        }
        info!("{}: model removed", self.name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgetting_sends_nothing_of_the_users() {
        assert_eq!(no_question()["messages"].as_array().map(Vec::len), Some(1));
        assert_eq!(no_question()["messages"][0]["content"], ".");
    }

    #[test]
    fn what_was_read_is_kept_by_its_words() {
        let name = kept_name(&no_question(), &[]);
        assert!(is_kept_name(&name) && name.len() == 25, "{name}");
        assert_eq!(name, kept_name(&no_question(), &[]));
        assert_ne!(name, kept_name(&json!({}), &[]));
        assert!(!is_kept_name("model.gguf"));
    }

    #[test]
    fn a_model_without_all_its_files_is_not_downloaded() {
        const fn pin(file: &'static str, size: u64) -> Pin {
            Pin {
                url: "",
                file,
                size,
                sha256: "",
            }
        }
        static PINS: [Pin; 2] = [pin("model", 9_000), pin("projector", 300)];
        let model = LocalModel::new(
            "Test",
            "test-model",
            &PINS,
            &crate::local_cleanup_server::SCREEN,
            "",
            no_question,
        );
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("test-model");
        std::fs::create_dir_all(&folder).unwrap();
        // Sparse files of the right size.
        let place = |pin: &Pin| {
            std::fs::File::create(folder.join(pin.file))
                .unwrap()
                .set_len(pin.size)
                .unwrap()
        };
        place(&PINS[0]);
        assert!(!model.downloaded(dir.path()));
        place(&PINS[1]);
        assert!(model.downloaded(dir.path()));
    }
}
