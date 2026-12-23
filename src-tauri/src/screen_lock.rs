//! Whether the screen is locked. A shortcut's key-up never arrives there, so a
//! recording held by its key would go on in an empty room, and nothing can be
//! pasted.

/// Windows switches input to the sign-in screen's own desktop, which an app
/// may not open. An administrator prompt does the same while it shows.
#[cfg(target_os = "windows")]
pub fn locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_SWITCHDESKTOP,
    };
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) } {
        Ok(desktop) => {
            let _ = unsafe { CloseDesktop(desktop) };
            false
        }
        Err(_) => true,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn locked() -> bool {
    false
}
