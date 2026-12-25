//! The apps in the Windows Start menu: listing them, starting one, and finding
//! the window one already has. Their names are never logged.

use serde::Serialize;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One entry of Windows' Applications folder. The interface gets its name only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct App {
    pub name: String,
    /// What Windows starts it by.
    #[serde(skip)]
    pub id: String,
    /// Its program file, when it is a desktop app.
    #[serde(skip)]
    pub program: Option<String>,
}

static KNOWN: Mutex<Vec<App>> = Mutex::new(Vec::new());

fn known_list() -> MutexGuard<'static, Vec<App>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads the list while a command is being spoken, so an app installed since
/// the last one is found and nobody waits for it.
pub fn read_soon() {
    let (locked, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut known = known_list();
        let _ = locked.send(());
        match list() {
            Ok(apps) => *known = apps,
            Err(error) => log::warn!("The list of apps could not be read: {error}"),
        }
    });
    // From here on, `known` waits for the new list.
    let _ = wait.recv();
}

pub fn known() -> Vec<App> {
    known_list().clone()
}

/// Commands are for Windows only.
#[cfg(not(target_os = "windows"))]
fn list() -> Result<Vec<App>, String> {
    Ok(Vec::new())
}

/// File Explorer is listed as a place, not as a program.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const FILE_EXPLORER: &str = "::{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";

/// The entry as an app, or `None` for what the folder also holds: web links,
/// documents, scripts and uninstallers.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn app(name: String, id: String, target: &str) -> Option<App> {
    let lower = target.to_lowercase();
    let program = if lower.ends_with(".exe") || lower.ends_with(".msc") {
        Some(target.to_string())
    } else if lower == FILE_EXPLORER {
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        Some(format!(r"{windows}\explorer.exe"))
    } else if id.contains('!') || lower.starts_with("::{") {
        // A Store app, or a place such as Control Panel.
        None
    } else {
        return None;
    };
    let removes = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with("uninstall"));
    (!removes).then_some(App { name, id, program })
}

/// An open window, as far as it says which app it belongs to.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
struct OpenWindow {
    /// The app ID the window or its process carries.
    id: Option<String>,
    program: Option<String>,
}

/// Which of `windows` (topmost first) is the app's. A window of another listed
/// app is left out even when both share one program, as a browser and the web
/// apps installed from it do.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn window_of(app: &App, apps: &[App], windows: &[OpenWindow]) -> Option<usize> {
    let has_id = |window: &OpenWindow, app: &App| {
        window
            .id
            .as_ref()
            .is_some_and(|id| id.eq_ignore_ascii_case(&app.id))
    };
    windows
        .iter()
        .position(|window| has_id(window, app))
        .or_else(|| {
            let program = app.program.as_ref()?;
            windows.iter().position(|window| {
                window
                    .program
                    .as_ref()
                    .is_some_and(|open| open.eq_ignore_ascii_case(program))
                    && !apps.iter().any(|other| has_id(window, other))
            })
        })
}

