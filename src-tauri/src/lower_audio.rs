//! Turns other sound down while a dictation is recorded, and back up after.
//! Windows only; elsewhere `lower` finds nothing to turn down and the caller
//! mutes instead.

/// The part of the volume that is left while recording.
const LOWERED_TO: f32 = 0.2;

/// What `restore` needs: the speakers that were turned down, their volume
/// before, and the volume they were given.
#[derive(Debug, Clone, PartialEq)]
pub struct Lowered {
    device: String,
    before: f32,
    lowered: f32,
}

/// The volume to go back to: none when someone changed it meanwhile.
fn volume_to_restore(lowered: &Lowered, now: f32) -> Option<f32> {
    ((now - lowered.lowered).abs() < 0.02).then_some(lowered.before)
}

#[cfg(target_os = "windows")]
pub(crate) use speakers::Speakers;

#[cfg(target_os = "windows")]
mod speakers {
    use windows::core::HSTRING;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    pub struct Speakers {
        device: IMMDevice,
        volume: IAudioEndpointVolume,
    }

    impl Speakers {
        /// The device with this ID, or the default one.
        pub fn open(id: Option<&str>) -> windows::core::Result<Self> {
            unsafe {
                // Does nothing on a thread that already has COM.
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let devices: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = match id {
                    Some(id) => devices.GetDevice(&HSTRING::from(id))?,
                    None => devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?,
                };
                let volume = device.Activate(CLSCTX_ALL, None)?;
                Ok(Self { device, volume })
            }
        }

        pub fn id(&self) -> Option<String> {
            unsafe {
                let id = self.device.GetId().ok()?;
                let text = id.to_string().ok();
                CoTaskMemFree(Some(id.0 as *const _));
                text
            }
        }

        pub fn muted(&self) -> bool {
            unsafe { self.volume.GetMute() }.is_ok_and(|muted| muted.as_bool())
        }

        pub fn set_muted(&self, muted: bool) -> windows::core::Result<()> {
            unsafe { self.volume.SetMute(muted, std::ptr::null()) }
        }

        pub fn volume(&self) -> windows::core::Result<f32> {
            unsafe { self.volume.GetMasterVolumeLevelScalar() }
        }

        pub fn set_volume(&self, volume: f32) -> windows::core::Result<()> {
            unsafe {
                self.volume
                    .SetMasterVolumeLevelScalar(volume, std::ptr::null())
            }
        }
    }
}

/// Turns the speakers in use down. `None` when they can't be, or are muted.
#[cfg(target_os = "windows")]
pub fn lower() -> Option<Lowered> {
    let speakers = Speakers::open(None).ok()?;
    if speakers.muted() {
        return None;
    }
    let device = speakers.id()?;
    let before = speakers.volume().ok()?;
    speakers.set_volume(before * LOWERED_TO).ok()?;
    // Read back: the device may only take steps.
    let lowered = speakers.volume().unwrap_or(before * LOWERED_TO);
    Some(Lowered {
        device,
        before,
        lowered,
    })
}

#[cfg(not(target_os = "windows"))]
pub fn lower() -> Option<Lowered> {
    let _ = LOWERED_TO;
    None
}

/// Turns the same speakers back up, unless their volume was changed since.
#[cfg(target_os = "windows")]
pub fn restore(lowered: &Lowered) {
    let restored =
        Speakers::open(Some(&lowered.device)).and_then(|speakers| {
            match volume_to_restore(lowered, speakers.volume()?) {
                Some(volume) => speakers.set_volume(volume),
                None => Ok(()),
            }
        });
    if let Err(e) = restored {
        log::warn!("Could not turn the sound back up: {e}");
    }
}

#[cfg(not(target_os = "windows"))]
pub fn restore(lowered: &Lowered) {
    let _ = (volume_to_restore(lowered, 0.0), &lowered.device);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_changed_meanwhile_is_left_alone() {
        let lowered = Lowered {
            device: "speakers".to_string(),
            before: 0.6,
            lowered: 0.12,
        };
        assert_eq!(volume_to_restore(&lowered, 0.12), Some(0.6));
        assert_eq!(volume_to_restore(&lowered, 0.13), Some(0.6));
        assert_eq!(volume_to_restore(&lowered, 0.4), None);
        assert_eq!(volume_to_restore(&lowered, 0.0), None);
    }
}
