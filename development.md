# Development guide

How the code is organised and how to work on it. Adapted from the
development notes of Handy, the app this project started from; the workspace
`CLAUDE.md` chain still controls agent behaviour. Heavy builds and full test
suites run on GitHub Actions, not locally (see `windows-local-setup.md`).

## Development Commands

**Core Development:**

```bash
# Install dependencies
bun install

# Run in development mode
bun run tauri dev
# If cmake error on macOS:
CMAKE_POLICY_VERSION_MINIMUM=3.5 bun run tauri dev

# Build for production
bun run tauri build

# Frontend only development
bun run dev        # Start Vite dev server
bun run build      # Build frontend (TypeScript + Vite)
bun run preview    # Preview built frontend
```

**Linting and Formatting (run before committing):**

```bash
bun run lint              # ESLint for frontend
bun run lint:fix          # ESLint with auto-fix
bun run format            # Prettier + cargo fmt
bun run format:check      # Check formatting without changes
bun run format:frontend   # Prettier only
bun run format:backend    # cargo fmt only
```

**Model Setup (Required for Development):**

```bash
mkdir -p src-tauri/resources/models
curl -L -o src-tauri/resources/models/silero-vad-v6.2-F32.gguf https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/main/silero-vad-v6.2-F32.gguf
```

For detailed platform-specific build setup, see [BUILD.md](BUILD.md).

## Architecture Overview

Voice Workspace is a cross-platform desktop speech-to-text application built with Tauri 2.x (Rust backend + React/TypeScript frontend).

### Backend Structure (src-tauri/src/)

- `lib.rs` - Main entry point, Tauri setup, manager initialization
- `engine_supervisor/` - Runs transcribe.cpp in a supervised child process (the exe relaunched with `--transcribe-worker`)
- `managers/` - Core business logic:
  - `audio.rs` - Audio recording and device management
  - `model.rs` - Model downloading and management
  - `transcription.rs` - Speech-to-text pipeline; `transcription/` holds the live decoders (stream, long-form chunks, early phrases) and `policy.rs`, which picks between them
  - `history.rs` - Transcription history storage
  - `notes.rs` - Notes storage (`notes.db`, search, dictations, Markdown export)
  - `meeting_folders.rs` - Folders for meetings and the titles used before, in `notes.db`
  - `meeting_trash.rs` - Deleted meetings until they are restored or deleted for good
  - `meetings.rs` - Saved meetings in `notes.db`: transcript blocks, speaker names, search, crash recovery
- `meeting/` - Live meeting transcripts (the Meetings page is `src/components/meetings/`):
  `system_audio.rs` captures Windows system audio by WASAPI loopback and the meeting's own stream
  of the microphone chosen in Settings (cpal, matched by name) as 16 kHz mono, with level meters; `segmenter.rs` cuts each
  source into utterances with Silero VAD (provisional versions while speaking, a final one after
  a pause); `session.rs` queues them (stale provisional versions dropped) and turns transcripts
  into block changes; `blocks.rs` builds per-speaker blocks with versioned changes and the Copy
  text, dropping microphone utterances that `echo.rs` finds repeat system audio; `runtime.rs` runs one meeting (a capture thread per source, one transcriber behind
  dictation, blocks saved as they change and sent as `MeetingUpdate` events).
  `diarize.rs` is the lab's `--diarize-file` check (speaker turns from a Sortformer GGUF, offline
  and live, no text) and the live diarizer a meeting runs on system audio when
  `models/diarizer/<GGUF>` exists and its switch is on; `speaker_model.rs` downloads that model
  on a click (status, progress, cancel, remove); `speakers.rs` picks each final "Others" utterance's speaker
  from its turns and `blocks.rs` relabels it. `commands/meetings.rs` holds the start, pause, stop, history and rename commands
- `audio_toolkit/` - Audio and text processing:
  - `audio/` - Recording sink (VAD, levels, live streaming feed), output devices, WAV I/O
  - `vad/` - Voice Activity Detection (Silero VAD)
  - `chunking.rs` - Long-form decoding in chunks cut at pauses
  - Text stages. `managers/transcription.rs` runs word replacements and Custom Words, spoken
    marks, spoken corrections, filler removal, technical formatting, the final period, English
    punctuation, email layout, then inline snippets. `text.rs` holds the word, filler, period and
    snippet steps; `spoken_punctuation.rs` (spoken marks and layout), `spoken_emoji.rs`, `spoken_repair.rs` with
    `aligned_repair.rs` (spoken corrections),
    `technical_formatter.rs` (commands, flags, paths, emails, numbers; calls `numbered_list.rs`),
    `punctuation.rs` (question marks and clock times without a model) and `email_layout.rs`
    (greeting, body, sign-off) hold the rest
  - `cleanup_gate.rs` - The messy-text gate and number/time/name format guard around Local
    Cleanup (lab `cleanup_gate.py`); `local_cleanup.rs` calls them
  - `lang_id.rs`, `hinglish.rs` - Language identification and the dormant Hindi-script converter
