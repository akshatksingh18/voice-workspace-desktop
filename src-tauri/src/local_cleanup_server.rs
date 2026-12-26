//! The llama.cpp server Local Cleanup talks to, run by the app.
//!
//! When `Data/local-cleanup/` holds llama.cpp (`llama/llama-server`) and
//! Spokenly Cleanup 1 (`cleanup-1-q8_0.gguf`) and the setting is on, the app
//! starts `llama-server` on a free loopback port with a random API key (passed
//! in the environment, not on the command line), with its web page, slot
//! monitor, logs and network access off, and stops it when the setting goes
//! off or the app quits. On Windows the server is in a job object that ends it
//! if the app itself dies. Without those files the app uses a server already
//! listening on `127.0.0.1:8189` (the lab's hand-started one), with no key.
//!
//! The model loads in about 2 s; a dictation before that keeps its own text.
//!
//! The voice edit's model (`crate::voice_edit`) runs on a second server of
//! the same kind ([`EDIT`]), from the same llama.cpp, started when an edit
//! needs it. Questions about the screen (`crate::screen_question`) get theirs
//! the same way, with the file that lets the model see, and so does the
//! step-by-step helper (`crate::step_helper`).

use log::{info, warn};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The folder under the app's data folder that holds llama.cpp and the model.
pub const FOLDER: &str = "local-cleanup";
/// Spokenly Cleanup 1's file name, as Spokenly publishes it.
pub const MODEL_FILE: &str = "cleanup-1-q8_0.gguf";
/// The port of a server started by hand (the lab's setup).
pub const MANUAL_PORT: u16 = 8189;

#[cfg(windows)]
const SERVER_EXE: &str = "llama-server.exe";
#[cfg(not(windows))]
const SERVER_EXE: &str = "llama-server";

const CHAT: &str = "/v1/chat/completions";
const COMPLETION: &str = "/completion";

/// Where to send a cleanup request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub port: u16,
    pub key: Option<String>,
}

struct Running {
    child: Child,
    port: u16,
    key: String,
    #[cfg(windows)]
    _job: job::Job,
}

/// One llama.cpp server the app runs: which model, from where, and its
/// process while it runs.
pub struct Server {
    /// For the log.
    name: &'static str,
    /// The model's folder under the app's data folder, and its file name.
    folder: &'static str,
    model_file: &'static str,
    /// The projector file beside the model, for a model that looks at pictures.
    projector_file: Option<&'static str>,
    /// Context size in tokens.
    context: u32,
    /// More llama-server arguments.
    extra: &'static [&'static str],
    /// Where [`Server::ask`] sends its requests.
    path: &'static str,
    /// [`Server::ask`] stops the server, and so frees its memory, this long
    /// after the last request.
    idle: Duration,
    /// Counts requests, so only the last one's idle time ends the server.
    uses: AtomicU64,
    running: Mutex<Option<Running>>,
}

static CLEANUP: Server = Server {
    name: "Local cleanup",
    folder: FOLDER,
    model_file: MODEL_FILE,
    projector_file: None,
    context: 2048,
    extra: &[],
    path: COMPLETION,
    // Not through `ask`: it runs as long as the setting is on.
    idle: Duration::MAX,
    uses: AtomicU64::new(0),
    running: Mutex::new(None),
};

/// The voice edit's server: Granite from `Data/voice-edit/`, on the
/// llama.cpp Local Cleanup Files installed.
pub static EDIT: Server = Server {
    name: "Voice edit",
    folder: crate::voice_edit::FOLDER,
    model_file: crate::voice_edit::MODEL_FILE,
    projector_file: None,
    context: 4096,
    // The chat template, so `/v1/chat/completions` formats Granite's turns.
    extra: &["--jinja"],
    path: CHAT,
    idle: Duration::from_secs(600),
    uses: AtomicU64::new(0),
    running: Mutex::new(None),
};

/// A picture larger than 600 tokens is scaled down: a whole screen would
/// take 80 s to read instead of about 13 s. One smaller than 256 is scaled
/// up: small text was read right in 32 questions of 34 instead of 24 to 26
/// (the lab's performance.md).
const SCREEN_EXTRA: &[&str] = &[
    "--jinja",
    "--image-min-tokens",
    "256",
    "--image-max-tokens",
    "600",
];

/// The server for questions about the screen, from `Data/screen-questions/`.
pub static SCREEN: Server = Server {
    name: "Screen question",
    folder: crate::screen_question::FOLDER,
    model_file: crate::screen_question::MODEL_FILE,
    projector_file: Some(crate::screen_question::PROJECTOR_FILE),
    context: 4096,
    extra: SCREEN_EXTRA,
    path: CHAT,
    idle: Duration::from_secs(180),
    uses: AtomicU64::new(0),
    running: Mutex::new(None),
};

