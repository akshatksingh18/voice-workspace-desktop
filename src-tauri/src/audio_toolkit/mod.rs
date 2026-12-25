mod aligned_repair;
pub mod audio;
pub mod chunking;
pub mod cleanup_gate;
pub mod constants;
pub mod email_layout;
pub mod hinglish;
pub mod lang_id;
pub mod numbered_list;
pub mod paragraphs;
pub mod punctuation;
pub mod spoken_emoji;
pub mod spoken_punctuation;
pub mod spoken_repair;
pub mod technical_formatter;
pub mod text;
pub mod utils;
pub mod vad;

pub use audio::{
    audio_file_seconds, decode_audio_file, list_output_devices, read_wav_samples, save_wav_file,
    verify_wav_file, CaptureSink, CaptureVad, VadPolicy,
};
pub use cleanup_gate::{cleanup_reasons, guard_cleanup, is_unlaid_email};
pub use email_layout::{capitalize_greeted_names, lay_out_email};
pub use lang_id::detect_output_language;
pub use paragraphs::lay_out_paragraphs;
pub use punctuation::{fix_english_punctuation, fix_english_punctuation_keeping_periods};
pub use spoken_emoji::apply_spoken_emoji;
pub use spoken_punctuation::{apply_spoken_punctuation, spoken_marks, SpokenMarks};
pub use spoken_repair::apply_spoken_repairs;
pub use technical_formatter::{apply_technical_formatting, apply_technical_formatting_with};
pub use text::{
    apply_custom_words, apply_word_replacements, cue_can_be_inline, cue_key, ensure_final_period,
    expand_inline_snippets, fill_snippet_fields, match_snippet, normalize_transcription_output,
    remove_filler_words, OutputLanguageEvidence,
};
pub use utils::get_cpal_host;
pub use vad::{EarshotVad, SileroVad, SpeechScorer, VoiceActivityDetector};
