//! Play, pause and skip in the player Windows treats as current. The title of
//! what is playing is never read.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// A player that has hung must not hold the command up.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// Waits for the player's answer, so never call it on the main thread.
pub fn control(control: Control) -> Outcome {
    in_time(ANSWERS_WITHIN, move || {
        system::control(control).unwrap_or(Outcome::NoAnswer)
    })
}

fn in_time(limit: Duration, work: impl FnOnce() -> Outcome + Send + 'static) -> Outcome {
    let (done, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    answer.recv_timeout(limit).unwrap_or(Outcome::NoAnswer)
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
    use super::{pick, Control, Outcome};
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

    pub fn control(control: Control) -> windows::core::Result<Outcome> {
        let manager = Players::RequestAsync()?.get()?;
        let sessions = manager.GetSessions()?;
        let mut players = Vec::new();
        for index in 0..sessions.Size()? {
            players.push(sessions.GetAt(index)?);
        }
        // An error here means there is no current player. It is put first
        // rather than looked up: the list holds other objects for the same one.
        let current = manager.GetCurrentSession().ok();
        let has_current = current.is_some();
        let players: Vec<Player> = current.into_iter().chain(players).collect();
        let playing: Vec<bool> = players.iter().map(is_playing).collect();
        let Some(index) = pick(control, has_current.then_some(0), &playing) else {
            return Ok(Outcome::NothingPlaying);
        };
        let player = &players[index];
        let done = match control {
            // Asking again could start it over or be refused.
            Control::Play if playing[index] => true,
            Control::Pause if !playing[index] => return Ok(Outcome::NothingPlaying),
            Control::Next | Control::Previous if !can_skip(player, control) => {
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
    use super::{Control, Outcome};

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
        assert_eq!(in_time(limit, || Outcome::Done), Outcome::Done);
        let hung = in_time(limit, || {
            std::thread::sleep(Duration::from_secs(1));
            Outcome::Done
        });
        assert_eq!(hung, Outcome::NoAnswer);
    }
}