/// The step-by-step helper's server, from `Data/step-helper/`.
pub static STEPS: Server = Server {
    name: "Step helper",
    folder: crate::step_helper::FOLDER,
    model_file: crate::step_helper::MODEL_FILE,
    projector_file: None,
    // A full window is read again at every step.
    context: 8192,
    // Without a second copy of the model in memory, that of its file: 4 GB
    // instead of 6.5 GB, and as fast (the lab's performance.md).
    extra: &["--load-mode", "none"],
    // The words before the request are sent ahead, which chat turns cannot be.
    path: COMPLETION,
    idle: Duration::from_secs(180),
    uses: AtomicU64::new(0),
    running: Mutex::new(None),
};

/// How long a request waits for its model: seconds, up to 16 for the largest
/// one the first time.
const LOAD_LIMIT: Duration = Duration::from_secs(60);

/// llama-server, installed with Local Cleanup Files.
pub fn llama_server(data_dir: &Path) -> Option<PathBuf> {
    let server = data_dir.join(FOLDER).join("llama").join(SERVER_EXE);
    server.is_file().then_some(server)
}

/// llama-server and the model, if both are installed under `data_dir`.
pub fn installed(data_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    CLEANUP.installed(data_dir)
}

/// The running server's port and key, or the hand-started server's port.
pub fn endpoint() -> Endpoint {
    CLEANUP.endpoint().unwrap_or(Endpoint {
        port: MANUAL_PORT,
        key: None,
    })
}

/// Starts the server if it is installed and not running. `Ok(false)` means
/// it is not installed.
pub fn start(data_dir: &Path) -> Result<bool, String> {
    let started = CLEANUP.start(data_dir)?;
    if !started {
        info!(
            "Local cleanup: no llama.cpp or model in {FOLDER}/; using a server on 127.0.0.1:{MANUAL_PORT} if one runs"
        );
    }
    Ok(started)
}

/// Stops the cleanup server if the app started one.
pub fn stop() {
    CLEANUP.stop();
}

/// Stops every server the app started (when the app quits).
pub fn stop_all() {
    CLEANUP.stop();
    EDIT.stop();
    SCREEN.stop();
    STEPS.stop();
}

impl Server {
    /// llama-server and this server's model, if everything is installed.
    pub fn installed(&self, data_dir: &Path) -> Option<(PathBuf, PathBuf)> {
        let folder = data_dir.join(self.folder);
        let model = folder.join(self.model_file);
        let sees = |file: &str| folder.join(file).is_file();
        llama_server(data_dir)
            .filter(|_| model.is_file() && self.projector_file.is_none_or(sees))
            .map(|server| (server, model))
    }

    /// The port and key of this server while it runs.
    pub fn endpoint(&self) -> Option<Endpoint> {
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        let server = running.as_mut()?;
        match server.child.try_wait() {
            Ok(None) => {
                return Some(Endpoint {
                    port: server.port,
                    key: Some(server.key.clone()),
                })
            }
            Ok(Some(status)) => warn!("{} server exited ({status})", self.name),
            Err(error) => warn!("{} server state unknown ({error})", self.name),
        }
        *running = None;
        None
    }

