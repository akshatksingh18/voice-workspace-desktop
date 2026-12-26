#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use crate::apple_intelligence;
use crate::audio_feedback::{play_feedback_sound, play_feedback_sound_blocking, SoundType};
use crate::audio_toolkit::VadPolicy;
use crate::managers::audio::{recording_error_type, AudioRecordingManager};
use crate::managers::history::HistoryManager;
use crate::managers::model::ModelManager;
use crate::managers::notes::{Note, NotesStore};
use crate::managers::transcription::policy::{
    early_phrases_enabled, recording_decode, LiveDecode, ModelTraits,
};
use crate::managers::transcription::StreamWorkKind;
use crate::managers::transcription::{FinalText, TranscriptionManager};
use crate::overlay::OverlayNotice;
use crate::settings::{get_settings, AppSettings, OverlayStyle, APPLE_INTELLIGENCE_PROVIDER_ID};
use crate::shortcut;
use crate::target_window::TargetWindow;
use crate::tray::{set_tray_state, TrayIconState};
use crate::utils::{
    self, show_processing_overlay, show_recording_overlay, show_transcribing_overlay,
};
use crate::TranscriptionCoordinator;
use log::{debug, error, info, warn};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;
use tauri::{AppHandle, Emitter};
use tauri_specta::Event;

/// How a dictation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptionOutcome {
    /// The text was typed.
    Typed,
    /// The text was added to a note.
    Noted,
    /// Nothing was heard, so nothing was typed.
    Empty,
    /// The microphone sent only digital silence (e.g. muted).
    Silent,
    /// A spoken command was done, or was not understood and did nothing.
    Command,
    /// Transcribing, pasting or adding to the note failed.
    Failed,
}

/// Emitted when a dictation finishes (not on cancel); onboarding uses it to measure speed.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct TranscriptionCompleteEvent {
    pub outcome: TranscriptionOutcome,
    pub audio_seconds: f64,
    pub wait_seconds: f64,
}

/// Emitted when a dictation or a spoken command changed a note.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct NoteDictatedEvent {
    pub note: Note,
}

/// The binding ID of a dictation into a note. It has no shortcut; the interface
/// starts and stops it.
pub const NOTE_BINDING: &str = "dictate_to_note";

/// The binding ID of the quick-note shortcut: a dictation that goes into the
/// note titled [`QUICK_NOTE_TITLE`] instead of the focused app.
pub const QUICK_NOTE_BINDING: &str = "quick_note";
/// Speaks an instruction for the selected text (`voice_edit.rs`).
pub const VOICE_EDIT_BINDING: &str = "voice_edit";
/// A dictation without any text cleanup.
pub const WORD_FOR_WORD_BINDING: &str = "word_for_word";
pub const QUICK_NOTE_TITLE: &str = "Quick notes";

/// The quick-notes note, made on first use.
fn quick_note_id(app: &AppHandle) -> Option<i64> {
    match app
        .state::<Arc<NotesStore>>()
        .find_or_create(QUICK_NOTE_TITLE)
    {
        Ok(note) => Some(note.id),
        Err(e) => {
            error!("Could not open the quick-notes note: {e:#}");
            utils::show_notice_overlay(app, OverlayNotice::NoteFailed);
            None
        }
    }
}

/// The note the current recording goes into. Set when a note dictation starts
/// recording and taken when it stops, so a later one can't redirect it.
static NOTE_TARGET: Mutex<Option<i64>> = Mutex::new(None);

fn set_note_target(id: i64) {
    *NOTE_TARGET.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
}

/// The window the current dictation started in, when it is to be pasted there.
/// Set by every dictation that pastes, so a cancelled one leaves nothing.
static START_WINDOW: Mutex<Option<TargetWindow>> = Mutex::new(None);

fn set_start_window(window: Option<TargetWindow>) {
    *START_WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = window;
}

fn take_start_window() -> Option<TargetWindow> {
    START_WINDOW
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

fn take_note_target() -> Option<i64> {
    NOTE_TARGET.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// How a note's ID travels through the coordinator, which keeps no state about
/// notes: in place of a shortcut.
pub fn note_source(id: i64) -> String {
    format!("note:{id}")
}

pub fn parse_note_source(source: &str) -> Option<i64> {
    source.strip_prefix("note:")?.parse().ok()
}

/// Adds the text to the note and tells the interface. Never pastes.
fn deliver_to_note(
    app: &AppHandle,
    note_id: Option<i64>,
    raw_text: &str,
    text: &str,
) -> TranscriptionOutcome {
    let added = note_id
        .ok_or_else(|| anyhow::anyhow!("The dictation has no note to go to"))
        .and_then(|id| {
            app.state::<Arc<NotesStore>>()
                .append_dictation(id, raw_text, text)
        });
    match added {
        Ok(note) => {
            if let Err(e) = (NoteDictatedEvent { note }).emit(app) {
                warn!("Failed to emit note dictated: {e}");
            }
            TranscriptionOutcome::Noted
        }
        Err(e) => {
            error!("Failed to add the dictation to its note: {e:#}");
            let _ = app.emit("transcription-error", format!("{e:#}"));
            TranscriptionOutcome::Failed
        }
    }
}

fn emit_transcription_complete(
    app: &AppHandle,
    outcome: TranscriptionOutcome,
    sample_count: usize,
    stop_time: Instant,
) {
    let event = TranscriptionCompleteEvent {
        outcome,
        audio_seconds: sample_count as f64
            / crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE as f64,
        wait_seconds: stop_time.elapsed().as_secs_f64(),
    };
    if let Err(e) = event.emit(app) {
        warn!("Failed to emit transcription complete: {e}");
    }
}

/// Nothing to type: `Silent` if the microphone sent only zeros, else `Empty`.
fn empty_outcome(input_silent: bool) -> TranscriptionOutcome {
    if input_silent {
        TranscriptionOutcome::Silent
    } else {
        TranscriptionOutcome::Empty
    }
}

/// Ends the overlay after a dictation, saying so when words may be missing
/// because the microphone left out sound.
fn finish_overlay(app: &AppHandle, sound_lost: bool) {
    if sound_lost {
        utils::show_notice_overlay(app, OverlayNotice::SoundLost);
    } else {
        utils::hide_recording_overlay(app);
    }
}

const CANCELLATION_POLL_INTERVAL: Duration = Duration::from_millis(25);

/// Bumped per recording session, so a late paste from an earlier session
/// doesn't reset the tray or hide the overlay of a newer one.
static RECORDING_SESSION: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, serde::Serialize)]
struct RecordingErrorEvent {
    error_type: String,
    detail: Option<String>,
}

/// Samples (16 kHz) under which a recording without words is not kept: 3 s.
const SHORT_RECORDING: usize = 3 * 16_000;

/// Drop guard that finishes the transcription pipeline, including immediate
/// model unloading on early exits.
struct FinishGuard(AppHandle, Arc<TranscriptionManager>);
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.1.maybe_unload_immediately("transcription session");
        if let Some(c) = self.0.try_state::<TranscriptionCoordinator>() {
            c.notify_processing_finished();
        }
        // The pipeline just freed its large transient buffers (captured PCM,
        // WAV copy, engine scratch); hand the cached pages back to the OS so
        // they don't sit in malloc arenas until they get swapped out (#1792).
        crate::memory::trim_freed_memory();
    }
}

// Shortcut Action Trait
pub trait ShortcutAction: Send + Sync {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str);
}

/// What a recording is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Purpose {
    /// Typed into the app in front.
    Dictation,
    /// The same without text cleanup, whatever the settings say.
    WordForWord,
    /// The text goes into a note instead of the focused app.
    Note,
    /// The speech is an instruction for the voice edit of the selected text.
    VoiceEdit,
    /// The speech says what to do (`voice_command`); nothing of it is kept.
    Command,
}

impl Purpose {
    /// The words are typed into the app in front, so its name, its text and
    /// its window matter.
    fn goes_to_app(self) -> bool {
        matches!(self, Self::Dictation | Self::WordForWord)
    }
}

// Transcribe Action
struct TranscribeAction {
    post_process: bool,
    purpose: Purpose,
}

/// Field name for structured output JSON schema
const TRANSCRIPTION_FIELD: &str = "transcription";

/// Strip invisible Unicode characters that some LLMs may insert
fn strip_invisible_chars(s: &str) -> String {
    s.replace(['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'], "")
}

