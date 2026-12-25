//! Spoken commands: a separate shortcut that does something instead of typing
//! (`architecture.md`, _Spoken commands_). Fixed rules only, with no language model.

pub mod apps;
pub mod files;
pub mod lists;
pub mod media;
pub mod names;
pub mod parse;
pub mod reminders;
pub mod run;
pub mod sites;
pub mod songs;
pub mod timers;
pub mod volume;
pub mod wake;

/// The shortcut's binding ID. It has no keys until the user picks some.
pub const BINDING: &str = "voice_command";