    /// Starts the server if it is installed and not running. `Ok(false)`
    /// means it is not installed.
    pub fn start(&self, data_dir: &Path) -> Result<bool, String> {
        let Some((server, model)) = self.installed(data_dir) else {
            return Ok(false);
        };
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(current) = running.as_mut() {
            if matches!(current.child.try_wait(), Ok(None)) {
                return Ok(true);
            }
        }
        let port = free_port().map_err(|e| format!("no free loopback port: {e}"))?;
        let key = new_key();
        let mut command = Command::new(&server);
        command
            .arg("-m")
            .arg(&model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-c", &self.context.to_string(), "--temp", "0", "-np", "1"])
            .args(["--no-webui", "--no-slots", "--offline", "--log-disable"])
            // Keep no earlier request: by default llama.cpp collects up to 8 GB
            // of them: about 17 MB per dictation, 150 MB per voice edit and
            // 210 MB per picture.
            .args(["--cache-ram", "0"])
            .arg("--slot-save-path")
            .arg(model.parent().unwrap_or(data_dir))
            .args(self.extra)
            .env("LLAMA_API_KEY", &key)
            .current_dir(server.parent().unwrap_or(data_dir))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(projector) = self.projector_file {
            command.arg("--mmproj").arg(model.with_file_name(projector));
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // Only ever works while someone waits for a dictation or an edit,
            // so it goes ahead of the other programs then.
            const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
            command.creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("could not start llama-server: {e}"))?;
        #[cfg(windows)]
        let job = match job::Job::killing_on_close(&child) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("could not tie llama-server to the app: {error}"));
            }
        };
        info!("{} server started on 127.0.0.1:{port}", self.name);
        *running = Some(Running {
            child,
            port,
            key,
            #[cfg(windows)]
            _job: job,
        });
        Ok(true)
    }

    /// Stops the server if the app started one.
    pub fn stop(&self) {
        let taken = self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(mut server) = taken {
            let _ = server.child.kill();
            let _ = server.child.wait();
            info!("{} server stopped", self.name);
        }
    }

    /// Waits until this server answers `/health`, up to `limit`; `false` at
    /// once if it exits (a model that does not fit in memory).
    async fn wait_ready(&self, limit: Duration) -> bool {
        let started = Instant::now();
        while started.elapsed() < limit {
            let Some(Endpoint { port, .. }) = self.endpoint() else {
                return false;
            };
            if healthy(port).await {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        false
    }

    /// Stops the server if no request comes within its idle time.
    fn stop_when_idle(&'static self) {
        let this_use = self.uses.fetch_add(1, Ordering::SeqCst) + 1;
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(self.idle).await;
            if self.uses.load(Ordering::SeqCst) == this_use {
                self.stop();
            }
        });
    }

    /// Starts the server and waits until its model is loaded, without a
    /// request: that would take the place of the last one it remembers.
    pub async fn load(&'static self, data_dir: &Path) -> Result<(), String> {
        self.uses.fetch_add(1, Ordering::SeqCst);
        let loaded = self.ready(data_dir).await;
        self.stop_when_idle();
        loaded.map(|_| ())
    }

    /// `Ok(false)` means it is not installed.
    async fn ready(&self, data_dir: &Path) -> Result<bool, String> {
        if !self.start(data_dir)? {
            return Ok(false);
        }
        if !self.wait_ready(LOAD_LIMIT).await {
            return Err("it did not load".into());
        }
        Ok(true)
    }

    /// Sends a request, starting the server first if it is not running.
    /// `Ok(None)` means it is not installed.
    pub async fn ask(
        &'static self,
        data_dir: &Path,
        body: &(impl serde::Serialize + Sync),
        limit: Duration,
    ) -> Result<Option<serde_json::Value>, String> {
        self.ask_at(self.path, data_dir, body, limit).await
    }

    /// Keeps what the server has read in a file beside the model ("save"), or
    /// puts it back ("restore").
    pub async fn keep(
        &'static self,
        action: &str,
        data_dir: &Path,
        file: &str,
        limit: Duration,
    ) -> Result<(), String> {
        let path = format!("/slots/0?action={action}");
        let body = serde_json::json!({ "filename": file });
        self.ask_at(&path, data_dir, &body, limit).await.map(|_| ())
    }

    async fn ask_at(
        &'static self,
        path: &str,
        data_dir: &Path,
        body: &(impl serde::Serialize + Sync),
        limit: Duration,
    ) -> Result<Option<serde_json::Value>, String> {
        // An earlier request's idle time must not end this one.
        self.uses.fetch_add(1, Ordering::SeqCst);
        let reply = self.request(path, data_dir, body, limit).await;
        self.stop_when_idle();
        reply
    }

    async fn request(
        &self,
        path: &str,
        data_dir: &Path,
        body: &(impl serde::Serialize + Sync),
        limit: Duration,
    ) -> Result<Option<serde_json::Value>, String> {
        if !self.ready(data_dir).await? {
            return Ok(None);
        }
        let Endpoint { port, key } = self.endpoint().ok_or("it stopped")?;
        let client = reqwest::Client::builder()
            .timeout(limit)
            .no_proxy()
            .build()
            .map_err(|e| e.to_string())?;
        let mut request = client
            .post(format!("http://127.0.0.1:{port}{path}"))
            .json(body);
        if let Some(key) = key {
            request = request.bearer_auth(key);
        }
        request
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|e| {
                if e.is_timeout() {
                    "too slow"
                } else {
                    "no answer"
                }
                .to_string()
            })?
            .json()
            .await
            .map(Some)
            .map_err(|_| "unreadable answer".to_string())
    }
}

