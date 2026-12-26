# Voice Workspace

A private, offline desktop dictation app. Hold a shortcut, speak, let go, and
the text is pasted where your cursor is. Speech is recognized on your own
computer; nothing is uploaded.

This is Akshat's Voice Workspace app: dictation, personal notes and bot-free
live meeting transcripts in one app. It started from
[Handy](https://github.com/cjpais/Handy) by CJ Pais (MIT License) and is now
maintained on its own, with its own name, icons and release process. It no
longer tracks Handy's code or downloads anything from Handy's servers.

## What it does

- **Push-to-talk dictation** into any app, with Escape to cancel.
- **Local speech recognition** through
  [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) and ggml.
  The main model is Parakeet Unified EN 0.6B; Whisper and other models can be
  downloaded from Hugging Face inside the app.
- **Full-recording mode** recognizes the whole recording after release, which
  keeps technical words and punctuation more accurate than live streaming.
- **Fast first dictation after idle:** pressing the shortcut after 15 s
  without dictation warms the model while you speak.
- **Early phrase recognition** (opt-in, `early_chunk_recognition`): in a long
  dictation, each finished phrase is recognized at a pause while you are still
  holding the key, so release only has the last phrase left to process.
- **Custom words** and **word replacements** for names and technical terms, a
  local history with search, copy and re-transcribe, a shortcut that pastes
  the last dictation again, and one that dictates into a "Quick notes" note.
- Optional AI cleanup through a provider you configure, and an experimental
  Local Cleanup that sends messy dictation to a local llama.cpp server the
  app runs from files it downloads only when you ask; both off by default.
- An experimental **voice edit**: select text, press the shortcut and say what
  to change; a local model rewrites it and a card shows the change before it
  replaces the selection. With nothing selected it writes new text instead, and
  instructions you use often can be saved and said by name. A second shortcut
  only fixes spelling and grammar.
- **Spoken commands** (Windows): a separate shortcut that does what you say
  instead of typing it, such as "open Excel", "switch to Chrome",
  "find my resume", "volume 30", "next song", "set a timer for 10 minutes", "remind me to call Dad at 5", "add milk to my
  shopping list", "play Believer on YouTube" or "go to YouTube". It has no keys until you pick them. You can also
  let it listen for "Hey Bhoji" (off by default).
- **Questions about the screen** (Windows, optional download): draw a box, ask aloud, and a model on this computer
  answers beside it. The picture is never saved.
- **Help in a window** (Windows, optional download): say what to fill in or change in the window in front, and a model on
  this computer does it one visible step at a time. It asks before it saves, sends or deletes, and any key or mouse move stops it.
- **Music and timers on top** (Windows): a small tab at the top of the screen while something plays or a timer runs.
- **Notes** with tags and search, and **meetings** transcribed live from your
  microphone ("You") and what the computer plays ("Others"), started by hand
  with no bot joining the call. An optional speaker model, downloaded only when
  you ask, tells the voices in "Others" apart as Speaker 1, Speaker 2 and so on.
  Finished meetings are listed by day and can be searched, corrected, sorted into folders (one
  at a time, several together, or by a title used before) and exported as Markdown or subtitles.
  A deleted one can be taken back from the trash.
- **One search** (Ctrl+K) over dictations, meetings, notes and settings.

The interface is English only. There is no self-updater: About → Check for updates
only opens the release page, and new versions are
built on GitHub Actions and installed by hand.

## Platforms

Windows is the tested platform, on two laptops: x64 with an NVIDIA GPU
(Vulkan) and Snapdragon X ARM64 (CPU). The macOS and Linux code is kept from
Handy but neither is a target: CI compiles and unit-tests the app on Linux,
nothing is packaged or run there, and a manual CI workflow builds an unsigned
macOS app that has not been run on a Mac.

## Build and run

- **Windows (either laptop):** each
  [GitHub Release](https://github.com/akshatksingh18/voice-workspace-desktop/releases)
  has `voice-workspace-windows-arm64.zip` (Snapdragon) and
  `voice-workspace-windows-x64.zip` (Intel/AMD, NVIDIA through Vulkan), each a
  ready-to-run app folder, plus `SHA256SUMS.txt`. Voice Workspace's
  `scripts/install-desktop.ps1` picks the right one, checks it and installs it
  with a rollback copy. A new release is made by bumping the version and
  running `release.yml`; `windows-arm64-build.yml` and `windows-x64-build.yml`
  build one-off test copies.
- **Other targets and development:** see [BUILD.md](BUILD.md) and
  [windows-local-setup.md](windows-local-setup.md).
- **Portable mode:** a file named `portable` next to the exe keeps settings,
  models, history and logs in a `Data` folder beside it.

Pushes to `main` run code-quality checks and Rust tests; Playwright runs on
pull requests or by hand.

## Documentation

- [docs/troubleshooting.md](docs/troubleshooting.md): platform notes, paste
  and model-download problems, command-line flags and debug mode.
- [development.md](development.md): architecture map and coding conventions.
- [features.md](features.md): this project's own features and their test
  evidence.
- [product-framework.md](product-framework.md): requirements for dictation,
  notes and meeting notes.
- [architecture.md](architecture.md): module design, licence and privacy
  gates, and the decisions behind them.
- [todo.md](todo.md): open work and gates.
- [plans/meeting-notes.md](plans/meeting-notes.md): the plan for notes and
  bot-free meeting notes.

## License and credits

MIT License; see [LICENSE](LICENSE). The original copyright notice is kept.

- [Handy](https://github.com/cjpais/Handy) by CJ Pais and contributors, the
  app this project started from.
- The model catalog library in `src/lib/model-catalog/` comes from
  `@handy-computer/models` (MIT).
- [ggml](https://github.com/ggml-org/ggml) and transcribe.cpp for on-device
  inference, Whisper by OpenAI, Parakeet by NVIDIA, Silero for voice activity
  detection, and [Tauri](https://tauri.app) for the app framework.
- The common English word list in `src-tauri/src/audio_toolkit/common_words.txt`
  comes from [ESDB](https://github.com/en-wl/wordlist) (formerly SCOWL) by Kevin
  Atkinson; its copyright and permission notice is at the top of that file.