/// Strip a leading `<think>...</think>` block. Some endpoints can't disable
/// reasoning, and some local servers put the reasoning text into `content`
/// instead of a separate field — without this the user would get the model's
/// chain of thought pasted along with the cleaned transcription.
fn strip_think_block(s: &str) -> &str {
    if let Some(rest) = s.trim_start().strip_prefix("<think>") {
        if let Some(end) = rest.find("</think>") {
            return rest[end + "</think>".len()..].trim_start();
        }
    }
    s
}

/// Build a system prompt from the user's prompt template.
/// Removes `${output}` placeholder since the transcription is sent as the user message.
fn build_system_prompt(prompt_template: &str) -> String {
    prompt_template.replace("${output}", "").trim().to_string()
}

/// Returns `true` when a transcription has no meaningful content to
/// post-process (empty or whitespace-only). Used to skip the post-processing
/// LLM call when nothing was actually transcribed, which would otherwise make
/// the model reply with an error message such as "you need to provide the
/// transcription".
fn is_blank_transcription(transcription: &str) -> bool {
    transcription.trim().is_empty()
}

async fn complete_unless_cancelled<F, C>(operation: F, is_cancelled: C) -> Option<F::Output>
where
    F: Future,
    C: Fn() -> bool,
{
    tokio::pin!(operation);

    loop {
        if is_cancelled() {
            return None;
        }

        if let Ok(result) =
            tokio::time::timeout(CANCELLATION_POLL_INTERVAL, operation.as_mut()).await
        {
            return Some(result);
        }
    }
}

fn should_use_streaming_overlay(style: OverlayStyle, is_streaming: bool) -> bool {
    style == OverlayStyle::Live && is_streaming
}

async fn post_process_transcription(settings: &AppSettings, transcription: &str) -> Option<String> {
    if is_blank_transcription(transcription) {
        debug!("Post-processing skipped because the transcription is empty");
        return None;
    }

    let provider = match settings.active_post_process_provider().cloned() {
        Some(provider) => provider,
        None => {
            debug!("Post-processing enabled but no provider is selected");
            return None;
        }
    };

    let model = settings
        .post_process_models
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    if model.trim().is_empty() {
        debug!(
            "Post-processing skipped because provider '{}' has no model configured",
            provider.id
        );
        return None;
    }

    let selected_prompt_id = match &settings.post_process_selected_prompt_id {
        Some(id) => id.clone(),
        None => {
            debug!("Post-processing skipped because no prompt is selected");
            return None;
        }
    };

    let prompt = match settings
        .post_process_prompts
        .iter()
        .find(|prompt| prompt.id == selected_prompt_id)
    {
        Some(prompt) => prompt.prompt.clone(),
        None => {
            debug!(
                "Post-processing skipped because prompt '{}' was not found",
                selected_prompt_id
            );
            return None;
        }
    };

    if prompt.trim().is_empty() {
        debug!("Post-processing skipped because the selected prompt is empty");
        return None;
    }

    debug!(
        "Starting LLM post-processing with provider '{}' (model: {})",
        provider.id, model
    );

    let api_key = settings
        .post_process_api_keys
        .get(&provider.id)
        .cloned()
        .unwrap_or_default();

    // Ask these providers to skip reasoning/thinking — post-processing rarely
    // benefits from it and it adds seconds of latency. llm_client picks the
    // field the endpoint understands and retries without it if rejected.
    let disable_reasoning = matches!(provider.id.as_str(), "custom" | "openrouter");

    if provider.supports_structured_output {
        debug!("Using structured outputs for provider '{}'", provider.id);

        let system_prompt = build_system_prompt(&prompt);
        let user_content = transcription.to_string();

        // Handle Apple Intelligence separately since it uses native Swift APIs
        if provider.id == APPLE_INTELLIGENCE_PROVIDER_ID {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            {
                if !apple_intelligence::check_apple_intelligence_availability() {
                    debug!(
                        "Apple Intelligence selected but not currently available on this device"
                    );
                    return None;
                }

                let token_limit = model.trim().parse::<i32>().unwrap_or(0);
                return match apple_intelligence::process_text_with_system_prompt(
                    &system_prompt,
                    &user_content,
                    token_limit,
                ) {
                    Ok(result) => {
                        if result.trim().is_empty() {
                            debug!("Apple Intelligence returned an empty response");
                            None
                        } else {
                            let result = strip_invisible_chars(&result);
                            debug!(
                                "Apple Intelligence post-processing succeeded. Output length: {} chars",
                                result.len()
                            );
                            Some(result)
                        }
                    }
                    Err(err) => {
                        error!("Apple Intelligence post-processing failed: {}", err);
                        None
                    }
                };
            }

            #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
            {
                debug!("Apple Intelligence provider selected on unsupported platform");
                return None;
            }
        }

        // Define JSON schema for transcription output
        let json_schema = serde_json::json!({
            "type": "object",
            "properties": {
                (TRANSCRIPTION_FIELD): {
                    "type": "string",
                    "description": "The cleaned and processed transcription text"
                }
            },
            "required": [TRANSCRIPTION_FIELD],
            "additionalProperties": false
        });

        match crate::llm_client::send_chat_completion_with_schema(
            &provider,
            api_key.clone(),
            &model,
            user_content,
            Some(system_prompt),
            Some(json_schema),
            disable_reasoning,
        )
        .await
        {
            Ok(Some(content)) => {
                // Parse the JSON response to extract the transcription field
                let content = strip_think_block(&content);
                match serde_json::from_str::<serde_json::Value>(content) {
                    Ok(json) => {
                        if let Some(transcription_value) =
                            json.get(TRANSCRIPTION_FIELD).and_then(|t| t.as_str())
                        {
                            let result = strip_invisible_chars(transcription_value);
                            debug!(
                                "Structured output post-processing succeeded for provider '{}'. Output length: {} chars",
                                provider.id,
                                result.len()
                            );
                            return Some(result);
                        } else {
                            error!("Structured output response missing 'transcription' field");
                            return Some(strip_invisible_chars(content));
                        }
                    }
                    Err(e) => {
                        error!(
                            "Failed to parse structured output JSON: {}. Returning raw content.",
                            e
                        );
                        return Some(strip_invisible_chars(content));
                    }
                }
            }
            Ok(None) => {
                error!("LLM API response has no content");
                return None;
            }
            Err(e) => {
                warn!(
                    "Structured output failed for provider '{}': {}. Falling back to legacy mode.",
                    provider.id, e
                );
                // Fall through to legacy mode below
            }
        }
    }

    // Legacy mode: Replace ${output} variable in the prompt with the actual text
    let processed_prompt = prompt.replace("${output}", transcription);
    debug!("Processed prompt length: {} chars", processed_prompt.len());

    match crate::llm_client::send_chat_completion(
        &provider,
        api_key,
        &model,
        processed_prompt,
        disable_reasoning,
    )
    .await
    {
        Ok(Some(content)) => {
            let content = strip_invisible_chars(strip_think_block(&content));
            debug!(
                "LLM post-processing succeeded for provider '{}'. Output length: {} chars",
                provider.id,
                content.len()
            );
            Some(content)
        }
        Ok(None) => {
            error!("LLM API response has no content");
            None
        }
        Err(e) => {
            error!(
                "LLM post-processing failed for provider '{}': {}. Falling back to original transcription.",
                provider.id,
                e
            );
            None
        }
    }
}

pub(crate) struct ProcessedTranscription {
    pub final_text: String,
    pub post_processed_text: Option<String>,
    pub post_process_prompt: Option<String>,
}

