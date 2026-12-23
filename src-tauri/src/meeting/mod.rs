//! Meeting transcripts: capture of the microphone and system audio, speech
//! cut into utterances, blocks built from their text, and the runtime that
//! runs one meeting. `plans/meeting-notes.md` owns the design.

pub mod blocks;
pub mod diarize;
pub mod echo;
pub mod export;
pub mod runtime;
pub mod segmenter;
pub mod session;
pub mod speaker_model;
pub mod speakers;
pub mod system_audio;
