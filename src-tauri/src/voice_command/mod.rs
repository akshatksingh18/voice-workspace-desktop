//! Spoken commands: a separate shortcut that does something instead of typing
//! (`plans/command-mode.md`). Fixed rules only, with no language model.

pub mod apps;
pub mod media;
pub mod names;
pub mod parse;
pub mod run;
// Not used yet: no command starts a timer.
#[allow(dead_code)]
pub mod timers;
pub mod volume;

/// The shortcut's binding ID. It has no keys until the user picks some.
pub const BINDING: &str = "voice_command";