pub(crate) async fn process_transcription_output(
    app: &AppHandle,
    transcription: &str,
    post_process: bool,
    at_cursor: bool,
) -> Result<ProcessedTranscription, String> {
    let settings = get_settings(app);
    let mut final_text = transcription.to_string();
    let mut post_processed_text: Option<String> = None;
    let mut post_process_prompt: Option<String> = None;
    if settings.roman_hinglish_enabled && settings.translate_to_english {
        return Err("Turn off Translate to English to use Roman Hinglish; nothing pasted".into());
    }

    if settings.roman_hinglish_enabled {
        final_text = crate::audio_toolkit::hinglish::romanize_hindi(&final_text)?;
    }

    // Local cleanup runs on every dictation the gate calls messy; the
    // post-processing shortcut's own model takes its place there.
    if settings.local_cleanup_enabled && !post_process && !settings.roman_hinglish_enabled {
        let before = || {
            at_cursor
                .then(|| crate::cursor_text::line_before(&settings))
                .flatten()
        };
        if let Some(cleaned) = crate::local_cleanup::clean_up(&final_text, before).await {
            final_text = cleaned;
        }
    }

    if post_process {
        // An answer that changed a number, dropped a name or flipped a "not"
        // is not used; the app's text is pasted and History keeps it.
        let processed = post_process_transcription(&settings, &final_text)
            .await
            .filter(|processed| {
                let kept = crate::edit_check::keeps_meaning(&final_text, processed);
                if !kept {
                    warn!("AI cleanup changed a number, name or negation; kept the app's text");
                }
                kept
            });
        if let Some(processed_text) = processed {
            post_processed_text = Some(processed_text.clone());
            final_text = processed_text;

            if let Some(prompt_id) = &settings.post_process_selected_prompt_id {
                if let Some(prompt) = settings
                    .post_process_prompts
                    .iter()
                    .find(|prompt| &prompt.id == prompt_id)
                {
                    post_process_prompt = Some(prompt.prompt.clone());
                }
            }
        }
    }

    // Structured cleanup lays a long dictation out in paragraphs after any
    // cleanup model (which leaves laid-out text alone), but not an email, which
    // the app style lays out instead. Only line breaks are added.
    if settings.structured_paragraphs_enabled
        && crate::audio_toolkit::lay_out_email(&final_text, true) == final_text
    {
        final_text = crate::audio_toolkit::lay_out_paragraphs(&final_text);
    }

    // Cleanup must not reintroduce Hindi script. Persist delivery text even
    // when only script conversion (not an LLM) was requested.
    if settings.roman_hinglish_enabled {
        final_text = crate::audio_toolkit::hinglish::romanize_hindi(&final_text)?;
    }
    if final_text != transcription || post_processed_text.is_some() {
        post_processed_text = Some(final_text.clone());
    }

    Ok(ProcessedTranscription {
        final_text,
        post_processed_text,
        post_process_prompt,
    })
}

/// Applies the style set for the kind of app the text is going to. Snippet
/// text is written exactly as saved.
fn apply_app_style(
    settings: &AppSettings,
    kind: Option<crate::app_style::AppKind>,
    processed: &mut ProcessedTranscription,
) {
    let Some(kind) = kind else { return };
    // In an email app a greeting alone lays the text out as an email.
    if kind == crate::app_style::AppKind::Email
        && settings.technical_formatting_enabled
        && !settings
            .snippets
            .iter()
            .any(|snippet| snippet.text == processed.final_text)
    {
        let laid_out = crate::audio_toolkit::lay_out_email(&processed.final_text, true);
        if laid_out != processed.final_text {
            info!("Email layout for email");
            processed.final_text = laid_out.clone();
            processed.post_processed_text = Some(laid_out);
        }
    }
    let style = kind.style(&settings.app_styles);
    if style == crate::settings::DictationStyle::Formal
        || settings
            .snippets
            .iter()
            .any(|snippet| snippet.text == processed.final_text)
    {
        return;
    }
    // Names the user taught the app keep their capital in Very casual.
    let keep = crate::app_style::taught_names(settings);
    let styled = crate::app_style::apply_style(&processed.final_text, style, &keep);
    if styled != processed.final_text {
        info!("Style: {:?} for {}", style, kind.label());
        processed.final_text = styled.clone();
        processed.post_processed_text = Some(styled);
    }
}

impl ShortcutAction for TranscribeAction {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        let start_time = Instant::now();
        debug!("TranscribeAction::start called for binding: {}", binding_id);
        // A new dictation ends a voice edit preview still waiting (keeping the
        // original), so Enter and Esc are not held during it.
        crate::voice_edit::reject(app);
        crate::command_runner::close_choice(app);
        crate::screen_ask::step_aside(app);
        crate::step_helper::close(app);

        if self.purpose == Purpose::Command {
            crate::voice_command::apps::read_soon();
            crate::voice_command::files::read_soon(crate::command_runner::folders(app));
        }
        if self.purpose == Purpose::Note {
            let target = if binding_id == QUICK_NOTE_BINDING {
                quick_note_id(app)
            } else {
                parse_note_source(shortcut_str)
            };
            let Some(note_id) = target else {
                warn!("Not starting a note dictation without a note");
                return;
            };
            set_note_target(note_id);
        }
        if self.purpose == Purpose::VoiceEdit && !crate::voice_edit::ready(app) {
            warn!("Not starting a voice edit without its model");
            utils::show_notice_overlay(app, OverlayNotice::EditUnavailable);
            return;
        }

        // Load model in the background
        let tm = app.state::<Arc<TranscriptionManager>>();
        let rm = app.state::<Arc<AudioRecordingManager>>();

        // Load ASR model and VAD model in parallel
        let kickoff_started = Instant::now();
        tm.initiate_model_load();
        let rm_clone = Arc::clone(&rm);
        std::thread::spawn(move || {
            if let Err(e) = rm_clone.preload_vad() {
                debug!("VAD pre-load failed: {}", e);
            }
        });
        let kickoff_elapsed = kickoff_started.elapsed();

        // Don't open the mic if nothing can transcribe the recording; the load
        // kicked off above fails and reports why.
        if !tm.is_model_loaded() {
            let selected_model = get_settings(app).selected_model;
            if let Err(e) = app
                .state::<Arc<ModelManager>>()
                .get_model_path(&selected_model)
            {
                warn!("Not starting recording: no model can transcribe it ({})", e);
                return;
            }
        }
        // Before the stream worker touches the idle timer.
        tm.rewarm_if_idle();

        let binding_id = binding_id.to_string();
        RECORDING_SESSION.fetch_add(1, Ordering::SeqCst);
        let tray_started = Instant::now();
        set_tray_state(app, TrayIconState::Recording);
        let tray_elapsed = tray_started.elapsed();

        // Get the microphone mode to determine audio feedback timing
        let plan_started = Instant::now();
        let settings = get_settings(app);
        let is_always_on = settings.always_on_microphone;
        crate::box_names::read_for_recording(&settings, self.purpose.goes_to_app());
        if self.purpose.goes_to_app() {
            crate::cursor_text::warm_up(&settings);
            set_start_window(
                settings
                    .paste_to_start_enabled
                    .then(|| crate::review::target().or_else(TargetWindow::front))
                    .flatten(),
            );
        }

        let selected_model_info = app
            .state::<Arc<ModelManager>>()
            .get_model_info(&settings.selected_model);

        // Respect the explicit full-recording preference as well as capability.
        // Use the app-facing model capability as the single pre-recording source
        // for live streaming decisions. Unknown support is represented as false
        // until the model registry is updated by discovery or runtime load.
        let model_supports_streaming = !settings.prefer_batch_transcription
            && selected_model_info
                .as_ref()
                .map(|m| m.supports_streaming)
                .unwrap_or(false);
        let vad_policy = if !settings.vad_enabled {
            VadPolicy::Disabled
        } else if model_supports_streaming {
            VadPolicy::Streaming
        } else {
            VadPolicy::Offline
        };
        // Before the model loads, whether it keeps its accuracy on long audio
        // is unknown, so assume not: the worker decides again with the loaded
        // model, and a wrong guess costs only an idle worker.
        let expected_model = ModelTraits {
            streaming: model_supports_streaming,
            long_form: false,
        };
        if recording_decode(
            expected_model,
            settings.long_form_chunking,
            settings.prefer_batch_transcription,
            early_phrases_enabled(&settings),
        ) != LiveDecode::None
        {
            tm.start_stream();
        }
        let plan_elapsed = plan_started.elapsed();

        // Sizing the overlay follows the same advertised capability. A model that
        // doesn't stream (or whose capability is not known yet) gets the compact
        // pill instead of an oversized transparent live window.
        let overlay_started = Instant::now();
        match settings.overlay_style {
            OverlayStyle::Live if model_supports_streaming => utils::show_streaming_overlay(app),
            OverlayStyle::Live | OverlayStyle::Minimal => show_recording_overlay(app),
            OverlayStyle::None => {} // show_overlay_state no-ops on None anyway
        }
        // Everything above runs before capture can begin, so each span here is
        // added keypress->capture latency.
        debug!(
            "start-path pre-recording steps: model_kickoff={:?} tray={:?} settings+stream_plan={:?} overlay={:?}",
            kickoff_elapsed,
            tray_elapsed,
            plan_elapsed,
            overlay_started.elapsed()
        );
        debug!("Microphone mode - always_on: {}", is_always_on);

