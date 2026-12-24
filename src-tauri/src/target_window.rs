//! The window a dictation is pasted into (Windows only): whether this app may
//! type there at all, and bringing back the one the dictation started in.

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetWindow {
    window: isize,
    /// Windows reuses handles, so a closed window's could now be another app's.
    process: u32,
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::TargetWindow;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    };

    const COMES_FRONT_WITHIN: Duration = Duration::from_millis(600);
    /// The app gives the keyboard back to its text box just after its window
    /// comes to the front.
    const FOCUS_SETTLES: Duration = Duration::from_millis(80);
    /// A key code Windows assigns to nothing.
    const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

    fn process_of(window: HWND) -> u32 {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        process
    }

    /// Windows stops an app from sending keys to one with a higher level, such
    /// as a program run as administrator.
    fn integrity(process: HANDLE) -> Option<u32> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            // Aligned for the label; its SID follows it in the same buffer.
            let mut buffer = [0u64; 16];
            let mut length = 0;
            let read = GetTokenInformation(
                token,
                TokenIntegrityLevel,
                Some(buffer.as_mut_ptr().cast()),
                std::mem::size_of_val(&buffer) as u32,
                &mut length,
            );
            let _ = CloseHandle(token);
            read.ok()?;
            let sid = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let count = *GetSidSubAuthorityCount(sid);
            (count > 0).then(|| *GetSidSubAuthority(sid, u32::from(count) - 1))
        }
    }

    pub(super) fn process_blocks_input(process: u32) -> bool {
        let Some(own) = integrity(unsafe { GetCurrentProcess() }) else {
            return false;
        };
        let Ok(process) =
            (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) })
        else {
            return false;
        };
        let theirs = integrity(process);
        let _ = unsafe { CloseHandle(process) };
        theirs.is_some_and(|theirs| theirs > own)
    }

    pub fn front_blocks_input() -> bool {
        let window = unsafe { GetForegroundWindow() };
        !window.is_invalid() && process_blocks_input(process_of(window))
    }

    impl TargetWindow {
        pub fn of(window: HWND) -> Self {
            Self {
                window: window.0 as isize,
                process: process_of(window),
            }
        }

        pub fn front() -> Option<Self> {
            let window = unsafe { GetForegroundWindow() };
            let process = process_of(window);
            (!window.is_invalid() && process != 0).then_some(Self {
                window: window.0 as isize,
                process,
            })
        }

        pub fn process(self) -> u32 {
            self.process
        }

        pub fn handle(self) -> HWND {
            HWND(self.window as *mut _)
        }

        /// Brings the window to the front again and waits until it is there.
        /// False when it was closed or Windows kept another one in front.
        pub fn bring_front(self) -> bool {
            let window = self.handle();
            unsafe {
                if !IsWindow(Some(window)).as_bool() || process_of(window) != self.process {
                    return false;
                }
                if GetForegroundWindow() == window {
                    return true;
                }
                if IsIconic(window).as_bool() {
                    let _ = ShowWindow(window, SW_RESTORE);
                }
                // Windows only lets the app that sent the latest input change
                // the window in front.
                let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: NO_KEY,
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                };
                SendInput(
                    &[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)],
                    std::mem::size_of::<INPUT>() as i32,
                );
                let _ = SetForegroundWindow(window);
                let asked = Instant::now();
                while asked.elapsed() < COMES_FRONT_WITHIN {
                    if GetForegroundWindow() == window {
                        std::thread::sleep(FOCUS_SETTLES);
                        return true;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
            false
        }
    }
}

#[cfg(target_os = "windows")]
pub use windows_impl::front_blocks_input;

#[cfg(not(target_os = "windows"))]
pub fn front_blocks_input() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
impl TargetWindow {
    pub fn front() -> Option<Self> {
        None
    }

    pub fn bring_front(self) -> bool {
        false
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn this_app_may_type_into_its_own_windows() {
        assert!(!windows_impl::process_blocks_input(std::process::id()));
        // A process that does not exist is not reported as blocking.
        assert!(!windows_impl::process_blocks_input(u32::MAX));
    }

    #[test]
    fn a_closed_window_is_not_brought_to_the_front() {
        let gone = TargetWindow {
            window: 0x7fff_fff0,
            process: std::process::id(),
        };
        assert!(!gone.bring_front());
    }
}
