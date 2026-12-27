//! Play, pause and skip in the player Windows treats as current, and what it
//! plays, for the notch (`crate::notch`) alone: never logged or kept.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Control {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// No app has anything to play.
    NothingPlaying,
    /// The player has no next or previous track; it would accept the request
    /// and do nothing.
    CannotSkip,
    /// The player refused, or took too long.
    NoAnswer,
}

/// What a player shows in Windows' own media controls.
#[derive(Clone, PartialEq, Eq, Serialize, Type)]
pub struct Playing {
    pub title: String,
    /// Empty when the player does not say.
    pub artist: String,
    pub paused: bool,
    pub can_next: bool,
    pub can_previous: bool,
}

/// A player that has hung must not hold the command up.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// Waits for the player's answer, so never call it on the main thread.
pub fn control(control: Control) -> Outcome {
    in_time(ANSWERS_WITHIN, move || system::control(control).ok())
        .flatten()
        .unwrap_or(Outcome::NoAnswer)
}

/// What plays, or is paused, in the player "pause" is for. Not for the main
/// thread either. Nothing while a player has yet to answer the last time, or
/// a hung one would collect a thread with every look.
pub fn now_playing() -> Option<Playing> {
    static ASKING: AtomicBool = AtomicBool::new(false);
    if ASKING.swap(true, Ordering::AcqRel) {
        return None;
    }
    in_time(ANSWERS_WITHIN, || {
        let playing = system::now_playing().ok().flatten();
        ASKING.store(false, Ordering::Release);
        playing
    })
    .flatten()
}

fn in_time<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (done, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    answer.recv_timeout(limit).ok()
}

/// Which player a control is for: the current one, except that "pause" goes to
/// the one making sound when the current one is not. `None` with no players.
fn pick(control: Control, current: Option<usize>, playing: &[bool]) -> Option<usize> {
    let current = current.or_else(|| (playing.len() == 1).then_some(0));
    if control == Control::Pause && !current.is_some_and(|index| playing[index]) {
        return playing.iter().position(|playing| *playing).or(current);
    }
    current
}

#[cfg(target_os = "windows")]
mod system {
    use super::{pick, Control, Outcome, Playing};
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Player,
        GlobalSystemMediaTransportControlsSessionManager as Players,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    fn is_playing(player: &Player) -> bool {
        player
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .is_ok_and(|status| status == Status::Playing)
    }

    fn can_skip(player: &Player, control: Control) -> bool {
        player
            .GetPlaybackInfo()
            .and_then(|info| info.Controls())
            .and_then(|offered| match control {
                Control::Next => offered.IsNextEnabled(),
                _ => offered.IsPreviousEnabled(),
            })
            .unwrap_or(true)
    }

    /// The notch looks every 1.5 seconds, and a new connection to Windows' list
    /// of players each time costs a second or more, so it keeps one. Not for
    /// long, in case it stops following what plays.
    const KEPT_FOR: Duration = Duration::from_secs(30);
    static KEPT: Mutex<Option<(Players, Instant)>> = Mutex::new(None);

    /// The kept connection, or a new one. The lock is never held while Windows
    /// is asked, so a hung answer holds nobody else up.
    fn kept_players() -> windows::core::Result<Players> {
        let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((players, since)) = kept {
            if since.elapsed() < KEPT_FOR {
                return Ok(players);
            }
        }
        let players = Players::RequestAsync()?.get()?;
        *KEPT.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((players.clone(), Instant::now()));
        Ok(players)
    }

    /// The player a control is for, and whether it is playing.
    fn player_for(
        manager: &Players,
        control: Control,
    ) -> windows::core::Result<Option<(Player, bool)>> {
        let sessions = manager.GetSessions()?;
        let mut players = Vec::new();
        for index in 0..sessions.Size()? {
            players.push(sessions.GetAt(index)?);
        }
        // An error here means there is no current player. It is put first
        // rather than looked up: the list holds other objects for the same one.
        let current = manager.GetCurrentSession().ok();
        let has_current = current.is_some();
        let mut players: Vec<Player> = current.into_iter().chain(players).collect();
        let playing: Vec<bool> = players.iter().map(is_playing).collect();
        let index = pick(control, has_current.then_some(0), &playing);
        Ok(index.map(|index| (players.swap_remove(index), playing[index])))
    }

    pub fn now_playing() -> windows::core::Result<Option<Playing>> {
        let playing = kept_players().and_then(|players| playing_among(&players));
        if playing.is_err() {
            // The next look connects anew.
            *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        playing
    }

    fn playing_among(players: &Players) -> windows::core::Result<Option<Playing>> {
        let Some((player, playing)) = player_for(players, Control::Pause)? else {
            return Ok(None);
        };
        let about = player.TryGetMediaPropertiesAsync()?.get()?;
        let title = about.Title()?.to_string_lossy();
        if title.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(Playing {
            title,
            artist: about
                .Artist()
                .map(|artist| artist.to_string_lossy())
                .unwrap_or_default(),
            paused: !playing,
            can_next: can_skip(&player, Control::Next),
            can_previous: can_skip(&player, Control::Previous),
        }))
    }

    pub fn control(control: Control) -> windows::core::Result<Outcome> {
        let players = Players::RequestAsync()?.get()?;
        let Some((player, playing)) = player_for(&players, control)? else {
            return Ok(Outcome::NothingPlaying);
        };
        let done = match control {
            // Asking again could start it over or be refused.
            Control::Play if playing => true,
            Control::Pause if !playing => return Ok(Outcome::NothingPlaying),
            Control::Next | Control::Previous if !can_skip(&player, control) => {
                return Ok(Outcome::CannotSkip)
            }
            Control::Play => player.TryPlayAsync()?.get()?,
            Control::Pause => player.TryPauseAsync()?.get()?,
            Control::Next => player.TrySkipNextAsync()?.get()?,
            Control::Previous => player.TrySkipPreviousAsync()?.get()?,
        };
        Ok(if done {
            Outcome::Done
        } else {
            Outcome::NoAnswer
        })
    }
}

#[cfg(not(target_os = "windows"))]
mod system {
    use super::{Control, Outcome, Playing};

    pub fn now_playing() -> Result<Option<Playing>, ()> {
        Ok(None)
    }

    pub fn control(_control: Control) -> Result<Outcome, ()> {
        Ok(Outcome::NothingPlaying)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_goes_to_the_player_making_sound() {
        assert_eq!(pick(Control::Pause, Some(0), &[true, true]), Some(0));
        assert_eq!(pick(Control::Pause, Some(0), &[false, true]), Some(1));
        assert_eq!(pick(Control::Pause, Some(0), &[false, false]), Some(0));
        assert_eq!(pick(Control::Next, Some(0), &[false, true]), Some(0));
        assert_eq!(pick(Control::Play, None, &[]), None);
        assert_eq!(pick(Control::Play, None, &[false]), Some(0));
        // Two players and no current one: nothing says which.
        assert_eq!(pick(Control::Play, None, &[false, false]), None);
    }

    #[test]
    fn a_hung_player_is_given_up_on() {
        let limit = Duration::from_millis(20);
        assert_eq!(in_time(limit, || Outcome::Done), Some(Outcome::Done));
        let hung = in_time(limit, || {
            std::thread::sleep(Duration::from_secs(1));
            Outcome::Done
        });
        assert_eq!(hung, None);
    }
}