        let mut recording_error: Option<anyhow::Error> = None;
        let recording_start_time = Instant::now();
        match rm.try_start_recording(&binding_id, vad_policy) {
            Ok(readiness) => {
                debug!(
                    "Recording request accepted in {:?}; waiting for first microphone samples",
                    recording_start_time.elapsed()
                );
                let generation = readiness.generation();
                let app_clone = app.clone();
                let rm_clone = Arc::clone(&rm);
                std::thread::spawn(move || {
                    if !readiness.wait() {
                        debug!("Microphone readiness wait ended without receiving samples");
                        return;
                    }

                    // Development-only preview hook for evaluating the brief
                    // arming animation on hardware that normally starts too fast
                    // to make it visible.
                    #[cfg(debug_assertions)]
                    if let Ok(delay_ms) = std::env::var("HANDY_DEBUG_MIC_READY_DELAY_MS")
                        .unwrap_or_default()
                        .parse::<u64>()
                    {
                        let delay_ms = delay_ms.min(10_000);
                        if delay_ms > 0 {
                            debug!("Delaying microphone-ready cue by {delay_ms}ms for UI preview");
                            std::thread::sleep(Duration::from_millis(delay_ms));
                        }
                    }

                    if !rm_clone.is_recording_readiness_current(generation) {
                        debug!("Microphone became ready for an inactive recording");
                        return;
                    }

                    debug!("Microphone is receiving samples; recording is ready");
                    utils::emit_recording_ready(&app_clone);

                    // The start chime is a readiness cue, so it must follow the
                    // first real input callback rather than Stream::play() or a
                    // fixed delay. The helper returns immediately when feedback
                    // is disabled; mute still follows the same readiness point.
                    if rm_clone.is_recording_readiness_current(generation) {
                        play_feedback_sound_blocking(&app_clone, SoundType::Start);
                    }
                    if rm_clone.is_recording_readiness_current(generation) {
                        rm_clone.apply_mute();
                    }
                });
            }
            Err(e) => {
                debug!("Failed to start recording: {}", e);
                recording_error = Some(e);
            }
        }

        if recording_error.is_none() {
            // Dynamically register the cancel shortcut in a separate task to avoid deadlock
            shortcut::register_cancel_shortcut(app);
        } else {
            // Starting failed (for example due to blocked microphone permissions).
            // Revert UI state so we don't stay stuck in the recording overlay.
            tm.cancel_stream();
            set_tray_state(app, TrayIconState::Idle);
            if let Some(err) = recording_error {
                let notice = match recording_error_type(&err) {
                    "microphone_permission_denied" => OverlayNotice::MicBlocked,
                    "no_input_device" => OverlayNotice::MicMissing,
                    _ => OverlayNotice::RecordingFailed,
                };
                utils::show_notice_overlay(app, notice);
                let _ = app.emit(
                    "recording-error",
                    RecordingErrorEvent {
                        error_type: recording_error_type(&err).to_string(),
                        detail: Some(format!("{err:#}")),
                    },
                );
            }
        }

