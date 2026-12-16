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

use log::{info, warn};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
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

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// llama-server and the model, if both are installed under `data_dir`.
pub fn installed(data_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let folder = data_dir.join(FOLDER);
    let server = folder.join("llama").join(SERVER_EXE);
    let model = folder.join(MODEL_FILE);
    (server.is_file() && model.is_file()).then_some((server, model))
}

/// The running server's port and key, or the hand-started server's port.
pub fn endpoint() -> Endpoint {
    let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(server) = running.as_mut() {
        match server.child.try_wait() {
            Ok(None) => {
                return Endpoint {
                    port: server.port,
                    key: Some(server.key.clone()),
                }
            }
            Ok(Some(status)) => warn!("Local cleanup server exited ({status})"),
            Err(error) => warn!("Local cleanup server state unknown ({error})"),
        }
        *running = None;
    }
    Endpoint {
        port: MANUAL_PORT,
        key: None,
    }
}

/// Starts the server if it is installed and not running. `Ok(false)` means
/// it is not installed.
pub fn start(data_dir: &Path) -> Result<bool, String> {
    let Some((server, model)) = installed(data_dir) else {
        info!(
            "Local cleanup: no llama.cpp or model in {FOLDER}/; using a server on 127.0.0.1:{MANUAL_PORT} if one runs"
        );
        return Ok(false);
    };
    let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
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
        .args(["-c", "2048", "--temp", "0", "-np", "1"])
        .args(["--no-webui", "--no-slots", "--offline", "--log-disable"])
        .env("LLAMA_API_KEY", &key)
        .current_dir(server.parent().unwrap_or(data_dir))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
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
    info!("Local cleanup server started on 127.0.0.1:{port}");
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
pub fn stop() {
    let taken = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(mut server) = taken {
        let _ = server.child.kill();
        let _ = server.child.wait();
        info!("Local cleanup server stopped");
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

/// Waits until the server answers `/health`, up to `limit`.
pub async fn wait_ready(limit: Duration) -> bool {
    let Endpoint { port, .. } = endpoint();
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .no_proxy()
        .build()
    else {
        return false;
    };
    let started = Instant::now();
    while started.elapsed() < limit {
        let health = client
            .get(format!("http://127.0.0.1:{port}/health"))
            .send()
            .await;
        if matches!(health, Ok(ref response) if response.status().is_success()) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    false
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
    fn a_free_port_is_on_loopback() {
        assert!(free_port().unwrap() > 0);
    }
}
