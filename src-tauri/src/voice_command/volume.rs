//! The volume of the speakers in use. A command runs after the recording has
//! given other sound its volume back (`lower_audio.rs`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// 0 to 100.
    To(u8),
    /// Points up, or down when negative.
    By(i8),
    Mute,
    Unmute,
}

/// What the speakers are at afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub percent: u8,
    pub muted: bool,
}

/// Any volume above none also ends a mute: "volume 30" has to be heard.
fn after(change: Change, now: Level) -> Level {
    let at = |percent: u8| Level {
        percent,
        muted: now.muted && percent == 0,
    };
    match change {
        Change::To(percent) => at(percent.min(100)),
        Change::By(points) if points > 0 => at(now.percent.saturating_add_signed(points).min(100)),
        // Turning a muted sound down leaves it muted.
        Change::By(points) => Level {
            percent: now.percent.saturating_add_signed(points),
            ..now
        },
        Change::Mute => Level { muted: true, ..now },
        Change::Unmute => Level {
            muted: false,
            ..now
        },
    }
}

#[cfg(target_os = "windows")]
pub fn change(change: Change) -> Result<Level, String> {
    fn apply(change: Change) -> windows::core::Result<Level> {
        let speakers = crate::lower_audio::Speakers::open(None)?;
        let now = Level {
            percent: percent(speakers.volume()?),
            muted: speakers.muted(),
        };
        let wanted = after(change, now);
        if wanted.percent != now.percent {
            speakers.set_volume(f32::from(wanted.percent) / 100.0)?;
        }
        if wanted.muted != now.muted {
            speakers.set_muted(wanted.muted)?;
        }
        // Read back: the device may only take steps.
        Ok(Level {
            percent: percent(speakers.volume()?),
            muted: speakers.muted(),
        })
    }
    apply(change).map_err(|e| e.to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn change(_change: Change) -> Result<Level, String> {
    Err("Spoken commands are on Windows only".to_string())
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn percent(volume: f32) -> u8 {
    (volume.clamp(0.0, 1.0) * 100.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(percent: u8, muted: bool) -> Level {
        Level { percent, muted }
    }

    #[test]
    fn changes_stay_between_none_and_full() {
        for (change, now, then) in [
            (Change::To(30), 80, 30),
            (Change::To(0), 80, 0),
            (Change::By(10), 95, 100),
            (Change::By(-10), 5, 0),
            (Change::By(-10), 50, 40),
            (Change::By(100), 0, 100),
        ] {
            assert_eq!(after(change, level(now, false)), level(then, false));
        }
    }

    #[test]
    fn asking_for_sound_ends_a_mute() {
        assert_eq!(after(Change::To(30), level(50, true)), level(30, false));
        assert_eq!(after(Change::By(10), level(50, true)), level(60, false));
        assert_eq!(after(Change::By(-10), level(50, true)), level(40, true));
        assert_eq!(after(Change::To(0), level(50, true)), level(0, true));
        assert_eq!(after(Change::Mute, level(50, false)), level(50, true));
        assert_eq!(after(Change::Unmute, level(50, true)), level(50, false));
    }

    #[test]
    fn device_volumes_become_whole_percents() {
        assert_eq!(percent(0.299_999), 30);
        assert_eq!(percent(1.2), 100);
        assert_eq!(percent(-0.1), 0);
    }
}