        debug!(
            "TranscribeAction::start completed in {:?}",
            start_time.elapsed()
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, _shortcut_str: &str) {
        // Prevent a slow microphone from emitting a ready event or start chime
        // after the user has already requested stop.
        app.state::<Arc<AudioRecordingManager>>()
            .invalidate_recording_readiness();

        // Unregister the cancel shortcut when transcription stops
        shortcut::unregister_cancel_shortcut(app);

        let stop_time = Instant::now();
        debug!("TranscribeAction::stop called for binding: {}", binding_id);

        let ah = app.clone();
        let rm = Arc::clone(&app.state::<Arc<AudioRecordingManager>>());
        let tm = Arc::clone(&app.state::<Arc<TranscriptionManager>>());
        let hm = Arc::clone(&app.state::<Arc<HistoryManager>>());

        set_tray_state(app, TrayIconState::Transcribing);
        // Stop should give immediate visual feedback. Live streaming can keep
        // the larger panel, but it still switches from listening to a working
        // spinner while the stream finalizes. Non-streaming paths use the
        // compact transcribing pill (None no-ops in show_*).
        let style = get_settings(app).overlay_style;
        // Capture this before finalizing the stream so every later working state
        // targets the same overlay that was shown for this transcription.
        let use_streaming_overlay = should_use_streaming_overlay(style, tm.is_streaming());
        if use_streaming_overlay {
            tm.emit_stream_working(StreamWorkKind::Transcribing);
        } else {
            show_transcribing_overlay(app);
        }

        // Unmute before playing audio feedback so the stop sound is audible
        rm.remove_mute();

        // Play audio feedback for recording stop
        play_feedback_sound(app, SoundType::Stop);

        let binding_id = binding_id.to_string(); // Clone binding_id for the async task
        let post_process = self.post_process;
        let to_app = self.purpose.goes_to_app();
        let to_note = self.purpose == Purpose::Note;
        let voice_edit = self.purpose == Purpose::VoiceEdit;
        let word_for_word = self.purpose == Purpose::WordForWord;
        let command = self.purpose == Purpose::Command;
        let box_names = crate::box_names::take();
        let note_id = if to_note { take_note_target() } else { None };
        let start_window = if !to_app { None } else { take_start_window() };
        // The app in front now is the one the text will be pasted into, unless
        // it goes back to the window the dictation started in.
        // Read once: History records the program, and Styles (when on) sort it.
        let style_settings = get_settings(app);
        let foreground = if !to_app {
            None
        } else if let Some(window) = start_window {
            crate::app_style::app_of(window)
        } else {
            crate::app_style::foreground_app()
        };
        let spoken_send = to_app && style_settings.spoken_send_enabled;
        let app_name = foreground
            .as_ref()
            .and_then(|(executable, _)| crate::app_style::app_display_name(executable));
        let app_kind = (to_app && !word_for_word && style_settings.app_styles_enabled).then(|| {
            foreground
                .as_ref()
                .map(|(executable, title)| {
                    crate::app_style::app_kind_with(
                        executable,
                        title,
                        &style_settings.app_style_apps,
                    )
                })
                .unwrap_or(crate::app_style::AppKind::Other)
        });
        let cancel_generation = rm.cancel_generation();

        tauri::async_runtime::spawn(async move {
            let _guard = FinishGuard(ah.clone(), Arc::clone(&tm));
            debug!(
                "Starting async transcription task for binding: {}",
                binding_id
            );
            // The voice edit copies the selection while the speech is
            // transcribed, once the shortcut's keys are up.
            let selection = voice_edit.then(|| {
                let ah = ah.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    wait_for_modifier_release();
                    let target = crate::app_style::foreground_app();
                    crate::clipboard::copy_selection(&ah).map(|copied| (copied, target))
                })
            });

            let stop_recording_time = Instant::now();
            let stopped = rm.stop_recording(&binding_id, cancel_generation);
            // The recording's copy on disk, deleted when this task ends.
            let _unfinished = rm.take_unfinished();
            if let Some(samples) = stopped {
                let capture_ms = stop_recording_time.elapsed().as_millis();
                // Read now: by the time transcribing ends, another take may
                // have replaced it.
                let input_silent = rm.last_input_silent();
                let sound_lost = rm.last_sound_lost();
                debug!(
                    "Recording stopped and samples retrieved in {:?}, sample count: {}",
                    stop_recording_time.elapsed(),
                    samples.len()
                );

                if rm.was_cancelled_since(cancel_generation) {
                    debug!("Transcription operation cancelled after recording stop");
                    tm.cancel_stream();
                    utils::hide_recording_overlay(&ah);
                    set_tray_state(&ah, TrayIconState::Idle);
                    return;
                }

                if samples.is_empty() {
                    debug!("Recording produced no audio samples; skipping persistence");
                    // Tear down any streaming worker so its channel doesn't leak
                    // and block the next start_stream.
                    tm.cancel_stream();
                    finish_overlay(&ah, sound_lost);
                    set_tray_state(&ah, TrayIconState::Idle);
                    emit_transcription_complete(&ah, empty_outcome(input_silent), 0, stop_time);
                } else {
                    // Save WAV concurrently with transcription (a command is
                    // never kept)
                    let sample_count = samples.len();
                    let file_name = format!("handy-{}.wav", chrono::Utc::now().timestamp());
                    let wav_path = hm.recordings_dir().join(&file_name);
                    let wav_path_for_verify = wav_path.clone();
                    let wav_handle = (!command).then(|| {
                        let samples_for_wav = samples.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            crate::audio_toolkit::save_wav_file(&wav_path, &samples_for_wav)
                        })
                    });

                    // Transcribe concurrently with WAV save: the live decode's
                    // result when it has one (all audio was already fed to it),
                    // otherwise a batch run of the samples. A cancel is surfaced
                    // as an error, so it never starts a batch run.
                    let transcription_time = Instant::now();
                    // Cleanup could reshape a command too.
                    let transcription_result =
                        tm.transcribe_recording(samples, word_for_word || command, &box_names);
                    let asr_ms = transcription_time.elapsed().as_millis();

                    // Await WAV save and verify
                    let saved = match wav_handle {
                        Some(handle) => Some(handle.await),
                        None => None,
                    };
                    let wav_saved = match saved {
                        None => false,
                        Some(Ok(Ok(()))) => {
                            match crate::audio_toolkit::verify_wav_file(
                                &wav_path_for_verify,
                                sample_count,
                            ) {
                                Ok(()) => true,
                                Err(e) => {
                                    error!("WAV verification failed: {}", e);
                                    false
                                }
                            }
                        }
                        Some(Ok(Err(e))) => {
                            error!("Failed to save WAV file: {}", e);
                            false
                        }
                        Some(Err(e)) => {
                            error!("WAV save task panicked: {}", e);
                            false
                        }
                    };

                    if rm.was_cancelled_since(cancel_generation) {
                        debug!("Transcription operation cancelled before output handling");
                        utils::hide_recording_overlay(&ah);
                        set_tray_state(&ah, TrayIconState::Idle);
                        return;
                    }

                    match transcription_result {
                        Ok(FinalText {
                            text: transcription,
                            uncorrected,
                        }) => {
                            debug!(
                                "Transcription completed in {:?}: '{}'",
                                transcription_time.elapsed(),
                                utils::redact_text(&transcription)
                            );

                            if command {
                                let outcome = finish_command(&ah, transcription).await;
                                emit_transcription_complete(&ah, outcome, sample_count, stop_time);
                                return;
                            }
                            if voice_edit {
                                // An instruction, not a dictation: kept out of History.
                                let _ = std::fs::remove_file(hm.recordings_dir().join(&file_name));
                                let outcome =
                                    finish_voice_edit(&ah, &transcription, selection, || {
                                        rm.was_cancelled_since(cancel_generation)
                                    })
                                    .await;
                                emit_transcription_complete(&ah, outcome, sample_count, stop_time);
                                return;
                            }
                            let (transcription, uncorrected, send) = if spoken_send {
                                take_spoken_send(transcription, uncorrected)
                            } else {
                                (transcription, uncorrected, false)
                            };
                            if send && transcription.is_empty() {
                                // Only a command, so kept out of History too.
                                let _ = std::fs::remove_file(hm.recordings_dir().join(&file_name));
                                let outcome = press_send(&ah, start_window).await;
                                utils::hide_recording_overlay(&ah);
                                set_tray_state(&ah, TrayIconState::Idle);
                                emit_transcription_complete(&ah, outcome, sample_count, stop_time);
                                return;
                            }
                            if post_process {
                                if use_streaming_overlay {
                                    tm.emit_stream_working(StreamWorkKind::Polishing);
                                } else {
                                    show_processing_overlay(&ah);
                                }
                            }
                            let conversion_time = Instant::now();
                            let Some(processed_result) = complete_unless_cancelled(
                                async {
                                    if word_for_word {
                                        return Ok(ProcessedTranscription {
                                            final_text: transcription.clone(),
                                            post_processed_text: None,
                                            post_process_prompt: None,
                                        });
                                    }
                                    process_transcription_output(
                                        &ah,
                                        &transcription,
                                        post_process,
                                        !to_note,
                                    )
                                    .await
                                },
                                || rm.was_cancelled_since(cancel_generation),
                            )
                            .await
                            else {
                                debug!("Transcription operation cancelled during output handling");
                                utils::hide_recording_overlay(&ah);
                                set_tray_state(&ah, TrayIconState::Idle);
                                return;
                            };
                            let mut processed = match processed_result {
                                Ok(processed) => processed,
                                Err(err) => {
                                    // Preserve the recording and raw recognition only for
                                    // explicit recovery; never silently deliver wrong script.
                                    if wav_saved {
                                        let _ = hm.save_entry(
                                            file_name,
                                            transcription,
                                            uncorrected,
                                            post_process,
                                            None,
                                            None,
                                            app_name.clone(),
                                        );
                                    }
                                    error!("Output conversion failed: {}", err);
                                    let _ = ah.emit("transcription-error", err);
                                    utils::show_notice_overlay(
                                        &ah,
                                        OverlayNotice::TranscriptionFailed,
                                    );
                                    set_tray_state(&ah, TrayIconState::Idle);
                                    emit_transcription_complete(
                                        &ah,
                                        TranscriptionOutcome::Failed,
                                        sample_count,
                                        stop_time,
                                    );
                                    return;
                                }
                            };
                            let output_ms = conversion_time.elapsed().as_millis();

                            if rm.was_cancelled_since(cancel_generation) {
                                debug!("Transcription operation cancelled before paste");
                                utils::hide_recording_overlay(&ah);
                                set_tray_state(&ah, TrayIconState::Idle);
                                return;
                            }

                            apply_app_style(&get_settings(&ah), app_kind, &mut processed);

                            // The note also keeps the text as it was before any cleanup,
                            // including Spoken Corrections.
                            let raw_text = to_note.then(|| {
                                uncorrected.clone().unwrap_or_else(|| transcription.clone())
                            });

                            // A moment without any words is not worth a place in
                            // History; a longer one stays, to try again from there.
                            let nothing_said =
                                transcription.is_empty() && sample_count < SHORT_RECORDING;
                            let mut entry_id = None;
                            if nothing_said {
                                let _ = std::fs::remove_file(hm.recordings_dir().join(&file_name));
                            } else if wav_saved {
                                match hm.save_entry(
                                    file_name,
                                    transcription,
                                    uncorrected,
                                    post_process,
                                    processed.post_processed_text.clone(),
                                    processed.post_process_prompt.clone(),
                                    app_name.clone(),
                                ) {
                                    Ok(entry) => entry_id = Some(entry.id),
                                    Err(err) => error!("Failed to save history entry: {}", err),
                                }
                            }

                            if processed.final_text.is_empty() {
                                finish_overlay(&ah, sound_lost);
                                set_tray_state(&ah, TrayIconState::Idle);
                                emit_transcription_complete(
                                    &ah,
                                    empty_outcome(input_silent),
                                    sample_count,
                                    stop_time,
                                );
                            } else if let Some(raw_text) = raw_text {
                                let outcome =
                                    deliver_to_note(&ah, note_id, &raw_text, &processed.final_text);
                                if outcome == TranscriptionOutcome::Failed {
                                    utils::show_notice_overlay(&ah, OverlayNotice::NoteFailed);
                                } else if binding_id == QUICK_NOTE_BINDING {
                                    // Nothing was pasted, so say where it went.
                                    utils::show_notice_overlay(&ah, OverlayNotice::NoteAdded);
                                } else {
                                    finish_overlay(&ah, sound_lost);
                                }
                                set_tray_state(&ah, TrayIconState::Idle);
                                emit_transcription_complete(&ah, outcome, sample_count, stop_time);
                            } else {
                                let ah_clone = ah.clone();
                                let paste_time = Instant::now();
                                let final_text = processed.final_text;
                                let rm_for_paste = Arc::clone(&rm);
                                let hm_for_paste = Arc::clone(&hm);
                                // Taken before the paste thread exists, and so
                                // before the next session can start.
                                let session = RECORDING_SESSION.load(Ordering::SeqCst);
                                // Off the main thread: paste sleeps between steps, and a
                                // paste into Handy's own windows needs the main thread free.
                                std::thread::Builder::new()
                                    .name("paste".into())
                                    .spawn(move || {
                                        if rm_for_paste.was_cancelled_since(cancel_generation) {
                                            debug!(
                                                "Transcription operation cancelled before paste"
                                            );
                                            utils::hide_recording_overlay(&ah_clone);
                                            set_tray_state(&ah_clone, TrayIconState::Idle);
                                            return;
                                        }

                                        let paste_settings = get_settings(&ah_clone);
                                        let review = crate::review::wanted(&paste_settings);
                                        // The card takes the keyboard, so the paste
                                        // needs to know which window had it.
                                        let target = if review {
                                            start_window.or_else(TargetWindow::front)
                                        } else {
                                            start_window
                                        };
                                        let final_text = if review {
                                            set_tray_state(&ah_clone, TrayIconState::Idle);
                                            use crate::review::Answer;
                                            let answer = crate::review::ask(
                                                &ah_clone,
                                                &final_text,
                                                target,
                                            );
                                            if let Answer::Paste(text)
                                            | Answer::Unanswered(Some(text)) = &answer
                                            {
                                                if text != final_text.trim() {
                                                    keep_checked_text(
                                                        &hm_for_paste,
                                                        entry_id,
                                                        text,
                                                    );
                                                }
                                            }
                                            let Answer::Paste(checked) = answer else {
                                                debug!("The checked dictation is not pasted");
                                                if crate::overlay::is_reviewing() {
                                                    utils::hide_recording_overlay(&ah_clone);
                                                }
                                                emit_transcription_complete(
                                                    &ah_clone,
                                                    TranscriptionOutcome::Empty,
                                                    sample_count,
                                                    stop_time,
                                                );
                                                return;
                                            };
                                            checked
                                        } else {
                                            final_text
                                        };

                                        // Kept to copy if the paste fails.
                                        let paste_text = final_text.clone();
                                        let in_place =
                                            target.is_none_or(TargetWindow::bring_front);
                                        // Only the paste fits the cursor; History and a
                                        // copy keep the text as its own sentence.
                                        // "Sorry, quarter to 3." changes the
                                        // dictation just pasted.
                                        let corrected = if in_place && !word_for_word {
                                            crate::correct_last::correct(
                                                &paste_settings,
                                                &final_text,
                                            )
                                        } else {
                                            None
                                        };
                                        let changed_last = corrected.is_some();
                                        let final_text = corrected.unwrap_or_else(|| {
                                            crate::cursor_text::fit_for_paste(
                                                &paste_settings,
                                                final_text,
                                            )
                                        });
                                        let pasted = final_text.clone();
                                        let paste_result = if in_place && final_text.is_empty() {
                                            wait_for_modifier_release();
                                            utils::delete_selection(&ah_clone)
                                        } else if in_place {
                                            utils::paste_and_submit(
                                                final_text,
                                                ah_clone.clone(),
                                                send,
                                            )
                                        } else {
                                            Err("The window the dictation started in is gone"
                                                .to_string())
                                        };
                                        let outcome =
                                            match paste_result {
                                                Ok(()) => {
                                                    debug!(
                                                        "Text pasted successfully in {:?}",
                                                        paste_time.elapsed()
                                                    );
                                                    // Reading the card is not latency.
                                                    if !review {
                                                        info!(
                                                            "dictation_latency capture_ms={} asr_ms={} output_ms={} paste_ms={} stop_to_paste_ms={}",
                                                            capture_ms, asr_ms, output_ms,
                                                            paste_time.elapsed().as_millis(), stop_time.elapsed().as_millis()
                                                        );
                                                    }
                                                    crate::correct_last::remember(
                                                        &paste_settings,
                                                        &pasted,
                                                    );
                                                    crate::learn_fixes::after_paste(
                                                        &ah_clone,
                                                        &paste_settings,
                                                        pasted,
                                                    );
                                                    TranscriptionOutcome::Typed
                                                }
                                                Err(e) => {
                                                    error!("Failed to paste transcription: {}", e);
                                                    TranscriptionOutcome::Failed
                                                }
                                            };
                                        // A new session may have started while
                                        // this paste ran; the UI is now its.
                                        if RECORDING_SESSION.load(Ordering::SeqCst) == session {
                                            if outcome == TranscriptionOutcome::Failed {
                                                report_paste_failure(&ah_clone, &paste_text);
                                            } else if changed_last && !sound_lost {
                                                utils::show_notice_overlay(
                                                    &ah_clone,
                                                    OverlayNotice::LastChanged,
                                                );
                                            } else {
                                                finish_overlay(&ah_clone, sound_lost);
                                            }
                                            set_tray_state(&ah_clone, TrayIconState::Idle);
                                        } else if outcome == TranscriptionOutcome::Failed {
                                            copy_after_failed_paste(&ah_clone, &paste_text);
                                        }
                                        emit_transcription_complete(
                                            &ah_clone,
                                            outcome,
                                            sample_count,
                                            stop_time,
                                        );
                                    })
                                    .map(|_| ())
                                    .unwrap_or_else(|e| {
                                        error!("Failed to start the paste thread: {:?}", e);
                                        utils::hide_recording_overlay(&ah);
                                        set_tray_state(&ah, TrayIconState::Idle);
                                        emit_transcription_complete(
                                            &ah,
                                            TranscriptionOutcome::Failed,
                                            sample_count,
                                            stop_time,
                                        );
                                    });
                            }
                        }
                        Err(err) => {
                            if rm.was_cancelled_since(cancel_generation) {
                                debug!(
                                    "Transcription operation cancelled after transcription error"
                                );
                                utils::hide_recording_overlay(&ah);
                                set_tray_state(&ah, TrayIconState::Idle);
                                return;
                            }

                            error!("Transcription failed: {}", err);
                            // Surface the failure to the UI (toast). The full
                            // message is also in voice-workspace.log via the line above.
                            let _ = ah.emit("transcription-error", err.to_string());
                            // Save entry with empty text so user can retry
                            if voice_edit {
                                let _ = std::fs::remove_file(hm.recordings_dir().join(&file_name));
                            } else if wav_saved {
                                if let Err(save_err) = hm.save_entry(
                                    file_name,
                                    String::new(),
                                    None,
                                    post_process,
                                    None,
                                    None,
                                    app_name.clone(),
                                ) {
                                    error!("Failed to save failed history entry: {}", save_err);
                                }
                            }
                            utils::show_notice_overlay(&ah, OverlayNotice::TranscriptionFailed);
                            set_tray_state(&ah, TrayIconState::Idle);
                            emit_transcription_complete(
                                &ah,
                                TranscriptionOutcome::Failed,
                                sample_count,
                                stop_time,
                            );
                        }
                    }
                }
            } else {
                debug!("No samples retrieved from recording stop");
                // Tear down any streaming worker so its channel doesn't leak.
                tm.cancel_stream();
                utils::hide_recording_overlay(&ah);
                set_tray_state(&ah, TrayIconState::Idle);
                if !rm.was_cancelled_since(cancel_generation) {
                    emit_transcription_complete(&ah, TranscriptionOutcome::Empty, 0, stop_time);
                }
            }
        });

        debug!(
            "TranscribeAction::stop completed in {:?}",
            stop_time.elapsed()
        );
    }
}

