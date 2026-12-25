//! Does what a command says, and says how it went.

use super::media::{self, Control, Outcome};
use super::parse::{parse, Command};
use super::volume::{self, Change, Level};
use serde::Serialize;

/// The line the bar shows afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Report {
    Volume {
        percent: u8,
    },
    Muted,
    Unmuted {
        percent: u8,
    },
    VolumeFailed,
    Playing,
    Paused,
    Next,
    Previous,
    NothingPlaying,
    CannotSkip,
    NoAnswer,
    /// The Commands page opened, so the bar shows nothing.
    PageOpened,
    /// Nothing was done.
    NotUnderstood {
        heard: String,
    },
}

/// What a command can do to the computer; tests use a stand-in.
pub trait Computer {
    fn volume(&self, change: Change) -> Result<Level, String>;
    fn media(&self, control: Control) -> Outcome;
    fn open_commands_page(&self);
}

/// Does what `heard` asks for, or nothing. Can take seconds, so never call it
/// on the main thread.
pub fn run(heard: &str, computer: &impl Computer) -> Report {
    use Command::*;
    let report = match parse(heard) {
        Some(SetVolume(percent)) => change_volume(computer, Change::To(percent)),
        Some(ChangeVolume(points)) => change_volume(computer, Change::By(points)),
        Some(Mute) => change_volume(computer, Change::Mute),
        Some(Unmute) => change_volume(computer, Change::Unmute),
        Some(Play) => play(computer, Control::Play),
        Some(Pause) => play(computer, Control::Pause),
        Some(NextTrack) => play(computer, Control::Next),
        Some(PreviousTrack) => play(computer, Control::Previous),
        Some(WhatCanISay) => {
            computer.open_commands_page();
            Report::PageOpened
        }
        // Apps, files and timers are the next phases of plans/command-mode.md.
        Some(
            Open(_) | SwitchTo(_) | FindFile(_) | StartTimer(_) | TimeLeft | CancelTimer(_)
            | CancelAllTimers,
        )
        | None => Report::NotUnderstood {
            heard: heard.trim().to_string(),
        },
    };
    // Never the words themselves.
    log::info!("Spoken command: {}", report.kind());
    report
}

impl Report {
    fn kind(&self) -> &'static str {
        match self {
            Self::Volume { .. } => "volume changed",
            Self::Muted => "muted",
            Self::Unmuted { .. } => "unmuted",
            Self::VolumeFailed => "volume could not be changed",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Next => "next track",
            Self::Previous => "previous track",
            Self::NothingPlaying => "nothing is playing",
            Self::CannotSkip => "the player cannot skip",
            Self::NoAnswer => "the player did not answer",
            Self::PageOpened => "commands page opened",
            Self::NotUnderstood { .. } => "not understood",
        }
    }
}

fn change_volume(computer: &impl Computer, change: Change) -> Report {
    match computer.volume(change) {
        Ok(Level { muted: true, .. }) => Report::Muted,
        Ok(Level { percent, .. }) if change == Change::Unmute => Report::Unmuted { percent },
        Ok(Level { percent, .. }) => Report::Volume { percent },
        Err(error) => {
            log::warn!("The volume could not be changed: {error}");
            Report::VolumeFailed
        }
    }
}

fn play(computer: &impl Computer, control: Control) -> Report {
    match (computer.media(control), control) {
        (Outcome::Done, Control::Play) => Report::Playing,
        (Outcome::Done, Control::Pause) => Report::Paused,
        (Outcome::Done, Control::Next) => Report::Next,
        (Outcome::Done, Control::Previous) => Report::Previous,
        (Outcome::NothingPlaying, _) => Report::NothingPlaying,
        (Outcome::CannotSkip, _) => Report::CannotSkip,
        (Outcome::NoAnswer, _) => Report::NoAnswer,
    }
}

/// The computer the app runs on.
pub struct ThisComputer<F: Fn()> {
    pub open_commands_page: F,
}

impl<F: Fn()> Computer for ThisComputer<F> {
    fn volume(&self, change: Change) -> Result<Level, String> {
        volume::change(change)
    }

    fn media(&self, control: Control) -> Outcome {
        media::control(control)
    }

    fn open_commands_page(&self) {
        (self.open_commands_page)()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Notes what it was asked to do.
    struct StandIn {
        asked: RefCell<Vec<String>>,
        level: Result<Level, String>,
        player: Outcome,
    }

    impl Default for StandIn {
        fn default() -> Self {
            Self {
                asked: RefCell::default(),
                level: Ok(Level {
                    percent: 30,
                    muted: false,
                }),
                player: Outcome::Done,
            }
        }
    }

    impl StandIn {
        fn hears(&self, words: &str) -> (Report, Vec<String>) {
            let report = run(words, self);
            (report, self.asked.take())
        }
    }

    impl Computer for StandIn {
        fn volume(&self, change: Change) -> Result<Level, String> {
            self.asked.borrow_mut().push(format!("{change:?}"));
            self.level.clone()
        }
        fn media(&self, control: Control) -> Outcome {
            self.asked.borrow_mut().push(format!("{control:?}"));
            self.player
        }
        fn open_commands_page(&self) {
            self.asked.borrow_mut().push("page".to_string());
        }
    }

    #[test]
    fn a_command_does_one_thing_and_says_so() {
        let computer = StandIn::default();
        for (words, asked, report) in [
            ("Volume 30.", "To(30)", Report::Volume { percent: 30 }),
            ("Turn it up", "By(10)", Report::Volume { percent: 30 }),
            ("Unmute", "Unmute", Report::Unmuted { percent: 30 }),
            ("Pause the music.", "Pause", Report::Paused),
            ("Play", "Play", Report::Playing),
            ("Next song", "Next", Report::Next),
            ("Previous track", "Previous", Report::Previous),
            ("What can I say?", "page", Report::PageOpened),
        ] {
            let heard = computer.hears(words);
            assert_eq!(heard, (report, vec![asked.to_string()]), "{words}");
        }
    }

    #[test]
    fn anything_else_does_nothing_and_shows_what_was_heard() {
        let computer = StandIn::default();
        for words in ["the volume was low", "open the window", "send it"] {
            let report = Report::NotUnderstood {
                heard: words.to_string(),
            };
            assert_eq!(computer.hears(&format!(" {words} ")), (report, vec![]));
        }
    }

    #[test]
    fn a_failure_is_never_reported_as_done() {
        let broken = StandIn {
            level: Err("no speakers".to_string()),
            player: Outcome::NoAnswer,
            ..StandIn::default()
        };
        assert_eq!(broken.hears("mute").0, Report::VolumeFailed);
        assert_eq!(broken.hears("play").0, Report::NoAnswer);
        let quiet = StandIn {
            level: Ok(Level {
                percent: 40,
                muted: true,
            }),
            player: Outcome::NothingPlaying,
            ..StandIn::default()
        };
        // Turned down while muted: still no sound.
        assert_eq!(quiet.hears("volume down").0, Report::Muted);
        assert_eq!(quiet.hears("pause").0, Report::NothingPlaying);
        let single = StandIn {
            player: Outcome::CannotSkip,
            ..StandIn::default()
        };
        assert_eq!(single.hears("next song").0, Report::CannotSkip);
    }
}