/// Starts or stops the server to match the setting.
pub fn sync(app: &tauri::AppHandle) {
    if !crate::settings::get_settings(app).local_cleanup_enabled {
        stop();
        return;
    }
    match crate::portable::app_data_dir(app) {
        Ok(dir) => {
            if let Err(error) = start(&dir) {
                warn!("Local cleanup server: {error}");
            }
        }
        Err(error) => warn!("Local cleanup server: no data folder ({error})"),
    }
}

/// Waits until the cleanup server answers `/health`, up to `limit`.
pub async fn wait_ready(limit: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < limit {
        if healthy(endpoint().port).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    false
}

async fn healthy(port: u16) -> bool {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .no_proxy()
        .build()
    else {
        return false;
    };
    client
        .get(format!("http://127.0.0.1:{port}/health"))
        .send()
        .await
        .is_ok_and(|response| response.status().is_success())
}

fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

/// 32 hex digits from the OS-seeded hasher keys, the time and the process id.
fn new_key() -> String {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    (0..2)
        .map(|round| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u128(nanos);
            hasher.write_u32(std::process::id());
            hasher.write_u8(round);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

#[cfg(windows)]
mod job {
    //! A job object that ends its process when the app's handle to it closes,
    //! including when the app crashes.
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// The job's handle, kept as an integer so the server state can sit in a
    /// static (a raw `HANDLE` is not `Send`).
    pub struct Job(isize);

    impl Job {
        pub fn killing_on_close(child: &Child) -> windows::core::Result<Self> {
            unsafe {
                let handle = CreateJobObjectW(None, windows::core::PCWSTR::null())?;
                let job = Job(handle.0 as isize);
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &limits as *const _ as *const core::ffi::c_void,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )?;
                AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle()))?;
                Ok(job)
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(HANDLE(self.0 as *mut core::ffi::c_void));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_long_and_differ() {
        let first = new_key();
        let second = new_key();
        assert_eq!(first.len(), 32);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn nothing_installed_means_the_hand_started_server() {
        let empty = std::env::temp_dir().join(format!("vw-cleanup-test-{}", new_key()));
        assert_eq!(installed(&empty), None);
        assert_eq!(start(&empty), Ok(false));
        assert_eq!(
            endpoint(),
            Endpoint {
                port: MANUAL_PORT,
                key: None
            }
        );
    }

    #[test]
    fn the_edit_server_needs_llama_and_its_model() {
        let dir = std::env::temp_dir().join(format!("vw-edit-server-{}", new_key()));
        std::fs::create_dir_all(dir.join(crate::voice_edit::FOLDER)).unwrap();
        std::fs::write(
            dir.join(crate::voice_edit::FOLDER)
                .join(crate::voice_edit::MODEL_FILE),
            b"x",
        )
        .unwrap();
        // The model alone is not enough: llama.cpp comes with Local Cleanup Files.
        assert_eq!(EDIT.installed(&dir), None);
        assert_eq!(EDIT.start(&dir), Ok(false));
        assert_eq!(EDIT.endpoint(), None);
        std::fs::create_dir_all(dir.join(FOLDER).join("llama")).unwrap();
        std::fs::write(dir.join(FOLDER).join("llama").join(SERVER_EXE), b"x").unwrap();
        assert!(EDIT.installed(&dir).is_some());
        // Cleanup's own model is still missing.
        assert_eq!(installed(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stand-in process instead of llama-server (no job object off Windows).
    #[cfg(unix)]
    fn stand_in(server: &Server, program: &str, argument: &str) {
        *server.running.lock().unwrap() = Some(Running {
            child: Command::new(program).arg(argument).spawn().unwrap(),
            port: free_port().unwrap(),
            key: new_key(),
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_server_stops_after_its_last_request_and_not_before() {
        static BUSY: Server = Server {
            path: CHAT,
            name: "Test",
            folder: "",
            model_file: "",
            projector_file: None,
            context: 0,
            extra: &[],
            idle: Duration::from_millis(600),
            uses: AtomicU64::new(0),
            running: Mutex::new(None),
        };
        stand_in(&BUSY, "sleep", "30");
        BUSY.stop_when_idle();
        std::thread::sleep(Duration::from_millis(400));
        BUSY.stop_when_idle();
        std::thread::sleep(Duration::from_millis(400));
        // The first request's time is over, the second's is not.
        assert!(BUSY.endpoint().is_some());
        std::thread::sleep(Duration::from_millis(600));
        assert!(BUSY.endpoint().is_none());

        // A server that exits is not waited for.
        stand_in(&BUSY, "sleep", "0");
        let started = Instant::now();
        assert!(!tauri::async_runtime::block_on(
            BUSY.wait_ready(Duration::from_secs(20))
        ));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_free_port_is_on_loopback() {
        assert!(free_port().unwrap() > 0);
    }
}