/// History keeps the text as it was changed on the card, and what was heard
/// beside it.
fn keep_checked_text(hm: &HistoryManager, entry_id: Option<i64>, text: &str) {
    if let Some(Err(e)) = entry_id.map(|id| hm.edit_entry_text(id, text)) {
        error!("Failed to keep the changed text in History: {}", e);
    }
}

/// Takes a closing "Send it." off a dictation; the bool says there was one. The
/// text as heard is kept beside it in History, as a spoken correction's is.
fn take_spoken_send(
    transcription: String,
    uncorrected: Option<String>,
) -> (String, Option<String>, bool) {
    let (rest, send) = crate::spoken_send::split(&transcription);
    if !send {
        return (transcription, uncorrected, false);
    }
    let rest = rest.to_string();
    (rest, uncorrected.or(Some(transcription)), true)
}

/// "Send it" on its own: only the key, in the window the dictation goes to.
async fn press_send(app: &AppHandle, window: Option<TargetWindow>) -> TranscriptionOutcome {
    let app = app.clone();
    let pressed = tauri::async_runtime::spawn_blocking(move || {
        wait_for_modifier_release();
        if window.is_some_and(|window| !window.bring_front()) {
            return Err("The window the dictation started in is gone".to_string());
        }
        utils::press_submit_key(&app)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|pressed| pressed);
    match pressed {
        Ok(()) => TranscriptionOutcome::Typed,
        Err(error) => {
            warn!("Could not send: {error}");
            TranscriptionOutcome::Failed
        }
    }
}

/// Does the spoken command and shows how it went. Speech that says nothing just
/// ends.
async fn finish_command(ah: &AppHandle, heard: String) -> TranscriptionOutcome {
    if is_blank_transcription(&heard) {
        utils::hide_recording_overlay(ah);
        set_tray_state(ah, TrayIconState::Idle);
        return TranscriptionOutcome::Empty;
    }
    let app = ah.clone();
    let done =
        tauri::async_runtime::spawn_blocking(move || crate::command_runner::hear(&app, &heard))
            .await;
    set_tray_state(ah, TrayIconState::Idle);
    if let Err(error) = done {
        error!("The spoken command stopped: {error}");
        utils::hide_recording_overlay(ah);
        return TranscriptionOutcome::Failed;
    }
    TranscriptionOutcome::Command
}

/// Ends the voice edit: copies the selection the task started copying, asks
/// the edit model and shows the preview, or says why not.
async fn finish_voice_edit(
    ah: &AppHandle,
    instruction: &str,
    selection: Option<
        tauri::async_runtime::JoinHandle<
            Result<(Option<String>, crate::voice_edit::Target), String>,
        >,
    >,
    is_cancelled: impl Fn() -> bool,
) -> TranscriptionOutcome {
    use crate::voice_edit::EditError;
    let notice = |notice: OverlayNotice| {
        utils::show_notice_overlay(ah, notice);
        set_tray_state(ah, TrayIconState::Idle);
    };
    let copied = match selection {
        Some(task) => task
            .await
            .map_err(|e| e.to_string())
            .and_then(|copied| copied),
        None => Ok((None, None)),
    };
    // A saved edit's name stands for its instruction.
    let saved_edits = get_settings(ah).saved_edits;
    let said = instruction.trim();
    let instruction = crate::voice_write::saved_edit(said, &saved_edits)
        .map_or(said, |saved| saved.instruction.as_str());
    let (selection, target) = match copied {
        Ok((Some(selection), target)) if !selection.trim().is_empty() => (selection, target),
        // Nothing to edit, but the words ask for new text.
        Ok((_, target)) if crate::voice_write::asks_for_new_text(instruction) => {
            (String::new(), target)
        }
        Ok(_) => {
            notice(OverlayNotice::NothingSelected);
            return TranscriptionOutcome::Empty;
        }
        Err(error) => {
            error!("The voice edit could not copy the selection: {error}");
            notice(OverlayNotice::EditFailed);
            return TranscriptionOutcome::Failed;
        }
    };
    if is_blank_transcription(instruction) {
        utils::hide_recording_overlay(ah);
        set_tray_state(ah, TrayIconState::Idle);
        return TranscriptionOutcome::Empty;
    }
    show_processing_overlay(ah);
    let edited = if selection.is_empty() {
        crate::voice_edit::write(ah, instruction).await
    } else {
        crate::voice_edit::edit(ah, &selection, instruction).await
    };
    if is_cancelled() {
        utils::hide_recording_overlay(ah);
        set_tray_state(ah, TrayIconState::Idle);
        return TranscriptionOutcome::Empty;
    }
    match edited {
        Ok(after) => {
            set_tray_state(ah, TrayIconState::Idle);
            let checks = if selection.is_empty() {
                crate::voice_edit::check_new_text(instruction, &after)
            } else {
                crate::edit_check::check(&selection, instruction, &after)
            };
            crate::voice_edit::show_preview(ah, target, said.to_string(), selection, after, checks);
            TranscriptionOutcome::Typed
        }
        Err(error) => {
            warn!("Voice edit: {error}");
            notice(match error {
                EditError::NotInstalled => OverlayNotice::EditUnavailable,
                EditError::TooLong => OverlayNotice::SelectionTooLong,
                EditError::Unavailable(_) | EditError::Refused(_) => OverlayNotice::EditFailed,
            });
            TranscriptionOutcome::Failed
        }
    }
}

/// Enter or Esc while the voice edit's preview shows.
struct VoiceEditKey {
    accept: bool,
}

impl ShortcutAction for VoiceEditKey {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        if self.accept {
            crate::voice_edit::accept(app);
        } else {
            crate::voice_edit::reject(app);
        }
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

/// A number key or Esc while a spoken command's list shows.
struct CommandChoiceKey;

impl ShortcutAction for CommandChoiceKey {
    fn start(&self, app: &AppHandle, binding_id: &str, _shortcut_str: &str) {
        crate::command_runner::choice_key(app, binding_id);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

/// "Ask About the Screen": starts a question, or ends the one being spoken.
struct AskScreenAction;

impl ShortcutAction for AskScreenAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        crate::screen_ask::shortcut(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

/// "Step-by-Step Helper": starts it, ends what is being said, or stops it.
struct StepHelperAction;

impl ShortcutAction for StepHelperAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        crate::step_helper::shortcut(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

/// Escape while a question about the screen or the helper's card shows.
struct CloseScreenAskAction;

impl ShortcutAction for CloseScreenAskAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        crate::screen_ask::close(app);
        crate::step_helper::escape(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

// Cancel Action
struct CancelAction;

impl ShortcutAction for CancelAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        utils::cancel_current_operation(app);
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        // Nothing to do on stop for cancel
    }
}

// Test Action
/// Puts text the app could not paste on the clipboard, so Ctrl+V still works.
fn copy_after_failed_paste(app: &AppHandle, text: &str) -> bool {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    match app.clipboard().write_text(text) {
        Ok(()) => true,
        Err(e) => {
            error!("Failed to copy the unpasted text to the clipboard: {}", e);
            false
        }
    }
}

/// Tells the user a paste failed where they are looking: the overlay shows a
/// short notice and the text goes to the clipboard. The main window, usually
/// hidden, still gets the event for its toast.
pub(crate) fn report_paste_failure(app: &AppHandle, text: &str) {
    if copy_after_failed_paste(app, text) {
        let notice = if crate::target_window::front_blocks_input() {
            OverlayNotice::AdminWindow
        } else {
            OverlayNotice::PasteFailed
        };
        utils::show_notice_overlay(app, notice);
    } else {
        utils::hide_recording_overlay(app);
    }
    let _ = app.emit("paste-error", ());
}

/// Waits (briefly) until the shortcut's modifier keys are up, so the paste
/// keystroke is not read as Ctrl+Alt+Shift+V by the focused app.
#[cfg(target_os = "windows")]
fn wait_for_modifier_release() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    let deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < deadline {
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            // The high bit (a negative value) means the key is down now.
            .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0);
        if !held {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    warn!("Modifier keys still held; pasting anyway");
}

#[cfg(not(target_os = "windows"))]
fn wait_for_modifier_release() {
    std::thread::sleep(Duration::from_millis(150));
}

/// Pastes the most recent dictation again. Runs on a worker thread.
pub fn paste_last_dictation(app: &AppHandle) {
    let Some(text) = utils::last_dictation_text(app) else {
        return;
    };
    wait_for_modifier_release();
    if let Err(e) = utils::paste(text.clone(), app.clone()) {
        error!("Failed to paste the last dictation: {}", e);
        report_paste_failure(app, &text);
    }
}

/// "Paste Last Dictation" shortcut: pastes on release, once the keys are up.
struct PasteLastAction;

impl ShortcutAction for PasteLastAction {
    fn start(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}

    fn stop(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        let app = app.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("paste-last".into())
            .spawn(move || paste_last_dictation(&app))
        {
            error!("Failed to start the paste-last thread: {:?}", e);
        }
    }
}

/// "Add to Custom Words" shortcut: copies on release, once the keys are up.
struct AddWordAction;

impl ShortcutAction for AddWordAction {
    fn start(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}

    fn stop(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        let app = app.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("add-word".into())
            .spawn(move || {
                wait_for_modifier_release();
                crate::add_word::add_selected_word(&app);
            })
        {
            error!("Failed to start the add-word thread: {:?}", e);
        }
    }
}

/// "Save as Snippet" shortcut: copies on release, once the keys are up.
struct AddSnippetAction;

impl ShortcutAction for AddSnippetAction {
    fn start(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}

    fn stop(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        let app = app.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("add-snippet".into())
            .spawn(move || {
                wait_for_modifier_release();
                crate::add_snippet::open_selection_as_snippet(&app);
            })
        {
            error!("Failed to start the add-snippet thread: {:?}", e);
        }
    }
}

/// "Mark This Moment" shortcut: stars what was just said in the running
/// meeting.
pub const MARK_BINDING: &str = "mark_moment";

struct MarkMomentAction;

impl ShortcutAction for MarkMomentAction {
    fn start(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        let app = app.clone();
        // The database and the notice stay off the shortcut thread.
        if let Err(e) = std::thread::Builder::new()
            .name("mark-moment".into())
            .spawn(move || {
                use crate::meeting::runtime::{Marked, MeetingManager};
                let marked = app.state::<MeetingManager>().mark_latest();
                if let Err(e) = &marked {
                    error!("Failed to mark the moment: {e}");
                }
                let notice = match marked {
                    Ok(Marked::Yes) => OverlayNotice::MomentMarked,
                    _ => OverlayNotice::NothingToMark,
                };
                crate::overlay::show_side_notice(&app, notice);
            })
        {
            error!("Failed to start the mark-moment thread: {:?}", e);
        }
    }

    fn stop(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}
}

/// "Fix Highlighted Text" shortcut: the voice edit's model and preview, with
/// nothing to say.
pub const FIX_TEXT_BINDING: &str = "fix_text";

struct FixTextAction;

/// One fix at a time; a second press while the model answers does nothing.
static FIXING: AtomicBool = AtomicBool::new(false);

impl ShortcutAction for FixTextAction {
    fn start(&self, _app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {}

    fn stop(&self, app: &AppHandle, _binding_id: &str, _shortcut_str: &str) {
        // A dictation has the overlay and the keys until it is done.
        if crate::tray::dictation_in_progress(app) || FIXING.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        if let Err(e) = std::thread::Builder::new()
            .name("fix-text".into())
            .spawn(move || {
                wait_for_modifier_release();
                fix_highlighted_text(&app);
                FIXING.store(false, Ordering::SeqCst);
            })
        {
            FIXING.store(false, Ordering::SeqCst);
            error!("Failed to start the fix-text thread: {:?}", e);
        }
    }
}

/// Runs on a worker thread, once the shortcut's keys are up.
fn fix_highlighted_text(app: &AppHandle) {
    use crate::voice_edit::{EditError, Refusal};
    if !crate::voice_edit::ready(app) {
        utils::show_notice_overlay(app, OverlayNotice::EditUnavailable);
        return;
    }
    let target = crate::app_style::foreground_app();
    let selection = match crate::clipboard::copy_selection(app) {
        Ok(Some(selection)) if !selection.trim().is_empty() => selection,
        Ok(_) => {
            utils::show_notice_overlay(app, OverlayNotice::NothingSelected);
            return;
        }
        Err(error) => {
            error!("Could not copy the highlighted text: {error}");
            utils::show_notice_overlay(app, OverlayNotice::EditFailed);
            return;
        }
    };
    show_processing_overlay(app);
    let fixed = tauri::async_runtime::block_on(crate::voice_edit::proofread(app, &selection));
    // A dictation started meanwhile; the overlay and Esc are its now.
    if crate::tray::dictation_in_progress(app) {
        return;
    }
    match fixed {
        Ok(after) => {
            let checks = crate::edit_check::check(&selection, "", &after);
            crate::voice_edit::show_preview(app, target, String::new(), selection, after, checks);
        }
        Err(error) => {
            info!("Fix highlighted text: {error}");
            utils::show_notice_overlay(
                app,
                match error {
                    EditError::NotInstalled => OverlayNotice::EditUnavailable,
                    EditError::TooLong => OverlayNotice::SelectionTooLong,
                    EditError::Refused(Refusal::Unchanged) => OverlayNotice::NothingToFix,
                    EditError::Unavailable(_) | EditError::Refused(_) => OverlayNotice::EditFailed,
                },
            );
        }
    }
}

struct TestAction;

impl ShortcutAction for TestAction {
    fn start(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Started - {} (App: {})", // Changed "Pressed" to "Started" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }

    fn stop(&self, app: &AppHandle, binding_id: &str, shortcut_str: &str) {
        log::info!(
            "Shortcut ID '{}': Stopped - {} (App: {})", // Changed "Released" to "Stopped" for consistency
            binding_id,
            shortcut_str,
            app.package_info().name
        );
    }
}

// Static Action Map
pub static ACTION_MAP: Lazy<HashMap<String, Arc<dyn ShortcutAction>>> = Lazy::new(|| {
    let mut map = HashMap::new();
    map.insert(
        "transcribe".to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::Dictation,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "transcribe_with_post_process".to_string(),
        Arc::new(TranscribeAction {
            post_process: true,
            purpose: Purpose::Dictation,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        NOTE_BINDING.to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::Note,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        QUICK_NOTE_BINDING.to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::Note,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        VOICE_EDIT_BINDING.to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::VoiceEdit,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::voice_command::BINDING.to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::Command,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        WORD_FOR_WORD_BINDING.to_string(),
        Arc::new(TranscribeAction {
            post_process: false,
            purpose: Purpose::WordForWord,
        }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::voice_edit::ACCEPT_BINDING.to_string(),
        Arc::new(VoiceEditKey { accept: true }) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::voice_edit::REJECT_BINDING.to_string(),
        Arc::new(VoiceEditKey { accept: false }) as Arc<dyn ShortcutAction>,
    );
    for (id, _) in crate::command_runner::CHOICE_KEYS {
        map.insert(
            id.to_string(),
            Arc::new(CommandChoiceKey) as Arc<dyn ShortcutAction>,
        );
    }
    map.insert(
        crate::screen_ask::BINDING.to_string(),
        Arc::new(AskScreenAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::step_helper::BINDING.to_string(),
        Arc::new(StepHelperAction) as Arc<dyn ShortcutAction>,
    );
    for (id, _) in crate::screen_ask::CLOSE_KEYS {
        map.insert(
            id.to_string(),
            Arc::new(CloseScreenAskAction) as Arc<dyn ShortcutAction>,
        );
    }
    map.insert(
        "cancel".to_string(),
        Arc::new(CancelAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "paste_last".to_string(),
        Arc::new(PasteLastAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::add_word::BINDING.to_string(),
        Arc::new(AddWordAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        crate::add_snippet::BINDING.to_string(),
        Arc::new(AddSnippetAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        FIX_TEXT_BINDING.to_string(),
        Arc::new(FixTextAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        MARK_BINDING.to_string(),
        Arc::new(MarkMomentAction) as Arc<dyn ShortcutAction>,
    );
    map.insert(
        "test".to_string(),
        Arc::new(TestAction) as Arc<dyn ShortcutAction>,
    );
    map
});

#[cfg(test)]
mod tests {
    use super::{
        complete_unless_cancelled, is_blank_transcription, note_source, parse_note_source,
        should_use_streaming_overlay, strip_think_block, Purpose,
    };
    use crate::settings::OverlayStyle;
    use std::future;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn only_dictations_go_to_the_app_in_front() {
        assert!(Purpose::Dictation.goes_to_app());
        assert!(Purpose::WordForWord.goes_to_app());
        assert!(!Purpose::Note.goes_to_app());
        assert!(!Purpose::VoiceEdit.goes_to_app());
        assert!(!Purpose::Command.goes_to_app());
    }

    #[test]
    fn a_note_id_survives_the_trip_through_the_coordinator() {
        assert_eq!(parse_note_source(&note_source(42)), Some(42));
        for other in ["", "note:", "note:x", "ctrl+space", "SIGUSR2"] {
            assert_eq!(parse_note_source(other), None, "{other}");
        }
    }

    #[test]
    fn blank_transcription_is_detected() {
        assert!(is_blank_transcription(""));
        assert!(is_blank_transcription("   "));
        assert!(is_blank_transcription("\t\n  \r\n"));
    }

    #[test]
    fn non_blank_transcription_is_kept() {
        assert!(!is_blank_transcription("hello"));
        assert!(!is_blank_transcription("  hello  "));
    }

    #[test]
    fn completed_operation_returns_its_output() {
        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::ready("done"),
            || false,
        ));

        assert_eq!(result, Some("done"));
    }

    #[test]
    fn pending_operation_stops_after_cancellation() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_for_thread = Arc::clone(&cancelled);
        let cancel_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            cancelled_for_thread.store(true, Ordering::Release);
        });

        let result = tauri::async_runtime::block_on(complete_unless_cancelled(
            future::pending::<()>(),
            || cancelled.load(Ordering::Acquire),
        ));

        cancel_thread.join().unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn leading_think_block_is_stripped() {
        assert_eq!(
            strip_think_block("<think>pondering...</think>Cleaned text."),
            "Cleaned text."
        );
        assert_eq!(
            strip_think_block("  \n<think>multi\nline</think>\n  Cleaned text."),
            "Cleaned text."
        );
    }

    #[test]
    fn content_without_think_block_is_unchanged() {
        assert_eq!(strip_think_block("Cleaned text."), "Cleaned text.");
        assert_eq!(
            strip_think_block("Mentions <think> mid-sentence."),
            "Mentions <think> mid-sentence."
        );
        // Unclosed block: leave untouched rather than guess
        assert_eq!(
            strip_think_block("<think>never closed"),
            "<think>never closed"
        );
    }

    #[test]
    fn live_overlay_uses_streaming_states_only_for_streaming_models() {
        assert!(should_use_streaming_overlay(OverlayStyle::Live, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::Live, false));
        assert!(!should_use_streaming_overlay(OverlayStyle::Minimal, true));
        assert!(!should_use_streaming_overlay(OverlayStyle::None, true));
    }
}