- `cursor_text.rs` - Fits a paste to the text at the cursor (pure rules, the excluded apps);
  `cursor_text/reader.rs` reads that text through Windows UI Automation (Windows only)
- `box_names.rs` - Names in the text box in front, as Custom Words for one dictation
- `add_snippet.rs`, `add_word.rs` - Shortcuts that take the highlighted text into Snippets or
  Custom Words
- `correct_last.rs` - A new dictation that corrects or takes back the one just pasted; the reader
  highlights that text only when it stands right before the cursor
- `last_commands.rs` - The spoken commands for that text ("Scratch the last sentence", "Correct
  Maria to Priya"), as pure text rules
- `learn_fixes.rs` - Follows the box just pasted into and suggests names the user corrected in it
  as Custom Words (`dictionary/LearnFixes.tsx`); stricter rules than `history/learnFromEdit.ts`
- `local_cleanup.rs` - Local Cleanup: posts gated text to Spokenly Cleanup 1 on a loopback
  llama.cpp server's `/completion` and returns the guarded answer or nothing
- `local_cleanup_server.rs` - Runs the llama.cpp servers from `Data/local-cleanup/`'s llama.cpp
  (free port, random API key, a Windows job object, all stopped when the app quits): the cleanup
  model's, which falls back to one started by hand on `127.0.0.1:8189`, and the voice edit's
- `local_cleanup_install.rs` - The opt-in download of llama.cpp and the model into
  `Data/local-cleanup/` (pinned URLs, sizes and SHA-256; Windows `tar.exe` unpacks), with
  progress, cancel and remove
- `pinned_download.rs` - Fetches a file pinned to a URL, size and SHA-256 through a `.part` file,
  for the opt-in downloads
- `voice_write.rs` - Voice Edit's requests: whether they ask for new text, tidying what the model
  wrote, and saved edits said by name (`SavedEdits.tsx`)
- `screen_lock.rs` - Whether the screen is locked: ends a recording and keeps a paste on the
  clipboard
- `voice_command/` - Spoken commands (the `voice_command` binding, `Purpose::Command` in
  `actions.rs`; rules in [architecture.md](architecture.md#spoken-commands)): `parse.rs` turns heard words into
  one command or none, `run.rs` does it through the `Computer` trait (tests use a stand-in) and
  reports how it went, `volume.rs`, `media.rs` and `apps.rs` act through Windows, `names.rs`
  picks the app or file a spoken name means, `files.rs` lists files and decides which kinds may
  open (`OPENS`, an allowlist), `sites.rs` knows the websites, `songs.rs` the players,
  `wake.rs` tells whether a text starts with "Hey Bhoji", `reminders.rs` reads times, `lists.rs`
  changes a to-do list's text and `timers.rs` keeps the running timers and reminders. Nothing in there needs Tauri
- `command_runner.rs` - Runs those commands in the app: the real `Computer`, the wait for a started
  app's window, and the list to choose from (number keys registered only while it shows); the
  overlay's `command` and `command-choice` states show them
- `wake_listener.rs` - "Hey Bhoji": the open microphone while the setting is on, cut into utterances by the meeting
  `Segmenter`, and what it hands to `command_runner.rs`
- `near_voice.rs` - Two `Segmenter`s over one microphone: any voice, and one clearly louder than the room was; also used by
  `screen_ask::hear`, which listens for screen questions and the step-by-step helper
- `command_timers.rs` - Saves the timers and rings them from its own thread; the overlay's `time-up` and
  `reminder-up` states show one that ended when the notch is off, and `useTimers.ts` reads them for the notch, the bar and the Commands page
- `voice_edit.rs` - Selected-text voice edit (the `voice_edit` binding, a `TranscribeAction`
  mode in `actions.rs`): the prompt, the request to the edit server and checks on the answer,
  the preview (Enter/Esc registered only while it shows) and the opt-in download of Granite 4.0
  H Micro (pinned) into `Data/voice-edit/`; `clipboard::copy_selection` reads the selection and
  keeps the clipboard; the overlay's `voice-edit` state draws the card with `wordDiff.ts`
- `screen_question.rs` - Questions about a box on the screen: reads a picture ahead, answers from it, and the
  opt-in download of the vision model (pinned) into `Data/screen-questions/`. The lab runs it with `--ask-picture <PNG> --question <text>`. Its two servers are in `local_cleanup_server.rs`
- `screen_ask/` - The window for such a question: `mod.rs` runs the steps (box, spoken question, answer) and forgets
  everything at the end, `screen.rs` takes the picture and lets clicks through; the page is `src/screen-ask/`
- `step_helper/` - The step-by-step helper: `rules.rs` decides what is allowed and what is asked about first (the rules are in
  [architecture.md](architecture.md#the-step-by-step-helper)), `steps.rs` goes from step to step through the `Desk` trait
  (tests use a stand-in), `said.rs` reads requests that need no model (`windows.txt`: made-up windows and
  sentences for its test and the lab's), `ask.rs` asks the model and checks its answer (`question.txt`, written by `start("lines")` of the lab's `run_steps.py`), `window.rs` reads and uses the
  window through UI Automation, `hands.rs` notices the user's own input, and `mod.rs` holds the session and its window; the page is
  `src/step-helper/`, which borrows the screen question's card
- `local_model.rs` - A model in a folder of its own with its download, its server and when both leave memory; the two above use it
- `notch.rs` - The tab at the top of the screen (Windows): when it shows, its size and its clicks; the page is
  `src/notch/`. `overlay::page_window` makes this window and the two above
- `commands/` - Tauri command handlers for frontend communication
- `cli.rs` - CLI argument definitions (clap derive)
- `shortcut.rs` - Global keyboard shortcut handling
- `settings.rs` - Application settings management
- `overlay.rs` - Recording overlay window (platform-specific)
- `bar.rs` - The bar between dictations (Windows): when it shows, its sizes, clicks and menu; the
  page is `src/overlay/RestingBar.tsx`
- `review.rs` - _Check Before Pasting_: waits for the answer from the card (`src/overlay/ReviewCard.tsx`)
- `undo_cancel.rs` - Keeps a cancelled recording in memory while its notice offers Undo
- `signal_handle.rs` - `send_transcription_input()` reusable function
- `utils.rs` - Platform detection helpers

### Frontend Structure (src/)

- `App.tsx` - Main component with onboarding flow
- `components/` - React UI components:
  - `Navigation.tsx` - The sidebar, the Settings list and which page each one opens
  - `dictation/` - First page: the greeting and its figures (`Greeting.tsx`), the status panel
    (`Console.tsx`), then the dictations
  - `insights/` - Usage figures; `usage.ts` does the arithmetic
  - `settings/` - Settings UI
  - `notes/` - Notes page; `noteDraft.ts` is the autosave and merge logic, with `noteDraft.test.ts`
  - `meetings/` - Meetings page (start, live view, past meetings); `meetingTranscript.ts` applies
    the `meeting-update` block changes and builds the Copy text, with `meetingTranscript.test.ts`
  - `model-selector/` - Model management interface
  - `onboarding/` - First-run experience
  - `overlay/` - Recording overlay UI
  - `shared/`, `ui/`, `icons/`, `footer/` (the foot of the sidebar) - Shared components
- `hooks/useSettings.ts` - Settings state management hook
- `stores/settingsStore.ts` - Zustand store for settings
- `stores/noteDictationStore.ts` - The dictation into a note, followed while the Notes page is closed
- `bindings.ts` - Auto-generated Tauri type bindings (via tauri-specta)
- `overlay/` - Recording overlay window entry point; `screen-ask/`, `step-helper/` and `notch/` are windows of their own too
- `hooks/useModelDownload.ts` - The state of an optional model's download row
- `lib/types.ts` - Shared TypeScript type definitions
- `lib/settingsSearch.ts` - The settings the search box knows; a new setting needs a row here
- `lib/utils/undoToast.ts` - The message with an Undo; `stores/removeFromList.ts` uses it for lists kept in the settings
- `lib/utils/textSize.ts` - The window's text size, kept in this computer's web storage

### Key Architecture Patterns

**Manager Pattern:** Core functionality organized into managers (Audio, Model, Transcription) initialized at startup and managed via Tauri state.

**Command-Event Architecture:** Frontend → Backend via Tauri commands; Backend → Frontend via events.

**Pipeline Processing:** Audio → VAD → Whisper/Parakeet → Text output → Clipboard/Paste

**State Flow:** Zustand → Tauri Command → Rust State → Persistence (tauri-plugin-store)

### Technology Stack

**Core Libraries:**

- `transcribe-cpp` - Local speech recognition (Whisper, Parakeet, Moonshine, SenseVoice, etc.; GGML/GGUF) with GPU acceleration
- `handy-recorder` - Microphone capture: device selection, resampling to 16 kHz, failure detection
- `transcribe-cpp` (Silero VAD v6, CPU-only, in-process) / `earshot` - Voice Activity Detection
- `rdev` - Global keyboard shortcuts
- `rodio` - Audio playback for feedback sounds

### Application Flow

1. **Initialization:** App starts minimized to tray, loads settings, initializes managers
2. **Model Setup:** First run downloads the chosen model from Hugging Face
3. **Recording:** Global shortcut triggers audio recording with VAD filtering
4. **Processing:** Audio sent to the selected model (Parakeet by default) in the transcription worker process
5. **Output:** Text pasted to active application via system clipboard

### Settings System

Settings are stored using Tauri's store plugin with reactive updates:

- Keyboard shortcuts (configurable, supports push-to-talk)
- Audio devices (microphone/output selection)
- Model choice and recognition mode (streaming, full recording, early phrases)
- Audio feedback and translation options

### Single Instance Architecture

The app enforces single instance behavior — launching when already running brings the settings window to front rather than creating a new process. Remote control flags (`--toggle-transcription`, etc.) work by launching a second instance that sends args to the running instance via `tauri_plugin_single_instance`, then exits.

## User-facing text

The interface ships in English only, but every user-facing string still goes
through i18next (`src/i18n/locales/en/translation.json`), and ESLint rejects
hard-coded text in JSX. The tray menu strings are generated from the same file
by `src-tauri/build.rs`.

**Adding new text:**

1. Add key to `src/i18n/locales/en/translation.json`
2. Use in component: `const { t } = useTranslation(); t('key.path')`

## Code Style

**Rust:**

- Run `cargo fmt` and `cargo clippy` before committing
- Handle errors explicitly (avoid unwrap in production)
- Use descriptive names, add doc comments for public APIs

**TypeScript/React:**

- Strict TypeScript, avoid `any` types
- Functional components with hooks
- Tailwind CSS for styling
- Path aliases: `@/` → `./src/`

## CLI Parameters

Voice Workspace supports command-line parameters on all platforms for integration with scripts, window managers, and autostart configurations.

**Implementation:** `cli.rs` (definitions), `main.rs` (parsing), `lib.rs` (applying), `signal_handle.rs` (shared logic)

| Flag                     | Description                                                |
| ------------------------ | ---------------------------------------------------------- |
| `--toggle-transcription` | Toggle recording on/off on a running instance              |
| `--toggle-post-process`  | Toggle recording with post-processing on/off               |
| `--cancel`               | Cancel the current operation on a running instance         |
| `--start-hidden`         | Launch without showing the main window (tray icon visible) |
| `--no-tray`              | Launch without system tray (closing window quits the app)  |
| `--debug`                | Enable debug mode with verbose (Trace) logging             |

**Key design decisions:**

- CLI flags are runtime-only overrides — they do NOT modify persisted settings
- `send_transcription_input()` in `signal_handle.rs` is shared between signal handlers and CLI

## Platform Notes

- **macOS**: Metal acceleration, accessibility permissions required for keyboard shortcuts
- **Windows**: Vulkan acceleration on x64 (the ARM64 build is CPU-only). Implicit Vulkan layers (overlays, capture hooks) are disabled for the Voice Workspace process via `VK_LOADER_LAYERS_DISABLE=~implicit~` set in `main.rs`; opt out with `HANDY_KEEP_VULKAN_IMPLICIT_LAYERS=1` or by setting `VK_LOADER_LAYERS_DISABLE` yourself
- **Linux**: OpenBLAS + Vulkan, limited Wayland support, overlay uses GTK layer shell (disable with `HANDY_NO_GTK_LAYER_SHELL=1`)

## Troubleshooting

See [docs/troubleshooting.md](docs/troubleshooting.md).

## Libraries still maintained by Handy's authors

These are ordinary versioned dependencies, not a link to Handy's app code.
Nothing updates them automatically; change a pin only on purpose.

- `transcribe-cpp` (crates.io) and the `handy-computer/*` Hugging Face model
  repositories: the speech engine and the GGUF model files.
- `handy-recorder` (crates.io, 0.1.2 at least: earlier versions lose sound on a busy Windows computer): microphone capture.
- Git pins in `src-tauri/Cargo.toml`: `cjpais/hf-hub` (cancellable
  downloads) and a `cjpais/tao` patch for a tray fix not yet released in tao.
- The model catalog code in `src/lib/model-catalog/` is vendored (copied in)
  from `@handy-computer/models` 0.2.2 and now edited here.