#[cfg(target_os = "windows")]
use windows_impl::list;
#[cfg(target_os = "windows")]
pub use windows_impl::{open, start, window};

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::{app, window_of, App, OpenWindow};
    use crate::target_window::TargetWindow;
    use windows::core::{w, Interface, Result, BOOL, GUID, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
        COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
        SHGetKnownFolderItem, ShellExecuteExW, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI,
        SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW,
        IsWindowVisible, GWL_EXSTYLE, GW_OWNER, SW_SHOWNORMAL, WS_EX_TOOLWINDOW,
    };

    /// System.Link.TargetParsingPath
    const TARGET: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
        pid: 2,
    };
    /// System.AppUserModel.ID
    const APP_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid: 5,
    };
    /// The desktop and the taskbar, which belong to File Explorer's program.
    const NOT_APPS: &[&str] = &["Progman", "WorkerW", "Shell_TrayWnd"];

    /// Runs `work` with COM ready for the shell, whatever thread this is.
    fn with_shell<T: Send>(work: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let ready = unsafe {
                        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
                    };
                    let result = work();
                    if ready.is_ok() {
                        unsafe { CoUninitialize() };
                    }
                    result
                })
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    fn take(text: PWSTR) -> String {
        let owned = unsafe { text.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
        owned
    }

    /// Every app in the Start menu. Takes about a second.
    pub fn list() -> std::result::Result<Vec<App>, String> {
        fn read() -> Result<Vec<App>> {
            let mut apps = Vec::new();
            unsafe {
                let folder: IShellItem =
                    SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
                let entries: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
                loop {
                    let mut entry = [None];
                    let mut read = 0;
                    entries.Next(&mut entry, Some(&mut read))?;
                    let [Some(entry)] = entry else { break };
                    let entry: IShellItem2 = entry.cast()?;
                    let name = take(entry.GetDisplayName(SIGDN_NORMALDISPLAY)?);
                    let id = take(entry.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)?);
                    let target = entry.GetString(&TARGET).map(take).unwrap_or_default();
                    apps.extend(app(name, id, &target));
                }
            }
            Ok(apps)
        }
        with_shell(read).map_err(|error| error.to_string())
    }

    /// Starts the app as the Start menu does. Its window comes later.
    pub fn start(app: &App) -> std::result::Result<(), String> {
        open(format!(r"shell:AppsFolder\{}", app.id).as_ref())
    }

    /// Opens `file` as a double click does.
    pub fn open(file: &std::ffi::OsStr) -> std::result::Result<(), String> {
        let file = HSTRING::from(file);
        // Not the folder this app runs from.
        let home = HSTRING::from(std::env::var("USERPROFILE").unwrap_or_default());
        with_shell(|| {
            let mut request = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                lpVerb: w!("open"),
                lpFile: PCWSTR(file.as_ptr()),
                lpDirectory: PCWSTR(home.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            unsafe { ShellExecuteExW(&mut request) }.map_err(|error| error.code().to_string())
        })
    }

    /// The app's topmost open window.
    pub fn window(app: &App, apps: &[App]) -> Option<TargetWindow> {
        with_shell(|| {
            let mut handles: Vec<isize> = Vec::new();
            unsafe {
                let _ = EnumWindows(Some(collect), LPARAM(&raw mut handles as isize));
            }
            let windows: Vec<OpenWindow> = handles
                .iter()
                .map(|handle| describe(HWND(*handle as *mut _)))
                .collect();
            window_of(app, apps, &windows)
                .map(|index| TargetWindow::of(HWND(handles[index] as *mut _)))
        })
    }

    /// Keeps the windows people see as an app's own.
    unsafe extern "system" fn collect(window: HWND, handles: LPARAM) -> BOOL {
        let handles = &mut *(handles.0 as *mut Vec<isize>);
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let mut class = [0u16; 32];
        let length = GetClassNameW(window, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        if IsWindowVisible(window).as_bool()
            && cloaked == 0
            && GetWindowTextLengthW(window) > 0
            && GetWindow(window, GW_OWNER).is_err()
            && GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
            && !NOT_APPS.contains(&class.as_str())
        {
            handles.push(window.0 as isize);
        }
        true.into()
    }

    fn describe(window: HWND) -> OpenWindow {
        let (process_id, program) = process(TargetWindow::of(window).process());
        OpenWindow {
            id: window_id(window).or(process_id),
            program,
        }
    }

    fn window_id(window: HWND) -> Option<String> {
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
            let id = store.GetValue(&APP_ID).ok()?.to_string();
            (!id.is_empty()).then_some(id)
        }
    }

    /// A process's app ID, which only Store apps have, and its program file.
    fn process(id: u32) -> (Option<String>, Option<String>) {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else {
                return (None, None);
            };
            let mut text = [0u16; 1024];
            let mut length = text.len() as u32;
            let app_id =
                GetApplicationUserModelId(process, &mut length, Some(PWSTR(text.as_mut_ptr())))
                    .is_ok()
                    // Its length counts the closing zero.
                    .then(|| {
                        String::from_utf16_lossy(&text[..(length as usize).saturating_sub(1)])
                    });
            let mut length = text.len() as u32;
            let program = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(text.as_mut_ptr()),
                &mut length,
            )
            .is_ok()
            .then(|| String::from_utf16_lossy(&text[..length as usize]));
            let _ = CloseHandle(process);
            (app_id, program)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, id: &str, target: &str) -> Option<App> {
        app(name.to_string(), id.to_string(), target)
    }

    #[test]
    fn only_apps_are_listed() {
        assert!(entry("Paint Pro", "PaintPro", r"C:\Apps\Paint.EXE").is_some());
        assert!(entry("Mail", "Mail_x1!App", "").is_some());
        assert!(entry("Event Viewer", "Events", r"C:\Windows\eventvwr.msc").is_some());
        let explorer = entry("File Explorer", "Explorer", FILE_EXPLORER).unwrap();
        assert!(explorer.program.unwrap().ends_with(r"\explorer.exe"));
        for (name, target) in [
            ("Uninstall Paint Pro", r"C:\Apps\unins000.exe"),
            ("Paint Pro Help", r"C:\Apps\help.html"),
            ("Paint Pro on the web", "https://example.com/"),
            ("Set up tools", r"C:\Apps\setup.bat"),
            ("Read me", r"C:\Apps\readme.txt"),
        ] {
            assert_eq!(entry(name, "Paint", target), None, "{name}");
        }
    }

    #[test]
    fn a_window_belongs_to_one_app() {
        let browser = entry("Browser", "Browser", r"C:\Apps\browser.exe").unwrap();
        let web_app = entry("Chat", "Browser.app.chat", r"C:\Apps\browser_proxy.exe").unwrap();
        let apps = [browser.clone(), web_app.clone()];
        let window = |id: Option<&str>, program: &str| OpenWindow {
            id: id.map(str::to_string),
            program: Some(program.to_string()),
        };
        let chat = || window(Some("browser.app.chat"), r"c:\apps\BROWSER.exe");
        // The web app's window is not the browser's, though one program runs both.
        assert_eq!(window_of(&web_app, &apps, &[chat()]), Some(0));
        assert_eq!(window_of(&browser, &apps, &[chat()]), None);
        // A browser window that carries a profile's ID still is.
        let profile = window(Some("Browser.Profile1"), r"C:\Apps\browser.exe");
        assert_eq!(window_of(&browser, &apps, &[chat(), profile]), Some(1));
        let other = window(None, r"C:\Apps\other.exe");
        assert_eq!(window_of(&browser, &apps, &[other]), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_lists_its_apps() {
        read_soon();
        let apps = known();
        assert!(!apps.is_empty());
        assert!(apps
            .iter()
            .all(|app| !app.name.is_empty() && !app.id.is_empty()));
    }
}
